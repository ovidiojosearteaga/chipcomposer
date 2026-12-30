//! Mockable playback controller surface for GUI/domain consumers.
//!
//! The mock records commands/events and performs generation-safe replacement
//! bookkeeping without threads or audio devices. The CPAL-backed real controller
//! remains an adapter-layer follow-up; this contract keeps GUI tests independent
//! of CPAL.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::command::{PreviewNoteCommand, PreviewStopCommand};
use crate::context::{PreparedRealtimeContext, TimelineIdentity};
use crate::monitor::MonitorSnapshot;

/// Transport state shown to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportState {
    /// Stopped at the scope start.
    Stopped,
    /// Playing.
    Playing,
    /// Paused at the last processed frame.
    Paused,
}

/// Coalesced UI playback state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackUiState {
    /// Current transport state.
    pub transport: TransportState,
    /// Current absolute CPU cycle.
    pub position_cycle: u64,
    /// Active snapshot generation.
    pub generation: u64,
    /// Installed timeline identity, if any.
    pub identity: Option<TimelineIdentity>,
}

/// Playback command submitted by the UI/control thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlaybackCommand {
    /// Start/resume.
    Play,
    /// Pause at the next processed frame.
    Pause,
    /// Stop and reset to scope start.
    Stop,
    /// Seek to an absolute CPU cycle.
    Seek {
        /// Absolute CPU cycle destination.
        cycle: u64,
        /// Seek policy.
        policy: crate::context::SeekPolicy,
    },
    /// Enable/disable looping.
    SetLoop {
        /// Requested loop state.
        enabled: bool,
    },
    /// Start a direct-APU note preview independent of timeline transport.
    ///
    /// This refines the proposed `PreviewNote` command in
    /// `docs/16-api-contracts.md` by carrying bounded precompiled register
    /// writes so the real-time path performs no allocation. Preview is direct
    /// APU audition only; it does not claim exported/target-driver support.
    PreviewNote(PreviewNoteCommand),
    /// Stop a direct-APU note preview on one channel independent of transport.
    ///
    /// This refines the proposed `PreviewStop` command in
    /// `docs/16-api-contracts.md` with bounded precompiled stop writes.
    PreviewStop(PreviewStopCommand),
    /// Emergency silence.
    PanicSilence,
}

/// Important controller event drained by the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineEvent {
    /// Transport changed.
    TransportChanged(TransportState),
    /// Coalesced position update.
    Position {
        /// Current CPU cycle.
        cycle: u64,
    },
    /// A prepared snapshot was installed.
    SnapshotInstalled(TimelineIdentity),
    /// A snapshot replacement was rejected.
    SnapshotRejected {
        /// Rejected identity.
        identity: TimelineIdentity,
        /// Failure kind.
        kind: ReplaceErrorKind,
    },
    /// A prepared snapshot was cancelled.
    SnapshotCancelled(TimelineIdentity),
    /// Underrun count update.
    Underrun {
        /// Count since the previous report.
        count: u32,
    },
    /// Queue overflow count update.
    QueueOverflow {
        /// Dropped command count.
        dropped: u32,
    },
    /// Device changed/lost.
    DeviceChanged,
    /// Engine error code.
    EngineError(u32),
}

/// Submission failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SubmitError {
    /// The bounded queue is full.
    #[error("playback command queue is full")]
    Full,
    /// The controller is closed.
    #[error("playback controller is closed")]
    Closed,
    /// The command is not supported by this controller.
    #[error("playback command is not supported")]
    Unsupported,
}

/// Replacement permit failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ReserveError {
    /// Another replacement is already pending.
    #[error("a replacement is already pending")]
    Busy,
}

/// Snapshot replacement failure kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplaceErrorKind {
    /// The permit was stale or already consumed.
    StalePermit,
    /// The controller is closed.
    Closed,
    /// The replacement identity did not match the permit generation.
    IdentityMismatch,
    /// The bounded replacement queue is full; the caller retains ownership.
    QueueFull,
    /// Another replacement is already reserved or pending installation.
    Busy,
}

