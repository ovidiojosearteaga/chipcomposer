//! Bounded CPU-emitted base-APU differential against the reproducible
//! project-owned MesenCE probe corpus (M2 Criterion 2, C2-D6 option B).
//!
//! This test consumes the checked-in, hash-pinned NTSC and PAL traces from
//! `verification/m2-mesence-probe/expected/` plus the project-owned generated
//! NROM image, generator source, Lua adapter, and portable settings. It drives
//! `nes_apu::Apu` in the recorded region from its reset state using the exact
//! recorded CPU-emitted cycles, addresses, and values (no cycle shift, offset,
//! tolerance, or transformation). A `DmcMemory` adapter reads sample bytes from
//! the checked-in PRG ROM.
//!
//! Exact pass/fail surfaces under the pinned cycle mapping:
//! - ordered CPU-emitted APU write schedule/cycles/addresses/values;
//! - `$4018` CPU test-mode pulse output reads (`pulse1 | pulse2 << 4`);
//! - `$4015` CPU status reads (bit 5 open-bus passthrough comes from the
//!   recorded CPU read value because open bus is outside the APU state);
//! - checkpoint derived `$4015` status (length/DMC-active/DMC-IRQ/frame-IRQ
//!   bits, no open-bus bit 5);
//! - bounded pulse1/pulse2 outputs, post-activation triangle output, direct DMC
//!   level checkpoints (markers 0..=6, before playback bit updates), and settled
//!   frame mode/inhibit/frame-IRQ state at checkpoints, all verified away from
//!   `$4017` pending-window and same-cycle frame-ordering coincidences;
//! - `$4019` triangle output nibble (post-activation).
//!
//! Explicitly non-failing diagnostics (recorded and printed, never used as
//! pass/fail):
//! - noise reset-phase/output/LFSR differences (MesenCE cold `timer=0` / early
//!   first shift vs ChipComposer full-period `timer_counter=4` / first shift
//!   CPU cycle 4; Hardware Research adjudicated this as an uncertain reset-policy
//!   difference, not a production defect; rsemu base-APU corpus is the primary
//!   exact noise oracle with its declared reset patch);
//! - triangle reset held-DAC difference (ChipComposer reset output 15 vs
//!   MesenCE reset output 0; C2-D3 declared deterministic policy). Recorded
//!   checkpoints are all post-activation, where triangle output is compared
//!   exactly;
//! - strict DMC DMA/service timing and post-playback DMC output timing (markers
//!   7..=9 and `$401A` reads are diagnostic only);
//! - `$4017` pending-window internals and same-cycle frame-clock vs channel
//!   timer ordering coincidences;
//! - raw MesenCE frame/DMC/noise internal state fields that are not equivalent
//!   digital surfaces.
//!
//! Scope and honesty notes:
//! - This is a bounded CPU-emitted probe differential, not full composition
//!   replay, arbitrary cycle-0/tied writes, mixer/PCM comparison, hardware
//!   truth, analog identity, or full reset conformance.
//! - The historical `fixtures/m2_mesen_pulse_reference_v1/` traces are
//!   immutable historical evidence and are not regenerated or modified here.
//! - MesenCE is GPL-3.0 external tooling only; no source or binary is vendored
//!   or linked. AccuracyCoin is not copied or derived.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use nes_apu::{Apu, DmcFetch, DmcFetchObserver, DmcMemory, FrameMode};
use nes_hardware::Region;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

const NTSC_TRACE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/expected/ntsc_trace.jsonl"
);
const PAL_TRACE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/expected/pal_trace.jsonl"
);
const ROM_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/m2_mesence_probe_v1.nes"
);
const GENERATOR_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/gen_probe_rom.rs"
);
const ADAPTER_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/m2_mesence_probe.lua"
);
const SETTINGS_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/m2-mesence-probe/settings.json"
);

const PROBE_SCHEMA: &str = "chipcomposer-m2-mesence-probe-trace-v1";
const ADAPTER_NAME: &str = "mesence-lua-probe-v1";
const CATCH_UP_PATH: &str = "emu.read(0x4015, emu.memType.nesDebug) then emu.getState()";
const MARKER_ADDRESS: u64 = 0x00F0;
const FINAL_MARKER: u64 = 9;

const NTSC_TRACE_SHA256: &str = "aedbd0dfaf6930f59c2e327e1e2a2de8489cc7aa76e5a295a7dfc85a7fd1f638";
const PAL_TRACE_SHA256: &str = "7c1b84cd8911b17b959d2de9232d1f7abc965af337dfd56b2dcd05d1835dcef1";
const ROM_SHA256: &str = "cb11894d3aa2b19409db57cecbd475aa2c64604d455da46bed1aac40c783054e";
const GENERATOR_SHA256: &str = "82a577fd40473c636ab38c0d5cf004440ccbca795f982f25ab6f1999c89981a4";
const ADAPTER_SHA256: &str = "e5fd4b918ab17e4de455b6489c66c09d5b1902500783e8f02cee94f456918956";
const SETTINGS_SHA256: &str = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

const MESENCE_VERSION: &str = "2.2.1";
const MESENCE_SOURCE_COMMIT: &str = "20ba206cef5ba207c21203176d02cb9f43dda9fb";
const MESENCE_SOURCE_ARCHIVE_SHA256: &str =
    "10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395";
const MESENCE_RELEASE_ZIP_SHA256: &str =
    "c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f";
const MESENCE_BINARY_SHA256: &str =
    "64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334";

