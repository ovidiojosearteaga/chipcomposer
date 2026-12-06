mod common;

use std::collections::BTreeMap;

use common::{
    NTSC_BYTES, PAL_BYTES, SOURCE_BYTES, all_entities_project, driver_profile, effect_registry,
    fixture_assets, pulse_preset,
};
use nes_domain::{
    CompositionMode, DmcInstrument, DomainError, DomainSession, FilePresetStore,
    InstrumentParameters, InstrumentSequences, LoadSource, MemoryPresetStore, PackageFailureKind,
    PresetError, PresetPackage, PresetSampleAsset, PresetSampleReference, PresetStore, Project,
    ProjectSession, SampleId, SaveTarget, StaticDriverProvider, validate_integrity,
    validate_preset,
};
use nes_hardware::Channel;
use sha2::{Digest, Sha256};

fn provider() -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(driver_profile());
    provider
}

fn session() -> DomainSession {
    let mut project = all_entities_project();
    project.validation.mode = CompositionMode::Composer;
    DomainSession::new(project, provider()).unwrap()
}

fn embedded_sample(project: &Project) -> nes_domain::DmcSample {
    let mut sample = project.samples[0].clone();
    sample.id = SampleId(5);
    sample.source.path = "presets/kick/source.wav".to_owned();
    sample.variants[0].converted.path = "presets/kick/ntsc.dmc".to_owned();
    sample.variants[1].converted.path = "presets/kick/pal.dmc".to_owned();
    sample
}

fn dmc_preset(project: &Project) -> PresetPackage {
    PresetPackage {
        name: "Packaged Kick".to_owned(),
        tags: vec!["percussion".to_owned()],
        channel: Channel::Dmc,
        metadata: nes_domain::PresetMetadata {
            author: "ChipComposer".to_owned(),
            description: "embedded DMC preset".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
        },
        parameters: InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample: SampleId(5),
                looped: false,
                initial_output: Some(32),
            },
        },
        sequences: InstrumentSequences {
            volume: None,
            duty: None,
            arpeggio: None,
            pitch: None,
        },
        sample_assets: vec![PresetSampleAsset::Embedded(embedded_sample(project))],
        extensions: BTreeMap::new(),
    }
}

fn preset_with_extension(value: serde_json::Value) -> PresetPackage {
    let mut preset = dmc_preset(&all_entities_project());
    preset
        .extensions
        .insert("org.example.preset".to_owned(), value);
    preset
}

fn preset_store() -> MemoryPresetStore {
    let mut store = MemoryPresetStore::new();
    store
        .insert_asset("presets/kick/source.wav", SOURCE_BYTES.to_vec())
        .unwrap();
    store
        .insert_asset("presets/kick/ntsc.dmc", NTSC_BYTES.to_vec())
        .unwrap();
    store
        .insert_asset("presets/kick/pal.dmc", PAL_BYTES.to_vec())
        .unwrap();
    store
}

fn file_preset_store() -> FilePresetStore {
    let mut store = FilePresetStore::new();
    store
        .insert_asset("presets/kick/source.wav", SOURCE_BYTES.to_vec())
        .unwrap();
    store
        .insert_asset("presets/kick/ntsc.dmc", NTSC_BYTES.to_vec())
        .unwrap();
    store
        .insert_asset("presets/kick/pal.dmc", PAL_BYTES.to_vec())
        .unwrap();
    store
}

