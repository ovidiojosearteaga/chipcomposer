//! ChipComposer consumer/comparator for the isolated M2 rsemu base-APU
//! reference verifier.
//!
//! This test consumes the checked-in, versioned fixture and reference output
//! from `verification/m2-rsemu-base-apu/` without regenerating or modifying
//! them and without depending on rsemu. It drives `nes_apu::Apu` with identical
//! fixture inputs: region, reset-at-cycle-0, same-cycle operation order, DMC
//! sparse memory/observer, cycles, and `$4015` accesses, then compares every
//! documented digital surface exactly.
//!
//! Scope and honesty notes:
//! - Digital channel/frame/DMC/status comparisons are exact: no tolerance,
//!   cycle shift, or normalization is applied.
//! - The mixer comparison is quantitative/diagnostic only. The fixture output
//!   stores rsemu's full Q16 lookup tables and computed exhaustive delta
//!   metrics/bounds over all 8,388,608 legal channel combinations; this test
//!   recomputes the metrics using production `nes_apu::mix_channels` and the
//!   stored rsemu tables, requires exact metric equality and enforces the
//!   pinned bounds.
//! - The PCM comparison is a documented shared-rendering-algorithm check
//!   (primary NESdev mixer formula + Trace/BandLimitedBox4 renderer schedule)
//!   applied to rsemu channel digital states. It is not independent filter
//!   validation, not rsemu host audio output, and not hardware truth.
//!   BandLimitedBox4 remains provisional; Criterion 5 remains separate.
//! - Retained C2-D3 timing policies ($4017 pending-window mode/inhibit timing
//!   and frame-clock-vs-timer ordering) are documented exclusions in the
//!   reference README/tool output; fixtures avoid those observables.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use nes_apu::{
    Apu, ApuDigitalState, DmcFetch, DmcFetchObserver, DmcMemory, FrameMode, RenderingMode,
    mix_channels,
};
use nes_hardware::Region;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FIXTURE_SCHEMA_VERSION: u32 = 1;
const OUTPUT_SCHEMA_VERSION: u32 = 1;

const FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-rsemu-base-apu/fixtures/base_apu_reference_v1.json"
);
const EXPECTED_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-rsemu-base-apu/expected/base_apu_reference_v1.output.json"
);

const FIXTURE_SHA256: &str = "84d53a20f9efe117a518bcaa8902e12e4c0b41c44a855c97a85257d91f684179";
const EXPECTED_OUTPUT_SHA256: &str =
    "fbdad731190fd17c993baff1ea1d7a5801d3f69980e9adf2aff9e80a6cd17f13";

