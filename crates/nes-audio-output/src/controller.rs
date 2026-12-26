//! CPAL-backed playback controller with bounded RT handoff.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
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
    AudioOutputConfig, AudioOutputError, DeviceErrorCode, MAX_CALLBACK_FRAMES, choose_config,
};

struct PendingReplacement {
    generation: u64,
    identity: TimelineIdentity,
    context: Box<dyn EngineContext>,
    cancelled: bool,
}

struct ControllerShared {
    active: Box<dyn EngineContext>,
    converter: DeviceFormatConverter,
    commands: rtrb::Consumer<TransportCommand>,
    replacements: rtrb::Consumer<PendingReplacement>,
    retirements: rtrb::Producer<Box<dyn EngineContext>>,
    events: rtrb::Producer<EngineEvent>,
    position: Arc<AtomicU64>,
    installed_generation: Arc<AtomicU64>,
    cancelled_generation: Arc<AtomicU64>,
    deferred_retirement: Option<Box<dyn EngineContext>>,
    pending_install: Option<PendingReplacement>,
}

impl ControllerShared {
    fn process<T: OutputSample>(&mut self, output: &mut [T]) {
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

/// CPAL-backed controller sharing the GUI `PlaybackController` contract.
pub struct CpalPlaybackController {
    _stream: Mutex<cpal::Stream>,
    format: NegotiatedAudioFormat,
    commands: Mutex<rtrb::Producer<TransportCommand>>,
    replacements: Mutex<rtrb::Producer<PendingReplacement>>,
    retirements: Mutex<rtrb::Consumer<Box<dyn EngineContext>>>,
    events: Mutex<rtrb::Consumer<EngineEvent>>,
    control_events: Mutex<VecDeque<EngineEvent>>,
    position: Arc<AtomicU64>,
    installed_generation: Arc<AtomicU64>,
    cancelled_generation: Arc<AtomicU64>,
    current_generation: AtomicU64,
    identity: Mutex<Option<TimelineIdentity>>,
    pending: Mutex<Option<(u64, TimelineIdentity)>>,
    transport: AtomicU8,
    device_error: Arc<AtomicU8>,
}

impl CpalPlaybackController {
    /// Open the selected/default device and start playback.
    pub fn start<F: EngineContextFactory>(
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<Self, AudioOutputError> {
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
        let (command_tx, command_rx) = rtrb::RingBuffer::new(64);
        let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(4);
        let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(4);
        let (event_tx, event_rx) = rtrb::RingBuffer::new(64);
        let position = Arc::new(AtomicU64::new(0));
        let installed_generation = Arc::new(AtomicU64::new(0));
        let cancelled_generation = Arc::new(AtomicU64::new(u64::MAX));
        let device_error = Arc::new(AtomicU8::new(0));
        let error_flag = device_error.clone();
        let err_fn = move |_error| {
            #[cfg(all(test, feature = "callback-probe"))]
            crate::probe::record_error(&_error);
            error_flag.store(DeviceErrorCode::StreamError as u8, Ordering::Relaxed);
        };
        let shared = ControllerShared {
            active: prepared.context,
            converter: DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, negotiated.channels),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: position.clone(),
            installed_generation: installed_generation.clone(),
            cancelled_generation: cancelled_generation.clone(),
            deferred_retirement: None,
            pending_install: None,
        };
        let stream = match sample_format {
            cpal::SampleFormat::I16 => {
                build_controller_stream::<i16>(&device, &stream_config, shared, err_fn)?
            }
            cpal::SampleFormat::U16 => {
                build_controller_stream::<u16>(&device, &stream_config, shared, err_fn)?
            }
            cpal::SampleFormat::F32 => {
                build_controller_stream::<f32>(&device, &stream_config, shared, err_fn)?
            }
            _ => return Err(AudioOutputError::UnsupportedSampleFormat),
        };
        stream
            .play()
            .map_err(|error| AudioOutputError::BuildStream(error.to_string()))?;
        Ok(Self {
            _stream: Mutex::new(stream),
            format: negotiated,
            commands: Mutex::new(command_tx),
            replacements: Mutex::new(replacement_tx),
            retirements: Mutex::new(retirement_rx),
            events: Mutex::new(event_rx),
            control_events: Mutex::new(VecDeque::new()),
            position,
            installed_generation,
            cancelled_generation,
            current_generation: AtomicU64::new(0),
            identity: Mutex::new(Some(identity)),
            pending: Mutex::new(None),
            transport: AtomicU8::new(transport_code(TransportState::Playing)),
            device_error,
        })
    }

    /// Negotiated device format.
    pub fn negotiated_format(&self) -> NegotiatedAudioFormat {
        self.format
    }

    /// Last device error, when reported.
    pub fn device_error(&self) -> Option<DeviceErrorCode> {
        match self.device_error.load(Ordering::Relaxed) {
            value if value == DeviceErrorCode::StreamError as u8 => {
                Some(DeviceErrorCode::StreamError)
            }
            _ => None,
        }
    }

    fn reclaim(&self) {
        if let Ok(mut retirements) = self.retirements.lock() {
            while retirements.pop().is_ok() {}
        }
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
        commands
            .push(engine_command)
            .map_err(|_| SubmitError::Full)?;
        self.transport
            .store(transport_code(transport), Ordering::Relaxed);
        Ok(())
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        if self
            .pending
            .lock()
            .map_err(|_| ReserveError::Busy)?
            .is_some()
        {
            return Err(ReserveError::Busy);
        }
        let generation = self.current_generation.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(ReplacementPermit::new(generation))
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        let Ok(mut pending) = self.pending.lock() else {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::Closed,
                replacement,
                permit,
            });
        };
        if pending.is_some()
            || permit.generation() != self.current_generation.load(Ordering::Relaxed)
        {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::StalePermit,
                replacement,
                permit,
            });
        }
        let PreparedRealtimeContext { identity, context } = replacement;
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
                kind: ReplaceErrorKind::StalePermit,
                replacement: PreparedRealtimeContext {
                    identity,
                    context: returned.context,
                },
                permit,
            });
        }
        *pending = Some((permit.generation(), identity));
        if let Ok(mut installed) = self.identity.lock() {
            *installed = Some(identity);
        }
        Ok(())
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        let Ok(mut pending) = self.pending.lock() else {
            return CancelOutcome::NotPending;
        };
        match pending.take() {
            Some((generation, pending_identity)) if pending_identity == *identity => {
                self.cancelled_generation
                    .store(generation, Ordering::Relaxed);
                if let Ok(mut events) = self.control_events.lock() {
                    events.push_back(EngineEvent::SnapshotCancelled(*identity));
                }
                CancelOutcome::CancellationRequested
            }
            Some(other) => {
                *pending = Some(other);
                CancelOutcome::NotPending
            }
            None => CancelOutcome::NotPending,
        }
    }

    fn latest_state(&self) -> PlaybackUiState {
        self.reclaim();
        let generation = self.installed_generation.load(Ordering::Relaxed);
        PlaybackUiState {
            transport: self.read_transport(),
            position_cycle: self.position.load(Ordering::Relaxed),
            generation,
            identity: self.identity.lock().ok().and_then(|identity| *identity),
        }
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        self.reclaim();
        let mut drained = 0;
        if let Ok(mut control) = self.control_events.lock() {
            while drained < 64 {
                let Some(event) = control.pop_front() else {
                    break;
                };
                output.push(event);
                drained += 1;
            }
        }
        let Ok(mut events) = self.events.lock() else {
            return EventDrain {
                drained,
                remaining: 0,
            };
        };
        while drained < 64 {
            let Ok(event) = events.pop() else {
                break;
            };
            output.push(event);
            drained += 1;
        }
        EventDrain {
            drained,
            remaining: if events.is_empty() { 0 } else { events.slots() },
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

fn build_controller_stream<T: cpal::SizedSample + OutputSample + 'static>(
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
                #[cfg(all(test, feature = "callback-probe"))]
                {
                    let latency_ns = _info
                        .timestamp()
                        .playback
                        .saturating_duration_since(_info.timestamp().callback)
                        .as_nanos()
                        .min(u128::from(u64::MAX)) as u64;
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
    use std::sync::atomic::{AtomicU64, Ordering};

    use nes_engine::{CommandSource, EngineContext, EngineEvent, TimelineIdentity};
    use nes_hardware::Region;

    use super::{ControllerShared, PendingReplacement};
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

    #[test]
    fn replacement_swaps_context_and_returns_old_to_reclamation() {
        let (_command_tx, command_rx) = rtrb::RingBuffer::new(8);
        let (mut replacement_tx, replacement_rx) = rtrb::RingBuffer::new(2);
        let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(2);
        let (event_tx, event_rx) = rtrb::RingBuffer::new(4);
        let position = Arc::new(AtomicU64::new(0));
        let installed = Arc::new(AtomicU64::new(0));
        let cancelled = Arc::new(AtomicU64::new(u64::MAX));
        let mut shared = ControllerShared {
            active: Box::new(FixedContext(1)),
            converter: DeviceFormatConverter::new(8, 1),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: position.clone(),
            installed_generation: installed.clone(),
            cancelled_generation: cancelled.clone(),
            deferred_retirement: None,
            pending_install: None,
        };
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
        assert_eq!(installed.load(Ordering::Relaxed), 1);
        assert_eq!(position.load(Ordering::Relaxed), 123);
        let mut retirement_rx = retirement_rx;
        assert!(retirement_rx.pop().is_ok());
        let mut events = event_rx;
        assert!(matches!(
            events.pop(),
            Ok(EngineEvent::SnapshotInstalled(_))
        ));
    }

    #[test]
    fn cancelled_replacement_is_retired_without_swapping() {
        let (_command_tx, command_rx) = rtrb::RingBuffer::new(8);
        let (mut replacement_tx, replacement_rx) = rtrb::RingBuffer::new(2);
        let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(2);
        let (event_tx, _event_rx) = rtrb::RingBuffer::new(4);
        let cancelled = Arc::new(AtomicU64::new(1));
        let mut shared = ControllerShared {
            active: Box::new(FixedContext(1)),
            converter: DeviceFormatConverter::new(8, 1),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: Arc::new(AtomicU64::new(0)),
            installed_generation: Arc::new(AtomicU64::new(0)),
            cancelled_generation: cancelled,
            deferred_retirement: None,
            pending_install: None,
        };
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
        let mut retirement_rx = retirement_rx;
        assert!(retirement_rx.pop().is_ok());
        assert!(retirement_rx.pop().is_err());
    }
}

#[cfg(test)]
mod retirement_tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    use nes_engine::{CommandSource, EngineContext, TimelineIdentity};
    use nes_hardware::Region;

    use super::{ControllerShared, PendingReplacement};
    use crate::DeviceFormatConverter;

    struct Fixed(i16);
    impl EngineContext for Fixed {
        fn process_mono_frames(&mut self, output: &mut [i16], _commands: &mut dyn CommandSource) {
            output.fill(self.0);
        }
    }

    #[test]
    fn retirement_overflow_defers_drop_until_control_reclaims() {
        let (_command_tx, command_rx) = rtrb::RingBuffer::new(8);
        let (mut replacement_tx, replacement_rx) = rtrb::RingBuffer::new(2);
        let (mut retirement_tx, retirement_rx) = rtrb::RingBuffer::<Box<dyn EngineContext>>::new(1);
        let (event_tx, _event_rx) = rtrb::RingBuffer::new(4);
        retirement_tx.push(Box::new(Fixed(9))).unwrap();
        let mut shared = ControllerShared {
            active: Box::new(Fixed(1)),
            converter: DeviceFormatConverter::new(8, 1),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: Arc::new(AtomicU64::new(0)),
            installed_generation: Arc::new(AtomicU64::new(0)),
            cancelled_generation: Arc::new(AtomicU64::new(u64::MAX)),
            deferred_retirement: None,
            pending_install: None,
        };
        replacement_tx
            .push(PendingReplacement {
                generation: 1,
                identity: TimelineIdentity {
                    content_hash: [4; 32],
                    sample_rate: 48_000,
                    region: Region::Ntsc,
                },
                context: Box::new(Fixed(2)),
                cancelled: false,
            })
            .unwrap();
        let mut output = [0i16; 8];
        shared.process(&mut output);
        assert!(output.iter().all(|sample| *sample == 2));
        let mut retirement_rx = retirement_rx;
        assert!(retirement_rx.pop().is_ok());
        shared.process(&mut output);
        assert!(retirement_rx.pop().is_ok());
    }
}
