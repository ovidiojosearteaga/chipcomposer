//! Bounded pulse-only digital differential against checked-in MesenCE probe
//! traces (M2).
//!
//! This test consumes the raw, hash-pinned NTSC and PAL probe traces copied
//! byte-for-byte into `tests/fixtures/m2_mesen_pulse_reference_v1/`. It drives
//! `nes_apu::Apu` in the same region from its existing reset state using the
//! identical recorded Mesen `cpu_cycle` values, addresses, and values, with no
//! cycle shift, offset, tolerance, or output transformation. At each recorded
//! checkpoint cycle it compares only the two documented shared per-channel DAC
//! outputs: local `PulseState::output` against caught-up Mesen
//! `pulseN["timer.lastOutput"]`.
//!
//! Mesen's internal pulse timer/envelope/length-counter/sweep fields and frame
//! counter fields are not compared to local struct fields; those internal
//! representations are not automatically equivalent to ChipComposer's.
//! `$4015` is kept at `0x03` and no DMC register or DMC playback is used.
//!
//! Provenance (from the read-only M2 MesenCE evidence report):
//! - Reference: MesenCE source commit
//!   `20ba206cef5ba207c21203176d02cb9f43dda9fb`; source tarball SHA-256
//!   `10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395`;
//!   Mesen binary SHA-256
//!   `64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334`
//!   (Linux release zip SHA-256
//!   `c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f`).
//! - ROM `m2_pulse_spike.nes` (16 KiB PRG / 0 CHR-ROM / mapper 0) SHA-256
//!   `d92c144668bf4c1338af79a2c41457521745bb4a0df977ff953e2dfbe7f7220a`.
//! - NTSC adapter `m2_pulse_trace.lua` SHA-256
//!   `7c55b9aee7301a70c5893c8d9e0d28594a7c54ba5dff9cf8f7ef449ee8b47f6a`.
//! - PAL adapter `m2_pulse_trace_pal.lua` SHA-256
//!   `252c90a269859f7c6fc612f8de3cd19f9f53ba13eebc94c4d2d92910bd372aa9`.
//! - Runtime `settings.json` SHA-256
//!   `a32f3f9f534765131a106ba61d9ea421195b729831a8806bb4e1df62851633d4`.
//! - Both probes ran with `--nes.region=Ntsc`/`Pal`, `--nes.consoleType=Nes001`,
//!   `--nes.randomizeCpuPpuAlignment=false`,
//!   `--nes.randomizeMapperPowerOnState=false`,
//!   `--nes.ramPowerOnState=AllZeros`, `--nes.swapDutyCycles=false`,
//!   `--nes.enableHdPacks=false`, `--nes.disableGameDatabase=true`,
//!   `--nes.enableCpuTestMode=false`,
//!   `--nes.disableGameGenieBusConflicts=true`, and
//!   `--debug.scriptWindow.allowIoOsAccess=true`.
//! - Reset/cycle probe: `NesCpu::Reset` runs 8 reset CPU cycles; the first
//!   probe CPU write callback is at CPU cycle 13. The Mesen adapter forces
//!   checkpoint catch-up with `emu.read(0x4015, emu.memType.nesDebug)` then
//!   `emu.getState()`; the caught-up trace records
//!   `catch_up_path="emu.read(0x4015, emu.memType.nesDebug) then
//!   emu.getState()"`, `debug_peek_status=3`, and matching
//!   `state_cpu_cycle`/`state_masterClock` values at every checkpoint.
//! - NTSC trace (raw `trace.jsonl`) SHA-256
//!   `02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67`.
//! - PAL trace (raw `trace_pal.jsonl`) SHA-256
//!   `d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921`.
//!
//! Scope and honesty notes:
//! - This is a bounded pulse-only digital differential over these nine probe
//!   writes and five checkpoint cycles in NTSC and PAL only. It is not
//!   composition parity, overall mixer/PCM comparison, hardware truth, analog
//!   identity, or full reset conformance.
//! - Expected values are read from the pinned trace files and are not altered
//!   here. No cycle origin guess, offset, tolerance, or output transformation
//!   is applied. Any mismatch is preserved with region/checkpoint/field
//!   expected-versus-observed diagnostics.

use std::fs;

use nes_apu::Apu;
use nes_hardware::Region;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

