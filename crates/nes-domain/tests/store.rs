mod common;

use std::collections::BTreeMap;

use common::{PAL_BYTES, all_entities_project, fixture_assets};
use nes_domain::{
    FileProjectStore, LoadSource, MemoryProjectStore, MigrationError, ProjectLoadError,
    ProjectStore, SaveTarget,
};

fn memory_store() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

fn file_store() -> FileProjectStore {
    let mut store = FileProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

fn rewrite_entries(package: &[u8], replacements: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    use std::io::{Read, Write};

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut rebuilt = Vec::new();
    {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut rebuilt));
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if let Some(replacement) = replacements.get(&name) {
                bytes = replacement.clone();
            }
            writer.start_file(name, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    rebuilt
}

#[test]
fn memory_store_saves_and_loads_a_complete_package() {
    let project = all_entities_project();
    let mut store = memory_store();
    let receipt = store.save(&project, SaveTarget::Memory).unwrap();
    assert!(receipt.bytes_written > 0);
    assert_eq!(store.content_hash(), Some(receipt.content_hash));

    let package = store
        .package_bytes()
        .expect("memory save retains bytes")
        .to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();
    assert_eq!(loaded.project, project);
    assert!(loaded.migration.is_none());
    assert_eq!(
        loaded.project.samples[0].variants.len(),
        2,
        "source and converted assets remain loadable"
    );
}

#[test]
fn file_store_saves_atomically_and_loads_from_disk() {
    let project = all_entities_project();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("all-entities.chipcomposer");
    let mut store = file_store();

    let receipt = store.save_file(&project, &path).unwrap();
    assert!(path.is_file());
    assert!(receipt.bytes_written > 0);

    let loaded = store.load_file(&path).unwrap();
    assert_eq!(loaded.project, project);
    assert!(loaded.migration.is_none());
}

#[test]
fn memory_save_target_is_available_on_the_file_store_too() {
    let project = all_entities_project();
    let mut store = file_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().expect("cache available").to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();
    assert_eq!(loaded.project, project);
}

#[test]
fn failed_load_does_not_replace_previous_assets() {
    let project = all_entities_project();
    let mut store = memory_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    store.load(LoadSource::Bytes(package.clone())).unwrap();
    assert_eq!(
        store.asset("assets/samples/60/pal.dmc"),
        Some(&PAL_BYTES[..])
    );

    let tampered = rewrite_entries(
        &package,
        &BTreeMap::from([(
            "assets/samples/60/pal.dmc".to_owned(),
            vec![0x00; PAL_BYTES.len()],
        )]),
    );
    assert!(matches!(
        store.load(LoadSource::Bytes(tampered)),
        Err(ProjectLoadError::ChecksumMismatch { .. })
    ));
    assert_eq!(
        store.asset("assets/samples/60/pal.dmc"),
        Some(&PAL_BYTES[..]),
        "a failed load must leave the previous asset cache intact"
    );
}

#[test]
fn unsupported_migration_version_is_a_typed_load_error() {
    let project = all_entities_project();
    let mut store = memory_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();

    let manifest = serde_json::json!({
        "format": "chipcomposer-project",
        "format_version": 0,
        "minimum_reader_version": 0,
        "created_by": "ChipComposer test",
        "project_file": "project.json",
        "extensions": []
    });
    let rewritten = rewrite_entries(
        &package,
        &BTreeMap::from([(
            "manifest.json".to_owned(),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )]),
    );

    match store.load(LoadSource::Bytes(rewritten)) {
        Err(ProjectLoadError::Migration(MigrationError::MissingStep { from_version })) => {
            assert_eq!(from_version, 0);
        }
        other => panic!("expected a typed migration error, got {other:?}"),
    }
}

#[test]
fn invalid_project_is_not_saved() {
    let mut project = all_entities_project();
    project.songs.clear();
    let mut store = memory_store();
    match store.save(&project, SaveTarget::Memory) {
        Err(nes_domain::ProjectSaveError::InvalidProject { report }) => {
            assert!(!report.is_valid());
        }
        other => panic!("expected an invalid project, got {other:?}"),
    }
    assert!(store.package_bytes().is_none());
}
