mod common;

use chipcomposer_gui::tracker::{CellField, TrackerSelection};
use chipcomposer_gui::{EditorError, EditorState, TrackerState};
use common::fixture::{
    FixtureAssetSet, NTSC_PATH, PAL_PATH, SOURCE_PATH, bad_effect_fixture_project, fixture_project,
    fixture_project_with_assets,
};
use common::{
    asset_hashes, key_event, pattern_row, text_event, write_historical_v1_package, write_package,
};
use eframe::egui::{Key, Modifiers};
use nes_domain::{
    DomainError, EffectId, EffectOperand, FileProjectStore, InstrumentId, LoadSource, MidiNote,
    MigrationReport, NoteValue, PatternId, ProjectStore, SongId, VolumeOperation,
};
use nes_hardware::Channel;

fn open_fixture(dir: &tempfile::TempDir) -> (EditorState, TrackerState, std::path::PathBuf) {
    let path = dir.path().join("beta.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut editor = EditorState::new();
    editor.open_path(&path).unwrap();
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    (editor, tracker, path)
}

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

#[test]
fn keyboard_edits_note_and_undo_redo_through_domain_commands() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, _path) = open_fixture(&dir);
    assert_eq!(editor.revision(), Some(7));
    assert_eq!(tracker.selection.channel, Channel::Pulse1);
    assert_eq!(tracker.selection.field, CellField::Note);
    assert_eq!(tracker.selection.row, 0);

    assert!(tracker.handle_events(
        &[key_event(
            Key::ArrowDown,
            Modifiers::NONE,
            Some(Key::ArrowDown)
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.row, 1);

    assert!(tracker.handle_events(&[text_event("C#4")], &mut editor));
    assert_eq!(tracker.entry.as_deref(), Some("C#4"));
    assert!(tracker.handle_events(
        &[key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))],
        &mut editor
    ));

    let project = editor.project().unwrap();
    let row = pattern_row(project, 10, 1).expect("note row committed");
    assert_eq!(
        row.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(61) }
    );
    assert_eq!(editor.revision(), Some(8));
    assert_eq!(tracker.entry, None);
    assert_eq!(tracker.selection.row, 2);
    assert!(editor.can_undo());
    assert!(!editor.can_redo());

    assert!(tracker.handle_events(
        &[key_event(Key::Z, command_modifiers(false), Some(Key::Z))],
        &mut editor
    ));
    assert!(pattern_row(editor.project().unwrap(), 10, 1).is_none());
    assert!(editor.can_redo());

    assert!(tracker.handle_events(
        &[key_event(Key::Z, command_modifiers(true), Some(Key::Z))],
        &mut editor
    ));
    let row = pattern_row(editor.project().unwrap(), 10, 1).expect("redo restored note");
    assert_eq!(
        row.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(61) }
    );
}

