//! M2 Criterion 5 composition coverage and regression tests.
//!
//! These tests exercise the checked-in C5 representative-composition fixtures
//! through public `nes_domain`, `nes_engine`, `nes_apu`, and `nes_hardware`
//! APIs only. They verify fixture provenance, deterministic production
//! compilation against the reference input, all-channel composition feature
//! coverage, pattern reuse/loop/tail preservation, DMC playback/fetch
//! observation, and the documented timing-policy exclusions:
//!
//! - no pulse/triangle/noise timer expiry coincides with a frame-counter clock
//!   event cycle (four-step mode, including loop-enabled replay through the
//!   declared full duration); and
//! - no compiled `$4011` write cycle coincides with a modeled DMC output-unit
//!   timer clock for this fixture (the documented C2-D8 `$4011` omission).
//!
//! The expectations are production-path checks over the pinned C5 fixtures;
//! they are not an independent reference comparison or a hardware claim.

mod common;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use common::{
    assets as common_assets, cycles_after_ticks, provisional_effects, strict_driver_profile,
};
use nes_apu::{
    Apu, ApuDigitalState, DmcFetch, DmcFetchObserver, DmcMemory, NoiseState, NullDmaObserver,
    PulseState, TriangleState,
};
use nes_domain::{
    Articulation, BaseApuModel, InstrumentKind, LoopScope, NoteValue, Project, SongId,
    VolumeOperation, convert_pulse_note, convert_triangle_note, validate_integrity,
};
use nes_engine::{
    ApuOperationKind, CompilationRequest, CompileOptions, CompiledSong, EngineContext,
    NullCommandSource, RenderRequest, RenderingMode, SeekPolicy, Timeline, TimelineContext,
    compile_song, render_offline,
};
use nes_hardware::{Channel, FrameMode, Region, cpu_clock_rate, frame_sequence};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const REFERENCE_INPUT_PATH: &str = "verification/m2-c5/fixtures/c5_reference_input_v1.json";
const REFERENCE_INPUT_SHA256: &str =
    "95ab28cdc68cc7df42a87293a5dfcc3dfd66219664f3ffb80fb815ddec7e96ed";
const COMP1_REFERENCE_INPUT_PATH: &str =
    "verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json";
const COMP1_REFERENCE_INPUT_SHA256: &str =
    "18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9";
const V1_COMPOSITION_FIXTURE_PATH: &str =
    "crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json";
const V1_COMPOSITION_FIXTURE_SHA256: &str =
    "543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4";
const V1_DMC_SHA256: &str = "2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5";
const ASSET_SOURCE_WAV_PATH: &str = "verification/m2-c5/assets/samples/60/source.wav";
const ASSET_SOURCE_WAV_SHA256: &str =
    "b3a8bdfcb922b1f7c24457761920f1da6a12079d719d2b740603fd9f8430914e";
const C5_GROOVE: [u8; 2] = [3, 2];
const C5_FULL_ROW_ORDINAL: u64 = 28;
const C5_FULL_TICK_COUNT: u64 = 70;
const C5_DMC_SAMPLE_ID: u32 = 60;

#[derive(Clone, Copy)]
struct FixtureSpec {
    code: &'static str,
    region: Region,
    model: BaseApuModel,
    project_path: &'static str,
    project_sha256: &'static str,
    refresh_hz: u32,
    loop_range: (u64, u64),
    duration_cycles: u64,
    dmc_base_address: u16,
    dmc_address_register: u8,
    dmc_length_register: u8,
    dmc_byte_len: usize,
    dmc_asset_key: &'static str,
    dmc_asset_path: &'static str,
    dmc_asset_sha256: &'static str,
}

const C5_NTSC: FixtureSpec = FixtureSpec {
    code: "ntsc",
    region: Region::Ntsc,
    model: BaseApuModel::Rp2a03,
    project_path: "verification/m2-c5/fixtures/c5_composition_ntsc.json",
    project_sha256: "e4e68c2f099d765209ef985a76a67250a2ffe06251f93778908e8323503b292b",
    refresh_hz: 60,
    loop_range: (596_590, 1_193_181),
    duration_cycles: 2_088_068,
    dmc_base_address: 0xC000,
    dmc_address_register: 0,
    dmc_length_register: 1,
    dmc_byte_len: 17,
    dmc_asset_key: "assets/samples/60/ntsc.dmc",
    dmc_asset_path: "verification/m2-c5/assets/samples/60/ntsc.dmc",
    dmc_asset_sha256: "8bc2f9347debccbc6296d74931951820dd222e4409283905bbab256206d01a5e",
};

const C5_PAL: FixtureSpec = FixtureSpec {
    code: "pal",
    region: Region::Pal,
    model: BaseApuModel::Rp2a07,
    project_path: "verification/m2-c5/fixtures/c5_composition_pal.json",
    project_sha256: "6421d32509afbf6d8d18825ea281dc0601783585cce0a6d98858cfa70e3bea40",
    refresh_hz: 50,
    loop_range: (665_042, 1_330_085),
    duration_cycles: 2_327_649,
    dmc_base_address: 0xC040,
    dmc_address_register: 1,
    dmc_length_register: 2,
    dmc_byte_len: 33,
    dmc_asset_key: "assets/samples/60/pal.dmc",
    dmc_asset_path: "verification/m2-c5/assets/samples/60/pal.dmc",
    dmc_asset_sha256: "33d2db65b1fa78e26f4e4e50465a7331dfac9f41b3b45202a71b059d5ac70538",
};

const C5_SPECS: [FixtureSpec; 2] = [C5_NTSC, C5_PAL];

#[derive(Debug, Deserialize)]
struct ReferenceInput {
    schema: String,
    schema_version: u32,
    fixture_id: String,
    cases: Vec<ReferenceCase>,
}

#[derive(Debug, Deserialize)]
struct ReferenceCase {
    case_id: String,
    source_project_path: String,
    source_project_sha256: String,
    region: String,
    hardware_model: String,
    operation_count: usize,
    operations: Vec<ReferenceOperation>,
    compiler: ReferenceCompiler,
    dmc_memory: ReferenceDmcMemory,
}

#[derive(Debug, Deserialize)]
struct ReferenceOperation {
    cycle: u64,
    kind: String,
    address: Option<u16>,
    value: Option<u8>,
    open_bus: Option<u8>,
}

#[derive(Debug, Deserialize)]
struct ReferenceCompiler {
    project_revision: u64,
    song_id: u32,
    refresh_hz: u32,
    compiler_version: u32,
    effect_registry_version: u32,
    effect_registry_hash: String,
    driver_reference: ReferenceDriverReference,
    driver_profile_version: u32,
    driver_profile_hash: String,
    driver_source_hash: Option<String>,
    driver_binary_hash: Option<String>,
    compilation_identity_hash: String,
    timeline_content_hash: String,
    duration_cycles: u64,
    loop_range: Option<ReferenceLoopRange>,
    diagnostics: Vec<ReferenceDiagnostic>,
}

#[derive(Debug, Deserialize)]
struct ReferenceDriverReference {
    id: String,
    version: String,
}

#[derive(Debug, Deserialize)]
struct ReferenceLoopRange {
    start: u64,
    end: u64,
}

#[derive(Debug, Deserialize)]
struct ReferenceDiagnostic {
    rule_id: String,
    severity: String,
    message: String,
}