const NTSC_FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/m2_mesen_pulse_reference_v1/ntsc_trace.jsonl"
);
const PAL_FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/m2_mesen_pulse_reference_v1/pal_trace.jsonl"
);

const NTSC_TRACE_SHA256: &str = "02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67";
const PAL_TRACE_SHA256: &str = "d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921";

const EXPECTED_WRITES: [(u64, u16, u8); 9] = [
    (13, 0x4015, 0x03),
    (19, 0x4000, 0x9F),
    (25, 0x4001, 0x00),
    (31, 0x4002, 0x40),
    (37, 0x4003, 0x08),
    (43, 0x4004, 0x5A),
    (49, 0x4005, 0x00),
    (55, 0x4006, 0x80),
    (61, 0x4007, 0x10),
];

const EXPECTED_CHECKPOINT_CYCLES: [u64; 5] = [66, 199, 332, 721, 982];

struct RegionCase {
    region: Region,
    label: &'static str,
    path: &'static str,
    pinned_sha256: &'static str,
    trace_region: &'static str,
    state_clock_rate: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TraceWrite {
    cpu_cycle: u64,
    address: u16,
    value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TraceCheckpoint {
    cpu_cycle: u64,
    marker_value: u64,
    pulse1_output: u8,
    pulse2_output: u8,
}

struct ParsedTrace {
    writes: Vec<TraceWrite>,
    checkpoints: Vec<TraceCheckpoint>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn object_field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<&'a Value, String> {
    object
        .get(key)
        .ok_or_else(|| format!("{context}: missing field `{key}`"))
}

fn u64_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<u64, String> {
    object_field(object, key, context)?
        .as_u64()
        .ok_or_else(|| format!("{context}: field `{key}` is not an unsigned integer"))
}

fn str_field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<&'a str, String> {
    object_field(object, key, context)?
        .as_str()
        .ok_or_else(|| format!("{context}: field `{key}` is not a string"))
}

fn bool_field(object: &Map<String, Value>, key: &str, context: &str) -> Result<bool, String> {
    object_field(object, key, context)?
        .as_bool()
        .ok_or_else(|| format!("{context}: field `{key}` is not a boolean"))
}

fn pulse_last_output(
    object: &Map<String, Value>,
    pulse_key: &str,
    context: &str,
) -> Result<u8, String> {
    let pulse_value = object_field(object, pulse_key, context)?;
    let pulse = pulse_value
        .as_object()
        .ok_or_else(|| format!("{context}: field `{pulse_key}` is not an object"))?;
    let pulse_context = format!("{context}.{pulse_key}");
    let last_output = u64_field(pulse, "timer.lastOutput", &pulse_context)?;
    u8::try_from(last_output)
        .map_err(|_| format!("{pulse_context}: timer.lastOutput {last_output} does not fit in u8"))
}

fn load_trace(case: &RegionCase) -> Result<ParsedTrace, String> {
    let bytes = fs::read(case.path).map_err(|error| format!("read {}: {error}", case.path))?;
    let observed_sha256 = sha256_hex(&bytes);
    if observed_sha256 != case.pinned_sha256 {
        return Err(format!(
            "{} trace sha256 mismatch: expected pinned {}, observed {observed_sha256}",
            case.label, case.pinned_sha256
        ));
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|error| format!("{} trace is not UTF-8: {error}", case.label))?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Err(format!("{} trace has no lines", case.label));
    }
    if lines.iter().any(|line| line.trim().is_empty()) {
        return Err(format!("{} trace contains an empty line", case.label));
    }

    let mut writes = Vec::new();
    let mut checkpoints = Vec::new();
    let mut saw_header = false;
    let mut saw_summary = false;

