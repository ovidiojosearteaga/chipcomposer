//! Test-only CPAL callback instrumentation for the hardware-gated baseline.
//!
//! This module is compiled only under `cfg(all(test, feature = "callback-probe"))`.
//! The callback-side code uses only relaxed atomics, fixed-capacity histogram
//! arrays, `Instant`, and the thread-local `allocation_counter::measure` guard.
//! It performs no allocation, locking, logging, or formatting.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use nes_engine::{
    EngineContextFactory, NullCommandSource, RealtimePrepareConfig, RenderingMode, Timeline,
    TimelineContextFactory,
};
use nes_hardware::Region;

use crate::{
    AudioOutputConfig, AudioOutputError, AudioStreamHandle, CpalPlaybackController,
    DeviceErrorCode, NegotiatedAudioFormat,
};

const STATE_OFF: u8 = 0;
const STATE_WARMUP: u8 = 1;
const STATE_ARMED: u8 = 2;

const EXEC_BUCKETS: usize = 513; // 0..511 us, plus overflow >= 512 us
const INTERVAL_BUCKETS: usize = 1025; // 0..1023 * 50 us, plus overflow >= 51.2 ms
const INTERVAL_BUCKET_NS: u64 = 50_000;

static STATE: AtomicU8 = AtomicU8::new(STATE_OFF);
static BASE: OnceLock<Instant> = OnceLock::new();
static TOTAL_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static WARMUP_CALLBACKS: AtomicU64 = AtomicU64::new(0);

static CALLBACKS: AtomicU64 = AtomicU64::new(0);
static FRAMES_MIN: AtomicU64 = AtomicU64::new(u64::MAX);
static FRAMES_MAX: AtomicU64 = AtomicU64::new(0);
static FRAMES_SUM: AtomicU64 = AtomicU64::new(0);
static EXEC_SUM_NS: AtomicU64 = AtomicU64::new(0);
static EXEC_MIN_NS: AtomicU64 = AtomicU64::new(u64::MAX);
static EXEC_MAX_NS: AtomicU64 = AtomicU64::new(0);
static EXEC_OVER_25_PCT: AtomicU64 = AtomicU64::new(0);
static EXEC_OVER_50_PCT: AtomicU64 = AtomicU64::new(0);
static EXEC_OVER_100_PCT: AtomicU64 = AtomicU64::new(0);
static INTERVAL_COUNT: AtomicU64 = AtomicU64::new(0);
static INTERVAL_SUM_NS: AtomicU64 = AtomicU64::new(0);
static INTERVAL_MIN_NS: AtomicU64 = AtomicU64::new(u64::MAX);
static INTERVAL_MAX_NS: AtomicU64 = AtomicU64::new(0);
static LAST_START_NS: AtomicU64 = AtomicU64::new(0);
static LAST_FRAMES: AtomicU64 = AtomicU64::new(0);
static LATE_INTERVAL_1_5X: AtomicU64 = AtomicU64::new(0);
static LATE_INTERVAL_2X: AtomicU64 = AtomicU64::new(0);
static LATENCY_SUM_NS: AtomicU64 = AtomicU64::new(0);
static LATENCY_MIN_NS: AtomicU64 = AtomicU64::new(u64::MAX);
static LATENCY_MAX_NS: AtomicU64 = AtomicU64::new(0);
static ALLOC_COUNT_TOTAL: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES_TOTAL: AtomicU64 = AtomicU64::new(0);
static ALLOC_NONZERO_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static ALLOC_CURRENT_NONZERO_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static ALLOC_MAX_COUNT_PER_CALLBACK: AtomicU64 = AtomicU64::new(0);
static ALLOC_MAX_BYTES_PER_CALLBACK: AtomicU64 = AtomicU64::new(0);
static CPAL_ERRORS_TOTAL: AtomicU64 = AtomicU64::new(0);
static CPAL_XRUN_ERRORS: AtomicU64 = AtomicU64::new(0);
static CPAL_OTHER_ERRORS: AtomicU64 = AtomicU64::new(0);
static CPAL_ERROR_KIND_CODE: AtomicU8 = AtomicU8::new(0);

static EXEC_HIST: [AtomicU64; EXEC_BUCKETS] = [const { AtomicU64::new(0) }; EXEC_BUCKETS];
static INTERVAL_HIST: [AtomicU64; INTERVAL_BUCKETS] =
    [const { AtomicU64::new(0) }; INTERVAL_BUCKETS];

#[inline]
fn monotonic_ns(instant: Instant) -> u64 {
    BASE.get()
        .map(|base| {
            instant
                .saturating_duration_since(*base)
                .as_nanos()
                .min(u128::from(u64::MAX)) as u64
        })
        .unwrap_or(0)
}

