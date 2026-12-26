//! External-consumer-style headless composition workflow using public APIs only.
//!
//! This integration test cannot access private engine/domain items. It builds
//! and validates a project represented by the M3 strict fixture, compiles a
//! song with an injected `DriverProfile` and `EffectExecutionRegistry`, moves
//! the snapshot through the mock playback controller boundary, renders offline
//! PCM, saves and reloads the project, and recompiles deterministically.

use std::collections::BTreeMap;

use nes_domain::{
    DriverLimits, DriverProfile, DriverRef, EffectId, LoadSource, MemoryProjectStore, MidiNote,
    NoteRange, Project, ProjectStore, SaveTarget, SongId, validate_integrity,
};
use nes_engine::{
    CommandQueue, CompilationRequest, CompileOptions, EffectExecutionRegistry,
    EngineContextFactory, EngineEvent, MockPlaybackController, PlaybackCommand, PlaybackController,
    RealtimePrepareConfig, RenderRequest, RenderingMode, ReserveError, SeekPolicy,
    TimelineContextFactory, TransportCommand, compile_song, render_offline,
};
use nes_hardware::{Channel, Region};

const PROJECT: &str = include_str!("fixtures/m3/strict_project.json");

fn assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
        ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
        ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
    ])
}

fn driver_profile() -> DriverProfile {
    DriverProfile::new(
        DriverRef {
            id: "test-driver".to_owned(),
            version: "1".to_owned(),
        },
        1,
        [Region::Ntsc, Region::Pal].into_iter().collect(),
        Channel::ALL.into_iter().collect(),
        true,
        NoteRange::new(MidiNote(24), MidiNote(119)).ok(),
        [
            EffectId("pitch.slide_up".to_owned()),
            EffectId("pitch.slide_down".to_owned()),
            EffectId("pitch.bend".to_owned()),
            EffectId("volume.set".to_owned()),
        ]
        .into_iter()
        .collect(),
        DriverLimits::new(256, 1024, 65_536, 1024, 1024),
    )
}

fn make_store() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

#[test]
fn consumer_builds_validates_plays_renders_saves_and_reloads_a_song() {
    let project: Project = serde_json::from_str(PROJECT).unwrap();
    assert!(validate_integrity(&project).is_valid());

    let mut store = make_store();
    store.save(&project, SaveTarget::Memory).unwrap();
    let package = store.package_bytes().unwrap().to_vec();
    let loaded = store.load(LoadSource::Bytes(package)).unwrap();
    assert_eq!(loaded.project, project);

    let registry = EffectExecutionRegistry::with_provisional_builtins();
    let compiled = compile_song(
        &loaded.project,
        CompilationRequest::with_options(
            &loaded.project,
            SongId(2),
            driver_profile(),
            CompileOptions::default(),
        ),
        &registry,
        &assets(),
    )
    .unwrap();

    // Playback controller boundary (mock, public contract only).
    let controller = MockPlaybackController::new(8, 16);
    let mut events = Vec::new();
    let prepared_context = TimelineContextFactory
        .prepare(
            Box::new(compiled.timeline().clone()),
            &RealtimePrepareConfig {
                sample_rate: 44_100,
                loop_enabled: true,
                rendering_mode: RenderingMode::BandLimitedBox4,
            },
        )
        .unwrap();
    let identity = prepared_context.identity;
    let permit = controller.reserve_replacement().unwrap();
    assert!(matches!(
        controller.reserve_replacement(),
        Err(ReserveError::Busy)
    ));
    controller
        .replace_context(prepared_context, permit)
        .unwrap();
    assert_eq!(controller.latest_state().identity, Some(identity));
    controller.submit(PlaybackCommand::Play).unwrap();
    controller.submit(PlaybackCommand::Pause).unwrap();
    controller
        .submit(PlaybackCommand::Seek {
            cycle: 12_345,
            policy: SeekPolicy::ResetVoices,
        })
        .unwrap();
    assert_eq!(controller.submit(PlaybackCommand::Stop), Ok(()));
    controller.try_drain_events(&mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotInstalled(installed) if *installed == identity
    )));

    // Render through the public offline path.
    let rendered = render_offline(
        compiled.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 4096,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )
    .unwrap();
    assert_eq!(rendered.pcm.len(), 4096);
    assert!(rendered.pcm.iter().any(|sample| *sample != 0));
    assert_eq!(rendered.trace_hash, compiled.timeline().content_hash());

    // Manual transport command stepping through the public engine context.
    let mut prepared = TimelineContextFactory
        .prepare(
            Box::new(compiled.timeline().clone()),
            &RealtimePrepareConfig {
                sample_rate: 44_100,
                loop_enabled: true,
                rendering_mode: RenderingMode::Trace,
            },
        )
        .unwrap();
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Pause));
    let mut frames = [0i16; 256];
    prepared
        .context
        .process_mono_frames(&mut frames, &mut queue);
    assert!(frames.iter().all(|sample| *sample == 0));

    // Save/reload and deterministic recompilation.
    let mut second = make_store();
    second.save(&loaded.project, SaveTarget::Memory).unwrap();
    let reloaded = second
        .load(LoadSource::Bytes(second.package_bytes().unwrap().to_vec()))
        .unwrap();
    assert_eq!(reloaded.project, loaded.project);
    let compiled_again = compile_song(
        &reloaded.project,
        CompilationRequest::with_options(
            &reloaded.project,
            SongId(2),
            driver_profile(),
            CompileOptions::default(),
        ),
        &registry,
        &assets(),
    )
    .unwrap();
    assert_eq!(compiled.identity(), compiled_again.identity());
    assert_eq!(
        compiled.timeline().content_hash(),
        compiled_again.timeline().content_hash()
    );
}
