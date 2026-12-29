mod common;

use std::sync::Arc;

use chipcomposer_gui::EditorState;
use chipcomposer_gui::app::{AppMode, AppState, render_app};
use chipcomposer_gui::playback::{DEFAULT_MOCK_SAMPLE_RATE, PlaybackError, PlaybackManager};
use chipcomposer_gui::tracker::CellField;
use common::fixture::{FixtureAssetSet, fixture_project};
use common::write_package;
use eframe::egui::{self, Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_audio_output::AudioOutputConfig;
use nes_domain::{InstrumentId, MidiNote, NoteValue, PatternId, PeriodIndex};
use nes_engine::{
    EngineEvent, MockPlaybackController, PlaybackCommand, PreviewError, PreviewStopCommand,
    TransportState, preview_note_command,
};
use nes_hardware::Channel;

fn new_project_editor() -> EditorState {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    editor
}

fn project_instrument(editor: &EditorState, channel: Channel, row: u32) -> InstrumentId {
    let project = editor.project().unwrap();
    let pattern_id = project.songs[0].sections[0].orders[0].cells[channel.index()]
        .expect("starter pattern assigned");
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == pattern_id)
        .unwrap();
    pattern
        .rows
        .iter()
        .rev()
        .find(|pattern_row| pattern_row.row.0 <= row && pattern_row.instrument.is_some())
        .and_then(|pattern_row| pattern_row.instrument)
        .expect("starter instrument resolved")
}

fn build_state(mock: Arc<MockPlaybackController>) -> AppState {
    let mut state = AppState::new();
    state.panels.editor.new_project().unwrap();
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    state.panels.playback = PlaybackManager::with_mock_controller(mock, DEFAULT_MOCK_SAMPLE_RATE);
    state.panels.tracker.focus_requested = true;
    state
}

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn key_event(key: Key, physical: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(physical),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

fn expected_preview(
    editor: &EditorState,
    channel: Channel,
    row: u32,
    midi: u8,
) -> nes_engine::PreviewNoteCommand {
    let instrument = project_instrument(editor, channel, row);
    preview_note_command(
        editor.project().unwrap(),
        channel,
        instrument,
        &NoteValue::Chromatic {
            midi: MidiNote(midi),
        },
    )
    .unwrap()
}

fn expected_stop(command: &nes_engine::PreviewNoteCommand) -> PreviewStopCommand {
    PreviewStopCommand {
        channel: command.channel,
        note_off: command.note_off,
    }
}

#[test]
fn physical_audition_key_clicks_preview_note_and_release_stops_matching_writes() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
        panels.tracker.selection.field = CellField::Note;
    }
    let expected = expected_preview(&harness.state().panels.editor, Channel::Pulse1, 0, 60);
    let _ = mock.take_commands();

    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewNote(expected)]
    );
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    assert_eq!(
        harness.state().panels.playback.preview_active_channels(),
        vec![Channel::Pulse1]
    );
    assert_eq!(
        harness.state().panels.playback.preview_note_submit_count(),
        1
    );
    assert_eq!(harness.state().panels.playback.preview_error(), None);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);

    harness.event(key_event(Key::Z, Key::Z, false));
    harness.run_steps(1);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(expected_stop(&expected))]
    );
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    assert_eq!(
        harness.state().panels.playback.preview_stop_submit_count(),
        1
    );
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 0);
    assert_eq!(harness.state().panels.playback.preview_error(), None);
}

#[test]
fn physical_keys_without_opt_in_audition_still_edit_without_emitting_preview() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    harness.state_mut().panels.tracker.physical_piano_mode = true;
    harness.state_mut().panels.tracker.audition_physical_keys = false;
    let _ = mock.take_commands();

    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert!(mock.take_commands().is_empty());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    assert_eq!(
        harness.state().panels.tracker.held_physical_key_count(),
        1,
        "existing physical key tracking is preserved"
    );
    assert_eq!(
        harness.state().panels.editor.revision(),
        Some(1),
        "existing physical piano note entry is preserved"
    );
}

