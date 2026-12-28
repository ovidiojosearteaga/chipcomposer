mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::{
    DEFAULT_MOCK_SAMPLE_RATE, DeviceHandle, DeviceOpener, DeviceRecovery, DeviceStatus,
    EditorState, PlaybackError, PlaybackManager, PlaybackNotification,
};
use eframe::egui::{self, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
};
use nes_engine::{
    CancelOutcome, EngineEvent, EventDrain, MockPlaybackController, PlaybackCommand,
    PlaybackController, PlaybackUiState, PreparedRealtimeContext, ReplaceError, ReplaceErrorKind,
    ReplacementPermit, ReserveError, SubmitError, Timeline, TimelineIdentity, TransportState,
};

fn new_editor() -> EditorState {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    add_note(&mut editor, 0, 60);
    editor
}

fn add_note(editor: &mut EditorState, row: u32, midi: u8) {
    editor
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(row),
            note: Some(NoteEvent {
                value: NoteValue::Chromatic {
                    midi: MidiNote(midi),
                },
                articulation: Articulation::Normal,
            }),
        })
        .unwrap();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RecoveryCall {
    resume_cycle: u64,
    loop_enabled: bool,
    content_hash: [u8; 32],
}

struct RecoveryGate {
    armed: AtomicBool,
    entered_tx: Mutex<mpsc::Sender<()>>,
    release_rx: Mutex<mpsc::Receiver<()>>,
}

struct ScriptedState {
    transport: TransportState,
    position: u64,
    generation: u64,
    identity: Option<TimelineIdentity>,
    commands: Vec<PlaybackCommand>,
    events: VecDeque<EngineEvent>,
    pending: Option<(u64, Option<TimelineIdentity>)>,
    closed: bool,
    submit_error: Option<SubmitError>,
    recovery_script: VecDeque<Result<(), String>>,
    recovery_calls: Vec<RecoveryCall>,
    recovery_gate: Option<Arc<RecoveryGate>>,
}

struct ScriptedDevice {
    state: Mutex<ScriptedState>,
}

impl ScriptedDevice {
    fn new() -> Self {
        Self {
            state: Mutex::new(ScriptedState {
                transport: TransportState::Stopped,
                position: 0,
                generation: 0,
                identity: None,
                commands: Vec::new(),
                events: VecDeque::new(),
                pending: None,
                closed: false,
                submit_error: None,
                recovery_script: VecDeque::new(),
                recovery_calls: Vec::new(),
                recovery_gate: None,
            }),
        }
    }

    fn set_submit_error(&self, error: Option<SubmitError>) {
        self.state.lock().unwrap().submit_error = error;
    }

    fn script_state(&self, transport: TransportState, position: u64) {
        let mut state = self.state.lock().unwrap();
        state.transport = transport;
        state.position = position;
    }

    fn inject_event(&self, event: EngineEvent) {
        self.state.lock().unwrap().events.push_back(event);
    }

    fn set_recovery_script(&self, results: Vec<Result<(), String>>) {
        self.state.lock().unwrap().recovery_script = results.into();
    }

    fn set_recovery_gate(&self, gate: Arc<RecoveryGate>) {
        self.state.lock().unwrap().recovery_gate = Some(gate);
    }

    fn commands(&self) -> Vec<PlaybackCommand> {
        self.state.lock().unwrap().commands.clone()
    }

    fn recovery_calls(&self) -> Vec<RecoveryCall> {
        self.state.lock().unwrap().recovery_calls.clone()
    }

    fn transport(&self) -> TransportState {
        self.state.lock().unwrap().transport
    }
}

