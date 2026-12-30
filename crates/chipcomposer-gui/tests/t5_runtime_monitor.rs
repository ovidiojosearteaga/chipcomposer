mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::editor::EditorState;
use chipcomposer_gui::{
    DeviceHandle, DeviceOpener, LIVE_MONITOR_SCOPE_BINS, LiveMonitorState, PlaybackManager,
};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_audio_output::AudioOutputConfig;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
};
use nes_engine::{
    CancelOutcome, ChannelLevels, EngineEvent, EventDrain, MockPlaybackController, MonitorSnapshot,
    PlaybackCommand, PlaybackController, PlaybackUiState, PreparedRealtimeContext, ReplaceError,
    ReplacementPermit, ReserveError, SubmitError, TimelineIdentity, TransportState,
};
use nes_hardware::Channel;

fn new_project_editor() -> EditorState {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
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

fn monitor_snapshot(
    sequence: u64,
    generation: u64,
    stream_epoch: u64,
    peak: u16,
    pulse1: u16,
) -> MonitorSnapshot {
    MonitorSnapshot {
        post_mix_peak: peak,
        post_mix_rms: peak / 2,
        channel_levels: ChannelLevels {
            pulse1,
            ..ChannelLevels::ZERO
        },
        sequence,
        generation,
        stream_epoch,
        valid: true,
    }
}

#[test]
fn mock_live_monitor_is_live_only_for_current_playing_state_and_bounded() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut manager = PlaybackManager::with_mock_controller(mock.clone(), 48_000);
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    let generation = mock.latest_state().generation;
    mock.script_monitor(Some(monitor_snapshot(1, generation, 0, 10_000, 65_535)));
    manager.poll();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Live(snapshot) if snapshot.post_mix_peak == 10_000
    ));
    assert_eq!(manager.live_monitor_scope(), &[10_000]);

    mock.script_monitor(Some(monitor_snapshot(2, generation, 0, 20_000, 32_768)));
    manager.poll();
    assert_eq!(manager.live_monitor_scope(), &[10_000, 20_000]);

    // Bounded history: only the most recent LIVE_MONITOR_SCOPE_BINS samples are kept.
    for step in 0..100u64 {
        let peak = 20_001 + step as u16;
        mock.script_monitor(Some(monitor_snapshot(
            3 + step,
            generation,
            0,
            peak,
            32_768,
        )));
        manager.poll();
    }
    let scope = manager.live_monitor_scope();
    assert_eq!(scope.len(), LIVE_MONITOR_SCOPE_BINS);
    assert_eq!(scope.last().copied(), Some(20_100));

    // Generation-mismatched or invalid snapshots are never presented as live.
    mock.script_monitor(Some(monitor_snapshot(
        200,
        generation + 1,
        0,
        50_000,
        65_535,
    )));
    manager.poll();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("stale")
    ));
    assert!(manager.live_monitor_scope().is_empty());

    let mut invalid = monitor_snapshot(201, generation, 0, 50_000, 65_535);
    invalid.valid = false;
    mock.script_monitor(Some(invalid));
    manager.poll();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("stale")
    ));

    // Transient underrun is non-destructive; live monitoring continues.
    mock.script_monitor(Some(monitor_snapshot(202, generation, 0, 30_000, 40_000)));
    mock.inject_event(EngineEvent::Underrun { count: 2 });
    manager.poll();
    assert!(manager.has_controller());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Live(snapshot) if snapshot.post_mix_peak == 30_000
    ));

    // Pause/stop clear live readings and bounded history.
    manager.pause().unwrap();
    assert_eq!(manager.transport(), TransportState::Paused);
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("not playing")
    ));
    assert!(manager.live_monitor_scope().is_empty());

    manager.play(&editor, None).unwrap();
    assert!(
        matches!(manager.live_monitor(), LiveMonitorState::Inactive { .. }),
        "resuming must not reuse a pre-pause snapshot sequence as live"
    );
    mock.script_monitor(Some(monitor_snapshot(203, generation, 0, 31_000, 40_000)));
    manager.poll();
    assert!(matches!(manager.live_monitor(), LiveMonitorState::Live(_)));

    manager.stop().unwrap();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    assert!(manager.live_monitor_scope().is_empty());

    // Fatal device failure removes the live monitor and preserves the project.
    let project_before = editor.project().unwrap().clone();
    let mock2 = Arc::new(MockPlaybackController::new(32, 64));
    let mut faulted = PlaybackManager::with_mock_controller(mock2.clone(), 48_000);
    faulted.compile(&editor, None).unwrap();
    faulted.play(&editor, None).unwrap();
    let faulted_generation = mock2.latest_state().generation;
    mock2.script_monitor(Some(monitor_snapshot(
        1,
        faulted_generation,
        0,
        12_000,
        10_000,
    )));
    faulted.poll();
    assert!(matches!(faulted.live_monitor(), LiveMonitorState::Live(_)));
    mock2.inject_event(EngineEvent::DeviceChanged);
    faulted.poll();
    assert!(!faulted.has_controller());
    assert!(matches!(
        faulted.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("faulted")
    ));
    assert!(faulted.live_monitor_scope().is_empty());
    assert_eq!(editor.project().unwrap(), &project_before);
}