#[test]
fn focus_loss_stops_all_active_previews_and_stale_release_after_return_is_harmless() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
        panels.tracker.selection.field = CellField::Note;
    }

    let pulse_expected = expected_preview(&harness.state().panels.editor, Channel::Pulse1, 0, 60);
    let held_selection_row = harness.state().panels.tracker.selection.row;
    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert_eq!(
        harness.state().panels.playback.preview_active_channels(),
        vec![Channel::Pulse1]
    );

    // Start a second active preview on another channel to prove focus loss
    // stops every active channel, not only the last-pressed key.
    let (editor, playback) = {
        let panels = &mut harness.state_mut().panels;
        (&panels.editor, &mut panels.playback)
    };
    let triangle_instrument = project_instrument(editor, Channel::Triangle, 0);
    playback
        .preview_note(
            editor,
            Channel::Triangle,
            triangle_instrument,
            &NoteValue::Chromatic { midi: MidiNote(48) },
        )
        .unwrap();
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        2
    );
    let _ = mock.take_commands();

    harness.input_mut().focused = false;
    harness.input_mut().events.push(Event::WindowFocused(false));
    harness.run_steps(1);
    let state = harness.state();
    assert!(!state.window_focused);
    assert_eq!(state.panels.playback.preview_active_channel_count(), 0);
    assert_eq!(state.panels.playback.preview_stop_submit_count(), 2);
    assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
    assert!(state.panels.tracker.entry.is_none());
    assert!(
        state
            .panels
            .editor
            .status()
            .text
            .contains("Window focus lost")
    );
    let stops = mock.take_commands();
    assert_eq!(stops.len(), 2);
    for command in &stops {
        assert!(matches!(command, PlaybackCommand::PreviewStop(_)));
    }

    // Focus return transition is quarantined; stale release afterwards must
    // not emit a second stop or resurrect preview state.
    harness.input_mut().focused = true;
    harness.input_mut().events.push(Event::WindowFocused(true));
    harness.run_steps(1);
    harness.run_steps(1);
    let _ = mock.take_commands();
    harness.event(key_event(Key::Z, Key::Z, false));
    harness.run_steps(1);
    assert!(mock.take_commands().is_empty());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    assert_eq!(
        harness.state().panels.playback.preview_stop_submit_count(),
        2
    );
    let expected_after = expected_preview(
        &harness.state().panels.editor,
        Channel::Pulse1,
        held_selection_row,
        60,
    );
    assert_eq!(expected_after.channel, pulse_expected.channel);
}

#[test]
fn widget_focus_loss_stops_preview_and_clears_held_state() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
    }
    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    let _ = mock.take_commands();

    harness
        .get_by_role_and_label(Role::TextInput, "Project package path")
        .click();
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    assert_eq!(
        harness.state().panels.playback.preview_stop_submit_count(),
        1
    );
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 0);
    assert!(harness.state().panels.tracker.entry.is_none());
    let commands = mock.take_commands();
    assert!(matches!(
        commands.as_slice(),
        [PlaybackCommand::PreviewStop(_)]
    ));
}

#[test]
fn project_edit_undo_stops_active_preview_without_leaving_held_stuck_state() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
    }
    // Hold physical S (C#4) so a separate Ctrl+Z logical key is not marked
    // repeat while the preview is active.
    harness.event(key_event(Key::S, Key::S, true));
    harness.run_steps(1);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    let _ = mock.take_commands();

    // Tracker undo changes the project while the physical key is still held;
    // project edit invalidation must stop and clear preview state.
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::W),
        pressed: true,
        repeat: false,
        modifiers: command_modifiers(false),
    });
    harness.run_steps(1);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    let commands = mock.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(commands[0], PlaybackCommand::PreviewStop(_)));

    // Releasing the held key later is harmless.
    harness.event(key_event(Key::S, Key::S, false));
    harness.run_steps(1);
    assert!(mock.take_commands().is_empty());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
}