    for (index, line) in lines.iter().enumerate() {
        let context = format!("{} trace line {}", case.label, index + 1);
        let value: Value = serde_json::from_str(line)
            .map_err(|error| format!("{context}: JSON parse error: {error}"))?;
        let object = value
            .as_object()
            .ok_or_else(|| format!("{context}: trace line is not a JSON object"))?;
        let seq = u64_field(object, "seq", &context)?;
        if seq != index as u64 + 1 {
            return Err(format!(
                "{context}: seq {seq} is not the expected sequential value {}",
                index + 1
            ));
        }
        let line_type = str_field(object, "type", &context)?;
        match line_type {
            "header" => {
                if index != 0 || saw_header {
                    return Err(format!(
                        "{context}: header must be the first and only header"
                    ));
                }
                let schema = str_field(object, "schema", &context)?;
                if schema != "chipcomposer-m2-mesence-lua-trace-spike-v1" {
                    return Err(format!("{context}: unexpected schema `{schema}`"));
                }
                let adapter = str_field(object, "adapter", &context)?;
                if adapter != "mesence-lua-only" {
                    return Err(format!("{context}: unexpected adapter `{adapter}`"));
                }
                let region_requested = str_field(object, "region_requested", &context)?;
                if region_requested != case.trace_region {
                    return Err(format!(
                        "{context}: region_requested `{region_requested}` does not match expected `{}`",
                        case.trace_region
                    ));
                }
                let rom = str_field(object, "rom", &context)?;
                if rom != "m2_pulse_spike.nes" {
                    return Err(format!("{context}: unexpected rom `{rom}`"));
                }
                if u64_field(object, "expected_write_count", &context)?
                    != EXPECTED_WRITES.len() as u64
                {
                    return Err(format!("{context}: unexpected expected_write_count"));
                }
                if u64_field(object, "expected_marker_count", &context)?
                    != EXPECTED_CHECKPOINT_CYCLES.len() as u64
                {
                    return Err(format!("{context}: unexpected expected_marker_count"));
                }
                let catch_up_path = str_field(object, "catch_up_path", &context)?;
                if catch_up_path != "emu.read(0x4015, emu.memType.nesDebug) then emu.getState()" {
                    return Err(format!(
                        "{context}: unexpected catch_up_path `{catch_up_path}`"
                    ));
                }
                saw_header = true;
            }
            "write" => {
                if !saw_header {
                    return Err(format!("{context}: write appears before header"));
                }
                if saw_summary {
                    return Err(format!("{context}: write appears after summary"));
                }
                if !checkpoints.is_empty() {
                    return Err(format!("{context}: write appears after a checkpoint"));
                }
                let cpu_cycle = u64_field(object, "cpu_cycle", &context)?;
                let master_clock = u64_field(object, "master_clock", &context)?;
                if master_clock != cpu_cycle {
                    return Err(format!(
                        "{context}: master_clock {master_clock} does not equal cpu_cycle {cpu_cycle}"
                    ));
                }
                if !bool_field(object, "allowed_apu_pulse_scope", &context)? {
                    return Err(format!("{context}: write is outside allowed pulse scope"));
                }
                if !bool_field(object, "matches_expected", &context)? {
                    return Err(format!(
                        "{context}: write does not match expected probe schedule"
                    ));
                }
                let address_u64 = u64_field(object, "address", &context)?;
                let address = u16::try_from(address_u64)
                    .map_err(|_| format!("{context}: address {address_u64} does not fit in u16"))?;
                let value_u64 = u64_field(object, "value", &context)?;
                let value = u8::try_from(value_u64)
                    .map_err(|_| format!("{context}: value {value_u64} does not fit in u8"))?;
                writes.push(TraceWrite {
                    cpu_cycle,
                    address,
                    value,
                });
            }
            "checkpoint" => {
                if !saw_header {
                    return Err(format!("{context}: checkpoint appears before header"));
                }
                if saw_summary {
                    return Err(format!("{context}: checkpoint appears after summary"));
                }
                let cpu_cycle = u64_field(object, "cpu_cycle", &context)?;
                let master_clock = u64_field(object, "master_clock", &context)?;
                if master_clock != cpu_cycle {
                    return Err(format!(
                        "{context}: master_clock {master_clock} does not equal cpu_cycle {cpu_cycle}"
                    ));
                }
                if u64_field(object, "state_cpu_cycle", &context)? != cpu_cycle {
                    return Err(format!(
                        "{context}: state_cpu_cycle does not equal callback cpu_cycle {cpu_cycle}"
                    ));
                }
                if u64_field(object, "state_masterClock", &context)? != cpu_cycle {
                    return Err(format!(
                        "{context}: state_masterClock does not equal callback cpu_cycle {cpu_cycle}"
                    ));
                }
                if u64_field(object, "marker_address", &context)? != 0x00F0 {
                    return Err(format!("{context}: unexpected marker_address"));
                }
                if !bool_field(object, "marker_matches_expected", &context)? {
                    return Err(format!(
                        "{context}: marker does not match expected probe schedule"
                    ));
                }
                if u64_field(object, "debug_peek_status", &context)? != 3 {
                    return Err(format!("{context}: debug_peek_status is not 3"));
                }
                let state_region = str_field(object, "state_region", &context)?;
                if state_region != case.trace_region {
                    return Err(format!(
                        "{context}: state_region `{state_region}` does not match expected `{}`",
                        case.trace_region
                    ));
                }
                let state_clock_rate = u64_field(object, "state_clockRate", &context)?;
                if state_clock_rate != case.state_clock_rate {
                    return Err(format!(
                        "{context}: state_clockRate {state_clock_rate} does not match expected {}",
                        case.state_clock_rate
                    ));
                }
                let state_console_type = str_field(object, "state_consoleType", &context)?;
                if state_console_type != "Nes" {
                    return Err(format!(
                        "{context}: unexpected state_consoleType `{state_console_type}`"
                    ));
                }
                checkpoints.push(TraceCheckpoint {
                    cpu_cycle,
                    marker_value: u64_field(object, "marker_value", &context)?,
                    pulse1_output: pulse_last_output(object, "pulse1", &context)?,
                    pulse2_output: pulse_last_output(object, "pulse2", &context)?,
                });
            }
            "summary" => {
                if !saw_header {
                    return Err(format!("{context}: summary appears before header"));
                }
                if index + 1 != lines.len() {
                    return Err(format!("{context}: summary is not the final line"));
                }
                if u64_field(object, "write_count", &context)? != EXPECTED_WRITES.len() as u64 {
                    return Err(format!("{context}: unexpected summary write_count"));
                }
                if u64_field(object, "checkpoint_count", &context)?
                    != EXPECTED_CHECKPOINT_CYCLES.len() as u64
                {
                    return Err(format!("{context}: unexpected summary checkpoint_count"));
                }
                if !bool_field(object, "write_sequence_ok", &context)? {
                    return Err(format!(
                        "{context}: summary reports write_sequence_ok=false"
                    ));
                }
                if bool_field(object, "irq_seen", &context)? {
                    return Err(format!("{context}: summary reports irq_seen=true"));
                }
                if bool_field(object, "nmi_seen", &context)? {
                    return Err(format!("{context}: summary reports nmi_seen=true"));
                }
                if !bool_field(object, "getState_only_catch_up_forbidden", &context)? {
                    return Err(format!(
                        "{context}: summary reports getState_only_catch_up_forbidden=false"
                    ));
                }
                saw_summary = true;
            }
            other => {
                return Err(format!("{context}: unknown trace event type `{other}`"));
            }
        }
    }

