mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chipcomposer_gui::StatusKind;
use chipcomposer_gui::app::{AppState, PanelsState, render_app};
use chipcomposer_gui::arrangement::{
    ArrangementState, order_timeline, pattern_nonempty_rows, pattern_note_count,
    pattern_occurrences, section_total_measures, section_total_rows,
};
use chipcomposer_gui::autosave::{AutosaveManager, AutosaveStatus, RecoveryState};
use chipcomposer_gui::clipboard::{
    ClipboardRow, PatternClipboard, copy_note_block, copy_range, plan_paste,
};
use chipcomposer_gui::piano_roll::{PianoRollState, derive_note_blocks, show_piano_roll};
use chipcomposer_gui::playback::PlaybackManager;
use chipcomposer_gui::tracker::{CellField, TrackerSelection, TrackerState, show_tracker};
use chipcomposer_gui::{DEFAULT_MOCK_SAMPLE_RATE, EditorState};
use common::key_event;
use eframe::egui::{self, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, EffectEvent, EffectId, EffectOperand, InstrumentId, MidiNote,
    NoteEvent, NoteValue, PatternId, RowIndex, SectionId, SongId, VolumeOperation,
};
use nes_engine::{MockPlaybackController, PlaybackCommand, PlaybackController, TransportState};
use nes_hardware::Channel;

const PULSE1_PATTERN: PatternId = PatternId(4);
const PULSE2_PATTERN: PatternId = PatternId(5);
const NOISE_PATTERN: PatternId = PatternId(7);
const SONG: SongId = SongId(2);
const SECTION: SectionId = SectionId(3);

fn new_project_editor() -> EditorState {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    editor
}

fn chromatic(midi: u8) -> NoteEvent {
    NoteEvent {
        value: NoteValue::Chromatic {
            midi: MidiNote(midi),
        },
        articulation: Articulation::Normal,
    }
}

fn apply(editor: &mut EditorState, command: DomainCommand) {
    editor.apply(command).unwrap();
}

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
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
    state
}

#[test]
fn arrangement_timeline_pattern_reuse_empty_and_persistence() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            note: Some(chromatic(60)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: SECTION,
            row_count: 32,
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetOrderPattern {
            song: SONG,
            section: SECTION,
            order: 1,
            channel: Channel::Pulse1,
            pattern: Some(PULSE1_PATTERN),
        },
    );
    let pattern_count_before = editor.project().unwrap().patterns.len();
    let project = editor.project().unwrap();
    let song = project.songs.iter().find(|song| song.id == SONG).unwrap();
    let section = song
        .sections
        .iter()
        .find(|section| section.id == SECTION)
        .unwrap();
    let timeline = order_timeline(song, section);
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline[0].start_row, 0);
    assert_eq!(timeline[0].end_row, 64);
    assert_eq!(timeline[0].measure_start, 1);
    assert_eq!(timeline[0].measure_end, 4);
    assert_eq!(timeline[1].start_row, 64);
    assert_eq!(timeline[1].end_row, 96);
    assert_eq!(timeline[1].measure_start, 5);
    assert_eq!(timeline[1].measure_end, 6);
    assert_eq!(section_total_rows(section), 96);
    assert_eq!(section_total_measures(song, section), 6);

    let occurrences = pattern_occurrences(project, PULSE1_PATTERN);
    assert_eq!(occurrences.len(), 2);
    assert_eq!(occurrences[0].order_index, 0);
    assert_eq!(occurrences[0].channel, Channel::Pulse1);
    assert_eq!(occurrences[1].order_index, 1);
    assert_eq!(occurrences[1].channel, Channel::Pulse1);
    assert_eq!(
        editor.project().unwrap().patterns.len(),
        pattern_count_before,
        "reusing a pattern must not duplicate its musical content"
    );

    apply(
        &mut editor,
        DomainCommand::CreatePattern {
            name: "Unused".to_owned(),
            channel: Channel::Pulse2,
            rows: 16,
        },
    );
    let unused = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.name == "Unused")
        .unwrap()
        .clone();
    assert_eq!(unused.row_count, 16);
    assert_eq!(pattern_note_count(&unused), 0);
    assert_eq!(pattern_nonempty_rows(&unused), 0);
    assert!(pattern_occurrences(editor.project().unwrap(), unused.id).is_empty());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("arrangement.chipcomposer");
    editor.save_path(&path).unwrap();
    let mut reopened = EditorState::new();
    reopened.open_path(&path).unwrap();
    let reopened_patterns = reopened
        .project()
        .unwrap()
        .patterns
        .iter()
        .map(|pattern| (pattern.id, pattern.name.clone(), pattern.rows.clone()))
        .collect::<Vec<_>>();
    let original_patterns = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .map(|pattern| (pattern.id, pattern.name.clone(), pattern.rows.clone()))
        .collect::<Vec<_>>();
    assert_eq!(reopened_patterns, original_patterns);
    assert_eq!(
        reopened.project().unwrap().songs,
        editor.project().unwrap().songs
    );
    let reopened_song = reopened
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.id == SONG)
        .unwrap();
    let reopened_section = reopened_song
        .sections
        .iter()
        .find(|section| section.id == SECTION)
        .unwrap();
    assert_eq!(order_timeline(reopened_song, reopened_section).len(), 2);
}

