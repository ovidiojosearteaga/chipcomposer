//! Shared M3 fixture helpers for `nes-engine` integration tests.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use nes_domain::{
    DriverLimits, DriverProfile, DriverRef, EffectId, MidiNote, NoteRange, Project, SongId,
};
use nes_engine::{
    CompilationRequest, CompileOptions, CompiledSong, EffectExecutionRegistry, compile_song,
};
use nes_hardware::{Channel, Region, cpu_clock_rate};

pub const STRICT_PROJECT_JSON: &str = include_str!("../fixtures/m3/strict_project.json");

pub fn strict_project() -> Project {
    serde_json::from_str(STRICT_PROJECT_JSON).expect("valid M3 strict project fixture")
}

pub fn assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
        ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
        ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
    ])
}

pub fn strict_driver_profile() -> DriverProfile {
    DriverProfile::new(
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
    )
}

pub fn provisional_effects() -> EffectExecutionRegistry {
    EffectExecutionRegistry::with_provisional_builtins()
}

pub fn compile_strict_for_song(project: &Project, song: SongId) -> CompiledSong {
    compile_song(
        project,
        CompilationRequest::with_options(
            project,
            song,
            strict_driver_profile(),
            CompileOptions::default(),
        ),
        &provisional_effects(),
        &assets(),
    )
    .expect("strict fixture compiles")
}

pub fn compile_strict() -> CompiledSong {
    compile_strict_for_song(&strict_project(), SongId(2))
}

/// Exact CPU cycle after `ticks` music ticks at a refresh rate, matching the
/// canonical rational phase accumulator.
pub fn cycles_after_ticks(region: Region, refresh_hz: u32, ticks: u64) -> u64 {
    let clock = cpu_clock_rate(region);
    let denominator = u128::from(clock.denominator()) * u128::from(refresh_hz);
    let numerator = u128::from(ticks) * u128::from(clock.numerator_hz());
    (numerator / denominator) as u64
}
