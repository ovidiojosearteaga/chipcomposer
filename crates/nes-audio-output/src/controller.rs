//! CPAL-backed playback controller with bounded RT handoff.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use nes_engine::{
    CancelOutcome, CommandSource, EngineContext, EngineContextFactory, EngineEvent, EventDrain,
    PlaybackCommand, PlaybackController, PlaybackUiState, PreparedRealtimeContext,
    RealtimePrepareConfig, ReplaceError, ReplaceErrorKind, ReplacementPermit, ReserveError,
    SubmitError, Timeline, TimelineIdentity, TransportCommand, TransportState,
};

use crate::format::{
    AudioSampleFormat, DeviceFormatConverter, NegotiatedAudioFormat, OutputSample,
};
use crate::{
    AudioOutputConfig, AudioOutputError, DeviceErrorCode, DeviceErrorState, MAX_CALLBACK_FRAMES,
    choose_config,
};

pub(crate) struct PendingReplacement {
    pub(crate) generation: u64,
    pub(crate) identity: TimelineIdentity,
    pub(crate) context: Box<dyn EngineContext>,
    pub(crate) cancelled: bool,
}

pub(crate) struct ControllerShared {
    pub(crate) active: Box<dyn EngineContext>,
    pub(crate) converter: DeviceFormatConverter,
    pub(crate) commands: rtrb::Consumer<TransportCommand>,
    pub(crate) replacements: rtrb::Consumer<PendingReplacement>,
    pub(crate) retirements: rtrb::Producer<Box<dyn EngineContext>>,
    pub(crate) events: rtrb::Producer<EngineEvent>,
    pub(crate) position: Arc<AtomicU64>,
    pub(crate) installed_generation: Arc<AtomicU64>,
    pub(crate) cancelled_generation: Arc<AtomicU64>,
    pub(crate) last_latency_ns: Arc<AtomicU64>,
    pub(crate) deferred_retirement: Option<Box<dyn EngineContext>>,
    pub(crate) pending_install: Option<PendingReplacement>,
}

impl ControllerShared {
    pub(crate) fn process<T: OutputSample>(&mut self, output: &mut [T]) {
        self.flush_retirement();
        if self.pending_install.is_none()
            && let Ok(mut pending) = self.replacements.pop()
        {
            pending.cancelled =
                pending.generation == self.cancelled_generation.load(Ordering::Relaxed);
            self.pending_install = Some(pending);
        }
        if self.deferred_retirement.is_none()
            && let Some(pending) = self.pending_install.take()
        {
            if pending.cancelled {
                self.deferred_retirement = Some(pending.context);
            } else {
                let old = std::mem::replace(&mut self.active, pending.context);
                self.deferred_retirement = Some(old);
                let _ = self
                    .events
                    .push(EngineEvent::SnapshotInstalled(pending.identity));
                self.installed_generation
                    .store(pending.generation, Ordering::Relaxed);
            }
        }
        let mut commands = RingCommandSource {
            consumer: &mut self.commands,
        };
        self.converter
            .render_into_with_commands(&mut *self.active, output, &mut commands);
        self.position
            .store(self.active.position_cycle(), Ordering::Relaxed);
    }

    pub(crate) fn record_latency(&self, latency_ns: u64) {
        self.last_latency_ns.store(latency_ns, Ordering::Relaxed);
    }

    fn flush_retirement(&mut self) {
        if let Some(old) = self.deferred_retirement.take()
            && let Err(rtrb::PushError::Full(returned)) = self.retirements.push(old)
        {
            self.deferred_retirement = Some(returned);
        }
    }
}

struct RingCommandSource<'a> {
    consumer: &'a mut rtrb::Consumer<TransportCommand>,
}

impl CommandSource for RingCommandSource<'_> {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        self.consumer.pop().ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlPending {
    Reserved(u64),
    Queued {
        generation: u64,
        identity: TimelineIdentity,
    },
}

/// Shared atomics retained across controller stream start/recovery.
#[derive(Clone)]
struct StartupAtomics {
    position: Arc<AtomicU64>,
    installed_generation: Arc<AtomicU64>,
    cancelled_generation: Arc<AtomicU64>,
    last_latency_ns: Arc<AtomicU64>,
    device_error_state: Arc<DeviceErrorState>,
}

impl StartupAtomics {
    fn new() -> Self {
        Self {
            position: Arc::new(AtomicU64::new(0)),
            installed_generation: Arc::new(AtomicU64::new(0)),
            cancelled_generation: Arc::new(AtomicU64::new(u64::MAX)),
            last_latency_ns: Arc::new(AtomicU64::new(u64::MAX)),
            device_error_state: Arc::new(DeviceErrorState::new()),
        }
    }
}

struct StartedController {
    stream: cpal::Stream,
    format: NegotiatedAudioFormat,
    command_tx: rtrb::Producer<TransportCommand>,
    replacement_tx: rtrb::Producer<PendingReplacement>,
    retirement_rx: rtrb::Consumer<Box<dyn EngineContext>>,
    event_rx: rtrb::Consumer<EngineEvent>,
    identity: TimelineIdentity,
}

/// CPAL-backed controller sharing the GUI `PlaybackController` contract.
pub struct CpalPlaybackController {
    _stream: Mutex<Option<cpal::Stream>>,
    format: Mutex<NegotiatedAudioFormat>,
    commands: Mutex<rtrb::Producer<TransportCommand>>,
    replacements: Mutex<rtrb::Producer<PendingReplacement>>,
    retirements: Mutex<rtrb::Consumer<Box<dyn EngineContext>>>,
    events: Mutex<rtrb::Consumer<EngineEvent>>,
    control_events: Mutex<VecDeque<EngineEvent>>,
    position: Arc<AtomicU64>,
    installed_generation: Arc<AtomicU64>,
    cancelled_generation: Arc<AtomicU64>,
    last_latency_ns: Arc<AtomicU64>,
    device_error_state: Arc<DeviceErrorState>,
    reported_xruns: AtomicU64,
    reported_non_xrun_errors: AtomicU64,
    queue_overflow: AtomicU32,
    current_generation: AtomicU64,
    identity: Mutex<Option<TimelineIdentity>>,
    pending: Mutex<Option<ControlPending>>,
    transport: std::sync::atomic::AtomicU8,
    config: AudioOutputConfig,
}