fn read_preset_entries(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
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

fn write_preset_entries(entries: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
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

fn refresh_preset_checksums(entries: &mut BTreeMap<String, Vec<u8>>) {
    let text = entries
        .iter()
        .filter(|(name, _)| *name != "manifest.json" && *name != "checksums.sha256")
        .map(|(name, bytes)| format!("{}  {}\n", hex::encode(Sha256::digest(bytes)), name))
        .collect::<String>();
    entries.insert("checksums.sha256".to_owned(), text.into_bytes());
}

#[test]
fn embedded_preset_round_trips_and_imports_with_sample_remapping() {
    let project = all_entities_project();
    let preset = dmc_preset(&project);
    assert!(validate_preset(&preset).is_valid());

    let mut store = preset_store();
    let receipt = store.save(&preset, SaveTarget::Memory).unwrap();
    assert!(receipt.bytes_written > 0);
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();
    assert_eq!(loaded.preset, preset);
    assert_eq!(
        store.asset("presets/kick/pal.dmc").map(<[u8]>::len),
        Some(PAL_BYTES.len())
    );

    let mut session = session();
    let before = session.project().clone();
    let (change, result) = session
        .import_preset(loaded.preset, &BTreeMap::new())
        .unwrap();
    assert_eq!(result.sample_id_map.len(), 1);
    assert_eq!(result.sample_id_map[0].0, SampleId(5));
    let new_sample = result.sample_id_map[0].1;
    assert_eq!(result.asset_path_map.len(), 3);
    let imported_sample = session.project().samples.last().unwrap();
    assert_eq!(imported_sample.id, new_sample);
    assert_eq!(
        imported_sample.source.path,
        format!("assets/samples/{}/source.wav", new_sample.0)
    );
    assert_eq!(
        imported_sample.variants[0].converted.path,
        format!("assets/samples/{}/ntsc.dmc", new_sample.0)
    );
    assert_eq!(
        imported_sample.variants[1].converted.path,
        format!("assets/samples/{}/pal.dmc", new_sample.0)
    );
    assert!(
        change
            .changed
            .contains(&nes_domain::EntityRef::Sample(new_sample))
    );
    let imported = session
        .project()
        .instruments
        .iter()
        .find(|instrument| instrument.id == result.instrument)
        .unwrap();
    assert_eq!(
        imported.preset_metadata.as_ref().unwrap().description,
        "embedded DMC preset"
    );
    match &imported.parameters {
        InstrumentParameters::Dmc { instrument } => {
            assert_eq!(instrument.sample, new_sample);
        }
        other => panic!("expected a DMC instrument, got {other:?}"),
    }
    assert!(validate_integrity(session.project()).is_valid());

    session.undo().unwrap();
    assert_eq!(
        session
            .project()
            .instruments
            .iter()
            .filter(|instrument| instrument.id == result.instrument)
            .count(),
        0
    );
    assert_eq!(session.project().samples.len(), 1);
    assert_eq!(
        session.project().instruments.len(),
        before.instruments.len()
    );
}

#[test]
fn unresolved_preset_requires_and_uses_an_explicit_mapping() {
    let project = all_entities_project();
    let mut preset = dmc_preset(&project);
    preset.sample_assets = vec![PresetSampleAsset::Unresolved(PresetSampleReference {
        preset_local_id: SampleId(5),
        name: "Kick".to_owned(),
        source_sha256: None,
        converted_sha256: None,
    })];
    assert!(validate_preset(&preset).is_valid());

    let mut session = session();
    match session.import_preset(preset.clone(), &BTreeMap::new()) {
        Err(DomainError::Preset(PresetError::UnresolvedSample {
            preset_local_id, ..
        })) => {
            assert_eq!(preset_local_id, SampleId(5));
        }
        other => panic!("expected an unresolved preset error, got {other:?}"),
    }

    let mapping = BTreeMap::from([(SampleId(5), SampleId(60))]);
    let (_, result) = session.import_preset(preset, &mapping).unwrap();
    assert_eq!(result.sample_id_map, vec![(SampleId(5), SampleId(60))]);
    let imported = session
        .project()
        .instruments
        .iter()
        .find(|instrument| instrument.id == result.instrument)
        .unwrap();
    match &imported.parameters {
        InstrumentParameters::Dmc { instrument } => {
            assert_eq!(instrument.sample, SampleId(60));
        }
        other => panic!("expected a DMC instrument, got {other:?}"),
    }
}

#[test]
fn colliding_preset_asset_paths_are_remapped() {
    let project = all_entities_project();
    let mut preset = dmc_preset(&project);
    if let PresetSampleAsset::Embedded(sample) = &mut preset.sample_assets[0] {
        sample.source.path = project.samples[0].source.path.clone();
        for (index, variant) in sample.variants.iter_mut().enumerate() {
            variant.converted.path = project.samples[0].variants[index].converted.path.clone();
        }
    }

    let mut store = MemoryPresetStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();

    let mut session = session();
    let (_, result) = session
        .import_preset(loaded.preset, &BTreeMap::new())
        .unwrap();
    let new_sample = result.sample_id_map[0].1;
    let imported = session.project().samples.last().unwrap();
    assert_eq!(imported.id, new_sample);
    assert_eq!(
        imported.source.path,
        format!("assets/samples/{}/source.wav", new_sample.0)
    );
    assert_eq!(
        imported.variants[0].converted.path,
        format!("assets/samples/{}/ntsc.dmc", new_sample.0)
    );
    assert!(
        result
            .asset_path_map
            .iter()
            .any(|(old, _)| old == "assets/samples/60/source.wav")
    );
    assert!(validate_integrity(session.project()).is_valid());
}

#[test]
fn preset_validation_and_effect_fixture_remain_consistent() {
    let project = all_entities_project();
    assert!(effect_registry().validate(&project).is_valid());
}

#[test]
fn preset_package_errors_expose_a_typed_failure_kind() {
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

    match MemoryPresetStore::new().load(LoadSource::Bytes(bytes)) {
        Err(PresetError::Package(failure)) => {
            assert_eq!(failure.kind(), PackageFailureKind::SymlinkEntry);
            assert_eq!(failure.path(), Some("link.bin"));
        }
        other => panic!("expected a typed preset package failure, got {other:?}"),
    }
}

#[test]
fn preset_extensions_survive_round_trip_without_changing_instrument_document() {
    let mut preset = dmc_preset(&all_entities_project());
    preset.extensions.insert(
        "org.example.preset".to_owned(),
        serde_json::json!({"x": 1, "nested": ["a", "b"]}),
    );

    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package.clone())).unwrap();
    assert_eq!(loaded.preset, preset);
    assert_eq!(
        loaded.preset.extensions.get("org.example.preset"),
        Some(&serde_json::json!({"x": 1, "nested": ["a", "b"]}))
    );

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut instrument_json = String::new();
    {
        use std::io::Read;
        archive
            .by_name("instrument.json")
            .unwrap()
            .read_to_string(&mut instrument_json)
            .unwrap();
    }
    assert!(
        !instrument_json.contains("\"extensions\""),
        "preset document schema must not change; extensions live in extensions.json"
    );
    assert!(archive.by_name("extensions.json").is_ok());
}

