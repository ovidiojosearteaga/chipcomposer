//! Ignored host-dependent hardware tests using only public APIs and no
//! `callback-probe` feature.
//!
//! Environment for `uninstrumented_hardware_workload_baseline`:
//! - `CHIPCOMPOSER_HARDWARE_DEVICES` (CSV; default `JACK Audio Connection Kit,PulseAudio Sound Server`; `default` selects system default)
//! - `CHIPCOMPOSER_HARDWARE_WORKLOADS` (CSV `strict`, `stress`, or `all`; default both)
//! - `CHIPCOMPOSER_HARDWARE_PATHS` (CSV `controller`, `stream`, or `both`; default both)
//! - `CHIPCOMPOSER_HARDWARE_REPETITIONS` (default 1)
//! - `CHIPCOMPOSER_HARDWARE_WARMUP_MS` (default 2000, minimum 2000, maximum 3600000)
//! - `CHIPCOMPOSER_HARDWARE_DURATION_MS` (default 10000)
//! - `CHIPCOMPOSER_HARDWARE_SAMPLE_RATE` (optional positive Hz)
//! - `CHIPCOMPOSER_HARDWARE_BUFFER_FRAMES` (optional positive buffer hint)
//!
//! Invalid environment values fail on the test thread before any stream opens.
//! WARMUP_MS is honored by both the workload baseline (waiting at least that
//! long after callbacks start and verifying controller position warm-up
//! progress) and the host lifecycle test.
//!
//! These tests are ignored by default and host/device-dependent. They report
//! observed device behavior and do not claim physical unplug/device-loss or
//! analog/DAC hardware truth.

#[path = "common/mod.rs"]
mod common;

use std::time::{Duration, Instant};

use cpal::traits::HostTrait;
use nes_audio_output::{
    AudioOutputConfig, AudioStreamHandle, CpalPlaybackController, NegotiatedAudioFormat,
};
use nes_engine::{PlaybackCommand, PlaybackController, TimelineContextFactory, TransportState};

fn read_trimmed(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
}

fn cpu_model() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("model name"))
        .and_then(|rest| {
            rest.split_once(':')
                .map(|(_, value)| value.trim().to_owned())
        })
}

fn rustc_version() -> Option<String> {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn print_environment(label: &str) {
    println!("=== ChipComposer uninstrumented hardware {label} ===");
    println!(
        "environment: os={} arch={} logical_cpus={:?} build_profile={} package={} rustc_version={:?}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map(|n| n.get()).ok(),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        env!("CARGO_PKG_VERSION"),
        rustc_version(),
    );
    println!("kernel={:?}", read_trimmed("/proc/sys/kernel/osrelease"));
    println!("cpu_model={:?}", cpu_model());
    println!(
        "governor_cpu0={:?} platform_profile={:?}",
        read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
        read_trimmed("/sys/firmware/acpi/platform_profile"),
    );
    println!("loadavg_before={:?}", read_trimmed("/proc/loadavg"));
    println!(
        "observability_note: CPAL 0.18.2 reports only ALSA-plugin-boundary stream errors/Xrun; JACK/PulseAudio/ALSA internal underrun counters are not observable here; absence of CPAL errors is not proof of zero host underruns."
    );
}

fn find_callback_thread_tid() -> Option<u32> {
    let entries = std::fs::read_dir("/proc/self/task").ok()?;
    for entry in entries.flatten() {
        let Some(tid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
            let comm = comm.trim();
            if comm == "cpal_alsa_out" || comm.starts_with("cpal_") {
                return Some(tid);
            }
        }
    }
    None
}

fn read_thread_cpu_ns(tid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/self/task/{tid}/schedstat")).ok()?;
    text.split_whitespace().next()?.parse::<u64>().ok()
}

fn read_process_cpu_ns() -> Option<u64> {
    let entries = std::fs::read_dir("/proc/self/task").ok()?;
    let mut total = 0u64;
    for entry in entries.flatten() {
        if let Ok(text) = std::fs::read_to_string(entry.path().join("schedstat"))
            && let Some(first) = text.split_whitespace().next()
            && let Ok(ns) = first.parse::<u64>()
        {
            total = total.saturating_add(ns);
        }
    }
    Some(total)
}

fn env_string(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn parse_csv_env(name: &str, default: &[&str]) -> Result<Vec<String>, String> {
    match env_string(name) {
        None => Ok(default.iter().map(|value| (*value).to_owned()).collect()),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(format!("{name} must not be empty"));
            }
            let mut values = Vec::new();
            for part in trimmed.split(',') {
                let part = part.trim();
                if part.is_empty() {
                    return Err(format!("{name} contains an empty entry: {raw:?}"));
                }
                values.push(part.to_owned());
            }
            Ok(values)
        }
    }
}

