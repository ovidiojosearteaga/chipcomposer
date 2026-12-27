//! Test-only compiled workloads for C4 callback-safety and probe tests.
//!
//! Compiles the unchanged M3 strict fixture and the derived C4 stress fixture
//! through the production compiler using the same test driver profile, effect
//! registry, and asset bytes as the M3 engine tests.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use nes_domain::{
    DriverLimits, DriverProfile, DriverRef, EffectId, MidiNote, NoteRange, Project, SongId,
};
use nes_engine::{
    CompilationRequest, CompiledSong, EffectExecutionRegistry, EngineContextFactory,
    PreparedRealtimeContext, RealtimePrepareConfig, RenderingMode, Timeline, TimelineContext,
    TimelineContextFactory, compile_song,
};
use nes_hardware::{Channel, Region};

pub(crate) const STRICT_PROJECT_JSON: &str =
    include_str!("../../nes-engine/tests/fixtures/m3/strict_project.json");
pub(crate) const STRESS_PROJECT_JSON: &str =
    include_str!("../tests/fixtures/c4/stress_project.json");

pub(crate) const STRICT_PROJECT_SHA256: &str =
    "83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d";
pub(crate) const STRESS_PROJECT_SHA256: &str =
    "1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78";

pub(crate) const STRICT_TIMELINE_HASH: [u8; 32] = [
    0x65, 0xe0, 0x60, 0x8b, 0x0c, 0xa3, 0x38, 0x05, 0x9f, 0x33, 0xb0, 0xa8, 0xae, 0x19, 0x97, 0x8d,
    0x42, 0x91, 0xed, 0x71, 0x19, 0xbc, 0xeb, 0x43, 0xf5, 0xe4, 0x6d, 0x6e, 0x95, 0xb6, 0x18, 0xd1,
];
pub(crate) const STRESS_TIMELINE_HASH: [u8; 32] = [
    0x28, 0x37, 0x9a, 0xab, 0x0d, 0x96, 0xbc, 0x6d, 0x62, 0x34, 0x55, 0x24, 0x9a, 0xd5, 0xe5, 0x08,
    0x7c, 0xcf, 0xee, 0xb1, 0x54, 0xae, 0xd6, 0xbe, 0xe6, 0x41, 0xd6, 0x5f, 0x88, 0xef, 0x7c, 0x92,
];

pub(crate) fn strict_project() -> Project {
    serde_json::from_str(STRICT_PROJECT_JSON).expect("valid M3 strict project fixture")
}

pub(crate) fn stress_project() -> Project {
    serde_json::from_str(STRESS_PROJECT_JSON).expect("valid C4 stress project fixture")
}

pub(crate) fn assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), vec![0x55; 17]),
        ("assets/samples/60/ntsc.dmc".to_owned(), vec![0xAA; 17]),
        ("assets/samples/60/pal.dmc".to_owned(), vec![0xBB; 33]),
    ])
}

/// Same test driver profile as `crates/nes-engine/tests/common/mod.rs`.
pub(crate) fn driver_profile() -> DriverProfile {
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

pub(crate) fn compile_project(project: &Project) -> Result<CompiledSong, nes_engine::CompileError> {
    compile_song(
        project,
        CompilationRequest::new(project, SongId(2), driver_profile()),
        &EffectExecutionRegistry::with_provisional_builtins(),
        &assets(),
    )
}

pub(crate) fn strict_compiled() -> CompiledSong {
    compile_project(&strict_project()).expect("strict fixture compiles")
}

pub(crate) fn stress_compiled() -> CompiledSong {
    compile_project(&stress_project()).expect("stress fixture compiles")
}

pub(crate) fn prepare_timeline(timeline: &Timeline, sample_rate: u32) -> TimelineContext {
    TimelineContext::with_rendering_mode(
        timeline.clone(),
        sample_rate,
        true,
        RenderingMode::BandLimitedBox4,
    )
}

pub(crate) fn prepare_realtime(
    timeline: Box<Timeline>,
    sample_rate: u32,
) -> PreparedRealtimeContext {
    TimelineContextFactory
        .prepare(
            timeline,
            &RealtimePrepareConfig {
                sample_rate,
                loop_enabled: true,
                rendering_mode: RenderingMode::BandLimitedBox4,
            },
        )
        .expect("prepare real-time context")
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    out
}

/// Standard FIPS 180-4 SHA-256, dependency-free for test evidence only.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut message = bytes.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let base = i * 4;
            *word = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&sha256(bytes))
}
