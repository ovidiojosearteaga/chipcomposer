//! Standalone M2 Criterion 5 independent reference tool using pinned rsemu
//! crates plus rsemu's public host audio path.
//!
//! Scope: deterministic compiled-composition digital replay for the original
//! NTSC RP2A03 and PAL RP2A07 base APU (including deeper DMC reader/output
//! behavior), a quantitative cross-formula mixer reference, a shared-schedule
//! per-frame combined-mixer reference, and an independent different-renderer
//! host-audio PCM/filter reference. This is a verification-only tool. It does
//! not select a production APU, claim hardware truth, model CPU/DMA stalls, or
//! claim bit-identical PCM across structurally different renderers.
//!
//! See `README.md` for provenance, exact schemas, shared reset/service/order
//! policies, loop semantics, host audio filter/resampler configuration, and
//! limitations.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use rsemu_core::device::Device;
use rsemu_core::host::audio::{AudioStream, PoleKind, SampleFormat};
use rsemu_core::props::Props;
use rsemu_core::state::{ChunkReader, MachineShape, Migrations, Source, StateReader, StateWriter};
use rsemu_dev_nes::apu::MAX_SAMPLE_BUFFER;
use rsemu_dev_nes::apu::audio::NesAudio;
use rsemu_dev_nes::apu::dmc::Dmc;
use rsemu_dev_nes::apu::frame::{FrameCounter, Mode};
use rsemu_dev_nes::apu::mixer::{PULSE_TABLE, TND_TABLE};
use rsemu_dev_nes::apu::noise::Noise;
use rsemu_dev_nes::apu::pulse::Pulse;
use rsemu_dev_nes::apu::triangle::Triangle;
use rsemu_dev_nes::apu::{APU_CLASS, Apu, DmaKind, DmaRequest, Region};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const TOOL_NAME: &str = "m2-c5";
pub const OUTPUT_SCHEMA_VERSION: u32 = 1;
pub const INPUT_SCHEMA: &str = "chipcomposer.m2-c5-reference-input.v1";
pub const INPUT_SCHEMA_VERSION: u32 = 1;

pub const R_SEMU_DEV_NES_VERSION: &str = "0.2.2";
pub const R_SEMU_DEV_NES_CHECKSUM: &str =
    "14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf";
pub const R_SEMU_DEV_NES_GIT_COMMIT: &str = "f93443a9a9f0514a8023c0f27938120e2af23349";
pub const R_SEMU_CORE_VERSION: &str = "0.2.3";
pub const R_SEMU_CORE_CHECKSUM: &str =
    "539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c";
pub const R_SEMU_CORE_GIT_COMMIT: &str = "99e1469cc66d76f4ad72d25d65e1284f890a2248";
pub const TOOL_LOCKFILE_SHA256: &str =
    "4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d";

/// C2-D4 exhaustive cross-formula mixer maximum absolute delta in canonical
/// signed-16 units (rsemu lookup approximation vs ChipComposer primary NESdev
/// integer micro formula). Used as the per-frame shared-schedule quantitative
/// bound.
pub const C2_D4_EXHAUSTIVE_MAX_ABS_DELTA: u32 = 456;

/// Dense unlooped checkpoint coverage bound (maximum stride). Actual dense
/// coverage selects `min(config.checkpoint_stride_cycles, this value)`.
pub const DENSE_MAX_GAP_CYCLES: u64 = 512;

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

const RESET_MODEL: &str = "Declared deterministic comparison reset model built from rsemu-dev-nes 0.2.2 cold construction (Apu::new with region, sample-buffer=0 for digital/mixer paths or explicit nonzero capacity for host-audio path, put-phase=1) then restored through the public Device::save/Device::load seam from a runtime-generated baseline nes.apu v4 chunk payload (171 bytes; pinned layout and reset values assertion/test-validated, not a checked-in artifact) patched at only three intended fields: DMC timer u16 at offset 101 set to the region rate-index-0 divider reload count (213 NTSC / 198 PAL), DMC bits_remaining u8 at offset 99 set to 1 (silence=true), and noise timer u16 at offset 82 set to 1 APU tick so ChipComposer's deterministic noise countdown of 4 CPU cycles / first shift at CPU cycle 4 aligns with rsemu's get-cycle timer. All other bytes match cold construction: ticks=0, phase=1, DMC output=0, buffer=None, shift=0, bytes_remaining=0, irq=false, DMA request=None, frame cold state, pulse cold state, triangle step0/output15, noise LFSR=1/period index0/mode normal. The first APU get cycle is CPU cycle 2. This is a deterministic emulation/comparison policy aligned with ChipComposer's declared APU-only reset policy and triangle reset policy (C2-D3), not a universal physical power-on/reset claim; NESdev leaves CPU/APU get-put alignment random (two phases) and DMC internal reset/output-unit phase undocumented/revision-dependent. Because this reset model is a declared comparison input aligned with ChipComposer's APU-only reset policy, exact agreement validates rsemu's independent channel implementation under shared boundary conditions and does not independently validate ChipComposer's reset policy against hardware or another model. DMC not_before/enable-latch/fetch-spacing behavior is deliberately not exercised as a comparison input.";
const PHASE_MODEL: &str = "Apu::new(put-phase=1): CPU cycle 1 is a put cycle and CPU cycle 2 is the first APU get cycle; odd CPU cycles are put and even cycles are get. Pulse timers and DMC timer input clock on get cycles; triangle and noise timers clock on every CPU cycle in the reference (noise timer patched to 1 APU tick aligns its four-CPU-cycle first shift to CPU cycle 4 with ChipComposer's patched initial countdown-4 noise model). DMC rate-index-0 reset countdown is 213/198 APU ticks, so the first DMC output clock is CPU cycle 428 NTSC / 398 PAL; at that clock the one-clock empty-shifter boundary loads the buffered byte without applying a delta, and later clocks reload using the selected $4010 rate period. rsemu write_control does not reset the DMC timer. The triangle timer runs every CPU cycle and gates only the sequencer step/output. This is a deterministic comparison phase model, not a universal physical power-on phase claim.";
const DMA_SERVICE_POLICY: &str = "Declared M2 APU-only synchronous byte-service abstraction (not CPU/DMA timing): after advancing one CPU cycle, and after each fixture operation in listed order, the adapter immediately observes any visible rsemu DmaRequest, reads the fixture byte at request.addr, and calls the public Apu::dma_complete(serial, byte) in the same logical cycle at that point in operation order. A request created by a fixture operation at cycle c is serviced immediately after that operation before later same-cycle operations; a request created by an output clock during advance(1) is serviced at that same cycle before fixture operations; loop reload requests are serviced at the same logical cycle as the output buffer-empty clock. Completion is not gated on request.not_before: rsemu enable-latch/fetch-spacing not_before values remain reference metadata only, and rsemu's not_before/enable-latch/fetch-spacing behavior is deliberately not exercised as a comparison input. Any fetch address outside declared DMC memory, any unaccepted completion, or any unserviced request remaining at the replay horizon fails closed. No halt, dummy, alignment, get/put choreography, stall length, OAM arbitration, aborted-DMA timing, or game-cycle timing is modeled or claimed.";
const EVENT_ORDER: &str = "For c = 0..=horizon: at c>0 call Apu::advance(1) once; then service any DMC request created by that tick at cycle c; then apply scheduled operations stamped c in listed order, servicing any request created by each operation immediately after that operation and before later same-cycle operations; then capture any checkpoint due at c. Same-cycle operations preserve listed order. Cycle-0 multiple register writes are abstract APU-level inputs, not CPU-emittable/hardware timing evidence; cycle-0 status is not hardware timing evidence.";
const LOOP_POLICY: &str = "Loop-enabled operation schedule mirrors production TimelineContext loop_range semantics (declared deterministic policy, not hardware timing): operations with cycle < loop_start are pre-loop and applied once at their original cycles; operations with loop_start <= cycle < loop_end are repeated at cycle + k*(loop_end-loop_start) for k=0,1,2,... while the effective cycle is <= the replay horizon (exact u64/u128 checked integer arithmetic); operations with cycle >= loop_end are ignored while looping; same-cycle order preserves the original operation-list order. Unlooped replay applies every operation once at its original cycle. No CPU/DMA stall timing is implied.";
const DIGITAL_CHECKPOINT_POLICY: &str = "Unlooped compiled-case primary checkpoints use sorted unique cycles from {checkpoint_min_cycle if <=duration, every distinct compiled operation cycle >=checkpoint_min_cycle, stride multiples of checkpoint_stride_cycles >=checkpoint_min_cycle up to duration, duration if include_final_checkpoint}; duration final state is always recorded. Additional dense unlooped coverage uses sorted unique cycles from {checkpoint_min_cycle, every operation cycle >=checkpoint_min_cycle, stride multiples of min(checkpoint_stride_cycles, 512) >=checkpoint_min_cycle, duration} with the maximum consecutive gap measured and required <=512 cycles. Looped compiled checkpoints use a small deterministic set derived from loop_range and horizon: {loop_start, loop_end, end + len/4, end + len/2, end + len, end + 2*len if <=duration, duration}, sorted unique. COMP-1 unchanged v1 manual cases use primary checkpoints from {checkpoint_min_cycle, every operation cycle >=checkpoint_min_cycle, fixture observations with cross-model full-state flag >=4, frame-timer coincidence cycles, stride multiples, declared end}, explicitly excluding cycle0_setup from full-state checkpoints under the $4017 pending window; v1 dense coverage uses stride <=512 from 4 to declared end with exact channel outputs/status. Status reads, observations, checkpoints, and per-frame sample targets inside a $4017 pending window are rejected closed.";
const PER_FRAME_MIXER_POLICY: &str = "Per-frame combined-mixer reference applies rsemu's own Q16 mixer output on the production-matching rational sample schedule and is a shared-schedule quantitative comparison, NOT exact mixer equality and NOT independent filter validation. frames = smallest n>=1 with floor(n*cpu_num/(cpu_den*rate)) >= declared_duration_cycles. For each frame/subframe, total = phase + cpu_num; cycles = total/(cpu_den*rate*divisor); phase = total % (cpu_den*rate*divisor); advance exactly to cumulative target applying the unlooped or documented loop-enabled operation schedule and synchronous DMC service; sample rsemu Apu::output() Q16; convert canonical i16 as trunc(q16 * 32767 / 65536); Trace uses 1 sample, BandLimitedBox4 averages 4 samples with truncating i32 division matching production. Root comparator asserts abs(production_sample - reference_sample) <= 456 canonical units (pinned C2-D4 exhaustive max delta). Looped arrays are a shared-schedule/quantitative combined-mixer check, not independent looped filter/PCM validation.";
const HOST_AUDIO_ALGORITHM: &str = "Independent different-renderer host-audio PCM reference uses rsemu's public host path, not a self-written filter: a comparison Apu is constructed with explicit nonzero sample-buffer capacity (never sample-buffer=0), driven through the unlooped full timeline with the declared event order/synchronous DMC service to the last production frame target cycle, asserted zero APU ring drops, wrapped in rsemu_dev_nes::apu::audio::NesAudio as a rsemu_core::host::audio::AudioSource, and played through AudioStream::new(Box::new(NesAudio::new(Arc<Apu>)), out_rate, SampleFormat::S16) with an increased queue limit. AudioStream::pull() drains all buffered APU samples once after the drive; raw AudioBuffer::bytes() is used for exact mono S16 little-endian PCM hashing/extraction. NesAudio: source rate is exactly CPU_clock/2 (NTSC 9843750/11 Hz, PAL 53203425/64 Hz), mono, preferred format S16, declared output stage is three first-order backward-difference f32 poles at the APU rate in declaration order: high-pass 90 Hz, high-pass 440 Hz, low-pass 14000 Hz. Each APU Q16 sample is centred by (q16 - 32768) as i16 (silence -32768 before filtering; large offset removed by the 90 Hz high-pass transient). The resampler starts at phase 0, adds step = out_rate * in_den per input frame, emits when phase >= in_num (period), averages the complete input frames accumulated for that output window (variable-width box, no fractional weighting), holds the last value only if an output window receives no input, and emits nothing for a trailing partial input window at the end of the drive. Host PCM frames can equal the production rational frame count or be one fewer, depending on whether the exact input sample count fills the final window; this is recorded explicitly per result, never silently assumed. Comparison is a different-renderer metric comparison (alignment, normalized correlation, RMS envelope, coarse spectral bands, peak/RMS scale) with fixture-specific tolerances justified by controlled negative controls; it is not bit-identical PCM, not analog/hardware truth, and not validation of ChipComposer's filter; BandLimitedBox4 remains provisional.";
const COMPARISON_METHOD: &str = "Digital checkpoints/states/status reads/fetch completions are compared exactly under the declared shared reset, phase, synchronous DMC service, and loop policies (no tolerance, cycle shift, or normalization for digital channel/status surfaces). COMP-1 unchanged v1 replay includes exact comparison of the cycle-2,500,000 $4015 read return/open-bus value and exact primary checkpoints at conservative frame-timer coincidence cycles; no hardware ordering equivalence is claimed. The mixer cross-formula reference is quantitative/diagnostic with computed/pinned exhaustive bounds (not exact equality). Per-frame combined-mixer arrays are compared with the pinned C2-D4 exhaustive maximum absolute delta 456 canonical units on the production-matching rational sample schedule. Host-audio PCM is an independent different-renderer metric comparison with documented preprocessing and fixture-specific tolerances justified by controlled baseline and negative-control measurements; it is not bit-identical PCM and not hardware/analog truth. Reference golden comparison in this tool is exact UTF-8 byte equality between generated canonical pretty JSON plus trailing newline and the checked-in expected output.";
const LIMITATIONS: [&str; 14] = [
    "Scope is original NTSC RP2A03 and PAL RP2A07 base APU digital channels, frame/status, deeper DMC reader/output behavior, quantitative mixer comparison, shared-schedule combined-mixer reference, and independent different-renderer host-audio PCM metric comparison. Expansion audio, Dendy, early 2A03 noise variants, and analog/filter hardware truth are excluded.",
    "No CPU, PPU, cartridge bus, OAM DMA, DMA halt/dummy/alignment/get choreography, CPU stall count, aborted-DMA timing, or game-cycle timing is modeled or claimed.",
    "DMC byte service is the declared M2 APU-only synchronous reader-service abstraction; completion cycles are not hardware DMA get/stall cycles or a CPU stall model. rsemu not_before/enable-latch metadata is not a comparison input.",
    "The restoration/reconstruction reset state, triangle reset phase/DAC, noise timer alignment, and DMC timer/output-unit phase are declared deterministic comparison policies aligned to ChipComposer's approved C2-D3 reset policy; they are not universal physical reset states. Exact agreement under shared resets/service validates rsemu's independent channel logic under those boundaries, not ChipComposer's policy choices against hardware.",
    "Retained C2-D3 timing policies ($4017 delayed effective cycle mode/inhibit application and frame-clock versus channel-timer ordering) are documented exclusions. Except for the unchanged COMP-1 v1 fixture's four conservative NTSC four-step-frame/triangle-timer coincidence cycles (exact primary checkpoints show non-divergence for that schedule), fixtures avoid observing the $4017 pending window and same-cycle ordering coincidences where those policies could differ; this is recorded in fixture metadata/README.",
    "Pulse sweep target representation: rsemu's public Sweep::target getter returns a nonnegative clamped value while ChipComposer's debug snapshot exposes a signed wide target (-1 for pulse-1 negative targets). Comparison uses the documented nonnegative clamped target plus both target-overflow and hardware muting; observable timer/output behavior is exact.",
    "No overall mixer exact-equality or hardware parity is claimed: rsemu uses NESdev's lookup approximation (95.52/163.67 Q16 tables) while ChipComposer uses the primary NESdev formula (95.88/159.79 integer micro). The exhaustive comparison is quantitative/diagnostic with computed/pinned bounds only; per-frame combined output is bounded by 456 canonical units.",
    "Host-audio PCM is produced by rsemu's own different host renderer (centering, 90/440 Hz high-pass and 14 kHz low-pass poles at APU rate, box decimator) while production render uses ChipComposer's canonical mixer and Trace/BandLimitedBox4 schedule. The comparison is metric/tolerance-based, not bit-identical, not independent validation of ChipComposer's filter, and not analog truth. BandLimitedBox4 remains provisional.",
    "rsemu's $4011 same-cycle automatic-update collision is not modeled (the write always takes effect); an audit rejects any C5 fixture/schedule where a $4011 write collides with a modeled rsemu DMC output clock.",
    "rsemu exposes no direct pulse duty/timer-counter/envelope internal/divider or sweep divider getters and no noise mode/index/timer-counter getters; comparison uses documented public getters/states only and avoids comparing private internals. Component extraction uses the pinned v4 snapshot layout via public Device::save + StateReader/ChunkReader and public component load methods; any rsemu pin change requires revalidating layout offsets and regenerating expected output.",
    "Cycle-0 multiple writes are abstract APU-level inputs, not CPU-emittable/hardware timing evidence; cycle-0 status is not hardware timing evidence. The derived M3-strict compiled cases contain no $4015 reads; the COMP-1 unchanged v1 cases explicitly exercise the $4015 read/open-bus return exactly at cycle 2,500,000 with open_bus=0x20 and compare its returned value.",
    "This tool is verification-only and does not resolve ADR-006, select or approve a production APU/driver, or authorize M3/M4/GUI/MIDI/product changes; it is a bounded test-only reference, not hardware truth and not M2 acceptance.",
    "The nes.apu v4 baseline payload is generated at runtime through public Device::save and patched at assertion-verified intended offsets only, not checked in; it is not hardware reset truth.",
    "Host-audio comparison includes an explicit initial filter transient and possible one-frame trailing resampler partial window (recorded per result as either production_frames or production_frames - 1 depending on exact rational fill); the root comparator must document and handle both rather than assuming bit-identical frame streams. DMC memory is sparse immutable fixture data; reads outside declared memory fail closed.",
];
const TIMING_POLICY_EXCLUSIONS: [&str; 4] = [
    "C2-D3 $4017 mode/inhibit timing: rsemu applies mode/inhibit immediately while ChipComposer applies them at the delayed effective cycle; fixtures place no status read, observation, checkpoint, or per-frame sample target inside a pending window. Compiled fixtures and the COMP-1 unchanged v1 fixture write $4017 at cycle 0 with effective cycle 4 and checkpoints start at cycle 4; v1 cycle0_setup is preserved as metadata only, not an exact cross-model full-state checkpoint.",
    "C2-D3 frame-clock versus channel-timer ordering: retained ChipComposer policy clocks channel timers before same-cycle frame clocks while rsemu clocks frame clocks before timers; compiled C5 fixtures avoid observable coincidences. The unchanged COMP-1 v1 fixture conservatively reports four NTSC four-step-frame/triangle-timer coincidences (zero PAL); they are not retimed or excluded, exact full-state primary checkpoints at those cycles show no observable divergence for this schedule, and the retained policy remains documented rather than generalized.",
    "Pulse sweep negative target: rsemu public Sweep::target clamps to 0 while ChipComposer debug snapshot exposes signed -1; comparison uses clamped target plus exact timer/output behavior.",
    "DMC incomplete read endpoint marker / aborted DMA and $4011 same-cycle timer-clock collision: not modeled; $4011 collision is audited absent for checked-in fixtures and remains outside approved C2-D8 scope.",
];

