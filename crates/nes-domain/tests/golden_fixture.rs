mod common;

use common::{all_entities_project, driver_profile, effect_registry, fixture_assets};
use nes_domain::{
    LoadSource, MemoryProjectStore, ProjectStore, SaveTarget, validate_integrity, validate_project,
};

const FIXTURE: &str = include_str!("fixtures/all_entities_v2.json");

fn store_with_assets() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

#[test]
fn golden_fixture_matches_the_builder() {
    let expected = format!(
        "{}\n",
        serde_json::to_string_pretty(&all_entities_project()).unwrap()
    );
    assert_eq!(
        FIXTURE, expected,
        "the checked-in golden fixture must be regenerated when the canonical schema changes"
    );
}

#[test]
fn golden_fixture_is_structurally_valid() {
    let project: nes_domain::Project = serde_json::from_str(FIXTURE).unwrap();
    let integrity = validate_integrity(&project);
    assert!(integrity.is_valid(), "{integrity:?}");

    let target = validate_project(&project, &driver_profile());
    assert!(target.is_valid(), "{target:?}");

    let registry = effect_registry();
    let effects = registry.validate(&project);
    assert!(effects.is_valid(), "{effects:?}");
    assert!(effects.diagnostics.is_empty(), "{effects:?}");
}

#[test]
fn golden_fixture_round_trips_through_the_store() {
    let project: nes_domain::Project = serde_json::from_str(FIXTURE).unwrap();
    let mut store = store_with_assets();

    let receipt = store.save(&project, SaveTarget::Memory).unwrap();
    assert!(receipt.bytes_written > 0);
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();

    assert_eq!(loaded.project, project);
    assert!(loaded.migration.is_none());
    assert_eq!(
        store.asset("assets/samples/60/pal.dmc").map(<[u8]>::len),
        Some(common::PAL_BYTES.len())
    );
}

#[test]
fn golden_fixture_round_trips_byte_identically() {
    let project: nes_domain::Project = serde_json::from_str(FIXTURE).unwrap();
    let mut store = store_with_assets();
    let first = store.save(&project, SaveTarget::Memory).unwrap();
    let first_package = store.package_bytes().unwrap().to_vec();

    let loaded = store
        .load(LoadSource::Bytes(first_package.clone()))
        .unwrap();
    let second = store.save(&loaded.project, SaveTarget::Memory).unwrap();
    let second_package = store.package_bytes().unwrap().to_vec();

    assert_eq!(first.content_hash, second.content_hash);
    assert_eq!(first_package, second_package);
}

#[test]
#[ignore = "run explicitly to regenerate the checked-in golden fixture"]
fn regenerate_golden_fixture() {
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&all_entities_project()).unwrap()
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("all_entities_v2.json");
    std::fs::write(path, text).unwrap();
}
