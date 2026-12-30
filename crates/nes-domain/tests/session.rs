mod common;

use std::collections::BTreeMap;

use common::{all_entities_project, driver_profile, pulse_preset};
use nes_domain::{
    AnalysisStage, Articulation, CompositionMode, DomainCommand, DomainError, DomainSession,
    EffectEvent, EffectId, EffectOperand, HistoryError, InstrumentChange, InstrumentId, MidiNote,
    NoteEvent, NoteValue, PatternId, Project, ProjectSession, RowIndex, RuleLayer, Severity,
    StaticDriverProvider,
};
use proptest::prelude::*;

fn provider() -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(driver_profile());
    provider
}

fn provider_without_note_range() -> StaticDriverProvider {
    let mut profile = driver_profile();
    profile.note_range = None;
    let mut provider = StaticDriverProvider::new();
    provider.insert(profile);
    provider
}

fn composer_session() -> DomainSession {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    DomainSession::new(project, provider()).expect("valid fixture session")
}

fn canonical(mut project: Project) -> Project {
    project.metadata.revision = 0;
    project
}

fn chromatic(midi: u8) -> NoteEvent {
    NoteEvent {
        value: NoteValue::Chromatic {
            midi: MidiNote(midi),
        },
        articulation: Articulation::Normal,
    }
}

#[test]
fn note_edit_reports_changed_pattern_and_advances_revision() {
    let mut session = composer_session();
    let before = session.project().clone();
    let before_revision = session.revision();

    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(72)),
        })
        .expect("note edit commits in composer mode");

    assert_eq!(change.before_revision, before_revision);
    assert_eq!(change.after_revision, before_revision + 1);
    assert!(
        change
            .changed
            .contains(&nes_domain::EntityRef::Pattern(PatternId(4)))
    );
    assert_eq!(session.revision(), before_revision + 1);
    assert_eq!(session.undo_len(), 1);
    assert!(session.can_undo());
    assert!(!session.can_redo());
    assert_ne!(canonical(session.project().clone()), canonical(before));
}

#[test]
fn project_arc_snapshot_is_immutable_across_edits_and_history() {
    let mut session = composer_session();
    let original = session.project_arc();
    let original_revision = original.metadata.revision;
    let same = session.project_arc();
    assert!(std::sync::Arc::ptr_eq(&original, &same));

    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(66)),
        })
        .unwrap();
    let edited = session.project_arc();
    assert!(!std::sync::Arc::ptr_eq(&original, &edited));
    assert_eq!(original.metadata.revision, original_revision);
    assert_eq!(edited.metadata.revision, original_revision + 1);
    assert!(original.patterns != edited.patterns);

    session.undo().unwrap();
    assert_eq!(
        canonical(session.project().clone()),
        canonical((*original).clone())
    );
    assert_eq!(session.project().metadata.revision, original_revision + 2);
}

#[test]
fn failed_transaction_preserves_shared_project_arc_and_revision() {
    let mut session = composer_session();
    let before = session.project_arc();
    let revision = session.revision();
    let result = session.apply(DomainCommand::SetNote {
        pattern: PatternId(9_999),
        row: RowIndex(0),
        note: Some(chromatic(60)),
    });
    assert!(result.is_err());
    assert!(std::sync::Arc::ptr_eq(&before, &session.project_arc()));
    assert_eq!(session.revision(), revision);
    assert_eq!(session.undo_len(), 0);
}