#[test]
fn pattern_management_reuse_delete_rules_undo_redo_and_stable_ids() {
    let mut editor = new_project_editor();
    let snapshot = editor.project().unwrap().clone();

    // Referenced pattern cannot be deleted and failure preserves state.
    let revision = editor.revision();
    assert!(
        editor
            .apply(DomainCommand::DeletePattern {
                pattern: PULSE1_PATTERN
            })
            .is_err()
    );
    assert_eq!(editor.project().unwrap(), &snapshot);
    assert_eq!(editor.revision(), revision);

    apply(
        &mut editor,
        DomainCommand::CreatePattern {
            name: "Temp".to_owned(),
            channel: Channel::Noise,
            rows: 16,
        },
    );
    let temp_id = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.name == "Temp")
        .unwrap()
        .id;
    apply(
        &mut editor,
        DomainCommand::SetPatternName {
            pattern: temp_id,
            name: "Renamed".to_owned(),
        },
    );
    assert_eq!(
        editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .find(|pattern| pattern.id == temp_id)
            .unwrap()
            .name,
        "Renamed"
    );

    let mut arrangement = ArrangementState::new();
    arrangement.selected_pattern = Some(temp_id);
    apply(
        &mut editor,
        DomainCommand::DeletePattern { pattern: temp_id },
    );
    assert!(
        editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .all(|pattern| pattern.id != temp_id)
    );
    arrangement.sync_to_project(editor.project().unwrap());
    assert_eq!(arrangement.selected_pattern, None);

    editor.undo().unwrap();
    assert!(
        editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| pattern.id == temp_id)
    );
    editor.redo().unwrap();
    assert!(
        editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .all(|pattern| pattern.id != temp_id)
    );

    // Reuse one pattern at multiple arrangement positions and verify stable id
    // survives save/reopen and undo/redo of another edit.
    apply(
        &mut editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: SECTION,
            row_count: 32,
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetOrderPattern {
            song: SONG,
            section: SECTION,
            order: 1,
            channel: Channel::Pulse2,
            pattern: Some(PULSE2_PATTERN),
        },
    );
    let uses = pattern_occurrences(editor.project().unwrap(), PULSE2_PATTERN).len();
    assert_eq!(uses, 2);
    let duplicate_source = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE2_PATTERN)
        .unwrap()
        .clone();
    let pattern_count = editor.project().unwrap().patterns.len();
    apply(
        &mut editor,
        DomainCommand::DuplicatePattern {
            source: PULSE2_PATTERN,
        },
    );
    assert_eq!(editor.project().unwrap().patterns.len(), pattern_count + 1);
    let duplicate = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id != duplicate_source.id && pattern.name == "Pulse 2 copy")
        .unwrap();
    assert_eq!(duplicate.channel, duplicate_source.channel);
    assert_eq!(duplicate.row_count, duplicate_source.row_count);
    assert_eq!(duplicate.rows, duplicate_source.rows);
    assert!(
        pattern_occurrences(editor.project().unwrap(), duplicate.id).is_empty(),
        "duplicated content receives a new unused pattern identity"
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("patterns.chipcomposer");
    editor.save_path(&path).unwrap();
    let mut reopened = EditorState::new();
    reopened.open_path(&path).unwrap();
    assert_eq!(
        pattern_occurrences(reopened.project().unwrap(), PULSE2_PATTERN).len(),
        2
    );
    assert_eq!(
        reopened.project().unwrap().songs,
        editor.project().unwrap().songs
    );
    assert_eq!(
        reopened.project().unwrap().patterns,
        editor.project().unwrap().patterns
    );
}

#[test]
fn arrangement_ui_displays_timeline_channels_and_navigates_to_piano_roll() {
    let mut state = open_app_state();
    {
        let editor = &mut state.panels.editor;
        apply(
            editor,
            DomainCommand::SetNote {
                pattern: PULSE1_PATTERN,
                row: RowIndex(0),
                note: Some(chromatic(60)),
            },
        );
        apply(
            editor,
            DomainCommand::CreateOrderRow {
                song: SONG,
                section: SECTION,
                row_count: 32,
            },
        );
        apply(
            editor,
            DomainCommand::SetOrderPattern {
                song: SONG,
                section: SECTION,
                order: 1,
                channel: Channel::Pulse1,
                pattern: Some(PULSE1_PATTERN),
            },
        );
        if let Some(project) = editor.project() {
            state.panels.tracker.sync_to_project(project);
            state
                .panels
                .piano_roll
                .sync_to_project(&state.panels.tracker, project);
        }
    }
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);

    assert!(
        harness
            .query_all_by_label_contains("Timeline: 96 rows | 6 measures")
            .next()
            .is_some()
    );
    for channel_text in [
        "P1: #4 Pulse 1",
        "P2: #5 Pulse 2",
        "TRI: #6 Triangle",
        "NOI: #7 Noise",
        "DMC: #8 DMC",
    ] {
        assert!(
            harness
                .query_all_by_label_contains(channel_text)
                .next()
                .is_some(),
            "missing arrangement channel label {channel_text}"
        );
    }

    // Selecting an arrangement cell updates tracker/Piano Roll context and
    // selected pattern, and clears any prior range anchor.
    harness.state_mut().panels.tracker.selection_anchor_row = Some(5);
    harness.get_by_label("P2: #5 Pulse 2").click();
    harness.run();
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        Channel::Pulse2
    );
    assert_eq!(harness.state().panels.tracker.selection.order, Some(0));
    assert_eq!(
        harness.state().panels.arrangement.selected_pattern,
        Some(PULSE2_PATTERN)
    );
    assert_eq!(
        harness
            .state()
            .panels
            .tracker
            .selected_channel_pattern(harness.state().panels.editor.project().unwrap())
            .unwrap()
            .id,
        PULSE2_PATTERN
    );

    // Navigate from pattern occurrence back to its order row and channel.
    harness.state_mut().panels.arrangement.selected_pattern = Some(PULSE1_PATTERN);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Occurrence: Song 1 / Main / Order 01 / P1")
        .click();
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.order, Some(1));
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        Channel::Pulse1
    );
    assert_eq!(
        harness.state().panels.arrangement.selected_pattern,
        Some(PULSE1_PATTERN)
    );
    assert_eq!(
        harness
            .state()
            .panels
            .tracker
            .selected_channel_pattern(harness.state().panels.editor.project().unwrap())
            .unwrap()
            .id,
        PULSE1_PATTERN
    );

    // Pattern browser lists unused patterns safely and filters by channel.
    {
        let panels = &mut harness.state_mut().panels;
        apply(
            &mut panels.editor,
            DomainCommand::CreatePattern {
                name: "Unused".to_owned(),
                channel: Channel::Noise,
                rows: 16,
            },
        );
        panels.arrangement.pattern_filter = Some(Channel::Noise);
    }
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("Unused [NOI] 16 rows, 0 notes, 0 nonempty rows, 0 uses")
            .next()
            .is_some()
    );
}