impl PlaybackController for ScriptedDevice {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
        let mut state = self.state.lock().unwrap();
        if state.closed {
            return Err(SubmitError::Closed);
        }
        if let Some(error) = state.submit_error {
            return Err(error);
        }
        state.commands.push(command);
        match command {
            PlaybackCommand::Play => state.transport = TransportState::Playing,
            PlaybackCommand::Pause => state.transport = TransportState::Paused,
            PlaybackCommand::Stop => {
                state.transport = TransportState::Stopped;
                state.position = 0;
            }
            PlaybackCommand::Seek { cycle, .. } => state.position = cycle,
            PlaybackCommand::PanicSilence => state.transport = TransportState::Paused,
            _ => {}
        }
        Ok(())
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        let mut state = self.state.lock().unwrap();
        if state.pending.is_some() {
            return Err(ReserveError::Busy);
        }
        state.generation = state.generation.saturating_add(1);
        state.pending = Some((state.generation, None));
        Ok(ReplacementPermit::new(state.generation))
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        let mut state = self.state.lock().unwrap();
        if state.closed {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::Closed,
                replacement,
                permit,
            });
        }
        if state.pending.map(|(generation, _)| generation) != Some(permit.generation()) {
            return Err(ReplaceError {
                kind: ReplaceErrorKind::StalePermit,
                replacement,
                permit,
            });
        }
        let identity = replacement.identity;
        state.identity = Some(identity);
        state.pending = None;
        state
            .events
            .push_back(EngineEvent::SnapshotInstalled(identity));
        Ok(())
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        let mut state = self.state.lock().unwrap();
        match state.pending.take() {
            Some(_) => {
                state
                    .events
                    .push_back(EngineEvent::SnapshotCancelled(*identity));
                CancelOutcome::CancellationRequested
            }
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
        let state = self.state.lock().unwrap();
        PlaybackUiState {
            transport: state.transport,
            position_cycle: state.position,
            generation: state.generation,
            identity: state.identity,
        }
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        let mut state = self.state.lock().unwrap();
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

impl DeviceRecovery for ScriptedDevice {
    fn recover(
        &self,
        timeline: Timeline,
        resume_cycle: u64,
        loop_enabled: bool,
    ) -> Result<(), String> {
        let gate = self.state.lock().unwrap().recovery_gate.clone();
        if let Some(gate) = gate
            && gate.armed.swap(false, Ordering::SeqCst)
        {
            let _ = gate.entered_tx.lock().unwrap().send(());
            let _ = gate.release_rx.lock().unwrap().recv();
        }
        let mut state = self.state.lock().unwrap();
        let result = state.recovery_script.pop_front().unwrap_or(Ok(()));
        let content_hash = timeline.content_hash();
        state.recovery_calls.push(RecoveryCall {
            resume_cycle,
            loop_enabled,
            content_hash,
        });
        if result.is_ok() {
            let identity = TimelineIdentity {
                content_hash,
                sample_rate: DEFAULT_MOCK_SAMPLE_RATE,
                region: timeline.region(),
            };
            state.closed = false;
            state.identity = Some(identity);
            state.generation = state.generation.saturating_add(1);
            state.transport = TransportState::Paused;
            state.position = resume_cycle;
            state.commands.clear();
        }
        result
    }
}

fn device_handle(device: &Arc<ScriptedDevice>) -> DeviceHandle {
    let controller: Arc<dyn PlaybackController> = device.clone();
    let recovery: Arc<dyn DeviceRecovery> = device.clone();
    DeviceHandle {
        controller,
        recovery: Some(recovery),
        sample_rate: DEFAULT_MOCK_SAMPLE_RATE,
        format: None,
        label: "Scripted",
        cpal: None,
        needs_worker_teardown: false,
    }
}

struct TrackedController {
    inner: Arc<ScriptedDevice>,
    drops: Arc<Mutex<Vec<ThreadId>>>,
}

impl Drop for TrackedController {
    fn drop(&mut self) {
        self.drops.lock().unwrap().push(std::thread::current().id());
    }
}

impl PlaybackController for TrackedController {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
        self.inner.submit(command)
    }

    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError> {
        self.inner.reserve_replacement()
    }

    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError> {
        self.inner.replace_context(replacement, permit)
    }

    fn cancel_replacement(&self, identity: &TimelineIdentity) -> CancelOutcome {
        self.inner.cancel_replacement(identity)
    }

    fn latest_state(&self) -> PlaybackUiState {
        self.inner.latest_state()
    }

    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
        self.inner.try_drain_events(output)
    }
}

struct TrackedRecovery {
    inner: Arc<ScriptedDevice>,
}

impl DeviceRecovery for TrackedRecovery {
    fn recover(
        &self,
        timeline: Timeline,
        resume_cycle: u64,
        loop_enabled: bool,
    ) -> Result<(), String> {
        self.inner.recover(timeline, resume_cycle, loop_enabled)
    }
}

