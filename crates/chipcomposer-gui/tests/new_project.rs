mod common;

use chipcomposer_gui::EditorState;
use chipcomposer_gui::PianoRollState;
use chipcomposer_gui::TrackerState;
use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::new_project::NEW_PROJECT_ROW_COUNT;
use common::fixture::{FixtureAssetSet, fixture_project};
use common::{pattern_row, read_entries, write_package};
use eframe::egui::{self, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, DutyIndex, InstrumentId, InstrumentParameters,
    InstrumentSequences, LengthPolicy, MidiNote, NoiseInstrument, NoiseMode, NoiseVolumeMode,
    NoteEvent, NoteValue, PatternId, PatternRow, PulseInstrument, PulseVolumeMode, RowIndex,
    SectionId, SongId, TriangleInstrument, TriangleRetriggerPolicy, validate_integrity,
};
use nes_hardware::Channel;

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
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

#[test]
fn new_project_creates_valid_empty_project_with_all_channel_patterns() {
    let mut editor = EditorState::new();
    assert!(editor.project().is_none());

    let outcome = editor.new_project().unwrap();
    assert_eq!(outcome.revision, 0);
    assert_eq!(outcome.warning_count, 0);
    assert!(outcome.migration.is_none());

    let project = editor.project().unwrap();
    let report = validate_integrity(project);
    assert!(report.is_valid(), "{report:?}");
    assert!(report.diagnostics.is_empty(), "{report:?}");

    assert_eq!(project.metadata.title, "Untitled");
    assert_eq!(project.metadata.revision, 0);
    assert_eq!(project.songs.len(), 1);
    assert_eq!(project.patterns.len(), Channel::COUNT);
    assert_eq!(project.instruments.len(), 4);
    assert!(project.samples.is_empty());
    assert!(project.extensions.is_empty());
    assert_eq!(project.next_id, 13);

    let instrument_names: Vec<_> = project
        .instruments
        .iter()
        .map(|instrument| (instrument.id, instrument.name.as_str()))
        .collect();
    assert_eq!(
        instrument_names,
        vec![
            (InstrumentId(9), "Pulse 1 Starter"),
            (InstrumentId(10), "Pulse 2 Starter"),
            (InstrumentId(11), "Triangle Starter"),
            (InstrumentId(12), "Noise Starter"),
        ]
    );
    for instrument in &project.instruments {
        assert!(instrument.tags.is_empty());
        assert!(instrument.preset_metadata.is_none());
        assert!(instrument.extensions.is_empty());
        assert_eq!(
            instrument.sequences,
            InstrumentSequences {
                volume: None,
                duty: None,
                arpeggio: None,
                pitch: None,
            }
        );
    }

    let expected_pulse = InstrumentParameters::Pulse {
        instrument: PulseInstrument {
            duty: DutyIndex(2),
            volume_mode: PulseVolumeMode::Constant { volume: 12 },
            sweep: None,
            length: LengthPolicy {
                halt: true,
                index: None,
            },
        },
    };
    assert_eq!(project.instruments[0].parameters, expected_pulse);
    assert_eq!(project.instruments[1].parameters, expected_pulse);
    assert_eq!(
        project.instruments[2].parameters,
        InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
                retrigger: TriangleRetriggerPolicy::RestartLinearCounter,
            },
        }
    );
    assert_eq!(
        project.instruments[3].parameters,
        InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Normal,
                volume_mode: NoiseVolumeMode::Constant { volume: 12 },
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
            },
        }
    );

    let song = &project.songs[0];
    assert_eq!(song.name, "Song 1");
    assert_eq!(song.sections.len(), 1);
    let section = &song.sections[0];
    assert_eq!(section.name, "Main");
    assert_eq!(section.orders.len(), 1);
    let order = &section.orders[0];
    assert_eq!(order.row_count, NEW_PROJECT_ROW_COUNT);

    for channel in Channel::ALL {
        let pattern_id = order.cells[channel.index()].expect("channel pattern assigned");
        let pattern = project
            .patterns
            .iter()
            .find(|pattern| pattern.id == pattern_id)
            .expect("order cell references a project pattern");
        assert_eq!(pattern.channel, channel);
        assert_eq!(pattern.row_count, NEW_PROJECT_ROW_COUNT);
        let expected_starter = match channel {
            Channel::Pulse1 => Some(InstrumentId(9)),
            Channel::Pulse2 => Some(InstrumentId(10)),
            Channel::Triangle => Some(InstrumentId(11)),
            Channel::Noise => Some(InstrumentId(12)),
            Channel::Dmc => None,
        };
        match expected_starter {
            Some(instrument) => assert_eq!(
                pattern.rows,
                vec![PatternRow {
                    row: RowIndex(0),
                    note: None,
                    instrument: Some(instrument),
                    volume: None,
                    effects: Vec::new(),
                }]
            ),
            None => assert!(pattern.rows.is_empty()),
        }
    }

    assert_eq!(editor.revision(), Some(0));
    assert_eq!(editor.saved_revision(), Some(0));
    assert!(!editor.is_dirty());
    assert!(!editor.can_undo());
    assert!(!editor.can_redo());
    assert!(editor.source_path().is_none());
    assert!(editor.diagnostics().is_empty());
}