#[test]
fn undo_and_redo_restore_canonical_documents() {
    let mut session = composer_session();
    let original = canonical(session.project().clone());

    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(74)),
        })
        .unwrap();
    let after_note = canonical(session.project().clone());

    session
        .apply(DomainCommand::UpdateInstrument {
            instrument: InstrumentId(40),
            change: InstrumentChange::Name("Renamed".to_owned()),
        })
        .unwrap();
    let after_instrument = canonical(session.project().clone());

    session
        .apply(DomainCommand::ResizePattern {
            pattern: PatternId(6),
            rows: 12,
        })
        .unwrap();
    let after_resize = canonical(session.project().clone());

    let undo_resize = session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), after_instrument);
    assert!(
        undo_resize
            .changed
            .contains(&nes_domain::EntityRef::Pattern(PatternId(6)))
    );

    session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), after_note);

    session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), original);
    assert!(matches!(session.undo(), Err(HistoryError::NothingToUndo)));

    session.redo().unwrap();
    assert_eq!(canonical(session.project().clone()), after_note);
    session.redo().unwrap();
    assert_eq!(canonical(session.project().clone()), after_instrument);
    session.redo().unwrap();
    assert_eq!(canonical(session.project().clone()), after_resize);
    assert!(matches!(session.redo(), Err(HistoryError::NothingToRedo)));
}

#[test]
fn composer_commits_driver_errors_and_strict_rejects_the_switch() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut profile = driver_profile();
    profile.limits.max_pattern_rows = 8;

    let mut session = DomainSession::new(project, with_profile(profile)).unwrap();
    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(60)),
        })
        .expect("composer commits a driver-incompatible value");

    assert!(change.diagnostics.iter().any(|diagnostic| {
        diagnostic.rule_id.0 == "DRV-LIMIT" && diagnostic.layer == nes_domain::RuleLayer::Driver
    }));
    assert_eq!(session.project().validation.mode, CompositionMode::Composer);
    let revision = session.revision();
    let undo_len = session.undo_len();

    match session.apply(DomainCommand::SetCompositionMode {
        mode: CompositionMode::StrictTarget,
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "DRV-LIMIT")
            );
        }
        other => panic!("expected strict rejection, got {other:?}"),
    }

    assert_eq!(
        session.project().validation.mode,
        CompositionMode::Composer,
        "a rejected mode switch must not change the mode"
    );
    assert_eq!(session.revision(), revision);
    assert_eq!(session.undo_len(), undo_len);
}

#[test]
fn strict_transaction_rolls_back_on_driver_error() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut profile = driver_profile();
    profile.limits.max_pattern_rows = 16;

    let mut session = DomainSession::new(project, with_profile(profile.clone())).unwrap();
    session
        .apply(DomainCommand::SetCompositionMode {
            mode: CompositionMode::StrictTarget,
        })
        .expect("fixture is representable at the driver limit");
    assert_eq!(
        session.project().validation.mode,
        CompositionMode::StrictTarget
    );

    let revision = session.revision();
    let undo_len = session.undo_len();
    let row_count = session.project().patterns[0].row_count;

    match session.apply(DomainCommand::ResizePattern {
        pattern: PatternId(4),
        rows: 32,
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "DRV-LIMIT")
            );
        }
        other => panic!("expected strict rejection, got {other:?}"),
    }

    assert_eq!(session.project().patterns[0].row_count, row_count);
    assert_eq!(session.revision(), revision);
    assert_eq!(session.undo_len(), undo_len);
}

#[test]
fn integrity_errors_are_rejected_in_composer_mode() {
    let mut session = composer_session();
    let before = session.project().clone();
    let revision = session.revision();

    let result = session.apply(DomainCommand::SetOrderPattern {
        song: nes_domain::SongId(2),
        section: nes_domain::SectionId(3),
        order: 0,
        channel: nes_hardware::Channel::Pulse1,
        pattern: Some(PatternId(999)),
    });
    match result {
        Err(DomainError::Integrity { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| { diagnostic.rule_id.0 == "DOMAIN-ORDER-PATTERN-MISSING" })
            );
        }
        other => panic!("expected integrity rejection, got {other:?}"),
    }

    assert_eq!(canonical(session.project().clone()), canonical(before));
    assert_eq!(session.revision(), revision);
    assert!(!session.can_undo());
}

