//! Versioned register/PCM trace fixture harness.
//!
//! This is a self-golden regression fixture derived from the documented model.
//! It is not an external ROM or emulator conformance corpus.
//!
//! Revision note (2026-12-26, C2-D2/C2-D3): the PCM digest changed from
//! `95b3219d3361bbec6c9476126b6a8c1248de112173847bfff54badf55d1a5885` to
//! `e525014703ba341e4f06367d8f08583913374fe9b6899b46c2f8ad45d2ca7107`
//! because of approved behavior corrections: triangle deterministic reset
//! phase 0 with held DAC 15, triangle timer progression while length/linear
//! gated, and noise `$400E` preserving the current divider countdown.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use nes_apu::{Apu, DmcMemory, NullDmaObserver};
use nes_hardware::Region;

const FIXTURE: &str = include_str!("fixtures/representative_trace_v1.json");

#[derive(Debug, Deserialize)]
struct Fixture {
    region: String,
    sample_rate: u32,
    dmc_base: u16,
    dmc_memory: Vec<u8>,
    writes: Vec<Write>,
    frames: usize,
    pcm_sha256: String,
}

#[derive(Debug, Deserialize)]
struct Write {
    cycle: u64,
    address: u16,
    value: u8,
}

struct Memory {
    base: u16,
    bytes: Vec<u8>,
}

impl DmcMemory for Memory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let Some(offset) = cpu_address.checked_sub(self.base) else {
            return 0;
        };
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

fn region_from_name(name: &str) -> Region {
    match name {
        "ntsc" => Region::Ntsc,
        "pal" => Region::Pal,
        other => panic!("unknown fixture region `{other}`"),
    }
}

fn pcm_hash(pcm: &[i16]) -> String {
    let mut hasher = Sha256::new();
    for sample in pcm {
        hasher.update(sample.to_le_bytes());
    }
    hex::encode(hasher.finalize())
}

#[test]
fn representative_trace_pcm_hash_matches_fixture() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("valid trace fixture");
    let mut apu = Apu::with_dmc_memory_and_sample_rate(
        region_from_name(&fixture.region),
        Memory {
            base: fixture.dmc_base,
            bytes: fixture.dmc_memory.clone(),
        },
        NullDmaObserver,
        fixture.sample_rate,
    );

    for write in &fixture.writes {
        apu.write_register(write.cycle, write.address, write.value)
            .unwrap_or_else(|error| {
                panic!("write ${:04X} at {}: {error}", write.address, write.cycle)
            });
    }

    let mut pcm = vec![0i16; fixture.frames];
    apu.render_mono_frames(&mut pcm);
    let actual = pcm_hash(&pcm);
    assert_eq!(
        actual, fixture.pcm_sha256,
        "PCM fixture digest changed; regenerate only after reviewing the trace"
    );
    assert!(pcm.iter().any(|sample| *sample > 0));
}