#[test]
fn edits_instrument_volume_effect_and_reports_rejected_commands() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, _path) = open_fixture(&dir);
    let song = SongId(2);

    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Pulse1,
        field: CellField::Instrument,
    };
    assert!(tracker.handle_events(
        &[
            text_event("040"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 1)
            .unwrap()
            .instrument,
        Some(InstrumentId(40))
    );

    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 2,
        channel: Channel::Pulse1,
        field: CellField::Volume,
    };
    assert!(tracker.handle_events(
        &[
            text_event("V09"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 2)
            .unwrap()
            .volume,
        Some(VolumeOperation::Set { value: 9 })
    );

    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 3,
        channel: Channel::Pulse1,
        field: CellField::Effect,
    };
    assert!(tracker.handle_events(
        &[
            text_event("PSU02"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    let effects = &pattern_row(editor.project().unwrap(), 10, 3)
        .unwrap()
        .effects;
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect, EffectId("pitch.slide_up".to_owned()));
    assert_eq!(effects[0].operand, EffectOperand::Byte(2));

    // Delete clears the effect column through SetEffect(None). The commit
    // advanced the selection to the next row, so return to row 3 first.
    tracker.selection.row = 3;
    assert!(tracker.handle_events(
        &[key_event(Key::Delete, Modifiers::NONE, Some(Key::Delete))],
        &mut editor
    ));
    assert!(pattern_row(editor.project().unwrap(), 10, 3).is_none());

    let revision_before_rejection = editor.revision();
    let can_undo_before_rejection = editor.can_undo();

    // Triangle has no conventional APU volume register; the domain rejects it.
    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Triangle,
        field: CellField::Volume,
    };
    let _ = tracker.handle_events(
        &[
            text_event("V09"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter)),
        ],
        &mut editor,
    );
    assert_eq!(editor.revision(), revision_before_rejection);
    assert_eq!(editor.can_undo(), can_undo_before_rejection);
    assert!(pattern_row(editor.project().unwrap(), 12, 1).is_none());
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-TRIANGLE-VOLUME"),
        "rejection diagnostics: {:?}",
        editor.diagnostics()
    );
    assert_eq!(tracker.entry.as_deref(), Some("V09"));

    // Instrument channel mismatch and effect channel mismatch are also rejected
    // by the domain transaction layer rather than by GUI-local rule copies.
    tracker.entry = None;
    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 4,
        channel: Channel::Pulse1,
        field: CellField::Instrument,
    };
    let _ = tracker.handle_events(
        &[
            text_event("041"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter)),
        ],
        &mut editor,
    );
    assert_eq!(editor.revision(), revision_before_rejection);
    assert_eq!(
        pattern_row(editor.project().unwrap(), 10, 4)
            .unwrap()
            .instrument,
        Some(InstrumentId(40))
    );
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-PATTERN-INSTRUMENT-CHANNEL")
    );
    assert_eq!(tracker.entry.as_deref(), Some("041"));

    tracker.entry = None;
    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Triangle,
        field: CellField::Effect,
    };
    let _ = tracker.handle_events(
        &[
            text_event("VOL09"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter)),
        ],
        &mut editor,
    );
    assert_eq!(editor.revision(), revision_before_rejection);
    assert!(pattern_row(editor.project().unwrap(), 12, 1).is_none());
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-CHANNEL")
    );
    assert_eq!(tracker.entry.as_deref(), Some("VOL09"));

    // Malformed input is reported without a domain mutation.
    tracker.selection = TrackerSelection {
        song: Some(song),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 4,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    tracker.entry = None;
    let _ = tracker.handle_events(
        &[
            text_event("ZZZ"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter)),
        ],
        &mut editor,
    );
    assert_eq!(editor.revision(), revision_before_rejection);
    assert!(editor.status().text.contains("Invalid cell value"));
}

#[test]
fn physical_key_note_entry_and_logical_shortcuts_are_distinct() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, _path) = open_fixture(&dir);
    tracker.physical_piano_mode = true;
    tracker.piano_octave = 4;
    tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 5,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };

    // Logical W with physical Z (e.g. an AZERTY/ZQEY-style layout difference)
    // must use the physical QWERTY position for musical entry.
    assert!(tracker.handle_events(
        &[
            key_event(Key::W, Modifiers::NONE, Some(Key::Z)),
            text_event("w"),
        ],
        &mut editor
    ));
    let row = pattern_row(editor.project().unwrap(), 10, 5).unwrap();
    assert_eq!(
        row.note.as_ref().unwrap().value,
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert_eq!(tracker.selection.row, 6);

    // Undo uses the logical Z plus command modifier, even when physical is W.
    assert!(tracker.handle_events(
        &[key_event(Key::Z, command_modifiers(false), Some(Key::W))],
        &mut editor
    ));
    assert!(pattern_row(editor.project().unwrap(), 10, 5).is_none());
}