#[test]
fn set_effect_requires_the_command_column_to_match() {
    let mut session = composer_session();
    let effect = EffectEvent {
        column: 1,
        effect: EffectId("pitch.slide_up".to_owned()),
        operand: EffectOperand::Byte(1),
    };
    match session.apply(DomainCommand::SetEffect {
        pattern: PatternId(4),
        row: RowIndex(1),
        column: 0,
        effect: Some(effect),
    }) {
        Err(DomainError::InvalidCommand { message }) => {
            assert!(message.contains("does not match"));
        }
        other => panic!("expected a column mismatch, got {other:?}"),
    }
}

#[test]
fn batch_is_atomic_and_one_history_item() {
    let mut session = composer_session();
    let original = canonical(session.project().clone());

    session
        .apply(DomainCommand::Batch {
            label: "two edits".to_owned(),
            commands: vec![
                DomainCommand::SetNote {
                    pattern: PatternId(4),
                    row: RowIndex(1),
                    note: Some(chromatic(72)),
                },
                DomainCommand::SetEffect {
                    pattern: PatternId(4),
                    row: RowIndex(1),
                    column: 4,
                    effect: Some(EffectEvent {
                        column: 4,
                        effect: EffectId("test.effect".to_owned()),
                        operand: EffectOperand::Signed(3),
                    }),
                },
            ],
        })
        .unwrap();
    assert_eq!(session.undo_len(), 1);

    session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), original);
}

#[test]
fn failed_batch_leaves_the_project_and_history_untouched() {
    let mut session = composer_session();
    let original = canonical(session.project().clone());
    let revision = session.revision();

    match session.apply(DomainCommand::Batch {
        label: "invalid".to_owned(),
        commands: vec![
            DomainCommand::SetNote {
                pattern: PatternId(4),
                row: RowIndex(1),
                note: Some(chromatic(72)),
            },
            DomainCommand::SetNote {
                pattern: PatternId(4),
                row: RowIndex(99),
                note: Some(chromatic(72)),
            },
        ],
    }) {
        Err(DomainError::InvalidCommand { .. }) => {}
        other => panic!("expected a rejected batch, got {other:?}"),
    }

    assert_eq!(canonical(session.project().clone()), original);
    assert_eq!(session.revision(), revision);
    assert!(!session.can_undo());
}

#[test]
fn strict_session_requires_a_registered_driver() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    match DomainSession::new(project, StaticDriverProvider::new()) {
        Err(DomainError::DriverUnavailable { id, version }) => {
            assert_eq!(id, "test-driver");
            assert_eq!(version, "1");
        }
        Ok(_) => panic!("expected a missing driver"),
        Err(other) => panic!("unexpected driver error: {other:?}"),
    }
}

#[test]
fn composer_reports_an_unregistered_driver_without_blocking() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut session = DomainSession::new(project, StaticDriverProvider::new()).unwrap();

    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(60)),
        })
        .unwrap();
    assert!(
        change
            .diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.rule_id.0 == "DRV-DRIVER-UNAVAILABLE" })
    );
}

#[test]
fn history_limit_bounds_undo_and_redo() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut session =
        DomainSession::with_history_limit(project, provider(), 2).expect("valid session");

    for row in 1..=4 {
        session
            .apply(DomainCommand::SetNote {
                pattern: PatternId(4),
                row: RowIndex(row),
                note: Some(chromatic(60 + row as u8)),
            })
            .unwrap();
    }
    assert_eq!(session.undo_len(), 2);

    session.undo().unwrap();
    session.undo().unwrap();
    assert!(matches!(session.undo(), Err(HistoryError::NothingToUndo)));
    assert_eq!(session.redo_len(), 2);

    session.redo().unwrap();
    session.redo().unwrap();
    assert!(matches!(session.redo(), Err(HistoryError::NothingToRedo)));
}

