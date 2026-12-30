//! Headless playback orchestration for the GUI.
//!
//! This module connects the canonical Music Domain project to the production
//! `nes-engine` compiler and to a `nes-engine`/`nes-audio-output`
//! `PlaybackController`. It owns no musical data, performs no APU/register
//! emulation, and never renders audio on the GUI thread.
//!
//! Native playback opens the CPAL-backed controller on a worker thread; the
//! GUI polls for the result and submits bounded transport commands through the
//! shared `PlaybackController` contract. Deterministic tests inject a
//! `MockPlaybackController` or a custom [`DeviceOpener`] through the same
//! contract.
//!
//! The GUI-facing `request_compile`/`request_play` paths move compilation and
//! playback-context preparation to bounded background jobs; synchronous
//! `compile`/`play` remain deterministic control-thread APIs for tests.
//!
//! The driver profile is the existing clearly non-production Beta profile; no
//! production driver, strict-export parity, or physical-device recovery claim
//! is made here. `BandLimitedBox4` remains provisional.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::thread;

use nes_audio_output::{
    AudioOutputConfig, CpalPlaybackController, DeviceErrorCode, NegotiatedAudioFormat,
};
use nes_domain::{
    Diagnostic, DriverProfile, DriverResolutionError, InstrumentId, NoteValue, Project, SongId,
};
use nes_engine::{
    CompilationIdentity, CompilationRequest, CompileError, EffectExecutionRegistry,
    EngineContextFactory, EngineEvent, MockPlaybackController, MonitorSnapshot, PlaybackCommand,
    PlaybackController, PrepareError, PreparedRealtimeContext, PreviewError, PreviewStopCommand,
    RealtimePrepareConfig, RenderingMode, ReplaceErrorKind, ReserveError, SeekPolicy, SubmitError,
    Timeline, TimelineContextFactory, TimelineIdentity, TransportState, compile_song,
    preview_note_command,
};
use nes_hardware::{Channel, Region};

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::{EditorState, ProjectSnapshot};

/// Deterministic mock/injected preview sample rate used by tests.
pub const DEFAULT_MOCK_SAMPLE_RATE: u32 = 48_000;
/// GPU-free provisional rendering mode used by both offline and preview paths.
pub const PLAYBACK_RENDERING_MODE: RenderingMode = RenderingMode::BandLimitedBox4;

/// Summary of one successful production compilation for playback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileSummary {
    /// Project revision that was compiled.
    pub revision: u64,
    /// Source song identity.
    pub song: SongId,
    /// Hardware region selected from project hardware.
    pub region: Region,
    /// Full compiled duration in CPU cycles.
    pub duration_cycles: u64,
    /// Selected loop range `[start, end)`, when present.
    pub loop_range: Option<(u64, u64)>,
    /// Number of operations in the immutable timeline.
    pub operation_count: usize,
    /// Compiler/effect/driver/timeline identity.
    pub identity: CompilationIdentity,
    /// Non-fatal compiler diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// Bounded compiled-timeline operation density over 64 cycle buckets.
    pub activity_bins: [u16; 64],
}

/// User-facing asynchronous playback notification for diagnostics/status UI.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlaybackNotification {
    /// Background compilation succeeded.
    Compiled {
        /// Compiled summary.
        summary: Box<CompileSummary>,
    },
    /// Background compilation failed; project/session preserved.
    CompileFailed {
        /// Failure message.
        message: String,
    },
    /// Background playback/device operation failed.
    PlaybackFailed {
        /// Failure message.
        message: String,
    },
    /// Device failed fatally and recovery data was preserved.
    DeviceFaulted {
        /// Fault message.
        message: String,
        /// Last acknowledged cycle preserved for explicit recovery.
        position: u64,
    },
    /// Explicit device recovery was confirmed by the backend.
    DeviceRecovered {
        /// Resumed cycle.
        position: u64,
    },
    /// Explicit device recovery failed and may be retried.
    RecoveryFailed {
        /// Failure message.
        message: String,
    },
}

/// Failure from a playback orchestration operation.
#[derive(Debug)]
#[non_exhaustive]
pub enum PlaybackError {
    /// No project is open in the editor.
    NoProject,
    /// The active project has no selectable song.
    NoSong,
    /// The active project's selected driver has no injected profile.
    DriverUnavailable(DriverResolutionError),
    /// The production compiler rejected the project.
    Compile(CompileError),
    /// Audio-context preparation failed offline.
    Prepare(PrepareError),
    /// The controller could not reserve a replacement slot.
    Reserve(ReserveError),
    /// The controller rejected the prepared snapshot.
    Replace(ReplaceErrorKind),
    /// A bounded controller command was rejected.
    Submit(SubmitError),
    /// Direct-APU preview encoding was rejected by the engine.
    Preview(PreviewError),
    /// No active audio controller exists for this operation.
    NoController,
    /// No compiled snapshot matches the current project/song.
    NoCompiledSnapshot,
    /// Device recovery is unavailable for the current backend/state.
    RecoveryUnavailable(String),
    /// A device recovery operation is already in progress.
    RecoveryInProgress,
    /// A bounded background worker could not be started.
    Worker(String),
}

impl fmt::Display for PlaybackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => formatter.write_str("no project is open"),
            Self::NoSong => formatter.write_str("the project has no song to play"),
            Self::DriverUnavailable(error) => write!(formatter, "driver unavailable: {error}"),
            Self::Compile(error) => write!(formatter, "compilation failed: {error}"),
            Self::Prepare(error) => write!(formatter, "audio preparation failed: {error}"),
            Self::Reserve(error) => write!(formatter, "snapshot replacement unavailable: {error}"),
            Self::Replace(kind) => write!(formatter, "snapshot replacement rejected: {kind:?}"),
            Self::Submit(error) => write!(formatter, "transport command failed: {error}"),
            Self::Preview(error) => write!(formatter, "note preview failed: {error}"),
            Self::NoController => formatter.write_str("no active audio controller"),
            Self::NoCompiledSnapshot => {
                formatter.write_str("no current compiled snapshot; compile before recovering")
            }
            Self::RecoveryUnavailable(message) => {
                write!(formatter, "audio device recovery unavailable: {message}")
            }
            Self::RecoveryInProgress => formatter.write_str("audio device recovery is in progress"),
            Self::Worker(message) => write!(formatter, "background worker failed: {message}"),
        }
    }
}

impl std::error::Error for PlaybackError {}

/// Device recovery seam implemented by backends that can rebuild a lost output
/// stream. The manager calls this on a background worker and never treats it as
/// successful until it returns `Ok(())`.
pub trait DeviceRecovery: Send + Sync {
    /// Rebuild the backend stream and position it at `resume_cycle` (paused).
    fn recover(
        &self,
        timeline: Timeline,
        resume_cycle: u64,
        loop_enabled: bool,
    ) -> Result<(), String>;
}

/// Handle returned by [`DeviceOpener`] and used as an installed controller.
pub struct DeviceHandle {
    /// Shared controller contract.
    pub controller: Arc<dyn PlaybackController>,
    /// Optional recovery capability retained after a device fault.
    pub recovery: Option<Arc<dyn DeviceRecovery>>,
    /// Negotiated/assumed canonical sample rate for prepared contexts.
    pub sample_rate: u32,
    /// Negotiated format, when a native device was opened.
    pub format: Option<NegotiatedAudioFormat>,
    /// Human-readable backend label.
    pub label: &'static str,
    /// Native CPAL controller handle for metrics, when applicable.
    pub cpal: Option<Arc<CpalPlaybackController>>,
    /// Whether dropping this handle may perform blocking host teardown and
    /// therefore must run on a worker thread.
    pub needs_worker_teardown: bool,
}

impl DeviceHandle {
    /// Construct a non-native handle (mock/test seams).
    pub fn mock(
        controller: Arc<dyn PlaybackController>,
        sample_rate: u32,
        label: &'static str,
    ) -> Self {
        Self {
            controller,
            recovery: None,
            sample_rate: sample_rate.max(1),
            format: None,
            label,
            cpal: None,
            needs_worker_teardown: false,
        }
    }
}

/// Injectable device-open seam. The default implementation opens CPAL; tests
/// inject scripted/blocking/failing openers.
pub trait DeviceOpener: Send + Sync + 'static {
    /// Open a device for `timeline`. Implementations run on a worker thread.
    fn open(&self, timeline: Timeline, loop_enabled: bool) -> Result<DeviceHandle, String>;
}

/// Maximum bounded post-mix scope history points retained by the GUI.
pub const LIVE_MONITOR_SCOPE_BINS: usize = 64;

/// GUI-facing state of the live runtime audio monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveMonitorState {
    /// Coherent observation from the actual running audio callback for the
    /// current device generation and playing transport state.
    Live(MonitorSnapshot),
    /// No live runtime reading is displayed (stopped, paused, seeking,
    /// recovering, faulted, or no callback sample yet).
    Inactive {
        /// Human-readable reason shown by the monitor UI.
        reason: &'static str,
    },
    /// The installed controller/backend does not expose runtime audio
    /// monitoring (for example mock/test controllers).
    Unsupported {
        /// Human-readable reason shown by the monitor UI.
        reason: &'static str,
    },
}

#[derive(Debug, Clone)]
struct LiveScopeHistory {
    bins: [u16; LIVE_MONITOR_SCOPE_BINS],
    len: usize,
    initialized: bool,
    stream_epoch: u64,
    generation: u64,
    sequence: u64,
}

impl Default for LiveScopeHistory {
    fn default() -> Self {
        Self {
            bins: [0; LIVE_MONITOR_SCOPE_BINS],
            len: 0,
            initialized: false,
            stream_epoch: 0,
            generation: 0,
            sequence: 0,
        }
    }
}

impl LiveScopeHistory {
    fn clear(&mut self) {
        self.len = 0;
        self.initialized = false;
    }

    fn as_slice(&self) -> &[u16] {
        &self.bins[..self.len]
    }

    fn push_snapshot(&mut self, snapshot: MonitorSnapshot) {
        let stream_changed = !self.initialized
            || self.stream_epoch != snapshot.stream_epoch
            || self.generation != snapshot.generation
            || snapshot.sequence < self.sequence;
        if stream_changed {
            self.len = 0;
            self.initialized = true;
            self.stream_epoch = snapshot.stream_epoch;
            self.generation = snapshot.generation;
            self.sequence = snapshot.sequence;
            self.push_value(snapshot.post_mix_peak);
            return;
        }
        if snapshot.sequence != self.sequence {
            self.sequence = snapshot.sequence;
            self.push_value(snapshot.post_mix_peak);
        }
    }

    fn push_value(&mut self, value: u16) {
        if self.len >= LIVE_MONITOR_SCOPE_BINS {
            self.bins.copy_within(1.., 0);
            self.len = LIVE_MONITOR_SCOPE_BINS - 1;
        }
        self.bins[self.len] = value;
        self.len += 1;
    }
}

/// Public device lifecycle status shown to the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceStatus {
    /// No device is open and no fault is pending.
    Idle,
    /// A device open is running on a worker.
    Opening,
    /// A controller is installed and ready.
    Ready {
        /// Backend label.
        label: &'static str,
    },
    /// Explicit recovery is running on a worker.
    Recovering {
        /// Last acknowledged cycle being resumed.
        position: u64,
    },
    /// The device failed fatally.
    Faulted {
        /// Last acknowledged playback cycle preserved for recovery.
        position: u64,
        /// Whether an explicit backend recovery/retry path is available.
        recoverable: bool,
        /// Failure message.
        message: String,
    },
}

struct CpalDeviceOpener {
    config: AudioOutputConfig,
}

struct CpalRecovery {
    cpal: Arc<CpalPlaybackController>,
    config: AudioOutputConfig,
}