#[test]
fn save_reopen_round_trip_preserves_project_and_assets() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, _path) = open_fixture(&dir);
    tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    assert!(tracker.handle_events(
        &[
            text_event("D-4"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    let expected_project = editor.project().unwrap().clone();
    let expected_assets = editor.active_asset_snapshot();
    let expected_hashes = asset_hashes(&editor);
    assert!(editor.is_dirty());

    let saved_path = dir.path().join("saved.chipcomposer");
    let outcome = editor.save_path(&saved_path).unwrap();
    assert!(outcome.receipt.bytes_written > 0);
    assert_eq!(editor.saved_revision(), editor.revision());
    assert!(!editor.is_dirty());

    // Fresh concrete store + load of the complete saved package.
    let expected_bytes = FixtureAssetSet::default_fixture();
    let mut fresh_store = FileProjectStore::new();
    let loaded = fresh_store
        .load(LoadSource::File(saved_path.clone()))
        .unwrap();
    assert_eq!(loaded.project, expected_project);
    assert_eq!(
        fresh_store.asset(SOURCE_PATH).unwrap(),
        expected_bytes.source.as_slice()
    );
    assert_eq!(
        fresh_store.asset(NTSC_PATH).unwrap(),
        expected_bytes.ntsc.as_slice()
    );
    assert_eq!(
        fresh_store.asset(PAL_PATH).unwrap(),
        expected_bytes.pal.as_slice()
    );

    // Fresh editor/session over the same saved package.
    let mut fresh_editor = EditorState::new();
    let reopened = fresh_editor.open_path(&saved_path).unwrap();
    assert_eq!(reopened.revision, expected_project.metadata.revision);
    assert_eq!(fresh_editor.project().unwrap(), &expected_project);
    assert_eq!(fresh_editor.active_asset_snapshot(), expected_assets);
    assert_eq!(asset_hashes(&fresh_editor), expected_hashes);
}

#[test]
fn failed_open_and_session_initialization_preserve_active_state_and_assets() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, old_path) = open_fixture(&dir);
    tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    assert!(tracker.handle_events(
        &[
            text_event("E-4"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();
    let before_can_undo = editor.can_undo();
    let before_can_redo = editor.can_redo();
    let before_diagnostics = editor.diagnostics().to_vec();
    let before_assets = editor.active_asset_snapshot();
    let before_hashes = asset_hashes(&editor);

    // 1. Package decode failure.
    let garbage = dir.path().join("garbage.chipcomposer");
    std::fs::write(&garbage, b"not a chipcomposer zip package").unwrap();
    assert!(matches!(
        editor.open_path(&garbage),
        Err(EditorError::Load(_))
    ));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.can_undo(), before_can_undo);
    assert_eq!(editor.can_redo(), before_can_redo);
    assert_eq!(editor.active_asset_snapshot(), before_assets);
    assert_eq!(asset_hashes(&editor), before_hashes);
    assert_eq!(editor.source_path(), Some(old_path.as_path()));

    // 2. Decode succeeds and candidate assets are read, then session init fails.
    let candidate_path = dir.path().join("candidate-session-fail.chipcomposer");
    let alternate = FixtureAssetSet::alternate();
    let candidate_project = fixture_project_with_assets(&alternate, 16, true);
    write_package(&candidate_path, &candidate_project, &alternate);
    let error = editor.open_path(&candidate_path).unwrap_err();
    assert!(matches!(error, EditorError::SessionInit(_)));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.can_undo(), before_can_undo);
    assert_eq!(editor.can_redo(), before_can_redo);
    assert_eq!(editor.active_asset_snapshot(), before_assets);
    assert_eq!(
        editor.store_asset(SOURCE_PATH),
        Some(FixtureAssetSet::default_fixture().source.as_slice())
    );
    assert_eq!(editor.source_path(), Some(old_path.as_path()));
    assert_eq!(editor.diagnostics(), before_diagnostics.as_slice());
    assert!(editor.status().text.contains("EFFECT-OPERAND"));

    // 3. Historical v1 package migrates on load but still fails session init
    //    with the accepted EFFECT-OPERAND limitation; the current session stays intact.
    let v1_path = dir.path().join("historical-v1.chipcomposer");
    let v1_project = bad_effect_fixture_project();
    write_historical_v1_package(&v1_path, &v1_project, &FixtureAssetSet::default_fixture());
    let mut probe_store = FileProjectStore::new();
    let migrated_probe = probe_store.load_file(&v1_path).unwrap();
    assert_eq!(
        migrated_probe.migration,
        Some(MigrationReport {
            from_version: 1,
            to_version: 2
        })
    );
    assert!(matches!(
        editor.open_path(&v1_path),
        Err(EditorError::SessionInit(_))
    ));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.can_undo(), before_can_undo);
    assert_eq!(editor.can_redo(), before_can_redo);
    assert_eq!(editor.active_asset_snapshot(), before_assets);
    assert_eq!(editor.diagnostics(), before_diagnostics.as_slice());
    assert!(editor.status().text.contains("EFFECT-OPERAND"));

    // The original active project remains saveable with its correct assets.
    let recovery_path = dir.path().join("recovery.chipcomposer");
    editor.save_path(&recovery_path).unwrap();
    let default_bytes = FixtureAssetSet::default_fixture();
    let mut recovery_store = FileProjectStore::new();
    let recovered = recovery_store.load_file(&recovery_path).unwrap();
    assert_eq!(recovered.project, before_project);
    assert_eq!(
        recovery_store.asset(SOURCE_PATH).unwrap(),
        default_bytes.source.as_slice()
    );
    assert_eq!(
        recovery_store.asset(NTSC_PATH).unwrap(),
        default_bytes.ntsc.as_slice()
    );
    assert_eq!(
        recovery_store.asset(PAL_PATH).unwrap(),
        default_bytes.pal.as_slice()
    );
}

#[test]
fn failed_save_preserves_active_session_and_assets() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, old_path) = open_fixture(&dir);
    tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    assert!(tracker.handle_events(
        &[
            text_event("F-4"),
            key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))
        ],
        &mut editor
    ));
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();
    let before_saved_revision = editor.saved_revision();
    let before_assets = editor.active_asset_snapshot();
    let before_hashes = asset_hashes(&editor);
    assert_eq!(editor.source_path(), Some(old_path.as_path()));
    assert!(editor.can_undo());
    assert!(!editor.can_redo());

    let failing_path = dir.path().join("missing-parent").join("out.chipcomposer");
    assert!(matches!(
        editor.save_path(&failing_path),
        Err(EditorError::Save(_))
    ));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.saved_revision(), before_saved_revision);
    assert!(editor.can_undo());
    assert!(!editor.can_redo());
    assert_eq!(editor.active_asset_snapshot(), before_assets);
    assert_eq!(asset_hashes(&editor), before_hashes);
    assert_eq!(editor.source_path(), Some(old_path.as_path()));
    assert!(editor.is_dirty());

    // Old project still saves correctly after the failed save.
    let recovery_path = dir.path().join("after-failed-save.chipcomposer");
    editor.save_path(&recovery_path).unwrap();
    let expected_bytes = FixtureAssetSet::default_fixture();
    let mut fresh_store = FileProjectStore::new();
    let loaded = fresh_store.load_file(&recovery_path).unwrap();
    assert_eq!(loaded.project, before_project);
    assert_eq!(
        fresh_store.asset(SOURCE_PATH).unwrap(),
        expected_bytes.source.as_slice()
    );
    assert_eq!(asset_hashes(&editor), before_hashes);
}