#[test]
fn new_project_opens_in_piano_roll_and_first_note_can_be_inserted_and_edited() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert_eq!(tracker.selection.song, Some(SongId(2)));
    assert_eq!(tracker.selection.section, Some(SectionId(3)));
    assert_eq!(tracker.selection.order, Some(0));
    assert_eq!(tracker.selection.channel, Channel::Pulse1);
    assert_eq!(
        tracker
            .selected_channel_pattern(editor.project().unwrap())
            .unwrap()
            .id,
        PatternId(4)
    );

    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    assert_eq!(editor.revision(), Some(1));
    assert!(editor.is_dirty());
    assert_eq!(piano_roll.selected_note_row, Some(0));
    let first_note = pattern_row(editor.project().unwrap(), 4, 0)
        .expect("first note row")
        .note
        .as_ref()
        .unwrap();
    assert_eq!(
        first_note.value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );

    // Edit pitch and then move horizontally; both are domain command edits.
    assert!(piano_roll.move_selected_note(&mut editor, &mut tracker, 0, 2));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 4, 0)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(62) }
    );
    assert!(piano_roll.move_selected_note(&mut editor, &mut tracker, 1, 0));
    let row_zero = pattern_row(editor.project().unwrap(), 4, 0)
        .expect("row-0 instrument assignment remains after moving the note");
    assert!(row_zero.note.is_none());
    assert_eq!(row_zero.instrument, Some(InstrumentId(9)));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 4, 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(62) }
    );
    assert_eq!(piano_roll.selected_note_row, Some(1));

    // Resize inserts the explicit stop event required by the canonical model.
    assert!(piano_roll.resize_selected_note(&mut editor, &mut tracker, -1));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 4, NEW_PROJECT_ROW_COUNT - 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Cut
    );
}

#[test]
fn undo_and_redo_immediately_after_creating_new_project() {
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();
    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 60, 0));
    let inserted_row = pattern_row(editor.project().unwrap(), 4, 0).expect("inserted note row");
    assert_eq!(
        inserted_row
            .note
            .as_ref()
            .expect("inserted note remains on row 0")
            .value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert_eq!(inserted_row.instrument, Some(InstrumentId(9)));
    assert!(editor.can_undo());
    assert!(!editor.can_redo());

    editor.undo().unwrap();
    let undone_row = pattern_row(editor.project().unwrap(), 4, 0)
        .expect("row-0 instrument assignment survives undo");
    assert!(undone_row.note.is_none());
    assert_eq!(undone_row.instrument, Some(InstrumentId(9)));
    assert!(editor.can_redo());
    tracker.sync_to_project(editor.project().unwrap());
    piano_roll.sync_to_project(&tracker, editor.project().unwrap());
    assert_eq!(piano_roll.selected_note_row, None);

    editor.redo().unwrap();
    let restored = pattern_row(editor.project().unwrap(), 4, 0)
        .expect("redo restores the first note")
        .note
        .as_ref()
        .unwrap();
    assert_eq!(restored.value, NoteValue::Chromatic { midi: MidiNote(60) });
    assert!(editor.can_undo());
    assert!(!editor.can_redo());
}

