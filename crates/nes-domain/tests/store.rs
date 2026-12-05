mod common;

use std::collections::BTreeMap;

use common::{PAL_BYTES, all_entities_project, fixture_assets};
use nes_domain::{
    FileProjectStore, LoadSource, MemoryProjectStore, MigrationError, MigrationReport,
    ProjectLoadError, ProjectStore, SaveTarget,
};
use sha2::{Digest, Sha256};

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
    let mut entries = read_entries(package);
    for (name, bytes) in replacements {
        entries.insert(name.clone(), bytes.clone());
    }
    write_entries(&entries)
}

fn read_entries(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
    use std::io::Read;

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut entries = BTreeMap::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        entries.insert(name, bytes);
    }
    entries
}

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

fn refresh_checksums(entries: &mut BTreeMap<String, Vec<u8>>) {
    let text = entries
        .iter()
        .filter(|(name, _)| *name != "manifest.json" && *name != "checksums.sha256")
        .map(|(name, bytes)| format!("{}  {}\n", hex::encode(Sha256::digest(bytes)), name))
        .collect::<String>();
    entries.insert("checksums.sha256".to_owned(), text.into_bytes());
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

#[test]
fn legacy_v1_package_migrates_to_current_format() {
    let project = all_entities_project();
    let mut store = memory_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_entries(&package);

    let mut document: serde_json::Value =
        serde_json::from_slice(entries.get("project.json").unwrap()).unwrap();
    for instrument in document["instruments"].as_array_mut().unwrap() {
        instrument
            .as_object_mut()
            .unwrap()
            .remove("preset_metadata");
    }
    entries.insert(
        "project.json".to_owned(),
        serde_json::to_vec_pretty(&document).unwrap(),
    );

    let mut manifest: serde_json::Value =
        serde_json::from_slice(entries.get("manifest.json").unwrap()).unwrap();
    manifest["format_version"] = serde_json::json!(1);
    manifest["minimum_reader_version"] = serde_json::json!(1);
    entries.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    );
    refresh_checksums(&mut entries);
    let legacy_package = write_entries(&entries);

    let loaded = store.load(LoadSource::Bytes(legacy_package)).unwrap();
    assert_eq!(
        loaded.migration,
        Some(MigrationReport {
            from_version: 1,
            to_version: 2
        })
    );
    assert!(
        loaded
            .project
            .instruments
            .iter()
            .all(|instrument| instrument.preset_metadata.is_none())
    );

    store.save(&loaded.project, SaveTarget::Memory).unwrap();
    let migrated_package = store.package_bytes().unwrap().to_vec();
    let reloaded = store.load(LoadSource::Bytes(migrated_package)).unwrap();
    assert!(reloaded.migration.is_none());
    assert_eq!(reloaded.project, loaded.project);
}

#[test]
fn symlink_package_entries_are_rejected() {
    let mut bytes = Vec::new();
    {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        writer
            .add_symlink("link.bin", "target.bin", options)
            .unwrap();
        writer.finish().unwrap();
    }

    match MemoryProjectStore::new().load(LoadSource::Bytes(bytes)) {
        Err(ProjectLoadError::SymlinkEntry { path }) => assert_eq!(path, "link.bin"),
        other => panic!("expected a symlink-entry rejection, got {other:?}"),
    }
}

#[test]
fn interrupted_save_does_not_replace_the_previous_target() {
    let project = all_entities_project();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.chipcomposer");
    let mut store = file_store();
    store.save_file(&project, &path).unwrap();

    // A stale temporary file is inert; loading uses only the published target.
    std::fs::write(
        directory.path().join(".project.chipcomposer.tmp"),
        b"partial",
    )
    .unwrap();
    let loaded = store.load_file(&path).unwrap();
    assert_eq!(loaded.project, project);

    let mut invalid = project.clone();
    invalid.songs.clear();
    assert!(store.save_file(&invalid, &path).is_err());
    let still_valid = store.load_file(&path).unwrap();
    assert_eq!(still_valid.project, project);
}

#[test]
fn deeply_nested_json_is_rejected_on_save_and_load() {
    let mut project = all_entities_project();
    let mut deep = serde_json::json!(0);
    for _ in 0..=80 {
        deep = serde_json::json!([deep]);
    }
    project
        .extensions
        .insert("org.example.deep".to_owned(), deep.clone());

    let mut store = memory_store();
    match store.save(&project, SaveTarget::Memory) {
        Err(nes_domain::ProjectSaveError::Package(failure)) => {
            assert_eq!(
                failure.kind(),
                nes_domain::PackageFailureKind::JsonDepthExceeded
            );
            assert_eq!(failure.limit(), Some(64));
            assert!(!failure.message().is_empty());
        }
        other => panic!("expected a save-side JSON limit, got {other:?}"),
    }

    let valid = all_entities_project();
    store.save(&valid, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_entries(&package);
    let mut value: serde_json::Value =
        serde_json::from_slice(entries.get("project.json").unwrap()).unwrap();
    value["extensions"]["org.example.deep"] = deep;
    entries.insert(
        "project.json".to_owned(),
        serde_json::to_vec_pretty(&value).unwrap(),
    );
    refresh_checksums(&mut entries);
    let malicious = write_entries(&entries);
    match store.load(LoadSource::Bytes(malicious)) {
        Err(ProjectLoadError::Package(failure)) => {
            assert_eq!(
                failure.kind(),
                nes_domain::PackageFailureKind::JsonDepthExceeded
            );
            assert_eq!(failure.limit(), Some(64));
        }
        other => panic!("expected a load-side JSON limit, got {other:?}"),
    }
}
