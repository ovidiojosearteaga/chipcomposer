mod common;

use std::path::Path;

use chipcomposer_gui::EditorState;
use chipcomposer_gui::PanelsState;
use chipcomposer_gui::TrackerState;
use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::piano_roll::{NoteBlock, PianoRollState, derive_note_blocks};
use common::fixture::{FixtureAssetSet, fixture_project};
use common::{pattern_row, write_package};
use eframe::egui::{self, Event, Modifiers, PointerButton, Role, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{Articulation, DomainCommand, MidiNote, NoteValue, PatternId};
use nes_hardware::Channel;

fn open_fixture(
    dir: &tempfile::TempDir,
) -> (
    EditorState,
    TrackerState,
    PianoRollState,
    std::path::PathBuf,
) {
    let path = dir.path().join("piano-roll.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut editor = EditorState::new();
    editor.open_path(&path).unwrap();
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    let mut piano_roll = PianoRollState::new();
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    (editor, tracker, piano_roll, path)
}

fn opened_panels(path: &Path) -> PanelsState {
    let mut panels = PanelsState::default();
    panels.editor.open_path(path).unwrap();
    if let Some(project) = panels.editor.project() {
        panels.tracker.sync_to_project(project);
        panels.piano_roll.sync_to_project(&panels.tracker, project);
    }
    panels
}

fn build_app_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn active_blocks(tracker: &TrackerState, project: &nes_domain::Project) -> Vec<NoteBlock> {
    tracker
        .selected_channel_pattern(project)
        .map(derive_note_blocks)
        .unwrap_or_default()
}

fn click_at(harness: &mut Harness<'_, AppState>, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    harness.run_steps(1);
}

#[test]
fn piano_roll_derives_note_blocks_from_real_fixture_project() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, mut piano_roll, _path) = open_fixture(&dir);
    let project = editor.project().unwrap();

    let pulse1 = active_blocks(&tracker, project);
    assert_eq!(pulse1.len(), 3);
    assert_eq!(
        pulse1[0],
        NoteBlock {
            onset_row: 0,
            end_row: 4,
            value: NoteValue::Chromatic { midi: MidiNote(60) },
            pitch: 60,
            articulation: Articulation::Normal,
        }
    );
    assert_eq!(pulse1[1].pitch, 64);
    assert_eq!((pulse1[1].onset_row, pulse1[1].end_row), (4, 8));
    assert_eq!(pulse1[2].pitch, 67);
    assert_eq!(pulse1[2].articulation, Articulation::Legato);
    assert_eq!((pulse1[2].onset_row, pulse1[2].end_row), (8, 12));

    // Cut at row 12 is a span terminator, not a note block.
    assert!(pulse1.iter().all(|block| block.onset_row != 12));

    let before = editor.project().unwrap().clone();

    // Switching channels projects the matching pattern without touching data.
    tracker.selection.channel = Channel::Triangle;
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    let triangle = active_blocks(&tracker, editor.project().unwrap());
    assert_eq!(triangle.len(), 2);
    assert_eq!(triangle[0].pitch, 48);
    assert_eq!((triangle[0].onset_row, triangle[0].end_row), (0, 4));
    assert_eq!(triangle[1].pitch, 53);
    assert_eq!(triangle[1].articulation, Articulation::Legato);
    assert_eq!((triangle[1].onset_row, triangle[1].end_row), (8, 16));

    tracker.selection.channel = Channel::Noise;
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    let noise = active_blocks(&tracker, editor.project().unwrap());
    assert_eq!(noise.len(), 1);
    assert_eq!(noise[0].pitch, 5);
    assert_eq!(
        noise[0].value,
        NoteValue::Noise {
            period: nes_domain::PeriodIndex(5)
        }
    );
    assert_eq!((noise[0].onset_row, noise[0].end_row), (0, 8));

    tracker.selection.channel = Channel::Dmc;
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    let dmc = active_blocks(&tracker, editor.project().unwrap());
    assert_eq!(dmc.len(), 1);
    assert_eq!(dmc[0].pitch, 3);
    assert_eq!(
        dmc[0].value,
        NoteValue::Dmc {
            rate: nes_domain::PeriodIndex(3)
        }
    );

    // Channel switching is selection-only and does not mutate the project.
    assert_eq!(editor.project().unwrap(), &before);

    // Switching patterns through the supported order-cell command.
    tracker.selection.song = Some(nes_domain::SongId(2));
    tracker.selection.section = Some(nes_domain::SectionId(3));
    tracker.selection.order = Some(1);
    tracker.selection.channel = Channel::Pulse2;
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert!(
        tracker
            .selected_channel_pattern(editor.project().unwrap())
            .is_none()
    );
    assert_eq!(piano_roll.selected_note_row, None);

    assert!(piano_roll.assign_pattern(&mut editor, &mut tracker, PatternId(11)));
    assert_eq!(
        editor.project().unwrap().songs[0].sections[0].orders[1].cells[1],
        Some(PatternId(11))
    );
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    let pulse2 = active_blocks(&tracker, editor.project().unwrap());
    assert_eq!(pulse2.len(), 1);
    assert_eq!((pulse2[0].onset_row, pulse2[0].end_row), (0, 8));
    assert_eq!(pulse2[0].pitch, 64);

    assert!(editor.undo().is_ok());
    tracker.sync_to_project(editor.project().unwrap());
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert_eq!(
        editor.project().unwrap().songs[0].sections[0].orders[1].cells[1],
        None
    );
    assert!(
        tracker
            .selected_channel_pattern(editor.project().unwrap())
            .is_none()
    );
}