fn tracked_handle(inner: &Arc<ScriptedDevice>) -> (DeviceHandle, Arc<Mutex<Vec<ThreadId>>>) {
    let drops = Arc::new(Mutex::new(Vec::new()));
    let controller: Arc<dyn PlaybackController> = Arc::new(TrackedController {
        inner: inner.clone(),
        drops: drops.clone(),
    });
    let recovery: Arc<dyn DeviceRecovery> = Arc::new(TrackedRecovery {
        inner: inner.clone(),
    });
    (
        DeviceHandle {
            controller,
            recovery: Some(recovery),
            sample_rate: DEFAULT_MOCK_SAMPLE_RATE,
            format: None,
            label: "Tracked",
            cpal: None,
            needs_worker_teardown: true,
        },
        drops,
    )
}

struct HandleOpener {
    handles: Mutex<VecDeque<DeviceHandle>>,
}

impl HandleOpener {
    fn new(handles: Vec<DeviceHandle>) -> Self {
        Self {
            handles: Mutex::new(handles.into()),
        }
    }
}

impl DeviceOpener for HandleOpener {
    fn open(&self, _timeline: Timeline, _loop_enabled: bool) -> Result<DeviceHandle, String> {
        self.handles
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "no scripted handle".to_owned())
    }
}

fn wait_for(
    manager: &mut PlaybackManager,
    editor: &EditorState,
    mut condition: impl FnMut(&PlaybackManager) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll_for_editor(editor);
        if condition(manager) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out; last_error={:?}, status={:?}, notice={:?}",
            manager.last_error(),
            manager.device_status(),
            manager.notice()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn fault_device(manager: &mut PlaybackManager, device: &Arc<ScriptedDevice>, position: u64) {
    device.script_state(TransportState::Playing, position);
    device.inject_event(EngineEvent::DeviceChanged);
    manager.poll();
    assert!(!manager.has_controller());
    assert_eq!(manager.transport(), TransportState::Stopped);
    assert_eq!(manager.faulted_position(), Some(position));
}

fn create_faulted_playing_manager() -> (EditorState, Arc<ScriptedDevice>, PlaybackManager) {
    let editor = new_editor();
    let device = Arc::new(ScriptedDevice::new());
    let mut manager = PlaybackManager::with_device_handle(device_handle(&device));
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    assert_eq!(manager.transport(), TransportState::Playing);
    fault_device(&mut manager, &device, 123_456);
    (editor, device, manager)
}

#[test]
fn device_failure_during_playback_preserves_last_acknowledged_position_and_recovers() {
    let editor = new_editor();
    let before_project = editor.project().unwrap().clone();
    let device = Arc::new(ScriptedDevice::new());
    let mut manager = PlaybackManager::with_device_handle(device_handle(&device));
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    assert_eq!(manager.transport(), TransportState::Playing);
    let timeline_hash = manager.compile_summary().unwrap().identity.timeline_hash;

    device.script_state(TransportState::Playing, 654_321);
    device.inject_event(EngineEvent::DeviceChanged);
    manager.poll();
    assert!(!manager.has_controller());
    assert_eq!(manager.transport(), TransportState::Stopped);
    assert_eq!(manager.faulted_position(), Some(654_321));
    assert_eq!(manager.position_cycle(), 654_321);
    assert_eq!(
        manager.device_status(),
        DeviceStatus::Faulted {
            position: 654_321,
            recoverable: true,
            message: manager.last_error().unwrap().to_owned(),
        }
    );
    assert!(manager.can_recover_device());
    assert_eq!(editor.project().unwrap(), &before_project);
    let _ = manager.drain_notifications();

    device.set_recovery_script(vec![Ok(())]);
    manager.request_recover_device(&editor, None).unwrap();
    assert!(manager.is_recovering_device());
    assert_eq!(
        manager.device_status(),
        DeviceStatus::Recovering { position: 654_321 }
    );
    assert!(!manager.has_controller());

    wait_for(&mut manager, &editor, |manager| {
        !manager.is_recovering_device() && manager.has_controller()
    });
    assert_eq!(manager.transport(), TransportState::Playing);
    assert_eq!(manager.position_cycle(), 654_321);
    assert!(manager.last_error().is_none());
    let calls = device.recovery_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].resume_cycle, 654_321);
    assert_eq!(calls[0].content_hash, timeline_hash);
    assert!(
        manager.negotiated_format().is_none(),
        "scripted handle has no negotiated native format"
    );
    assert_eq!(editor.project().unwrap(), &before_project);
    let notifications = manager.drain_notifications();
    assert!(notifications.iter().any(|notification| matches!(
        notification,
        PlaybackNotification::DeviceRecovered { position } if *position == 654_321
    )));
}