#[test]
fn new_project_saves_as_native_package_and_reopens_with_note_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new-project.chipcomposer");
    let (mut editor, mut tracker, mut piano_roll) = new_project_session();

    assert!(piano_roll.insert_note(&mut editor, &mut tracker, 64, 3));
    assert!(editor.is_dirty());
    let expected = editor.project().unwrap().clone();

    let saved = editor.save_path(&path).unwrap();
    assert_eq!(saved.path, path);
    assert!(path.is_file());
    assert!(!editor.is_dirty());
    assert_eq!(editor.source_path(), Some(path.as_path()));

    let entries = read_entries(&std::fs::read(&path).unwrap());
    let manifest: serde_json::Value =
        serde_json::from_slice(entries.get("manifest.json").unwrap()).unwrap();
    assert_eq!(manifest["format_version"], 2);
    let document: serde_json::Value =
        serde_json::from_slice(entries.get("project.json").unwrap()).unwrap();
    assert_eq!(document["metadata"]["title"], "Untitled");
    assert_eq!(
        document["songs"][0]["sections"][0]["orders"][0]["row_count"],
        NEW_PROJECT_ROW_COUNT
    );

    let mut reopened = EditorState::new();
    let outcome = reopened.open_path(&path).unwrap();
    assert!(outcome.migration.is_none());
    assert_eq!(outcome.revision, expected.metadata.revision);
    assert_eq!(reopened.project().unwrap(), &expected);
    assert!(!reopened.is_dirty());
    let note = pattern_row(reopened.project().unwrap(), 4, 3)
        .expect("saved note row")
        .note
        .as_ref()
        .unwrap();
    assert_eq!(note.value, NoteValue::Chromatic { midi: MidiNote(64) });
}

#[test]
fn dirty_project_requires_confirmation_before_new_project_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dirty.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );

    let mut state = AppState::new();
    state.panels.editor.open_path(&path).unwrap();
    state
        .panels
        .editor
        .apply(DomainCommand::SetNote {
            pattern: PatternId(10),
            row: RowIndex(1),
            note: Some(NoteEvent {
                value: NoteValue::Chromatic { midi: MidiNote(62) },
                articulation: Articulation::Normal,
            }),
        })
        .unwrap();
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    assert!(state.panels.editor.is_dirty());
    let before = state.panels.editor.project().unwrap().clone();
    let before_revision = state.panels.editor.revision();

    let mut harness = build_app_harness(state);
    harness.run();

    // First request opens confirmation and leaves the dirty project intact.
    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .controls
            .pending_new_project_confirmation
    );
    assert_eq!(harness.state().panels.editor.project(), Some(&before));
    assert_eq!(harness.state().panels.editor.revision(), before_revision);
    assert!(
        harness
            .query_all_by_label_contains("Unsaved changes")
            .next()
            .is_some()
    );

    // Cancel keeps the existing project and clears the pending confirmation.
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert!(
        !harness
            .state()
            .panels
            .controls
            .pending_new_project_confirmation
    );
    assert_eq!(harness.state().panels.editor.project(), Some(&before));
    assert_eq!(harness.state().panels.editor.revision(), before_revision);
    assert!(
        harness
            .query_all_by_label_contains("Unsaved changes")
            .next()
            .is_none()
    );

    // Explicit discard replaces it with a fresh project.
    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Discard and create new project")
        .click();
    harness.run();
    let replacement = harness.state().panels.editor.project().unwrap();
    assert_ne!(replacement, &before);
    assert_eq!(replacement.patterns.len(), Channel::COUNT);
    assert_eq!(harness.state().panels.editor.revision(), Some(0));
    assert!(!harness.state().panels.editor.is_dirty());
    assert!(
        !harness
            .state()
            .panels
            .controls
            .pending_new_project_confirmation
    );
}

#[test]
fn new_project_button_shows_project_in_piano_roll_and_supports_undo_redo() {
    let mut harness = build_app_harness(AppState::new());
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("No project open")
            .next()
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    harness.run_steps(2);

    assert!(harness.state().panels.editor.project().is_some());
    assert!(
        harness
            .query_all_by_label_contains("No project open")
            .next()
            .is_none()
    );
    assert!(
        harness
            .query_all_by_label_contains("Active pattern: #4 Pulse 1")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("Song: Song 1")
            .next()
            .is_some()
    );

    let inserted = {
        let chipcomposer_gui::PanelsState {
            editor,
            tracker,
            piano_roll,
            ..
        } = &mut harness.state_mut().panels;
        piano_roll.insert_note(editor, tracker, 60, 0)
    };
    assert!(inserted);
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("Piano roll note C4 at row 0000")
            .next()
            .is_some()
    );

    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    let undone_row = pattern_row(harness.state().panels.editor.project().unwrap(), 4, 0)
        .expect("row-0 instrument assignment survives undo");
    assert!(undone_row.note.is_none());
    assert_eq!(undone_row.instrument, Some(InstrumentId(9)));

    harness.get_by_role_and_label(Role::Button, "Redo").click();
    harness.run();
    assert_eq!(
        pattern_row(harness.state().panels.editor.project().unwrap(), 4, 0)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
}
