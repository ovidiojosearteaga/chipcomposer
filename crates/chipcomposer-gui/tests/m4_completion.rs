mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppMode, AppState, execute_shortcut_action, render_app};
use chipcomposer_gui::mock_export::{MockExportFailure, MockExportManager, MockExportStatus};
use chipcomposer_gui::piano_roll::{NoteDragKind, NoteDragState};
use chipcomposer_gui::shortcuts::{ShortcutAction, ShortcutRouter};
use chipcomposer_gui::tracker::CellField;
use chipcomposer_gui::validation::ValidationManager;
use chipcomposer_gui::{DEFAULT_MOCK_SAMPLE_RATE, EditorState, PlaybackManager};
use eframe::egui::{self, Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
};
use nes_engine::{EngineEvent, MockPlaybackController, TransportState};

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

fn open_app_state() -> AppState {
    let mut state = AppState::new();
    state.panels.editor.new_project().unwrap();
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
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

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

fn wait_harness(harness: &mut Harness<'_, AppState>, mut condition: impl FnMut(&AppState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if condition(harness.state()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for UI condition; status={}",
            harness.state().panels.editor.status().text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn shortcut_router_defaults_and_dispatch_are_deterministic() {
    let router = ShortcutRouter::new();
    assert_eq!(
        router.action_for(
            Key::Num4,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            }
        ),
        Some(ShortcutAction::ModeArrange)
    );
    assert_eq!(
        router.action_for(Key::Space, Modifiers::NONE),
        Some(ShortcutAction::PlayPause)
    );
    assert_eq!(
        router.action_for(
            Key::Z,
            Modifiers {
                ctrl: true,
                command: true,
                shift: true,
                ..Modifiers::NONE
            }
        ),
        Some(ShortcutAction::Redo)
    );
    assert_eq!(
        router.action_for(
            Key::S,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            }
        ),
        Some(ShortcutAction::SaveProject)
    );
    assert!(
        router
            .binding_label(ShortcutAction::CommandPalette)
            .contains("Ctrl")
    );
}