#[test]
fn unsupported_mock_backend_is_distinguished_from_projection_views() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut manager = PlaybackManager::with_mock_controller(mock, 48_000);
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    manager.poll();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Unsupported { .. }
    ));
    assert!(manager.output_activity_scope().is_some());
    assert!(manager.live_monitor_scope().is_empty());
}

#[test]
fn seeking_pauses_live_monitor_until_acknowledged() {
    struct HoldSeekController {
        inner: Arc<MockPlaybackController>,
        pending_seek: Mutex<Option<u64>>,
    }

    impl HoldSeekController {
        fn new(inner: Arc<MockPlaybackController>) -> Self {
            Self {
                inner,
                pending_seek: Mutex::new(None),
            }
        }

        fn acknowledge_seek(&self) {
            *self.pending_seek.lock().unwrap() = None;
        }
    }

    impl PlaybackController for HoldSeekController {
        fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError> {
            let result = self.inner.submit(command);
            if result.is_ok()
                && let PlaybackCommand::Seek { cycle, .. } = command
            {
                *self.pending_seek.lock().unwrap() = Some(cycle);
            }
            result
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
            let mut state = self.inner.latest_state();
            if let Some(target) = *self.pending_seek.lock().unwrap() {
                state.position_cycle = target.saturating_sub(1);
            }
            state
        }

        fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain {
            self.inner.try_drain_events(output)
        }

        fn latest_monitor(&self) -> Option<MonitorSnapshot> {
            self.inner.latest_monitor()
        }
    }

    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let controller = Arc::new(HoldSeekController::new(mock.clone()));
    let mut manager = PlaybackManager::with_controller(controller.clone(), 48_000, "HoldSeek");
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();
    let generation = mock.latest_state().generation;
    mock.script_monitor(Some(monitor_snapshot(1, generation, 0, 18_000, 12_000)));
    manager.poll();
    assert!(matches!(manager.live_monitor(), LiveMonitorState::Live(_)));

    manager.seek_cycle(50_000).unwrap();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("seek")
    ));
    assert!(manager.live_monitor_scope().is_empty());

    controller.acknowledge_seek();
    mock.script_monitor(Some(monitor_snapshot(2, generation, 0, 19_000, 13_000)));
    manager.poll();
    assert!(matches!(manager.live_monitor(), LiveMonitorState::Live(_)));
    assert!(!manager.live_monitor_scope().is_empty());
}

