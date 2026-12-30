//! CPAL-backed playback controller with bounded RT handoff.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use nes_engine::{
    CancelOutcome, CommandQueue, CommandSource, EngineContext, EngineContextFactory, EngineEvent,
    EventDrain, MonitorSnapshot, PlaybackCommand, PlaybackController, PlaybackUiState,
    PreparedRealtimeContext, RealtimePrepareConfig, ReplaceError, ReplaceErrorKind,
    ReplacementPermit, ReserveError, SubmitError, Timeline, TimelineIdentity, TransportCommand,
    TransportState,
};

use crate::format::{
    AudioSampleFormat, DeviceFormatConverter, NegotiatedAudioFormat, OutputSample,
};
use crate::monitor::MonitorState;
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
    /// Monotonic cancelled-generation watermark: 0 means no cancellation yet;
    /// otherwise any pending generation <= watermark is cancelled. This keeps
    /// earlier cancellations effective when later ones arrive before the
    /// callback pops the earlier queued replacement.
    pub(crate) cancelled_through: Arc<AtomicU64>,
    pub(crate) last_latency_ns: Arc<AtomicU64>,
    /// Bounded callback-ring event drop counter (no allocation/locks in the
    /// callback). Control drains it into a `QueueOverflow` diagnostic.
    pub(crate) callback_event_drops: Arc<AtomicU32>,
    pub(crate) deferred_retirement: Option<Box<dyn EngineContext>>,
    pub(crate) pending_install: Option<PendingReplacement>,
    pub(crate) monitor: Arc<MonitorState>,
}

impl ControllerShared {
    pub(crate) fn process<T: OutputSample>(&mut self, output: &mut [T]) {
        self.flush_retirement();
        if self.pending_install.is_none()
            && let Ok(mut pending) = self.replacements.pop()
        {
            let watermark = self.cancelled_through.load(Ordering::Acquire);
            pending.cancelled = watermark != 0 && pending.generation <= watermark;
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
                // Capacity policy: the callback event ring is bounded (64); if
                // full, the new important event is dropped and counted here.
                // The latest installed identity remains observable via
                // latest_state(); control surfaces the drop as QueueOverflow.
                match self
                    .events
                    .push(EngineEvent::SnapshotInstalled(pending.identity))
                {
                    Ok(()) => {}
                    Err(rtrb::PushError::Full(_dropped)) => {
                        self.callback_event_drops.fetch_add(1, Ordering::Relaxed);
                    }
                }
                self.installed_generation
                    .store(pending.generation, Ordering::Release);
            }
        }
        let mut commands = RingCommandSource {
            consumer: &mut self.commands,
        };
        let monitor_accumulator = self.converter.render_into_with_commands_monitored(
            &mut *self.active,
            output,
            &mut commands,
        );
        self.position
            .store(self.active.position_cycle(), Ordering::Release);
        let generation = self.installed_generation.load(Ordering::Acquire);
        self.monitor.publish(
            generation,
            monitor_accumulator.post_mix_peak(),
            monitor_accumulator.post_mix_rms(),
            monitor_accumulator.channel_levels(),
        );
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
    cancelled_through: Arc<AtomicU64>,
    last_latency_ns: Arc<AtomicU64>,
    device_error_state: Arc<DeviceErrorState>,
    callback_event_drops: Arc<AtomicU32>,
    monitor: Arc<MonitorState>,
}