#[test]
fn tracker_clipboard_preserves_events_boundaries_and_is_atomic() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            note: Some(chromatic(60)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetInstrument {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            instrument: Some(InstrumentId(9)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetVolume {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            volume: Some(VolumeOperation::Set { value: 7 }),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            column: 0,
            effect: Some(EffectEvent {
                column: 0,
                effect: EffectId("pitch.slide_up".to_owned()),
                operand: EffectOperand::Byte(2),
            }),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            column: 2,
            effect: Some(EffectEvent {
                column: 2,
                effect: EffectId("volume.set".to_owned()),
                operand: EffectOperand::Byte(4),
            }),
        },
    );
    // Destination row content that must be overwritten by paste.
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(8),
            note: Some(chromatic(72)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(8),
            column: 3,
            effect: Some(EffectEvent {
                column: 3,
                effect: EffectId("pitch.bend".to_owned()),
                operand: EffectOperand::Signed(-1),
            }),
        },
    );

    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    tracker.selection = TrackerSelection {
        song: Some(SONG),
        section: Some(SECTION),
        order: Some(0),
        row: 0,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    assert!(tracker.copy_selected_rows(&mut editor));
    let clipboard = tracker.clipboard.clone().unwrap();
    assert_eq!(clipboard.span_rows, 1);
    assert_eq!(clipboard.channel, Channel::Pulse1);
    let copied = &clipboard.rows[0];
    assert_eq!(copied.note, Some(chromatic(60)));
    assert_eq!(copied.instrument, Some(InstrumentId(9)));
    assert_eq!(copied.volume, Some(VolumeOperation::Set { value: 7 }));
    assert_eq!(copied.effects.len(), 2);
    assert_eq!(copied.effects[0].column, 0);
    assert_eq!(copied.effects[1].column, 2);

    // Paste at an offset row overwrites destination content in one transaction.
    tracker.selection.row = 8;
    let revision_before_paste = editor.revision();
    assert!(tracker.paste_selected_rows(&mut editor));
    assert_ne!(editor.revision(), revision_before_paste);
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row8 = pattern.rows.iter().find(|row| row.row.0 == 8).unwrap();
    assert_eq!(row8.note, Some(chromatic(60)));
    assert_eq!(row8.instrument, Some(InstrumentId(9)));
    assert_eq!(row8.volume, Some(VolumeOperation::Set { value: 7 }));
    assert_eq!(
        row8.effects
            .iter()
            .map(|effect| effect.column)
            .collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert_eq!(
        row8.effects
            .iter()
            .map(|effect| effect.column)
            .collect::<Vec<_>>(),
        vec![0, 2],
        "paste must clear destination effects absent from the clipboard"
    );

    editor.undo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let restored = pattern.rows.iter().find(|row| row.row.0 == 8).unwrap();
    assert_eq!(restored.note, Some(chromatic(72)));
    assert_eq!(
        restored
            .effects
            .iter()
            .map(|effect| effect.column)
            .collect::<Vec<_>>(),
        vec![3]
    );
    editor.redo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert_eq!(
        pattern.rows.iter().find(|row| row.row.0 == 8).unwrap().note,
        Some(chromatic(60))
    );

    // Multi-row copy/cut with range selection and keyboard shortcuts.
    tracker.selection.row = 0;
    tracker.selection_anchor_row = Some(0);
    tracker.selection.row = 2;
    assert!(tracker.copy_selected_rows(&mut editor));
    assert_eq!(tracker.clipboard.as_ref().unwrap().span_rows, 3);

    let revision_before_cut = editor.revision();
    assert!(tracker.handle_events(
        &[key_event(
            Key::X,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            },
            Some(Key::X)
        ),],
        &mut editor,
    ));
    assert_ne!(editor.revision(), revision_before_cut);
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert!(pattern.rows.iter().all(|row| row.row.0 > 2));
    editor.undo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert_eq!(
        pattern.rows.iter().find(|row| row.row.0 == 0).unwrap().note,
        Some(chromatic(60))
    );
    editor.redo().unwrap();

    // Keyboard Ctrl+C/Ctrl+V copy and paste at a destination offset.
    tracker.selection_anchor_row = Some(8);
    tracker.selection.row = 10;
    assert!(tracker.handle_events(
        &[key_event(
            Key::C,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            },
            Some(Key::C)
        )],
        &mut editor,
    ));
    tracker.selection_anchor_row = None;
    tracker.selection.row = 32;
    assert!(tracker.handle_events(
        &[key_event(
            Key::V,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            },
            Some(Key::V)
        )],
        &mut editor,
    ));
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert_eq!(
        pattern
            .rows
            .iter()
            .find(|row| row.row.0 == 32)
            .unwrap()
            .note,
        Some(chromatic(60))
    );

    // Cross-channel paste is rejected without mutation.
    let snapshot = editor.project().unwrap().clone();
    let revision = editor.revision();
    tracker.selection.channel = Channel::Pulse2;
    tracker.selection_anchor_row = None;
    tracker.selection.row = 0;
    assert!(!tracker.paste_selected_rows(&mut editor));
    assert_eq!(editor.project().unwrap(), &snapshot);
    assert_eq!(editor.revision(), revision);
    assert!(editor.status().text.contains("Cannot paste"));

    // Destination range overflow is atomic and rejected.
    tracker.selection.channel = Channel::Pulse1;
    tracker.selection_anchor_row = None;
    tracker.selection.row = 63;
    let snapshot = editor.project().unwrap().clone();
    let revision = editor.revision();
    assert!(!tracker.paste_selected_rows(&mut editor));
    assert_eq!(editor.project().unwrap(), &snapshot);
    assert_eq!(editor.revision(), revision);

    // Missing instrument reference is rejected before planning any commands.
    let mut bad_clipboard = PatternClipboard {
        channel: Channel::Pulse1,
        source_pattern: PULSE1_PATTERN,
        span_rows: 1,
        rows: vec![ClipboardRow {
            offset: 0,
            note: Some(chromatic(64)),
            instrument: Some(InstrumentId(999)),
            volume: None,
            effects: Vec::new(),
        }],
        end_stop: None,
    };
    assert!(
        plan_paste(
            editor.project().unwrap(),
            PULSE1_PATTERN,
            12,
            &bad_clipboard
        )
        .is_err()
    );
    bad_clipboard.rows[0].instrument = None;
    assert!(
        plan_paste(
            editor.project().unwrap(),
            PULSE1_PATTERN,
            12,
            &bad_clipboard
        )
        .is_ok()
    );

    // Domain transaction failure inside a Batch is atomic.
    let before = editor.project().unwrap().clone();
    let revision = editor.revision();
    assert!(
        editor
            .apply(DomainCommand::Batch {
                label: "Invalid atomic batch".to_owned(),
                commands: vec![
                    DomainCommand::SetNote {
                        pattern: PULSE1_PATTERN,
                        row: RowIndex(12),
                        note: Some(chromatic(64)),
                    },
                    DomainCommand::SetNote {
                        pattern: PULSE1_PATTERN,
                        row: RowIndex(9999),
                        note: Some(chromatic(64)),
                    },
                ],
            })
            .is_err()
    );
    assert_eq!(editor.project().unwrap(), &before);
    assert_eq!(editor.revision(), revision);
}

