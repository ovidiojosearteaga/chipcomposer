//! Standalone M2 base-APU reference-trace verifier using pinned rsemu crates.
//!
//! Scope: deterministic digital output/state/status/fetch traces for the
//! original NTSC RP2A03 and PAL RP2A07 base APU, plus a quantitative
//! cross-formula mixer diagnostic and a shared-algorithm canonical PCM check.
//! This is a verification-only oracle; it does not select a production APU,
//! claim hardware truth, model CPU/PPU/bus/OAM-DMA arbitration or CPU stall
//! timing, or claim bit-identical PCM across structurally different renderers.
//! See `README.md` for provenance, fixture schema, output fields, comparison
//! methods, declared policies/exclusions, and limitations.

#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::path::Path;

use rsemu_core::device::Device;
use rsemu_core::props::Props;
use rsemu_core::state::{ChunkReader, MachineShape, Migrations, Source, StateReader, StateWriter};
use rsemu_dev_nes::apu::dmc::Dmc;
use rsemu_dev_nes::apu::frame::{FrameCounter, Mode};
use rsemu_dev_nes::apu::mixer::{PULSE_TABLE, TND_TABLE};
use rsemu_dev_nes::apu::noise::Noise;
use rsemu_dev_nes::apu::pulse::Pulse;
use rsemu_dev_nes::apu::triangle::Triangle;
use rsemu_dev_nes::apu::{APU_CLASS, Apu, DmaKind, DmaRequest, Region};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const TOOL_NAME: &str = "m2-rsemu-base-apu";
pub const OUTPUT_SCHEMA_VERSION: u32 = 1;
pub const FIXTURE_SCHEMA_VERSION: u32 = 1;

pub const R_SEMU_DEV_NES_VERSION: &str = "0.2.2";
pub const R_SEMU_DEV_NES_CHECKSUM: &str =
    "14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf";
pub const R_SEMU_DEV_NES_GIT_COMMIT: &str = "f93443a9a9f0514a8023c0f27938120e2af23349";
pub const R_SEMU_CORE_VERSION: &str = "0.2.3";
pub const R_SEMU_CORE_CHECKSUM: &str =
    "539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c";
pub const R_SEMU_CORE_GIT_COMMIT: &str = "99e1469cc66d76f4ad72d25d65e1284f890a2248";

const APU_SNAPSHOT_PATH: &str = "apu";
pub const NES_APU_V4_CHUNK_LEN: usize = 171;

// Pinned nes.apu v4 payload layout, derived from the public component save/load
// order in rsemu-dev-nes 0.2.2. Every offset is assertion-tested.
pub const FRAME_OFFSET: usize = 0;
pub const FRAME_LEN: usize = 17;
pub const PULSE1_OFFSET: usize = 17;
pub const PULSE_LEN: usize = 21;
pub const PULSE2_OFFSET: usize = 38;
pub const TRIANGLE_OFFSET: usize = 59;
pub const TRIANGLE_LEN: usize = 12;
pub const NOISE_OFFSET: usize = 71;
pub const NOISE_LEN: usize = 15;
pub const DMC_OFFSET: usize = 86;
pub const DMC_LEN: usize = 59;
pub const CORE_TICKS_OFFSET: usize = 145;
pub const CORE_PHASE_OFFSET: usize = 153;
pub const CORE_IRQ_OUT_OFFSET: usize = 161;
pub const CORE_STOP_FLAG_OFFSET: usize = 162;
pub const CORE_STOPPED_AT_OFFSET: usize = 163;

pub const NOISE_TIMER_OFFSET: usize = NOISE_OFFSET + 11; // 82
pub const DMC_BITS_REMAINING_OFFSET: usize = DMC_OFFSET + 13; // 99
pub const DMC_TIMER_OFFSET: usize = DMC_OFFSET + 15; // 101

const RESET_DMC_TIMER_NTSC: u16 = 213;
const RESET_DMC_TIMER_PAL: u16 = 198;
const RESET_NOISE_TIMER_APU_TICKS: u16 = 1;

