//! ChipComposer consumer/comparator for the isolated M2 rsemu DMC reference
//! verifier.
//!
//! This test consumes the checked-in, versioned fixture and reference output
//! from `verification/m2-rsemu-dmc/` without regenerating or modifying them.
//! It drives `nes_apu::Apu` with identical fixture inputs: the fixture region,
//! reset-at-cycle-0, same-cycle operation order, DMC bytes, cycles, and `$4015`
//! accesses, then compares only the documented shared DMC output/status/fetch
//! surfaces exactly.
//!
//! Scope and honesty notes:
//! - This is a DMC-only digital output/status/APU-reader-fetch comparison on
//!   the fixture's declared memory. It is not hardware truth, a CPU/DMA stall
//!   or game-cycle model, or an ADR-006/APU-selection/M3 decision.
//! - The reference adapter initializes rsemu to the declared deterministic
//!   comparison reset model and declares a synchronous APU-side byte-service
//!   abstraction (see the verifier README). No cycle shifting, tolerance, or
//!   normalization is applied. Exact mismatches are reported with
//!   scenario/region/field/cycle expected-versus-observed diagnostics.
//! - ChipComposer exposes only `DmcFetch { cpu_cycle, address }` (a modeled
//!   APU-side reader request/service cycle, not a hardware DMA get/stall and
//!   not a separate pre-service request record). The test therefore reports:
//!   strict cycle/address comparison against rsemu `fetch_completions` (the
//!   README's documented shared projection under the declared synchronous
//!   service abstraction); and a conceptual comparison against rsemu
//!   `fetch_requests` metadata, for which ChipComposer has no separate
//!   pre-service request equivalent. rsemu `not_before` metadata remains the
//!   reference's CPU-facing model and does not gate the adapter's service
//!   timing.
//! - rsemu-only `fetch_requests` scheduling metadata, `fetch_withdrawals`,
//!   `irq_level`/`irq_line_edges`, and digests are not treated as directly
//!   equivalent hardware/ChipComposer fields.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::rc::Rc;

use nes_apu::{Apu, ApuDigitalState, DmcFetch, DmcFetchObserver, DmcMemory};
use nes_hardware::Region;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const FIXTURE_SCHEMA_VERSION: u32 = 1;
const OUTPUT_SCHEMA_VERSION: u32 = 1;

const FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json"
);
const EXPECTED_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json"
);