#[test]
fn piano_roll_clipboard_preserves_note_duration_and_uses_undo_redo() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            note: Some(chromatic(60)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(8),
            note: Some(chromatic(64)),
        },
    );
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    let mut piano_roll = PianoRollState::new();
    piano_roll.select_note(PULSE1_PATTERN, 0);

    let clipboard = copy_note_block(editor.project().unwrap(), PULSE1_PATTERN, 0).unwrap();
    assert_eq!(clipboard.span_rows, 8);
    assert_eq!(clipboard.end_stop, Some(NoteValue::Cut));

    assert!(piano_roll.copy_selected_note(&mut editor, &mut tracker));
    piano_roll.clear_selection();
    tracker.selection.row = 16;
    assert!(piano_roll.paste_clipboard(&mut editor, &mut tracker));
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let blocks = derive_note_blocks(pattern);
    let pasted = blocks
        .iter()
        .find(|block| block.onset_row == 16)
        .expect("pasted note block");
    assert_eq!(pasted.end_row, 24);
    assert_eq!(pasted.duration_rows(), 8);
    assert_eq!(pasted.pitch, 60);
    // Original note remains unchanged.
    assert_eq!(
        blocks
            .iter()
            .find(|block| block.onset_row == 0)
            .unwrap()
            .duration_rows(),
        8
    );

    // Cut selected pasted note removes note and captured stop atomically.
    piano_roll.select_note(PULSE1_PATTERN, 16);
    let revision = editor.revision();
    assert!(piano_roll.cut_selected_note(&mut editor, &mut tracker));
    assert_ne!(editor.revision(), revision);
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert!(
        pattern
            .rows
            .iter()
            .all(|row| row.row.0 != 16 && row.row.0 != 24)
    );
    editor.undo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert_eq!(
        pattern
            .rows
            .iter()
            .find(|row| row.row.0 == 16)
            .unwrap()
            .note,
        Some(chromatic(60))
    );
    editor.redo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert!(pattern.rows.iter().all(|row| row.row.0 != 16));
}