#[test]
fn preset_import_is_atomic_and_undoable() {
    let mut session = composer_session();
    let original = canonical(session.project().clone());
    let next_id = session.project().next_id;

    let (change, result) = session
        .import_preset(pulse_preset(), &BTreeMap::new())
        .expect("pulse preset imports");
    assert_eq!(result.instrument.0, next_id);
    assert_eq!(session.project().next_id, next_id + 1);
    assert!(
        change
            .changed
            .contains(&nes_domain::EntityRef::Instrument(result.instrument))
    );
    assert_eq!(session.project().instruments.len(), 6);
    assert_eq!(
        session
            .project()
            .instruments
            .last()
            .unwrap()
            .preset_metadata,
        Some(nes_domain::PresetMetadata {
            author: "ChipComposer".to_owned(),
            description: "imported preset".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
        })
    );

    session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), original);
}

#[test]
fn pattern_create_duplicate_rename_and_guarded_delete() {
    let mut session = composer_session();
    let before = canonical(session.project().clone());

    let change = session
        .apply(DomainCommand::CreatePattern {
            name: "New".to_owned(),
            channel: nes_hardware::Channel::Pulse1,
            rows: 16,
        })
        .unwrap();
    let created = change
        .changed
        .iter()
        .find_map(|entity| match entity {
            nes_domain::EntityRef::Pattern(id) => Some(*id),
            _ => None,
        })
        .expect("new pattern is reported");
    assert_eq!(session.project().patterns.last().unwrap().id, created);

    session
        .apply(DomainCommand::SetPatternName {
            pattern: created,
            name: "Renamed".to_owned(),
        })
        .unwrap();
    assert_eq!(session.project().patterns.last().unwrap().name, "Renamed");

    session
        .apply(DomainCommand::DuplicatePattern { source: created })
        .unwrap();
    assert_eq!(session.project().patterns.len(), 7);

    session
        .apply(DomainCommand::DeletePattern { pattern: created })
        .unwrap();
    assert_eq!(session.project().patterns.len(), 6);

    // Pattern 4 is referenced by both songs and must not be deletable.
    match session.apply(DomainCommand::DeletePattern {
        pattern: PatternId(4),
    }) {
        Err(DomainError::InvalidCommand { message }) => {
            assert!(message.contains("referenced"));
        }
        other => panic!("expected a referenced-pattern rejection, got {other:?}"),
    }

    while session.can_undo() {
        session.undo().unwrap();
    }
    assert_eq!(canonical(session.project().clone()), before);
}

#[test]
fn song_section_and_order_commands_are_transactional() {
    let mut session = composer_session();
    let before = canonical(session.project().clone());

    session
        .apply(DomainCommand::CreateSong {
            name: "Third".to_owned(),
        })
        .unwrap();
    let song = session.project().songs.last().expect("new song exists").id;
    assert_eq!(session.project().songs.last().unwrap().name, "Third");
    assert_eq!(session.project().songs.last().unwrap().sections.len(), 1);
    assert_eq!(
        session.project().songs.last().unwrap().sections[0]
            .orders
            .len(),
        1
    );

    session
        .apply(DomainCommand::SetSongName {
            song,
            name: "Renamed Song".to_owned(),
        })
        .unwrap();
    session
        .apply(DomainCommand::CreateSection {
            song,
            name: "Bridge".to_owned(),
        })
        .unwrap();
    let section = session
        .project()
        .songs
        .last()
        .unwrap()
        .sections
        .last()
        .unwrap()
        .id;
    session
        .apply(DomainCommand::SetSectionName {
            song,
            section,
            name: "Renamed Section".to_owned(),
        })
        .unwrap();
    session
        .apply(DomainCommand::CreateOrderRow {
            song,
            section,
            row_count: 16,
        })
        .unwrap();
    session
        .apply(DomainCommand::DeleteOrderRow {
            song,
            section,
            order: 1,
        })
        .unwrap();
    session
        .apply(DomainCommand::DeleteSection { song, section })
        .unwrap();

    // The fixture's first song section is still referenced by loops.
    match session.apply(DomainCommand::DeleteSection {
        song: nes_domain::SongId(2),
        section: nes_domain::SectionId(3),
    }) {
        Err(DomainError::InvalidCommand { message }) => {
            assert!(message.contains("loop"));
        }
        other => panic!("expected a loop-reference rejection, got {other:?}"),
    }

    while session.can_undo() {
        session.undo().unwrap();
    }
    assert_eq!(canonical(session.project().clone()), before);
}

