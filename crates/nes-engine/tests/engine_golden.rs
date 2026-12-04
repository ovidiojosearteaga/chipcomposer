//! Cross-crate representative trace: the engine must reproduce the APU fixture.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use nes_engine::{RenderRequest, RenderingMode, Timeline, render_offline};
use nes_hardware::Region;

const FIXTURE: &str = include_str!("../../nes-apu/tests/fixtures/representative_trace_v1.json");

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

fn pcm_hash(pcm: &[i16]) -> String {
    let mut hasher = Sha256::new();
    for sample in pcm {
        hasher.update(sample.to_le_bytes());
    }
    hex::encode(hasher.finalize())
}

#[test]
fn engine_reproduces_the_apu_representative_pcm_fixture() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("valid fixture");
    let region = match fixture.region.as_str() {
        "ntsc" => Region::Ntsc,
        "pal" => Region::Pal,
        other => panic!("unknown region {other}"),
    };
    let mut builder = Timeline::builder(region);
    builder.dmc_memory(fixture.dmc_base, fixture.dmc_memory.clone());
    for write in &fixture.writes {
        builder.write(write.cycle, write.address, write.value);
    }
    let timeline = builder.build().unwrap();
    let rendered = render_offline(
        &timeline,
        &RenderRequest {
            sample_rate: fixture.sample_rate,
            start_cycle: 0,
            frames: fixture.frames as u64,
            loop_enabled: false,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    assert_eq!(pcm_hash(&rendered.pcm), fixture.pcm_sha256);
    assert_eq!(rendered.trace_hash, timeline.content_hash());
    assert!(rendered.pcm.iter().any(|sample| *sample > 0));
}