impl StartupAtomics {
    fn new() -> Self {
        Self {
            position: Arc::new(AtomicU64::new(0)),
            installed_generation: Arc::new(AtomicU64::new(0)),
            cancelled_through: Arc::new(AtomicU64::new(0)),
            last_latency_ns: Arc::new(AtomicU64::new(u64::MAX)),
            device_error_state: Arc::new(DeviceErrorState::new()),
            callback_event_drops: Arc::new(AtomicU32::new(0)),
            monitor: Arc::new(MonitorState::new()),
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

struct RecoveredFields {
    format: NegotiatedAudioFormat,
    command_tx: rtrb::Producer<TransportCommand>,
    replacement_tx: rtrb::Producer<PendingReplacement>,
    retirement_rx: rtrb::Consumer<Box<dyn EngineContext>>,
    event_rx: rtrb::Consumer<EngineEvent>,
    identity: TimelineIdentity,
}

struct FreshRings {
    command_tx: rtrb::Producer<TransportCommand>,
    replacement_tx: rtrb::Producer<PendingReplacement>,
    retirement_rx: rtrb::Consumer<Box<dyn EngineContext>>,
    event_rx: rtrb::Consumer<EngineEvent>,
}

fn fresh_rings() -> FreshRings {
    // Allocate fresh empty control-side rings. Their peers are dropped
    // immediately; closed/fail-safe control never submits through dead rings.
    let (command_tx, _command_rx) = rtrb::RingBuffer::new(64);
    let (replacement_tx, _replacement_rx) = rtrb::RingBuffer::new(4);
    let (_retirement_tx, retirement_rx) = rtrb::RingBuffer::new(4);
    let (_event_tx, event_rx) = rtrb::RingBuffer::new(64);
    FreshRings {
        command_tx,
        replacement_tx,
        retirement_rx,
        event_rx,
    }
}

fn default_negotiated_format() -> NegotiatedAudioFormat {
    NegotiatedAudioFormat {
        sample_rate: 0,
        channels: 0,
        sample_format: AudioSampleFormat::I16,
    }
}

struct ControlPlane {
    stream: Option<cpal::Stream>,
    format: NegotiatedAudioFormat,
    commands: rtrb::Producer<TransportCommand>,
    replacements: rtrb::Producer<PendingReplacement>,
    retirements: rtrb::Consumer<Box<dyn EngineContext>>,
    events: rtrb::Consumer<EngineEvent>,
    control_events: VecDeque<EngineEvent>,
    identity: Option<TimelineIdentity>,
    pending: Option<ControlPending>,
    closed: bool,
}

/// CPAL-backed controller sharing the GUI `PlaybackController` contract.
pub struct CpalPlaybackController {
    /// Single control-plane mutex: serializes all control methods and makes
    /// recovery field swaps atomic to concurrent control callers. The audio
    /// callback never acquires this mutex.
    control: Mutex<ControlPlane>,
    position: Arc<AtomicU64>,
    installed_generation: Arc<AtomicU64>,
    cancelled_through: Arc<AtomicU64>,
    last_latency_ns: Arc<AtomicU64>,
    device_error_state: Arc<DeviceErrorState>,
    reported_xruns: AtomicU64,
    reported_non_xrun_errors: AtomicU64,
    queue_overflow: AtomicU32,
    callback_event_drops: Arc<AtomicU32>,
    monitor: Arc<MonitorState>,
    current_generation: AtomicU64,
    transport: std::sync::atomic::AtomicU8,
    config: AudioOutputConfig,
}

/// Bound on control-side initial-command seeding iterations. Each iteration
/// drives at most one bounded callback's worth of pending-seek work (the
/// `TimelineContext` budget advances at most 262,144 CPU cycles or 512 replay
/// operations), so this bound covers >10 hours of NTSC audio plus dense
/// same-cycle timelines while guaranteeing a stalled/misbehaving custom context
/// cannot hang the control thread forever. Exhaustion returns a typed error.
const MAX_INITIAL_COMMAND_SEED_ITERATIONS: usize = 262_144;

/// Seed initial transport commands on the control thread before any callback
/// starts. Uses zero-length frames to drive the same bounded command/pending-seek
/// path to completion and returns the resulting acknowledged CPU cycle.
///
/// Fails with a typed [`AudioOutputError::BuildStream`] if a custom context
/// does not complete command/seek seeding within the deterministic iteration
/// bound. Legitimate bounded progress that applies multiple same-cycle replay
/// operations per callback is still counted per iteration and never
/// misclassified as stalled.
fn seed_initial_commands(
    context: &mut dyn EngineContext,
    commands: &[TransportCommand],
) -> Result<u64, AudioOutputError> {
    if commands.is_empty() {
        return Ok(context.position_cycle());
    }
    let mut queue = CommandQueue::new(commands.len().max(1));
    for command in commands {
        let _ = queue.push(*command);
    }
    // Control-side initial command seeding is only defined for Play/Pause and
    // ResetVoices recovery seeks. For ResetVoices, reaching the target position
    // is exact completion. A generic ReplayFromStart seek can reach the target
    // cycle while pending operations at that same cycle remain unapplied, and
    // the trait exposes no pending-seek query; reject it fail-closed instead of
    // risking an early stop. Production start/recovery uses Play or ResetVoices.
    let target = match commands.iter().rev().find_map(|command| match command {
        TransportCommand::Seek { cycle, policy } => Some((*cycle, *policy)),
        _ => None,
    }) {
        None => None,
        Some((cycle, nes_engine::SeekPolicy::ResetVoices)) => Some(cycle),
        Some((_, other)) => {
            return Err(AudioOutputError::BuildStream(format!(
                "initial command seeding does not support {other:?} seek policy (use ResetVoices or the synchronous public seek path)"
            )));
        }
    };
    let mut output: [i16; 0] = [];
    for iteration in 1..=MAX_INITIAL_COMMAND_SEED_ITERATIONS {
        context.process_mono_frames(&mut output, &mut queue);
        let commands_drained = queue.is_empty();
        let seek_complete = match target {
            Some(cycle) => context.position_cycle() >= cycle,
            None => true,
        };
        if commands_drained && seek_complete {
            return Ok(context.position_cycle());
        }
        if iteration == MAX_INITIAL_COMMAND_SEED_ITERATIONS {
            return Err(AudioOutputError::BuildStream(format!(
                "initial command seeding did not complete within {MAX_INITIAL_COMMAND_SEED_ITERATIONS} bounded iterations (position={}, target={target:?}, commands_pending={})",
                context.position_cycle(),
                !queue.is_empty(),
            )));
        }
    }
    unreachable!("bounded initial-command seeding loop always returns")
}

/// Prepare a realtime context and pre-apply its initial commands off-RT.
fn prepare_seeded_context<F: EngineContextFactory>(
    timeline: Box<Timeline>,
    factory: F,
    sample_rate: u32,
    initial_commands: &[TransportCommand],
) -> Result<(TimelineIdentity, Box<dyn EngineContext>, u64), AudioOutputError> {
    let prepared = factory.prepare(
        timeline,
        &RealtimePrepareConfig {
            sample_rate,
            loop_enabled: true,
            rendering_mode: nes_engine::RenderingMode::BandLimitedBox4,
        },
    )?;
    let identity = prepared.identity;
    let mut context = prepared.context;
    let seeded_position = seed_initial_commands(&mut *context, initial_commands)?;
    Ok((identity, context, seeded_position))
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
    // Initial transport/recovery commands are fully pre-applied off-RT; the
    // new callback ring starts empty so no Seek/Pause/Play runs in the callback.
    let (identity, context, seeded_position) =
        prepare_seeded_context(timeline, factory, negotiated.sample_rate, initial_commands)?;
    let (command_tx, command_rx) = rtrb::RingBuffer::new(64);
    let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(4);
    let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(4);
    let (event_tx, event_rx) = rtrb::RingBuffer::new(64);
    let error_state = atomics.device_error_state.clone();
    let err_fn = move |_error| {
        #[cfg(all(test, feature = "callback-probe"))]
        crate::probe::record_error(&_error);
        error_state.record(&_error);
    };
    let shared = ControllerShared {
        active: context,
        converter: DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, negotiated.channels),
        commands: command_rx,
        replacements: replacement_rx,
        retirements: retirement_tx,
        events: event_tx,
        position: atomics.position.clone(),
        installed_generation: atomics.installed_generation.clone(),
        cancelled_through: atomics.cancelled_through.clone(),
        last_latency_ns: atomics.last_latency_ns.clone(),
        callback_event_drops: atomics.callback_event_drops.clone(),
        deferred_retirement: None,
        pending_install: None,
        monitor: atomics.monitor.clone(),
    };
    let stream = build_controller_stream(&device, &stream_config, sample_format, shared, err_fn)?;
    // Seed the shared position only after the stream object is ready; the stream
    // is not played until the caller swaps/installs it.
    atomics.position.store(seeded_position, Ordering::Release);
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

type RealtimeOpener<F> = fn(
    &AudioOutputConfig,
    Box<Timeline>,
    F,
    StartupAtomics,
    &[TransportCommand],
) -> Result<StartedController, AudioOutputError>;

impl CpalPlaybackController {
    /// Open the selected/default device and start playback.
    pub fn start<F: EngineContextFactory>(
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<Self, AudioOutputError> {
        Self::start_with_opener(config, timeline, factory, open_started::<F>)
    }

    fn start_with_opener<F: EngineContextFactory>(
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
        open: RealtimeOpener<F>,
    ) -> Result<Self, AudioOutputError> {
        let atomics = StartupAtomics::new();
        let started = open(
            config,
            timeline,
            factory,
            atomics.clone(),
            &[TransportCommand::Play],
        )?;
        let StartedController {
            stream,
            format,
            command_tx,
            replacement_tx,
            retirement_rx,
            event_rx,
            identity,
        } = started;
        stream
            .play()
            .map_err(|error| AudioOutputError::BuildStream(error.to_string()))?;
        let control = ControlPlane {
            stream: Some(stream),
            format,
            commands: command_tx,
            replacements: replacement_tx,
            retirements: retirement_rx,
            events: event_rx,
            control_events: VecDeque::new(),
            identity: Some(identity),
            pending: None,
            closed: false,
        };
        Ok(Self {
            control: Mutex::new(control),
            position: atomics.position,
            installed_generation: atomics.installed_generation,
            cancelled_through: atomics.cancelled_through,
            last_latency_ns: atomics.last_latency_ns,
            device_error_state: atomics.device_error_state,
            reported_xruns: AtomicU64::new(0),
            reported_non_xrun_errors: AtomicU64::new(0),
            queue_overflow: AtomicU32::new(0),
            callback_event_drops: atomics.callback_event_drops,
            monitor: atomics.monitor,
            current_generation: AtomicU64::new(0),
            transport: std::sync::atomic::AtomicU8::new(transport_code(TransportState::Playing)),
            config: config.clone(),
        })
    }

    /// Stop/drop the old stream and reclaim/preserve control-side state before
    /// opening the replacement stream. Returns the final acknowledged position.
    fn detach_for_recovery(&self, control: &mut ControlPlane) -> u64 {
        // (1) Stop and drop the old stream first so no more callbacks can run.
        let old_stream = control.stream.take();
        drop(old_stream);
        // Retire the old monitor observation and advance the stream epoch.
        self.monitor.invalidate_and_clear();
        // (2) Read the final position after callbacks have stopped.
        let last_position = self.position.load(Ordering::Acquire);
        // (3) Reclaim old retirements on this control thread.
        while let Ok(retired) = control.retirements.pop() {
            drop(retired);
        }
        // Preserve old callback events for later control-thread draining.
        while let Ok(event) = control.events.pop() {
            control.control_events.push_back(event);
        }
        // Reclaim/describe any pending replacement before clearing pending.
        if let Some(pending) = control.pending.take() {
            match pending {
                ControlPending::Reserved(_) => {}
                ControlPending::Queued {
                    generation,
                    identity,
                } => {
                    let installed = self.installed_generation.load(Ordering::Acquire);
                    if installed >= generation {
                        control.identity = Some(identity);
                    } else {
                        control
                            .control_events
                            .push_back(EngineEvent::SnapshotCancelled(identity));
                    }
                }
            }
        }
        // Replace dead rings with fresh empty ones, dropping old queued
        // commands/replacement contexts on the control thread.
        let fresh = fresh_rings();
        let old_commands = std::mem::replace(&mut control.commands, fresh.command_tx);
        drop(old_commands);
        let old_replacements = std::mem::replace(&mut control.replacements, fresh.replacement_tx);
        drop(old_replacements);
        let old_retirements = std::mem::replace(&mut control.retirements, fresh.retirement_rx);
        drop(old_retirements);
        let old_events = std::mem::replace(&mut control.events, fresh.event_rx);
        drop(old_events);
        // Per-stream latency is no longer meaningful without an active stream.
        self.last_latency_ns.store(u64::MAX, Ordering::Relaxed);
        last_position
    }

    /// Atomically install replacement stream rings/state under the control-plane
    /// mutex. Resets per-stream stale latency/last-error state coherently.
    fn install_recovered_fields(&self, control: &mut ControlPlane, fields: RecoveredFields) {
        let old_commands = std::mem::replace(&mut control.commands, fields.command_tx);
        drop(old_commands);
        let old_replacements = std::mem::replace(&mut control.replacements, fields.replacement_tx);
        drop(old_replacements);
        let old_retirements = std::mem::replace(&mut control.retirements, fields.retirement_rx);
        drop(old_retirements);
        let old_events = std::mem::replace(&mut control.events, fields.event_rx);
        drop(old_events);
        control.format = fields.format;
        control.identity = Some(fields.identity);
        control.pending = None;
        control.closed = false;
        self.last_latency_ns.store(u64::MAX, Ordering::Relaxed);
        self.device_error_state.clear_last_error();
        self.transport
            .store(transport_code(TransportState::Paused), Ordering::Relaxed);
    }

    fn fail_closed(&self, control: &mut ControlPlane) {
        let old_stream = control.stream.take();
        drop(old_stream);
        self.monitor.invalidate_and_clear();
        control.pending = None;
        control.identity = None;
        control.format = default_negotiated_format();
        control.closed = true;
        self.last_latency_ns.store(u64::MAX, Ordering::Relaxed);
        self.transport
            .store(transport_code(TransportState::Stopped), Ordering::Relaxed);
    }

    /// Rebuild the output stream on the control thread after device loss.
    ///
    /// Serialized with all controller control methods. Stops/drops the old
    /// stream first, captures the final acknowledged cycle, reclaims old
    /// ownership/events, pre-applies the deterministic `ResetVoices` seek and
    /// Pause off-RT, swaps state atomically, and only then plays the new stream.
    /// This method is host/device dependent; deterministic state-transition
    /// tests cover the control-plane helpers and failure path.
    pub fn recover_device<F: EngineContextFactory>(
        &self,
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<(), AudioOutputError> {
        self.recover_device_with(config, timeline, factory, open_started::<F>)
    }

    fn recover_device_with<F: EngineContextFactory>(
        &self,
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
        open: RealtimeOpener<F>,
    ) -> Result<(), AudioOutputError> {
        let mut control = match self.control.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                // Explicitly stop/drop the old stream even when control state is
                // poisoned, then fail closed instead of skipping cleanup.
                let mut guard = poisoned.into_inner();
                let old_stream = guard.stream.take();
                drop(old_stream);
                self.monitor.invalidate_and_clear();
                guard.pending = None;
                guard.identity = None;
                guard.format = default_negotiated_format();
                guard.closed = true;
                self.last_latency_ns.store(u64::MAX, Ordering::Relaxed);
                self.transport
                    .store(transport_code(TransportState::Stopped), Ordering::Relaxed);
                drop(guard);
                return Err(AudioOutputError::Device(
                    "controller control state is poisoned".to_owned(),
                ));
            }
        };
        let last_position = self.detach_for_recovery(&mut control);
        let atomics = StartupAtomics {
            position: self.position.clone(),
            installed_generation: self.installed_generation.clone(),
            cancelled_through: self.cancelled_through.clone(),
            last_latency_ns: self.last_latency_ns.clone(),
            device_error_state: self.device_error_state.clone(),
            callback_event_drops: self.callback_event_drops.clone(),
            monitor: self.monitor.clone(),
        };
        let started = match open(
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
        ) {
            Ok(started) => started,
            Err(error) => {
                self.fail_closed(&mut control);
                return Err(error);
            }
        };
        let StartedController {
            stream,
            format,
            command_tx,
            replacement_tx,
            retirement_rx,
            event_rx,
            identity,
        } = started;
        self.install_recovered_fields(
            &mut control,
            RecoveredFields {
                format,
                command_tx,
                replacement_tx,
                retirement_rx,
                event_rx,
                identity,
            },
        );
        control.stream = Some(stream);
        // (6) Play the new stream only after the complete swap is visible.
        let play_result = match control.stream.as_ref() {
            Some(stream) => stream
                .play()
                .map_err(|error| AudioOutputError::BuildStream(error.to_string())),
            None => unreachable!("recovered stream was just installed"),
        };
        if let Err(error) = play_result {
            self.fail_closed(&mut control);
            return Err(error);
        }
        Ok(())
    }

    /// Negotiated device format.
    pub fn negotiated_format(&self) -> NegotiatedAudioFormat {
        self.control
            .lock()
            .map(|control| control.format)
            .unwrap_or_else(|_| default_negotiated_format())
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

    /// Number of bounded-queue drops since the last event drain: transport
    /// commands rejected because the command ring was full plus callback-ring
    /// events dropped because the event ring was full.
    pub fn queue_overflow_count(&self) -> u32 {
        self.queue_overflow
            .load(Ordering::Relaxed)
            .saturating_add(self.callback_event_drops.load(Ordering::Relaxed))
    }

    /// Configured device selection retained by this controller.
    pub fn config(&self) -> &AudioOutputConfig {
        &self.config
    }
}

fn reclaim_control(control: &mut ControlPlane) {
    while let Ok(retired) = control.retirements.pop() {
        drop(retired);
    }
}

fn reconcile_control_pending(control: &mut ControlPlane, installed_generation: u64) {
    if let Some(ControlPending::Queued {
        generation,
        identity,
    }) = control.pending
        && installed_generation >= generation
    {
        control.identity = Some(identity);
        control.pending = None;
    }
}

impl PlaybackController for CpalPlaybackController {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
        let mut control = self.control.lock().map_err(|_| SubmitError::Closed)?;
        if control.closed {
            return Err(SubmitError::Closed);
        }
        let transport = match command {
            PlaybackCommand::Play => TransportState::Playing,
            PlaybackCommand::Pause => TransportState::Paused,
            PlaybackCommand::Stop => TransportState::Stopped,
            PlaybackCommand::Seek { .. } => self.read_transport(),
            PlaybackCommand::SetLoop { .. } => self.read_transport(),
            PlaybackCommand::PreviewNote(_) | PlaybackCommand::PreviewStop(_) => {
                self.read_transport()
            }
            PlaybackCommand::PanicSilence => TransportState::Paused,
            _ => self.read_transport(),
        };
        let engine_command = match command {
            PlaybackCommand::Play => TransportCommand::Play,
            PlaybackCommand::Pause => TransportCommand::Pause,
            PlaybackCommand::Stop => TransportCommand::Stop,
            PlaybackCommand::Seek { cycle, policy } => TransportCommand::Seek { cycle, policy },
            PlaybackCommand::SetLoop { enabled } => TransportCommand::SetLoop { enabled },
            PlaybackCommand::PreviewNote(command) => TransportCommand::PreviewNote(command),
            PlaybackCommand::PreviewStop(command) => TransportCommand::PreviewStop(command),
            PlaybackCommand::PanicSilence => TransportCommand::PanicSilence,
            _ => return Err(SubmitError::Unsupported),
        };
        if control.commands.push(engine_command).is_err() {
            self.queue_overflow.fetch_add(1, Ordering::Relaxed);
            return Err(SubmitError::Full);
        }
        self.transport
            .store(transport_code(transport), Ordering::Relaxed);
        Ok(())
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        let mut control = match self.control.lock() {
            Ok(control) => control,
            Err(_) => return Err(ReserveError::Busy),
        };
        // `ReserveError` has no Closed variant; Busy is the fail-closed result
        // when the control plane is poisoned or closed after failed recovery.
        if control.closed {
            return Err(ReserveError::Busy);
        }
        reconcile_control_pending(
            &mut control,
            self.installed_generation.load(Ordering::Acquire),
        );
        if control.pending.is_some() {
            return Err(ReserveError::Busy);
        }
        let generation = self.current_generation.fetch_add(1, Ordering::Relaxed) + 1;
        control.pending = Some(ControlPending::Reserved(generation));
        Ok(ReplacementPermit::new(generation))
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        let mut control = match self.control.lock() {
            Ok(control) => control,
            Err(_) => {
                let PreparedRealtimeContext { identity, context } = replacement;
                return Err(ReplaceError {
                    kind: ReplaceErrorKind::Closed,
                    replacement: PreparedRealtimeContext { identity, context },
                    permit,
                });
            }
        };
        let PreparedRealtimeContext { identity, context } = replacement;
        let make_error = |kind: ReplaceErrorKind, context, permit| ReplaceError {
            kind,
            replacement: PreparedRealtimeContext { identity, context },
            permit,
        };
        if control.closed {
            return Err(make_error(ReplaceErrorKind::Closed, context, permit));
        }
        reconcile_control_pending(
            &mut control,
            self.installed_generation.load(Ordering::Acquire),
        );
        match control.pending {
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
        if let Err(rtrb::PushError::Full(returned)) = control.replacements.push(pending_replacement)
        {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::QueueFull,
                replacement: PreparedRealtimeContext {
                    identity,
                    context: returned.context,
                },
                permit,
            });
        }
        control.pending = Some(ControlPending::Queued {
            generation: permit.generation(),
            identity,
        });
        Ok(())
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        let mut control = match self.control.lock() {
            Ok(control) => control,
            Err(_) => return CancelOutcome::NotPending,
        };
        if control.closed {
            return CancelOutcome::NotPending;
        }
        reconcile_control_pending(
            &mut control,
            self.installed_generation.load(Ordering::Acquire),
        );
        match control.pending.take() {
            Some(ControlPending::Reserved(generation)) => {
                self.cancelled_through
                    .fetch_max(generation, Ordering::AcqRel);
                control
                    .control_events
                    .push_back(EngineEvent::SnapshotCancelled(*identity));
                CancelOutcome::CancellationRequested
            }
            Some(ControlPending::Queued {
                generation,
                identity: queued,
            }) if queued == *identity => {
                self.cancelled_through
                    .fetch_max(generation, Ordering::AcqRel);
                control
                    .control_events
                    .push_back(EngineEvent::SnapshotCancelled(*identity));
                CancelOutcome::CancellationRequested
            }
            Some(other) => {
                control.pending = Some(other);
                CancelOutcome::NotPending
            }
            None => {
                if control.identity == Some(*identity) {
                    CancelOutcome::AlreadyInstalled
                } else {
                    CancelOutcome::NotPending
                }
            }
        }
    }

    fn latest_state(&self) -> PlaybackUiState {
        let mut control = match self.control.lock() {
            Ok(control) => control,
            Err(_) => {
                return PlaybackUiState {
                    transport: self.read_transport(),
                    position_cycle: self.position.load(Ordering::Relaxed),
                    generation: self.installed_generation.load(Ordering::Relaxed),
                    identity: None,
                };
            }
        };
        reconcile_control_pending(
            &mut control,
            self.installed_generation.load(Ordering::Acquire),
        );
        reclaim_control(&mut control);
        let generation = self.installed_generation.load(Ordering::Relaxed);
        PlaybackUiState {
            transport: self.read_transport(),
            position_cycle: self.position.load(Ordering::Relaxed),
            generation,
            identity: control.identity,
        }
    }

    fn latest_monitor(&self) -> Option<MonitorSnapshot> {
        let snapshot = self.monitor.read()?;
        let installed_generation = self.installed_generation.load(Ordering::Acquire);
        (snapshot.generation == installed_generation).then_some(snapshot)
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        let mut control = match self.control.lock() {
            Ok(control) => control,
            Err(_) => {
                return EventDrain {
                    drained: 0,
                    remaining: 0,
                };
            }
        };
        reclaim_control(&mut control);
        let mut drained = 0usize;
        let command_overflow = self.queue_overflow.swap(0, Ordering::Relaxed);
        let event_drops = self.callback_event_drops.swap(0, Ordering::Relaxed);
        let overflow = command_overflow.saturating_add(event_drops);
        if overflow > 0 {
            output.push(EngineEvent::QueueOverflow { dropped: overflow });
            drained += 1;
        }
        while drained < 64 {
            let Some(event) = control.control_events.pop_front() else {
                break;
            };
            output.push(event);
            drained += 1;
        }
        while drained < 64 {
            let Ok(event) = control.events.pop() else {
                break;
            };
            output.push(event);
            drained += 1;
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
        let remaining = control
            .control_events
            .len()
            .saturating_add(control.events.slots());
        EventDrain { drained, remaining }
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
#[path = "controller_c4_tests.rs"]
mod c4_tests;

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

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
            cancelled_through: Arc::new(AtomicU64::new(0)),
            last_latency_ns: Arc::new(AtomicU64::new(u64::MAX)),
            callback_event_drops: Arc::new(AtomicU32::new(0)),
            deferred_retirement: None,
            pending_install: None,
            monitor: Arc::new(crate::monitor::MonitorState::new()),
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
        shared.cancelled_through = Arc::new(AtomicU64::new(1));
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
        let cancelled_through = Arc::new(AtomicU64::new(0));
        let last_latency_ns = Arc::new(AtomicU64::new(u64::MAX));
        let device_error_state = Arc::new(DeviceErrorState::new());
        let callback_event_drops = Arc::new(AtomicU32::new(0));
        let monitor = Arc::new(crate::monitor::MonitorState::new());
        let shared = ControllerShared {
            active: active.context,
            converter: DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, channels),
            commands: command_rx,
            replacements: replacement_rx,
            retirements: retirement_tx,
            events: event_tx,
            position: position.clone(),
            installed_generation: installed_generation.clone(),
            cancelled_through: cancelled_through.clone(),
            last_latency_ns: last_latency_ns.clone(),
            callback_event_drops: callback_event_drops.clone(),
            deferred_retirement: None,
            pending_install: None,
            monitor: monitor.clone(),
        };
        let control = super::ControlPlane {
            stream: None,
            format: NegotiatedAudioFormat {
                sample_rate: initial_identity.sample_rate,
                channels,
                sample_format: AudioSampleFormat::I16,
            },
            commands: command_tx,
            replacements: replacement_tx,
            retirements: retirement_rx,
            events: event_rx,
            control_events: VecDeque::new(),
            identity: Some(initial_identity),
            pending: None,
            closed: false,
        };
        let controller = CpalPlaybackController {
            control: Mutex::new(control),
            position,
            installed_generation,
            cancelled_through,
            last_latency_ns,
            device_error_state,
            reported_xruns: AtomicU64::new(0),
            reported_non_xrun_errors: AtomicU64::new(0),
            queue_overflow: AtomicU32::new(0),
            callback_event_drops,
            monitor,
            current_generation: AtomicU64::new(0),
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
            .control
            .lock()
            .unwrap()
            .replacements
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
        crate::test_alloc::measure_clean("callback replacement/retirement path", || {
            for _ in 0..32 {
                shared.process(&mut output);
            }
        });
        assert_eq!(
            drops.load(Ordering::Relaxed),
            0,
            "replaced context must not be destroyed inside the callback"
        );
        assert!(shared.deferred_retirement.is_some());
        // Reclaim on the control side; the deferred context then drains off-RT.
        assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
        shared.process(&mut output);
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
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
