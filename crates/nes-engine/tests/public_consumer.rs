//! External-consumer-style headless composition workflow using public APIs only.

use std::collections::BTreeMap;

use nes_domain::{
    LoadSource, MemoryProjectStore, Project, ProjectStore, SaveTarget, SongId, validate_integrity,
};
use nes_engine::{
    CompilationRequest, CompileOptions, RenderRequest, RenderingMode, compile_song, render_offline,
};

const PROJECT: &str = include_str!("../../nes-domain/tests/fixtures/all_entities_v2.json");

fn assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
        ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
        ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
    ])
}

fn make_store() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

fn project() -> Project {
    let mut project: Project = serde_json::from_str(PROJECT).unwrap();
    for pattern in &mut project.patterns {
        for row in &mut pattern.rows {
            row.effects.retain(|effect| {
                matches!(
                    effect.effect.0.as_str(),
                    "pitch.slide_up" | "pitch.slide_down" | "pitch.bend" | "volume.set"
                )
            });
        }
    }
    project
}

#[test]
fn consumer_builds_validates_renders_saves_and_reloads_a_song() {
    let project = project();
    assert!(validate_integrity(&project).is_valid());

    let mut store = make_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();
    assert_eq!(loaded.project, project);

    let compiled = compile_song(
        &loaded.project,
        CompilationRequest {
            song: SongId(2),
            options: CompileOptions::default(),
        },
        &assets(),
    )
    .unwrap();
    let rendered = render_offline(
        compiled.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 2048,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )
    .unwrap();
    assert!(!rendered.pcm.is_empty());
    assert!(rendered.pcm.iter().any(|sample| *sample != 0));

    let mut second = make_store();
    second.save(&loaded.project, SaveTarget::Memory).unwrap();
    let reloaded = second
        .load(LoadSource::Bytes(second.package_bytes().unwrap().to_vec()))
        .unwrap();
    assert_eq!(reloaded.project, loaded.project);
    let compiled_again = compile_song(
        &reloaded.project,
        CompilationRequest {
            song: SongId(2),
            options: CompileOptions::default(),
        },
        &assets(),
    )
    .unwrap();
    assert_eq!(compiled.identity(), compiled_again.identity());
    assert_eq!(
        compiled.timeline().content_hash(),
        compiled_again.timeline().content_hash()
    );
}