#[test]
fn failed_recovery_preserves_state_for_retry() {
    let (editor, device, mut manager) = create_faulted_playing_manager();
    let before_project = editor.project().unwrap().clone();
    device.set_recovery_script(vec![Err("device busy".to_owned()), Ok(())]);

    manager.request_recover_device(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_recovering_device()
    });
    assert!(manager.last_error().is_some_and(|message| {
        message.contains("device recovery failed") && message.contains("device busy")
    }));
    assert!(!manager.has_controller());
    assert_eq!(manager.faulted_position(), Some(123_456));
    assert!(manager.can_recover_device());
    assert!(matches!(
        manager.device_status(),
        DeviceStatus::Faulted {
            position: 123_456,
            recoverable: true,
            ..
        }
    ));
    assert_eq!(editor.project().unwrap(), &before_project);

    // Retrying uses the same preserved acknowledged position.
    manager.request_recover_device(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_recovering_device() && manager.has_controller()
    });
    assert_eq!(manager.position_cycle(), 123_456);
    assert_eq!(manager.transport(), TransportState::Playing);
    let calls = device.recovery_calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.resume_cycle == 123_456));
}

#[test]
fn recovery_resume_command_failure_is_reported_and_then_recovers_on_play() {
    let (editor, device, mut manager) = create_faulted_playing_manager();
    device.set_recovery_script(vec![Ok(())]);
    device.set_submit_error(Some(SubmitError::Full));

    manager.request_recover_device(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_recovering_device()
    });
    assert!(manager.has_controller());
    assert_eq!(manager.position_cycle(), 123_456);
    assert!(
        manager
            .last_error()
            .is_some_and(|message| message.contains("playback resume failed")),
        "resume command failure must be reported, got {:?}",
        manager.last_error()
    );
    assert_eq!(manager.transport(), TransportState::Paused);
    assert_eq!(device.transport(), TransportState::Paused);

    device.set_submit_error(None);
    manager.play(&editor, None).unwrap();
    assert_eq!(manager.transport(), TransportState::Playing);
    assert_eq!(manager.position_cycle(), 123_456);
}

struct OpenGate {
    armed: AtomicBool,
    entered_tx: Mutex<mpsc::Sender<()>>,
    release_rx: Mutex<mpsc::Receiver<()>>,
}

struct ScriptedOpener {
    devices: Mutex<VecDeque<Arc<ScriptedDevice>>>,
    gate: Option<Arc<OpenGate>>,
    calls: AtomicUsize,
}

impl ScriptedOpener {
    fn new(devices: Vec<Arc<ScriptedDevice>>, gate: Option<Arc<OpenGate>>) -> Self {
        Self {
            devices: Mutex::new(devices.into()),
            gate,
            calls: AtomicUsize::new(0),
        }
    }
}

impl DeviceOpener for ScriptedOpener {
    fn open(&self, _timeline: Timeline, _loop_enabled: bool) -> Result<DeviceHandle, String> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        if call == 1
            && let Some(gate) = &self.gate
            && gate.armed.swap(false, Ordering::SeqCst)
        {
            let _ = gate.entered_tx.lock().unwrap().send(());
            let _ = gate.release_rx.lock().unwrap().recv();
        }
        let device = self
            .devices
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "no scripted device".to_owned())?;
        Ok(device_handle(&device))
    }
}

fn make_open_gate() -> (Arc<OpenGate>, mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let gate = Arc::new(OpenGate {
        armed: AtomicBool::new(true),
        entered_tx: Mutex::new(entered_tx),
        release_rx: Mutex::new(release_rx),
    });
    (gate, entered_rx, release_tx)
}

