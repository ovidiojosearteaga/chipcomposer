mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::{
    DEFAULT_MOCK_SAMPLE_RATE, EditorState, PanelsState, PianoRollState, PlaybackError,
    PlaybackManager, TrackerState,
};
use eframe::egui::{self, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_audio_output::AudioOutputConfig;
use nes_domain::{DomainCommand, PatternId, RowIndex, SongId};
use nes_engine::{
    EngineEvent, MockPlaybackController, PlaybackCommand, PlaybackController, RenderRequest,
    RenderingMode, SeekPolicy, TransportState, render_offline,
};

fn new_project_session() -> (EditorState, TrackerState, PianoRollState) {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    let mut piano_roll = PianoRollState::new();
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    (editor, tracker, piano_roll)
}

fn build_app_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 950.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

#[test]
fn new_project_piano_roll_compile_mock_transport_save_and_reopen() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 64, 4));
    let revision_after_edit = editor.revision().unwrap();

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let summary = playback.compile(&editor, None).unwrap();
    assert_eq!(summary.revision, revision_after_edit);
    assert_eq!(summary.song, SongId(2));
    assert!(summary.duration_cycles > 0);
    assert!(summary.operation_count > 0);
    assert_eq!(summary.region, nes_hardware::Region::Ntsc);

    // Compilation while Stopped defers installation until Play.
    assert!(mock.latest_state().identity.is_none());
    assert!(mock.take_commands().is_empty());

    // The production engine timeline renders actual non-zero PCM offline.
    let rendered = render_offline(
        playback.compiled_timeline().unwrap(),
        &RenderRequest {
            sample_rate: DEFAULT_MOCK_SAMPLE_RATE,
            start_cycle: 0,
            frames: 4096,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )
    .unwrap();
    assert!(rendered.pcm.iter().any(|sample| *sample != 0));

    // Transport uses the same PlaybackController contract as the real CPAL adapter.
    // Play installs the deferred snapshot generation-safely before submitting Play.
    playback.play(&editor, None).unwrap();
    let identity = mock
        .latest_state()
        .identity
        .expect("mock controller received the prepared snapshot");
    assert_eq!(identity.content_hash, summary.identity.timeline_hash);
    assert_eq!(playback.transport(), TransportState::Playing);
    playback.pause().unwrap();
    assert_eq!(playback.transport(), TransportState::Paused);
    playback.play(&editor, None).unwrap();
    assert_eq!(playback.transport(), TransportState::Playing);
    playback.pause().unwrap();
    assert_eq!(playback.transport(), TransportState::Paused);
    playback.set_loop(false).unwrap();
    assert!(!playback.loop_enabled());
    playback.seek_cycle(12_345).unwrap();
    assert_eq!(playback.position_cycle(), 12_345);
    playback.set_loop(true).unwrap();
    playback.stop().unwrap();
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert_eq!(playback.position_cycle(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![
            PlaybackCommand::Play,
            PlaybackCommand::Pause,
            PlaybackCommand::Play,
            PlaybackCommand::Pause,
            PlaybackCommand::SetLoop { enabled: false },
            PlaybackCommand::Seek {
                cycle: 12_345,
                policy: SeekPolicy::ResetVoices,
            },
            PlaybackCommand::SetLoop { enabled: true },
            PlaybackCommand::Stop,
        ]
    );

    // Save, reopen in fresh state, and deterministically recompile.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("m4-preview.chipcomposer");
    editor.save_path(&path).unwrap();
    let mut reopened = EditorState::new();
    reopened.open_path(&path).unwrap();
    let mock_again = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback_again =
        PlaybackManager::with_mock_controller(mock_again.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let summary_again = playback_again.compile(&reopened, None).unwrap();
    assert_eq!(summary_again.identity, summary.identity);
    assert_eq!(summary_again.operation_count, summary.operation_count);
    playback_again.play(&reopened, None).unwrap();
    assert_eq!(
        mock_again
            .latest_state()
            .identity
            .expect("reopened snapshot installed")
            .content_hash,
        summary_again.identity.timeline_hash
    );
}

#[test]
fn recompilation_replaces_snapshot_generation_safely_and_play_autocompiles() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let first = playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    let first_identity = mock
        .latest_state()
        .identity
        .expect("first snapshot installed");
    assert_eq!(first_identity.content_hash, first.identity.timeline_hash);
    let _ = mock.take_commands();
    playback.stop().unwrap();
    playback.poll();
    let _ = mock.take_commands();

    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 67, 8));
    playback.on_project_edited();
    let _ = mock.take_commands();
    let second = playback.compile(&editor, None).unwrap();
    assert_ne!(second.identity, first.identity);
    assert_ne!(second.identity.timeline_hash, first.identity.timeline_hash);
    // Compilation while stopped is deferred: the old identity remains
    // installed until Play, and no audible work starts on Compile.
    assert_eq!(
        mock.latest_state()
            .identity
            .expect("old snapshot still installed")
            .content_hash,
        first_identity.content_hash
    );
    assert!(mock.take_commands().is_empty());

    playback.play(&editor, None).unwrap();
    let second_identity = mock
        .latest_state()
        .identity
        .expect("second snapshot installed");
    assert_eq!(second_identity.content_hash, second.identity.timeline_hash);
    assert_ne!(second_identity.content_hash, first_identity.content_hash);
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Play]);
}