#[test]
fn editor_rejects_domain_errors_without_changing_state() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, _tracker, _path) = open_fixture(&dir);
    let before_revision = editor.revision();
    let error = editor
        .apply(nes_domain::DomainCommand::SetNote {
            pattern: PatternId(10),
            row: nes_domain::RowIndex(1),
            note: Some(nes_domain::NoteEvent {
                value: NoteValue::Chromatic {
                    midi: MidiNote(127),
                },
                articulation: nes_domain::Articulation::Normal,
            }),
        })
        .unwrap();
    assert_eq!(error.after_revision, 8);
    let latest = pattern_row(editor.project().unwrap(), 10, 1).unwrap();
    assert_eq!(
        latest.note.as_ref().unwrap().value,
        NoteValue::Chromatic {
            midi: MidiNote(127)
        }
    );

    let revision_before = editor.revision();
    let error = editor
        .apply(nes_domain::DomainCommand::SetInstrument {
            pattern: PatternId(10),
            row: nes_domain::RowIndex(2),
            instrument: Some(InstrumentId(999)),
        })
        .unwrap_err();
    assert!(matches!(
        error,
        EditorError::Domain(DomainError::Integrity { .. })
    ));
    assert_eq!(editor.revision(), revision_before);
    assert_eq!(
        editor.project().unwrap().metadata.revision,
        before_revision.unwrap() + 1
    );
    assert!(pattern_row(editor.project().unwrap(), 10, 2).is_none());
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-PATTERN-INSTRUMENT-MISSING")
    );
    // Malformed command payload is rejected as InvalidCommand with no mutation.
    let error = editor
        .apply(nes_domain::DomainCommand::SetNote {
            pattern: PatternId(10),
            row: nes_domain::RowIndex(999),
            note: None,
        })
        .unwrap_err();
    assert!(matches!(
        error,
        EditorError::Domain(DomainError::InvalidCommand { .. })
    ));
    assert_eq!(editor.revision(), revision_before);

    // Earlier state is still restorable through history.
    assert!(editor.undo().is_ok());
    assert!(pattern_row(editor.project().unwrap(), 10, 1).is_none());
}