    if !saw_header || !saw_summary {
        return Err(format!("{} trace is missing header or summary", case.label));
    }
    if writes.len() != EXPECTED_WRITES.len() {
        return Err(format!(
            "{} trace has {} writes, expected {}",
            case.label,
            writes.len(),
            EXPECTED_WRITES.len()
        ));
    }
    if checkpoints.len() != EXPECTED_CHECKPOINT_CYCLES.len() {
        return Err(format!(
            "{} trace has {} checkpoints, expected {}",
            case.label,
            checkpoints.len(),
            EXPECTED_CHECKPOINT_CYCLES.len()
        ));
    }

    for (index, (observed, expected)) in writes.iter().zip(EXPECTED_WRITES).enumerate() {
        if observed.cpu_cycle != expected.0
            || observed.address != expected.1
            || observed.value != expected.2
        {
            return Err(format!(
                "{} trace write[{}] mismatch: expected cycle={} address=${:04X} value=0x{:02X}, observed cycle={} address=${:04X} value=0x{:02X}",
                case.label,
                index,
                expected.0,
                expected.1,
                expected.2,
                observed.cpu_cycle,
                observed.address,
                observed.value
            ));
        }
        if !matches!(observed.address, 0x4000..=0x4007 | 0x4015) {
            return Err(format!(
                "{} trace write[{}] address ${:04X} is outside the pulse/$4015-only scope",
                case.label, index, observed.address
            ));
        }
        if observed.address == 0x4015 && observed.value != 0x03 {
            return Err(format!(
                "{} trace write[{}] $4015 value 0x{:02X} must remain 0x03 (no DMC)",
                case.label, index, observed.value
            ));
        }
    }

