//! Runnable headless M3 public-API example.
//!
//! Demonstrates loading/validating a project asset, compiling a song with an
//! injected driver profile and effect execution registry, creating a mock
//! playback controller, installing a prepared snapshot, submitting playback
//! commands, stepping audio frames, saving/reloading the project package, and
//! rendering deterministic offline PCM. It uses only public crate APIs.
//!
//! Run with: `cargo run -p nes-engine --example play_song --locked`

use std::collections::{BTreeMap, BTreeSet};

use nes_domain::{
    DriverLimits, DriverProfile, DriverRef, EffectId, LoadSource, MemoryProjectStore, MidiNote,
    NoteRange, Project, ProjectStore, SaveTarget, SongId, validate_integrity,
};
use nes_engine::{
    CommandQueue, CompilationRequest, CompileOptions, EffectExecutionRegistry,
    EngineContextFactory, EngineEvent, MockPlaybackController, PlaybackCommand, PlaybackController,
    RealtimePrepareConfig, RenderRequest, RenderingMode, ReserveError, TimelineContextFactory,
    TransportCommand, compile_song, render_offline,
};
use nes_hardware::{Channel, Region};

const PROJECT_JSON: &str = include_str!("../tests/fixtures/m3/strict_project.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Build/validate the project and its converted DMC asset bytes.
    let project: Project = serde_json::from_str(PROJECT_JSON)?;
    let report = validate_integrity(&project);
    if !report.is_valid() {
        return Err("project fixture failed integrity validation".into());
    }
    let assets = BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
        ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
        ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
    ]);

    // 2. Save and reload through the public project store boundary.
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in &assets {
        store.insert_asset(path.clone(), bytes.clone())?;
    }
    store.save(&project, SaveTarget::Memory)?;
    let package = store
        .package_bytes()
        .ok_or("package bytes unavailable")?
        .to_vec();
    let reloaded = store.load(LoadSource::Bytes(package))?;
    println!(
        "project: {} (validated, saved, reloaded)",
        reloaded.project.metadata.title
    );

    // 3. Inject an exact provisional driver profile and effect registry.
    let driver = DriverProfile::new(
        DriverRef {
            id: "test-driver".to_owned(),
            version: "1".to_owned(),
        },
        1,
        BTreeSet::from([Region::Ntsc, Region::Pal]),
        BTreeSet::from(Channel::ALL),
        true,
        NoteRange::new(MidiNote(24), MidiNote(119)).ok(),
        BTreeSet::from([
            EffectId("pitch.slide_up".to_owned()),
            EffectId("pitch.slide_down".to_owned()),
            EffectId("pitch.bend".to_owned()),
            EffectId("volume.set".to_owned()),
        ]),
        DriverLimits::new(256, 1024, 65_536, 1024, 1024),
    );
    let registry = EffectExecutionRegistry::with_provisional_builtins();
    let compiled = compile_song(
        &reloaded.project,
        CompilationRequest::with_options(
            &reloaded.project,
            SongId(2),
            driver,
            CompileOptions::default(),
        ),
        &registry,
        &assets,
    )?;
    println!(
        "compiled: song={} region={} duration_cycles={} operations={} loop={:?}",
        compiled.song().0,
        compiled.region().as_str(),
        compiled.duration_cycles(),
        compiled.timeline().operations().len(),
        compiled.loop_range(),
    );
    println!(
        "identity: content_hash={} driver_profile_version={} effect_registry_version={}",
        hex_bytes(&compiled.identity().content_hash),
        compiled.identity().driver_profile_version,
        compiled.identity().effect_registry_version,
    );

    // 4. Create the headless mock controller and install a prepared snapshot.
    let controller = MockPlaybackController::new(16, 64);
    let prepared = TimelineContextFactory.prepare(
        Box::new(compiled.timeline().clone()),
        &RealtimePrepareConfig {
            sample_rate: 44_100,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )?;
    let identity = prepared.identity;
    let permit = controller.reserve_replacement()?;
    if controller.reserve_replacement().is_ok() {
        return Err("second replacement reservation unexpectedly succeeded".into());
    }
    if let Err(error) = controller.replace_context(prepared, permit) {
        let _ = error.kind;
        return Err("replacement failed".into());
    }
    let state = controller.latest_state();
    println!(
        "controller: snapshot_installed={} generation={}",
        state.identity == Some(identity),
        state.generation
    );

    // 5. Drive playback commands and step the prepared engine context.
    controller.submit(PlaybackCommand::Play)?;
    let mut prepared_playback = TimelineContextFactory.prepare(
        Box::new(compiled.timeline().clone()),
        &RealtimePrepareConfig {
            sample_rate: 44_100,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )?;
    let mut queue = CommandQueue::new(4);
    if !queue.push(TransportCommand::Play) {
        return Err("command queue unexpectedly full".into());
    }
    let mut frames = [0i16; 2048];
    prepared_playback
        .context
        .process_mono_frames(&mut frames, &mut queue);
    let nonzero = frames.iter().filter(|sample| **sample != 0).count();
    println!(
        "playback: frames={} nonzero_frames={} position_cycle={}",
        frames.len(),
        nonzero,
        prepared_playback.context.position_cycle()
    );
    controller.submit(PlaybackCommand::Pause)?;
    let mut events = Vec::new();
    controller.try_drain_events(&mut events);
    let installed_events = events
        .iter()
        .filter(|event| matches!(event, EngineEvent::SnapshotInstalled(_)))
        .count();
    println!(
        "controller: queued_commands={} installed_events={} transport={:?}",
        controller.queued_commands(),
        installed_events,
        controller.latest_state().transport
    );

    // 6. Deterministic offline render for comparison/export.
    let rendered = render_offline(
        compiled.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 2048,
            loop_enabled: true,
            rendering_mode: RenderingMode::BandLimitedBox4,
        },
    )?;
    println!(
        "render: frames={} trace_hash={} matches_playback={}",
        rendered.pcm.len(),
        hex_bytes(&rendered.trace_hash),
        rendered.pcm == frames
    );

    // Demonstrate explicit queue saturation failure behavior.
    let saturated = MockPlaybackController::new(1, 4);
    saturated.submit(PlaybackCommand::Play)?;
    let full_error = saturated.submit(PlaybackCommand::Pause);
    println!("queue_saturation: second_submit={full_error:?}");
    let _ = ReserveError::Busy;
    Ok(())
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}
