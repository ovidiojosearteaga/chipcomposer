//! Historical v1 → v2 migration golden evidence.
//!
//! `all_entities_v1.json` is the genuine historical fixture recovered from
//! repository commit `d610a9b`; it is not derived by stripping fields from the
//! current v2 fixture. `all_entities_v1_migrated_v2.json` is the canonical
//! result produced by running the checked-in v1→v2 migration and saving through
//! `ProjectStore`.
//!
//! The historical effect content predates the current provisional effect
//! registry. This test separates schema/migration compatibility (which must
//! pass) from current effect-registry semantic validity (which is documented as
//! a known limitation, not silently normalized).

mod common;

use std::collections::BTreeMap;

use common::fixture_assets;
use nes_domain::driver::StaticDriverProvider;
use nes_domain::{
    CompositionMode, DomainError, DomainSession, EffectRegistry, LoadSource, MemoryProjectStore,
    MigrationReport, Project, ProjectStore, SaveTarget, validate_integrity,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

const HISTORICAL_V1: &str = include_str!("fixtures/all_entities_v1.json");
const MIGRATED_V2: &str = include_str!("fixtures/all_entities_v1_migrated_v2.json");

fn write_entries(entries: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    use std::io::Write;

    let mut rebuilt = Vec::new();
    {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut rebuilt));
        for (name, bytes) in entries {
            writer.start_file(name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    rebuilt
}

fn historical_v1_package() -> Vec<u8> {
    let mut entries = BTreeMap::new();
    entries.insert("project.json".to_owned(), HISTORICAL_V1.as_bytes().to_vec());
    for (path, bytes) in fixture_assets() {
        entries.insert(path, bytes);
    }
    entries.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec_pretty(&serde_json::json!({
            "format": "chipcomposer-project",
            "format_version": 1,
            "minimum_reader_version": 1,
            "created_by": "ChipComposer historical-v1 fixture",
            "project_file": "project.json",
            "extensions": []
        }))
        .unwrap(),
    );
    let checksums = entries
        .iter()
        .filter(|(name, _)| *name != "manifest.json" && *name != "checksums.sha256")
        .map(|(name, bytes)| format!("{}  {}\n", hex::encode(Sha256::digest(bytes)), name))
        .collect::<String>();
    entries.insert("checksums.sha256".to_owned(), checksums.into_bytes());
    write_entries(&entries)
}

fn memory_store() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

#[test]
fn historical_v1_fixture_migrates_to_canonical_v2_and_resaves_deterministically() {
    let mut store = memory_store();
    let loaded = store
        .load(LoadSource::Bytes(historical_v1_package()))
        .expect("genuine historical v1 package must load");
    assert_eq!(
        loaded.migration,
        Some(MigrationReport {
            from_version: 1,
            to_version: 2
        })
    );

    let expected: Project = serde_json::from_str(MIGRATED_V2).expect("migrated v2 golden");
    assert_eq!(loaded.project, expected);
    let mut expected_preservation: Value =
        serde_json::from_str(HISTORICAL_V1).expect("historical v1 JSON");
    for instrument in expected_preservation["instruments"]
        .as_array_mut()
        .expect("historical instruments")
    {
        instrument
            .as_object_mut()
            .expect("historical instrument object")
            .entry("preset_metadata")
            .or_insert(Value::Null);
    }
    let expected_golden: Value = serde_json::from_str(MIGRATED_V2).expect("migrated v2 JSON");
    assert_eq!(
        expected_preservation, expected_golden,
        "the historical information is unchanged except for the v1→v2 metadata field"
    );
    assert_eq!(
        serde_json::to_string_pretty(&loaded.project).unwrap(),
        MIGRATED_V2,
        "the checked-in golden must be the canonical byte-level JSON output"
    );
    assert!(
        validate_integrity(&loaded.project).is_valid(),
        "migration must produce a structurally valid document"
    );

    // Identity, assets, and extension preservation.
    assert_eq!(loaded.project.id.0, 1);
    assert_eq!(loaded.project.next_id, 100);
    assert_eq!(loaded.project.songs.len(), 2);
    assert_eq!(loaded.project.patterns.len(), 5);
    assert_eq!(loaded.project.instruments.len(), 5);
    assert_eq!(loaded.project.samples.len(), 1);
    assert_eq!(
        loaded.project.samples[0].source.path,
        "assets/samples/60/source.wav"
    );
    assert_eq!(
        loaded.project.extensions.get("org.example.project"),
        Some(&serde_json::json!({"v": 1}))
    );

    store
        .save(&loaded.project, SaveTarget::Memory)
        .expect("migrated project must save");
    let first_package = store.package_bytes().unwrap().to_vec();
    let first_hash = store.content_hash().unwrap();

    let reloaded = store
        .load(LoadSource::Bytes(first_package.clone()))
        .expect("canonical v2 package must reload");
    assert!(reloaded.migration.is_none());
    store
        .save(&reloaded.project, SaveTarget::Memory)
        .expect("second save must succeed");
    let second_package = store.package_bytes().unwrap().to_vec();
    let second_hash = store.content_hash().unwrap();

    assert_eq!(first_hash, second_hash);
    assert_eq!(first_package, second_package);
}

#[test]
fn historical_v1_effect_semantics_are_documented_as_limited_not_normalized() {
    let mut store = memory_store();
    let loaded = store
        .load(LoadSource::Bytes(historical_v1_package()))
        .expect("genuine historical v1 package must load");

    assert_eq!(loaded.project.validation.mode, CompositionMode::Composer);
    assert!(
        validate_integrity(&loaded.project).is_valid(),
        "the historical migration result remains structurally valid"
    );

    let effects = EffectRegistry::with_provisional_builtins().validate(&loaded.project);
    assert!(
        !effects.is_valid(),
        "historical effect operands must not be silently normalized"
    );
    assert!(
        effects
            .errors()
            .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-OPERAND"),
        "the documented limitation is the old effect operand encoding: {effects:?}"
    );

    let session_error = match DomainSession::new(loaded.project, StaticDriverProvider::new()) {
        Err(error) => error,
        Ok(_) => panic!(
            "Composer-mode session initialization must report the historical effect operand mismatch"
        ),
    };
    match session_error {
        DomainError::Integrity { report } => assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-OPERAND"),
            "session initialization must reject the historical operand mismatch: {report:?}"
        ),
        other => panic!("expected effect integrity failure, got {other:?}"),
    }
}