    for (index, (observed, expected_cycle)) in checkpoints
        .iter()
        .zip(EXPECTED_CHECKPOINT_CYCLES)
        .enumerate()
    {
        if observed.cpu_cycle != expected_cycle {
            return Err(format!(
                "{} trace checkpoint[{}] cycle mismatch: expected {expected_cycle}, observed {}",
                case.label, index, observed.cpu_cycle
            ));
        }
        if observed.marker_value != index as u64 {
            return Err(format!(
                "{} trace checkpoint[{}] marker_value mismatch: expected {}, observed {}",
                case.label, index, index, observed.marker_value
            ));
        }
    }

    Ok(ParsedTrace {
        writes,
        checkpoints,
    })
}

fn compare_region(case: &RegionCase, trace: &ParsedTrace) -> Vec<String> {
    let mut apu = Apu::new(case.region);
    let mut mismatches = Vec::new();

    for (index, write) in trace.writes.iter().enumerate() {
        if let Err(error) = apu.write_register(write.cpu_cycle, write.address, write.value) {
            mismatches.push(format!(
                "region={} phase=write index={} cycle={} address=${:04X} value=0x{:02X} error={error}",
                case.label, index, write.cpu_cycle, write.address, write.value
            ));
        }
    }
    if !mismatches.is_empty() {
        return mismatches;
    }

    for (index, checkpoint) in trace.checkpoints.iter().enumerate() {
        if let Err(error) = apu.advance_to(checkpoint.cpu_cycle) {
            mismatches.push(format!(
                "region={} checkpoint={} cycle={} phase=advance error={error}",
                case.label, index, checkpoint.cpu_cycle
            ));
            continue;
        }
        let state = apu.digital_state();
        if state.cpu_cycle != checkpoint.cpu_cycle || apu.last_cycle() != checkpoint.cpu_cycle {
            mismatches.push(format!(
                "region={} checkpoint={} cycle={} field=local.cpu_cycle expected={} observed_state={} observed_last_cycle={}",
                case.label,
                index,
                checkpoint.cpu_cycle,
                checkpoint.cpu_cycle,
                state.cpu_cycle,
                apu.last_cycle()
            ));
        }
        if state.pulse1.output != checkpoint.pulse1_output {
            mismatches.push(format!(
                "region={} checkpoint={} cycle={} field=pulse1.output expected={} observed={}",
                case.label,
                index,
                checkpoint.cpu_cycle,
                checkpoint.pulse1_output,
                state.pulse1.output
            ));
        }
        if state.pulse2.output != checkpoint.pulse2_output {
            mismatches.push(format!(
                "region={} checkpoint={} cycle={} field=pulse2.output expected={} observed={}",
                case.label,
                index,
                checkpoint.cpu_cycle,
                checkpoint.pulse2_output,
                state.pulse2.output
            ));
        }
    }

    mismatches
}

#[test]
fn m2_mesen_pulse_reference_differential() {
    let cases = [
        RegionCase {
            region: Region::Ntsc,
            label: "ntsc",
            path: NTSC_FIXTURE_PATH,
            pinned_sha256: NTSC_TRACE_SHA256,
            trace_region: "Ntsc",
            state_clock_rate: 1_789_773,
        },
        RegionCase {
            region: Region::Pal,
            label: "pal",
            path: PAL_FIXTURE_PATH,
            pinned_sha256: PAL_TRACE_SHA256,
            trace_region: "Pal",
            state_clock_rate: 1_662_607,
        },
    ];

    let mut mismatches = Vec::new();
    for case in &cases {
        let trace = load_trace(case).unwrap_or_else(|error| {
            panic!(
                "failed to load/validate {} MesenCE trace {}: {error}",
                case.label, case.path
            )
        });
        mismatches.extend(compare_region(case, &trace));
    }

    assert!(
        mismatches.is_empty(),
        "M2 MesenCE pulse-only digital differential mismatches (no tolerance/offset allowed):\n{}",
        mismatches.join("\n")
    );
}