impl DeviceRecovery for CpalRecovery {
    fn recover(
        &self,
        timeline: Timeline,
        _resume_cycle: u64,
        _loop_enabled: bool,
    ) -> Result<(), String> {
        // CPAL captures the controller's final acknowledged position after it
        // stops the old stream, pre-applies a ResetVoices seek, and only starts
        // the replacement stream after the swap is complete.
        self.cpal
            .recover_device(&self.config, Box::new(timeline), TimelineContextFactory)
            .map_err(|error| error.to_string())
    }
}

impl DeviceOpener for CpalDeviceOpener {
    fn open(&self, timeline: Timeline, loop_enabled: bool) -> Result<DeviceHandle, String> {
        let cpal =
            CpalPlaybackController::start(&self.config, Box::new(timeline), TimelineContextFactory)
                .map_err(|error| error.to_string())?;
        let cpal = Arc::new(cpal);
        if !loop_enabled {
            // Narrow the initial loop window before GUI installation: the
            // existing CPAL start API prepares loop-enabled.
            let _ = cpal.submit(PlaybackCommand::SetLoop { enabled: false });
        }
        let format = cpal.negotiated_format();
        let controller: Arc<dyn PlaybackController> = cpal.clone();
        let recovery: Arc<dyn DeviceRecovery> = Arc::new(CpalRecovery {
            cpal: Arc::clone(&cpal),
            config: self.config.clone(),
        });
        Ok(DeviceHandle {
            controller,
            recovery: Some(recovery),
            sample_rate: format.sample_rate.max(1),
            format: Some(format),
            label: "CPAL",
            cpal: Some(cpal),
            needs_worker_teardown: true,
        })
    }
}

struct PendingOpen {
    generation: u64,
    revision: u64,
    song: SongId,
    timeline_hash: [u8; 32],
    loop_enabled: bool,
}

struct OpenJob {
    generation: u64,
    revision: u64,
    song: SongId,
    loop_enabled: bool,
    timeline: Timeline,
    opener: Arc<dyn DeviceOpener>,
}

struct OpenJobResult {
    generation: u64,
    revision: u64,
    song: SongId,
    outcome: Result<DeviceHandle, String>,
}

fn run_open_job(job: OpenJob) -> OpenJobResult {
    let outcome = job.opener.open(job.timeline, job.loop_enabled);
    OpenJobResult {
        generation: job.generation,
        revision: job.revision,
        song: job.song,
        outcome,
    }
}

struct RecoveryJob {
    generation: u64,
    revision: u64,
    song: SongId,
    resume_cycle: u64,
    loop_enabled: bool,
    timeline: Timeline,
    recovery: Arc<dyn DeviceRecovery>,
}

struct RecoveryJobResult {
    generation: u64,
    revision: u64,
    song: SongId,
    outcome: Result<(), String>,
}

fn run_recovery_job(job: RecoveryJob) -> RecoveryJobResult {
    let outcome = job
        .recovery
        .recover(job.timeline, job.resume_cycle, job.loop_enabled);
    RecoveryJobResult {
        generation: job.generation,
        revision: job.revision,
        song: job.song,
        outcome,
    }
}

struct PendingRecovery {
    generation: u64,
    revision: u64,
    song: SongId,
    was_playing: bool,
    resume_cycle: u64,
}

struct FaultedDevice {
    handle: Option<DeviceHandle>,
    position: u64,
    recoverable: bool,
    was_playing: bool,
    message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PrepareSpec {
    sample_rate: u32,
    loop_enabled: bool,
}

struct CompileJob {
    generation: u64,
    session_id: u64,
    revision: u64,
    song: SongId,
    project: Project,
    assets: BTreeMap<String, Vec<u8>>,
    driver: DriverProfile,
    prepare: Option<PrepareSpec>,
}

struct PrepareJob {
    generation: u64,
    session_id: u64,
    revision: u64,
    song: SongId,
    timeline_hash: [u8; 32],
    timeline: Timeline,
    spec: PrepareSpec,
}

enum PlaybackJob {
    Compile(Box<CompileJob>),
    Prepare(Box<PrepareJob>),
}

struct CompiledPayload {
    summary: CompileSummary,
    timeline: Timeline,
}

enum PlaybackJobResult {
    Compile {
        generation: u64,
        session_id: u64,
        revision: u64,
        song: SongId,
        prepared_spec: Option<PrepareSpec>,
        prepared: Option<Box<PreparedRealtimeContext>>,
        outcome: Result<Box<CompiledPayload>, PlaybackError>,
    },
    Prepare {
        generation: u64,
        session_id: u64,
        revision: u64,
        song: SongId,
        timeline_hash: [u8; 32],
        spec: PrepareSpec,
        outcome: Result<Box<PreparedRealtimeContext>, PlaybackError>,
    },
}

fn compile_payload(
    project: &Project,
    assets: &BTreeMap<String, Vec<u8>>,
    driver: &DriverProfile,
    song: SongId,
) -> Result<CompiledPayload, PlaybackError> {
    let registry = EffectExecutionRegistry::with_provisional_builtins();
    let compiled = compile_song(
        project,
        CompilationRequest::new(project, song, driver.clone()),
        &registry,
        assets,
    )
    .map_err(PlaybackError::Compile)?;
    let duration_cycles = compiled.duration_cycles();
    let timeline = compiled.timeline().clone();
    let mut activity_bins = [0_u16; 64];
    if duration_cycles > 0 {
        for operation in timeline.operations() {
            let raw =
                u128::from(operation.cpu_cycle).saturating_mul(64) / u128::from(duration_cycles);
            let index = usize::try_from(raw.min(63)).unwrap_or(63);
            activity_bins[index] = activity_bins[index].saturating_add(1);
        }
    }
    let summary = CompileSummary {
        revision: project.metadata.revision,
        song,
        region: compiled.region(),
        duration_cycles,
        loop_range: compiled.loop_range(),
        operation_count: timeline.operations().len(),
        identity: compiled.identity().clone(),
        diagnostics: compiled.diagnostics().to_vec(),
        activity_bins,
    };
    Ok(CompiledPayload { summary, timeline })
}

fn prepare_context(
    timeline: Timeline,
    spec: PrepareSpec,
) -> Result<PreparedRealtimeContext, PlaybackError> {
    TimelineContextFactory
        .prepare(
            Box::new(timeline),
            &RealtimePrepareConfig {
                sample_rate: spec.sample_rate,
                loop_enabled: spec.loop_enabled,
                rendering_mode: PLAYBACK_RENDERING_MODE,
            },
        )
        .map_err(PlaybackError::Prepare)
}

fn run_playback_job(job: PlaybackJob) -> PlaybackJobResult {
    match job {
        PlaybackJob::Compile(job) => {
            let job = *job;
            let outcome = compile_payload(&job.project, &job.assets, &job.driver, job.song);
            let prepared_spec = job.prepare;
            let prepared = match (&outcome, prepared_spec) {
                (Ok(payload), Some(spec)) => prepare_context(payload.timeline.clone(), spec)
                    .ok()
                    .map(Box::new),
                _ => None,
            };
            let outcome = outcome.map(Box::new);
            PlaybackJobResult::Compile {
                generation: job.generation,
                session_id: job.session_id,
                revision: job.revision,
                song: job.song,
                prepared_spec,
                prepared,
                outcome,
            }
        }
        PlaybackJob::Prepare(job) => {
            let job = *job;
            let outcome = prepare_context(job.timeline, job.spec).map(Box::new);
            PlaybackJobResult::Prepare {
                generation: job.generation,
                session_id: job.session_id,
                revision: job.revision,
                song: job.song,
                timeline_hash: job.timeline_hash,
                spec: job.spec,
                outcome,
            }
        }
    }
}

struct CompiledPlayback {
    summary: CompileSummary,
    timeline: Timeline,
}

struct PreparedSnapshot {
    identity: TimelineIdentity,
    sample_rate: u32,
    loop_enabled: bool,
    prepared: PreparedRealtimeContext,
}

#[derive(Debug, Clone, Copy)]
struct SeekAck {
    target: u64,
    started_from: u64,
    observed_change: bool,
}

struct PendingCompile {
    generation: u64,
    session_id: u64,
    revision: u64,
    song: SongId,
}

struct PendingPrepare {
    generation: u64,
    session_id: u64,
    revision: u64,
    song: SongId,
    timeline_hash: [u8; 32],
}

#[derive(Debug, Clone, Copy)]
struct AutoPlayRequest {
    session_id: u64,
    revision: u64,
    song: SongId,
}

/// GUI-owned playback coordinator.
pub struct PlaybackManager {
    opener: Arc<dyn DeviceOpener>,
    ready: Option<DeviceHandle>,
    faulted: Option<FaultedDevice>,
    stale_recovery_handle: Option<DeviceHandle>,
    open_slot: BackgroundSlot<OpenJob, OpenJobResult>,
    pending_open: Option<PendingOpen>,
    open_generation: u64,
    recovery_slot: BackgroundSlot<RecoveryJob, RecoveryJobResult>,
    pending_recovery: Option<PendingRecovery>,
    recovery_generation: u64,
    compile_slot: BackgroundSlot<PlaybackJob, PlaybackJobResult>,
    compile_generation: u64,
    pending_compile: Option<PendingCompile>,
    pending_prepare: Option<PendingPrepare>,
    prepared_snapshot: Option<PreparedSnapshot>,
    auto_play: Option<AutoPlayRequest>,
    compiled: Option<CompiledPlayback>,
    last_compile_error: Option<String>,
    last_compile_error_diagnostics: Vec<Diagnostic>,
    last_error: Option<String>,
    notice: Option<String>,
    transport: TransportState,
    position_cycle: u64,
    loop_enabled: bool,
    stopping: bool,
    seeking_to: Option<SeekAck>,
    generation: u64,
    installed_identity: Option<TimelineIdentity>,
    installed_timeline_hash: Option<[u8; 32]>,
    pending_replacement: Option<TimelineIdentity>,
    event_buffer: Vec<EngineEvent>,
    notifications: Vec<PlaybackNotification>,
    preview_active: BTreeMap<Channel, PreviewStopCommand>,
    /// Preview stops requested but not yet accepted by the bounded command
    /// ring. Entries remain counted as active/unconfirmed until delivery or
    /// controller teardown guarantees release.
    preview_pending_stops: BTreeMap<Channel, PreviewStopCommand>,
    preview_error: Option<String>,
    preview_note_submit_count: u64,
    preview_stop_submit_count: u64,
    configured_device: Option<String>,
    live_monitor_state: LiveMonitorState,
    live_scope: LiveScopeHistory,
    monitor_has_accepted: bool,
    monitor_stream_epoch: u64,
    monitor_generation: u64,
    monitor_last_sequence: u64,
    monitor_require_fresh: bool,
}

impl Default for PlaybackManager {
    fn default() -> Self {
        Self::with_config(AudioOutputConfig::default())
    }
}

impl Drop for PlaybackManager {
    fn drop(&mut self) {
        self.pending_open = None;
        self.open_slot.cancel_queued();
        self.recovery_slot.cancel_queued();
        self.compile_slot.cancel_queued();
        self.compile_generation = self.compile_generation.wrapping_add(1);
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        self.open_generation = self.open_generation.wrapping_add(1);
        if let Some(ready) = self.ready.take() {
            spawn_ready_teardown(ready);
        }
        if let Some(faulted) = self.faulted.take()
            && let Some(handle) = faulted.handle
        {
            spawn_ready_teardown(handle);
        }
        if let Some(handle) = self.stale_recovery_handle.take() {
            spawn_ready_teardown(handle);
        }
        self.preview_active.clear();
        self.preview_pending_stops.clear();
        self.preview_error = None;
    }
}

impl PlaybackManager {
    /// Create a manager that opens the default CPAL device on demand.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a manager with an explicit CPAL output configuration.
    pub fn with_config(config: AudioOutputConfig) -> Self {
        let configured_device = config.device.clone();
        let mut manager = Self::with_opener(Arc::new(CpalDeviceOpener { config }));
        manager.configured_device = configured_device;
        manager
    }