#[derive(Debug, Deserialize)]
struct ReferenceDmcMemory {
    base_address: u16,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct CombinedReferenceInput {
    v1_cases: Vec<CombinedV1Case>,
}

#[derive(Debug, Deserialize)]
struct CombinedV1Case {
    case_id: String,
    declared_end_cycle: u64,
    dmc_image: CombinedV1DmcImage,
    fixture_id: String,
    fixture_observations: Vec<CombinedV1Observation>,
    frame_timer_coincidence_cycles: Vec<u64>,
    hardware_model: String,
    operation_count: usize,
    operations: Vec<CombinedV1Operation>,
    region: String,
    render_window: CombinedV1RenderWindow,
    source_fixture_path: String,
    source_fixture_sha256: String,
}

#[derive(Debug, Deserialize)]
struct CombinedV1DmcImage {
    base_address: u16,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct CombinedV1Operation {
    cycle: u64,
    kind: String,
    address: Option<u16>,
    value: Option<u8>,
    open_bus: Option<u8>,
    label: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CombinedV1Observation {
    cross_model_full_state_checkpoint: bool,
    cycle: u64,
    label: String,
    note: String,
}

#[derive(Debug, Deserialize)]
struct CombinedV1RenderWindow {
    frames: u64,
    loop_enabled: bool,
    rendering_mode: String,
    sample_rate_hz: u32,
    start_cycle: u64,
}

#[derive(Debug, Deserialize)]
struct OriginalV1Fixture {
    schema: String,
    fixture_id: String,
    dmc_image: OriginalV1DmcImage,
    render_window: OriginalV1RenderWindow,
    events: Vec<OriginalV1Event>,
    regions: Vec<OriginalV1Region>,
}

#[derive(Debug, Deserialize)]
struct OriginalV1DmcImage {
    base_address: u16,
    byte_length: usize,
    bytes_hex: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct OriginalV1RenderWindow {
    sample_rate_hz: u32,
    start_cycle: u64,
    rendering_mode: String,
    loop_enabled: bool,
    window_coverage: String,
}

#[derive(Debug, Deserialize)]
struct OriginalV1Event {
    cycle: u64,
    kind: String,
    address: Option<String>,
    value: Option<String>,
    open_bus: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OriginalV1Region {
    region: String,
    declared_end_cycle: u64,
    frames: u64,
    timeline_content_hash: String,
    checkpoints: Vec<OriginalV1Checkpoint>,
}

#[derive(Debug, Deserialize)]
struct OriginalV1Checkpoint {
    label: String,
    cycle: u64,
}

struct ExpectedV1Event {
    cycle: u64,
    kind: &'static str,
    address: Option<u16>,
    value: Option<u8>,
    open_bus: Option<u8>,
}

fn parse_hex_u16(text: &str, context: &str) -> u16 {
    let trimmed = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u16::from_str_radix(trimmed, 16)
        .unwrap_or_else(|error| panic!("invalid hex u16 `{text}` for {context}: {error}"))
}

fn parse_hex_u8(text: &str, context: &str) -> u8 {
    let trimmed = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u8::from_str_radix(trimmed, 16)
        .unwrap_or_else(|error| panic!("invalid hex u8 `{text}` for {context}: {error}"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn repo_path(relative: &str) -> PathBuf {
    repo_root().join(relative)
}

fn read_repo_file(relative: &str) -> Vec<u8> {
    fs::read(repo_path(relative))
        .unwrap_or_else(|error| panic!("failed to read repository file `{relative}`: {error}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn c5_assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (
            "assets/samples/60/source.wav".to_owned(),
            read_repo_file(ASSET_SOURCE_WAV_PATH),
        ),
        (
            "assets/samples/60/ntsc.dmc".to_owned(),
            read_repo_file(C5_NTSC.dmc_asset_path),
        ),
        (
            "assets/samples/60/pal.dmc".to_owned(),
            read_repo_file(C5_PAL.dmc_asset_path),
        ),
    ])
}

fn load_project(spec: FixtureSpec) -> Project {
    let bytes = read_repo_file(spec.project_path);
    serde_json::from_slice(&bytes).unwrap_or_else(|error| {
        panic!(
            "invalid C5 project fixture `{}`: {error}",
            spec.project_path
        )
    })
}

fn compile_project(project: &Project, assets: &BTreeMap<String, Vec<u8>>) -> CompiledSong {
    compile_song(
        project,
        CompilationRequest::with_options(
            project,
            SongId(2),
            strict_driver_profile(),
            CompileOptions::default(),
        ),
        &provisional_effects(),
        assets,
    )
    .expect("C5 fixture must compile with the strict test driver profile")
}

fn model_name(model: BaseApuModel) -> &'static str {
    match model {
        BaseApuModel::Rp2a03 => "rp2a03",
        BaseApuModel::Rp2a07 => "rp2a07",
    }
}

fn row_start_tick(groove: &[u8], ordinal: u64) -> u64 {
    (0..ordinal)
        .map(|row| u64::from(groove[(row as usize) % groove.len()]))
        .sum()
}

fn row_start_cycle(spec: FixtureSpec, ordinal: u64) -> u64 {
    cycles_after_ticks(
        spec.region,
        spec.refresh_hz,
        row_start_tick(&C5_GROOVE, ordinal),
    )
}

fn tick_cycle(spec: FixtureSpec, absolute_tick: u64) -> u64 {
    cycles_after_ticks(spec.region, spec.refresh_hz, absolute_tick)
}

fn pulse_timer(region: Region, midi: u8) -> u16 {
    convert_pulse_note(region, nes_domain::MidiNote(midi))
        .timer
        .expect("pulse fixture note is representable")
}

fn triangle_timer(region: Region, midi: u8) -> u16 {
    convert_triangle_note(region, nes_domain::MidiNote(midi))
        .timer
        .expect("triangle fixture note is representable")
}

fn writes_at(timeline: &Timeline, cycle: u64, address: u16) -> Vec<u8> {
    timeline
        .operations()
        .iter()
        .filter_map(|operation| match &operation.kind {
            ApuOperationKind::Write {
                address: write_address,
                value,
            } if operation.cpu_cycle == cycle && *write_address == address => Some(*value),
            _ => None,
        })
        .collect()
}

fn write_cycles_with_value(timeline: &Timeline, address: u16, value: u8) -> Vec<u64> {
    timeline
        .operations()
        .iter()
        .filter_map(|operation| match &operation.kind {
            ApuOperationKind::Write {
                address: write_address,
                value: write_value,
            } if *write_address == address && *write_value == value => Some(operation.cpu_cycle),
            _ => None,
        })
        .collect()
}

fn last_write_at_or_before(timeline: &Timeline, cycle: u64, address: u16) -> Option<u8> {
    timeline
        .operations()
        .iter()
        .filter_map(|operation| match &operation.kind {
            ApuOperationKind::Write {
                address: write_address,
                value,
            } if operation.cpu_cycle <= cycle && *write_address == address => {
                Some((operation.cpu_cycle, *value))
            }
            _ => None,
        })
        .next_back()
        .map(|(_, value)| value)
}

fn timer_value_at(timeline: &Timeline, cycle: u64, low_address: u16, high_address: u16) -> u16 {
    let low = last_write_at_or_before(timeline, cycle, low_address).unwrap_or(0);
    let high = last_write_at_or_before(timeline, cycle, high_address).unwrap_or(0) & 0x07;
    u16::from(low) | (u16::from(high) << 8)
}

fn timer_write_pairs_at(
    timeline: &Timeline,
    cycle: u64,
    low_address: u16,
    high_address: u16,
) -> Vec<u16> {
    let mut pairs = Vec::new();
    let mut low = None;
    for operation in timeline.operations() {
        if operation.cpu_cycle != cycle {
            continue;
        }
        if let ApuOperationKind::Write { address, value } = &operation.kind {
            if *address == low_address {
                low = Some(*value);
            } else if *address == high_address
                && let Some(low_value) = low.take()
            {
                pairs.push(u16::from(low_value) | ((u16::from(*value) & 0x07) << 8));
            }
        }
    }
    pairs
}

#[derive(Clone, Debug)]
enum ScheduledKind {
    Write { address: u16, value: u8 },
    ReadStatus { open_bus: u8 },
}

#[derive(Clone, Debug)]
struct ScheduledOperation {
    cycle: u64,
    kind: ScheduledKind,
}

fn map_operation_kind(kind: &ApuOperationKind) -> ScheduledKind {
    match kind {
        ApuOperationKind::Write { address, value } => ScheduledKind::Write {
            address: *address,
            value: *value,
        },
        ApuOperationKind::ReadStatus { open_bus } => ScheduledKind::ReadStatus {
            open_bus: *open_bus,
        },
        _ => panic!("unexpected compiled timeline operation kind"),
    }
}

/// Build the operation schedule used for production-path APU driving.
///
/// With looping disabled this is the full sorted timeline through
/// `until_cycle`. With looping enabled it follows the documented engine
/// context schedule: the first pass applies operations before `loop_end` at
/// their original cycles, then repeats operations in `[loop_start, loop_end)`
/// starting at `loop_end` until `until_cycle`.
fn scheduled_operations(
    timeline: &Timeline,
    loop_enabled: bool,
    until_cycle: u64,
) -> Vec<ScheduledOperation> {
    let operations = timeline.operations();
    let mut scheduled = Vec::new();
    if !loop_enabled {
        for operation in operations {
            if operation.cpu_cycle <= until_cycle {
                scheduled.push(ScheduledOperation {
                    cycle: operation.cpu_cycle,
                    kind: map_operation_kind(&operation.kind),
                });
            }
        }
        return scheduled;
    }
    let Some((loop_start, loop_end)) = timeline.loop_range() else {
        return scheduled_operations(timeline, false, until_cycle);
    };
    let loop_start_index = operations.partition_point(|operation| operation.cpu_cycle < loop_start);
    let loop_end_index = operations.partition_point(|operation| operation.cpu_cycle < loop_end);
    for operation in &operations[..loop_end_index] {
        if operation.cpu_cycle <= until_cycle {
            scheduled.push(ScheduledOperation {
                cycle: operation.cpu_cycle,
                kind: map_operation_kind(&operation.kind),
            });
        }
    }
    if loop_start_index >= loop_end_index {
        return scheduled;
    }
    let length = loop_end - loop_start;
    let mut iteration = 1u64;
    'iterations: while let Some(base) = iteration.checked_mul(length) {
        for operation in &operations[loop_start_index..loop_end_index] {
            let Some(mapped_cycle) = base.checked_add(operation.cpu_cycle) else {
                break 'iterations;
            };
            if mapped_cycle > until_cycle {
                break 'iterations;
            }
            scheduled.push(ScheduledOperation {
                cycle: mapped_cycle,
                kind: map_operation_kind(&operation.kind),
            });
        }
        iteration = match iteration.checked_add(1) {
            Some(next) => next,
            None => break,
        };
    }
    scheduled
}

#[derive(Clone, Default)]
struct TimelineMemory {
    base_address: u16,
    bytes: Vec<u8>,
}

impl TimelineMemory {
    fn from_timeline(timeline: &Timeline) -> Self {
        match timeline.dmc_memory() {
            Some(memory) => Self {
                base_address: memory.base_address,
                bytes: memory.bytes.to_vec(),
            },
            None => Self::default(),
        }
    }
}

impl DmcMemory for TimelineMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let Some(offset) = cpu_address.checked_sub(self.base_address) else {
            return 0;
        };
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

#[derive(Clone, Default)]
struct RecordingObserver(Rc<RefCell<Vec<DmcFetch>>>);

impl RecordingObserver {
    fn new() -> (Self, Rc<RefCell<Vec<DmcFetch>>>) {
        let fetches = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&fetches)), fetches)
    }
}

impl DmcFetchObserver for RecordingObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.0.borrow_mut().push(fetch);
    }
}

fn apply_scheduled<M: DmcMemory, D: DmcFetchObserver>(
    apu: &mut Apu<M, D>,
    cycle: u64,
    kind: &ScheduledKind,
) {
    match kind {
        ScheduledKind::Write { address, value } => apu
            .write_register(cycle, *address, *value)
            .expect("compiled register write must be accepted by production APU"),
        ScheduledKind::ReadStatus { open_bus } => {
            let _ = apu
                .read_register(cycle, 0x4015, *open_bus)
                .expect("compiled status read must be accepted by production APU");
        }
    }
}

fn drive_scheduled_operations<M: DmcMemory, D: DmcFetchObserver>(
    apu: &mut Apu<M, D>,
    schedule: &[ScheduledOperation],
    until_cycle: u64,
) {
    for operation in schedule {
        apply_scheduled(apu, operation.cycle, &operation.kind);
    }
    apu.advance_to(until_cycle)
        .expect("production APU advances monotonically through the schedule");
}