const EXPECTED_WRITES_NTSC: [(u64, u16, u8); 27] = [
    (13, 0x4015, 0x0F),
    (19, 0x4000, 0xBC),
    (25, 0x4001, 0x08),
    (31, 0x4002, 0x20),
    (37, 0x4003, 0x08),
    (43, 0x4004, 0xFA),
    (49, 0x4005, 0x00),
    (55, 0x4006, 0x40),
    (61, 0x4007, 0x08),
    (67, 0x4008, 0xFF),
    (73, 0x400A, 0x20),
    (79, 0x400B, 0x08),
    (85, 0x400C, 0x39),
    (91, 0x400E, 0x04),
    (97, 0x400F, 0x08),
    (123, 0x4017, 0xC0),
    (519, 0x4017, 0x40),
    (560, 0x4017, 0x80),
    (601, 0x4010, 0x4F),
    (607, 0x4010, 0x8F),
    (613, 0x4012, 0x80),
    (619, 0x4013, 0x00),
    (625, 0x4011, 0x40),
    (636, 0x4011, 0x20),
    (647, 0x4015, 0x1F),
    (1906, 0x4015, 0x0F),
    (1937, 0x400E, 0x84),
];

const EXPECTED_WRITES_PAL: [(u64, u16, u8); 27] = [
    (13, 0x4015, 0x0F),
    (19, 0x4000, 0xBC),
    (25, 0x4001, 0x08),
    (31, 0x4002, 0x20),
    (37, 0x4003, 0x08),
    (43, 0x4004, 0xFA),
    (49, 0x4005, 0x00),
    (55, 0x4006, 0x40),
    (61, 0x4007, 0x08),
    (67, 0x4008, 0xFF),
    (73, 0x400A, 0x20),
    (79, 0x400B, 0x08),
    (85, 0x400C, 0x39),
    (91, 0x400E, 0x04),
    (97, 0x400F, 0x08),
    (123, 0x4017, 0xC0),
    (519, 0x4017, 0x40),
    (560, 0x4017, 0x80),
    (601, 0x4010, 0x4F),
    (607, 0x4010, 0x8F),
    (613, 0x4012, 0x80),
    (619, 0x4013, 0x00),
    (625, 0x4011, 0x40),
    (636, 0x4011, 0x20),
    (647, 0x4015, 0x1F),
    (1907, 0x4015, 0x0F),
    (1938, 0x400E, 0x84),
];

const EXPECTED_READS_NTSC: [(u64, u16, u8); 4] = [
    (2001, 0x4015, 0x0F),
    (2008, 0x4018, 0xA0),
    (2015, 0x4019, 0x99),
    (2022, 0x401A, 0x30),
];

const EXPECTED_READS_PAL: [(u64, u16, u8); 4] = [
    (2002, 0x4015, 0x0F),
    (2009, 0x4018, 0xA0),
    (2016, 0x4019, 0x99),
    (2023, 0x401A, 0x30),
];

const EXPECTED_CHECKPOINTS_NTSC: [(u64, u64); 10] = [
    (228, 0),
    (513, 1),
    (554, 2),
    (595, 3),
    (630, 4),
    (641, 5),
    (755, 6),
    (1900, 7),
    (1931, 8),
    (2030, 9),
];

const EXPECTED_CHECKPOINTS_PAL: [(u64, u64); 10] = [
    (228, 0),
    (513, 1),
    (554, 2),
    (595, 3),
    (630, 4),
    (641, 5),
    (756, 6),
    (1901, 7),
    (1932, 8),
    (2031, 9),
];

const EXPECTED_CHECKPOINT_STATUS: [u8; 10] = [15, 15, 15, 15, 15, 15, 143, 143, 15, 15];

struct RegionCase {
    region: Region,
    label: &'static str,
    path: &'static str,
    pinned_sha256: &'static str,
    trace_region: &'static str,
    clock_rate: u64,
    expected_writes: &'static [(u64, u16, u8)],
    expected_reads: &'static [(u64, u16, u8)],
    expected_checkpoints: &'static [(u64, u64)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TraceWrite {
    cpu_cycle: u64,
    address: u16,
    value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TraceRead {
    cpu_cycle: u64,
    address: u16,
    value: u8,
}

#[derive(Debug, Clone)]
enum TraceEvent {
    Write(TraceWrite),
    Read(TraceRead),
    Checkpoint {
        cpu_cycle: u64,
        marker_value: u64,
        data: Map<String, Value>,
    },
}

struct ParsedTrace {
    header: Map<String, Value>,
    events: Vec<TraceEvent>,
    summary: Map<String, Value>,
}

struct ProbeDmcMemory<'a> {
    prg: &'a [u8],
}

impl DmcMemory for ProbeDmcMemory<'_> {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        if cpu_address >= 0xC000 {
            self.prg[usize::from(cpu_address - 0xC000)]
        } else {
            0
        }
    }
}

struct ProbeFetchObserver {
    fetches: Rc<RefCell<Vec<DmcFetch>>>,
}

impl DmcFetchObserver for ProbeFetchObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.fetches.borrow_mut().push(fetch);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn read_pinned_file(path: &str, expected_sha256: &str, label: &str) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|error| format!("read {label} {path}: {error}"))?;
    let observed = sha256_hex(&bytes);
    if observed != expected_sha256 {
        return Err(format!(
            "{label} sha256 mismatch: expected pinned {expected_sha256}, observed {observed}"
        ));
    }
    Ok(bytes)
}

fn object<'a>(value: &'a Value, context: &str) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{context}: value is not a JSON object"))
}

fn field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<&'a Value, String> {
    object
        .get(key)
        .ok_or_else(|| format!("{context}: missing field `{key}`"))
}

fn u64_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<u64, String> {
    field(object, key, context)?
        .as_u64()
        .ok_or_else(|| format!("{context}: field `{key}` is not an unsigned integer"))
}

fn u16_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<u16, String> {
    let value = u64_field(object, key, context)?;
    u16::try_from(value).map_err(|_| format!("{context}: field `{key}` value {value} exceeds u16"))
}