    /// Create a manager with an injected device opener.
    pub fn with_opener(opener: Arc<dyn DeviceOpener>) -> Self {
        Self {
            opener,
            ready: None,
            faulted: None,
            stale_recovery_handle: None,
            open_slot: BackgroundSlot::new(run_open_job, false),
            pending_open: None,
            open_generation: 0,
            recovery_slot: BackgroundSlot::new(run_recovery_job, false),
            pending_recovery: None,
            recovery_generation: 0,
            compile_slot: BackgroundSlot::new(run_playback_job, false),
            compile_generation: 0,
            pending_compile: None,
            pending_prepare: None,
            prepared_snapshot: None,
            auto_play: None,
            compiled: None,
            last_compile_error: None,
            last_compile_error_diagnostics: Vec::new(),
            last_error: None,
            notice: None,
            transport: TransportState::Stopped,
            position_cycle: 0,
            loop_enabled: true,
            stopping: false,
            seeking_to: None,
            generation: 0,
            installed_identity: None,
            installed_timeline_hash: None,
            pending_replacement: None,
            event_buffer: Vec::with_capacity(64),
            notifications: Vec::new(),
            preview_active: BTreeMap::new(),
            preview_pending_stops: BTreeMap::new(),
            preview_error: None,
            preview_note_submit_count: 0,
            preview_stop_submit_count: 0,
            configured_device: None,
            live_monitor_state: LiveMonitorState::Inactive {
                reason: "no audio device open",
            },
            live_scope: LiveScopeHistory::default(),
            monitor_has_accepted: false,
            monitor_stream_epoch: 0,
            monitor_generation: 0,
            monitor_last_sequence: 0,
            monitor_require_fresh: true,
        }
    }

    /// Create a manager backed by a pre-installed controller (mock/custom).
    pub fn with_controller<C>(controller: Arc<C>, sample_rate: u32, label: &'static str) -> Self
    where
        C: PlaybackController + 'static,
    {
        let controller: Arc<dyn PlaybackController> = controller;
        Self::with_device_handle(DeviceHandle::mock(controller, sample_rate, label))
    }

    /// Create a manager backed by an explicit device handle (tests/seams).
    pub fn with_device_handle(handle: DeviceHandle) -> Self {
        let mut manager = Self::with_opener(Arc::new(CpalDeviceOpener {
            config: AudioOutputConfig::default(),
        }));
        manager.ready = Some(handle);
        manager
    }

    /// Create a manager backed by the deterministic mock controller.
    pub fn with_mock_controller(controller: Arc<MockPlaybackController>, sample_rate: u32) -> Self {
        Self::with_controller(controller, sample_rate, "Mock")
    }

    /// Current compiled summary, if a compilation succeeded and was not invalidated.
    pub fn compile_summary(&self) -> Option<&CompileSummary> {
        self.compiled.as_ref().map(|compiled| &compiled.summary)
    }

    /// Immutable compiled timeline, useful for deterministic render checks.
    pub fn compiled_timeline(&self) -> Option<&Timeline> {
        self.compiled.as_ref().map(|compiled| &compiled.timeline)
    }

    /// Non-fatal diagnostics from the latest successful compilation.
    pub fn compile_diagnostics(&self) -> &[Diagnostic] {
        self.compiled
            .as_ref()
            .map(|compiled| compiled.summary.diagnostics.as_slice())
            .unwrap_or(&[])
    }

    /// Latest compilation failure message, cleared on successful compile/edit.
    pub fn last_compile_error(&self) -> Option<&str> {
        self.last_compile_error.as_deref()
    }

    /// Structured diagnostics carried by the latest compile failure, when any.
    pub fn last_compile_error_diagnostics(&self) -> &[Diagnostic] {
        &self.last_compile_error_diagnostics
    }

    /// Latest runtime/device/transport failure message.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Latest informational notice.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Last observed transport state.
    pub fn transport(&self) -> TransportState {
        self.transport
    }

    /// Last observed/requested absolute CPU cycle.
    pub fn position_cycle(&self) -> u64 {
        self.position_cycle
    }

    /// Whether loop playback is requested.
    pub fn loop_enabled(&self) -> bool {
        self.loop_enabled
    }

    /// Whether an audio device is currently being opened on a worker thread.
    pub fn is_opening_device(&self) -> bool {
        self.pending_open.is_some()
    }

    /// Whether a controller is currently installed (real or mock).
    pub fn has_controller(&self) -> bool {
        self.ready.is_some()
    }

    /// Whether a background compile/prepare is pending.
    pub fn is_compiling(&self) -> bool {
        self.pending_compile.is_some()
    }

    /// Whether playback-context preparation is pending.
    pub fn is_preparing(&self) -> bool {
        self.pending_prepare.is_some()
    }

    /// Whether explicit device recovery is in progress.
    pub fn is_recovering_device(&self) -> bool {
        self.pending_recovery.is_some()
    }

    /// Number of channels with an unconfirmed direct-APU preview (active or
    /// stop requested but not yet accepted by the controller).
    pub fn preview_active_channel_count(&self) -> usize {
        self.preview_active.len() + self.preview_pending_stops.len()
    }

    /// Channels with an unconfirmed direct-APU preview in deterministic order.
    pub fn preview_active_channels(&self) -> Vec<Channel> {
        let mut channels: Vec<Channel> = self
            .preview_active
            .keys()
            .chain(self.preview_pending_stops.keys())
            .copied()
            .collect();
        channels.sort_unstable();
        channels.dedup();
        channels
    }

    /// Number of preview channels whose stop request has not yet been accepted
    /// by the bounded controller command ring.
    pub fn preview_pending_stop_count(&self) -> usize {
        self.preview_pending_stops.len()
    }

    /// Channels waiting for PreviewStop delivery.
    pub fn preview_pending_stop_channels(&self) -> Vec<Channel> {
        self.preview_pending_stops.keys().copied().collect()
    }

    /// Whether any preview stop still needs delivery/retry.
    pub fn has_pending_preview_stops(&self) -> bool {
        !self.preview_pending_stops.is_empty()
    }

    /// Last direct-APU preview error, cleared by a successful preview operation.
    pub fn preview_error(&self) -> Option<&str> {
        self.preview_error.as_deref()
    }

    /// Number of preview note commands successfully submitted to the controller.
    pub fn preview_note_submit_count(&self) -> u64 {
        self.preview_note_submit_count
    }

    /// Number of preview stop commands successfully submitted to the controller.
    pub fn preview_stop_submit_count(&self) -> u64 {
        self.preview_stop_submit_count
    }

    /// Whether a fatal device fault is recorded and recoverable.
    pub fn can_recover_device(&self) -> bool {
        self.faulted
            .as_ref()
            .is_some_and(|faulted| faulted.recoverable && faulted.handle.is_some())
            && self.pending_recovery.is_none()
    }

    /// Last acknowledged position preserved by a device fault, if any.
    pub fn faulted_position(&self) -> Option<u64> {
        self.faulted.as_ref().map(|faulted| faulted.position)
    }

    /// Clear device lifecycle status for the GUI.
    pub fn device_status(&self) -> DeviceStatus {
        if let Some(pending) = &self.pending_recovery {
            return DeviceStatus::Recovering {
                position: pending.resume_cycle,
            };
        }
        if self.pending_open.is_some() {
            return DeviceStatus::Opening;
        }
        if let Some(faulted) = &self.faulted {
            return DeviceStatus::Faulted {
                position: faulted.position,
                recoverable: faulted.recoverable && faulted.handle.is_some(),
                message: faulted.message.clone(),
            };
        }
        if let Some(ready) = &self.ready {
            return DeviceStatus::Ready { label: ready.label };
        }
        DeviceStatus::Idle
    }

    /// Whether the UI should keep repainting.
    pub fn needs_repaint(&self) -> bool {
        self.pending_open.is_some()
            || self.pending_recovery.is_some()
            || self.pending_compile.is_some()
            || self.pending_prepare.is_some()
            || self.transport == TransportState::Playing
            || self.stopping
            || self.seeking_to.is_some()
            || !self.preview_pending_stops.is_empty()
    }

    /// Consume recent controller/device events and refresh cached UI state.
    pub fn poll(&mut self) {
        self.poll_open();
        self.poll_recovery();

        let Some(ready) = self.ready.as_ref() else {
            self.preview_active.clear();
            self.preview_pending_stops.clear();
            self.refresh_live_monitor();
            return;
        };
        let controller = Arc::clone(&ready.controller);
        self.event_buffer.clear();
        controller.try_drain_events(&mut self.event_buffer);
        let events = std::mem::take(&mut self.event_buffer);
        let mut device_fault = false;
        for event in &events {
            device_fault |= self.apply_event(event);
        }
        self.event_buffer = events;

        let state = controller.latest_state();
        self.generation = state.generation;
        self.installed_identity = state.identity;
        if self.installed_identity.is_some() && self.installed_identity == self.pending_replacement
        {
            self.pending_replacement = None;
        }
        if self.stopping {
            self.transport = TransportState::Stopped;
            self.position_cycle = 0;
            if state.transport == TransportState::Stopped && state.position_cycle == 0 {
                self.stopping = false;
            }
        } else {
            self.transport = state.transport;
            if let Some(mut seek) = self.seeking_to {
                if state.position_cycle != seek.started_from {
                    seek.observed_change = true;
                }
                let playing_advanced = state.transport == TransportState::Playing
                    && seek.observed_change
                    && state.position_cycle >= seek.target;
                let acknowledged = state.position_cycle == seek.target || playing_advanced;
                if acknowledged {
                    self.seeking_to = None;
                    self.position_cycle = state.position_cycle;
                } else {
                    self.seeking_to = Some(seek);
                    self.position_cycle = seek.target;
                }
            } else {
                self.position_cycle = state.position_cycle;
            }
        }

        let cpal_error = self
            .ready
            .as_ref()
            .and_then(|ready| ready.cpal.as_ref())
            .and_then(|cpal| cpal.device_error());
        if let Some(code) = cpal_error {
            match code {
                DeviceErrorCode::Xrun => {}
                fatal => {
                    self.last_error = Some(format!("audio device error: {fatal:?}"));
                    device_fault = true;
                }
            }
        }
        if device_fault {
            let fault_position = state.position_cycle;
            let was_playing = state.transport == TransportState::Playing;
            self.handle_device_fault(fault_position, was_playing);
        }
        self.refresh_live_monitor();
        self.retry_pending_preview_stops();
    }

    /// Poll device/controller state and then apply completed background
    /// compile/prepare results against the current editor session/revision.
    pub fn poll_for_editor(&mut self, editor: &EditorState) {
        self.poll();
        loop {
            match self.compile_slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if self.pending_compile.take().is_some() {
                        let error = PlaybackError::Worker(
                            "compilation worker terminated unexpectedly".to_owned(),
                        );
                        self.last_compile_error = Some(error.to_string());
                        self.auto_play = None;
                    }
                    if self.pending_prepare.take().is_some() {
                        let message =
                            "playback preparation worker terminated unexpectedly".to_owned();
                        self.last_error = Some(message);
                        self.auto_play = None;
                    }
                }
                SlotPoll::Ready(result) => self.handle_playback_result(result, editor),
            }
        }
        self.poll();
    }

