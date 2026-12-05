//! External-consumer-style test: only public `nes_domain` APIs are used.

mod common;

use common::{all_entities_project, driver_profile, fixture_assets};
use nes_domain::{
    CompositionMode, DomainCommand, DomainSession, EffectEvent, EffectId, EffectOperand,
    InstrumentChange, InstrumentId, LoadSource, MemoryProjectStore, NoteEvent, NoteValue,
    PatternId, PresetImportSession, Project, ProjectSession, ProjectSessionHistory, ProjectStore,
    RowIndex, SaveTarget, StaticDriverProvider, validate_project,
};

fn project() -> Project {
    all_entities_project()
}

fn store_with_assets() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

fn provider() -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(driver_profile());
    provider
}

fn canonical(mut project: Project) -> Project {
    project.metadata.revision = 0;
    project
}

#[test]
fn consumer_can_load_edit_save_reload_and_undo_through_public_apis() {
    let original = project();
    assert!(validate_project(&original, &driver_profile()).is_valid());

    let mut store = store_with_assets();
    store.save(&original, SaveTarget::Memory).unwrap();
    let loaded = store
        .load(LoadSource::Bytes(store.package_bytes().unwrap().to_vec()))
        .unwrap();

    let mut session = DomainSession::new(loaded.project, provider()).unwrap();

    session
        .apply(DomainCommand::Batch {
            label: "consumer edits".to_owned(),
            commands: vec![
                DomainCommand::SetNote {
                    pattern: PatternId(4),
                    row: RowIndex(1),
                    note: Some(NoteEvent {
                        value: NoteValue::Chromatic {
                            midi: nes_domain::MidiNote(76),
                        },
                        articulation: nes_domain::Articulation::Normal,
                    }),
                },
                DomainCommand::SetEffect {
                    pattern: PatternId(4),
                    row: RowIndex(1),
                    column: 0,
                    effect: Some(EffectEvent {
                        column: 0,
                        effect: EffectId("pitch.slide_up".to_owned()),
                        operand: EffectOperand::Byte(3),
                    }),
                },
                DomainCommand::UpdateInstrument {
                    instrument: InstrumentId(40),
                    change: InstrumentChange::Name("Consumer Lead".to_owned()),
                },
            ],
        })
        .unwrap();

    let edited = session.project().clone();
    assert!(session.can_undo());

    store.save(&edited, SaveTarget::Memory).unwrap();
    let reloaded = store
        .load(LoadSource::Bytes(store.package_bytes().unwrap().to_vec()))
        .unwrap();

    assert_eq!(reloaded.project.validation.mode, CompositionMode::Composer);
    assert_eq!(reloaded.project.instruments[0].name, "Consumer Lead");
    assert_eq!(
        reloaded.project.patterns[0]
            .rows
            .iter()
            .find(|row| row.row == RowIndex(1))
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        NoteValue::Chromatic {
            midi: nes_domain::MidiNote(76)
        }
    );
    assert!(validate_project(&reloaded.project, &driver_profile()).is_valid());

    session.undo().unwrap();
    assert_eq!(
        canonical(session.project().clone()),
        canonical(original.clone())
    );

    store.save(session.project(), SaveTarget::Memory).unwrap();
    let undone = store
        .load(LoadSource::Bytes(store.package_bytes().unwrap().to_vec()))
        .unwrap();
    assert_eq!(canonical(undone.project), canonical(original));
}

#[test]
fn project_read_accessors_expose_the_canonical_graph() {
    let project = project();
    assert_eq!(project.id().0, 1);
    assert_eq!(project.metadata().title, "All Entities");
    assert_eq!(project.hardware().model, nes_domain::BaseApuModel::Rp2a03);
    assert_eq!(project.songs().len(), 2);
    assert_eq!(project.patterns().len(), 5);
    assert_eq!(project.instruments().len(), 5);
    assert_eq!(project.samples().len(), 1);
    assert_eq!(project.export().driver.id, "test-driver");
    assert_eq!(project.validation().mode, CompositionMode::Composer);
    assert_eq!(project.extensions().len(), 1);
    assert_eq!(project.next_id(), 100);
}

#[test]
fn diagnostic_envelope_version_is_explicit() {
    assert_eq!(nes_domain::DIAGNOSTIC_SCHEMA_VERSION, 1);
    assert_eq!(
        nes_domain::Diagnostic::SCHEMA_VERSION,
        nes_domain::DIAGNOSTIC_SCHEMA_VERSION
    );
    let report = nes_domain::validate_integrity(&project());
    assert!(report.is_valid());
    assert_eq!(nes_domain::Diagnostic::SCHEMA_VERSION, 1);
}

#[test]
fn optional_session_capabilities_are_available_through_extension_traits() {
    let mut session = DomainSession::new(project(), provider()).unwrap();
    assert!(!ProjectSessionHistory::can_undo(&session));
    assert!(!ProjectSessionHistory::can_redo(&session));

    session
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(1),
            note: Some(NoteEvent {
                value: NoteValue::Chromatic {
                    midi: nes_domain::MidiNote(72),
                },
                articulation: nes_domain::Articulation::Normal,
            }),
        })
        .unwrap();
    assert!(ProjectSessionHistory::can_undo(&session));
    assert_eq!(session.undo_len(), 1);

    let _: &dyn PresetImportSession = &session;
}