#[test]
fn keyboard_only_tracker_workflow_and_focus_loss_guard() {
    let state = open_app_state();
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);
    let cell = egui::Id::unique(("chipcomposer-beta-tracker-cell", 0, 0, 0));
    assert_eq!(harness.ctx.memory(|memory| memory.focused()), Some(cell));

    // Navigate and enter a note using only keyboard events.
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.row, 1);
    harness.event(Event::Text("C-4".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let patterns = &project.patterns;
    let pulse1 = patterns.iter().find(|p| p.id == PatternId(4)).unwrap();
    let row1 = pulse1.rows.iter().find(|row| row.row.0 == 1).unwrap();
    assert_eq!(
        row1.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert_eq!(harness.state().panels.tracker.selection.row, 2);

    // Instrument field entry via Tab + text.
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(
        harness.state().panels.tracker.selection.field,
        CellField::Instrument
    );
    harness.event(Event::Text("009".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let pulse1 = project
        .patterns
        .iter()
        .find(|p| p.id == PatternId(4))
        .unwrap();
    let row2 = pulse1.rows.iter().find(|row| row.row.0 == 2).unwrap();
    assert_eq!(row2.instrument, Some(nes_domain::InstrumentId(9)));
    assert_eq!(harness.state().panels.tracker.selection.row, 3);

    // Effect column selection and editing via keyboard (Ctrl+E cycles column).
    harness.key_press(Key::Tab); // Volume
    harness.run();
    harness.key_press(Key::Tab); // Effect
    harness.run();
    assert_eq!(
        harness.state().panels.tracker.selection.field,
        CellField::Effect
    );
    harness.key_press(Key::E); // no modifier: text would start entry? Use Ctrl+E below
    harness.run();
    // Reset any text entry from E; use Ctrl+E to cycle effect column.
    harness.state_mut().panels.tracker.entry = None;
    harness.key_combination_modifiers(command_modifiers(false), &[Key::E]);
    harness.run();
    assert_eq!(harness.state().panels.tracker.effect_column, 1);
    harness.event(Event::Text("PSD01".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let pulse1 = project
        .patterns
        .iter()
        .find(|p| p.id == PatternId(4))
        .unwrap();
    let row3 = pulse1.rows.iter().find(|row| row.row.0 == 3).unwrap();
    assert_eq!(row3.effects.len(), 1);
    assert_eq!(row3.effects[0].column, 1);
    assert_eq!(row3.effects[0].effect.0, "pitch.slide_down");

    // Ctrl+A range selection, Ctrl+C copy, destination offset paste, undo/redo.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::A]);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selected_row_range(), (0, 63));
    harness.key_press(Key::Home);
    harness.run();
    harness.key_combination_modifiers(
        Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
        &[Key::ArrowDown],
    );
    harness.run();
    assert_eq!(harness.state().panels.tracker.selected_row_range(), (0, 1));
    harness.key_combination_modifiers(command_modifiers(false), &[Key::C]);
    harness.run();
    assert!(harness.state().panels.tracker.clipboard.is_some());
    harness.key_press(Key::Home);
    harness.run();
    for _ in 0..16 {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }
    harness.key_combination_modifiers(command_modifiers(false), &[Key::V]);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let pulse1 = project
        .patterns
        .iter()
        .find(|p| p.id == PatternId(4))
        .unwrap();
    let row17 = pulse1.rows.iter().find(|row| row.row.0 == 17).unwrap();
    assert_eq!(
        row17.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Z]);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let pulse1 = project
        .patterns
        .iter()
        .find(|p| p.id == PatternId(4))
        .unwrap();
    assert!(pulse1.rows.iter().all(|row| row.row.0 != 17));
    harness.key_combination_modifiers(command_modifiers(true), &[Key::Z]);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let pulse1 = project
        .patterns
        .iter()
        .find(|p| p.id == PatternId(4))
        .unwrap();
    assert_eq!(
        pulse1
            .rows
            .iter()
            .find(|row| row.row.0 == 17)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );

    // Focus-loss/stuck-note guard: a held physical key is tracked while
    // pressed, and focus loss clears both held-key and partial-entry state.
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.selection.field = CellField::Note;
        panels.tracker.selection.row = 20;
        panels.tracker.entry = Some("C-".to_owned());
        let press = Event::Key {
            key: Key::Z,
            physical_key: Some(Key::Z),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let changed = panels.tracker.handle_events(&[press], &mut panels.editor);
        assert!(changed);
        assert_eq!(panels.tracker.held_physical_key_count(), 1);
        panels.handle_window_focus_loss();
        assert_eq!(panels.tracker.held_physical_key_count(), 0);
        assert!(panels.tracker.entry.is_none());
    }
}

#[test]
fn global_shortcuts_modes_palette_job_center_settings_and_monitor_work() {
    let mut state = open_app_state();
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let mut harness = build_harness(state);
    harness.run();

    // Mode shortcuts.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Compose);

    // Command palette keyboard-only flow: shortcut opens and focuses query,
    // typing filters, and Enter runs the selected command.
    harness.key_combination_modifiers(command_modifiers(true), &[Key::P]);
    harness.run();
    assert!(harness.state().show_command_palette);
    assert!(
        harness.ctx.text_edit_focused(),
        "command palette query should receive keyboard focus on open"
    );
    harness.event(Event::Text("Arrange mode".to_owned()));
    harness.run();
    assert_eq!(harness.state().command_palette_query, "Arrange mode");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    assert!(!harness.state().show_command_palette);

    // Arrow keys select among multiple matches before Enter runs the choice.
    harness.key_combination_modifiers(command_modifiers(true), &[Key::P]);
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.event(Event::Text("mode".to_owned()));
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Instruments);
    assert!(!harness.state().show_command_palette);

    // Mouse click still runs a filtered command.
    harness.key_combination_modifiers(command_modifiers(true), &[Key::P]);
    harness.run();
    harness.state_mut().command_palette_query = "Arrange mode".to_owned();
    harness.run();
    // Modal recentering uses the previous frame's measured content size; settle
    // two frames so the filtered button has a stable rect before clicking.
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::Button, "Arrange mode (Ctrl+Num4)")
        .click();
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    assert!(!harness.state().show_command_palette);

    // Job center and close.
    harness.key_combination_modifiers(command_modifiers(true), &[Key::J]);
    harness.run();
    assert!(harness.state().show_job_center);
    assert!(
        harness
            .query_all_by_label_contains("Job center")
            .next()
            .is_some()
    );
    harness.get_by_label("Close job center").click();
    harness.run();
    assert!(!harness.state().show_job_center);

    // Settings modal and close.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Comma]);
    harness.run();
    assert!(harness.state().show_settings);
    harness.get_by_label("Close settings").click();
    harness.run();
    assert!(!harness.state().show_settings);

    // Monitor scope dialog.
    harness.key_combination_modifiers(command_modifiers(true), &[Key::M]);
    harness.run();
    assert!(harness.state().show_monitor);
    assert!(
        harness
            .query_all_by_label_contains("Transport monitor and scopes")
            .next()
            .is_some()
    );
    // Modal dialogs must block global application shortcuts behind them.
    let mode_while_modal = harness.state().mode;
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run();
    assert_eq!(harness.state().mode, mode_while_modal);
    harness.key_combination_modifiers(command_modifiers(true), &[Key::J]);
    harness.run();
    assert!(!harness.state().show_job_center);
    harness.get_by_label("Close monitor").click();
    harness.run_steps(2);
    assert!(!harness.state().show_monitor);

    // Open-path focus shortcut.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::O]);
    harness.run();
    assert!(harness.ctx.text_edit_focused());
}

#[test]
fn keyboard_transport_and_save_shortcuts_work_with_mock_backend() {
    let dir = tempfile::tempdir().unwrap();
    let save_path = dir.path().join("shortcut-save.chipcomposer");
    let mut state = open_app_state();
    add_note(&mut state.panels.editor, 0, 60);
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    state.panels.controls.save_path = save_path.to_string_lossy().into_owned();
    let mut harness = build_harness(state);
    harness.run();
    // Ensure focus is not in a text field before global transport shortcuts.
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.run();

    // Space triggers async compile/play; wait for Playing.
    harness.key_press(Key::Space);
    wait_harness(&mut harness, |state| {
        state.panels.playback.transport() == TransportState::Playing
    });
    let _ = mock.take_commands();
    harness.key_press(Key::Space);
    wait_harness(&mut harness, |state| {
        state.panels.playback.transport() == TransportState::Paused
    });
    assert!(
        mock.take_commands()
            .contains(&nes_engine::PlaybackCommand::Pause)
    );
    // Ctrl+Space stops.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Space]);
    harness.run();
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Stopped
    );
    // Ctrl+S saves asynchronously through the existing background job path.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::S]);
    wait_harness(&mut harness, |state| {
        !state.panels.jobs.is_busy() && save_path.is_file()
    });
    assert!(save_path.is_file());
}

#[test]
fn validation_runs_off_thread_uses_domain_rules_and_discards_stale_results() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mut manager = ValidationManager::new();
    manager.request_validation(&editor).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(&editor);
        if !manager.is_busy() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "validation worker did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let report = manager.last_report().expect("validation report").clone();
    assert_eq!(report.revision, editor.revision().unwrap());
    assert!(manager.is_current_for(&editor));
    assert_eq!(
        report.error_count(),
        0,
        "new project should validate cleanly"
    );
    assert_eq!(
        report.diagnostics.len(),
        report.error_count() + report.warning_count() + report.info_count()
    );

    // Stale result: edit before polling the completion; result must be discarded.
    let mut stale_manager = ValidationManager::new();
    stale_manager.request_validation(&editor).unwrap();
    add_note(&mut editor, 4, 64);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        stale_manager.poll(&editor);
        if !stale_manager.is_busy() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "stale validation worker did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        stale_manager.last_report().is_none(),
        "stale validation result must not be applied to newer revision"
    );
    stale_manager.request_validation(&editor).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        stale_manager.poll(&editor);
        if !stale_manager.is_busy() {
            break;
        }
        assert!(Instant::now() < deadline, "validation retry did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        stale_manager.last_report().unwrap().revision,
        editor.revision().unwrap()
    );

    // UI button runs background validation and reports current status.
    let state = open_app_state();
    let mut harness = build_harness(state);
    harness.run();
    harness.get_by_label("Run validation").click();
    wait_harness(&mut harness, |state| {
        !state.panels.validation.is_busy()
            && state.panels.validation.is_current_for(&state.panels.editor)
    });
    assert!(
        harness
            .query_all_by_label_contains("Validation current for revision")
            .next()
            .is_some()
    );
}