fn open_started<F: EngineContextFactory>(
    config: &AudioOutputConfig,
    timeline: Box<Timeline>,
    factory: F,
    atomics: StartupAtomics,
    initial_commands: &[TransportCommand],
) -> Result<StartedController, AudioOutputError> {
    let host = cpal::default_host();
    let device = match &config.device {
        Some(name) => host
            .output_devices()
            .map_err(|error| AudioOutputError::Device(error.to_string()))?
            .find(|device| device.to_string() == *name)
            .ok_or(AudioOutputError::NoDevice)?,
        None => host
            .default_output_device()
            .ok_or(AudioOutputError::NoDevice)?,
    };
    let supported = choose_config(&device, config.requested_sample_rate)?;
    let sample_format = supported.sample_format();
    let mut stream_config = supported.config();
    if let Some(frames) = config.requested_buffer_frames {
        stream_config.buffer_size = cpal::BufferSize::Fixed(frames);
    }
    let negotiated = NegotiatedAudioFormat {
        sample_rate: stream_config.sample_rate,
        channels: stream_config.channels,
        sample_format: AudioSampleFormat::from_cpal(sample_format)
            .ok_or(AudioOutputError::UnsupportedSampleFormat)?,
    };
    let prepared = factory.prepare(
        timeline,
        &RealtimePrepareConfig {
            sample_rate: negotiated.sample_rate,
            loop_enabled: true,
            rendering_mode: nes_engine::RenderingMode::BandLimitedBox4,
        },
    )?;
    let identity = prepared.identity;
    let (mut command_tx, command_rx) = rtrb::RingBuffer::new(64);
    let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(4);
    let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(4);
    let (event_tx, event_rx) = rtrb::RingBuffer::new(64);
    for command in initial_commands {
        let _ = command_tx.push(*command);
    }
    let error_state = atomics.device_error_state.clone();
    let err_fn = move |_error| {
        #[cfg(all(test, feature = "callback-probe"))]
        crate::probe::record_error(&_error);
        error_state.record(&_error);
    };
    let shared = ControllerShared {
        active: prepared.context,
        converter: DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, negotiated.channels),
        commands: command_rx,
        replacements: replacement_rx,
        retirements: retirement_tx,
        events: event_tx,
        position: atomics.position.clone(),
        installed_generation: atomics.installed_generation.clone(),
        cancelled_generation: atomics.cancelled_generation.clone(),
        last_latency_ns: atomics.last_latency_ns.clone(),
        deferred_retirement: None,
        pending_install: None,
    };
    let stream = build_controller_stream(&device, &stream_config, sample_format, shared, err_fn)?;
    stream
        .play()
        .map_err(|error| AudioOutputError::BuildStream(error.to_string()))?;
    Ok(StartedController {
        stream,
        format: negotiated,
        command_tx,
        replacement_tx,
        retirement_rx,
        event_rx,
        identity,
    })
}