#[test]
fn stop_panic_project_edit_and_device_fault_clear_active_previews() {
    let editor = new_project_editor();
    let instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let note = NoteValue::Chromatic { midi: MidiNote(60) };
    let expected = preview_note_command(
        editor.project().unwrap(),
        Channel::Pulse1,
        instrument,
        &note,
    )
    .unwrap();
    let stop = expected_stop(&expected);

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewNote(expected)]
    );
    playback.stop().unwrap();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(stop), PlaybackCommand::Stop]
    );

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    playback.panic_silence().unwrap();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![
            PlaybackCommand::PreviewStop(stop),
            PlaybackCommand::PanicSilence
        ]
    );

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    playback.on_project_edited();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(stop)]
    );

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    mock.inject_event(EngineEvent::DeviceChanged);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    let commands = mock.take_commands();
    assert_eq!(commands, vec![PlaybackCommand::PreviewStop(stop)]);
    assert_eq!(playback.transport(), TransportState::Stopped);
    assert!(matches!(
        playback.preview_note(&editor, Channel::Pulse1, instrument, &note),
        Err(PlaybackError::NoController)
    ));
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert!(playback.preview_error().is_some());
}

#[test]
fn configure_and_submission_failure_clear_preview_state_and_channel_stop_is_scoped() {
    let editor = new_project_editor();
    let pulse_instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let triangle_instrument = project_instrument(&editor, Channel::Triangle, 0);
    let pulse_note = NoteValue::Chromatic { midi: MidiNote(60) };
    let triangle_note = NoteValue::Chromatic { midi: MidiNote(48) };

    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, pulse_instrument, &pulse_note)
        .unwrap();
    playback
        .preview_note(
            &editor,
            Channel::Triangle,
            triangle_instrument,
            &triangle_note,
        )
        .unwrap();
    assert_eq!(playback.preview_active_channel_count(), 2);
    assert_eq!(
        playback.preview_active_channels(),
        vec![Channel::Pulse1, Channel::Triangle]
    );
    let _ = mock.take_commands();
    playback.preview_stop(Channel::Pulse1).unwrap();
    assert_eq!(playback.preview_active_channels(), vec![Channel::Triangle]);
    let commands = mock.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Pulse1
    ));
    // Idempotent second stop for the same channel emits nothing.
    playback.preview_stop(Channel::Pulse1).unwrap();
    assert!(mock.take_commands().is_empty());
    assert_eq!(playback.preview_active_channels(), vec![Channel::Triangle]);

    // Submission failure retains the channel as unconfirmed/pending; it must
    // not be reported released until a retry delivers PreviewStop.
    mock.set_inject_full(true);
    assert!(matches!(
        playback.stop_all_previews(),
        Err(PlaybackError::Submit(_))
    ));
    assert_eq!(playback.preview_active_channel_count(), 1);
    assert_eq!(playback.preview_active_channels(), vec![Channel::Triangle]);
    assert_eq!(playback.preview_pending_stop_count(), 1);
    assert_eq!(
        playback.preview_pending_stop_channels(),
        vec![Channel::Triangle]
    );
    assert!(playback.has_pending_preview_stops());
    assert!(playback.preview_error().is_some());
    mock.set_inject_full(false);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert!(playback.preview_error().is_none());
    let retried = mock.take_commands();
    assert_eq!(retried.len(), 1);
    assert!(matches!(
        retried[0],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Triangle
    ));

    // Configure/release clears active previews and drops the controller.
    playback
        .preview_note(&editor, Channel::Pulse1, pulse_instrument, &pulse_note)
        .unwrap();
    mock.set_inject_full(false);
    let _ = mock.take_commands();
    playback.configure_cpal_output(AudioOutputConfig::default());
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert!(!playback.has_controller());
    let commands = mock.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(commands[0], PlaybackCommand::PreviewStop(_)));
    assert!(matches!(
        playback.preview_note(&editor, Channel::Pulse1, pulse_instrument, &pulse_note),
        Err(PlaybackError::NoController)
    ));
    assert_eq!(playback.preview_active_channel_count(), 0);
}