#[test]
fn mock_export_failure_injection_preserves_session_and_discards_stale_results() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();
    let before_assets = editor.active_asset_snapshot();
    let before_diagnostics = editor.diagnostics().to_vec();

    let mut manager = MockExportManager::new();
    for failure in [
        MockExportFailure::InjectedValidation,
        MockExportFailure::InjectedWrite,
        MockExportFailure::InjectedVerification,
    ] {
        manager.request_export(&editor, failure).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            manager.poll(&editor);
            if !manager.is_busy() {
                break;
            }
            assert!(Instant::now() < deadline, "mock export did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(manager.status(), MockExportStatus::Failed { .. }));
        assert!(manager.last_error().is_some());
        assert_eq!(editor.project().unwrap(), &before_project);
        assert_eq!(editor.revision(), before_revision);
        assert_eq!(editor.active_asset_snapshot(), before_assets);
        assert_eq!(editor.diagnostics(), before_diagnostics.as_slice());
    }
    manager
        .request_export(&editor, MockExportFailure::None)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(&editor);
        if !manager.is_busy() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "mock export success did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(manager.status(), MockExportStatus::Succeeded(_)));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);

    // Stale result after project edit is discarded.
    let mut delayed = MockExportManager::with_delay(Duration::from_millis(60));
    delayed
        .request_export(&editor, MockExportFailure::None)
        .unwrap();
    add_note(&mut editor, 4, 64);
    let edited_project = editor.project().unwrap().clone();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        delayed.poll(&editor);
        if !delayed.is_busy() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "delayed mock export did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(
        delayed.status(),
        MockExportStatus::Discarded { .. }
    ));
    assert!(delayed.last_error().is_some());
    assert_eq!(editor.project().unwrap(), &edited_project);

    // Export mode UI exposes failure injection and success path.
    let mut state = open_app_state();
    {
        let snapshot = state.panels.editor.snapshot().unwrap();
        assert!(
            state
                .panels
                .editor
                .apply(DomainCommand::SetNote {
                    pattern: PatternId(4),
                    row: RowIndex(0),
                    note: Some(NoteEvent {
                        value: NoteValue::Chromatic { midi: MidiNote(60) },
                        articulation: Articulation::Normal,
                    }),
                })
                .is_ok()
        );
        let _ = snapshot;
    }
    state.mode = AppMode::Export;
    state.panels.controls.mock_export_failure = MockExportFailure::InjectedWrite;
    let mut harness = build_harness(state);
    harness.run();
    harness.get_by_label("Run mock export").click();
    wait_harness(&mut harness, |state| {
        !state.panels.mock_export.is_busy()
            && matches!(
                state.panels.mock_export.status(),
                MockExportStatus::Failed { .. }
            )
    });
    let after_failure = harness.state().panels.editor.project().unwrap().clone();
    assert!(matches!(
        harness.state().panels.mock_export.status(),
        MockExportStatus::Failed { .. }
    ));
    assert!(
        harness
            .query_all_by_label_contains("Mock export: failed")
            .next()
            .is_some()
    );
    harness
        .get_by_label("Mock failure: No injected failure")
        .click();
    harness.run();
    harness.get_by_label("Run mock export").click();
    wait_harness(&mut harness, |state| {
        !state.panels.mock_export.is_busy()
            && matches!(
                state.panels.mock_export.status(),
                MockExportStatus::Succeeded(_)
            )
    });
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &after_failure
    );
    assert!(
        harness
            .query_all_by_label_contains("Mock export: succeeded")
            .next()
            .is_some()
    );
}