#[test]
fn delete_order_row_rejects_a_loop_target() {
    let mut session = composer_session();
    let revision = session.revision();
    match session.apply(DomainCommand::DeleteOrderRow {
        song: nes_domain::SongId(2),
        section: nes_domain::SectionId(3),
        order: 0,
    }) {
        Err(DomainError::InvalidCommand { message }) => {
            assert!(message.contains("loop"));
        }
        other => panic!("expected a loop-reference rejection, got {other:?}"),
    }
    assert_eq!(session.revision(), revision);
    assert!(!session.can_undo());
}

#[test]
fn duplicate_song_loop_scopes_reject_transaction_without_changing_history() {
    let mut session = composer_session();

    // Keep both undo and redo history populated so rejection proves neither
    // history stack is changed by the failed transaction.
    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(61)),
        })
        .unwrap();
    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(2),
            note: Some(chromatic(62)),
        })
        .unwrap();
    session.undo().unwrap();
    assert!(session.can_undo());
    assert!(session.can_redo());

    let before_project = session.project().clone();
    let before_revision = session.revision();
    let before_undo_len = session.undo_len();
    let before_redo_len = session.redo_len();
    let duplicated_scope = nes_domain::LoopScope::Song;
    let loops = vec![
        nes_domain::LoopPoint {
            scope: duplicated_scope.clone(),
            target: nes_domain::SongPosition {
                section: nes_domain::SectionId(3),
                order: 0,
                row: RowIndex(0),
            },
        },
        nes_domain::LoopPoint {
            scope: duplicated_scope,
            target: nes_domain::SongPosition {
                section: nes_domain::SectionId(3),
                order: 0,
                row: RowIndex(1),
            },
        },
    ];

    let error = match session.apply(DomainCommand::SetSongLoops {
        song: nes_domain::SongId(2),
        loops,
    }) {
        Err(error) => error,
        Ok(_) => panic!("duplicate loop scopes must reject the transaction"),
    };
    match error {
        DomainError::Integrity { report } => assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-LOOP-SCOPE-DUPLICATE"),
            "expected the duplicate-loop-scope integrity diagnostic: {report:?}"
        ),
        other => panic!("expected an integrity rejection, got {other:?}"),
    }

    assert_eq!(session.project(), &before_project);
    assert_eq!(session.revision(), before_revision);
    assert_eq!(session.undo_len(), before_undo_len);
    assert_eq!(session.redo_len(), before_redo_len);
    assert!(session.can_undo());
    assert!(session.can_redo());
}

#[test]
fn sample_import_allocates_a_new_id_and_delete_is_guarded() {
    let mut session = composer_session();
    let mut sample = session.project().samples[0].clone();
    sample.source.path = "imports/kick/source.wav".to_owned();
    for (index, variant) in sample.variants.iter_mut().enumerate() {
        variant.converted.path = format!("imports/kick/{index}.dmc");
    }

    let change = session
        .apply(DomainCommand::ImportSample { sample })
        .unwrap();
    let imported = change
        .changed
        .iter()
        .find_map(|entity| match entity {
            nes_domain::EntityRef::Sample(id) => Some(*id),
            _ => None,
        })
        .expect("imported sample is reported");
    assert_eq!(imported.0, 100);
    assert_eq!(session.project().samples.len(), 2);

    match session.apply(DomainCommand::DeleteSample {
        sample: nes_domain::SampleId(60),
    }) {
        Err(DomainError::InvalidCommand { message }) => {
            assert!(message.contains("referenced"));
        }
        other => panic!("expected a referenced-sample rejection, got {other:?}"),
    }

    session
        .apply(DomainCommand::DeleteSample { sample: imported })
        .unwrap();
    assert_eq!(session.project().samples.len(), 1);
}