fn u8_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<u8, String> {
    let value = u64_field(object, key, context)?;
    u8::try_from(value).map_err(|_| format!("{context}: field `{key}` value {value} exceeds u8"))
}

fn bool_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<bool, String> {
    field(object, key, context)?
        .as_bool()
        .ok_or_else(|| format!("{context}: field `{key}` is not a boolean"))
}

fn str_field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<&'a str, String> {
    field(object, key, context)?
        .as_str()
        .ok_or_else(|| format!("{context}: field `{key}` is not a string"))
}

fn nested_object<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<&'a Map<String, Value>, String> {
    let nested_context = format!("{context}.{key}");
    field(object, key, context)?
        .as_object()
        .ok_or_else(|| format!("{nested_context}: value is not a JSON object"))
}

fn nested_value<'a>(
    object: &'a Map<String, Value>,
    outer_key: &str,
    inner_key: &str,
    context: &str,
) -> Result<&'a Value, String> {
    let outer = nested_object(object, outer_key, context)?;
    field(outer, inner_key, &format!("{context}.{outer_key}"))
}

fn nested_raw_string(
    object: &Map<String, Value>,
    outer_key: &str,
    inner_key: &str,
    context: &str,
) -> String {
    nested_value(object, outer_key, inner_key, context)
        .map(ToString::to_string)
        .unwrap_or_else(|error| format!("unavailable({error})"))
}

fn nested_u64(
    object: &Map<String, Value>,
    outer_key: &str,
    inner_key: &str,
    context: &str,
) -> Result<u64, String> {
    let outer = nested_object(object, outer_key, context)?;
    u64_field(outer, inner_key, &format!("{context}.{outer_key}"))
}

fn nested_bool(
    object: &Map<String, Value>,
    outer_key: &str,
    inner_key: &str,
    context: &str,
) -> Result<bool, String> {
    let outer = nested_object(object, outer_key, context)?;
    bool_field(outer, inner_key, &format!("{context}.{outer_key}"))
}

fn nested_u8(
    object: &Map<String, Value>,
    outer_key: &str,
    inner_key: &str,
    context: &str,
) -> Result<u8, String> {
    let outer = nested_object(object, outer_key, context)?;
    u8_field(outer, inner_key, &format!("{context}.{outer_key}"))
}

fn validate_header(case: &RegionCase, header: &Map<String, Value>) -> Result<(), String> {
    let context = format!("{} trace header", case.label);
    let expected_strings = [
        ("schema", PROBE_SCHEMA),
        ("tool", "MesenCE"),
        ("mesence_version", MESENCE_VERSION),
        ("mesence_source_commit", MESENCE_SOURCE_COMMIT),
        (
            "mesence_source_archive_sha256",
            MESENCE_SOURCE_ARCHIVE_SHA256,
        ),
        (
            "mesence_linux_release_zip_sha256",
            MESENCE_RELEASE_ZIP_SHA256,
        ),
        ("mesence_binary_sha256", MESENCE_BINARY_SHA256),
        ("adapter", ADAPTER_NAME),
        ("adapter_sha256", ADAPTER_SHA256),
        ("settings_file", "settings.json"),
        ("settings_sha256", SETTINGS_SHA256),
        ("rom_file", "m2_mesence_probe_v1.nes"),
        ("rom_sha256", ROM_SHA256),
        ("region", case.trace_region),
        ("console_type", "Nes"),
        ("catch_up_path", CATCH_UP_PATH),
    ];
    for (key, expected) in expected_strings {
        let observed = str_field(header, key, &context)?;
        if observed != expected {
            return Err(format!(
                "{context}: field `{key}` expected `{expected}`, observed `{observed}`"
            ));
        }
    }
    if u64_field(header, "clock_rate", &context)? != case.clock_rate {
        return Err(format!(
            "{context}: clock_rate expected {}, observed {}",
            case.clock_rate,
            u64_field(header, "clock_rate", &context)?
        ));
    }
    if u64_field(header, "marker_address", &context)? != MARKER_ADDRESS {
        return Err(format!("{context}: marker_address is not {MARKER_ADDRESS}"));
    }
    if u64_field(header, "final_marker", &context)? != FINAL_MARKER {
        return Err(format!("{context}: final_marker is not {FINAL_MARKER}"));
    }
    let expected_read_scope = Value::Array(vec![
        Value::from(0x4015u64),
        Value::from(0x4018u64),
        Value::from(0x4019u64),
        Value::from(0x401Au64),
    ]);
    if field(header, "read_scope", &context)? != &expected_read_scope {
        return Err(format!("{context}: unexpected read_scope"));
    }
    let expected_write_scope = Value::Array(vec![Value::from(0x4000u64), Value::from(0x4017u64)]);
    if field(header, "write_scope", &context)? != &expected_write_scope {
        return Err(format!("{context}: unexpected write_scope"));
    }
    Ok(())
}