#[test]
fn failure_injection_matrix_preserves_project_and_recovery_state() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();
    let before_saved = editor.saved_revision();
    let before_assets = editor.active_asset_snapshot();

    // Corrupt/malformed package open.
    let dir = tempfile::tempdir().unwrap();
    let corrupt = dir.path().join("corrupt.chipcomposer");
    std::fs::write(&corrupt, b"not a zip package").unwrap();
    assert!(editor.open_path(&corrupt).is_err());
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.saved_revision(), before_saved);
    assert_eq!(editor.active_asset_snapshot(), before_assets);

    // Failed save to an unwritable destination.
    let bad_save = dir.path().join("missing-dir").join("out.chipcomposer");
    assert!(editor.save_path(&bad_save).is_err());
    assert!(!bad_save.exists());
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.saved_revision(), before_saved);

    // Rejected domain transaction.
    assert!(
        editor
            .apply(DomainCommand::SetNote {
                pattern: PatternId(4),
                row: RowIndex(9999),
                note: Some(NoteEvent {
                    value: NoteValue::Chromatic { midi: MidiNote(60) },
                    articulation: Articulation::Normal,
                }),
            })
            .is_err()
    );
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);

    // Failed compilation preserves project/revision.
    editor
        .apply(DomainCommand::SetInstrument {
            pattern: PatternId(4),
            row: RowIndex(0),
            instrument: None,
        })
        .unwrap();
    let uncompilable_project = editor.project().unwrap().clone();
    let uncompilable_revision = editor.revision();
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    assert!(playback.compile(&editor, None).is_err());
    assert_eq!(editor.project().unwrap(), &uncompilable_project);
    assert_eq!(editor.revision(), uncompilable_revision);

    // Device failure during playback preserves project/revision.
    add_note(&mut editor, 0, 60);
    editor
        .apply(DomainCommand::SetInstrument {
            pattern: PatternId(4),
            row: RowIndex(0),
            instrument: Some(nes_domain::InstrumentId(9)),
        })
        .unwrap();
    let playable_project = editor.project().unwrap().clone();
    let playable_revision = editor.revision();
    playback.compile(&editor, None).unwrap();
    playback.play(&editor, None).unwrap();
    mock.inject_event(EngineEvent::DeviceChanged);
    playback.poll();
    assert!(!playback.has_controller());
    assert_eq!(editor.project().unwrap(), &playable_project);
    assert_eq!(editor.revision(), playable_revision);

    // Background validation never mutates the active editor.
    let mut validation = ValidationManager::new();
    validation.request_validation(&editor).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        validation.poll(&editor);
        if !validation.is_busy() {
            break;
        }
        assert!(Instant::now() < deadline, "validation did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(editor.project().unwrap(), &playable_project);
    assert_eq!(editor.revision(), playable_revision);
}