#[test]
fn preset_extension_manifest_names_must_match_the_entry() {
    let preset = preset_with_extension(serde_json::json!({"x": 1}));
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_preset_entries(&package);

    let mut manifest: serde_json::Value =
        serde_json::from_slice(entries.get("manifest.json").unwrap()).unwrap();
    manifest["extensions"] = serde_json::json!(["org.example.other"]);
    entries.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    );
    let mismatched = write_preset_entries(&entries);
    match store.load(LoadSource::Bytes(mismatched)) {
        Err(PresetError::ExtensionManifestMismatch {
            missing,
            unexpected,
            ..
        }) => {
            assert_eq!(missing, vec!["org.example.other".to_owned()]);
            assert_eq!(unexpected, vec!["org.example.preset".to_owned()]);
        }
        other => panic!("expected manifest/entry mismatch, got {other:?}"),
    }
}

#[test]
fn preset_manifest_names_require_an_extension_entry() {
    let preset = preset_with_extension(serde_json::json!({"x": 1}));
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_preset_entries(&package);
    entries.remove("extensions.json");
    refresh_preset_checksums(&mut entries);
    let missing_entry = write_preset_entries(&entries);

    match store.load(LoadSource::Bytes(missing_entry)) {
        Err(PresetError::MissingEntry { path }) => assert_eq!(path, "extensions.json"),
        other => panic!("expected a missing extension entry, got {other:?}"),
    }
}

#[test]
fn preset_extension_entry_without_manifest_names_is_rejected() {
    let preset = preset_with_extension(serde_json::json!({"x": 1}));
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_preset_entries(&package);

    let mut manifest: serde_json::Value =
        serde_json::from_slice(entries.get("manifest.json").unwrap()).unwrap();
    manifest["extensions"] = serde_json::json!([]);
    entries.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    );
    let unlisted = write_preset_entries(&entries);

    match store.load(LoadSource::Bytes(unlisted)) {
        Err(PresetError::ExtensionManifestMismatch {
            missing,
            unexpected,
        }) => {
            assert!(missing.is_empty());
            assert_eq!(unexpected, vec!["org.example.preset".to_owned()]);
        }
        other => panic!("expected an unlisted extension mismatch, got {other:?}"),
    }
}

#[test]
fn tampered_extension_payload_fails_checksum_verification() {
    let preset = preset_with_extension(serde_json::json!({"x": 1}));
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let mut entries = read_preset_entries(&package);
    entries.insert(
        "extensions.json".to_owned(),
        serde_json::to_vec_pretty(&serde_json::json!({"x": 2})).unwrap(),
    );
    let tampered = write_preset_entries(&entries);

    match store.load(LoadSource::Bytes(tampered)) {
        Err(PresetError::ChecksumMismatch { path }) => assert_eq!(path, "extensions.json"),
        other => panic!("expected an extension checksum failure, got {other:?}"),
    }
}