fn parse_u64_env(name: &str, default: u64, min: u64, max: u64) -> Result<u64, String> {
    match env_string(name) {
        None => Ok(default),
        Some(raw) => {
            let value = raw
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("{name} must be an unsigned integer, got {raw:?}"))?;
            if value < min || value > max {
                return Err(format!("{name} must be in {min}..={max}, got {value}"));
            }
            Ok(value)
        }
    }
}

fn parse_optional_u32_env(name: &str) -> Result<Option<u32>, String> {
    match env_string(name) {
        None => Ok(None),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed == "none" || trimmed == "default" {
                return Ok(None);
            }
            let value = trimmed
                .parse::<u32>()
                .map_err(|_| format!("{name} must be an unsigned integer, got {raw:?}"))?;
            if value == 0 {
                return Err(format!("{name} must be greater than zero, got {value}"));
            }
            Ok(Some(value))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathKind {
    Controller,
    Stream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkloadId {
    Strict,
    Stress,
}

struct HardwareConfig {
    devices: Vec<String>,
    workloads: Vec<WorkloadId>,
    paths: Vec<PathKind>,
    repetitions: u32,
    duration: Duration,
    warmup: Duration,
    sample_rate: Option<u32>,
    buffer_frames: Option<u32>,
}

fn parse_warmup_ms() -> Result<u64, String> {
    parse_u64_env("CHIPCOMPOSER_HARDWARE_WARMUP_MS", 2_000, 2_000, 3_600_000)
}

fn parse_hardware_config() -> Result<HardwareConfig, String> {
    let devices = parse_csv_env(
        "CHIPCOMPOSER_HARDWARE_DEVICES",
        &["JACK Audio Connection Kit", "PulseAudio Sound Server"],
    )?;
    let workload_tokens = parse_csv_env("CHIPCOMPOSER_HARDWARE_WORKLOADS", &["strict", "stress"])?;
    let mut workloads = Vec::new();
    for token in workload_tokens {
        match token.as_str() {
            "strict" => workloads.push(WorkloadId::Strict),
            "stress" => workloads.push(WorkloadId::Stress),
            "all" => {
                workloads.push(WorkloadId::Strict);
                workloads.push(WorkloadId::Stress);
            }
            other => return Err(format!("unknown hardware workload {other:?}")),
        }
    }
    let path_tokens = parse_csv_env("CHIPCOMPOSER_HARDWARE_PATHS", &["both"])?;
    let mut paths = Vec::new();
    for token in path_tokens {
        match token.as_str() {
            "controller" => paths.push(PathKind::Controller),
            "stream" => paths.push(PathKind::Stream),
            "both" => {
                paths.push(PathKind::Controller);
                paths.push(PathKind::Stream);
            }
            other => return Err(format!("unknown hardware path {other:?}")),
        }
    }
    paths.dedup();
    workloads.dedup();
    Ok(HardwareConfig {
        devices,
        workloads,
        paths,
        repetitions: parse_u64_env("CHIPCOMPOSER_HARDWARE_REPETITIONS", 1, 1, 1000)? as u32,
        duration: Duration::from_millis(parse_u64_env(
            "CHIPCOMPOSER_HARDWARE_DURATION_MS",
            10_000,
            1,
            86_400_000,
        )?),
        warmup: Duration::from_millis(parse_warmup_ms()?),
        sample_rate: parse_optional_u32_env("CHIPCOMPOSER_HARDWARE_SAMPLE_RATE")?,
        buffer_frames: parse_optional_u32_env("CHIPCOMPOSER_HARDWARE_BUFFER_FRAMES")?,
    })
}

fn print_device_enumeration() {
    let hosts: Vec<&'static str> = cpal::available_hosts().iter().map(|id| id.name()).collect();
    println!("cpal_available_hosts: {hosts:?}");
    let host = cpal::default_host();
    println!("cpal_default_host: {}", host.id().name());
    match host.output_devices() {
        Ok(devices) => {
            let names: Vec<String> = devices.map(|device| device.to_string()).collect();
            println!("cpal_output_devices: count={} names={names:?}", names.len());
        }
        Err(error) => println!("cpal_output_devices: ERR {error:?}"),
    }
    if let Ok(cards) = std::fs::read_to_string("/proc/asound/cards") {
        let joined = cards
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        println!("proc_asound_cards={joined:?}");
    } else {
        println!("proc_asound_cards=None");
    }
}

struct ObservedStream {
    negotiated: NegotiatedAudioFormat,
    device_error: Option<nes_audio_output::DeviceErrorCode>,
    xrun_count: u64,
    callback_error_count: u64,
    last_callback_latency_ns: Option<u64>,
    queue_overflow_count: Option<u32>,
    position_cycle: Option<u64>,
}

fn describe_stream_controller(controller: &CpalPlaybackController) -> ObservedStream {
    ObservedStream {
        negotiated: controller.negotiated_format(),
        device_error: controller.device_error(),
        xrun_count: controller.xrun_count(),
        callback_error_count: controller.callback_error_count(),
        last_callback_latency_ns: controller.last_callback_latency_ns(),
        queue_overflow_count: Some(controller.queue_overflow_count()),
        position_cycle: Some(controller.latest_state().position_cycle),
    }
}

fn describe_stream_handle(handle: &AudioStreamHandle) -> ObservedStream {
    ObservedStream {
        negotiated: handle.negotiated_format(),
        device_error: handle.device_error(),
        xrun_count: handle.xrun_count(),
        callback_error_count: handle.callback_error_count(),
        last_callback_latency_ns: handle.last_callback_latency_ns(),
        queue_overflow_count: None,
        position_cycle: None,
    }
}

fn stream_has_callbacks(observed: &ObservedStream) -> bool {
    observed.last_callback_latency_ns.is_some()
        || observed.position_cycle.is_some_and(|position| position > 0)
}

fn observed_error_failures(observed: &ObservedStream) -> Vec<String> {
    let mut failures = Vec::new();
    if observed.xrun_count > 0 {
        failures.push(format!("xrun_count={}", observed.xrun_count));
    }
    if observed.callback_error_count > 0 {
        failures.push(format!(
            "callback_error_count={}",
            observed.callback_error_count
        ));
    }
    if let Some(device_error) = observed.device_error {
        failures.push(format!("device_error={device_error:?}"));
    }
    if observed.queue_overflow_count.unwrap_or(0) > 0 {
        failures.push(format!(
            "queue_overflow_count={:?}",
            observed.queue_overflow_count
        ));
    }
    failures
}

fn record_run_failures(label: &str, failures: &[String], runtime_failures: &mut Vec<String>) {
    for failure in failures {
        println!("hardware_runtime_failure: {label}: {failure}");
        runtime_failures.push(format!("{label}: {failure}"));
    }
}

#[allow(clippy::too_many_arguments)]
fn print_observation(
    label: &str,
    device: &str,
    config: &AudioOutputConfig,
    observed: &ObservedStream,
    wall: Duration,
    process_cpu_delta_ns: Option<u64>,
    callback_tid: Option<u32>,
    callback_thread_cpu_delta_ns: Option<u64>,
) {
    let wall_ns = wall.as_nanos().max(1) as f64;
    println!(
        "hardware_observation: label={label} device={device:?} requested_sample_rate={:?} requested_buffer_frames={:?} negotiated_sample_rate={} negotiated_channels={} negotiated_sample_format={} xrun_count={} callback_error_count={} device_error={:?} last_callback_latency_ns={:?} queue_overflow_count={:?} position_cycle={:?}",
        config.requested_sample_rate,
        config.requested_buffer_frames,
        observed.negotiated.sample_rate,
        observed.negotiated.channels,
        observed.negotiated.sample_format.as_str(),
        observed.xrun_count,
        observed.callback_error_count,
        observed.device_error,
        observed.last_callback_latency_ns,
        observed.queue_overflow_count,
        observed.position_cycle,
    );
    println!(
        "hardware_cpu: label={label} wall_ms={:.3} process_cpu_ms={:?} process_cpu_load_pct_of_one_core={:?} callback_tid={:?} callback_thread_cpu_ms={:?} callback_thread_load_pct_of_one_core={:?} (uninstrumented: callback-body time not isolated from CPAL audio thread CPU)",
        wall.as_secs_f64() * 1_000.0,
        process_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
        process_cpu_delta_ns.map(|ns| ns as f64 * 100.0 / wall_ns),
        callback_tid,
        callback_thread_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
        callback_thread_cpu_delta_ns.map(|ns| ns as f64 * 100.0 / wall_ns),
    );
}

#[test]
#[ignore = "host-dependent uninstrumented hardware workload baseline; run explicitly: cargo test --release -p nes-audio-output --test hardware -- --ignored --exact uninstrumented_hardware_workload_baseline --nocapture"]
fn uninstrumented_hardware_workload_baseline() {
    let config = match parse_hardware_config() {
        Ok(config) => config,
        Err(error) => panic!("invalid hardware test configuration: {error}"),
    };
    print_environment("workload baseline");
    println!(
        "hardware_config: workloads={:?} paths={:?} devices={:?} repetitions={} warmup_ms={} duration_ms={} sample_rate={:?} buffer_frames={:?}",
        config
            .workloads
            .iter()
            .map(|workload| match workload {
                WorkloadId::Strict => "strict",
                WorkloadId::Stress => "stress",
            })
            .collect::<Vec<_>>(),
        config
            .paths
            .iter()
            .map(|path| match path {
                PathKind::Controller => "controller",
                PathKind::Stream => "stream",
            })
            .collect::<Vec<_>>(),
        config.devices,
        config.repetitions,
        config.warmup.as_millis(),
        config.duration.as_millis(),
        config.sample_rate,
        config.buffer_frames,
    );
    let strict_sha = common::sha256_hex(common::STRICT_PROJECT_JSON.as_bytes());
    let stress_sha = common::sha256_hex(common::STRESS_PROJECT_JSON.as_bytes());
    assert_eq!(strict_sha, common::STRICT_PROJECT_SHA256);
    assert_eq!(stress_sha, common::STRESS_PROJECT_SHA256);
    let strict = common::strict_compiled();
    let stress = common::stress_compiled();
    assert_eq!(
        common::hex(&strict.timeline().content_hash()),
        "65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1"
    );
    assert_eq!(
        common::hex(&stress.timeline().content_hash()),
        "28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92"
    );
    println!(
        "workload_files: strict_fixture_sha256={strict_sha} strict_timeline_hash={} stress_fixture_sha256={stress_sha} stress_timeline_hash={}",
        common::hex(&strict.timeline().content_hash()),
        common::hex(&stress.timeline().content_hash()),
    );
    print_device_enumeration();

    let mut measured = 0usize;
    let mut config_failures = Vec::new();
    let mut runtime_failures = Vec::new();
    for workload in &config.workloads {
        let (workload_name, compiled, fixture_sha) = match workload {
            WorkloadId::Strict => ("strict", &strict, strict_sha.as_str()),
            WorkloadId::Stress => ("stress", &stress, stress_sha.as_str()),
        };
        let timeline_hash = common::hex(&compiled.timeline().content_hash());
        for device_label in &config.devices {
            let audio_config = AudioOutputConfig {
                device: if device_label == "default" {
                    None
                } else {
                    Some(device_label.clone())
                },
                requested_sample_rate: config.sample_rate,
                requested_buffer_frames: config.buffer_frames,
            };
            for path in &config.paths {
                for repetition in 1..=config.repetitions {
                    let label = format!(
                        "workload={workload_name} path={path:?} device={device_label:?} repetition={repetition}/{} fixture_sha256={fixture_sha} timeline_hash={timeline_hash}",
                        config.repetitions
                    );
                    println!(
                        "\n--- hardware_run: {label} rendering_mode=BandLimitedBox4 loop_enabled=true prepared_by=TimelineContextFactory ---"
                    );
                    match path {
                        PathKind::Controller => {
                            let start = Instant::now();
                            let controller = match CpalPlaybackController::start(
                                &audio_config,
                                Box::new(compiled.timeline().clone()),
                                TimelineContextFactory,
                            ) {
                                Ok(controller) => controller,
                                Err(error) => {
                                    println!(
                                        "hardware_configuration_failure: {label}: stream start failed: {error:?}"
                                    );
                                    config_failures.push(format!("{label}: {error:?}"));
                                    continue;
                                }
                            };
                            let mut ready = None;
                            for _ in 0..100 {
                                let observed = describe_stream_controller(&controller);
                                if stream_has_callbacks(&observed) {
                                    ready = Some(observed);
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            let Some(initial) = ready else {
                                let observed = describe_stream_controller(&controller);
                                println!(
                                    "hardware_runtime_failure: {label}: no callbacks observed after start (negotiated={:?} device_error={:?})",
                                    observed.negotiated, observed.device_error
                                );
                                runtime_failures
                                    .push(format!("{label}: no callbacks observed after start"));
                                continue;
                            };
                            let warmup_start_position = initial.position_cycle.unwrap_or(0);
                            let warmup_wall = Instant::now();
                            while warmup_wall.elapsed() < config.warmup {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            let observed_warmup = warmup_wall.elapsed();
                            let after_warmup = describe_stream_controller(&controller);
                            let warmup_position = after_warmup.position_cycle.unwrap_or(0);
                            println!(
                                "hardware_warmup: label={label} configured_warmup_ms={} observed_warmup_ms={:.3} controller_position_start={warmup_start_position} controller_position_after_warmup={warmup_position} controller_position_delta={} latency_ns={:?}",
                                config.warmup.as_millis(),
                                observed_warmup.as_secs_f64() * 1_000.0,
                                warmup_position.saturating_sub(warmup_start_position),
                                after_warmup.last_callback_latency_ns,
                            );
                            let mut warmup_failures = Vec::new();
                            if after_warmup.last_callback_latency_ns.is_none() {
                                warmup_failures.push(
                                    "no callback timestamp/latency observed during warm-up"
                                        .to_owned(),
                                );
                            }
                            if warmup_position <= warmup_start_position {
                                warmup_failures.push(format!(
                                    "controller position did not progress during warm-up (start={warmup_start_position} after={warmup_position})"
                                ));
                            }
                            if !warmup_failures.is_empty() {
                                record_run_failures(
                                    &label,
                                    &warmup_failures,
                                    &mut runtime_failures,
                                );
                                continue;
                            }
                            let start_position = warmup_position;
                            let callback_tid = find_callback_thread_tid();
                            let thread_before = callback_tid.and_then(read_thread_cpu_ns);
                            let process_before = read_process_cpu_ns();
                            let wall_start = Instant::now();
                            std::thread::sleep(config.duration);
                            let wall = wall_start.elapsed();
                            let process_after = read_process_cpu_ns();
                            let thread_after = callback_tid.and_then(read_thread_cpu_ns);
                            let observed = describe_stream_controller(&controller);
                            let process_delta = match (process_before, process_after) {
                                (Some(before), Some(after)) => Some(after.saturating_sub(before)),
                                _ => None,
                            };
                            let thread_delta = match (thread_before, thread_after) {
                                (Some(before), Some(after)) => Some(after.saturating_sub(before)),
                                _ => None,
                            };
                            print_observation(
                                &label,
                                device_label,
                                &audio_config,
                                &observed,
                                wall,
                                process_delta,
                                callback_tid,
                                thread_delta,
                            );
                            let mut failures = observed_error_failures(&observed);
                            if observed.last_callback_latency_ns.is_none() {
                                failures.push(
                                    "no callback timestamp/latency observed during measurement"
                                        .to_owned(),
                                );
                            }
                            if observed.position_cycle.unwrap_or(0) <= start_position {
                                failures.push(format!(
                                    "controller position did not progress during measurement (start={start_position} after={:?})",
                                    observed.position_cycle
                                ));
                            }
                            if failures.is_empty() {
                                measured += 1;
                            } else {
                                record_run_failures(&label, &failures, &mut runtime_failures);
                            }
                            println!(
                                "hardware_measurement_duration: label={label} configured_warmup_ms={} observed_warmup_ms={:.3} configured_duration_ms={} observed_measurement_ms={:.3}",
                                config.warmup.as_millis(),
                                observed_warmup.as_secs_f64() * 1_000.0,
                                config.duration.as_millis(),
                                wall.as_secs_f64() * 1_000.0,
                            );
                            println!(
                                "hardware_start_elapsed_ms={:.3}",
                                start.elapsed().as_secs_f64() * 1_000.0
                            );
                        }
                        PathKind::Stream => {
                            let start = Instant::now();
                            let handle = match AudioStreamHandle::start(
                                &audio_config,
                                Box::new(compiled.timeline().clone()),
                                TimelineContextFactory,
                            ) {
                                Ok(handle) => handle,
                                Err(error) => {
                                    println!(
                                        "hardware_configuration_failure: {label}: stream start failed: {error:?}"
                                    );
                                    config_failures.push(format!("{label}: {error:?}"));
                                    continue;
                                }
                            };
                            let mut ready = None;
                            for _ in 0..100 {
                                let observed = describe_stream_handle(&handle);
                                if stream_has_callbacks(&observed) {
                                    ready = Some(observed);
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            let Some(initial) = ready else {
                                let observed = describe_stream_handle(&handle);
                                println!(
                                    "hardware_runtime_failure: {label}: no callbacks observed after start (negotiated={:?} device_error={:?})",
                                    observed.negotiated, observed.device_error
                                );
                                runtime_failures
                                    .push(format!("{label}: no callbacks observed after start"));
                                continue;
                            };
                            let warmup_wall = Instant::now();
                            while warmup_wall.elapsed() < config.warmup {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            let observed_warmup = warmup_wall.elapsed();
                            let after_warmup = describe_stream_handle(&handle);
                            println!(
                                "hardware_warmup: label={label} configured_warmup_ms={} observed_warmup_ms={:.3} controller_position_start=None controller_position_after_warmup=None controller_position_delta=None latency_ns={:?} (AudioStreamHandle has no public position API)",
                                config.warmup.as_millis(),
                                observed_warmup.as_secs_f64() * 1_000.0,
                                after_warmup.last_callback_latency_ns,
                            );
                            if after_warmup.last_callback_latency_ns.is_none() {
                                let failures = vec![
                                    "no callback timestamp/latency observed during warm-up"
                                        .to_owned(),
                                ];
                                record_run_failures(&label, &failures, &mut runtime_failures);
                                continue;
                            }
                            let callback_tid = find_callback_thread_tid();
                            let thread_before = callback_tid.and_then(read_thread_cpu_ns);
                            let process_before = read_process_cpu_ns();
                            let wall_start = Instant::now();
                            std::thread::sleep(config.duration);
                            let wall = wall_start.elapsed();
                            let process_after = read_process_cpu_ns();
                            let thread_after = callback_tid.and_then(read_thread_cpu_ns);
                            let observed = describe_stream_handle(&handle);
                            let process_delta = match (process_before, process_after) {
                                (Some(before), Some(after)) => Some(after.saturating_sub(before)),
                                _ => None,
                            };
                            let thread_delta = match (thread_before, thread_after) {
                                (Some(before), Some(after)) => Some(after.saturating_sub(before)),
                                _ => None,
                            };
                            print_observation(
                                &label,
                                device_label,
                                &audio_config,
                                &observed,
                                wall,
                                process_delta,
                                callback_tid,
                                thread_delta,
                            );
                            let mut failures = observed_error_failures(&observed);
                            if observed.last_callback_latency_ns.is_none() {
                                failures.push(
                                    "no callback timestamp/latency observed during measurement (AudioStreamHandle has no public position API; only callback timestamp/latency is observable, so no stall check is claimed)"
                                        .to_owned(),
                                );
                            }
                            if failures.is_empty() {
                                measured += 1;
                            } else {
                                record_run_failures(&label, &failures, &mut runtime_failures);
                            }
                            println!(
                                "hardware_measurement_duration: label={label} configured_warmup_ms={} observed_warmup_ms={:.3} configured_duration_ms={} observed_measurement_ms={:.3}",
                                config.warmup.as_millis(),
                                observed_warmup.as_secs_f64() * 1_000.0,
                                config.duration.as_millis(),
                                wall.as_secs_f64() * 1_000.0,
                            );
                            println!(
                                "hardware_start_elapsed_ms={:.3} initial_latency_ns={:?}",
                                start.elapsed().as_secs_f64() * 1_000.0,
                                initial.last_callback_latency_ns
                            );
                        }
                    }
                }
            }
        }
    }
    println!("\nloadavg_after={:?}", read_trimmed("/proc/loadavg"));
    println!(
        "hardware_summary: measured_runs={measured} configuration_failures={} runtime_failures={}",
        config_failures.len(),
        runtime_failures.len()
    );
    if !config_failures.is_empty() {
        println!("hardware_configuration_failures={config_failures:?}");
    }
    if !runtime_failures.is_empty() {
        println!("hardware_runtime_failures={runtime_failures:?}");
    }
    if measured == 0 || !config_failures.is_empty() || !runtime_failures.is_empty() {
        println!(
            "uninstrumented_hardware_result=FAIL measured_runs={measured} configuration_failures={} runtime_failures={}",
            config_failures.len(),
            runtime_failures.len()
        );
        panic!(
            "uninstrumented hardware failures: measured_runs={measured} configuration_failures={config_failures:?} runtime_failures={runtime_failures:?}"
        );
    }
    println!("uninstrumented_hardware_result=PASS");
}

#[test]
#[ignore = "host-dependent lifecycle/recovery and invalid-config test without callback-probe; run explicitly: cargo test --release -p nes-audio-output --test hardware -- --ignored --exact host_dependent_lifecycle_recovery_and_invalid_config --nocapture"]
fn host_dependent_lifecycle_recovery_and_invalid_config() {
    let warmup = match parse_warmup_ms() {
        Ok(ms) => Duration::from_millis(ms),
        Err(error) => panic!("invalid hardware test configuration: {error}"),
    };
    print_environment("host lifecycle/recovery");
    println!(
        "scope: deterministic recovery/control-plane policy is covered by normal tests; this ignored test exercises real device start, recover_device on the same device, ResetVoices position preservation, resume, and typed invalid-config failures. It does not perform or claim physical device unplug/device-loss."
    );
    println!(
        "lifecycle_warmup_config: configured_warmup_ms={}",
        warmup.as_millis()
    );
    let strict = common::strict_compiled();
    let strict_sha = common::sha256_hex(common::STRICT_PROJECT_JSON.as_bytes());
    assert_eq!(strict_sha, common::STRICT_PROJECT_SHA256);
    assert_eq!(
        common::hex(&strict.timeline().content_hash()),
        "65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1"
    );
    let device_label = env_string("CHIPCOMPOSER_HARDWARE_DEVICES")
        .and_then(|raw| raw.split(',').next().map(|part| part.trim().to_owned()))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "PulseAudio Sound Server".to_owned());
    let config = AudioOutputConfig {
        device: if device_label == "default" {
            None
        } else {
            Some(device_label.clone())
        },
        requested_sample_rate: None,
        requested_buffer_frames: None,
    };
    println!(
        "lifecycle_config: device={device_label:?} requested_sample_rate={:?} requested_buffer_frames={:?} strict_fixture_sha256={strict_sha}",
        config.requested_sample_rate, config.requested_buffer_frames
    );
    let controller = CpalPlaybackController::start(
        &config,
        Box::new(strict.timeline().clone()),
        TimelineContextFactory,
    )
    .expect("start controller on real device");
    let mut start_position = 0u64;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(20));
        start_position = controller.latest_state().position_cycle;
        if start_position > 0 {
            break;
        }
    }
    assert!(
        start_position > 0,
        "no callbacks observed before recovery; cannot verify position preservation"
    );
    let warmup_start_position = controller.latest_state().position_cycle;
    let warmup_wall = Instant::now();
    while warmup_wall.elapsed() < warmup {
        std::thread::sleep(Duration::from_millis(20));
    }
    let observed_warmup = warmup_wall.elapsed();
    let warmup_position = controller.latest_state().position_cycle;
    println!(
        "lifecycle_warmup: configured_warmup_ms={} observed_warmup_ms={:.3} controller_position_start={warmup_start_position} controller_position_after_warmup={warmup_position} controller_position_delta={}",
        warmup.as_millis(),
        observed_warmup.as_secs_f64() * 1_000.0,
        warmup_position.saturating_sub(warmup_start_position),
    );
    assert!(
        warmup_position > warmup_start_position,
        "controller position did not progress during lifecycle warm-up (start={warmup_start_position} after={warmup_position})"
    );
    let state_before = controller.latest_state();
    println!(
        "lifecycle_before_recover: negotiated={:?} state={state_before:?} latency_ns={:?}",
        controller.negotiated_format(),
        controller.last_callback_latency_ns()
    );
    assert_eq!(state_before.transport, TransportState::Playing);
    let last_position = controller.latest_state().position_cycle;
    controller
        .recover_device(
            &config,
            Box::new(strict.timeline().clone()),
            TimelineContextFactory,
        )
        .expect("recover_device on same device");
    let mut recovered_state = controller.latest_state();
    for _ in 0..100 {
        recovered_state = controller.latest_state();
        if recovered_state.transport == TransportState::Paused
            && recovered_state.position_cycle >= last_position
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let recovery_position_delta = recovered_state.position_cycle.saturating_sub(last_position);
    println!(
        "lifecycle_after_recover: state={recovered_state:?} last_position={last_position} recovered_position={} recovery_position_delta={recovery_position_delta} negotiated={:?} latency_ns={:?} (recovered position may exceed the earlier snapshot if a callback advanced before the old stream stopped)",
        recovered_state.position_cycle,
        controller.negotiated_format(),
        controller.last_callback_latency_ns()
    );
    assert_eq!(recovered_state.transport, TransportState::Paused);
    assert!(
        recovered_state.position_cycle >= last_position,
        "recover_device must pause at or after the previously observed position (last={last_position}, recovered={}, delta={recovery_position_delta})",
        recovered_state.position_cycle
    );
    controller
        .submit(PlaybackCommand::Play)
        .expect("submit Play after recovery");
    let mut resumed_state = controller.latest_state();
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(20));
        resumed_state = controller.latest_state();
        if resumed_state.position_cycle > recovered_state.position_cycle {
            break;
        }
    }
    println!("lifecycle_after_resume: state={resumed_state:?}");
    assert_eq!(resumed_state.transport, TransportState::Playing);
    assert!(
        resumed_state.position_cycle > recovered_state.position_cycle,
        "resumed playback must progress"
    );

    let invalid_configs = [
        AudioOutputConfig {
            device: config.device.clone(),
            requested_sample_rate: Some(1),
            requested_buffer_frames: None,
        },
        AudioOutputConfig {
            device: config.device.clone(),
            requested_sample_rate: None,
            requested_buffer_frames: Some(0),
        },
    ];
    let mut typed_errors = 0usize;
    for (index, invalid) in invalid_configs.iter().enumerate() {
        let result = CpalPlaybackController::start(
            invalid,
            Box::new(strict.timeline().clone()),
            TimelineContextFactory,
        );
        match result {
            Err(error) => {
                typed_errors += 1;
                println!(
                    "invalid_config[{index}] requested_rate={:?} requested_buffer={:?} -> typed error {error:?}",
                    invalid.requested_sample_rate, invalid.requested_buffer_frames
                );
            }
            Ok(controller) => {
                println!(
                    "invalid_config[{index}] requested_rate={:?} requested_buffer={:?} -> host accepted config (recorded, not claimed rejected) negotiated={:?}",
                    invalid.requested_sample_rate,
                    invalid.requested_buffer_frames,
                    controller.negotiated_format()
                );
            }
        }
    }
    assert!(
        typed_errors > 0,
        "at least one invalid device/config request must produce a typed error"
    );
    println!("host_lifecycle_result=PASS (host-dependent; no physical unplug claimed)");
}