// ---------------------------------------------------------------------------
// Fixture schema
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureFile {
    schema_version: u32,
    fixture_id: String,
    description: String,
    scenarios: Vec<FixtureScenario>,
    pcm_fixture: PcmFixture,
    timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureScenario {
    id: String,
    description: String,
    #[serde(default)]
    dmc_memory: Vec<MemorySegment>,
    end_cycle: u64,
    #[serde(default = "default_true")]
    include_output_events: bool,
    ops: Vec<FixtureOp>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MemorySegment {
    base: u16,
    bytes: Vec<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum FixtureOp {
    Write {
        cycle: u64,
        address: u16,
        value: u8,
    },
    Read {
        cycle: u64,
        address: u16,
        #[serde(default)]
        open_bus: u8,
        #[serde(default)]
        label: String,
    },
    Observe {
        cycle: u64,
        #[serde(default)]
        label: String,
    },
    Checkpoint {
        cycle: u64,
        #[serde(default)]
        label: String,
    },
}

impl FixtureOp {
    fn cycle(&self) -> u64 {
        match self {
            Self::Write { cycle, .. }
            | Self::Read { cycle, .. }
            | Self::Observe { cycle, .. }
            | Self::Checkpoint { cycle, .. } => *cycle,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PcmFixture {
    description: String,
    #[serde(default)]
    dmc_memory: Vec<MemorySegment>,
    writes: Vec<PcmWrite>,
    frames: u32,
    sample_rates: Vec<u32>,
    modes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PcmWrite {
    cycle: u64,
    address: u16,
    value: u8,
}

// ---------------------------------------------------------------------------
// Expected output schema (field order mirrors the tool's serialized structs so
// results_sha256 can be independently recomputed).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct ExpectedOutput {
    output_schema_version: u32,
    tool: ExpectedToolInfo,
    fixture: ExpectedFixtureInfo,
    mixer_comparison: ExpectedMixerComparison,
    pcm_comparison: ExpectedPcmComparison,
    results_sha256: String,
    results: Vec<ExpectedScenarioResult>,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedToolInfo {
    name: String,
    reference: ExpectedReferenceProvenance,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedReferenceProvenance {
    rsemu_dev_nes: ExpectedReferenceCrate,
    rsemu_core: ExpectedReferenceCrate,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedReferenceCrate {
    version: String,
    crates_io_checksum_sha256: String,
    git_commit: String,
    license: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedFixtureInfo {
    fixture_id: String,
    fixture_schema_version: u32,
    description: String,
    fixture_file_sha256: String,
    scenario_count: usize,
    pcm_fixture_description: String,
    pcm_frame_count: u32,
    pcm_sample_rates: Vec<u32>,
    pcm_modes: Vec<String>,
    timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct ExpectedMemorySegmentInfo {
    base: u16,
    len: usize,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct LevelEvent {
    cycle: u64,
    value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct StatusReadEvent {
    cycle: u64,
    label: String,
    open_bus: u8,
    value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct OutputsSnapshot {
    pulse1: u8,
    pulse2: u8,
    triangle: u8,
    noise: u8,
    dmc: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct PulseSnapshot {
    enabled: bool,
    output: u8,
    period: u16,
    envelope_value: u8,
    envelope_loop: bool,
    length_counter: u8,
    length_active: bool,
    length_halted: bool,
    length_enabled: bool,
    sweep_target_clamped: i32,
    sweep_target_overflow_muting: bool,
    hardware_muting: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct TriangleSnapshot {
    output: u8,
    linear: u8,
    period: u16,
    length_counter: u8,
    length_active: bool,
    length_halted: bool,
    length_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct NoiseSnapshot {
    output: u8,
    shift: u16,
    period_cpu_cycles: u16,
    envelope_value: u8,
    envelope_loop: bool,
    length_counter: u8,
    length_active: bool,
    length_halted: bool,
    length_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct DmcSnapshot {
    output: u8,
    active: bool,
    bytes_remaining: u16,
    irq: bool,
    rate_cpu_cycles: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct FrameSnapshot {
    mode: String,
    irq_inhibit: bool,
    irq: bool,
    cycle: u64,
    reset_pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct StateSnapshot {
    pulse1: PulseSnapshot,
    pulse2: PulseSnapshot,
    triangle: TriangleSnapshot,
    noise: NoiseSnapshot,
    dmc: DmcSnapshot,
    frame: FrameSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct ObservationEvent {
    cycle: u64,
    label: String,
    status_peek: u8,
    outputs: OutputsSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct CheckpointEvent {
    cycle: u64,
    label: String,
    status_peek: u8,
    state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct FetchCompletionEvent {
    serial: u64,
    kind: String,
    cycle: u64,
    address: u16,
    byte: u8,
    accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct FinalStateEvent {
    cycle: u64,
    status_peek: u8,
    outputs: OutputsSnapshot,
    state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct OutputEventCounts {
    pulse1: usize,
    pulse2: usize,
    triangle: usize,
    noise: usize,
    dmc: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct OutputEventDigests {
    pulse1_sha256: String,
    pulse2_sha256: String,
    triangle_sha256: String,
    noise_sha256: String,
    dmc_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct OutputEvents {
    pulse1: Vec<LevelEvent>,
    pulse2: Vec<LevelEvent>,
    triangle: Vec<LevelEvent>,
    noise: Vec<LevelEvent>,
    dmc: Vec<LevelEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct ResultDigests {
    status_reads_sha256: String,
    observations_sha256: String,
    checkpoints_sha256: String,
    fetch_completions_sha256: String,
    final_state_sha256: String,
    output_events: OutputEventDigests,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExpectedScenarioResult {
    scenario: String,
    scenario_description: String,
    region: String,
    end_cycle: u64,
    dmc_memory: Vec<ExpectedMemorySegmentInfo>,
    dmc_memory_sha256: String,
    reset_outputs: OutputsSnapshot,
    output_events_included: bool,
    output_event_counts: OutputEventCounts,
    output_event_digests: OutputEventDigests,
    output_events: OutputEvents,
    status_reads: Vec<StatusReadEvent>,
    observations: Vec<ObservationEvent>,
    checkpoints: Vec<CheckpointEvent>,
    fetch_completions: Vec<FetchCompletionEvent>,
    final_state: FinalStateEvent,
    digests: ResultDigests,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct MixerTablesExpected {
    pulse_table_q16: Vec<u16>,
    tnd_table_q16: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct MixerMetrics {
    combinations: u64,
    max_abs_delta: u32,
    sum_abs_delta: u64,
    mean_abs_delta_micros: u64,
    sum_squared_delta: u64,
    rms_delta_micros: u64,
    max_relative_delta_ppm: u64,
    mean_relative_delta_ppm: u64,
    rms_relative_delta_ppm: u64,
    exact_match_count: u64,
    correlation_ppb: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct MixerBounds {
    max_abs_delta: u32,
    max_mean_abs_delta_micros: u64,
    max_rms_delta_micros: u64,
    max_relative_delta_ppm: u64,
    max_mean_relative_delta_ppm: u64,
    max_rms_relative_delta_ppm: u64,
    min_exact_match_count: u64,
    min_correlation_ppb: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedMixerComparison {
    label: String,
    tables: MixerTablesExpected,
    metrics: MixerMetrics,
    bounds: MixerBounds,
    notes: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedPcmComparison {
    description: String,
    algorithm: ExpectedPcmAlgorithm,
    results: Vec<ExpectedPcmCaseResult>,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedPcmAlgorithm {
    description: String,
    limitation: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedPcmCaseResult {
    region: String,
    sample_rate: u32,
    mode: String,
    frames: u32,
    pcm_sha256: String,
    pcm: Vec<i16>,
}

struct LoadedArtifacts {
    fixture: FixtureFile,
    expected: ExpectedOutput,
    fixture_sha256: String,
    expected_sha256: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn json_sha256<T: Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("serialize JSON");
    sha256_hex(&bytes)
}

fn compact<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "<unserializable>".to_string())
}

fn validate_memory_segments(segments: &[MemorySegment], context: &str) -> Result<(), String> {
    let mut previous_end: Option<u32> = None;
    for segment in segments {
        if segment.bytes.is_empty() {
            return Err(format!(
                "{context}: empty dmc memory segment at ${:04X}",
                segment.base
            ));
        }
        let start = u32::from(segment.base);
        let end = start + segment.bytes.len() as u32;
        if end > 0x1_0000 {
            return Err(format!(
                "{context}: dmc memory segment ${:04X} crosses $FFFF",
                segment.base
            ));
        }
        if let Some(previous_end) = previous_end
            && start < previous_end
        {
            return Err(format!(
                "{context}: dmc memory segments overlap/are unsorted (${start:04X} < {previous_end:04X})"
            ));
        }
        previous_end = Some(end);
    }
    Ok(())
}

fn validate_fixture(fixture: &FixtureFile) -> Result<(), String> {
    if fixture.schema_version != FIXTURE_SCHEMA_VERSION {
        return Err(format!(
            "unsupported fixture schema_version {} (expected {FIXTURE_SCHEMA_VERSION})",
            fixture.schema_version
        ));
    }
    if fixture.fixture_id.trim().is_empty() {
        return Err("fixture_id must be non-empty".into());
    }
    if fixture.scenarios.is_empty() {
        return Err("fixture must contain at least one scenario".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for scenario in &fixture.scenarios {
        if scenario.id.trim().is_empty() {
            return Err("scenario id must be non-empty".into());
        }
        if !seen.insert(scenario.id.as_str()) {
            return Err(format!("duplicate scenario id `{}`", scenario.id));
        }
        validate_memory_segments(&scenario.dmc_memory, &format!("scenario `{}`", scenario.id))?;
        let mut last_cycle = 0u64;
        let mut first = true;
        for op in &scenario.ops {
            let cycle = op.cycle();
            if !first && cycle < last_cycle {
                return Err(format!(
                    "scenario `{}`: operations not in nondecreasing cycle order ({} after {})",
                    scenario.id, cycle, last_cycle
                ));
            }
            if cycle > scenario.end_cycle {
                return Err(format!(
                    "scenario `{}`: operation at cycle {cycle} exceeds end_cycle {}",
                    scenario.id, scenario.end_cycle
                ));
            }
            match op {
                FixtureOp::Write { address, .. } => {
                    if !matches!(
                        *address,
                        0x4000..=0x4008 | 0x400A..=0x4013 | 0x4015 | 0x4017
                    ) {
                        return Err(format!(
                            "scenario `{}`: write address ${address:04X} outside allowed whitelist",
                            scenario.id
                        ));
                    }
                }
                FixtureOp::Read { address, .. } => {
                    if *address != 0x4015 {
                        return Err(format!(
                            "scenario `{}`: read address ${address:04X} is not $4015",
                            scenario.id
                        ));
                    }
                }
                FixtureOp::Observe { .. } | FixtureOp::Checkpoint { .. } => {}
            }
            last_cycle = cycle;
            first = false;
        }
    }
    validate_memory_segments(&fixture.pcm_fixture.dmc_memory, "pcm_fixture")?;
    if fixture.pcm_fixture.frames == 0 || fixture.pcm_fixture.frames > 4096 {
        return Err("pcm_fixture.frames outside bounded range".into());
    }
    if fixture.pcm_fixture.sample_rates.is_empty() || fixture.pcm_fixture.sample_rates.contains(&0)
    {
        return Err("pcm_fixture.sample_rates invalid".into());
    }
    if fixture.pcm_fixture.modes.is_empty()
        || fixture
            .pcm_fixture
            .modes
            .iter()
            .any(|mode| !matches!(mode.as_str(), "trace" | "band_limited_box4"))
    {
        return Err("pcm_fixture.modes invalid".into());
    }
    if fixture.pcm_fixture.writes.is_empty() {
        return Err("pcm_fixture.writes must be non-empty".into());
    }
    for write in &fixture.pcm_fixture.writes {
        if write.cycle != 0 {
            return Err(format!(
                "pcm_fixture write at cycle {} is not cycle 0",
                write.cycle
            ));
        }
        if !matches!(
            write.address,
            0x4000..=0x4008 | 0x400A..=0x4013 | 0x4015 | 0x4017
        ) {
            return Err(format!(
                "pcm_fixture write address ${:04X} outside allowed whitelist",
                write.address
            ));
        }
    }
    if fixture.timing_policy_exclusions.is_empty()
        || fixture
            .timing_policy_exclusions
            .iter()
            .any(|note| note.trim().is_empty())
    {
        return Err("fixture timing_policy_exclusions must be non-empty notes".into());
    }
    let joined = fixture.timing_policy_exclusions.join(" ");
    if !joined.contains("$4017") || !joined.contains("frame-clock") {
        return Err(
            "fixture timing_policy_exclusions must document $4017 pending and frame-vs-timer policies"
                .into(),
        );
    }
    Ok(())
}

fn validate_expected(
    expected: &ExpectedOutput,
    fixture: &FixtureFile,
    fixture_sha256: &str,
) -> Result<(), String> {
    if expected.output_schema_version != OUTPUT_SCHEMA_VERSION {
        return Err(format!(
            "unsupported output_schema_version {} (expected {OUTPUT_SCHEMA_VERSION})",
            expected.output_schema_version
        ));
    }
    if expected.tool.name != "m2-rsemu-base-apu" {
        return Err(format!("unexpected tool name `{}`", expected.tool.name));
    }
    let dev = &expected.tool.reference.rsemu_dev_nes;
    if dev.version != "0.2.2"
        || dev.crates_io_checksum_sha256
            != "14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf"
        || dev.git_commit != "f93443a9a9f0514a8023c0f27938120e2af23349"
        || dev.license != "MIT"
    {
        return Err("rsemu-dev-nes provenance pins changed".into());
    }
    let core = &expected.tool.reference.rsemu_core;
    if core.version != "0.2.3"
        || core.crates_io_checksum_sha256
            != "539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c"
        || core.git_commit != "99e1469cc66d76f4ad72d25d65e1284f890a2248"
        || core.license != "MIT"
    {
        return Err("rsemu-core provenance pins changed".into());
    }
    if expected.fixture.fixture_id != fixture.fixture_id
        || expected.fixture.fixture_schema_version != fixture.schema_version
        || expected.fixture.description != fixture.description
        || expected.fixture.fixture_file_sha256 != fixture_sha256
        || expected.fixture.scenario_count != fixture.scenarios.len()
        || expected.fixture.pcm_fixture_description != fixture.pcm_fixture.description
        || expected.fixture.pcm_frame_count != fixture.pcm_fixture.frames
        || expected.fixture.pcm_sample_rates != fixture.pcm_fixture.sample_rates
        || expected.fixture.pcm_modes != fixture.pcm_fixture.modes
        || expected.fixture.timing_policy_exclusions != fixture.timing_policy_exclusions
    {
        return Err("expected fixture metadata does not match consumed fixture".into());
    }
    if expected.results.len() != fixture.scenarios.len() * 2 {
        return Err(format!(
            "expected results length {} != scenarios*2 ({})",
            expected.results.len(),
            fixture.scenarios.len() * 2
        ));
    }
    for (index, scenario) in fixture.scenarios.iter().enumerate() {
        for (region_offset, region) in ["ntsc", "pal"].iter().enumerate() {
            let result = &expected.results[index * 2 + region_offset];
            let context = format!("results[{}]", index * 2 + region_offset);
            if result.scenario != scenario.id {
                return Err(format!(
                    "{context}.scenario `{}` does not match fixture `{}`",
                    result.scenario, scenario.id
                ));
            }
            if result.region != *region {
                return Err(format!(
                    "{context}.region `{}` does not match `{region}`",
                    result.region
                ));
            }
            if result.scenario_description != scenario.description
                || result.end_cycle != scenario.end_cycle
                || result.output_events_included != scenario.include_output_events
            {
                return Err(format!("{context}: scenario metadata mismatch"));
            }
            let expected_segments = memory_summary_expected(&scenario.dmc_memory);
            if result.dmc_memory != expected_segments {
                return Err(format!("{context}: dmc_memory segment metadata mismatch"));
            }
            if result.dmc_memory_sha256 != memory_combined_sha256(&scenario.dmc_memory) {
                return Err(format!("{context}: dmc_memory combined hash mismatch"));
            }
            if result.output_events_included {
                if result.output_events.pulse1.len() != result.output_event_counts.pulse1
                    || result.output_events.pulse2.len() != result.output_event_counts.pulse2
                    || result.output_events.triangle.len() != result.output_event_counts.triangle
                    || result.output_events.noise.len() != result.output_event_counts.noise
                    || result.output_events.dmc.len() != result.output_event_counts.dmc
                {
                    return Err(format!("{context}: output event counts mismatch arrays"));
                }
                if result.digests.output_events
                    != (OutputEventDigests {
                        pulse1_sha256: json_sha256(&result.output_events.pulse1),
                        pulse2_sha256: json_sha256(&result.output_events.pulse2),
                        triangle_sha256: json_sha256(&result.output_events.triangle),
                        noise_sha256: json_sha256(&result.output_events.noise),
                        dmc_sha256: json_sha256(&result.output_events.dmc),
                    })
                {
                    return Err(format!("{context}: output event digests mismatch arrays"));
                }
            } else {
                let empty = result.output_events.pulse1.is_empty()
                    && result.output_events.pulse2.is_empty()
                    && result.output_events.triangle.is_empty()
                    && result.output_events.noise.is_empty()
                    && result.output_events.dmc.is_empty();
                if !empty {
                    return Err(format!(
                        "{context}: output events omitted but arrays are non-empty"
                    ));
                }
            }
            if result.digests
                != (ResultDigests {
                    status_reads_sha256: json_sha256(&result.status_reads),
                    observations_sha256: json_sha256(&result.observations),
                    checkpoints_sha256: json_sha256(&result.checkpoints),
                    fetch_completions_sha256: json_sha256(&result.fetch_completions),
                    final_state_sha256: json_sha256(&result.final_state),
                    output_events: result.digests.output_events.clone(),
                })
            {
                return Err(format!(
                    "{context}: result digests mismatch recorded arrays"
                ));
            }
            if scenario.id == "combined_channels_safe" {
                let counts = &result.output_event_counts;
                if counts.pulse1 == 0
                    || counts.pulse2 == 0
                    || counts.triangle == 0
                    || counts.noise == 0
                    || counts.dmc == 0
                {
                    return Err(format!(
                        "{context}: combined_channels_safe must exercise all five channels with output transitions: {counts:?}"
                    ));
                }
                let checkpoint = result
                    .checkpoints
                    .iter()
                    .find(|checkpoint| {
                        checkpoint.cycle == 4 && checkpoint.label == "m1_effective_all_channels"
                    })
                    .ok_or_else(|| {
                        format!("{context}: missing combined cycle-4 active checkpoint")
                    })?;
                let state = &checkpoint.state;
                if !state.pulse1.length_active
                    || !state.pulse2.length_active
                    || state.triangle.linear == 0
                    || !state.triangle.length_active
                    || !state.noise.length_active
                    || !state.dmc.active
                {
                    return Err(format!(
                        "{context}: combined cycle-4 channels are not all active"
                    ));
                }
            }
            if result.final_state.cycle != scenario.end_cycle {
                return Err(format!("{context}: final_state.cycle mismatch"));
            }
            for completion in &result.fetch_completions {
                if !completion.accepted {
                    return Err(format!(
                        "{context}: non-accepted fetch completion serial {}",
                        completion.serial
                    ));
                }
                if !matches!(completion.kind.as_str(), "load" | "reload" | "abort") {
                    return Err(format!(
                        "{context}: unknown fetch completion kind `{}`",
                        completion.kind
                    ));
                }
                let byte = read_memory_byte(&scenario.dmc_memory, completion.address).ok_or_else(
                    || {
                        format!(
                            "{context}: fetch completion address ${:04X} outside fixture memory",
                            completion.address
                        )
                    },
                )?;
                if byte != completion.byte {
                    return Err(format!(
                        "{context}: fetch byte mismatch at ${:04X}",
                        completion.address
                    ));
                }
            }
        }
    }
    if expected.results_sha256 != json_sha256(&expected.results) {
        return Err("expected results_sha256 does not match serialized results".into());
    }
    let mixer = &expected.mixer_comparison;
    if !mixer.label.contains("quantitative/diagnostic")
        || !mixer.label.contains("not exact equality")
        || !mixer.notes.contains("not arbitrary tolerance")
    {
        return Err("mixer comparison qualitative labels/notes missing".into());
    }
    if mixer.tables.pulse_table_q16.len() != 31 || mixer.tables.tnd_table_q16.len() != 203 {
        return Err("mixer reference table length mismatch".into());
    }
    if expected.pcm_comparison.description != fixture.pcm_fixture.description
        || !expected
            .pcm_comparison
            .algorithm
            .description
            .contains("shared documented rendering algorithm")
            && !expected
                .pcm_comparison
                .algorithm
                .description
                .contains("same documented primary NESdev mixer integer micro formula")
        || !expected
            .pcm_comparison
            .algorithm
            .limitation
            .contains("not an independent filter validation")
    {
        return Err("PCM algorithm metadata/label missing shared-algorithm limitation".into());
    }
    let expected_pcm_cases =
        fixture.pcm_fixture.sample_rates.len() * fixture.pcm_fixture.modes.len() * 2;
    if expected.pcm_comparison.results.len() != expected_pcm_cases {
        return Err("PCM result count mismatch".into());
    }
    let mut pcm_index = 0usize;
    for region in ["ntsc", "pal"] {
        for &rate in &fixture.pcm_fixture.sample_rates {
            for mode in &fixture.pcm_fixture.modes {
                let result = &expected.pcm_comparison.results[pcm_index];
                if result.region != region
                    || result.sample_rate != rate
                    || result.mode != *mode
                    || result.frames != fixture.pcm_fixture.frames
                    || result.pcm.len() != fixture.pcm_fixture.frames as usize
                {
                    return Err(format!(
                        "PCM result metadata/order mismatch at index {pcm_index}"
                    ));
                }
                let mut bytes = Vec::with_capacity(result.pcm.len() * 2);
                for sample in &result.pcm {
                    bytes.extend_from_slice(&sample.to_le_bytes());
                }
                if result.pcm_sha256 != sha256_hex(&bytes) {
                    return Err(format!("PCM result hash mismatch at index {pcm_index}"));
                }
                let min = *result
                    .pcm
                    .iter()
                    .min()
                    .ok_or_else(|| format!("PCM result has no samples at index {pcm_index}"))?;
                let max = *result
                    .pcm
                    .iter()
                    .max()
                    .ok_or_else(|| format!("PCM result has no samples at index {pcm_index}"))?;
                let distinct: std::collections::BTreeSet<i16> =
                    result.pcm.iter().copied().collect();
                if min >= max || distinct.len() < 8 {
                    return Err(format!(
                        "PCM result at index {pcm_index} is not dynamically varied (min={min}, max={max}, distinct={})",
                        distinct.len()
                    ));
                }
                pcm_index += 1;
            }
        }
    }
    Ok(())
}

fn load_artifacts() -> Result<LoadedArtifacts, String> {
    let fixture_bytes =
        fs::read(FIXTURE_PATH).map_err(|e| format!("read fixture {FIXTURE_PATH}: {e}"))?;
    let fixture_sha256 = sha256_hex(&fixture_bytes);
    if fixture_sha256 != FIXTURE_SHA256 {
        return Err(format!(
            "fixture sha256 mismatch: pinned {FIXTURE_SHA256}, observed {fixture_sha256}"
        ));
    }
    let expected_bytes =
        fs::read(EXPECTED_PATH).map_err(|e| format!("read expected {EXPECTED_PATH}: {e}"))?;
    let expected_sha256 = sha256_hex(&expected_bytes);
    if expected_sha256 != EXPECTED_OUTPUT_SHA256 {
        return Err(format!(
            "expected output sha256 mismatch: pinned {EXPECTED_OUTPUT_SHA256}, observed {expected_sha256}"
        ));
    }
    let fixture: FixtureFile = serde_json::from_slice(&fixture_bytes)
        .map_err(|e| format!("fixture JSON/schema error: {e}"))?;
    validate_fixture(&fixture)?;
    let expected: ExpectedOutput = serde_json::from_slice(&expected_bytes)
        .map_err(|e| format!("expected output JSON/schema error: {e}"))?;
    validate_expected(&expected, &fixture, &fixture_sha256)?;
    Ok(LoadedArtifacts {
        fixture,
        expected,
        fixture_sha256,
        expected_sha256,
    })
}

fn read_memory_byte(segments: &[MemorySegment], address: u16) -> Option<u8> {
    for segment in segments {
        let start = u32::from(segment.base);
        let end = start + segment.bytes.len() as u32;
        let addr = u32::from(address);
        if addr >= start && addr < end {
            return Some(segment.bytes[(addr - start) as usize]);
        }
    }
    None
}

fn memory_summary_expected(segments: &[MemorySegment]) -> Vec<ExpectedMemorySegmentInfo> {
    segments
        .iter()
        .map(|segment| {
            let mut bytes = Vec::with_capacity(2 + segment.bytes.len());
            bytes.extend_from_slice(&segment.base.to_le_bytes());
            bytes.extend_from_slice(&segment.bytes);
            ExpectedMemorySegmentInfo {
                base: segment.base,
                len: segment.bytes.len(),
                sha256: sha256_hex(&bytes),
            }
        })
        .collect()
}

fn memory_combined_sha256(segments: &[MemorySegment]) -> String {
    let mut bytes = Vec::new();
    for segment in segments {
        bytes.extend_from_slice(&segment.base.to_le_bytes());
        bytes.extend_from_slice(&(segment.bytes.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&segment.bytes);
    }
    sha256_hex(&bytes)
}

// ---------------------------------------------------------------------------
// ChipComposer digital runner
// ---------------------------------------------------------------------------

struct FixedMemory {
    segments: Vec<MemorySegment>,
    invalid_reads: Rc<RefCell<Vec<u16>>>,
}

impl FixedMemory {
    fn new(segments: &[MemorySegment]) -> (Self, Rc<RefCell<Vec<u16>>>) {
        let invalid_reads = Rc::new(RefCell::new(Vec::new()));
        (
            Self {
                segments: segments.to_vec(),
                invalid_reads: Rc::clone(&invalid_reads),
            },
            invalid_reads,
        )
    }
}

impl DmcMemory for FixedMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        match read_memory_byte(&self.segments, cpu_address) {
            Some(byte) => byte,
            None => {
                self.invalid_reads.borrow_mut().push(cpu_address);
                0
            }
        }
    }
}

struct RecordingObserver {
    fetches: Rc<RefCell<Vec<DmcFetch>>>,
}

impl RecordingObserver {
    fn new() -> (Self, Rc<RefCell<Vec<DmcFetch>>>) {
        let fetches = Rc::new(RefCell::new(Vec::new()));
        (
            Self {
                fetches: Rc::clone(&fetches),
            },
            fetches,
        )
    }
}

impl DmcFetchObserver for RecordingObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.fetches.borrow_mut().push(fetch);
    }
}

fn peek_status_4015(state: &ApuDigitalState, open_bus: u8) -> u8 {
    let mut status = open_bus & 0x20;
    if state.pulse1.length_counter > 0 {
        status |= 0x01;
    }
    if state.pulse2.length_counter > 0 {
        status |= 0x02;
    }
    if state.triangle.length_counter > 0 {
        status |= 0x04;
    }
    if state.noise.length_counter > 0 {
        status |= 0x08;
    }
    if state.frame.frame_irq {
        status |= 0x40;
    }
    if state.dmc.bytes_remaining > 0 {
        status |= 0x10;
    }
    if state.dmc.irq_pending {
        status |= 0x80;
    }
    status
}

fn outputs_from_state(state: &ApuDigitalState) -> OutputsSnapshot {
    OutputsSnapshot {
        pulse1: state.pulse1.output,
        pulse2: state.pulse2.output,
        triangle: state.triangle.output,
        noise: state.noise.output,
        dmc: state.dmc.output_level,
    }
}

fn snapshot_from_state(state: &ApuDigitalState) -> StateSnapshot {
    let pulse1 = PulseSnapshot {
        enabled: state.pulse1.enabled,
        output: state.pulse1.output,
        period: state.pulse1.timer_period,
        envelope_value: state.pulse1.envelope_value,
        envelope_loop: state.pulse1.halt,
        length_counter: state.pulse1.length_counter,
        length_active: state.pulse1.length_counter > 0,
        length_halted: state.pulse1.halt,
        length_enabled: state.pulse1.enabled,
        sweep_target_clamped: state.pulse1.sweep_target.max(0),
        sweep_target_overflow_muting: state.pulse1.sweep_muting,
        hardware_muting: state.pulse1.timer_period < 8 || state.pulse1.sweep_muting,
    };
    let pulse2 = PulseSnapshot {
        enabled: state.pulse2.enabled,
        output: state.pulse2.output,
        period: state.pulse2.timer_period,
        envelope_value: state.pulse2.envelope_value,
        envelope_loop: state.pulse2.halt,
        length_counter: state.pulse2.length_counter,
        length_active: state.pulse2.length_counter > 0,
        length_halted: state.pulse2.halt,
        length_enabled: state.pulse2.enabled,
        sweep_target_clamped: state.pulse2.sweep_target.max(0),
        sweep_target_overflow_muting: state.pulse2.sweep_muting,
        hardware_muting: state.pulse2.timer_period < 8 || state.pulse2.sweep_muting,
    };
    let triangle = TriangleSnapshot {
        output: state.triangle.output,
        linear: state.triangle.linear_counter,
        period: state.triangle.timer_period,
        length_counter: state.triangle.length_counter,
        length_active: state.triangle.length_counter > 0,
        length_halted: state.triangle.control,
        length_enabled: state.triangle.enabled,
    };
    let noise = NoiseSnapshot {
        output: state.noise.output,
        shift: state.noise.lfsr,
        period_cpu_cycles: state.noise.period_cpu_cycles,
        envelope_value: state.noise.envelope_value,
        envelope_loop: state.noise.halt,
        length_counter: state.noise.length_counter,
        length_active: state.noise.length_counter > 0,
        length_halted: state.noise.halt,
        length_enabled: state.noise.enabled,
    };
    let dmc = DmcSnapshot {
        output: state.dmc.output_level,
        active: state.dmc.bytes_remaining > 0,
        bytes_remaining: state.dmc.bytes_remaining,
        irq: state.dmc.irq_pending,
        rate_cpu_cycles: state.dmc.period_cpu_cycles,
    };
    let frame = FrameSnapshot {
        mode: match state.frame.mode {
            FrameMode::FourStep => "four_step".to_string(),
            FrameMode::FiveStep => "five_step".to_string(),
        },
        irq_inhibit: state.frame.irq_inhibit,
        irq: state.frame.frame_irq,
        cycle: state.frame.cycle_in_frame,
        reset_pending: state.frame.pending_write_cycle.is_some(),
    };
    StateSnapshot {
        pulse1,
        pulse2,
        triangle,
        noise,
        dmc,
        frame,
    }
}

struct ObservedScenario {
    reset_outputs: OutputsSnapshot,
    output_events: OutputEvents,
    output_event_counts: OutputEventCounts,
    output_event_digests: OutputEventDigests,
    status_reads: Vec<StatusReadEvent>,
    observations: Vec<ObservationEvent>,
    checkpoints: Vec<CheckpointEvent>,
    fetches: Vec<DmcFetch>,
    final_state: FinalStateEvent,
    invalid_reads: Vec<u16>,
}

fn record_transitions(
    cycle: u64,
    last: &mut OutputsSnapshot,
    current: &OutputsSnapshot,
    events: &mut OutputEvents,
) {
    if current.pulse1 != last.pulse1 {
        events.pulse1.push(LevelEvent {
            cycle,
            value: current.pulse1,
        });
    }
    if current.pulse2 != last.pulse2 {
        events.pulse2.push(LevelEvent {
            cycle,
            value: current.pulse2,
        });
    }
    if current.triangle != last.triangle {
        events.triangle.push(LevelEvent {
            cycle,
            value: current.triangle,
        });
    }
    if current.noise != last.noise {
        events.noise.push(LevelEvent {
            cycle,
            value: current.noise,
        });
    }
    if current.dmc != last.dmc {
        events.dmc.push(LevelEvent {
            cycle,
            value: current.dmc,
        });
    }
    *last = current.clone();
}

fn run_chip_scenario(
    scenario: &FixtureScenario,
    region: Region,
) -> Result<ObservedScenario, String> {
    let region_name = region.as_str();
    let (memory, invalid_reads) = FixedMemory::new(&scenario.dmc_memory);
    let (observer, fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(region, memory, observer);

    let initial_state = apu.digital_state();
    let mut last_outputs = outputs_from_state(&initial_state);
    let reset_outputs = last_outputs.clone();
    let mut output_events = OutputEvents {
        pulse1: Vec::new(),
        pulse2: Vec::new(),
        triangle: Vec::new(),
        noise: Vec::new(),
        dmc: Vec::new(),
    };
    let mut status_reads = Vec::new();
    let mut observations = Vec::new();
    let mut checkpoints = Vec::new();
    let mut op_index = 0usize;

    for cycle in 0..=scenario.end_cycle {
        if cycle > 0 {
            apu.advance_to(cycle).map_err(|error| {
                format!(
                    "scenario `{}` region {region_name}: advance_to({cycle}) failed: {error}",
                    scenario.id
                )
            })?;
        }
        while op_index < scenario.ops.len() && scenario.ops[op_index].cycle() == cycle {
            match &scenario.ops[op_index] {
                FixtureOp::Write { address, value, .. } => {
                    apu.write_register(cycle, *address, *value)
                        .map_err(|error| {
                            format!(
                                "scenario `{}` region {region_name}: write_register cycle {cycle} address ${address:04X} value 0x{value:02X}: {error}",
                                scenario.id
                            )
                        })?;
                }
                FixtureOp::Read {
                    open_bus, label, ..
                } => {
                    let value = apu
                        .read_register(cycle, 0x4015, *open_bus)
                        .map_err(|error| {
                            format!(
                                "scenario `{}` region {region_name}: read_register cycle {cycle}: {error}",
                                scenario.id
                            )
                        })?;
                    status_reads.push(StatusReadEvent {
                        cycle,
                        label: label.clone(),
                        open_bus: *open_bus,
                        value,
                    });
                }
                FixtureOp::Observe { label, .. } => {
                    let state = apu.digital_state();
                    observations.push(ObservationEvent {
                        cycle,
                        label: label.clone(),
                        status_peek: peek_status_4015(&state, 0),
                        outputs: outputs_from_state(&state),
                    });
                }
                FixtureOp::Checkpoint { label, .. } => {
                    let state = apu.digital_state();
                    checkpoints.push(CheckpointEvent {
                        cycle,
                        label: label.clone(),
                        status_peek: peek_status_4015(&state, 0),
                        state: snapshot_from_state(&state),
                    });
                }
            }
            op_index += 1;
        }
        let state = apu.digital_state();
        let outputs = outputs_from_state(&state);
        record_transitions(cycle, &mut last_outputs, &outputs, &mut output_events);
    }
    if op_index != scenario.ops.len() {
        return Err(format!(
            "scenario `{}` region {region_name}: not all operations applied",
            scenario.id
        ));
    }
    let final_digital = apu.digital_state();
    let final_state = FinalStateEvent {
        cycle: scenario.end_cycle,
        status_peek: peek_status_4015(&final_digital, 0),
        outputs: outputs_from_state(&final_digital),
        state: snapshot_from_state(&final_digital),
    };
    let output_event_counts = OutputEventCounts {
        pulse1: output_events.pulse1.len(),
        pulse2: output_events.pulse2.len(),
        triangle: output_events.triangle.len(),
        noise: output_events.noise.len(),
        dmc: output_events.dmc.len(),
    };
    let output_event_digests = OutputEventDigests {
        pulse1_sha256: json_sha256(&output_events.pulse1),
        pulse2_sha256: json_sha256(&output_events.pulse2),
        triangle_sha256: json_sha256(&output_events.triangle),
        noise_sha256: json_sha256(&output_events.noise),
        dmc_sha256: json_sha256(&output_events.dmc),
    };
    Ok(ObservedScenario {
        reset_outputs,
        output_events,
        output_event_counts,
        output_event_digests,
        status_reads,
        observations,
        checkpoints,
        fetches: fetches.borrow().clone(),
        final_state,
        invalid_reads: invalid_reads.borrow().clone(),
    })
}

fn push_mismatch<T: PartialEq + Serialize>(
    mismatches: &mut Vec<String>,
    context: &str,
    field: &str,
    expected: &T,
    observed: &T,
) {
    if expected != observed {
        mismatches.push(format!(
            "{context} field={field} expected={} observed={}",
            compact(expected),
            compact(observed)
        ));
    }
}

fn compare_results(
    artifact: &LoadedArtifacts,
    scenario: &FixtureScenario,
    region: &str,
    expected: &ExpectedScenarioResult,
) -> Vec<String> {
    let region_value = if region == "ntsc" {
        Region::Ntsc
    } else {
        Region::Pal
    };
    let observed = match run_chip_scenario(scenario, region_value) {
        Ok(observed) => observed,
        Err(error) => {
            return vec![format!(
                "scenario={} region={region} run_error={error}",
                scenario.id
            )];
        }
    };
    let mut mismatches = Vec::new();
    let context = format!("scenario={} region={region}", scenario.id);
    if !observed.invalid_reads.is_empty() {
        mismatches.push(format!(
            "{context} field=invalid_dmc_memory_reads observed={:?}",
            observed.invalid_reads
        ));
    }
    push_mismatch(
        &mut mismatches,
        &context,
        "reset_outputs",
        &expected.reset_outputs,
        &observed.reset_outputs,
    );
    push_mismatch(
        &mut mismatches,
        &context,
        "output_event_counts",
        &expected.output_event_counts,
        &observed.output_event_counts,
    );
    push_mismatch(
        &mut mismatches,
        &context,
        "output_event_digests",
        &expected.output_event_digests,
        &observed.output_event_digests,
    );
    if expected.output_events_included {
        push_mismatch(
            &mut mismatches,
            &context,
            "output_events",
            &expected.output_events,
            &observed.output_events,
        );
    }
    push_mismatch(
        &mut mismatches,
        &context,
        "status_reads",
        &expected.status_reads,
        &observed.status_reads,
    );
    push_mismatch(
        &mut mismatches,
        &context,
        "observations",
        &expected.observations,
        &observed.observations,
    );
    push_mismatch(
        &mut mismatches,
        &context,
        "checkpoints",
        &expected.checkpoints,
        &observed.checkpoints,
    );
    push_mismatch(
        &mut mismatches,
        &context,
        "final_state",
        &expected.final_state,
        &observed.final_state,
    );

    if expected.fetch_completions.len() != observed.fetches.len() {
        mismatches.push(format!(
            "{context} field=fetch_completions length expected={} observed={}",
            expected.fetch_completions.len(),
            observed.fetches.len()
        ));
    }
    let max_len = expected.fetch_completions.len().max(observed.fetches.len());
    for index in 0..max_len {
        match (
            expected.fetch_completions.get(index),
            observed.fetches.get(index),
        ) {
            (Some(expected_fetch), Some(observed_fetch)) => {
                if expected_fetch.cycle != observed_fetch.cpu_cycle
                    || expected_fetch.address != observed_fetch.address
                {
                    mismatches.push(format!(
                        "{context} field=fetch_completions index={index} expected=(cycle={}, address=${:04X}, byte=0x{:02X}, kind={}) observed=(cycle={}, address=${:04X})",
                        expected_fetch.cycle,
                        expected_fetch.address,
                        expected_fetch.byte,
                        expected_fetch.kind,
                        observed_fetch.cpu_cycle,
                        observed_fetch.address
                    ));
                }
                let fixture_byte = read_memory_byte(&scenario.dmc_memory, expected_fetch.address);
                if fixture_byte != Some(expected_fetch.byte) {
                    mismatches.push(format!(
                        "{context} field=fetch_completions index={index} fixture_byte_mismatch address=${:04X} expected_byte=0x{:02X} fixture={:?}",
                        expected_fetch.address, expected_fetch.byte, fixture_byte
                    ));
                }
            }
            (Some(expected_fetch), None) => mismatches.push(format!(
                "{context} field=fetch_completions index={index} expected=(cycle={}, address=${:04X}, kind={}) observed=<missing>",
                expected_fetch.cycle, expected_fetch.address, expected_fetch.kind
            )),
            (None, Some(observed_fetch)) => mismatches.push(format!(
                "{context} field=fetch_completions index={index} expected=<missing> observed=(cycle={}, address=${:04X})",
                observed_fetch.cpu_cycle, observed_fetch.address
            )),
            (None, None) => {}
        }
    }
    let _ = &artifact.fixture_sha256;
    let _ = &artifact.expected_sha256;
    mismatches
}

#[test]
fn artifacts_validate_schema_order_counts_and_hashes() {
    let artifacts = load_artifacts().expect("load artifacts");
    assert_eq!(artifacts.fixture.schema_version, FIXTURE_SCHEMA_VERSION);
    assert_eq!(
        artifacts.expected.output_schema_version,
        OUTPUT_SCHEMA_VERSION
    );
    assert_eq!(
        artifacts.expected.results.len(),
        artifacts.fixture.scenarios.len() * 2
    );
    assert_eq!(artifacts.fixture_sha256, FIXTURE_SHA256);
    assert_eq!(artifacts.expected_sha256, EXPECTED_OUTPUT_SHA256);
}

#[test]
fn digital_reference_surfaces_match_chipcomposer_exactly() {
    let artifacts = load_artifacts().expect("load artifacts");
    let mut mismatches = Vec::new();
    for (index, scenario) in artifacts.fixture.scenarios.iter().enumerate() {
        for (region_index, region) in ["ntsc", "pal"].iter().enumerate() {
            let expected = &artifacts.expected.results[index * 2 + region_index];
            mismatches.extend(compare_results(&artifacts, scenario, region, expected));
        }
    }
    if !mismatches.is_empty() {
        panic!(
            "{} digital reference mismatch(es):\n{}",
            mismatches.len(),
            mismatches.join("\n")
        );
    }
}

fn isqrt_u128(value: u128) -> u128 {
    if value == 0 {
        return 0;
    }
    let mut x = value;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

fn compute_mixer_metrics_with_production(pulse_table: &[u16], tnd_table: &[u16]) -> MixerMetrics {
    assert_eq!(pulse_table.len(), 31);
    assert_eq!(tnd_table.len(), 203);
    let mut combinations = 0u64;
    let mut max_abs_delta = 0u32;
    let mut sum_abs_delta = 0u64;
    let mut sum_squared_delta = 0u64;
    let mut max_relative_delta_ppm = 0u64;
    let mut sum_relative_delta_ppm = 0u64;
    let mut sum_squared_relative_delta_ppm = 0u64;
    let mut exact_match_count = 0u64;
    let mut sx = 0u64;
    let mut sy = 0u64;
    let mut sxx = 0u64;
    let mut syy = 0u64;
    let mut sxy = 0u64;
    for p1 in 0..=15u8 {
        for p2 in 0..=15u8 {
            let p_q16 = u32::from(pulse_table[usize::from(p1 + p2)]);
            for triangle in 0..=15u8 {
                for noise in 0..=15u8 {
                    for dmc in 0..=127u8 {
                        let tnd_index =
                            usize::from(triangle) * 3 + usize::from(noise) * 2 + usize::from(dmc);
                        let q16 = (p_q16 + u32::from(tnd_table[tnd_index])) as u16;
                        let rs = ((u64::from(q16) * 32_767) / 65_536) as i16;
                        let chip = mix_channels(p1, p2, triangle, noise, dmc);
                        let x = i64::from(chip);
                        let y = i64::from(rs);
                        let delta = (x - y).unsigned_abs();
                        if delta > u64::from(max_abs_delta) {
                            max_abs_delta = delta as u32;
                        }
                        sum_abs_delta += delta;
                        sum_squared_delta += delta * delta;
                        if delta == 0 {
                            exact_match_count += 1;
                        }
                        let denom = x.max(y) as u64;
                        let rel = (delta * 1_000_000).checked_div(denom).unwrap_or(0);
                        if rel > max_relative_delta_ppm {
                            max_relative_delta_ppm = rel;
                        }
                        sum_relative_delta_ppm += rel;
                        sum_squared_relative_delta_ppm += rel * rel;
                        let xu = chip as u64;
                        let yu = rs as u64;
                        sx += xu;
                        sy += yu;
                        sxx += xu * xu;
                        syy += yu * yu;
                        sxy += xu * yu;
                        combinations += 1;
                    }
                }
            }
        }
    }
    assert_eq!(combinations, 8_388_608);
    let mean_abs_delta_micros = sum_abs_delta * 1_000_000 / combinations;
    let mean_square_scaled =
        u128::from(sum_squared_delta) * 1_000_000_000_000u128 / u128::from(combinations);
    let rms_delta_micros = isqrt_u128(mean_square_scaled) as u64;
    let mean_relative_delta_ppm = sum_relative_delta_ppm / combinations;
    let rms_relative_delta_ppm =
        isqrt_u128(u128::from(sum_squared_relative_delta_ppm) / u128::from(combinations)) as u64;
    let n = i128::from(combinations);
    let sx_i = i128::from(sx);
    let sy_i = i128::from(sy);
    let covariance = n * i128::from(sxy) - sx_i * sy_i;
    let var_x = n * i128::from(sxx) - sx_i * sx_i;
    let var_y = n * i128::from(syy) - sy_i * sy_i;
    let correlation = if var_x == 0 || var_y == 0 {
        0.0
    } else {
        (covariance as f64) / ((var_x as f64) * (var_y as f64)).sqrt()
    };
    let correlation_ppb = (correlation * 1_000_000_000.0).floor() as i64;
    MixerMetrics {
        combinations,
        max_abs_delta,
        sum_abs_delta,
        mean_abs_delta_micros,
        sum_squared_delta,
        rms_delta_micros,
        max_relative_delta_ppm,
        mean_relative_delta_ppm,
        rms_relative_delta_ppm,
        exact_match_count,
        correlation_ppb,
    }
}

#[test]
fn mixer_quantitative_bounds_hold_exhaustively_with_production_formula() {
    let artifacts = load_artifacts().expect("load artifacts");
    let mixer = &artifacts.expected.mixer_comparison;
    let observed = compute_mixer_metrics_with_production(
        &mixer.tables.pulse_table_q16,
        &mixer.tables.tnd_table_q16,
    );
    assert_eq!(
        observed, mixer.metrics,
        "production mixer metrics changed relative to pinned quantitative reference metrics"
    );
    let bounds = &mixer.bounds;
    assert!(
        observed.max_abs_delta <= bounds.max_abs_delta,
        "max_abs_delta {} exceeds pinned bound {}",
        observed.max_abs_delta,
        bounds.max_abs_delta
    );
    assert!(
        observed.mean_abs_delta_micros <= bounds.max_mean_abs_delta_micros,
        "mean_abs_delta_micros {} exceeds bound {}",
        observed.mean_abs_delta_micros,
        bounds.max_mean_abs_delta_micros
    );
    assert!(
        observed.rms_delta_micros <= bounds.max_rms_delta_micros,
        "rms_delta_micros {} exceeds bound {}",
        observed.rms_delta_micros,
        bounds.max_rms_delta_micros
    );
    assert!(
        observed.max_relative_delta_ppm <= bounds.max_relative_delta_ppm,
        "max_relative_delta_ppm {} exceeds bound {}",
        observed.max_relative_delta_ppm,
        bounds.max_relative_delta_ppm
    );
    assert!(
        observed.mean_relative_delta_ppm <= bounds.max_mean_relative_delta_ppm,
        "mean_relative_delta_ppm {} exceeds bound {}",
        observed.mean_relative_delta_ppm,
        bounds.max_mean_relative_delta_ppm
    );
    assert!(
        observed.rms_relative_delta_ppm <= bounds.max_rms_relative_delta_ppm,
        "rms_relative_delta_ppm {} exceeds bound {}",
        observed.rms_relative_delta_ppm,
        bounds.max_rms_relative_delta_ppm
    );
    assert!(
        observed.exact_match_count >= bounds.min_exact_match_count,
        "exact_match_count {} below bound {}",
        observed.exact_match_count,
        bounds.min_exact_match_count
    );
    assert!(
        observed.correlation_ppb >= bounds.min_correlation_ppb,
        "correlation_ppb {} below bound {}",
        observed.correlation_ppb,
        bounds.min_correlation_ppb
    );
    assert_eq!(observed.combinations, 8_388_608);
}

#[test]
fn shared_algorithm_pcm_matches_chipcomposer_exactly() {
    let artifacts = load_artifacts().expect("load artifacts");
    let pcm_fixture = &artifacts.fixture.pcm_fixture;
    let mut mismatches = Vec::new();
    let mut index = 0usize;
    for region in [Region::Ntsc, Region::Pal] {
        let region_name = region.as_str();
        for &sample_rate in &pcm_fixture.sample_rates {
            for mode in &pcm_fixture.modes {
                let expected = &artifacts.expected.pcm_comparison.results[index];
                index += 1;
                let (memory, invalid_reads) = FixedMemory::new(&pcm_fixture.dmc_memory);
                let (observer, _fetches) = RecordingObserver::new();
                let mut apu =
                    Apu::with_dmc_memory_and_sample_rate(region, memory, observer, sample_rate);
                for write in &pcm_fixture.writes {
                    if let Err(error) = apu.write_register(write.cycle, write.address, write.value)
                    {
                        mismatches.push(format!(
                            "pcm region={region_name} rate={sample_rate} mode={mode} write ${:04X} cycle {}: {error}",
                            write.address, write.cycle
                        ));
                    }
                }
                apu.set_rendering_mode(match mode.as_str() {
                    "trace" => RenderingMode::Trace,
                    "band_limited_box4" => RenderingMode::BandLimitedBox4,
                    other => panic!("unsupported mode `{other}`"),
                });
                let mut pcm = vec![0i16; pcm_fixture.frames as usize];
                apu.render_mono_frames(&mut pcm);
                let mut bytes = Vec::with_capacity(pcm.len() * 2);
                for sample in &pcm {
                    bytes.extend_from_slice(&sample.to_le_bytes());
                }
                let hash = sha256_hex(&bytes);
                let context = format!("pcm region={region_name} rate={sample_rate} mode={mode}");
                if expected.region != region_name
                    || expected.sample_rate != sample_rate
                    || expected.mode != *mode
                    || expected.frames != pcm_fixture.frames
                {
                    mismatches.push(format!(
                        "{context} metadata expected=(region={}, rate={}, mode={}, frames={}) fixture_frames={}",
                        expected.region,
                        expected.sample_rate,
                        expected.mode,
                        expected.frames,
                        pcm_fixture.frames
                    ));
                }
                if expected.pcm_sha256 != hash {
                    mismatches.push(format!(
                        "{context} pcm_sha256 expected={} observed={}",
                        expected.pcm_sha256, hash
                    ));
                }
                if expected.pcm != pcm {
                    let first_diff = expected
                        .pcm
                        .iter()
                        .zip(pcm.iter())
                        .enumerate()
                        .find(|(_, (expected, observed))| expected != observed);
                    mismatches.push(format!(
                        "{context} pcm_values_differ first_diff={:?} expected_len={} observed_len={}",
                        first_diff,
                        expected.pcm.len(),
                        pcm.len()
                    ));
                }
                let invalid = invalid_reads.borrow().clone();
                if !invalid.is_empty() {
                    mismatches.push(format!("{context} invalid_dmc_memory_reads={invalid:?}"));
                }
            }
        }
    }
    if !mismatches.is_empty() {
        panic!(
            "{} PCM reference mismatch(es):\n{}",
            mismatches.len(),
            mismatches.join("\n")
        );
    }
}
