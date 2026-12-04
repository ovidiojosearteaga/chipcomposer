mod common;

use std::collections::BTreeMap;

use common::{
    NTSC_BYTES, PAL_BYTES, SOURCE_BYTES, all_entities_project, driver_profile, effect_registry,
    fixture_assets,
};
use nes_domain::{
    CompositionMode, DmcInstrument, DomainError, DomainSession, InstrumentParameters,
    InstrumentSequences, LoadSource, MemoryPresetStore, PresetError, PresetPackage,
    PresetSampleAsset, PresetSampleReference, PresetStore, Project, ProjectSession, SampleId,
    SaveTarget, StaticDriverProvider, validate_integrity, validate_preset,
};
use nes_hardware::Channel;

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
    }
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