/// Replacement failure returning ownership to the control thread.
pub struct ReplaceError {
    /// Failure kind.
    pub kind: ReplaceErrorKind,
    /// Returned prepared context.
    pub replacement: PreparedRealtimeContext,
    /// Returned permit.
    pub permit: ReplacementPermit,
}

/// Non-cloneable control-thread replacement reservation.
#[derive(Debug)]
pub struct ReplacementPermit {
    generation: u64,
}

impl ReplacementPermit {
    /// Construct a permit for a controller implementation.
    pub const fn new(generation: u64) -> Self {
        Self { generation }
    }

    /// Reserved generation.
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}

impl std::fmt::Debug for ReplaceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReplaceError")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Cancellation outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CancelOutcome {
    /// Cancellation was requested for a pending replacement.
    CancellationRequested,
    /// The replacement was already installed.
    AlreadyInstalled,
    /// No replacement was pending.
    NotPending,
}

/// Bounded event drain result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventDrain {
    /// Number of events copied.
    pub drained: usize,
    /// Events still queued.
    pub remaining: usize,
}

/// GUI-facing playback controller contract.
pub trait PlaybackController: Send + Sync {
    /// Submit a bounded command.
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError>;
    /// Reserve one replacement slot.
    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError>;
    /// Install a prepared context using a valid permit.
    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError>;
    /// Cancel a pending replacement.
    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome;
    /// Read coalesced UI state.
    fn latest_state(&self) -> PlaybackUiState;
    /// Drain important events into caller storage.
    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain;
    /// Latest coherent runtime audio monitor snapshot, when available.
    fn latest_monitor(&self) -> Option<MonitorSnapshot> {
        None
    }
}

struct MockState {
    transport: TransportState,
    position_cycle: u64,
    generation: u64,
    identity: Option<TimelineIdentity>,
    commands: VecDeque<PlaybackCommand>,
    events: VecDeque<EngineEvent>,
    command_capacity: usize,
    event_capacity: usize,
    pending: Option<(u64, Option<TimelineIdentity>)>,
    overflow_count: u32,
    inject_full: bool,
    closed: bool,
    monitor: Option<MonitorSnapshot>,
}

/// Scriptable, thread-safe mock controller for GUI/tests.
pub struct MockPlaybackController {
    state: Mutex<MockState>,
}

impl MockPlaybackController {
    /// Create a mock with bounded command/event queues.
    pub fn new(command_capacity: usize, event_capacity: usize) -> Self {
        Self {
            state: Mutex::new(MockState {
                transport: TransportState::Stopped,
                position_cycle: 0,
                generation: 0,
                identity: None,
                commands: VecDeque::new(),
                events: VecDeque::new(),
                command_capacity: command_capacity.max(1),
                event_capacity: event_capacity.max(1),
                pending: None,
                overflow_count: 0,
                inject_full: false,
                closed: false,
                monitor: None,
            }),
        }
    }

    /// Inject a full-queue failure for the next submissions.
    pub fn set_inject_full(&self, inject: bool) {
        self.state.lock().expect("mock lock").inject_full = inject;
    }

    /// Script the coalesced state.
    pub fn script_state(&self, transport: TransportState, position_cycle: u64) {
        let mut state = self.state.lock().expect("mock lock");
        state.transport = transport;
        state.position_cycle = position_cycle;
    }

    /// Advance the scripted position.
    pub fn advance_position(&self, cycles: u64) {
        let mut state = self.state.lock().expect("mock lock");
        state.position_cycle = state.position_cycle.saturating_add(cycles);
    }

    /// Number of queued commands.
    pub fn queued_commands(&self) -> usize {
        self.state.lock().expect("mock lock").commands.len()
    }

    /// Number of submissions rejected because the command queue was full.
    pub fn queue_overflow_count(&self) -> u32 {
        self.state.lock().expect("mock lock").overflow_count
    }

    /// Drain and return all queued commands for assertions.
    pub fn take_commands(&self) -> Vec<PlaybackCommand> {
        let mut state = self.state.lock().expect("mock lock");
        state.commands.drain(..).collect()
    }