#[test]
fn keyboard_navigation_escape_and_order_stepping() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker, _path) = open_fixture(&dir);
    let revision = editor.revision();

    assert!(tracker.handle_events(
        &[key_event(Key::Tab, Modifiers::NONE, Some(Key::Tab))],
        &mut editor
    ));
    assert_eq!(tracker.selection.field, CellField::Instrument);
    assert!(tracker.handle_events(
        &[key_event(
            Key::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::NONE
            },
            Some(Key::Tab),
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.field, CellField::Note);
    assert!(tracker.handle_events(
        &[key_event(
            Key::ArrowRight,
            Modifiers::NONE,
            Some(Key::ArrowRight)
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.field, CellField::Instrument);

    assert!(tracker.handle_events(
        &[key_event(Key::End, Modifiers::NONE, Some(Key::End))],
        &mut editor
    ));
    assert_eq!(tracker.selection.row, 15);
    assert!(tracker.handle_events(
        &[key_event(Key::PageUp, Modifiers::NONE, Some(Key::PageUp))],
        &mut editor
    ));
    assert_eq!(tracker.selection.row, 0);
    assert!(tracker.handle_events(
        &[key_event(
            Key::PageDown,
            Modifiers::NONE,
            Some(Key::PageDown)
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.row, 15);
    assert!(tracker.handle_events(
        &[key_event(Key::Home, Modifiers::NONE, Some(Key::Home))],
        &mut editor
    ));
    assert_eq!(tracker.selection.row, 0);

    assert!(tracker.handle_events(
        &[key_event(
            Key::ArrowDown,
            command_modifiers(false),
            Some(Key::ArrowDown)
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.order, Some(1));
    assert!(tracker.handle_events(
        &[key_event(
            Key::ArrowUp,
            command_modifiers(false),
            Some(Key::ArrowUp)
        )],
        &mut editor
    ));
    assert_eq!(tracker.selection.order, Some(0));

    // Escape cancels an in-progress cell entry without a domain transaction.
    assert!(tracker.handle_events(&[text_event("C-4")], &mut editor));
    assert_eq!(tracker.entry.as_deref(), Some("C-4"));
    assert!(tracker.handle_events(
        &[key_event(Key::Escape, Modifiers::NONE, Some(Key::Escape))],
        &mut editor
    ));
    assert_eq!(tracker.entry, None);
    assert_eq!(editor.revision(), revision);
}

#[test]
fn unresolved_driver_warning_appears_in_command_result_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = fixture_project();
    project.export.driver = nes_domain::DriverRef {
        id: "unregistered-driver".to_owned(),
        version: "1".to_owned(),
    };
    let path = dir.path().join("unknown-driver.chipcomposer");
    write_package(&path, &project, &FixtureAssetSet::default_fixture());
    let mut editor = EditorState::new();
    let outcome = editor.open_path(&path).unwrap();
    assert_eq!(outcome.warning_count, 0);
    assert!(editor.diagnostics().is_empty());

    let change = editor
        .apply(nes_domain::DomainCommand::SetNote {
            pattern: PatternId(10),
            row: nes_domain::RowIndex(1),
            note: Some(nes_domain::NoteEvent {
                value: NoteValue::Chromatic { midi: MidiNote(60) },
                articulation: nes_domain::Articulation::Normal,
            }),
        })
        .unwrap();
    assert!(
        change
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "DRV-DRIVER-UNAVAILABLE")
    );
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "DRV-DRIVER-UNAVAILABLE")
    );
}

#[test]
fn strict_target_driver_unavailable_preserves_active_session() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, _tracker, _path) = open_fixture(&dir);
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();
    let before_assets = editor.active_asset_snapshot();

    let mut candidate = fixture_project();
    candidate.validation.mode = nes_domain::CompositionMode::StrictTarget;
    candidate.export.driver = nes_domain::DriverRef {
        id: "unregistered-strict-driver".to_owned(),
        version: "1".to_owned(),
    };
    let candidate_path = dir.path().join("strict-unavailable.chipcomposer");
    write_package(
        &candidate_path,
        &candidate,
        &FixtureAssetSet::default_fixture(),
    );
    let error = editor.open_path(&candidate_path).unwrap_err();
    assert!(matches!(
        error,
        EditorError::SessionInit(DomainError::DriverUnavailable { .. })
    ));
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
    assert_eq!(editor.active_asset_snapshot(), before_assets);
}
