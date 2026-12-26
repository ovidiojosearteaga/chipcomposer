//! Internal M2 local-only non-driver non-CPU-schedule reference projection fixture (v2).
//!
//! This additive fixture preserves the v1 ordered operation sequence and uses
//! only Phase 2B manual timeline construction and offline rendering. It does
//! not compile a domain project, select a hardware reset/cycle-origin mapping,
//! or claim an external APU-reference pass or M2 acceptance. Its expected
//! values are local v2 own-goldens only.
//!
//! 2026-12-26 C2-D2/C2-D3 golden refresh (causal, not arbitrary):
//! fixture SHA-256 changed `eb4d60e75e59f8c8d8e1088ce057236c3d8a3bf6636762d65b1a7e8aef9a1063`
//! -> `0d43b04bf02defe8dc1fb8266bfb316ffa9dcd3a38459f742089dd1dcea4ca38`.
//! Changed expected fields are triangle reset output `0 -> 15`, triangle
//! timer free-run checkpoint counters/outputs, noise `$400E` countdown-
//! preservation checkpoint timer/LFSR/output, and resulting Trace/Box4 PCM
//! hashes/metrics. Unchanged: timeline content hashes, events, render window,
//! DMC image, operation sequence, and pulse1/pulse2/DMC/frame checkpoints. The
//! refresh is causally required by the approved C2-D2/C2-D3 production
//! corrections.

use nes_apu::NoiseLfsrMode;
use nes_engine::{
    ApuOperation, ApuOperationKind, RenderRequest, RenderingMode, SeekPolicy, Timeline,
    TimelineContext, render_offline,
};
use nes_hardware::{FrameMode, Region, cpu_clock_rate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FIXTURE_JSON: &str =
    include_str!("fixtures/m2_representative_composition_v2/composition.json");
const FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/m2_representative_composition_v2/composition.json"
);
const SCHEMA: &str = "chipcomposer.m2-manual-composition.v2";
const FIXTURE_ID: &str = "m2_representative_composition_v2";
const FIRST_WRITABLE_CYCLE: u64 = 13;
const EXPECTED_OPERATION_COUNT: usize = 110;
const REPEATED_PHRASE_OFFSET: u64 = 800_000;
const EXPECTED_DMC_BASE_ADDRESS: u16 = 49_152;
const EXPECTED_DMC_LENGTH: usize = 33;
const EXPECTED_DMC_BYTES_HEX: &str =
    "aa55f00fcc330af5807f00ff9669a55a3cc312ed817e42bd24db18e7c03f55aa01";
const EXPECTED_DMC_SHA256: &str =
    "2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5";
const EXPECTED_OPERATION_SEQUENCE_SHA256: &str =
    "224d423baa5a67545a9dc9e9fb61b30a021ef6c02702a445023a7249965f822f";

#[derive(Debug, Deserialize)]
struct Fixture {
    schema: String,
    fixture_id: String,
    status: String,
    provenance: Provenance,
    description: Description,
    cycle_schedule_projection: CycleScheduleProjection,
    reset_initial_state: ResetInitialState,
    same_cycle_order: String,
    reference_adapter_contract: ReferenceAdapterContract,
    dmc_image: DmcImage,
    render_window: RenderWindow,
    events: Vec<FixtureEvent>,
    regions: Vec<RegionFixture>,
}

#[derive(Debug, Deserialize)]
struct Provenance {
    origin: String,
    oracle_status: String,
}

#[derive(Debug, Deserialize)]
struct Description {
    summary: String,
    form: Vec<FormSegment>,
    loop_and_tail_note: String,
}