#[test]
fn stale_open_completion_is_discarded_and_newer_open_installs() {
    let mut editor = new_editor();
    let stale_device = Arc::new(ScriptedDevice::new());
    let newer_device = Arc::new(ScriptedDevice::new());
    let (gate, entered_rx, release_tx) = make_open_gate();
    let opener = Arc::new(ScriptedOpener::new(
        vec![stale_device.clone(), newer_device.clone()],
        Some(gate),
    ));
    let mut manager = PlaybackManager::with_opener(opener);

    manager.play(&editor, None).unwrap();
    assert!(manager.is_opening_device());
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("first open entered");

    // Replace the project while the old open is in flight, then request a new
    // open for the replacement revision.
    editor.new_project().unwrap();
    add_note(&mut editor, 4, 64);
    manager.on_project_replaced();
    manager.play(&editor, None).unwrap();
    assert!(manager.is_opening_device());

    release_tx.send(()).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_opening_device() && manager.has_controller()
    });
    assert!(
        stale_device.commands().is_empty(),
        "obsolete open result must never receive playback commands"
    );
    assert_eq!(manager.transport(), TransportState::Playing);
    assert!(
        !newer_device.commands().is_empty(),
        "newer open result must be installed and started"
    );
}

#[test]
fn dropping_manager_cancels_pending_open_without_blocking_or_playing() {
    let editor = new_editor();
    let stale_device = Arc::new(ScriptedDevice::new());
    let (gate, entered_rx, release_tx) = make_open_gate();
    let opener = Arc::new(ScriptedOpener::new(vec![stale_device.clone()], Some(gate)));
    let mut manager = PlaybackManager::with_opener(opener);
    manager.play(&editor, None).unwrap();
    assert!(manager.is_opening_device());
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("open entered");

    let started = Instant::now();
    drop(manager);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "dropping manager must not join a blocked host device open"
    );
    release_tx.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        stale_device.commands().is_empty(),
        "cancelled open must not start obsolete playback"
    );
    assert_eq!(stale_device.transport(), TransportState::Stopped);
}

fn make_recovery_gate() -> (Arc<RecoveryGate>, mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let gate = Arc::new(RecoveryGate {
        armed: AtomicBool::new(true),
        entered_tx: Mutex::new(entered_tx),
        release_rx: Mutex::new(release_rx),
    });
    (gate, entered_rx, release_tx)
}

#[test]
fn stop_cancels_pending_recovery_without_installing_obsolete_backend() {
    let (editor, device, mut manager) = create_faulted_playing_manager();
    let (gate, entered_rx, release_tx) = make_recovery_gate();
    device.set_recovery_gate(gate);
    device.set_recovery_script(vec![Ok(())]);

    manager.request_recover_device(&editor, None).unwrap();
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("recovery entered");
    manager.stop().unwrap();
    assert!(!manager.is_recovering_device());
    release_tx.send(()).unwrap();
    for _ in 0..20 {
        manager.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!manager.has_controller());
    assert_eq!(manager.device_status(), DeviceStatus::Idle);
    assert_eq!(device.transport(), TransportState::Paused);
    let notifications = manager.drain_notifications();
    assert!(!notifications.iter().any(|notification| {
        matches!(notification, PlaybackNotification::DeviceRecovered { .. })
    }));
}

#[test]
fn project_replacement_invalidates_pending_recovery_and_never_installs_it() {
    let (mut editor, device, mut manager) = create_faulted_playing_manager();
    let (gate, entered_rx, release_tx) = make_recovery_gate();
    device.set_recovery_gate(gate);
    device.set_recovery_script(vec![Ok(())]);

    manager.request_recover_device(&editor, None).unwrap();
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("recovery entered");
    editor.new_project().unwrap();
    manager.on_project_replaced();
    release_tx.send(()).unwrap();
    for _ in 0..20 {
        manager.poll_for_editor(&editor);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!manager.has_controller());
    assert_eq!(manager.device_status(), DeviceStatus::Idle);
    assert_eq!(device.transport(), TransportState::Paused);
    assert!(
        !device
            .commands()
            .iter()
            .any(|command| matches!(command, PlaybackCommand::Play))
    );
}

#[test]
fn async_compile_and_play_use_background_results_matching_current_revision() {
    let editor = new_editor();
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut manager = PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    manager.request_compile(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_compiling() && manager.compile_summary().is_some()
    });
    let summary = manager.compile_summary().unwrap().clone();
    assert_eq!(summary.revision, editor.revision().unwrap());
    assert!(manager.compile_summary().is_some());

    // Async Play compiles/prepares and installs generation-safely.
    manager.request_play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        !manager.is_compiling()
            && !manager.is_preparing()
            && manager.transport() == TransportState::Playing
    });
    let identity = mock
        .latest_state()
        .identity
        .expect("async play installed a snapshot");
    assert_eq!(identity.content_hash, summary.identity.timeline_hash);
}

