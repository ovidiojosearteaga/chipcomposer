#![allow(dead_code)]

pub mod fixture;
pub mod m4_fixtures;

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui::{Event, Key, Modifiers};
use nes_domain::{FileProjectStore, MemoryProjectStore, Project, ProjectStore, SaveTarget};
use sha2::{Digest, Sha256};

use self::fixture::FixtureAssetSet;

pub fn write_package(path: &Path, project: &Project, assets: &FixtureAssetSet) {
    let mut store = FileProjectStore::new();
    for (asset_path, bytes) in assets.assets() {
        store.insert_asset(asset_path, bytes).unwrap();
    }
    store.save_file(project, path).unwrap();
}

pub fn key_event(key: Key, modifiers: Modifiers, physical: Option<Key>) -> Event {
    Event::Key {
        key,
        physical_key: physical,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

pub fn text_event(text: &str) -> Event {
    Event::Text(text.to_owned())
}

pub fn pattern_row(project: &Project, pattern: u32, row: u32) -> Option<&nes_domain::PatternRow> {
    project
        .patterns
        .iter()
        .find(|candidate| candidate.id.0 == pattern)
        .and_then(|pattern| {
            pattern
                .rows
                .binary_search_by_key(&row, |candidate| candidate.row.0)
                .ok()
                .map(|index| &pattern.rows[index])
        })
}

pub fn asset_hashes(editor: &chipcomposer_gui::EditorState) -> BTreeMap<String, String> {
    editor
        .active_asset_snapshot()
        .into_iter()
        .map(|(path, bytes)| (path, hex::encode(Sha256::digest(bytes))))
        .collect()
}

pub fn write_historical_v1_package(path: &Path, project: &Project, assets: &FixtureAssetSet) {
    let mut store = MemoryProjectStore::new();
    for (asset_path, bytes) in assets.assets() {
        store.insert_asset(asset_path, bytes).unwrap();
    }
    store.save(project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_entries(&package);

    let project_bytes = entries.get("project.json").unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(project_bytes).unwrap();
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

    let manifest_bytes = entries.get("manifest.json").unwrap();
    let mut manifest: serde_json::Value = serde_json::from_slice(manifest_bytes).unwrap();
    manifest["format_version"] = serde_json::json!(1);
    manifest["minimum_reader_version"] = serde_json::json!(1);
    entries.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    );
    refresh_checksums(&mut entries);
    std::fs::write(path, write_entries(&entries)).unwrap();
}

pub fn read_entries(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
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

pub fn write_entries(entries: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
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

pub fn refresh_checksums(entries: &mut BTreeMap<String, Vec<u8>>) {
    let text = entries
        .iter()
        .filter(|(name, _)| *name != "manifest.json" && *name != "checksums.sha256")
        .map(|(name, bytes)| format!("{}  {}\n", hex::encode(Sha256::digest(bytes)), name))
        .collect::<String>();
    entries.insert("checksums.sha256".to_owned(), text.into_bytes());
}