#[derive(Debug, Deserialize)]
struct FormSegment {
    id: String,
    start_cycle: u64,
    end_cycle: u64,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CycleScheduleProjection {
    classification: String,
    purpose: String,
    first_writable_cpu_cycle: u64,
    first_writable_origin_note: String,
    cpu_visible_rule: String,
    projection_rule: String,
}

#[derive(Debug, Deserialize)]
struct ResetInitialState {
    model: String,
    classification: String,
    start_cycle: u64,
    initial_policy: String,
    frame_counter_policy: String,
    cycle_origin_policy: String,
}

#[derive(Debug, Deserialize)]
struct ReferenceAdapterContract {
    event_order: String,
    dmc_memory: String,
    checkpoint_meaning: String,
    pcm_hash: String,
    scope: String,
}

#[derive(Debug, Deserialize)]
struct DmcImage {
    base_address: u16,
    byte_length: usize,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct RenderWindow {
    sample_rate_hz: u32,
    start_cycle: u64,
    rendering_mode: String,
    loop_enabled: bool,
    window_coverage: String,
}

#[derive(Debug, Deserialize)]
struct FixtureEvent {
    cycle: u64,
    kind: String,
    address: Option<String>,
    value: Option<String>,
    open_bus: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RegionFixture {
    region: String,
    declared_end_cycle: u64,
    frames: u64,
    timeline_content_hash: String,
    trace: TraceExpected,
    checkpoints: Vec<DigitalSnapshot>,
    provisional_band_limited_box4: Option<ProvisionalBox4>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct TraceExpected {
    pcm_sha256: String,
    nonzero_frames: u64,
    peak_abs: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ProvisionalBox4 {
    status: String,
    rendering_mode: String,
    pcm_sha256: String,
    nonzero_frames: u64,
    peak_abs: i32,
    sum_squares: u64,
    samples_differing_from_trace: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct DigitalSnapshot {
    label: String,
    cycle: u64,
    pulse1: PulseSnapshot,
    pulse2: PulseSnapshot,
    triangle: TriangleSnapshot,
    noise: NoiseSnapshot,
    dmc: DmcSnapshot,
    frame: FrameSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PulseSnapshot {
    enabled: bool,
    halt: bool,
    constant_volume: bool,
    volume: u8,
    envelope_value: u8,
    envelope_start: bool,
    envelope_divider: u8,
    envelope_decay: u8,
    duty: u8,
    duty_step: u8,
    timer_period: u16,
    timer_counter: u16,
    length_counter: u8,
    sweep_enabled: bool,
    sweep_negate: bool,
    sweep_shift: u8,
    sweep_target: i32,
    sweep_muting: bool,
    output: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct TriangleSnapshot {
    enabled: bool,
    control: bool,
    linear_reload_value: u8,
    linear_counter: u8,
    linear_reload_flag: bool,
    length_counter: u8,
    timer_period: u16,
    timer_counter: u16,
    sequence_step: u8,
    output: u8,
    sequence_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct NoiseSnapshot {
    enabled: bool,
    halt: bool,
    constant_volume: bool,
    volume: u8,
    envelope_value: u8,
    envelope_start: bool,
    envelope_divider: u8,
    envelope_decay: u8,
    mode: String,
    period_index: u8,
    period_cpu_cycles: u16,
    timer_counter: u16,
    length_counter: u8,
    lfsr: u16,
    output: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct DmcSnapshot {
    enabled: bool,
    irq_enabled: bool,
    loop_enabled: bool,
    rate_index: u8,
    period_cpu_cycles: u16,
    timer_counter: u16,
    output_level: u8,
    sample_address: u16,
    sample_length_bytes: u16,
    current_address: u16,
    bytes_remaining: u16,
    buffer_byte: Option<u8>,
    bits_remaining: u8,
    shift_register: u8,
    silence_clocks_remaining: u8,
    irq_pending: bool,
    silence: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FrameSnapshot {
    mode: String,
    irq_inhibit: bool,
    frame_irq: bool,
    cycle_in_frame: u64,
    next_step: usize,
    pending_write_cycle: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PcmMetrics {
    nonzero_frames: u64,
    peak_abs: i32,
    sum_squares: u64,
}

fn parse_hex_u8(value: &str) -> u8 {
    let trimmed = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u8::from_str_radix(trimmed, 16)
        .unwrap_or_else(|error| panic!("invalid u8 hex {value}: {error}"))
}

fn parse_hex_u16(value: &str) -> u16 {
    let trimmed = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u16::from_str_radix(trimmed, 16)
        .unwrap_or_else(|error| panic!("invalid u16 hex {value}: {error}"))
}

fn parse_region(name: &str) -> Region {
    match name {
        "ntsc" => Region::Ntsc,
        "pal" => Region::Pal,
        other => panic!("unsupported region {other}"),
    }
}

fn pcm_sha256(pcm: &[i16]) -> String {
    let mut hasher = Sha256::new();
    for sample in pcm {
        hasher.update(sample.to_le_bytes());
    }
    hex::encode(hasher.finalize())
}

fn pcm_metrics(pcm: &[i16]) -> PcmMetrics {
    let mut nonzero_frames = 0u64;
    let mut peak_abs = 0i32;
    let mut sum_squares = 0u64;
    for sample in pcm {
        let value = i32::from(*sample);
        if value != 0 {
            nonzero_frames += 1;
        }
        peak_abs = peak_abs.max(value.abs());
        let wide = i64::from(value);
        sum_squares += (wide * wide) as u64;
    }
    PcmMetrics {
        nonzero_frames,
        peak_abs,
        sum_squares,
    }
}

fn operation_sequence_sha256(operations: &[ApuOperation]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-m2-operation-sequence-v1\n");
    for operation in operations {
        match &operation.kind {
            ApuOperationKind::Write { address, value } => {
                hasher.update([0u8]);
                hasher.update(address.to_le_bytes());
                hasher.update([*value]);
            }
            ApuOperationKind::ReadStatus { open_bus } => {
                hasher.update([1u8]);
                hasher.update([*open_bus]);
            }
            other => panic!("unexpected operation kind in operation sequence: {other:?}"),
        }
    }
    hex::encode(hasher.finalize())
}

fn assert_dmc_image_unchanged(fixture: &Fixture, dmc_bytes: &[u8]) {
    assert_eq!(
        fixture.dmc_image.base_address, EXPECTED_DMC_BASE_ADDRESS,
        "DMC base address changed"
    );
    assert_eq!(
        fixture.dmc_image.byte_length, EXPECTED_DMC_LENGTH,
        "DMC byte length changed"
    );
    assert_eq!(
        fixture.dmc_image.bytes_hex, EXPECTED_DMC_BYTES_HEX,
        "DMC fixed bytes changed"
    );
    assert_eq!(
        fixture.dmc_image.sha256, EXPECTED_DMC_SHA256,
        "DMC SHA-256 metadata changed"
    );
    assert_eq!(
        dmc_bytes.len(),
        EXPECTED_DMC_LENGTH,
        "decoded DMC byte length changed"
    );
    assert_eq!(
        hex::encode(Sha256::digest(dmc_bytes)),
        EXPECTED_DMC_SHA256,
        "decoded DMC bytes changed"
    );
}

fn assert_event_schedule_projection(fixture: &Fixture, timeline: &Timeline) {
    assert_eq!(
        fixture.events.len(),
        EXPECTED_OPERATION_COUNT,
        "fixture event count changed"
    );
    assert_eq!(
        timeline.operations().len(),
        EXPECTED_OPERATION_COUNT,
        "timeline operation count changed"
    );

    let operations = timeline.operations();
    let first = operations.first().expect("fixture has operations");
    assert_eq!(
        first.cpu_cycle, FIRST_WRITABLE_CYCLE,
        "first CPU-visible operation must use the probe's observed first-writable origin"
    );
    assert!(
        matches!(first.kind, ApuOperationKind::Write { .. }),
        "first operation must remain the initial write"
    );
    assert!(
        operations.iter().all(|operation| operation.cpu_cycle != 0),
        "no CPU-visible operation may be scheduled at cycle 0"
    );
    assert!(
        operations.iter().all(|operation| !(operation.cpu_cycle == 0
            && matches!(operation.kind, ApuOperationKind::Write { .. }))),
        "no write may be scheduled at cycle 0"
    );
    for (index, pair) in operations.windows(2).enumerate() {
        assert!(
            pair[0].cpu_cycle < pair[1].cpu_cycle,
            "CPU-visible cycles are not strictly increasing at operation {index}"
        );
    }
    assert_eq!(
        operation_sequence_sha256(operations),
        EXPECTED_OPERATION_SEQUENCE_SHA256,
        "operation kind/address/value/order sequence changed"
    );

    for event in &fixture.events {
        assert!(
            fixture.description.form.iter().any(
                |segment| segment.start_cycle <= event.cycle && event.cycle < segment.end_cycle
            ),
            "event at cycle {} lies outside the declared form segments",
            event.cycle
        );
    }
    for region in &fixture.regions {
        assert!(
            operations
                .iter()
                .all(|operation| operation.cpu_cycle <= region.declared_end_cycle),
            "operation lies beyond declared end cycle for {}",
            region.region
        );
    }

    let a1_end = 800_000;
    let a2_end = 1_600_000;
    let a1: Vec<&FixtureEvent> = fixture
        .events
        .iter()
        .filter(|event| event.cycle < a1_end)
        .collect();
    let a2: Vec<&FixtureEvent> = fixture
        .events
        .iter()
        .filter(|event| event.cycle >= a1_end && event.cycle < a2_end)
        .collect();
    assert_eq!(a1.len(), 37, "unexpected A1 event count");
    assert_eq!(a2.len(), 33, "unexpected A2 event count");
    let one_time_setup = ["0x4017", "0x4011", "0x4012", "0x4013"];
    for (index, expected_address) in one_time_setup.iter().enumerate() {
        assert_eq!(
            a1[index].address.as_deref(),
            Some(*expected_address),
            "one-time setup order changed at {index}"
        );
        assert_eq!(
            a1[index].cycle,
            FIRST_WRITABLE_CYCLE + index as u64,
            "one-time setup cycle changed at {index}"
        );
    }
    assert!(
        a2.iter()
            .all(|event| !one_time_setup.contains(&event.address.as_deref().unwrap_or(""))),
        "one-time setup must not repeat in A2"
    );
    for (index, (a1_event, a2_event)) in a1[4..].iter().zip(a2.iter()).enumerate() {
        assert_eq!(
            a2_event.kind, a1_event.kind,
            "A2 operation kind differs from A1 at {index}"
        );
        assert_eq!(
            a2_event.address, a1_event.address,
            "A2 operation address differs from A1 at {index}"
        );
        assert_eq!(
            a2_event.value, a1_event.value,
            "A2 operation value differs from A1 at {index}"
        );
        assert_eq!(
            a2_event.open_bus, a1_event.open_bus,
            "A2 operation open_bus differs from A1 at {index}"
        );
        assert_eq!(
            a2_event.cycle,
            a1_event.cycle + REPEATED_PHRASE_OFFSET,
            "A2 operation cycle must repeat A1 at +800000 at {index}"
        );
    }
}

fn build_timeline(fixture: &Fixture, region: Region) -> Timeline {
    let dmc_bytes = hex::decode(&fixture.dmc_image.bytes_hex).expect("valid DMC hex");
    assert_dmc_image_unchanged(fixture, &dmc_bytes);

    let mut builder = Timeline::builder(region);
    builder.dmc_memory(fixture.dmc_image.base_address, dmc_bytes);
    for event in &fixture.events {
        match event.kind.as_str() {
            "write" => {
                let address = parse_hex_u16(
                    event
                        .address
                        .as_deref()
                        .expect("write event has an address"),
                );
                let value = parse_hex_u8(event.value.as_deref().expect("write event has a value"));
                builder.write(event.cycle, address, value);
            }
            "read_status" => {
                let open_bus =
                    parse_hex_u8(event.open_bus.as_deref().expect("status read has open_bus"));
                builder.read_status(event.cycle, open_bus);
            }
            other => panic!("unsupported fixture event kind {other}"),
        }
    }
    let timeline = builder.build().expect("valid manual timeline fixture");

    assert_eq!(timeline.region(), region);
    assert!(timeline.loop_range().is_none());
    assert_eq!(timeline.operations().len(), fixture.events.len());
    for (index, (operation, event)) in timeline
        .operations()
        .iter()
        .zip(&fixture.events)
        .enumerate()
    {
        assert_eq!(
            operation.cpu_cycle, event.cycle,
            "operation {index} cycle order changed"
        );
        match (&operation.kind, event.kind.as_str()) {
            (ApuOperationKind::Write { address, value }, "write") => {
                assert_eq!(
                    *address,
                    parse_hex_u16(event.address.as_deref().expect("write address")),
                    "operation {index} address order changed"
                );
                assert_eq!(
                    *value,
                    parse_hex_u8(event.value.as_deref().expect("write value")),
                    "operation {index} value order changed"
                );
            }
            (ApuOperationKind::ReadStatus { open_bus }, "read_status") => {
                assert_eq!(
                    *open_bus,
                    parse_hex_u8(event.open_bus.as_deref().expect("status open_bus")),
                    "operation {index} read_status order changed"
                );
            }
            _ => panic!("operation {index} kind changed"),
        }
    }
    assert_event_schedule_projection(fixture, &timeline);
    timeline
}

fn pulse_snapshot(state: &nes_apu::PulseState) -> PulseSnapshot {
    PulseSnapshot {
        enabled: state.enabled,
        halt: state.halt,
        constant_volume: state.constant_volume,
        volume: state.volume,
        envelope_value: state.envelope_value,
        envelope_start: state.envelope_start,
        envelope_divider: state.envelope_divider,
        envelope_decay: state.envelope_decay,
        duty: state.duty,
        duty_step: state.duty_step,
        timer_period: state.timer_period,
        timer_counter: state.timer_counter,
        length_counter: state.length_counter,
        sweep_enabled: state.sweep_enabled,
        sweep_negate: state.sweep_negate,
        sweep_shift: state.sweep_shift,
        sweep_target: state.sweep_target,
        sweep_muting: state.sweep_muting,
        output: state.output,
    }
}

fn observe_snapshot(
    timeline: &Timeline,
    sample_rate: u32,
    label: &str,
    cycle: u64,
) -> DigitalSnapshot {
    let mut context = TimelineContext::new(timeline.clone(), sample_rate, false);
    context.seek_with_policy(cycle, SeekPolicy::ReplayFromStart);
    let state = context.digital_state();
    assert_eq!(state.cpu_cycle, cycle);
    DigitalSnapshot {
        label: label.to_owned(),
        cycle,
        pulse1: pulse_snapshot(&state.pulse1),
        pulse2: pulse_snapshot(&state.pulse2),
        triangle: TriangleSnapshot {
            enabled: state.triangle.enabled,
            control: state.triangle.control,
            linear_reload_value: state.triangle.linear_reload_value,
            linear_counter: state.triangle.linear_counter,
            linear_reload_flag: state.triangle.linear_reload_flag,
            length_counter: state.triangle.length_counter,
            timer_period: state.triangle.timer_period,
            timer_counter: state.triangle.timer_counter,
            sequence_step: state.triangle.sequence_step,
            output: state.triangle.output,
            sequence_active: state.triangle.sequence_active,
        },
        noise: NoiseSnapshot {
            enabled: state.noise.enabled,
            halt: state.noise.halt,
            constant_volume: state.noise.constant_volume,
            volume: state.noise.volume,
            envelope_value: state.noise.envelope_value,
            envelope_start: state.noise.envelope_start,
            envelope_divider: state.noise.envelope_divider,
            envelope_decay: state.noise.envelope_decay,
            mode: match state.noise.mode {
                NoiseLfsrMode::Normal => "normal",
                NoiseLfsrMode::Short => "short",
            }
            .to_owned(),
            period_index: state.noise.period_index,
            period_cpu_cycles: state.noise.period_cpu_cycles,
            timer_counter: state.noise.timer_counter,
            length_counter: state.noise.length_counter,
            lfsr: state.noise.lfsr,
            output: state.noise.output,
        },
        dmc: DmcSnapshot {
            enabled: state.dmc.enabled,
            irq_enabled: state.dmc.irq_enabled,
            loop_enabled: state.dmc.loop_enabled,
            rate_index: state.dmc.rate_index,
            period_cpu_cycles: state.dmc.period_cpu_cycles,
            timer_counter: state.dmc.timer_counter,
            output_level: state.dmc.output_level,
            sample_address: state.dmc.sample_address,
            sample_length_bytes: state.dmc.sample_length_bytes,
            current_address: state.dmc.current_address,
            bytes_remaining: state.dmc.bytes_remaining,
            buffer_byte: state.dmc.buffer_byte,
            bits_remaining: state.dmc.bits_remaining,
            shift_register: state.dmc.shift_register,
            silence_clocks_remaining: state.dmc.silence_clocks_remaining,
            irq_pending: state.dmc.irq_pending,
            silence: state.dmc.silence,
        },
        frame: FrameSnapshot {
            mode: match state.frame.mode {
                FrameMode::FourStep => "four_step",
                FrameMode::FiveStep => "five_step",
            }
            .to_owned(),
            irq_inhibit: state.frame.irq_inhibit,
            frame_irq: state.frame.frame_irq,
            cycle_in_frame: state.frame.cycle_in_frame,
            next_step: state.frame.next_step,
            pending_write_cycle: state.frame.pending_write_cycle,
        },
    }
}

fn final_cycle_after_frames(region: Region, sample_rate: u32, frames: u64) -> u64 {
    let clock = cpu_clock_rate(region);
    let denominator = u128::from(clock.denominator()) * u128::from(sample_rate);
    let numerator = u128::from(frames) * u128::from(clock.numerator_hz());
    (numerator / denominator) as u64
}

fn observed_region(
    fixture: &Fixture,
    expected: &RegionFixture,
    region: Region,
    checkpoint_specs: &[(String, u64)],
) -> RegionFixture {
    let timeline = build_timeline(fixture, region);
    let sample_rate = fixture.render_window.sample_rate_hz;
    let frames = expected.frames;

    assert!(frames > 0);
    assert!(
        timeline
            .operations()
            .iter()
            .all(|operation| operation.cpu_cycle <= expected.declared_end_cycle),
        "fixture event lies beyond declared duration"
    );
    assert!(
        final_cycle_after_frames(region, sample_rate, frames) >= expected.declared_end_cycle,
        "render window does not cover declared duration"
    );
    assert!(
        final_cycle_after_frames(region, sample_rate, frames - 1) < expected.declared_end_cycle,
        "render window is not the minimum whole-duration window"
    );

    let request = RenderRequest {
        sample_rate,
        start_cycle: fixture.render_window.start_cycle,
        frames,
        loop_enabled: fixture.render_window.loop_enabled,
        rendering_mode: RenderingMode::Trace,
    };
    let first = render_offline(&timeline, &request).expect("trace render succeeds");
    let second = render_offline(&timeline, &request).expect("repeat trace render succeeds");
    assert_eq!(first, second, "trace render is not deterministic");
    assert_eq!(first.sample_rate, sample_rate);
    assert_eq!(first.pcm.len(), frames as usize);
    assert_eq!(first.trace_hash, timeline.content_hash());

    let trace_metrics = pcm_metrics(&first.pcm);
    assert!(trace_metrics.nonzero_frames > 0);
    assert!(trace_metrics.peak_abs > 0);

    let checkpoints = checkpoint_specs
        .iter()
        .map(|(label, cycle)| observe_snapshot(&timeline, sample_rate, label, *cycle))
        .collect();

    let box_request = RenderRequest {
        rendering_mode: RenderingMode::BandLimitedBox4,
        ..request
    };
    let box_first = render_offline(&timeline, &box_request).expect("box4 render succeeds");
    let box_second = render_offline(&timeline, &box_request).expect("repeat box4 render succeeds");
    assert_eq!(box_first, box_second, "box4 render is not deterministic");
    assert_eq!(box_first.sample_rate, sample_rate);
    assert_eq!(box_first.pcm.len(), frames as usize);
    assert_eq!(box_first.trace_hash, timeline.content_hash());
    assert_ne!(
        box_first.pcm, first.pcm,
        "BandLimitedBox4 must have a distinct output identity"
    );
    let differing_samples = box_first
        .pcm
        .iter()
        .zip(&first.pcm)
        .filter(|(left, right)| left != right)
        .count() as u64;
    let box_metrics = pcm_metrics(&box_first.pcm);

    RegionFixture {
        region: region.as_str().to_owned(),
        declared_end_cycle: expected.declared_end_cycle,
        frames,
        timeline_content_hash: hex::encode(timeline.content_hash()),
        trace: TraceExpected {
            pcm_sha256: pcm_sha256(&first.pcm),
            nonzero_frames: trace_metrics.nonzero_frames,
            peak_abs: trace_metrics.peak_abs,
        },
        checkpoints,
        provisional_band_limited_box4: Some(ProvisionalBox4 {
            status: "provisional diagnostic identity/metrics only; not a filter-quality or tolerance claim".to_owned(),
            rendering_mode: "BandLimitedBox4".to_owned(),
            pcm_sha256: pcm_sha256(&box_first.pcm),
            nonzero_frames: box_metrics.nonzero_frames,
            peak_abs: box_metrics.peak_abs,
            sum_squares: box_metrics.sum_squares,
            samples_differing_from_trace: differing_samples,
        }),
    }
}

fn assert_fixture_metadata(fixture: &Fixture) {
    assert_eq!(fixture.schema, SCHEMA);
    assert_eq!(fixture.fixture_id, FIXTURE_ID);
    assert!(fixture.status.contains("not an external-reference pass"));
    assert!(
        fixture
            .status
            .contains("local-only non-driver non-CPU-schedule manual-timeline projection")
    );
    assert!(!fixture.provenance.origin.is_empty());
    assert!(fixture.provenance.origin.contains("v2"));
    assert!(fixture.provenance.oracle_status.contains("no external"));
    assert!(
        fixture
            .description
            .summary
            .contains("five base APU channels")
    );
    assert!(
        fixture
            .description
            .loop_and_tail_note
            .contains("without loop_range")
    );
    assert_eq!(fixture.description.form.len(), 4);
    let expected_form = [
        ("A1", 0u64, 800_000u64),
        ("A2", 800_000, 1_600_000),
        ("B", 1_600_000, 2_400_000),
        ("tail", 2_400_000, 2_600_000),
    ];
    for (index, (segment, (id, start, end))) in fixture
        .description
        .form
        .iter()
        .zip(expected_form.iter())
        .enumerate()
    {
        assert_eq!(segment.id, *id);
        assert_eq!(segment.start_cycle, *start);
        assert_eq!(segment.end_cycle, *end);
        assert!(!segment.description.is_empty());
        if index > 0 {
            assert_eq!(
                fixture.description.form[index - 1].end_cycle,
                segment.start_cycle
            );
        }
    }
    assert!(
        fixture
            .cycle_schedule_projection
            .classification
            .contains("projection")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .classification
            .contains("not canonical")
    );
    assert!(!fixture.cycle_schedule_projection.purpose.is_empty());
    assert_eq!(
        fixture.cycle_schedule_projection.first_writable_cpu_cycle,
        FIRST_WRITABLE_CYCLE
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .first_writable_origin_note
            .contains("observed")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .first_writable_origin_note
            .contains("does not select or claim")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .cpu_visible_rule
            .contains("unique, strictly increasing")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .cpu_visible_rule
            .contains("no write")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .projection_rule
            .contains("+800000")
    );
    assert!(
        fixture
            .cycle_schedule_projection
            .projection_rule
            .contains("form segment")
    );
    assert!(fixture.reset_initial_state.model.contains("deterministic"));
    assert!(
        fixture
            .reset_initial_state
            .classification
            .contains("not a universal physical")
    );
    assert_eq!(fixture.reset_initial_state.start_cycle, 0);
    assert!(!fixture.reset_initial_state.initial_policy.is_empty());
    assert!(
        fixture
            .reset_initial_state
            .frame_counter_policy
            .contains("cycle 13")
    );
    assert!(
        fixture
            .reset_initial_state
            .frame_counter_policy
            .contains("not a hardware")
    );
    assert!(
        fixture
            .reset_initial_state
            .cycle_origin_policy
            .contains("observed CPU-cycle coordinate")
    );
    assert!(
        fixture
            .reset_initial_state
            .cycle_origin_policy
            .contains("cycle-origin")
    );
    assert!(fixture.same_cycle_order.contains("No CPU-visible"));
    assert!(fixture.same_cycle_order.contains("array order"));
    assert!(fixture.same_cycle_order.contains("strictly increasing"));
    assert!(
        fixture
            .reference_adapter_contract
            .event_order
            .contains("array order")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .event_order
            .contains("unique")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .dmc_memory
            .contains("base_address")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .checkpoint_meaning
            .contains("cpu_cycle <= C")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .pcm_hash
            .contains("little-endian")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .scope
            .contains("APU-only")
    );
    assert!(
        fixture
            .reference_adapter_contract
            .scope
            .contains("not canonical")
    );
    assert_eq!(fixture.render_window.sample_rate_hz, 44_100);
    assert_eq!(fixture.render_window.start_cycle, 0);
    assert_eq!(fixture.render_window.rendering_mode, "Trace");
    assert!(!fixture.render_window.loop_enabled);
    assert!(fixture.render_window.window_coverage.contains("minimum"));
    assert_eq!(fixture.regions.len(), 2);
    assert!(fixture.regions.iter().any(|entry| entry.region == "ntsc"));
    assert!(fixture.regions.iter().any(|entry| entry.region == "pal"));
    let expected_checkpoints = vec![
        ("cycle0_reset_boundary", 0u64),
        ("setup_complete", 32),
        ("phrase_a_end", 799_999),
        ("phrase_a_repeat_end", 1_599_999),
        ("phrase_b_end", 2_399_999),
        ("tail_end", 2_600_000),
    ];
    for region in &fixture.regions {
        let checkpoint_specs: Vec<(&str, u64)> = region
            .checkpoints
            .iter()
            .map(|checkpoint| (checkpoint.label.as_str(), checkpoint.cycle))
            .collect();
        assert_eq!(checkpoint_specs, expected_checkpoints);
    }
}

#[test]
fn manual_composition_fixture_renders_whole_duration_for_ntsc_and_pal() {
    let fixture: Fixture =
        serde_json::from_str(FIXTURE_JSON).expect("fixture parses as internal schema v2");
    assert_fixture_metadata(&fixture);

    for expected in &fixture.regions {
        let region = parse_region(&expected.region);
        let checkpoint_specs = expected
            .checkpoints
            .iter()
            .map(|checkpoint| (checkpoint.label.clone(), checkpoint.cycle))
            .collect::<Vec<_>>();
        assert!(!checkpoint_specs.is_empty());
        let observed = observed_region(&fixture, expected, region, &checkpoint_specs);
        assert_eq!(
            observed.trace, expected.trace,
            "trace golden mismatch for {}",
            expected.region
        );
        assert_eq!(
            observed.timeline_content_hash, expected.timeline_content_hash,
            "timeline hash mismatch for {}",
            expected.region
        );
        assert_eq!(
            observed.checkpoints, expected.checkpoints,
            "digital checkpoint mismatch for {}",
            expected.region
        );
        let box4 = observed
            .provisional_band_limited_box4
            .as_ref()
            .expect("observed box4 record");
        assert!(
            box4.status.contains("provisional")
                && box4
                    .status
                    .contains("not a filter-quality or tolerance claim")
        );
        assert_eq!(
            observed.provisional_band_limited_box4, expected.provisional_band_limited_box4,
            "provisional BandLimitedBox4 record mismatch for {}",
            expected.region
        );
    }
}

fn assert_only_causal_checkpoint_changes(expected: &DigitalSnapshot, observed: &DigitalSnapshot) {
    let label = &expected.label;
    assert_eq!(observed.label, expected.label, "checkpoint label changed");
    assert_eq!(observed.cycle, expected.cycle, "checkpoint cycle changed");
    assert_eq!(
        observed.pulse1, expected.pulse1,
        "pulse1 changed unexpectedly at {label}"
    );
    assert_eq!(
        observed.pulse2, expected.pulse2,
        "pulse2 changed unexpectedly at {label}"
    );
    assert_eq!(
        observed.dmc, expected.dmc,
        "DMC changed unexpectedly at {label}"
    );
    assert_eq!(
        observed.frame, expected.frame,
        "frame counter changed unexpectedly at {label}"
    );

    let old_triangle = &expected.triangle;
    let new_triangle = &observed.triangle;
    assert_eq!(
        new_triangle.enabled, old_triangle.enabled,
        "triangle.enabled changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.control, old_triangle.control,
        "triangle.control changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.linear_reload_value, old_triangle.linear_reload_value,
        "triangle.linear_reload_value changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.linear_counter, old_triangle.linear_counter,
        "triangle.linear_counter changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.linear_reload_flag, old_triangle.linear_reload_flag,
        "triangle.linear_reload_flag changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.length_counter, old_triangle.length_counter,
        "triangle.length_counter changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.timer_period, old_triangle.timer_period,
        "triangle.timer_period changed unexpectedly at {label}"
    );
    assert_eq!(
        new_triangle.sequence_active, old_triangle.sequence_active,
        "triangle.sequence_active changed unexpectedly at {label}"
    );

    let old_noise = &expected.noise;
    let new_noise = &observed.noise;
    assert_eq!(
        new_noise.enabled, old_noise.enabled,
        "noise.enabled changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.halt, old_noise.halt,
        "noise.halt changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.constant_volume, old_noise.constant_volume,
        "noise.constant_volume changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.volume, old_noise.volume,
        "noise.volume changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.envelope_value, old_noise.envelope_value,
        "noise.envelope_value changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.envelope_start, old_noise.envelope_start,
        "noise.envelope_start changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.envelope_divider, old_noise.envelope_divider,
        "noise.envelope_divider changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.envelope_decay, old_noise.envelope_decay,
        "noise.envelope_decay changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.mode, old_noise.mode,
        "noise.mode changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.period_index, old_noise.period_index,
        "noise.period_index changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.period_cpu_cycles, old_noise.period_cpu_cycles,
        "noise.period_cpu_cycles changed unexpectedly at {label}"
    );
    assert_eq!(
        new_noise.length_counter, old_noise.length_counter,
        "noise.length_counter changed unexpectedly at {label}"
    );
}

fn replace_regions_in_fixture(original: &str, regions: &[RegionFixture]) -> String {
    let start = original
        .find("  \"regions\": [\n")
        .expect("fixture has top-level regions field");
    assert!(
        original[start..].ends_with("  ]\n}\n"),
        "fixture regions field must be the final top-level field"
    );
    let regions_json = serde_json::to_string_pretty(regions).expect("serialize observed regions");
    let mut block = String::from("  \"regions\": ");
    for (index, line) in regions_json.lines().enumerate() {
        if index > 0 {
            block.push('\n');
            block.push_str("  ");
        }
        block.push_str(line);
    }
    let updated = format!("{}{}\n}}\n", &original[..start], block);
    assert_eq!(&updated[..start], &original[..start]);
    updated
}

#[test]
#[ignore = "run explicitly to regenerate only causally affected expected fields in the checked-in fixture"]
fn regenerate_expected_fields_for_composition_fixture() {
    let original = std::fs::read_to_string(FIXTURE_PATH).expect("read v2 composition fixture");
    let fixture: Fixture =
        serde_json::from_str(&original).expect("fixture parses as internal schema v2");
    assert_fixture_metadata(&fixture);

    let mut regions = Vec::with_capacity(fixture.regions.len());
    for expected in &fixture.regions {
        let region = parse_region(&expected.region);
        let checkpoint_specs = expected
            .checkpoints
            .iter()
            .map(|checkpoint| (checkpoint.label.clone(), checkpoint.cycle))
            .collect::<Vec<_>>();
        let observed = observed_region(&fixture, expected, region, &checkpoint_specs);
        assert_eq!(observed.region, expected.region);
        assert_eq!(observed.declared_end_cycle, expected.declared_end_cycle);
        assert_eq!(observed.frames, expected.frames);
        assert_eq!(
            observed.timeline_content_hash, expected.timeline_content_hash,
            "timeline schedule/content changed for {}",
            expected.region
        );
        assert_eq!(observed.checkpoints.len(), expected.checkpoints.len());
        for (old_checkpoint, new_checkpoint) in
            expected.checkpoints.iter().zip(&observed.checkpoints)
        {
            assert_only_causal_checkpoint_changes(old_checkpoint, new_checkpoint);
        }
        let old_box4 = expected
            .provisional_band_limited_box4
            .as_ref()
            .expect("expected box4 record");
        let new_box4 = observed
            .provisional_band_limited_box4
            .as_ref()
            .expect("observed box4 record");
        assert_eq!(new_box4.status, old_box4.status);
        assert_eq!(new_box4.rendering_mode, old_box4.rendering_mode);
        regions.push(observed);
    }

    let updated = replace_regions_in_fixture(&original, &regions);
    std::fs::write(FIXTURE_PATH, updated).expect("write regenerated v2 composition fixture");
}