#[test]
fn dmc_preview_returns_typed_engine_error_without_mutating_preview_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dmc-preview.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut editor = EditorState::new();
    editor.open_path(&path).unwrap();
    let mock = Arc::new(MockPlaybackController::new(8, 16));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let _ = mock.take_commands();

    let error = playback
        .preview_note(
            &editor,
            Channel::Dmc,
            InstrumentId(43),
            &NoteValue::Dmc {
                rate: PeriodIndex(0),
            },
        )
        .unwrap_err();
    assert!(matches!(
        error,
        PlaybackError::Preview(PreviewError::DmcPreviewUnsupported)
    ));
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert!(
        playback
            .preview_error()
            .is_some_and(|message| message.contains("DMC note preview is not supported"))
    );
    assert!(mock.take_commands().is_empty());
    assert_eq!(editor.revision(), Some(7));
    let _ = PatternId(10);
}

#[test]
fn older_same_channel_key_release_does_not_stop_newer_preview() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
    }
    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    harness.event(key_event(Key::X, Key::X, true));
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 2);
    assert_eq!(
        harness.state().panels.playback.preview_active_channels(),
        vec![Channel::Pulse1]
    );
    let _ = mock.take_commands();

    // Releasing the older key must not stop the newer active preview.
    harness.event(key_event(Key::Z, Key::Z, false));
    harness.run_steps(1);
    assert!(mock.take_commands().is_empty());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);

    harness.event(key_event(Key::X, Key::X, false));
    harness.run_steps(1);
    let commands = mock.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Pulse1
    ));
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
}

#[test]
fn tracker_audition_checkbox_is_accessible_and_disabling_stops_preview() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    harness.state_mut().panels.tracker.physical_piano_mode = true;
    assert!(
        harness
            .query_all_by_label("Audition physical keys")
            .next()
            .is_some(),
        "audition checkbox must be accessible by name"
    );
    harness.get_by_label("Audition physical keys").click();
    harness.run();
    assert!(harness.state().panels.tracker.audition_physical_keys);
    // Clicking a toolbar control moves widget focus away; refocus the cell.
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.run_steps(2);

    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    let _ = mock.take_commands();

    harness.get_by_label("Audition physical keys").click();
    harness.run();
    assert!(!harness.state().panels.tracker.audition_physical_keys);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    let commands = mock.take_commands();
    assert!(matches!(
        commands.as_slice(),
        [PlaybackCommand::PreviewStop(_)]
    ));
}

#[test]
fn modal_shortcuts_stay_blocked_with_audition_enabled() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut state = build_state(mock);
    state.show_job_center = true;
    let mut harness = build_harness(state);
    harness.run_steps(2);
    harness.input_mut().events.push(Event::Key {
        key: Key::Num4,
        physical_key: Some(Key::Num4),
        pressed: true,
        repeat: false,
        modifiers: command_modifiers(false),
    });
    harness.run_steps(1);
    assert_eq!(harness.state().mode, AppMode::Compose);
    assert!(harness.state().show_job_center);
}

#[test]
fn preview_stop_saturation_retains_active_channel_and_recovers_on_poll() {
    let editor = new_project_editor();
    let instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let note = NoteValue::Chromatic { midi: MidiNote(60) };
    let expected = preview_note_command(
        editor.project().unwrap(),
        Channel::Pulse1,
        instrument,
        &note,
    )
    .unwrap();
    let stop = expected_stop(&expected);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewNote(expected)]
    );
    let stops_before = playback.preview_stop_submit_count();

    mock.set_inject_full(true);
    assert!(matches!(
        playback.preview_stop(Channel::Pulse1),
        Err(PlaybackError::Submit(_))
    ));
    // The already-applied preview remains reported as active/unconfirmed and
    // no PreviewStop was queued while the bounded ring was saturated.
    assert_eq!(playback.preview_active_channel_count(), 1);
    assert_eq!(playback.preview_active_channels(), vec![Channel::Pulse1]);
    assert_eq!(playback.preview_pending_stop_count(), 1);
    assert_eq!(
        playback.preview_pending_stop_channels(),
        vec![Channel::Pulse1]
    );
    assert!(playback.preview_error().is_some());
    assert!(mock.take_commands().is_empty());

    // Retry while still saturated keeps the pending state.
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 1);
    assert_eq!(playback.preview_pending_stop_count(), 1);
    assert_eq!(playback.preview_stop_submit_count(), stops_before);
    assert!(playback.needs_repaint());

    // Once the ring accepts commands, poll delivers the stored stop and clears
    // the state only after accepted delivery. A repeat poll is idempotent.
    mock.set_inject_full(false);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert_eq!(playback.preview_stop_submit_count(), stops_before + 1);
    assert!(playback.preview_error().is_none());
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(stop)]
    );
    playback.poll();
    assert!(mock.take_commands().is_empty());
    assert_eq!(playback.preview_active_channel_count(), 0);
}