fn validate_summary(
    case: &RegionCase,
    summary: &Map<String, Value>,
    expected_cycle: u64,
) -> Result<(), String> {
    let context = format!("{} trace summary", case.label);
    let expected_u64 = [
        ("write_count", case.expected_writes.len() as u64),
        ("read_count", case.expected_reads.len() as u64),
        ("checkpoint_count", case.expected_checkpoints.len() as u64),
        ("cpu_cycle", expected_cycle),
        ("master_clock", expected_cycle),
        ("final_marker", FINAL_MARKER),
        ("final_clock_rate", case.clock_rate),
        ("final_state_cpu_cycle", expected_cycle),
        ("final_state_masterClock", expected_cycle),
    ];
    for (key, expected) in expected_u64 {
        let observed = u64_field(summary, key, &context)?;
        if observed != expected {
            return Err(format!(
                "{context}: field `{key}` expected {expected}, observed {observed}"
            ));
        }
    }
    let expected_bools = [
        ("marker_sequence_ok", true),
        ("irq_seen", false),
        ("nmi_seen", false),
        ("get_state_only_catch_up_used", false),
        ("trace_complete", true),
    ];
    for (key, expected) in expected_bools {
        let observed = bool_field(summary, key, &context)?;
        if observed != expected {
            return Err(format!(
                "{context}: field `{key}` expected {expected}, observed {observed}"
            ));
        }
    }
    let expected_strings = [
        ("write_scope", "$4000-$4017 CPU writes"),
        ("read_scope", "$4015 and $4018-$401A CPU reads"),
        ("catch_up_path", CATCH_UP_PATH),
        ("final_region", case.trace_region),
    ];
    for (key, expected) in expected_strings {
        let observed = str_field(summary, key, &context)?;
        if observed != expected {
            return Err(format!(
                "{context}: field `{key}` expected `{expected}`, observed `{observed}`"
            ));
        }
    }
    Ok(())
}

fn load_trace(case: &RegionCase) -> Result<ParsedTrace, String> {
    let bytes = read_pinned_file(case.path, case.pinned_sha256, case.label)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|error| format!("{} trace is not UTF-8: {error}", case.label))?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() || lines.iter().any(|line| line.trim().is_empty()) {
        return Err(format!(
            "{} trace is empty or has an empty line",
            case.label
        ));
    }

    let mut header = None;
    let mut events = Vec::new();
    let mut summary = None;
    let mut write_count = 0usize;
    let mut read_count = 0usize;
    let mut checkpoint_count = 0usize;

    for (index, line) in lines.iter().enumerate() {
        let context = format!("{} trace line {}", case.label, index + 1);
        let value: Value = serde_json::from_str(line)
            .map_err(|error| format!("{context}: JSON parse error: {error}"))?;
        let object = object(&value, &context)?;
        let seq = u64_field(object, "seq", &context)?;
        if seq != index as u64 + 1 {
            return Err(format!(
                "{context}: seq {seq} is not expected {}",
                index + 1
            ));
        }
        let line_type = str_field(object, "type", &context)?;
        match line_type {
            "header" => {
                if index != 0 || header.is_some() {
                    return Err(format!(
                        "{context}: header must be the first and only header"
                    ));
                }
                validate_header(case, object)?;
                header = Some(object.clone());
            }
            "write" => {
                if header.is_none() {
                    return Err(format!("{context}: write appears before header"));
                }
                if summary.is_some() {
                    return Err(format!("{context}: write appears after summary"));
                }
                let cpu_cycle = u64_field(object, "cpu_cycle", &context)?;
                if u64_field(object, "master_clock", &context)? != cpu_cycle {
                    return Err(format!(
                        "{context}: master_clock does not equal cpu_cycle {cpu_cycle}"
                    ));
                }
                let address = u16_field(object, "address", &context)?;
                let write_value = u8_field(object, "value", &context)?;
                let expected = case
                    .expected_writes
                    .get(write_count)
                    .ok_or_else(|| format!("{context}: unexpected extra write event"))?;
                if (cpu_cycle, address, write_value) != *expected {
                    return Err(format!(
                        "{context}: write[{write_count}] mismatch: expected cycle={} address=${:04X} value=0x{:02X}, observed cycle={cpu_cycle} address=${address:04X} value=0x{write_value:02X}",
                        expected.0, expected.1, expected.2
                    ));
                }
                write_count += 1;
                events.push(TraceEvent::Write(TraceWrite {
                    cpu_cycle,
                    address,
                    value: write_value,
                }));
            }
            "read" => {
                if header.is_none() {
                    return Err(format!("{context}: read appears before header"));
                }
                if summary.is_some() {
                    return Err(format!("{context}: read appears after summary"));
                }
                let cpu_cycle = u64_field(object, "cpu_cycle", &context)?;
                if u64_field(object, "master_clock", &context)? != cpu_cycle {
                    return Err(format!(
                        "{context}: master_clock does not equal cpu_cycle {cpu_cycle}"
                    ));
                }
                let address = u16_field(object, "address", &context)?;
                let read_value = u8_field(object, "value", &context)?;
                let expected = case
                    .expected_reads
                    .get(read_count)
                    .ok_or_else(|| format!("{context}: unexpected extra read event"))?;
                if (cpu_cycle, address, read_value) != *expected {
                    return Err(format!(
                        "{context}: read[{read_count}] mismatch: expected cycle={} address=${:04X} value=0x{:02X}, observed cycle={cpu_cycle} address=${address:04X} value=0x{read_value:02X}",
                        expected.0, expected.1, expected.2
                    ));
                }
                read_count += 1;
                events.push(TraceEvent::Read(TraceRead {
                    cpu_cycle,
                    address,
                    value: read_value,
                }));
            }
            "checkpoint" => {
                if header.is_none() {
                    return Err(format!("{context}: checkpoint appears before header"));
                }
                if summary.is_some() {
                    return Err(format!("{context}: checkpoint appears after summary"));
                }
                let cpu_cycle = u64_field(object, "cpu_cycle", &context)?;
                if u64_field(object, "master_clock", &context)? != cpu_cycle {
                    return Err(format!(
                        "{context}: master_clock does not equal cpu_cycle {cpu_cycle}"
                    ));
                }
                if u64_field(object, "state_cpu_cycle", &context)? != cpu_cycle
                    || u64_field(object, "state_masterClock", &context)? != cpu_cycle
                {
                    return Err(format!(
                        "{context}: state cycle/masterClock does not equal callback cycle"
                    ));
                }
                let marker_value = u64_field(object, "marker_value", &context)?;
                let expected = case
                    .expected_checkpoints
                    .get(checkpoint_count)
                    .ok_or_else(|| format!("{context}: unexpected extra checkpoint"))?;
                if (cpu_cycle, marker_value) != *expected {
                    return Err(format!(
                        "{context}: checkpoint[{checkpoint_count}] mismatch: expected cycle={} marker={}, observed cycle={cpu_cycle} marker={marker_value}",
                        expected.0, expected.1
                    ));
                }
                if u64_field(object, "marker_address", &context)? != MARKER_ADDRESS {
                    return Err(format!("{context}: unexpected marker_address"));
                }
                let status = u8_field(object, "debug_peek_status", &context)?;
                let expected_status = EXPECTED_CHECKPOINT_STATUS[checkpoint_count];
                if status != expected_status {
                    return Err(format!(
                        "{context}: debug_peek_status expected 0x{expected_status:02X}, observed 0x{status:02X}"
                    ));
                }
                if str_field(object, "state_region", &context)? != case.trace_region {
                    return Err(format!("{context}: unexpected state_region"));
                }
                if u64_field(object, "state_clockRate", &context)? != case.clock_rate {
                    return Err(format!("{context}: unexpected state_clockRate"));
                }
                if str_field(object, "state_consoleType", &context)? != "Nes" {
                    return Err(format!("{context}: unexpected state_consoleType"));
                }
                checkpoint_count += 1;
                events.push(TraceEvent::Checkpoint {
                    cpu_cycle,
                    marker_value,
                    data: object.clone(),
                });
            }
            "summary" => {
                if header.is_none() {
                    return Err(format!("{context}: summary appears before header"));
                }
                if index + 1 != lines.len() || summary.is_some() {
                    return Err(format!(
                        "{context}: summary must be the final and only summary"
                    ));
                }
                validate_summary(case, object, u64_field(object, "cpu_cycle", &context)?)?;
                summary = Some(object.clone());
            }
            other => return Err(format!("{context}: unknown trace event type `{other}`")),
        }
    }

    let header = header.ok_or_else(|| format!("{} trace is missing header", case.label))?;
    let summary = summary.ok_or_else(|| format!("{} trace is missing summary", case.label))?;
    if write_count != case.expected_writes.len()
        || read_count != case.expected_reads.len()
        || checkpoint_count != case.expected_checkpoints.len()
    {
        return Err(format!(
            "{} trace counts mismatch: writes={write_count} reads={read_count} checkpoints={checkpoint_count}",
            case.label
        ));
    }

    Ok(ParsedTrace {
        header,
        events,
        summary,
    })
}