    /// Compile the active project's selected song synchronously.
    pub fn compile(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<CompileSummary, PlaybackError> {
        self.poll();
        self.invalidate_playback_jobs();
        self.auto_play = None;
        match self.compile_inner(editor, song) {
            Ok((summary, timeline)) => {
                self.last_compile_error = None;
                self.last_error = None;
                self.notice = Some(format!(
                    "Compiled song #{} revision {} ({} cycles, {} operations{})",
                    summary.song.0,
                    summary.revision,
                    summary.duration_cycles,
                    summary.operation_count,
                    if summary.diagnostics.is_empty() {
                        String::new()
                    } else {
                        format!(", {} diagnostics", summary.diagnostics.len())
                    }
                ));
                let stale_pending_open = self.pending_open.as_ref().is_some_and(|pending| {
                    pending.revision != summary.revision || pending.song != summary.song
                });
                if stale_pending_open {
                    self.open_generation = self.open_generation.wrapping_add(1);
                    self.open_slot.cancel_queued();
                    self.pending_open = None;
                }
                self.compiled = Some(CompiledPlayback {
                    summary: summary.clone(),
                    timeline,
                });
                self.last_compile_error_diagnostics.clear();
                Ok(summary)
            }
            Err(error) => {
                self.handle_compile_failure(&error);
                Err(error)
            }
        }
    }

    /// Start or resume playback synchronously (deterministic test/control API).
    pub fn play(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<(), PlaybackError> {
        self.poll();
        self.invalidate_playback_jobs();
        self.auto_play = None;
        let Some(project) = editor.project() else {
            self.last_error = Some(PlaybackError::NoProject.to_string());
            return Err(PlaybackError::NoProject);
        };
        let song_id = song
            .or_else(|| project.songs.first().map(|song| song.id))
            .ok_or(PlaybackError::NoSong)?;
        let needs_compile = self.compiled.as_ref().is_none_or(|compiled| {
            compiled.summary.revision != project.metadata.revision
                || compiled.summary.song != song_id
        });
        if needs_compile {
            self.compile(editor, Some(song_id))?;
        }

        if let Some(pending) = self.pending_open.as_ref() {
            if pending.revision == project.metadata.revision && pending.song == song_id {
                return Ok(());
            }
            self.open_generation = self.open_generation.wrapping_add(1);
            self.open_slot.cancel_queued();
            self.pending_open = None;
        }

        if self.ready.is_none() {
            let timeline = self
                .compiled
                .as_ref()
                .expect("compile succeeded above")
                .timeline
                .clone();
            let hash = self
                .compiled
                .as_ref()
                .expect("compile succeeded above")
                .summary
                .identity
                .timeline_hash;
            self.begin_open(timeline, project.metadata.revision, song_id, hash);
            return Ok(());
        }

        let compiled_hash = self
            .compiled
            .as_ref()
            .expect("compile guaranteed above")
            .summary
            .identity
            .timeline_hash;
        let needs_install = self.installed_timeline_hash != Some(compiled_hash);
        if needs_install {
            if let Some(identity) = self.pending_replacement.take()
                && let Some(ready) = &self.ready
            {
                let _ = ready.controller.cancel_replacement(&identity);
            }
            let timeline = self
                .compiled
                .as_ref()
                .expect("compile guaranteed above")
                .timeline
                .clone();
            let identity = match self.ready.as_ref() {
                Some(ready) => install_snapshot(ready, timeline, self.loop_enabled)?,
                None => return Ok(()),
            };
            self.pending_replacement = Some(identity);
            self.installed_timeline_hash = Some(compiled_hash);
        }

        self.stopping = false;
        self.seeking_to = None;
        match self.submit(PlaybackCommand::Play) {
            Ok(()) => {
                self.poll();
                Ok(())
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                if needs_install {
                    if let Some(identity) = self.pending_replacement.take()
                        && let Some(ready) = &self.ready
                    {
                        let _ = ready.controller.cancel_replacement(&identity);
                    }
                    self.release_controller();
                    self.transport = TransportState::Stopped;
                    self.position_cycle = 0;
                }
                Err(error)
            }
        }
    }

    /// Request asynchronous compilation of the active project on a bounded
    /// background worker. Results are applied by [`Self::poll_for_editor`].
    pub fn request_compile(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<(), PlaybackError> {
        self.poll();
        let Some(project) = editor.project() else {
            let error = PlaybackError::NoProject;
            self.last_compile_error = Some(error.to_string());
            return Err(error);
        };
        let Some(snapshot) = editor.snapshot() else {
            let error = PlaybackError::NoProject;
            self.last_compile_error = Some(error.to_string());
            return Err(error);
        };
        let song_id = song
            .or_else(|| project.songs.first().map(|song| song.id))
            .ok_or(PlaybackError::NoSong)?;
        let driver = match editor.resolve_driver(&snapshot.project.export.driver) {
            Ok(driver) => driver,
            Err(error) => {
                let error = PlaybackError::DriverUnavailable(error);
                self.last_compile_error = Some(error.to_string());
                return Err(error);
            }
        };
        self.auto_play = None;
        self.dispatch_compile(snapshot, driver, song_id)
    }

    /// Request asynchronous playback: compile/prepare on workers as needed and
    /// start playback when the latest matching snapshot is ready.
    pub fn request_play(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<(), PlaybackError> {
        self.poll();
        let Some(project) = editor.project() else {
            let error = PlaybackError::NoProject;
            self.last_error = Some(error.to_string());
            return Err(error);
        };
        let Some(snapshot) = editor.snapshot() else {
            let error = PlaybackError::NoProject;
            self.last_error = Some(error.to_string());
            return Err(error);
        };
        let song_id = song
            .or_else(|| project.songs.first().map(|song| song.id))
            .ok_or(PlaybackError::NoSong)?;
        let auto = AutoPlayRequest {
            session_id: snapshot.session_id,
            revision: snapshot.revision,
            song: song_id,
        };
        let needs_compile = self.compiled.as_ref().is_none_or(|compiled| {
            compiled.summary.revision != snapshot.revision || compiled.summary.song != song_id
        });
        if needs_compile {
            if let Some(pending) = self.pending_compile.as_ref()
                && pending.session_id == auto.session_id
                && pending.revision == auto.revision
                && pending.song == auto.song
            {
                self.auto_play = Some(auto);
                return Ok(());
            }
            let driver = match editor.resolve_driver(&snapshot.project.export.driver) {
                Ok(driver) => driver,
                Err(error) => {
                    let error = PlaybackError::DriverUnavailable(error);
                    self.last_error = Some(error.to_string());
                    return Err(error);
                }
            };
            self.auto_play = Some(auto);
            return self.dispatch_compile(snapshot, driver, song_id);
        }
        if let Some(pending) = self.pending_prepare.as_ref()
            && pending.session_id == auto.session_id
            && pending.revision == auto.revision
            && pending.song == auto.song
        {
            self.auto_play = Some(auto);
            return Ok(());
        }
        self.auto_play = Some(auto);
        self.continue_async_play(editor, song_id)
    }

    /// Request explicit device recovery after a fatal device fault. The
    /// recovery itself runs on a background worker and is accepted only if its
    /// result still matches the current playback/device generation.
    pub fn request_recover_device(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<(), PlaybackError> {
        self.poll();
        if self.pending_recovery.is_some() || self.recovery_slot.has_in_flight() {
            return Err(PlaybackError::RecoveryInProgress);
        }
        if self.pending_open.is_some() {
            // Recovery and a concurrent device open would race over which
            // backend becomes active. Cancel the obsolete open first; any
            // in-flight open result is discarded by generation and torn down
            // through the worker-thread teardown path.
            self.open_generation = self.open_generation.wrapping_add(1);
            self.open_slot.cancel_queued();
            self.pending_open = None;
            self.notice = Some("Audio device open cancelled for recovery".to_owned());
        }
        let Some(faulted) = self.faulted.as_ref() else {
            return Err(PlaybackError::RecoveryUnavailable(
                "no device fault is recorded".to_owned(),
            ));
        };
        let Some(handle) = faulted.handle.as_ref() else {
            return Err(PlaybackError::RecoveryUnavailable(
                "this backend has no recovery path; use Play to reopen the device".to_owned(),
            ));
        };
        let Some(recovery) = handle.recovery.as_ref().map(Arc::clone) else {
            return Err(PlaybackError::RecoveryUnavailable(
                "backend does not support device recovery".to_owned(),
            ));
        };
        let Some(project) = editor.project() else {
            return Err(PlaybackError::NoProject);
        };
        let Some(compiled) = self.compiled.as_ref() else {
            return Err(PlaybackError::NoCompiledSnapshot);
        };
        let song_id = song.unwrap_or(compiled.summary.song);
        if compiled.summary.revision != project.metadata.revision
            || compiled.summary.song != song_id
        {
            return Err(PlaybackError::NoCompiledSnapshot);
        }
        let timeline = compiled.timeline.clone();
        let revision = compiled.summary.revision;
        let resume_cycle = faulted.position;
        let was_playing = faulted.was_playing;
        let loop_enabled = self.loop_enabled;
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let generation = self.recovery_generation;
        let job = RecoveryJob {
            generation,
            revision,
            song: song_id,
            resume_cycle,
            loop_enabled,
            timeline,
            recovery,
        };
        self.notice = Some(format!(
            "Recovering audio device at cycle {resume_cycle}..."
        ));
        match self.recovery_slot.submit(job) {
            Ok(_) => {
                self.pending_recovery = Some(PendingRecovery {
                    generation,
                    revision,
                    song: song_id,
                    was_playing,
                    resume_cycle,
                });
                Ok(())
            }
            Err(error) => Err(PlaybackError::Worker(error)),
        }
    }

    /// Start a direct-APU preview note on `channel` through the existing
    /// playback controller, using engine-compiled preview register writes.
    ///
    /// Preview is independent of transport state and never mutates the project.
    /// The latest preview per channel replaces that channel's tracked stop
    /// writes; call [`Self::preview_stop`] or [`Self::stop_all_previews`] to
    /// release active notes.
    pub fn preview_note(
        &mut self,
        editor: &EditorState,
        channel: Channel,
        instrument: InstrumentId,
        note: &NoteValue,
    ) -> Result<(), PlaybackError> {
        let Some(project) = editor.project() else {
            let error = PlaybackError::NoProject;
            self.preview_error = Some(error.to_string());
            return Err(error);
        };
        let command = match preview_note_command(project, channel, instrument, note) {
            Ok(command) => command,
            Err(error) => {
                let error = PlaybackError::Preview(error);
                self.preview_error = Some(error.to_string());
                return Err(error);
            }
        };
        if self.ready.is_none() {
            self.clear_preview_state();
            let error = PlaybackError::NoController;
            self.preview_error = Some(error.to_string());
            return Err(error);
        }
        let stop = PreviewStopCommand {
            channel,
            note_off: command.note_off,
        };
        match self.submit(PlaybackCommand::PreviewNote(command)) {
            Ok(()) => {
                self.preview_pending_stops.remove(&channel);
                self.preview_active.insert(channel, stop);
                self.preview_note_submit_count = self.preview_note_submit_count.saturating_add(1);
                self.preview_error = None;
                Ok(())
            }
            Err(error) => {
                self.preview_error = Some(error.to_string());
                Err(error)
            }
        }
    }

    fn clear_preview_state(&mut self) {
        self.preview_active.clear();
        self.preview_pending_stops.clear();
        self.preview_error = None;
    }

    /// Try to submit all pending preview stops. Keeps failed entries pending so
    /// GUI state never reports a preview released before the bounded controller
    /// ring accepted the stop (or teardown removed the engine).
    fn retry_pending_preview_stops(&mut self) {
        if self.preview_pending_stops.is_empty() {
            return;
        }
        let Some(ready) = self.ready.as_ref() else {
            self.clear_preview_state();
            return;
        };
        let controller = Arc::clone(&ready.controller);
        let pending: Vec<(Channel, PreviewStopCommand)> = self
            .preview_pending_stops
            .iter()
            .map(|(channel, stop)| (*channel, *stop))
            .collect();
        let mut first_error: Option<SubmitError> = None;
        for (channel, stop) in pending {
            match controller.submit(PlaybackCommand::PreviewStop(stop)) {
                Ok(()) => {
                    self.preview_pending_stops.remove(&channel);
                    self.preview_active.remove(&channel);
                    self.preview_stop_submit_count =
                        self.preview_stop_submit_count.saturating_add(1);
                }
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
        if let Some(error) = first_error {
            self.preview_error = Some(PlaybackError::Submit(error).to_string());
        } else if self.preview_pending_stops.is_empty() {
            self.preview_error = None;
        }
    }

    /// Stop the active direct-APU preview on one channel. Idempotent when no
    /// preview is active or pending on that channel.
    pub fn preview_stop(&mut self, channel: Channel) -> Result<(), PlaybackError> {
        let Some(stop) = self
            .preview_active
            .get(&channel)
            .copied()
            .or_else(|| self.preview_pending_stops.get(&channel).copied())
        else {
            return Ok(());
        };
        let Some(ready) = self.ready.as_ref() else {
            self.clear_preview_state();
            let error = PlaybackError::NoController;
            self.preview_error = Some(error.to_string());
            return Err(error);
        };
        let controller = Arc::clone(&ready.controller);
        match controller.submit(PlaybackCommand::PreviewStop(stop)) {
            Ok(()) => {
                self.preview_active.remove(&channel);
                self.preview_pending_stops.remove(&channel);
                self.preview_stop_submit_count = self.preview_stop_submit_count.saturating_add(1);
                if self.preview_pending_stops.is_empty() {
                    self.preview_error = None;
                }
                Ok(())
            }
            Err(error) => {
                self.preview_active.remove(&channel);
                self.preview_pending_stops.insert(channel, stop);
                let error = PlaybackError::Submit(error);
                self.preview_error = Some(error.to_string());
                Err(error)
            }
        }
    }

    /// Submit stops for every active preview channel in deterministic order.
    ///
    /// Successfully delivered stops are removed; failed stops remain tracked as
    /// pending and are retried by polling or explicit stop calls. The GUI never
    /// reports a failed stop as released.
    pub fn stop_all_previews(&mut self) -> Result<(), PlaybackError> {
        if self.preview_active.is_empty() && self.preview_pending_stops.is_empty() {
            return Ok(());
        }
        let mut stops: BTreeMap<Channel, PreviewStopCommand> = self.preview_active.clone();
        for (channel, stop) in &self.preview_pending_stops {
            stops.entry(*channel).or_insert(*stop);
        }
        let Some(ready) = self.ready.as_ref() else {
            self.clear_preview_state();
            let error = PlaybackError::NoController;
            self.preview_error = Some(error.to_string());
            return Err(error);
        };
        let controller = Arc::clone(&ready.controller);
        let mut first_error = None;
        for (channel, stop) in stops {
            match controller.submit(PlaybackCommand::PreviewStop(stop)) {
                Ok(()) => {
                    self.preview_active.remove(&channel);
                    self.preview_pending_stops.remove(&channel);
                    self.preview_stop_submit_count =
                        self.preview_stop_submit_count.saturating_add(1);
                }
                Err(error) => {
                    self.preview_active.remove(&channel);
                    self.preview_pending_stops.insert(channel, stop);
                    if first_error.is_none() {
                        first_error = Some(PlaybackError::Submit(error));
                    }
                }
            }
        }
        if let Some(error) = first_error {
            self.preview_error = Some(error.to_string());
            Err(error)
        } else {
            self.preview_error = None;
            Ok(())
        }
    }

    /// Pause the active controller at the next processed frame.
    pub fn pause(&mut self) -> Result<(), PlaybackError> {
        if self.ready.is_none() {
            return Err(PlaybackError::NoController);
        }
        let result = self.submit(PlaybackCommand::Pause);
        if let Err(error) = &result {
            self.last_error = Some(error.to_string());
        } else {
            self.stopping = false;
            self.mark_monitor_inactive("transport paused");
            self.poll();
        }
        result
    }

    /// Stop the active controller and reset to the start of the timeline.
    ///
    /// Also cancels an in-progress background device open/recovery safely.
    pub fn stop(&mut self) -> Result<(), PlaybackError> {
        let _ = self.stop_all_previews();
        self.auto_play = None;
        if self.pending_open.is_some() {
            self.open_generation = self.open_generation.wrapping_add(1);
            self.open_slot.cancel_queued();
            self.pending_open = None;
            self.notice = Some("Audio device open cancelled".to_owned());
        }
        if self.pending_recovery.is_some() {
            self.cancel_pending_recovery_and_faulted();
        }
        self.seeking_to = None;
        if self.ready.is_some() {
            if let Err(error) = self.submit(PlaybackCommand::Stop) {
                self.last_error = Some(error.to_string());
                self.release_controller();
                self.transport = TransportState::Stopped;
                self.position_cycle = 0;
                self.stopping = false;
                return Err(error);
            }
            // A delivered Stop releases preview in the engine context.
            self.clear_preview_state();
            self.stopping = true;
        } else {
            self.stopping = false;
        }
        self.transport = TransportState::Stopped;
        self.position_cycle = 0;
        self.mark_monitor_inactive("transport stopped");
        Ok(())
    }

    /// Seek to an absolute CPU cycle using the deterministic voice-reset policy.
    pub fn seek_cycle(&mut self, cycle: u64) -> Result<(), PlaybackError> {
        if self.ready.is_none() {
            return Err(PlaybackError::NoController);
        }
        let started_from = self.position_cycle;
        let result = self.submit(PlaybackCommand::Seek {
            cycle,
            policy: SeekPolicy::ResetVoices,
        });
        if let Err(error) = &result {
            self.last_error = Some(error.to_string());
        } else {
            self.stopping = false;
            self.seeking_to = Some(SeekAck {
                target: cycle,
                started_from,
                observed_change: false,
            });
            self.position_cycle = cycle;
            self.mark_monitor_inactive("seek in progress");
            self.poll();
        }
        result
    }

    /// Enable or disable loop playback and forward the bounded command when active.
    pub fn set_loop(&mut self, enabled: bool) -> Result<(), PlaybackError> {
        let previous = self.loop_enabled;
        self.loop_enabled = enabled;
        self.prepared_snapshot = None;
        if self.ready.is_some() {
            let result = self.submit(PlaybackCommand::SetLoop { enabled });
            if let Err(error) = &result {
                self.loop_enabled = previous;
                self.last_error = Some(error.to_string());
                return result;
            }
            self.poll();
        }
        self.notice = Some(if enabled {
            "Loop playback enabled".to_owned()
        } else {
            "Loop playback disabled".to_owned()
        });
        Ok(())
    }

    /// Submit emergency silence to the active controller.
    pub fn panic_silence(&mut self) -> Result<(), PlaybackError> {
        let _ = self.stop_all_previews();
        let result = self.submit(PlaybackCommand::PanicSilence);
        match &result {
            Ok(()) => {
                // A delivered PanicSilence releases any active preview in the
                // engine context even if an earlier PreviewStop was rejected.
                self.clear_preview_state();
                self.notice = Some("Panic silence submitted".to_owned());
                self.mark_monitor_inactive("panic silence active");
                self.poll();
            }
            Err(error) => self.last_error = Some(error.to_string()),
        }
        result
    }

    fn mark_monitor_inactive(&mut self, reason: &'static str) {
        self.live_monitor_state = LiveMonitorState::Inactive { reason };
        self.live_scope.clear();
        self.monitor_require_fresh = true;
    }

    fn reset_monitor_tracking(&mut self) {
        self.monitor_has_accepted = false;
        self.monitor_stream_epoch = 0;
        self.monitor_generation = 0;
        self.monitor_last_sequence = 0;
        self.monitor_require_fresh = true;
    }

    fn refresh_live_monitor(&mut self) {
        if self.faulted.is_some() {
            self.mark_monitor_inactive("device faulted");
            return;
        }
        if self.pending_recovery.is_some() {
            self.mark_monitor_inactive("device recovery in progress");
            return;
        }
        if self.pending_open.is_some() {
            self.mark_monitor_inactive("opening audio device");
            return;
        }
        let Some(ready) = self.ready.as_ref() else {
            self.mark_monitor_inactive("no audio device open");
            return;
        };
        if self.transport != TransportState::Playing {
            self.mark_monitor_inactive("transport is not playing");
            return;
        }
        if self.stopping {
            self.mark_monitor_inactive("transport stopping");
            return;
        }
        if self.seeking_to.is_some() {
            self.mark_monitor_inactive("seek in progress");
            return;
        }
        match ready.controller.latest_monitor() {
            Some(snapshot)
                if snapshot.valid
                    && snapshot.generation == self.generation
                    && snapshot.stream_epoch >= self.monitor_stream_epoch =>
            {
                let new_stream = !self.monitor_has_accepted
                    || snapshot.stream_epoch != self.monitor_stream_epoch
                    || snapshot.generation != self.monitor_generation;
                if new_stream {
                    self.monitor_has_accepted = true;
                    self.monitor_stream_epoch = snapshot.stream_epoch;
                    self.monitor_generation = snapshot.generation;
                    self.monitor_last_sequence = snapshot.sequence;
                    self.monitor_require_fresh = false;
                    self.live_monitor_state = LiveMonitorState::Live(snapshot);
                    self.live_scope.push_snapshot(snapshot);
                } else if snapshot.sequence > self.monitor_last_sequence {
                    self.monitor_last_sequence = snapshot.sequence;
                    self.monitor_require_fresh = false;
                    self.live_monitor_state = LiveMonitorState::Live(snapshot);
                    self.live_scope.push_snapshot(snapshot);
                } else if snapshot.sequence == self.monitor_last_sequence
                    && !self.monitor_require_fresh
                {
                    // The callback has not published a newer sample yet; the
                    // last accepted coherent sample is still current.
                    self.live_monitor_state = LiveMonitorState::Live(snapshot);
                } else {
                    self.mark_monitor_inactive("no fresh runtime monitor sample yet");
                }
            }
            Some(_) => {
                self.mark_monitor_inactive("runtime monitor stale for current playback state")
            }
            None if ready.cpal.is_none() => {
                self.live_monitor_state = LiveMonitorState::Unsupported {
                    reason: "backend provides no runtime audio monitor (mock/test controller)",
                };
                self.live_scope.clear();
                self.monitor_require_fresh = true;
            }
            None => self.mark_monitor_inactive("no coherent runtime monitor sample yet"),
        }
    }

    /// GUI-facing live runtime monitor state.
    ///
    /// Reports `Live` only when the installed device is ready, transport is
    /// playing (not stopping/seeking/recovering/faulted), and the controller
    /// supplied a coherent snapshot for the current installed generation.
    pub fn live_monitor(&self) -> LiveMonitorState {
        self.live_monitor_state
    }

    /// Bounded history of recent live post-mix peak scope values.
    pub fn live_monitor_scope(&self) -> &[u16] {
        self.live_scope.as_slice()
    }

    /// Device name configured for the next Play (not necessarily active).
    pub fn configured_output_device(&self) -> Option<&str> {
        self.configured_device.as_deref()
    }

    /// Replace the CPAL output configuration, releasing any open/faulted
    /// device off-GUI-thread before the next Play opens with the new selection.
    pub fn configure_cpal_output(&mut self, config: AudioOutputConfig) {
        let configured_device = config.device.clone();
        self.configure_output_with_opener(Arc::new(CpalDeviceOpener { config }), configured_device);
    }

    /// Replace the output configuration/opener while keeping the same bounded
    /// release/reset semantics as CPAL configuration (test/device seams).
    ///
    /// The newly configured device is not reported active until a subsequent
    /// Play actually opens and installs it.
    pub fn configure_output_with_opener(
        &mut self,
        opener: Arc<dyn DeviceOpener>,
        configured_device: Option<String>,
    ) {
        let _ = self.stop_all_previews();
        self.open_generation = self.open_generation.wrapping_add(1);
        self.open_slot.cancel_queued();
        self.pending_open = None;
        self.cancel_pending_recovery_and_faulted();
        self.release_controller();
        self.opener = opener;
        self.configured_device = configured_device;
        self.installed_identity = None;
        self.installed_timeline_hash = None;
        self.pending_replacement = None;
        self.prepared_snapshot = None;
        self.stopping = false;
        self.seeking_to = None;
        self.transport = TransportState::Stopped;
        self.position_cycle = 0;
        self.last_error = None;
        self.preview_error = None;
        self.reset_monitor_tracking();
        self.mark_monitor_inactive(
            "audio output configuration updated; Play will open the selected device",
        );
        self.notice = Some(
            "Audio output configuration updated; Play will open the selected device".to_owned(),
        );
    }

    /// Bounded compiled-timeline operation-density scope, when compiled.
    pub fn output_activity_scope(&self) -> Option<&[u16; 64]> {
        self.compiled
            .as_ref()
            .map(|compiled| &compiled.summary.activity_bins)
    }

    /// Invalidate playback after an edit/undo/redo while preserving the project.
    pub fn on_project_edited(&mut self) {
        let _ = self.stop_all_previews();
        self.open_generation = self.open_generation.wrapping_add(1);
        self.open_slot.cancel_queued();
        self.pending_open = None;
        self.invalidate_playback_jobs();
        self.cancel_pending_recovery_and_faulted();
        if let Some(identity) = self.pending_replacement.take()
            && let Some(ready) = &self.ready
        {
            let _ = ready.controller.cancel_replacement(&identity);
        }
        let mut stop_failure = None;
        let mut stop_delivered = false;
        if self.ready.is_some()
            && (self.compiled.is_some() || self.transport != TransportState::Stopped)
        {
            match self.submit(PlaybackCommand::Stop) {
                Ok(()) => stop_delivered = true,
                Err(error) => {
                    stop_failure = Some(format!("failed to stop previous playback: {error}"));
                    self.release_controller();
                }
            }
        }
        if stop_delivered {
            // Delivered Stop releases preview in the engine context even if
            // direct PreviewStop delivery failed under ring saturation.
            self.clear_preview_state();
        }
        self.compiled = None;
        self.last_compile_error = None;
        self.last_compile_error_diagnostics.clear();
        self.last_error = stop_failure;
        self.notice = None;
        self.transport = TransportState::Stopped;
        self.position_cycle = 0;
        self.stopping = false;
        self.seeking_to = None;
        self.generation = 0;
        self.installed_identity = None;
        self.installed_timeline_hash = None;
        self.pending_replacement = None;
        self.mark_monitor_inactive("playback stopped after project edit");
    }

    /// Invalidate playback state after a new/open project replacement.
    pub fn on_project_replaced(&mut self) {
        self.on_project_edited();
    }

    /// Human-readable status line for the transport area.
    pub fn status_line(&self) -> String {
        let compile = if self.pending_compile.is_some() {
            "Compile: running".to_owned()
        } else if self.pending_prepare.is_some() {
            "Compile: preparing".to_owned()
        } else if self.last_compile_error.is_some() {
            "Compile: failed".to_owned()
        } else if let Some(summary) = self.compile_summary() {
            format!(
                "Compile: revision {} song #{} ({} cycles, {} operations, {} diagnostics)",
                summary.revision,
                summary.song.0,
                summary.duration_cycles,
                summary.operation_count,
                summary.diagnostics.len()
            )
        } else if self.compiled.is_some() {
            "Compile: ready".to_owned()
        } else {
            "Not compiled".to_owned()
        };
        let transport = if self.pending_open.is_some() {
            "Opening audio device".to_owned()
        } else if let Some(pending) = &self.pending_recovery {
            format!("Recovering audio device at cycle {}", pending.resume_cycle)
        } else if let Some(faulted) = &self.faulted {
            format!(
                "Device faulted at cycle {} (recoverable: {})",
                faulted.position, faulted.recoverable
            )
        } else {
            transport_label(self.transport).to_owned()
        };
        let device = self
            .ready
            .as_ref()
            .map(|ready| ready.label)
            .unwrap_or("no device");
        let mut line = format!(
            "{compile} | Transport: {transport} | Cycle {} | Loop: {} | Audio: {device}",
            self.position_cycle,
            if self.loop_enabled { "on" } else { "off" },
        );
        if let Some(format) = self.negotiated_format() {
            line.push_str(&format!(
                " {} Hz {} ch {:?}",
                format.sample_rate, format.channels, format.sample_format
            ));
        }
        if let Some(error) = &self.last_error {
            line.push_str(&format!(" | Error: {error}"));
        } else if let Some(notice) = &self.notice {
            line.push_str(&format!(" | {notice}"));
        }
        line
    }

    /// Negotiated native device format, when using the CPAL backend.
    pub fn negotiated_format(&self) -> Option<NegotiatedAudioFormat> {
        self.ready.as_ref().and_then(|ready| ready.format)
    }

    /// Last CPAL callback-to-playback latency estimate, when available.
    pub fn callback_latency_ns(&self) -> Option<u64> {
        self.ready
            .as_ref()
            .and_then(|ready| ready.cpal.as_ref())
            .and_then(|cpal| cpal.last_callback_latency_ns())
    }

    /// CPAL-reported host xrun count, when using the CPAL backend.
    pub fn xrun_count(&self) -> Option<u64> {
        self.ready
            .as_ref()
            .and_then(|ready| ready.cpal.as_ref())
            .map(|cpal| cpal.xrun_count())
    }

    /// CPAL-reported callback error count, when using the CPAL backend.
    pub fn callback_error_count(&self) -> Option<u64> {
        self.ready
            .as_ref()
            .and_then(|ready| ready.cpal.as_ref())
            .map(|cpal| cpal.callback_error_count())
    }

    /// CPAL bounded-queue overflow count since the previous event drain.
    pub fn queue_overflow_count(&self) -> Option<u32> {
        self.ready
            .as_ref()
            .and_then(|ready| ready.cpal.as_ref())
            .map(|cpal| cpal.queue_overflow_count())
    }

    /// Drain bounded user-facing asynchronous notifications since the last call.
    pub fn drain_notifications(&mut self) -> Vec<PlaybackNotification> {
        std::mem::take(&mut self.notifications)
    }

    fn push_notification(&mut self, notification: PlaybackNotification) {
        if self.notifications.len() >= 32 {
            self.notifications.remove(0);
        }
        self.notifications.push(notification);
    }

    fn compile_inner(
        &mut self,
        editor: &EditorState,
        song: Option<SongId>,
    ) -> Result<(CompileSummary, Timeline), PlaybackError> {
        let Some(project) = editor.project() else {
            return Err(PlaybackError::NoProject);
        };
        let song_id = song
            .or_else(|| project.songs.first().map(|song| song.id))
            .ok_or(PlaybackError::NoSong)?;
        let driver = editor
            .resolve_driver(&project.export.driver)
            .map_err(PlaybackError::DriverUnavailable)?;
        let assets = editor.active_asset_map();
        let payload = compile_payload(project, &assets, &driver, song_id)?;
        if self.ready.is_some() && self.transport == TransportState::Playing {
            let summary = &payload.summary;
            let timeline = payload.timeline.clone();
            if let Some(identity) = self.pending_replacement.take()
                && let Some(ready) = &self.ready
            {
                let _ = ready.controller.cancel_replacement(&identity);
            }
            let identity = match self.ready.as_ref() {
                Some(ready) => install_snapshot(ready, timeline, self.loop_enabled)?,
                None => return Ok((payload.summary, payload.timeline)),
            };
            self.pending_replacement = Some(identity);
            self.installed_timeline_hash = Some(summary.identity.timeline_hash);
        }
        Ok((payload.summary, payload.timeline))
    }

    fn dispatch_compile(
        &mut self,
        snapshot: ProjectSnapshot,
        driver: DriverProfile,
        song_id: SongId,
    ) -> Result<(), PlaybackError> {
        self.compile_generation = self.compile_generation.wrapping_add(1);
        let generation = self.compile_generation;
        let prepare = self.ready.as_ref().map(|ready| PrepareSpec {
            sample_rate: ready.sample_rate,
            loop_enabled: self.loop_enabled,
        });
        let pending = PendingCompile {
            generation,
            session_id: snapshot.session_id,
            revision: snapshot.revision,
            song: song_id,
        };
        let job = PlaybackJob::Compile(Box::new(CompileJob {
            generation,
            session_id: snapshot.session_id,
            revision: snapshot.revision,
            song: song_id,
            project: snapshot.project,
            assets: snapshot.assets,
            driver,
            prepare,
        }));
        self.pending_compile = Some(pending);
        self.pending_prepare = None;
        self.prepared_snapshot = None;
        self.notice = Some(format!(
            "Compiling song #{} revision {}...",
            song_id.0, snapshot.revision
        ));
        match self.compile_slot.submit(job) {
            Ok(_) => Ok(()),
            Err(error) => {
                let error = PlaybackError::Worker(error);
                self.pending_compile = None;
                self.last_compile_error = Some(error.to_string());
                Err(error)
            }
        }
    }

    fn dispatch_prepare(
        &mut self,
        session_id: u64,
        revision: u64,
        song_id: SongId,
        timeline: Timeline,
        timeline_hash: [u8; 32],
    ) -> Result<(), PlaybackError> {
        let Some(ready) = self.ready.as_ref() else {
            return Err(PlaybackError::NoController);
        };
        let spec = PrepareSpec {
            sample_rate: ready.sample_rate,
            loop_enabled: self.loop_enabled,
        };
        self.compile_generation = self.compile_generation.wrapping_add(1);
        let generation = self.compile_generation;
        self.pending_prepare = Some(PendingPrepare {
            generation,
            session_id,
            revision,
            song: song_id,
            timeline_hash,
        });
        self.pending_compile = None;
        self.prepared_snapshot = None;
        self.notice = Some("Preparing playback snapshot...".to_owned());
        let job = PlaybackJob::Prepare(Box::new(PrepareJob {
            generation,
            session_id,
            revision,
            song: song_id,
            timeline_hash,
            timeline,
            spec,
        }));
        match self.compile_slot.submit(job) {
            Ok(_) => Ok(()),
            Err(error) => {
                let error = PlaybackError::Worker(error);
                self.pending_prepare = None;
                self.last_error = Some(error.to_string());
                Err(error)
            }
        }
    }

    fn continue_async_play(
        &mut self,
        editor: &EditorState,
        song_id: SongId,
    ) -> Result<(), PlaybackError> {
        let Some(project) = editor.project() else {
            return Err(PlaybackError::NoProject);
        };
        let revision = project.metadata.revision;
        let Some(compiled_shape) = self.compiled.as_ref().map(|compiled| {
            (
                compiled.summary.revision,
                compiled.summary.song,
                compiled.summary.identity.timeline_hash,
            )
        }) else {
            return Err(PlaybackError::NoCompiledSnapshot);
        };
        let (compiled_revision, compiled_song, compiled_hash) = compiled_shape;
        if compiled_revision != revision || compiled_song != song_id {
            let Some(snapshot) = editor.snapshot() else {
                return Err(PlaybackError::NoProject);
            };
            let driver = editor
                .resolve_driver(&snapshot.project.export.driver)
                .map_err(PlaybackError::DriverUnavailable)?;
            self.auto_play = Some(AutoPlayRequest {
                session_id: snapshot.session_id,
                revision: snapshot.revision,
                song: song_id,
            });
            return self.dispatch_compile(snapshot, driver, song_id);
        }
        if let Some(pending) = self.pending_open.as_ref() {
            if pending.revision == revision && pending.song == song_id {
                return Ok(());
            }
            self.open_generation = self.open_generation.wrapping_add(1);
            self.open_slot.cancel_queued();
            self.pending_open = None;
        }
        let timeline = self
            .compiled
            .as_ref()
            .expect("compiled shape checked")
            .timeline
            .clone();
        if self.ready.is_none() {
            self.begin_open(timeline, revision, song_id, compiled_hash);
            return Ok(());
        }
        let ready_sample_rate = self
            .ready
            .as_ref()
            .map(|ready| ready.sample_rate)
            .unwrap_or(0);
        let needs_install = self.installed_timeline_hash != Some(compiled_hash);
        if needs_install {
            if let Some(prepared) = self.take_prepared(compiled_hash, ready_sample_rate) {
                return self.install_prepared_and_play(prepared);
            }
            return self.dispatch_prepare(
                editor.session_id(),
                revision,
                song_id,
                timeline,
                compiled_hash,
            );
        }
        self.submit_play_after_install(false)
    }

    fn install_prepared_and_play(
        &mut self,
        prepared: PreparedRealtimeContext,
    ) -> Result<(), PlaybackError> {
        if let Some(previous) = self.pending_replacement.take()
            && let Some(ready) = &self.ready
        {
            let _ = ready.controller.cancel_replacement(&previous);
        }
        let identity = match self.ready.as_ref() {
            Some(ready) => install_prepared_context(ready, prepared)?,
            None => return Ok(()),
        };
        self.pending_replacement = Some(identity);
        self.installed_timeline_hash = Some(identity.content_hash);
        self.submit_play_after_install(true)
    }

    fn install_prepared_only(
        &mut self,
        prepared: PreparedRealtimeContext,
    ) -> Result<(), PlaybackError> {
        if let Some(previous) = self.pending_replacement.take()
            && let Some(ready) = &self.ready
        {
            let _ = ready.controller.cancel_replacement(&previous);
        }
        let identity = match self.ready.as_ref() {
            Some(ready) => install_prepared_context(ready, prepared)?,
            None => return Ok(()),
        };
        self.pending_replacement = Some(identity);
        self.installed_timeline_hash = Some(identity.content_hash);
        Ok(())
    }

    fn submit_play_after_install(&mut self, just_installed: bool) -> Result<(), PlaybackError> {
        self.stopping = false;
        self.seeking_to = None;
        match self.submit(PlaybackCommand::Play) {
            Ok(()) => {
                self.auto_play = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.last_error = Some(message.clone());
                self.auto_play = None;
                self.push_notification(PlaybackNotification::PlaybackFailed { message });
                if just_installed {
                    if let Some(identity) = self.pending_replacement.take()
                        && let Some(ready) = &self.ready
                    {
                        let _ = ready.controller.cancel_replacement(&identity);
                    }
                    self.release_controller();
                    self.transport = TransportState::Stopped;
                    self.position_cycle = 0;
                }
                Err(error)
            }
        }
    }

    fn take_prepared(
        &mut self,
        compiled_hash: [u8; 32],
        ready_sample_rate: u32,
    ) -> Option<PreparedRealtimeContext> {
        let matches = self.prepared_snapshot.as_ref().is_some_and(|prepared| {
            prepared.identity.content_hash == compiled_hash
                && prepared.sample_rate == ready_sample_rate
                && prepared.loop_enabled == self.loop_enabled
        });
        if !matches {
            self.prepared_snapshot = None;
            return None;
        }
        self.prepared_snapshot
            .take()
            .map(|prepared| prepared.prepared)
    }

    fn handle_playback_result(&mut self, result: PlaybackJobResult, editor: &EditorState) {
        match result {
            PlaybackJobResult::Compile {
                generation,
                session_id,
                revision,
                song,
                prepared_spec,
                prepared,
                outcome,
            } => {
                let pending_matches = self
                    .pending_compile
                    .as_ref()
                    .is_some_and(|pending| pending.generation == generation);
                if !pending_matches || generation != self.compile_generation {
                    return;
                }
                let pending = self.pending_compile.take().expect("matched above");
                if pending.session_id != session_id
                    || pending.revision != revision
                    || pending.song != song
                {
                    return;
                }
                if editor.session_id() != session_id || editor.revision() != Some(revision) {
                    return;
                }
                match outcome {
                    Err(error) => {
                        let message = error.to_string();
                        self.handle_compile_failure(&error);
                        self.auto_play = None;
                        self.pending_prepare = None;
                        self.prepared_snapshot = None;
                        self.push_notification(PlaybackNotification::CompileFailed { message });
                    }
                    Ok(payload) => {
                        if let (Some(spec), Some(prepared)) = (prepared_spec, prepared) {
                            let prepared = *prepared;
                            self.prepared_snapshot = Some(PreparedSnapshot {
                                identity: prepared.identity,
                                sample_rate: spec.sample_rate,
                                loop_enabled: spec.loop_enabled,
                                prepared,
                            });
                        } else {
                            self.prepared_snapshot = None;
                        }
                        self.apply_compiled_payload(*payload);
                        let compiled_hash = self
                            .compiled
                            .as_ref()
                            .map(|compiled| compiled.summary.identity.timeline_hash)
                            .unwrap_or_default();
                        if self.ready.is_some()
                            && self.installed_timeline_hash != Some(compiled_hash)
                        {
                            let sample_rate = self
                                .ready
                                .as_ref()
                                .map(|ready| ready.sample_rate)
                                .unwrap_or(0);
                            if self.transport == TransportState::Playing {
                                if let Some(prepared) =
                                    self.take_prepared(compiled_hash, sample_rate)
                                {
                                    let auto = self.auto_play_matches(session_id, revision, song);
                                    if let Err(error) = self.install_prepared_only(prepared) {
                                        self.last_error = Some(error.to_string());
                                        self.auto_play = None;
                                        return;
                                    }
                                    if auto
                                        && let Err(error) = self.submit_play_after_install(false)
                                    {
                                        self.last_error = Some(error.to_string());
                                    }
                                    return;
                                }
                                let timeline = self
                                    .compiled
                                    .as_ref()
                                    .expect("just stored")
                                    .timeline
                                    .clone();
                                if let Err(error) = self.dispatch_prepare(
                                    editor.session_id(),
                                    revision,
                                    song,
                                    timeline,
                                    compiled_hash,
                                ) {
                                    self.last_error = Some(error.to_string());
                                    self.auto_play = None;
                                }
                                return;
                            }
                        }
                        if self.auto_play_matches(session_id, revision, song)
                            && let Err(error) = self.continue_async_play(editor, song)
                        {
                            self.last_error = Some(error.to_string());
                            self.auto_play = None;
                        }
                    }
                }
            }
            PlaybackJobResult::Prepare {
                generation,
                session_id,
                revision,
                song,
                timeline_hash,
                spec,
                outcome,
            } => {
                let pending_matches = self
                    .pending_prepare
                    .as_ref()
                    .is_some_and(|pending| pending.generation == generation);
                if !pending_matches || generation != self.compile_generation {
                    return;
                }
                let pending = self.pending_prepare.take().expect("matched above");
                if pending.session_id != session_id
                    || pending.revision != revision
                    || pending.song != song
                    || pending.timeline_hash != timeline_hash
                {
                    return;
                }
                if editor.session_id() != session_id || editor.revision() != Some(revision) {
                    return;
                }
                match outcome {
                    Err(error) => {
                        let message = error.to_string();
                        self.last_error = Some(message.clone());
                        self.auto_play = None;
                        self.push_notification(PlaybackNotification::PlaybackFailed { message });
                    }
                    Ok(prepared) => {
                        let prepared = *prepared;
                        let compiled_ok = self.compiled.as_ref().is_some_and(|compiled| {
                            compiled.summary.revision == revision
                                && compiled.summary.song == song
                                && compiled.summary.identity.timeline_hash == timeline_hash
                        });
                        if !compiled_ok {
                            return;
                        }
                        let ready_ok = self.ready.as_ref().is_some_and(|ready| {
                            ready.sample_rate == spec.sample_rate
                                && self.loop_enabled == spec.loop_enabled
                        });
                        let want_play = self.auto_play_matches(session_id, revision, song);
                        let should_install =
                            ready_ok && (want_play || self.transport == TransportState::Playing);
                        if !should_install {
                            if ready_ok {
                                self.prepared_snapshot = Some(PreparedSnapshot {
                                    identity: prepared.identity,
                                    sample_rate: spec.sample_rate,
                                    loop_enabled: spec.loop_enabled,
                                    prepared,
                                });
                            }
                            if want_play && let Err(error) = self.continue_async_play(editor, song)
                            {
                                self.last_error = Some(error.to_string());
                                self.auto_play = None;
                            }
                            return;
                        }
                        if let Err(error) = self.install_prepared_only(prepared) {
                            self.last_error = Some(error.to_string());
                            self.auto_play = None;
                            return;
                        }
                        if want_play && let Err(error) = self.submit_play_after_install(true) {
                            self.last_error = Some(error.to_string());
                        }
                    }
                }
            }
        }
    }

    fn apply_compiled_payload(&mut self, payload: CompiledPayload) {
        let CompiledPayload { summary, timeline } = payload;
        self.last_compile_error = None;
        self.last_error = None;
        self.last_compile_error_diagnostics.clear();
        self.notice = Some(format!(
            "Compiled song #{} revision {} ({} cycles, {} operations{})",
            summary.song.0,
            summary.revision,
            summary.duration_cycles,
            summary.operation_count,
            if summary.diagnostics.is_empty() {
                String::new()
            } else {
                format!(", {} diagnostics", summary.diagnostics.len())
            }
        ));
        let stale_pending_open = self.pending_open.as_ref().is_some_and(|pending| {
            pending.revision != summary.revision || pending.song != summary.song
        });
        if stale_pending_open {
            self.open_generation = self.open_generation.wrapping_add(1);
            self.open_slot.cancel_queued();
            self.pending_open = None;
        }
        let notification_summary = summary.clone();
        self.compiled = Some(CompiledPlayback { summary, timeline });
        self.push_notification(PlaybackNotification::Compiled {
            summary: Box::new(notification_summary),
        });
    }

    fn auto_play_matches(&self, session_id: u64, revision: u64, song: SongId) -> bool {
        self.auto_play.is_some_and(|auto| {
            auto.session_id == session_id && auto.revision == revision && auto.song == song
        })
    }

    fn handle_compile_failure(&mut self, error: &PlaybackError) {
        let keep_previous_snapshot = matches!(
            error,
            PlaybackError::Replace(ReplaceErrorKind::Busy)
                | PlaybackError::Reserve(ReserveError::Busy)
        );
        self.last_compile_error_diagnostics = compile_error_diagnostics(error);
        if !keep_previous_snapshot {
            let had_active = self.compiled.is_some() || self.transport != TransportState::Stopped;
            let mut stop_failure = None;
            if had_active
                && self.ready.is_some()
                && let Err(stop_error) = self.submit(PlaybackCommand::Stop)
            {
                stop_failure = Some(format!("failed to stop previous playback: {stop_error}"));
                self.release_controller();
            }
            self.compiled = None;
            self.transport = TransportState::Stopped;
            self.position_cycle = 0;
            self.last_error = stop_failure;
        }
        self.last_compile_error = Some(error.to_string());
    }

    fn begin_open(
        &mut self,
        timeline: Timeline,
        revision: u64,
        song: SongId,
        timeline_hash: [u8; 32],
    ) {
        if self.faulted.is_some() || self.pending_recovery.is_some() {
            // A new open supersedes explicit recovery of the faulted backend.
            // Cancel pending recovery and release/teardown the preserved
            // handle through the worker-thread teardown path so a CPAL stream
            // is never dropped synchronously on the GUI/control thread.
            self.cancel_pending_recovery_and_faulted();
        }
        self.open_generation = self.open_generation.wrapping_add(1);
        let generation = self.open_generation;
        let loop_enabled = self.loop_enabled;
        let job = OpenJob {
            generation,
            revision,
            song,
            loop_enabled,
            timeline,
            opener: Arc::clone(&self.opener),
        };
        match self.open_slot.submit(job) {
            Ok(_) => {
                self.pending_open = Some(PendingOpen {
                    generation,
                    revision,
                    song,
                    timeline_hash,
                    loop_enabled,
                });
                self.last_error = None;
                self.notice = Some(format!(
                    "Opening audio device for revision {revision} song #{}...",
                    song.0
                ));
            }
            Err(error) => {
                self.last_error = Some(format!("failed to start audio worker: {error}"));
            }
        }
    }

    fn poll_open(&mut self) {
        loop {
            match self.open_slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if self.pending_open.take().is_some() {
                        self.last_error =
                            Some("audio device open worker terminated unexpectedly".to_owned());
                        self.notice = None;
                    }
                }
                SlotPoll::Ready(result) => self.handle_open_result(result),
            }
        }
    }

    fn handle_open_result(&mut self, result: OpenJobResult) {
        let current = self.pending_open.as_ref().is_some_and(|pending| {
            pending.generation == result.generation
                && pending.revision == result.revision
                && pending.song == result.song
        });
        if !current || result.generation != self.open_generation {
            if let Ok(handle) = result.outcome {
                spawn_ready_teardown(handle);
            }
            return;
        }
        let pending = self.pending_open.take().expect("current pending open");
        let matches_compiled = self.compiled.as_ref().is_some_and(|compiled| {
            compiled.summary.revision == pending.revision && compiled.summary.song == pending.song
        });
        if !matches_compiled {
            if let Ok(handle) = result.outcome {
                spawn_ready_teardown(handle);
            }
            return;
        }
        match result.outcome {
            Ok(ready) => {
                if self.loop_enabled != pending.loop_enabled {
                    let _ = ready.controller.submit(PlaybackCommand::SetLoop {
                        enabled: self.loop_enabled,
                    });
                }
                let state = ready.controller.latest_state();
                if state.transport != TransportState::Playing
                    && let Err(error) = ready.controller.submit(PlaybackCommand::Play)
                {
                    self.last_error = Some(format!("failed to start playback: {error}"));
                    self.notice = None;
                    self.transport = TransportState::Stopped;
                    spawn_ready_teardown(ready);
                    return;
                }
                self.install_ready_handle(ready);
                self.installed_timeline_hash = Some(pending.timeline_hash);
                self.last_error = None;
                self.notice = Some(format!(
                    "Audio device opened for revision {} song #{}",
                    pending.revision, pending.song.0
                ));
            }
            Err(error) => {
                let message = format!("audio device unavailable: {error}");
                self.last_error = Some(message.clone());
                self.notice = None;
                self.transport = TransportState::Stopped;
                self.push_notification(PlaybackNotification::PlaybackFailed { message });
            }
        }
    }

    fn poll_recovery(&mut self) {
        loop {
            match self.recovery_slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if self.pending_recovery.take().is_some() {
                        self.last_error =
                            Some("audio device recovery worker terminated unexpectedly".to_owned());
                        self.notice = None;
                        self.teardown_stale_recovery_handle();
                    }
                }
                SlotPoll::Ready(result) => self.handle_recovery_result(result),
            }
        }
    }

    fn handle_recovery_result(&mut self, result: RecoveryJobResult) {
        let matches = self.pending_recovery.as_ref().is_some_and(|pending| {
            pending.generation == result.generation
                && pending.revision == result.revision
                && pending.song == result.song
        });
        if !matches || result.generation != self.recovery_generation {
            self.teardown_stale_recovery_handle();
            return;
        }
        let Some(pending) = self.pending_recovery.take() else {
            return;
        };
        match result.outcome {
            Err(message) => {
                let formatted = format!("device recovery failed: {message}");
                self.last_error = Some(formatted.clone());
                self.notice = None;
                if let Some(faulted) = self.faulted.as_mut() {
                    faulted.message = formatted.clone();
                    faulted.was_playing = pending.was_playing;
                }
                self.push_notification(PlaybackNotification::RecoveryFailed { message: formatted });
            }
            Ok(()) => {
                let Some(mut faulted) = self.faulted.take() else {
                    self.teardown_stale_recovery_handle();
                    return;
                };
                let Some(handle) = faulted.handle.take() else {
                    return;
                };
                let state = handle.controller.latest_state();
                self.installed_identity = state.identity;
                self.installed_timeline_hash = state
                    .identity
                    .map(|identity| identity.content_hash)
                    .or_else(|| {
                        self.compiled
                            .as_ref()
                            .map(|compiled| compiled.summary.identity.timeline_hash)
                    });
                self.pending_replacement = None;
                self.transport = state.transport;
                self.position_cycle = state.position_cycle;
                self.install_ready_handle(handle);
                self.last_error = None;
                self.notice = Some(format!(
                    "Audio device recovered at cycle {}",
                    state.position_cycle
                ));
                if !self.loop_enabled
                    && let Err(error) = self.submit(PlaybackCommand::SetLoop { enabled: false })
                {
                    self.last_error = Some(format!(
                        "audio device recovered but loop command failed: {error}"
                    ));
                }
                if pending.was_playing {
                    self.stopping = false;
                    self.seeking_to = None;
                    if let Err(error) = self.submit(PlaybackCommand::Play) {
                        self.last_error = Some(format!(
                            "audio device recovered but playback resume failed: {error}"
                        ));
                    }
                }
                let position = state.position_cycle;
                self.push_notification(PlaybackNotification::DeviceRecovered { position });
            }
        }
    }

    fn handle_device_fault(&mut self, fault_position: u64, was_playing: bool) {
        let _ = self.stop_all_previews();
        // A fatal device fault/teardown ends the active engine stream; preview
        // channel state must not survive as active/pending on the faulted path.
        self.clear_preview_state();
        let ready = self.ready.take();
        let recoverable = ready
            .as_ref()
            .is_some_and(|handle| handle.recovery.is_some());
        let handle = if recoverable {
            ready
        } else {
            if let Some(handle) = ready {
                spawn_ready_teardown(handle);
            }
            None
        };
        let message = self
            .last_error
            .clone()
            .unwrap_or_else(|| "audio device error".to_owned());
        self.faulted = Some(FaultedDevice {
            handle,
            position: fault_position,
            recoverable,
            was_playing,
            message,
        });
        self.installed_identity = None;
        self.installed_timeline_hash = None;
        self.pending_replacement = None;
        self.stopping = false;
        self.seeking_to = None;
        self.transport = TransportState::Stopped;
        self.position_cycle = fault_position;
        self.mark_monitor_inactive("device faulted");
        self.notice = Some(format!(
            "Audio device failed at cycle {fault_position}; explicit recovery is available"
        ));
        let message = self
            .last_error
            .clone()
            .unwrap_or_else(|| "audio device error".to_owned());
        self.push_notification(PlaybackNotification::DeviceFaulted {
            message,
            position: fault_position,
        });
    }

    fn cancel_pending_recovery_and_faulted(&mut self) {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        self.recovery_slot.cancel_queued();
        let had_pending = self.pending_recovery.take().is_some();
        let in_flight = self.recovery_slot.has_in_flight();
        if let Some(faulted) = self.faulted.take()
            && let Some(handle) = faulted.handle
        {
            if had_pending && in_flight {
                if let Some(previous) = self.stale_recovery_handle.replace(handle) {
                    spawn_ready_teardown(previous);
                }
            } else {
                spawn_ready_teardown(handle);
            }
        }
        if !in_flight {
            self.teardown_stale_recovery_handle();
        }
        self.notice = None;
    }

    fn teardown_stale_recovery_handle(&mut self) {
        if let Some(handle) = self.stale_recovery_handle.take() {
            spawn_ready_teardown(handle);
        }
    }

    fn invalidate_playback_jobs(&mut self) {
        self.compile_generation = self.compile_generation.wrapping_add(1);
        self.compile_slot.cancel_queued();
        self.pending_compile = None;
        self.pending_prepare = None;
        self.prepared_snapshot = None;
        self.auto_play = None;
    }

    fn apply_event(&mut self, event: &EngineEvent) -> bool {
        match event {
            EngineEvent::TransportChanged(state) => {
                self.transport = *state;
                false
            }
            EngineEvent::Position { cycle } => {
                self.position_cycle = *cycle;
                false
            }
            EngineEvent::SnapshotInstalled(identity) => {
                self.installed_identity = Some(*identity);
                self.notice = Some("Compiled snapshot installed".to_owned());
                false
            }
            EngineEvent::SnapshotRejected { identity, kind } => {
                if self.pending_replacement == Some(*identity) {
                    self.pending_replacement = None;
                    self.installed_timeline_hash = None;
                }
                self.last_error = Some(format!("snapshot replacement rejected: {kind:?}"));
                false
            }
            EngineEvent::SnapshotCancelled(identity) => {
                if self.pending_replacement == Some(*identity) {
                    self.pending_replacement = None;
                    self.installed_timeline_hash = None;
                }
                self.notice = Some("Snapshot replacement cancelled".to_owned());
                false
            }
            EngineEvent::Underrun { count } => {
                self.notice = Some(format!("audio underrun reported ({count})"));
                false
            }
            EngineEvent::QueueOverflow { dropped } => {
                self.last_error = Some(format!("bounded queue dropped {dropped} item(s)"));
                false
            }
            EngineEvent::DeviceChanged => {
                self.last_error = Some("audio device changed or became unavailable".to_owned());
                true
            }
            EngineEvent::EngineError(code) => {
                let message = format!("audio engine error code {code}");
                self.last_error = Some(match self.last_error.take() {
                    Some(existing) if !existing.contains(&message) => {
                        format!("{existing}; {message}")
                    }
                    _ => message,
                });
                true
            }
            _ => false,
        }
    }

    fn submit(&self, command: PlaybackCommand) -> Result<(), PlaybackError> {
        let Some(ready) = self.ready.as_ref() else {
            return Err(PlaybackError::NoController);
        };
        ready
            .controller
            .submit(command)
            .map_err(PlaybackError::Submit)
    }

    fn install_ready_handle(&mut self, handle: DeviceHandle) {
        let _ = self.stop_all_previews();
        if let Some(previous) = self.ready.take() {
            spawn_ready_teardown(previous);
        }
        if let Some(faulted) = self.faulted.take()
            && let Some(previous) = faulted.handle
        {
            spawn_ready_teardown(previous);
        }
        // Previous engines are torn down; new engine starts with no preview.
        self.clear_preview_state();
        self.mark_monitor_inactive("audio device opened; awaiting live monitor sample");
        self.ready = Some(handle);
    }

    fn release_controller(&mut self) {
        let _ = self.stop_all_previews();
        // Teardown removes the engine, independently guaranteeing preview
        // release even when the bounded command ring rejected PreviewStop.
        self.clear_preview_state();
        if let Some(ready) = self.ready.take() {
            spawn_ready_teardown(ready);
        }
        self.installed_identity = None;
        self.installed_timeline_hash = None;
        self.pending_replacement = None;
        self.stopping = false;
        self.seeking_to = None;
        self.prepared_snapshot = None;
        self.reset_monitor_tracking();
        self.mark_monitor_inactive("no audio device open");
    }
}

fn install_prepared_context(
    ready: &DeviceHandle,
    prepared: PreparedRealtimeContext,
) -> Result<TimelineIdentity, PlaybackError> {
    let identity = prepared.identity;
    let permit = ready
        .controller
        .reserve_replacement()
        .map_err(PlaybackError::Reserve)?;
    ready
        .controller
        .replace_context(prepared, permit)
        .map_err(|error| PlaybackError::Replace(error.kind))?;
    Ok(identity)
}

fn install_snapshot(
    ready: &DeviceHandle,
    timeline: Timeline,
    loop_enabled: bool,
) -> Result<TimelineIdentity, PlaybackError> {
    let prepared = TimelineContextFactory
        .prepare(
            Box::new(timeline),
            &RealtimePrepareConfig {
                sample_rate: ready.sample_rate,
                loop_enabled,
                rendering_mode: PLAYBACK_RENDERING_MODE,
            },
        )
        .map_err(PlaybackError::Prepare)?;
    install_prepared_context(ready, prepared)
}

fn spawn_ready_teardown(ready: DeviceHandle) {
    if !ready.needs_worker_teardown {
        drop(ready);
        return;
    }
    let _ = thread::Builder::new()
        .name("chipcomposer-audio-teardown".to_owned())
        .spawn(move || drop(ready));
}

fn compile_error_diagnostics(error: &PlaybackError) -> Vec<Diagnostic> {
    match error {
        PlaybackError::Compile(
            CompileError::InvalidProject { report } | CompileError::DriverValidation { report },
        ) => report.diagnostics.clone(),
        _ => Vec::new(),
    }
}

fn transport_label(state: TransportState) -> &'static str {
    match state {
        TransportState::Stopped => "Stopped",
        TransportState::Playing => "Playing",
        TransportState::Paused => "Paused",
        _ => "Unknown",
    }
}