#[test]
fn c5_fixtures_match_pinned_provenance_and_compile_to_reference_cases() {
    let reference_bytes = read_repo_file(REFERENCE_INPUT_PATH);
    assert_eq!(
        sha256_hex(&reference_bytes),
        REFERENCE_INPUT_SHA256,
        "C5 reference input fixture hash changed"
    );
    let reference: ReferenceInput =
        serde_json::from_slice(&reference_bytes).expect("valid C5 reference input JSON fixture");
    assert_eq!(reference.schema, "chipcomposer.m2-c5-reference-input.v1");
    assert_eq!(reference.schema_version, 1);
    assert_eq!(reference.fixture_id, "c5_reference_input_v1");
    assert_eq!(reference.cases.len(), C5_SPECS.len());

    assert_eq!(
        sha256_hex(&read_repo_file(ASSET_SOURCE_WAV_PATH)),
        ASSET_SOURCE_WAV_SHA256,
        "source.wav hash changed"
    );
    for spec in C5_SPECS {
        assert_eq!(
            sha256_hex(&read_repo_file(spec.dmc_asset_path)),
            spec.dmc_asset_sha256,
            "DMC converted asset hash changed for {}",
            spec.code
        );
    }
    let assets = c5_assets();
    assert_eq!(
        assets,
        common_assets(),
        "checked-in C5 assets and M3 common helper asset map must match"
    );

    for spec in C5_SPECS {
        let project_bytes = read_repo_file(spec.project_path);
        assert_eq!(
            sha256_hex(&project_bytes),
            spec.project_sha256,
            "C5 source project fixture hash changed for {}",
            spec.code
        );
        let project: Project = serde_json::from_slice(&project_bytes)
            .unwrap_or_else(|error| panic!("valid C5 project `{}`: {error}", spec.project_path));
        assert_eq!(project.hardware.model, spec.model);
        let integrity = validate_integrity(&project);
        assert!(
            integrity.is_valid(),
            "C5 {} source project integrity errors: {:?}",
            spec.code,
            integrity.errors().collect::<Vec<_>>()
        );

        let reference_case = reference
            .cases
            .iter()
            .find(|case| case.case_id == spec.code)
            .unwrap_or_else(|| panic!("reference case `{}` is missing", spec.code));
        assert_eq!(reference_case.source_project_path, spec.project_path);
        assert_eq!(reference_case.source_project_sha256, spec.project_sha256);
        assert_eq!(reference_case.region, spec.code);
        assert_eq!(reference_case.hardware_model, model_name(spec.model));

        let compiled = compile_project(&project, &assets);
        let recompiled = compile_project(&project, &assets);
        assert_eq!(
            compiled, recompiled,
            "C5 {} compilation must be deterministically reproducible",
            spec.code
        );

        let identity = compiled.identity();
        let metadata = compiled.metadata();
        let timeline = compiled.timeline();
        let expected_compiler = &reference_case.compiler;

        assert_eq!(compiled.region(), spec.region);
        assert_eq!(compiled.song(), SongId(expected_compiler.song_id));
        assert_eq!(metadata.song, SongId(expected_compiler.song_id));
        assert_eq!(identity.hardware_model, spec.model);
        assert_eq!(
            identity.project_revision,
            expected_compiler.project_revision
        );
        assert_eq!(metadata.refresh_hz, expected_compiler.refresh_hz);
        assert_eq!(
            identity.compiler_version,
            expected_compiler.compiler_version
        );
        assert_eq!(
            metadata.compiler_version,
            expected_compiler.compiler_version
        );
        assert_eq!(
            identity.effect_registry_version,
            expected_compiler.effect_registry_version
        );
        assert_eq!(
            metadata.effect_registry_version,
            expected_compiler.effect_registry_version
        );
        assert_eq!(
            hex::encode(identity.effect_registry_hash),
            expected_compiler.effect_registry_hash
        );
        assert_eq!(identity.driver.id, expected_compiler.driver_reference.id);
        assert_eq!(
            identity.driver.version,
            expected_compiler.driver_reference.version
        );
        assert_eq!(
            identity.driver_profile_version,
            expected_compiler.driver_profile_version
        );
        assert_eq!(
            metadata.driver_profile_version,
            expected_compiler.driver_profile_version
        );
        assert_eq!(
            hex::encode(identity.driver_profile_hash),
            expected_compiler.driver_profile_hash
        );
        assert_eq!(
            identity.driver_source_hash.map(hex::encode),
            expected_compiler.driver_source_hash
        );
        assert_eq!(
            identity.driver_binary_hash.map(hex::encode),
            expected_compiler.driver_binary_hash
        );
        assert_eq!(
            hex::encode(identity.content_hash),
            expected_compiler.compilation_identity_hash
        );
        assert_eq!(
            hex::encode(identity.timeline_hash),
            expected_compiler.timeline_content_hash
        );
        assert_eq!(
            hex::encode(timeline.content_hash()),
            expected_compiler.timeline_content_hash
        );
        assert_eq!(
            compiled.duration_cycles(),
            expected_compiler.duration_cycles
        );
        assert_eq!(metadata.duration_cycles, expected_compiler.duration_cycles);
        let expected_loop_range = expected_compiler
            .loop_range
            .as_ref()
            .map(|range| (range.start, range.end));
        assert_eq!(compiled.loop_range(), expected_loop_range);
        assert_eq!(timeline.loop_range(), expected_loop_range);

        assert_eq!(
            compiled.diagnostics().len(),
            expected_compiler.diagnostics.len(),
            "C5 {} diagnostic count mismatch",
            spec.code
        );
        for (observed, expected) in compiled
            .diagnostics()
            .iter()
            .zip(&expected_compiler.diagnostics)
        {
            assert_eq!(observed.rule_id.0, expected.rule_id);
            assert_eq!(observed.message, expected.message);
            let observed_severity = match observed.severity {
                nes_domain::Severity::Info => "info",
                nes_domain::Severity::Warning => "warning",
                nes_domain::Severity::Error => "error",
            };
            assert_eq!(observed_severity, expected.severity);
        }

        assert_eq!(
            reference_case.operation_count,
            reference_case.operations.len()
        );
        assert_eq!(
            timeline.operations().len(),
            reference_case.operation_count,
            "C5 {} operation count mismatch",
            spec.code
        );
        for (index, (observed, expected)) in timeline
            .operations()
            .iter()
            .zip(&reference_case.operations)
            .enumerate()
        {
            let (kind, address, value, open_bus) = match &observed.kind {
                ApuOperationKind::Write { address, value } => {
                    ("write", Some(*address), Some(*value), None)
                }
                ApuOperationKind::ReadStatus { open_bus } => {
                    ("read_status", None, None, Some(*open_bus))
                }
                _ => ("unexpected", None, None, None),
            };
            assert_eq!(
                observed.cpu_cycle, expected.cycle,
                "C5 {} operation {index} cycle mismatch",
                spec.code
            );
            assert_eq!(
                kind, expected.kind,
                "C5 {} operation {index} kind mismatch",
                spec.code
            );
            assert_eq!(
                address, expected.address,
                "C5 {} operation {index} address mismatch",
                spec.code
            );
            assert_eq!(
                value, expected.value,
                "C5 {} operation {index} value mismatch",
                spec.code
            );
            assert_eq!(
                open_bus, expected.open_bus,
                "C5 {} operation {index} open_bus mismatch",
                spec.code
            );
        }

        let dmc_memory = timeline
            .dmc_memory()
            .unwrap_or_else(|| panic!("C5 {} timeline lacks DMC memory", spec.code));
        assert_eq!(
            dmc_memory.base_address,
            reference_case.dmc_memory.base_address
        );
        assert_eq!(
            hex::encode(dmc_memory.bytes.as_ref()),
            reference_case.dmc_memory.bytes_hex
        );
        let memory_sha = sha256_hex(dmc_memory.bytes.as_ref());
        assert_eq!(memory_sha, reference_case.dmc_memory.sha256);
        assert_eq!(memory_sha, spec.dmc_asset_sha256);
        assert_eq!(dmc_memory.bytes.len(), spec.dmc_byte_len);
        assert_eq!(dmc_memory.base_address, spec.dmc_base_address);
    }
}