#[test]
fn mode_views_and_settings_audio_device_application_are_safe() {
    let mut state = open_app_state();
    add_note(&mut state.panels.editor, 0, 60);
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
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
    assert!(state.panels.playback.has_controller());

    let mut harness = build_harness(state);
    harness.run_steps(2);

    // Monitor modal exposes the compiled timeline activity scope and bounded
    // per-channel project-pattern activity meters (not live audio levels).
    assert!(
        harness
            .state()
            .panels
            .playback
            .output_activity_scope()
            .is_some_and(|bins| bins.iter().any(|&bin| bin > 0))
    );
    harness.state_mut().show_monitor = true;
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label_contains("Compiled timeline activity scope")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Channel headers / project-pattern activity meters")
            .next()
            .is_some()
    );
    harness.get_by_label("Close monitor").click();
    harness.run_steps(2);
    assert!(!harness.state().show_monitor);

    for (mode, expected_label) in [
        (AppMode::Samples, "DMC sample library"),
        (AppMode::Export, "Export review"),
        (AppMode::Instruments, "Instruments"),
        (AppMode::Arrange, "Order matrix"),
    ] {
        harness.state_mut().mode = mode;
        harness.run_steps(2);
        assert!(
            harness
                .query_all_by_label_contains(expected_label)
                .next()
                .is_some(),
            "mode {:?} did not render expected label {}",
            mode,
            expected_label
        );
    }

    // Settings device apply tears down the controller safely and keeps project.
    let project_before = harness.state().panels.editor.project().unwrap().clone();
    harness.state_mut().show_settings = true;
    harness.state_mut().panels.controls.audio_device = "ChipComposer Test Device".to_owned();
    harness.run_steps(4);
    harness.get_by_label("Apply audio device").click();
    harness.run_steps(4);
    assert!(!harness.state().panels.playback.has_controller());
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Stopped
    );
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &project_before
    );
    assert!(
        harness
            .state()
            .panels
            .editor
            .status()
            .text
            .contains("ChipComposer Test Device")
    );

    // Direct shortcut execution is deterministic and preserves editor state.
    let mut direct = open_app_state();
    execute_shortcut_action(&mut direct, ShortcutAction::ModeSamples);
    assert_eq!(direct.mode, AppMode::Samples);
    let project = direct.panels.editor.project().unwrap().clone();
    execute_shortcut_action(&mut direct, ShortcutAction::ToggleJobCenter);
    assert!(direct.show_job_center);
    assert_eq!(direct.panels.editor.project().unwrap(), &project);
}

#[test]
fn render_app_window_focus_loss_clears_stuck_keys_entry_and_drag() {
    let state = open_app_state();
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.selection.field = CellField::Note;
        panels.tracker.entry = Some("C-".to_owned());
        panels.piano_roll.drag = Some(NoteDragState {
            pattern: PatternId(4),
            source_row: 0,
            source_pitch: 60,
            end_row: 4,
            kind: NoteDragKind::Move,
            delta_x: 12.0,
            delta_y: 0.0,
        });
    }
    // Feed a held physical key through the same egui event path as the app.
    harness.event(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(
        harness.state().panels.tracker.held_physical_key_count(),
        1,
        "held physical key should be tracked while pressed"
    );
    harness.run_steps(2);

    // Simulate the platform reporting that the window lost focus.
    harness.input_mut().focused = false;
    harness.run();
    let state = harness.state();
    assert!(!state.window_focused);
    assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
    assert!(state.panels.tracker.entry.is_none());
    assert!(state.panels.piano_roll.drag.is_none());
    assert!(
        state
            .panels
            .editor
            .status()
            .text
            .contains("Window focus lost"),
        "focus-loss cleanup should be reported in status"
    );
    harness.input_mut().focused = true;
    harness.run();
    assert!(harness.state().window_focused);
}