const MIXER_LABEL: &str = "quantitative/diagnostic cross-formula comparison only (rsemu lookup approximation vs ChipComposer-equivalent primary NESdev formula); not exact equality and not hardware truth; channel digital levels remain exact";
const MIXER_NOTES: &str = "rsemu-dev-nes 0.2.2 exposes NESdev's lookup approximation (PULSE_TABLE[31] from 95.52 and TND_TABLE[203] from 163.67 in Q16). ChipComposer implements the primary NESdev formula (95.88/159.79 evaluated in integer micro units). The tool replicates ChipComposer's documented integer micro formula and converts rsemu's Q16 result to canonical signed-16 scale by truncated integer multiplication q16 * 32767 / 65536. All 8,388,608 legal channel combinations (p1 0..=15, p2 0..=15, triangle 0..=15, noise 0..=15, dmc 0..=127) are enumerated. Absolute deltas are canonical signed-16 units; relative deltas are per-combination truncated ppm ratios delta * 1,000,000 / max(chip, reference) with zero denominator treated as zero relative error, then max/mean/RMS over all combinations. Bounds are computed exhaustively, pinned, and enforced; they are not arbitrary tolerance and do not alter production mixer constants. The pinned C2-D4 maximum absolute delta 456 canonical units is also used as the per-frame shared-schedule combined-mixer bound.";
const HOST_AUDIO_CLASSIFICATION: &str = "independent different-renderer filtered PCM metric comparison requiring justified metrics/tolerances; not bit-identical PCM, not filter/hardware truth, and not validation of ChipComposer's reset policy. Production comparison uses Trace and provisional BandLimitedBox4 rendered over the production frame window covering duration; host reference is rsemu's public host audio path run over the unlooped full timeline only (host_audio.include_looped=false).";
const HOST_AUDIO_PREPROCESSING: &str = "Root comparator preprocessing (documented, deterministic): the root comparator fails closed unless the common prefix has at least 34,848 frames (1024 warm-up + 32,768 analysis + 1024 edge margin + 32 lag-search margin). It aligns the equal-length prefix from frame 0 (host reference withholds one trailing partial resampler window). Analysis segment length is 34,816 frames (2^16 zero-padded); a zero-phase FFT brick-wall band-pass 400-2500 Hz is applied identically to both signals over that whole segment, then the central 32,768-frame window [1024, 33792) is used for metrics (1024-frame margin on each side limits FFT ringing). Alignment lag is searched within +/-32 output frames by normalized Pearson correlation on that window; the accepted result additionally requires |best_lag| <= 8 frames. At best lag the overlap is demeaned per signal, then metrics are computed over the band-passed/demeaned overlap: normalized Pearson waveform correlation, RMS-envelope correlation over 256-frame windows, coarse spectral-band fractions with Hann-windowed FFT (first power of two <= overlap) over band edges [400, 600, 850, 1150, 1500, 1900, 2500] Hz and their cosine/max-fraction delta, and RMS/peak relative error in canonical i16 units. Only the common mid-band is used for these metrics; raw high-frequency/DC/scale/filter-transient differences remain documented different-renderer limitations. Tolerances are fixture-specific and justified by measured baseline ranges plus negative controls (silence, 256-frame shift, amplitude half, cross-region, reversed render).";
const HOST_AUDIO_TRAILING_NOTE: &str = "rsemu AudioStream/Resampler emits an output frame only when its rational accumulator reaches a complete output window; a final trailing partial input window is not flushed. Depending on exact rational fill, host PCM frames can equal the production frame count or be production_frames - 1 (for example COMP-1 v1 at 44.1 kHz emits production_frames, while 48 kHz and the compiled cases withhold one frame). Counts are recorded per result and never assumed.";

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

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn json_sha256<T: Serialize>(value: &T) -> Result<String> {
    let bytes = serde_json::to_vec(value).map_err(|e| VerifyError(e.to_string()))?;
    Ok(sha256_hex(&bytes))
}

