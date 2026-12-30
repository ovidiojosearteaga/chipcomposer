mod common;

use std::path::Path;
use std::sync::Arc;

use chipcomposer_gui::app::{AppMode, AppState, render_app};
use chipcomposer_gui::piano_roll::{NoteDragKind, NoteDragState};
use chipcomposer_gui::shortcuts::{ShortcutAction, ShortcutRouter};
use chipcomposer_gui::tracker::{CellField, cell_widget_id};
use chipcomposer_gui::{DEFAULT_MOCK_SAMPLE_RATE, PanelsState, PlaybackManager};
use common::fixture::{FixtureAssetSet, fixture_project, large_fixture_project};
use common::write_package;
use eframe::egui::{self, Event, ImeEvent, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use nes_domain::{InstrumentId, MidiNote, NoteValue, PatternId};
use nes_engine::{MockPlaybackController, TransportState};

fn open_app_state(path: &Path) -> AppState {
    let mut state = AppState::new();
    state.panels.editor.open_path(path).unwrap();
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

fn build_harness(state: AppState, width: f32, height: f32) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(width, height))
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

fn selected_tracker_cell_labels(harness: &Harness<'_, AppState>) -> Vec<String> {
    harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node.is_selected() == Some(true)
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn selected_piano_note_labels(harness: &Harness<'_, AppState>) -> Vec<String> {
    harness
        .query_all_by(|node| {
            node.role() == Role::Button
                && node.is_selected() == Some(true)
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Piano roll note "))
        })
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn status_labels_containing(harness: &Harness<'_, AppState>, needle: &str) -> usize {
    harness
        .query_all_by(|node| {
            node.role() == Role::Status && node.label().is_some_and(|label| label.contains(needle))
        })
        .count()
}

#[test]
fn tracker_semantic_selection_tracks_navigation_focus_and_virtualization() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-tracker.chipcomposer");
    write_package(
        &path,
        &large_fixture_project(1024),
        &FixtureAssetSet::default_fixture(),
    );
    let mut harness = build_harness(open_app_state(&path), 1280.0, 900.0);
    harness.run();
    harness.run_steps(2);

    // Stable selected-cell identity, label, role, focus, and summary.
    assert_eq!(
        selected_tracker_cell_labels(&harness),
        vec!["Tracker cell Pulse 1 row 0000 Note: C-4".to_owned()]
    );
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(cell_widget_id(
            0,
            nes_hardware::Channel::Pulse1,
            CellField::Note
        ))
    );
    assert!(status_labels_containing(&harness, "Selected cell: Pulse 1 row 0000 Note = C-4") >= 1);
    assert!(
        status_labels_containing(&harness, "pattern #10") >= 1,
        "selected-cell summary must include pattern context"
    );
    assert!(
        status_labels_containing(&harness, "order 00, song #") >= 1,
        "selected-cell summary must include order/song context"
    );

    // Keyboard navigation updates selection, focus, label, and status together.
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(
        selected_tracker_cell_labels(&harness),
        vec!["Tracker cell Pulse 1 row 0001 Inst: ---".to_owned()]
    );
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(cell_widget_id(
            1,
            nes_hardware::Channel::Pulse1,
            CellField::Instrument
        ))
    );
    assert!(status_labels_containing(&harness, "Selected cell: Pulse 1 row 0001 Inst = ---") >= 1);

    // Cross channel/field navigation stays semantic and single-selection.
    for _ in 0..3 {
        harness.key_press(Key::ArrowRight);
        harness.run();
    }
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        nes_hardware::Channel::Pulse2
    );
    assert_eq!(
        harness.state().panels.tracker.selection.field,
        CellField::Note
    );
    assert_eq!(
        selected_tracker_cell_labels(&harness),
        vec!["Tracker cell Pulse 2 row 0001 Note: ---".to_owned()]
    );
    assert!(status_labels_containing(&harness, "Selected cell: Pulse 2 row 0001 Note = ---") >= 1);

    // Virtualized recycling: far-jump selection removes stale widget/semantic state.
    {
        let tracker = &mut harness.state_mut().panels.tracker;
        tracker.selection.row = 900;
        tracker.pending_scroll_to_row = Some(900);
        tracker.focus_requested = true;
    }
    harness.run_steps(3);
    assert_eq!(
        selected_tracker_cell_labels(&harness),
        vec!["Tracker cell Pulse 2 row 0900 Note: ---".to_owned()]
    );
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(cell_widget_id(
            900,
            nes_hardware::Channel::Pulse2,
            CellField::Note
        ))
    );
    assert!(status_labels_containing(&harness, "Selected cell: Pulse 2 row 0900 Note = ---") >= 1);
    assert!(
        harness
            .query_all_by_label_contains("Tracker cell Pulse 2 row 0001")
            .next()
            .is_none(),
        "recycled virtualized tracker must not keep stale row-1 semantic nodes"
    );
}