impl CpalPlaybackController {
    /// Open the selected/default device and start playback.
    pub fn start<F: EngineContextFactory>(
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<Self, AudioOutputError> {
        let atomics = StartupAtomics::new();
        let started = open_started(
            config,
            timeline,
            factory,
            atomics.clone(),
            &[TransportCommand::Play],
        )?;
        let transport = TransportState::Playing;
        Ok(Self {
            _stream: Mutex::new(Some(started.stream)),
            format: Mutex::new(started.format),
            commands: Mutex::new(started.command_tx),
            replacements: Mutex::new(started.replacement_tx),
            retirements: Mutex::new(started.retirement_rx),
            events: Mutex::new(started.event_rx),
            control_events: Mutex::new(VecDeque::new()),
            position: atomics.position,
            installed_generation: atomics.installed_generation,
            cancelled_generation: atomics.cancelled_generation,
            last_latency_ns: atomics.last_latency_ns,
            device_error_state: atomics.device_error_state,
            reported_xruns: AtomicU64::new(0),
            reported_non_xrun_errors: AtomicU64::new(0),
            queue_overflow: AtomicU32::new(0),
            current_generation: AtomicU64::new(0),
            identity: Mutex::new(Some(started.identity)),
            pending: Mutex::new(None),
            transport: std::sync::atomic::AtomicU8::new(transport_code(transport)),
            config: config.clone(),
        })
    }

    /// Rebuild the output stream on the control thread after device loss.
    ///
    /// Pauses at the last acknowledged CPU cycle and resumes with deterministic
    /// `ResetVoices` semantics rather than claiming bit-exact APU continuation.
    /// This method is host/device dependent and is not exercised without a real
    /// output device; deterministic recovery policy is tested separately.
    pub fn recover_device<F: EngineContextFactory>(
        &self,
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<(), AudioOutputError> {
        let last_position = self.position.load(Ordering::Relaxed);
        if let Ok(mut stream) = self._stream.lock() {
            stream.take();
        }
        let atomics = StartupAtomics {
            position: self.position.clone(),
            installed_generation: self.installed_generation.clone(),
            cancelled_generation: self.cancelled_generation.clone(),
            last_latency_ns: self.last_latency_ns.clone(),
            device_error_state: self.device_error_state.clone(),
        };
        let started = open_started(
            config,
            timeline,
            factory,
            atomics,
            &[
                TransportCommand::Seek {
                    cycle: last_position,
                    policy: nes_engine::SeekPolicy::ResetVoices,
                },
                TransportCommand::Pause,
            ],
        )?;
        if let Ok(mut stream) = self._stream.lock() {
            *stream = Some(started.stream);
        }
        if let Ok(mut format) = self.format.lock() {
            *format = started.format;
        }
        if let Ok(mut commands) = self.commands.lock() {
            *commands = started.command_tx;
        }
        if let Ok(mut replacements) = self.replacements.lock() {
            *replacements = started.replacement_tx;
        }
        if let Ok(mut retirements) = self.retirements.lock() {
            *retirements = started.retirement_rx;
        }
        if let Ok(mut events) = self.events.lock() {
            *events = started.event_rx;
        }
        if let Ok(mut identity) = self.identity.lock() {
            *identity = Some(started.identity);
        }
        if let Ok(mut pending) = self.pending.lock() {
            *pending = None;
        }
        self.transport
            .store(transport_code(TransportState::Paused), Ordering::Relaxed);
        Ok(())
    }

    /// Negotiated device format.
    pub fn negotiated_format(&self) -> NegotiatedAudioFormat {
        self.format
            .lock()
            .map(|format| *format)
            .unwrap_or(NegotiatedAudioFormat {
                sample_rate: 0,
                channels: 0,
                sample_format: AudioSampleFormat::I16,
            })
    }

    /// Last device error, when reported.
    pub fn device_error(&self) -> Option<DeviceErrorCode> {
        self.device_error_state.last()
    }

    /// Host-reported CPAL xrun count.
    pub fn xrun_count(&self) -> u64 {
        self.device_error_state.xrun_count()
    }

    /// Total callback errors reported by the host.
    pub fn callback_error_count(&self) -> u64 {
        self.device_error_state.callback_error_count()
    }

    /// Last CPAL callback-to-playback latency estimate in nanoseconds.
    ///
    /// Measurement boundary: host callback timestamp estimate only
    /// (`playback - callback`); it excludes physical DAC/device latency.
    pub fn last_callback_latency_ns(&self) -> Option<u64> {
        let value = self.last_latency_ns.load(Ordering::Relaxed);
        (value != u64::MAX).then_some(value)
    }

    /// Number of transport commands dropped because the bounded queue was full.
    pub fn queue_overflow_count(&self) -> u32 {
        self.queue_overflow.load(Ordering::Relaxed)
    }

    /// Configured device selection retained by this controller.
    pub fn config(&self) -> &AudioOutputConfig {
        &self.config
    }

    fn reclaim(&self) {
        if let Ok(mut retirements) = self.retirements.lock() {
            while retirements.pop().is_ok() {}
        }
    }

    fn reconcile_pending(&self) {
        let installed = self.installed_generation.load(Ordering::Relaxed);
        let mut installed_identity = None;
        if let Ok(mut pending) = self.pending.lock()
            && let Some(ControlPending::Queued {
                generation,
                identity,
            }) = *pending
            && installed >= generation
        {
            installed_identity = Some(identity);
            *pending = None;
        }
        if let Some(identity) = installed_identity
            && let Ok(mut current) = self.identity.lock()
        {
            *current = Some(identity);
        }
    }

    fn read_installed_identity(&self) -> Option<TimelineIdentity> {
        self.identity.lock().ok().and_then(|identity| *identity)
    }
}

impl PlaybackController for CpalPlaybackController {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
        let transport = match command {
            PlaybackCommand::Play => TransportState::Playing,
            PlaybackCommand::Pause => TransportState::Paused,
            PlaybackCommand::Stop => TransportState::Stopped,
            PlaybackCommand::Seek { .. } => self.read_transport(),
            PlaybackCommand::SetLoop { .. } => self.read_transport(),
            PlaybackCommand::PanicSilence => TransportState::Paused,
            _ => self.read_transport(),
        };
        let engine_command = match command {
            PlaybackCommand::Play => TransportCommand::Play,
            PlaybackCommand::Pause => TransportCommand::Pause,
            PlaybackCommand::Stop => TransportCommand::Stop,
            PlaybackCommand::Seek { cycle, policy } => TransportCommand::Seek { cycle, policy },
            PlaybackCommand::SetLoop { enabled } => TransportCommand::SetLoop { enabled },
            PlaybackCommand::PanicSilence => TransportCommand::PanicSilence,
            _ => return Err(SubmitError::Unsupported),
        };
        let mut commands = self.commands.lock().map_err(|_| SubmitError::Closed)?;
        if commands.push(engine_command).is_err() {
            self.queue_overflow.fetch_add(1, Ordering::Relaxed);
            return Err(SubmitError::Full);
        }
        self.transport
            .store(transport_code(transport), Ordering::Relaxed);
        Ok(())
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        self.reconcile_pending();
        let mut pending = self.pending.lock().map_err(|_| ReserveError::Busy)?;
        if pending.is_some() {
            return Err(ReserveError::Busy);
        }
        let generation = self.current_generation.fetch_add(1, Ordering::Relaxed) + 1;
        *pending = Some(ControlPending::Reserved(generation));
        Ok(ReplacementPermit::new(generation))
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        self.reconcile_pending();
        let PreparedRealtimeContext { identity, context } = replacement;
        let make_error = |kind: ReplaceErrorKind, context, permit| ReplaceError {
            kind,
            replacement: PreparedRealtimeContext { identity, context },
            permit,
        };
        let mut pending = match self.pending.lock() {
            Ok(pending) => pending,
            Err(_) => return Err(make_error(ReplaceErrorKind::Closed, context, permit)),
        };
        match *pending {
            Some(ControlPending::Reserved(generation))
                if generation == permit.generation()
                    && permit.generation() == self.current_generation.load(Ordering::Relaxed) => {}
            Some(ControlPending::Queued { .. }) => {
                return Err(make_error(ReplaceErrorKind::Busy, context, permit));
            }
            _ => return Err(make_error(ReplaceErrorKind::StalePermit, context, permit)),
        }
        let pending_replacement = PendingReplacement {
            generation: permit.generation(),
            identity,
            context,
            cancelled: false,
        };
        let mut replacements = match self.replacements.lock() {
            Ok(replacements) => replacements,
            Err(_) => {
                return Err(ReplaceError {
                    kind: ReplaceErrorKind::Closed,
                    replacement: PreparedRealtimeContext {
                        identity,
                        context: pending_replacement.context,
                    },
                    permit,
                });
            }
        };
        if let Err(rtrb::PushError::Full(returned)) = replacements.push(pending_replacement) {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::QueueFull,
                replacement: PreparedRealtimeContext {
                    identity,
                    context: returned.context,
                },
                permit,
            });
        }
        *pending = Some(ControlPending::Queued {
            generation: permit.generation(),
            identity,
        });
        Ok(())
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        self.reconcile_pending();
        let Ok(mut pending) = self.pending.lock() else {
            return CancelOutcome::NotPending;
        };
        match pending.take() {
            Some(ControlPending::Reserved(generation)) => {
                self.cancelled_generation
                    .store(generation, Ordering::Release);
                if let Ok(mut events) = self.control_events.lock() {
                    events.push_back(EngineEvent::SnapshotCancelled(*identity));
                }
                CancelOutcome::CancellationRequested
            }
            Some(ControlPending::Queued {
                generation,
                identity: queued,
            }) if queued == *identity => {
                self.cancelled_generation
                    .store(generation, Ordering::Release);
                if let Ok(mut events) = self.control_events.lock() {
                    events.push_back(EngineEvent::SnapshotCancelled(*identity));
                }
                CancelOutcome::CancellationRequested
            }
            Some(other) => {
                *pending = Some(other);
                CancelOutcome::NotPending
            }
            None => {
                drop(pending);
                if self.read_installed_identity() == Some(*identity) {
                    CancelOutcome::AlreadyInstalled
                } else {
                    CancelOutcome::NotPending
                }
            }
        }
    }

    fn latest_state(&self) -> PlaybackUiState {
        self.reconcile_pending();
        self.reclaim();
        let generation = self.installed_generation.load(Ordering::Relaxed);
        PlaybackUiState {
            transport: self.read_transport(),
            position_cycle: self.position.load(Ordering::Relaxed),
            generation,
            identity: self.read_installed_identity(),
        }
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        self.reclaim();
        let mut drained = 0;
        let overflow = self.queue_overflow.swap(0, Ordering::Relaxed);
        if overflow > 0 {
            output.push(EngineEvent::QueueOverflow { dropped: overflow });
            drained += 1;
        }
        if let Ok(mut control) = self.control_events.lock() {
            while drained < 64 {
                let Some(event) = control.pop_front() else {
                    break;
                };
                output.push(event);
                drained += 1;
            }
        }
        if let Ok(mut events) = self.events.lock() {
            while drained < 64 {
                let Ok(event) = events.pop() else {
                    break;
                };
                output.push(event);
                drained += 1;
            }
        }
        let xruns = self.device_error_state.xrun_count();
        let previous_xruns = self.reported_xruns.swap(xruns, Ordering::Relaxed);
        if xruns > previous_xruns && drained < 64 {
            output.push(EngineEvent::Underrun {
                count: u32::try_from(xruns - previous_xruns).unwrap_or(u32::MAX),
            });
            drained += 1;
        }
        let non_xrun = self.device_error_state.non_xrun_error_count();
        let previous_errors = self
            .reported_non_xrun_errors
            .swap(non_xrun, Ordering::Relaxed);
        if non_xrun > previous_errors && drained < 64 {
            output.push(EngineEvent::DeviceChanged);
            drained += 1;
            let code = self
                .device_error_state
                .last()
                .map(|code| code as u32)
                .unwrap_or(DeviceErrorCode::StreamError as u32);
            if drained < 64 {
                output.push(EngineEvent::EngineError(code));
                drained += 1;
            }
        }
        EventDrain {
            drained,
            remaining: self
                .events
                .lock()
                .map(|events| if events.is_empty() { 0 } else { events.slots() })
                .unwrap_or(0),
        }
    }
}