const RESET_MODEL: &str = "Declared deterministic comparison reset model built from rsemu-dev-nes 0.2.2 cold construction (Apu::new with region, sample-buffer=0, put-phase=1) then restored through the public Device::save/Device::load seam from a runtime-generated baseline nes.apu v4 chunk payload (171 bytes; pinned layout and reset values assertion/test-validated, not a checked-in artifact) patched at only three intended fields: DMC timer u16 at offset 101 set to the region rate-index-0 divider reload count (213 NTSC / 198 PAL), DMC bits_remaining u8 at offset 99 set to 1 (silence=true), and noise timer u16 at offset 82 set to 1 APU tick so ChipComposer's deterministic noise countdown of 4 CPU cycles / first shift at CPU cycle 4 aligns with rsemu's get-cycle timer. All other bytes match cold construction: ticks=0, phase=1, DMC output=0, buffer=None, shift=0, bytes_remaining=0, irq=false, DMA request=None, frame cold state, pulse cold state, triangle step0/output15, noise LFSR=1/period index0/mode normal. The first APU get cycle is CPU cycle 2. This is a deterministic emulation/comparison policy aligned with ChipComposer's declared APU-only reset policy and triangle reset policy (C2-D3), not a universal physical power-on/reset claim; NESdev leaves CPU/APU get-put alignment random (two phases) and DMC internal reset/output-unit phase undocumented/revision-dependent. Because this reset model is a declared comparison input aligned with ChipComposer's APU-only reset policy, exact agreement validates rsemu's independent channel implementation under shared boundary conditions and does not independently validate ChipComposer's reset policy against hardware or another model. DMC not_before/enable-latch/fetch-spacing behavior is deliberately not exercised as a comparison input.";
const PHASE_MODEL: &str = "Apu::new(put-phase=1): CPU cycle 1 is a put cycle and CPU cycle 2 is the first APU get cycle; odd CPU cycles are put and even cycles are get. Pulse timers and DMC timer input clock on get cycles; triangle and noise timers clock on every CPU cycle in the reference (noise timer patched to 1 APU tick aligns its four-CPU-cycle first shift to CPU cycle 4 with ChipComposer's patched initial countdown-4 noise model). DMC rate-index-0 reset countdown is 213/198 APU ticks, so the first DMC output clock is CPU cycle 428 NTSC / 398 PAL; at that clock the one-clock empty-shifter boundary loads the buffered byte without applying a delta, and later clocks reload using the selected $4010 rate period. rsemu write_control does not reset the DMC timer. The triangle timer runs every CPU cycle and gates only the sequencer step/output. This is a deterministic comparison phase model, not a universal physical power-on phase claim.";
const DMA_SERVICE_POLICY: &str = "Declared M2 APU-only synchronous byte-service abstraction (not CPU/DMA timing): after advancing one CPU cycle, and after each fixture operation in listed order, the adapter immediately observes any visible rsemu DmaRequest, reads the fixture byte at request.addr, and calls the public Apu::dma_complete(serial, byte) in the same logical cycle at that point in operation order. A request created by a fixture operation at cycle c is serviced immediately after that operation before later same-cycle operations; a request created by an output clock during advance(1) is serviced at that same cycle before fixture operations; loop reload requests are serviced at the same logical cycle as the output buffer-empty clock. Completion is not gated on request.not_before: rsemu enable-latch/fetch-spacing not_before values remain reference metadata only, and rsemu's not_before/enable-latch/fetch-spacing behavior is deliberately not exercised as a comparison input. No halt, dummy, alignment, get/put choreography, stall length, OAM arbitration, aborted-DMA timing, or game-cycle timing is modeled or claimed.";
const EVENT_ORDER: &str = "For c = 0..=end_cycle: at c>0 call Apu::advance(1) once; then service any DMC request created by that tick at cycle c; then apply fixture operations stamped c in listed order, servicing any request created by each operation immediately after that operation and before later same-cycle operations; then sample all five channel outputs and record changes from the reset baseline. Same-cycle operations preserve fixture order. The fixture's cycle-0 multiple register writes and same-cycle $4015 write/read sequences are abstract APU-level inputs, not CPU-emittable/hardware timing evidence; cycle-0 status is not hardware timing evidence.";
const COMPARISON_METHOD: &str = "Reference golden comparison in this tool is exact UTF-8 byte equality between generated canonical JSON output (serde_json pretty serialization with trailing newline, pinned serde/serde_json versions in tool-local Cargo.lock) and the checked-in expected output. For the ChipComposer comparator, feed the same fixture: writes -> Apu::write_register(cycle, address, value), reads -> Apu::read_register(cycle, 0x4015, open_bus), DMC memory segments -> DmcMemory::read_dmc, end_cycle -> advance_to step per cycle, and DmcFetchObserver records DmcFetch. Compare every recorded digital surface exactly: per-channel output transition counts/digests (and arrays when included), status reads, observations, full public-getter checkpoints/final state, and DMC fetch completion cycle/address/byte sequence. No tolerance, cycle shift, or normalization is applied. The mixer comparison is quantitative/diagnostic only and is not exact equality; channel digital levels remain exact. The PCM comparison is a documented shared-rendering-algorithm check using rsemu channel digital states; it is not independent filter validation and not hardware truth. Retained C2-D3 timing policies are documented and excluded from exact observation where listed in README.";
const LIMITATIONS: [&str; 14] = [
    "Scope is the original NTSC RP2A03 and PAL RP2A07 base APU digital channels, frame/status, deeper DMC reader/output behavior, quantitative mixer cross-formula comparison, and shared-algorithm PCM. Expansion audio, Dendy, early 2A03 noise variants, and analog/filter truth are excluded.",
    "No CPU, PPU, cartridge bus, OAM DMA, DMA halt/dummy/alignment/get choreography, CPU stall count, aborted-DMA timing, or game-cycle timing is modeled or claimed.",
    "DMC byte service is the declared M2 APU-only synchronous reader-service abstraction; completion cycles are not hardware DMA get/stall cycles or a CPU stall model. rsemu not_before/enable-latch metadata is not a comparison input.",
    "The restoration/reconstruction reset state, triangle reset phase/DAC, noise timer alignment, and DMC timer/output-unit phase are declared deterministic comparison policies aligned to ChipComposer's approved C2-D3 reset policy; they are not universal physical reset states. Because reset and synchronous byte-service boundaries are shared with ChipComposer's APU-only policy, exact agreement validates rsemu's independent channel logic under those boundary conditions and not ChipComposer's reset/service policy choices against hardware.",
    "Retained C2-D3 timing policies ($4017 mode/inhibit effective only at the delayed cycle in ChipComposer while rsemu applies mode/inhibit immediately; ChipComposer applies frame clocks after channel timers while rsemu applies frame clocks before channel timers) are documented exclusions. Fixtures avoid observing the $4017 pending window and avoid same-cycle frame-clock-vs-channel-timer ordering coincidences where those policies could differ; this is recorded in fixture metadata/README.",
    "Pulse sweep target representation: rsemu's public Sweep::target getter returns a nonnegative clamped value while ChipComposer's debug snapshot exposes a signed wide target (-1 for pulse-1 negative targets). Comparison uses the documented nonnegative clamped target value and both target-overflow and hardware muting; observable timer/output behavior is exact.",
    "No overall mixer exact-equality or hardware parity is claimed: rsemu uses NESdev's lookup approximation (95.52/163.67 Q16 tables) while ChipComposer uses the primary NESdev formula (95.88/159.79 micro integer). The exhaustive comparison is quantitative/diagnostic with computed/pinned bounds only.",
    "PCM comparison uses the same documented primary mixer formula and Trace/BandLimitedBox4 renderer algorithm applied to rsemu channel digital states; it is not an independent filter validation, does not compare rsemu's host audio filter/resampler, and does not claim bit-identical PCM across structurally different renderers. BandLimitedBox4 remains provisional. Criterion 5 remains separate.",
    "rsemu's $4011 same-cycle automatic-update collision is not modeled (the write always takes effect); fixtures avoid same-cycle $4011/timer-clock collisions.",
    "rsemu exposes no direct pulse duty/timer-counter/envelope internal/divider or sweep divider getters and no noise mode/index/timer-counter getters; comparison uses documented public getters/states only and avoids comparing private internals. Component extraction uses the pinned v4 snapshot layout via public Device::save + StateReader/ChunkReader and public component load methods; any rsemu pin change requires revalidating layout offsets and regenerating expected output.",
    "The cycle-0 multiple writes and same-cycle $4015 write/read/status sequences in fixtures are abstract APU-level inputs, not CPU-emittable/hardware timing evidence; cycle-0 status is not hardware timing evidence.",
    "This tool is verification-only and does not resolve ADR-006 or authorize a production APU/driver selection; it is a bounded digital reference, not hardware truth.",
    "The nes.apu v4 baseline payload is generated at runtime through public Device::save and patched at assertion-verified intended offsets only, not checked in; it is not hardware reset truth.",
    "Fixture DMC memory is sparse immutable segments; reads outside declared segments are fail-closed errors, not a CPU bus/ROM model.",
];
const MIXER_LABEL: &str = "quantitative/diagnostic cross-formula comparison only (rsemu lookup approximation vs ChipComposer-equivalent primary NESdev formula); not exact equality and not hardware truth; channel digital levels remain exact";
const MIXER_NOTES: &str = "rsemu-dev-nes 0.2.2 exposes NESdev's lookup approximation (PULSE_TABLE[31] from 95.52 and TND_TABLE[203] from 163.67 in Q16). ChipComposer implements the primary NESdev formula (95.88/159.79 evaluated in integer micro units). The tool replicates ChipComposer's documented integer micro formula and converts rsemu's Q16 result to canonical signed-16 scale by truncated integer multiplication q16 * 32767 / 65536. All 8,388,608 legal channel combinations (p1 0..=15, p2 0..=15, triangle 0..=15, noise 0..=15, dmc 0..=127) are enumerated. Absolute deltas are in canonical signed-16 units; relative deltas are per-combination truncated ppm ratios delta * 1,000,000 / max(chip, reference) with zero denominator treated as zero relative error, then max/mean/RMS over all combinations. The absolute and relative max/mean/RMS, exact-match count, and correlation metrics are computed exhaustively, pinned, and enforced as bounds; they are not arbitrary tolerance and do not alter production mixer constants. Root comparator recomputes metrics with production nes_apu::mix_channels and requires exact metric equality plus bound satisfaction.";
const PCM_ALGORITHM: &str = "Reference PCM is generated by this tool from rsemu channel digital output levels using the same documented primary NESdev mixer integer micro formula as ChipComposer, followed by the same documented canonical renderer schedule: exact integer rational phase accumulator against the region CPU clock (NTSC 19687500/11 Hz, PAL 53203425/32 Hz), one point sample per sample_rate in Trace mode, and four point samples averaged per output frame in BandLimitedBox4 mode. Output is mono signed-16-bit little-endian scaling 0..32767 with no analog/RC filter, no high-pass/low-pass, no resampler window, and no hardware-truth claim. This is a shared-algorithm comparison, not independent filter validation; BandLimitedBox4 remains provisional and Criterion 5 remains separate.";

#[derive(Debug)]
pub struct VerifyError(pub String);

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for VerifyError {}

impl From<std::io::Error> for VerifyError {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}