#[test]
fn volume_edits_are_undoable() {
    let mut session = composer_session();
    let original = canonical(session.project().clone());
    session
        .apply(DomainCommand::SetVolume {
            pattern: PatternId(4),
            row: RowIndex(3),
            volume: Some(nes_domain::VolumeOperation::Set { value: 7 }),
        })
        .unwrap();
    session.undo().unwrap();
    assert_eq!(canonical(session.project().clone()), original);
}

#[test]
fn triangle_volume_and_out_of_range_volume_are_rejected() {
    let mut session = composer_session();
    match session.apply(DomainCommand::SetVolume {
        pattern: PatternId(6),
        row: RowIndex(3),
        volume: Some(nes_domain::VolumeOperation::Set { value: 7 }),
    }) {
        Err(DomainError::Integrity { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-TRIANGLE-VOLUME")
            );
        }
        other => panic!("expected a triangle-volume rejection, got {other:?}"),
    }

    match session.apply(DomainCommand::SetVolume {
        pattern: PatternId(4),
        row: RowIndex(3),
        volume: Some(nes_domain::VolumeOperation::Set { value: 16 }),
    }) {
        Err(DomainError::Integrity { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-VOLUME-RANGE")
            );
        }
        other => panic!("expected a volume-range rejection, got {other:?}"),
    }
    assert!(!session.can_undo());
}

#[test]
fn effect_registry_errors_reject_transactions() {
    let mut session = composer_session();
    match session.apply(DomainCommand::SetEffect {
        pattern: PatternId(6),
        row: RowIndex(3),
        column: 0,
        effect: Some(EffectEvent {
            column: 0,
            effect: EffectId("volume.set".to_owned()),
            operand: EffectOperand::Byte(1),
        }),
    }) {
        Err(DomainError::Integrity { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-CHANNEL")
            );
        }
        other => panic!("expected an effect-channel rejection, got {other:?}"),
    }
    assert!(!session.can_undo());
}

#[test]
fn no_op_command_does_not_create_history() {
    let mut session = composer_session();
    let revision = session.revision();
    let change = session
        .apply(DomainCommand::SetCompositionMode {
            mode: CompositionMode::Composer,
        })
        .unwrap();
    assert_eq!(change.before_revision, revision);
    assert_eq!(change.after_revision, revision);
    assert!(change.changed.is_empty());
    assert!(!session.can_undo());
}

fn with_profile(profile: nes_domain::DriverProfile) -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(profile);
    provider
}

fn assert_strict_rejects(profile: nes_domain::DriverProfile, rule: &str) {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut session = DomainSession::new(project, with_profile(profile)).unwrap();
    match session.apply(DomainCommand::SetCompositionMode {
        mode: CompositionMode::StrictTarget,
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == rule),
                "expected rule {rule}, got {report:?}"
            );
        }
        other => panic!("expected strict rejection for {rule}, got {other:?}"),
    }
    assert_eq!(session.project().validation.mode, CompositionMode::Composer);
}

#[test]
fn strict_mode_rejects_each_driver_capability_error() {
    let mut unsupported_region = driver_profile();
    unsupported_region.supported_regions.clear();
    unsupported_region
        .supported_regions
        .insert(nes_hardware::Region::Pal);
    assert_strict_rejects(unsupported_region, "DRV-REGION");

    let mut unsupported_channel = driver_profile();
    unsupported_channel
        .supported_channels
        .remove(&nes_hardware::Channel::Dmc);
    assert_strict_rejects(unsupported_channel, "DRV-CHANNEL");

    let mut no_custom_refresh = driver_profile();
    no_custom_refresh.supports_custom_refresh = false;
    assert_strict_rejects(no_custom_refresh, "DRV-TEMPO");

    let mut narrow_range = driver_profile();
    narrow_range.note_range = Some(
        nes_domain::NoteRange::new(MidiNote(60), MidiNote(72)).expect("test note range is ordered"),
    );
    assert_strict_rejects(narrow_range, "DRV-NOTE-RANGE");

    let mut small_patterns = driver_profile();
    small_patterns.limits.max_pattern_rows = 8;
    assert_strict_rejects(small_patterns, "DRV-LIMIT");
}