impl CpalPlaybackController {
    fn read_transport(&self) -> TransportState {
        match self.transport.load(Ordering::Relaxed) {
            value if value == transport_code(TransportState::Playing) => TransportState::Playing,
            value if value == transport_code(TransportState::Paused) => TransportState::Paused,
            _ => TransportState::Stopped,
        }
    }
}

fn transport_code(state: TransportState) -> u8 {
    match state {
        TransportState::Stopped => 0,
        TransportState::Playing => 1,
        TransportState::Paused => 2,
        _ => 0,
    }
}

fn build_controller_stream(
    device: &cpal::Device,
    stream_config: &cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
    shared: ControllerShared,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, AudioOutputError> {
    match sample_format {
        cpal::SampleFormat::I16 => {
            build_controller_stream_typed::<i16>(device, stream_config, shared, err_fn)
        }
        cpal::SampleFormat::U16 => {
            build_controller_stream_typed::<u16>(device, stream_config, shared, err_fn)
        }
        cpal::SampleFormat::F32 => {
            build_controller_stream_typed::<f32>(device, stream_config, shared, err_fn)
        }
        _ => Err(AudioOutputError::UnsupportedSampleFormat),
    }
}

fn build_controller_stream_typed<T: cpal::SizedSample + OutputSample + 'static>(
    device: &cpal::Device,
    stream_config: &cpal::StreamConfig,
    mut shared: ControllerShared,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, AudioOutputError> {
    #[cfg(all(test, feature = "callback-probe"))]
    let probe_channels = usize::from(stream_config.channels);
    #[cfg(all(test, feature = "callback-probe"))]
    let probe_sample_rate = stream_config.sample_rate;
    device
        .build_output_stream(
            *stream_config,
            move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
                let latency_ns = _info
                    .timestamp()
                    .playback
                    .saturating_duration_since(_info.timestamp().callback)
                    .as_nanos()
                    .min(u128::from(u64::MAX)) as u64;
                shared.record_latency(latency_ns);
                #[cfg(all(test, feature = "callback-probe"))]
                {
                    crate::probe::run_callback(
                        data.len() / probe_channels,
                        probe_sample_rate,
                        latency_ns,
                        || shared.process(data),
                    );
                }
                #[cfg(not(all(test, feature = "callback-probe")))]
                shared.process(data);
            },
            err_fn,
            None,
        )
        .map_err(|error| AudioOutputError::BuildStream(error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use nes_engine::{CommandSource, EngineContext, EngineEvent, TimelineIdentity};
    use nes_hardware::Region;

    use super::{ControlPending, ControllerShared, PendingReplacement};
    use crate::DeviceFormatConverter;

    struct FixedContext(i16);

    impl EngineContext for FixedContext {
        fn process_mono_frames(
            &mut self,
            output_frames: &mut [i16],
            _commands: &mut dyn CommandSource,
        ) {
            output_frames.fill(self.0);
        }

        fn position_cycle(&self) -> u64 {
            123
        }
    }

    type SharedRig = (
        ControllerShared,
        rtrb::Producer<PendingReplacement>,
        rtrb::Consumer<Box<dyn EngineContext>>,
        rtrb::Consumer<EngineEvent>,
        rtrb::Producer<nes_engine::TransportCommand>,
    );

    fn shared_with(
        active: Box<dyn EngineContext>,
        replacement_capacity: usize,
        retirement_capacity: usize,
    ) -> SharedRig {
        let (command_tx, command_rx) = rtrb::RingBuffer::new(8);
        let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(replacement_capacity);
        let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(retirement_capacity);
        let (event_tx, event_rx) = rtrb::RingBuffer::new(16);
        let shared = ControllerShared {
            active,
            converter: DeviceFormatConverter::new(8, 1),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: Arc::new(AtomicU64::new(0)),
            installed_generation: Arc::new(AtomicU64::new(0)),
            cancelled_generation: Arc::new(AtomicU64::new(u64::MAX)),
            last_latency_ns: Arc::new(AtomicU64::new(u64::MAX)),
            deferred_retirement: None,
            pending_install: None,
        };
        (shared, replacement_tx, retirement_rx, event_rx, command_tx)
    }

    #[test]
    fn replacement_swaps_context_and_returns_old_to_reclamation() {
        let (mut shared, mut replacement_tx, mut retirement_rx, mut event_rx, _command_tx) =
            shared_with(Box::new(FixedContext(1)), 2, 2);
        let identity = TimelineIdentity {
            content_hash: [2; 32],
            sample_rate: 48_000,
            region: Region::Ntsc,
        };
        replacement_tx
            .push(PendingReplacement {
                generation: 1,
                identity,
                context: Box::new(FixedContext(2)),
                cancelled: false,
            })
            .unwrap();
        let mut output = [0i16; 8];
        shared.process(&mut output);
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 2));
        assert_eq!(shared.installed_generation.load(Ordering::Relaxed), 1);
        assert_eq!(shared.position.load(Ordering::Relaxed), 123);
        assert!(retirement_rx.pop().is_ok());
        assert!(matches!(
            event_rx.pop(),
            Ok(EngineEvent::SnapshotInstalled(_))
        ));
    }

    #[test]
    fn cancelled_replacement_is_retired_without_swapping() {
        let (mut shared, mut replacement_tx, mut retirement_rx, _event_rx, _command_tx) =
            shared_with(Box::new(FixedContext(1)), 2, 2);
        shared.cancelled_generation = Arc::new(AtomicU64::new(1));
        replacement_tx
            .push(PendingReplacement {
                generation: 1,
                identity: TimelineIdentity {
                    content_hash: [3; 32],
                    sample_rate: 48_000,
                    region: Region::Ntsc,
                },
                context: Box::new(FixedContext(2)),
                cancelled: false,
            })
            .unwrap();
        let mut output = [0i16; 8];
        shared.process(&mut output);
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 1));
        assert!(retirement_rx.pop().is_ok());
        assert!(retirement_rx.pop().is_err());
    }

    #[test]
    fn retirement_overflow_defers_drop_until_control_reclaims() {
        struct DropContext(i16, Arc<AtomicUsize>);
        impl EngineContext for DropContext {
            fn process_mono_frames(
                &mut self,
                output: &mut [i16],
                _commands: &mut dyn CommandSource,
            ) {
                output.fill(self.0);
            }
        }
        impl Drop for DropContext {
            fn drop(&mut self) {
                self.1.fetch_add(1, Ordering::Relaxed);
            }
        }

        let drops = Arc::new(AtomicUsize::new(0));
        let (mut shared, mut replacement_tx, mut retirement_rx, _event_rx, _command_tx) =
            shared_with(Box::new(DropContext(1, drops.clone())), 2, 1);
        // Saturate the retirement queue with one already-retired context.
        let filler_drops = Arc::new(AtomicUsize::new(0));
        shared
            .retirements
            .push(Box::new(DropContext(9, filler_drops.clone())))
            .unwrap();
        replacement_tx
            .push(PendingReplacement {
                generation: 1,
                identity: TimelineIdentity {
                    content_hash: [4; 32],
                    sample_rate: 48_000,
                    region: Region::Ntsc,
                },
                context: Box::new(FixedContext(2)),
                cancelled: false,
            })
            .unwrap();
        let mut output = [0i16; 8];
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 2));
        assert_eq!(
            drops.load(Ordering::Relaxed),
            0,
            "old active context must not be destroyed in the callback"
        );
        assert!(shared.deferred_retirement.is_some());
        // Control-thread reclamation frees a retirement slot and drops the filler.
        assert!(retirement_rx.pop().is_ok());
        assert_eq!(filler_drops.load(Ordering::Relaxed), 1);
        // Next callback moves the deferred context into the queue without dropping it.
        shared.process(&mut output);
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        assert!(retirement_rx.pop().is_ok());
        assert_eq!(drops.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn repeated_replacements_are_bounded_and_generation_safe() {
        let (mut shared, mut replacement_tx, mut retirement_rx, mut event_rx, _command_tx) =
            shared_with(Box::new(FixedContext(0)), 2, 4);
        let mut output = [0i16; 8];
        for generation in 1..=8u64 {
            let identity = TimelineIdentity {
                content_hash: [generation as u8; 32],
                sample_rate: 48_000,
                region: Region::Ntsc,
            };
            replacement_tx
                .push(PendingReplacement {
                    generation,
                    identity,
                    context: Box::new(FixedContext(generation as i16)),
                    cancelled: false,
                })
                .unwrap();
            shared.process(&mut output);
            shared.process(&mut output);
            assert!(output.iter().all(|sample| *sample == generation as i16));
            assert_eq!(
                shared.installed_generation.load(Ordering::Relaxed),
                generation
            );
            assert!(retirement_rx.pop().is_ok());
            assert!(matches!(
                event_rx.pop(),
                Ok(EngineEvent::SnapshotInstalled(_))
            ));
        }
    }

    #[test]
    fn control_pending_is_generation_scoped() {
        // Document the control-side replacement state machine discriminants.
        let identity = TimelineIdentity {
            content_hash: [1; 32],
            sample_rate: 48_000,
            region: Region::Ntsc,
        };
        assert_ne!(
            ControlPending::Reserved(1),
            ControlPending::Queued {
                generation: 1,
                identity
            }
        );
    }
}

