//! Root comparator for M2 Criterion 5 independent rsemu reference evidence.
//!
//! This test consumes only checked-in C5 input/expected artifacts plus the
//! production compiler/APU/engine/public APIs; it has no rsemu dependency.
//! Digital checkpoint/fetch/state comparisons are exact under the declared
//! shared reset/service/order/loop policies. Per-frame combined-mixer arrays
//! use the pinned C2-D4 exhaustive quantitative bound (456 canonical units).
//! Host-audio PCM comparison is an independent different-renderer metric /
//! tolerance check with controlled baseline and negative controls, not
//! bit-identical PCM and not hardware/analog truth. BandLimitedBox4 remains
//! provisional. This test does not accept M2/C5.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use nes_apu::{
    Apu, ApuDigitalState, DmcFetch, DmcFetchObserver, DmcMemory, FrameMode, RenderingMode,
    mix_channels,
};
use nes_domain::{
    DriverLimits, DriverProfile, DriverRef, EffectId, MidiNote, NoteRange, Project, Severity,
    SongId, validate_integrity,
};
use nes_engine::{
    ApuOperationKind, CompilationRequest, CompileOptions, EffectExecutionRegistry, RenderRequest,
    SeekPolicy, Timeline, TimelineContext, compile_song, render_offline,
};
use nes_hardware::{
    Channel, FrameCounterEvent, FrameMode as HwFrameMode, Region, dmc_rate_cpu_cycles,
    frame_sequence,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const INPUT_PATH: &str = "../../verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json";
const EXPECTED_PATH: &str = "../../verification/m2-c5/expected/c5_reference_v1_comp1.output.json";
const SOURCE_NTSC_PATH: &str = "../../verification/m2-c5/fixtures/c5_composition_ntsc.json";
const SOURCE_PAL_PATH: &str = "../../verification/m2-c5/fixtures/c5_composition_pal.json";
const ASSET_SOURCE_WAV_PATH: &str = "../../verification/m2-c5/assets/samples/60/source.wav";
const ASSET_NTSC_DMC_PATH: &str = "../../verification/m2-c5/assets/samples/60/ntsc.dmc";
const ASSET_PAL_DMC_PATH: &str = "../../verification/m2-c5/assets/samples/60/pal.dmc";
const TOOL_LOCK_PATH: &str = "../../verification/m2-c5/Cargo.lock";

const INPUT_SHA256: &str = "18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9";
const EXPECTED_SHA256: &str = "9ef5397e1abe26061750bc2d858e3522e3a0887f39c01bf07668166afbe285fa";
const SOURCE_NTSC_SHA256: &str = "e4e68c2f099d765209ef985a76a67250a2ffe06251f93778908e8323503b292b";
const SOURCE_PAL_SHA256: &str = "6421d32509afbf6d8d18825ea281dc0601783585cce0a6d98858cfa70e3bea40";
const V1_SOURCE_PATH: &str =
    "../../crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json";
const V1_SOURCE_SHA256: &str = "543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4";
const V1_DMC_SHA256: &str = "2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5";
const ASSET_SOURCE_WAV_SHA256: &str =
    "b3a8bdfcb922b1f7c24457761920f1da6a12079d719d2b740603fd9f8430914e";
const ASSET_NTSC_DMC_SHA256: &str =
    "8bc2f9347debccbc6296d74931951820dd222e4409283905bbab256206d01a5e";
const ASSET_PAL_DMC_SHA256: &str =
    "33d2db65b1fa78e26f4e4e50465a7331dfac9f41b3b45202a71b059d5ac70538";
const TOOL_LOCK_SHA256: &str = "4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d";

const C2_D4_MIXER_BOUND: i32 = 456;
const DENSE_MAX_GAP_CYCLES: u64 = 512;

// Host-audio different-renderer metric thresholds. These are fixture-specific
// bounds justified by the measured baseline table and negative controls in
// `verification/m2-c5/README.md`; they are intentionally not bit-identical.
const HOST_WARMUP_FRAMES: usize = 1024;
const HOST_MAX_LAG_FRAMES: i64 = 32;
const HOST_MAX_ABS_BEST_LAG_FRAMES: i64 = 8;
const HOST_ANALYSIS_FRAMES: usize = 32_768;
const HOST_ANALYSIS_EDGE_MARGIN: usize = 1024;
const HOST_ANALYSIS_BAND_LOW_HZ: f64 = 400.0;
const HOST_ANALYSIS_BAND_HIGH_HZ: f64 = 2500.0;
const HOST_ENVELOPE_WINDOW_FRAMES: usize = 256;
const HOST_MIN_WAVEFORM_CORRELATION: f64 = 0.80;
const HOST_MIN_RMS_ENVELOPE_CORRELATION: f64 = 0.97;
// COMP-1 unchanged v1 fixture-specific envelope threshold: the same
// preprocessing/metrics yield a lower baseline envelope correlation
// (min 0.947382) due to v1's different envelope/filter interaction, while
// every v1 negative control remains <= 0.668682. This preserves a margin
// comparable to the compiled fixture and rejects every controlled negative
// control; the compiled fixture threshold stays 0.97 unchanged.
const V1_HOST_MIN_RMS_ENVELOPE_CORRELATION: f64 = 0.92;
const HOST_MIN_SPECTRAL_BAND_COSINE: f64 = 0.95;
const HOST_MAX_SPECTRAL_BAND_FRACTION_DELTA: f64 = 0.16;
const HOST_MAX_RMS_RELATIVE_ERROR: f64 = 0.45;
const HOST_MAX_PEAK_RELATIVE_ERROR: f64 = 0.50;

// ---------------------------------------------------------------------------
// Strict input schema (deny_unknown_fields)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputFixture {
    schema: String,
    schema_version: u32,
    fixture_id: String,
    description: String,
    provenance: InputProvenance,
    reference_config: ReferenceConfig,
    cases: Vec<InputCase>,
    v1_cases: Vec<ManualV1Case>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputProvenance {
    compiled_timeline_provenance: String,
    generated_by: String,
    reference_tool_input_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ReferenceConfig {
    checkpoint_min_cycle: u64,
    checkpoint_stride_cycles: u64,
    include_final_checkpoint: bool,
    include_operation_cycle_checkpoints: bool,
    per_frame_mixer: PerFrameMixerConfig,
    host_audio: HostAudioConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PerFrameMixerConfig {
    sample_rate_hz: u32,
    modes: Vec<String>,
    include_unlooped: bool,
    include_looped: bool,
    looped_horizon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct HostAudioConfig {
    sample_rates_hz: Vec<u32>,
    include_unlooped: bool,
    include_looped: bool,
    looped_horizon: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputCase {
    case_id: String,
    region: String,
    hardware_model: String,
    source_project_path: String,
    source_project_sha256: String,
    dmc_memory: InputDmcMemory,
    operation_count: usize,
    compiler: InputCompiler,
    operations: Vec<InputOperation>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManualV1Case {
    case_id: String,
    fixture_id: String,
    source_fixture_path: String,
    source_fixture_sha256: String,
    region: String,
    hardware_model: String,
    declared_end_cycle: u64,
    render_window: ManualRenderWindow,
    dmc_image: InputDmcMemory,
    operation_count: usize,
    operations: Vec<InputOperation>,
    fixture_observations: Vec<ManualObservation>,
    frame_timer_coincidence_cycles: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ManualRenderWindow {
    sample_rate_hz: u32,
    start_cycle: u64,
    rendering_mode: String,
    loop_enabled: bool,
    frames: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ManualObservation {
    label: String,
    cycle: u64,
    cross_model_full_state_checkpoint: bool,
    note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputDmcMemory {
    base_address: u16,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputCompiler {
    compilation_identity_hash: String,
    compiler_version: u32,
    diagnostics: Vec<CompilerDiagnostic>,
    driver_binary_hash: Option<String>,
    driver_profile_hash: String,
    driver_profile_version: u32,
    driver_reference: DriverReference,
    driver_source_hash: Option<String>,
    duration_cycles: u64,
    effect_registry_hash: String,
    effect_registry_version: u32,
    loop_range: LoopRange,
    project_revision: u64,
    refresh_hz: u32,
    song_id: u32,
    timeline_content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CompilerDiagnostic {
    rule_id: String,
    severity: String,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DriverReference {
    id: String,
    version: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct LoopRange {
    start: u64,
    end: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum InputOperation {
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

// ---------------------------------------------------------------------------
// Strict expected-output schema (deny_unknown_fields; field order mirrors the
// tool for results-digest recomputation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedOutput {
    output_schema_version: u32,
    tool: ToolInfo,
    fixture: FixtureInfo,
    mixer_reference: MixerComparison,
    cases: Vec<CaseReference>,
    v1_cases: Vec<V1CaseReference>,
    per_frame_mixer: PerFrameMixerComparison,
    host_audio_pcm: HostAudioComparison,
    results_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolInfo {
    name: String,
    scope: String,
    reference: ReferenceProvenance,
    tool_lockfile_sha256: String,
    reset_model: String,
    phase_model: String,
    dma_service_policy: String,
    event_order: String,
    loop_policy: String,
    digital_checkpoint_policy: String,
    per_frame_mixer_policy: String,
    host_audio_algorithm: String,
    comparison_method: String,
    limitations: Vec<String>,
    timing_policy_exclusions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceProvenance {
    rsemu_dev_nes: ReferenceCrate,
    rsemu_core: ReferenceCrate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceCrate {
    version: String,
    crates_io_checksum_sha256: String,
    git_commit: String,
    license: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureInfo {
    fixture_id: String,
    schema: String,
    schema_version: u32,
    description: String,
    input_file_sha256: String,
    case_count: usize,
    reference_config: ReferenceConfig,
    provenance: InputProvenance,
    source_projects: Vec<SourceProjectInfo>,
    v1_case_count: usize,
    v1_source_fixture_path: String,
    v1_source_fixture_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceProjectInfo {
    case_id: String,
    source_project_path: String,
    source_project_sha256: String,
    compilation_identity_hash: String,
    timeline_content_hash: String,
    duration_cycles: u64,
    loop_range: LoopRange,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OutputDmcMemory {
    base_address: u16,
    byte_len: usize,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CompilerProvenance {
    compilation_identity_hash: String,
    compiler_version: u32,
    diagnostics: Vec<CompilerDiagnostic>,
    driver_binary_hash: Option<String>,
    driver_profile_hash: String,
    driver_profile_version: u32,
    driver_reference: DriverReference,
    driver_source_hash: Option<String>,
    duration_cycles: u64,
    effect_registry_hash: String,
    effect_registry_version: u32,
    loop_range: LoopRange,
    project_revision: u64,
    refresh_hz: u32,
    song_id: u32,
    timeline_content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OutputsSnapshot {
    pulse1: u8,
    pulse2: u8,
    triangle: u8,
    noise: u8,
    dmc: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
struct DmcSnapshot {
    output: u8,
    active: bool,
    bytes_remaining: u16,
    irq: bool,
    rate_cpu_cycles: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct FrameSnapshot {
    mode: String,
    irq_inhibit: bool,
    irq: bool,
    cycle: u64,
    reset_pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StateSnapshot {
    pulse1: PulseSnapshot,
    pulse2: PulseSnapshot,
    triangle: TriangleSnapshot,
    noise: NoiseSnapshot,
    dmc: DmcSnapshot,
    frame: FrameSnapshot,
}

impl StateSnapshot {
    fn outputs(&self) -> OutputsSnapshot {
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
struct CheckpointEvent {
    cycle: u64,
    label: String,
    status_peek: u8,
    state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct FinalStateEvent {
    cycle: u64,
    status_peek: u8,
    outputs: OutputsSnapshot,
    state: StateSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct FetchCompletionEvent {
    serial: u64,
    kind: String,
    cycle: u64,
    address: u16,
    byte: u8,
    accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DenseCheckpointEvent {
    cycle: u64,
    label: String,
    status_peek: u8,
    outputs: OutputsSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DenseCoverage {
    policy: String,
    stride_cycles: u64,
    max_checkpoint_gap_cycles: u64,
    checkpoint_count: usize,
    checkpoints: Vec<DenseCheckpointEvent>,
    checkpoints_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnloopedDigitalReference {
    policy: String,
    checkpoint_cycles: Vec<u64>,
    checkpoints: Vec<CheckpointEvent>,
    checkpoints_sha256: String,
    dense_coverage: DenseCoverage,
    fetch_completions: Vec<FetchCompletionEvent>,
    fetch_completions_sha256: String,
    final_state: FinalStateEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoopedDigitalReference {
    policy: String,
    loop_range: LoopRange,
    horizon_cycles: u64,
    checkpoint_cycles: Vec<u64>,
    checkpoints: Vec<CheckpointEvent>,
    checkpoints_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dmc4011Audit {
    dmc_clock_count: usize,
    dmc_4011_write_cycles: Vec<u64>,
    dmc_4011_collisions: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseCollisionAudit {
    unlooped: Dmc4011Audit,
    looped: Dmc4011Audit,
    policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseReference {
    case_id: String,
    region: String,
    hardware_model: String,
    source_project_path: String,
    source_project_sha256: String,
    duration_cycles: u64,
    loop_range: LoopRange,
    dmc_memory: OutputDmcMemory,
    compiler: CompilerProvenance,
    operation_count: usize,
    operations_sha256: String,
    reset_outputs: OutputsSnapshot,
    reset_status_peek: u8,
    reset_state: StateSnapshot,
    collision_audit: CaseCollisionAudit,
    unlooped: UnloopedDigitalReference,
    looped: LoopedDigitalReference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StatusReadEvent {
    cycle: u64,
    label: String,
    address: u16,
    open_bus: u8,
    value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1CollisionAudit {
    unlooped: Dmc4011Audit,
    policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct V1CaseReference {
    case_id: String,
    fixture_id: String,
    source_fixture_path: String,
    source_fixture_sha256: String,
    region: String,
    hardware_model: String,
    declared_end_cycle: u64,
    render_window: ManualRenderWindow,
    dmc_memory: OutputDmcMemory,
    operation_count: usize,
    operations_sha256: String,
    operation_cycles: Vec<u64>,
    fixture_observations: Vec<ManualObservation>,
    frame_timer_coincidence_cycles: Vec<u64>,
    frame_timer_coincidence_policy: String,
    reset_outputs: OutputsSnapshot,
    reset_status_peek: u8,
    reset_state: StateSnapshot,
    status_reads: Vec<StatusReadEvent>,
    collision_audit: V1CollisionAudit,
    unlooped: UnloopedDigitalReference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MixerScale {
    q16_full_scale: u32,
    canonical_max: u16,
    conversion: String,
    primary_formula: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MixerTables {
    pulse_table_q16: Vec<u16>,
    tnd_table_q16: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MixerComparison {
    label: String,
    scale: MixerScale,
    tables: MixerTables,
    metrics: MixerMetrics,
    bounds: MixerBounds,
    notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerFrameMixerComparison {
    label: String,
    schedule_policy: String,
    algorithm: String,
    conversion: String,
    mixer_bound_abs_delta_canonical: u32,
    results: Vec<PerFrameMixerResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerFrameMixerResult {
    case_id: String,
    region: String,
    loop_mode: String,
    mode: String,
    sample_rate_hz: u32,
    horizon_cycles: u64,
    operation_horizon_cycles: u64,
    frames: u64,
    final_target_cycle: u64,
    pcm_sha256: String,
    pcm_le_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostAudioComparison {
    label: String,
    algorithm: String,
    classification: String,
    format: String,
    preprocessing: String,
    trailing_partial_window_note: String,
    results: Vec<HostAudioCaseResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PoleInfo {
    kind: String,
    corner_hz: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostSourceInfo {
    rate_num: u64,
    rate_den: u64,
    channels: u16,
    preferred_format: String,
    output_stage: Vec<PoleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostStreamInfo {
    out_rate_hz: u32,
    channels: u16,
    format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ResamplerInfo {
    period: u64,
    step: u64,
    phase_initial: u64,
    first_emission_input_frames: u64,
    trailing_partial_window_emitted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostAudioCaseResult {
    case_id: String,
    region: String,
    sample_rate_hz: u32,
    horizon_cycles: u64,
    production_frames: u64,
    production_last_target_cycle: u64,
    apu_get_cycle_samples_expected: u64,
    capacity_samples: u64,
    source_info: HostSourceInfo,
    stream_info: HostStreamInfo,
    resampler: ResamplerInfo,
    queue_limit_frames: u64,
    pulled_frames: u64,
    dropped: u64,
    produced: u64,
    apu_samples_dropped: u64,
    frames: u64,
    pcm_sha256: String,
    pcm_le_hex: String,
}

#[derive(Serialize)]
struct ResultsDigestPayload<'a> {
    cases: &'a [CaseReference],
    v1_cases: &'a [V1CaseReference],
    per_frame_mixer: &'a PerFrameMixerComparison,
    host_audio_pcm: &'a HostAudioComparison,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn json_sha256<T: Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("serialize JSON for sha256");
    sha256_hex(&bytes)
}

fn pcm_le_bytes(pcm: &[i16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pcm.len() * 2);
    for sample in pcm {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

fn decode_hex(value: &str, context: &str) -> Vec<u8> {
    assert!(
        !value.is_empty() && value.len() % 2 == 0,
        "{context}: invalid hex length"
    );
    let bytes =
        hex::decode(value).unwrap_or_else(|error| panic!("{context}: invalid hex: {error}"));
    assert_eq!(hex::encode(&bytes), value, "{context}: non-canonical hex");
    bytes
}

fn decode_pcm_le_hex(value: &str, context: &str) -> Vec<i16> {
    let bytes = decode_hex(value, context);
    assert_eq!(bytes.len() % 2, 0, "{context}: odd PCM byte length");
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| i16::from_le_bytes(*chunk))
        .collect()
}

fn manifest_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn region_from_name(name: &str) -> Region {
    match name {
        "ntsc" => Region::Ntsc,
        "pal" => Region::Pal,
        other => panic!("unsupported region `{other}`"),
    }
}

fn frame_mode_name(mode: FrameMode) -> &'static str {
    match mode {
        FrameMode::FourStep => "four_step",
        FrameMode::FiveStep => "five_step",
    }
}

fn is_allowed_write(address: u16) -> bool {
    matches!(
        address,
        0x4000..=0x4008 | 0x400A..=0x4013 | 0x4015 | 0x4017
    )
}

fn pending_4017_windows(ops: &[ScheduledOp]) -> Vec<(u64, u64)> {
    let mut windows = Vec::new();
    for op in ops {
        if let ScheduledOpKind::Write { address, .. } = op.kind
            && address == 0x4017
        {
            let delay = if op.cycle % 2 == 0 { 4 } else { 3 };
            windows.push((op.cycle, op.cycle.saturating_add(delay)));
        }
    }
    windows
}

fn cycle_in_window(cycle: u64, windows: &[(u64, u64)]) -> bool {
    windows
        .iter()
        .any(|&(start, effective)| cycle >= start && cycle < effective)
}

#[derive(Debug, Clone)]
enum ScheduledOpKind {
    Write { address: u16, value: u8 },
    Read { open_bus: u8 },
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
) -> Vec<ScheduledOp> {
    let mut scheduled = Vec::new();
    let kind_of = |op: &InputOperation| match op {
        InputOperation::Write { address, value, .. } => ScheduledOpKind::Write {
            address: *address,
            value: *value,
        },
        InputOperation::Read { open_bus, .. } => ScheduledOpKind::Read {
            open_bus: *open_bus,
        },
    };
    if !loop_enabled {
        for (index, op) in operations.iter().enumerate() {
            if op.cycle() <= horizon {
                scheduled.push(ScheduledOp {
                    cycle: op.cycle(),
                    original_index: index,
                    kind: kind_of(op),
                });
            }
        }
    } else {
        let range = loop_range.expect("loop range required for looped schedule");
        let length = range.end - range.start;
        for (index, op) in operations.iter().enumerate() {
            let cycle = op.cycle();
            if cycle < range.start {
                if cycle <= horizon {
                    scheduled.push(ScheduledOp {
                        cycle,
                        original_index: index,
                        kind: kind_of(op),
                    });
                }
            } else if cycle < range.end {
                let mut k = 0u64;
                loop {
                    let effective = u128::from(cycle) + u128::from(k) * u128::from(length);
                    if effective > u128::from(horizon) {
                        break;
                    }
                    scheduled.push(ScheduledOp {
                        cycle: effective as u64,
                        original_index: index,
                        kind: kind_of(op),
                    });
                    k = k.checked_add(1).expect("loop schedule k overflow");
                }
            }
        }
    }
    scheduled.sort_by_key(|op| (op.cycle, op.original_index));
    scheduled
}

// ---------------------------------------------------------------------------
// Production driver profile / assets / compilation
// ---------------------------------------------------------------------------

fn driver_profile() -> DriverProfile {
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

fn read_checked_in(path: &str, expected_sha: &str, label: &str) -> Vec<u8> {
    let full = manifest_path(path);
    let bytes = fs::read(&full).unwrap_or_else(|e| panic!("read {label} {}: {e}", full.display()));
    let sha = sha256_hex(&bytes);
    assert_eq!(sha, expected_sha, "{label} sha256 mismatch");
    bytes
}

fn assets_from_checked_in() -> BTreeMap<String, Vec<u8>> {
    let wav = read_checked_in(
        ASSET_SOURCE_WAV_PATH,
        ASSET_SOURCE_WAV_SHA256,
        "checked-in source.wav",
    );
    let ntsc = read_checked_in(
        ASSET_NTSC_DMC_PATH,
        ASSET_NTSC_DMC_SHA256,
        "checked-in ntsc.dmc",
    );
    let pal = read_checked_in(
        ASSET_PAL_DMC_PATH,
        ASSET_PAL_DMC_SHA256,
        "checked-in pal.dmc",
    );
    BTreeMap::from([
        ("assets/samples/60/source.wav".to_owned(), wav),
        ("assets/samples/60/ntsc.dmc".to_owned(), ntsc),
        ("assets/samples/60/pal.dmc".to_owned(), pal),
    ])
}

struct CompiledCase {
    compiled: nes_engine::CompiledSong,
}

fn compile_and_verify_source_cases(input: &InputFixture) -> Vec<CompiledCase> {
    let assets = assets_from_checked_in();
    let registry = EffectExecutionRegistry::with_provisional_builtins();
    let mut compiled_cases = Vec::new();
    for case in &input.cases {
        let source_bytes = match case.region.as_str() {
            "ntsc" => read_checked_in(
                SOURCE_NTSC_PATH,
                SOURCE_NTSC_SHA256,
                "checked-in NTSC source composition",
            ),
            "pal" => read_checked_in(
                SOURCE_PAL_PATH,
                SOURCE_PAL_SHA256,
                "checked-in PAL source composition",
            ),
            other => panic!("unexpected region {other}"),
        };
        assert_eq!(
            sha256_hex(&source_bytes),
            case.source_project_sha256,
            "input case `{}` source_project_sha256 does not match checked-in source",
            case.case_id
        );
        let project: Project = serde_json::from_slice(&source_bytes).unwrap_or_else(|e| {
            panic!(
                "parse checked-in source project for `{}`: {e}",
                case.case_id
            )
        });
        assert!(
            validate_integrity(&project).is_valid(),
            "source project for `{}` failed integrity validation",
            case.case_id
        );
        let compiled = compile_song(
            &project,
            CompilationRequest::with_options(
                &project,
                SongId(case.compiler.song_id),
                driver_profile(),
                CompileOptions::default(),
            ),
            &registry,
            &assets,
        )
        .unwrap_or_else(|e| panic!("compile_source for `{}`: {e}", case.case_id));
        verify_compilation_matches_input(case, &project, &compiled);
        compiled_cases.push(CompiledCase { compiled });
    }
    compiled_cases
}

fn hex32(bytes: &[u8; 32]) -> String {
    hex::encode(bytes)
}

fn verify_compilation_matches_input(
    case: &InputCase,
    project: &Project,
    compiled: &nes_engine::CompiledSong,
) {
    let ctx = format!("case `{}` recompiled", case.case_id);
    let identity = compiled.identity();
    let metadata = compiled.metadata();
    let c = &case.compiler;
    assert_eq!(
        compiled.region().as_str(),
        case.region,
        "{ctx}: region mismatch"
    );
    let hardware_model = match identity.hardware_model {
        nes_domain::BaseApuModel::Rp2a03 => "rp2a03",
        nes_domain::BaseApuModel::Rp2a07 => "rp2a07",
    };
    assert_eq!(
        hardware_model, case.hardware_model,
        "{ctx}: hardware mismatch"
    );
    assert_eq!(
        identity.project_revision, c.project_revision,
        "{ctx}: project_revision"
    );
    assert_eq!(
        identity.compiler_version, c.compiler_version,
        "{ctx}: compiler_version"
    );
    assert_eq!(identity.effect_registry_version, c.effect_registry_version);
    assert_eq!(
        hex32(&identity.effect_registry_hash),
        c.effect_registry_hash
    );
    assert_eq!(identity.driver_profile_version, c.driver_profile_version);
    assert_eq!(hex32(&identity.driver_profile_hash), c.driver_profile_hash);
    assert_eq!(
        identity.driver_source_hash.map(hex::encode),
        c.driver_source_hash
    );
    assert_eq!(
        identity.driver_binary_hash.map(hex::encode),
        c.driver_binary_hash
    );
    assert_eq!(identity.driver.id, c.driver_reference.id);
    assert_eq!(identity.driver.version, c.driver_reference.version);
    assert_eq!(hex32(&identity.timeline_hash), c.timeline_content_hash);
    assert_eq!(hex32(&identity.content_hash), c.compilation_identity_hash);
    assert_eq!(metadata.song.0, c.song_id);
    assert_eq!(metadata.refresh_hz, c.refresh_hz);
    assert_eq!(metadata.duration_cycles, c.duration_cycles);
    assert_eq!(
        metadata.loop_range,
        Some((c.loop_range.start, c.loop_range.end))
    );
    assert_eq!(compiled.duration_cycles(), c.duration_cycles);
    assert_eq!(
        compiled.loop_range(),
        Some((c.loop_range.start, c.loop_range.end))
    );
    assert_eq!(
        compiled.timeline().loop_range(),
        Some((c.loop_range.start, c.loop_range.end))
    );
    assert_eq!(
        hex32(&compiled.timeline().content_hash()),
        c.timeline_content_hash
    );
    let diagnostics: Vec<CompilerDiagnostic> = compiled
        .diagnostics()
        .iter()
        .map(|d| CompilerDiagnostic {
            rule_id: d.rule_id.0.clone(),
            severity: match d.severity {
                Severity::Info => "info".to_owned(),
                Severity::Warning => "warning".to_owned(),
                Severity::Error => "error".to_owned(),
            },
            message: d.message.clone(),
        })
        .collect();
    assert_eq!(diagnostics, c.diagnostics, "{ctx}: diagnostics mismatch");
    assert_eq!(
        compiled.timeline().operations().len(),
        case.operations.len(),
        "{ctx}: operation count mismatch"
    );
    for (index, (actual, expected)) in compiled
        .timeline()
        .operations()
        .iter()
        .zip(case.operations.iter())
        .enumerate()
    {
        assert_eq!(
            actual.cpu_cycle,
            expected.cycle(),
            "{ctx}: op {index} cycle"
        );
        match (&actual.kind, expected) {
            (
                ApuOperationKind::Write { address, value },
                InputOperation::Write {
                    address: ea,
                    value: ev,
                    ..
                },
            ) => {
                assert_eq!(address, ea, "{ctx}: op {index} write address");
                assert_eq!(value, ev, "{ctx}: op {index} write value");
            }
            (
                ApuOperationKind::ReadStatus { open_bus },
                InputOperation::Read { open_bus: eb, .. },
            ) => {
                assert_eq!(open_bus, eb, "{ctx}: op {index} read open_bus");
            }
            _ => panic!("{ctx}: op {index} kind mismatch"),
        }
    }
    let expected_dmc = decode_hex(&case.dmc_memory.bytes_hex, &format!("{ctx} dmc"));
    assert_eq!(sha256_hex(&expected_dmc), case.dmc_memory.sha256);
    let timeline_dmc = compiled
        .timeline()
        .dmc_memory()
        .unwrap_or_else(|| panic!("{ctx}: compiled timeline has no DMC memory"));
    assert_eq!(
        timeline_dmc.base_address, case.dmc_memory.base_address,
        "{ctx}: DMC base mismatch"
    );
    assert_eq!(
        timeline_dmc.bytes.as_ref(),
        expected_dmc.as_slice(),
        "{ctx}: DMC bytes mismatch"
    );
    assert_eq!(
        compiled.diagnostics().len(),
        case.compiler.diagnostics.len()
    );
    let _ = project;
}

// ---------------------------------------------------------------------------
// ChipComposer production digital replay
// ---------------------------------------------------------------------------

struct FixedMemory {
    segments: Vec<(u16, Vec<u8>)>,
    invalid_reads: Rc<RefCell<Vec<u16>>>,
}

impl FixedMemory {
    fn new(base: u16, bytes: &[u8]) -> (Self, Rc<RefCell<Vec<u16>>>) {
        let invalid_reads = Rc::new(RefCell::new(Vec::new()));
        (
            Self {
                segments: vec![(base, bytes.to_vec())],
                invalid_reads: Rc::clone(&invalid_reads),
            },
            invalid_reads,
        )
    }

    fn read_byte(&self, address: u16) -> Option<u8> {
        for (base, bytes) in &self.segments {
            let start = u32::from(*base);
            let end = start + bytes.len() as u32;
            let addr = u32::from(address);
            if addr >= start && addr < end {
                return Some(bytes[(addr - start) as usize]);
            }
        }
        None
    }
}

impl DmcMemory for FixedMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        match self.read_byte(cpu_address) {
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
        mode: frame_mode_name(state.frame.mode).to_owned(),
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

fn collect_value_diffs(
    path: &str,
    expected: &serde_json::Value,
    observed: &serde_json::Value,
    out: &mut Vec<String>,
) {
    match (expected, observed) {
        (serde_json::Value::Object(e), serde_json::Value::Object(o)) => {
            let mut keys: BTreeSet<&String> = e.keys().collect();
            keys.extend(o.keys());
            for key in keys {
                let next = format!("{path}.{key}");
                match (e.get(key), o.get(key)) {
                    (Some(ev), Some(ov)) => collect_value_diffs(&next, ev, ov, out),
                    (Some(ev), None) => {
                        out.push(format!("{next}: expected={ev} observed=<missing>"))
                    }
                    (None, Some(ov)) => {
                        out.push(format!("{next}: expected=<missing> observed={ov}"))
                    }
                    (None, None) => {}
                }
            }
        }
        (e, o) if e != o => out.push(format!("{path}: expected={e} observed={o}")),
        _ => {}
    }
}

fn assert_exact_eq<T: PartialEq + Serialize>(
    context: &str,
    field: &str,
    expected: &T,
    observed: &T,
) {
    if expected == observed {
        return;
    }
    let expected_value = serde_json::to_value(expected).expect("expected to value");
    let observed_value = serde_json::to_value(observed).expect("observed to value");
    let mut diffs = Vec::new();
    collect_value_diffs(field, &expected_value, &observed_value, &mut diffs);
    panic!("{context}: exact comparison failed:\n{}", diffs.join("\n"));
}

fn collect_state_diffs(expected: &StateSnapshot, observed: &StateSnapshot) -> Vec<String> {
    if expected == observed {
        return Vec::new();
    }
    let expected_value = serde_json::to_value(expected).expect("expected state value");
    let observed_value = serde_json::to_value(observed).expect("observed state value");
    let mut diffs = Vec::new();
    collect_value_diffs("state", &expected_value, &observed_value, &mut diffs);
    diffs
}

fn validate_input_fixture(input: &InputFixture) {
    assert_eq!(input.schema, "chipcomposer.m2-c5-reference-input.v1");
    assert_eq!(input.schema_version, 1);
    assert!(!input.fixture_id.trim().is_empty());
    assert!(!input.description.trim().is_empty());
    assert!(
        !input
            .provenance
            .compiled_timeline_provenance
            .trim()
            .is_empty()
    );
    assert!(!input.provenance.generated_by.trim().is_empty());
    assert!(!input.provenance.reference_tool_input_rule.trim().is_empty());
    let config = &input.reference_config;
    assert!(config.checkpoint_min_cycle > 0);
    assert!(config.checkpoint_stride_cycles > 0);
    assert!(config.per_frame_mixer.sample_rate_hz > 0);
    assert!(!config.per_frame_mixer.modes.is_empty());
    assert!(config.per_frame_mixer.include_unlooped || config.per_frame_mixer.include_looped);
    assert_eq!(
        config.per_frame_mixer.looped_horizon,
        "declared_duration_cycles"
    );
    assert!(!config.host_audio.sample_rates_hz.is_empty());
    assert!(config.host_audio.sample_rates_hz.iter().all(|&r| r > 0));
    assert!(config.host_audio.include_unlooped);
    assert!(!config.host_audio.include_looped);
    assert_eq!(config.host_audio.looped_horizon, "declared_duration_cycles");
    let mut seen_modes = BTreeSet::new();
    for mode in &config.per_frame_mixer.modes {
        assert!(matches!(mode.as_str(), "trace" | "band_limited_box4"));
        assert!(seen_modes.insert(mode.as_str()), "duplicate per-frame mode");
    }
    assert!(!input.cases.is_empty());
    assert_eq!(
        input.v1_cases.len(),
        2,
        "COMP-1 requires NTSC and PAL v1 cases"
    );
    for (index, case) in input.v1_cases.iter().enumerate() {
        let expected_region = if index == 0 { "ntsc" } else { "pal" };
        assert_eq!(case.case_id, format!("v1_{expected_region}"));
        assert_eq!(case.region, expected_region);
        assert_eq!(
            case.hardware_model,
            if expected_region == "ntsc" {
                "rp2a03"
            } else {
                "rp2a07"
            }
        );
        assert!(!case.fixture_id.trim().is_empty());
        assert_eq!(
            case.source_fixture_path,
            "crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json"
        );
        assert_eq!(case.source_fixture_sha256, V1_SOURCE_SHA256);
        assert!(case.declared_end_cycle > 0);
        assert_eq!(case.render_window.start_cycle, 0);
        assert!(!case.render_window.loop_enabled);
        assert!(case.render_window.sample_rate_hz > 0);
        assert!(case.render_window.frames > 0);
        assert!(matches!(
            case.render_window.rendering_mode.as_str(),
            "trace" | "Trace"
        ));
        let dmc_bytes = decode_hex(&case.dmc_image.bytes_hex, "v1 dmc image");
        assert!(!dmc_bytes.is_empty());
        assert_eq!(sha256_hex(&dmc_bytes), case.dmc_image.sha256);
        assert_eq!(case.dmc_image.sha256, V1_DMC_SHA256);
        assert_eq!(
            u32::from(case.dmc_image.base_address) + dmc_bytes.len() as u32,
            0xC000 + 33
        );
        assert_eq!(case.operation_count, case.operations.len());
        assert_eq!(case.operations.len(), 110);
        let mut previous = 0u64;
        for (op_index, op) in case.operations.iter().enumerate() {
            let cycle = op.cycle();
            if op_index > 0 {
                assert!(cycle >= previous, "v1 operations not in original order");
            }
            assert!(cycle <= case.declared_end_cycle);
            match op {
                InputOperation::Write { address, .. } => {
                    assert!(is_allowed_write(*address))
                }
                InputOperation::Read { address, label, .. } => {
                    assert_eq!(*address, 0x4015);
                    assert!(!label.trim().is_empty());
                }
            }
            previous = cycle;
        }
        assert!(!case.fixture_observations.is_empty());
        assert!(case.fixture_observations.iter().any(|o| o.cycle == 0));
        for observation in &case.fixture_observations {
            assert!(!observation.label.trim().is_empty());
            assert!(!observation.note.trim().is_empty());
            assert!(observation.cycle <= case.declared_end_cycle);
            if observation.cycle == 0 {
                assert!(!observation.cross_model_full_state_checkpoint);
                assert!(observation.note.contains("$4017"));
            }
        }
        let mut previous_collision = None;
        for &cycle in &case.frame_timer_coincidence_cycles {
            assert!(cycle <= case.declared_end_cycle);
            if let Some(previous) = previous_collision {
                assert!(cycle > previous);
            }
            previous_collision = Some(cycle);
        }
    }
    for (index, case) in input.cases.iter().enumerate() {
        let expected_region = if index == 0 { "ntsc" } else { "pal" };
        assert_eq!(case.case_id, case.region);
        assert_eq!(
            case.region, expected_region,
            "case order must be NTSC then PAL"
        );
        assert_eq!(
            case.hardware_model,
            match case.region.as_str() {
                "ntsc" => "rp2a03",
                "pal" => "rp2a07",
                _ => panic!("unsupported region"),
            }
        );
        assert!(!case.source_project_path.trim().is_empty());
        assert_eq!(case.source_project_sha256.len(), 64);
        assert_eq!(case.dmc_memory.sha256.len(), 64);
        let dmc_bytes = decode_hex(&case.dmc_memory.bytes_hex, "input DMC memory");
        assert!(!dmc_bytes.is_empty());
        assert_eq!(sha256_hex(&dmc_bytes), case.dmc_memory.sha256);
        assert!(u32::from(case.dmc_memory.base_address) + dmc_bytes.len() as u32 <= 0x1_0000);
        assert_eq!(case.operation_count, case.operations.len());
        assert!(!case.operations.is_empty());
        let duration = case.compiler.duration_cycles;
        assert!(duration > 0);
        assert!(case.compiler.loop_range.start < case.compiler.loop_range.end);
        assert!(case.compiler.loop_range.end <= duration);
        assert_eq!(case.compiler.compilation_identity_hash.len(), 64);
        assert_eq!(case.compiler.timeline_content_hash.len(), 64);
        assert_eq!(case.compiler.effect_registry_hash.len(), 64);
        assert_eq!(case.compiler.driver_profile_hash.len(), 64);
        let mut previous = 0u64;
        for (op_index, op) in case.operations.iter().enumerate() {
            let cycle = op.cycle();
            if op_index > 0 {
                assert!(cycle >= previous, "input operations not nondecreasing");
            }
            assert!(cycle <= duration, "input operation cycle exceeds duration");
            match op {
                InputOperation::Write { address, .. } => {
                    assert!(
                        is_allowed_write(*address),
                        "write address outside whitelist"
                    );
                }
                InputOperation::Read { address, .. } => assert_eq!(*address, 0x4015),
            }
            previous = cycle;
        }
    }
}

fn parse_hex_u8_text(value: &str) -> u8 {
    let text = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u8::from_str_radix(text, 16).unwrap_or_else(|e| panic!("invalid u8 hex `{value}`: {e}"))
}

fn parse_hex_u16_text(value: &str) -> u16 {
    let text = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u16::from_str_radix(text, 16).unwrap_or_else(|e| panic!("invalid u16 hex `{value}`: {e}"))
}

fn validate_original_v1_matches_input(input: &InputFixture) {
    let bytes = read_checked_in(
        V1_SOURCE_PATH,
        V1_SOURCE_SHA256,
        "unchanged m2_representative_composition_v1 fixture",
    );
    let original: serde_json::Value =
        serde_json::from_slice(&bytes).expect("parse original v1 composition fixture");
    assert_eq!(original["schema"], "chipcomposer.m2-manual-composition.v1");
    assert_eq!(original["fixture_id"], "m2_representative_composition_v1");
    let events = original["events"]
        .as_array()
        .expect("original v1 events array");
    assert_eq!(events.len(), 110);
    let write_count = events
        .iter()
        .filter(|event| event["kind"] == "write")
        .count();
    let read_count = events
        .iter()
        .filter(|event| event["kind"] == "read_status")
        .count();
    assert_eq!(write_count, 109);
    assert_eq!(read_count, 1);
    let distinct_cycles: BTreeSet<u64> = events
        .iter()
        .map(|event| event["cycle"].as_u64().expect("event cycle"))
        .collect();
    assert_eq!(distinct_cycles.len(), 15);
    assert_eq!(
        events
            .iter()
            .filter(|event| event["cycle"].as_u64() == Some(0))
            .count(),
        19
    );
    let last_event = events.last().expect("last v1 event");
    assert_eq!(last_event["kind"], "read_status");
    assert_eq!(last_event["cycle"].as_u64(), Some(2_500_000));
    assert_eq!(
        parse_hex_u8_text(last_event["open_bus"].as_str().unwrap()),
        0x20
    );

    let original_dmc = &original["dmc_image"];
    let original_dmc_hex = original_dmc["bytes_hex"].as_str().expect("v1 dmc hex");
    let original_dmc_bytes = decode_hex(original_dmc_hex, "original v1 DMC image");
    assert_eq!(original_dmc_bytes.len(), 33);
    assert_eq!(sha256_hex(&original_dmc_bytes), V1_DMC_SHA256);
    assert_eq!(original_dmc["sha256"], V1_DMC_SHA256);
    assert_eq!(original_dmc["base_address"].as_u64(), Some(0xC000));

    let original_window = &original["render_window"];
    assert_eq!(original_window["sample_rate_hz"].as_u64(), Some(44_100));
    assert_eq!(original_window["start_cycle"].as_u64(), Some(0));
    assert_eq!(original_window["rendering_mode"], "Trace");
    assert_eq!(original_window["loop_enabled"], false);

    let original_regions = original["regions"].as_array().expect("v1 regions");
    assert_eq!(original_regions.len(), 2);
    let expected_obs = [
        ("cycle0_setup", 0u64),
        ("phrase_a_end", 799_999),
        ("phrase_a_repeat_end", 1_599_999),
        ("phrase_b_end", 2_399_999),
        ("tail_end", 2_600_000),
    ];
    for (index, region_entry) in original_regions.iter().enumerate() {
        let region = region_entry["region"].as_str().expect("v1 region");
        let expected_region = if index == 0 { "ntsc" } else { "pal" };
        assert_eq!(region, expected_region);
        let checkpoint_array = region_entry["checkpoints"]
            .as_array()
            .expect("region checkpoints");
        assert_eq!(checkpoint_array.len(), expected_obs.len());
        for (checkpoint, (label, cycle)) in checkpoint_array.iter().zip(expected_obs) {
            assert_eq!(checkpoint["label"], label);
            assert_eq!(checkpoint["cycle"].as_u64(), Some(cycle));
        }
        let declared_end = region_entry["declared_end_cycle"]
            .as_u64()
            .expect("declared_end_cycle");
        assert_eq!(declared_end, 2_600_000);
        let frames = region_entry["frames"].as_u64().expect("v1 frames");
        assert_eq!(frames, if region == "ntsc" { 64_064 } else { 68_964 });
        let case = &input.v1_cases[index];
        assert_eq!(case.case_id, format!("v1_{region}"));
        assert_eq!(case.fixture_id, "m2_representative_composition_v1");
        assert_eq!(case.region, region);
        assert_eq!(case.declared_end_cycle, declared_end);
        assert_eq!(case.dmc_image.base_address, 0xC000);
        assert_eq!(case.dmc_image.bytes_hex, original_dmc_hex);
        assert_eq!(case.dmc_image.sha256, V1_DMC_SHA256);
        assert_eq!(case.render_window.sample_rate_hz, 44_100);
        assert_eq!(case.render_window.start_cycle, 0);
        assert_eq!(case.render_window.rendering_mode, "Trace");
        assert!(!case.render_window.loop_enabled);
        assert_eq!(case.render_window.frames, frames);
        assert_eq!(case.fixture_observations.len(), expected_obs.len());
        for (observation, (label, cycle)) in case.fixture_observations.iter().zip(expected_obs) {
            assert_eq!(observation.label, label);
            assert_eq!(observation.cycle, cycle);
            assert_eq!(observation.cross_model_full_state_checkpoint, cycle != 0);
            assert!(!observation.note.trim().is_empty());
        }
        assert_eq!(case.operations.len(), events.len());
        for (op_index, (op, event)) in case.operations.iter().zip(events.iter()).enumerate() {
            let cycle = event["cycle"].as_u64().expect("event cycle");
            assert_eq!(op.cycle(), cycle, "v1 op {op_index} cycle/order mismatch");
            match event["kind"].as_str().expect("event kind") {
                "write" => {
                    let address =
                        parse_hex_u16_text(event["address"].as_str().expect("write address"));
                    let value = parse_hex_u8_text(event["value"].as_str().expect("write value"));
                    match op {
                        InputOperation::Write {
                            cycle: op_cycle,
                            address: op_address,
                            value: op_value,
                        } => {
                            assert_eq!(*op_cycle, cycle);
                            assert_eq!(*op_address, address);
                            assert_eq!(*op_value, value);
                        }
                        _ => panic!("v1 op {op_index} kind changed from write"),
                    }
                }
                "read_status" => {
                    let open_bus =
                        parse_hex_u8_text(event["open_bus"].as_str().expect("read open_bus"));
                    match op {
                        InputOperation::Read {
                            cycle: op_cycle,
                            address,
                            open_bus: op_open_bus,
                            label,
                        } => {
                            assert_eq!(*op_cycle, cycle);
                            assert_eq!(*address, 0x4015);
                            assert_eq!(*op_open_bus, open_bus);
                            assert_eq!(label, &format!("v1_status_read_{cycle}"));
                            assert_eq!(cycle, 2_500_000);
                            assert_eq!(*op_open_bus, 0x20);
                        }
                        _ => panic!("v1 op {op_index} kind changed from read_status"),
                    }
                }
                other => panic!("unexpected original v1 event kind `{other}`"),
            }
        }
        assert_eq!(case.operation_count, 110);
    }
}

fn validate_input_and_expected(input: &InputFixture, expected: &ExpectedOutput) {
    validate_input_fixture(input);
    validate_original_v1_matches_input(input);
    assert_eq!(input.fixture_id, "c5_reference_input_v1");
    assert_eq!(
        input
            .cases
            .iter()
            .map(|c| c.case_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ntsc", "pal"],
        "input cases must be NTSC then PAL"
    );
    assert_eq!(expected.output_schema_version, 1);
    assert_eq!(expected.tool.name, "m2-c5");
    let dev = &expected.tool.reference.rsemu_dev_nes;
    assert_eq!(dev.version, "0.2.2");
    assert_eq!(
        dev.crates_io_checksum_sha256,
        "14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf"
    );
    assert_eq!(dev.git_commit, "f93443a9a9f0514a8023c0f27938120e2af23349");
    assert_eq!(dev.license, "MIT");
    let core = &expected.tool.reference.rsemu_core;
    assert_eq!(core.version, "0.2.3");
    assert_eq!(
        core.crates_io_checksum_sha256,
        "539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c"
    );
    assert_eq!(core.git_commit, "99e1469cc66d76f4ad72d25d65e1284f890a2248");
    assert_eq!(core.license, "MIT");
    assert_eq!(expected.tool.tool_lockfile_sha256, TOOL_LOCK_SHA256);
    let lock_bytes = read_checked_in(TOOL_LOCK_PATH, TOOL_LOCK_SHA256, "tool Cargo.lock");
    assert_eq!(sha256_hex(&lock_bytes), TOOL_LOCK_SHA256);
    assert_eq!(
        expected.fixture.input_file_sha256, INPUT_SHA256,
        "expected fixture input hash mismatch"
    );
    assert_eq!(expected.fixture.fixture_id, input.fixture_id);
    assert_eq!(expected.fixture.schema, input.schema);
    assert_eq!(expected.fixture.schema_version, input.schema_version);
    assert_eq!(expected.fixture.description, input.description);
    assert_eq!(expected.fixture.case_count, input.cases.len());
    assert_eq!(
        expected.fixture.provenance.compiled_timeline_provenance,
        input.provenance.compiled_timeline_provenance
    );
    assert_eq!(
        expected.fixture.provenance.generated_by,
        input.provenance.generated_by
    );
    assert_eq!(
        expected.fixture.provenance.reference_tool_input_rule,
        input.provenance.reference_tool_input_rule
    );
    assert_eq!(expected.fixture.source_projects.len(), input.cases.len());
    assert_eq!(expected.fixture.v1_case_count, input.v1_cases.len());
    assert_eq!(
        expected.fixture.v1_source_fixture_path,
        input.v1_cases[0].source_fixture_path
    );
    assert_eq!(expected.fixture.v1_source_fixture_sha256, V1_SOURCE_SHA256);
    for (source_info, case_input) in expected
        .fixture
        .source_projects
        .iter()
        .zip(input.cases.iter())
    {
        assert_eq!(source_info.case_id, case_input.case_id);
        assert_eq!(
            source_info.source_project_path,
            case_input.source_project_path
        );
        assert_eq!(
            source_info.source_project_sha256,
            case_input.source_project_sha256
        );
        assert_eq!(
            source_info.compilation_identity_hash,
            case_input.compiler.compilation_identity_hash
        );
        assert_eq!(
            source_info.timeline_content_hash,
            case_input.compiler.timeline_content_hash
        );
        assert_eq!(
            source_info.duration_cycles,
            case_input.compiler.duration_cycles
        );
        assert_eq!(source_info.loop_range, case_input.compiler.loop_range);
    }
    assert_eq!(expected.fixture.reference_config, input.reference_config);
    assert_eq!(expected.cases.len(), input.cases.len());
    for (case_input, case_expected) in input.cases.iter().zip(expected.cases.iter()) {
        assert_eq!(case_expected.case_id, case_input.case_id);
        assert_eq!(case_expected.region, case_input.region);
        assert_eq!(case_expected.hardware_model, case_input.hardware_model);
        assert_eq!(
            case_expected.source_project_path,
            case_input.source_project_path
        );
        assert_eq!(
            case_expected.source_project_sha256,
            case_input.source_project_sha256
        );
        assert_eq!(
            case_expected.duration_cycles,
            case_input.compiler.duration_cycles
        );
        assert_eq!(case_expected.loop_range, case_input.compiler.loop_range);
        assert_eq!(case_expected.operation_count, case_input.operations.len());
        assert_eq!(
            case_expected.operations_sha256,
            json_sha256(&case_input.operations)
        );
        assert_eq!(
            case_expected.dmc_memory.base_address,
            case_input.dmc_memory.base_address
        );
        assert_eq!(
            case_expected.dmc_memory.sha256,
            case_input.dmc_memory.sha256
        );
        assert_eq!(
            case_expected.dmc_memory.bytes_hex,
            case_input.dmc_memory.bytes_hex
        );
        assert_eq!(
            case_expected.dmc_memory.byte_len,
            decode_hex(&case_input.dmc_memory.bytes_hex, "input dmc").len()
        );
        assert_eq!(
            case_expected.unlooped.checkpoints_sha256,
            json_sha256(&case_expected.unlooped.checkpoints)
        );
        assert_eq!(
            case_expected.unlooped.dense_coverage.checkpoints_sha256,
            json_sha256(&case_expected.unlooped.dense_coverage.checkpoints)
        );
        assert_eq!(
            case_expected.unlooped.fetch_completions_sha256,
            json_sha256(&case_expected.unlooped.fetch_completions)
        );
        assert_eq!(
            case_expected.unlooped.dense_coverage.checkpoint_count,
            case_expected.unlooped.dense_coverage.checkpoints.len()
        );
        assert!(
            case_expected
                .unlooped
                .dense_coverage
                .max_checkpoint_gap_cycles
                <= DENSE_MAX_GAP_CYCLES,
            "dense coverage max gap exceeds {DENSE_MAX_GAP_CYCLES} for `{}`",
            case_input.case_id
        );
        assert_eq!(case_expected.operation_count, case_input.operation_count);
        for audit in [
            &case_expected.collision_audit.unlooped,
            &case_expected.collision_audit.looped,
        ] {
            assert!(
                audit.dmc_4011_collisions.is_empty(),
                "case `{}`: expected $4011/DMC-clock collision is outside approved scope",
                case_input.case_id
            );
            assert!(!audit.dmc_4011_write_cycles.is_empty());
        }
        assert!(!case_expected.collision_audit.policy.trim().is_empty());
        assert_eq!(
            case_expected.reset_outputs,
            case_expected.reset_state.outputs()
        );
        assert_eq!(
            case_expected.unlooped.final_state.outputs,
            case_expected.unlooped.final_state.state.outputs()
        );
        assert_eq!(
            case_expected.looped.checkpoints_sha256,
            json_sha256(&case_expected.looped.checkpoints)
        );
        assert_eq!(
            case_expected.looped.horizon_cycles,
            case_input.compiler.duration_cycles
        );
        assert_eq!(
            case_expected.looped.loop_range,
            case_input.compiler.loop_range
        );
        // DMC fetch completions: accepted, byte matches declared memory.
        for completion in &case_expected.unlooped.fetch_completions {
            assert!(completion.accepted);
            let segments = vec![(
                case_input.dmc_memory.base_address,
                decode_hex(&case_input.dmc_memory.bytes_hex, "dmc"),
            )];
            let mut found = None;
            for (base, bytes) in &segments {
                let start = u32::from(*base);
                let end = start + bytes.len() as u32;
                let addr = u32::from(completion.address);
                if addr >= start && addr < end {
                    found = Some(bytes[(addr - start) as usize]);
                }
            }
            let byte = found.unwrap_or_else(|| {
                panic!(
                    "case `{}`: expected fetch address ${:04X} outside fixture memory",
                    case_input.case_id, completion.address
                )
            });
            assert_eq!(byte, completion.byte);
        }
    }
    assert_eq!(expected.v1_cases.len(), input.v1_cases.len());
    for (v1_input, v1_expected) in input.v1_cases.iter().zip(expected.v1_cases.iter()) {
        let context = format!("v1 case `{}`", v1_input.case_id);
        assert_eq!(v1_expected.case_id, v1_input.case_id);
        assert_eq!(v1_expected.fixture_id, v1_input.fixture_id);
        assert_eq!(
            v1_expected.source_fixture_path,
            v1_input.source_fixture_path
        );
        assert_eq!(
            v1_expected.source_fixture_sha256,
            v1_input.source_fixture_sha256
        );
        assert_eq!(v1_expected.region, v1_input.region);
        assert_eq!(v1_expected.hardware_model, v1_input.hardware_model);
        assert_eq!(v1_expected.declared_end_cycle, v1_input.declared_end_cycle);
        assert_eq!(v1_expected.render_window, v1_input.render_window);
        assert_eq!(v1_expected.dmc_memory.base_address, 0xC000);
        assert_eq!(v1_expected.dmc_memory.sha256, V1_DMC_SHA256);
        assert_eq!(
            v1_expected.dmc_memory.bytes_hex,
            v1_input.dmc_image.bytes_hex
        );
        assert_eq!(v1_expected.operation_count, 110);
        assert_eq!(v1_expected.operation_count, v1_input.operations.len());
        assert_eq!(
            v1_expected.operations_sha256,
            json_sha256(&v1_input.operations)
        );
        let expected_cycles: Vec<u64> = v1_input
            .operations
            .iter()
            .map(InputOperation::cycle)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert_eq!(v1_expected.operation_cycles, expected_cycles);
        assert_eq!(
            v1_expected.fixture_observations,
            v1_input.fixture_observations
        );
        assert_eq!(
            v1_expected.frame_timer_coincidence_cycles,
            v1_input.frame_timer_coincidence_cycles
        );
        assert!(!v1_expected.frame_timer_coincidence_policy.trim().is_empty());
        assert_eq!(v1_expected.reset_outputs, v1_expected.reset_state.outputs());
        assert_eq!(v1_expected.reset_status_peek, 0);
        assert_eq!(
            v1_expected.unlooped.final_state.cycle,
            v1_input.declared_end_cycle
        );
        assert_eq!(
            v1_expected.unlooped.final_state.outputs,
            v1_expected.unlooped.final_state.state.outputs()
        );
        let read_operations: Vec<(u64, String, u8)> = v1_input
            .operations
            .iter()
            .filter_map(|op| match op {
                InputOperation::Read {
                    cycle,
                    open_bus,
                    label,
                    ..
                } => Some((*cycle, label.clone(), *open_bus)),
                _ => None,
            })
            .collect();
        assert_eq!(v1_expected.status_reads.len(), read_operations.len());
        for (read, (cycle, label, open_bus)) in
            v1_expected.status_reads.iter().zip(read_operations.iter())
        {
            assert_eq!(read.cycle, *cycle);
            assert_eq!(read.label, *label);
            assert_eq!(read.address, 0x4015);
            assert_eq!(read.open_bus, *open_bus);
        }
        assert!(
            v1_expected
                .status_reads
                .iter()
                .any(|read| read.cycle == 2_500_000 && read.open_bus == 0x20),
            "{context}: missing cycle-2,500,000 open_bus 0x20 status read"
        );
        assert!(
            v1_expected
                .collision_audit
                .unlooped
                .dmc_4011_collisions
                .is_empty()
        );
        assert!(!v1_expected.collision_audit.policy.trim().is_empty());
        let unlooped = &v1_expected.unlooped;
        assert_eq!(
            unlooped.checkpoints_sha256,
            json_sha256(&unlooped.checkpoints)
        );
        assert_eq!(
            unlooped.dense_coverage.checkpoints_sha256,
            json_sha256(&unlooped.dense_coverage.checkpoints)
        );
        assert_eq!(
            unlooped.fetch_completions_sha256,
            json_sha256(&unlooped.fetch_completions)
        );
        assert_eq!(
            unlooped.dense_coverage.checkpoint_count,
            unlooped.dense_coverage.checkpoints.len()
        );
        assert!(
            unlooped.dense_coverage.max_checkpoint_gap_cycles <= DENSE_MAX_GAP_CYCLES,
            "{context}: dense coverage max gap exceeds {DENSE_MAX_GAP_CYCLES}"
        );
        let primary_set: BTreeSet<u64> = unlooped.checkpoints.iter().map(|c| c.cycle).collect();
        assert!(!primary_set.contains(&0));
        assert!(primary_set.iter().all(|&cycle| cycle >= 4));
        for op in &v1_input.operations {
            if op.cycle() >= 4 {
                assert!(
                    primary_set.contains(&op.cycle()),
                    "{context}: missing primary checkpoint for operation cycle {}",
                    op.cycle()
                );
            }
        }
        for observation in &v1_input.fixture_observations {
            if observation.cross_model_full_state_checkpoint {
                assert!(observation.cycle >= 4);
                assert!(
                    primary_set.contains(&observation.cycle),
                    "{context}: missing primary checkpoint for observation `{}`",
                    observation.label
                );
            }
        }
        for &cycle in &v1_input.frame_timer_coincidence_cycles {
            assert!(
                primary_set.contains(&cycle),
                "{context}: missing primary checkpoint at frame-timer coincidence cycle {cycle}"
            );
        }
        assert!(primary_set.contains(&v1_input.declared_end_cycle));
        let dense_set: BTreeSet<u64> = unlooped
            .dense_coverage
            .checkpoints
            .iter()
            .map(|c| c.cycle)
            .collect();
        assert!(dense_set.iter().all(|&cycle| cycle >= 4));
        assert!(dense_set.contains(&v1_input.declared_end_cycle));
        for op in &v1_input.operations {
            if op.cycle() >= 4 {
                assert!(dense_set.contains(&op.cycle()));
            }
        }
        for observation in &v1_input.fixture_observations {
            if observation.cycle >= 4 {
                assert!(dense_set.contains(&observation.cycle));
            }
        }
        for &cycle in &v1_input.frame_timer_coincidence_cycles {
            assert!(dense_set.contains(&cycle));
        }
        let v1_input_dmc_bytes = decode_hex(&v1_input.dmc_image.bytes_hex, "v1 dmc image");
        let v1_input_dmc_start = u32::from(v1_input.dmc_image.base_address);
        let v1_input_dmc_end = v1_input_dmc_start + v1_input_dmc_bytes.len() as u32;
        for completion in &unlooped.fetch_completions {
            assert!(completion.accepted);
            let addr = u32::from(completion.address);
            let found = if addr >= v1_input_dmc_start && addr < v1_input_dmc_end {
                Some(v1_input_dmc_bytes[(addr - v1_input_dmc_start) as usize])
            } else {
                None
            };
            let byte = found.unwrap_or_else(|| {
                panic!(
                    "{context}: fetch address ${:04X} outside declared DMC memory",
                    completion.address
                )
            });
            assert_eq!(byte, completion.byte);
        }
        let v1_schedule = scheduled_operations(
            &v1_input.operations,
            false,
            None,
            v1_input.declared_end_cycle,
        );
        let windows = pending_4017_windows(&v1_schedule);
        ensure_no_pending_guard(
            &v1_schedule,
            &windows,
            primary_set
                .iter()
                .copied()
                .chain(dense_set.iter().copied())
                .chain(std::iter::once(v1_input.declared_end_cycle)),
            &format!("{context} primary/dense"),
        );
        for observation in &v1_input.fixture_observations {
            if observation.cross_model_full_state_checkpoint {
                assert!(!cycle_in_window(observation.cycle, &windows));
            }
        }
        for &cycle in &v1_input.frame_timer_coincidence_cycles {
            assert!(!cycle_in_window(cycle, &windows));
        }
    }
    // Pending-window fail-closed guard over compiled input operations and
    // expected checkpoint/final-state cycles.
    for (case_input, case_expected) in input.cases.iter().zip(expected.cases.iter()) {
        let duration = case_input.compiler.duration_cycles;
        let unlooped = scheduled_operations(&case_input.operations, false, None, duration);
        let unlooped_windows = pending_4017_windows(&unlooped);
        ensure_no_pending_guard(
            &unlooped,
            &unlooped_windows,
            std::iter::once(case_expected.unlooped.final_state.cycle)
                .chain(case_expected.unlooped.checkpoints.iter().map(|c| c.cycle))
                .chain(
                    case_expected
                        .unlooped
                        .dense_coverage
                        .checkpoints
                        .iter()
                        .map(|c| c.cycle),
                ),
            &format!("case `{}` unlooped", case_input.case_id),
        );
        let looped = scheduled_operations(
            &case_input.operations,
            true,
            Some(case_input.compiler.loop_range),
            duration,
        );
        let looped_windows = pending_4017_windows(&looped);
        ensure_no_pending_guard(
            &looped,
            &looped_windows,
            case_expected.looped.checkpoints.iter().map(|c| c.cycle),
            &format!("case `{}` looped", case_input.case_id),
        );
    }
    assert_eq!(
        expected.results_sha256,
        json_sha256(&ResultsDigestPayload {
            cases: &expected.cases,
            v1_cases: &expected.v1_cases,
            per_frame_mixer: &expected.per_frame_mixer,
            host_audio_pcm: &expected.host_audio_pcm,
        }),
        "results_sha256 mismatch"
    );
}

fn ensure_no_pending_guard(
    scheduled: &[ScheduledOp],
    windows: &[(u64, u64)],
    extra_cycles: impl Iterator<Item = u64>,
    context: &str,
) {
    if windows.is_empty() {
        return;
    }
    for op in scheduled {
        if matches!(op.kind, ScheduledOpKind::Read { .. }) && cycle_in_window(op.cycle, windows) {
            panic!(
                "{context}: status read at cycle {} inside $4017 pending window",
                op.cycle
            );
        }
    }
    for cycle in extra_cycles {
        if cycle_in_window(cycle, windows) {
            panic!("{context}: checkpoint/final-state cycle {cycle} inside $4017 pending window");
        }
    }
}

fn run_digital_case(
    case_input: &InputCase,
    compiled: &nes_engine::CompiledSong,
    case_expected: &CaseReference,
) {
    let region = region_from_name(&case_input.region);
    let dmc_bytes = decode_hex(&case_input.dmc_memory.bytes_hex, "fixed dmc memory");
    let (memory, invalid_reads) = FixedMemory::new(case_input.dmc_memory.base_address, &dmc_bytes);
    let (observer, fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(region, memory, observer);
    let initial_state = apu.digital_state();
    let context = format!("case={} unlooped", case_input.case_id);

    // Reset comparisons.
    assert_eq!(
        peek_status_4015(&initial_state, 0),
        case_expected.reset_status_peek,
        "{context}: reset status peek"
    );
    assert_exact_eq(
        &context,
        "reset_outputs",
        &case_expected.reset_outputs,
        &outputs_from_state(&initial_state),
    );
    assert_exact_eq(
        &context,
        "reset_state",
        &case_expected.reset_state,
        &snapshot_from_state(&initial_state),
    );

    let sparse_by_cycle: BTreeMap<u64, &CheckpointEvent> = case_expected
        .unlooped
        .checkpoints
        .iter()
        .map(|cp| (cp.cycle, cp))
        .collect();
    let dense_by_cycle: BTreeMap<u64, &DenseCheckpointEvent> = case_expected
        .unlooped
        .dense_coverage
        .checkpoints
        .iter()
        .map(|cp| (cp.cycle, cp))
        .collect();
    let ops_by_cycle: BTreeMap<u64, Vec<&InputOperation>> = {
        let mut map: BTreeMap<u64, Vec<&InputOperation>> = BTreeMap::new();
        for op in &case_input.operations {
            map.entry(op.cycle()).or_default().push(op);
        }
        map
    };
    let mut target_cycles: BTreeSet<u64> = BTreeSet::new();
    target_cycles.extend(sparse_by_cycle.keys().copied());
    target_cycles.extend(dense_by_cycle.keys().copied());
    target_cycles.extend(ops_by_cycle.keys().copied());
    target_cycles.insert(case_input.compiler.duration_cycles);

    let mut sparse_checked = 0usize;
    let mut dense_checked = 0usize;
    for cycle in target_cycles {
        apu.advance_to(cycle)
            .unwrap_or_else(|e| panic!("{context}: advance_to({cycle}) failed: {e}"));
        if let Some(ops) = ops_by_cycle.get(&cycle) {
            for op in ops {
                match op {
                    InputOperation::Write { address, value, .. } => {
                        apu.write_register(cycle, *address, *value).unwrap_or_else(|e| {
                            panic!(
                                "{context}: write_register cycle {cycle} ${address:04X}={value}: {e}"
                            )
                        });
                    }
                    InputOperation::Read {
                        address, open_bus, ..
                    } => {
                        let _ = apu
                            .read_register(cycle, *address, *open_bus)
                            .unwrap_or_else(|e| {
                                panic!("{context}: read_register cycle {cycle}: {e}")
                            });
                    }
                }
            }
        }
        let state = apu.digital_state();
        if let Some(expected_cp) = sparse_by_cycle.get(&cycle) {
            let status = peek_status_4015(&state, 0);
            assert_eq!(
                status, expected_cp.status_peek,
                "{context}: sparse checkpoint cycle {cycle} status_peek expected={} observed={}",
                expected_cp.status_peek, status
            );
            let observed_state = snapshot_from_state(&state);
            let diffs = collect_state_diffs(&expected_cp.state, &observed_state);
            assert!(
                diffs.is_empty(),
                "{context}: sparse checkpoint cycle {} label {} state mismatch:\n{}",
                cycle,
                expected_cp.label,
                diffs.join("\n")
            );
            sparse_checked += 1;
        }
        if let Some(expected_cp) = dense_by_cycle.get(&cycle) {
            let status = peek_status_4015(&state, 0);
            assert_eq!(
                status, expected_cp.status_peek,
                "{context}: dense checkpoint cycle {cycle} status_peek expected={} observed={}",
                expected_cp.status_peek, status
            );
            assert_exact_eq(
                &format!(
                    "{context}: dense checkpoint cycle {cycle} label {}",
                    expected_cp.label
                ),
                "outputs",
                &expected_cp.outputs,
                &outputs_from_state(&state),
            );
            dense_checked += 1;
        }
    }
    assert_eq!(
        sparse_checked,
        case_expected.unlooped.checkpoints.len(),
        "{context}: not all sparse checkpoints checked"
    );
    assert_eq!(
        dense_checked,
        case_expected.unlooped.dense_coverage.checkpoints.len(),
        "{context}: not all dense checkpoints checked"
    );
    assert_eq!(
        apu.digital_state().cpu_cycle,
        case_input.compiler.duration_cycles,
        "{context}: final cycle mismatch"
    );
    assert!(
        invalid_reads.borrow().is_empty(),
        "{context}: production DMC memory observed invalid reads {:?}",
        invalid_reads.borrow()
    );
    let fetches_observed = fetches.borrow().clone();
    assert_eq!(
        fetches_observed.len(),
        case_expected.unlooped.fetch_completions.len(),
        "{context}: DMC fetch completion count expected={} observed={}",
        case_expected.unlooped.fetch_completions.len(),
        fetches_observed.len()
    );
    for (index, (expected_fetch, observed_fetch)) in case_expected
        .unlooped
        .fetch_completions
        .iter()
        .zip(fetches_observed.iter())
        .enumerate()
    {
        assert_eq!(
            observed_fetch.cpu_cycle, expected_fetch.cycle,
            "{context}: fetch {index} cycle expected={} observed={}",
            expected_fetch.cycle, observed_fetch.cpu_cycle
        );
        assert_eq!(
            observed_fetch.address, expected_fetch.address,
            "{context}: fetch {index} address expected=${:04X} observed=${:04X}",
            expected_fetch.address, observed_fetch.address
        );
    }
    let final_state = apu.digital_state();
    assert_eq!(
        final_state.cpu_cycle, case_expected.unlooped.final_state.cycle,
        "{context}: final_state cycle"
    );
    assert_eq!(
        peek_status_4015(&final_state, 0),
        case_expected.unlooped.final_state.status_peek,
        "{context}: final_state status_peek"
    );
    assert_exact_eq(
        &context,
        "final_state.outputs",
        &case_expected.unlooped.final_state.outputs,
        &outputs_from_state(&final_state),
    );
    assert_exact_eq(
        &context,
        "final_state.state",
        &case_expected.unlooped.final_state.state,
        &snapshot_from_state(&final_state),
    );

    // Assert every channel is dynamically exercised somewhere across checkpoints.
    let dense_checkpoints = &case_expected.unlooped.dense_coverage.checkpoints;
    assert!(!dense_checkpoints.is_empty());
    for (channel_name, getter) in [
        (
            "pulse1",
            (|o: &OutputsSnapshot| o.pulse1) as fn(&OutputsSnapshot) -> u8,
        ),
        ("pulse2", |o: &OutputsSnapshot| o.pulse2),
        ("triangle", |o: &OutputsSnapshot| o.triangle),
        ("noise", |o: &OutputsSnapshot| o.noise),
        ("dmc", |o: &OutputsSnapshot| o.dmc),
    ] {
        let values: Vec<u8> = dense_checkpoints
            .iter()
            .map(|cp| getter(&cp.outputs))
            .collect();
        let distinct: BTreeSet<u8> = values.iter().copied().collect();
        let transitions = values.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(
            distinct.len() >= 2 && values.iter().any(|&v| v != 0) && transitions > 0,
            "{context}: channel {channel_name} lacks nonzero output transitions across dense checkpoints (distinct={distinct:?}, transitions={transitions})"
        );
    }

    // Looped checkpoints through production TimelineContext ReplayFromStart.
    let loop_context = format!("case={} looped", case_input.case_id);
    for expected_cp in &case_expected.looped.checkpoints {
        let mut ctx = TimelineContext::with_rendering_mode(
            compiled.timeline().clone(),
            44_100,
            true,
            RenderingMode::Trace,
        );
        ctx.seek_with_policy(expected_cp.cycle, SeekPolicy::ReplayFromStart);
        let state = ctx.digital_state();
        let status = peek_status_4015(&state, 0);
        assert_eq!(
            status, expected_cp.status_peek,
            "{loop_context}: checkpoint cycle {} label {} status_peek expected={} observed={}",
            expected_cp.cycle, expected_cp.label, expected_cp.status_peek, status
        );
        let observed_state = snapshot_from_state(&state);
        let diffs = collect_state_diffs(&expected_cp.state, &observed_state);
        assert!(
            diffs.is_empty(),
            "{loop_context}: checkpoint cycle {} label {} state mismatch:\n{}",
            expected_cp.cycle,
            expected_cp.label,
            diffs.join("\n")
        );
    }
}

// ---------------------------------------------------------------------------
// COMP-1 unchanged v1 fixture production timeline / audit / comparator
// ---------------------------------------------------------------------------

fn build_v1_timeline(case_input: &ManualV1Case) -> Timeline {
    let region = region_from_name(&case_input.region);
    let dmc_bytes = decode_hex(&case_input.dmc_image.bytes_hex, "v1 input DMC image");
    let mut builder = Timeline::builder(region);
    builder.dmc_memory(case_input.dmc_image.base_address, dmc_bytes);
    for op in &case_input.operations {
        match op {
            InputOperation::Write {
                cycle,
                address,
                value,
            } => {
                builder.write(*cycle, *address, *value);
            }
            InputOperation::Read {
                cycle, open_bus, ..
            } => {
                builder.read_status(*cycle, *open_bus);
            }
        }
    }
    let timeline = builder.build().expect("build v1 production timeline");
    assert_eq!(timeline.region(), region);
    assert_eq!(timeline.loop_range(), None);
    assert_eq!(timeline.operations().len(), 110);
    assert_eq!(timeline.operations().len(), case_input.operations.len());
    for (index, (actual, expected)) in timeline
        .operations()
        .iter()
        .zip(case_input.operations.iter())
        .enumerate()
    {
        assert_eq!(
            actual.cpu_cycle,
            expected.cycle(),
            "v1 timeline op {index} cycle/order mismatch"
        );
        match (&actual.kind, expected) {
            (
                ApuOperationKind::Write { address, value },
                InputOperation::Write {
                    address: expected_address,
                    value: expected_value,
                    ..
                },
            ) => {
                assert_eq!(address, expected_address, "v1 timeline op {index} address");
                assert_eq!(value, expected_value, "v1 timeline op {index} value");
            }
            (
                ApuOperationKind::ReadStatus { open_bus },
                InputOperation::Read {
                    open_bus: expected_open_bus,
                    ..
                },
            ) => {
                assert_eq!(
                    open_bus, expected_open_bus,
                    "v1 timeline op {index} open_bus"
                );
            }
            _ => panic!("v1 timeline op {index} kind mismatch"),
        }
    }
    let dmc = timeline
        .dmc_memory()
        .expect("v1 timeline must retain DMC image");
    assert_eq!(dmc.base_address, 0xC000);
    assert_eq!(
        dmc.bytes.as_ref(),
        decode_hex(&case_input.dmc_image.bytes_hex, "v1 dmc").as_slice()
    );
    timeline
}

fn audit_v1_dmc_4011(case_input: &ManualV1Case, emitted: &Dmc4011Audit) -> Dmc4011Audit {
    let region = region_from_name(&case_input.region);
    let reset_timer = if region == Region::Ntsc {
        213u16
    } else {
        198u16
    };
    let mut timer = reset_timer;
    let mut rate_index = 0u8;
    let mut clock_count = 0usize;
    let mut writes = Vec::new();
    let mut collisions = Vec::new();
    let mut op_index = 0usize;
    for cycle in 0..=case_input.declared_end_cycle {
        let mut clocked = false;
        if cycle >= 2 && cycle % 2 == 0 {
            if timer == 0 {
                clock_count += 1;
                clocked = true;
                let rate = dmc_rate_cpu_cycles(region, rate_index).expect("valid DMC rate index");
                timer = rate / 2 - 1;
            } else {
                timer -= 1;
            }
        }
        while op_index < case_input.operations.len()
            && case_input.operations[op_index].cycle() == cycle
        {
            if let InputOperation::Write { address, value, .. } = &case_input.operations[op_index] {
                if *address == 0x4010 {
                    rate_index = value & 0x0F;
                } else if *address == 0x4011 {
                    writes.push(cycle);
                    if clocked {
                        collisions.push(cycle);
                    }
                }
            }
            op_index += 1;
        }
    }
    assert_eq!(
        op_index,
        case_input.operations.len(),
        "v1 DMC audit did not consume every operation"
    );
    assert_eq!(clock_count, emitted.dmc_clock_count);
    assert_eq!(writes, emitted.dmc_4011_write_cycles);
    assert_eq!(collisions, emitted.dmc_4011_collisions);
    assert!(
        collisions.is_empty(),
        "v1 $4011/DMC-clock collision detected"
    );
    Dmc4011Audit {
        dmc_clock_count: clock_count,
        dmc_4011_write_cycles: writes,
        dmc_4011_collisions: collisions,
    }
}

fn audit_v1_frame_timer_collisions(case_input: &ManualV1Case) -> (usize, Vec<u64>) {
    let region = region_from_name(&case_input.region);
    let horizon = case_input.declared_end_cycle;
    let scheduled = scheduled_operations(&case_input.operations, false, None, horizon);
    let mut frame_base = 0u64;
    let mut mode = HwFrameMode::FourStep;
    for op in &scheduled {
        if let ScheduledOpKind::Write { address, value } = op.kind
            && address == 0x4017
        {
            let delay = if op.cycle % 2 == 0 { 4 } else { 3 };
            frame_base = op.cycle + delay;
            mode = if value & 0x80 != 0 {
                HwFrameMode::FiveStep
            } else {
                HwFrameMode::FourStep
            };
        }
    }
    let sequence = frame_sequence(region, mode);
    let mut frame_clock_events: Vec<(u64, FrameCounterEvent)> = Vec::new();
    let mut base = frame_base;
    loop {
        let mut progressed = false;
        for event in sequence {
            let cycle = base + event.offset;
            if cycle > horizon {
                continue;
            }
            if event.quarter || event.half {
                frame_clock_events.push((cycle, *event));
            }
            if event.wrap {
                base = cycle;
                progressed = true;
            }
        }
        if !progressed || base + sequence[0].offset > horizon {
            break;
        }
    }
    let dmc_bytes = decode_hex(&case_input.dmc_image.bytes_hex, "v1 audit dmc");
    let (memory, invalid_reads) = FixedMemory::new(case_input.dmc_image.base_address, &dmc_bytes);
    let (observer, _fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(region, memory, observer);
    let mut op_index = 0usize;
    let mut collisions = Vec::new();
    for (cycle, _event) in &frame_clock_events {
        let inspect_cycle = cycle.saturating_sub(1);
        advance_and_apply_to(&mut apu, &scheduled, &mut op_index, inspect_cycle);
        let before = apu.digital_state();
        let is_get_cycle = cycle % 2 == 0;
        let pulse_expiry =
            is_get_cycle && (before.pulse1.timer_counter == 0 || before.pulse2.timer_counter == 0);
        let triangle_expiry = before.triangle.timer_counter == 0;
        let noise_expiry = before.noise.timer_counter <= 1;
        let dmc_expiry = is_get_cycle && before.dmc.timer_counter <= 2;
        if pulse_expiry || triangle_expiry || noise_expiry || dmc_expiry {
            println!(
                "V1_FRAME_TIMER_COINCIDENCE case={} cycle={} pulse={} triangle={} noise={} dmc={}",
                case_input.case_id, cycle, pulse_expiry, triangle_expiry, noise_expiry, dmc_expiry
            );
            collisions.push(*cycle);
        }
        advance_and_apply_to(&mut apu, &scheduled, &mut op_index, *cycle);
    }
    assert!(
        invalid_reads.borrow().is_empty(),
        "v1 frame-timer collision audit saw invalid DMC reads"
    );
    collisions.sort_unstable();
    collisions.dedup();
    (frame_clock_events.len(), collisions)
}

fn run_digital_v1_case(case_input: &ManualV1Case, case_expected: &V1CaseReference) {
    let region = region_from_name(&case_input.region);
    let dmc_bytes = decode_hex(&case_input.dmc_image.bytes_hex, "v1 fixed dmc memory");
    let (memory, invalid_reads) = FixedMemory::new(case_input.dmc_image.base_address, &dmc_bytes);
    let (observer, fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(region, memory, observer);
    let initial_state = apu.digital_state();
    let context = format!("v1 case={}", case_input.case_id);
    assert_eq!(
        peek_status_4015(&initial_state, 0),
        case_expected.reset_status_peek,
        "{context}: reset status peek"
    );
    assert_exact_eq(
        &context,
        "reset_outputs",
        &case_expected.reset_outputs,
        &outputs_from_state(&initial_state),
    );
    assert_exact_eq(
        &context,
        "reset_state",
        &case_expected.reset_state,
        &snapshot_from_state(&initial_state),
    );
    let sparse_by_cycle: BTreeMap<u64, &CheckpointEvent> = case_expected
        .unlooped
        .checkpoints
        .iter()
        .map(|cp| (cp.cycle, cp))
        .collect();
    let dense_by_cycle: BTreeMap<u64, &DenseCheckpointEvent> = case_expected
        .unlooped
        .dense_coverage
        .checkpoints
        .iter()
        .map(|cp| (cp.cycle, cp))
        .collect();
    let ops_by_cycle: BTreeMap<u64, Vec<&InputOperation>> = {
        let mut map: BTreeMap<u64, Vec<&InputOperation>> = BTreeMap::new();
        for op in &case_input.operations {
            map.entry(op.cycle()).or_default().push(op);
        }
        map
    };
    let mut target_cycles: BTreeSet<u64> = BTreeSet::new();
    target_cycles.extend(sparse_by_cycle.keys().copied());
    target_cycles.extend(dense_by_cycle.keys().copied());
    target_cycles.extend(ops_by_cycle.keys().copied());
    target_cycles.insert(case_input.declared_end_cycle);
    let mut sparse_checked = 0usize;
    let mut dense_checked = 0usize;
    let mut observed_status_reads = Vec::new();
    for cycle in target_cycles {
        apu.advance_to(cycle)
            .unwrap_or_else(|e| panic!("{context}: advance_to({cycle}) failed: {e}"));
        if let Some(ops) = ops_by_cycle.get(&cycle) {
            for op in ops {
                match op {
                    InputOperation::Write { address, value, .. } => {
                        apu.write_register(cycle, *address, *value)
                            .unwrap_or_else(|e| {
                                panic!(
                                    "{context}: write_register cycle {cycle} ${address:04X}={value}: {e}"
                                )
                            });
                    }
                    InputOperation::Read {
                        address,
                        open_bus,
                        label,
                        ..
                    } => {
                        let value = apu
                            .read_register(cycle, *address, *open_bus)
                            .unwrap_or_else(|e| {
                                panic!("{context}: read_register cycle {cycle}: {e}")
                            });
                        observed_status_reads.push(StatusReadEvent {
                            cycle,
                            label: label.clone(),
                            address: *address,
                            open_bus: *open_bus,
                            value,
                        });
                    }
                }
            }
        }
        let state = apu.digital_state();
        if let Some(expected_cp) = sparse_by_cycle.get(&cycle) {
            let status = peek_status_4015(&state, 0);
            assert_eq!(
                status, expected_cp.status_peek,
                "{context}: primary checkpoint cycle {cycle} status_peek expected={} observed={}",
                expected_cp.status_peek, status
            );
            let observed_state = snapshot_from_state(&state);
            let diffs = collect_state_diffs(&expected_cp.state, &observed_state);
            assert!(
                diffs.is_empty(),
                "{context}: primary checkpoint cycle {} label {} state mismatch:\n{}",
                cycle,
                expected_cp.label,
                diffs.join("\n")
            );
            sparse_checked += 1;
        }
        if let Some(expected_cp) = dense_by_cycle.get(&cycle) {
            let status = peek_status_4015(&state, 0);
            assert_eq!(
                status, expected_cp.status_peek,
                "{context}: dense checkpoint cycle {cycle} status_peek expected={} observed={}",
                expected_cp.status_peek, status
            );
            assert_exact_eq(
                &format!(
                    "{context}: dense checkpoint cycle {cycle} label {}",
                    expected_cp.label
                ),
                "outputs",
                &expected_cp.outputs,
                &outputs_from_state(&state),
            );
            dense_checked += 1;
        }
    }
    assert_eq!(
        sparse_checked,
        case_expected.unlooped.checkpoints.len(),
        "{context}: not all primary checkpoints checked"
    );
    assert_eq!(
        dense_checked,
        case_expected.unlooped.dense_coverage.checkpoints.len(),
        "{context}: not all dense checkpoints checked"
    );
    assert_eq!(
        apu.digital_state().cpu_cycle,
        case_input.declared_end_cycle,
        "{context}: final cycle mismatch"
    );
    assert!(
        invalid_reads.borrow().is_empty(),
        "{context}: production DMC memory observed invalid reads {:?}",
        invalid_reads.borrow()
    );
    let fetches_observed = fetches.borrow().clone();
    assert_eq!(
        fetches_observed.len(),
        case_expected.unlooped.fetch_completions.len(),
        "{context}: DMC fetch completion count expected={} observed={}",
        case_expected.unlooped.fetch_completions.len(),
        fetches_observed.len()
    );
    for (index, (expected_fetch, observed_fetch)) in case_expected
        .unlooped
        .fetch_completions
        .iter()
        .zip(fetches_observed.iter())
        .enumerate()
    {
        assert_eq!(
            observed_fetch.cpu_cycle, expected_fetch.cycle,
            "{context}: fetch {index} cycle expected={} observed={}",
            expected_fetch.cycle, observed_fetch.cpu_cycle
        );
        assert_eq!(
            observed_fetch.address, expected_fetch.address,
            "{context}: fetch {index} address expected=${:04X} observed=${:04X}",
            expected_fetch.address, observed_fetch.address
        );
    }
    assert_exact_eq(
        &context,
        "status_reads",
        &case_expected.status_reads,
        &observed_status_reads,
    );
    for read in &observed_status_reads {
        println!(
            "V1_STATUS_READ case={} cycle={} label={} address=${:04X} open_bus=0x{:02X} value=0x{:02X}",
            case_input.case_id, read.cycle, read.label, read.address, read.open_bus, read.value
        );
    }
    assert!(
        observed_status_reads
            .iter()
            .any(|read| read.cycle == 2_500_000 && read.open_bus == 0x20),
        "{context}: cycle 2,500,000 open_bus 0x20 status read missing"
    );
    let final_state = apu.digital_state();
    assert_eq!(
        final_state.cpu_cycle, case_expected.unlooped.final_state.cycle,
        "{context}: final_state cycle"
    );
    assert_eq!(
        peek_status_4015(&final_state, 0),
        case_expected.unlooped.final_state.status_peek,
        "{context}: final_state status_peek"
    );
    assert_exact_eq(
        &context,
        "final_state.outputs",
        &case_expected.unlooped.final_state.outputs,
        &outputs_from_state(&final_state),
    );
    assert_exact_eq(
        &context,
        "final_state.state",
        &case_expected.unlooped.final_state.state,
        &snapshot_from_state(&final_state),
    );
    let dense_checkpoints = &case_expected.unlooped.dense_coverage.checkpoints;
    assert!(!dense_checkpoints.is_empty());
    for (channel_name, getter) in [
        (
            "pulse1",
            (|o: &OutputsSnapshot| o.pulse1) as fn(&OutputsSnapshot) -> u8,
        ),
        ("pulse2", |o: &OutputsSnapshot| o.pulse2),
        ("triangle", |o: &OutputsSnapshot| o.triangle),
        ("noise", |o: &OutputsSnapshot| o.noise),
        ("dmc", |o: &OutputsSnapshot| o.dmc),
    ] {
        let values: Vec<u8> = dense_checkpoints
            .iter()
            .map(|cp| getter(&cp.outputs))
            .collect();
        let distinct: BTreeSet<u8> = values.iter().copied().collect();
        let transitions = values.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(
            distinct.len() >= 2 && values.iter().any(|&v| v != 0) && transitions > 0,
            "{context}: channel {channel_name} lacks nonzero output transitions across dense checkpoints (distinct={distinct:?}, transitions={transitions})"
        );
    }
    let emitted_dmc_audit = &case_expected.collision_audit.unlooped;
    let recomputed_dmc_audit = audit_v1_dmc_4011(case_input, emitted_dmc_audit);
    println!(
        "V1_DMC_4011_AUDIT case={} clocks={} writes={:?} collisions={:?}",
        case_input.case_id,
        recomputed_dmc_audit.dmc_clock_count,
        recomputed_dmc_audit.dmc_4011_write_cycles,
        recomputed_dmc_audit.dmc_4011_collisions
    );
    let (frame_events, collisions) = audit_v1_frame_timer_collisions(case_input);
    assert_eq!(
        collisions, case_input.frame_timer_coincidence_cycles,
        "{context}: audited frame-timer coincidence cycles differ from declared input"
    );
    assert_eq!(
        collisions, case_expected.frame_timer_coincidence_cycles,
        "{context}: audited cycles differ from expected output"
    );
    for &cycle in &collisions {
        assert!(
            sparse_by_cycle.contains_key(&cycle),
            "{context}: collision cycle {cycle} lacks exact full-state checkpoint"
        );
    }
    println!(
        "V1_FRAME_TIMER_AUDIT case={} frame_clock_events={} coincidences={:?} exact_checkpoints_compared={}",
        case_input.case_id,
        frame_events,
        collisions,
        collisions
            .iter()
            .filter(|cycle| sparse_by_cycle.contains_key(cycle))
            .count()
    );
}

// ---------------------------------------------------------------------------
// Rational schedules (mirroring production)
// ---------------------------------------------------------------------------

fn cpu_clock(region: Region) -> (u64, u64) {
    match region {
        Region::Ntsc => (19_687_500, 11),
        Region::Pal => (53_203_425, 32),
    }
}

fn production_frame_count(region: Region, sample_rate: u32, horizon: u64) -> u64 {
    let (num, den) = cpu_clock(region);
    let denominator = u128::from(den) * u128::from(sample_rate);
    let numerator = u128::from(horizon) * denominator;
    let frames = numerator.div_ceil(u128::from(num)).max(1);
    u64::try_from(frames).expect("frame count fits u64")
}

fn cycle_target_for_frame(frames: u64, region: Region, sample_rate: u32) -> u64 {
    let (num, den) = cpu_clock(region);
    let denominator = u128::from(den) * u128::from(sample_rate);
    let target = u128::from(frames) * u128::from(num) / denominator;
    u64::try_from(target).expect("cycle target fits u64")
}

fn rendering_mode_from_name(mode: &str) -> RenderingMode {
    match mode {
        "trace" => RenderingMode::Trace,
        "band_limited_box4" => RenderingMode::BandLimitedBox4,
        other => panic!("unsupported rendering mode `{other}`"),
    }
}

// ---------------------------------------------------------------------------
// Per-frame combined mixer check (pinned 456 bound)
// ---------------------------------------------------------------------------

fn compare_per_frame_mixer(
    input: &InputFixture,
    expected: &ExpectedOutput,
    compiled_cases: &[CompiledCase],
    v1_timelines: &[Timeline],
) {
    let mut checked = 0usize;
    let mut max_delta = 0i32;
    let mut total_frames = 0usize;
    for result in &expected.per_frame_mixer.results {
        let (region, horizon, timeline, expected_frames, is_v1) = if let Some(case_index) =
            input.cases.iter().position(|c| c.case_id == result.case_id)
        {
            let case_input = &input.cases[case_index];
            let region = region_from_name(&case_input.region);
            let horizon = case_input.compiler.duration_cycles;
            let frames = production_frame_count(region, result.sample_rate_hz, horizon);
            (
                region,
                horizon,
                compiled_cases[case_index].compiled.timeline(),
                frames,
                false,
            )
        } else if let Some(v1_index) = input
            .v1_cases
            .iter()
            .position(|c| c.case_id == result.case_id)
        {
            let case_input = &input.v1_cases[v1_index];
            let region = region_from_name(&case_input.region);
            let horizon = case_input.declared_end_cycle;
            let frames = production_frame_count(region, result.sample_rate_hz, horizon);
            if result.sample_rate_hz == case_input.render_window.sample_rate_hz {
                assert_eq!(
                    frames, case_input.render_window.frames,
                    "v1 case `{}` production frame count must match fixture render window",
                    case_input.case_id
                );
            }
            (region, horizon, &v1_timelines[v1_index], frames, true)
        } else {
            panic!(
                "per-frame result references unknown case `{}`",
                result.case_id
            );
        };
        let case_region = if is_v1 {
            input
                .v1_cases
                .iter()
                .find(|c| c.case_id == result.case_id)
                .unwrap()
                .region
                .as_str()
        } else {
            input
                .cases
                .iter()
                .find(|c| c.case_id == result.case_id)
                .unwrap()
                .region
                .as_str()
        };
        assert_eq!(result.region, case_region);
        assert_eq!(result.horizon_cycles, horizon);
        let expected_target =
            cycle_target_for_frame(expected_frames, region, result.sample_rate_hz);
        assert_eq!(
            result.frames, expected_frames,
            "per-frame frame count mismatch"
        );
        assert_eq!(
            result.final_target_cycle, expected_target,
            "per-frame final target mismatch"
        );
        assert_eq!(result.operation_horizon_cycles, expected_target);
        let reference_pcm = decode_pcm_le_hex(
            &result.pcm_le_hex,
            &format!(
                "per-frame case={} loop={} mode={}",
                result.case_id, result.loop_mode, result.mode
            ),
        );
        assert_eq!(reference_pcm.len() as u64, expected_frames);
        assert_eq!(
            result.pcm_sha256,
            sha256_hex(&pcm_le_bytes(&reference_pcm)),
            "per-frame pcm hash mismatch"
        );
        let loop_enabled = match result.loop_mode.as_str() {
            "unlooped" => false,
            "looped" => true,
            other => panic!("unsupported per-frame loop_mode `{other}`"),
        };
        if is_v1 {
            assert!(
                !loop_enabled,
                "v1 case `{}` per-frame arrays are unlooped only",
                result.case_id
            );
        }
        let rendering_mode = rendering_mode_from_name(&result.mode);
        let rendered = render_offline(
            timeline,
            &RenderRequest {
                sample_rate: result.sample_rate_hz,
                start_cycle: 0,
                frames: expected_frames,
                loop_enabled,
                rendering_mode,
            },
        )
        .unwrap_or_else(|e| {
            panic!(
                "render_offline failed for case={} loop={} mode={} rate={}: {e}",
                result.case_id, result.loop_mode, result.mode, result.sample_rate_hz
            )
        });
        assert_eq!(rendered.pcm.len() as u64, expected_frames);
        assert_eq!(
            rendered.trace_hash,
            timeline.content_hash(),
            "per-frame trace hash mismatch"
        );
        let mut array_max = 0i32;
        let mut sum_abs = 0u128;
        let mut sum_sq = 0u128;
        let mut count_over_bound = 0usize;
        let mut first_diff: Option<(usize, i16, i16, i32)> = None;
        for (frame, (observed, reference)) in
            rendered.pcm.iter().zip(reference_pcm.iter()).enumerate()
        {
            let delta = (i32::from(*observed) - i32::from(*reference)).abs();
            array_max = array_max.max(delta);
            max_delta = max_delta.max(delta);
            sum_abs += u128::from(delta as u32);
            sum_sq += u128::from((delta as u64) * (delta as u64));
            if delta > C2_D4_MIXER_BOUND {
                count_over_bound += 1;
                if first_diff.is_none() {
                    first_diff = Some((frame, *observed, *reference, delta));
                }
            }
        }
        let frame_count = rendered.pcm.len() as u128;
        let mean_abs = sum_abs as f64 / frame_count as f64;
        let rms = ((sum_sq as f64) / frame_count as f64).sqrt();
        println!(
            "PER_FRAME case={} loop={} mode={} rate={} frames={} max_abs_delta={} mean_abs_delta={:.6} rms_abs_delta={:.6} count_over_bound={} bound={}",
            result.case_id,
            result.loop_mode,
            result.mode,
            result.sample_rate_hz,
            expected_frames,
            array_max,
            mean_abs,
            rms,
            count_over_bound,
            C2_D4_MIXER_BOUND
        );
        assert_eq!(
            count_over_bound,
            0,
            "per-frame combined mixer bound exceeded: case={} loop={} mode={} rate={} count_over_bound={} first_diff={:?} bound={}",
            result.case_id,
            result.loop_mode,
            result.mode,
            result.sample_rate_hz,
            count_over_bound,
            first_diff,
            C2_D4_MIXER_BOUND
        );
        total_frames += rendered.pcm.len();
        checked += 1;
    }
    let compiled_loop_count = match (
        input.reference_config.per_frame_mixer.include_unlooped,
        input.reference_config.per_frame_mixer.include_looped,
    ) {
        (true, true) => 2,
        (true, false) | (false, true) => 1,
        (false, false) => 0,
    };
    let mode_count = input.reference_config.per_frame_mixer.modes.len();
    let expected_count =
        input.cases.len() * compiled_loop_count * mode_count + input.v1_cases.len() * mode_count;
    assert_eq!(
        checked, expected_count,
        "per-frame comparison count mismatch"
    );
    println!(
        "PER_FRAME_SUMMARY results={} frames={} max_abs_delta={} bound={}",
        checked, total_frames, max_delta, C2_D4_MIXER_BOUND
    );
}

// ---------------------------------------------------------------------------
// Host-audio different-renderer metrics and negative controls
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct HostMetrics {
    best_lag: i64,
    waveform_correlation: f64,
    rms_envelope_correlation: f64,
    spectral_band_cosine: f64,
    max_spectral_band_fraction_delta: f64,
    rms_relative_error: f64,
    peak_relative_error: f64,
    compared_frames: usize,
}

impl HostMetrics {
    fn passes_with_envelope_threshold(&self, min_envelope: f64) -> bool {
        self.best_lag.abs() <= HOST_MAX_ABS_BEST_LAG_FRAMES
            && self.waveform_correlation >= HOST_MIN_WAVEFORM_CORRELATION
            && self.rms_envelope_correlation >= min_envelope
            && self.spectral_band_cosine >= HOST_MIN_SPECTRAL_BAND_COSINE
            && self.max_spectral_band_fraction_delta <= HOST_MAX_SPECTRAL_BAND_FRACTION_DELTA
            && self.rms_relative_error <= HOST_MAX_RMS_RELATIVE_ERROR
            && self.peak_relative_error <= HOST_MAX_PEAK_RELATIVE_ERROR
    }
}

fn pearson_f64(x: &[f64], y: &[f64]) -> f64 {
    assert_eq!(x.len(), y.len());
    if x.len() < 2 {
        return 0.0;
    }
    let n = x.len() as f64;
    let mean_x = x.iter().sum::<f64>() / n;
    let mean_y = y.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_x = 0.0;
    let mut var_y = 0.0;
    for (a, b) in x.iter().zip(y.iter()) {
        let dx = a - mean_x;
        let dy = b - mean_y;
        cov += dx * dy;
        var_x += dx * dx;
        var_y += dy * dy;
    }
    if var_x <= f64::EPSILON || var_y <= f64::EPSILON {
        0.0
    } else {
        cov / (var_x.sqrt() * var_y.sqrt())
    }
}

fn fft_radix2(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    assert_eq!(n, im.len());
    assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let sign = if inverse { 1.0 } else { -1.0 };
        let angle = sign * 2.0 * std::f64::consts::PI / len as f64;
        let w_len_re = angle.cos();
        let w_len_im = angle.sin();
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for k in 0..len / 2 {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + len / 2] * w_re - im[start + k + len / 2] * w_im;
                let v_im = re[start + k + len / 2] * w_im + im[start + k + len / 2] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + len / 2] = u_re - v_re;
                im[start + k + len / 2] = u_im - v_im;
                let next_re = w_re * w_len_re - w_im * w_len_im;
                let next_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_re;
                w_im = next_im;
            }
        }
        len <<= 1;
    }
    if inverse {
        let scale = 1.0 / n as f64;
        for value in re.iter_mut() {
            *value *= scale;
        }
        for value in im.iter_mut() {
            *value *= scale;
        }
    }
}

/// Shared documented analysis band-pass (zero-phase FFT brickwall) applied to
/// both production and reference signals so the different-renderer waveform
/// metrics compare a common mid-band where both renderers are expected to
/// preserve the same musical signal; the filters' high-frequency differences
/// remain visible in the raw spectral-band metric and are documented.
fn analysis_bandpass(samples: &[i16], sample_rate: u32) -> Vec<f64> {
    let n = samples.len();
    let mut size = 1usize;
    while size < n {
        size *= 2;
    }
    let mut re = vec![0.0f64; size];
    let mut im = vec![0.0f64; size];
    for (index, sample) in samples.iter().enumerate() {
        re[index] = f64::from(*sample);
    }
    fft_radix2(&mut re, &mut im, false);
    for bin in 0..size {
        let mut hz = bin as f64 * f64::from(sample_rate) / size as f64;
        if hz > f64::from(sample_rate) / 2.0 {
            hz = f64::from(sample_rate) - hz;
        }
        if hz < HOST_ANALYSIS_BAND_LOW_HZ || hz > HOST_ANALYSIS_BAND_HIGH_HZ {
            re[bin] = 0.0;
            im[bin] = 0.0;
        }
    }
    fft_radix2(&mut re, &mut im, true);
    re.truncate(n);
    re
}

fn spectral_band_fractions(samples: &[f64], sample_rate: u32) -> Vec<f64> {
    let band_edges_hz = [
        HOST_ANALYSIS_BAND_LOW_HZ,
        600.0,
        850.0,
        1150.0,
        1500.0,
        1900.0,
        HOST_ANALYSIS_BAND_HIGH_HZ,
    ];
    let bands = band_edges_hz.len() - 1;
    let mut n = 1usize;
    while n * 2 <= samples.len().min(65_536) {
        n *= 2;
    }
    if n < 1024 {
        return vec![0.0; bands];
    }
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    let denom = (n - 1).max(1) as f64;
    for (index, sample) in samples.iter().take(n).enumerate() {
        let window = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * index as f64 / denom).cos();
        re[index] = *sample * window;
    }
    fft_radix2(&mut re, &mut im, false);
    let bin_hz = f64::from(sample_rate) / n as f64;
    let mut energies = vec![0.0f64; bands];
    for bin in 1..=n / 2 {
        let hz = bin as f64 * bin_hz;
        let power = re[bin] * re[bin] + im[bin] * im[bin];
        for band in 0..bands {
            if hz >= band_edges_hz[band] && hz < band_edges_hz[band + 1] {
                energies[band] += power;
                break;
            }
        }
    }
    let total: f64 = energies.iter().sum();
    if total <= f64::EPSILON {
        return vec![0.0; bands];
    }
    energies.into_iter().map(|value| value / total).collect()
}

fn compute_host_metrics(production: &[i16], reference: &[i16], sample_rate: u32) -> HostMetrics {
    let compared_available = production.len().min(reference.len());
    let required = HOST_WARMUP_FRAMES
        + HOST_ANALYSIS_FRAMES
        + HOST_ANALYSIS_EDGE_MARGIN
        + HOST_MAX_LAG_FRAMES as usize;
    assert!(
        compared_available >= required,
        "host PCM stream too short for documented analysis: {compared_available} < required {required}"
    );
    let seg_len = HOST_WARMUP_FRAMES + HOST_ANALYSIS_FRAMES + HOST_ANALYSIS_EDGE_MARGIN;
    let prod_seg = analysis_bandpass(&production[..seg_len], sample_rate);
    let ref_seg = analysis_bandpass(&reference[..seg_len], sample_rate);
    let seg_start = HOST_WARMUP_FRAMES;
    let seg_end = HOST_WARMUP_FRAMES + HOST_ANALYSIS_FRAMES;

    let mut best_lag = 0i64;
    let mut best_corr = f64::NEG_INFINITY;
    for lag in -HOST_MAX_LAG_FRAMES..=HOST_MAX_LAG_FRAMES {
        let prod_start = seg_start as i64;
        let prod_end = seg_end as i64;
        let ref_start = seg_start as i64 + lag;
        let ref_end = seg_end as i64 + lag;
        let overlap_start = prod_start.max(ref_start);
        let overlap_end = prod_end.min(ref_end);
        if overlap_end - overlap_start < 1024 {
            continue;
        }
        let mut x = Vec::with_capacity((overlap_end - overlap_start) as usize);
        let mut y = Vec::with_capacity((overlap_end - overlap_start) as usize);
        for i in overlap_start..overlap_end {
            x.push(prod_seg[i as usize]);
            y.push(ref_seg[(i - lag) as usize]);
        }
        let corr = pearson_f64(&x, &y);
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }
    let waveform_correlation = if best_corr == f64::NEG_INFINITY {
        0.0
    } else {
        best_corr
    };

    // Align overlap at best_lag and demean for shape/scale/envelope/spectrum.
    let lag = best_lag;
    let prod_start = (seg_start as i64).max(seg_start as i64 + lag);
    let prod_end = (seg_end as i64).min(seg_end as i64 + lag);
    let overlap_len = (prod_end - prod_start) as usize;
    let mut x = Vec::with_capacity(overlap_len);
    let mut y = Vec::with_capacity(overlap_len);
    for i in prod_start..prod_end {
        x.push(prod_seg[i as usize]);
        y.push(ref_seg[(i - lag) as usize]);
    }
    let mean_x = x.iter().sum::<f64>() / x.len() as f64;
    let mean_y = y.iter().sum::<f64>() / y.len() as f64;
    for value in &mut x {
        *value -= mean_x;
    }
    for value in &mut y {
        *value -= mean_y;
    }
    let rms_x = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
    let rms_y = (y.iter().map(|v| v * v).sum::<f64>() / y.len() as f64).sqrt();
    let rms_relative_error = if rms_y <= f64::EPSILON {
        0.0
    } else {
        (rms_x - rms_y).abs() / rms_y
    };
    let peak_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    let peak_y = y.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    let peak_relative_error = if peak_y <= f64::EPSILON {
        0.0
    } else {
        (peak_x - peak_y).abs() / peak_y
    };

    let mut env_x = Vec::new();
    let mut env_y = Vec::new();
    for chunk_start in (0..x.len()).step_by(HOST_ENVELOPE_WINDOW_FRAMES) {
        let chunk_end = (chunk_start + HOST_ENVELOPE_WINDOW_FRAMES).min(x.len());
        if chunk_end - chunk_start < HOST_ENVELOPE_WINDOW_FRAMES {
            break;
        }
        let window_x = &x[chunk_start..chunk_end];
        let window_y = &y[chunk_start..chunk_end];
        env_x.push((window_x.iter().map(|v| v * v).sum::<f64>() / window_x.len() as f64).sqrt());
        env_y.push((window_y.iter().map(|v| v * v).sum::<f64>() / window_y.len() as f64).sqrt());
    }
    let rms_envelope_correlation = pearson_f64(&env_x, &env_y);

    let fx = spectral_band_fractions(&x, sample_rate);
    let fy = spectral_band_fractions(&y, sample_rate);
    let dot: f64 = fx.iter().zip(fy.iter()).map(|(a, b)| a * b).sum();
    let norm_x = fx.iter().map(|v| v * v).sum::<f64>().sqrt();
    let norm_y = fy.iter().map(|v| v * v).sum::<f64>().sqrt();
    let spectral_band_cosine = if norm_x <= f64::EPSILON || norm_y <= f64::EPSILON {
        0.0
    } else {
        dot / (norm_x * norm_y)
    };
    let max_spectral_band_fraction_delta = fx
        .iter()
        .zip(fy.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f64, f64::max);

    HostMetrics {
        best_lag,
        waveform_correlation,
        rms_envelope_correlation,
        spectral_band_cosine,
        max_spectral_band_fraction_delta,
        rms_relative_error,
        peak_relative_error,
        compared_frames: overlap_len,
    }
}

#[allow(clippy::too_many_arguments)]
fn assert_negative_controls(
    case_id: &str,
    rate: u32,
    production_mode: &str,
    production_prefix: &[i16],
    expected_pcm: &[i16],
    other_cross_pcm: &[i16],
    other_region: &str,
    context: &str,
    min_envelope: f64,
) {
    // 1. Silence/zero production.
    let silence = vec![0i16; expected_pcm.len()];
    let silence_metrics = compute_host_metrics(&silence, expected_pcm, rate);
    println!(
        "HOST_NEG case={} rate={} production_mode={} control=silence corr={:.6} env_corr={:.6} spectral_cos={:.6} rms_err={:.6} peak_err={:.6} passes={}",
        case_id,
        rate,
        production_mode,
        silence_metrics.waveform_correlation,
        silence_metrics.rms_envelope_correlation,
        silence_metrics.spectral_band_cosine,
        silence_metrics.rms_relative_error,
        silence_metrics.peak_relative_error,
        silence_metrics.passes_with_envelope_threshold(min_envelope)
    );
    assert!(
        !silence_metrics.passes_with_envelope_threshold(min_envelope),
        "{context} production_mode={production_mode}: silence negative control unexpectedly passed"
    );

    // 2. Time shift beyond the bounded lag search.
    let shift = 256usize;
    let mut shifted = vec![0i16; production_prefix.len()];
    shifted[shift..production_prefix.len()]
        .copy_from_slice(&production_prefix[..production_prefix.len() - shift]);
    let shifted_metrics = compute_host_metrics(&shifted, expected_pcm, rate);
    println!(
        "HOST_NEG case={} rate={} production_mode={} control=time_shift_{shift} corr={:.6} env_corr={:.6} spectral_cos={:.6} rms_err={:.6} peak_err={:.6} passes={}",
        case_id,
        rate,
        production_mode,
        shifted_metrics.waveform_correlation,
        shifted_metrics.rms_envelope_correlation,
        shifted_metrics.spectral_band_cosine,
        shifted_metrics.rms_relative_error,
        shifted_metrics.peak_relative_error,
        shifted_metrics.passes_with_envelope_threshold(min_envelope)
    );
    assert!(
        !shifted_metrics.passes_with_envelope_threshold(min_envelope),
        "{context} production_mode={production_mode}: time-shift negative control unexpectedly passed"
    );

    // 3. Amplitude scaling (half gain) must fail scale thresholds.
    let scaled: Vec<i16> = production_prefix
        .iter()
        .map(|&sample| (i32::from(sample) / 2) as i16)
        .collect();
    let scaled_metrics = compute_host_metrics(&scaled, expected_pcm, rate);
    println!(
        "HOST_NEG case={} rate={} production_mode={} control=amplitude_half corr={:.6} env_corr={:.6} spectral_cos={:.6} rms_err={:.6} peak_err={:.6} passes={}",
        case_id,
        rate,
        production_mode,
        scaled_metrics.waveform_correlation,
        scaled_metrics.rms_envelope_correlation,
        scaled_metrics.spectral_band_cosine,
        scaled_metrics.rms_relative_error,
        scaled_metrics.peak_relative_error,
        scaled_metrics.passes_with_envelope_threshold(min_envelope)
    );
    assert!(
        !scaled_metrics.passes_with_envelope_threshold(min_envelope),
        "{context} production_mode={production_mode}: amplitude-scaling negative control unexpectedly passed"
    );

    // 4. Cross-region reference (wrong composition region) must fail.
    let cross_len = production_prefix.len().min(other_cross_pcm.len());
    let cross_metrics = compute_host_metrics(
        &production_prefix[..cross_len],
        &other_cross_pcm[..cross_len],
        rate,
    );
    println!(
        "HOST_NEG case={} rate={} production_mode={} control=cross_region_{} corr={:.6} env_corr={:.6} spectral_cos={:.6} rms_err={:.6} peak_err={:.6} passes={}",
        case_id,
        rate,
        production_mode,
        other_region,
        cross_metrics.waveform_correlation,
        cross_metrics.rms_envelope_correlation,
        cross_metrics.spectral_band_cosine,
        cross_metrics.rms_relative_error,
        cross_metrics.peak_relative_error,
        cross_metrics.passes_with_envelope_threshold(min_envelope)
    );
    assert!(
        !cross_metrics.passes_with_envelope_threshold(min_envelope),
        "{context} production_mode={production_mode}: cross-region negative control unexpectedly passed"
    );

    // 5. Reversed/wrong render must fail shape metrics.
    let reversed: Vec<i16> = production_prefix.iter().rev().copied().collect();
    let reversed_metrics = compute_host_metrics(&reversed, expected_pcm, rate);
    println!(
        "HOST_NEG case={} rate={} production_mode={} control=reversed_render corr={:.6} env_corr={:.6} spectral_cos={:.6} rms_err={:.6} peak_err={:.6} passes={}",
        case_id,
        rate,
        production_mode,
        reversed_metrics.waveform_correlation,
        reversed_metrics.rms_envelope_correlation,
        reversed_metrics.spectral_band_cosine,
        reversed_metrics.rms_relative_error,
        reversed_metrics.peak_relative_error,
        reversed_metrics.passes_with_envelope_threshold(min_envelope)
    );
    assert!(
        !reversed_metrics.passes_with_envelope_threshold(min_envelope),
        "{context} production_mode={production_mode}: reversed-render negative control unexpectedly passed"
    );
}

fn compare_host_audio(
    input: &InputFixture,
    expected: &ExpectedOutput,
    compiled_cases: &[CompiledCase],
    v1_timelines: &[Timeline],
) -> Vec<HostMetrics> {
    let mut all_trace_metrics = Vec::new();
    let mut checked = 0usize;
    for result in &expected.host_audio_pcm.results {
        let (region, horizon, timeline, is_v1, is_ntsc) = if let Some(case_index) =
            input.cases.iter().position(|c| c.case_id == result.case_id)
        {
            let case_input = &input.cases[case_index];
            let region = region_from_name(&case_input.region);
            (
                region,
                case_input.compiler.duration_cycles,
                compiled_cases[case_index].compiled.timeline(),
                false,
                case_input.region == "ntsc",
            )
        } else if let Some(v1_index) = input
            .v1_cases
            .iter()
            .position(|c| c.case_id == result.case_id)
        {
            let case_input = &input.v1_cases[v1_index];
            let region = region_from_name(&case_input.region);
            (
                region,
                case_input.declared_end_cycle,
                &v1_timelines[v1_index],
                true,
                case_input.region == "ntsc",
            )
        } else {
            panic!("host audio references unknown case `{}`", result.case_id);
        };
        let context = format!(
            "host audio case={} rate={}",
            result.case_id, result.sample_rate_hz
        );
        let expected_region = if is_ntsc { "ntsc" } else { "pal" };
        assert_eq!(result.region, expected_region);
        assert_eq!(result.horizon_cycles, horizon);
        assert_eq!(result.dropped, 0);
        assert_eq!(result.apu_samples_dropped, 0);
        assert_eq!(result.produced, result.frames);
        assert_eq!(result.pulled_frames, result.frames);
        assert!(result.capacity_samples > 0);
        assert!(result.capacity_samples <= 1 << 24);
        let reference_pcm = decode_pcm_le_hex(
            &result.pcm_le_hex,
            &format!(
                "host audio case={} rate={}",
                result.case_id, result.sample_rate_hz
            ),
        );
        assert_eq!(reference_pcm.len() as u64, result.frames);
        assert_eq!(
            result.pcm_sha256,
            sha256_hex(&pcm_le_bytes(&reference_pcm)),
            "{context}: pcm hash mismatch"
        );
        let expected_frames = production_frame_count(region, result.sample_rate_hz, horizon);
        assert_eq!(result.production_frames, expected_frames);
        if is_v1 {
            let case_input = input
                .v1_cases
                .iter()
                .find(|c| c.case_id == result.case_id)
                .unwrap();
            if result.sample_rate_hz == case_input.render_window.sample_rate_hz {
                assert_eq!(
                    result.production_frames, case_input.render_window.frames,
                    "{context}: v1 host production frames must match render window"
                );
            }
        }
        assert_eq!(
            result.production_last_target_cycle,
            cycle_target_for_frame(expected_frames, region, result.sample_rate_hz)
        );
        assert_eq!(
            result.apu_get_cycle_samples_expected,
            result.production_last_target_cycle / 2
        );
        assert!(
            result.production_frames >= result.frames
                && result.production_frames - result.frames <= 1,
            "{context}: expected at most one trailing partial resampler window withheld (production_frames={}, frames={})",
            result.production_frames,
            result.frames
        );
        if !is_v1 {
            assert_eq!(
                result.frames + 1,
                result.production_frames,
                "{context}: expected one trailing partial resampler window withheld"
            );
        }
        // Pin host source/output metadata.
        let expected_source_rate = match region {
            Region::Ntsc => (9_843_750u64, 11u64),
            Region::Pal => (53_203_425u64, 64u64),
        };
        assert_eq!(result.source_info.rate_num, expected_source_rate.0);
        assert_eq!(result.source_info.rate_den, expected_source_rate.1);
        assert_eq!(result.source_info.channels, 1);
        assert_eq!(result.source_info.preferred_format, "s16");
        assert_eq!(
            result.source_info.output_stage,
            vec![
                PoleInfo {
                    kind: "high-pass".to_owned(),
                    corner_hz: 90
                },
                PoleInfo {
                    kind: "high-pass".to_owned(),
                    corner_hz: 440
                },
                PoleInfo {
                    kind: "low-pass".to_owned(),
                    corner_hz: 14_000
                },
            ]
        );
        assert_eq!(result.stream_info.out_rate_hz, result.sample_rate_hz);
        assert_eq!(result.stream_info.channels, 1);
        assert_eq!(result.stream_info.format, "s16");
        assert_eq!(result.resampler.period, result.source_info.rate_num);
        assert_eq!(
            result.resampler.step,
            u64::from(result.sample_rate_hz) * result.source_info.rate_den
        );
        assert_eq!(result.resampler.phase_initial, 0);
        assert_eq!(
            result.resampler.first_emission_input_frames,
            result.resampler.period.div_ceil(result.resampler.step)
        );
        assert!(!result.resampler.trailing_partial_window_emitted);

        let mut mode_metrics = Vec::new();
        for (mode_name, rendering_mode) in [
            ("trace", RenderingMode::Trace),
            ("band_limited_box4", RenderingMode::BandLimitedBox4),
        ] {
            let rendered = render_offline(
                timeline,
                &RenderRequest {
                    sample_rate: result.sample_rate_hz,
                    start_cycle: 0,
                    frames: expected_frames,
                    loop_enabled: false,
                    rendering_mode,
                },
            )
            .unwrap_or_else(|e| panic!("{context}: render_offline {mode_name}: {e}"));
            assert_eq!(rendered.pcm.len() as u64, expected_frames);
            assert_eq!(rendered.trace_hash, timeline.content_hash());
            let prefix = &rendered.pcm[..result.frames as usize];
            let metrics = compute_host_metrics(prefix, &reference_pcm, result.sample_rate_hz);
            let min_envelope = if is_v1 {
                V1_HOST_MIN_RMS_ENVELOPE_CORRELATION
            } else {
                HOST_MIN_RMS_ENVELOPE_CORRELATION
            };
            println!(
                "HOST_PCM case={} rate={} production_mode={} ref_frames={} compared={} lag={} corr={:.6} env_corr={:.6} spectral_cos={:.6} max_band_delta={:.6} rms_err={:.6} peak_err={:.6} passes={}",
                result.case_id,
                result.sample_rate_hz,
                mode_name,
                result.frames,
                metrics.compared_frames,
                metrics.best_lag,
                metrics.waveform_correlation,
                metrics.rms_envelope_correlation,
                metrics.spectral_band_cosine,
                metrics.max_spectral_band_fraction_delta,
                metrics.rms_relative_error,
                metrics.peak_relative_error,
                metrics.passes_with_envelope_threshold(min_envelope)
            );
            assert!(
                metrics.passes_with_envelope_threshold(min_envelope),
                "{context} production_mode={mode_name}: host metrics outside fixture-specific thresholds (min_envelope={min_envelope}): {metrics:?}"
            );
            if mode_name == "trace" {
                all_trace_metrics.push(metrics.clone());
            }
            mode_metrics.push((mode_name, rendered.pcm));
        }

        let other_region = if is_ntsc { "pal" } else { "ntsc" };
        let other_case_id = if is_v1 {
            format!("v1_{other_region}")
        } else {
            other_region.to_string()
        };
        let other_expected = expected
            .host_audio_pcm
            .results
            .iter()
            .find(|r| r.case_id == other_case_id && r.sample_rate_hz == result.sample_rate_hz)
            .expect("other region host audio result");
        let other_cross_pcm = decode_pcm_le_hex(
            &other_expected.pcm_le_hex,
            &format!("cross-region host audio {}", other_expected.case_id),
        );
        assert_eq!(
            other_expected.pcm_sha256,
            sha256_hex(&pcm_le_bytes(&other_cross_pcm)),
            "cross-region pcm hash mismatch"
        );
        for (mode_name, rendered_pcm) in &mode_metrics {
            // Existing compiled-case evidence retains its documented Trace
            // negative-control matrix; COMP-1 v1 runs all five negative
            // controls for each production mode (Trace and Box4).
            if !is_v1 && *mode_name != "trace" {
                continue;
            }
            let production_prefix = &rendered_pcm[..result.frames as usize];
            assert_negative_controls(
                &result.case_id,
                result.sample_rate_hz,
                mode_name,
                production_prefix,
                &reference_pcm,
                &other_cross_pcm,
                other_region,
                &context,
                if is_v1 {
                    V1_HOST_MIN_RMS_ENVELOPE_CORRELATION
                } else {
                    HOST_MIN_RMS_ENVELOPE_CORRELATION
                },
            );
        }

        checked += 1;
    }
    let expected_count = (input.cases.len() + input.v1_cases.len())
        * input.reference_config.host_audio.sample_rates_hz.len();
    assert_eq!(
        checked, expected_count,
        "host audio comparison count mismatch"
    );
    all_trace_metrics
}

// ---------------------------------------------------------------------------
// Frame-clock / channel-timer collision audit (unlooped + looped)
// ---------------------------------------------------------------------------

fn audit_frame_timer_collisions(
    input: &InputFixture,
    compiled_cases: &[CompiledCase],
) -> (usize, usize) {
    let mut total_frame_clock_events = 0usize;
    let mut total_collisions = 0usize;
    for (case_input, compiled_case) in input.cases.iter().zip(compiled_cases.iter()) {
        let region = region_from_name(&case_input.region);
        let duration = case_input.compiler.duration_cycles;
        let compiled = &compiled_case.compiled;
        let frame_writes: Vec<(u64, u8)> = case_input
            .operations
            .iter()
            .filter_map(|operation| match operation {
                InputOperation::Write {
                    cycle,
                    address: 0x4017,
                    value,
                } => Some((*cycle, *value)),
                _ => None,
            })
            .collect();
        assert_eq!(
            frame_writes,
            vec![(0, 0x40)],
            "C5 frame-timer audit assumes the single compiled cycle-0 $4017=0x40 write; \
             fixture changes require revalidating this audit"
        );
        let mut loop_max_collisions = 0usize;
        for loop_enabled in [false, true] {
            let ops = scheduled_operations(
                &case_input.operations,
                loop_enabled,
                loop_enabled.then_some(case_input.compiler.loop_range),
                duration,
            );
            let ops_by_cycle: BTreeMap<u64, Vec<&ScheduledOp>> = {
                let mut map: BTreeMap<u64, Vec<&ScheduledOp>> = BTreeMap::new();
                for op in &ops {
                    map.entry(op.cycle).or_default().push(op);
                }
                map
            };
            // Derive frame clock event cycles from production frame logic using
            // the actual compiled timeline via a production TimelineContext
            // seek at each candidate? Instead compute directly from the
            // compiled $4017 writes with production 4/3-cycle policy and the
            // shared region/mode event sequence (C5 has one cycle-0 write).
            let mut frame_base = 0u64;
            let mut mode = HwFrameMode::FourStep;
            for op in &ops {
                if let ScheduledOpKind::Write { address, value } = op.kind
                    && address == 0x4017
                {
                    let delay = if op.cycle % 2 == 0 { 4 } else { 3 };
                    let effective = op.cycle + delay;
                    mode = if value & 0x80 != 0 {
                        HwFrameMode::FiveStep
                    } else {
                        HwFrameMode::FourStep
                    };
                    frame_base = effective;
                }
            }
            let sequence = frame_sequence(region, mode);
            let mut frame_clock_events: Vec<(u64, FrameCounterEvent)> = Vec::new();
            let mut base = frame_base;
            loop {
                let mut progressed = false;
                for event in sequence {
                    let cycle = base + event.offset;
                    if cycle > duration {
                        continue;
                    }
                    if event.quarter || event.half {
                        frame_clock_events.push((cycle, *event));
                    }
                    if event.wrap {
                        base = cycle;
                        progressed = true;
                    }
                }
                if !progressed || base + sequence[0].offset > duration {
                    break;
                }
            }
            // Production APU event-driven replay at each frame clock event:
            // obtain timer state at cycle-1 (after operations through cycle-1)
            // and determine whether a channel timer expiry happens at cycle.
            let dmc_bytes = decode_hex(&case_input.dmc_memory.bytes_hex, "dmc collision audit");
            let (memory, invalid_reads) =
                FixedMemory::new(case_input.dmc_memory.base_address, &dmc_bytes);
            let (observer, _fetches) = RecordingObserver::new();
            let mut apu = Apu::with_dmc_memory(region, memory, observer);
            let mut op_index = 0usize;
            let mut collisions = Vec::new();
            for (cycle, event) in &frame_clock_events {
                let inspect_cycle = cycle.saturating_sub(1);
                advance_and_apply_to(&mut apu, &ops, &mut op_index, inspect_cycle);
                let before = apu.digital_state();
                let is_get_cycle = cycle % 2 == 0;
                let pulse_expiry = is_get_cycle
                    && (before.pulse1.timer_counter == 0 || before.pulse2.timer_counter == 0);
                let triangle_expiry = before.triangle.timer_counter == 0;
                let noise_expiry = before.noise.timer_counter <= 1;
                let dmc_expiry = is_get_cycle && before.dmc.timer_counter <= 2;
                if pulse_expiry || triangle_expiry || noise_expiry || dmc_expiry {
                    collisions.push((
                        *cycle,
                        *event,
                        pulse_expiry,
                        triangle_expiry,
                        noise_expiry,
                        dmc_expiry,
                    ));
                }
                // Advance through the event cycle and apply ops at that cycle
                // so subsequent audited cycles observe correct production state.
                advance_and_apply_to(&mut apu, &ops, &mut op_index, *cycle);
            }
            assert!(
                invalid_reads.borrow().is_empty(),
                "collision audit invalid DMC reads for case {}",
                case_input.case_id
            );
            println!(
                "FRAME_TIMER_AUDIT case={} loop={} frame_clock_events={} collisions={} first_collisions={:?}",
                case_input.case_id,
                loop_enabled,
                frame_clock_events.len(),
                collisions.len(),
                collisions.iter().take(3).collect::<Vec<_>>()
            );
            total_frame_clock_events += frame_clock_events.len();
            total_collisions += collisions.len();
            loop_max_collisions = loop_max_collisions.max(collisions.len());
            // A collision is not automatically a failure of this audit: if a
            // frame clock and timer expiry coincide, the exact per-frame/dense
            // checkpoint comparisons still apply. Audit reporting is required,
            // and any mismatch caused by ordering policy will fail elsewhere.
            let _ = compiled;
            let _ = ops_by_cycle;
        }
        let _ = loop_max_collisions;
    }
    (total_frame_clock_events, total_collisions)
}

fn apply_scheduled_op(apu: &mut Apu<FixedMemory, RecordingObserver>, op: &ScheduledOp) {
    match op.kind {
        ScheduledOpKind::Write { address, value } => {
            assert!(is_allowed_write(address));
            apu.write_register(op.cycle, address, value)
                .unwrap_or_else(|e| {
                    panic!(
                        "collision audit write cycle {} ${address:04X}: {e}",
                        op.cycle
                    )
                });
        }
        ScheduledOpKind::Read { open_bus } => {
            let _ = apu
                .read_register(op.cycle, 0x4015, open_bus)
                .unwrap_or_else(|e| panic!("collision audit read cycle {}: {e}", op.cycle));
        }
    }
}

fn advance_and_apply_to(
    apu: &mut Apu<FixedMemory, RecordingObserver>,
    ops: &[ScheduledOp],
    op_index: &mut usize,
    target: u64,
) {
    while *op_index < ops.len() && ops[*op_index].cycle <= target {
        let op_cycle = ops[*op_index].cycle;
        if op_cycle > apu.last_cycle() {
            apu.advance_to(op_cycle)
                .unwrap_or_else(|e| panic!("collision audit advance_to({op_cycle}): {e}"));
        }
        apply_scheduled_op(apu, &ops[*op_index]);
        *op_index += 1;
    }
    if apu.last_cycle() < target {
        apu.advance_to(target)
            .unwrap_or_else(|e| panic!("collision audit advance_to({target}): {e}"));
    }
}

// ---------------------------------------------------------------------------
// Root-side exhaustive C2-D4 mixer metric recomputation
// ---------------------------------------------------------------------------

fn rsemu_q16_canonical(q16: u16) -> i16 {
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

fn recompute_mixer_metrics_production(pulse_table: &[u16], tnd_table: &[u16]) -> MixerMetrics {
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
                        let reference = rsemu_q16_canonical(q16);
                        let chip = mix_channels(p1, p2, triangle, noise, dmc);
                        let x = i64::from(chip);
                        let y = i64::from(reference);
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
                        let yu = reference as u64;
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

fn recompute_mixer_bounds(metrics: &MixerMetrics) -> MixerBounds {
    MixerBounds {
        max_abs_delta: metrics.max_abs_delta,
        max_mean_abs_delta_micros: metrics.mean_abs_delta_micros,
        max_rms_delta_micros: metrics.rms_delta_micros,
        max_relative_delta_ppm: metrics.max_relative_delta_ppm,
        max_mean_relative_delta_ppm: metrics.mean_relative_delta_ppm,
        max_rms_relative_delta_ppm: metrics.rms_relative_delta_ppm,
        min_exact_match_count: metrics.exact_match_count,
        min_correlation_ppb: metrics.correlation_ppb,
    }
}

// ---------------------------------------------------------------------------
// Ignored deterministic input-fixture regeneration helper
// ---------------------------------------------------------------------------

fn build_reference_input_json_from_sources() -> Vec<u8> {
    let assets = assets_from_checked_in();
    let registry = EffectExecutionRegistry::with_provisional_builtins();
    let mut cases = Vec::new();
    for (region_name, source_path, source_sha) in [
        ("ntsc", SOURCE_NTSC_PATH, SOURCE_NTSC_SHA256),
        ("pal", SOURCE_PAL_PATH, SOURCE_PAL_SHA256),
    ] {
        let source_bytes = read_checked_in(source_path, source_sha, "source composition");
        let project: Project = serde_json::from_slice(&source_bytes).expect("parse source project");
        let compiled = compile_song(
            &project,
            CompilationRequest::with_options(
                &project,
                SongId(2),
                driver_profile(),
                CompileOptions::default(),
            ),
            &registry,
            &assets,
        )
        .expect("compile source project");
        let identity = compiled.identity();
        let metadata = compiled.metadata();
        let diagnostics: Vec<serde_json::Value> = compiled
            .diagnostics()
            .iter()
            .map(|d| {
                serde_json::json!({
                    "message": d.message,
                    "rule_id": d.rule_id.0,
                    "severity": match d.severity {
                        Severity::Info => "info",
                        Severity::Warning => "warning",
                        Severity::Error => "error",
                    },
                })
            })
            .collect();
        let operations: Vec<serde_json::Value> = compiled
            .timeline()
            .operations()
            .iter()
            .map(|op| match &op.kind {
                ApuOperationKind::Write { address, value } => serde_json::json!({
                    "address": address,
                    "cycle": op.cpu_cycle,
                    "kind": "write",
                    "value": value,
                }),
                ApuOperationKind::ReadStatus { open_bus } => serde_json::json!({
                    "address": 0x4015,
                    "cycle": op.cpu_cycle,
                    "kind": "read",
                    "open_bus": open_bus,
                    "label": "",
                }),
                _ => panic!("unsupported ApuOperationKind in regeneration helper"),
            })
            .collect();
        let dmc = compiled
            .timeline()
            .dmc_memory()
            .expect("source fixture must have DMC memory");
        let dmc_bytes = dmc.bytes.as_ref();
        let dmc_value = serde_json::json!({
            "base_address": dmc.base_address,
            "bytes_hex": hex::encode(dmc_bytes),
            "sha256": sha256_hex(dmc_bytes),
        });
        let (loop_start, loop_end) = metadata.loop_range.expect("loop range");
        let hardware_model = match identity.hardware_model {
            nes_domain::BaseApuModel::Rp2a03 => "rp2a03",
            nes_domain::BaseApuModel::Rp2a07 => "rp2a07",
        };
        cases.push(serde_json::json!({
            "case_id": region_name,
            "compiler": {
                "compilation_identity_hash": hex::encode(identity.content_hash),
                "compiler_version": identity.compiler_version,
                "diagnostics": diagnostics,
                "driver_binary_hash": identity.driver_binary_hash.map(hex::encode),
                "driver_profile_hash": hex::encode(identity.driver_profile_hash),
                "driver_profile_version": identity.driver_profile_version,
                "driver_reference": {
                    "id": identity.driver.id,
                    "version": identity.driver.version,
                },
                "driver_source_hash": identity.driver_source_hash.map(hex::encode),
                "duration_cycles": metadata.duration_cycles,
                "effect_registry_hash": hex::encode(identity.effect_registry_hash),
                "effect_registry_version": identity.effect_registry_version,
                "loop_range": {"end": loop_end, "start": loop_start},
                "project_revision": identity.project_revision,
                "refresh_hz": metadata.refresh_hz,
                "song_id": metadata.song.0,
                "timeline_content_hash": hex::encode(identity.timeline_hash),
            },
            "dmc_memory": dmc_value,
            "hardware_model": hardware_model,
            "operation_count": operations.len(),
            "operations": operations,
            "region": region_name,
            "source_project_path": match region_name {
                "ntsc" => "verification/m2-c5/fixtures/c5_composition_ntsc.json",
                _ => "verification/m2-c5/fixtures/c5_composition_pal.json",
            },
            "source_project_sha256": source_sha,
        }));
    }
    let v1_bytes = read_checked_in(
        V1_SOURCE_PATH,
        V1_SOURCE_SHA256,
        "unchanged m2_representative_composition_v1 fixture",
    );
    let original_v1: serde_json::Value =
        serde_json::from_slice(&v1_bytes).expect("parse original v1 composition fixture");
    let original_fixture_id = original_v1["fixture_id"]
        .as_str()
        .expect("original fixture_id");
    let original_dmc = &original_v1["dmc_image"];
    let v1_dmc_value = serde_json::json!({
        "base_address": original_dmc["base_address"].as_u64().expect("v1 dmc base"),
        "bytes_hex": original_dmc["bytes_hex"].as_str().expect("v1 dmc hex"),
        "sha256": original_dmc["sha256"].as_str().expect("v1 dmc sha"),
    });
    let original_window = &original_v1["render_window"];
    let v1_sample_rate = original_window["sample_rate_hz"].as_u64().expect("v1 rate");
    let v1_start_cycle = original_window["start_cycle"].as_u64().expect("v1 start");
    let v1_loop_enabled = original_window["loop_enabled"].as_bool().expect("v1 loop");
    let v1_rendering_mode = original_window["rendering_mode"]
        .as_str()
        .expect("v1 rendering mode");
    let v1_events = original_v1["events"].as_array().expect("v1 events");
    assert_eq!(v1_events.len(), 110);
    let v1_operations: Vec<serde_json::Value> = v1_events
        .iter()
        .map(|event| {
            let cycle = event["cycle"].as_u64().expect("v1 event cycle");
            match event["kind"].as_str().expect("v1 event kind") {
                "write" => serde_json::json!({
                    "address": parse_hex_u16_text(event["address"].as_str().expect("v1 write address")),
                    "cycle": cycle,
                    "kind": "write",
                    "value": parse_hex_u8_text(event["value"].as_str().expect("v1 write value")),
                }),
                "read_status" => serde_json::json!({
                    "address": 0x4015,
                    "cycle": cycle,
                    "kind": "read",
                    "label": format!("v1_status_read_{cycle}"),
                    "open_bus": parse_hex_u8_text(event["open_bus"].as_str().expect("v1 read open_bus")),
                }),
                other => panic!("unexpected original v1 event kind `{other}`"),
            }
        })
        .collect();
    let v1_regions = original_v1["regions"].as_array().expect("v1 regions");
    let v1_observation_source = v1_regions[0]["checkpoints"]
        .as_array()
        .expect("v1 region checkpoints");
    let v1_observations: Vec<serde_json::Value> = v1_observation_source
        .iter()
        .map(|checkpoint| {
            let label = checkpoint["label"].as_str().expect("v1 observation label");
            let cycle = checkpoint["cycle"].as_u64().expect("v1 observation cycle");
            if cycle < 4 {
                serde_json::json!({
                    "cross_model_full_state_checkpoint": false,
                    "cycle": cycle,
                    "label": label,
                    "note": "cycle0_setup is preserved as fixture metadata and its operations are replayed unchanged, but it is not a cross-model full-state checkpoint because $4017=0x40 at cycle 0 is effective at cycle 4 and [0,4) is the retained C2-D3 pending window.",
                })
            } else {
                serde_json::json!({
                    "cross_model_full_state_checkpoint": true,
                    "cycle": cycle,
                    "label": label,
                    "note": "fixture observation cycle; full-state primary checkpoint captured after all operations at this cycle.",
                })
            }
        })
        .collect();
    let mut v1_cases = Vec::new();
    for region_entry in v1_regions {
        let region = region_entry["region"].as_str().expect("v1 region");
        let declared_end = region_entry["declared_end_cycle"]
            .as_u64()
            .expect("v1 declared end");
        let frames = region_entry["frames"].as_u64().expect("v1 frames");
        let coincidence_cycles: Vec<u64> = if region == "ntsc" {
            vec![2_341_657, 2_349_115, 2_356_573, 2_364_031]
        } else {
            Vec::new()
        };
        v1_cases.push(serde_json::json!({
            "case_id": format!("v1_{region}"),
            "declared_end_cycle": declared_end,
            "dmc_image": v1_dmc_value,
            "fixture_id": original_fixture_id,
            "fixture_observations": v1_observations,
            "frame_timer_coincidence_cycles": coincidence_cycles,
            "hardware_model": if region == "ntsc" { "rp2a03" } else { "rp2a07" },
            "operation_count": v1_operations.len(),
            "operations": v1_operations,
            "region": region,
            "render_window": {
                "frames": frames,
                "loop_enabled": v1_loop_enabled,
                "rendering_mode": v1_rendering_mode,
                "sample_rate_hz": v1_sample_rate,
                "start_cycle": v1_start_cycle,
            },
            "source_fixture_path": "crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json",
            "source_fixture_sha256": V1_SOURCE_SHA256,
        }));
    }
    let value = serde_json::json!({
        "cases": cases,
        "description": "Compiled register-operation input for the independent rsemu M2 Criterion 5 representative-composition reference. Produced by the production ChipComposer compiler from the checked-in C5 source composition fixtures; this file is a reference input, not expected output.",
        "fixture_id": "c5_reference_input_v1",
        "provenance": {
            "compiled_timeline_provenance": "production compiler output; deterministically re-verified by the C5 root comparator against the source project fixtures",
            "generated_by": "ChipComposer production nes_engine::compile_song (COMPILER_VERSION 2) with provisional builtin EffectExecutionRegistry, injected test-driver v1 profile, and checked-in DMC assets under verification/m2-c5/assets/",
            "reference_tool_input_rule": "The independent rsemu reference tool consumes this file without ChipComposer code; its expected output is generated only by the pinned rsemu model.",
        },
        "reference_config": {
            "checkpoint_min_cycle": 4,
            "checkpoint_stride_cycles": 8192,
            "host_audio": {
                "include_looped": false,
                "include_unlooped": true,
                "looped_horizon": "declared_duration_cycles",
                "sample_rates_hz": [44100, 48000],
            },
            "include_final_checkpoint": true,
            "include_operation_cycle_checkpoints": true,
            "per_frame_mixer": {
                "include_looped": true,
                "include_unlooped": true,
                "looped_horizon": "declared_duration_cycles",
                "modes": ["trace", "band_limited_box4"],
                "sample_rate_hz": 44100,
            },
        },
        "schema": "chipcomposer.m2-c5-reference-input.v1",
        "schema_version": 1,
        "v1_cases": v1_cases,
    });
    let mut bytes = serde_json::to_vec_pretty(&value).expect("serialize regenerated input");
    bytes.push(b'\n');
    bytes
}

#[test]
#[ignore]
fn regenerate_c5_reference_input_fixture() {
    let bytes = build_reference_input_json_from_sources();
    let sha = sha256_hex(&bytes);
    assert_eq!(
        sha, INPUT_SHA256,
        "regenerated input fixture sha256 differs from pinned checked-in input"
    );
    let path = manifest_path(INPUT_PATH);
    fs::write(&path, &bytes).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    println!("REGENERATED_INPUT path={} sha256={sha}", path.display());
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

struct LoadedArtifacts {
    input: InputFixture,
    expected: ExpectedOutput,
}

fn load_artifacts() -> LoadedArtifacts {
    let input_bytes = read_checked_in(INPUT_PATH, INPUT_SHA256, "C5 input fixture");
    let expected_bytes = read_checked_in(EXPECTED_PATH, EXPECTED_SHA256, "C5 expected output");
    let input: InputFixture = serde_json::from_slice(&input_bytes)
        .unwrap_or_else(|e| panic!("parse C5 input fixture: {e}"));
    let expected: ExpectedOutput = serde_json::from_slice(&expected_bytes)
        .unwrap_or_else(|e| panic!("parse C5 expected output: {e}"));
    validate_input_and_expected(&input, &expected);
    LoadedArtifacts { input, expected }
}

#[test]
fn artifacts_schema_hashes_and_metadata_validate() {
    let artifacts = load_artifacts();
    let expected_bytes = fs::read(manifest_path(EXPECTED_PATH)).expect("read expected output");
    let mut canonical =
        serde_json::to_vec_pretty(&artifacts.expected).expect("reserialize expected");
    canonical.push(b'\n');
    assert_eq!(
        canonical, expected_bytes,
        "checked-in expected output is not canonical pretty JSON + trailing newline"
    );
    assert_eq!(artifacts.input.cases.len(), 2);
    assert_eq!(artifacts.input.v1_cases.len(), 2);
    assert_eq!(artifacts.expected.cases.len(), 2);
    assert_eq!(artifacts.expected.v1_cases.len(), 2);
    assert_eq!(artifacts.expected.per_frame_mixer.results.len(), 12);
    assert_eq!(
        artifacts
            .expected
            .per_frame_mixer
            .mixer_bound_abs_delta_canonical,
        C2_D4_MIXER_BOUND as u32
    );
    assert_eq!(artifacts.expected.host_audio_pcm.results.len(), 8);
    assert_eq!(
        artifacts.expected.mixer_reference.metrics.max_abs_delta,
        456
    );
    assert_eq!(
        artifacts.expected.mixer_reference.metrics.combinations,
        8_388_608
    );
    assert_eq!(artifacts.expected.mixer_reference.bounds.max_abs_delta, 456);
}

#[test]
fn recompiled_sources_match_input_and_digital_surfaces_exactly() {
    let artifacts = load_artifacts();
    let compiled_cases = compile_and_verify_source_cases(&artifacts.input);
    for (case_input, (compiled_case, case_expected)) in artifacts
        .input
        .cases
        .iter()
        .zip(compiled_cases.iter().zip(artifacts.expected.cases.iter()))
    {
        run_digital_case(case_input, &compiled_case.compiled, case_expected);
    }
}

#[test]
fn comp1_unchanged_v1_production_matches_independent_reference_exactly() {
    let artifacts = load_artifacts();
    let v1_timelines: Vec<Timeline> = artifacts
        .input
        .v1_cases
        .iter()
        .map(build_v1_timeline)
        .collect::<Vec<_>>();
    assert_eq!(v1_timelines.len(), 2);
    for ((case_input, case_expected), timeline) in artifacts
        .input
        .v1_cases
        .iter()
        .zip(artifacts.expected.v1_cases.iter())
        .zip(v1_timelines.iter())
    {
        assert_eq!(timeline.operations().len(), 110);
        run_digital_v1_case(case_input, case_expected);
    }
}

fn v1_timelines(input: &InputFixture) -> Vec<Timeline> {
    input.v1_cases.iter().map(build_v1_timeline).collect()
}

#[test]
fn per_frame_combined_mixer_within_pinned_exhaustive_bound() {
    let artifacts = load_artifacts();
    let compiled_cases = compile_and_verify_source_cases(&artifacts.input);
    let v1_timelines = v1_timelines(&artifacts.input);
    compare_per_frame_mixer(
        &artifacts.input,
        &artifacts.expected,
        &compiled_cases,
        &v1_timelines,
    );
}

#[test]
fn independent_host_audio_metrics_pass_and_negative_controls_fail() {
    let artifacts = load_artifacts();
    let compiled_cases = compile_and_verify_source_cases(&artifacts.input);
    let v1_timelines = v1_timelines(&artifacts.input);
    let baseline = compare_host_audio(
        &artifacts.input,
        &artifacts.expected,
        &compiled_cases,
        &v1_timelines,
    );
    assert_eq!(baseline.len(), 8);
}

#[test]
fn frame_clock_timer_collision_audit_reports_unlooped_and_looped() {
    let artifacts = load_artifacts();
    let compiled_cases = compile_and_verify_source_cases(&artifacts.input);
    let (events, collisions) = audit_frame_timer_collisions(&artifacts.input, &compiled_cases);
    assert!(events > 0);
    assert_eq!(
        collisions, 0,
        "frame-clock/channel-timer collisions must be audited/reviewed; fixture expects safe non-coincident schedules"
    );
    println!("FRAME_TIMER_AUDIT_SUMMARY frame_clock_events={events} collisions={collisions}");
}

#[test]
fn exhaustive_mixer_metrics_match_production_mix_channels() {
    let artifacts = load_artifacts();
    let start = std::time::Instant::now();
    let recomputed = recompute_mixer_metrics_production(
        &artifacts.expected.mixer_reference.tables.pulse_table_q16,
        &artifacts.expected.mixer_reference.tables.tnd_table_q16,
    );
    let elapsed = start.elapsed();
    assert_eq!(
        recomputed, artifacts.expected.mixer_reference.metrics,
        "root exhaustive mixer recomputation must match every stored metric"
    );
    assert_eq!(
        recompute_mixer_bounds(&recomputed),
        artifacts.expected.mixer_reference.bounds,
        "root exhaustive mixer bounds must match stored bounds"
    );
    assert_eq!(recomputed.combinations, 8_388_608);
    assert_eq!(recomputed.max_abs_delta, C2_D4_MIXER_BOUND as u32);
    println!(
        "EXHAUSTIVE_MIXER_RECOMPUTE combinations={} max_abs_delta={} mean_abs_micros={} rms_micros={} max_rel_ppm={} mean_rel_ppm={} rms_rel_ppm={} exact_matches={} correlation_ppb={} elapsed_ms={}",
        recomputed.combinations,
        recomputed.max_abs_delta,
        recomputed.mean_abs_delta_micros,
        recomputed.rms_delta_micros,
        recomputed.max_relative_delta_ppm,
        recomputed.mean_relative_delta_ppm,
        recomputed.rms_relative_delta_ppm,
        recomputed.exact_match_count,
        recomputed.correlation_ppb,
        elapsed.as_millis()
    );
}

#[test]
fn regeneration_helper_serialization_matches_checked_in_input_bytes() {
    let generated = build_reference_input_json_from_sources();
    assert_eq!(sha256_hex(&generated), INPUT_SHA256);
    let checked_in = fs::read(manifest_path(INPUT_PATH)).expect("read checked-in input");
    assert_eq!(generated, checked_in);
}