#[test]
fn effect_columns_ordering_validation_undo_redo_and_persistence() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(4),
            column: 2,
            effect: Some(EffectEvent {
                column: 2,
                effect: EffectId("volume.set".to_owned()),
                operand: EffectOperand::Byte(4),
            }),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(4),
            column: 0,
            effect: Some(EffectEvent {
                column: 0,
                effect: EffectId("pitch.slide_up".to_owned()),
                operand: EffectOperand::Byte(2),
            }),
        },
    );
    let pattern = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row = pattern.rows.iter().find(|row| row.row.0 == 4).unwrap();
    assert_eq!(
        row.effects
            .iter()
            .map(|effect| effect.column)
            .collect::<Vec<_>>(),
        vec![0, 2]
    );

    // Edit existing column and remove another column; ordering stays stable.
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(4),
            column: 0,
            effect: Some(EffectEvent {
                column: 0,
                effect: EffectId("pitch.slide_down".to_owned()),
                operand: EffectOperand::Byte(3),
            }),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetEffect {
            pattern: PULSE1_PATTERN,
            row: RowIndex(4),
            column: 2,
            effect: None,
        },
    );
    let pattern = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row = pattern.rows.iter().find(|row| row.row.0 == 4).unwrap();
    assert_eq!(row.effects.len(), 1);
    assert_eq!(
        row.effects[0].effect,
        EffectId("pitch.slide_down".to_owned())
    );
    assert_eq!(row.effects[0].operand, EffectOperand::Byte(3));

    editor.undo().unwrap();
    let pattern = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row = pattern.rows.iter().find(|row| row.row.0 == 4).unwrap();
    assert_eq!(row.effects.len(), 2);
    editor.redo().unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("effects.chipcomposer");
    editor.save_path(&path).unwrap();
    let mut reopened = EditorState::new();
    reopened.open_path(&path).unwrap();
    assert_eq!(
        reopened
            .project()
            .unwrap()
            .patterns
            .iter()
            .find(|pattern| pattern.id == PULSE1_PATTERN)
            .unwrap()
            .rows,
        editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .find(|pattern| pattern.id == PULSE1_PATTERN)
            .unwrap()
            .rows
    );

    // Domain validation rejects channel-incompatible effects atomically.
    let snapshot = editor.project().unwrap().clone();
    let revision = editor.revision();
    assert!(
        editor
            .apply(DomainCommand::SetEffect {
                pattern: NOISE_PATTERN,
                row: RowIndex(0),
                column: 0,
                effect: Some(EffectEvent {
                    column: 0,
                    effect: EffectId("pitch.slide_up".to_owned()),
                    operand: EffectOperand::Byte(1),
                }),
            })
            .is_err()
    );
    assert_eq!(editor.project().unwrap(), &snapshot);
    assert_eq!(editor.revision(), revision);

    // Domain validation rejects operand-shape mismatch atomically.
    let snapshot = editor.project().unwrap().clone();
    let revision = editor.revision();
    assert!(
        editor
            .apply(DomainCommand::SetEffect {
                pattern: PULSE1_PATTERN,
                row: RowIndex(4),
                column: 1,
                effect: Some(EffectEvent {
                    column: 1,
                    effect: EffectId("pitch.slide_up".to_owned()),
                    operand: EffectOperand::Word(2),
                }),
            })
            .is_err()
    );
    assert_eq!(editor.project().unwrap(), &snapshot);
    assert_eq!(editor.revision(), revision);

    // Tracker edits a selected non-zero effect column and clears only that column.
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    tracker.selection = TrackerSelection {
        song: Some(SONG),
        section: Some(SECTION),
        order: Some(0),
        row: 0,
        channel: Channel::Pulse1,
        field: CellField::Effect,
    };
    tracker.effect_column = 1;
    assert!(tracker.handle_events(
        &[
            egui::Event::Text("PSU01".to_owned()),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter)),
        ],
        &mut editor,
    ));
    let pattern = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row0 = pattern.rows.iter().find(|row| row.row.0 == 0).unwrap();
    assert_eq!(row0.effects.len(), 1);
    assert_eq!(row0.effects[0].column, 1);
    assert_eq!(
        row0.effects[0].effect,
        EffectId("pitch.slide_up".to_owned())
    );

    tracker.selection.row = 0;
    assert!(tracker.handle_events(
        &[key_event(Key::Delete, Modifiers::NONE, Some(Key::Delete))],
        &mut editor,
    ));
    let pattern = editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let row0 = pattern
        .rows
        .iter()
        .find(|row| row.row.0 == 0 && !row.effects.is_empty());
    assert!(row0.is_none());
    editor.undo().unwrap();
}