#[cfg(test)]
mod m3_tests {
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use nes_domain::{
        DriverLimits, DriverProfile, DriverRef, EffectId, MidiNote, NoteRange, Project, SongId,
    };
    use nes_engine::{
        CommandSource, CompilationRequest, EffectExecutionRegistry, EngineContext,
        EngineContextFactory, EngineEvent, MockPlaybackController, NullCommandSource,
        PlaybackCommand, PlaybackController, PreparedRealtimeContext, RealtimePrepareConfig,
        RenderingMode, SeekPolicy, Timeline, TimelineContext, TimelineContextFactory,
        TimelineIdentity, TransportState, compile_song,
    };
    use nes_hardware::{Channel, Region};

    use super::{ControllerShared, CpalPlaybackController, PendingReplacement};
    use crate::{
        AudioOutputConfig, AudioSampleFormat, DeviceErrorCode, DeviceErrorState,
        DeviceFormatConverter, MAX_CALLBACK_FRAMES, NegotiatedAudioFormat,
    };

    const STRICT_PROJECT: &str =
        include_str!("../../nes-engine/tests/fixtures/m3/strict_project.json");

    struct Fixed(i16);

    impl EngineContext for Fixed {
        fn process_mono_frames(&mut self, output: &mut [i16], _commands: &mut dyn CommandSource) {
            output.fill(self.0);
        }