#[test]
fn c5_comp1_v1_reference_input_reproduces_unchanged_v1_fixture_and_production_read() {
    assert_eq!(
        sha256_hex(&read_repo_file(V1_COMPOSITION_FIXTURE_PATH)),
        V1_COMPOSITION_FIXTURE_SHA256,
        "original v1 representative composition fixture hash changed"
    );
    assert_eq!(
        sha256_hex(&read_repo_file(COMP1_REFERENCE_INPUT_PATH)),
        COMP1_REFERENCE_INPUT_SHA256,
        "combined COMP-1 reference input fixture hash changed"
    );
    let base_bytes = read_repo_file(REFERENCE_INPUT_PATH);
    assert_eq!(
        sha256_hex(&base_bytes),
        REFERENCE_INPUT_SHA256,
        "base compiled-only C5 reference input hash changed"
    );
    let combined_bytes = read_repo_file(COMP1_REFERENCE_INPUT_PATH);
    let base_value: serde_json::Value =
        serde_json::from_slice(&base_bytes).expect("valid base C5 reference input JSON");
    let combined_value: serde_json::Value = serde_json::from_slice(&combined_bytes)
        .expect("valid combined COMP-1 reference input JSON");
    assert_eq!(combined_value["fixture_id"], base_value["fixture_id"]);
    assert_eq!(combined_value["schema"], base_value["schema"]);
    assert_eq!(
        combined_value["schema_version"],
        base_value["schema_version"]
    );
    assert_eq!(combined_value["description"], base_value["description"]);
    assert_eq!(combined_value["provenance"], base_value["provenance"]);
    assert_eq!(
        combined_value["reference_config"],
        base_value["reference_config"]
    );
    assert_eq!(
        combined_value["cases"], base_value["cases"],
        "combined COMP-1 input must preserve compiled cases evidence exactly"
    );

    let original_bytes = read_repo_file(V1_COMPOSITION_FIXTURE_PATH);
    let original: OriginalV1Fixture = serde_json::from_slice(&original_bytes)
        .expect("valid original m2_representative_composition_v1 fixture JSON");
    let combined: CombinedReferenceInput = serde_json::from_slice(&combined_bytes)
        .expect("valid combined COMP-1 reference input JSON");
    assert_eq!(original.schema, "chipcomposer.m2-manual-composition.v1");
    assert_eq!(original.fixture_id, "m2_representative_composition_v1");
    assert_eq!(original.render_window.sample_rate_hz, 44_100);
    assert_eq!(original.render_window.start_cycle, 0);
    assert_eq!(original.render_window.rendering_mode, "Trace");
    assert!(!original.render_window.loop_enabled);
    assert!(
        original
            .render_window
            .window_coverage
            .contains("minimum integer frame count")
    );
    assert_eq!(original.dmc_image.base_address, 49_152);
    assert_eq!(original.dmc_image.byte_length, 33);
    let original_dmc_bytes = hex::decode(&original.dmc_image.bytes_hex)
        .expect("original v1 DMC image bytes must be valid hex");
    assert_eq!(original_dmc_bytes.len(), 33);
    assert_eq!(sha256_hex(&original_dmc_bytes), V1_DMC_SHA256);
    assert_eq!(original.dmc_image.sha256, V1_DMC_SHA256);

    assert_eq!(original.events.len(), 110);
    let expected_events: Vec<ExpectedV1Event> = original
        .events
        .iter()
        .map(|event| match event.kind.as_str() {
            "write" => ExpectedV1Event {
                cycle: event.cycle,
                kind: "write",
                address: Some(parse_hex_u16(
                    event
                        .address
                        .as_deref()
                        .expect("v1 write event address present"),
                    "v1 write event address",
                )),
                value: Some(parse_hex_u8(
                    event
                        .value
                        .as_deref()
                        .expect("v1 write event value present"),
                    "v1 write event value",
                )),
                open_bus: None,
            },
            "read_status" => ExpectedV1Event {
                cycle: event.cycle,
                kind: "read_status",
                address: None,
                value: None,
                open_bus: Some(parse_hex_u8(
                    event
                        .open_bus
                        .as_deref()
                        .expect("v1 status read open_bus present"),
                    "v1 status read open_bus",
                )),
            },
            other => panic!("unexpected original v1 event kind `{other}`"),
        })
        .collect();
    let write_count = original
        .events
        .iter()
        .filter(|event| event.kind == "write")
        .count();
    let read_events: Vec<&OriginalV1Event> = original
        .events
        .iter()
        .filter(|event| event.kind == "read_status")
        .collect();
    assert_eq!(write_count, 109);
    assert_eq!(read_events.len(), 1);
    assert_eq!(read_events[0].cycle, 2_500_000);
    assert_eq!(read_events[0].open_bus.as_deref(), Some("0x20"));
    let distinct_cycles: BTreeSet<u64> = original.events.iter().map(|event| event.cycle).collect();
    assert_eq!(distinct_cycles.len(), 15);
    assert_eq!(
        distinct_cycles.into_iter().collect::<Vec<_>>(),
        vec![
            0, 200_000, 400_000, 600_000, 800_000, 1_000_000, 1_200_000, 1_400_000, 1_600_000,
            1_800_000, 2_000_000, 2_200_000, 2_400_000, 2_450_000, 2_500_000,
        ]
    );
    let mut counts_by_cycle: BTreeMap<u64, usize> = BTreeMap::new();
    for event in &original.events {
        *counts_by_cycle.entry(event.cycle).or_default() += 1;
    }
    assert_eq!(counts_by_cycle.get(&0), Some(&19));
    assert_eq!(
        original
            .events
            .iter()
            .take(19)
            .filter(|event| event.cycle == 0)
            .count(),
        19
    );

    assert_eq!(combined.v1_cases.len(), 2);
    let region_specs = [
        (
            "v1_ntsc",
            "ntsc",
            "rp2a03",
            Region::Ntsc,
            64_064u64,
            vec![2_341_657u64, 2_349_115, 2_356_573, 2_364_031],
        ),
        ("v1_pal", "pal", "rp2a07", Region::Pal, 68_964, Vec::new()),
    ];
    for (case_id, region_name, hardware_model, region, expected_frames, expected_coincidence) in
        region_specs
    {
        let v1_case = combined
            .v1_cases
            .iter()
            .find(|case| case.case_id == case_id)
            .unwrap_or_else(|| panic!("combined v1 case `{case_id}` is missing"));
        assert_eq!(v1_case.fixture_id, "m2_representative_composition_v1");
        assert_eq!(v1_case.source_fixture_path, V1_COMPOSITION_FIXTURE_PATH);
        assert_eq!(v1_case.source_fixture_sha256, V1_COMPOSITION_FIXTURE_SHA256);
        assert_eq!(v1_case.declared_end_cycle, 2_600_000);
        assert_eq!(v1_case.operation_count, 110);
        assert_eq!(v1_case.region, region_name);
        assert_eq!(v1_case.hardware_model, hardware_model);
        assert_eq!(v1_case.frame_timer_coincidence_cycles, expected_coincidence);
        assert!(
            v1_case
                .frame_timer_coincidence_cycles
                .iter()
                .all(|cycle| *cycle < v1_case.declared_end_cycle)
        );
        assert_eq!(v1_case.dmc_image.base_address, 49_152);
        assert_eq!(v1_case.dmc_image.sha256, V1_DMC_SHA256);
        let case_dmc_bytes = hex::decode(&v1_case.dmc_image.bytes_hex)
            .expect("combined v1 DMC image bytes must be valid hex");
        assert_eq!(case_dmc_bytes.len(), 33);
        assert_eq!(case_dmc_bytes, original_dmc_bytes);
        assert_eq!(sha256_hex(&case_dmc_bytes), V1_DMC_SHA256);

        assert_eq!(v1_case.render_window.sample_rate_hz, 44_100);
        assert_eq!(v1_case.render_window.start_cycle, 0);
        assert_eq!(v1_case.render_window.rendering_mode, "Trace");
        assert!(!v1_case.render_window.loop_enabled);
        assert_eq!(v1_case.render_window.frames, expected_frames);
        assert_eq!(
            original.render_window.sample_rate_hz,
            v1_case.render_window.sample_rate_hz
        );
        assert_eq!(
            original.render_window.start_cycle,
            v1_case.render_window.start_cycle
        );
        assert_eq!(
            original.render_window.rendering_mode,
            v1_case.render_window.rendering_mode
        );
        assert_eq!(
            original.render_window.loop_enabled,
            v1_case.render_window.loop_enabled
        );

        let original_region = original
            .regions
            .iter()
            .find(|existing| existing.region == region_name)
            .unwrap_or_else(|| panic!("original v1 region `{region_name}` is missing"));
        assert_eq!(original_region.declared_end_cycle, 2_600_000);
        assert_eq!(original_region.frames, expected_frames);
        assert_eq!(original_region.frames, v1_case.render_window.frames);
        let original_observations: Vec<(String, u64)> = original_region
            .checkpoints
            .iter()
            .map(|checkpoint| (checkpoint.label.clone(), checkpoint.cycle))
            .collect();
        let combined_observations: Vec<(String, u64)> = v1_case
            .fixture_observations
            .iter()
            .map(|observation| (observation.label.clone(), observation.cycle))
            .collect();
        assert_eq!(combined_observations, original_observations);
        assert_eq!(
            v1_case
                .fixture_observations
                .iter()
                .map(|observation| observation.cross_model_full_state_checkpoint)
                .collect::<Vec<_>>(),
            vec![false, true, true, true, true]
        );
        assert!(
            v1_case
                .fixture_observations
                .iter()
                .filter(|observation| observation.cross_model_full_state_checkpoint)
                .all(|observation| observation.cycle >= 4)
        );
        let cycle0_observation = v1_case
            .fixture_observations
            .iter()
            .find(|observation| observation.cycle == 0)
            .expect("cycle0 setup observation present");
        assert_eq!(cycle0_observation.label, "cycle0_setup");
        assert!(!cycle0_observation.cross_model_full_state_checkpoint);
        assert!(cycle0_observation.note.contains("pending window"));
        assert!(
            v1_case
                .fixture_observations
                .iter()
                .filter(|observation| observation.cycle < 4)
                .all(|observation| observation.cycle == 0
                    && observation.label == "cycle0_setup"
                    && !observation.cross_model_full_state_checkpoint)
        );

        assert_eq!(v1_case.operations.len(), 110);
        assert_eq!(v1_case.operation_count, 110);
        let mut combined_counts_by_cycle: BTreeMap<u64, usize> = BTreeMap::new();
        for operation in &v1_case.operations {
            *combined_counts_by_cycle.entry(operation.cycle).or_default() += 1;
        }
        assert_eq!(combined_counts_by_cycle, counts_by_cycle);
        assert!(
            v1_case
                .operations
                .iter()
                .take(19)
                .all(|operation| operation.cycle == 0)
        );
        assert_eq!(v1_case.operations[19].cycle, 200_000);
        let mut combined_writes = 0usize;
        let mut combined_reads = 0usize;
        for (index, (operation, expected)) in
            v1_case.operations.iter().zip(&expected_events).enumerate()
        {
            assert_eq!(
                operation.cycle, expected.cycle,
                "combined {case_id} operation {index} cycle mismatch"
            );
            if expected.kind == "write" {
                assert_eq!(operation.kind, "write");
                assert_eq!(operation.address, expected.address);
                assert_eq!(operation.value, expected.value);
                assert_eq!(operation.open_bus, expected.open_bus);
                assert_eq!(operation.label, None);
                combined_writes += 1;
            } else {
                assert_eq!(expected.kind, "read_status");
                assert_eq!(operation.kind, "read");
                assert_eq!(
                    operation.address,
                    Some(0x4015),
                    "combined read operation carries the $4015 status address"
                );
                assert_eq!(operation.value, None);
                assert_eq!(operation.open_bus, expected.open_bus);
                assert_eq!(operation.label.as_deref(), Some("v1_status_read_2500000"));
                assert_eq!(operation.cycle, 2_500_000);
                assert_eq!(operation.open_bus, Some(0x20));
                combined_reads += 1;
            }
        }
        assert_eq!((combined_writes, combined_reads), (109, 1));

        let mut builder = Timeline::builder(region);
        for event in &original.events {
            match event.kind.as_str() {
                "write" => {
                    let address = parse_hex_u16(
                        event
                            .address
                            .as_deref()
                            .expect("v1 write event address present"),
                        "v1 production timeline write address",
                    );
                    let value = parse_hex_u8(
                        event
                            .value
                            .as_deref()
                            .expect("v1 write event value present"),
                        "v1 production timeline write value",
                    );
                    builder.write(event.cycle, address, value);
                }
                "read_status" => {
                    let open_bus = parse_hex_u8(
                        event
                            .open_bus
                            .as_deref()
                            .expect("v1 status read open_bus present"),
                        "v1 production timeline status open_bus",
                    );
                    builder.read_status(event.cycle, open_bus);
                }
                other => panic!("unexpected original v1 event kind `{other}`"),
            }
        }
        builder.dmc_memory(original.dmc_image.base_address, original_dmc_bytes.clone());
        let timeline = builder
            .build()
            .expect("production TimelineBuilder accepts the v1 fixture schedule and DMC image");
        assert_eq!(timeline.region(), region);
        assert_eq!(timeline.operations().len(), 110);
        assert_eq!(timeline.loop_range(), None);
        assert_eq!(
            hex::encode(timeline.content_hash()),
            original_region.timeline_content_hash,
            "production v1 timeline must reproduce the unchanged {region_name} fixture hash"
        );
        let timeline_dmc = timeline
            .dmc_memory()
            .expect("production v1 timeline preserves the DMC image");
        assert_eq!(timeline_dmc.base_address, 49_152);
        assert_eq!(timeline_dmc.bytes.len(), 33);
        assert_eq!(timeline_dmc.bytes.as_ref(), original_dmc_bytes.as_slice());
        assert_eq!(sha256_hex(timeline_dmc.bytes.as_ref()), V1_DMC_SHA256);

        let mut cycle0_operations = 0usize;
        for (index, (operation, expected)) in timeline
            .operations()
            .iter()
            .zip(&expected_events)
            .enumerate()
        {
            assert_eq!(
                operation.cpu_cycle, expected.cycle,
                "production v1 operation {index} cycle mismatch"
            );
            match &operation.kind {
                ApuOperationKind::Write { address, value } => {
                    assert_eq!(expected.kind, "write");
                    assert_eq!(Some(*address), expected.address);
                    assert_eq!(Some(*value), expected.value);
                    assert_eq!(expected.open_bus, None);
                }
                ApuOperationKind::ReadStatus { open_bus } => {
                    assert_eq!(expected.kind, "read_status");
                    assert_eq!(expected.address, None);
                    assert_eq!(expected.value, None);
                    assert_eq!(Some(*open_bus), expected.open_bus);
                }
                _ => panic!("unexpected production timeline operation kind"),
            }
            if operation.cpu_cycle == 0 {
                cycle0_operations += 1;
            }
        }
        assert_eq!(cycle0_operations, 19);
        assert_eq!(counts_by_cycle.get(&0), Some(&cycle0_operations));

        let only_4017: Vec<(u64, u8)> = timeline
            .operations()
            .iter()
            .filter_map(|operation| match &operation.kind {
                ApuOperationKind::Write {
                    address: 0x4017,
                    value,
                } => Some((operation.cpu_cycle, *value)),
                _ => None,
            })
            .collect();
        assert_eq!(only_4017, vec![(0, 0x40)]);
        let read_cycles: Vec<u64> = timeline
            .operations()
            .iter()
            .filter_map(|operation| match &operation.kind {
                ApuOperationKind::ReadStatus { .. } => Some(operation.cpu_cycle),
                _ => None,
            })
            .collect();
        assert_eq!(read_cycles, vec![2_500_000]);
        assert!(read_cycles.iter().all(|cycle| *cycle >= 4));
        assert!(
            timeline
                .operations()
                .iter()
                .filter(|operation| operation.cpu_cycle < 4)
                .all(|operation| matches!(operation.kind, ApuOperationKind::Write { .. }))
        );
        let only_4011: Vec<(u64, u8)> = timeline
            .operations()
            .iter()
            .filter_map(|operation| match &operation.kind {
                ApuOperationKind::Write {
                    address: 0x4011,
                    value,
                } => Some((operation.cpu_cycle, *value)),
                _ => None,
            })
            .collect();
        assert_eq!(only_4011, vec![(0, 0x40), (2_450_000, 0x00)]);

        let mut probe = Apu::new(region);
        probe
            .write_register(0, 0x4017, 0x40)
            .expect("production APU accepts the v1 $4017 write");
        assert_eq!(
            probe.digital_state().frame.pending_write_cycle,
            Some(4),
            "v1 $4017=0x40 at cycle 0 must have effective cycle 4"
        );
        probe
            .advance_to(4)
            .expect("production APU advances to the $4017 effective cycle");
        let probe_frame = probe.digital_state().frame;
        assert_eq!(probe_frame.pending_write_cycle, None);
        assert_eq!(probe_frame.mode, FrameMode::FourStep);
        assert!(probe_frame.irq_inhibit);
        assert_eq!(probe_frame.cycle_in_frame, 0);

        let mut apu = Apu::with_dmc_memory(
            region,
            TimelineMemory::from_timeline(&timeline),
            NullDmaObserver,
        );
        let mut observed_reads = Vec::new();
        for operation in timeline.operations() {
            match &operation.kind {
                ApuOperationKind::Write { address, value } => {
                    apu.write_register(operation.cpu_cycle, *address, *value)
                        .expect("production APU accepts v1 register write");
                }
                ApuOperationKind::ReadStatus { open_bus } => {
                    let status = apu
                        .read_register(operation.cpu_cycle, 0x4015, *open_bus)
                        .expect("production APU accepts v1 status read");
                    observed_reads.push((operation.cpu_cycle, *open_bus, status));
                }
                _ => panic!("unexpected production timeline operation kind"),
            }
        }
        assert_eq!(observed_reads, vec![(2_500_000, 0x20, 0x20)]);
        assert_eq!(apu.last_cycle(), 2_500_000);
    }
}