#[test]
fn piano_roll_selection_edit_clipboard_and_project_replacement_semantics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-piano.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut harness = build_harness(open_app_state(&path), 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    let note_label_prefix = "Piano roll note C4 at row 0000";
    assert!(
        harness
            .query_all_by_label_contains(note_label_prefix)
            .next()
            .is_some()
    );
    assert!(selected_piano_note_labels(&harness).is_empty());

    // Selecting a note updates selected state and accessible status summary.
    harness.get_by_label_contains(note_label_prefix).click();
    harness.run();
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, Some(0));
    let selected = selected_piano_note_labels(&harness);
    assert_eq!(selected.len(), 1);
    assert!(selected[0].starts_with(note_label_prefix));
    assert!(status_labels_containing(&harness, "Selected note: C4 at row 0000") >= 1);
    assert!(status_labels_containing(&harness, "Pulse 1 pattern #10") >= 1);

    // Selection and keyboard focus remain distinct and consistent: moving focus
    // back to the tracker cell preserves note selection.
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.run_steps(2);
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(cell_widget_id(
            0,
            nes_hardware::Channel::Pulse1,
            CellField::Note
        ))
    );
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, Some(0));
    let selected = selected_piano_note_labels(&harness);
    assert_eq!(selected.len(), 1);
    assert!(selected[0].starts_with(note_label_prefix));

    // Editing moves selection and updates both visible label and summary.
    harness
        .get_by_role_and_label(Role::Button, "Move note right")
        .click();
    harness.run();
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, Some(1));
    assert!(
        selected_piano_note_labels(&harness)
            .iter()
            .any(|label| label.starts_with("Piano roll note C4 at row 0001"))
    );
    assert!(status_labels_containing(&harness, "Selected note: C4 at row 0001") >= 1);

    // Undo/redo never leave stale selected-note references.
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    let selected_row = harness.state().panels.piano_roll.selected_note_row;
    let selected_labels = selected_piano_note_labels(&harness);
    assert!(
        selected_row.is_none() || selected_row == Some(0),
        "undo left stale selected row: {selected_row:?}"
    );
    if selected_row.is_none() {
        assert!(selected_labels.is_empty());
        assert!(status_labels_containing(&harness, "No note selected") >= 1);
    } else {
        assert!(
            selected_labels
                .iter()
                .any(|label| label.contains("row 0000"))
        );
    }
    harness.get_by_role_and_label(Role::Button, "Redo").click();
    harness.run();
    let selected_row = harness.state().panels.piano_roll.selected_note_row;
    let selected_labels = selected_piano_note_labels(&harness);
    assert!(
        selected_row.is_none()
            || selected_labels
                .iter()
                .any(|label| label.contains(&format!("row {:04}", selected_row.unwrap()))),
        "redo selection and semantic tree diverged"
    );

    // Clipboard cut clears selection; undo restores the note without a stale
    // selected semantic node.
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    harness.get_by_label_contains(note_label_prefix).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Cut note")
        .click();
    harness.run();
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, None);
    assert!(selected_piano_note_labels(&harness).is_empty());
    assert!(status_labels_containing(&harness, "No note selected") >= 1);
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains(note_label_prefix)
            .next()
            .is_some()
    );
    assert!(selected_piano_note_labels(&harness).is_empty());
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, None);

    // Project replacement clears selection/clipboard and exposes only new
    // project semantic selection.
    harness.get_by_label_contains(note_label_prefix).click();
    harness.run();
    let selected = selected_piano_note_labels(&harness);
    assert_eq!(selected.len(), 1);
    assert!(selected[0].starts_with(note_label_prefix));
    {
        let PanelsState {
            editor, tracker, ..
        } = &mut harness.state_mut().panels;
        assert!(tracker.copy_selected_rows(editor));
        assert!(tracker.clipboard.is_some());
    }
    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    if harness
        .state()
        .panels
        .controls
        .pending_new_project_confirmation
    {
        harness
            .get_by_role_and_label(Role::Button, "Discard and create new project")
            .click();
        harness.run();
    }
    harness.run_steps(2);
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, None);
    assert!(harness.state().panels.tracker.clipboard.is_none());
    assert!(selected_piano_note_labels(&harness).is_empty());
    assert!(status_labels_containing(&harness, "No note selected") >= 1);
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .is_some_and(|project| project.patterns.iter().all(|p| p.id != PatternId(10)))
    );
    assert_eq!(status_labels_containing(&harness, "pattern #10"), 0);
    let expected = harness
        .state()
        .panels
        .tracker
        .selected_cell_summary(harness.state().panels.editor.project().unwrap());
    assert!(status_labels_containing(&harness, &expected) >= 1);
    assert_eq!(selected_tracker_cell_labels(&harness).len(), 1);
}