#[test]
fn compile_while_stopped_or_paused_does_not_start_playback() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);

    playback.compile(&editor, None).unwrap();
    assert!(mock.take_commands().is_empty());
    assert!(mock.latest_state().identity.is_none());
    assert_eq!(playback.transport(), TransportState::Stopped);

    playback.play(&editor, None).unwrap();
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Play]);
    playback.pause().unwrap();
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Pause]);
    assert_eq!(playback.transport(), TransportState::Paused);

    playback.compile(&editor, None).unwrap();
    assert!(mock.take_commands().is_empty());
    assert_eq!(playback.transport(), TransportState::Paused);

    playback.stop().unwrap();
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Stop]);
    assert!(
        playback.needs_repaint(),
        "stop waits for asynchronous controller acknowledgment"
    );
    playback.compile(&editor, None).unwrap();
    assert!(mock.take_commands().is_empty());
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert!(
        !playback.needs_repaint(),
        "mock stop is acknowledged by the next poll"
    );
}

#[test]
fn play_submission_failure_after_deferred_install_releases_controller() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback.compile(&editor, None).unwrap();
    mock.set_inject_full(true);
    let error = playback.play(&editor, None).unwrap_err();
    assert!(matches!(error, PlaybackError::Submit(_)));
    assert!(!playback.has_controller());
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert_eq!(playback.position_cycle(), 0);
    assert!(playback.last_error().is_some());
    assert!(!playback.needs_repaint());
}

#[test]
fn underrun_event_does_not_release_controller_and_loop_failure_rolls_back() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    let _ = mock.take_commands();

    mock.inject_event(EngineEvent::Underrun { count: 2 });
    playback.poll();
    assert!(playback.has_controller());
    assert!(playback.last_error().is_none());
    assert!(
        playback
            .notice()
            .is_some_and(|notice| notice.contains("underrun"))
    );

    mock.set_inject_full(true);
    let error = playback.set_loop(false).unwrap_err();
    assert!(matches!(error, PlaybackError::Submit(_)));
    assert!(playback.loop_enabled(), "failed loop change must roll back");
}

#[test]
fn compile_failure_stops_a_previous_playing_snapshot() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    let _ = mock.take_commands();
    assert_eq!(playback.transport(), TransportState::Playing);

    // Make the project uncompilable without going through the app invalidation
    // path, then compile: the previous audio must be stopped.
    editor
        .apply(DomainCommand::SetInstrument {
            pattern: PatternId(4),
            row: RowIndex(0),
            instrument: None,
        })
        .unwrap();
    let error = playback.compile(&editor, None).unwrap_err();
    assert!(matches!(error, PlaybackError::Compile(_)));
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Stop]);
    assert!(playback.compile_summary().is_none());
}

#[test]
fn compile_failure_preserves_project_and_reports_explicit_error() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    // Remove the starter instrument activation so the note has no instrument.
    editor
        .apply(DomainCommand::SetInstrument {
            pattern: PatternId(4),
            row: RowIndex(0),
            instrument: None,
        })
        .unwrap();
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision().unwrap();

    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let error = playback.compile(&editor, None).unwrap_err();
    assert!(matches!(error, PlaybackError::Compile(_)));
    assert!(playback.compile_summary().is_none());
    assert!(playback.compiled_timeline().is_none());
    assert!(
        playback
            .last_compile_error()
            .is_some_and(|message| message.contains("instrument"))
    );
    assert!(mock.latest_state().identity.is_none());
    assert!(mock.take_commands().is_empty());
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), Some(before_revision));
}