#[test]
fn monitor_modal_shows_live_audio_separately_from_projections() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut state = AppState::new();
    state.panels.editor = editor;
    state.panels.playback = PlaybackManager::with_mock_controller(mock.clone(), 48_000);
    state
        .panels
        .playback
        .compile(&state.panels.editor, None)
        .unwrap();
    state
        .panels
        .playback
        .play(&state.panels.editor, None)
        .unwrap();
    let generation = mock.latest_state().generation;
    mock.script_monitor(Some(monitor_snapshot(1, generation, 0, 40_000, 65_535)));
    state.panels.playback.poll();
    state.show_monitor = true;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state);
    harness.run_steps(3);
    assert!(
        harness
            .query_all_by_label_contains("Runtime monitor: LIVE")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Live runtime post-mix peak")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Live runtime channel P1 Pulse 1 level")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("compiled projection, not live audio")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("project projection, not live audio levels")
            .next()
            .is_some()
    );

    // Pausing removes live measurements while projections remain labeled.
    harness.state_mut().panels.playback.pause().unwrap();
    harness.run_steps(3);
    assert!(
        harness
            .query_all_by_label_contains("Runtime monitor: inactive")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Runtime monitor: LIVE")
            .next()
            .is_none()
    );

    // A controller with no runtime monitor is explicitly unsupported, not live.
    let mut unsupported_state = AppState::new();
    unsupported_state.panels.editor = new_project_editor();
    add_note(&mut unsupported_state.panels.editor, 0, 60);
    let mock2 = Arc::new(MockPlaybackController::new(32, 64));
    unsupported_state.panels.playback = PlaybackManager::with_mock_controller(mock2, 48_000);
    unsupported_state
        .panels
        .playback
        .compile(&unsupported_state.panels.editor, None)
        .unwrap();
    unsupported_state
        .panels
        .playback
        .play(&unsupported_state.panels.editor, None)
        .unwrap();
    unsupported_state.panels.playback.poll();
    unsupported_state.show_monitor = true;
    let mut harness2 = Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, unsupported_state);
    harness2.run_steps(3);
    assert!(
        harness2
            .query_all_by_label_contains("Runtime monitor: unavailable")
            .next()
            .is_some()
    );
    assert!(
        harness2
            .query_all_by_label_contains("Runtime monitor: LIVE")
            .next()
            .is_none()
    );
}

struct OpenGate {
    armed: AtomicBool,
    entered_tx: Mutex<mpsc::Sender<()>>,
    release_rx: Mutex<mpsc::Receiver<()>>,
}

struct GateOpener {
    devices: Mutex<VecDeque<Arc<MockPlaybackController>>>,
    gate: Option<Arc<OpenGate>>,
    label: &'static str,
    completed: AtomicUsize,
}

impl GateOpener {
    fn new(
        devices: Vec<Arc<MockPlaybackController>>,
        gate: Option<Arc<OpenGate>>,
        label: &'static str,
    ) -> Self {
        Self {
            devices: Mutex::new(devices.into()),
            gate,
            label,
            completed: AtomicUsize::new(0),
        }
    }
}

impl DeviceOpener for GateOpener {
    fn open(
        &self,
        _timeline: nes_engine::Timeline,
        _loop_enabled: bool,
    ) -> Result<DeviceHandle, String> {
        if let Some(gate) = &self.gate
            && gate.armed.swap(false, Ordering::SeqCst)
        {
            let _ = gate.entered_tx.lock().unwrap().send(());
            let _ = gate.release_rx.lock().unwrap().recv();
        }
        let mock = self
            .devices
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "no scripted device".to_owned())?;
        self.completed.fetch_add(1, Ordering::SeqCst);
        let controller: Arc<dyn PlaybackController> = mock;
        Ok(DeviceHandle::mock(controller, 48_000, self.label))
    }
}