pub type Result<T> = std::result::Result<T, VerifyError>;

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(VerifyError(message.into()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureFile {
    pub schema_version: u32,
    pub fixture_id: String,
    pub description: String,
    pub scenarios: Vec<Scenario>,
    pub pcm_fixture: PcmFixture,
    pub timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub description: String,
    #[serde(default)]
    pub dmc_memory: Vec<MemorySegment>,
    pub end_cycle: u64,
    #[serde(default = "default_true")]
    pub include_output_events: bool,
    pub ops: Vec<FixtureOp>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemorySegment {
    pub base: u16,
    pub bytes: Vec<u8>,
}

impl MemorySegment {
    fn validate(&self, context: &str) -> Result<()> {
        if self.bytes.is_empty() {
            return err(format!(
                "{context}: dmc memory segment at ${:04X} must be non-empty",
                self.base
            ));
        }
        let end = u32::from(self.base) + self.bytes.len() as u32;
        if end > 0x1_0000 {
            return err(format!(
                "{context}: dmc memory segment ${:04X}..+{} crosses $FFFF",
                self.base,
                self.bytes.len()
            ));
        }
        Ok(())
    }
}

fn validate_memory_segments(segments: &[MemorySegment], context: &str) -> Result<()> {
    let mut previous_end: Option<u32> = None;
    for segment in segments {
        segment.validate(context)?;
        let start = u32::from(segment.base);
        if let Some(end) = previous_end
            && start < end
        {
            return err(format!(
                "{context}: dmc memory segments must be sorted by base and disjoint (segment at ${start:04X} overlaps previous end ${end:04X})"
            ));
        }
        previous_end = Some(start + segment.bytes.len() as u32);
    }
    Ok(())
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

fn memory_summary(segments: &[MemorySegment]) -> Vec<MemorySegmentInfo> {
    segments
        .iter()
        .map(|segment| {
            let mut bytes = Vec::with_capacity(2 + segment.bytes.len());
            bytes.extend_from_slice(&segment.base.to_le_bytes());
            bytes.extend_from_slice(&segment.bytes);
            MemorySegmentInfo {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FixtureOp {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PcmFixture {
    pub description: String,
    #[serde(default)]
    pub dmc_memory: Vec<MemorySegment>,
    pub writes: Vec<PcmWrite>,
    pub frames: u32,
    pub sample_rates: Vec<u32>,
    pub modes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PcmWrite {
    pub cycle: u64,
    pub address: u16,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReferenceOutput {
    pub output_schema_version: u32,
    pub tool: ToolInfo,
    pub fixture: FixtureInfo,
    pub mixer_comparison: MixerComparison,
    pub pcm_comparison: PcmComparison,
    pub results_sha256: String,
    pub results: Vec<ScenarioResult>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolInfo {
    pub name: &'static str,
    pub scope: &'static str,
    pub reference: ReferenceProvenance,
    pub reset_model: &'static str,
    pub phase_model: &'static str,
    pub dma_service_policy: &'static str,
    pub event_order: &'static str,
    pub comparison_method: &'static str,
    pub limitations: Vec<&'static str>,
    pub timing_policy_exclusions: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReferenceProvenance {
    pub rsemu_dev_nes: ReferenceCrate,
    pub rsemu_core: ReferenceCrate,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReferenceCrate {
    pub version: &'static str,
    pub crates_io_checksum_sha256: &'static str,
    pub git_commit: &'static str,
    pub license: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct FixtureInfo {
    pub fixture_id: String,
    pub fixture_schema_version: u32,
    pub description: String,
    pub fixture_file_sha256: String,
    pub scenario_count: usize,
    pub pcm_fixture_description: String,
    pub pcm_frame_count: u32,
    pub pcm_sample_rates: Vec<u32>,
    pub pcm_modes: Vec<String>,
    pub timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MemorySegmentInfo {
    pub base: u16,
    pub len: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LevelEvent {
    pub cycle: u64,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StatusReadEvent {
    pub cycle: u64,
    pub label: String,
    pub open_bus: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OutputsSnapshot {
    pub pulse1: u8,
    pub pulse2: u8,
    pub triangle: u8,
    pub noise: u8,
    pub dmc: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PulseSnapshot {
    pub enabled: bool,
    pub output: u8,
    pub period: u16,
    pub envelope_value: u8,
    pub envelope_loop: bool,
    pub length_counter: u8,
    pub length_active: bool,
    pub length_halted: bool,
    pub length_enabled: bool,
    pub sweep_target_clamped: i32,
    pub sweep_target_overflow_muting: bool,
    pub hardware_muting: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TriangleSnapshot {
    pub output: u8,
    pub linear: u8,
    pub period: u16,
    pub length_counter: u8,
    pub length_active: bool,
    pub length_halted: bool,
    pub length_enabled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct NoiseSnapshot {
    pub output: u8,
    pub shift: u16,
    pub period_cpu_cycles: u16,
    pub envelope_value: u8,
    pub envelope_loop: bool,
    pub length_counter: u8,
    pub length_active: bool,
    pub length_halted: bool,
    pub length_enabled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DmcSnapshot {
    pub output: u8,
    pub active: bool,
    pub bytes_remaining: u16,
    pub irq: bool,
    pub rate_cpu_cycles: u16,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FrameSnapshot {
    pub mode: String,
    pub irq_inhibit: bool,
    pub irq: bool,
    pub cycle: u64,
    pub reset_pending: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StateSnapshot {
    pub pulse1: PulseSnapshot,
    pub pulse2: PulseSnapshot,
    pub triangle: TriangleSnapshot,
    pub noise: NoiseSnapshot,
    pub dmc: DmcSnapshot,
    pub frame: FrameSnapshot,
}

impl StateSnapshot {
    pub fn outputs(&self) -> OutputsSnapshot {
        OutputsSnapshot {
            pulse1: self.pulse1.output,
            pulse2: self.pulse2.output,
            triangle: self.triangle.output,
            noise: self.noise.output,
            dmc: self.dmc.output,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ObservationEvent {
    pub cycle: u64,
    pub label: String,
    pub status_peek: u8,
    pub outputs: OutputsSnapshot,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CheckpointEvent {
    pub cycle: u64,
    pub label: String,
    pub status_peek: u8,
    pub state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FetchCompletionEvent {
    pub serial: u64,
    pub kind: &'static str,
    pub cycle: u64,
    pub address: u16,
    pub byte: u8,
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FinalStateEvent {
    pub cycle: u64,
    pub status_peek: u8,
    pub outputs: OutputsSnapshot,
    pub state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OutputEventCounts {
    pub pulse1: usize,
    pub pulse2: usize,
    pub triangle: usize,
    pub noise: usize,
    pub dmc: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OutputEventDigests {
    pub pulse1_sha256: String,
    pub pulse2_sha256: String,
    pub triangle_sha256: String,
    pub noise_sha256: String,
    pub dmc_sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OutputEvents {
    pub pulse1: Vec<LevelEvent>,
    pub pulse2: Vec<LevelEvent>,
    pub triangle: Vec<LevelEvent>,
    pub noise: Vec<LevelEvent>,
    pub dmc: Vec<LevelEvent>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResultDigests {
    pub status_reads_sha256: String,
    pub observations_sha256: String,
    pub checkpoints_sha256: String,
    pub fetch_completions_sha256: String,
    pub final_state_sha256: String,
    pub output_events: OutputEventDigests,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScenarioResult {
    pub scenario: String,
    pub scenario_description: String,
    pub region: &'static str,
    pub end_cycle: u64,
    pub dmc_memory: Vec<MemorySegmentInfo>,
    pub dmc_memory_sha256: String,
    pub reset_outputs: OutputsSnapshot,
    pub output_events_included: bool,
    pub output_event_counts: OutputEventCounts,
    pub output_event_digests: OutputEventDigests,
    pub output_events: OutputEvents,
    pub status_reads: Vec<StatusReadEvent>,
    pub observations: Vec<ObservationEvent>,
    pub checkpoints: Vec<CheckpointEvent>,
    pub fetch_completions: Vec<FetchCompletionEvent>,
    pub final_state: FinalStateEvent,
    pub digests: ResultDigests,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MixerScale {
    pub q16_full_scale: u32,
    pub canonical_max: u16,
    pub conversion: &'static str,
    pub primary_formula: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MixerTables {
    pub pulse_table_q16: Vec<u16>,
    pub tnd_table_q16: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MixerMetrics {
    pub combinations: u64,
    pub max_abs_delta: u32,
    pub sum_abs_delta: u64,
    pub mean_abs_delta_micros: u64,
    pub sum_squared_delta: u64,
    pub rms_delta_micros: u64,
    pub max_relative_delta_ppm: u64,
    pub mean_relative_delta_ppm: u64,
    pub rms_relative_delta_ppm: u64,
    pub exact_match_count: u64,
    pub correlation_ppb: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MixerBounds {
    pub max_abs_delta: u32,
    pub max_mean_abs_delta_micros: u64,
    pub max_rms_delta_micros: u64,
    pub max_relative_delta_ppm: u64,
    pub max_mean_relative_delta_ppm: u64,
    pub max_rms_relative_delta_ppm: u64,
    pub min_exact_match_count: u64,
    pub min_correlation_ppb: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MixerComparison {
    pub label: &'static str,
    pub scale: MixerScale,
    pub tables: MixerTables,
    pub metrics: MixerMetrics,
    pub bounds: MixerBounds,
    pub notes: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct PcmAlgorithm {
    pub description: &'static str,
    pub format: &'static str,
    pub phase: &'static str,
    pub scale: &'static str,
    pub limitation: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PcmCaseResult {
    pub region: &'static str,
    pub sample_rate: u32,
    pub mode: &'static str,
    pub frames: u32,
    pub pcm_sha256: String,
    pub pcm: Vec<i16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PcmComparison {
    pub description: String,
    pub algorithm: PcmAlgorithm,
    pub results: Vec<PcmCaseResult>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn json_sha256<T: Serialize>(value: &T) -> Result<String> {
    let bytes = serde_json::to_vec(value).map_err(|e| VerifyError(e.to_string()))?;
    Ok(sha256_hex(&bytes))
}

fn kind_name(kind: DmaKind) -> &'static str {
    match kind {
        DmaKind::Load => "load",
        DmaKind::Reload => "reload",
        DmaKind::Abort => "abort",
    }
}

fn is_allowed_write(address: u16) -> bool {
    matches!(
        address,
        0x4000..=0x4008 | 0x400A..=0x4013 | 0x4015 | 0x4017
    )
}

pub fn parse_fixture(bytes: &[u8]) -> Result<FixtureFile> {
    let fixture: FixtureFile =
        serde_json::from_slice(bytes).map_err(|e| VerifyError(format!("fixture JSON: {e}")))?;
    validate_fixture(&fixture)?;
    Ok(fixture)
}

fn validate_fixture(fixture: &FixtureFile) -> Result<()> {
    if fixture.schema_version != FIXTURE_SCHEMA_VERSION {
        return err(format!(
            "unsupported fixture schema_version {} (expected {FIXTURE_SCHEMA_VERSION})",
            fixture.schema_version
        ));
    }
    if fixture.fixture_id.trim().is_empty() {
        return err("fixture_id must be non-empty");
    }
    if fixture.scenarios.is_empty() {
        return err("fixture must contain at least one scenario");
    }
    let mut seen_ids = std::collections::BTreeSet::new();
    for scenario in &fixture.scenarios {
        if scenario.id.trim().is_empty() {
            return err("scenario id must be non-empty");
        }
        if !seen_ids.insert(scenario.id.as_str()) {
            return err(format!("duplicate scenario id `{}`", scenario.id));
        }
        validate_memory_segments(&scenario.dmc_memory, &format!("scenario `{}`", scenario.id))?;
        let mut last_cycle = 0u64;
        let mut first = true;
        for op in &scenario.ops {
            let cycle = op.cycle();
            if !first && cycle < last_cycle {
                return err(format!(
                    "scenario `{}`: operations are not in nondecreasing cycle order ({} after {})",
                    scenario.id, cycle, last_cycle
                ));
            }
            if cycle > scenario.end_cycle {
                return err(format!(
                    "scenario `{}`: operation at cycle {cycle} exceeds end_cycle {}",
                    scenario.id, scenario.end_cycle
                ));
            }
            match op {
                FixtureOp::Write { address, .. } => {
                    if !is_allowed_write(*address) {
                        return err(format!(
                            "scenario `{}`: write address ${address:04X} is outside the allowed APU whitelist",
                            scenario.id
                        ));
                    }
                }
                FixtureOp::Read { address, .. } => {
                    if *address != 0x4015 {
                        return err(format!(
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
    validate_pcm_fixture(&fixture.pcm_fixture)?;
    if fixture.timing_policy_exclusions.is_empty()
        || fixture
            .timing_policy_exclusions
            .iter()
            .any(|note| note.trim().is_empty())
    {
        return err("fixture timing_policy_exclusions must be a non-empty list of non-empty notes");
    }
    Ok(())
}

fn validate_pcm_fixture(pcm: &PcmFixture) -> Result<()> {
    validate_memory_segments(&pcm.dmc_memory, "pcm_fixture")?;
    if pcm.frames == 0 || pcm.frames > 4096 {
        return err(format!(
            "pcm_fixture.frames {} outside bounded range 1..=4096",
            pcm.frames
        ));
    }
    if pcm.sample_rates.is_empty() {
        return err("pcm_fixture.sample_rates must be non-empty");
    }
    for rate in &pcm.sample_rates {
        if *rate == 0 {
            return err("pcm_fixture.sample_rates must be nonzero");
        }
    }
    if pcm.modes.is_empty() {
        return err("pcm_fixture.modes must be non-empty");
    }
    for mode in &pcm.modes {
        if !matches!(mode.as_str(), "trace" | "band_limited_box4") {
            return err(format!(
                "pcm_fixture.modes contains unsupported mode `{mode}`"
            ));
        }
    }
    if pcm.writes.is_empty() {
        return err("pcm_fixture.writes must be non-empty");
    }
    for write in &pcm.writes {
        if write.cycle != 0 {
            return err(format!(
                "pcm_fixture write at cycle {} is not supported; PCM fixture writes must be at cycle 0",
                write.cycle
            ));
        }
        if !is_allowed_write(write.address) {
            return err(format!(
                "pcm_fixture write address ${:04X} is outside the allowed APU whitelist",
                write.address
            ));
        }
    }
    Ok(())
}

fn region_props(region: Region) -> Result<Props> {
    let region_name = match region {
        Region::Ntsc => "ntsc",
        Region::Pal => "pal",
        _ => return err("unsupported region for rsemu comparison APU"),
    };
    Ok(Props::new()
        .with("region", region_name)
        .with("sample-buffer", 0u64)
        .with("put-phase", 1u64))
}

fn fresh_rsemu_apu(region: Region) -> Result<Apu> {
    let props = region_props(region)?;
    Apu::new(&props).map_err(|e| VerifyError(format!("construct comparison rsemu APU: {e}")))
}

fn save_apu_payload(apu: &Apu) -> Result<Vec<u8>> {
    let mut writer = StateWriter::new(MachineShape::new());
    {
        let mut chunk = writer
            .chunk(APU_SNAPSHOT_PATH, APU_CLASS.name, APU_CLASS.version)
            .map_err(|e| VerifyError(format!("begin nes.apu snapshot chunk: {e}")))?;
        <Apu as Device>::save(apu, &mut chunk)
            .map_err(|e| VerifyError(format!("save nes.apu chunk: {e}")))?;
    }
    let snapshot = writer
        .to_vec()
        .map_err(|e| VerifyError(format!("encode nes.apu snapshot: {e}")))?;
    let reader = StateReader::new(&snapshot)
        .map_err(|e| VerifyError(format!("parse nes.apu snapshot: {e}")))?;
    let (class, version, data) = reader
        .load_raw(APU_SNAPSHOT_PATH)
        .map_err(|e| VerifyError(format!("read nes.apu chunk payload: {e}")))?;
    if class != APU_CLASS.name || version != APU_CLASS.version {
        return err(format!(
            "unexpected nes.apu chunk framing: class={class} version={version} (expected class={} version={})",
            APU_CLASS.name, APU_CLASS.version
        ));
    }
    if version != 4 {
        return err(format!(
            "unsupported pinned nes.apu snapshot version {version}; payload layout requires v4"
        ));
    }
    if data.len() != NES_APU_V4_CHUNK_LEN {
        return err(format!(
            "pinned-layout nes.apu v4 payload length mismatch: expected {NES_APU_V4_CHUNK_LEN}, observed {}",
            data.len()
        ));
    }
    Ok(data.to_vec())
}

fn load_apu_payload(apu: &Apu, payload: &[u8]) -> Result<()> {
    let mut writer = StateWriter::new(MachineShape::new());
    writer
        .raw_chunk(
            APU_SNAPSHOT_PATH,
            APU_CLASS.name,
            APU_CLASS.version,
            payload,
        )
        .map_err(|e| VerifyError(format!("encode patched nes.apu chunk: {e}")))?;
    let snapshot = writer
        .to_vec()
        .map_err(|e| VerifyError(format!("encode patched nes.apu snapshot: {e}")))?;
    let reader = StateReader::new(&snapshot)
        .map_err(|e| VerifyError(format!("parse patched nes.apu snapshot: {e}")))?;
    let migrations = Migrations::new();
    let loaded = reader
        .load(
            APU_SNAPSHOT_PATH,
            APU_CLASS.name,
            APU_CLASS.version,
            &migrations,
        )
        .map_err(|e| VerifyError(format!("load patched nes.apu chunk: {e}")))?;
    let mut chunk_reader = loaded.reader();
    <Apu as Device>::load(apu, &mut chunk_reader)
        .map_err(|e| VerifyError(format!("restore patched nes.apu state: {e}")))?;
    chunk_reader
        .end()
        .map_err(|e| VerifyError(format!("validate patched nes.apu chunk length: {e}")))?;
    Ok(())
}

fn validate_baseline_markers(payload: &[u8], region: Region) -> Result<()> {
    if payload.len() != NES_APU_V4_CHUNK_LEN {
        return err("baseline payload length marker failed");
    }
    if payload[0] != 0
        || payload[1] != 0
        || payload[2] != 0
        || payload[3] != 0
        || payload[12..16] != [0, 0, 0, 0]
        || payload[16] != 0
    {
        return err("baseline frame-counter cold-state markers failed");
    }
    if payload[4..12] != u64::MAX.to_le_bytes() {
        return err("baseline frame-counter irq_set_at marker failed");
    }
    // Pulse cold state: duty/period/timer/step/envelope/sweep/length zero.
    if payload[PULSE1_OFFSET..PULSE1_OFFSET + PULSE_LEN]
        .iter()
        .any(|&b| b != 0)
        || payload[PULSE2_OFFSET..PULSE2_OFFSET + PULSE_LEN]
            .iter()
            .any(|&b| b != 0)
    {
        return err("baseline pulse cold-state markers failed");
    }
    // Triangle cold state: all zero except nothing (output derived from step0=15).
    if payload[TRIANGLE_OFFSET..TRIANGLE_OFFSET + TRIANGLE_LEN]
        .iter()
        .any(|&b| b != 0)
    {
        return err("baseline triangle cold-state markers failed");
    }
    // Noise cold state: envelope+length zero, mode 0, period_index 0, timer 0, shift=1.
    if payload[NOISE_OFFSET..NOISE_OFFSET + 11]
        .iter()
        .any(|&b| b != 0)
        || payload[NOISE_OFFSET + 11..NOISE_OFFSET + 13] != [0, 0]
        || payload[NOISE_OFFSET + 13..NOISE_OFFSET + 15] != [1, 0]
    {
        return err("baseline noise cold-state markers failed");
    }
    // DMC cold state: all zero except bits_remaining=8, silence=true, next_serial=1.
    if payload[DMC_OFFSET..DMC_OFFSET + 13].iter().any(|&b| b != 0)
        || payload[DMC_BITS_REMAINING_OFFSET] != 8
        || payload[DMC_OFFSET + 14] != 1
        || payload[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2] != [0, 0]
        || payload[DMC_OFFSET + 17] != 0
        || payload[DMC_OFFSET + 18] != 0
        || payload[DMC_OFFSET + 19..DMC_OFFSET + 27]
            .iter()
            .any(|&b| b != 0)
        || payload[DMC_OFFSET + 27..DMC_OFFSET + 35] != 1u64.to_le_bytes()
        || payload[DMC_OFFSET + 35..DMC_OFFSET + 59]
            .iter()
            .any(|&b| b != 0)
    {
        return err("baseline DMC cold-state markers failed");
    }
    if payload[CORE_TICKS_OFFSET..CORE_PHASE_OFFSET]
        .iter()
        .any(|&b| b != 0)
        || payload[CORE_PHASE_OFFSET..CORE_PHASE_OFFSET + 8] != 1u64.to_le_bytes()
        || payload[CORE_IRQ_OUT_OFFSET] != 0
        || payload[CORE_STOP_FLAG_OFFSET] != 0
        || payload[CORE_STOPPED_AT_OFFSET..NES_APU_V4_CHUNK_LEN]
            .iter()
            .any(|&b| b != 0)
    {
        return err("baseline core ticks/phase/irq/stop markers failed");
    }
    let _ = region;
    Ok(())
}

pub fn initialized_comparison_apu(region: Region) -> Result<Apu> {
    if APU_CLASS.version != 4 {
        return err(format!(
            "unsupported pinned nes.apu snapshot version {}; payload layout requires v4",
            APU_CLASS.version
        ));
    }
    let timer = match region {
        Region::Ntsc => RESET_DMC_TIMER_NTSC,
        Region::Pal => RESET_DMC_TIMER_PAL,
        _ => return err("unsupported region for comparison reset model"),
    };
    let baseline = fresh_rsemu_apu(region)?;
    let baseline_payload = save_apu_payload(&baseline)?;
    validate_baseline_markers(&baseline_payload, region)?;
    let mut payload = baseline_payload.clone();
    payload[DMC_BITS_REMAINING_OFFSET] = 1;
    payload[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2].copy_from_slice(&timer.to_le_bytes());
    payload[NOISE_TIMER_OFFSET..NOISE_TIMER_OFFSET + 2]
        .copy_from_slice(&RESET_NOISE_TIMER_APU_TICKS.to_le_bytes());
    // Verify that only the intended offsets changed; the high bytes of the two
    // timers remain zero exactly as in the cold baseline.
    let mut changed = Vec::new();
    for (index, (&before, &after)) in baseline_payload.iter().zip(payload.iter()).enumerate() {
        if before != after {
            changed.push(index);
        }
    }
    let mut expected_changed = vec![
        NOISE_TIMER_OFFSET,
        DMC_BITS_REMAINING_OFFSET,
        DMC_TIMER_OFFSET,
    ];
    expected_changed.sort_unstable();
    changed.sort_unstable();
    if changed != expected_changed {
        return err(format!(
            "reset patch changed unexpected payload offsets: expected {expected_changed:?}, observed {changed:?}"
        ));
    }
    if payload[NOISE_TIMER_OFFSET..NOISE_TIMER_OFFSET + 2]
        != RESET_NOISE_TIMER_APU_TICKS.to_le_bytes()
        || payload[DMC_BITS_REMAINING_OFFSET] != 1
        || payload[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2] != timer.to_le_bytes()
    {
        return err("reset patch field values failed exact intended-offset check");
    }
    // Round-trip the patched payload through the public save/load seam.
    let apu = fresh_rsemu_apu(region)?;
    load_apu_payload(&apu, &payload)?;
    let roundtrip = save_apu_payload(&apu)?;
    if roundtrip != payload {
        return err("patched reset payload round-trip through Device::save/load changed bytes");
    }
    if apu.ticks() != 0 {
        return err(format!(
            "patched comparison APU ticks must be 0 at reset, observed {}",
            apu.ticks()
        ));
    }
    Ok(apu)
}

fn component_slice(payload: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    let end = offset
        .checked_add(len)
        .ok_or_else(|| VerifyError("component offset overflow".into()))?;
    payload
        .get(offset..end)
        .ok_or_else(|| VerifyError(format!("component slice {offset}..{end} out of range")))
}

fn assert_reader_done(reader: &ChunkReader<'_>, component: &str) -> Result<()> {
    if reader.remaining() != 0 {
        return err(format!(
            "{component}: load left {} unread byte(s)",
            reader.remaining()
        ));
    }
    Ok(())
}

fn extract_state(apu: &Apu, region: Region) -> Result<StateSnapshot> {
    let payload = save_apu_payload(apu)?;
    let mut frame = FrameCounter::new(region);
    {
        let mut reader = ChunkReader::new(component_slice(&payload, FRAME_OFFSET, FRAME_LEN)?);
        frame
            .load(&mut reader)
            .map_err(|e| VerifyError(format!("FrameCounter::load: {e}")))?;
        assert_reader_done(&reader, "FrameCounter")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("FrameCounter chunk end: {e}")))?;
    }
    let mut pulse1 = Pulse::new(true);
    {
        let mut reader = ChunkReader::new(component_slice(&payload, PULSE1_OFFSET, PULSE_LEN)?);
        pulse1
            .load(&mut reader)
            .map_err(|e| VerifyError(format!("Pulse1::load: {e}")))?;
        assert_reader_done(&reader, "Pulse1")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("Pulse1 chunk end: {e}")))?;
    }
    let mut pulse2 = Pulse::new(false);
    {
        let mut reader = ChunkReader::new(component_slice(&payload, PULSE2_OFFSET, PULSE_LEN)?);
        pulse2
            .load(&mut reader)
            .map_err(|e| VerifyError(format!("Pulse2::load: {e}")))?;
        assert_reader_done(&reader, "Pulse2")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("Pulse2 chunk end: {e}")))?;
    }
    let mut triangle = Triangle::new(false);
    {
        let mut reader =
            ChunkReader::new(component_slice(&payload, TRIANGLE_OFFSET, TRIANGLE_LEN)?);
        triangle
            .load(&mut reader)
            .map_err(|e| VerifyError(format!("Triangle::load: {e}")))?;
        assert_reader_done(&reader, "Triangle")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("Triangle chunk end: {e}")))?;
    }
    let mut noise = Noise::new(region);
    {
        let mut reader = ChunkReader::new(component_slice(&payload, NOISE_OFFSET, NOISE_LEN)?);
        noise
            .load(&mut reader)
            .map_err(|e| VerifyError(format!("Noise::load: {e}")))?;
        assert_reader_done(&reader, "Noise")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("Noise chunk end: {e}")))?;
    }
    let mut dmc = Dmc::new(region);
    {
        let mut reader = ChunkReader::new(component_slice(&payload, DMC_OFFSET, DMC_LEN)?);
        dmc.load(&mut reader)
            .map_err(|e| VerifyError(format!("Dmc::load: {e}")))?;
        assert_reader_done(&reader, "Dmc")?;
        reader
            .end()
            .map_err(|e| VerifyError(format!("Dmc chunk end: {e}")))?;
    }

    Ok(StateSnapshot {
        pulse1: snapshot_pulse(&pulse1),
        pulse2: snapshot_pulse(&pulse2),
        triangle: snapshot_triangle(&triangle),
        noise: snapshot_noise(&noise),
        dmc: snapshot_dmc(&dmc),
        frame: snapshot_frame(&frame),
    })
}

fn snapshot_pulse(pulse: &Pulse) -> PulseSnapshot {
    let period = pulse.period();
    let target = pulse.sweep.target(period);
    let overflow_muting = target > 0x07FF;
    PulseSnapshot {
        enabled: pulse.length.enabled(),
        output: pulse.output(),
        period,
        envelope_value: pulse.envelope.volume(),
        envelope_loop: pulse.envelope.loop_flag(),
        length_counter: pulse.length.value(),
        length_active: pulse.length.active(),
        length_halted: pulse.length.halted(),
        length_enabled: pulse.length.enabled(),
        sweep_target_clamped: i32::from(target),
        sweep_target_overflow_muting: overflow_muting,
        hardware_muting: pulse.sweep.muting(period),
    }
}

fn snapshot_triangle(triangle: &Triangle) -> TriangleSnapshot {
    TriangleSnapshot {
        output: triangle.output(),
        linear: triangle.linear(),
        period: triangle.period(),
        length_counter: triangle.length.value(),
        length_active: triangle.length.active(),
        length_halted: triangle.length.halted(),
        length_enabled: triangle.length.enabled(),
    }
}

fn snapshot_noise(noise: &Noise) -> NoiseSnapshot {
    NoiseSnapshot {
        output: noise.output(),
        shift: noise.shift(),
        period_cpu_cycles: noise.period_cycles(),
        envelope_value: noise.envelope.volume(),
        envelope_loop: noise.envelope.loop_flag(),
        length_counter: noise.length.value(),
        length_active: noise.length.active(),
        length_halted: noise.length.halted(),
        length_enabled: noise.length.enabled(),
    }
}

fn snapshot_dmc(dmc: &Dmc) -> DmcSnapshot {
    DmcSnapshot {
        output: dmc.output(),
        active: dmc.active(),
        bytes_remaining: dmc.bytes_remaining(),
        irq: dmc.irq(),
        rate_cpu_cycles: dmc.rate_cycles(),
    }
}

fn snapshot_frame(frame: &FrameCounter) -> FrameSnapshot {
    FrameSnapshot {
        mode: match frame.mode() {
            Mode::FourStep => "four_step".to_string(),
            Mode::FiveStep => "five_step".to_string(),
        },
        irq_inhibit: frame.inhibited(),
        irq: frame.irq(),
        cycle: u64::from(frame.cycle()),
        reset_pending: frame.reset_pending(),
    }
}

#[derive(Default)]
struct FetchServiceState {
    pending_request: Option<DmaRequest>,
    fetch_completions: Vec<FetchCompletionEvent>,
}

fn observe_pending_request(cycle: u64, apu: &Apu, pending_request: &mut Option<DmaRequest>) {
    match apu.dma_request() {
        Some(request) => {
            if pending_request.map(|p| p.serial) != Some(request.serial) {
                *pending_request = Some(request);
            }
        }
        None => {
            *pending_request = None;
        }
    }
    let _ = cycle;
}

fn service_pending_request(
    cycle: u64,
    segments: &[MemorySegment],
    context: &str,
    region_name: &str,
    apu: &Apu,
    fetch_state: &mut FetchServiceState,
) -> Result<()> {
    observe_pending_request(cycle, apu, &mut fetch_state.pending_request);
    let Some(request) = apu.dma_request() else {
        return Ok(());
    };
    let byte = read_memory_byte(segments, request.addr).ok_or_else(|| {
        VerifyError(format!(
            "{context} at {region_name}: DMC fetch address ${:04X} at cycle {cycle} is outside declared sparse memory segments",
            request.addr
        ))
    })?;
    let accepted = apu.dma_complete(request.serial, byte);
    fetch_state.fetch_completions.push(FetchCompletionEvent {
        serial: request.serial,
        kind: kind_name(request.kind),
        cycle,
        address: request.addr,
        byte,
        accepted,
    });
    if accepted {
        fetch_state.pending_request = None;
    }
    Ok(())
}

fn run_scenario(scenario: &Scenario, region: Region) -> Result<ScenarioResult> {
    let region_name = match region {
        Region::Ntsc => "ntsc",
        Region::Pal => "pal",
        _ => return err("unsupported region from call"),
    };
    let context = format!("scenario `{}`", scenario.id);
    let apu = initialized_comparison_apu(region)
        .map_err(|e| VerifyError(format!("scenario `{}` at {region_name}: {e}", scenario.id)))?;

    let reset_state = extract_state(&apu, region)?;
    let mut last_outputs = reset_state.outputs();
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
    let mut fetch_state = FetchServiceState::default();
    let mut op_index = 0usize;

    for cycle in 0..=scenario.end_cycle {
        if cycle > 0 {
            apu.advance(1);
        }
        service_pending_request(
            cycle,
            &scenario.dmc_memory,
            &context,
            region_name,
            &apu,
            &mut fetch_state,
        )?;
        while op_index < scenario.ops.len() && scenario.ops[op_index].cycle() == cycle {
            match &scenario.ops[op_index] {
                FixtureOp::Write { address, value, .. } => {
                    if !is_allowed_write(*address) {
                        return err(format!(
                            "{context} at {region_name}: unsupported write ${address:04X}"
                        ));
                    }
                    apu.write((*address - 0x4000) as u8, *value);
                }
                FixtureOp::Read {
                    open_bus, label, ..
                } => {
                    let value = apu.read(0x15, *open_bus);
                    status_reads.push(StatusReadEvent {
                        cycle,
                        label: label.clone(),
                        open_bus: *open_bus,
                        value,
                    });
                }
                FixtureOp::Observe { label, .. } => {
                    let status_peek = apu.peek(0x15, 0);
                    let state = extract_state(&apu, region)?;
                    observations.push(ObservationEvent {
                        cycle,
                        label: label.clone(),
                        status_peek,
                        outputs: state.outputs(),
                    });
                }
                FixtureOp::Checkpoint { label, .. } => {
                    let status_peek = apu.peek(0x15, 0);
                    let state = extract_state(&apu, region)?;
                    checkpoints.push(CheckpointEvent {
                        cycle,
                        label: label.clone(),
                        status_peek,
                        state,
                    });
                }
            }
            service_pending_request(
                cycle,
                &scenario.dmc_memory,
                &context,
                region_name,
                &apu,
                &mut fetch_state,
            )?;
            op_index += 1;
        }

        let state = extract_state(&apu, region)?;
        let outputs = state.outputs();
        record_transitions(cycle, &mut last_outputs, &outputs, &mut output_events);
    }

    if op_index != scenario.ops.len() {
        return err(format!(
            "{context} at {region_name}: not all operations were applied"
        ));
    }

    let final_state_snapshot = extract_state(&apu, region)?;
    let final_status = apu.peek(0x15, 0);
    let final_outputs = final_state_snapshot.outputs();
    let final_state = FinalStateEvent {
        cycle: scenario.end_cycle,
        status_peek: final_status,
        outputs: final_outputs,
        state: final_state_snapshot,
    };

    let counts = OutputEventCounts {
        pulse1: output_events.pulse1.len(),
        pulse2: output_events.pulse2.len(),
        triangle: output_events.triangle.len(),
        noise: output_events.noise.len(),
        dmc: output_events.dmc.len(),
    };
    let digests_events = OutputEventDigests {
        pulse1_sha256: json_sha256(&output_events.pulse1)?,
        pulse2_sha256: json_sha256(&output_events.pulse2)?,
        triangle_sha256: json_sha256(&output_events.triangle)?,
        noise_sha256: json_sha256(&output_events.noise)?,
        dmc_sha256: json_sha256(&output_events.dmc)?,
    };
    let digests = ResultDigests {
        status_reads_sha256: json_sha256(&status_reads)?,
        observations_sha256: json_sha256(&observations)?,
        checkpoints_sha256: json_sha256(&checkpoints)?,
        fetch_completions_sha256: json_sha256(&fetch_state.fetch_completions)?,
        final_state_sha256: json_sha256(&final_state)?,
        output_events: digests_events.clone(),
    };
    let output_events_serialized = if scenario.include_output_events {
        output_events
    } else {
        OutputEvents {
            pulse1: Vec::new(),
            pulse2: Vec::new(),
            triangle: Vec::new(),
            noise: Vec::new(),
            dmc: Vec::new(),
        }
    };

    Ok(ScenarioResult {
        scenario: scenario.id.clone(),
        scenario_description: scenario.description.clone(),
        region: region_name,
        end_cycle: scenario.end_cycle,
        dmc_memory: memory_summary(&scenario.dmc_memory),
        dmc_memory_sha256: memory_combined_sha256(&scenario.dmc_memory),
        reset_outputs: reset_state.outputs(),
        output_events_included: scenario.include_output_events,
        output_event_counts: counts,
        output_event_digests: digests_events,
        output_events: output_events_serialized,
        status_reads,
        observations,
        checkpoints,
        fetch_completions: fetch_state.fetch_completions,
        final_state,
        digests,
    })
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

// ---------------------------------------------------------------------------
// Mixer exhaustive quantitative comparison (C2-D4)
// ---------------------------------------------------------------------------

const MICRO: u64 = 1_000_000;
const PULSE_COEFFICIENT: u64 = 95_880_000;
const TND_COEFFICIENT: u64 = 159_790_000;
const PCM_MAX: u64 = i16::MAX as u64;

/// Tool-local replica of ChipComposer's documented primary NESdev mixer
/// integer micro formula (`nes-apu/src/mixer.rs`). Used only to compare the
/// cross-formula delta against rsemu's lookup tables; channel digital levels
/// are compared exactly elsewhere.
fn primary_mix_channels(pulse1: u8, pulse2: u8, triangle: u8, noise: u8, dmc: u8) -> i16 {
    let pulse_sum = u64::from(pulse1) + u64::from(pulse2);
    let pulse_micro = if pulse_sum == 0 {
        0
    } else {
        PULSE_COEFFICIENT * pulse_sum / (8_128 + 100 * pulse_sum)
    };
    let tnd_micro = u64::from(triangle) * MICRO / 8_227
        + u64::from(noise) * MICRO / 12_241
        + u64::from(dmc) * MICRO / 22_638;
    let tnd_output = if tnd_micro == 0 {
        0
    } else {
        TND_COEFFICIENT * tnd_micro / (MICRO + 100 * tnd_micro)
    };
    let total = pulse_micro.saturating_add(tnd_output);
    (total.saturating_mul(PCM_MAX) / MICRO).min(PCM_MAX) as i16
}

fn rsemu_q16_to_canonical(q16: u16) -> i16 {
    ((u64::from(q16) * 32_767) / 65_536) as i16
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

fn compute_mixer_metrics(pulse_table: &[u16], tnd_table: &[u16]) -> Result<MixerMetrics> {
    if pulse_table.len() != 31 || tnd_table.len() != 203 {
        return err(format!(
            "mixer table length mismatch: pulse={} tnd={}",
            pulse_table.len(),
            tnd_table.len()
        ));
    }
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
            let pulse_index = usize::from(p1 + p2);
            let p_q16 = u32::from(pulse_table[pulse_index]);
            for triangle in 0..=15u8 {
                for noise in 0..=15u8 {
                    for dmc in 0..=127u8 {
                        let tnd_index =
                            usize::from(triangle) * 3 + usize::from(noise) * 2 + usize::from(dmc);
                        let q16 = (p_q16 + u32::from(tnd_table[tnd_index])) as u16;
                        let rs = rsemu_q16_to_canonical(q16);
                        let chip = primary_mix_channels(p1, p2, triangle, noise, dmc);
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
    if combinations != 8_388_608 {
        return err(format!(
            "mixer exhaustive combination count mismatch: {}",
            combinations
        ));
    }
    let mean_abs_delta_micros = sum_abs_delta * 1_000_000 / combinations;
    let mean_square_scaled =
        u128::from(sum_squared_delta) * 1_000_000_000_000u128 / u128::from(combinations);
    let rms_delta_micros = isqrt_u128(mean_square_scaled) as u64;
    let mean_relative_delta_ppm = sum_relative_delta_ppm / combinations;
    let rms_relative_delta_ppm =
        isqrt_u128(u128::from(sum_squared_relative_delta_ppm) / u128::from(combinations)) as u64;
    // Exact integer covariance/variances; convert only the final quotient to
    // f64 for the square root so the pinned integer correlation is stable.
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
    Ok(MixerMetrics {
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
    })
}

fn mixer_comparison() -> Result<MixerComparison> {
    let pulse_table = PULSE_TABLE.to_vec();
    let tnd_table = TND_TABLE.to_vec();
    let metrics = compute_mixer_metrics(&pulse_table, &tnd_table)?;
    let bounds = MixerBounds {
        max_abs_delta: metrics.max_abs_delta,
        max_mean_abs_delta_micros: metrics.mean_abs_delta_micros,
        max_rms_delta_micros: metrics.rms_delta_micros,
        max_relative_delta_ppm: metrics.max_relative_delta_ppm,
        max_mean_relative_delta_ppm: metrics.mean_relative_delta_ppm,
        max_rms_relative_delta_ppm: metrics.rms_relative_delta_ppm,
        min_exact_match_count: metrics.exact_match_count,
        min_correlation_ppb: metrics.correlation_ppb,
    };
    Ok(MixerComparison {
        label: MIXER_LABEL,
        scale: MixerScale {
            q16_full_scale: 65_536,
            canonical_max: i16::MAX as u16,
            conversion: "rsemu Q16 table sum converted to canonical i16 scale by truncated integer multiplication q16 * 32767 / 65536",
            primary_formula: "ChipComposer primary NESdev formula evaluated in integer micro units (95.88, 159.79) then scaled by 32767 / 1,000,000",
        },
        tables: MixerTables {
            pulse_table_q16: pulse_table,
            tnd_table_q16: tnd_table,
        },
        metrics,
        bounds,
        notes: MIXER_NOTES,
    })
}

// ---------------------------------------------------------------------------
// Shared-algorithm PCM comparison (C2-D5)
// ---------------------------------------------------------------------------

fn region_clock(region: Region) -> (u64, u64) {
    match region {
        Region::Ntsc => (19_687_500, 11),
        Region::Pal => (53_203_425, 32),
        _ => (19_687_500, 11),
    }
}

fn advance_rsemu_to(
    apu: &Apu,
    target_cycle: u64,
    segments: &[MemorySegment],
    context: &str,
    region_name: &str,
    fetch_state: &mut FetchServiceState,
) -> Result<()> {
    while apu.ticks() < target_cycle {
        apu.advance(1);
        let cycle = apu.ticks();
        service_pending_request(cycle, segments, context, region_name, apu, fetch_state)?;
    }
    Ok(())
}

fn render_pcm_case(
    pcm: &PcmFixture,
    region: Region,
    sample_rate: u32,
    mode: &str,
) -> Result<PcmCaseResult> {
    let region_name = match region {
        Region::Ntsc => "ntsc",
        Region::Pal => "pal",
        _ => return err("unsupported PCM region"),
    };
    let context = "pcm_fixture";
    let apu = initialized_comparison_apu(region)?;
    let mut fetch_state = FetchServiceState::default();
    for write in &pcm.writes {
        apu.write((write.address - 0x4000) as u8, write.value);
        service_pending_request(
            0,
            &pcm.dmc_memory,
            context,
            region_name,
            &apu,
            &mut fetch_state,
        )?;
    }
    let divisor: u32 = match mode {
        "trace" => 1,
        "band_limited_box4" => 4,
        other => return err(format!("unsupported PCM mode `{other}`")),
    };
    let (num_hz, den) = region_clock(region);
    let denominator = den
        .checked_mul(u64::from(sample_rate))
        .and_then(|value| value.checked_mul(u64::from(divisor)))
        .ok_or_else(|| VerifyError("PCM rational denominator overflow".into()))?;
    let mut phase = 0u64;
    let mut last_cycle = 0u64;
    let mut samples = Vec::with_capacity(pcm.frames as usize);
    for _ in 0..pcm.frames {
        let mut sum = 0i32;
        for _ in 0..divisor {
            let total = phase
                .checked_add(num_hz)
                .ok_or_else(|| VerifyError("PCM phase overflow".into()))?;
            let cycles = total / denominator;
            phase = total % denominator;
            let next = last_cycle
                .checked_add(cycles)
                .ok_or_else(|| VerifyError("PCM cycle overflow".into()))?;
            advance_rsemu_to(
                &apu,
                next,
                &pcm.dmc_memory,
                context,
                region_name,
                &mut fetch_state,
            )?;
            last_cycle = next;
            let state = extract_state(&apu, region)?;
            let mixed = primary_mix_channels(
                state.pulse1.output,
                state.pulse2.output,
                state.triangle.output,
                state.noise.output,
                state.dmc.output,
            );
            sum += i32::from(mixed);
        }
        samples.push((sum / divisor as i32) as i16);
    }
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for sample in &samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(PcmCaseResult {
        region: region_name,
        sample_rate,
        mode: match mode {
            "trace" => "trace",
            _ => "band_limited_box4",
        },
        frames: pcm.frames,
        pcm_sha256: sha256_hex(&bytes),
        pcm: samples,
    })
}

fn pcm_comparison(fixture: &PcmFixture) -> Result<PcmComparison> {
    let mut results = Vec::new();
    for region in [Region::Ntsc, Region::Pal] {
        for &sample_rate in &fixture.sample_rates {
            for mode in &fixture.modes {
                results.push(render_pcm_case(fixture, region, sample_rate, mode)?);
            }
        }
    }
    Ok(PcmComparison {
        description: fixture.description.clone(),
        algorithm: PcmAlgorithm {
            description: PCM_ALGORITHM,
            format: "mono signed 16-bit little-endian PCM, one sample per output frame",
            phase: "initial render_phase=0 and start_cycle=0; exact integer rational accumulator CPU_clock_hz / (clock_denominator * sample_rate * oversample); same schedule as ChipComposer render_mono_frames",
            scale: "primary NESdev integer micro mixer formula mapped to 0..32767 canonical signed-16-bit scale; silence is 0",
            limitation: "shared documented rendering algorithm applied to rsemu channel digital states, not an independent filter validation, not rsemu host audio output, not analog/filter hardware truth; BandLimitedBox4 remains provisional and Criterion 5 remains separate",
        },
        results,
    })
}

pub fn generate_output_bytes(fixture_bytes: &[u8]) -> Result<Vec<u8>> {
    let fixture = parse_fixture(fixture_bytes)?;
    let fixture_sha256 = sha256_hex(fixture_bytes);
    let mut results = Vec::with_capacity(fixture.scenarios.len() * 2);
    for scenario in &fixture.scenarios {
        for region in [Region::Ntsc, Region::Pal] {
            results.push(run_scenario(scenario, region)?);
        }
    }
    let results_sha256 = json_sha256(&results)?;
    let output = ReferenceOutput {
        output_schema_version: OUTPUT_SCHEMA_VERSION,
        tool: ToolInfo {
            name: TOOL_NAME,
            scope: "verification-only deterministic digital base-APU reference oracle for NTSC/PAL with quantitative mixer diagnostic and shared-algorithm PCM; not production APU selection or hardware truth",
            reference: ReferenceProvenance {
                rsemu_dev_nes: ReferenceCrate {
                    version: R_SEMU_DEV_NES_VERSION,
                    crates_io_checksum_sha256: R_SEMU_DEV_NES_CHECKSUM,
                    git_commit: R_SEMU_DEV_NES_GIT_COMMIT,
                    license: "MIT",
                },
                rsemu_core: ReferenceCrate {
                    version: R_SEMU_CORE_VERSION,
                    crates_io_checksum_sha256: R_SEMU_CORE_CHECKSUM,
                    git_commit: R_SEMU_CORE_GIT_COMMIT,
                    license: "MIT",
                },
            },
            reset_model: RESET_MODEL,
            phase_model: PHASE_MODEL,
            dma_service_policy: DMA_SERVICE_POLICY,
            event_order: EVENT_ORDER,
            comparison_method: COMPARISON_METHOD,
            limitations: LIMITATIONS.to_vec(),
            timing_policy_exclusions: vec![
                "C2-D3 $4017 mode/inhibit timing: fixtures avoid observing the pending window between a $4017 write and its delayed effective cycle; rsemu applies mode/inhibit immediately while ChipComposer applies them at the effective cycle. Observables are placed at/after the effective cycle.",
                "C2-D3 frame-clock versus channel-timer ordering: fixtures avoid same-cycle coincidences where a frame clock changes channel gating/sweep period on a cycle that also has a channel timer expiry/sequencing interaction. Retained policy is ChipComposer timers-before-frame-clocks; rsemu frame-clocks-before-timers.",
                "C2-D3 $4017 delayed write + immediate M=1 clocks on pulse are observed after the effective cycle with timer periods chosen so no pulse timer expiry coincides with the effective cycle.",
                "Pulse sweep negative target: rsemu public Sweep::target getter clamps to 0 while ChipComposer debug snapshot exposes signed -1; comparison uses clamped target plus exact timer/output behavior.",
            ],
        },
        fixture: FixtureInfo {
            fixture_id: fixture.fixture_id.clone(),
            fixture_schema_version: fixture.schema_version,
            description: fixture.description.clone(),
            fixture_file_sha256: fixture_sha256,
            scenario_count: fixture.scenarios.len(),
            pcm_fixture_description: fixture.pcm_fixture.description.clone(),
            pcm_frame_count: fixture.pcm_fixture.frames,
            pcm_sample_rates: fixture.pcm_fixture.sample_rates.clone(),
            pcm_modes: fixture.pcm_fixture.modes.clone(),
            timing_policy_exclusions: fixture.timing_policy_exclusions.clone(),
        },
        mixer_comparison: mixer_comparison()?,
        pcm_comparison: pcm_comparison(&fixture.pcm_fixture)?,
        results_sha256,
        results,
    };
    let mut bytes = serde_json::to_vec_pretty(&output)
        .map_err(|e| VerifyError(format!("serialize output JSON: {e}")))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn generate_from_paths(fixture_path: &Path, output_path: &Path) -> Result<(String, String)> {
    let fixture_bytes = fs::read(fixture_path)?;
    let output_bytes = generate_output_bytes(&fixture_bytes)?;
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(output_path, &output_bytes)?;
    let fixture_sha = sha256_hex(&fixture_bytes);
    let output_sha = sha256_hex(&output_bytes);
    Ok((fixture_sha, output_sha))
}

pub fn check_bytes(fixture_bytes: &[u8], expected_bytes: &[u8]) -> Result<(String, String)> {
    let generated = generate_output_bytes(fixture_bytes)?;
    let fixture_sha = sha256_hex(fixture_bytes);
    let expected_sha = sha256_hex(expected_bytes);
    let generated_sha = sha256_hex(&generated);
    if expected_bytes != generated.as_slice() {
        return err(format!(
            "output mismatch: expected sha256 {expected_sha}, generated sha256 {generated_sha}"
        ));
    }
    Ok((fixture_sha, generated_sha))
}

pub fn check_from_paths(fixture_path: &Path, expected_path: &Path) -> Result<(String, String)> {
    let fixture_bytes = fs::read(fixture_path)?;
    let expected_bytes = fs::read(expected_path)?;
    check_bytes(&fixture_bytes, &expected_bytes)
}

#[cfg(test)]
mod tests;