#[test]
fn shortcut_router_modifiers_release_focus_and_ime_precedence() {
    let router = ShortcutRouter::new();
    assert_eq!(
        router.action_for(Key::Z, command_modifiers(true)),
        Some(ShortcutAction::Redo)
    );
    assert_eq!(
        router.action_for(Key::Y, command_modifiers(false)),
        Some(ShortcutAction::Redo)
    );
    assert_eq!(
        router.action_for(
            Key::S,
            Modifiers {
                ctrl: true,
                command: true,
                shift: true,
                ..Modifiers::NONE
            }
        ),
        None,
        "extra shift modifier must not match Ctrl+S"
    );
    assert_eq!(
        router.action_for(
            Key::Space,
            Modifiers {
                shift: true,
                ..Modifiers::NONE
            }
        ),
        None
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-shortcuts.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut state = open_app_state(&path);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let mut harness = build_harness(state, 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    // Key-release events never execute a shortcut.
    harness.input_mut().events.push(Event::Key {
        key: Key::Num4,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: command_modifiers(false),
    });
    harness.run_steps(1);
    assert_eq!(harness.state().mode, AppMode::Compose);

    // Focused checkbox owns Space; global Play/Pause must not double-fire.
    assert!(!harness.state().panels.settings.high_contrast);
    harness.get_by_label("High contrast").focus();
    harness.run();
    assert!(
        harness.ctx.memory(|memory| memory.focused()).is_some(),
        "focused checkbox should hold keyboard focus"
    );
    harness.key_press(Key::Space);
    harness.run_steps(1);
    assert!(
        harness.state().panels.settings.high_contrast,
        "Space should activate the focused checkbox once"
    );
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Stopped
    );
    assert_eq!(
        mock.queued_commands(),
        0,
        "focused widget Space must not also trigger global Play/Pause"
    );
    // Ctrl+Space Stop remains a global modifier shortcut with a focused widget.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Space]);
    harness.run();
    assert_eq!(
        mock.queued_commands(),
        1,
        "Ctrl+Space Stop should still dispatch while a non-tracker widget is focused"
    );
    let _ = mock.take_commands();

    // Modifier global shortcuts remain active with a focused widget.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Compose);

    // Text entry blocks global actions.
    harness
        .get_by_role_and_label(Role::TextInput, "Project package path")
        .click();
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Compose);

    // IME composition alone (without text-edit focus) blocks global shortcuts.
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.run_steps(2);
    assert!(!harness.ctx.text_edit_focused());
    harness.event(Event::Ime(ImeEvent::Preedit {
        text: "C".to_owned(),
        active_range_chars: Some(0..1),
    }));
    harness.run_steps(1);
    assert!(harness.state().ime_composing);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Compose);
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(
        harness.state().panels.playback.transport(),
        TransportState::Stopped
    );
    assert_eq!(mock.queued_commands(), 0);

    harness.event(Event::Ime(ImeEvent::Commit("C".to_owned())));
    harness.run_steps(1);
    assert!(!harness.state().ime_composing);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run();

    // Modal precedence and dismissal: shortcuts resume after closing.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Comma]);
    harness.run();
    assert!(harness.state().show_settings);
    assert!(
        harness
            .query_all_by_label_contains("Ctrl+Num4 — Arrange mode")
            .next()
            .is_some(),
        "settings should expose shortcut discoverability text"
    );
    assert!(
        harness
            .query_all_by_label_contains("Command palette")
            .next()
            .is_some()
    );
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Compose);
    harness.get_by_label("Close settings").click();
    harness.run_steps(2);
    assert!(!harness.state().show_settings);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run();

    // Mode transition clears held-key/partial-entry/drag state (no stuck key).
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.state_mut().panels.tracker.physical_piano_mode = true;
    harness.run_steps(2);
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.entry = Some("C-".to_owned());
        panels.piano_roll.drag = Some(NoteDragState {
            pattern: PatternId(10),
            source_row: 0,
            source_pitch: 60,
            end_row: 4,
            kind: NoteDragKind::Move,
            delta_x: 8.0,
            delta_y: 0.0,
        });
    }
    // Keep an active preview so mode transition cleanup is directly asserted.
    {
        let PanelsState {
            editor, playback, ..
        } = &mut harness.state_mut().panels;
        playback
            .preview_note(
                editor,
                nes_hardware::Channel::Pulse1,
                InstrumentId(40),
                &NoteValue::Chromatic { midi: MidiNote(60) },
            )
            .unwrap();
    }
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        1
    );
    let revision_before_mode = harness.state().panels.editor.revision();
    // While partial cell entry is active, the global mode shortcut is blocked
    // (text-entry precedence) and does not discard the entry.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run_steps(2);
    assert_eq!(harness.state().mode, AppMode::Compose);
    assert!(harness.state().panels.tracker.entry.is_some());
    // A mouse/menu mode action still switches mode and clears transient state.
    chipcomposer_gui::app::execute_shortcut_action(
        harness.state_mut(),
        ShortcutAction::ModeArrange,
    );
    harness.run_steps(2);
    assert_eq!(harness.state().mode, AppMode::Arrange);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 0);
    assert!(harness.state().panels.tracker.entry.is_none());
    assert!(harness.state().panels.piano_roll.drag.is_none());
    assert_eq!(
        harness
            .state()
            .panels
            .playback
            .preview_active_channel_count(),
        0
    );
    assert_eq!(
        harness.state().panels.editor.revision(),
        revision_before_mode,
        "mode switch must not mutate the project via stale held keys"
    );
    // A stale release in the non-Compose mode is harmless.
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    assert_eq!(
        harness.state().panels.editor.revision(),
        revision_before_mode
    );
}