#[test]
fn ui_inspector_effect_editor_inserts_edits_removes_and_reports_errors() {
    let mut state = open_app_state();
    state.panels.tracker.selection = TrackerSelection {
        song: Some(SONG),
        section: Some(SECTION),
        order: Some(0),
        row: 0,
        channel: Channel::Pulse1,
        field: CellField::Effect,
    };
    state.panels.controls.effect_column = 0;
    state.panels.controls.effect_token = "VOL05".to_owned();
    let mut harness = build_harness(state);
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Set effect")
        .click();
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let row0 = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap()
        .rows
        .iter()
        .find(|row| row.row.0 == 0)
        .unwrap();
    assert_eq!(row0.effects.len(), 1);
    assert_eq!(row0.effects[0].column, 0);
    assert_eq!(row0.effects[0].effect, EffectId("volume.set".to_owned()));
    assert_eq!(row0.effects[0].operand, EffectOperand::Byte(5));

    // Edit the same column to another valid effect.
    harness.state_mut().panels.controls.effect_token = "PSU03".to_owned();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Set effect")
        .click();
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    let row0 = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap()
        .rows
        .iter()
        .find(|row| row.row.0 == 0)
        .unwrap();
    assert_eq!(row0.effects.len(), 1);
    assert_eq!(
        row0.effects[0].effect,
        EffectId("pitch.slide_up".to_owned())
    );

    harness
        .get_by_role_and_label(Role::Button, "Remove effect")
        .click();
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    assert!(
        project
            .patterns
            .iter()
            .find(|pattern| pattern.id == PULSE1_PATTERN)
            .unwrap()
            .rows
            .iter()
            .all(|row| row.effects.is_empty())
    );

    // Domain validation error is surfaced and leaves project unchanged.
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.selection.channel = Channel::Noise;
        panels.controls.effect_column = 0;
        panels.controls.effect_token = "PSU02".to_owned();
    }
    harness.run();
    let before = harness.state().panels.editor.project().unwrap().clone();
    let revision = harness.state().panels.editor.revision();
    harness
        .get_by_role_and_label(Role::Button, "Set effect")
        .click();
    harness.run();
    let panels = &harness.state().panels;
    assert_eq!(panels.editor.project().unwrap(), &before);
    assert_eq!(panels.editor.revision(), revision);
    assert!(panels.editor.status().kind == StatusKind::Error);
}

#[test]
fn autosave_and_recovery_preserve_arrangement_and_pattern_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetPatternName {
            pattern: PULSE1_PATTERN,
            name: "Lead".to_owned(),
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            note: Some(chromatic(60)),
        },
    );
    apply(
        &mut editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: SECTION,
            row_count: 32,
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetOrderPattern {
            song: SONG,
            section: SECTION,
            order: 1,
            channel: Channel::Pulse1,
            pattern: Some(PULSE1_PATTERN),
        },
    );
    let expected = editor.project().unwrap().clone();
    let revision = editor.revision().unwrap();

    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    let deadline = Instant::now() + Duration::from_secs(5);
    while manager.needs_repaint() {
        manager.poll(&editor);
        assert!(Instant::now() < deadline, "initial scan stalled");
        std::thread::sleep(Duration::from_millis(5));
    }
    manager.observe_editor(&editor);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(&editor);
        if matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == revision) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "autosave did not finish: {:?}",
            manager.status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    let mut restarted = EditorState::new();
    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(&restarted);
        if matches!(manager.recovery_state(), RecoveryState::Available(_)) {
            break;
        }
        assert!(Instant::now() < deadline, "recovery scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    manager.request_apply_recovery(&restarted, false).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(result) = manager.poll_with_editor(&mut restarted) {
            result.unwrap();
            break;
        }
        assert!(Instant::now() < deadline, "recovery apply did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(restarted.project().unwrap(), &expected);
    assert!(restarted.was_recovered());
    assert_eq!(
        pattern_occurrences(restarted.project().unwrap(), PULSE1_PATTERN).len(),
        2
    );
}

#[test]
fn compile_and_playback_remain_valid_after_arrangement_structure_changes() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(0),
            note: Some(chromatic(60)),
        },
    );
    let mock = Arc::new(MockPlaybackController::new(32, 64));
    let mut playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    let first = playback.compile(&editor, None).unwrap();
    assert!(first.operation_count > 0);
    playback.play(&editor, None).unwrap();
    assert_eq!(playback.transport(), TransportState::Playing);
    let _ = mock.take_commands();

    apply(
        &mut editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: SECTION,
            row_count: 64,
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetOrderPattern {
            song: SONG,
            section: SECTION,
            order: 1,
            channel: Channel::Pulse1,
            pattern: Some(PULSE1_PATTERN),
        },
    );
    playback.on_project_edited();
    let _ = mock.take_commands();
    assert!(playback.compile_summary().is_none());
    let second = playback.compile(&editor, None).unwrap();
    assert_ne!(second.identity, first.identity);
    assert!(second.duration_cycles > first.duration_cycles);
    assert!(second.operation_count > first.operation_count);
    playback.play(&editor, None).unwrap();
    assert_eq!(mock.take_commands(), vec![PlaybackCommand::Play]);
    assert_eq!(
        mock.latest_state()
            .identity
            .expect("second snapshot installed")
            .content_hash,
        second.identity.timeline_hash
    );
}