#[test]
fn piano_roll_edits_use_domain_commands_with_undo_and_redo() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, mut piano_roll, _path) = open_fixture(&dir);
    let initial_revision = editor.revision();

    // Insert through SetNote.
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 62, 1));
    let row = pattern_row(editor.project().unwrap(), 10, 1).expect("inserted note row");
    assert_eq!(
        row.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(62) }
    );
    assert_eq!(piano_roll.selected_note_row, Some(1));
    assert!(editor.revision() > initial_revision);

    // Inserting over an existing note event is rejected without a mutation.
    let revision = editor.revision();
    assert!(!piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    assert_eq!(editor.revision(), revision);
    assert!(
        editor
            .status()
            .text
            .contains("already contains a note event")
    );

    // Move vertically through SetNote.
    assert!(piano_roll.move_selected_note(&mut editor, &mut tracker, 0, 2));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(64) }
    );

    // Move horizontally through one atomic Batch.
    let revision_before_move = editor.revision();
    assert!(piano_roll.move_selected_note(&mut editor, &mut tracker, 1, 0));
    assert!(pattern_row(editor.project().unwrap(), 10, 1).is_none());
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 2)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(64) }
    );
    assert_eq!(editor.revision(), revision_before_move.map(|r| r + 1));
    assert_eq!(piano_roll.selected_note_row, Some(2));

    // One undo reverses the whole horizontal move.
    assert!(editor.undo().is_ok());
    tracker.sync_to_project(editor.project().unwrap());
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(64) }
    );
    assert!(pattern_row(editor.project().unwrap(), 10, 2).is_none());

    assert!(editor.redo().is_ok());
    tracker.sync_to_project(editor.project().unwrap());
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert!(pattern_row(editor.project().unwrap(), 10, 1).is_none());
    assert!(pattern_row(editor.project().unwrap(), 10, 2).is_some());

    // Resize by inserting an explicit Cut stop event.
    piano_roll.select_note(PatternId(10), 2);
    assert!(piano_roll.resize_selected_note(&mut editor, &mut tracker, -1));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 3)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );
    let blocks = active_blocks(&tracker, editor.project().unwrap());
    let resized = blocks
        .iter()
        .find(|block| block.onset_row == 2)
        .expect("resized block");
    assert_eq!(resized.end_row, 3);

    // Extending back to the next retrigger clears the explicit stop event.
    assert!(piano_roll.resize_selected_note(&mut editor, &mut tracker, 1));
    assert!(pattern_row(editor.project().unwrap(), 10, 3).is_none());
    let blocks = active_blocks(&tracker, editor.project().unwrap());
    let extended = blocks
        .iter()
        .find(|block| block.onset_row == 2)
        .expect("extended block");
    assert_eq!(extended.end_row, 4);

    // Deleting a resized note clears both the note and its trailing stop.
    assert!(piano_roll.resize_selected_note(&mut editor, &mut tracker, -1));
    assert!(pattern_row(editor.project().unwrap(), 10, 3).is_some());
    assert!(piano_roll.delete_selected_note(&mut editor, &mut tracker));
    assert!(pattern_row(editor.project().unwrap(), 10, 2).is_none());
    assert!(pattern_row(editor.project().unwrap(), 10, 3).is_none());
    assert_eq!(piano_roll.selected_note_row, None);

    // Undo restores the note and its trailing stop as one history item.
    assert!(editor.undo().is_ok());
    tracker.sync_to_project(editor.project().unwrap());
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert!(pattern_row(editor.project().unwrap(), 10, 2).is_some());
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 3)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );
}