#[test]
fn arrangement_selection_syncs_across_panels_and_modes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-arrangement.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut harness = build_harness(open_app_state(&path), 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    // Switch to Arrange mode and confirm accessible order-cell labels/selection.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run_steps(2);
    assert_eq!(harness.state().mode, AppMode::Arrange);
    assert!(
        harness
            .query_all_by_label_contains("Order 00")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("P1: #10 Pulse 1 A")
            .next()
            .is_some()
    );
    fn toggled_true_count(harness: &Harness<'_, AppState>, prefix: &str) -> usize {
        harness
            .query_all_by(|node| node.label().is_some_and(|label| label.starts_with(prefix)))
            .filter(|node| {
                node.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
            })
            .count()
    }
    // egui selectable labels expose their checked/selected state as AccessKit
    // toggled state.
    assert_eq!(toggled_true_count(&harness, "P1: #10 Pulse 1 A"), 1);

    // Selecting another channel cell updates shared semantic selection.
    {
        let target = harness
            .query_all_by_label_contains("P2: #11 Pulse 2 A")
            .next()
            .expect("order cell P2");
        target.click();
    }
    harness.run_steps(2);
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        nes_hardware::Channel::Pulse2
    );
    assert_eq!(toggled_true_count(&harness, "P2: #11 Pulse 2 A"), 1);
    assert_eq!(toggled_true_count(&harness, "P1: #10 Pulse 1 A"), 0);

    // Return to Compose: tracker/piano-roll/inspector selection agree.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num1]);
    harness.run_steps(3);
    assert_eq!(harness.state().mode, AppMode::Compose);
    assert_eq!(
        selected_tracker_cell_labels(&harness),
        vec!["Tracker cell Pulse 2 row 0000 Note: E-4".to_owned()]
    );
    assert!(status_labels_containing(&harness, "Selected cell: Pulse 2 row 0000 Note = E-4") >= 1);
    assert!(
        harness
            .query_all_by_label_contains(
                "Inspector selection: Selected cell: Pulse 2 row 0000 Note = E-4"
            )
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Status bar: Selected cell: Pulse 2 row 0000 Note = E-4")
            .next()
            .is_some()
    );
}