#[test]
fn new_project_replacement_clears_stale_arrangement_selection_clipboard_and_playback() {
    let mut state = open_app_state();
    {
        let editor = &mut state.panels.editor;
        apply(
            editor,
            DomainCommand::SetNote {
                pattern: PULSE1_PATTERN,
                row: RowIndex(0),
                note: Some(chromatic(60)),
            },
        );
        apply(
            editor,
            DomainCommand::CreateOrderRow {
                song: SONG,
                section: SECTION,
                row_count: 32,
            },
        );
    }
    let mock = Arc::new(MockPlaybackController::new(16, 32));
    state.panels.playback =
        PlaybackManager::with_mock_controller(mock.clone(), DEFAULT_MOCK_SAMPLE_RATE);
    state
        .panels
        .playback
        .compile(&state.panels.editor, None)
        .unwrap();
    state.panels.tracker.selection.order = Some(1);
    state.panels.tracker.selection.channel = Channel::Pulse1;
    state.panels.arrangement.selected_pattern = Some(PULSE1_PATTERN);
    let snapshot = state.panels.editor.snapshot().unwrap();
    state.panels.tracker.clipboard =
        Some(copy_range(&snapshot.project, PULSE1_PATTERN, 0, 0).unwrap());
    let mut harness = build_harness(state);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "New Project")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Discard and create new project")
        .click();
    harness.run();

    let panels: &PanelsState = &harness.state().panels;
    assert!(panels.playback.compile_summary().is_none());
    assert_eq!(panels.playback.transport(), TransportState::Stopped);
    assert!(
        panels.arrangement.selected_pattern.is_none()
            || panels
                .editor
                .project()
                .unwrap()
                .patterns
                .iter()
                .any(|pattern| Some(pattern.id) == panels.arrangement.selected_pattern),
        "replacement selection must resolve in the new project, never a stale pattern"
    );
    assert!(panels.tracker.clipboard.is_none());
    assert_eq!(panels.tracker.selection.order, Some(0));
    assert_eq!(
        panels
            .editor
            .project()
            .unwrap()
            .songs
            .iter()
            .find(|song| song.id == SONG)
            .unwrap()
            .sections
            .iter()
            .find(|section| section.id == SECTION)
            .unwrap()
            .orders
            .len(),
        1
    );
}

// Keep panel-level imports used for future compile checks without dead-code warnings.
#[allow(dead_code)]
fn _panel_render_smoke(
    ui: &mut egui::Ui,
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
) {
    show_tracker(ui, editor, tracker, false);
    show_piano_roll(ui, editor, tracker, piano_roll, false);
}

#[test]
fn section_and_order_structure_edits_are_domain_transactions_and_persist() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::CreateSection {
            song: SONG,
            name: "Bridge".to_owned(),
        },
    );
    let bridge_id = editor
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.id == SONG)
        .unwrap()
        .sections
        .iter()
        .find(|section| section.name == "Bridge")
        .unwrap()
        .id;
    apply(
        &mut editor,
        DomainCommand::SetSectionName {
            song: SONG,
            section: bridge_id,
            name: "Chorus".to_owned(),
        },
    );
    apply(
        &mut editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: bridge_id,
            row_count: 32,
        },
    );
    apply(
        &mut editor,
        DomainCommand::SetOrderRowCount {
            song: SONG,
            section: bridge_id,
            order: 1,
            row_count: 48,
        },
    );
    let song = editor
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.id == SONG)
        .unwrap()
        .clone();
    let section = song
        .sections
        .iter()
        .find(|section| section.id == bridge_id)
        .unwrap();
    assert_eq!(section.name, "Chorus");
    assert_eq!(section.orders.len(), 2);
    assert_eq!(section.orders[0].row_count, 64);
    assert_eq!(section.orders[1].row_count, 48);
    let timeline = order_timeline(&song, section);
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline[1].start_row, 64);
    assert_eq!(timeline[1].end_row, 112);

    apply(
        &mut editor,
        DomainCommand::DeleteOrderRow {
            song: SONG,
            section: bridge_id,
            order: 1,
        },
    );
    assert_eq!(
        editor
            .project()
            .unwrap()
            .songs
            .iter()
            .find(|song| song.id == SONG)
            .unwrap()
            .sections
            .iter()
            .find(|section| section.id == bridge_id)
            .unwrap()
            .orders
            .len(),
        1
    );
    editor.undo().unwrap();
    assert_eq!(
        editor
            .project()
            .unwrap()
            .songs
            .iter()
            .find(|song| song.id == SONG)
            .unwrap()
            .sections
            .iter()
            .find(|section| section.id == bridge_id)
            .unwrap()
            .orders
            .len(),
        2
    );
    editor.redo().unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("structure.chipcomposer");
    editor.save_path(&path).unwrap();
    let mut reopened = EditorState::new();
    reopened.open_path(&path).unwrap();
    let reopened_section = reopened
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.id == SONG)
        .unwrap()
        .sections
        .iter()
        .find(|section| section.id == bridge_id)
        .unwrap();
    assert_eq!(reopened_section.name, "Chorus");
    assert_eq!(reopened_section.orders.len(), 1);
    assert_eq!(reopened_section.orders[0].row_count, 64);

    // Song creation/rename and deleting the now-empty-orders section are
    // domain transactions and undo-consistent.
    apply(
        &mut editor,
        DomainCommand::CreateSong {
            name: "Bonus".to_owned(),
        },
    );
    let bonus_id = editor
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.name == "Bonus")
        .unwrap()
        .id;
    apply(
        &mut editor,
        DomainCommand::SetSongName {
            song: bonus_id,
            name: "Bonus Renamed".to_owned(),
        },
    );
    assert!(
        editor
            .project()
            .unwrap()
            .songs
            .iter()
            .any(|song| song.id == bonus_id && song.name == "Bonus Renamed")
    );
    apply(
        &mut editor,
        DomainCommand::DeleteSection {
            song: SONG,
            section: bridge_id,
        },
    );
    assert!(
        editor
            .project()
            .unwrap()
            .songs
            .iter()
            .find(|song| song.id == SONG)
            .unwrap()
            .sections
            .iter()
            .all(|section| section.id != bridge_id)
    );
    editor.undo().unwrap();
    assert!(
        editor
            .project()
            .unwrap()
            .songs
            .iter()
            .find(|song| song.id == SONG)
            .unwrap()
            .sections
            .iter()
            .any(|section| section.id == bridge_id)
    );
}