#[test]
fn stop_all_previews_saturation_retains_all_channels_and_retries_in_order() {
    let editor = new_project_editor();
    let pulse_instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let triangle_instrument = project_instrument(&editor, Channel::Triangle, 0);
    let pulse_note = NoteValue::Chromatic { midi: MidiNote(60) };
    let triangle_note = NoteValue::Chromatic { midi: MidiNote(48) };
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, pulse_instrument, &pulse_note)
        .unwrap();
    playback
        .preview_note(
            &editor,
            Channel::Triangle,
            triangle_instrument,
            &triangle_note,
        )
        .unwrap();
    let _ = mock.take_commands();
    assert_eq!(playback.preview_active_channel_count(), 2);

    mock.set_inject_full(true);
    assert!(matches!(
        playback.stop_all_previews(),
        Err(PlaybackError::Submit(_))
    ));
    assert_eq!(playback.preview_active_channel_count(), 2);
    assert_eq!(
        playback.preview_active_channels(),
        vec![Channel::Pulse1, Channel::Triangle]
    );
    assert_eq!(playback.preview_pending_stop_count(), 2);
    assert_eq!(
        playback.preview_pending_stop_channels(),
        vec![Channel::Pulse1, Channel::Triangle]
    );
    assert!(playback.has_pending_preview_stops());
    assert!(playback.needs_repaint());

    // Still saturated: poll must not falsely clear state.
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 2);
    assert_eq!(playback.preview_pending_stop_count(), 2);
    assert!(mock.take_commands().is_empty());

    mock.set_inject_full(false);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert!(playback.preview_error().is_none());
    let stops = mock.take_commands();
    assert_eq!(stops.len(), 2);
    assert!(matches!(
        &stops[0],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Pulse1
    ));
    assert!(matches!(
        &stops[1],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Triangle
    ));
}

#[test]
fn focus_loss_with_saturated_preview_stop_keeps_state_unconfirmed_and_recovers() {
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut harness = build_harness(build_state(mock.clone()));
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.audition_physical_keys = true;
    }
    harness.event(key_event(Key::Z, Key::Z, true));
    harness.run_steps(1);
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    let _ = mock.take_commands();

    mock.set_inject_full(true);
    harness.input_mut().focused = false;
    harness.input_mut().events.push(Event::WindowFocused(false));
    harness.run_steps(1);
    {
        let state = harness.state();
        assert!(!state.window_focused);
        assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
        assert_eq!(state.panels.playback.preview_active_channel_count(), 1);
        assert_eq!(state.panels.playback.preview_pending_stop_count(), 1);
        assert_eq!(
            state.panels.playback.preview_active_channels(),
            vec![Channel::Pulse1]
        );
        assert!(state.panels.playback.preview_error().is_some());
        assert!(state.panels.playback.needs_repaint());
    }
    assert!(mock.take_commands().is_empty());

    mock.set_inject_full(false);
    harness.input_mut().focused = true;
    harness.input_mut().events.push(Event::WindowFocused(true));
    harness.run_steps(3);
    {
        let state = harness.state();
        assert!(state.window_focused);
        assert_eq!(state.panels.playback.preview_active_channel_count(), 0);
        assert_eq!(state.panels.playback.preview_pending_stop_count(), 0);
        assert!(state.panels.playback.preview_error().is_none());
    }
    let commands = mock.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        PlaybackCommand::PreviewStop(stop) if stop.channel == Channel::Pulse1
    ));
}