#[test]
fn c5_source_and_compiled_cover_all_channels_constructs_and_outputs() {
    let assets = c5_assets();
    for spec in C5_SPECS {
        let project = load_project(spec);
        let compiled = compile_project(&project, &assets);
        let timeline = compiled.timeline();

        let pattern_channels: BTreeSet<Channel> = project
            .patterns
            .iter()
            .map(|pattern| pattern.channel)
            .collect();
        assert_eq!(
            pattern_channels,
            Channel::ALL.into_iter().collect::<BTreeSet<_>>(),
            "C5 {} source patterns must cover all five channels",
            spec.code
        );
        let instrument_kinds: BTreeSet<&'static str> = project
            .instruments
            .iter()
            .map(|instrument| match instrument.parameters.kind() {
                InstrumentKind::Pulse => "pulse",
                InstrumentKind::Triangle => "triangle",
                InstrumentKind::Noise => "noise",
                InstrumentKind::Dmc => "dmc",
            })
            .collect();
        assert_eq!(
            instrument_kinds,
            BTreeSet::from(["pulse", "triangle", "noise", "dmc"]),
            "C5 {} source instruments must cover all four channel families",
            spec.code
        );
        for channel in Channel::ALL {
            assert!(
                project
                    .instruments
                    .iter()
                    .any(|instrument| instrument.parameters.supports_channel(channel)),
                "C5 {} source instruments must include a {channel} instrument",
                spec.code
            );
        }

        let mut written_addresses = BTreeSet::new();
        for operation in timeline.operations() {
            if let ApuOperationKind::Write { address, .. } = &operation.kind {
                written_addresses.insert(*address);
            }
        }
        for address in [
            0x4000, 0x4001, 0x4002, 0x4003, // pulse 1
            0x4004, 0x4005, 0x4006, 0x4007, // pulse 2
            0x4008, 0x400A, 0x400B, // triangle
            0x400C, 0x400E, 0x400F, // noise
            0x4010, 0x4011, 0x4012, 0x4013, 0x4015, // DMC
        ] {
            assert!(
                written_addresses.contains(&address),
                "C5 {} compiled timeline lacks channel-register write {address:#06x}",
                spec.code
            );
        }

        let mut has_chromatic = false;
        let mut has_noise_note = false;
        let mut has_dmc_note = false;
        let mut has_cut = false;
        let mut has_release = false;
        let mut has_legato = false;
        let mut has_rest_with_effects = false;
        let mut has_empty_row_gap = false;
        let mut has_volume_set = false;
        let mut has_driver_offset = false;
        for pattern in &project.patterns {
            if (pattern.rows.len() as u32) < pattern.row_count {
                has_empty_row_gap = true;
            }
            for row in &pattern.rows {
                if let Some(note) = &row.note {
                    match note.value {
                        NoteValue::Chromatic { .. } => has_chromatic = true,
                        NoteValue::Noise { .. } => has_noise_note = true,
                        NoteValue::Dmc { .. } => has_dmc_note = true,
                        NoteValue::Cut => has_cut = true,
                        NoteValue::Release => has_release = true,
                    }
                    if note.articulation == Articulation::Legato {
                        has_legato = true;
                    }
                } else if !row.effects.is_empty() {
                    has_rest_with_effects = true;
                }
                match &row.volume {
                    Some(VolumeOperation::Set { .. }) => has_volume_set = true,
                    Some(VolumeOperation::DriverOffset { .. }) => has_driver_offset = true,
                    None => {}
                }
            }
        }
        assert!(
            has_chromatic,
            "C5 {} source lacks chromatic notes",
            spec.code
        );
        assert!(has_noise_note, "C5 {} source lacks noise notes", spec.code);
        assert!(has_dmc_note, "C5 {} source lacks DMC notes", spec.code);
        assert!(has_cut, "C5 {} source lacks explicit cuts", spec.code);
        assert!(
            has_release,
            "C5 {} source lacks explicit releases",
            spec.code
        );
        assert!(
            has_legato,
            "C5 {} source lacks legato articulation",
            spec.code
        );
        assert!(
            has_rest_with_effects,
            "C5 {} source lacks no-note rows carrying only effects",
            spec.code
        );
        assert!(
            has_empty_row_gap,
            "C5 {} source lacks omitted empty rows",
            spec.code
        );
        assert!(
            has_volume_set,
            "C5 {} source lacks explicit volume set",
            spec.code
        );
        assert!(
            has_driver_offset,
            "C5 {} source lacks driver-offset volume",
            spec.code
        );

        let row4 = row_start_cycle(spec, 4);
        assert_eq!(writes_at(timeline, row4, 0x4004), vec![0x53]);
        assert_eq!(writes_at(timeline, row4, 0x400C), vec![0x36]);
        assert_eq!(
            writes_at(timeline, row_start_cycle(spec, 8), 0x4004),
            vec![0x50]
        );
        assert_eq!(
            writes_at(timeline, row_start_cycle(spec, 8), 0x400C),
            vec![0x10]
        );
        assert_eq!(writes_at(timeline, row4, 0x4008), vec![0x00]);
        assert_eq!(
            writes_at(timeline, row_start_cycle(spec, 8), 0x4015),
            vec![0x0F]
        );
        let row8_pulse1_controls = writes_at(timeline, row_start_cycle(spec, 8), 0x4000);
        assert!(
            row8_pulse1_controls.contains(&0xB9),
            "C5 {} explicit volume.set(9) write missing at row 8: {row8_pulse1_controls:?}",
            spec.code
        );
        assert_eq!(
            timer_value_at(timeline, row_start_cycle(spec, 8), 0x4002, 0x4003,),
            pulse_timer(spec.region, 67),
            "C5 {} legato pulse-1 row-8 note timer mismatch",
            spec.code
        );

        for row_ordinal in [1u64, 2, 3] {
            let cycle = row_start_cycle(spec, row_ordinal);
            for address in [
                0x4004, 0x4005, 0x4006, 0x4007, 0x4008, 0x400C, 0x400E, 0x400F, 0x4010,
            ] {
                assert!(
                    writes_at(timeline, cycle, address).is_empty(),
                    "C5 {} omitted empty row {row_ordinal} unexpectedly wrote {address:#06x}",
                    spec.code
                );
            }
        }

        let diagnostics = compiled.diagnostics();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].rule_id.0, "COMPILER-VOLUME-DRIVER-OFFSET");
        assert_eq!(diagnostics[0].severity, nes_domain::Severity::Warning);
        assert!(diagnostics[0].message.contains("relative volume"));

        // Drive production APU with the compiled operation log and DMC image,
        // sampling all channel digital outputs over the full unlooped song.
        let schedule = scheduled_operations(timeline, false, compiled.duration_cycles());
        let mut by_cycle: BTreeMap<u64, Vec<ScheduledKind>> = BTreeMap::new();
        for operation in &schedule {
            by_cycle
                .entry(operation.cycle)
                .or_default()
                .push(operation.kind.clone());
        }
        let mut checkpoints: BTreeSet<u64> = by_cycle.keys().copied().collect();
        let mut cycle = 0u64;
        while cycle <= compiled.duration_cycles() {
            checkpoints.insert(cycle);
            cycle = cycle.saturating_add(2048);
        }
        let mut apu = Apu::with_dmc_memory(
            spec.region,
            TimelineMemory::from_timeline(timeline),
            NullDmaObserver,
        );
        let mut pulse1_values = BTreeSet::new();
        let mut pulse2_values = BTreeSet::new();
        let mut triangle_values = BTreeSet::new();
        let mut noise_values = BTreeSet::new();
        let mut dmc_values = BTreeSet::new();
        for checkpoint in checkpoints {
            apu.advance_to(checkpoint)
                .expect("production APU advances through sampled C5 song");
            if let Some(operations) = by_cycle.get(&checkpoint) {
                for kind in operations {
                    apply_scheduled(&mut apu, checkpoint, kind);
                }
            }
            let state = apu.digital_state();
            pulse1_values.insert(state.pulse1.output);
            pulse2_values.insert(state.pulse2.output);
            triangle_values.insert(state.triangle.output);
            noise_values.insert(state.noise.output);
            dmc_values.insert(state.dmc.output_level);
        }
        for (channel, values) in [
            ("pulse1", &pulse1_values),
            ("pulse2", &pulse2_values),
            ("triangle", &triangle_values),
            ("noise", &noise_values),
            ("dmc", &dmc_values),
        ] {
            assert!(
                values.iter().any(|value| *value != 0),
                "C5 {} channel {channel} never produced nonzero digital output",
                spec.code
            );
            assert!(
                values.len() > 1,
                "C5 {} channel {channel} produced no digital output transitions: {values:?}",
                spec.code
            );
        }
    }
}