#[test]
fn deleting_last_order_row_keeps_tracker_and_arrangement_safe() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::DeleteOrderRow {
            song: SONG,
            section: SECTION,
            order: 0,
        },
    );
    let section = editor
        .project()
        .unwrap()
        .songs
        .iter()
        .find(|song| song.id == SONG)
        .unwrap()
        .sections
        .iter()
        .find(|section| section.id == SECTION)
        .unwrap();
    assert!(section.orders.is_empty());

    let mut tracker = TrackerState::new();
    tracker.selection.song = Some(SONG);
    tracker.selection.section = Some(SECTION);
    tracker.selection.order = Some(0);
    tracker.selection.row = 10;
    tracker.sync_to_project(editor.project().unwrap());
    assert_eq!(tracker.selection.order, None);
    assert!(tracker.selected_order(editor.project().unwrap()).is_none());
    assert!(
        tracker
            .selected_channel_pattern(editor.project().unwrap())
            .is_none()
    );
    // Keyboard navigation and clipboard methods stay safe with no order rows.
    assert!(!tracker.handle_events(
        &[key_event(
            Key::ArrowDown,
            Modifiers::NONE,
            Some(Key::ArrowDown)
        )],
        &mut editor,
    ));
    assert!(!tracker.copy_selected_rows(&mut editor));

    // Render the full application/Arrangement panel with an empty-order
    // section to prove there is no GUI panic path.
    let mut state = AppState::new();
    state.panels.editor = editor;
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    let mut harness = build_harness(state);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.order, None);

    // Adding an order row restores a valid selection target.
    apply(
        &mut harness.state_mut().panels.editor,
        DomainCommand::CreateOrderRow {
            song: SONG,
            section: SECTION,
            row_count: 32,
        },
    );
    harness.run();
    if let Some(project) = harness.state().panels.editor.project() {
        let mut tracker = harness.state().panels.tracker.clone();
        tracker.sync_to_project(project);
        assert_eq!(tracker.selection.order, Some(0));
    }
}

#[test]
fn note_block_at_pattern_end_preserves_duration_when_pasted_earlier() {
    let mut editor = new_project_editor();
    apply(
        &mut editor,
        DomainCommand::SetNote {
            pattern: PULSE1_PATTERN,
            row: RowIndex(60),
            note: Some(chromatic(60)),
        },
    );
    let clipboard = copy_note_block(editor.project().unwrap(), PULSE1_PATTERN, 60).unwrap();
    assert_eq!(clipboard.span_rows, 4);
    assert_eq!(clipboard.end_stop, Some(NoteValue::Cut));

    let command = plan_paste(editor.project().unwrap(), PULSE1_PATTERN, 10, &clipboard)
        .unwrap()
        .expect("paste command");
    editor.apply(command).unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    let block = derive_note_blocks(pattern)
        .into_iter()
        .find(|block| block.onset_row == 10)
        .expect("pasted pattern-end note block");
    assert_eq!(block.duration_rows(), 4);
    assert_eq!(block.end_row, 14);
    assert_eq!(
        pattern
            .rows
            .iter()
            .find(|row| row.row.0 == 14)
            .unwrap()
            .note,
        Some(NoteEvent {
            value: NoteValue::Cut,
            articulation: Articulation::Normal,
        })
    );
    // The original pattern-end note still spans to the pattern boundary.
    let original = derive_note_blocks(pattern)
        .into_iter()
        .find(|block| block.onset_row == 60)
        .unwrap();
    assert_eq!(original.end_row, pattern.row_count);

    editor.undo().unwrap();
    let project = editor.project().unwrap();
    let pattern = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == PULSE1_PATTERN)
        .unwrap();
    assert!(
        pattern
            .rows
            .iter()
            .all(|row| row.row.0 != 10 && row.row.0 != 14)
    );
    editor.redo().unwrap();
}

#[test]
fn ui_unused_pattern_delete_requires_confirmation_and_cancel_preserves_it() {
    let mut state = open_app_state();
    apply(
        &mut state.panels.editor,
        DomainCommand::CreatePattern {
            name: "Scratch".to_owned(),
            channel: Channel::Noise,
            rows: 16,
        },
    );
    let scratch = state
        .panels
        .editor
        .project()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.name == "Scratch")
        .unwrap()
        .id;
    state.panels.arrangement.selected_pattern = Some(scratch);
    let mut harness = build_harness(state);
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Delete unused pattern")
        .click();
    harness.run();
    assert_eq!(
        harness.state().panels.controls.pending_delete_pattern,
        Some(scratch)
    );
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| pattern.id == scratch)
    );

    // Cancel keeps the pattern untouched.
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert_eq!(harness.state().panels.controls.pending_delete_pattern, None);
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| pattern.id == scratch)
    );

    // Confirmed deletion removes only the unused pattern and can be undone.
    harness
        .get_by_role_and_label(Role::Button, "Delete unused pattern")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Confirm delete pattern")
        .click();
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .all(|pattern| pattern.id != scratch)
    );
    harness.state_mut().panels.editor.undo().unwrap();
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| pattern.id == scratch)
    );
}
