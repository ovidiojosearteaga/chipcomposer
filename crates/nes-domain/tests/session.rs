mod common;

use common::{all_entities_project, driver_profile};
use nes_domain::{
    Articulation, CompositionMode, DomainCommand, DomainError, DomainSession, EffectEvent,
    EffectId, EffectOperand, HistoryError, InstrumentChange, InstrumentId, MidiNote, NoteEvent,
    NoteValue, PatternId, Project, ProjectSession, RowIndex, StaticDriverProvider,
};
use proptest::prelude::*;

fn provider() -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(driver_profile());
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
    narrow_range.note_range = Some(nes_domain::NoteRange {
        lowest: MidiNote(60),
        highest: MidiNote(72),
    });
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

proptest! {
    #[test]
    fn applied_note_edits_are_undone_exactly(row in 0u32..16, midi in 0u8..128) {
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