#[test]
fn edit_invalidation_clears_snapshot_without_losing_project() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    let _ = mock.take_commands();
    let before = editor.project().unwrap().clone();

    playback.on_project_edited();
    assert!(playback.compile_summary().is_none());
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Stop]);
    // The domain project itself is never mutated by playback invalidation.
    assert_eq!(editor.project().unwrap(), &before);
}

#[test]
fn unavailable_device_is_reported_asynchronously_and_preserves_session() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let before = editor.project().unwrap().clone();
    let mut playback = PlaybackManager::with_config(AudioOutputConfig {
        device: Some("chipcomposer-device-that-does-not-exist".to_owned()),
        requested_sample_rate: None,
        requested_buffer_frames: None,
    });
    playback.play(&editor, None).unwrap();
    assert!(playback.is_opening_device());

    let deadline = Instant::now() + Duration::from_secs(10);
    while playback.last_error().is_none() && Instant::now() < deadline {
        playback.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        playback
            .last_error()
            .is_some_and(|message| message.contains("audio device unavailable")),
        "last error: {:?}",
        playback.last_error()
    );
    assert!(!playback.has_controller());
    assert!(!playback.is_opening_device());
    assert!(playback.compile_summary().is_some());
    assert_eq!(editor.project().unwrap(), &before);
}

#[test]
fn injected_device_failure_releases_controller_and_preserves_project() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let before = editor.project().unwrap().clone();
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    assert!(playback.has_controller());
    let _ = mock.take_commands();

    mock.inject_event(EngineEvent::DeviceChanged);
    playback.poll();
    assert!(
        playback
            .last_error()
            .is_some_and(|message| message.contains("audio device changed"))
    );
    assert!(!playback.has_controller());
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert_eq!(editor.project().unwrap(), &before);
}

#[test]
fn ui_new_project_compile_and_mock_transport_controls_work_end_to_end() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut state = AppState::new();
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let mut harness = build_app_harness(state);
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    harness.run_steps(2);
    assert_eq!(
        harness.state().panels.editor.revision(),
        Some(0),
        "new project starts at revision zero"
    );

    {
        let PanelsState {
            editor,
            tracker,
            piano_roll,
            ..
        } = &mut harness.state_mut().panels;
        assert!(piano_roll.insert_note(editor, tracker, 60, 0));
    }
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Compile")
        .click();
    harness.run();
    let summary = harness
        .state()
        .panels
        .playback
        .compile_summary()
        .expect("compile button produced a snapshot")
        .clone();
    assert!(summary.operation_count > 0);
    assert!(
        harness
            .query_all_by_label_contains("Compile: revision 1")
            .next()
            .is_some()
    );
    let _ = mock.take_commands();

    harness.get_by_role_and_label(Role::Button, "Play").click();
    // Playing intentionally requests continuous repaint for position updates,
    // so step instead of waiting for the harness to settle.
    harness.run_steps(2);
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Playing
    );
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Play]);

    harness.get_by_role_and_label(Role::Button, "Pause").click();
    harness.run();
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Paused
    );

    harness.state_mut().panels.controls.seek_cycle = "4321".to_owned();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Seek").click();
    harness.run();
    assert_eq!(harness.state().panels.playback.position_cycle(), 4321);

    harness.get_by_label("Loop").click();
    harness.run();
    assert!(!harness.state().panels.playback.loop_enabled());

    harness.get_by_role_and_label(Role::Button, "Stop").click();
    harness.run();
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Stopped
    );
    assert_eq!(harness.state().panels.playback.position_cycle(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![
            PlaybackCommand::Pause,
            PlaybackCommand::Seek {
                cycle: 4321,
                policy: SeekPolicy::ResetVoices,
            },
            PlaybackCommand::SetLoop { enabled: false },
            PlaybackCommand::Stop,
        ]
    );

    // Undo invalidates the compiled snapshot through the app wiring.
    harness
        .get_by_role_and_label(Role::Button, "Compile")
        .click();
    harness.run();
    assert!(harness.state().panels.playback.compile_summary().is_some());
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    assert!(harness.state().panels.playback.compile_summary().is_none());
    assert!(harness.state().panels.editor.project().is_some());
}