        fn position_cycle(&self) -> u64 {
            77
        }
    }

    fn profile() -> DriverProfile {
        DriverProfile::new(
            DriverRef {
                id: "test-driver".to_owned(),
                version: "1".to_owned(),
            },
            1,
            BTreeSet::from([Region::Ntsc, Region::Pal]),
            BTreeSet::from(Channel::ALL),
            true,
            NoteRange::new(MidiNote(24), MidiNote(119)).ok(),
            BTreeSet::from([
                EffectId("pitch.slide_up".to_owned()),
                EffectId("pitch.slide_down".to_owned()),
                EffectId("pitch.bend".to_owned()),
                EffectId("volume.set".to_owned()),
            ]),
            DriverLimits::new(256, 1024, 65_536, 1024, 1024),
        )
    }

    fn compiled_timeline() -> Timeline {
        let project: Project = serde_json::from_str(STRICT_PROJECT).unwrap();
        let assets = BTreeMap::from([
            ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
            ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
            ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
        ]);
        compile_song(
            &project,
            CompilationRequest::new(&project, SongId(2), profile()),
            &EffectExecutionRegistry::with_provisional_builtins(),
            &assets,
        )
        .expect("strict fixture compiles")
        .timeline()
        .clone()
    }

    fn prepare(timeline: &Timeline) -> PreparedRealtimeContext {
        TimelineContextFactory
            .prepare(
                Box::new(timeline.clone()),
                &RealtimePrepareConfig {
                    sample_rate: 48_000,
                    loop_enabled: true,
                    rendering_mode: RenderingMode::BandLimitedBox4,
                },
            )
            .expect("prepare context")
    }

    fn identity(value: u8) -> TimelineIdentity {
        TimelineIdentity {
            content_hash: [value; 32],
            sample_rate: 48_000,
            region: Region::Ntsc,
        }
    }

    fn prepared_fixed(value: i16, id: TimelineIdentity) -> PreparedRealtimeContext {
        PreparedRealtimeContext {
            identity: id,
            context: Box::new(Fixed(value)),
        }
    }