const FIXTURE_SHA256: &str = "641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9";
const EXPECTED_OUTPUT_SHA256: &str =
    "e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureFile {
    schema_version: u32,
    fixture_id: String,
    description: String,
    scenarios: Vec<FixtureScenario>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureScenario {
    id: String,
    description: String,
    dmc_memory: DmcMemoryFixture,
    end_cycle: u64,
    ops: Vec<FixtureOp>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DmcMemoryFixture {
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
}

impl FixtureOp {
    fn cycle(&self) -> u64 {
        match self {
            Self::Write { cycle, .. } | Self::Read { cycle, .. } | Self::Observe { cycle, .. } => {
                *cycle
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedOutput {
    output_schema_version: u32,
    #[allow(dead_code)]
    tool: serde_json::Value,
    fixture: ExpectedFixtureInfo,
    #[allow(dead_code)]
    results_sha256: String,
    results: Vec<ExpectedResult>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedFixtureInfo {
    fixture_id: String,
    fixture_schema_version: u32,
    description: String,
    fixture_file_sha256: String,
    scenario_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedResult {
    scenario: String,
    scenario_description: String,
    region: String,
    end_cycle: u64,
    dmc_memory_base: u16,
    dmc_memory_len: usize,
    #[allow(dead_code)]
    dmc_memory_sha256: String,
    output_level_events: Vec<ExpectedLevelEvent>,
    fetch_requests: Vec<ExpectedFetchRequest>,
    fetch_completions: Vec<ExpectedFetchCompletion>,
    #[allow(dead_code)]
    fetch_withdrawals: Vec<serde_json::Value>,
    status_reads: Vec<ExpectedStatusRead>,
    observations: Vec<ExpectedObservation>,
    #[allow(dead_code)]
    irq_line_edges: Vec<serde_json::Value>,
    final_state: ExpectedFinalState,
    #[allow(dead_code)]
    digests: ExpectedDigests,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedLevelEvent {
    cycle: u64,
    level: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedFetchRequest {
    serial: u64,
    kind: String,
    address: u16,
    requested_cycle: u64,
    not_before_cycle: u64,
    first_observed_cycle: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedFetchCompletion {
    serial: u64,
    kind: String,
    cycle: u64,
    address: u16,
    byte: u8,
    accepted: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedStatusRead {
    cycle: u64,
    label: String,
    open_bus: u8,
    value: u8,
    dmc_active: bool,
    #[allow(dead_code)]
    frame_irq: bool,
    dmc_irq: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedObservation {
    cycle: u64,
    label: String,
    output_level: u8,
    status_value: u8,
    dmc_active: bool,
    #[allow(dead_code)]
    frame_irq: bool,
    dmc_irq: bool,
    #[allow(dead_code)]
    irq_line: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedFinalState {
    cycle: u64,
    output_level: u8,
    status_value: u8,
    dmc_active: bool,
    #[allow(dead_code)]
    frame_irq: bool,
    dmc_irq: bool,
    #[allow(dead_code)]
    irq_line: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct ExpectedDigests {
    output_level_events_sha256: String,
    fetch_requests_sha256: String,
    fetch_completions_sha256: String,
    fetch_withdrawals_sha256: String,
    status_reads_sha256: String,
    observations_sha256: String,
    irq_line_edges_sha256: String,
    fetched_bytes_sha256: String,
}

struct LoadedArtifacts {
    fixture: FixtureFile,
    expected: ExpectedOutput,
    fixture_sha256: String,
    expected_output_sha256: String,
}

struct FixedMemory {
    base: u16,
    bytes: Vec<u8>,
    invalid_reads: Rc<RefCell<Vec<u16>>>,
}

impl FixedMemory {
    fn fixture_byte(&self, cpu_address: u16) -> Option<u8> {
        let offset = u32::from(cpu_address).checked_sub(u32::from(self.base))?;
        self.bytes.get(offset as usize).copied()
    }
}

impl DmcMemory for FixedMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        match self.fixture_byte(cpu_address) {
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

impl DmcFetchObserver for RecordingObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.fetches.borrow_mut().push(fetch);
    }
}

#[derive(Debug, Clone)]
struct ObservedStatusRead {
    cycle: u64,
    #[allow(dead_code)]
    label: String,
    open_bus: u8,
    value: u8,
    dmc_active: bool,
    dmc_irq: bool,
}

#[derive(Debug, Clone)]
struct ObservedObservation {
    cycle: u64,
    #[allow(dead_code)]
    label: String,
    output_level: u8,
    status_value: u8,
    dmc_active: bool,
    dmc_irq: bool,
}

#[derive(Debug, Clone)]
struct ObservedFinalState {
    cycle: u64,
    output_level: u8,
    status_value: u8,
    dmc_active: bool,
    dmc_irq: bool,
}

#[derive(Debug, Clone)]
struct ObservedFetch {
    cycle: u64,
    address: u16,
}

struct ObservedResult {
    output_level_events: Vec<ExpectedLevelEvent>,
    status_reads: Vec<ObservedStatusRead>,
    observations: Vec<ObservedObservation>,
    fetch_completions: Vec<ObservedFetch>,
    final_state: ObservedFinalState,
    invalid_dmc_reads: Vec<u16>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn fixture_memory_byte(memory: &DmcMemoryFixture, address: u16) -> Option<u8> {
    let offset = u32::from(address).checked_sub(u32::from(memory.base))?;
    memory.bytes.get(offset as usize).copied()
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
    let mut seen_ids = BTreeSet::new();
    for scenario in &fixture.scenarios {
        if scenario.id.trim().is_empty() {
            return Err("scenario id must be non-empty".into());
        }
        if !seen_ids.insert(scenario.id.as_str()) {
            return Err(format!("duplicate scenario id `{}`", scenario.id));
        }
        if scenario.dmc_memory.bytes.is_empty() {
            return Err(format!(
                "scenario `{}`: dmc_memory.bytes must be non-empty",
                scenario.id
            ));
        }
        let end = u32::from(scenario.dmc_memory.base) + scenario.dmc_memory.bytes.len() as u32;
        if end > 0x1_0000 {
            return Err(format!(
                "scenario `{}`: dmc_memory range crosses $FFFF",
                scenario.id
            ));
        }
        let mut last_cycle = 0u64;
        let mut first = true;
        for op in &scenario.ops {
            let cycle = op.cycle();
            if !first && cycle < last_cycle {
                return Err(format!(
                    "scenario `{}`: operations are not in nondecreasing cycle order ({} after {})",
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
                        0x4010 | 0x4011 | 0x4012 | 0x4013 | 0x4015 | 0x4017
                    ) {
                        return Err(format!(
                            "scenario `{}`: write address ${address:04X} is outside the DMC/status/frame whitelist",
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
                FixtureOp::Observe { .. } => {}
            }
            last_cycle = cycle;
            first = false;
        }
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
    if expected.fixture.fixture_id != fixture.fixture_id {
        return Err(format!(
            "expected fixture_id `{}` does not match fixture `{}`",
            expected.fixture.fixture_id, fixture.fixture_id
        ));
    }
    if expected.fixture.fixture_schema_version != fixture.schema_version {
        return Err(format!(
            "expected fixture_schema_version {} does not match fixture {}",
            expected.fixture.fixture_schema_version, fixture.schema_version
        ));
    }
    if expected.fixture.description != fixture.description {
        return Err("expected fixture description does not match fixture description".into());
    }
    if expected.fixture.fixture_file_sha256 != fixture_sha256 {
        return Err(format!(
            "expected fixture_file_sha256 `{}` does not match consumed fixture sha256 `{fixture_sha256}`",
            expected.fixture.fixture_file_sha256
        ));
    }
    if expected.fixture.scenario_count != fixture.scenarios.len() {
        return Err(format!(
            "expected scenario_count {} does not match fixture scenario count {}",
            expected.fixture.scenario_count,
            fixture.scenarios.len()
        ));
    }
    let expected_results = fixture.scenarios.len() * 2;
    if expected.results.len() != expected_results {
        return Err(format!(
            "expected results length {} does not equal scenarios*2 ({expected_results})",
            expected.results.len()
        ));
    }
    for (scenario_index, scenario) in fixture.scenarios.iter().enumerate() {
        for (region_index, region) in ["ntsc", "pal"].iter().enumerate() {
            let result = &expected.results[scenario_index * 2 + region_index];
            if result.scenario != scenario.id {
                return Err(format!(
                    "results[{}].scenario `{}` does not match fixture scenario `{}`",
                    scenario_index * 2 + region_index,
                    result.scenario,
                    scenario.id
                ));
            }
            if result.region != *region {
                return Err(format!(
                    "results[{}].region `{}` does not match expected region order `{region}`",
                    scenario_index * 2 + region_index,
                    result.region
                ));
            }
            if result.end_cycle != scenario.end_cycle {
                return Err(format!(
                    "results[{}].end_cycle {} does not match fixture end_cycle {}",
                    scenario_index * 2 + region_index,
                    result.end_cycle,
                    scenario.end_cycle
                ));
            }
            if result.dmc_memory_base != scenario.dmc_memory.base
                || result.dmc_memory_len != scenario.dmc_memory.bytes.len()
            {
                return Err(format!(
                    "results[{}].dmc_memory base/len {:#06X}/{} does not match fixture {:#06X}/{}",
                    scenario_index * 2 + region_index,
                    result.dmc_memory_base,
                    result.dmc_memory_len,
                    scenario.dmc_memory.base,
                    scenario.dmc_memory.bytes.len()
                ));
            }
            if result.scenario_description != scenario.description {
                return Err(format!(
                    "results[{}].scenario_description does not match fixture scenario description",
                    scenario_index * 2 + region_index
                ));
            }
        }
    }
    Ok(())
}

fn load_reference_artifacts() -> Result<LoadedArtifacts, String> {
    let fixture_bytes =
        fs::read(FIXTURE_PATH).map_err(|e| format!("read fixture {FIXTURE_PATH}: {e}"))?;
    let fixture_sha256 = sha256_hex(&fixture_bytes);
    if fixture_sha256 != FIXTURE_SHA256 {
        return Err(format!(
            "fixture sha256 mismatch: expected pinned {FIXTURE_SHA256}, observed {fixture_sha256}"
        ));
    }
    let expected_bytes = fs::read(EXPECTED_PATH)
        .map_err(|e| format!("read expected output {EXPECTED_PATH}: {e}"))?;
    let expected_output_sha256 = sha256_hex(&expected_bytes);
    if expected_output_sha256 != EXPECTED_OUTPUT_SHA256 {
        return Err(format!(
            "expected output sha256 mismatch: expected pinned {EXPECTED_OUTPUT_SHA256}, observed {expected_output_sha256}"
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
        expected_output_sha256,
    })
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

fn run_scenario(scenario: &FixtureScenario, region: Region) -> Result<ObservedResult, String> {
    let region_name = region.as_str();
    let invalid_reads = Rc::new(RefCell::new(Vec::new()));
    let fetches = Rc::new(RefCell::new(Vec::new()));
    let memory = FixedMemory {
        base: scenario.dmc_memory.base,
        bytes: scenario.dmc_memory.bytes.clone(),
        invalid_reads: Rc::clone(&invalid_reads),
    };
    let observer = RecordingObserver {
        fetches: Rc::clone(&fetches),
    };
    let mut apu = Apu::with_dmc_memory(region, memory, observer);

    let mut last_level = apu.digital_state().dmc.output_level;
    let mut output_level_events = Vec::new();
    let mut status_reads = Vec::new();
    let mut observations = Vec::new();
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
                                "scenario `{}` region {region_name}: write_register at cycle {cycle} address ${address:04X} value 0x{value:02X} failed: {error}",
                                scenario.id
                            )
                        })?;
                }
                FixtureOp::Read {
                    address,
                    open_bus,
                    label,
                    ..
                } => {
                    if *address != 0x4015 {
                        return Err(format!(
                            "scenario `{}` region {region_name}: validated fixture read address ${address:04X} is not $4015",
                            scenario.id
                        ));
                    }
                    let value = apu.read_register(cycle, 0x4015, *open_bus).map_err(|error| {
                        format!(
                            "scenario `{}` region {region_name}: read_register at cycle {cycle} address $4015 failed: {error}",
                            scenario.id
                        )
                    })?;
                    status_reads.push(ObservedStatusRead {
                        cycle,
                        label: label.clone(),
                        open_bus: *open_bus,
                        value,
                        dmc_active: value & 0x10 != 0,
                        dmc_irq: value & 0x80 != 0,
                    });
                }
                FixtureOp::Observe { label, .. } => {
                    let state = apu.digital_state();
                    let status_value = peek_status_4015(&state, 0);
                    observations.push(ObservedObservation {
                        cycle,
                        label: label.clone(),
                        output_level: state.dmc.output_level,
                        status_value,
                        dmc_active: status_value & 0x10 != 0,
                        dmc_irq: status_value & 0x80 != 0,
                    });
                }
            }
            op_index += 1;
        }

        let state = apu.digital_state();
        let level = state.dmc.output_level;
        if level != last_level {
            output_level_events.push(ExpectedLevelEvent { cycle, level });
            last_level = level;
        }
    }

    if op_index != scenario.ops.len() {
        return Err(format!(
            "scenario `{}` region {region_name}: not all fixture operations were applied",
            scenario.id
        ));
    }

    let final_state_snapshot = apu.digital_state();
    let final_status = peek_status_4015(&final_state_snapshot, 0);
    let fetch_completions = fetches
        .borrow()
        .iter()
        .map(|fetch| ObservedFetch {
            cycle: fetch.cpu_cycle,
            address: fetch.address,
        })
        .collect();
    let invalid_dmc_reads = invalid_reads.borrow().clone();

    Ok(ObservedResult {
        output_level_events,
        status_reads,
        observations,
        fetch_completions,
        final_state: ObservedFinalState {
            cycle: scenario.end_cycle,
            output_level: final_state_snapshot.dmc.output_level,
            status_value: final_status,
            dmc_active: final_status & 0x10 != 0,
            dmc_irq: final_status & 0x80 != 0,
        },
        invalid_dmc_reads,
    })
}

fn compare_sequence<T: PartialEq>(
    mismatches: &mut Vec<String>,
    scenario: &str,
    region: &str,
    field: &str,
    expected: &[T],
    observed: &[T],
    describe: impl Fn(&T) -> String,
) {
    if expected.len() != observed.len() {
        mismatches.push(format!(
            "scenario={scenario} region={region} field={field} sequence_length expected={} observed={}",
            expected.len(),
            observed.len()
        ));
    }
    let max_len = expected.len().max(observed.len());
    for index in 0..max_len {
        match (expected.get(index), observed.get(index)) {
            (Some(expected_item), Some(observed_item))
                if expected_item == observed_item => {}
            (Some(expected_item), Some(observed_item)) => mismatches.push(format!(
                "scenario={scenario} region={region} field={field} index={index} expected={} observed={}",
                describe(expected_item),
                describe(observed_item)
            )),
            (Some(expected_item), None) => mismatches.push(format!(
                "scenario={scenario} region={region} field={field} index={index} expected={} observed=<missing>",
                describe(expected_item)
            )),
            (None, Some(observed_item)) => mismatches.push(format!(
                "scenario={scenario} region={region} field={field} index={index} expected=<missing> observed={}",
                describe(observed_item)
            )),
            (None, None) => {}
        }
    }
}

fn summarize_optional_fetch(fetch: Option<&ObservedFetch>) -> String {
    match fetch {
        Some(fetch) => format!("address=${:04X} cycle={}", fetch.address, fetch.cycle),
        None => "<missing>".to_string(),
    }
}

fn request_fetch_table_lines(
    scenario: &FixtureScenario,
    region: &str,
    expected: &ExpectedResult,
    observed: &ObservedResult,
) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!(
        "request_fetch_table scenario={} region={} expected_fetch_requests={} expected_fetch_completions={} observed_DmcFetch={} local_semantics=modeled_APU_reader_fetch_cycle_address_only_no_pre_service_request_or_DMA_stall",
        scenario.id,
        region,
        expected.fetch_requests.len(),
        expected.fetch_completions.len(),
        observed.fetch_completions.len()
    ));

    let max_len = expected
        .fetch_requests
        .len()
        .max(expected.fetch_completions.len())
        .max(observed.fetch_completions.len());
    for index in 0..max_len {
        let expected_request = expected.fetch_requests.get(index);
        let expected_completion = expected.fetch_completions.get(index);
        let observed_fetch = observed.fetch_completions.get(index);

        let request_text = match expected_request {
            Some(request) => format!(
                "serial={} kind={} address=${:04X} requested_cycle={} not_before_cycle={} first_observed_cycle={}",
                request.serial,
                request.kind,
                request.address,
                request.requested_cycle,
                request.not_before_cycle,
                request.first_observed_cycle
            ),
            None => "<missing>".to_string(),
        };
        let completion_text = match expected_completion {
            Some(completion) => format!(
                "serial={} kind={} address=${:04X} cycle={} byte=0x{:02X} accepted={}",
                completion.serial,
                completion.kind,
                completion.address,
                completion.cycle,
                completion.byte,
                completion.accepted
            ),
            None => "<missing>".to_string(),
        };
        let observed_text = summarize_optional_fetch(observed_fetch);

        let conceptual_address_match = match (expected_request, observed_fetch) {
            (Some(request), Some(fetch)) => Some(request.address == fetch.address),
            (None, None) => None,
            _ => Some(false),
        };
        let strict_completion_address_match = match (expected_completion, observed_fetch) {
            (Some(completion), Some(fetch)) => Some(completion.address == fetch.address),
            (None, None) => None,
            _ => Some(false),
        };
        let strict_completion_cycle_match = match (expected_completion, observed_fetch) {
            (Some(completion), Some(fetch)) => Some(completion.cycle == fetch.cycle),
            (None, None) => None,
            _ => Some(false),
        };
        let fixture_byte = observed_fetch
            .and_then(|fetch| fixture_memory_byte(&scenario.dmc_memory, fetch.address))
            .map(|byte| format!("0x{byte:02X}"))
            .unwrap_or_else(|| "<outside_fixture_memory_or_missing>".to_string());

        lines.push(format!(
            "  index={index} | request_metadata_comparison=conceptual(no_local_pre_service_request_metadata_equivalent) expected_request={{{request_text}}} observed_fetch={{{observed_text}}} conceptual_address_match={} conceptual_cycle_comparison=not_same_semantic | completion_comparison=strict_shared_cycle_address_projection(with_declared_synchronous_APU_side_service_and_reference_request_metadata_caveat; not_hardware_DMA_request) expected_completion={{{completion_text}}} strict_cycle_match={} strict_address_match={} observed_fixture_memory_byte={fixture_byte}",
            format_optional_bool(conceptual_address_match),
            format_optional_bool(strict_completion_cycle_match),
            format_optional_bool(strict_completion_address_match)
        ));
    }
    lines
}

fn format_optional_bool(value: Option<bool>) -> String {
    match value {
        Some(true) => "true".to_string(),
        Some(false) => "false".to_string(),
        None => "<n/a>".to_string(),
    }
}

fn compare_result(
    scenario: &FixtureScenario,
    region: &str,
    expected: &ExpectedResult,
    observed: &ObservedResult,
    mismatches: &mut Vec<String>,
    table_lines: &mut Vec<String>,
) {
    table_lines.extend(request_fetch_table_lines(
        scenario, region, expected, observed,
    ));

    // Output-level events: exact (cycle, level) sequence from reset baseline 0.
    let expected_levels: Vec<(u64, u8)> = expected
        .output_level_events
        .iter()
        .map(|event| (event.cycle, event.level))
        .collect();
    let observed_levels: Vec<(u64, u8)> = observed
        .output_level_events
        .iter()
        .map(|event| (event.cycle, event.level))
        .collect();
    compare_sequence(
        mismatches,
        &scenario.id,
        region,
        "output_level_events(cycle,level)",
        &expected_levels,
        &observed_levels,
        |(cycle, level)| format!("cycle={cycle} level={level}"),
    );

    // Status reads: exact (cycle, open_bus, value) plus derived DMC bits.
    let expected_reads: Vec<(u64, u8, u8)> = expected
        .status_reads
        .iter()
        .map(|read| (read.cycle, read.open_bus, read.value))
        .collect();
    let observed_reads: Vec<(u64, u8, u8)> = observed
        .status_reads
        .iter()
        .map(|read| (read.cycle, read.open_bus, read.value))
        .collect();
    compare_sequence(
        mismatches,
        &scenario.id,
        region,
        "status_reads(cycle,open_bus,value)",
        &expected_reads,
        &observed_reads,
        |(cycle, open_bus, value)| {
            format!("cycle={cycle} open_bus=0x{open_bus:02X} value=0x{value:02X}")
        },
    );
    let max_reads = expected.status_reads.len().max(observed.status_reads.len());
    for index in 0..max_reads {
        if let (Some(expected_read), Some(observed_read)) = (
            expected.status_reads.get(index),
            observed.status_reads.get(index),
        ) {
            if expected_read.dmc_active != observed_read.dmc_active {
                mismatches.push(format!(
                    "scenario={} region={region} field=status_reads.dmc_active index={index} cycle={} label={} expected={} observed={}",
                    scenario.id,
                    expected_read.cycle,
                    expected_read.label,
                    expected_read.dmc_active,
                    observed_read.dmc_active
                ));
            }
            if expected_read.dmc_irq != observed_read.dmc_irq {
                mismatches.push(format!(
                    "scenario={} region={region} field=status_reads.dmc_irq index={index} cycle={} label={} expected={} observed={}",
                    scenario.id,
                    expected_read.cycle,
                    expected_read.label,
                    expected_read.dmc_irq,
                    observed_read.dmc_irq
                ));
            }
        }
    }

    // Observations: exact (cycle, output_level, status_value) plus derived DMC
    // bits. The label is metadata only.
    let expected_observations: Vec<(u64, u8, u8)> = expected
        .observations
        .iter()
        .map(|observation| {
            (
                observation.cycle,
                observation.output_level,
                observation.status_value,
            )
        })
        .collect();
    let observed_observations: Vec<(u64, u8, u8)> = observed
        .observations
        .iter()
        .map(|observation| {
            (
                observation.cycle,
                observation.output_level,
                observation.status_value,
            )
        })
        .collect();
    compare_sequence(
        mismatches,
        &scenario.id,
        region,
        "observations(cycle,output_level,status_value)",
        &expected_observations,
        &observed_observations,
        |(cycle, output_level, status_value)| {
            format!("cycle={cycle} output_level={output_level} status_value=0x{status_value:02X}")
        },
    );
    let max_observations = expected.observations.len().max(observed.observations.len());
    for index in 0..max_observations {
        if let (Some(expected_observation), Some(observed_observation)) = (
            expected.observations.get(index),
            observed.observations.get(index),
        ) {
            if expected_observation.dmc_active != observed_observation.dmc_active {
                mismatches.push(format!(
                    "scenario={} region={region} field=observations.dmc_active index={index} cycle={} label={} expected={} observed={}",
                    scenario.id,
                    expected_observation.cycle,
                    expected_observation.label,
                    expected_observation.dmc_active,
                    observed_observation.dmc_active
                ));
            }
            if expected_observation.dmc_irq != observed_observation.dmc_irq {
                mismatches.push(format!(
                    "scenario={} region={region} field=observations.dmc_irq index={index} cycle={} label={} expected={} observed={}",
                    scenario.id,
                    expected_observation.cycle,
                    expected_observation.label,
                    expected_observation.dmc_irq,
                    observed_observation.dmc_irq
                ));
            }
        }
    }

    // Fetch completions. Local DmcFetch is the documented shared projection:
    // (cpu_cycle, address) strictly compared with rsemu's completion
    // (cycle, address) under the declared synchronous APU-side service
    // abstraction, with the metadata caveat recorded in the table.
    let expected_fetches: Vec<(u64, u16)> = expected
        .fetch_completions
        .iter()
        .map(|completion| (completion.cycle, completion.address))
        .collect();
    let observed_fetches: Vec<(u64, u16)> = observed
        .fetch_completions
        .iter()
        .map(|fetch| (fetch.cycle, fetch.address))
        .collect();
    compare_sequence(
        mismatches,
        &scenario.id,
        region,
        "fetch_completions(cycle,address)[strict_shared_projection_from_DmcFetch]",
        &expected_fetches,
        &observed_fetches,
        |(cycle, address)| format!("cycle={cycle} address=${address:04X}"),
    );

    // Request metadata: conceptual comparison only. ChipComposer has no
    // separate pre-service request API; preserve address/count discrepancies
    // as conceptual classification without treating serial/kind/request
    // scheduling cycles as strict equivalents.
    if expected.fetch_requests.len() != observed.fetch_completions.len() {
        mismatches.push(format!(
            "scenario={} region={region} field=fetch_requests.conceptual_count classification=conceptual_request_metadata_no_local_pre_service_request expected={} observed_DmcFetch={}",
            scenario.id,
            expected.fetch_requests.len(),
            observed.fetch_completions.len()
        ));
    }
    let max_requests = expected
        .fetch_requests
        .len()
        .max(observed.fetch_completions.len());
    for index in 0..max_requests {
        match (
            expected.fetch_requests.get(index),
            observed.fetch_completions.get(index),
        ) {
            (Some(request), Some(fetch)) if request.address == fetch.address => {}
            (Some(request), Some(fetch)) => mismatches.push(format!(
                "scenario={} region={region} field=fetch_requests.conceptual_address classification=conceptual_request_metadata_no_local_pre_service_request index={index} expected=address=${:04X} requested_cycle={} not_before_cycle={} first_observed_cycle={} observed_DmcFetch=address=${:04X} cycle={}",
                scenario.id,
                request.address,
                request.requested_cycle,
                request.not_before_cycle,
                request.first_observed_cycle,
                fetch.address,
                fetch.cycle
            )),
            (Some(request), None) => mismatches.push(format!(
                "scenario={} region={region} field=fetch_requests.conceptual_address classification=conceptual_request_metadata_no_local_pre_service_request index={index} expected=address=${:04X} requested_cycle={} not_before_cycle={} first_observed_cycle={} observed_DmcFetch=<missing>",
                scenario.id,
                request.address,
                request.requested_cycle,
                request.not_before_cycle,
                request.first_observed_cycle
            )),
            (None, Some(fetch)) => mismatches.push(format!(
                "scenario={} region={region} field=fetch_requests.conceptual_address classification=conceptual_request_metadata_no_local_pre_service_request index={index} expected=<missing> observed_DmcFetch=address=${:04X} cycle={}",
                scenario.id, fetch.address, fetch.cycle
            )),
            (None, None) => {}
        }
    }

    // Verify expected completion bytes against the fixture memory.
    for (index, completion) in expected.fetch_completions.iter().enumerate() {
        match fixture_memory_byte(&scenario.dmc_memory, completion.address) {
            Some(fixture_byte) if fixture_byte == completion.byte => {}
            Some(fixture_byte) => mismatches.push(format!(
                "scenario={} region={region} field=fetch_completions.byte_vs_fixture index={index} address=${:04X} expected_fixture_byte=0x{fixture_byte:02X} observed_expected_byte=0x{:02X}",
                scenario.id, completion.address, completion.byte
            )),
            None => mismatches.push(format!(
                "scenario={} region={region} field=fetch_completions.byte_vs_fixture index={index} address=${:04X} expected=address_within_fixture_memory observed=outside_fixture_memory expected_byte=0x{:02X}",
                scenario.id, completion.address, completion.byte
            )),
        }
    }

    // Verify every observed fetch address maps to fixture memory and was
    // serviced from it with no out-of-range local reads.
    for (index, fetch) in observed.fetch_completions.iter().enumerate() {
        if fixture_memory_byte(&scenario.dmc_memory, fetch.address).is_none() {
            mismatches.push(format!(
                "scenario={} region={region} field=fetch_completions.observed_address_in_fixture index={index} cycle={} expected=address_within_fixture_memory observed=address=${:04X}",
                scenario.id, fetch.cycle, fetch.address
            ));
        }
    }
    if !observed.invalid_dmc_reads.is_empty() {
        let addresses = observed
            .invalid_dmc_reads
            .iter()
            .map(|address| format!("${address:04X}"))
            .collect::<Vec<_>>()
            .join(", ");
        mismatches.push(format!(
            "scenario={} region={region} field=dmc_memory.invalid_reads expected=none observed=[{addresses}]",
            scenario.id
        ));
    }

    // Final state: exact (cycle, output_level, status_value) and derived DMC
    // bits.
    if expected.final_state.cycle != observed.final_state.cycle {
        mismatches.push(format!(
            "scenario={} region={region} field=final_state.cycle expected={} observed={}",
            scenario.id, expected.final_state.cycle, observed.final_state.cycle
        ));
    }
    if expected.final_state.output_level != observed.final_state.output_level {
        mismatches.push(format!(
            "scenario={} region={region} field=final_state.output_level cycle={} expected={} observed={}",
            scenario.id,
            expected.final_state.cycle,
            expected.final_state.output_level,
            observed.final_state.output_level
        ));
    }
    if expected.final_state.status_value != observed.final_state.status_value {
        mismatches.push(format!(
            "scenario={} region={region} field=final_state.status_value cycle={} expected=0x{:02X} observed=0x{:02X}",
            scenario.id,
            expected.final_state.cycle,
            expected.final_state.status_value,
            observed.final_state.status_value
        ));
    }
    if expected.final_state.dmc_active != observed.final_state.dmc_active {
        mismatches.push(format!(
            "scenario={} region={region} field=final_state.dmc_active cycle={} expected={} observed={}",
            scenario.id,
            expected.final_state.cycle,
            expected.final_state.dmc_active,
            observed.final_state.dmc_active
        ));
    }
    if expected.final_state.dmc_irq != observed.final_state.dmc_irq {
        mismatches.push(format!(
            "scenario={} region={region} field=final_state.dmc_irq cycle={} expected={} observed={}",
            scenario.id,
            expected.final_state.cycle,
            expected.final_state.dmc_irq,
            observed.final_state.dmc_irq
        ));
    }
}

struct ComparisonScope<'a> {
    fixture_id: &'a str,
    fixture_schema_version: u32,
    fixture_sha256: &'a str,
    expected_output_sha256: &'a str,
    scenario_count: usize,
    result_count: usize,
}

fn scope_header(scope: &ComparisonScope<'_>) -> String {
    format!(
        "scope: fixture_id={} fixture_schema_version={} fixture_sha256={} expected_output_sha256={} regions=[ntsc,pal] scenarios={} results={}\ncomparison_scope: output_level_events(cycle,level); status_reads(cycle,open_bus,value)+dmc_active/dmc_irq; observations(cycle,output_level,status_value)+dmc_active/dmc_irq (label metadata only); fetch_completions(cycle,address) strict shared projection from local DmcFetch observer under the declared synchronous APU-side service abstraction; fetch_requests serial/kind/requested_cycle/not_before_cycle/first_observed_cycle conceptual request-metadata comparison (not_before is rsemu CPU-facing metadata and does not gate adapter service timing; no local pre-service request API; not hardware DMA request); final_state(cycle,output_level,status_value)+dmc_active/dmc_irq; fixture-memory fetched-byte verification. Not compared: irq_line/irq_line_edges, frame_irq flag, fetch_withdrawals, digests, rsemu tool metadata. No tolerance or cycle normalization applied.\n",
        scope.fixture_id,
        scope.fixture_schema_version,
        scope.fixture_sha256,
        scope.expected_output_sha256,
        scope.scenario_count,
        scope.result_count
    )
}

#[test]
fn checked_in_rsemu_dmc_artifacts_match_pinned_hashes_and_schema() {
    let loaded = load_reference_artifacts().unwrap_or_else(|error| {
        panic!("M2 rsemu DMC reference artifact validation failed: {error}")
    });
    assert_eq!(loaded.fixture.schema_version, FIXTURE_SCHEMA_VERSION);
    assert_eq!(loaded.expected.output_schema_version, OUTPUT_SCHEMA_VERSION);
}

#[test]
fn chipcomposer_dmc_output_status_and_request_trace_matches_rsemu_reference() {
    let loaded = load_reference_artifacts().unwrap_or_else(|error| {
        panic!("M2 rsemu DMC reference artifact validation failed: {error}")
    });
    let scope = ComparisonScope {
        fixture_id: &loaded.fixture.fixture_id,
        fixture_schema_version: loaded.fixture.schema_version,
        fixture_sha256: &loaded.fixture_sha256,
        expected_output_sha256: &loaded.expected_output_sha256,
        scenario_count: loaded.fixture.scenarios.len(),
        result_count: loaded.expected.results.len(),
    };

    let mut mismatches = Vec::new();
    let mut table_lines = Vec::new();

    for (scenario_index, scenario) in loaded.fixture.scenarios.iter().enumerate() {
        for (region_index, region) in [Region::Ntsc, Region::Pal].iter().enumerate() {
            let region_name = region.as_str();
            let expected_result = &loaded.expected.results[scenario_index * 2 + region_index];
            let observed = run_scenario(scenario, *region).unwrap_or_else(|error| {
                panic!(
                    "observation run failed before comparison: scenario={} region={region_name}: {error}",
                    scenario.id
                )
            });
            compare_result(
                scenario,
                region_name,
                expected_result,
                &observed,
                &mut mismatches,
                &mut table_lines,
            );
        }
    }

    if !mismatches.is_empty() {
        let mut report = String::new();
        report.push_str(
            "M2 rsemu DMC reference comparison failed with exact discrepancies; no normalization/tolerance/cycle-shift applied.\n",
        );
        report.push_str(&scope_header(&scope));
        report.push_str(&format!("mismatch_count={}\n", mismatches.len()));
        for mismatch in &mismatches {
            report.push_str(&format!("MISMATCH {mismatch}\n"));
        }
        report.push_str(&format!(
            "request_fetch_table_count={}\n",
            table_lines.len()
        ));
        for line in &table_lines {
            report.push_str(line);
            report.push('\n');
        }
        panic!("{report}");
    }

    let report = format!(
        "M2 rsemu DMC reference comparison matched on the declared scope.\n{}{}\n",
        scope_header(&scope),
        table_lines.join("\n")
    );
    println!("{report}");
}