#[test]
fn c5_macros_groove_row_midi54_and_strict_effects_compile_to_expected_writes() {
    for spec in C5_SPECS {
        let project = load_project(spec);
        let compiled = compile_project(&project, &c5_assets());
        let timeline = compiled.timeline();
        let region = spec.region;

        let song = project
            .songs
            .iter()
            .find(|song| song.id == SongId(2))
            .expect("C5 song 2 present");
        assert_eq!(song.timing.ticks_per_row, C5_GROOVE.to_vec());
        assert_eq!(
            row_start_tick(&song.timing.ticks_per_row, C5_FULL_ROW_ORDINAL),
            C5_FULL_TICK_COUNT
        );

        let instrument40 = project
            .instruments
            .iter()
            .find(|instrument| instrument.id == nes_domain::InstrumentId(40))
            .expect("pulse instrument 40 present");
        let sequences = &instrument40.sequences;
        assert_eq!(
            sequences.volume.as_ref().map(|s| s.steps.as_slice()),
            Some([15u8, 8, 0].as_slice())
        );
        assert_eq!(
            sequences
                .duty
                .as_ref()
                .map(|s| s.steps.iter().map(|step| step.0).collect::<Vec<_>>()),
            Some(vec![2, 1])
        );
        assert_eq!(
            sequences.arpeggio.as_ref().map(|s| s
                .steps
                .iter()
                .map(|step| step.0)
                .collect::<Vec<_>>()),
            Some(vec![0, 4, 7])
        );
        assert_eq!(
            sequences.pitch.as_ref().map(|s| s.steps.as_slice()),
            Some([0i16, -1, 1].as_slice())
        );
        assert_eq!(sequences.volume.as_ref().map(|s| s.speed_ticks), Some(2));
        assert_eq!(
            sequences.volume.as_ref().and_then(|s| s.loop_point),
            Some(1)
        );
        assert_eq!(
            sequences.volume.as_ref().and_then(|s| s.release_point),
            Some(2)
        );
        assert_eq!(sequences.duty.as_ref().map(|s| s.speed_ticks), Some(1));
        assert_eq!(sequences.duty.as_ref().and_then(|s| s.loop_point), Some(0));
        assert_eq!(sequences.arpeggio.as_ref().map(|s| s.speed_ticks), Some(1));
        assert_eq!(
            sequences.arpeggio.as_ref().and_then(|s| s.release_point),
            Some(1)
        );
        assert_eq!(sequences.pitch.as_ref().map(|s| s.speed_ticks), Some(3));
        assert_eq!(sequences.pitch.as_ref().and_then(|s| s.loop_point), Some(0));

        let effect_ids: BTreeSet<String> = project
            .patterns
            .iter()
            .flat_map(|pattern| pattern.rows.iter())
            .flat_map(|row| row.effects.iter())
            .map(|effect| effect.effect.0.clone())
            .collect();
        for expected in [
            "pitch.slide_up",
            "pitch.slide_down",
            "pitch.bend",
            "volume.set",
        ] {
            assert!(
                effect_ids.contains(expected),
                "C5 {} source patterns lack effect `{expected}`",
                spec.code
            );
        }

        let pattern6 = project
            .patterns
            .iter()
            .find(|pattern| pattern.id == nes_domain::PatternId(6))
            .expect("triangle pattern 6 present");
        let triangle_row8 = pattern6
            .rows
            .iter()
            .find(|row| row.row == nes_domain::RowIndex(8))
            .expect("triangle pattern row 8 present");
        assert!(matches!(
            triangle_row8.note.as_ref().map(|note| &note.value),
            Some(NoteValue::Chromatic {
                midi: nes_domain::MidiNote(54)
            })
        ));
        assert_eq!(
            triangle_row8.note.as_ref().map(|note| note.articulation),
            Some(Articulation::Legato)
        );

        let pulse_base = pulse_timer(region, 60);
        let pulse_to_64 = pulse_timer(region, 64);
        let pulse_to_67 = pulse_timer(region, 67);
        let row0_tick_controls = [0xBFu8, 0x7F, 0xB8];
        let row0_tick_timbres = [60u8, 64, 67];
        for occurrence in [0u64, 16, 24] {
            let start_tick = row_start_tick(&C5_GROOVE, occurrence);
            for tick in 0..3u64 {
                let cycle = tick_cycle(spec, start_tick + tick);
                let controls = writes_at(timeline, cycle, 0x4000);
                assert_eq!(
                    controls.last().copied(),
                    Some(row0_tick_controls[tick as usize]),
                    "C5 {} pulse1 macro control mismatch at ordinal {occurrence} tick {tick}: {controls:?}",
                    spec.code
                );
                assert_eq!(
                    timer_value_at(timeline, cycle, 0x4002, 0x4003),
                    pulse_timer(region, row0_tick_timbres[tick as usize]),
                    "C5 {} pulse1 macro timer mismatch at ordinal {occurrence} tick {tick}",
                    spec.code
                );
            }
        }
        let tick0 = tick_cycle(spec, 0);
        let tick1 = tick_cycle(spec, 1);
        let tick2 = tick_cycle(spec, 2);
        assert_eq!(
            timer_write_pairs_at(timeline, tick0, 0x4002, 0x4003),
            vec![
                pulse_base,
                pulse_base + 1,
                pulse_base,
                pulse_base - 4,
                pulse_base
            ],
            "C5 {} pulse1 row-0 tick-0 slide/bend writes mismatch",
            spec.code
        );
        assert_eq!(
            timer_write_pairs_at(timeline, tick1, 0x4002, 0x4003),
            vec![pulse_base + 1, pulse_base, pulse_base - 4, pulse_to_64],
            "C5 {} pulse1 row-0 tick-1 sustained slide/bend writes mismatch",
            spec.code
        );
        assert_eq!(
            timer_write_pairs_at(timeline, tick2, 0x4002, 0x4003),
            vec![pulse_to_64 + 1, pulse_to_64, pulse_to_64 - 4, pulse_to_67],
            "C5 {} pulse1 row-0 tick-2 sustained slide/bend writes mismatch",
            spec.code
        );

        // Triangle sustained pitch.slide_up on row 0 (3 ticks under groove [3,2]).
        let triangle_base_48 = triangle_timer(region, 48);
        for occurrence in [0u64, 16, 24] {
            let start_tick = row_start_tick(&C5_GROOVE, occurrence);
            for tick in 0..3u64 {
                let cycle = tick_cycle(spec, start_tick + tick);
                assert_eq!(
                    timer_value_at(timeline, cycle, 0x400A, 0x400B),
                    triangle_base_48 + tick as u16 + 1,
                    "C5 {} triangle sustained slide mismatch at ordinal {occurrence} tick {tick}",
                    spec.code
                );
            }
        }

        // Triangle row 8 uses the C5 fixture's MIDI 54 at absolute row ordinal 8.
        let row8_cycle = row_start_cycle(spec, 8);
        assert_eq!(row8_cycle, tick_cycle(spec, 20));
        assert_eq!(row8_cycle, spec.loop_range.0);
        assert_eq!(
            timer_value_at(timeline, row8_cycle, 0x400A, 0x400B),
            triangle_timer(region, 54),
            "C5 {} triangle row-8 MIDI 54 timer mismatch",
            spec.code
        );
        assert_eq!(writes_at(timeline, row8_cycle, 0x4008), vec![0xFF]);

        // volume.set is Immediate: once on the row trigger tick, not repeated.
        let row4 = row_start_cycle(spec, 4);
        let row4_start_tick = row_start_tick(&C5_GROOVE, 4);
        assert_eq!(writes_at(timeline, row4, 0x4004), vec![0x53]);
        assert_eq!(writes_at(timeline, row4, 0x400C), vec![0x36]);
        for later_tick in 1..3u64 {
            let cycle = tick_cycle(spec, row4_start_tick + later_tick);
            assert!(
                writes_at(timeline, cycle, 0x4004).is_empty(),
                "C5 {} pulse-2 volume.set repeated on row-4 tick {later_tick}",
                spec.code
            );
            assert!(
                writes_at(timeline, cycle, 0x400C).is_empty(),
                "C5 {} noise volume.set repeated on row-4 tick {later_tick}",
                spec.code
            );
        }
    }
}

#[test]
fn c5_pattern_reuse_dmc_playback_and_tail_operations_are_preserved() {
    let assets = c5_assets();
    for spec in C5_SPECS {
        let project = load_project(spec);
        let compiled = compile_project(&project, &assets);
        let timeline = compiled.timeline();
        let region = spec.region;

        assert!(
            project
                .samples
                .iter()
                .any(|sample| sample.id == nes_domain::SampleId(C5_DMC_SAMPLE_ID)),
            "C5 {} source project must carry sample id {C5_DMC_SAMPLE_ID}",
            spec.code
        );

        let song = project
            .songs
            .iter()
            .find(|song| song.id == SongId(2))
            .expect("C5 song 2 present");
        for (pattern_id, expected_references, expected_row_slots) in [
            (4u32, 3usize, 28u64),
            (5, 2, 20),
            (6, 3, 28),
            (7, 2, 20),
            (8, 3, 28),
        ] {
            let mut references = 0usize;
            let mut row_slots = 0u64;
            for section in &song.sections {
                for order in &section.orders {
                    for cell in order.cells {
                        if cell == Some(nes_domain::PatternId(pattern_id)) {
                            references += 1;
                            row_slots += u64::from(order.row_count);
                        }
                    }
                }
            }
            assert_eq!(
                references, expected_references,
                "C5 {} pattern {pattern_id} order reference count mismatch",
                spec.code
            );
            assert_eq!(
                row_slots, expected_row_slots,
                "C5 {} pattern {pattern_id} reused row-slot count mismatch",
                spec.code
            );
        }

        let ord = |ordinal: u64| row_start_cycle(spec, ordinal);
        assert_eq!(
            write_cycles_with_value(timeline, 0x4001, 0xA1),
            vec![ord(0), ord(8), ord(16), ord(24)],
            "C5 {} pulse-1 pattern-4 trigger cycles mismatch",
            spec.code
        );
        assert_eq!(
            write_cycles_with_value(timeline, 0x4005, 0x00),
            vec![ord(0), ord(24)],
            "C5 {} pulse-2 pattern-5 trigger cycles mismatch",
            spec.code
        );
        assert_eq!(
            write_cycles_with_value(timeline, 0x4008, 0xFF),
            vec![ord(0), ord(8), ord(16), ord(24)],
            "C5 {} triangle pattern-6 trigger cycles mismatch",
            spec.code
        );
        assert_eq!(
            write_cycles_with_value(timeline, 0x4008, 0x00),
            vec![ord(4), ord(20)],
            "C5 {} triangle pattern-6 cut cycles mismatch",
            spec.code
        );
        assert_eq!(
            write_cycles_with_value(timeline, 0x400E, 0x85),
            vec![ord(0), ord(24)],
            "C5 {} noise pattern-7 trigger cycles mismatch",
            spec.code
        );
        assert_eq!(
            write_cycles_with_value(timeline, 0x4010, 0x43),
            vec![ord(0), ord(16), ord(24)],
            "C5 {} DMC pattern-8 trigger cycles mismatch",
            spec.code
        );

        let loop_end = spec.loop_range.1;
        let tail_start = ord(24);
        let full_end = ord(C5_FULL_ROW_ORDINAL);
        assert_eq!(compiled.loop_range(), Some(spec.loop_range));
        assert_eq!(timeline.loop_range(), Some(spec.loop_range));
        assert_eq!(compiled.duration_cycles(), spec.duration_cycles);
        assert_eq!(full_end, spec.duration_cycles);
        assert!(
            timeline
                .operations()
                .iter()
                .any(|operation| operation.cpu_cycle >= loop_end),
            "C5 {} timeline lost operations beyond the selected loop boundary",
            spec.code
        );
        assert!(
            timeline
                .operations()
                .iter()
                .any(|operation| operation.cpu_cycle >= tail_start),
            "C5 {} timeline lost Tail-section operations beyond the loop boundary",
            spec.code
        );
        assert!(
            timeline
                .operations()
                .last()
                .is_some_and(|operation| operation.cpu_cycle < full_end),
            "C5 {} timeline operation exceeds full song duration",
            spec.code
        );

        let memory = timeline
            .dmc_memory()
            .expect("C5 timeline includes DMC memory");
        let expected_asset = &assets[spec.dmc_asset_key];
        assert_eq!(memory.base_address, spec.dmc_base_address);
        assert_eq!(memory.bytes.len(), spec.dmc_byte_len);
        assert_eq!(memory.bytes.as_ref(), expected_asset.as_slice());
        assert_eq!(sha256_hex(memory.bytes.as_ref()), spec.dmc_asset_sha256);
        let address_register = spec.dmc_address_register;
        let length_register = spec.dmc_length_register;
        assert_eq!(
            address_register,
            ((spec.dmc_base_address - 0xC000) / 64) as u8
        );
        assert_eq!(length_register, ((spec.dmc_byte_len - 1) / 16) as u8);

        let row0 = ord(0);
        let row8 = ord(8);
        let row16 = ord(16);
        let row24 = ord(24);
        assert_eq!(writes_at(timeline, row0, 0x4010), vec![0x43]);
        assert_eq!(writes_at(timeline, row0, 0x4011), vec![0x40]);
        assert_eq!(writes_at(timeline, row0, 0x4012), vec![address_register]);
        assert_eq!(writes_at(timeline, row0, 0x4013), vec![length_register]);
        assert_eq!(writes_at(timeline, row0, 0x4015), vec![0x0F, 0x0F, 0x1F]);
        for trigger in [row16, row24] {
            assert_eq!(writes_at(timeline, trigger, 0x4010), vec![0x43]);
            assert_eq!(writes_at(timeline, trigger, 0x4011), vec![0x40]);
            assert_eq!(writes_at(timeline, trigger, 0x4012), vec![address_register]);
            assert_eq!(writes_at(timeline, trigger, 0x4013), vec![length_register]);
            assert_eq!(writes_at(timeline, trigger, 0x4015), vec![0x0F, 0x1F]);
        }
        assert_eq!(writes_at(timeline, row8, 0x4015), vec![0x0F]);
        for address in [0x4010, 0x4011, 0x4012, 0x4013] {
            assert!(
                writes_at(timeline, row8, address).is_empty(),
                "C5 {} DMC cut row 8 unexpectedly wrote {address:#06x}",
                spec.code
            );
        }

        let memory_base = memory.base_address;
        let memory_end = memory_base + memory.bytes.len() as u16;
        for loop_enabled in [false, true] {
            let schedule = scheduled_operations(timeline, loop_enabled, compiled.duration_cycles());
            let (observer, fetches) = RecordingObserver::new();
            let mut apu =
                Apu::with_dmc_memory(region, TimelineMemory::from_timeline(timeline), observer);
            drive_scheduled_operations(&mut apu, &schedule, compiled.duration_cycles());
            let observed = fetches.borrow();
            assert!(
                !observed.is_empty(),
                "C5 {} loop_enabled={loop_enabled} produced no DMC fetches",
                spec.code
            );
            assert_eq!(
                (observed[0].cpu_cycle, observed[0].address),
                (0, memory_base),
                "C5 {} first modeled DMC fetch mismatch",
                spec.code
            );
            let mut previous_cycle = 0u64;
            for fetch in observed.iter() {
                assert!(
                    fetch.cpu_cycle >= previous_cycle,
                    "C5 {} DMC fetch cycles not monotonic",
                    spec.code
                );
                previous_cycle = fetch.cpu_cycle;
                assert!(
                    fetch.address >= memory_base && fetch.address < memory_end,
                    "C5 {} loop_enabled={loop_enabled} DMC fetch address {:#06x} outside declared image {:#06x}..{:#06x}",
                    spec.code,
                    fetch.address,
                    memory_base,
                    memory_end
                );
            }
            let distinct_addresses: BTreeSet<u16> =
                observed.iter().map(|fetch| fetch.address).collect();
            assert_eq!(
                distinct_addresses.len(),
                spec.dmc_byte_len,
                "C5 {} DMC fetch observation did not cover every sample byte",
                spec.code
            );
            let repeated_wraps = observed
                .windows(2)
                .filter(|pair| pair[0].address + 1 == memory_end && pair[1].address == memory_base)
                .count();
            assert!(
                repeated_wraps > 0,
                "C5 {} loop_enabled={loop_enabled} DMC fetch window did not show sample-loop wrap playback",
                spec.code
            );
            assert!(
                observed.len() > spec.dmc_byte_len,
                "C5 {} loop_enabled={loop_enabled} DMC fetch count did not exceed one sample traversal",
                spec.code
            );
        }
    }
}