fn pcm_le_bytes(pcm: &[i16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pcm.len() * 2);
    for sample in pcm {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

fn is_lower_hex_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn validate_sha256_text(value: &str, context: &str) -> Result<()> {
    if !is_lower_hex_sha256(value) {
        return err(format!(
            "{context}: expected 64 lowercase hexadecimal sha256 digits, got `{value}`"
        ));
    }
    Ok(())
}

fn decode_hex_bytes(value: &str, context: &str) -> Result<Vec<u8>> {
    if value.is_empty() || value.len() % 2 != 0 {
        return err(format!(
            "{context}: hex byte string must be non-empty and even length"
        ));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return err(format!(
            "{context}: hex byte string must contain only lowercase hex digits"
        ));
    }
    hex::decode(value).map_err(|e| VerifyError(format!("{context}: invalid hex: {e}")))
}

fn decode_pcm_hex(value: &str, context: &str) -> Result<Vec<u8>> {
    let bytes = decode_hex_bytes(value, context)?;
    if hex::encode(&bytes) != value {
        return err(format!("{context}: non-canonical hex encoding"));
    }
    if bytes.len() % 2 != 0 {
        return err(format!("{context}: PCM byte length is odd"));
    }
    Ok(bytes)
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

// ---------------------------------------------------------------------------
// Input fixture schema and validation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputFixture {
    pub schema: String,
    pub schema_version: u32,
    pub fixture_id: String,
    pub description: String,
    pub provenance: InputProvenance,
    pub reference_config: ReferenceConfig,
    pub cases: Vec<InputCase>,
    pub v1_cases: Vec<ManualV1Case>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputProvenance {
    pub compiled_timeline_provenance: String,
    pub generated_by: String,
    pub reference_tool_input_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReferenceConfig {
    pub checkpoint_min_cycle: u64,
    pub checkpoint_stride_cycles: u64,
    pub include_final_checkpoint: bool,
    pub include_operation_cycle_checkpoints: bool,
    pub per_frame_mixer: PerFrameMixerConfig,
    pub host_audio: HostAudioConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PerFrameMixerConfig {
    pub sample_rate_hz: u32,
    pub modes: Vec<String>,
    pub include_unlooped: bool,
    pub include_looped: bool,
    pub looped_horizon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HostAudioConfig {
    pub sample_rates_hz: Vec<u32>,
    pub include_unlooped: bool,
    pub include_looped: bool,
    pub looped_horizon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputCase {
    pub case_id: String,
    pub region: String,
    pub hardware_model: String,
    pub source_project_path: String,
    pub source_project_sha256: String,
    pub dmc_memory: InputDmcMemory,
    pub operation_count: usize,
    pub compiler: InputCompiler,
    pub operations: Vec<InputOperation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualV1Case {
    pub case_id: String,
    pub fixture_id: String,
    pub source_fixture_path: String,
    pub source_fixture_sha256: String,
    pub region: String,
    pub hardware_model: String,
    pub declared_end_cycle: u64,
    pub render_window: ManualRenderWindow,
    pub dmc_image: InputDmcMemory,
    pub operation_count: usize,
    pub operations: Vec<InputOperation>,
    pub fixture_observations: Vec<ManualObservation>,
    pub frame_timer_coincidence_cycles: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ManualRenderWindow {
    pub sample_rate_hz: u32,
    pub start_cycle: u64,
    pub rendering_mode: String,
    pub loop_enabled: bool,
    pub frames: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ManualObservation {
    pub label: String,
    pub cycle: u64,
    pub cross_model_full_state_checkpoint: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputDmcMemory {
    pub base_address: u16,
    pub bytes_hex: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputCompiler {
    pub compilation_identity_hash: String,
    pub compiler_version: u32,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub driver_binary_hash: Option<String>,
    pub driver_profile_hash: String,
    pub driver_profile_version: u32,
    pub driver_reference: DriverReference,
    pub driver_source_hash: Option<String>,
    pub duration_cycles: u64,
    pub effect_registry_hash: String,
    pub effect_registry_version: u32,
    pub loop_range: LoopRange,
    pub project_revision: u64,
    pub refresh_hz: u32,
    pub song_id: u32,
    pub timeline_content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CompilerDiagnostic {
    pub rule_id: String,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DriverReference {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LoopRange {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InputOperation {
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
}

impl InputOperation {
    fn cycle(&self) -> u64 {
        match self {
            Self::Write { cycle, .. } | Self::Read { cycle, .. } => *cycle,
        }
    }
}

pub fn parse_fixture(bytes: &[u8]) -> Result<InputFixture> {
    let fixture: InputFixture =
        serde_json::from_slice(bytes).map_err(|e| VerifyError(format!("fixture JSON: {e}")))?;
    validate_fixture(&fixture)?;
    Ok(fixture)
}

fn validate_fixture(fixture: &InputFixture) -> Result<()> {
    if fixture.schema != INPUT_SCHEMA {
        return err(format!(
            "unsupported fixture schema `{}` (expected `{INPUT_SCHEMA}`)",
            fixture.schema
        ));
    }
    if fixture.schema_version != INPUT_SCHEMA_VERSION {
        return err(format!(
            "unsupported fixture schema_version {} (expected {INPUT_SCHEMA_VERSION})",
            fixture.schema_version
        ));
    }
    if fixture.fixture_id.trim().is_empty() {
        return err("fixture_id must be non-empty");
    }
    if fixture.description.trim().is_empty() {
        return err("fixture description must be non-empty");
    }
    for (field, value) in [
        (
            "provenance.compiled_timeline_provenance",
            &fixture.provenance.compiled_timeline_provenance,
        ),
        ("provenance.generated_by", &fixture.provenance.generated_by),
        (
            "provenance.reference_tool_input_rule",
            &fixture.provenance.reference_tool_input_rule,
        ),
    ] {
        if value.trim().is_empty() {
            return err(format!("{field} must be non-empty"));
        }
    }
    validate_reference_config(&fixture.reference_config)?;
    if fixture.cases.is_empty() {
        return err("fixture must contain at least one compiled case");
    }
    if fixture.v1_cases.is_empty() {
        return err("fixture must contain at least one COMP-1 v1 manual case");
    }
    let mut seen = BTreeSet::new();
    for case in &fixture.cases {
        validate_case(case)?;
        if !seen.insert(case.case_id.as_str()) {
            return err(format!("duplicate case_id `{}`", case.case_id));
        }
    }
    let first_v1 = &fixture.v1_cases[0];
    for case in &fixture.v1_cases {
        validate_manual_v1_case(case)?;
        if !seen.insert(case.case_id.as_str()) {
            return err(format!("duplicate case_id `{}`", case.case_id));
        }
        if case.fixture_id != first_v1.fixture_id
            || case.source_fixture_path != first_v1.source_fixture_path
            || case.source_fixture_sha256 != first_v1.source_fixture_sha256
        {
            return err("all v1_cases must share one unchanged source fixture metadata");
        }
    }
    for case in &fixture.cases {
        validate_case_checkpoints_against_pending_windows(case, &fixture.reference_config)?;
    }
    for case in &fixture.v1_cases {
        validate_manual_case_against_pending_windows(case, &fixture.reference_config)?;
    }
    Ok(())
}

fn validate_case_checkpoints_against_pending_windows(
    case: &InputCase,
    config: &ReferenceConfig,
) -> Result<()> {
    let duration = case.compiler.duration_cycles;
    let unlooped_schedule = scheduled_operations(&case.operations, false, None, duration)?;
    let sparse = unlooped_checkpoint_cycles(config, case);
    let (_, dense) = dense_checkpoint_cycles(config, case, &sparse);
    let mut unlooped_extra = dense.clone();
    unlooped_extra.push(duration);
    validate_replay_targets_not_in_pending_windows(
        &unlooped_schedule,
        &format!("case `{}` unlooped checkpoints/final state", case.case_id),
        &unlooped_extra,
    )?;
    let looped_schedule = scheduled_operations(
        &case.operations,
        true,
        Some(case.compiler.loop_range),
        duration,
    )?;
    let looped_cycles = looped_checkpoint_cycles(case);
    let mut looped_extra = looped_cycles;
    looped_extra.push(duration);
    validate_replay_targets_not_in_pending_windows(
        &looped_schedule,
        &format!("case `{}` looped checkpoints", case.case_id),
        &looped_extra,
    )?;
    Ok(())
}

fn validate_manual_case_against_pending_windows(
    case: &ManualV1Case,
    config: &ReferenceConfig,
) -> Result<()> {
    let end = case.declared_end_cycle;
    let schedule = scheduled_operations(&case.operations, false, None, end)?;
    let sparse = manual_primary_checkpoint_cycles(config, case);
    let (_, dense) = manual_dense_checkpoint_cycles(config, case, &sparse);
    let mut extra = dense.clone();
    extra.extend(sparse.iter().copied());
    extra.push(end);
    validate_replay_targets_not_in_pending_windows(
        &schedule,
        &format!(
            "v1 case `{}` unlooped checkpoints/final state",
            case.case_id
        ),
        &extra,
    )?;
    let windows = pending_4017_windows(&schedule);
    for observation in &case.fixture_observations {
        if observation.cross_model_full_state_checkpoint
            && (observation.cycle < config.checkpoint_min_cycle
                || cycle_in_pending_window(observation.cycle, &windows))
        {
            return err(format!(
                "v1 case `{}`: fixture observation `{}` at cycle {} cannot be a full-state checkpoint under the $4017 pending-window/checkpoint-minimum policy",
                case.case_id, observation.label, observation.cycle
            ));
        }
    }
    for &cycle in &case.frame_timer_coincidence_cycles {
        if cycle < config.checkpoint_min_cycle || cycle_in_pending_window(cycle, &windows) {
            return err(format!(
                "v1 case `{}`: frame-timer coincidence cycle {cycle} is inside a $4017 pending window or below checkpoint minimum",
                case.case_id
            ));
        }
    }
    Ok(())
}

fn validate_reference_config(config: &ReferenceConfig) -> Result<()> {
    if config.checkpoint_min_cycle == 0 {
        return err("reference_config.checkpoint_min_cycle must be nonzero");
    }
    if config.checkpoint_stride_cycles == 0 {
        return err("reference_config.checkpoint_stride_cycles must be nonzero");
    }
    let mixer = &config.per_frame_mixer;
    if mixer.sample_rate_hz == 0 {
        return err("reference_config.per_frame_mixer.sample_rate_hz must be nonzero");
    }
    if mixer.modes.is_empty() {
        return err("reference_config.per_frame_mixer.modes must be non-empty");
    }
    let mut seen_modes = BTreeSet::new();
    for mode in &mixer.modes {
        if !matches!(mode.as_str(), "trace" | "band_limited_box4") {
            return err(format!(
                "reference_config.per_frame_mixer.modes contains unsupported mode `{mode}`"
            ));
        }
        if !seen_modes.insert(mode.as_str()) {
            return err(format!(
                "reference_config.per_frame_mixer.modes contains duplicate mode `{mode}`"
            ));
        }
    }
    if !mixer.include_unlooped && !mixer.include_looped {
        return err("reference_config.per_frame_mixer must include unlooped or looped results");
    }
    if mixer.looped_horizon != "declared_duration_cycles" {
        return err(format!(
            "reference_config.per_frame_mixer.looped_horizon must be `declared_duration_cycles`, got `{}`",
            mixer.looped_horizon
        ));
    }
    let host = &config.host_audio;
    if host.sample_rates_hz.is_empty() {
        return err("reference_config.host_audio.sample_rates_hz must be non-empty");
    }
    let mut seen_rates = BTreeSet::new();
    for &rate in &host.sample_rates_hz {
        if rate == 0 {
            return err("reference_config.host_audio.sample_rates_hz must be nonzero");
        }
        if !seen_rates.insert(rate) {
            return err(format!(
                "reference_config.host_audio.sample_rates_hz contains duplicate {rate}"
            ));
        }
    }
    if !host.include_unlooped {
        return err(
            "reference_config.host_audio.include_unlooped must be true for the C5 host reference",
        );
    }
    if host.include_looped {
        return err(
            "reference_config.host_audio.include_looped=true is unsupported; host audio is declared unlooped full-timeline only",
        );
    }
    if host.looped_horizon != "declared_duration_cycles" {
        return err(format!(
            "reference_config.host_audio.looped_horizon must be `declared_duration_cycles`, got `{}`",
            host.looped_horizon
        ));
    }
    Ok(())
}

fn region_from_name(name: &str) -> Result<Region> {
    match name {
        "ntsc" => Ok(Region::Ntsc),
        "pal" => Ok(Region::Pal),
        other => err(format!("unsupported region `{other}`")),
    }
}

fn validate_case(case: &InputCase) -> Result<()> {
    if case.case_id.trim().is_empty() {
        return err("case_id must be non-empty");
    }
    let region = region_from_name(&case.region)?;
    let expected_hardware = match region {
        Region::Ntsc => "rp2a03",
        Region::Pal => "rp2a07",
        _ => return err("unsupported region"),
    };
    if case.hardware_model != expected_hardware {
        return err(format!(
            "case `{}`: hardware_model `{}` does not match region `{}` (expected `{expected_hardware}`)",
            case.case_id, case.hardware_model, case.region
        ));
    }
    if case.case_id != case.region {
        return err(format!(
            "case `{}`: case_id must equal region `{}` for the C5 contract",
            case.case_id, case.region
        ));
    }
    if case.source_project_path.trim().is_empty() {
        return err(format!(
            "case `{}`: source_project_path must be non-empty",
            case.case_id
        ));
    }
    validate_sha256_text(
        &case.source_project_sha256,
        &format!("case `{}`.source_project_sha256", case.case_id),
    )?;
    let bytes = decode_hex_bytes(
        &case.dmc_memory.bytes_hex,
        &format!("case `{}`.dmc_memory.bytes_hex", case.case_id),
    )?;
    if bytes.is_empty() {
        return err(format!(
            "case `{}`: dmc_memory bytes must be non-empty",
            case.case_id
        ));
    }
    let end = u32::from(case.dmc_memory.base_address) + bytes.len() as u32;
    if end > 0x1_0000 {
        return err(format!(
            "case `{}`: dmc_memory crosses $FFFF (base ${:04X}, len {})",
            case.case_id,
            case.dmc_memory.base_address,
            bytes.len()
        ));
    }
    validate_sha256_text(
        &case.dmc_memory.sha256,
        &format!("case `{}`.dmc_memory.sha256", case.case_id),
    )?;
    let computed = sha256_hex(&bytes);
    if computed != case.dmc_memory.sha256 {
        return err(format!(
            "case `{}`: dmc_memory sha256 mismatch: declared {}, computed {computed}",
            case.case_id, case.dmc_memory.sha256
        ));
    }
    validate_compiler(case)?;
    if case.operation_count == 0 {
        return err(format!(
            "case `{}`: operation_count must be nonzero",
            case.case_id
        ));
    }
    if case.operations.len() != case.operation_count {
        return err(format!(
            "case `{}`: operation_count {} != operations length {}",
            case.case_id,
            case.operation_count,
            case.operations.len()
        ));
    }
    let mut previous_cycle = 0u64;
    for (index, op) in case.operations.iter().enumerate() {
        let cycle = op.cycle();
        if index > 0 && cycle < previous_cycle {
            return err(format!(
                "case `{}`: operations are not in nondecreasing cycle order (op {index} cycle {cycle} after {previous_cycle})",
                case.case_id
            ));
        }
        if cycle > case.compiler.duration_cycles {
            return err(format!(
                "case `{}`: operation {index} cycle {cycle} exceeds duration_cycles {}",
                case.case_id, case.compiler.duration_cycles
            ));
        }
        match op {
            InputOperation::Write { address, .. } => {
                if !is_allowed_write(*address) {
                    return err(format!(
                        "case `{}`: operation {index} write address ${address:04X} is outside the allowed APU whitelist",
                        case.case_id
                    ));
                }
            }
            InputOperation::Read { address, .. } => {
                if *address != 0x4015 {
                    return err(format!(
                        "case `{}`: operation {index} read address ${address:04X} is not $4015",
                        case.case_id
                    ));
                }
            }
        }
        previous_cycle = cycle;
    }
    Ok(())
}

fn validate_input_dmc_memory(memory: &InputDmcMemory, context: &str) -> Result<Vec<u8>> {
    let bytes = decode_hex_bytes(&memory.bytes_hex, &format!("{context}.bytes_hex"))?;
    if bytes.is_empty() {
        return err(format!("{context}: DMC memory bytes must be non-empty"));
    }
    let end = u32::from(memory.base_address) + bytes.len() as u32;
    if end > 0x1_0000 {
        return err(format!(
            "{context}: DMC memory crosses $FFFF (base ${:04X}, len {})",
            memory.base_address,
            bytes.len()
        ));
    }
    validate_sha256_text(&memory.sha256, &format!("{context}.sha256"))?;
    let computed = sha256_hex(&bytes);
    if computed != memory.sha256 {
        return err(format!(
            "{context}: DMC memory sha256 mismatch: declared {}, computed {computed}",
            memory.sha256
        ));
    }
    Ok(bytes)
}

fn validate_manual_operation_list(
    operations: &[InputOperation],
    end_cycle: u64,
    context: &str,
) -> Result<()> {
    if operations.is_empty() {
        return err(format!("{context}: operations must be non-empty"));
    }
    let mut previous_cycle = 0u64;
    for (index, op) in operations.iter().enumerate() {
        let cycle = op.cycle();
        if index > 0 && cycle < previous_cycle {
            return err(format!(
                "{context}: operations are not in original nondecreasing cycle order (op {index} cycle {cycle} after {previous_cycle})"
            ));
        }
        if cycle > end_cycle {
            return err(format!(
                "{context}: operation {index} cycle {cycle} exceeds declared_end_cycle {end_cycle}"
            ));
        }
        match op {
            InputOperation::Write { address, .. } => {
                if !is_allowed_write(*address) {
                    return err(format!(
                        "{context}: operation {index} write address ${address:04X} is outside allowed APU whitelist"
                    ));
                }
            }
            InputOperation::Read { address, label, .. } => {
                if *address != 0x4015 {
                    return err(format!(
                        "{context}: operation {index} read address ${address:04X} is not $4015"
                    ));
                }
                if label.trim().is_empty() {
                    return err(format!(
                        "{context}: operation {index} read_status label must be non-empty"
                    ));
                }
            }
        }
        previous_cycle = cycle;
    }
    Ok(())
}

fn validate_manual_v1_case(case: &ManualV1Case) -> Result<()> {
    let context = format!("v1 case `{}`", case.case_id);
    if case.case_id.trim().is_empty() {
        return err("v1 case_id must be non-empty");
    }
    if case.fixture_id.trim().is_empty() {
        return err(format!("{context}: fixture_id must be non-empty"));
    }
    if case.source_fixture_path.trim().is_empty() {
        return err(format!("{context}: source_fixture_path must be non-empty"));
    }
    validate_sha256_text(
        &case.source_fixture_sha256,
        &format!("{context}.source_fixture_sha256"),
    )?;
    let region = region_from_name(&case.region)?;
    let expected_hardware = match region {
        Region::Ntsc => "rp2a03",
        Region::Pal => "rp2a07",
        _ => return err("unsupported region"),
    };
    if case.hardware_model != expected_hardware {
        return err(format!(
            "{context}: hardware_model `{}` does not match region `{}` (expected `{expected_hardware}`)",
            case.hardware_model, case.region
        ));
    }
    if case.case_id != format!("v1_{}", case.region) {
        return err(format!(
            "{context}: v1 case_id must be `v1_{}` for the COMP-1 corpus",
            case.region
        ));
    }
    if case.declared_end_cycle == 0 {
        return err(format!("{context}: declared_end_cycle must be nonzero"));
    }
    let window = &case.render_window;
    if window.sample_rate_hz == 0
        || window.start_cycle != 0
        || window.frames == 0
        || window.loop_enabled
        || !matches!(window.rendering_mode.as_str(), "trace" | "Trace")
    {
        return err(format!(
            "{context}: render_window must declare start_cycle=0, nonzero sample_rate/frames, loop_enabled=false, rendering_mode=Trace/trace"
        ));
    }
    let _ = validate_input_dmc_memory(&case.dmc_image, &format!("{context}.dmc_image"))?;
    if case.operation_count == 0 || case.operations.len() != case.operation_count {
        return err(format!(
            "{context}: operation_count {} must be nonzero and equal operations length {}",
            case.operation_count,
            case.operations.len()
        ));
    }
    validate_manual_operation_list(&case.operations, case.declared_end_cycle, &context)?;
    if !case
        .operations
        .iter()
        .any(|op| matches!(op, InputOperation::Read { .. }))
    {
        return err(format!(
            "{context}: COMP-1 manual v1 operations must include the $4015 read_status operation"
        ));
    }
    if case.fixture_observations.is_empty() {
        return err(format!("{context}: fixture_observations must be non-empty"));
    }
    let mut seen_labels = BTreeSet::new();
    let mut previous_cycle = None;
    for (index, observation) in case.fixture_observations.iter().enumerate() {
        if observation.label.trim().is_empty() || observation.note.trim().is_empty() {
            return err(format!(
                "{context}: fixture_observations[{index}] label/note must be non-empty"
            ));
        }
        if !seen_labels.insert(observation.label.as_str()) {
            return err(format!(
                "{context}: duplicate fixture observation label `{}`",
                observation.label
            ));
        }
        if observation.cycle > case.declared_end_cycle {
            return err(format!(
                "{context}: fixture observation `{}` cycle {} exceeds declared_end_cycle {}",
                observation.label, observation.cycle, case.declared_end_cycle
            ));
        }
        if let Some(previous) = previous_cycle
            && observation.cycle < previous
        {
            return err(format!(
                "{context}: fixture_observations are not in nondecreasing cycle order"
            ));
        }
        previous_cycle = Some(observation.cycle);
    }
    let mut previous_collision = None;
    for &cycle in &case.frame_timer_coincidence_cycles {
        if cycle > case.declared_end_cycle {
            return err(format!(
                "{context}: frame-timer coincidence cycle {cycle} exceeds declared_end_cycle {}",
                case.declared_end_cycle
            ));
        }
        if let Some(previous) = previous_collision
            && cycle <= previous
        {
            return err(format!(
                "{context}: frame_timer_coincidence_cycles must be strictly increasing"
            ));
        }
        previous_collision = Some(cycle);
    }
    Ok(())
}

fn validate_compiler(case: &InputCase) -> Result<()> {
    let compiler = &case.compiler;
    if compiler.duration_cycles == 0 {
        return err(format!(
            "case `{}`: compiler.duration_cycles must be nonzero",
            case.case_id
        ));
    }
    if compiler.compiler_version == 0
        || compiler.effect_registry_version == 0
        || compiler.driver_profile_version == 0
        || compiler.refresh_hz == 0
    {
        return err(format!(
            "case `{}`: compiler version/registry/driver/refresh fields must be nonzero",
            case.case_id
        ));
    }
    for (field, value) in [
        (
            "compilation_identity_hash",
            &compiler.compilation_identity_hash,
        ),
        ("driver_profile_hash", &compiler.driver_profile_hash),
        ("effect_registry_hash", &compiler.effect_registry_hash),
        ("timeline_content_hash", &compiler.timeline_content_hash),
    ] {
        validate_sha256_text(value, &format!("case `{}`.compiler.{field}", case.case_id))?;
    }
    for (field, value) in [
        ("driver_source_hash", &compiler.driver_source_hash),
        ("driver_binary_hash", &compiler.driver_binary_hash),
    ] {
        if let Some(hash) = value {
            validate_sha256_text(hash, &format!("case `{}`.compiler.{field}", case.case_id))?;
        }
    }
    if compiler.driver_reference.id.trim().is_empty()
        || compiler.driver_reference.version.trim().is_empty()
    {
        return err(format!(
            "case `{}`: compiler.driver_reference id/version must be non-empty",
            case.case_id
        ));
    }
    if compiler.loop_range.start >= compiler.loop_range.end
        || compiler.loop_range.end > compiler.duration_cycles
    {
        return err(format!(
            "case `{}`: compiler.loop_range {}..{} is invalid for duration {}",
            case.case_id,
            compiler.loop_range.start,
            compiler.loop_range.end,
            compiler.duration_cycles
        ));
    }
    for (index, diagnostic) in compiler.diagnostics.iter().enumerate() {
        if diagnostic.rule_id.trim().is_empty() || diagnostic.message.trim().is_empty() {
            return err(format!(
                "case `{}`: compiler.diagnostic {index} rule_id/message must be non-empty",
                case.case_id
            ));
        }
        if !matches!(diagnostic.severity.as_str(), "info" | "warning" | "error") {
            return err(format!(
                "case `{}`: compiler.diagnostic {index} unsupported severity `{}`",
                case.case_id, diagnostic.severity
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Output schema (also used for canonical parsing/validation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceOutput {
    pub output_schema_version: u32,
    pub tool: ToolInfo,
    pub fixture: FixtureInfo,
    pub mixer_reference: MixerComparison,
    pub cases: Vec<CaseReference>,
    pub v1_cases: Vec<V1CaseReference>,
    pub per_frame_mixer: PerFrameMixerComparison,
    pub host_audio_pcm: HostAudioComparison,
    pub results_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolInfo {
    pub name: String,
    pub scope: String,
    pub reference: ReferenceProvenance,
    pub tool_lockfile_sha256: String,
    pub reset_model: String,
    pub phase_model: String,
    pub dma_service_policy: String,
    pub event_order: String,
    pub loop_policy: String,
    pub digital_checkpoint_policy: String,
    pub per_frame_mixer_policy: String,
    pub host_audio_algorithm: String,
    pub comparison_method: String,
    pub limitations: Vec<String>,
    pub timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceProvenance {
    pub rsemu_dev_nes: ReferenceCrate,
    pub rsemu_core: ReferenceCrate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceCrate {
    pub version: String,
    pub crates_io_checksum_sha256: String,
    pub git_commit: String,
    pub license: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureInfo {
    pub fixture_id: String,
    pub schema: String,
    pub schema_version: u32,
    pub description: String,
    pub input_file_sha256: String,
    pub case_count: usize,
    pub reference_config: ReferenceConfig,
    pub provenance: InputProvenance,
    pub source_projects: Vec<SourceProjectInfo>,
    pub v1_case_count: usize,
    pub v1_source_fixture_path: String,
    pub v1_source_fixture_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceProjectInfo {
    pub case_id: String,
    pub source_project_path: String,
    pub source_project_sha256: String,
    pub compilation_identity_hash: String,
    pub timeline_content_hash: String,
    pub duration_cycles: u64,
    pub loop_range: LoopRange,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OutputDmcMemory {
    pub base_address: u16,
    pub byte_len: usize,
    pub bytes_hex: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompilerProvenance {
    pub compilation_identity_hash: String,
    pub compiler_version: u32,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub driver_binary_hash: Option<String>,
    pub driver_profile_hash: String,
    pub driver_profile_version: u32,
    pub driver_reference: DriverReference,
    pub driver_source_hash: Option<String>,
    pub duration_cycles: u64,
    pub effect_registry_hash: String,
    pub effect_registry_version: u32,
    pub loop_range: LoopRange,
    pub project_revision: u64,
    pub refresh_hz: u32,
    pub song_id: u32,
    pub timeline_content_hash: String,
}

impl CompilerProvenance {
    fn from_input(compiler: &InputCompiler) -> Self {
        Self {
            compilation_identity_hash: compiler.compilation_identity_hash.clone(),
            compiler_version: compiler.compiler_version,
            diagnostics: compiler.diagnostics.clone(),
            driver_binary_hash: compiler.driver_binary_hash.clone(),
            driver_profile_hash: compiler.driver_profile_hash.clone(),
            driver_profile_version: compiler.driver_profile_version,
            driver_reference: compiler.driver_reference.clone(),
            driver_source_hash: compiler.driver_source_hash.clone(),
            duration_cycles: compiler.duration_cycles,
            effect_registry_hash: compiler.effect_registry_hash.clone(),
            effect_registry_version: compiler.effect_registry_version,
            loop_range: compiler.loop_range,
            project_revision: compiler.project_revision,
            refresh_hz: compiler.refresh_hz,
            song_id: compiler.song_id,
            timeline_content_hash: compiler.timeline_content_hash.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OutputsSnapshot {
    pub pulse1: u8,
    pub pulse2: u8,
    pub triangle: u8,
    pub noise: u8,
    pub dmc: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TriangleSnapshot {
    pub output: u8,
    pub linear: u8,
    pub period: u16,
    pub length_counter: u8,
    pub length_active: bool,
    pub length_halted: bool,
    pub length_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DmcSnapshot {
    pub output: u8,
    pub active: bool,
    pub bytes_remaining: u16,
    pub irq: bool,
    pub rate_cpu_cycles: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FrameSnapshot {
    pub mode: String,
    pub irq_inhibit: bool,
    pub irq: bool,
    pub cycle: u64,
    pub reset_pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CheckpointEvent {
    pub cycle: u64,
    pub label: String,
    pub status_peek: u8,
    pub state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FinalStateEvent {
    pub cycle: u64,
    pub status_peek: u8,
    pub outputs: OutputsSnapshot,
    pub state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FetchCompletionEvent {
    pub serial: u64,
    pub kind: String,
    pub cycle: u64,
    pub address: u16,
    pub byte: u8,
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DenseCheckpointEvent {
    pub cycle: u64,
    pub label: String,
    pub status_peek: u8,
    pub outputs: OutputsSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DenseCoverage {
    pub policy: String,
    pub stride_cycles: u64,
    pub max_checkpoint_gap_cycles: u64,
    pub checkpoint_count: usize,
    pub checkpoints: Vec<DenseCheckpointEvent>,
    pub checkpoints_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnloopedDigitalReference {
    pub policy: String,
    pub checkpoint_cycles: Vec<u64>,
    pub checkpoints: Vec<CheckpointEvent>,
    pub checkpoints_sha256: String,
    pub dense_coverage: DenseCoverage,
    pub fetch_completions: Vec<FetchCompletionEvent>,
    pub fetch_completions_sha256: String,
    pub final_state: FinalStateEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopedDigitalReference {
    pub policy: String,
    pub loop_range: LoopRange,
    pub horizon_cycles: u64,
    pub checkpoint_cycles: Vec<u64>,
    pub checkpoints: Vec<CheckpointEvent>,
    pub checkpoints_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dmc4011Audit {
    pub dmc_clock_count: usize,
    pub dmc_4011_write_cycles: Vec<u64>,
    pub dmc_4011_collisions: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseCollisionAudit {
    pub unlooped: Dmc4011Audit,
    pub looped: Dmc4011Audit,
    pub policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseReference {
    pub case_id: String,
    pub region: String,
    pub hardware_model: String,
    pub source_project_path: String,
    pub source_project_sha256: String,
    pub duration_cycles: u64,
    pub loop_range: LoopRange,
    pub dmc_memory: OutputDmcMemory,
    pub compiler: CompilerProvenance,
    pub operation_count: usize,
    pub operations_sha256: String,
    pub reset_outputs: OutputsSnapshot,
    pub reset_status_peek: u8,
    pub reset_state: StateSnapshot,
    pub collision_audit: CaseCollisionAudit,
    pub unlooped: UnloopedDigitalReference,
    pub looped: LoopedDigitalReference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StatusReadEvent {
    pub cycle: u64,
    pub label: String,
    pub address: u16,
    pub open_bus: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct V1CollisionAudit {
    pub unlooped: Dmc4011Audit,
    pub policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct V1CaseReference {
    pub case_id: String,
    pub fixture_id: String,
    pub source_fixture_path: String,
    pub source_fixture_sha256: String,
    pub region: String,
    pub hardware_model: String,
    pub declared_end_cycle: u64,
    pub render_window: ManualRenderWindow,
    pub dmc_memory: OutputDmcMemory,
    pub operation_count: usize,
    pub operations_sha256: String,
    pub operation_cycles: Vec<u64>,
    pub fixture_observations: Vec<ManualObservation>,
    pub frame_timer_coincidence_cycles: Vec<u64>,
    pub frame_timer_coincidence_policy: String,
    pub reset_outputs: OutputsSnapshot,
    pub reset_status_peek: u8,
    pub reset_state: StateSnapshot,
    pub status_reads: Vec<StatusReadEvent>,
    pub collision_audit: V1CollisionAudit,
    pub unlooped: UnloopedDigitalReference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MixerScale {
    pub q16_full_scale: u32,
    pub canonical_max: u16,
    pub conversion: String,
    pub primary_formula: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MixerTables {
    pub pulse_table_q16: Vec<u16>,
    pub tnd_table_q16: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MixerComparison {
    pub label: String,
    pub scale: MixerScale,
    pub tables: MixerTables,
    pub metrics: MixerMetrics,
    pub bounds: MixerBounds,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerFrameMixerComparison {
    pub label: String,
    pub schedule_policy: String,
    pub algorithm: String,
    pub conversion: String,
    pub mixer_bound_abs_delta_canonical: u32,
    pub results: Vec<PerFrameMixerResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerFrameMixerResult {
    pub case_id: String,
    pub region: String,
    pub loop_mode: String,
    pub mode: String,
    pub sample_rate_hz: u32,
    pub horizon_cycles: u64,
    pub operation_horizon_cycles: u64,
    pub frames: u64,
    pub final_target_cycle: u64,
    pub pcm_sha256: String,
    pub pcm_le_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostAudioComparison {
    pub label: String,
    pub algorithm: String,
    pub classification: String,
    pub format: String,
    pub preprocessing: String,
    pub trailing_partial_window_note: String,
    pub results: Vec<HostAudioCaseResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PoleInfo {
    pub kind: String,
    pub corner_hz: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostSourceInfo {
    pub rate_num: u64,
    pub rate_den: u64,
    pub channels: u16,
    pub preferred_format: String,
    pub output_stage: Vec<PoleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostStreamInfo {
    pub out_rate_hz: u32,
    pub channels: u16,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResamplerInfo {
    pub period: u64,
    pub step: u64,
    pub phase_initial: u64,
    pub first_emission_input_frames: u64,
    pub trailing_partial_window_emitted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostAudioCaseResult {
    pub case_id: String,
    pub region: String,
    pub sample_rate_hz: u32,
    pub horizon_cycles: u64,
    pub production_frames: u64,
    pub production_last_target_cycle: u64,
    pub apu_get_cycle_samples_expected: u64,
    pub capacity_samples: u64,
    pub source_info: HostSourceInfo,
    pub stream_info: HostStreamInfo,
    pub resampler: ResamplerInfo,
    pub queue_limit_frames: u64,
    pub pulled_frames: u64,
    pub dropped: u64,
    pub produced: u64,
    pub apu_samples_dropped: u64,
    pub frames: u64,
    pub pcm_sha256: String,
    pub pcm_le_hex: String,
}

// ---------------------------------------------------------------------------
// rsemu reset/snapshot/component extraction (shared C2-approved policies)
// ---------------------------------------------------------------------------

fn region_props(region: Region, sample_buffer: u64) -> Result<Props> {
    let region_name = match region {
        Region::Ntsc => "ntsc",
        Region::Pal => "pal",
        _ => return err("unsupported region for rsemu comparison APU"),
    };
    Ok(Props::new()
        .with("region", region_name)
        .with("sample-buffer", sample_buffer)
        .with("put-phase", 1u64))
}

fn fresh_rsemu_apu(region: Region, sample_buffer: u64) -> Result<Apu> {
    let props = region_props(region, sample_buffer)?;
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
    if payload[PULSE1_OFFSET..PULSE1_OFFSET + PULSE_LEN]
        .iter()
        .any(|&b| b != 0)
        || payload[PULSE2_OFFSET..PULSE2_OFFSET + PULSE_LEN]
            .iter()
            .any(|&b| b != 0)
    {
        return err("baseline pulse cold-state markers failed");
    }
    if payload[TRIANGLE_OFFSET..TRIANGLE_OFFSET + TRIANGLE_LEN]
        .iter()
        .any(|&b| b != 0)
    {
        return err("baseline triangle cold-state markers failed");
    }
    if payload[NOISE_OFFSET..NOISE_OFFSET + 11]
        .iter()
        .any(|&b| b != 0)
        || payload[NOISE_OFFSET + 11..NOISE_OFFSET + 13] != [0, 0]
        || payload[NOISE_OFFSET + 13..NOISE_OFFSET + 15] != [1, 0]
    {
        return err("baseline noise cold-state markers failed");
    }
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
    initialized_comparison_apu_with_capacity(region, 0)
}

pub fn initialized_comparison_apu_with_capacity(region: Region, capacity: u64) -> Result<Apu> {
    if APU_CLASS.version != 4 {
        return err(format!(
            "unsupported pinned nes.apu snapshot version {}; payload layout requires v4",
            APU_CLASS.version
        ));
    }
    if capacity > MAX_SAMPLE_BUFFER {
        return err(format!(
            "requested sample-buffer capacity {capacity} exceeds rsemu MAX_SAMPLE_BUFFER {MAX_SAMPLE_BUFFER}"
        ));
    }
    let timer = match region {
        Region::Ntsc => RESET_DMC_TIMER_NTSC,
        Region::Pal => RESET_DMC_TIMER_PAL,
        _ => return err("unsupported region for comparison reset model"),
    };
    let baseline = fresh_rsemu_apu(region, capacity)?;
    let baseline_payload = save_apu_payload(&baseline)?;
    validate_baseline_markers(&baseline_payload, region)?;
    let mut payload = baseline_payload.clone();
    payload[DMC_BITS_REMAINING_OFFSET] = 1;
    payload[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2].copy_from_slice(&timer.to_le_bytes());
    payload[NOISE_TIMER_OFFSET..NOISE_TIMER_OFFSET + 2]
        .copy_from_slice(&RESET_NOISE_TIMER_APU_TICKS.to_le_bytes());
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
    let apu = fresh_rsemu_apu(region, capacity)?;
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

#[derive(Debug, Clone)]
struct MemorySegment {
    base: u16,
    bytes: Vec<u8>,
}

impl MemorySegment {
    fn from_dmc_memory(memory: &InputDmcMemory, context: &str) -> Result<Self> {
        let bytes = decode_hex_bytes(
            &memory.bytes_hex,
            &format!("{context}.dmc_memory.bytes_hex"),
        )?;
        Ok(Self {
            base: memory.base_address,
            bytes,
        })
    }

    fn from_input(case: &InputCase) -> Result<Self> {
        Self::from_dmc_memory(&case.dmc_memory, &format!("case `{}`", case.case_id))
    }

    fn from_manual(case: &ManualV1Case) -> Result<Self> {
        Self::from_dmc_memory(&case.dmc_image, &format!("v1 case `{}`", case.case_id))
    }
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
            "{context} at {region_name}: DMC fetch address ${:04X} at cycle {cycle} is outside declared memory segments",
            request.addr
        ))
    })?;
    let accepted = apu.dma_complete(request.serial, byte);
    if !accepted {
        return err(format!(
            "{context} at {region_name}: DMC fetch completion was not accepted at cycle {cycle} address ${:04X} serial {}",
            request.addr, request.serial
        ));
    }
    fetch_state.fetch_completions.push(FetchCompletionEvent {
        serial: request.serial,
        kind: kind_name(request.kind).to_string(),
        cycle,
        address: request.addr,
        byte,
        accepted,
    });
    fetch_state.pending_request = None;
    Ok(())
}

// ---------------------------------------------------------------------------
// Operation scheduling, pending-window and collision guards
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum ScheduledOpKind {
    Write {
        address: u16,
        value: u8,
    },
    Read {
        address: u16,
        open_bus: u8,
        label: String,
    },
}

#[derive(Debug, Clone)]
struct ScheduledOp {
    cycle: u64,
    original_index: usize,
    kind: ScheduledOpKind,
}

fn scheduled_operations(
    operations: &[InputOperation],
    loop_enabled: bool,
    loop_range: Option<LoopRange>,
    horizon: u64,
) -> Result<Vec<ScheduledOp>> {
    let mut scheduled = Vec::new();
    if !loop_enabled {
        for (index, op) in operations.iter().enumerate() {
            if op.cycle() <= horizon {
                scheduled.push(ScheduledOp {
                    cycle: op.cycle(),
                    original_index: index,
                    kind: operation_kind(op),
                });
            }
        }
    } else {
        let range = loop_range.ok_or_else(|| {
            VerifyError("loop-enabled schedule requires a loop_range".to_string())
        })?;
        if range.start >= range.end {
            return err("loop-enabled schedule has invalid loop_range");
        }
        let length = range.end - range.start;
        for (index, op) in operations.iter().enumerate() {
            let cycle = op.cycle();
            if cycle < range.start {
                if cycle <= horizon {
                    scheduled.push(ScheduledOp {
                        cycle,
                        original_index: index,
                        kind: operation_kind(op),
                    });
                }
            } else if cycle < range.end {
                let mut k = 0u64;
                loop {
                    let effective = u128::from(cycle)
                        .checked_add(u128::from(k) * u128::from(length))
                        .ok_or_else(|| VerifyError("loop schedule overflow".to_string()))?;
                    if effective > u128::from(horizon) {
                        break;
                    }
                    let effective_u64 = u64::try_from(effective)
                        .map_err(|_| VerifyError("loop schedule cycle overflow".to_string()))?;
                    scheduled.push(ScheduledOp {
                        cycle: effective_u64,
                        original_index: index,
                        kind: operation_kind(op),
                    });
                    if scheduled.len() > 10_000_000 {
                        return err("loop-enabled operation schedule exceeds bound");
                    }
                    k = k
                        .checked_add(1)
                        .ok_or_else(|| VerifyError("loop schedule k overflow".to_string()))?;
                }
            }
        }
    }
    scheduled.sort_by_key(|op| (op.cycle, op.original_index));
    Ok(scheduled)
}

fn operation_kind(op: &InputOperation) -> ScheduledOpKind {
    match op {
        InputOperation::Write { address, value, .. } => ScheduledOpKind::Write {
            address: *address,
            value: *value,
        },
        InputOperation::Read {
            address,
            open_bus,
            label,
            ..
        } => ScheduledOpKind::Read {
            address: *address,
            open_bus: *open_bus,
            label: label.clone(),
        },
    }
}

fn pending_4017_windows(scheduled: &[ScheduledOp]) -> Vec<(u64, u64)> {
    let mut windows = Vec::new();
    for op in scheduled {
        if let ScheduledOpKind::Write { address, value } = op.kind {
            let _ = value;
            if address == 0x4017 {
                let delay = if op.cycle % 2 == 0 { 4 } else { 3 };
                windows.push((op.cycle, op.cycle.saturating_add(delay)));
            }
        }
    }
    windows
}

fn cycle_in_pending_window(cycle: u64, windows: &[(u64, u64)]) -> bool {
    windows
        .iter()
        .any(|&(start, effective)| cycle >= start && cycle < effective)
}

fn validate_replay_targets_not_in_pending_windows(
    scheduled: &[ScheduledOp],
    context: &str,
    extra_cycles: &[u64],
) -> Result<()> {
    let windows = pending_4017_windows(scheduled);
    if windows.is_empty() {
        return Ok(());
    }
    for op in scheduled {
        if matches!(op.kind, ScheduledOpKind::Read { .. })
            && cycle_in_pending_window(op.cycle, &windows)
        {
            return err(format!(
                "{context}: status read at cycle {} is inside a $4017 pending window",
                op.cycle
            ));
        }
    }
    for &cycle in extra_cycles {
        if cycle_in_pending_window(cycle, &windows) {
            return err(format!(
                "{context}: checkpoint/observation/sample target at cycle {cycle} is inside a $4017 pending window"
            ));
        }
    }
    Ok(())
}

struct ReplayDriver<'a> {
    apu: Apu,
    region_name: String,
    context: String,
    segments: Vec<MemorySegment>,
    ops: Vec<ScheduledOp>,
    op_index: usize,
    current_cycle: u64,
    fetch_state: FetchServiceState,
    status_reads: Vec<StatusReadEvent>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a> ReplayDriver<'a> {
    fn new(
        region: Region,
        context: &str,
        segments: Vec<MemorySegment>,
        ops: Vec<ScheduledOp>,
    ) -> Result<Self> {
        let apu = initialized_comparison_apu(region)?;
        let region_name = match region {
            Region::Ntsc => "ntsc",
            Region::Pal => "pal",
            _ => return err("unsupported region"),
        };
        Ok(Self {
            apu,
            region_name: region_name.to_string(),
            context: context.to_string(),
            segments,
            ops,
            op_index: 0,
            current_cycle: 0,
            fetch_state: FetchServiceState::default(),
            status_reads: Vec::new(),
            _marker: std::marker::PhantomData,
        })
    }

    fn advance_one_cycle(&mut self, cycle: u64) -> Result<()> {
        if cycle != self.current_cycle + 1 {
            return err(format!(
                "{}: replay driver cycle {} does not follow {}",
                self.context, cycle, self.current_cycle
            ));
        }
        self.apu.advance(1);
        self.current_cycle = cycle;
        service_pending_request(
            cycle,
            &self.segments,
            &self.context,
            &self.region_name,
            &self.apu,
            &mut self.fetch_state,
        )?;
        self.apply_ops_at(cycle)
    }

    fn apply_ops_at(&mut self, cycle: u64) -> Result<()> {
        while self.op_index < self.ops.len() && self.ops[self.op_index].cycle == cycle {
            let kind = self.ops[self.op_index].kind.clone();
            match kind {
                ScheduledOpKind::Write { address, value } => {
                    if !is_allowed_write(address) {
                        return err(format!(
                            "{}: unsupported write address ${address:04X}",
                            self.context
                        ));
                    }
                    self.apu.write((address - 0x4000) as u8, value);
                }
                ScheduledOpKind::Read {
                    address,
                    open_bus,
                    label,
                } => {
                    if address != 0x4015 {
                        return err(format!(
                            "{}: unsupported read address ${address:04X}",
                            self.context
                        ));
                    }
                    let value = self.apu.read(0x15, open_bus);
                    self.status_reads.push(StatusReadEvent {
                        cycle,
                        label,
                        address,
                        open_bus,
                        value,
                    });
                }
            }
            service_pending_request(
                cycle,
                &self.segments,
                &self.context,
                &self.region_name,
                &self.apu,
                &mut self.fetch_state,
            )?;
            self.op_index += 1;
        }
        Ok(())
    }

    fn apply_cycle_zero(&mut self) -> Result<()> {
        service_pending_request(
            0,
            &self.segments,
            &self.context,
            &self.region_name,
            &self.apu,
            &mut self.fetch_state,
        )?;
        self.apply_ops_at(0)
    }

    fn finish(&self) -> Result<()> {
        if self.op_index != self.ops.len() {
            return err(format!(
                "{}: {} of {} scheduled operations were not applied",
                self.context,
                self.ops.len() - self.op_index,
                self.ops.len()
            ));
        }
        if self.apu.dma_request().is_some() {
            return err(format!(
                "{}: unserviced DMC request remains at replay horizon",
                self.context
            ));
        }
        if self
            .fetch_state
            .fetch_completions
            .iter()
            .any(|event| !event.accepted)
        {
            return err(format!(
                "{}: unaccepted DMC fetch completion recorded",
                self.context
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Checkpoint set generation and digital replay
// ---------------------------------------------------------------------------

fn unlooped_checkpoint_cycles(config: &ReferenceConfig, case: &InputCase) -> Vec<u64> {
    let duration = case.compiler.duration_cycles;
    let min_cycle = config.checkpoint_min_cycle;
    let mut cycles = BTreeSet::new();
    if min_cycle <= duration {
        cycles.insert(min_cycle);
    }
    if config.include_operation_cycle_checkpoints {
        for op in &case.operations {
            let cycle = op.cycle();
            if cycle >= min_cycle && cycle <= duration {
                cycles.insert(cycle);
            }
        }
    }
    let stride = config.checkpoint_stride_cycles.max(1);
    let mut multiple = min_cycle.div_ceil(stride).saturating_mul(stride);
    if multiple == 0 {
        multiple = stride;
    }
    while multiple <= duration {
        cycles.insert(multiple);
        match multiple.checked_add(stride) {
            Some(next) => multiple = next,
            None => break,
        }
    }
    if config.include_final_checkpoint {
        cycles.insert(duration);
    }
    cycles.into_iter().collect()
}

fn dense_checkpoint_cycles(
    config: &ReferenceConfig,
    case: &InputCase,
    sparse: &[u64],
) -> (u64, Vec<u64>) {
    let duration = case.compiler.duration_cycles;
    let min_cycle = config.checkpoint_min_cycle;
    let stride = config
        .checkpoint_stride_cycles
        .clamp(1, DENSE_MAX_GAP_CYCLES);
    let mut cycles = BTreeSet::new();
    for &cycle in sparse {
        cycles.insert(cycle);
    }
    if min_cycle <= duration {
        cycles.insert(min_cycle);
    }
    for op in &case.operations {
        let cycle = op.cycle();
        if cycle >= min_cycle && cycle <= duration {
            cycles.insert(cycle);
        }
    }
    let mut multiple = min_cycle.div_ceil(stride).saturating_mul(stride);
    if multiple == 0 {
        multiple = stride;
    }
    while multiple <= duration {
        cycles.insert(multiple);
        match multiple.checked_add(stride) {
            Some(next) => multiple = next,
            None => break,
        }
    }
    if config.include_final_checkpoint {
        cycles.insert(duration);
    }
    (stride, cycles.into_iter().collect())
}

fn looped_checkpoint_cycles(case: &InputCase) -> Vec<u64> {
    let duration = case.compiler.duration_cycles;
    let range = case.compiler.loop_range;
    let length = range.end - range.start;
    let mut cycles = BTreeSet::new();
    cycles.insert(range.start);
    cycles.insert(range.end);
    for (num, den) in [(1u64, 4u64), (1, 2), (1, 1), (2, 1)] {
        let offset = ((u128::from(length) * u128::from(num)) / u128::from(den)) as u64;
        let candidate = range.end.saturating_add(offset);
        if candidate <= duration {
            cycles.insert(candidate);
        }
    }
    cycles.insert(duration);
    cycles
        .into_iter()
        .filter(|&cycle| cycle <= duration)
        .collect()
}

fn max_checkpoint_gap(cycles: &[u64]) -> u64 {
    let mut max_gap = 0u64;
    for pair in cycles.windows(2) {
        max_gap = max_gap.max(pair[1].saturating_sub(pair[0]));
    }
    max_gap
}

fn push_stride_multiples(cycles: &mut BTreeSet<u64>, min_cycle: u64, stride: u64, end: u64) {
    let stride = stride.max(1);
    let mut multiple = min_cycle.div_ceil(stride).saturating_mul(stride);
    if multiple == 0 {
        multiple = stride;
    }
    while multiple <= end {
        cycles.insert(multiple);
        match multiple.checked_add(stride) {
            Some(next) => multiple = next,
            None => break,
        }
    }
}

const ERR_V1_PENDING_NOTE: &str = "the v1 local cycle0_setup state cannot be an exact cross-model full-state checkpoint because $4017=0x40 at cycle 0 is inside the retained C2-D3 pending window [0,4); its operation schedule is still replayed unchanged and observations/checkpoints start at cycle >=4";

fn manual_primary_checkpoint_cycles(config: &ReferenceConfig, case: &ManualV1Case) -> Vec<u64> {
    let end = case.declared_end_cycle;
    let min_cycle = config.checkpoint_min_cycle;
    let mut cycles = BTreeSet::new();
    if min_cycle <= end {
        cycles.insert(min_cycle);
    }
    if config.include_operation_cycle_checkpoints {
        for op in &case.operations {
            let cycle = op.cycle();
            if cycle >= min_cycle && cycle <= end {
                cycles.insert(cycle);
            }
        }
    }
    for observation in &case.fixture_observations {
        if observation.cross_model_full_state_checkpoint
            && observation.cycle >= min_cycle
            && observation.cycle <= end
        {
            cycles.insert(observation.cycle);
        }
    }
    for &cycle in &case.frame_timer_coincidence_cycles {
        if cycle >= min_cycle && cycle <= end {
            cycles.insert(cycle);
        }
    }
    push_stride_multiples(&mut cycles, min_cycle, config.checkpoint_stride_cycles, end);
    cycles.insert(end);
    cycles.into_iter().collect()
}

fn manual_dense_checkpoint_cycles(
    config: &ReferenceConfig,
    case: &ManualV1Case,
    sparse: &[u64],
) -> (u64, Vec<u64>) {
    let end = case.declared_end_cycle;
    let min_cycle = config.checkpoint_min_cycle;
    let stride = config
        .checkpoint_stride_cycles
        .clamp(1, DENSE_MAX_GAP_CYCLES);
    let mut cycles = BTreeSet::new();
    for &cycle in sparse {
        cycles.insert(cycle);
    }
    if min_cycle <= end {
        cycles.insert(min_cycle);
    }
    for op in &case.operations {
        let cycle = op.cycle();
        if cycle >= min_cycle && cycle <= end {
            cycles.insert(cycle);
        }
    }
    for observation in &case.fixture_observations {
        if observation.cycle >= min_cycle && observation.cycle <= end {
            cycles.insert(observation.cycle);
        }
    }
    for &cycle in &case.frame_timer_coincidence_cycles {
        if cycle >= min_cycle && cycle <= end {
            cycles.insert(cycle);
        }
    }
    push_stride_multiples(&mut cycles, min_cycle, stride, end);
    cycles.insert(end);
    (stride, cycles.into_iter().collect())
}

fn manual_primary_label(case: &ManualV1Case, cycle: u64) -> String {
    if let Some(observation) = case
        .fixture_observations
        .iter()
        .find(|obs| obs.cross_model_full_state_checkpoint && obs.cycle == cycle && obs.cycle >= 4)
    {
        return format!("v1_observation_{}_{}", observation.label, cycle);
    }
    if case.frame_timer_coincidence_cycles.contains(&cycle) {
        return format!("v1_frame_timer_coincidence_cycle_{cycle}");
    }
    if case.operations.iter().any(|op| op.cycle() == cycle) {
        return format!("v1_operation_cycle_{cycle}");
    }
    format!("v1_cycle_{cycle}")
}

fn audit_dmc_4011_collisions(
    region: Region,
    scheduled: &[ScheduledOp],
    horizon: u64,
    context: &str,
) -> Result<Dmc4011Audit> {
    let rs_region = match region {
        Region::Ntsc => rsemu_dev_nes::apu::Region::Ntsc,
        Region::Pal => rsemu_dev_nes::apu::Region::Pal,
        _ => return err("unsupported region for DMC collision audit"),
    };
    let rates = rsemu_dev_nes::apu::dmc::rates(rs_region);
    let mut timer: u16 = match region {
        Region::Ntsc => RESET_DMC_TIMER_NTSC,
        Region::Pal => RESET_DMC_TIMER_PAL,
        _ => return err("unsupported region for DMC collision audit"),
    };
    let mut rate_index = 0usize;
    let mut clock_count = 0usize;
    let mut write_cycles = Vec::new();
    let mut collisions = Vec::new();
    let mut op_index = 0usize;
    for cycle in 0..=horizon {
        let mut clocked = false;
        if cycle >= 2 && cycle % 2 == 0 {
            if timer == 0 {
                clock_count += 1;
                clocked = true;
                timer = rates[rate_index] / 2 - 1;
            } else {
                timer -= 1;
            }
        }
        while op_index < scheduled.len() && scheduled[op_index].cycle == cycle {
            if let ScheduledOpKind::Write { address, value } = scheduled[op_index].kind {
                if address == 0x4010 {
                    rate_index = usize::from(value & 0x0F);
                } else if address == 0x4011 {
                    write_cycles.push(cycle);
                    if clocked {
                        collisions.push(cycle);
                    }
                }
            }
            op_index += 1;
        }
    }
    if !collisions.is_empty() {
        return err(format!(
            "{context}: $4011 write(s) collide with modeled rsemu DMC output clock cycles {collisions:?}; $4011/timer-clock collision is outside the approved C2-D8 comparison scope"
        ));
    }
    Ok(Dmc4011Audit {
        dmc_clock_count: clock_count,
        dmc_4011_write_cycles: write_cycles,
        dmc_4011_collisions: collisions,
    })
}

fn replay_unlooped_digital(case: &InputCase, config: &ReferenceConfig) -> Result<CaseReference> {
    let region = region_from_name(&case.region)?;
    let duration = case.compiler.duration_cycles;
    let segments = vec![MemorySegment::from_input(case)?];
    let ops_schedule = scheduled_operations(&case.operations, false, None, duration)?;
    let sparse_cycles = unlooped_checkpoint_cycles(config, case);
    let (dense_stride, dense_cycles) = dense_checkpoint_cycles(config, case, &sparse_cycles);
    let max_gap = max_checkpoint_gap(&dense_cycles);
    if config.include_final_checkpoint && max_gap > DENSE_MAX_GAP_CYCLES {
        return err(format!(
            "case `{}`: dense checkpoint max gap {max_gap} exceeds {DENSE_MAX_GAP_CYCLES}",
            case.case_id
        ));
    }
    validate_replay_targets_not_in_pending_windows(
        &ops_schedule,
        "unlooped dense/sparse checkpoints",
        &dense_cycles,
    )?;
    let unlooped_audit = audit_dmc_4011_collisions(
        region,
        &ops_schedule,
        duration,
        &format!("case `{}` unlooped", case.case_id),
    )?;
    let sparse_set: BTreeSet<u64> = sparse_cycles.iter().copied().collect();
    let dense_set: BTreeSet<u64> = dense_cycles.iter().copied().collect();

    let mut driver = ReplayDriver::new(
        region,
        &format!("case `{}` unlooped", case.case_id),
        segments,
        ops_schedule,
    )?;
    let reset_state = extract_state(&driver.apu, region)?;
    let reset_status_peek = driver.apu.peek(0x15, 0);
    let mut sparse_checkpoints = Vec::new();
    let mut dense_checkpoints = Vec::new();
    driver.apply_cycle_zero()?;
    for cycle in 0..=duration {
        if cycle > 0 {
            driver.advance_one_cycle(cycle)?;
        }
        if sparse_set.contains(&cycle) || dense_set.contains(&cycle) {
            let state = extract_state(&driver.apu, region)?;
            let status_peek = driver.apu.peek(0x15, 0);
            if sparse_set.contains(&cycle) {
                sparse_checkpoints.push(CheckpointEvent {
                    cycle,
                    label: format!("unlooped_cycle_{cycle}"),
                    status_peek,
                    state: state.clone(),
                });
            }
            if dense_set.contains(&cycle) {
                dense_checkpoints.push(DenseCheckpointEvent {
                    cycle,
                    label: format!("dense_cycle_{cycle}"),
                    status_peek,
                    outputs: state.outputs(),
                });
            }
        }
    }
    driver.finish()?;
    let final_state_snapshot = extract_state(&driver.apu, region)?;
    let final_status = driver.apu.peek(0x15, 0);
    let final_state = FinalStateEvent {
        cycle: duration,
        status_peek: final_status,
        outputs: final_state_snapshot.outputs(),
        state: final_state_snapshot,
    };
    let fetch_completions = driver.fetch_state.fetch_completions.clone();
    let sparse_sha = json_sha256(&sparse_checkpoints)?;
    let dense_sha = json_sha256(&dense_checkpoints)?;
    let fetch_sha = json_sha256(&fetch_completions)?;
    let operations_sha = json_sha256(&case.operations)?;
    let dmc_bytes = decode_hex_bytes(
        &case.dmc_memory.bytes_hex,
        &format!("case `{}`.dmc_memory", case.case_id),
    )?;

    let unlooped = UnloopedDigitalReference {
        policy: DIGITAL_CHECKPOINT_POLICY.to_string(),
        checkpoint_cycles: sparse_cycles,
        checkpoints_sha256: sparse_sha,
        checkpoints: sparse_checkpoints,
        dense_coverage: DenseCoverage {
            policy: format!(
                "Dense deterministic exact channel-coverage started at checkpoint_min_cycle; stride = min(config.checkpoint_stride_cycles, {DENSE_MAX_GAP_CYCLES}); includes every operation cycle >= checkpoint_min_cycle, stride multiples, and duration if configured; each dense checkpoint stores exact public all-five-channel output levels plus status_peek over the full unlooped horizon, while full StateSnapshot is checked at primary operation-cycle/stride/final/reset checkpoints (no channel divergence persists across the measured max gap)."
            ),
            stride_cycles: dense_stride,
            max_checkpoint_gap_cycles: max_gap,
            checkpoint_count: dense_checkpoints.len(),
            checkpoints_sha256: dense_sha,
            checkpoints: dense_checkpoints,
        },
        fetch_completions_sha256: fetch_sha,
        fetch_completions,
        final_state,
    };

    let looped_cycles = looped_checkpoint_cycles(case);
    let (looped, looped_audit) = replay_looped_digital(case, region, &looped_cycles)?;

    Ok(CaseReference {
        case_id: case.case_id.clone(),
        region: case.region.clone(),
        hardware_model: case.hardware_model.clone(),
        source_project_path: case.source_project_path.clone(),
        source_project_sha256: case.source_project_sha256.clone(),
        duration_cycles: duration,
        loop_range: case.compiler.loop_range,
        dmc_memory: OutputDmcMemory {
            base_address: case.dmc_memory.base_address,
            byte_len: dmc_bytes.len(),
            bytes_hex: case.dmc_memory.bytes_hex.clone(),
            sha256: case.dmc_memory.sha256.clone(),
        },
        compiler: CompilerProvenance::from_input(&case.compiler),
        operation_count: case.operation_count,
        operations_sha256: operations_sha,
        reset_outputs: reset_state.outputs(),
        reset_status_peek,
        reset_state,
        collision_audit: CaseCollisionAudit {
            unlooped: unlooped_audit,
            looped: looped_audit,
            policy: "rsemu DMC timer output-clock schedule (patched reset timer 213 NTSC / 198 PAL APU cycles, $4010 rate-index changes without timer reset, clock on get cycles only when countdown expires) audited against every $4011 write in the unlooped and looped operation schedules; any same-cycle collision fails closed because $4011/timer-clock collision is outside C2-D8 scope and unmodeled.".to_string(),
        },
        unlooped,
        looped,
    })
}

fn replay_looped_digital(
    case: &InputCase,
    region: Region,
    checkpoint_cycles: &[u64],
) -> Result<(LoopedDigitalReference, Dmc4011Audit)> {
    let duration = case.compiler.duration_cycles;
    let segments = vec![MemorySegment::from_input(case)?];
    let ops_schedule = scheduled_operations(
        &case.operations,
        true,
        Some(case.compiler.loop_range),
        duration,
    )?;
    validate_replay_targets_not_in_pending_windows(
        &ops_schedule,
        &format!("case `{}` looped checkpoints", case.case_id),
        checkpoint_cycles,
    )?;
    let audit = audit_dmc_4011_collisions(
        region,
        &ops_schedule,
        duration,
        &format!("case `{}` looped", case.case_id),
    )?;
    let mut driver = ReplayDriver::new(
        region,
        &format!("case `{}` looped", case.case_id),
        segments,
        ops_schedule,
    )?;
    driver.apply_cycle_zero()?;
    let checkpoint_set: BTreeSet<u64> = checkpoint_cycles.iter().copied().collect();
    let mut checkpoints = Vec::new();
    for cycle in 0..=duration {
        if cycle > 0 {
            driver.advance_one_cycle(cycle)?;
        }
        if checkpoint_set.contains(&cycle) {
            let state = extract_state(&driver.apu, region)?;
            let status_peek = driver.apu.peek(0x15, 0);
            checkpoints.push(CheckpointEvent {
                cycle,
                label: format!("looped_cycle_{cycle}"),
                status_peek,
                state,
            });
        }
    }
    driver.finish()?;
    let checkpoints_sha = json_sha256(&checkpoints)?;
    Ok((
        LoopedDigitalReference {
            policy: LOOP_POLICY.to_string(),
            loop_range: case.compiler.loop_range,
            horizon_cycles: duration,
            checkpoint_cycles: checkpoint_cycles.to_vec(),
            checkpoints_sha256: checkpoints_sha,
            checkpoints,
        },
        audit,
    ))
}

const V1_DIGITAL_POLICY: &str = "COMP-1 unchanged m2_representative_composition_v1 replay: all 110 operations replay in exact original array order at exact cycles with the shared C2 reset/phase/synchronous-DMC-service policy, including the cycle-2,500,000 $4015 read status/open-bus operation whose exact return is recorded. $4017=0x40 at cycle 0 is effective at cycle 4; no full-state checkpoint or observation is taken in the pending window [0,4), so the fixture's cycle0_setup observation is preserved as metadata but cannot be an exact cross-model full-state checkpoint. Primary checkpoints cover every operation cycle >=4 (including 2,500,000 after the read), fixture observations at >=4 (799999/1599999/2399999/2600000), all frame-timer coincidence cycles, configured stride multiples >=4, and declared end 2,600,000; dense coverage uses stride <=512 from 4 to the declared end with exact channel outputs/status and all operation/observation/coincidence cycles; reset/final full state, exact fetch completions and status reads are recorded.";
const V1_FRAME_TIMER_POLICY: &str = "Retained C2-D3 frame-clock versus channel-timer ordering policy: these conservative cycles were independently audited where a four-step frame clock event coincides with a production channel timer expiry. They are NOT retimed, projected, or removed from the unchanged v1 fixture; primary checkpoints are captured exactly at each coincidence cycle, and the independent rsemu-vs-production exact comparison determines whether there is any observable difference. No hardware truth or generalized ordering equivalence is claimed.";
const V1_COLLISION_POLICY: &str = "rsemu DMC timer output-clock schedule (patched reset timer 213 NTSC / 198 PAL APU cycles, $4010 rate-index changes without timer reset, clock on get cycles only when countdown expires) audited against every $4011 write in the unchanged v1 operation schedule; any same-cycle collision fails closed because $4011/timer-clock collision is outside C2-D8 scope and unmodeled.";

fn replay_manual_v1_case(case: &ManualV1Case, config: &ReferenceConfig) -> Result<V1CaseReference> {
    let region = region_from_name(&case.region)?;
    let end = case.declared_end_cycle;
    let segments = vec![MemorySegment::from_manual(case)?];
    let ops_schedule = scheduled_operations(&case.operations, false, None, end)?;
    if ops_schedule.len() != case.operations.len() {
        return err(format!(
            "v1 case `{}`: scheduled operation count {} != input operation count {}",
            case.case_id,
            ops_schedule.len(),
            case.operations.len()
        ));
    }
    let sparse_cycles = manual_primary_checkpoint_cycles(config, case);
    let (dense_stride, dense_cycles) = manual_dense_checkpoint_cycles(config, case, &sparse_cycles);
    let max_gap = max_checkpoint_gap(&dense_cycles);
    if max_gap > DENSE_MAX_GAP_CYCLES {
        return err(format!(
            "v1 case `{}`: dense checkpoint max gap {max_gap} exceeds {DENSE_MAX_GAP_CYCLES}",
            case.case_id
        ));
    }
    validate_replay_targets_not_in_pending_windows(
        &ops_schedule,
        &format!("v1 case `{}` unlooped checkpoints", case.case_id),
        &dense_cycles,
    )?;
    let audit = audit_dmc_4011_collisions(
        region,
        &ops_schedule,
        end,
        &format!("v1 case `{}` unlooped", case.case_id),
    )?;
    let mut driver = ReplayDriver::new(
        region,
        &format!("v1 case `{}` unlooped", case.case_id),
        segments,
        ops_schedule,
    )?;
    let reset_state = extract_state(&driver.apu, region)?;
    let reset_status_peek = driver.apu.peek(0x15, 0);
    let sparse_set: BTreeSet<u64> = sparse_cycles.iter().copied().collect();
    let dense_set: BTreeSet<u64> = dense_cycles.iter().copied().collect();
    let mut sparse_checkpoints = Vec::new();
    let mut dense_checkpoints = Vec::new();
    driver.apply_cycle_zero()?;
    for cycle in 0..=end {
        if cycle > 0 {
            driver.advance_one_cycle(cycle)?;
        }
        if sparse_set.contains(&cycle) || dense_set.contains(&cycle) {
            let state = extract_state(&driver.apu, region)?;
            let status_peek = driver.apu.peek(0x15, 0);
            if sparse_set.contains(&cycle) {
                sparse_checkpoints.push(CheckpointEvent {
                    cycle,
                    label: manual_primary_label(case, cycle),
                    status_peek,
                    state: state.clone(),
                });
            }
            if dense_set.contains(&cycle) {
                dense_checkpoints.push(DenseCheckpointEvent {
                    cycle,
                    label: format!("v1_dense_cycle_{cycle}"),
                    status_peek,
                    outputs: state.outputs(),
                });
            }
        }
    }
    driver.finish()?;
    let read_count = case
        .operations
        .iter()
        .filter(|op| matches!(op, InputOperation::Read { .. }))
        .count();
    let status_reads = driver.status_reads.clone();
    if status_reads.len() != read_count {
        return err(format!(
            "v1 case `{}`: replayed {} status reads but input declared {read_count}",
            case.case_id,
            status_reads.len()
        ));
    }
    for read in &status_reads {
        if read.address != 0x4015 || read.label.trim().is_empty() {
            return err(format!(
                "v1 case `{}`: recorded status read metadata is invalid at cycle {}",
                case.case_id, read.cycle
            ));
        }
    }
    let final_state_snapshot = extract_state(&driver.apu, region)?;
    let final_status = driver.apu.peek(0x15, 0);
    let final_state = FinalStateEvent {
        cycle: end,
        status_peek: final_status,
        outputs: final_state_snapshot.outputs(),
        state: final_state_snapshot,
    };
    let fetch_completions = driver.fetch_state.fetch_completions.clone();
    let sparse_sha = json_sha256(&sparse_checkpoints)?;
    let dense_sha = json_sha256(&dense_checkpoints)?;
    let fetch_sha = json_sha256(&fetch_completions)?;
    let operations_sha = json_sha256(&case.operations)?;
    let mut operation_cycles: Vec<u64> = case
        .operations
        .iter()
        .map(InputOperation::cycle)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    operation_cycles.sort_unstable();
    let dmc_bytes = decode_hex_bytes(
        &case.dmc_image.bytes_hex,
        &format!("v1 case `{}`.dmc_image", case.case_id),
    )?;
    let unlooped = UnloopedDigitalReference {
        policy: format!("{V1_DIGITAL_POLICY} ({ERR_V1_PENDING_NOTE})"),
        checkpoint_cycles: sparse_cycles,
        checkpoints_sha256: sparse_sha,
        checkpoints: sparse_checkpoints,
        dense_coverage: DenseCoverage {
            policy: format!(
                "COMP-1 v1 dense channel coverage started at checkpoint_min_cycle=4 (cycle0_setup excluded under the $4017 pending window); stride = min(config.checkpoint_stride_cycles, {DENSE_MAX_GAP_CYCLES}) = {dense_stride}; includes all operation cycles >=4, fixture observations >=4, frame-timer coincidence cycles, stride multiples, and declared end; exact all-five-channel outputs plus status_peek are stored at each dense checkpoint, full StateSnapshot at primary checkpoints."
            ),
            stride_cycles: dense_stride,
            max_checkpoint_gap_cycles: max_gap,
            checkpoint_count: dense_checkpoints.len(),
            checkpoints_sha256: dense_sha,
            checkpoints: dense_checkpoints,
        },
        fetch_completions_sha256: fetch_sha,
        fetch_completions,
        final_state,
    };
    Ok(V1CaseReference {
        case_id: case.case_id.clone(),
        fixture_id: case.fixture_id.clone(),
        source_fixture_path: case.source_fixture_path.clone(),
        source_fixture_sha256: case.source_fixture_sha256.clone(),
        region: case.region.clone(),
        hardware_model: case.hardware_model.clone(),
        declared_end_cycle: end,
        render_window: case.render_window.clone(),
        dmc_memory: OutputDmcMemory {
            base_address: case.dmc_image.base_address,
            byte_len: dmc_bytes.len(),
            bytes_hex: case.dmc_image.bytes_hex.clone(),
            sha256: case.dmc_image.sha256.clone(),
        },
        operation_count: case.operation_count,
        operations_sha256: operations_sha,
        operation_cycles,
        fixture_observations: case.fixture_observations.clone(),
        frame_timer_coincidence_cycles: case.frame_timer_coincidence_cycles.clone(),
        frame_timer_coincidence_policy: V1_FRAME_TIMER_POLICY.to_string(),
        reset_outputs: reset_state.outputs(),
        reset_status_peek,
        reset_state,
        status_reads,
        collision_audit: V1CollisionAudit {
            unlooped: audit,
            policy: V1_COLLISION_POLICY.to_string(),
        },
        unlooped,
    })
}

// ---------------------------------------------------------------------------
// Quantitative mixer reference (C2-D4)
// ---------------------------------------------------------------------------

const MICRO: u64 = 1_000_000;
const PULSE_COEFFICIENT: u64 = 95_880_000;
const TND_COEFFICIENT: u64 = 159_790_000;
const PCM_MAX: u64 = i16::MAX as u64;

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
            "mixer exhaustive combination count mismatch: {combinations}"
        ));
    }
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

fn mixer_reference() -> Result<MixerComparison> {
    let pulse_table = PULSE_TABLE.to_vec();
    let tnd_table = TND_TABLE.to_vec();
    let metrics = compute_mixer_metrics(&pulse_table, &tnd_table)?;
    if metrics.max_abs_delta != C2_D4_EXHAUSTIVE_MAX_ABS_DELTA {
        return err(format!(
            "exhaustive mixer max abs delta {} does not match pinned C2-D4 bound {}",
            metrics.max_abs_delta, C2_D4_EXHAUSTIVE_MAX_ABS_DELTA
        ));
    }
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
        label: MIXER_LABEL.to_string(),
        scale: MixerScale {
            q16_full_scale: 65_536,
            canonical_max: i16::MAX as u16,
            conversion: "rsemu Q16 table sum converted to canonical i16 scale by truncated integer multiplication q16 * 32767 / 65536".to_string(),
            primary_formula: "ChipComposer primary NESdev formula evaluated in integer micro units (95.88, 159.79) then scaled by 32767 / 1,000,000".to_string(),
        },
        tables: MixerTables {
            pulse_table_q16: pulse_table,
            tnd_table_q16: tnd_table,
        },
        metrics,
        bounds,
        notes: MIXER_NOTES.to_string(),
    })
}

// ---------------------------------------------------------------------------
// Production-matching rational frame schedule and per-frame mixer reference
// ---------------------------------------------------------------------------

fn region_clock(region: Region) -> Result<(u64, u64)> {
    match region {
        Region::Ntsc => Ok((19_687_500, 11)),
        Region::Pal => Ok((53_203_425, 32)),
        _ => err("unsupported region for rational frame schedule"),
    }
}

fn production_frame_count(region: Region, sample_rate: u32, horizon: u64) -> Result<u64> {
    if sample_rate == 0 || horizon == 0 {
        return err("frame schedule requires nonzero sample rate and horizon");
    }
    let (num, den) = region_clock(region)?;
    let denominator = u128::from(den) * u128::from(sample_rate);
    let numerator = u128::from(horizon) * denominator;
    let frames = numerator.div_ceil(u128::from(num));
    let frames = u64::try_from(frames.max(1))
        .map_err(|_| VerifyError("frame count overflow".to_string()))?;
    let reached = cycle_target_for_frame(frames, num, den, sample_rate)?;
    if reached < horizon {
        return err(format!(
            "frame count formula failed: frames {frames} reaches cycle {reached} < horizon {horizon}"
        ));
    }
    if frames > 1 {
        let previous = cycle_target_for_frame(frames - 1, num, den, sample_rate)?;
        if previous >= horizon {
            return err(format!(
                "frame count formula is not minimal: frames-1 {previous} already >= horizon {horizon}"
            ));
        }
    }
    Ok(frames)
}

fn cycle_target_for_frame(frames: u64, num: u64, den: u64, sample_rate: u32) -> Result<u64> {
    let denominator = u128::from(den) * u128::from(sample_rate);
    let target = u128::from(frames) * u128::from(num) / denominator;
    u64::try_from(target).map_err(|_| VerifyError("frame target cycle overflow".to_string()))
}

fn mode_divisor(mode: &str) -> Result<u32> {
    match mode {
        "trace" => Ok(1),
        "band_limited_box4" => Ok(4),
        other => err(format!("unsupported per-frame mixer mode `{other}`")),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_per_frame_mixer_reference_parts(
    case_id: &str,
    region_name: &str,
    region: Region,
    horizon: u64,
    operations: &[InputOperation],
    dmc_memory: &InputDmcMemory,
    loop_enabled: bool,
    loop_range: Option<LoopRange>,
    mode: &str,
    sample_rate: u32,
    expected_window_frames: Option<(u32, u64)>,
) -> Result<PerFrameMixerResult> {
    let (cpu_num, cpu_den) = region_clock(region)?;
    let divisor = mode_divisor(mode)?;
    let frames = production_frame_count(region, sample_rate, horizon)?;
    if let Some((window_rate, window_frames)) = expected_window_frames
        && sample_rate == window_rate
        && frames != window_frames
    {
        return err(format!(
            "case `{case_id}`: production frame count {frames} does not match declared render_window.frames {window_frames} at {sample_rate} Hz"
        ));
    }
    let final_target = cycle_target_for_frame(frames, cpu_num, cpu_den, sample_rate)?;
    if final_target < horizon {
        return err("per-frame final target lies before declared horizon");
    }
    let loop_mode = if loop_enabled { "looped" } else { "unlooped" };
    let ops_schedule = scheduled_operations(operations, loop_enabled, loop_range, final_target)?;
    // Per-frame sample targets are validated against $4017 pending windows
    // while they are generated (fail closed if a sample target falls inside one).
    let windows = pending_4017_windows(&ops_schedule);
    let segments = vec![MemorySegment::from_dmc_memory(
        dmc_memory,
        &format!("case `{case_id}`"),
    )?];
    let mut driver = ReplayDriver::new(
        region,
        &format!("case `{case_id}` per-frame {loop_mode} {mode} {sample_rate}Hz"),
        segments,
        ops_schedule,
    )?;
    driver.apply_cycle_zero()?;
    let denominator = cpu_den
        .checked_mul(u64::from(sample_rate))
        .and_then(|v| v.checked_mul(u64::from(divisor)))
        .ok_or_else(|| VerifyError("per-frame rational denominator overflow".to_string()))?;
    let mut phase = 0u64;
    let mut pcm = Vec::with_capacity(frames as usize);
    for _ in 0..frames {
        let mut sum = 0i32;
        for _ in 0..divisor {
            let total = phase
                .checked_add(cpu_num)
                .ok_or_else(|| VerifyError("per-frame phase overflow".to_string()))?;
            let cycles = total / denominator;
            phase = total % denominator;
            let target = driver
                .current_cycle
                .checked_add(cycles)
                .ok_or_else(|| VerifyError("per-frame target cycle overflow".to_string()))?;
            if target > final_target {
                return err("per-frame subframe target exceeds final target");
            }
            while driver.current_cycle < target {
                driver.advance_one_cycle(driver.current_cycle + 1)?;
            }
            if cycle_in_pending_window(target, &windows) {
                return err(format!(
                    "case `{case_id}`: per-frame sample target cycle {target} is inside a $4017 pending window"
                ));
            }
            let q16 = driver.apu.output();
            sum += i32::from(rsemu_q16_to_canonical(q16));
        }
        pcm.push((sum / divisor as i32) as i16);
    }
    if driver.current_cycle != final_target {
        return err(format!(
            "case `{case_id}`: per-frame replay ended at cycle {} != final target {final_target}",
            driver.current_cycle
        ));
    }
    driver.finish()?;
    let bytes = pcm_le_bytes(&pcm);
    Ok(PerFrameMixerResult {
        case_id: case_id.to_string(),
        region: region_name.to_string(),
        loop_mode: loop_mode.to_string(),
        mode: mode.to_string(),
        sample_rate_hz: sample_rate,
        horizon_cycles: horizon,
        operation_horizon_cycles: final_target,
        frames,
        final_target_cycle: final_target,
        pcm_sha256: sha256_hex(&bytes),
        pcm_le_hex: hex::encode(&bytes),
    })
}

fn render_per_frame_mixer_reference(
    case: &InputCase,
    loop_mode: &str,
    mode: &str,
    sample_rate: u32,
) -> Result<PerFrameMixerResult> {
    let region = region_from_name(&case.region)?;
    let loop_enabled = match loop_mode {
        "unlooped" => false,
        "looped" => true,
        other => return err(format!("unsupported loop_mode `{other}`")),
    };
    let loop_range = if loop_enabled {
        Some(case.compiler.loop_range)
    } else {
        None
    };
    render_per_frame_mixer_reference_parts(
        &case.case_id,
        &case.region,
        region,
        case.compiler.duration_cycles,
        &case.operations,
        &case.dmc_memory,
        loop_enabled,
        loop_range,
        mode,
        sample_rate,
        None,
    )
}

fn per_frame_mixer_reference(input: &InputFixture) -> Result<PerFrameMixerComparison> {
    let config = &input.reference_config.per_frame_mixer;
    let mut results = Vec::new();
    for case in &input.cases {
        let loop_modes: Vec<&str> = match (config.include_unlooped, config.include_looped) {
            (true, true) => vec!["unlooped", "looped"],
            (true, false) => vec!["unlooped"],
            (false, true) => vec!["looped"],
            (false, false) => return err("per-frame mixer includes no loop modes"),
        };
        for loop_mode in loop_modes {
            for mode in &config.modes {
                results.push(render_per_frame_mixer_reference(
                    case,
                    loop_mode,
                    mode,
                    config.sample_rate_hz,
                )?);
            }
        }
    }
    for case in &input.v1_cases {
        let region = region_from_name(&case.region)?;
        if config.sample_rate_hz != case.render_window.sample_rate_hz {
            return err(format!(
                "v1 case `{}`: per-frame config sample rate {} must match declared render_window.sample_rate_hz {}",
                case.case_id, config.sample_rate_hz, case.render_window.sample_rate_hz
            ));
        }
        for mode in &config.modes {
            results.push(render_per_frame_mixer_reference_parts(
                &case.case_id,
                &case.region,
                region,
                case.declared_end_cycle,
                &case.operations,
                &case.dmc_image,
                false,
                None,
                mode,
                config.sample_rate_hz,
                Some((case.render_window.sample_rate_hz, case.render_window.frames)),
            )?);
        }
    }
    Ok(PerFrameMixerComparison {
        label: "shared-schedule quantitative combined-mixer reference using rsemu's Q16 mixer approximation; not exact equality, not independent filter validation, not hardware truth; compiled-case looped arrays are a separate shared-schedule check; COMP-1 v1 cases are unlooped only".to_string(),
        schedule_policy: PER_FRAME_MIXER_POLICY.to_string(),
        algorithm: "Production-matching rational sample schedule: frames = smallest n>=1 with floor(n*cpu_num/(cpu_den*rate)) >= declared_duration_cycles; subframe accumulator total=phase+cpu_num, cycles=total/(cpu_den*rate*divisor), phase=total%(...); advance to cumulative target applying unlooped/looped operation schedule and synchronous DMC service; sample rsemu Apu::output() Q16 and convert trunc(q16*32767/65536); average divisor=1 (trace) or 4 (band_limited_box4) with truncating i32 division.".to_string(),
        conversion: "canonical i16 = trunc(q16 * 32767 / 65536); rsemu Q16 lookup-approximation mixer output".to_string(),
        mixer_bound_abs_delta_canonical: C2_D4_EXHAUSTIVE_MAX_ABS_DELTA,
        results,
    })
}

// ---------------------------------------------------------------------------
// Independent host-audio PCM reference using rsemu's public host path
// ---------------------------------------------------------------------------

fn expected_source_rate(region: Region) -> Result<(u64, u64)> {
    let (num, den) = match region {
        Region::Ntsc => (236_250_000u64, 11u64 * 12 * 2),
        Region::Pal => (53_203_425u64, 2u64 * 16 * 2),
        _ => return err("unsupported region for host audio source rate"),
    };
    let divisor = gcd_u64(num, den);
    Ok((num / divisor, den / divisor))
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

#[allow(clippy::too_many_arguments)]
fn render_host_audio_reference_parts(
    case_id: &str,
    region_name: &str,
    region: Region,
    horizon: u64,
    operations: &[InputOperation],
    dmc_memory: &InputDmcMemory,
    sample_rate: u32,
    expected_window_frames: Option<(u32, u64)>,
) -> Result<HostAudioCaseResult> {
    let production_frames = production_frame_count(region, sample_rate, horizon)?;
    if let Some((window_rate, window_frames)) = expected_window_frames
        && sample_rate == window_rate
        && production_frames != window_frames
    {
        return err(format!(
            "case `{case_id}`: host production frame count {production_frames} does not match declared render_window.frames {window_frames} at {sample_rate} Hz"
        ));
    }
    let (cpu_num, cpu_den) = region_clock(region)?;
    let final_target = cycle_target_for_frame(production_frames, cpu_num, cpu_den, sample_rate)?;
    if final_target < horizon {
        return err("host audio final target lies before declared horizon");
    }
    // rsemu with put-phase=1 emits one sample per APU get cycle (even CPU
    // cycles 2, 4, ...), so the exact number of queued samples through
    // final_target is floor(final_target / 2).
    let expected_samples = final_target / 2;
    if expected_samples == 0 {
        return err("host audio horizon produces zero APU samples");
    }
    let capacity = expected_samples
        .checked_add(16)
        .ok_or_else(|| VerifyError("host audio sample-buffer capacity overflow".to_string()))?;
    if capacity == 0 || capacity > MAX_SAMPLE_BUFFER {
        return err(format!(
            "host audio required sample-buffer capacity {capacity} (for {expected_samples} get-cycle samples) exceeds MAX_SAMPLE_BUFFER {MAX_SAMPLE_BUFFER}"
        ));
    }
    let segments = vec![MemorySegment::from_dmc_memory(
        dmc_memory,
        &format!("case `{case_id}`"),
    )?];
    let ops_schedule = scheduled_operations(operations, false, None, final_target)?;
    let apu = initialized_comparison_apu_with_capacity(region, capacity)?;
    if apu.samples_dropped() != 0 {
        return err("fresh host audio APU reports dropped samples before drive");
    }
    let context = format!("case `{case_id}` host audio");
    let mut driver = ReplayDriver {
        apu,
        region_name: region_name.to_string(),
        context,
        segments,
        ops: ops_schedule,
        op_index: 0,
        current_cycle: 0,
        fetch_state: FetchServiceState::default(),
        status_reads: Vec::new(),
        _marker: std::marker::PhantomData,
    };
    if capacity == 0 {
        return err("host audio comparison APU must have nonzero sample-buffer capacity");
    }
    driver.apply_cycle_zero()?;
    for cycle in 1..=final_target {
        driver.advance_one_cycle(cycle)?;
    }
    if driver.current_cycle != final_target {
        return err("host audio drive did not reach final target cycle");
    }
    driver.finish()?;
    let apu_samples_dropped = driver.apu.samples_dropped();
    if apu_samples_dropped != 0 {
        return err(format!(
            "host audio APU sample ring dropped {apu_samples_dropped} sample(s); capacity {capacity} was insufficient"
        ));
    }
    let apu = Arc::new(driver.apu);
    let source = NesAudio::new(Arc::clone(&apu));
    let queue_limit_frames = production_frames
        .saturating_add(4096)
        .clamp(96_001, 10_000_000);
    let mut stream = AudioStream::new(Box::new(source), sample_rate, SampleFormat::S16);
    stream.set_limit_frames(queue_limit_frames);
    let source_info_raw = stream.source_info();
    let stream_info_raw = stream.info();
    let pulled_frames = stream.pull();
    let dropped = stream.dropped();
    let produced = stream.produced();
    if dropped != 0 {
        return err(format!(
            "rsemu host AudioStream reported {dropped} dropped frame(s)"
        ));
    }
    if apu.samples_dropped() != 0 {
        return err("rsemu host APU reported dropped sample(s) after pull");
    }
    let buffer = stream.buffer();
    let queued_frames = buffer.frames();
    if pulled_frames != queued_frames {
        return err(format!(
            "rsemu host AudioStream pull appended {pulled_frames} frames but buffer holds {queued_frames}"
        ));
    }
    if buffer.channels() != 1 {
        return err(format!(
            "rsemu host AudioStream expected mono output, observed {} channel(s)",
            buffer.channels()
        ));
    }
    if buffer.format() != SampleFormat::S16 {
        return err("rsemu host AudioStream expected S16 output format");
    }
    let raw_bytes = buffer.bytes();
    if raw_bytes.len() % 2 != 0 {
        return err("rsemu host AudioStream raw S16 byte length is odd");
    }
    if raw_bytes.len() as u64 != queued_frames * 2 {
        return err("rsemu host AudioStream raw byte length does not match mono S16 frame count");
    }
    let mut pcm = Vec::with_capacity(queued_frames as usize);
    for chunk in raw_bytes.as_chunks::<2>().0 {
        pcm.push(i16::from_le_bytes(*chunk));
    }
    let frames = queued_frames;
    if frames == 0 {
        return err("rsemu host audio path produced zero frames");
    }
    // Verify raw-byte extraction matches the public sample() accessor.
    for frame in 0..frames {
        let via_accessor = buffer
            .sample(frame, 0)
            .ok_or_else(|| VerifyError("rsemu host sample() returned None in range".to_string()))?;
        if via_accessor != pcm[frame as usize] {
            return err(format!(
                "rsemu host raw bytes vs sample() mismatch at frame {frame}"
            ));
        }
    }
    let expected_rate = expected_source_rate(region)?;
    if source_info_raw.rate_num != expected_rate.0
        || source_info_raw.rate_den != expected_rate.1
        || source_info_raw.channels != 1
        || source_info_raw.preferred_format != SampleFormat::S16
    {
        return err(format!(
            "unexpected rsemu host source info: {}/{} ch={} fmt={:?}",
            source_info_raw.rate_num,
            source_info_raw.rate_den,
            source_info_raw.channels,
            source_info_raw.preferred_format
        ));
    }
    let expected_poles = [
        (PoleKind::HIGH_PASS, 90u32),
        (PoleKind::HIGH_PASS, 440u32),
        (PoleKind::LOW_PASS, 14_000u32),
    ];
    let actual_poles: Vec<PoleInfo> = source_info_raw
        .output_stage
        .iter()
        .map(|pole| PoleInfo {
            kind: pole.kind.name().to_string(),
            corner_hz: pole.corner_hz,
        })
        .collect();
    let matches_expected = source_info_raw.output_stage.len() == expected_poles.len()
        && source_info_raw
            .output_stage
            .iter()
            .zip(expected_poles.iter())
            .all(|(actual, (kind, corner))| actual.kind == *kind && actual.corner_hz == *corner);
    if !matches_expected {
        return err(format!(
            "unexpected rsemu host output-stage poles: {actual_poles:?}"
        ));
    }
    let resampler_period = source_info_raw.rate_num;
    let resampler_step = u64::from(sample_rate)
        .checked_mul(source_info_raw.rate_den)
        .ok_or_else(|| VerifyError("resampler step overflow".to_string()))?;
    if resampler_period == 0 || resampler_step == 0 {
        return err("resampler period/step must be nonzero");
    }
    let first_emission_input_frames = resampler_period.div_ceil(resampler_step);
    let pcm_sha = sha256_hex(raw_bytes);
    let pcm_le_hex = hex::encode(raw_bytes);
    Ok(HostAudioCaseResult {
        case_id: case_id.to_string(),
        region: region_name.to_string(),
        sample_rate_hz: sample_rate,
        horizon_cycles: horizon,
        production_frames,
        production_last_target_cycle: final_target,
        apu_get_cycle_samples_expected: expected_samples,
        capacity_samples: capacity,
        source_info: HostSourceInfo {
            rate_num: source_info_raw.rate_num,
            rate_den: source_info_raw.rate_den,
            channels: source_info_raw.channels,
            preferred_format: source_info_raw.preferred_format.name().to_string(),
            output_stage: actual_poles,
        },
        stream_info: HostStreamInfo {
            out_rate_hz: stream_info_raw.rate_num as u32,
            channels: stream_info_raw.channels,
            format: stream_info_raw.preferred_format.name().to_string(),
        },
        resampler: ResamplerInfo {
            period: resampler_period,
            step: resampler_step,
            phase_initial: 0,
            first_emission_input_frames,
            trailing_partial_window_emitted: false,
        },
        queue_limit_frames,
        pulled_frames,
        dropped,
        produced,
        apu_samples_dropped,
        frames,
        pcm_sha256: pcm_sha,
        pcm_le_hex,
    })
}

fn render_host_audio_reference(case: &InputCase, sample_rate: u32) -> Result<HostAudioCaseResult> {
    let region = region_from_name(&case.region)?;
    render_host_audio_reference_parts(
        &case.case_id,
        &case.region,
        region,
        case.compiler.duration_cycles,
        &case.operations,
        &case.dmc_memory,
        sample_rate,
        None,
    )
}

fn host_audio_reference(input: &InputFixture) -> Result<HostAudioComparison> {
    let config = &input.reference_config.host_audio;
    let mut results = Vec::new();
    for case in &input.cases {
        for &rate in &config.sample_rates_hz {
            results.push(render_host_audio_reference(case, rate)?);
        }
    }
    for case in &input.v1_cases {
        let region = region_from_name(&case.region)?;
        for &rate in &config.sample_rates_hz {
            results.push(render_host_audio_reference_parts(
                &case.case_id,
                &case.region,
                region,
                case.declared_end_cycle,
                &case.operations,
                &case.dmc_image,
                rate,
                Some((case.render_window.sample_rate_hz, case.render_window.frames)),
            )?);
        }
    }
    Ok(HostAudioComparison {
        label: "independent different-renderer host-audio PCM/filter reference using rsemu_dev_nes::apu::audio::NesAudio + rsemu_core::host::audio::AudioStream; metric/tolerance comparison only, not bit-identical PCM, not hardware truth, not validation of ChipComposer's filter".to_string(),
        algorithm: HOST_AUDIO_ALGORITHM.to_string(),
        classification: HOST_AUDIO_CLASSIFICATION.to_string(),
        format: "mono signed-16-bit little-endian PCM, one sample per host output frame, read from AudioBuffer::bytes()".to_string(),
        preprocessing: HOST_AUDIO_PREPROCESSING.to_string(),
        trailing_partial_window_note: HOST_AUDIO_TRAILING_NOTE.to_string(),
        results,
    })
}

// ---------------------------------------------------------------------------
// Results digest and generation
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ResultsDigestPayload<'a> {
    cases: &'a [CaseReference],
    v1_cases: &'a [V1CaseReference],
    per_frame_mixer: &'a PerFrameMixerComparison,
    host_audio_pcm: &'a HostAudioComparison,
}

fn tool_lockfile_sha256() -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    let bytes = fs::read(&path).map_err(|e| {
        VerifyError(format!(
            "read tool lockfile {} for provenance pin: {e}",
            path.display()
        ))
    })?;
    let sha = sha256_hex(&bytes);
    if TOOL_LOCKFILE_SHA256 != "LOCKFILE_SHA256_PLACEHOLDER" && sha != TOOL_LOCKFILE_SHA256 {
        return err(format!(
            "tool Cargo.lock sha256 mismatch: pinned {TOOL_LOCKFILE_SHA256}, observed {sha}"
        ));
    }
    Ok(sha)
}

fn build_output(input_bytes: &[u8]) -> Result<ReferenceOutput> {
    let fixture = parse_fixture(input_bytes)?;
    let fixture_sha256 = sha256_hex(input_bytes);
    let lockfile_sha256 = tool_lockfile_sha256()?;
    let mixer_reference = mixer_reference()?;
    let mut cases = Vec::with_capacity(fixture.cases.len());
    for case in &fixture.cases {
        cases.push(replay_unlooped_digital(case, &fixture.reference_config)?);
    }
    let mut v1_cases = Vec::with_capacity(fixture.v1_cases.len());
    for case in &fixture.v1_cases {
        v1_cases.push(replay_manual_v1_case(case, &fixture.reference_config)?);
    }
    let per_frame_mixer = per_frame_mixer_reference(&fixture)?;
    let host_audio_pcm = host_audio_reference(&fixture)?;
    let results_sha256 = json_sha256(&ResultsDigestPayload {
        cases: &cases,
        v1_cases: &v1_cases,
        per_frame_mixer: &per_frame_mixer,
        host_audio_pcm: &host_audio_pcm,
    })?;
    let source_projects = fixture
        .cases
        .iter()
        .map(|case| SourceProjectInfo {
            case_id: case.case_id.clone(),
            source_project_path: case.source_project_path.clone(),
            source_project_sha256: case.source_project_sha256.clone(),
            compilation_identity_hash: case.compiler.compilation_identity_hash.clone(),
            timeline_content_hash: case.compiler.timeline_content_hash.clone(),
            duration_cycles: case.compiler.duration_cycles,
            loop_range: case.compiler.loop_range,
        })
        .collect();
    let tool = ToolInfo {
        name: TOOL_NAME.to_string(),
        scope: "verification-only independent rsemu reference for the M2 Criterion 5 corpus (derived M3-strict compiled composition plus COMP-1 unchanged m2_representative_composition_v1 replay; NTSC/PAL, five base-APU channels incl. DMC, frame/status/$4015 read, quantitative mixer reference, shared-schedule per-frame mixer, different-renderer host-audio PCM metrics); not production APU selection, not hardware truth, not M2 acceptance".to_string(),
        reference: ReferenceProvenance {
            rsemu_dev_nes: ReferenceCrate {
                version: R_SEMU_DEV_NES_VERSION.to_string(),
                crates_io_checksum_sha256: R_SEMU_DEV_NES_CHECKSUM.to_string(),
                git_commit: R_SEMU_DEV_NES_GIT_COMMIT.to_string(),
                license: "MIT".to_string(),
            },
            rsemu_core: ReferenceCrate {
                version: R_SEMU_CORE_VERSION.to_string(),
                crates_io_checksum_sha256: R_SEMU_CORE_CHECKSUM.to_string(),
                git_commit: R_SEMU_CORE_GIT_COMMIT.to_string(),
                license: "MIT".to_string(),
            },
        },
        tool_lockfile_sha256: lockfile_sha256,
        reset_model: RESET_MODEL.to_string(),
        phase_model: PHASE_MODEL.to_string(),
        dma_service_policy: DMA_SERVICE_POLICY.to_string(),
        event_order: EVENT_ORDER.to_string(),
        loop_policy: LOOP_POLICY.to_string(),
        digital_checkpoint_policy: DIGITAL_CHECKPOINT_POLICY.to_string(),
        per_frame_mixer_policy: PER_FRAME_MIXER_POLICY.to_string(),
        host_audio_algorithm: HOST_AUDIO_ALGORITHM.to_string(),
        comparison_method: COMPARISON_METHOD.to_string(),
        limitations: LIMITATIONS.iter().map(|s| (*s).to_string()).collect(),
        timing_policy_exclusions: TIMING_POLICY_EXCLUSIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
    };
    let info = FixtureInfo {
        fixture_id: fixture.fixture_id.clone(),
        schema: fixture.schema.clone(),
        schema_version: fixture.schema_version,
        description: fixture.description.clone(),
        input_file_sha256: fixture_sha256,
        case_count: fixture.cases.len(),
        reference_config: fixture.reference_config.clone(),
        provenance: fixture.provenance.clone(),
        source_projects,
        v1_case_count: fixture.v1_cases.len(),
        v1_source_fixture_path: fixture.v1_cases[0].source_fixture_path.clone(),
        v1_source_fixture_sha256: fixture.v1_cases[0].source_fixture_sha256.clone(),
    };
    Ok(ReferenceOutput {
        output_schema_version: OUTPUT_SCHEMA_VERSION,
        tool,
        fixture: info,
        mixer_reference,
        cases,
        v1_cases,
        per_frame_mixer,
        host_audio_pcm,
        results_sha256,
    })
}

pub fn generate_output_bytes(fixture_bytes: &[u8]) -> Result<Vec<u8>> {
    let output = build_output(fixture_bytes)?;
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
    Ok((sha256_hex(&fixture_bytes), sha256_hex(&output_bytes)))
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

/// Structural validation of an expected output without full regeneration.
/// Recomputes every recorded per-array hash/digest and cross-checks tool
/// provenance, fixture metadata, config, and deterministic ordering.
pub fn validate_expected_document(fixture_bytes: &[u8], expected_bytes: &[u8]) -> Result<()> {
    let fixture = parse_fixture(fixture_bytes)?;
    let output: ReferenceOutput = serde_json::from_slice(expected_bytes)
        .map_err(|e| VerifyError(format!("expected output JSON: {e}")))?;
    if output.output_schema_version != OUTPUT_SCHEMA_VERSION {
        return err(format!(
            "unsupported output_schema_version {} (expected {OUTPUT_SCHEMA_VERSION})",
            output.output_schema_version
        ));
    }
    if output.tool.name != TOOL_NAME {
        return err(format!("unexpected tool name `{}`", output.tool.name));
    }
    let dev = &output.tool.reference.rsemu_dev_nes;
    if dev.version != R_SEMU_DEV_NES_VERSION
        || dev.crates_io_checksum_sha256 != R_SEMU_DEV_NES_CHECKSUM
        || dev.git_commit != R_SEMU_DEV_NES_GIT_COMMIT
        || dev.license != "MIT"
    {
        return err("rsemu-dev-nes provenance pins changed");
    }
    let core = &output.tool.reference.rsemu_core;
    if core.version != R_SEMU_CORE_VERSION
        || core.crates_io_checksum_sha256 != R_SEMU_CORE_CHECKSUM
        || core.git_commit != R_SEMU_CORE_GIT_COMMIT
        || core.license != "MIT"
    {
        return err("rsemu-core provenance pins changed");
    }
    let lockfile_sha = tool_lockfile_sha256()?;
    if output.tool.tool_lockfile_sha256 != lockfile_sha {
        return err(format!(
            "tool lockfile hash mismatch: output {} vs file {lockfile_sha}",
            output.tool.tool_lockfile_sha256
        ));
    }
    let fixture_sha = sha256_hex(fixture_bytes);
    if output.fixture.input_file_sha256 != fixture_sha
        || output.fixture.fixture_id != fixture.fixture_id
        || output.fixture.schema != fixture.schema
        || output.fixture.schema_version != fixture.schema_version
        || output.fixture.description != fixture.description
        || output.fixture.case_count != fixture.cases.len()
        || output.fixture.reference_config != fixture.reference_config
        || output.fixture.source_projects.len() != fixture.cases.len()
        || output.fixture.v1_case_count != fixture.v1_cases.len()
        || output.fixture.v1_source_fixture_path != fixture.v1_cases[0].source_fixture_path
        || output.fixture.v1_source_fixture_sha256 != fixture.v1_cases[0].source_fixture_sha256
    {
        return err("expected fixture metadata does not match input fixture");
    }
    if output.cases.len() != fixture.cases.len() {
        return err("expected case count mismatch");
    }
    if output.v1_cases.len() != fixture.v1_cases.len() {
        return err("expected v1 case count mismatch");
    }
    let expected_mixer = mixer_reference()?;
    if output.mixer_reference != expected_mixer {
        return err("expected mixer_reference does not match recomputed reference");
    }
    for (case_input, case_output) in fixture.cases.iter().zip(output.cases.iter()) {
        if case_output.case_id != case_input.case_id
            || case_output.region != case_input.region
            || case_output.hardware_model != case_input.hardware_model
            || case_output.source_project_path != case_input.source_project_path
            || case_output.source_project_sha256 != case_input.source_project_sha256
            || case_output.duration_cycles != case_input.compiler.duration_cycles
            || case_output.loop_range != case_input.compiler.loop_range
            || case_output.operation_count != case_input.operation_count
            || case_output.dmc_memory.base_address != case_input.dmc_memory.base_address
            || case_output.dmc_memory.sha256 != case_input.dmc_memory.sha256
            || case_output.dmc_memory.bytes_hex != case_input.dmc_memory.bytes_hex
            || case_output.compiler.compilation_identity_hash
                != case_input.compiler.compilation_identity_hash
            || case_output.compiler.timeline_content_hash
                != case_input.compiler.timeline_content_hash
            || case_output.compiler.duration_cycles != case_input.compiler.duration_cycles
            || case_output.operations_sha256 != json_sha256(&case_input.operations)?
        {
            return err(format!(
                "expected case `{}` metadata does not match input",
                case_input.case_id
            ));
        }
        let unlooped = &case_output.unlooped;
        if unlooped.checkpoints_sha256 != json_sha256(&unlooped.checkpoints)?
            || unlooped.dense_coverage.checkpoints_sha256
                != json_sha256(&unlooped.dense_coverage.checkpoints)?
            || unlooped.fetch_completions_sha256 != json_sha256(&unlooped.fetch_completions)?
        {
            return err(format!(
                "expected case `{}` unlooped digest mismatch",
                case_input.case_id
            ));
        }
        if unlooped.dense_coverage.checkpoint_count != unlooped.dense_coverage.checkpoints.len()
            || unlooped.dense_coverage.max_checkpoint_gap_cycles > DENSE_MAX_GAP_CYCLES
        {
            return err(format!(
                "expected case `{}` dense coverage metadata mismatch",
                case_input.case_id
            ));
        }
        for completion in &unlooped.fetch_completions {
            if !completion.accepted {
                return err(format!(
                    "expected case `{}` has unaccepted fetch completion",
                    case_input.case_id
                ));
            }
            let bytes = decode_hex_bytes(
                &case_input.dmc_memory.bytes_hex,
                &format!("case `{}` dmc memory", case_input.case_id),
            )?;
            let segments = vec![MemorySegment {
                base: case_input.dmc_memory.base_address,
                bytes,
            }];
            let Some(byte) = read_memory_byte(&segments, completion.address) else {
                return err(format!(
                    "expected case `{}` fetch address ${:04X} outside declared memory",
                    case_input.case_id, completion.address
                ));
            };
            if byte != completion.byte {
                return err(format!(
                    "expected case `{}` fetch byte mismatch at ${:04X}",
                    case_input.case_id, completion.address
                ));
            }
        }
        if case_output.looped.checkpoints_sha256 != json_sha256(&case_output.looped.checkpoints)? {
            return err(format!(
                "expected case `{}` looped digest mismatch",
                case_input.case_id
            ));
        }
        for audit in [
            &case_output.collision_audit.unlooped,
            &case_output.collision_audit.looped,
        ] {
            if !audit.dmc_4011_collisions.is_empty() {
                return err(format!(
                    "expected case `{}` records a $4011/DMC-clock collision outside approved scope",
                    case_input.case_id
                ));
            }
        }
    }
    for (case_input, case_output) in fixture.v1_cases.iter().zip(output.v1_cases.iter()) {
        if case_output.case_id != case_input.case_id
            || case_output.fixture_id != case_input.fixture_id
            || case_output.source_fixture_path != case_input.source_fixture_path
            || case_output.source_fixture_sha256 != case_input.source_fixture_sha256
            || case_output.region != case_input.region
            || case_output.hardware_model != case_input.hardware_model
            || case_output.declared_end_cycle != case_input.declared_end_cycle
            || case_output.render_window != case_input.render_window
            || case_output.dmc_memory.base_address != case_input.dmc_image.base_address
            || case_output.dmc_memory.bytes_hex != case_input.dmc_image.bytes_hex
            || case_output.dmc_memory.sha256 != case_input.dmc_image.sha256
            || case_output.operation_count != case_input.operations.len()
            || case_output.operations_sha256 != json_sha256(&case_input.operations)?
            || case_output.fixture_observations != case_input.fixture_observations
            || case_output.frame_timer_coincidence_cycles
                != case_input.frame_timer_coincidence_cycles
        {
            return err(format!(
                "expected v1 case `{}` metadata does not match input",
                case_input.case_id
            ));
        }
        let unlooped = &case_output.unlooped;
        if unlooped.checkpoints_sha256 != json_sha256(&unlooped.checkpoints)?
            || unlooped.dense_coverage.checkpoints_sha256
                != json_sha256(&unlooped.dense_coverage.checkpoints)?
            || unlooped.fetch_completions_sha256 != json_sha256(&unlooped.fetch_completions)?
        {
            return err(format!(
                "expected v1 case `{}` unlooped digest mismatch",
                case_input.case_id
            ));
        }
        if unlooped.dense_coverage.checkpoint_count != unlooped.dense_coverage.checkpoints.len()
            || unlooped.dense_coverage.max_checkpoint_gap_cycles > DENSE_MAX_GAP_CYCLES
        {
            return err(format!(
                "expected v1 case `{}` dense coverage metadata mismatch",
                case_input.case_id
            ));
        }
        if !case_output
            .collision_audit
            .unlooped
            .dmc_4011_collisions
            .is_empty()
            || unlooped.final_state.cycle != case_input.declared_end_cycle
        {
            return err(format!(
                "expected v1 case `{}` collision audit/final cycle mismatch",
                case_input.case_id
            ));
        }
        let read_count = case_input
            .operations
            .iter()
            .filter(|op| matches!(op, InputOperation::Read { .. }))
            .count();
        if case_output.status_reads.len() != read_count {
            return err(format!(
                "expected v1 case `{}` status read count mismatch",
                case_input.case_id
            ));
        }
        let primary_set: BTreeSet<u64> = unlooped.checkpoints.iter().map(|c| c.cycle).collect();
        for observation in &case_input.fixture_observations {
            if observation.cross_model_full_state_checkpoint
                && !primary_set.contains(&observation.cycle)
            {
                return err(format!(
                    "expected v1 case `{}` missing primary checkpoint for fixture observation `{}`",
                    case_input.case_id, observation.label
                ));
            }
        }
        for &cycle in &case_input.frame_timer_coincidence_cycles {
            if !primary_set.contains(&cycle) {
                return err(format!(
                    "expected v1 case `{}` missing primary checkpoint for frame-timer coincidence cycle {cycle}",
                    case_input.case_id
                ));
            }
        }
        let segments = vec![MemorySegment::from_manual(case_input)?];
        for completion in &unlooped.fetch_completions {
            if !completion.accepted {
                return err(format!(
                    "expected v1 case `{}` has unaccepted fetch completion",
                    case_input.case_id
                ));
            }
            let Some(byte) = read_memory_byte(&segments, completion.address) else {
                return err(format!(
                    "expected v1 case `{}` fetch address ${:04X} outside declared memory",
                    case_input.case_id, completion.address
                ));
            };
            if byte != completion.byte {
                return err(format!(
                    "expected v1 case `{}` fetch byte mismatch at ${:04X}",
                    case_input.case_id, completion.address
                ));
            }
        }
    }
    for result in &output.per_frame_mixer.results {
        let bytes = decode_pcm_hex(&result.pcm_le_hex, "per-frame pcm_le_hex")?;
        if bytes.len() as u64 != result.frames.saturating_mul(2)
            || result.pcm_sha256 != sha256_hex(&bytes)
            || result.horizon_cycles != 0 && result.final_target_cycle < result.horizon_cycles
        {
            return err(format!(
                "expected per-frame mixer result metadata/hash mismatch for case {} loop {} mode {}",
                result.case_id, result.loop_mode, result.mode
            ));
        }
    }
    for result in &output.host_audio_pcm.results {
        let bytes = decode_pcm_hex(&result.pcm_le_hex, "host audio pcm_le_hex")?;
        if bytes.len() as u64 != result.frames.saturating_mul(2)
            || result.pcm_sha256 != sha256_hex(&bytes)
            || result.dropped != 0
            || result.apu_samples_dropped != 0
            || result.produced != result.frames
            || result.pulled_frames != result.frames
            || result.capacity_samples == 0
            || result.frames > result.production_frames
        {
            return err(format!(
                "expected host audio result metadata/hash mismatch for case {} rate {}",
                result.case_id, result.sample_rate_hz
            ));
        }
    }
    let recomputed_digest = json_sha256(&ResultsDigestPayload {
        cases: &output.cases,
        v1_cases: &output.v1_cases,
        per_frame_mixer: &output.per_frame_mixer,
        host_audio_pcm: &output.host_audio_pcm,
    })?;
    if output.results_sha256 != recomputed_digest {
        return err("expected results_sha256 mismatch");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