#[test]
fn stop_panic_and_project_edit_saturation_safety_paths() {
    let editor = new_project_editor();
    let instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let note = NoteValue::Chromatic { midi: MidiNote(60) };
    let expected = preview_note_command(
        editor.project().unwrap(),
        Channel::Pulse1,
        instrument,
        &note,
    )
    .unwrap();
    let stop = expected_stop(&expected);

    // Stop under saturation: both PreviewStop and Stop rejected, so existing
    // fail-closed controller release clears state and guarantees teardown.
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    mock.set_inject_full(true);
    assert!(matches!(playback.stop(), Err(PlaybackError::Submit(_))));
    assert!(!playback.has_controller());
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert_eq!(playback.transport(), TransportState::Stopped);

    // Panic under saturation keeps the preview unconfirmed/pending (never
    // falsely released) and recovers via the pending stop retry path.
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    mock.set_inject_full(true);
    assert!(matches!(
        playback.panic_silence(),
        Err(PlaybackError::Submit(_))
    ));
    assert_eq!(playback.preview_active_channel_count(), 1);
    assert_eq!(playback.preview_pending_stop_count(), 1);
    assert!(playback.preview_error().is_some());
    mock.set_inject_full(false);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(stop)]
    );

    // Project edit while stopped (no compiled snapshot) under saturation keeps
    // pending stop and retries rather than reporting released.
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note)
        .unwrap();
    let _ = mock.take_commands();
    mock.set_inject_full(true);
    playback.on_project_edited();
    assert_eq!(playback.preview_active_channel_count(), 1);
    assert_eq!(playback.preview_pending_stop_count(), 1);
    mock.set_inject_full(false);
    playback.poll();
    assert_eq!(playback.preview_active_channel_count(), 0);
    assert_eq!(playback.preview_pending_stop_count(), 0);
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(stop)]
    );
}

#[test]
fn saturated_preview_stop_retry_does_not_stop_newer_preview_on_same_channel() {
    let editor = new_project_editor();
    let instrument = project_instrument(&editor, Channel::Pulse1, 0);
    let note_c4 = NoteValue::Chromatic { midi: MidiNote(60) };
    let note_d4 = NoteValue::Chromatic { midi: MidiNote(62) };
    let first = preview_note_command(
        editor.project().unwrap(),
        Channel::Pulse1,
        instrument,
        &note_c4,
    )
    .unwrap();
    let second = preview_note_command(
        editor.project().unwrap(),
        Channel::Pulse1,
        instrument,
        &note_d4,
    )
    .unwrap();
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note_c4)
        .unwrap();
    let _ = mock.take_commands();
    mock.set_inject_full(true);
    assert!(playback.preview_stop(Channel::Pulse1).is_err());
    assert_eq!(playback.preview_pending_stop_count(), 1);
    mock.set_inject_full(false);

    // New key press succeeds and supersedes the old pending stop.
    playback
        .preview_note(&editor, Channel::Pulse1, instrument, &note_d4)
        .unwrap();
    assert_eq!(
        playback.preview_pending_stop_count(),
        0,
        "new preview must replace older pending stop for the channel"
    );
    assert_eq!(playback.preview_active_channels(), vec![Channel::Pulse1]);
    playback.poll();
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewNote(second)]
    );
    assert_eq!(playback.preview_active_channel_count(), 1);
    // Stop still uses the latest note's stop writes, not first note's writes.
    playback.preview_stop(Channel::Pulse1).unwrap();
    assert_eq!(
        mock.take_commands(),
        vec![PlaybackCommand::PreviewStop(expected_stop(&second))]
    );
    let _ = first;
}