#[test]
fn order_row_limit_is_a_driver_error() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    let mut profile = driver_profile();
    profile.limits.max_pattern_rows = 16;
    let mut session = DomainSession::new(project, with_profile(profile.clone())).unwrap();
    session
        .apply(DomainCommand::SetCompositionMode {
            mode: CompositionMode::StrictTarget,
        })
        .unwrap();

    let revision = session.revision();
    match session.apply(DomainCommand::SetOrderRowCount {
        song: nes_domain::SongId(2),
        section: nes_domain::SectionId(3),
        order: 0,
        row_count: 32,
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "DRV-LIMIT")
            );
        }
        other => panic!("expected strict order-row rejection, got {other:?}"),
    }
    assert_eq!(
        session.project().songs[0].sections[0].orders[0].row_count,
        16
    );
    assert_eq!(session.revision(), revision);
}

#[test]
fn strict_rejects_out_of_range_pulse_note_atomically() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    let mut session = DomainSession::new(project, provider_without_note_range()).unwrap();
    let before = canonical(session.project().clone());
    let revision = session.revision();
    let undo_len = session.undo_len();
    let redo_len = session.redo_len();

    match session.apply(DomainCommand::SetNote {
        pattern: PatternId(4),
        row: RowIndex(1),
        note: Some(chromatic(0)),
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report.errors().any(|diagnostic| {
                    diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE"
                        && diagnostic.layer == RuleLayer::Hardware
                        && diagnostic.stage == AnalysisStage::StaticHardware
                        && diagnostic.severity == Severity::Error
                }),
                "{report:?}"
            );
        }
        other => panic!("expected a strict hardware rejection, got {other:?}"),
    }

    assert_eq!(canonical(session.project().clone()), before);
    assert_eq!(session.revision(), revision);
    assert_eq!(session.undo_len(), undo_len);
    assert_eq!(session.redo_len(), redo_len);
}

#[test]
fn strict_rejects_out_of_range_triangle_note_atomically() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    let mut session = DomainSession::new(project, provider_without_note_range()).unwrap();
    let before = canonical(session.project().clone());
    let revision = session.revision();

    match session.apply(DomainCommand::SetNote {
        pattern: PatternId(6),
        row: RowIndex(1),
        note: Some(chromatic(0)),
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report.errors().any(|diagnostic| {
                    diagnostic.rule_id.0 == "HW-TRI-TIMER-RANGE"
                        && diagnostic.layer == RuleLayer::Hardware
                }),
                "{report:?}"
            );
        }
        other => panic!("expected a strict hardware rejection, got {other:?}"),
    }

    assert_eq!(canonical(session.project().clone()), before);
    assert_eq!(session.revision(), revision);
}

#[test]
fn strict_accepts_representable_boundary_notes() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    let mut session = DomainSession::new(project, provider_without_note_range()).unwrap();
    let revision = session.revision();

    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(33)),
        })
        .expect("NTSC pulse note 33 is representable");
    assert_eq!(change.after_revision, revision + 1);
    assert!(
        !change
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE")
    );
}

#[test]
fn composer_commits_out_of_range_note_with_hardware_diagnostic() {
    let mut session = composer_session();
    let revision = session.revision();

    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(0)),
        })
        .expect("Composer retains target-unsupported notes");
    assert_eq!(change.after_revision, revision + 1);
    assert!(
        change.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE"
                && diagnostic.severity == Severity::Error
                && diagnostic.layer == RuleLayer::Hardware
        }),
        "{:?}",
        change.diagnostics
    );
}