#[test]
fn stale_ime_event_on_focus_loss_and_return_is_quarantined() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-ime-focus.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut harness = build_harness(open_app_state(&path), 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    // Focus loss with a stale IME preedit clears composition state.
    harness.input_mut().focused = false;
    harness
        .input_mut()
        .events
        .push(Event::Ime(ImeEvent::Preedit {
            text: "X".to_owned(),
            active_range_chars: Some(0..1),
        }));
    harness.run_steps(1);
    assert!(!harness.state().ime_composing);
    assert!(!harness.state().window_focused);

    // Focus return transition quarantines a stale IME preedit too.
    harness.input_mut().focused = true;
    harness
        .input_mut()
        .events
        .push(Event::Ime(ImeEvent::Preedit {
            text: "Y".to_owned(),
            active_range_chars: Some(0..1),
        }));
    harness.run_steps(1);
    assert!(!harness.state().ime_composing);
    assert!(harness.state().window_focused);

    // Next normal frame accepts shortcuts again.
    harness.run_steps(1);
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Num4]);
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Arrange);
}

#[test]
fn modal_accessibility_and_dock_splitter_limitation_are_explicit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-modals.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut harness = build_harness(open_app_state(&path), 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    // All own widgets are named; only upstream egui_dock splitters lack labels.
    let unnamed_non_splitter: Vec<String> = harness
        .unnamed_widgets()
        .into_iter()
        .filter(|entry| !entry.starts_with("Splitter"))
        .collect();
    assert!(
        unnamed_non_splitter.is_empty(),
        "unnamed non-splitter widgets: {unnamed_non_splitter:?}"
    );

    // Upstream egui_dock 0.23 exposes Role::Splitter with orientation/value/
    // actions but no accessible name hook. Verify the limitation and that an
    // accessible named layout-reset alternative exists.
    let splitters: Vec<_> = harness.query_all_by_role(Role::Splitter).collect();
    assert!(
        !splitters.is_empty(),
        "default dock layout should have splitters"
    );
    assert!(
        splitters
            .iter()
            .all(|node| node.accesskit_node().label().is_none()),
        "documented upstream splitter naming limitation changed; update T6 record"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Reset layout")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Save layout")
            .is_some()
    );
    let reset_binding = harness
        .state()
        .shortcuts
        .binding_label(ShortcutAction::ResetLayout);
    assert!(reset_binding.contains("Alt") && reset_binding.contains("R"));
    assert!(reset_binding.contains("Ctrl"));

    // Each modal/confirmation exposes named semantic content and controls.
    type ModalScenario = (&'static str, fn(&mut AppState), &'static str);
    let modal_scenarios: [ModalScenario; 7] = [
        (
            "job center",
            |state| state.show_job_center = true,
            "Job center",
        ),
        ("settings", |state| state.show_settings = true, "Settings"),
        (
            "monitor",
            |state| state.show_monitor = true,
            "Transport monitor and scopes",
        ),
        (
            "command palette",
            |state| state.show_command_palette = true,
            "Command palette",
        ),
        (
            "new project confirmation",
            |state| state.panels.controls.pending_new_project_confirmation = true,
            "Unsaved changes",
        ),
        (
            "open confirmation",
            |state| {
                state.panels.controls.pending_open_confirmation =
                    Some("candidate.chipcomposer".to_owned());
            },
            "Unsaved changes",
        ),
        (
            "delete pattern confirmation",
            |state| {
                state.panels.controls.pending_delete_pattern = Some(PatternId(10));
            },
            "Delete unused pattern?",
        ),
    ];
    for (name, open, expected_heading) in modal_scenarios {
        open(harness.state_mut());
        harness.run_steps(2);
        assert!(
            harness
                .query_all_by_label_contains(expected_heading)
                .next()
                .is_some(),
            "modal scenario {name} did not expose heading {expected_heading}"
        );
        let unnamed: Vec<String> = harness
            .unnamed_widgets()
            .into_iter()
            .filter(|entry| !entry.starts_with("Splitter"))
            .collect();
        assert!(
            unnamed.is_empty(),
            "modal scenario {name} has unnamed widgets: {unnamed:?}"
        );
        let state = harness.state_mut();
        state.show_job_center = false;
        state.show_settings = false;
        state.show_monitor = false;
        state.show_command_palette = false;
        state.command_palette_query.clear();
        state.panels.controls.pending_new_project_confirmation = false;
        state.panels.controls.pending_open_confirmation = None;
        state.panels.controls.pending_delete_pattern = None;
        harness.run_steps(2);
    }
}