fn derived_status(state: &nes_apu::ApuDigitalState) -> u8 {
    let mut status = 0u8;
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
    if state.dmc.bytes_remaining > 0 {
        status |= 0x10;
    }
    if state.frame.frame_irq {
        status |= 0x40;
    }
    if state.dmc.irq_pending {
        status |= 0x80;
    }
    status
}

fn parse_probe_prg(rom_bytes: &[u8]) -> Result<&[u8], String> {
    if rom_bytes.len() != 16 + 16_384 + 8_192 {
        return Err(format!(
            "probe ROM length expected 24592, observed {}",
            rom_bytes.len()
        ));
    }
    if &rom_bytes[..4] != b"NES\x1A" {
        return Err("probe ROM has invalid iNES magic".to_string());
    }
    if rom_bytes[4] != 1 || rom_bytes[5] != 1 || rom_bytes[6] != 0x01 || rom_bytes[7] != 0x00 {
        return Err(format!(
            "probe ROM header mismatch: PRG={} CHR={} flags6=0x{:02X} flags7=0x{:02X}",
            rom_bytes[4], rom_bytes[5], rom_bytes[6], rom_bytes[7]
        ));
    }
    Ok(&rom_bytes[16..16 + 16_384])
}

fn push_mismatch(mismatches: &mut Vec<String>, message: String) {
    mismatches.push(message);
}

fn checkpoint_context(case: &RegionCase, marker: u64, cycle: u64) -> String {
    format!("region={} checkpoint={marker} cycle={cycle}", case.label)
}