#[test]
fn composer_to_strict_switch_rejects_existing_out_of_range_note() {
    let mut session = composer_session();
    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(0)),
        })
        .unwrap();
    let revision = session.revision();
    let undo_len = session.undo_len();

    match session.apply(DomainCommand::SetCompositionMode {
        mode: CompositionMode::StrictTarget,
    }) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE")
            );
        }
        other => panic!("expected strict switch rejection, got {other:?}"),
    }
    assert_eq!(session.project().validation.mode, CompositionMode::Composer);
    assert_eq!(session.revision(), revision);
    assert_eq!(session.undo_len(), undo_len);
}

#[test]
fn strict_initial_state_rejects_out_of_range_note() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    project.patterns[0].rows[0].note = Some(chromatic(0));

    match DomainSession::new(project, provider_without_note_range()) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE")
            );
        }
        Err(other) => panic!("expected strict initial-state rejection, got {other:?}"),
        Ok(_) => panic!("expected strict initial-state rejection, got a session"),
    }
}

#[test]
fn composer_initial_state_accepts_out_of_range_note() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    project.patterns[0].rows[0].note = Some(chromatic(0));

    DomainSession::new(project, provider_without_note_range())
        .expect("Composer accepts target-unsupported notes with diagnostics at transaction time");
}

#[test]
fn strict_initial_state_rejects_missing_active_region_dmc_variant() {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::StrictTarget;
    project.samples[0]
        .variants
        .retain(|variant| variant.conversion.region == nes_hardware::Region::Pal);

    match DomainSession::new(project, provider_without_note_range()) {
        Err(DomainError::StrictTarget { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| diagnostic.rule_id.0 == "HW-DMC-REGION-VARIANT")
            );
        }
        Err(other) => panic!("expected a DMC region-variant rejection, got {other:?}"),
        Ok(_) => panic!("expected a DMC region-variant rejection, got a session"),
    }
}

#[test]
fn strict_allows_pulse_low_timer_warning() {
    let mut project = all_entities_project();
    project.hardware.model = nes_domain::BaseApuModel::Rp2a07;
    project.validation.mode = CompositionMode::StrictTarget;
    let mut session = DomainSession::new(project, provider_without_note_range()).unwrap();

    let change = session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(chromatic(127)),
        })
        .expect("a representable low pulse timer is allowed in Strict mode");
    assert!(
        change.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id.0 == "HW-PULSE-LOW-TIMER"
                && diagnostic.severity == Severity::Warning
                && diagnostic.layer == RuleLayer::Hardware
        }),
        "{:?}",
        change.diagnostics
    );
}

proptest! {
    #[test]
    fn applied_note_edits_are_undone_exactly(row in 1u32..16, midi in 0u8..128) {
        let mut session = composer_session();
        let original = canonical(session.project().clone());
        session
            .apply(DomainCommand::SetNote {
                pattern: PatternId(4),
                row: RowIndex(row),
                note: Some(chromatic(midi)),
            })
            .unwrap();
        session.undo().unwrap();
        prop_assert_eq!(canonical(session.project().clone()), original);
    }

    #[test]
    fn applied_effect_edits_are_undone_exactly(row in 0u32..16, column in 0u8..8, value in any::<u16>()) {
        let mut session = composer_session();
        let original = canonical(session.project().clone());
        session
            .apply(DomainCommand::SetEffect {
                pattern: PatternId(4),
                row: RowIndex(row),
                column,
                effect: Some(EffectEvent {
                    column,
                    effect: EffectId("test.effect".to_owned()),
                    operand: EffectOperand::Word(value),
                }),
            })
            .unwrap();
        session.undo().unwrap();
        prop_assert_eq!(canonical(session.project().clone()), original);
    }
}