fn make_gate() -> (Arc<OpenGate>, mpsc::Receiver<()>, mpsc::Sender<()>) {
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
fn device_selection_configuration_is_not_active_until_opened_and_stale_open_is_discarded() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let project_before = editor.project().unwrap().clone();
    let mock_a = Arc::new(MockPlaybackController::new(32, 64));
    let mock_b = Arc::new(MockPlaybackController::new(32, 64));
    let mock_c = Arc::new(MockPlaybackController::new(32, 64));

    let (gate_b, entered_b, release_b) = make_gate();
    let opener_a = Arc::new(GateOpener::new(vec![mock_a.clone()], None, "DeviceA"));
    let opener_b = Arc::new(GateOpener::new(
        vec![mock_b.clone()],
        Some(gate_b),
        "DeviceB",
    ));
    let opener_c = Arc::new(GateOpener::new(vec![mock_c.clone()], None, "DeviceC"));

    let mut manager = PlaybackManager::with_opener(opener_a.clone());
    manager.compile(&editor, None).unwrap();
    manager.configure_output_with_opener(opener_b.clone(), Some("Device B".to_owned()));
    assert_eq!(manager.configured_output_device(), Some("Device B"));
    assert!(!manager.has_controller());
    assert_eq!(format!("{:?}", manager.device_status()), "Idle");
    assert!(manager.negotiated_format().is_none());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    assert!(manager.live_monitor_scope().is_empty());
    assert_eq!(editor.project().unwrap(), &project_before);

    // Request Play: Device B open is blocked on the test gate, so the GUI must
    // report Opening (not Ready/active) and must not show live audio.
    manager.play(&editor, None).unwrap();
    entered_b
        .recv_timeout(Duration::from_secs(5))
        .expect("open entered");
    manager.poll();
    assert!(manager.is_opening_device());
    assert!(matches!(
        manager.device_status(),
        chipcomposer_gui::DeviceStatus::Opening
    ));
    assert!(!manager.has_controller());
    assert!(manager.negotiated_format().is_none());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { reason } if reason.contains("opening")
    ));

    // Select Device C while Device B is still in flight. The obsolete B open
    // result must be discarded and must never become active or receive Play.
    manager.configure_output_with_opener(opener_c.clone(), Some("Device C".to_owned()));
    assert_eq!(manager.configured_output_device(), Some("Device C"));
    assert!(!manager.is_opening_device());
    assert!(!manager.has_controller());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    let _ = release_b.send(());
    let deadline = Instant::now() + Duration::from_secs(5);
    while opener_b.completed.load(Ordering::SeqCst) < 1 {
        assert!(Instant::now() < deadline, "Device B open did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
    manager.poll();
    assert!(!manager.has_controller());
    assert!(
        mock_b.queued_commands() == 0,
        "stale device B received commands"
    );

    // Play now opens/installs Device C and only then reports live monitoring.
    manager.play(&editor, None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll();
        if manager.has_controller() && manager.transport() == TransportState::Playing {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Device C did not become ready: error={:?}, status={:?}",
            manager.last_error(),
            manager.device_status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(manager.configured_output_device(), Some("Device C"));
    assert!(matches!(
        manager.device_status(),
        chipcomposer_gui::DeviceStatus::Ready { label: "DeviceC" }
    ));
    let device_c_generation = mock_c.latest_state().generation;
    mock_c.script_monitor(Some(monitor_snapshot(
        1,
        device_c_generation,
        0,
        25_000,
        20_000,
    )));
    manager.poll();
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Live(snapshot) if snapshot.post_mix_peak == 25_000
    ));

    // Reconfiguring tears down the active device and clears live readings.
    manager.configure_output_with_opener(opener_a, Some("Device A".to_owned()));
    assert!(!manager.has_controller());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    assert!(manager.live_monitor_scope().is_empty());
    assert_eq!(editor.project().unwrap(), &project_before);
}

#[test]
#[ignore = "requires a real audio output device (set CHIPCOMPOSER_TEST_AUDIO_DEVICE)"]
fn real_cpal_device_selection_reopen_and_live_monitor() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let device = std::env::var("CHIPCOMPOSER_TEST_AUDIO_DEVICE")
        .ok()
        .filter(|value| !value.is_empty() && value != "default");
    let alt_device = std::env::var("CHIPCOMPOSER_TEST_AUDIO_DEVICE_ALT")
        .ok()
        .filter(|value| !value.is_empty() && value != "default");
    let mut manager = PlaybackManager::with_config(AudioOutputConfig {
        device: device.clone(),
        requested_sample_rate: None,
        requested_buffer_frames: None,
    });
    manager.compile(&editor, None).unwrap();
    manager.play(&editor, None).unwrap();

    let wait_ready_live = |manager: &mut PlaybackManager, editor: &EditorState| {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut observed_opening = false;
        loop {
            manager.poll_for_editor(editor);
            if manager.is_opening_device() || !manager.has_controller() {
                observed_opening = true;
            }
            if let Some(error) = manager.last_error() {
                panic!("real CPAL open/playback failed: {error}");
            }
            if manager.has_controller()
                && matches!(
                    manager.device_status(),
                    chipcomposer_gui::DeviceStatus::Ready { label: "CPAL" }
                )
                && manager.transport() == TransportState::Playing
                && let LiveMonitorState::Live(snapshot) = manager.live_monitor()
                && snapshot.post_mix_peak > 0
            {
                return (observed_opening, snapshot);
            }
            assert!(
                Instant::now() < deadline,
                "real CPAL playback/live monitor did not become ready: status={:?}, transport={:?}, monitor={:?}",
                manager.device_status(),
                manager.transport(),
                manager.live_monitor()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };

    let (_observed_opening, first) = wait_ready_live(&mut manager, &editor);
    let format = manager
        .negotiated_format()
        .expect("CPAL backend reports negotiated format");
    println!(
        "real CPAL live monitor: format={} Hz/{}ch/{:?} peak={} rms={} channels=P1:{} P2:{} TRI:{} NOI:{} DMC:{} seq={} gen={} epoch={} scope_len={}",
        format.sample_rate,
        format.channels,
        format.sample_format,
        first.post_mix_peak,
        first.post_mix_rms,
        first.channel_levels.pulse1,
        first.channel_levels.get(Channel::Pulse2),
        first.channel_levels.get(Channel::Triangle),
        first.channel_levels.get(Channel::Noise),
        first.channel_levels.get(Channel::Dmc),
        first.sequence,
        first.generation,
        first.stream_epoch,
        manager.live_monitor_scope().len(),
    );
    assert!(!manager.live_monitor_scope().is_empty());
    assert!(manager.live_monitor_scope().len() <= LIVE_MONITOR_SCOPE_BINS);
    assert!(
        first.channel_levels.pulse1 > 0,
        "expected active Pulse 1 channel level for the inserted note; levels={:?}",
        first.channel_levels
    );
    println!(
        "real CPAL device diagnostics: latency={:?} xruns={:?} callback_errors={:?} queue_overflows={:?}",
        manager.callback_latency_ns(),
        manager.xrun_count(),
        manager.callback_error_count(),
        manager.queue_overflow_count(),
    );

    // Pause hides live readings; resume produces fresh live readings.
    manager.pause().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while manager.transport() != TransportState::Paused {
        manager.poll();
        assert!(Instant::now() < deadline, "pause not acknowledged");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    assert!(manager.live_monitor_scope().is_empty());
    manager.play(&editor, None).unwrap();
    let (_observed, resumed) = wait_ready_live(&mut manager, &editor);
    assert!(resumed.post_mix_peak > 0);

    // Device selection Apply releases the active device; the new configuration
    // is not reported active until Play actually reopens it.
    let target_device = alt_device.or(device);
    manager.configure_cpal_output(AudioOutputConfig {
        device: target_device.clone(),
        requested_sample_rate: None,
        requested_buffer_frames: None,
    });
    assert_eq!(manager.configured_output_device(), target_device.as_deref());
    assert!(!manager.has_controller());
    assert_eq!(format!("{:?}", manager.device_status()), "Idle");
    assert!(manager.negotiated_format().is_none());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    assert!(manager.live_monitor_scope().is_empty());

    manager.play(&editor, None).unwrap();
    assert!(manager.is_opening_device());
    assert!(matches!(
        manager.device_status(),
        chipcomposer_gui::DeviceStatus::Opening
    ));
    assert!(!manager.has_controller());
    assert!(manager.negotiated_format().is_none());
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
    let (_opening_observed, reopened) = wait_ready_live(&mut manager, &editor);
    let reopened_format = manager
        .negotiated_format()
        .expect("reopened device reports negotiated format");
    println!(
        "real CPAL reopen live monitor: format={} Hz/{}ch/{:?} peak={} seq={} gen={} epoch={}",
        reopened_format.sample_rate,
        reopened_format.channels,
        reopened_format.sample_format,
        reopened.post_mix_peak,
        reopened.sequence,
        reopened.generation,
        reopened.stream_epoch,
    );
    assert!(reopened.post_mix_peak > 0);
    assert!(!manager.live_monitor_scope().is_empty());
    println!(
        "real CPAL reopen diagnostics: latency={:?} xruns={:?} callback_errors={:?} queue_overflows={:?}",
        manager.callback_latency_ns(),
        manager.xrun_count(),
        manager.callback_error_count(),
        manager.queue_overflow_count(),
    );

    manager.pause().unwrap();
    manager.stop().unwrap();
    manager.poll();
    assert_eq!(manager.transport(), TransportState::Stopped);
    assert!(matches!(
        manager.live_monitor(),
        LiveMonitorState::Inactive { .. }
    ));
}
