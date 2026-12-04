//! Domain-project compiler tests using the checked-in all-entity fixture.

use std::collections::BTreeMap;

use nes_domain::{Project, SongId};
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

fn project_without_custom_effects() -> Project {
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
fn compiles_all_entity_song_with_dmc_and_reused_patterns() {
    let project = project_without_custom_effects();
    let assets = assets();
    let request = CompilationRequest {
        song: SongId(2),
        options: CompileOptions::default(),
    };
    let first = compile_song(&project, request, &assets).unwrap();
    let second = compile_song(&project, request, &assets).unwrap();

    assert_eq!(first.identity(), second.identity());
    assert_eq!(
        first.timeline().content_hash(),
        second.timeline().content_hash()
    );
    assert!(!first.timeline().operations().is_empty());
    assert!(first.timeline().dmc_memory().is_some());
    assert!(first.duration_cycles() > 0);
    assert!(first.region() == nes_hardware::Region::Ntsc);
    assert_eq!(first.song(), SongId(2));

    let rendered = render_offline(
        first.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 4096,
            loop_enabled: true,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    assert!(rendered.pcm.iter().any(|sample| *sample > 0));
    assert_eq!(rendered.trace_hash, first.timeline().content_hash());
}

#[test]
fn missing_dmc_asset_is_a_typed_compile_error() {
    let project = project_without_custom_effects();
    match compile_song(
        &project,
        CompilationRequest {
            song: SongId(2),
            options: CompileOptions::default(),
        },
        &BTreeMap::new(),
    ) {
        Err(nes_engine::CompileError::DmcAssetMissing { path }) => {
            assert!(path.contains("assets/samples/60/"));
        }
        other => panic!("expected a missing DMC asset, got {other:?}"),
    }
}

#[test]
fn custom_refresh_song_compiles_with_requested_rate() {
    let project = project_without_custom_effects();
    let compiled = compile_song(
        &project,
        CompilationRequest {
            song: SongId(20),
            options: CompileOptions {
                refresh_hz: Some(60),
            },
        },
        &assets(),
    )
    .unwrap();
    assert_eq!(compiled.song(), SongId(20));
    assert!(compiled.duration_cycles() > 0);
}