fn compare_region(
    case: &RegionCase,
    trace: &ParsedTrace,
    prg: &[u8],
    diagnostics: &mut Vec<String>,
) -> Vec<String> {
    let mut mismatches = Vec::new();
    let fetches = Rc::new(RefCell::new(Vec::new()));
    let mut apu = Apu::with_dmc_memory(
        case.region,
        ProbeDmcMemory { prg },
        ProbeFetchObserver {
            fetches: Rc::clone(&fetches),
        },
    );

    let reset_triangle = Apu::new(case.region).digital_state().triangle.output;
    diagnostics.push(format!(
        "DIAGNOSTIC(not pass/fail) region={} surface=triangle_reset_held_dac reference_policy=0 local_reset_output={} note=C2-D3 deterministic reset held-DAC difference excluded; all recorded checkpoints are post-activation and triangle output is compared exactly there",
        case.label, reset_triangle
    ));

    for event in &trace.events {
        match event {
            TraceEvent::Write(write) => {
                let ctx = format!(
                    "region={} write cycle={} address=${:04X} value=0x{:02X}",
                    case.label, write.cpu_cycle, write.address, write.value
                );
                if let Err(error) = apu.write_register(write.cpu_cycle, write.address, write.value)
                {
                    push_mismatch(&mut mismatches, format!("{ctx}: {error}"));
                }
            }
            TraceEvent::Read(read) => {
                let ctx = format!(
                    "region={} read cycle={} address=${:04X}",
                    case.label, read.cpu_cycle, read.address
                );
                match read.address {
                    0x4015 => {
                        match apu.read_register(read.cpu_cycle, 0x4015, read.value & 0x20) {
                            Ok(observed) => {
                                if observed != read.value {
                                    push_mismatch(
                                        &mut mismatches,
                                        format!(
                                            "{ctx} field=$4015.status expected=0x{:02X} observed=0x{observed:02X} (bit5 open-bus passthrough supplied from trace)",
                                            read.value
                                        ),
                                    );
                                }
                            }
                            Err(error) => {
                                push_mismatch(&mut mismatches, format!("{ctx}: {error}"));
                            }
                        }
                        if apu.last_cycle() != read.cpu_cycle {
                            push_mismatch(
                                &mut mismatches,
                                format!(
                                    "{ctx} field=local.last_cycle expected={} observed={}",
                                    read.cpu_cycle,
                                    apu.last_cycle()
                                ),
                            );
                        }
                    }
                    0x4018 | 0x4019 => {
                        if let Err(error) = apu.advance_to(read.cpu_cycle) {
                            push_mismatch(&mut mismatches, format!("{ctx}: {error}"));
                            continue;
                        }
                        let state = apu.digital_state();
                        if state.cpu_cycle != read.cpu_cycle || apu.last_cycle() != read.cpu_cycle {
                            push_mismatch(
                                &mut mismatches,
                                format!(
                                    "{ctx} field=local.cpu_cycle expected={} observed_state={} observed_last={}",
                                    read.cpu_cycle,
                                    state.cpu_cycle,
                                    apu.last_cycle()
                                ),
                            );
                        }
                        if read.address == 0x4018 {
                            let observed = state.pulse1.output | (state.pulse2.output << 4);
                            if observed != read.value {
                                push_mismatch(
                                    &mut mismatches,
                                    format!(
                                        "{ctx} field=$4018.pulse1|pulse2 expected=0x{:02X} observed=0x{observed:02X}",
                                        read.value
                                    ),
                                );
                            }
                        } else {
                            let expected_triangle = read.value & 0x0F;
                            if state.triangle.output != expected_triangle {
                                push_mismatch(
                                    &mut mismatches,
                                    format!(
                                        "{ctx} field=$4019.triangle expected={expected_triangle} observed={}",
                                        state.triangle.output
                                    ),
                                );
                            }
                            let expected_noise = (read.value >> 4) & 0x0F;
                            diagnostics.push(format!(
                                "DIAGNOSTIC(not pass/fail) {ctx} surface=$4019.noise_reset_phase reference_noise={expected_noise} local_noise={} match={} note=noise reset-phase excluded from pass/fail",
                                state.noise.output,
                                state.noise.output == expected_noise
                            ));
                        }
                    }
                    0x401A => {
                        if let Err(error) = apu.advance_to(read.cpu_cycle) {
                            push_mismatch(&mut mismatches, format!("{ctx}: {error}"));
                            continue;
                        }
                        let state = apu.digital_state();
                        if state.cpu_cycle != read.cpu_cycle || apu.last_cycle() != read.cpu_cycle {
                            push_mismatch(
                                &mut mismatches,
                                format!(
                                    "{ctx} field=local.cpu_cycle expected={} observed_state={} observed_last={}",
                                    read.cpu_cycle,
                                    state.cpu_cycle,
                                    apu.last_cycle()
                                ),
                            );
                        }
                        diagnostics.push(format!(
                            "DIAGNOSTIC(not pass/fail) {ctx} surface=$401A.dmc_playback_output_timing reference_output={} local_output={} match={} note=strict_DMC_DMA_service_timing_and_post_playback_output_excluded_from_pass_fail",
                            read.value,
                            state.dmc.output_level,
                            state.dmc.output_level == read.value
                        ));
                    }
                    other => push_mismatch(
                        &mut mismatches,
                        format!("{ctx}: unsupported recorded read address ${other:04X}"),
                    ),
                }
            }
            TraceEvent::Checkpoint {
                cpu_cycle,
                marker_value,
                data,
            } => {
                let ctx = checkpoint_context(case, *marker_value, *cpu_cycle);
                if let Err(error) = apu.advance_to(*cpu_cycle) {
                    push_mismatch(&mut mismatches, format!("{ctx}: advance error: {error}"));
                    continue;
                }
                let state = apu.digital_state();
                if state.cpu_cycle != *cpu_cycle || apu.last_cycle() != *cpu_cycle {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=local.cpu_cycle expected={} observed_state={} observed_last={}",
                            cpu_cycle,
                            state.cpu_cycle,
                            apu.last_cycle()
                        ),
                    );
                }

                let expected_status = match u8_field(data, "debug_peek_status", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                let observed_status = derived_status(&state);
                if observed_status != expected_status {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=status expected=0x{expected_status:02X} observed=0x{observed_status:02X}"
                        ),
                    );
                }

                let expected_pulse1 = match nested_u8(data, "pulse1", "timer.lastOutput", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if state.pulse1.output != expected_pulse1 {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=pulse1.output expected={expected_pulse1} observed={}",
                            state.pulse1.output
                        ),
                    );
                }

                let expected_pulse2 = match nested_u8(data, "pulse2", "timer.lastOutput", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if state.pulse2.output != expected_pulse2 {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=pulse2.output expected={expected_pulse2} observed={}",
                            state.pulse2.output
                        ),
                    );
                }

                let expected_triangle = match nested_u8(data, "triangle", "timer.lastOutput", &ctx)
                {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if state.triangle.output != expected_triangle {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=triangle.output expected={expected_triangle} observed={}",
                            state.triangle.output
                        ),
                    );
                }

                let expected_frame_mode = match nested_u64(data, "frame", "stepMode", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                let observed_frame_mode = match state.frame.mode {
                    FrameMode::FourStep => 0u64,
                    FrameMode::FiveStep => 1u64,
                };
                if observed_frame_mode != expected_frame_mode {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=frame.mode expected=stepMode:{expected_frame_mode} observed=stepMode:{observed_frame_mode}"
                        ),
                    );
                }

                let expected_inhibit = match nested_bool(data, "frame", "inhibitIRQ", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if state.frame.irq_inhibit != expected_inhibit {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=frame.irq_inhibit expected={expected_inhibit} observed={}",
                            state.frame.irq_inhibit
                        ),
                    );
                }

                let expected_frame_irq = match nested_bool(data, "frame", "irqFlag", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if state.frame.frame_irq != expected_frame_irq {
                    push_mismatch(
                        &mut mismatches,
                        format!(
                            "{ctx} field=frame.frame_irq expected={expected_frame_irq} observed={}",
                            state.frame.frame_irq
                        ),
                    );
                }

                let expected_dmc_output = match nested_u8(data, "dmc", "outputLevel", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                if *marker_value <= 6 {
                    if state.dmc.output_level != expected_dmc_output {
                        push_mismatch(
                            &mut mismatches,
                            format!(
                                "{ctx} field=dmc.direct_output expected={expected_dmc_output} observed={}",
                                state.dmc.output_level
                            ),
                        );
                    }
                } else {
                    diagnostics.push(format!(
                        "DIAGNOSTIC(not pass/fail) {ctx} surface=dmc_post_playback_output reference={expected_dmc_output} local={} match={} note=strict_DMC_DMA_service_timing_and_post_playback_output_excluded_from_pass_fail",
                        state.dmc.output_level,
                        state.dmc.output_level == expected_dmc_output
                    ));
                }

                let expected_noise_output = match nested_u8(data, "noise", "timer.lastOutput", &ctx)
                {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                let expected_noise_lfsr = match nested_u64(data, "noise", "shiftRegister", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                let expected_noise_mode = match nested_bool(data, "noise", "modeFlag", &ctx) {
                    Ok(value) => value,
                    Err(error) => {
                        push_mismatch(&mut mismatches, error);
                        continue;
                    }
                };
                diagnostics.push(format!(
                    "DIAGNOSTIC(not pass/fail) {ctx} surface=noise_reset_phase reference_output={expected_noise_output} local_output={} output_match={} reference_lfsr=0x{expected_noise_lfsr:04X} local_lfsr=0x{:04X} lfsr_match={} reference_short_mode={expected_noise_mode} local_short_mode={} note=noise reset-phase/output excluded; MesenCE timer0 early first shift vs ChipComposer full-period timer4 first shift CPU4; rsemu base-APU corpus is primary exact noise oracle with declared reset patch",
                    state.noise.output,
                    state.noise.output == expected_noise_output,
                    state.noise.lfsr,
                    u64::from(state.noise.lfsr) == expected_noise_lfsr,
                    matches!(state.noise.mode, nes_apu::NoiseLfsrMode::Short)
                ));

                let frame_ref_previous = nested_raw_string(data, "frame", "previousCycle", &ctx);
                let frame_ref_step = nested_raw_string(data, "frame", "currentStep", &ctx);
                let frame_ref_new_value = nested_raw_string(data, "frame", "newValue", &ctx);
                let frame_ref_write_delay =
                    nested_raw_string(data, "frame", "writeDelayCounter", &ctx);
                diagnostics.push(format!(
                    "DIAGNOSTIC(not pass/fail) {ctx} surface=frame_pending_window_and_ordering reference_previousCycle={frame_ref_previous} local_cycle_in_frame={} reference_currentStep={frame_ref_step} local_next_step={} reference_writeDelayCounter={frame_ref_write_delay} reference_newValue={frame_ref_new_value} local_pending_write_cycle={:?} note=C2-D3 $4017 pending-window and same-cycle frame-ordering internals excluded from pass/fail; settled mode/inhibit/frame_irq compared exactly",
                    state.frame.cycle_in_frame,
                    state.frame.next_step,
                    state.frame.pending_write_cycle
                ));

                let dmc_ref_bytes = nested_raw_string(data, "dmc", "bytesRemaining", &ctx);
                let dmc_ref_addr = nested_raw_string(data, "dmc", "currentAddr", &ctx);
                let dmc_ref_bits = nested_raw_string(data, "dmc", "bitsRemaining", &ctx);
                let dmc_ref_shift = nested_raw_string(data, "dmc", "shiftRegister", &ctx);
                let dmc_ref_buffer_empty = nested_raw_string(data, "dmc", "bufferEmpty", &ctx);
                let dmc_ref_silence = nested_raw_string(data, "dmc", "silenceFlag", &ctx);
                let dmc_ref_timer = nested_raw_string(data, "dmc", "timer.timer", &ctx);
                let dmc_ref_period = nested_raw_string(data, "dmc", "timer.period", &ctx);
                diagnostics.push(format!(
                    "DIAGNOSTIC(not pass/fail) {ctx} surface=dmc_dma_service_and_raw_state reference_bytesRemaining={dmc_ref_bytes} local_bytes_remaining={} reference_currentAddr={dmc_ref_addr} local_current_address={} reference_bitsRemaining={dmc_ref_bits} local_bits_remaining={} reference_shiftRegister={dmc_ref_shift} local_shift_register={} reference_bufferEmpty={dmc_ref_buffer_empty} reference_silenceFlag={dmc_ref_silence} local_silence={} reference_timer={dmc_ref_timer}/period={dmc_ref_period} local_timer_counter={}/period={} note=strict DMC DMA/service timing and non-equivalent raw state excluded from pass/fail",
                    state.dmc.bytes_remaining,
                    state.dmc.current_address,
                    state.dmc.bits_remaining,
                    state.dmc.shift_register,
                    state.dmc.silence,
                    state.dmc.timer_counter,
                    state.dmc.period_cpu_cycles
                ));
            }
        }
    }

    let fetch_list = fetches
        .borrow()
        .iter()
        .map(|fetch| format!("{}@${:04X}", fetch.cpu_cycle, fetch.address))
        .collect::<Vec<_>>()
        .join(",");
    diagnostics.push(format!(
        "DIAGNOSTIC(not pass/fail) region={} surface=dmc_reader_fetch_observer local_fetches=[{fetch_list}] note=strict DMC DMA/service timing excluded; modeled APU-side fetch metadata only",
        case.label
    ));

    mismatches
}