#[test]
fn piano_roll_save_and_reopen_preserves_edited_notes() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, mut piano_roll, _path) = open_fixture(&dir);

    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 61, 1));
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 62, 2));
    piano_roll.select_note(PatternId(10), 2);
    assert!(piano_roll.resize_selected_note(&mut editor, &mut tracker, -1));
    assert!(piano_roll.move_selected_note(&mut editor, &mut tracker, 0, 1));
    let expected_project = editor.project().unwrap().clone();

    let saved_path = dir.path().join("saved-piano-roll.chipcomposer");
    editor.save_path(&saved_path).unwrap();
    assert!(!editor.is_dirty());

    let mut fresh_editor = EditorState::new();
    fresh_editor.open_path(&saved_path).unwrap();
    assert_eq!(fresh_editor.project().unwrap(), &expected_project);
    let mut fresh_tracker = TrackerState::new();
    fresh_tracker.sync_to_project(fresh_editor.project().unwrap());
    let mut fresh_piano = PianoRollState::new();
    fresh_piano.sync_to_project(&fresh_tracker, fresh_editor.project().unwrap());

    let blocks = active_blocks(&fresh_tracker, fresh_editor.project().unwrap());
    let row1 = blocks
        .iter()
        .find(|block| block.onset_row == 1)
        .expect("row 1 note survived reopen");
    assert_eq!(row1.pitch, 61);
    assert_eq!(row1.end_row, 2);
    let row2 = blocks
        .iter()
        .find(|block| block.onset_row == 2)
        .expect("row 2 note survived reopen");
    assert_eq!(row2.pitch, 63);
    assert_eq!(row2.end_row, 3);
    assert_eq!(
        pattern_row(fresh_editor.project().unwrap(), 10, 3)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );
}

#[test]
fn piano_roll_panel_has_accessible_named_controls() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accessible-piano-roll.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let panels = opened_panels(&path);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 700.0))
        .with_accessibility_check(true)
        .build_ui_state(
            |ui, panels: &mut PanelsState| {
                let PanelsState {
                    editor,
                    tracker,
                    piano_roll,
                    settings,
                    ..
                } = panels;
                chipcomposer_gui::piano_roll::show_piano_roll(
                    ui,
                    editor,
                    tracker,
                    piano_roll,
                    settings.high_contrast,
                );
            },
            panels,
        );
    harness.run();
    let unnamed = harness.unnamed_widgets();
    assert!(
        unnamed.is_empty(),
        "unnamed piano-roll widgets: {unnamed:?}"
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano key C4")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll timeline")
            .next()
            .is_some()
    );
}

fn drag_between(harness: &mut Harness<'_, AppState>, start: egui::Pos2, end: egui::Pos2) {
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    harness.hover_at(end);
    harness.run();
    harness.drop_at(end);
    harness.run();
    harness.run_steps(1);
}

#[test]
fn piano_roll_mouse_drag_moves_and_resizes_notes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drag-piano-roll.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let state = AppState {
        panels: opened_panels(&path),
        ..AppState::default()
    };
    let mut harness = build_app_harness(state);
    harness.run();
    harness.run_steps(2);

    let row_width = harness.state().panels.piano_roll.row_width();
    let pitch_height = harness.state().panels.piano_roll.pitch_height();
    let row0_rect = {
        let node = harness.get_by_label_contains("Piano roll note C4 at row 0000");
        node.rect()
    };
    // Drag the note body one row later and two semitones higher.
    drag_between(
        &mut harness,
        row0_rect.center(),
        pos2(
            row0_rect.center().x + row_width,
            row0_rect.center().y - 2.0 * pitch_height,
        ),
    );
    assert!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .and_then(|row| row.note.as_ref())
            .is_none()
    );
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(62) }
    );

    // Drag the right edge of the moved note one row earlier to create a Cut.
    let moved_rect = {
        let node = harness.get_by_label_contains("Piano roll note D4 at row 0001");
        node.rect()
    };
    let right_edge = pos2(moved_rect.right() - 2.0, moved_rect.center().y);
    drag_between(
        &mut harness,
        right_edge,
        pos2(right_edge.x - row_width, right_edge.y),
    );
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 3)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );

    // Drag the right edge back to the next retrigger to clear the Cut.
    let resized_rect = {
        let node = harness.get_by_label_contains("Piano roll note D4 at row 0001");
        node.rect()
    };
    let resized_right_edge = pos2(resized_rect.right() - 2.0, resized_rect.center().y);
    drag_between(
        &mut harness,
        resized_right_edge,
        pos2(resized_right_edge.x + row_width, resized_right_edge.y),
    );
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 3).is_none());
}