fn frames_to_exceed_cycle(region: Region, sample_rate_hz: u32, cycle: u64) -> u64 {
    let clock = cpu_clock_rate(region);
    let numerator = u128::from(clock.numerator_hz());
    let denominator = u128::from(clock.denominator()) * u128::from(sample_rate_hz);
    let target_cycles = u128::from(cycle) + 1;
    let frames = (target_cycles * denominator).div_ceil(numerator);
    u64::try_from(frames)
        .expect("render frame count fits u64")
        .saturating_add(1)
}

fn cycles_after_frames(region: Region, sample_rate_hz: u32, frames: u64) -> u64 {
    let clock = cpu_clock_rate(region);
    let numerator = u128::from(clock.numerator_hz());
    let denominator = u128::from(clock.denominator()) * u128::from(sample_rate_hz);
    let cycles = (u128::from(frames) * numerator) / denominator;
    u64::try_from(cycles).expect("rendered cycle count fits u64")
}

#[test]
fn c5_loop_ranges_render_and_seek_use_only_loop_range_while_unlooped_continues() {
    for spec in C5_SPECS {
        let project = load_project(spec);
        let compiled = compile_project(&project, &c5_assets());
        let timeline = compiled.timeline();

        let song = project
            .songs
            .iter()
            .find(|song| song.id == SongId(2))
            .expect("C5 song 2 present");
        assert_eq!(song.loops.len(), 3);
        assert!(
            song.loops
                .iter()
                .any(|loop_point| matches!(loop_point.scope, LoopScope::Song))
        );
        assert!(song.loops.iter().any(|loop_point| matches!(
            loop_point.scope,
            LoopScope::Section {
                section: nes_domain::SectionId(3)
            }
        )));
        assert!(song.loops.iter().any(|loop_point| matches!(
            loop_point.scope,
            LoopScope::Order {
                section: nes_domain::SectionId(3),
                order: 0
            }
        )));

        assert_eq!(compiled.loop_range(), Some(spec.loop_range));
        assert_eq!(timeline.loop_range(), Some(spec.loop_range));
        assert_eq!(compiled.duration_cycles(), spec.duration_cycles);
        assert_eq!(spec.loop_range.0, row_start_cycle(spec, 8));
        assert_eq!(spec.loop_range.1, row_start_cycle(spec, 16));
        assert_eq!(spec.duration_cycles, row_start_cycle(spec, 28));

        let sample_rate = 44_100u32;
        let frames = frames_to_exceed_cycle(spec.region, sample_rate, spec.loop_range.1)
            .saturating_add(4096);
        assert!(
            cycles_after_frames(spec.region, sample_rate, frames) > spec.loop_range.1,
            "C5 {} render window must cross the selected loop boundary",
            spec.code
        );
        let request = |loop_enabled| RenderRequest {
            sample_rate,
            start_cycle: 0,
            frames,
            loop_enabled,
            rendering_mode: RenderingMode::Trace,
        };
        let looped_a = render_offline(timeline, &request(true)).expect("looped offline render");
        let looped_b = render_offline(timeline, &request(true)).expect("looped offline render");
        let unlooped_a =
            render_offline(timeline, &request(false)).expect("unlooped offline render");
        let unlooped_b =
            render_offline(timeline, &request(false)).expect("unlooped offline render");

        assert_eq!(
            looped_a, looped_b,
            "C5 {} looped render must be deterministic",
            spec.code
        );
        assert_eq!(
            unlooped_a, unlooped_b,
            "C5 {} unlooped render must be deterministic",
            spec.code
        );
        assert_eq!(looped_a.pcm.len(), frames as usize);
        assert_eq!(looped_a.trace_hash, timeline.content_hash());
        assert_eq!(unlooped_a.trace_hash, timeline.content_hash());
        assert_ne!(
            looped_a.pcm, unlooped_a.pcm,
            "C5 {} loop-enabled and unlooped offline renders must differ after the loop boundary",
            spec.code
        );

        // Direct TimelineContext rendering through the public EngineContext API.
        let mut looped_context = TimelineContext::new(timeline.clone(), sample_rate, true);
        let mut unlooped_context = TimelineContext::new(timeline.clone(), sample_rate, false);
        let mut looped_pcm = vec![0i16; frames as usize];
        let mut unlooped_pcm = vec![0i16; frames as usize];
        let mut commands = NullCommandSource;
        looped_context.process_mono_frames(&mut looped_pcm, &mut commands);
        unlooped_context.process_mono_frames(&mut unlooped_pcm, &mut commands);
        assert_eq!(looped_pcm, looped_a.pcm);
        assert_eq!(unlooped_pcm, unlooped_a.pcm);
        assert!(looped_context.position_cycle() > spec.loop_range.1);
        assert!(unlooped_context.position_cycle() > spec.loop_range.1);

        // Replay-from-start seeking at the loop boundary: looped playback
        // repeats the row-8 loop start (MIDI 67 pulse1 / MIDI 54 triangle),
        // while unlooped playback has continued into Main order 1 row 0
        // (MIDI 60 pulse1 / MIDI 48 triangle with its sustained edge effect).
        let loop_end = spec.loop_range.1;
        let mut looped_seek = TimelineContext::new(timeline.clone(), sample_rate, true);
        looped_seek.seek_with_policy(loop_end, SeekPolicy::ReplayFromStart);
        assert_eq!(looped_seek.position_cycle(), loop_end);
        let looped_state = looped_seek.digital_state();
        assert_eq!(
            looped_state.pulse1.timer_period,
            pulse_timer(spec.region, 67),
            "C5 {} loop-enabled seek at loop end did not replay loop start",
            spec.code
        );
        assert_eq!(
            looped_state.triangle.timer_period,
            triangle_timer(spec.region, 54),
            "C5 {} loop-enabled seek at loop end did not replay loop-start triangle",
            spec.code
        );

        let mut unlooped_seek = TimelineContext::new(timeline.clone(), sample_rate, false);
        unlooped_seek.seek_with_policy(loop_end, SeekPolicy::ReplayFromStart);
        assert_eq!(unlooped_seek.position_cycle(), loop_end);
        let unlooped_state = unlooped_seek.digital_state();
        assert_eq!(
            unlooped_state.pulse1.timer_period,
            pulse_timer(spec.region, 60),
            "C5 {} unlooped seek at loop end did not continue to Main order 1",
            spec.code
        );
        assert_eq!(
            unlooped_state.triangle.timer_period,
            triangle_timer(spec.region, 48) + 1,
            "C5 {} unlooped seek at loop end did not continue to Main order 1 triangle",
            spec.code
        );
        assert_ne!(
            looped_state.pulse1.timer_period,
            unlooped_state.pulse1.timer_period
        );
        assert_ne!(
            looped_state.triangle.timer_period,
            unlooped_state.triangle.timer_period
        );
    }
}

fn pulse_timer_expired(prev: &PulseState, current: &PulseState) -> bool {
    prev.timer_counter == 0
        && current.timer_counter == current.timer_period
        && current.duty_step == prev.duty_step.wrapping_add(1) % 8
}

fn triangle_timer_expired(prev: &TriangleState, current: &TriangleState) -> bool {
    prev.timer_counter == 0 && current.timer_counter == current.timer_period
}

fn noise_timer_expired(prev: &NoiseState, current: &NoiseState) -> bool {
    prev.timer_counter <= 1 && current.timer_counter == current.period_cpu_cycles.max(1)
}

fn dmc_output_timer_clocked(prev: &ApuDigitalState, current: &ApuDigitalState) -> bool {
    prev.dmc.timer_counter <= 2 && current.dmc.timer_counter == current.dmc.period_cpu_cycles.max(2)
}