fn cases() -> [RegionCase; 2] {
    [
        RegionCase {
            region: Region::Ntsc,
            label: "ntsc",
            path: NTSC_TRACE_PATH,
            pinned_sha256: NTSC_TRACE_SHA256,
            trace_region: "Ntsc",
            clock_rate: 1_789_773,
            expected_writes: &EXPECTED_WRITES_NTSC,
            expected_reads: &EXPECTED_READS_NTSC,
            expected_checkpoints: &EXPECTED_CHECKPOINTS_NTSC,
        },
        RegionCase {
            region: Region::Pal,
            label: "pal",
            path: PAL_TRACE_PATH,
            pinned_sha256: PAL_TRACE_SHA256,
            trace_region: "Pal",
            clock_rate: 1_662_607,
            expected_writes: &EXPECTED_WRITES_PAL,
            expected_reads: &EXPECTED_READS_PAL,
            expected_checkpoints: &EXPECTED_CHECKPOINTS_PAL,
        },
    ]
}

#[test]
fn checked_in_mesence_probe_artifacts_match_pinned_hashes_and_schema() {
    let _ = read_pinned_file(GENERATOR_PATH, GENERATOR_SHA256, "generator source")
        .expect("generator source hash/provenance check");
    let _ = read_pinned_file(ADAPTER_PATH, ADAPTER_SHA256, "Lua adapter")
        .expect("Lua adapter hash/provenance check");
    let _ = read_pinned_file(SETTINGS_PATH, SETTINGS_SHA256, "portable settings")
        .expect("settings hash/provenance check");
    let rom_bytes =
        read_pinned_file(ROM_PATH, ROM_SHA256, "generated NROM").expect("ROM hash check");
    let _ = parse_probe_prg(&rom_bytes).expect("ROM header/layout validation");

    let mut summary = Vec::new();
    for case in &cases() {
        let trace = load_trace(case).unwrap_or_else(|error| {
            panic!(
                "failed to load/validate {} MesenCE probe trace {}: {error}",
                case.label, case.path
            )
        });
        let header_region =
            str_field(&trace.header, "region", "header").expect("validated header region");
        let summary_region =
            str_field(&trace.summary, "final_region", "summary").expect("validated summary region");
        summary.push(format!(
            "{}: trace_sha256={} region={header_region} summary_region={summary_region} events={} header_keys={} summary_keys={}",
            case.label,
            case.pinned_sha256,
            trace.events.len(),
            trace.header.len(),
            trace.summary.len()
        ));
    }
    println!(
        "M2 MesenCE probe artifact validation passed:\n{}\nROM_SHA256={} GENERATOR_SHA256={} ADAPTER_SHA256={} SETTINGS_SHA256={}\nMesenCE {MESENCE_VERSION} commit={MESENCE_SOURCE_COMMIT} binary={MESENCE_BINARY_SHA256}",
        summary.join("\n"),
        ROM_SHA256,
        GENERATOR_SHA256,
        ADAPTER_SHA256,
        SETTINGS_SHA256
    );
}

