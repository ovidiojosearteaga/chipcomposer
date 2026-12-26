//! Standalone M2 DMC reference-trace verifier using pinned rsemu crates.
//!
//! Scope: deterministic digital DMC output/status/request traces for the
//! original NTSC RP2A03 and PAL RP2A07 base APU. This is a verification-only
//! oracle; it does not select a production APU, claim hardware truth, model
//! CPU/PPU/bus/OAM-DMA arbitration or CPU stall timing, or compare the overall
//! mixer. See `README.md` for provenance, fixture schema, output fields,
//! comparison method, and limitations.

use std::fmt;
use std::fs;
use std::path::Path;

use rsemu_core::props::Props;
use rsemu_dev_nes::apu::{Apu, DmaKind, DmaRequest, Region};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const TOOL_NAME: &str = "m2-rsemu-dmc";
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

const RESET_MODEL: &str = "rsemu-dev-nes 0.2.2 cold construction (Apu::new with region, put-phase=0, sample-buffer=0): DMC output=0, buffer=None, shift=0, bits_remaining=8, silence=true, timer=0, bytes_remaining=0, irq=false, DMA request=None. This is a deterministic emulator construction state, not a physical power-on/reset claim.";
const PHASE_MODEL: &str = "Apu::new(put-phase=0): CPU cycle 1 is the first APU get cycle, odd CPU cycles are get cycles and even cycles are put cycles. The DMC timer starts at timer=0; its first clock occurs on CPU cycle 1, then every region rate-table period in CPU cycles (NTSC/PAL rates as implemented by rsemu-dev-nes 0.2.2). The output unit starts in an eight-clock empty-shifter/silence interval before loading a fetched byte. rsemu write_control does not reset the DMC timer, and the harness only observes cycles; see the recorded phase limitation.";
const DMA_SERVICE_POLICY: &str = "Test-harness APU-side byte-delivery stub only (not CPU DMA timing): after a CPU-cycle tick, a visible DmaRequest is recorded once per serial and completed at the first CPU cycle c with c >= not_before (same cycle when the request appears during that cycle's tick and is already eligible). Requests created by fixture operations at cycle c are recorded then and become serviceable no earlier than c+1. Completion reads the fixture byte at request.addr and calls Apu::dma_complete(serial, byte) at cycle c. No halt, dummy, alignment, get/put choreography, stall length, OAM arbitration, aborted-DMA timing, or game-cycle timing is modeled or claimed.";
const EVENT_ORDER: &str = "For c = 0..=end_cycle: at c>0 call Apu::advance(1) once; record any newly visible DMA request; service an eligible request at c; apply fixture operations stamped c in listed order; record any DMA request newly created by operations (serviced no earlier than c+1); then sample DMC output level and IRQ line and record transitions. Output-level events are changes from the reset baseline level 0, sampled after the cycle's operations. Status reads call Apu::read(0x15, open_bus). Observations and final state call Apu::peek(0x15, 0), which reports the status byte without side effects.";
const LIMITATIONS: [&str; 10] = [
    "Scope is only the DMC output level, DMC status/IRQ flag as visible through $4015/irq_level, and the APU-side dma_request/dma_complete schedule. It does not emit or compare rsemu's overall mixer/audio output.",
    "rsemu has no public per-channel DAC getters for pulse/triangle/noise; those channels and the nonlinear mixer are outside this tool's scope.",
    "No CPU, PPU, cartridge bus, OAM DMA, DMA halt/dummy/alignment/get choreography, CPU stall count, aborted-DMA timing, or game-cycle timing is modeled or claimed.",
    "The dma_request/dma_complete completion cycles are a deterministic test-harness service schedule, not hardware fetch-get cycles or a ChipComposer CPU stall model.",
    "The deterministic construction/reset state and DMC timer/output-unit phase are rsemu-dev-nes 0.2.2 model policy; they are not a universal physical reset state. In particular, rsemu starts the DMC timer at 0, ticks it on get cycles, does not reset the timer on $4010 writes, and starts the output unit with an eight-clock silence interval.",
    "No overall mixer parity, filtered PCM, analog output, physical-console identity, or hardware truth is claimed. rsemu uses a different Q16 mixer table/formula and the host filter is not modeled here.",
    "rsemu's $4011 same-cycle automatic-update collision is not modeled (the write always takes effect); fixtures avoid same-cycle $4011/timer-clock collisions.",
    "rsemu exposes no direct bits_remaining/bytes_remaining/shift-register getters; byte fetch events and $4015 bit 4/bit 7 are the observable DMC state surfaces used here.",
    "The irq_level output follows rsemu's one-CPU-cycle-delayed irq_out sampling; $4015 bit 7 reports the DMC IRQ flag directly. Later ChipComposer comparison should treat status bit 7 as the primary IRQ evidence and irq_line_edges as reference metadata.",
    "This tool is verification-only and does not resolve ADR-006 or authorize a production APU/driver selection.",
];