/// Run one real CPAL callback body under the probe.
///
/// The measured region is `work` plus the two `Instant::now()` reads inside
/// `allocation_counter::measure`. Probe prologue/epilogue, atomic updates and
/// histogram writes are outside the measured allocation closure.
pub(crate) fn run_callback<F: FnOnce()>(
    frames: usize,
    sample_rate: u32,
    callback_to_playback_ns: u64,
    work: F,
) {
    match STATE.load(Ordering::Acquire) {
        STATE_OFF => {
            work();
            return;
        }
        STATE_WARMUP => {
            TOTAL_CALLBACKS.fetch_add(1, Ordering::Relaxed);
            WARMUP_CALLBACKS.fetch_add(1, Ordering::Relaxed);
            // Initialize allocation-counter TLS and warm the callback thread.
            allocation_counter::measure(|| {
                work();
            });
            return;
        }
        _ => {}
    }

    let mut start_ns = 0u64;
    let mut elapsed_ns = 0u64;
    let alloc = allocation_counter::measure(|| {
        let start = Instant::now();
        start_ns = monotonic_ns(start);
        work();
        elapsed_ns = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    });

    let frames_u64 = frames as u64;
    CALLBACKS.fetch_add(1, Ordering::Relaxed);
    FRAMES_MIN.fetch_min(frames_u64, Ordering::Relaxed);
    FRAMES_MAX.fetch_max(frames_u64, Ordering::Relaxed);
    FRAMES_SUM.fetch_add(frames_u64, Ordering::Relaxed);

    EXEC_SUM_NS.fetch_add(elapsed_ns, Ordering::Relaxed);
    EXEC_MIN_NS.fetch_min(elapsed_ns, Ordering::Relaxed);
    EXEC_MAX_NS.fetch_max(elapsed_ns, Ordering::Relaxed);
    let exec_bucket = ((elapsed_ns / 1_000).min((EXEC_BUCKETS - 1) as u64)) as usize;
    EXEC_HIST[exec_bucket].fetch_add(1, Ordering::Relaxed);

    if sample_rate > 0 {
        let period_ns = frames_u64.saturating_mul(1_000_000_000) / u64::from(sample_rate);
        if period_ns > 0 {
            if elapsed_ns >= period_ns / 4 {
                EXEC_OVER_25_PCT.fetch_add(1, Ordering::Relaxed);
            }
            if elapsed_ns >= period_ns / 2 {
                EXEC_OVER_50_PCT.fetch_add(1, Ordering::Relaxed);
            }
            if elapsed_ns >= period_ns {
                EXEC_OVER_100_PCT.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    let prev_start = LAST_START_NS.swap(start_ns, Ordering::Relaxed);
    let prev_frames = LAST_FRAMES.swap(frames_u64, Ordering::Relaxed);
    if prev_start != 0 && start_ns >= prev_start {
        let interval_ns = start_ns - prev_start;
        INTERVAL_COUNT.fetch_add(1, Ordering::Relaxed);
        INTERVAL_SUM_NS.fetch_add(interval_ns, Ordering::Relaxed);
        INTERVAL_MIN_NS.fetch_min(interval_ns, Ordering::Relaxed);
        INTERVAL_MAX_NS.fetch_max(interval_ns, Ordering::Relaxed);
        let interval_bucket =
            ((interval_ns / INTERVAL_BUCKET_NS).min((INTERVAL_BUCKETS - 1) as u64)) as usize;
        INTERVAL_HIST[interval_bucket].fetch_add(1, Ordering::Relaxed);
        if prev_frames != 0 && sample_rate > 0 {
            let expected_ns = prev_frames.saturating_mul(1_000_000_000) / u64::from(sample_rate);
            if interval_ns > expected_ns.saturating_mul(3) / 2 {
                LATE_INTERVAL_1_5X.fetch_add(1, Ordering::Relaxed);
            }
            if interval_ns > expected_ns.saturating_mul(2) {
                LATE_INTERVAL_2X.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    LATENCY_SUM_NS.fetch_add(callback_to_playback_ns, Ordering::Relaxed);
    LATENCY_MIN_NS.fetch_min(callback_to_playback_ns, Ordering::Relaxed);
    LATENCY_MAX_NS.fetch_max(callback_to_playback_ns, Ordering::Relaxed);

    let count = alloc.count_total;
    let bytes = alloc.bytes_total;
    ALLOC_COUNT_TOTAL.fetch_add(count, Ordering::Relaxed);
    ALLOC_BYTES_TOTAL.fetch_add(bytes, Ordering::Relaxed);
    ALLOC_MAX_COUNT_PER_CALLBACK.fetch_max(count, Ordering::Relaxed);
    ALLOC_MAX_BYTES_PER_CALLBACK.fetch_max(bytes, Ordering::Relaxed);
    if count != 0 || bytes != 0 || alloc.count_current != 0 || alloc.bytes_current != 0 {
        ALLOC_NONZERO_CALLBACKS.fetch_add(1, Ordering::Relaxed);
    }
    if alloc.count_current != 0 || alloc.bytes_current != 0 {
        ALLOC_CURRENT_NONZERO_CALLBACKS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Record one CPAL error callback without formatting or allocation.
pub(crate) fn record_error(error: &cpal::Error) {
    if STATE.load(Ordering::Relaxed) == STATE_OFF {
        return;
    }
    let kind = error.kind();
    CPAL_ERRORS_TOTAL.fetch_add(1, Ordering::Relaxed);
    if kind == cpal::ErrorKind::Xrun {
        CPAL_XRUN_ERRORS.fetch_add(1, Ordering::Relaxed);
    } else {
        CPAL_OTHER_ERRORS.fetch_add(1, Ordering::Relaxed);
    }
    CPAL_ERROR_KIND_CODE.store(kind_code(kind), Ordering::Relaxed);
}

fn kind_code(kind: cpal::ErrorKind) -> u8 {
    match kind {
        cpal::ErrorKind::Xrun => 1,
        cpal::ErrorKind::DeviceNotAvailable => 2,
        cpal::ErrorKind::DeviceBusy => 3,
        cpal::ErrorKind::DeviceChanged => 4,
        cpal::ErrorKind::RealtimeDenied => 5,
        cpal::ErrorKind::StreamInvalidated => 6,
        cpal::ErrorKind::UnsupportedConfig => 7,
        cpal::ErrorKind::UnsupportedOperation => 8,
        cpal::ErrorKind::PermissionDenied => 9,
        cpal::ErrorKind::BackendError => 10,
        _ => 255,
    }
}

fn reset_error_stats() {
    CPAL_ERRORS_TOTAL.store(0, Ordering::Relaxed);
    CPAL_XRUN_ERRORS.store(0, Ordering::Relaxed);
    CPAL_OTHER_ERRORS.store(0, Ordering::Relaxed);
    CPAL_ERROR_KIND_CODE.store(0, Ordering::Relaxed);
}

fn reset_measurement_stats() {
    CALLBACKS.store(0, Ordering::Relaxed);
    FRAMES_MIN.store(u64::MAX, Ordering::Relaxed);
    FRAMES_MAX.store(0, Ordering::Relaxed);
    FRAMES_SUM.store(0, Ordering::Relaxed);
    EXEC_SUM_NS.store(0, Ordering::Relaxed);
    EXEC_MIN_NS.store(u64::MAX, Ordering::Relaxed);
    EXEC_MAX_NS.store(0, Ordering::Relaxed);
    EXEC_OVER_25_PCT.store(0, Ordering::Relaxed);
    EXEC_OVER_50_PCT.store(0, Ordering::Relaxed);
    EXEC_OVER_100_PCT.store(0, Ordering::Relaxed);
    INTERVAL_COUNT.store(0, Ordering::Relaxed);
    INTERVAL_SUM_NS.store(0, Ordering::Relaxed);
    INTERVAL_MIN_NS.store(u64::MAX, Ordering::Relaxed);
    INTERVAL_MAX_NS.store(0, Ordering::Relaxed);
    LAST_START_NS.store(0, Ordering::Relaxed);
    LAST_FRAMES.store(0, Ordering::Relaxed);
    LATE_INTERVAL_1_5X.store(0, Ordering::Relaxed);
    LATE_INTERVAL_2X.store(0, Ordering::Relaxed);
    LATENCY_SUM_NS.store(0, Ordering::Relaxed);
    LATENCY_MIN_NS.store(u64::MAX, Ordering::Relaxed);
    LATENCY_MAX_NS.store(0, Ordering::Relaxed);
    ALLOC_COUNT_TOTAL.store(0, Ordering::Relaxed);
    ALLOC_BYTES_TOTAL.store(0, Ordering::Relaxed);
    ALLOC_NONZERO_CALLBACKS.store(0, Ordering::Relaxed);
    ALLOC_CURRENT_NONZERO_CALLBACKS.store(0, Ordering::Relaxed);
    ALLOC_MAX_COUNT_PER_CALLBACK.store(0, Ordering::Relaxed);
    ALLOC_MAX_BYTES_PER_CALLBACK.store(0, Ordering::Relaxed);
    for bucket in &EXEC_HIST {
        bucket.store(0, Ordering::Relaxed);
    }
    for bucket in &INTERVAL_HIST {
        bucket.store(0, Ordering::Relaxed);
    }
}

fn begin_warmup() {
    STATE.store(STATE_OFF, Ordering::Release);
    reset_error_stats();
    reset_measurement_stats();
    TOTAL_CALLBACKS.store(0, Ordering::Relaxed);
    WARMUP_CALLBACKS.store(0, Ordering::Relaxed);
    BASE.get_or_init(Instant::now);
    STATE.store(STATE_WARMUP, Ordering::Release);
}

fn arm_measurement() {
    reset_measurement_stats();
    STATE.store(STATE_ARMED, Ordering::Release);
}

fn disarm() {
    STATE.store(STATE_OFF, Ordering::Release);
}

fn warmup_callbacks() -> u64 {
    WARMUP_CALLBACKS.load(Ordering::Relaxed)
}

pub(crate) struct Stats {
    pub(crate) callbacks: u64,
    pub(crate) frames_min: u64,
    pub(crate) frames_max: u64,
    pub(crate) frames_sum: u64,
    pub(crate) exec_min_ns: u64,
    pub(crate) exec_max_ns: u64,
    pub(crate) exec_sum_ns: u64,
    pub(crate) exec_p95_upper_ns: Option<u64>,
    pub(crate) exec_p99_upper_ns: Option<u64>,
    pub(crate) exec_over_25_pct: u64,
    pub(crate) exec_over_50_pct: u64,
    pub(crate) exec_over_100_pct: u64,
    pub(crate) interval_count: u64,
    pub(crate) interval_min_ns: u64,
    pub(crate) interval_max_ns: u64,
    pub(crate) interval_sum_ns: u64,
    pub(crate) interval_p95_upper_ns: Option<u64>,
    pub(crate) interval_p99_upper_ns: Option<u64>,
    pub(crate) late_interval_1_5x: u64,
    pub(crate) late_interval_2x: u64,
    pub(crate) latency_min_ns: u64,
    pub(crate) latency_max_ns: u64,
    pub(crate) latency_sum_ns: u64,
    pub(crate) alloc_count_total: u64,
    pub(crate) alloc_bytes_total: u64,
    pub(crate) alloc_nonzero_callbacks: u64,
    pub(crate) alloc_current_nonzero_callbacks: u64,
    pub(crate) alloc_max_count_per_callback: u64,
    pub(crate) alloc_max_bytes_per_callback: u64,
    pub(crate) cpal_errors_total: u64,
    pub(crate) cpal_xrun_errors: u64,
    pub(crate) cpal_other_errors: u64,
    pub(crate) cpal_error_kind_code: u8,
}

impl Stats {
    fn mean_exec_ns(&self) -> u64 {
        self.exec_sum_ns.checked_div(self.callbacks).unwrap_or(0)
    }

    fn mean_interval_ns(&self) -> u64 {
        self.interval_sum_ns
            .checked_div(self.interval_count)
            .unwrap_or(0)
    }

    fn mean_latency_ns(&self) -> u64 {
        self.latency_sum_ns.checked_div(self.callbacks).unwrap_or(0)
    }

    fn mean_frames(&self) -> f64 {
        if self.callbacks == 0 {
            0.0
        } else {
            self.frames_sum as f64 / self.callbacks as f64
        }
    }

    fn steady_state_allocations_zero(&self) -> bool {
        self.callbacks > 0
            && self.alloc_count_total == 0
            && self.alloc_bytes_total == 0
            && self.alloc_nonzero_callbacks == 0
            && self.alloc_current_nonzero_callbacks == 0
            && self.alloc_max_count_per_callback == 0
            && self.alloc_max_bytes_per_callback == 0
    }
}

fn percentile_upper_bound(
    hist: &[AtomicU64],
    count: u64,
    percent: u64,
    bucket_ns: u64,
) -> Option<u64> {
    if count == 0 {
        return None;
    }
    let target = count.saturating_mul(percent).div_ceil(100);
    let mut cumulative = 0u64;
    for (index, bucket) in hist.iter().enumerate() {
        cumulative = cumulative.saturating_add(bucket.load(Ordering::Relaxed));
        if cumulative >= target {
            if index == hist.len() - 1 {
                return None;
            }
            return Some((index as u64 + 1).saturating_mul(bucket_ns));
        }
    }
    None
}

fn snapshot() -> Stats {
    let callbacks = CALLBACKS.load(Ordering::Relaxed);
    let interval_count = INTERVAL_COUNT.load(Ordering::Relaxed);
    let exec_min_ns = if callbacks == 0 {
        0
    } else {
        EXEC_MIN_NS.load(Ordering::Relaxed)
    };
    let frames_min = if callbacks == 0 {
        0
    } else {
        FRAMES_MIN.load(Ordering::Relaxed)
    };
    let interval_min_ns = if interval_count == 0 {
        0
    } else {
        INTERVAL_MIN_NS.load(Ordering::Relaxed)
    };
    let latency_min_ns = if callbacks == 0 {
        0
    } else {
        LATENCY_MIN_NS.load(Ordering::Relaxed)
    };
    Stats {
        callbacks,
        frames_min,
        frames_max: FRAMES_MAX.load(Ordering::Relaxed),
        frames_sum: FRAMES_SUM.load(Ordering::Relaxed),
        exec_min_ns,
        exec_max_ns: EXEC_MAX_NS.load(Ordering::Relaxed),
        exec_sum_ns: EXEC_SUM_NS.load(Ordering::Relaxed),
        exec_p95_upper_ns: percentile_upper_bound(&EXEC_HIST, callbacks, 95, 1_000),
        exec_p99_upper_ns: percentile_upper_bound(&EXEC_HIST, callbacks, 99, 1_000),
        exec_over_25_pct: EXEC_OVER_25_PCT.load(Ordering::Relaxed),
        exec_over_50_pct: EXEC_OVER_50_PCT.load(Ordering::Relaxed),
        exec_over_100_pct: EXEC_OVER_100_PCT.load(Ordering::Relaxed),
        interval_count,
        interval_min_ns,
        interval_max_ns: INTERVAL_MAX_NS.load(Ordering::Relaxed),
        interval_sum_ns: INTERVAL_SUM_NS.load(Ordering::Relaxed),
        interval_p95_upper_ns: percentile_upper_bound(
            &INTERVAL_HIST,
            interval_count,
            95,
            INTERVAL_BUCKET_NS,
        ),
        interval_p99_upper_ns: percentile_upper_bound(
            &INTERVAL_HIST,
            interval_count,
            99,
            INTERVAL_BUCKET_NS,
        ),
        late_interval_1_5x: LATE_INTERVAL_1_5X.load(Ordering::Relaxed),
        late_interval_2x: LATE_INTERVAL_2X.load(Ordering::Relaxed),
        latency_min_ns,
        latency_max_ns: LATENCY_MAX_NS.load(Ordering::Relaxed),
        latency_sum_ns: LATENCY_SUM_NS.load(Ordering::Relaxed),
        alloc_count_total: ALLOC_COUNT_TOTAL.load(Ordering::Relaxed),
        alloc_bytes_total: ALLOC_BYTES_TOTAL.load(Ordering::Relaxed),
        alloc_nonzero_callbacks: ALLOC_NONZERO_CALLBACKS.load(Ordering::Relaxed),
        alloc_current_nonzero_callbacks: ALLOC_CURRENT_NONZERO_CALLBACKS.load(Ordering::Relaxed),
        alloc_max_count_per_callback: ALLOC_MAX_COUNT_PER_CALLBACK.load(Ordering::Relaxed),
        alloc_max_bytes_per_callback: ALLOC_MAX_BYTES_PER_CALLBACK.load(Ordering::Relaxed),
        cpal_errors_total: CPAL_ERRORS_TOTAL.load(Ordering::Relaxed),
        cpal_xrun_errors: CPAL_XRUN_ERRORS.load(Ordering::Relaxed),
        cpal_other_errors: CPAL_OTHER_ERRORS.load(Ordering::Relaxed),
        cpal_error_kind_code: CPAL_ERROR_KIND_CODE.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    trait ProbedStream {
        fn negotiated_format(&self) -> NegotiatedAudioFormat;
        fn device_error(&self) -> Option<DeviceErrorCode>;
    }

    impl ProbedStream for AudioStreamHandle {
        fn negotiated_format(&self) -> NegotiatedAudioFormat {
            AudioStreamHandle::negotiated_format(self)
        }

        fn device_error(&self) -> Option<DeviceErrorCode> {
            AudioStreamHandle::device_error(self)
        }
    }

    impl ProbedStream for CpalPlaybackController {
        fn negotiated_format(&self) -> NegotiatedAudioFormat {
            CpalPlaybackController::negotiated_format(self)
        }

        fn device_error(&self) -> Option<DeviceErrorCode> {
            CpalPlaybackController::device_error(self)
        }
    }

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

    fn calibrate_instrumentation_overhead_ns() -> f64 {
        const ITERATIONS: u64 = 100_000;
        BASE.get_or_init(Instant::now);
        // Warm the allocation-counter TLS on this thread before timing.
        STATE.store(STATE_WARMUP, Ordering::Relaxed);
        for _ in 0..16 {
            run_callback(256, 48_000, 0, || {});
        }
        reset_measurement_stats();
        STATE.store(STATE_ARMED, Ordering::Relaxed);
        let start = Instant::now();
        for _ in 0..ITERATIONS {
            run_callback(256, 48_000, 0, || {
                std::hint::black_box(0u64);
            });
        }
        let elapsed = start.elapsed();
        STATE.store(STATE_OFF, Ordering::Relaxed);
        reset_measurement_stats();
        reset_error_stats();
        elapsed.as_nanos() as f64 / ITERATIONS as f64
    }

    fn verify_silent_timeline() {
        let timeline = Timeline::builder(Region::Ntsc)
            .build()
            .expect("empty timeline must build");
        let prepared = TimelineContextFactory
            .prepare(
                Box::new(timeline),
                &RealtimePrepareConfig {
                    sample_rate: 48_000,
                    loop_enabled: true,
                    rendering_mode: RenderingMode::BandLimitedBox4,
                },
            )
            .expect("empty timeline must prepare");
        let mut context = prepared.context;
        let mut commands = NullCommandSource;
        let mut buffer = [0i16; 480];
        let mut nonzero = 0u64;
        for _ in 0..100 {
            context.process_mono_frames(&mut buffer, &mut commands);
            nonzero += buffer.iter().filter(|sample| **sample != 0).count() as u64;
        }
        assert_eq!(
            nonzero, 0,
            "empty timeline must render one second of silence"
        );
        println!("silent_timeline_offline_48k_1s_nonzero_samples=0");
    }

    fn wait_for_warmup(timeout: Duration) -> (u64, Duration) {
        let start = Instant::now();
        loop {
            let callbacks = warmup_callbacks();
            let elapsed = start.elapsed();
            if callbacks >= 50 && elapsed >= Duration::from_millis(500) {
                return (callbacks, elapsed);
            }
            if elapsed >= timeout {
                return (callbacks, elapsed);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn find_callback_thread_tid() -> Option<u32> {
        let entries = std::fs::read_dir("/proc/self/task").ok()?;
        let mut found = None;
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(tid) = name.parse::<u32>() else {
                continue;
            };
            if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm"))
                && comm.trim() == "cpal_alsa_out"
            {
                found = Some(tid);
                break;
            }
        }
        found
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

    fn format_bound_us(bound_ns: Option<u64>) -> String {
        match bound_ns {
            Some(ns) => format!("<= {:.3} us", ns as f64 / 1_000.0),
            None => "overflow-bucket".to_owned(),
        }
    }

    fn print_stats(
        stats: &Stats,
        format: NegotiatedAudioFormat,
        wall_elapsed: Duration,
        process_cpu_delta_ns: Option<u64>,
        callback_tid: Option<u32>,
        callback_thread_cpu_delta_ns: Option<u64>,
        device_error: Option<DeviceErrorCode>,
    ) {
        let callbacks = stats.callbacks;
        let mean_frames = stats.mean_frames();
        let mean_period_us = if format.sample_rate > 0 {
            mean_frames * 1_000_000.0 / f64::from(format.sample_rate)
        } else {
            0.0
        };
        let mean_exec_us = stats.mean_exec_ns() as f64 / 1_000.0;
        let max_exec_us = stats.exec_max_ns as f64 / 1_000.0;
        let min_exec_us = stats.exec_min_ns as f64 / 1_000.0;
        let mean_interval_us = stats.mean_interval_ns() as f64 / 1_000.0;
        let min_interval_us = stats.interval_min_ns as f64 / 1_000.0;
        let max_interval_us = stats.interval_max_ns as f64 / 1_000.0;
        let mean_latency_us = stats.mean_latency_ns() as f64 / 1_000.0;
        let min_latency_us = stats.latency_min_ns as f64 / 1_000.0;
        let max_latency_us = stats.latency_max_ns as f64 / 1_000.0;
        let wall_ns = wall_elapsed.as_nanos().max(1) as f64;

        println!(
            "  negotiated_format: sample_rate={} channels={} sample_format={}",
            format.sample_rate,
            format.channels,
            format.sample_format.as_str()
        );
        println!(
            "  callbacks={} actual_block_frames_min={} mean={:.2} max={} mean_period_us={:.2}",
            callbacks, stats.frames_min, mean_frames, stats.frames_max, mean_period_us
        );
        println!(
            "  steady_state_allocations: count_total={} bytes_total={} nonzero_callbacks={} current_nonzero_callbacks={} max_count_per_callback={} max_bytes_per_callback={} zero={}",
            stats.alloc_count_total,
            stats.alloc_bytes_total,
            stats.alloc_nonzero_callbacks,
            stats.alloc_current_nonzero_callbacks,
            stats.alloc_max_count_per_callback,
            stats.alloc_max_bytes_per_callback,
            stats.steady_state_allocations_zero()
        );
        println!(
            "  callback_exec: count={} min_us={:.3} mean_us={:.3} p95_upper={} p99_upper={} max_us={:.3} over_25pct={} over_50pct={} over_100pct={}",
            callbacks,
            min_exec_us,
            mean_exec_us,
            format_bound_us(stats.exec_p95_upper_ns),
            format_bound_us(stats.exec_p99_upper_ns),
            max_exec_us,
            stats.exec_over_25_pct,
            stats.exec_over_50_pct,
            stats.exec_over_100_pct
        );
        println!(
            "  callback_interval: count={} min_us={:.3} mean_us={:.3} p95_upper={} p99_upper={} max_us={:.3} late_1.5x={} late_2x={}",
            stats.interval_count,
            min_interval_us,
            mean_interval_us,
            format_bound_us(stats.interval_p95_upper_ns),
            format_bound_us(stats.interval_p99_upper_ns),
            max_interval_us,
            stats.late_interval_1_5x,
            stats.late_interval_2x
        );
        println!(
            "  cpal_callback_to_playback_latency: min_us={:.3} mean_us={:.3} max_us={:.3}",
            min_latency_us, mean_latency_us, max_latency_us
        );
        println!(
            "  cpal_errors: total={} xrun={} other={} last_kind_code={} device_error={:?}",
            stats.cpal_errors_total,
            stats.cpal_xrun_errors,
            stats.cpal_other_errors,
            stats.cpal_error_kind_code,
            device_error
        );
        let process_load = process_cpu_delta_ns.map(|delta| delta as f64 * 100.0 / wall_ns);
        let thread_load = callback_thread_cpu_delta_ns.map(|delta| delta as f64 * 100.0 / wall_ns);
        let thread_per_callback_us = callback_thread_cpu_delta_ns.and_then(|delta| {
            if callbacks == 0 {
                None
            } else {
                Some(delta as f64 / callbacks as f64 / 1_000.0)
            }
        });
        println!(
            "  cpu: wall_ms={:.3} process_cpu_ms={:?} process_load_pct={:?} callback_tid={:?} callback_thread_cpu_ms={:?} callback_thread_load_pct={:?} callback_thread_cpu_us_per_callback={:?}",
            wall_elapsed.as_secs_f64() * 1_000.0,
            process_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
            process_load,
            callback_tid,
            callback_thread_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
            thread_load,
            thread_per_callback_us
        );
    }

    fn run_measurement<T: ProbedStream>(
        label: &str,
        device: &str,
        requested_rate: Option<u32>,
        requested_buffer: Option<u32>,
        duration: Duration,
        start: impl FnOnce() -> Result<T, AudioOutputError>,
    ) -> Result<(), String> {
        println!(
            "\n--- path={label} device={device:?} requested_sample_rate={requested_rate:?} requested_buffer_frames={requested_buffer:?} duration_ms={} ---",
            duration.as_millis()
        );
        begin_warmup();
        let stream = match start() {
            Ok(stream) => stream,
            Err(error) => {
                disarm();
                println!("  stream_start=ERR {error:?}");
                return Err(format!("stream start failed: {error:?}"));
            }
        };
        let format = stream.negotiated_format();
        let (warm_callbacks, warm_elapsed) = wait_for_warmup(Duration::from_secs(3));
        println!(
            "  warmup: callbacks={} elapsed_ms={} (excluded)",
            warm_callbacks,
            warm_elapsed.as_millis()
        );
        if warm_callbacks == 0 {
            let device_error = stream.device_error();
            disarm();
            drop(stream);
            println!(
                "  BLOCKED: no callbacks observed during warmup; device_error={device_error:?}"
            );
            return Err("no callbacks during warmup".to_owned());
        }
        let callback_tid = find_callback_thread_tid();
        let thread_cpu_before = callback_tid.and_then(read_thread_cpu_ns);
        let process_cpu_before = read_process_cpu_ns();
        let wall_start = Instant::now();
        arm_measurement();
        std::thread::sleep(duration);
        let wall_elapsed = wall_start.elapsed();
        let process_cpu_after = read_process_cpu_ns();
        let thread_cpu_after = callback_tid.and_then(read_thread_cpu_ns);
        let device_error = stream.device_error();
        disarm();
        drop(stream);
        let stats = snapshot();
        let process_cpu_delta = match (process_cpu_before, process_cpu_after) {
            (Some(before), Some(after)) => Some(after.saturating_sub(before)),
            _ => None,
        };
        let thread_cpu_delta = match (thread_cpu_before, thread_cpu_after) {
            (Some(before), Some(after)) => Some(after.saturating_sub(before)),
            _ => None,
        };
        print_stats(
            &stats,
            format,
            wall_elapsed,
            process_cpu_delta,
            callback_tid,
            thread_cpu_delta,
            device_error,
        );
        if stats.callbacks == 0 {
            println!("  BLOCKED: no callbacks recorded in the armed window");
            return Err("no callbacks recorded".to_owned());
        }
        if !stats.steady_state_allocations_zero() {
            println!("  FAIL: steady-state callback allocations were not zero");
            return Err("steady-state callback allocations were not zero".to_owned());
        }
        Ok(())
    }

    #[test]
    #[ignore = "hardware CPAL callback baseline; run explicitly with --features callback-probe -- --ignored --exact probe::tests::cpal_callback_baseline_48k --nocapture"]
    fn cpal_callback_baseline_48k() {
        println!("=== ChipComposer CPAL callback baseline (48 kHz, silent timeline) ===");
        println!(
            "environment: os={} arch={} logical_cpus={:?}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::thread::available_parallelism().map(|n| n.get()).ok()
        );
        println!("kernel={:?}", read_trimmed("/proc/sys/kernel/osrelease"));
        println!("cpu_model={:?}", cpu_model());
        println!(
            "governor_cpu0={:?} platform_profile={:?}",
            read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
            read_trimmed("/sys/firmware/acpi/platform_profile")
        );
        println!("loadavg_before={:?}", read_trimmed("/proc/loadavg"));
        println!(
            "instrumentation_overhead_ns_per_callback={:.1}",
            calibrate_instrumentation_overhead_ns()
        );
        verify_silent_timeline();

        let device = "PulseAudio Sound Server";
        let duration = Duration::from_secs(5);
        let mut failures = Vec::new();

        // Explicit 48 kHz request on the PulseAudio device: record exact adapter behavior.
        let probe_timeline = Timeline::builder(Region::Ntsc)
            .build()
            .expect("empty timeline must build");
        let explicit_rate_config = AudioOutputConfig {
            device: Some(device.to_owned()),
            requested_sample_rate: Some(48_000),
            requested_buffer_frames: Some(256),
        };
        match AudioStreamHandle::start(
            &explicit_rate_config,
            Box::new(probe_timeline),
            TimelineContextFactory,
        ) {
            Ok(handle) => println!(
                "\nexplicit_requested_rate=48000 device={device:?} negotiated={:?}",
                handle.negotiated_format()
            ),
            Err(error) => {
                println!("\nexplicit_requested_rate=48000 device={device:?} result=ERR {error:?}")
            }
        }

        for buffer_hint in [128u32, 256, 512] {
            let timeline = Timeline::builder(Region::Ntsc)
                .build()
                .expect("empty timeline must build");
            let config = AudioOutputConfig {
                device: Some(device.to_owned()),
                requested_sample_rate: None,
                requested_buffer_frames: Some(buffer_hint),
            };
            if let Err(error) = run_measurement(
                "AudioStreamHandle",
                device,
                None,
                Some(buffer_hint),
                duration,
                move || {
                    AudioStreamHandle::start(&config, Box::new(timeline), TimelineContextFactory)
                },
            ) {
                failures.push(format!(
                    "AudioStreamHandle/PulseAudio/{buffer_hint}: {error}"
                ));
            }

            let timeline = Timeline::builder(Region::Ntsc)
                .build()
                .expect("empty timeline must build");
            let config = AudioOutputConfig {
                device: Some(device.to_owned()),
                requested_sample_rate: None,
                requested_buffer_frames: Some(buffer_hint),
            };
            if let Err(error) = run_measurement(
                "CpalPlaybackController",
                device,
                None,
                Some(buffer_hint),
                duration,
                move || {
                    CpalPlaybackController::start(
                        &config,
                        Box::new(timeline),
                        TimelineContextFactory,
                    )
                },
            ) {
                failures.push(format!(
                    "CpalPlaybackController/PulseAudio/{buffer_hint}: {error}"
                ));
            }
        }

        // Secondary negotiation check with an explicit 48 kHz request on the JACK ALSA device.
        let jack_device = "JACK Audio Connection Kit";
        for buffer_hint in [128u32, 256, 512] {
            let timeline = Timeline::builder(Region::Ntsc)
                .build()
                .expect("empty timeline must build");
            let config = AudioOutputConfig {
                device: Some(jack_device.to_owned()),
                requested_sample_rate: Some(48_000),
                requested_buffer_frames: Some(buffer_hint),
            };
            let result = run_measurement(
                "AudioStreamHandle",
                jack_device,
                Some(48_000),
                Some(buffer_hint),
                duration,
                move || {
                    AudioStreamHandle::start(&config, Box::new(timeline), TimelineContextFactory)
                },
            );
            match result {
                Ok(()) => {}
                Err(error) if buffer_hint < 512 => {
                    println!(
                        "  expected/recorded backend rejection for JACK buffer hint {buffer_hint}: {error}"
                    );
                }
                Err(error) => {
                    failures.push(format!("AudioStreamHandle/JACK/{buffer_hint}: {error}"))
                }
            }
        }

        println!("\nloadavg_after={:?}", read_trimmed("/proc/loadavg"));
        if failures.is_empty() {
            println!("baseline_result=PASS");
        } else {
            println!("baseline_result=FAIL failures={failures:?}");
            panic!("CPAL callback baseline failures: {failures:?}");
        }
    }
}