#[test]
fn c5_timing_policy_exclusion_audit_has_no_frame_clock_or_d4011_timer_collisions() {
    for spec in C5_SPECS {
        let project = load_project(spec);
        let compiled = compile_project(&project, &c5_assets());
        let timeline = compiled.timeline();
        let region = spec.region;
        let duration = compiled.duration_cycles();

        // Timeline-level assertion: only the compiler's initial `$4017` write
        // exists, at cycle 0; no additional `$4017` write or status-read
        // observation occurs in the 3/4-cycle pending window (cycles 0..3),
        // and the strict fixture contains no ReadStatus operations at all.
        let mut write_4017 = Vec::new();
        let mut read_status_count = 0usize;
        for operation in timeline.operations() {
            match &operation.kind {
                ApuOperationKind::Write { address, value } if *address == 0x4017 => {
                    write_4017.push((operation.cpu_cycle, *value));
                }
                ApuOperationKind::ReadStatus { .. } => {
                    read_status_count += 1;
                    assert!(
                        !(operation.cpu_cycle < 4),
                        "C5 {} unexpected $4015 read observation in C5-D3 pending window at cycle {}",
                        spec.code,
                        operation.cpu_cycle
                    );
                }
                _ => {}
            }
            if operation.cpu_cycle < 4
                && matches!(
                    &operation.kind,
                    ApuOperationKind::Write {
                        address: 0x4017,
                        ..
                    }
                )
            {
                assert_eq!(
                    operation.cpu_cycle, 0,
                    "C5 {} additional $4017 write in pending window at cycle {}",
                    spec.code, operation.cpu_cycle
                );
            }
        }
        assert_eq!(
            write_4017,
            vec![(0, 0x40)],
            "C5 {} must contain only the compiler's initial $4017=0x40 write at cycle 0",
            spec.code
        );
        assert_eq!(
            read_status_count, 0,
            "C5 {} timing audit expects no ReadStatus operations",
            spec.code
        );

        // Derive the pending-window/effective origin and four-step clock
        // offsets from production APU + hardware frame sequence.
        let mut probe = Apu::new(region);
        probe
            .write_register(0, 0x4017, 0x40)
            .expect("production APU accepts $4017 write");
        let probe_state = probe.digital_state();
        let effective_origin = probe_state
            .frame
            .pending_write_cycle
            .expect("$4017 write at cycle 0 with phase 0 has a pending effective cycle");
        assert_eq!(effective_origin, 4, "C5-D3 $4017 write delay origin");
        let four_step = frame_sequence(region, FrameMode::FourStep);
        let mut offsets: Vec<u64> = four_step
            .iter()
            .filter(|event| event.quarter || event.half)
            .map(|event| event.offset)
            .collect();
        let expected_offsets = match region {
            Region::Ntsc => vec![7_457, 14_913, 22_371, 29_829],
            Region::Pal => vec![8_313, 16_627, 24_939, 33_253],
        };
        assert_eq!(
            offsets, expected_offsets,
            "C5 {} four-step frame-clock offsets mismatch",
            spec.code
        );
        offsets.sort_unstable();
        let frame_period = four_step
            .iter()
            .find(|event| event.wrap)
            .expect("four-step sequence wraps")
            .offset;
        let mut frame_clock_cycles = BTreeSet::new();
        let mut frame_index = 0u64;
        while let Some(offset) = frame_index.checked_mul(frame_period) {
            let Some(base) = effective_origin.checked_add(offset) else {
                break;
            };
            if base > duration {
                break;
            }
            for offset in &offsets {
                let cycle = base + offset;
                if cycle <= duration {
                    frame_clock_cycles.insert(cycle);
                }
            }
            frame_index += 1;
        }
        assert!(!frame_clock_cycles.is_empty());

        let compiled_4011_cycles: Vec<(u64, u8)> = timeline
            .operations()
            .iter()
            .filter_map(|operation| match &operation.kind {
                ApuOperationKind::Write {
                    address: 0x4011,
                    value,
                } => Some((operation.cpu_cycle, *value)),
                _ => None,
            })
            .collect();
        assert_eq!(
            compiled_4011_cycles,
            vec![
                (row_start_cycle(spec, 0), 0x40),
                (row_start_cycle(spec, 16), 0x40),
                (row_start_cycle(spec, 24), 0x40),
            ],
            "C5 {} compiled $4011 write cycles changed",
            spec.code
        );
        let compiled_4011_cycle_set: BTreeSet<u64> = compiled_4011_cycles
            .iter()
            .map(|(cycle, _)| *cycle)
            .collect();
        let expected_unlooped_4011_cycles: Vec<u64> = compiled_4011_cycles
            .iter()
            .map(|(cycle, _)| *cycle)
            .collect();

        for loop_enabled in [false, true] {
            let schedule = scheduled_operations(timeline, loop_enabled, duration);
            let mut by_cycle: BTreeMap<u64, Vec<ScheduledKind>> = BTreeMap::new();
            for operation in &schedule {
                by_cycle
                    .entry(operation.cycle)
                    .or_default()
                    .push(operation.kind.clone());
            }
            let mut checkpoints: BTreeSet<u64> = by_cycle.keys().copied().collect();
            for cycle in &frame_clock_cycles {
                checkpoints.insert(*cycle);
                if *cycle > 0 {
                    checkpoints.insert(cycle - 1);
                }
            }
            // Audit every compiled `$4011` write cycle number in both schedule
            // modes, plus every `$4011` write actually scheduled in the mode.
            for cycle in &compiled_4011_cycle_set {
                checkpoints.insert(*cycle);
                if *cycle > 0 {
                    checkpoints.insert(cycle - 1);
                }
            }
            for operation in &schedule {
                if matches!(
                    operation.kind,
                    ScheduledKind::Write {
                        address: 0x4011,
                        ..
                    }
                ) {
                    checkpoints.insert(operation.cycle);
                    if operation.cycle > 0 {
                        checkpoints.insert(operation.cycle - 1);
                    }
                }
            }

            let mut apu = Apu::with_dmc_memory(
                region,
                TimelineMemory::from_timeline(timeline),
                NullDmaObserver,
            );
            let mut last_cycle: Option<u64> = None;
            let mut last_state: Option<ApuDigitalState> = None;
            let mut frame_violations = Vec::new();
            let mut dmc_4011_violations = Vec::new();
            let mut audited_scheduled_4011_cycles = Vec::new();
            let mut audited_compiled_4011_cycles = Vec::new();

            for cycle in checkpoints {
                apu.advance_to(cycle)
                    .expect("production APU advances monotonically during timing audit");
                if frame_clock_cycles.contains(&cycle) {
                    let previous = last_state.as_ref().unwrap_or_else(|| {
                        panic!("C5 {} missing cycle-{} state", spec.code, cycle)
                    });
                    assert_eq!(
                        last_cycle,
                        Some(cycle - 1),
                        "C5 {} frame-clock audit must compare against immediately prior cycle",
                        spec.code
                    );
                    let current = apu.digital_state();
                    let mut expired_channels = Vec::new();
                    if pulse_timer_expired(&previous.pulse1, &current.pulse1) {
                        expired_channels.push("pulse1");
                    }
                    if pulse_timer_expired(&previous.pulse2, &current.pulse2) {
                        expired_channels.push("pulse2");
                    }
                    if triangle_timer_expired(&previous.triangle, &current.triangle) {
                        expired_channels.push("triangle");
                    }
                    if noise_timer_expired(&previous.noise, &current.noise) {
                        expired_channels.push("noise");
                    }
                    if !expired_channels.is_empty() {
                        frame_violations.push(format!(
                            "cycle={cycle} channels={expired_channels:?} pulse1(prev_counter={},prev_period={},cur_counter={},cur_period={},prev_duty_step={},cur_duty_step={}) pulse2(prev_counter={},prev_period={},cur_counter={},cur_period={},prev_duty_step={},cur_duty_step={}) triangle(prev_counter={},prev_period={},cur_counter={},cur_period={}) noise(prev_counter={},prev_period={},cur_counter={},cur_period={})",
                            previous.pulse1.timer_counter,
                            previous.pulse1.timer_period,
                            current.pulse1.timer_counter,
                            current.pulse1.timer_period,
                            previous.pulse1.duty_step,
                            current.pulse1.duty_step,
                            previous.pulse2.timer_counter,
                            previous.pulse2.timer_period,
                            current.pulse2.timer_counter,
                            current.pulse2.timer_period,
                            previous.pulse2.duty_step,
                            current.pulse2.duty_step,
                            previous.triangle.timer_counter,
                            previous.triangle.timer_period,
                            current.triangle.timer_counter,
                            current.triangle.timer_period,
                            previous.noise.timer_counter,
                            previous.noise.period_cpu_cycles,
                            current.noise.timer_counter,
                            current.noise.period_cpu_cycles,
                        ));
                    }
                }

                if let Some(operations) = by_cycle.get(&cycle)
                    && operations.iter().any(|kind| {
                        matches!(
                            kind,
                            ScheduledKind::Write {
                                address: 0x4011,
                                ..
                            }
                        )
                    })
                {
                    audited_scheduled_4011_cycles.push(cycle);
                }
                if compiled_4011_cycle_set.contains(&cycle) {
                    audited_compiled_4011_cycles.push(cycle);
                    let current = apu.digital_state();
                    let scheduled_write = by_cycle.get(&cycle).is_some_and(|operations| {
                        operations.iter().any(|kind| {
                            matches!(
                                kind,
                                ScheduledKind::Write {
                                    address: 0x4011,
                                    ..
                                }
                            )
                        })
                    });
                    let clocked = if cycle == 0 {
                        // No CPU cycles elapse from deterministic reset to cycle 0.
                        false
                    } else {
                        let previous = last_state.as_ref().unwrap_or_else(|| {
                            panic!("C5 {} missing pre-$4011 state at cycle {cycle}", spec.code)
                        });
                        dmc_output_timer_clocked(previous, &current)
                    };
                    if clocked {
                        let previous = last_state.as_ref().expect("previous state exists");
                        dmc_4011_violations.push(format!(
                            "cycle={cycle} scheduled_4011_write={scheduled_write} value=0x40 coincides with DMC output-unit timer clock: prev_timer_counter={} cur_timer_counter={} period={} prev_bits_remaining={} cur_bits_remaining={} prev_silence_clocks_remaining={} cur_silence_clocks_remaining={}",
                            previous.dmc.timer_counter,
                            current.dmc.timer_counter,
                            current.dmc.period_cpu_cycles,
                            previous.dmc.bits_remaining,
                            current.dmc.bits_remaining,
                            previous.dmc.silence_clocks_remaining,
                            current.dmc.silence_clocks_remaining,
                        ));
                    }
                }

                if let Some(operations) = by_cycle.get(&cycle) {
                    for kind in operations {
                        apply_scheduled(&mut apu, cycle, kind);
                    }
                }
                last_cycle = Some(cycle);
                last_state = Some(apu.digital_state());
            }

            let mut expected_scheduled_4011 = if loop_enabled {
                vec![row_start_cycle(spec, 0)]
            } else {
                expected_unlooped_4011_cycles.clone()
            };
            expected_scheduled_4011.sort_unstable();
            assert_eq!(
                audited_scheduled_4011_cycles, expected_scheduled_4011,
                "C5 {} loop_enabled={loop_enabled} scheduled $4011 write cycle audit set mismatch",
                spec.code
            );
            let expected_compiled_4011: Vec<u64> =
                compiled_4011_cycle_set.iter().copied().collect();
            assert_eq!(
                audited_compiled_4011_cycles, expected_compiled_4011,
                "C5 {} loop_enabled={loop_enabled} compiled $4011 write-cycle audit set mismatch",
                spec.code
            );
            assert!(
                frame_violations.is_empty(),
                "C5 {} region={} loop_enabled={loop_enabled} pulse/triangle/noise timer expiry coincides with frame-counter clock event cycle:\n{}",
                spec.code,
                spec.region,
                frame_violations.join("\n")
            );
            assert!(
                dmc_4011_violations.is_empty(),
                "C5 {} region={} loop_enabled={loop_enabled} compiled $4011 write cycle coincides with modeled DMC output-unit timer clock:\n{}",
                spec.code,
                spec.region,
                dmc_4011_violations.join("\n")
            );
        }
    }
}