#[test]
fn m2_mesence_probe_reference_differential() {
    let rom_bytes =
        read_pinned_file(ROM_PATH, ROM_SHA256, "generated NROM").expect("ROM hash check");
    let prg = parse_probe_prg(&rom_bytes).expect("ROM header/layout validation");

    let mut mismatches = Vec::new();
    let mut diagnostics = Vec::new();
    let mut result_lines = Vec::new();

    for case in &cases() {
        let trace = load_trace(case).unwrap_or_else(|error| {
            panic!(
                "failed to load/validate {} MesenCE probe trace {}: {error}",
                case.label, case.path
            )
        });
        let region_mismatches = compare_region(case, &trace, prg, &mut diagnostics);
        result_lines.push(format!(
            "region={} trace_sha256={} events={} writes={} reads={} checkpoints={} included_mismatches={}",
            case.label,
            case.pinned_sha256,
            trace.events.len(),
            case.expected_writes.len(),
            case.expected_reads.len(),
            case.expected_checkpoints.len(),
            region_mismatches.len()
        ));
        mismatches.extend(region_mismatches);
    }

    println!(
        "M2 MesenCE probe exact differential summary:\n{}",
        result_lines.join("\n")
    );
    println!(
        "Exact included surfaces: write schedule/cycles/addresses/values; $4015 status reads; $4018 pulse test-mode reads; $4019 triangle nibble; checkpoint status; pulse1/pulse2 outputs; post-activation triangle output; direct DMC output markers 0..=6; settled frame mode/inhibit/frame-IRQ. No cycle offset, tolerance, or output transformation is applied."
    );
    println!("Non-failing diagnostic records (explicitly excluded surfaces):");
    for diagnostic in &diagnostics {
        println!("{diagnostic}");
    }

    assert!(
        mismatches.is_empty(),
        "M2 MesenCE probe exact included-surface mismatches (no tolerance/offset allowed):\n{}",
        mismatches.join("\n")
    );
}