const COMPARISON_METHOD: &str = "Reference golden comparison in this tool is exact UTF-8 byte equality between generated canonical JSON output (serde_json pretty serialization with trailing newline, pinned serde/serde_json versions in tool-local Cargo.lock) and the checked-in expected output. For later ChipComposer comparison, feed the same fixture without public API changes: fixture writes -> Apu::write_register(cycle, address, value), fixture reads -> Apu::read_register(cycle, 0x4015, open_bus), fixture DMC memory -> DmcMemory::read_dmc, end_cycle -> advance_to, and DmcFetchObserver records DmcFetch { cpu_cycle, address }. Compare integers/sequences exactly: output_level_events (cycle, level), status_reads (cycle, open_bus, value), observations (cycle, output_level, status_value; label is metadata), fetch_completions (cycle, address; byte is the fixture memory byte at address), and final_state (cycle, output_level, status_value); compare booleans derived from status bits. Do not apply tolerances or silently normalize reset-phase/DMA-service differences: rsemu's documented reset timer/shifter phase and the harness dma_request/dma_complete service schedule are reference-specific, so any cycle mismatch is reported as an exact discrepancy requiring a separate approved mapping decision. fetch_requests scheduling metadata (serial/kind/requested_cycle/not_before_cycle/first_observed_cycle), fetch_withdrawals, observations.irq_line, and irq_line_edges are recorded reference metadata; ChipComposer's current public API has no IRQ-line getter or request metadata equivalent.";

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureFile {
    pub schema_version: u32,
    pub fixture_id: String,
    pub description: String,
    pub scenarios: Vec<Scenario>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub description: String,
    pub dmc_memory: DmcMemoryFixture,
    pub end_cycle: u64,
    pub ops: Vec<FixtureOp>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DmcMemoryFixture {
    pub base: u16,
    pub bytes: Vec<u8>,
}

impl DmcMemoryFixture {
    fn validate(&self, scenario_id: &str) -> Result<()> {
        if self.bytes.is_empty() {
            return Err(VerifyError(format!(
                "scenario `{scenario_id}`: dmc_memory.bytes must be non-empty"
            )));
        }
        let end = u32::from(self.base) + self.bytes.len() as u32;
        if end > 0x1_0000 {
            return Err(VerifyError(format!(
                "scenario `{scenario_id}`: dmc_memory range crosses $FFFF"
            )));
        }
        Ok(())
    }

    fn read(&self, address: u16) -> Option<u8> {
        let offset = u32::from(address).checked_sub(u32::from(self.base))?;
        self.bytes.get(offset as usize).copied()
    }

    fn canonical_sha256(&self) -> String {
        let mut bytes = Vec::with_capacity(2 + self.bytes.len());
        bytes.extend_from_slice(&self.base.to_le_bytes());
        bytes.extend_from_slice(&self.bytes);
        sha256_hex(&bytes)
    }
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ReferenceOutput {
    pub output_schema_version: u32,
    pub tool: ToolInfo,
    pub fixture: FixtureInfo,
    pub results_sha256: String,
    pub results: Vec<ScenarioResult>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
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
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ReferenceProvenance {
    pub rsemu_dev_nes: ReferenceCrate,
    pub rsemu_core: ReferenceCrate,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ReferenceCrate {
    pub version: &'static str,
    pub crates_io_checksum_sha256: &'static str,
    pub git_commit: &'static str,
    pub license: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FixtureInfo {
    pub fixture_id: String,
    pub fixture_schema_version: u32,
    pub description: String,
    pub fixture_file_sha256: String,
    pub scenario_count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ScenarioResult {
    pub scenario: String,
    pub scenario_description: String,
    pub region: &'static str,
    pub end_cycle: u64,
    pub dmc_memory_base: u16,
    pub dmc_memory_len: usize,
    pub dmc_memory_sha256: String,
    pub output_level_events: Vec<LevelEvent>,
    pub fetch_requests: Vec<FetchRequestEvent>,
    pub fetch_completions: Vec<FetchCompletionEvent>,
    pub fetch_withdrawals: Vec<FetchWithdrawalEvent>,
    pub status_reads: Vec<StatusReadEvent>,
    pub observations: Vec<ObservationEvent>,
    pub irq_line_edges: Vec<IrqLineEdge>,
    pub final_state: FinalState,
    pub digests: ResultDigests,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LevelEvent {
    pub cycle: u64,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FetchRequestEvent {
    pub serial: u64,
    pub kind: &'static str,
    pub address: u16,
    pub requested_cycle: u64,
    pub not_before_cycle: u64,
    pub first_observed_cycle: u64,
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
pub struct FetchWithdrawalEvent {
    pub serial: u64,
    pub cycle: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StatusReadEvent {
    pub cycle: u64,
    pub label: String,
    pub open_bus: u8,
    pub value: u8,
    pub dmc_active: bool,
    pub frame_irq: bool,
    pub dmc_irq: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ObservationEvent {
    pub cycle: u64,
    pub label: String,
    pub output_level: u8,
    pub status_value: u8,
    pub dmc_active: bool,
    pub frame_irq: bool,
    pub dmc_irq: bool,
    pub irq_line: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FinalState {
    pub cycle: u64,
    pub output_level: u8,
    pub status_value: u8,
    pub dmc_active: bool,
    pub frame_irq: bool,
    pub dmc_irq: bool,
    pub irq_line: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct IrqLineEdge {
    pub cycle: u64,
    pub line: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResultDigests {
    pub output_level_events_sha256: String,
    pub fetch_requests_sha256: String,
    pub fetch_completions_sha256: String,
    pub fetch_withdrawals_sha256: String,
    pub status_reads_sha256: String,
    pub observations_sha256: String,
    pub irq_line_edges_sha256: String,
    pub fetched_bytes_sha256: String,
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

fn irq_line_name(high: bool) -> &'static str {
    if high { "high" } else { "low" }
}

pub fn parse_fixture(bytes: &[u8]) -> Result<FixtureFile> {
    let fixture: FixtureFile =
        serde_json::from_slice(bytes).map_err(|e| VerifyError(format!("fixture JSON: {e}")))?;
    validate_fixture(&fixture)?;
    Ok(fixture)
}

fn validate_fixture(fixture: &FixtureFile) -> Result<()> {
    if fixture.schema_version != FIXTURE_SCHEMA_VERSION {
        return Err(VerifyError(format!(
            "unsupported fixture schema_version {} (expected {FIXTURE_SCHEMA_VERSION})",
            fixture.schema_version
        )));
    }
    if fixture.fixture_id.trim().is_empty() {
        return Err(VerifyError("fixture_id must be non-empty".into()));
    }
    if fixture.scenarios.is_empty() {
        return Err(VerifyError(
            "fixture must contain at least one scenario".into(),
        ));
    }
    let mut seen_ids = std::collections::BTreeSet::new();
    for scenario in &fixture.scenarios {
        if scenario.id.trim().is_empty() {
            return Err(VerifyError("scenario id must be non-empty".into()));
        }
        if !seen_ids.insert(scenario.id.as_str()) {
            return Err(VerifyError(format!(
                "duplicate scenario id `{}`",
                scenario.id
            )));
        }
        scenario.dmc_memory.validate(&scenario.id)?;
        let mut last_cycle = 0u64;
        let mut first = true;
        for op in &scenario.ops {
            let cycle = op.cycle();
            if !first && cycle < last_cycle {
                return Err(VerifyError(format!(
                    "scenario `{}`: operations are not in nondecreasing cycle order ({} after {})",
                    scenario.id, cycle, last_cycle
                )));
            }
            if cycle > scenario.end_cycle {
                return Err(VerifyError(format!(
                    "scenario `{}`: operation at cycle {cycle} exceeds end_cycle {}",
                    scenario.id, scenario.end_cycle
                )));
            }
            match op {
                FixtureOp::Write { address, .. } => {
                    if !matches!(
                        *address,
                        0x4010 | 0x4011 | 0x4012 | 0x4013 | 0x4015 | 0x4017
                    ) {
                        return Err(VerifyError(format!(
                            "scenario `{}`: write address ${address:04X} is outside the DMC/status/frame whitelist",
                            scenario.id
                        )));
                    }
                }
                FixtureOp::Read { address, .. } => {
                    if *address != 0x4015 {
                        return Err(VerifyError(format!(
                            "scenario `{}`: read address ${address:04X} is not $4015",
                            scenario.id
                        )));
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

fn run_fixture(fixture_bytes: &[u8]) -> Result<ReferenceOutput> {
    let fixture = parse_fixture(fixture_bytes)?;
    let fixture_sha256 = sha256_hex(fixture_bytes);
    let mut results = Vec::with_capacity(fixture.scenarios.len() * 2);
    for scenario in &fixture.scenarios {
        for region in [Region::Ntsc, Region::Pal] {
            results.push(run_scenario(scenario, region)?);
        }
    }
    let results_sha256 = json_sha256(&results)?;
    Ok(ReferenceOutput {
        output_schema_version: OUTPUT_SCHEMA_VERSION,
        tool: ToolInfo {
            name: TOOL_NAME,
            scope: "verification-only deterministic digital DMC output/status/request reference oracle for NTSC/PAL base APU; not production APU selection or hardware truth",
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
        },
        fixture: FixtureInfo {
            fixture_id: fixture.fixture_id.clone(),
            fixture_schema_version: fixture.schema_version,
            description: fixture.description.clone(),
            fixture_file_sha256: fixture_sha256,
            scenario_count: fixture.scenarios.len(),
        },
        results_sha256,
        results,
    })
}

fn run_scenario(scenario: &Scenario, region: Region) -> Result<ScenarioResult> {
    let region_name = match region {
        Region::Ntsc => "ntsc",
        Region::Pal => "pal",
        _ => {
            return Err(VerifyError(format!(
                "scenario `{}`: unsupported region from call",
                scenario.id
            )));
        }
    };
    let props = Props::new()
        .with("region", region_name)
        .with("sample-buffer", 0u64)
        .with("put-phase", 0u64);
    let apu = Apu::new(&props)
        .map_err(|e| VerifyError(format!("scenario `{}` at {region_name}: {e}", scenario.id)))?;

    let mut output_level_events = Vec::new();
    let mut fetch_requests = Vec::new();
    let mut fetch_completions = Vec::new();
    let mut fetch_withdrawals = Vec::new();
    let mut status_reads = Vec::new();
    let mut observations = Vec::new();
    let mut irq_line_edges = Vec::new();
    let mut fetched_bytes = Vec::new();

    let mut last_level = apu.dmc_output();
    let mut last_irq_high = apu.irq_level().is_high();
    let mut pending_request: Option<DmaRequest> = None;
    let mut op_index = 0usize;

    for cycle in 0..=scenario.end_cycle {
        if cycle > 0 {
            apu.advance(1);
        }

        observe_pending_request(
            cycle,
            &apu,
            &mut pending_request,
            &mut fetch_requests,
            &mut fetch_withdrawals,
        );

        if let Some(request) = apu.dma_request()
            && cycle >= request.not_before
        {
            let byte = scenario.dmc_memory.read(request.addr).ok_or_else(|| {
                VerifyError(format!(
                    "scenario `{}` at {region_name}: DMC fetch address ${:04X} at cycle {cycle} is outside fixture memory ${:04X}..+{}",
                    scenario.id,
                    request.addr,
                    scenario.dmc_memory.base,
                    scenario.dmc_memory.bytes.len()
                ))
            })?;
            let accepted = apu.dma_complete(request.serial, byte);
            fetch_completions.push(FetchCompletionEvent {
                serial: request.serial,
                kind: kind_name(request.kind),
                cycle,
                address: request.addr,
                byte,
                accepted,
            });
            if accepted {
                fetched_bytes.push(byte);
                pending_request = None;
            }
        }

        while op_index < scenario.ops.len() && scenario.ops[op_index].cycle() == cycle {
            match &scenario.ops[op_index] {
                FixtureOp::Write { address, value, .. } => {
                    if !matches!(
                        *address,
                        0x4010 | 0x4011 | 0x4012 | 0x4013 | 0x4015 | 0x4017
                    ) {
                        return Err(VerifyError(format!(
                            "scenario `{}` at {region_name}: unsupported write ${address:04X}",
                            scenario.id
                        )));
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
                        dmc_active: value & 0x10 != 0,
                        frame_irq: value & 0x40 != 0,
                        dmc_irq: value & 0x80 != 0,
                    });
                }
                FixtureOp::Observe { label, .. } => {
                    let value = apu.peek(0x15, 0);
                    observations.push(ObservationEvent {
                        cycle,
                        label: label.clone(),
                        output_level: apu.dmc_output(),
                        status_value: value,
                        dmc_active: value & 0x10 != 0,
                        frame_irq: value & 0x40 != 0,
                        dmc_irq: value & 0x80 != 0,
                        irq_line: irq_line_name(apu.irq_level().is_high()),
                    });
                }
            }
            op_index += 1;
        }

        observe_pending_request(
            cycle,
            &apu,
            &mut pending_request,
            &mut fetch_requests,
            &mut fetch_withdrawals,
        );

        let level = apu.dmc_output();
        if level != last_level {
            output_level_events.push(LevelEvent { cycle, level });
            last_level = level;
        }
        let irq_high = apu.irq_level().is_high();
        if irq_high != last_irq_high {
            irq_line_edges.push(IrqLineEdge {
                cycle,
                line: irq_line_name(irq_high),
            });
            last_irq_high = irq_high;
        }
    }

    if op_index != scenario.ops.len() {
        return Err(VerifyError(format!(
            "scenario `{}` at {region_name}: not all operations were applied",
            scenario.id
        )));
    }

    let final_status = apu.peek(0x15, 0);
    let final_state = FinalState {
        cycle: scenario.end_cycle,
        output_level: apu.dmc_output(),
        status_value: final_status,
        dmc_active: final_status & 0x10 != 0,
        frame_irq: final_status & 0x40 != 0,
        dmc_irq: final_status & 0x80 != 0,
        irq_line: irq_line_name(apu.irq_level().is_high()),
    };
    let digests = ResultDigests {
        output_level_events_sha256: json_sha256(&output_level_events)?,
        fetch_requests_sha256: json_sha256(&fetch_requests)?,
        fetch_completions_sha256: json_sha256(&fetch_completions)?,
        fetch_withdrawals_sha256: json_sha256(&fetch_withdrawals)?,
        status_reads_sha256: json_sha256(&status_reads)?,
        observations_sha256: json_sha256(&observations)?,
        irq_line_edges_sha256: json_sha256(&irq_line_edges)?,
        fetched_bytes_sha256: sha256_hex(&fetched_bytes),
    };

    Ok(ScenarioResult {
        scenario: scenario.id.clone(),
        scenario_description: scenario.description.clone(),
        region: region_name,
        end_cycle: scenario.end_cycle,
        dmc_memory_base: scenario.dmc_memory.base,
        dmc_memory_len: scenario.dmc_memory.bytes.len(),
        dmc_memory_sha256: scenario.dmc_memory.canonical_sha256(),
        output_level_events,
        fetch_requests,
        fetch_completions,
        fetch_withdrawals,
        status_reads,
        observations,
        irq_line_edges,
        final_state,
        digests,
    })
}

fn observe_pending_request(
    cycle: u64,
    apu: &Apu,
    pending_request: &mut Option<DmaRequest>,
    fetch_requests: &mut Vec<FetchRequestEvent>,
    fetch_withdrawals: &mut Vec<FetchWithdrawalEvent>,
) {
    match apu.dma_request() {
        Some(request) => {
            if pending_request.map(|p| p.serial) != Some(request.serial) {
                fetch_requests.push(FetchRequestEvent {
                    serial: request.serial,
                    kind: kind_name(request.kind),
                    address: request.addr,
                    requested_cycle: request.at,
                    not_before_cycle: request.not_before,
                    first_observed_cycle: cycle,
                });
                *pending_request = Some(request);
            }
        }
        None => {
            if let Some(previous) = pending_request.take() {
                fetch_withdrawals.push(FetchWithdrawalEvent {
                    serial: previous.serial,
                    cycle,
                });
            }
        }
    }
}

pub fn generate_output_bytes(fixture_bytes: &[u8]) -> Result<Vec<u8>> {
    let output = run_fixture(fixture_bytes)?;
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
        return Err(VerifyError(format!(
            "output mismatch: expected sha256 {expected_sha}, generated sha256 {generated_sha}"
        )));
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