#[test]
fn stale_async_compile_result_cannot_overwrite_newer_edit() {
    let mut editor = new_editor();
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut manager = PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    manager.request_compile(&editor, None).unwrap();
    add_note(&mut editor, 4, 64);
    manager.on_project_edited();
    let revision_after_edit = editor.revision().unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll_for_editor(&editor);
        if !manager.is_compiling() {
            break;
        }
        assert!(Instant::now() < deadline, "compile worker did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(manager.compile_summary().is_none());
    assert_eq!(editor.revision(), Some(revision_after_edit));
    assert!(mock.latest_state().identity.is_none());
}

#[test]
fn async_play_submission_failure_preserves_project_and_reports_error() {
    let editor = new_editor();
    let device = Arc::new(ScriptedDevice::new());
    let before = editor.project().unwrap().clone();
    let opener = Arc::new(ScriptedOpener::new(
        vec![device.clone(), device.clone()],
        None,
    ));
    let mut manager = PlaybackManager::with_opener(opener);
    device.set_submit_error(Some(SubmitError::Full));

    manager.request_play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.compile_summary().is_some()
            && !manager.is_opening_device()
            && !manager.is_compiling()
            && !manager.is_preparing()
            && manager.last_error().is_some()
    });
    assert!(manager.last_error().is_some_and(|message| {
        message.contains("playback command queue is full")
            || message.contains("failed to start playback")
    }));
    assert!(
        !manager.has_controller(),
        "failed Play submission must fail closed for a freshly opened device"
    );
    assert_eq!(manager.transport(), TransportState::Stopped);
    assert_eq!(editor.project().unwrap(), &before);

    device.set_submit_error(None);
    manager.request_play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.has_controller() && manager.transport() == TransportState::Playing
    });
    assert_eq!(editor.project().unwrap(), &before);
}

fn wait_for_drops(drops: &Arc<Mutex<Vec<ThreadId>>>) -> ThreadId {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(thread_id) = drops.lock().unwrap().first().copied() {
            return thread_id;
        }
        assert!(
            Instant::now() < deadline,
            "teardown worker did not drop handle"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn play_after_fault_tears_down_recoverable_handle_on_worker_thread() {
    let editor = new_editor();
    let tracked_device = Arc::new(ScriptedDevice::new());
    let (tracked, drops) = tracked_handle(&tracked_device);
    let replacement = Arc::new(ScriptedDevice::new());
    let opener = Arc::new(HandleOpener::new(vec![
        tracked,
        device_handle(&replacement),
    ]));
    let mut manager = PlaybackManager::with_opener(opener);
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.has_controller() && manager.transport() == TransportState::Playing
    });

    tracked_device.script_state(TransportState::Playing, 444_444);
    tracked_device.inject_event(EngineEvent::DeviceChanged);
    manager.poll();
    assert!(!manager.has_controller());
    assert_eq!(manager.faulted_position(), Some(444_444));
    assert!(drops.lock().unwrap().is_empty());

    // Play after fault cancels the faulted recovery path and opens a fresh
    // device; the old handle must be torn down on a worker thread.
    manager.play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.has_controller() && manager.transport() == TransportState::Playing
    });
    let drop_thread = wait_for_drops(&drops);
    assert_ne!(
        drop_thread,
        std::thread::current().id(),
        "recoverable faulted handle was dropped on the GUI/control thread"
    );
    assert_eq!(manager.faulted_position(), None);
    assert_eq!(
        manager.device_status(),
        DeviceStatus::Ready { label: "Scripted" }
    );
    assert!(!replacement.commands().is_empty());
}