#[test]
fn piano_roll_ui_inserts_selects_moves_resizes_deletes_and_switches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ui-piano-roll.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let state = AppState {
        panels: opened_panels(&path),
        ..AppState::default()
    };
    let mut harness = build_app_harness(state);
    harness.run();
    harness.run_steps(2);

    // Fixture notes render in the piano roll and keyboard/timeline are visible.
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note E4 at row 0004")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note G4 at row 0008")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll timeline")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano key C4")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Active pattern: #10 Pulse 1 A")
            .next()
            .is_some()
    );

    // Select the first fixture note with the mouse and edit through controls.
    let first_note_center = {
        let node = harness.get_by_label_contains("Piano roll note C4 at row 0000");
        node.rect().center()
    };
    click_at(&mut harness, first_note_center);
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, Some(0));

    harness
        .get_by_role_and_label(Role::Button, "Move note up")
        .click();
    harness.run();
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(61) }
    );

    harness
        .get_by_role_and_label(Role::Button, "Move note down")
        .click();
    harness.run();
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );

    harness
        .get_by_role_and_label(Role::Button, "Shorten note")
        .click();
    harness.run();
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 3)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );

    harness
        .get_by_role_and_label(Role::Button, "Lengthen note")
        .click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 3).is_none());

    // Delete the selected note, then restore it with the existing Undo control.
    harness
        .get_by_role_and_label(Role::Button, "Delete note")
        .click();
    harness.run();
    assert!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .and_then(|row| row.note.as_ref())
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    harness.run_steps(1);
    assert!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .and_then(|row| row.note.as_ref())
            .is_some()
    );

    // Click an empty grid cell to insert a note through the mouse interaction.
    let block_rect = {
        let node = harness.get_by_label_contains("Piano roll note C4 at row 0000");
        node.rect()
    };
    let row_width = harness.state().panels.piano_roll.row_width();
    let insertion_pos = pos2(block_rect.min.x + 6.5 * row_width, block_rect.center().y);
    click_at(&mut harness, insertion_pos);
    let inserted = pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6)
        .expect("mouse click inserted note at row 6");
    assert_eq!(
        inserted.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert_eq!(harness.state().panels.piano_roll.selected_note_row, Some(6));

    // Move the inserted note horizontally and vertically through domain commands.
    harness
        .get_by_role_and_label(Role::Button, "Move note right")
        .click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6).is_none());
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 7).is_some());

    harness
        .get_by_role_and_label(Role::Button, "Move note left")
        .click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6).is_some());

    harness
        .get_by_role_and_label(Role::Button, "Move note up")
        .click();
    harness.run();
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(61) }
    );

    harness
        .get_by_role_and_label(Role::Button, "Delete note")
        .click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6).is_none());
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6).is_some());
    harness.get_by_role_and_label(Role::Button, "Redo").click();
    harness.run();
    assert!(pattern_row(harness.state().panels.editor.project().unwrap(), 10, 6).is_none());

    // Zoom controls update the grid scale.
    harness
        .get_by_role_and_label(Role::Button, "Zoom in")
        .click();
    harness.run();
    assert!(harness.state().panels.piano_roll.zoom > 1.0);
    harness
        .get_by_role_and_label(Role::Button, "Zoom out")
        .click();
    harness.run();
    assert!((harness.state().panels.piano_roll.zoom - 1.0).abs() < f32::EPSILON);

    // Switch channels and confirm the displayed pattern/notes change correctly.
    harness.get_by_label("TRI Triangle").click();
    harness.run();
    harness.run_steps(2);
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        Channel::Triangle
    );
    assert!(
        harness
            .query_all_by_label_contains("Active pattern: #12 Triangle A")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C3 at row 0000")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_none()
    );

    harness.get_by_label("NOI Noise").click();
    harness.run();
    harness.run_steps(2);
    assert!(
        harness
            .query_all_by_label_contains("Active pattern: #13 Noise A")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note P05 at row 0000")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Noise period P05")
            .next()
            .is_some()
    );

    harness.get_by_label("P1 Pulse 1").click();
    harness.run();
    harness.run_steps(2);
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_some()
    );

    // Create an empty Pulse 1 pattern and assign it via the piano-roll selector.
    harness
        .state_mut()
        .panels
        .editor
        .apply(DomainCommand::CreatePattern {
            name: "Empty".to_owned(),
            channel: Channel::Pulse1,
            rows: 16,
        })
        .unwrap();
    harness.run();
    harness.get_by_label("Assign pattern #100 Empty").click();
    harness.run();
    harness.run_steps(2);
    assert_eq!(
        harness.state().panels.editor.project().unwrap().songs[0].sections[0].orders[0].cells[0],
        Some(PatternId(100))
    );
    assert!(
        harness
            .query_all_by_label_contains("Active pattern: #100 Empty")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_none()
    );

    harness.get_by_label("Assign pattern #10 Pulse 1 A").click();
    harness.run();
    harness.run_steps(2);
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_some()
    );
}