#[test]
fn extension_content_changes_the_semantic_content_hash_and_resaves_deterministically() {
    let first = preset_with_extension(serde_json::json!({"x": 1}));
    let second = preset_with_extension(serde_json::json!({"x": 2}));

    let mut store = preset_store();
    let first_receipt = store.save(&first, SaveTarget::Memory).unwrap();
    let first_package = store.package_bytes().unwrap().to_vec();

    let second_receipt = store.save(&second, SaveTarget::Memory).unwrap();
    assert_ne!(first_receipt.content_hash, second_receipt.content_hash);

    let loaded = store.load(LoadSource::Bytes(first_package)).unwrap();
    let resaved = store.save(&loaded.preset, SaveTarget::Memory).unwrap();
    assert_eq!(resaved.content_hash, first_receipt.content_hash);
}

#[test]
fn empty_extensions_omit_the_entry_and_manifest_names() {
    let preset = dmc_preset(&all_entities_project());
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let entries = read_preset_entries(&package);
    assert!(!entries.contains_key("extensions.json"));
    let manifest: serde_json::Value =
        serde_json::from_slice(entries.get("manifest.json").unwrap()).unwrap();
    assert_eq!(manifest["extensions"], serde_json::json!([]));
}

#[test]
fn preset_import_preserves_extensions_in_the_package_only() {
    let mut preset = pulse_preset();
    preset
        .extensions
        .insert("org.example.preset".to_owned(), serde_json::json!({"x": 1}));
    let mut store = preset_store();
    store.save(&preset, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();

    let mut session = session();
    let (_, result) = session
        .import_preset(loaded.preset, &BTreeMap::new())
        .unwrap();
    let imported = session
        .project()
        .instruments
        .iter()
        .find(|instrument| instrument.id == result.instrument)
        .unwrap();
    assert!(
        imported.extensions.is_empty(),
        "preset package extensions are preserved in the package, not silently merged into project instrument data"
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "PRESET-EXTENSIONS-NOT-IMPORTED"),
        "unimported preset extensions must be reported explicitly"
    );
}

#[cfg(unix)]
#[test]
fn file_preset_write_failure_preserves_the_previous_target() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let project = all_entities_project();
    let preset = dmc_preset(&project);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("kick.chipinst");
    let mut store = file_preset_store();
    store.save_file(&preset, &path).unwrap();
    let original = store.load_file(&path).unwrap();

    if std::fs::metadata(directory.path()).unwrap().uid() == 0 {
        eprintln!("skipping write-failure assertion because the test runs as root");
        return;
    }

    let original_permissions = std::fs::metadata(directory.path()).unwrap().permissions();
    let mut read_only = original_permissions.clone();
    read_only.set_mode(0o555);
    std::fs::set_permissions(directory.path(), read_only).unwrap();
    let result = store.save_file(&preset, &path);
    std::fs::set_permissions(directory.path(), original_permissions).unwrap();

    assert!(
        result.is_err(),
        "write into a read-only directory must fail"
    );
    let still_valid = store.load_file(&path).unwrap();
    assert_eq!(still_valid.preset, original.preset);
}

#[test]
fn file_preset_store_round_trips_metadata_and_assets() {
    let project = all_entities_project();
    let mut preset = dmc_preset(&project);
    preset.extensions.insert(
        "org.example.file-preset".to_owned(),
        serde_json::json!({"origin": "file-store", "flags": [1, 2]}),
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("kick.chipinst");

    let mut store = file_preset_store();
    let receipt = store.save_file(&preset, &path).unwrap();
    assert!(path.is_file());
    assert!(receipt.bytes_written > 0);

    let loaded = store.load_file(&path).unwrap();
    assert_eq!(loaded.preset, preset);
    assert_eq!(
        loaded.preset.metadata.description, "embedded DMC preset",
        "preset metadata survives the file-backed path"
    );
    assert_eq!(
        loaded.preset.extensions.get("org.example.file-preset"),
        preset.extensions.get("org.example.file-preset"),
        "preset extensions survive the supported file package/store round-trip"
    );
    assert_eq!(
        store.asset("presets/kick/pal.dmc").map(<[u8]>::len),
        Some(PAL_BYTES.len()),
        "embedded assets survive the file-backed path"
    );
}

#[test]
fn failed_file_preset_save_preserves_the_previous_target() {
    let project = all_entities_project();
    let preset = dmc_preset(&project);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("kick.chipinst");

    let mut store = file_preset_store();
    store.save_file(&preset, &path).unwrap();
    let original = store.load_file(&path).unwrap();

    let mut invalid = preset.clone();
    invalid.channel = Channel::Noise;
    assert!(matches!(
        store.save_file(&invalid, &path),
        Err(PresetError::InvalidPreset { .. })
    ));

    let still_valid = store.load_file(&path).unwrap();
    assert_eq!(still_valid.preset, original.preset);
    assert_eq!(
        still_valid.preset.metadata.description, "embedded DMC preset",
        "a rejected save must not replace the previous preset file"
    );
}