#[test]
fn concurrent_recovery_and_play_discards_stale_recovery_and_tears_down_off_thread() {
    let editor = new_editor();
    let tracked_device = Arc::new(ScriptedDevice::new());
    let (tracked, drops) = tracked_handle(&tracked_device);
    let replacement = Arc::new(ScriptedDevice::new());
    let opener = Arc::new(HandleOpener::new(vec![
        tracked,
        device_handle(&replacement),
    ]));
    let mut manager = PlaybackManager::with_opener(opener);
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.has_controller() && manager.transport() == TransportState::Playing
    });

    tracked_device.script_state(TransportState::Playing, 999_999);
    tracked_device.inject_event(EngineEvent::DeviceChanged);
    manager.poll();
    assert_eq!(manager.faulted_position(), Some(999_999));
    let _ = manager.drain_notifications();

    let (gate, entered_rx, release_tx) = make_recovery_gate();
    tracked_device.set_recovery_gate(gate);
    tracked_device.set_recovery_script(vec![Ok(())]);
    manager.request_recover_device(&editor, None).unwrap();
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("recovery entered");

    // Play while recovery is in flight must cancel recovery, install the new
    // device, and tear down the stale recoverable handle off-thread later.
    manager.play(&editor, None).unwrap();
    wait_for(&mut manager, &editor, |manager| {
        manager.has_controller()
            && manager.transport() == TransportState::Playing
            && !manager.is_recovering_device()
    });
    assert!(drops.lock().unwrap().is_empty());
    assert_eq!(manager.faulted_position(), None);
    assert!(!replacement.commands().is_empty());

    release_tx.send(()).unwrap();
    for _ in 0..20 {
        manager.poll_for_editor(&editor);
        std::thread::sleep(Duration::from_millis(5));
    }
    let drop_thread = wait_for_drops(&drops);
    assert_ne!(
        drop_thread,
        std::thread::current().id(),
        "stale recovered handle was dropped on the GUI/control thread"
    );
    assert_eq!(
        manager.device_status(),
        DeviceStatus::Ready { label: "Scripted" }
    );
    assert_eq!(manager.transport(), TransportState::Playing);
    assert_ne!(
        manager.position_cycle(),
        999_999,
        "obsolete recovery must not overwrite the newly opened device position"
    );
    assert_eq!(tracked_device.transport(), TransportState::Paused);
    assert!(!manager.drain_notifications().iter().any(|notification| {
        matches!(notification, PlaybackNotification::DeviceRecovered { .. })
    }));
}

#[test]
fn recovery_unavailable_without_fault_or_for_plain_controller_is_explicit() {
    let editor = new_editor();
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut manager = PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    assert!(matches!(
        manager.request_recover_device(&editor, None),
        Err(PlaybackError::RecoveryUnavailable(_))
    ));

    mock.inject_event(EngineEvent::DeviceChanged);
    manager.poll();
    assert!(!manager.has_controller());
    assert_eq!(manager.faulted_position(), Some(0));
    assert!(!manager.can_recover_device());
    assert!(matches!(
        manager.request_recover_device(&editor, None),
        Err(PlaybackError::RecoveryUnavailable(_))
    ));
}

#[test]
fn ui_exposes_fault_status_and_recovery_control() {
    let mut state = AppState::new();
    state.panels.editor.new_project().unwrap();
    {
        let PanelsStateFields {
            editor,
            tracker,
            piano_roll,
            ..
        } = PanelsStateFields::from_state(&mut state);
        if let Some(project) = editor.project() {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
    }
    let device = Arc::new(ScriptedDevice::new());
    let mut manager = PlaybackManager::with_device_handle(device_handle(&device));
    manager.compile(&state.panels.editor, None).unwrap();
    manager.play(&state.panels.editor, None).unwrap();
    fault_device(&mut manager, &device, 222_222);
    device.set_recovery_script(vec![Ok(())]);
    state.panels.playback = manager;

    let mut harness: Harness<'static, AppState> = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state);
    harness.run();
    assert!(harness.state().panels.playback.can_recover_device());
    assert!(
        harness
            .query_all_by_label_contains("Audio device faulted at cycle 222222")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Audio device faulted at cycle 222222 (recoverable: true)")
            .next()
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Recover audio device")
        .click();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if harness.state().panels.playback.has_controller()
            && harness.state().panels.playback.transport() == TransportState::Playing
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "recovery UI did not recover device: {:?}",
            harness.state().panels.playback.last_error()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(harness.state().panels.playback.position_cycle(), 222_222);
}

struct PanelsStateFields<'a> {
    editor: &'a mut EditorState,
    tracker: &'a mut chipcomposer_gui::TrackerState,
    piano_roll: &'a mut chipcomposer_gui::PianoRollState,
}

impl<'a> PanelsStateFields<'a> {
    fn from_state(state: &'a mut AppState) -> Self {
        let panels = &mut state.panels;
        Self {
            editor: &mut panels.editor,
            tracker: &mut panels.tracker,
            piano_roll: &mut panels.piano_roll,
        }
    }
}