    fn headless(
        active: PreparedRealtimeContext,
        channels: u16,
        command_capacity: usize,
        replacement_capacity: usize,
        retirement_capacity: usize,
        event_capacity: usize,
    ) -> (CpalPlaybackController, ControllerShared) {
        let initial_identity = active.identity;
        let (command_tx, command_rx) = rtrb::RingBuffer::new(command_capacity);
        let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(replacement_capacity);
        let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(retirement_capacity);
        let (event_tx, event_rx) = rtrb::RingBuffer::new(event_capacity);
        let position = Arc::new(AtomicU64::new(0));
        let installed_generation = Arc::new(AtomicU64::new(0));
        let cancelled_generation = Arc::new(AtomicU64::new(u64::MAX));
        let last_latency_ns = Arc::new(AtomicU64::new(u64::MAX));
        let device_error_state = Arc::new(DeviceErrorState::new());
        let shared = ControllerShared {
            active: active.context,
            converter: DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, channels),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: position.clone(),
            installed_generation: installed_generation.clone(),
            cancelled_generation: cancelled_generation.clone(),
            last_latency_ns: last_latency_ns.clone(),
            deferred_retirement: None,
            pending_install: None,
        };
        let controller = CpalPlaybackController {
            _stream: Mutex::new(None),
            format: Mutex::new(NegotiatedAudioFormat {
                sample_rate: initial_identity.sample_rate,
                channels,
                sample_format: AudioSampleFormat::I16,
            }),
            commands: Mutex::new(command_tx),
            replacements: Mutex::new(replacement_tx),
            retirements: Mutex::new(retirement_rx),
            events: Mutex::new(event_rx),
            control_events: Mutex::new(VecDeque::new()),
            position,
            installed_generation,
            cancelled_generation,
            last_latency_ns,
            device_error_state,
            reported_xruns: AtomicU64::new(0),
            reported_non_xrun_errors: AtomicU64::new(0),
            queue_overflow: AtomicU32::new(0),
            current_generation: AtomicU64::new(0),
            identity: Mutex::new(Some(initial_identity)),
            pending: Mutex::new(None),
            transport: AtomicU8::new(super::transport_code(TransportState::Playing)),
            config: AudioOutputConfig::default(),
        };
        (controller, shared)
    }

    #[test]
    fn command_queue_saturation_reports_full_and_recovers() {
        let timeline = compiled_timeline();
        let prepared = prepare(&timeline);
        let (controller, mut shared) = headless(prepared, 1, 2, 2, 4, 8);
        assert_eq!(controller.submit(PlaybackCommand::Play), Ok(()));
        assert_eq!(controller.submit(PlaybackCommand::Pause), Ok(()));
        assert_eq!(
            controller.submit(PlaybackCommand::Stop),
            Err(nes_engine::SubmitError::Full)
        );
        assert_eq!(controller.queue_overflow_count(), 1);
        let mut output = [0i16; 64];
        shared.process(&mut output);
        // Commands were drained by the engine context fixed budget.
        assert_eq!(controller.submit(PlaybackCommand::Stop), Ok(()));
        let mut events = Vec::new();
        controller.try_drain_events(&mut events);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, EngineEvent::QueueOverflow { dropped: 1 }))
        );
    }

    #[test]
    fn replacement_queue_saturation_reports_full_and_recovers() {
        let initial = identity(1);
        let (controller, mut shared) = headless(prepared_fixed(1, initial), 1, 4, 1, 8, 8);
        let dummy_identity = identity(0xEE);
        controller
            .replacements
            .lock()
            .unwrap()
            .push(PendingReplacement {
                generation: 0,
                identity: dummy_identity,
                context: Box::new(Fixed(5)),
                cancelled: false,
            })
            .unwrap();
        let permit = controller.reserve_replacement().unwrap();
        let replacement = prepared_fixed(9, identity(2));
        let error = controller
            .replace_context(replacement, permit)
            .expect_err("full replacement queue must fail explicitly");
        assert_eq!(error.kind, nes_engine::ReplaceErrorKind::QueueFull);
        assert_eq!(error.replacement.identity, identity(2));
        assert_eq!(error.permit.generation(), 1);
        // Callback drains the queued dummy replacement.
        let mut output = [0i16; 8];
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 5));
        // Retrying the same returned context/permit after space is available succeeds.
        controller
            .replace_context(error.replacement, error.permit)
            .expect("retry succeeds after queue drains");
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 9));
        let state = controller.latest_state();
        assert_eq!(state.identity, Some(identity(2)));
        assert_eq!(state.generation, 1);
    }

    #[test]
    fn callback_replacement_and_retirement_allocate_nothing() {
        struct TrackedContext {
            inner: TimelineContext,
            drops: Arc<AtomicUsize>,
        }
        impl EngineContext for TrackedContext {
            fn process_mono_frames(
                &mut self,
                output_frames: &mut [i16],
                commands: &mut dyn CommandSource,
            ) {
                self.inner.process_mono_frames(output_frames, commands);
            }
            fn position_cycle(&self) -> u64 {
                self.inner.position_cycle()
            }
        }
        impl Drop for TrackedContext {
            fn drop(&mut self) {
                self.drops.fetch_add(1, Ordering::Relaxed);
            }
        }

        let timeline = compiled_timeline();
        let drops = Arc::new(AtomicUsize::new(0));
        let old_context = TimelineContext::with_rendering_mode(
            timeline.clone(),
            48_000,
            true,
            RenderingMode::BandLimitedBox4,
        );
        let initial_identity = identity(1);
        let active = PreparedRealtimeContext {
            identity: initial_identity,
            context: Box::new(TrackedContext {
                inner: old_context,
                drops: drops.clone(),
            }),
        };
        let (controller, mut shared) = headless(active, 1, 4, 2, 1, 8);
        // Saturate the retirement queue before measuring.
        shared
            .retirements
            .push(Box::new(Fixed(0)))
            .expect("prefill retirement queue");
        let permit = controller.reserve_replacement().unwrap();
        controller
            .replace_context(prepare(&timeline), permit)
            .unwrap();
        let mut output = [0i16; 512];
        // Warm allocation-counter TLS outside the measured closure.
        let _ = allocation_counter::measure(|| {});
        let info = allocation_counter::measure(|| {
            for _ in 0..32 {
                shared.process(&mut output);
            }
        });
        assert_eq!(
            info.count_total, 0,
            "callback replacement/retirement path allocated"
        );
        assert_eq!(
            drops.load(Ordering::Relaxed),
            0,
            "replaced context must not be destroyed inside the callback"
        );
        assert!(shared.deferred_retirement.is_some());
        // Reclaim on the control side; the deferred context then drains off-RT.
        assert!(controller.retirements.lock().unwrap().pop().is_ok());
        shared.process(&mut output);
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        assert!(controller.retirements.lock().unwrap().pop().is_ok());
        assert_eq!(drops.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn recovery_api_fails_closed_for_unknown_device() {
        let timeline = compiled_timeline();
        let (controller, _shared) = headless(prepare(&timeline), 1, 4, 2, 4, 8);
        let config = AudioOutputConfig {
            device: Some("chipcomposer-no-such-recovery-device".to_owned()),
            ..AudioOutputConfig::default()
        };
        let result = controller.recover_device(&config, Box::new(timeline), TimelineContextFactory);
        assert!(matches!(result, Err(crate::AudioOutputError::NoDevice)));
    }

    #[test]
    fn callback_errors_xruns_and_latency_are_observable() {
        let timeline = compiled_timeline();
        let (controller, shared) = headless(prepare(&timeline), 1, 4, 2, 4, 8);
        assert_eq!(controller.device_error(), None);
        assert_eq!(controller.xrun_count(), 0);
        assert_eq!(controller.last_callback_latency_ns(), None);

        controller
            .device_error_state
            .record(&cpal::Error::new(cpal::ErrorKind::Xrun));
        assert_eq!(controller.device_error(), Some(DeviceErrorCode::Xrun));
        assert_eq!(controller.xrun_count(), 1);
        assert_eq!(controller.callback_error_count(), 1);
        shared.record_latency(12_345);
        assert_eq!(controller.last_callback_latency_ns(), Some(12_345));
        let mut events = Vec::new();
        controller.try_drain_events(&mut events);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, EngineEvent::Underrun { count: 1 }))
        );

        controller
            .device_error_state
            .record(&cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable));
        assert_eq!(
            controller.device_error(),
            Some(DeviceErrorCode::DeviceUnavailable)
        );
        assert_eq!(controller.callback_error_count(), 2);
        let mut events = Vec::new();
        controller.try_drain_events(&mut events);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, EngineEvent::DeviceChanged))
        );
        assert!(events.iter().any(|event| matches!(
            event,
            EngineEvent::EngineError(code) if *code == DeviceErrorCode::DeviceUnavailable as u32
        )));
        // Error events are not duplicated on the next drain.
        let mut events = Vec::new();
        controller.try_drain_events(&mut events);
        assert!(events.is_empty());
    }

    fn installed_events(events: &[EngineEvent]) -> Vec<TimelineIdentity> {
        events
            .iter()
            .filter_map(|event| match event {
                EngineEvent::SnapshotInstalled(identity) => Some(*identity),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn mock_and_cpal_controller_parity_for_identical_compiled_input() {
        let timeline = compiled_timeline();
        let identity = prepare(&timeline).identity;

        // Mock controller path.
        let mock = MockPlaybackController::new(16, 64);
        mock.script_state(TransportState::Playing, 0);
        let permit = mock.reserve_replacement().unwrap();
        assert_eq!(permit.generation(), 1);
        mock.replace_context(prepare(&timeline), permit).unwrap();

        // CPAL adapter callback path (headless host-equivalent ring handoff).
        let initial = prepare(&Timeline::builder(Region::Ntsc).build().unwrap());
        let (cpal, mut shared) = headless(initial, 2, 16, 4, 8, 64);
        let permit = cpal.reserve_replacement().unwrap();
        assert_eq!(permit.generation(), 1);
        cpal.replace_context(prepare(&timeline), permit).unwrap();
        let mut stereo = [0i16; 128];
        shared.process(&mut stereo);

        let mock_state = mock.latest_state();
        let cpal_state = cpal.latest_state();
        assert_eq!(mock_state.identity, Some(identity));
        assert_eq!(cpal_state.identity, Some(identity));
        assert_eq!(mock_state.identity, cpal_state.identity);
        assert_eq!(mock_state.generation, cpal_state.generation);
        assert_eq!(mock_state.transport, cpal_state.transport);

        // Identical command sequence: Pause, paused Seek, Stop, Play.
        mock.submit(PlaybackCommand::Pause).unwrap();
        cpal.submit(PlaybackCommand::Pause).unwrap();
        shared.process(&mut stereo);
        assert_eq!(mock.latest_state().transport, TransportState::Paused);
        assert_eq!(cpal.latest_state().transport, TransportState::Paused);
        assert_eq!(mock.latest_state().transport, cpal.latest_state().transport);

        mock.submit(PlaybackCommand::Seek {
            cycle: 12_345,
            policy: SeekPolicy::ResetVoices,
        })
        .unwrap();
        cpal.submit(PlaybackCommand::Seek {
            cycle: 12_345,
            policy: SeekPolicy::ResetVoices,
        })
        .unwrap();
        shared.process(&mut stereo);
        let mock_state = mock.latest_state();
        let cpal_state = cpal.latest_state();
        assert_eq!(mock_state.position_cycle, 12_345);
        assert_eq!(cpal_state.position_cycle, 12_345);
        assert_eq!(mock_state, cpal_state);

        mock.submit(PlaybackCommand::Stop).unwrap();
        cpal.submit(PlaybackCommand::Stop).unwrap();
        shared.process(&mut stereo);
        let mock_state = mock.latest_state();
        let cpal_state = cpal.latest_state();
        assert_eq!(mock_state.transport, TransportState::Stopped);
        assert_eq!(mock_state.position_cycle, 0);
        assert_eq!(mock_state, cpal_state);

        mock.submit(PlaybackCommand::Play).unwrap();
        cpal.submit(PlaybackCommand::Play).unwrap();
        shared.process(&mut stereo);
        assert_eq!(mock.latest_state().transport, cpal.latest_state().transport);

        let mut mock_events = Vec::new();
        mock.try_drain_events(&mut mock_events);
        let mut cpal_events = Vec::new();
        cpal.try_drain_events(&mut cpal_events);
        assert_eq!(
            installed_events(&mock_events),
            installed_events(&cpal_events)
        );
        assert_eq!(installed_events(&cpal_events), vec![identity]);
    }

    #[test]
    fn cpal_callback_output_matches_direct_engine_for_identical_compiled_input() {
        let timeline = compiled_timeline();
        let direct_prepared = prepare(&timeline);
        let mut direct = direct_prepared.context;
        let mut commands = NullCommandSource;

        let cpal_prepared = prepare(&timeline);
        let (_controller, mut shared) = headless(cpal_prepared, 2, 4, 2, 4, 8);
        let mut direct_output = Vec::new();
        let mut cpal_channel = Vec::new();
        let mut frame_count = 0usize;
        for block in [1usize, 17, 256, 512, 3, 96, 128] {
            let start = frame_count;
            frame_count += block;
            direct_output.resize(start + block, 0);
            direct.process_mono_frames(&mut direct_output[start..], &mut commands);
            let mut stereo = vec![0i16; block * 2];
            shared.process(&mut stereo);
            cpal_channel.extend(stereo.as_chunks::<2>().0.iter().map(|frame| frame[0]));
            assert_eq!(stereo.len(), block * 2);
        }
        assert_eq!(cpal_channel, direct_output);
        assert!(direct_output.iter().any(|sample| *sample != 0));
    }
}