#[test]
fn ui_compile_failure_is_explicit_and_preserves_session() {
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut state = AppState::new();
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let mut harness = build_app_harness(state);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    {
        let PanelsState {
            editor,
            tracker,
            piano_roll,
            ..
        } = &mut harness.state_mut().panels;
        assert!(piano_roll.insert_note(editor, tracker, 60, 0));
    }
    harness.run();
    {
        let editor = &mut harness.state_mut().panels.editor;
        editor
            .apply(DomainCommand::SetInstrument {
                pattern: PatternId(4),
                row: RowIndex(0),
                instrument: None,
            })
            .unwrap();
    }
    let before = harness.state().panels.editor.project().unwrap().clone();
    let before_revision = harness.state().panels.editor.revision();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Compile")
        .click();
    harness.run();
    {
        let panels = &harness.state().panels;
        assert!(panels.playback.compile_summary().is_none());
        assert!(panels.playback.last_compile_error().is_some());
        assert!(panels.editor.status().text.contains("Compile failed"));
        assert_eq!(panels.editor.project().unwrap(), &before);
        assert_eq!(panels.editor.revision(), before_revision);
        assert!(mock.latest_state().identity.is_none());
    }
    assert!(
        harness
            .query_all_by_label_contains("Compile: failed")
            .next()
            .is_some()
    );
}

#[test]
#[ignore = "requires a real audio output device"]
fn real_cpal_preview_advances_position_and_reports_negotiated_format() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let device = std::env::var("CHIPCOMPOSER_TEST_AUDIO_DEVICE")
        .ok()
        .filter(|value| !value.is_empty() && value != "default");
    let mut playback = PlaybackManager::with_config(AudioOutputConfig {
        device,
        requested_sample_rate: None,
        requested_buffer_frames: None,
    });
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        playback.poll();
        if !playback.is_opening_device()
            && (playback.last_error().is_some() || playback.transport() == TransportState::Playing)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !playback.is_opening_device(),
        "real device open exceeded test deadline"
    );
    if let Some(error) = playback.last_error() {
        panic!("real device open/playback failed: {error}");
    }
    assert!(
        playback.has_controller(),
        "device controller was not installed"
    );
    let format = playback
        .negotiated_format()
        .expect("CPAL backend reports negotiated format");
    println!(
        "negotiated format: {} Hz, {} channels, {:?}",
        format.sample_rate, format.channels, format.sample_format
    );

    let start_position = playback.position_cycle();
    let listen_until = Instant::now() + Duration::from_millis(400);
    while Instant::now() < listen_until {
        playback.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        playback.position_cycle() > start_position,
        "position did not advance during real playback: start={start_position}, end={}",
        playback.position_cycle()
    );
    println!(
        "real playback position advanced: {start_position} -> {} (latency {:?} ns, xruns {:?}, callback errors {:?}, queue overflows {:?})",
        playback.position_cycle(),
        playback.callback_latency_ns(),
        playback.xrun_count(),
        playback.callback_error_count(),
        playback.queue_overflow_count(),
    );

    // Seek while playing must acknowledge and continue past the target on the
    // real CPAL callback path (the playing callback can render beyond target).
    let seek_target = 500_000u64;
    playback.seek_cycle(seek_target).unwrap();
    let seek_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < seek_deadline {
        playback.poll();
        if playback.position_cycle() > seek_target {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        playback.position_cycle() > seek_target,
        "playing seek stayed pinned at target {} (current {})",
        seek_target,
        playback.position_cycle()
    );
    println!(
        "playing seek acknowledged and advanced past target {seek_target}: cycle {}",
        playback.position_cycle()
    );

    // Recompile/install a replacement snapshot on the already-open CPAL
    // controller at its negotiated sample rate and confirm playback resumes.
    let first_hash = playback.compile_summary().unwrap().identity.timeline_hash;
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 64, 8));
    playback.on_project_edited();
    assert_eq!(playback.transport(), TransportState::Stopped);
    let reset_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < reset_deadline {
        playback.poll();
        if playback.transport() == TransportState::Stopped && playback.position_cycle() == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        playback.position_cycle(),
        0,
        "Stop did not reset the acknowledged position before replacement"
    );
    playback.compile(&editor, None).unwrap();
    assert_ne!(
        playback.compile_summary().unwrap().identity.timeline_hash,
        first_hash
    );
    playback.play(&editor, None).unwrap();
    let replacement_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < replacement_deadline {
        playback.poll();
        if playback.position_cycle() > 0 && playback.transport() == TransportState::Playing {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        playback.position_cycle() > 0,
        "replacement snapshot did not advance on the open device"
    );
    println!(
        "replacement snapshot advanced to cycle {} using negotiated format {} Hz / {} ch",
        playback.position_cycle(),
        playback.negotiated_format().unwrap().sample_rate,
        playback.negotiated_format().unwrap().channels
    );

    playback.pause().unwrap();
    playback.stop().unwrap();
    assert_eq!(playback.transport(), TransportState::Stopped);
}