#[test]
fn shortcut_dispatch_is_consistent_across_modes_and_no_duplicate_execution() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t6-modes.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut state = open_app_state(&path);
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let mut harness = build_harness(state, 1280.0, 920.0);
    harness.run();
    harness.run_steps(2);

    // Same shortcut mapping works in every editor mode.
    for (key, expected) in [
        (Key::Num2, AppMode::Instruments),
        (Key::Num3, AppMode::Samples),
        (Key::Num4, AppMode::Arrange),
        (Key::Num5, AppMode::Export),
        (Key::Num1, AppMode::Compose),
    ] {
        harness.key_combination_modifiers(command_modifiers(false), &[key]);
        harness.run();
        assert_eq!(harness.state().mode, expected);
    }

    // Tracker-focused Undo executes once (tracker path only, no global double).
    harness.state_mut().panels.tracker.focus_requested = true;
    harness.run_steps(2);
    let before = harness.state().panels.editor.revision();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.event(Event::Text("C-4".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_ne!(harness.state().panels.editor.revision(), before);
    let after_edit = harness.state().panels.editor.revision();
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Z]);
    harness.run();
    // One undo must restore the pattern row; a duplicated global+tracker undo
    // would move a second history step.
    let after_undo = harness.state().panels.editor.revision();
    assert_ne!(after_undo, after_edit);
    assert_eq!(
        common::pattern_row(harness.state().panels.editor.project().unwrap(), 10, 1),
        None
    );
    assert!(harness.state().panels.editor.can_redo());
}