    /// Inject one event.
    pub fn inject_event(&self, event: EngineEvent) {
        let mut state = self.state.lock().expect("mock lock");
        push_mock_event(&mut state, event);
    }

    /// Script the snapshot returned by [`PlaybackController::latest_monitor`].
    pub fn script_monitor(&self, monitor: Option<MonitorSnapshot>) {
        self.state.lock().expect("mock lock").monitor = monitor;
    }

    /// Close the controller; submissions/replacements fail closed.
    pub fn close(&self) {
        let mut state = self.state.lock().expect("mock lock");
        state.closed = true;
        state.pending = None;
    }
}

fn push_mock_event(state: &mut MockState, event: EngineEvent) {
    if state.events.len() >= state.event_capacity {
        state.events.pop_front();
    }
    state.events.push_back(event);
}

impl PlaybackController for MockPlaybackController {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
        let mut state = self.state.lock().expect("mock lock");
        if state.closed {
            return Err(SubmitError::Closed);
        }
        if state.inject_full || state.commands.len() >= state.command_capacity {
            state.overflow_count = state.overflow_count.saturating_add(1);
            push_mock_event(&mut state, EngineEvent::QueueOverflow { dropped: 1 });
            return Err(SubmitError::Full);
        }
        state.commands.push_back(command);
        match command {
            PlaybackCommand::Play => state.transport = TransportState::Playing,
            PlaybackCommand::Pause => state.transport = TransportState::Paused,
            PlaybackCommand::Stop => {
                state.transport = TransportState::Stopped;
                state.position_cycle = 0;
            }
            PlaybackCommand::Seek { cycle, .. } => state.position_cycle = cycle,
            PlaybackCommand::PreviewNote(_) | PlaybackCommand::PreviewStop(_) => {}
            PlaybackCommand::PanicSilence => state.transport = TransportState::Paused,
            _ => {}
        }
        Ok(())
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        let mut state = self.state.lock().expect("mock lock");
        if state.pending.is_some() {
            return Err(ReserveError::Busy);
        }
        state.generation = state.generation.saturating_add(1);
        state.pending = Some((state.generation, None));
        Ok(ReplacementPermit {
            generation: state.generation,
        })
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        let mut state = self.state.lock().expect("mock lock");
        if state.closed {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::Closed,
                replacement,
                permit,
            });
        }
        if state.pending.map(|(generation, _)| generation) != Some(permit.generation) {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::StalePermit,
                replacement,
                permit,
            });
        }
        let identity = replacement.identity;
        state.identity = Some(identity);
        state.pending = None;
        push_mock_event(&mut state, EngineEvent::SnapshotInstalled(identity));
        Ok(())
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        let mut state = self.state.lock().expect("mock lock");
        match state.pending {
            Some((_, None)) => {
                state.pending = None;
                push_mock_event(&mut state, EngineEvent::SnapshotCancelled(*identity));
                CancelOutcome::CancellationRequested
            }
            Some((_, Some(pending))) if pending == *identity => {
                state.pending = None;
                push_mock_event(&mut state, EngineEvent::SnapshotCancelled(*identity));
                CancelOutcome::CancellationRequested
            }
            Some(_) => CancelOutcome::NotPending,
            None => {
                if state.identity.as_ref() == Some(identity) {
                    CancelOutcome::AlreadyInstalled
                } else {
                    CancelOutcome::NotPending
                }
            }
        }
    }

    fn latest_state(&self) -> PlaybackUiState {
        let state = self.state.lock().expect("mock lock");
        PlaybackUiState {
            transport: state.transport,
            position_cycle: state.position_cycle,
            generation: state.generation,
            identity: state.identity,
        }
    }

    fn latest_monitor(&self) -> Option<MonitorSnapshot> {
        self.state.lock().expect("mock lock").monitor
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        let mut state = self.state.lock().expect("mock lock");
        let mut drained = 0;
        while let Some(event) = state.events.pop_front() {
            output.push(event);
            drained += 1;
        }
        EventDrain {
            drained,
            remaining: state.events.len(),
        }
    }
}
