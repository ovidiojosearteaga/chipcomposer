//! Test-only CPAL callback instrumentation for hardware-gated baselines.
//!
//! This module is compiled only under `cfg(all(test, feature = "callback-probe"))`.
//! The callback-side code uses only relaxed atomics, fixed-capacity histogram
//! arrays, `Instant`, and the thread-local `allocation_counter::measure` guard.
//! It performs no allocation, locking, logging, or formatting in the callback.
//! Probe statistics are process-global test-only statics. `HARDWARE_TEST_LOCK`
//! only serializes probe unit tests within this lib test binary; `tests/hardware.rs`
//! is a separate test binary/process. Ignored hardware tests (in both binaries)
//! must be run one at a time, sequentially, with `--test-threads=1`, and no
//! other audio clients or builds should run during armed measurement.
//!
//! Measured region: the closure passed to `allocation_counter::measure` contains
//! `work` plus two `Instant::now()`/elapsed reads and the allocation-counter TLS
//! guard; probe prologue/epilogue, atomic updates, histogram writes, and all
//! printing/reading happen outside the allocation measure (and off the callback
//! logical region except for the relaxed atomics/histogram writes after `work`).
//! `callback_exec` measures the application callback body plus probe
//! instrumentation; `callback_thread_cpu` comes from `/proc` for the whole CPAL
//! audio thread and therefore includes CPAL/backend internal worker work.
//! CPAL callback errors are reported for the armed window only; warm-up error
//! counters are reported separately and excluded from armed totals. The
//! controller's `DeviceErrorState` counters are cumulative across the stream;
//! both cumulative values and armed deltas are printed.
//!
//! # Environment variables for the hardware workload probe
//!
//! `CHIPCOMPOSER_PROBE_DEVICES`: comma-separated device names (default:
//! `JACK Audio Connection Kit,PulseAudio Sound Server`); token `default` selects
//! the system default output device.
//!
//! `CHIPCOMPOSER_PROBE_WORKLOADS`: comma-separated `strict`, `stress` (default
//! both). `CHIPCOMPOSER_PROBE_PATHS`: comma-separated `controller`, `stream`
//! (default both; `both` is also accepted).
//!
//! `CHIPCOMPOSER_PROBE_REPETITIONS`: positive integer (default 3).
//! `CHIPCOMPOSER_PROBE_DURATION_MS`: positive integer (default 10000).
//! `CHIPCOMPOSER_PROBE_WARMUP_MS`: integer >= 2000 (default 2000; the probe also
//! requires at least 100 callbacks during warm-up before arming).
//! `CHIPCOMPOSER_PROBE_SAMPLE_RATE`: optional positive integer Hz (default:
//! device default). `CHIPCOMPOSER_PROBE_BUFFER_FRAMES`: optional positive
//! integer buffer hint (default: device default).
//!
//! Invalid environment values fail clearly on the test thread before any stream
//! is opened; they are never parsed in a callback.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait};
use nes_engine::{
    EngineContextFactory, NullCommandSource, PlaybackCommand, PlaybackController,
    RealtimePrepareConfig, RenderingMode, Timeline, TimelineContextFactory, TransportState,
};
use nes_hardware::Region;

use crate::test_workloads;
use crate::{
    AudioOutputConfig, AudioOutputError, AudioStreamHandle, CpalPlaybackController,
    DeviceErrorCode, NegotiatedAudioFormat,
};

const STATE_OFF: u8 = 0;
const STATE_WARMUP: u8 = 1;
const STATE_ARMED: u8 = 2;

/// 1 us buckets from 0..19,999 us plus one overflow bucket at >= 20,000 us.
/// Exact min/mean/max are always recorded regardless of bucket range.
const EXEC_BUCKET_NS: u64 = 1_000;
const EXEC_BUCKETS: usize = 20_001;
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
static EXEC_OVERFLOW_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static INTERVAL_COUNT: AtomicU64 = AtomicU64::new(0);
static INTERVAL_SUM_NS: AtomicU64 = AtomicU64::new(0);
static INTERVAL_MIN_NS: AtomicU64 = AtomicU64::new(u64::MAX);
static INTERVAL_MAX_NS: AtomicU64 = AtomicU64::new(0);
static INTERVAL_OVERFLOW: AtomicU64 = AtomicU64::new(0);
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
static DEALLOC_COUNT_TOTAL: AtomicU64 = AtomicU64::new(0);
static DEALLOC_BYTES_TOTAL: AtomicU64 = AtomicU64::new(0);
static DEALLOC_NONZERO_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static DEALLOC_MAX_COUNT_PER_CALLBACK: AtomicU64 = AtomicU64::new(0);
static DEALLOC_MAX_BYTES_PER_CALLBACK: AtomicU64 = AtomicU64::new(0);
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

/// Derive deallocations from `allocation_counter::AllocationInfo`:
/// `count_current = allocations - deallocations`.
#[inline]
fn deallocations_from(alloc: &allocation_counter::AllocationInfo) -> (u64, u64) {
    let count = i128::from(alloc.count_total) - i128::from(alloc.count_current);
    let bytes = i128::from(alloc.bytes_total) - i128::from(alloc.bytes_current);
    (
        u64::try_from(count.max(0)).unwrap_or(u64::MAX),
        u64::try_from(bytes.max(0)).unwrap_or(u64::MAX),
    )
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
    let exec_bucket = ((elapsed_ns / EXEC_BUCKET_NS).min((EXEC_BUCKETS - 1) as u64)) as usize;
    EXEC_HIST[exec_bucket].fetch_add(1, Ordering::Relaxed);
    if exec_bucket == EXEC_BUCKETS - 1 {
        EXEC_OVERFLOW_CALLBACKS.fetch_add(1, Ordering::Relaxed);
    }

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
        if interval_bucket == INTERVAL_BUCKETS - 1 {
            INTERVAL_OVERFLOW.fetch_add(1, Ordering::Relaxed);
        }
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

    let allocations = alloc.count_total;
    let alloc_bytes = alloc.bytes_total;
    let (deallocations, dealloc_bytes) = deallocations_from(&alloc);
    ALLOC_COUNT_TOTAL.fetch_add(allocations, Ordering::Relaxed);
    ALLOC_BYTES_TOTAL.fetch_add(alloc_bytes, Ordering::Relaxed);
    ALLOC_MAX_COUNT_PER_CALLBACK.fetch_max(allocations, Ordering::Relaxed);
    ALLOC_MAX_BYTES_PER_CALLBACK.fetch_max(alloc_bytes, Ordering::Relaxed);
    if allocations != 0 || alloc_bytes != 0 {
        ALLOC_NONZERO_CALLBACKS.fetch_add(1, Ordering::Relaxed);
    }
    DEALLOC_COUNT_TOTAL.fetch_add(deallocations, Ordering::Relaxed);
    DEALLOC_BYTES_TOTAL.fetch_add(dealloc_bytes, Ordering::Relaxed);
    DEALLOC_MAX_COUNT_PER_CALLBACK.fetch_max(deallocations, Ordering::Relaxed);
    DEALLOC_MAX_BYTES_PER_CALLBACK.fetch_max(dealloc_bytes, Ordering::Relaxed);
    if deallocations != 0 || dealloc_bytes != 0 {
        DEALLOC_NONZERO_CALLBACKS.fetch_add(1, Ordering::Relaxed);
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
        cpal::ErrorKind::HostUnavailable => 11,
        cpal::ErrorKind::InvalidInput => 12,
        cpal::ErrorKind::ResourceExhausted => 13,
        cpal::ErrorKind::Other => 14,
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
    EXEC_OVERFLOW_CALLBACKS.store(0, Ordering::Relaxed);
    INTERVAL_COUNT.store(0, Ordering::Relaxed);
    INTERVAL_SUM_NS.store(0, Ordering::Relaxed);
    INTERVAL_MIN_NS.store(u64::MAX, Ordering::Relaxed);
    INTERVAL_MAX_NS.store(0, Ordering::Relaxed);
    INTERVAL_OVERFLOW.store(0, Ordering::Relaxed);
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
    DEALLOC_COUNT_TOTAL.store(0, Ordering::Relaxed);
    DEALLOC_BYTES_TOTAL.store(0, Ordering::Relaxed);
    DEALLOC_NONZERO_CALLBACKS.store(0, Ordering::Relaxed);
    DEALLOC_MAX_COUNT_PER_CALLBACK.store(0, Ordering::Relaxed);
    DEALLOC_MAX_BYTES_PER_CALLBACK.store(0, Ordering::Relaxed);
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
    // CPAL errors observed during warm-up are reported separately and excluded
    // from the armed-window error totals.
    reset_error_stats();
    STATE.store(STATE_ARMED, Ordering::Release);
}

#[derive(Debug, Clone, Copy, Default)]
struct ErrorCounters {
    total: u64,
    xrun: u64,
    other: u64,
    kind_code: u8,
}

fn error_counters_snapshot() -> ErrorCounters {
    ErrorCounters {
        total: CPAL_ERRORS_TOTAL.load(Ordering::Relaxed),
        xrun: CPAL_XRUN_ERRORS.load(Ordering::Relaxed),
        other: CPAL_OTHER_ERRORS.load(Ordering::Relaxed),
        kind_code: CPAL_ERROR_KIND_CODE.load(Ordering::Relaxed),
    }
}

fn disarm() {
    STATE.store(STATE_OFF, Ordering::Release);
}

fn warmup_callbacks() -> u64 {
    WARMUP_CALLBACKS.load(Ordering::Relaxed)
}

#[derive(Clone)]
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
    pub(crate) exec_overflow_callbacks: u64,
    pub(crate) interval_count: u64,
    pub(crate) interval_min_ns: u64,
    pub(crate) interval_max_ns: u64,
    pub(crate) interval_sum_ns: u64,
    pub(crate) interval_p95_upper_ns: Option<u64>,
    pub(crate) interval_p99_upper_ns: Option<u64>,
    pub(crate) interval_overflow: u64,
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
    pub(crate) dealloc_count_total: u64,
    pub(crate) dealloc_bytes_total: u64,
    pub(crate) dealloc_nonzero_callbacks: u64,
    pub(crate) dealloc_max_count_per_callback: u64,
    pub(crate) dealloc_max_bytes_per_callback: u64,
    pub(crate) cpal_errors_total: u64,
    pub(crate) cpal_xrun_errors: u64,
    pub(crate) cpal_other_errors: u64,
    pub(crate) cpal_error_kind_code: u8,
    exec_hist: Vec<u64>,
    interval_hist: Vec<u64>,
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
        // `alloc_current_nonzero_callbacks` is a diagnostic net-current count
        // and also increments for pure deallocation; it must not be part of the
        // allocation-zero predicate. Allocation zero depends only on total /
        // nonzero maxima of allocations.
        self.callbacks > 0
            && self.alloc_count_total == 0
            && self.alloc_bytes_total == 0
            && self.alloc_nonzero_callbacks == 0
            && self.alloc_max_count_per_callback == 0
            && self.alloc_max_bytes_per_callback == 0
    }

    fn steady_state_deallocations_zero(&self) -> bool {
        self.callbacks > 0
            && self.dealloc_count_total == 0
            && self.dealloc_bytes_total == 0
            && self.dealloc_nonzero_callbacks == 0
            && self.dealloc_max_count_per_callback == 0
            && self.dealloc_max_bytes_per_callback == 0
    }

    fn steady_state_clean(&self) -> bool {
        self.steady_state_allocations_zero() && self.steady_state_deallocations_zero()
    }
}

fn percentile_upper_bound(hist: &[u64], count: u64, percent: u64, bucket_ns: u64) -> Option<u64> {
    if count == 0 {
        return None;
    }
    let target = count.saturating_mul(percent).div_ceil(100);
    let mut cumulative = 0u64;
    for (index, bucket) in hist.iter().enumerate() {
        cumulative = cumulative.saturating_add(*bucket);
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
    let exec_hist: Vec<u64> = EXEC_HIST
        .iter()
        .map(|bucket| bucket.load(Ordering::Relaxed))
        .collect();
    let interval_hist: Vec<u64> = INTERVAL_HIST
        .iter()
        .map(|bucket| bucket.load(Ordering::Relaxed))
        .collect();
    Stats {
        callbacks,
        frames_min,
        frames_max: FRAMES_MAX.load(Ordering::Relaxed),
        frames_sum: FRAMES_SUM.load(Ordering::Relaxed),
        exec_min_ns,
        exec_max_ns: EXEC_MAX_NS.load(Ordering::Relaxed),
        exec_sum_ns: EXEC_SUM_NS.load(Ordering::Relaxed),
        exec_p95_upper_ns: percentile_upper_bound(&exec_hist, callbacks, 95, EXEC_BUCKET_NS),
        exec_p99_upper_ns: percentile_upper_bound(&exec_hist, callbacks, 99, EXEC_BUCKET_NS),
        exec_over_25_pct: EXEC_OVER_25_PCT.load(Ordering::Relaxed),
        exec_over_50_pct: EXEC_OVER_50_PCT.load(Ordering::Relaxed),
        exec_over_100_pct: EXEC_OVER_100_PCT.load(Ordering::Relaxed),
        exec_overflow_callbacks: EXEC_OVERFLOW_CALLBACKS.load(Ordering::Relaxed),
        interval_count,
        interval_min_ns,
        interval_max_ns: INTERVAL_MAX_NS.load(Ordering::Relaxed),
        interval_sum_ns: INTERVAL_SUM_NS.load(Ordering::Relaxed),
        interval_p95_upper_ns: percentile_upper_bound(
            &interval_hist,
            interval_count,
            95,
            INTERVAL_BUCKET_NS,
        ),
        interval_p99_upper_ns: percentile_upper_bound(
            &interval_hist,
            interval_count,
            99,
            INTERVAL_BUCKET_NS,
        ),
        interval_overflow: INTERVAL_OVERFLOW.load(Ordering::Relaxed),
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
        dealloc_count_total: DEALLOC_COUNT_TOTAL.load(Ordering::Relaxed),
        dealloc_bytes_total: DEALLOC_BYTES_TOTAL.load(Ordering::Relaxed),
        dealloc_nonzero_callbacks: DEALLOC_NONZERO_CALLBACKS.load(Ordering::Relaxed),
        dealloc_max_count_per_callback: DEALLOC_MAX_COUNT_PER_CALLBACK.load(Ordering::Relaxed),
        dealloc_max_bytes_per_callback: DEALLOC_MAX_BYTES_PER_CALLBACK.load(Ordering::Relaxed),
        cpal_errors_total: CPAL_ERRORS_TOTAL.load(Ordering::Relaxed),
        cpal_xrun_errors: CPAL_XRUN_ERRORS.load(Ordering::Relaxed),
        cpal_other_errors: CPAL_OTHER_ERRORS.load(Ordering::Relaxed),
        cpal_error_kind_code: CPAL_ERROR_KIND_CODE.load(Ordering::Relaxed),
        exec_hist,
        interval_hist,
    }
}

fn aggregate_stats(parts: &[Stats]) -> Stats {
    let mut exec_hist = vec![0u64; EXEC_BUCKETS];
    let mut interval_hist = vec![0u64; INTERVAL_BUCKETS];
    let mut total = Stats {
        callbacks: 0,
        frames_min: u64::MAX,
        frames_max: 0,
        frames_sum: 0,
        exec_min_ns: u64::MAX,
        exec_max_ns: 0,
        exec_sum_ns: 0,
        exec_p95_upper_ns: None,
        exec_p99_upper_ns: None,
        exec_over_25_pct: 0,
        exec_over_50_pct: 0,
        exec_over_100_pct: 0,
        exec_overflow_callbacks: 0,
        interval_count: 0,
        interval_min_ns: u64::MAX,
        interval_max_ns: 0,
        interval_sum_ns: 0,
        interval_p95_upper_ns: None,
        interval_p99_upper_ns: None,
        interval_overflow: 0,
        late_interval_1_5x: 0,
        late_interval_2x: 0,
        latency_min_ns: u64::MAX,
        latency_max_ns: 0,
        latency_sum_ns: 0,
        alloc_count_total: 0,
        alloc_bytes_total: 0,
        alloc_nonzero_callbacks: 0,
        alloc_current_nonzero_callbacks: 0,
        alloc_max_count_per_callback: 0,
        alloc_max_bytes_per_callback: 0,
        dealloc_count_total: 0,
        dealloc_bytes_total: 0,
        dealloc_nonzero_callbacks: 0,
        dealloc_max_count_per_callback: 0,
        dealloc_max_bytes_per_callback: 0,
        cpal_errors_total: 0,
        cpal_xrun_errors: 0,
        cpal_other_errors: 0,
        cpal_error_kind_code: 0,
        exec_hist: Vec::new(),
        interval_hist: Vec::new(),
    };
    for part in parts {
        total.callbacks = total.callbacks.saturating_add(part.callbacks);
        if part.callbacks > 0 {
            total.frames_min = total.frames_min.min(part.frames_min);
            total.exec_min_ns = total.exec_min_ns.min(part.exec_min_ns);
            total.latency_min_ns = total.latency_min_ns.min(part.latency_min_ns);
        }
        total.frames_max = total.frames_max.max(part.frames_max);
        total.frames_sum = total.frames_sum.saturating_add(part.frames_sum);
        total.exec_max_ns = total.exec_max_ns.max(part.exec_max_ns);
        total.exec_sum_ns = total.exec_sum_ns.saturating_add(part.exec_sum_ns);
        total.exec_over_25_pct = total.exec_over_25_pct.saturating_add(part.exec_over_25_pct);
        total.exec_over_50_pct = total.exec_over_50_pct.saturating_add(part.exec_over_50_pct);
        total.exec_over_100_pct = total
            .exec_over_100_pct
            .saturating_add(part.exec_over_100_pct);
        total.exec_overflow_callbacks = total
            .exec_overflow_callbacks
            .saturating_add(part.exec_overflow_callbacks);
        total.interval_count = total.interval_count.saturating_add(part.interval_count);
        if part.interval_count > 0 {
            total.interval_min_ns = total.interval_min_ns.min(part.interval_min_ns);
        }
        total.interval_max_ns = total.interval_max_ns.max(part.interval_max_ns);
        total.interval_sum_ns = total.interval_sum_ns.saturating_add(part.interval_sum_ns);
        total.interval_overflow = total
            .interval_overflow
            .saturating_add(part.interval_overflow);
        total.late_interval_1_5x = total
            .late_interval_1_5x
            .saturating_add(part.late_interval_1_5x);
        total.late_interval_2x = total.late_interval_2x.saturating_add(part.late_interval_2x);
        total.latency_max_ns = total.latency_max_ns.max(part.latency_max_ns);
        total.latency_sum_ns = total.latency_sum_ns.saturating_add(part.latency_sum_ns);
        total.alloc_count_total = total
            .alloc_count_total
            .saturating_add(part.alloc_count_total);
        total.alloc_bytes_total = total
            .alloc_bytes_total
            .saturating_add(part.alloc_bytes_total);
        total.alloc_nonzero_callbacks = total
            .alloc_nonzero_callbacks
            .saturating_add(part.alloc_nonzero_callbacks);
        total.alloc_current_nonzero_callbacks = total
            .alloc_current_nonzero_callbacks
            .saturating_add(part.alloc_current_nonzero_callbacks);
        total.alloc_max_count_per_callback = total
            .alloc_max_count_per_callback
            .max(part.alloc_max_count_per_callback);
        total.alloc_max_bytes_per_callback = total
            .alloc_max_bytes_per_callback
            .max(part.alloc_max_bytes_per_callback);
        total.dealloc_count_total = total
            .dealloc_count_total
            .saturating_add(part.dealloc_count_total);
        total.dealloc_bytes_total = total
            .dealloc_bytes_total
            .saturating_add(part.dealloc_bytes_total);
        total.dealloc_nonzero_callbacks = total
            .dealloc_nonzero_callbacks
            .saturating_add(part.dealloc_nonzero_callbacks);
        total.dealloc_max_count_per_callback = total
            .dealloc_max_count_per_callback
            .max(part.dealloc_max_count_per_callback);
        total.dealloc_max_bytes_per_callback = total
            .dealloc_max_bytes_per_callback
            .max(part.dealloc_max_bytes_per_callback);
        total.cpal_errors_total = total
            .cpal_errors_total
            .saturating_add(part.cpal_errors_total);
        total.cpal_xrun_errors = total.cpal_xrun_errors.saturating_add(part.cpal_xrun_errors);
        total.cpal_other_errors = total
            .cpal_other_errors
            .saturating_add(part.cpal_other_errors);
        if part.cpal_error_kind_code != 0 {
            total.cpal_error_kind_code = part.cpal_error_kind_code;
        }
        for (dst, src) in exec_hist.iter_mut().zip(&part.exec_hist) {
            *dst = dst.saturating_add(*src);
        }
        for (dst, src) in interval_hist.iter_mut().zip(&part.interval_hist) {
            *dst = dst.saturating_add(*src);
        }
    }
    if total.callbacks == 0 {
        total.frames_min = 0;
        total.exec_min_ns = 0;
        total.latency_min_ns = 0;
    }
    if total.interval_count == 0 {
        total.interval_min_ns = 0;
    }
    total.exec_p95_upper_ns =
        percentile_upper_bound(&exec_hist, total.callbacks, 95, EXEC_BUCKET_NS);
    total.exec_p99_upper_ns =
        percentile_upper_bound(&exec_hist, total.callbacks, 99, EXEC_BUCKET_NS);
    total.interval_p95_upper_ns =
        percentile_upper_bound(&interval_hist, total.interval_count, 95, INTERVAL_BUCKET_NS);
    total.interval_p99_upper_ns =
        percentile_upper_bound(&interval_hist, total.interval_count, 99, INTERVAL_BUCKET_NS);
    total.exec_hist = exec_hist;
    total.interval_hist = interval_hist;
    total
}

fn format_bound_us(bound_ns: Option<u64>) -> String {
    match bound_ns {
        Some(ns) => format!("<= {:.3} us", ns as f64 / 1_000.0),
        None => "overflow-bucket".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn print_stats(
    stats: &Stats,
    format: NegotiatedAudioFormat,
    wall_elapsed: Duration,
    process_cpu_delta_ns: Option<u64>,
    callback_tid: Option<u32>,
    callback_tid_label: &str,
    callback_thread_cpu_delta_ns: Option<u64>,
    device_error: Option<DeviceErrorCode>,
    queue_overflow: Option<u32>,
    last_callback_latency_ns: Option<u64>,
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
        "  steady_state_allocations: count_total={} bytes_total={} nonzero_callbacks={} net_current_change_nonzero_callbacks_diagnostic={} max_count_per_callback={} max_bytes_per_callback={} zero={}",
        stats.alloc_count_total,
        stats.alloc_bytes_total,
        stats.alloc_nonzero_callbacks,
        stats.alloc_current_nonzero_callbacks,
        stats.alloc_max_count_per_callback,
        stats.alloc_max_bytes_per_callback,
        stats.steady_state_allocations_zero()
    );
    println!(
        "  steady_state_deallocations: count_total={} bytes_total={} nonzero_callbacks={} max_count_per_callback={} max_bytes_per_callback={} zero={}",
        stats.dealloc_count_total,
        stats.dealloc_bytes_total,
        stats.dealloc_nonzero_callbacks,
        stats.dealloc_max_count_per_callback,
        stats.dealloc_max_bytes_per_callback,
        stats.steady_state_deallocations_zero()
    );
    println!("  steady_state_clean={}", stats.steady_state_clean());
    println!(
        "  callback_exec: count={} bucket_width_us={:.3} histogram_buckets={} min_us={:.3} mean_us={:.3} p95_upper={} p99_upper={} max_us={:.3} overflow_callbacks={} over_25pct={} over_50pct={} over_100pct={}",
        callbacks,
        EXEC_BUCKET_NS as f64 / 1_000.0,
        EXEC_BUCKETS,
        min_exec_us,
        mean_exec_us,
        format_bound_us(stats.exec_p95_upper_ns),
        format_bound_us(stats.exec_p99_upper_ns),
        max_exec_us,
        stats.exec_overflow_callbacks,
        stats.exec_over_25_pct,
        stats.exec_over_50_pct,
        stats.exec_over_100_pct
    );
    println!(
        "  callback_interval: count={} min_us={:.3} mean_us={:.3} p95_upper={} p99_upper={} max_us={:.3} overflow={} late_1.5x={} late_2x={}",
        stats.interval_count,
        min_interval_us,
        mean_interval_us,
        format_bound_us(stats.interval_p95_upper_ns),
        format_bound_us(stats.interval_p99_upper_ns),
        max_interval_us,
        stats.interval_overflow,
        stats.late_interval_1_5x,
        stats.late_interval_2x
    );
    println!(
        "  cpal_callback_to_playback_latency: min_us={:.3} mean_us={:.3} max_us={:.3} last_us={:?}",
        min_latency_us,
        mean_latency_us,
        max_latency_us,
        last_callback_latency_ns.map(|ns| ns as f64 / 1_000.0)
    );
    println!(
        "  cpal_errors: total={} xrun={} other={} last_kind_code={} device_error={:?}",
        stats.cpal_errors_total,
        stats.cpal_xrun_errors,
        stats.cpal_other_errors,
        stats.cpal_error_kind_code,
        device_error
    );
    println!("  queue_overflow: {queue_overflow:?}");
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
        "  cpu: wall_ms={:.3} process_cpu_ms={:?} process_cpu_load_pct_of_one_core={:?} {callback_tid_label}={:?} callback_thread_cpu_ms={:?} callback_thread_load_pct_of_one_core={:?} callback_thread_cpu_us_per_callback={:?}",
        wall_elapsed.as_secs_f64() * 1_000.0,
        process_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
        process_load,
        callback_tid,
        callback_thread_cpu_delta_ns.map(|ns| ns as f64 / 1_000_000.0),
        thread_load,
        thread_per_callback_us
    );
    println!(
        "  measurement_boundary: callback_exec_histogram=application_callback_body_plus_probe_instrumentation; callback_thread_cpu=/proc schedstat for whole CPAL audio thread (includes CPAL/backend internal work); probe_allocations_not_included_in_callback_exec"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    static HARDWARE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    trait ProbedStream {
        fn negotiated_format(&self) -> NegotiatedAudioFormat;
        fn device_error(&self) -> Option<DeviceErrorCode>;
        fn xrun_count(&self) -> u64;
        fn callback_error_count(&self) -> u64;
        fn queue_overflow_count(&self) -> Option<u32>;
        fn last_callback_latency_ns(&self) -> Option<u64>;
        fn position_cycle(&self) -> Option<u64>;
    }

    impl ProbedStream for AudioStreamHandle {
        fn negotiated_format(&self) -> NegotiatedAudioFormat {
            AudioStreamHandle::negotiated_format(self)
        }

        fn device_error(&self) -> Option<DeviceErrorCode> {
            AudioStreamHandle::device_error(self)
        }

        fn xrun_count(&self) -> u64 {
            AudioStreamHandle::xrun_count(self)
        }

        fn callback_error_count(&self) -> u64 {
            AudioStreamHandle::callback_error_count(self)
        }

        fn queue_overflow_count(&self) -> Option<u32> {
            None
        }

        fn last_callback_latency_ns(&self) -> Option<u64> {
            AudioStreamHandle::last_callback_latency_ns(self)
        }

        fn position_cycle(&self) -> Option<u64> {
            None
        }
    }

    impl ProbedStream for CpalPlaybackController {
        fn negotiated_format(&self) -> NegotiatedAudioFormat {
            CpalPlaybackController::negotiated_format(self)
        }

        fn device_error(&self) -> Option<DeviceErrorCode> {
            CpalPlaybackController::device_error(self)
        }

        fn xrun_count(&self) -> u64 {
            CpalPlaybackController::xrun_count(self)
        }

        fn callback_error_count(&self) -> u64 {
            CpalPlaybackController::callback_error_count(self)
        }

        fn queue_overflow_count(&self) -> Option<u32> {
            Some(CpalPlaybackController::queue_overflow_count(self))
        }

        fn last_callback_latency_ns(&self) -> Option<u64> {
            CpalPlaybackController::last_callback_latency_ns(self)
        }

        fn position_cycle(&self) -> Option<u64> {
            Some(self.latest_state().position_cycle)
        }
    }

    enum ProbeStream {
        Controller(Box<CpalPlaybackController>),
        Handle(Box<AudioStreamHandle>),
    }

    impl ProbedStream for ProbeStream {
        fn negotiated_format(&self) -> NegotiatedAudioFormat {
            match self {
                Self::Controller(stream) => stream.negotiated_format(),
                Self::Handle(stream) => stream.negotiated_format(),
            }
        }

        fn device_error(&self) -> Option<DeviceErrorCode> {
            match self {
                Self::Controller(stream) => stream.device_error(),
                Self::Handle(stream) => stream.device_error(),
            }
        }

        fn xrun_count(&self) -> u64 {
            match self {
                Self::Controller(stream) => stream.xrun_count(),
                Self::Handle(stream) => stream.xrun_count(),
            }
        }

        fn callback_error_count(&self) -> u64 {
            match self {
                Self::Controller(stream) => stream.callback_error_count(),
                Self::Handle(stream) => stream.callback_error_count(),
            }
        }

        fn queue_overflow_count(&self) -> Option<u32> {
            match self {
                Self::Controller(stream) => {
                    Some(CpalPlaybackController::queue_overflow_count(stream))
                }
                Self::Handle(stream) => AudioStreamHandle::queue_overflow_count(stream),
            }
        }

        fn last_callback_latency_ns(&self) -> Option<u64> {
            match self {
                Self::Controller(stream) => stream.last_callback_latency_ns(),
                Self::Handle(stream) => stream.last_callback_latency_ns(),
            }
        }

        fn position_cycle(&self) -> Option<u64> {
            match self {
                Self::Controller(stream) => Some(stream.latest_state().position_cycle),
                Self::Handle(stream) => stream.position_cycle(),
            }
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

    fn rustc_version() -> Option<String> {
        std::process::Command::new("rustc")
            .arg("--version")
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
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

    fn verify_triangle_reset_baseline() {
        // C2-D3 approved deterministic triangle reset: phase 0, held DAC
        // output `TRIANGLE_SEQUENCE[0] = 15`, mixed as 8073 (not silence).
        let expected_sample: i16 = 8_073;
        let expected_nonzero: u64 = 48_000;
        let expected_sha256 = "54b15f9d758da61991b0fbc3cc828e22f2fad1f1bb04f78512f0525ff63821f4";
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
        let mut pcm = vec![0i16; 48_000];
        for block in pcm.chunks_mut(480) {
            context.process_mono_frames(block, &mut commands);
        }
        let nonzero = pcm.iter().filter(|sample| **sample != 0).count() as u64;
        assert_eq!(
            nonzero, expected_nonzero,
            "triangle reset baseline should contain exactly {expected_nonzero} nonzero samples"
        );
        assert!(
            pcm.iter().all(|sample| *sample == expected_sample),
            "triangle reset baseline should be constant {expected_sample}"
        );
        let mut bytes = Vec::with_capacity(pcm.len() * 2);
        for sample in &pcm {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let sha256 = test_workloads::sha256_hex(&bytes);
        assert_eq!(
            sha256, expected_sha256,
            "triangle reset PCM baseline hash mismatch"
        );
        println!(
            "triangle_reset_baseline_offline_48k_1s_sample={expected_sample} nonzero_samples={nonzero} pcm_sha256={sha256}"
        );
    }

    const WARMUP_MIN_CALLBACKS: u64 = 100;

    fn wait_for_warmup(warmup: Duration, timeout: Duration) -> (u64, Duration) {
        let start = Instant::now();
        loop {
            let callbacks = warmup_callbacks();
            let elapsed = start.elapsed();
            if callbacks >= WARMUP_MIN_CALLBACKS && elapsed >= warmup {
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
            if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                let comm = comm.trim();
                if comm == "cpal_alsa_out" || comm.starts_with("cpal_") {
                    found = Some(tid);
                    break;
                }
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

    struct MeasurementSpec {
        workload_name: String,
        fixture_sha256: String,
        timeline_hash: String,
        compilation_hash: String,
        path_label: String,
        device: String,
        requested_sample_rate: Option<u32>,
        requested_buffer_frames: Option<u32>,
        duration: Duration,
        warmup: Duration,
        repetition: u32,
        repetitions: u32,
    }

    struct RepMeasurement {
        negotiated: NegotiatedAudioFormat,
        stats: Stats,
        wall_elapsed: Duration,
        process_cpu_delta_ns: Option<u64>,
        callback_tid: Option<u32>,
        callback_thread_cpu_delta_ns: Option<u64>,
        device_error: Option<DeviceErrorCode>,
        xrun_count: u64,
        callback_error_count: u64,
        queue_overflow: Option<u32>,
        last_callback_latency_ns: Option<u64>,
        warmup_cpal_errors: ErrorCounters,
        xrun_cumulative: u64,
        callback_error_cumulative: u64,
        xrun_warmup_delta: u64,
        callback_error_warmup_delta: u64,
        xrun_armed_delta: u64,
        callback_error_armed_delta: u64,
        position_before: Option<u64>,
        position_after: Option<u64>,
        position_delta: Option<u64>,
    }

    enum MeasurementError {
        Configuration(String),
        Runtime(String),
    }

    fn measurement_error_text(error: &MeasurementError) -> String {
        match error {
            MeasurementError::Configuration(message) | MeasurementError::Runtime(message) => {
                message.clone()
            }
        }
    }

    fn print_measurement_header(spec: &MeasurementSpec) {
        println!(
            "\n--- workload={} path={} repetition={}/{} device={:?} requested_sample_rate={:?} requested_buffer_frames={:?} duration_ms={} warmup_ms={} fixture_sha256={} timeline_hash={} compilation_content_hash={} rendering_mode=BandLimitedBox4 loop_enabled=true prepared_by=TimelineContextFactory ---",
            spec.workload_name,
            spec.path_label,
            spec.repetition,
            spec.repetitions,
            spec.device,
            spec.requested_sample_rate,
            spec.requested_buffer_frames,
            spec.duration.as_millis(),
            spec.warmup.as_millis(),
            spec.fixture_sha256,
            spec.timeline_hash,
            spec.compilation_hash,
        );
    }

    fn print_measurement(measurement: &RepMeasurement) {
        print_stats(
            &measurement.stats,
            measurement.negotiated,
            measurement.wall_elapsed,
            measurement.process_cpu_delta_ns,
            measurement.callback_tid,
            "callback_tid",
            measurement.callback_thread_cpu_delta_ns,
            measurement.device_error,
            measurement.queue_overflow,
            measurement.last_callback_latency_ns,
        );
        println!(
            "  armed_position_progress: position_before={:?} position_after={:?} position_delta={:?} (AudioStreamHandle has no public position API)",
            measurement.position_before, measurement.position_after, measurement.position_delta,
        );
        println!(
            "  probe_error_windows: warmup_cpal_errors_total={} warmup_cpal_errors_xrun={} warmup_cpal_errors_other={} warmup_cpal_error_kind_code={} armed_cpal_errors_total={} armed_cpal_errors_xrun={} armed_cpal_errors_other={}",
            measurement.warmup_cpal_errors.total,
            measurement.warmup_cpal_errors.xrun,
            measurement.warmup_cpal_errors.other,
            measurement.warmup_cpal_errors.kind_code,
            measurement.stats.cpal_errors_total,
            measurement.stats.cpal_xrun_errors,
            measurement.stats.cpal_other_errors,
        );
        println!(
            "  device_error_state: cumulative_xrun_count={} cumulative_callback_error_count={} warmup_xrun_delta={} warmup_callback_error_delta={} armed_xrun_delta={} armed_callback_error_delta={} last_device_error={:?}",
            measurement.xrun_cumulative,
            measurement.callback_error_cumulative,
            measurement.xrun_warmup_delta,
            measurement.callback_error_warmup_delta,
            measurement.xrun_armed_delta,
            measurement.callback_error_armed_delta,
            measurement.device_error,
        );
        println!(
            "  stream_checks: negotiated={:?} device_error={:?} xrun_count={} callback_error_count={} queue_overflow={:?} last_callback_latency_ns={:?}",
            measurement.negotiated,
            measurement.device_error,
            measurement.xrun_count,
            measurement.callback_error_count,
            measurement.queue_overflow,
            measurement.last_callback_latency_ns,
        );
    }

    fn measure_stream<T: ProbedStream>(
        spec: &MeasurementSpec,
        start: impl FnOnce() -> Result<T, AudioOutputError>,
    ) -> Result<RepMeasurement, MeasurementError> {
        print_measurement_header(spec);
        begin_warmup();
        let stream = match start() {
            Ok(stream) => stream,
            Err(error) => {
                disarm();
                println!("  stream_start=ERR {error:?}");
                return Err(MeasurementError::Configuration(format!(
                    "stream start failed: {error:?}"
                )));
            }
        };
        let format = stream.negotiated_format();
        assert!(
            format.sample_rate > 0 && format.channels > 0,
            "negotiated output format must report a positive rate and channel count"
        );
        let xrun_at_start = stream.xrun_count();
        let callback_errors_at_start = stream.callback_error_count();
        let (warm_callbacks, warm_elapsed) =
            wait_for_warmup(spec.warmup, spec.warmup + Duration::from_secs(5));
        println!(
            "  warmup: callbacks={} elapsed_ms={} min_callbacks={} min_warmup_ms={} (excluded)",
            warm_callbacks,
            warm_elapsed.as_millis(),
            WARMUP_MIN_CALLBACKS,
            spec.warmup.as_millis()
        );
        if warm_callbacks < WARMUP_MIN_CALLBACKS {
            let device_error = stream.device_error();
            disarm();
            drop(stream);
            if warm_callbacks == 0 {
                println!(
                    "  BLOCKED: no callbacks observed during warmup; device_error={device_error:?}"
                );
                return Err(MeasurementError::Runtime(
                    "no callbacks during warmup".to_owned(),
                ));
            }
            println!(
                "  FAIL: warmup observed only {warm_callbacks} callbacks (< {WARMUP_MIN_CALLBACKS}); device_error={device_error:?}"
            );
            return Err(MeasurementError::Runtime(format!(
                "warmup observed only {warm_callbacks} callbacks (< {WARMUP_MIN_CALLBACKS})"
            )));
        }
        let warmup_cpal_errors = error_counters_snapshot();
        let xrun_before_arm = stream.xrun_count();
        let callback_errors_before_arm = stream.callback_error_count();
        let position_before = stream.position_cycle();
        let callback_tid = find_callback_thread_tid();
        let thread_cpu_before = callback_tid.and_then(read_thread_cpu_ns);
        let process_cpu_before = read_process_cpu_ns();
        let wall_start = Instant::now();
        arm_measurement();
        std::thread::sleep(spec.duration);
        let wall_elapsed = wall_start.elapsed();
        let process_cpu_after = read_process_cpu_ns();
        let thread_cpu_after = callback_tid.and_then(read_thread_cpu_ns);
        let device_error = stream.device_error();
        let xrun_count = stream.xrun_count();
        let callback_error_count = stream.callback_error_count();
        let queue_overflow = stream.queue_overflow_count();
        let last_callback_latency_ns = stream.last_callback_latency_ns();
        let position_after = stream.position_cycle();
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
        let position_delta = match (position_before, position_after) {
            (Some(before), Some(after)) => Some(after.saturating_sub(before)),
            _ => None,
        };
        let measurement = RepMeasurement {
            negotiated: format,
            stats,
            wall_elapsed,
            process_cpu_delta_ns: process_cpu_delta,
            callback_tid,
            callback_thread_cpu_delta_ns: thread_cpu_delta,
            device_error,
            xrun_count,
            callback_error_count,
            queue_overflow,
            last_callback_latency_ns,
            warmup_cpal_errors,
            xrun_cumulative: xrun_count,
            callback_error_cumulative: callback_error_count,
            xrun_warmup_delta: xrun_before_arm.saturating_sub(xrun_at_start),
            callback_error_warmup_delta: callback_errors_before_arm
                .saturating_sub(callback_errors_at_start),
            xrun_armed_delta: xrun_count.saturating_sub(xrun_before_arm),
            callback_error_armed_delta: callback_error_count
                .saturating_sub(callback_errors_before_arm),
            position_before,
            position_after,
            position_delta,
        };
        print_measurement(&measurement);
        let mut failures = Vec::new();
        if measurement.stats.callbacks == 0 {
            println!("  BLOCKED: no callbacks recorded in the armed window");
            failures.push("no callbacks recorded".to_owned());
        }
        if !measurement.stats.steady_state_clean() {
            println!(
                "  FAIL: steady-state callback allocations or deallocations were nonzero (allocations_zero={} deallocations_zero={})",
                measurement.stats.steady_state_allocations_zero(),
                measurement.stats.steady_state_deallocations_zero()
            );
            failures.push(
                "steady-state callback allocations or deallocations were not zero".to_owned(),
            );
        }
        if measurement.warmup_cpal_errors.total > 0 {
            println!(
                "  FAIL: warm-up CPAL errors observed (total={} xrun={} other={})",
                measurement.warmup_cpal_errors.total,
                measurement.warmup_cpal_errors.xrun,
                measurement.warmup_cpal_errors.other
            );
            failures.push(format!(
                "warm-up CPAL errors observed (total={})",
                measurement.warmup_cpal_errors.total
            ));
        }
        if measurement.stats.cpal_errors_total > 0
            || measurement.stats.cpal_xrun_errors > 0
            || measurement.stats.cpal_other_errors > 0
        {
            println!(
                "  FAIL: armed CPAL errors observed (total={} xrun={} other={})",
                measurement.stats.cpal_errors_total,
                measurement.stats.cpal_xrun_errors,
                measurement.stats.cpal_other_errors
            );
            failures.push(format!(
                "armed CPAL errors observed (total={} xrun={} other={})",
                measurement.stats.cpal_errors_total,
                measurement.stats.cpal_xrun_errors,
                measurement.stats.cpal_other_errors
            ));
        }
        if measurement.xrun_armed_delta > 0 || measurement.callback_error_armed_delta > 0 {
            println!(
                "  FAIL: armed device-error-state delta observed (xrun_delta={} callback_error_delta={})",
                measurement.xrun_armed_delta, measurement.callback_error_armed_delta
            );
            failures.push(format!(
                "armed device-error-state delta observed (xrun_delta={} callback_error_delta={})",
                measurement.xrun_armed_delta, measurement.callback_error_armed_delta
            ));
        }
        if let Some(device_error) = measurement.device_error {
            println!("  FAIL: device_error is set: {device_error:?}");
            failures.push(format!("device_error is set: {device_error:?}"));
        }
        if measurement.queue_overflow.unwrap_or(0) > 0 {
            println!(
                "  FAIL: queue overflow observed: {:?}",
                measurement.queue_overflow
            );
            failures.push(format!(
                "queue overflow observed: {:?}",
                measurement.queue_overflow
            ));
        }
        if measurement.last_callback_latency_ns.is_none() {
            println!("  FAIL: no CPAL callback latency/timestamp observed");
            failures.push("no CPAL callback latency/timestamp observed".to_owned());
        }
        match (measurement.position_before, measurement.position_after) {
            (Some(before), Some(after)) if after <= before => {
                println!(
                    "  FAIL: controller position did not progress during armed window (before={before} after={after})"
                );
                failures.push(format!(
                    "controller position did not progress during armed window (before={before} after={after})"
                ));
            }
            (Some(_), None) | (None, Some(_)) => {
                println!("  FAIL: inconsistent controller position observation");
                failures.push("inconsistent controller position observation".to_owned());
            }
            _ => {}
        }
        if !failures.is_empty() {
            return Err(MeasurementError::Runtime(failures.join("; ")));
        }
        Ok(measurement)
    }

    fn print_aggregate(
        workload_name: &str,
        device: &str,
        path_label: &str,
        requested_rate: Option<u32>,
        requested_buffer: Option<u32>,
        reps: &[RepMeasurement],
    ) -> Result<(), String> {
        let Some(first) = reps.first() else {
            return Ok(());
        };
        let format = first.negotiated;
        if let Some((index, differing)) = reps
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, rep)| rep.negotiated != format)
        {
            let message = format!(
                "aggregate repetitions negotiated differing formats: first={format:?} repetition_index={index} actual={:?} (note: explicit requested rates may select mono/I16 in CPAL range order)",
                differing.negotiated
            );
            println!("  FAIL: {message}");
            return Err(message);
        }
        let copied: Vec<Stats> = reps.iter().map(|rep| rep.stats.clone()).collect();
        let aggregate = aggregate_stats(&copied);
        let wall_elapsed = Duration::from_nanos(
            reps.iter()
                .map(|rep| rep.wall_elapsed.as_nanos().min(u128::from(u64::MAX)) as u64)
                .sum(),
        );
        let process_cpu_delta_ns = if reps.iter().all(|rep| rep.process_cpu_delta_ns.is_some()) {
            Some(
                reps.iter()
                    .filter_map(|rep| rep.process_cpu_delta_ns)
                    .sum::<u64>(),
            )
        } else {
            None
        };
        let thread_cpu_delta_ns = if reps
            .iter()
            .all(|rep| rep.callback_thread_cpu_delta_ns.is_some())
        {
            Some(
                reps.iter()
                    .filter_map(|rep| rep.callback_thread_cpu_delta_ns)
                    .sum::<u64>(),
            )
        } else {
            None
        };
        let last_device_error = reps.last().and_then(|rep| rep.device_error);
        let queue_overflow = if reps.iter().all(|rep| rep.queue_overflow.is_some()) {
            Some(
                reps.iter()
                    .filter_map(|rep| rep.queue_overflow)
                    .fold(0u32, |acc, value| acc.saturating_add(value)),
            )
        } else {
            None
        };
        let last_latency = reps.last().and_then(|rep| rep.last_callback_latency_ns);
        println!(
            "\n--- aggregate workload={workload_name} path={path_label} device={device:?} requested_sample_rate={requested_rate:?} requested_buffer_frames={requested_buffer:?} repetitions={} ---",
            reps.len()
        );
        print_stats(
            &aggregate,
            format,
            wall_elapsed,
            process_cpu_delta_ns,
            reps.first().and_then(|rep| rep.callback_tid),
            "callback_tid_first_repetition_representative",
            thread_cpu_delta_ns,
            last_device_error,
            queue_overflow,
            last_latency,
        );
        println!(
            "  aggregate_stream_checks: last_repetition_cumulative_xrun_count={} last_repetition_cumulative_callback_error_count={} warmup_cpal_errors_total_sum={} armed_xrun_delta_sum={} armed_callback_error_delta_sum={} callback_tid_scope=first_repetition_representative_only",
            reps.last().map(|rep| rep.xrun_count).unwrap_or(0),
            reps.last().map(|rep| rep.callback_error_count).unwrap_or(0),
            reps.iter()
                .map(|rep| rep.warmup_cpal_errors.total)
                .sum::<u64>(),
            reps.iter().map(|rep| rep.xrun_armed_delta).sum::<u64>(),
            reps.iter()
                .map(|rep| rep.callback_error_armed_delta)
                .sum::<u64>(),
        );
        Ok(())
    }

    fn print_environment(label: &str) {
        println!("=== ChipComposer CPAL {label} ===");
        let logical_cpus = std::thread::available_parallelism().map(|n| n.get()).ok();
        println!(
            "environment: os={} arch={} logical_cpus={:?} build_profile={} debug_assertions={} package={} rustc_version={:?}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            logical_cpus,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
            cfg!(debug_assertions),
            env!("CARGO_PKG_VERSION"),
            rustc_version()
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
            "observability_note: CPAL 0.18.2 reports only ALSA-plugin-boundary stream errors/Xrun; JACK/PulseAudio/ALSA internal underrun counters are not observable here; absence of CPAL errors is not proof of zero host underruns."
        );
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum PathKind {
        Controller,
        Stream,
    }

    impl PathKind {
        fn label(self) -> &'static str {
            match self {
                Self::Controller => "CpalPlaybackController",
                Self::Stream => "AudioStreamHandle",
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum WorkloadId {
        Strict,
        Stress,
    }

    impl WorkloadId {
        fn name(self) -> &'static str {
            match self {
                Self::Strict => "strict",
                Self::Stress => "stress",
            }
        }
    }

    struct ProbeConfig {
        devices: Vec<String>,
        workloads: Vec<WorkloadId>,
        paths: Vec<PathKind>,
        repetitions: u32,
        duration: Duration,
        warmup: Duration,
        sample_rate: Option<u32>,
        buffer_frames: Option<u32>,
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

    fn parse_probe_config() -> Result<ProbeConfig, String> {
        let device_tokens = parse_csv_env(
            "CHIPCOMPOSER_PROBE_DEVICES",
            &["JACK Audio Connection Kit", "PulseAudio Sound Server"],
        )?;
        let workloads_raw = parse_csv_env("CHIPCOMPOSER_PROBE_WORKLOADS", &["strict", "stress"])?;
        let mut workloads = Vec::new();
        for token in workloads_raw {
            match token.as_str() {
                "strict" => workloads.push(WorkloadId::Strict),
                "stress" => workloads.push(WorkloadId::Stress),
                "all" => {
                    workloads.push(WorkloadId::Strict);
                    workloads.push(WorkloadId::Stress);
                }
                other => {
                    return Err(format!(
                        "CHIPCOMPOSER_PROBE_WORKLOADS has unknown workload {other:?} (expected strict, stress or all)"
                    ));
                }
            }
        }
        let paths_raw = parse_csv_env("CHIPCOMPOSER_PROBE_PATHS", &["both"])?;
        let mut paths = Vec::new();
        for token in paths_raw {
            match token.as_str() {
                "controller" => paths.push(PathKind::Controller),
                "stream" => paths.push(PathKind::Stream),
                "both" => {
                    paths.push(PathKind::Controller);
                    paths.push(PathKind::Stream);
                }
                other => {
                    return Err(format!(
                        "CHIPCOMPOSER_PROBE_PATHS has unknown path {other:?} (expected controller, stream or both)"
                    ));
                }
            }
        }
        paths.dedup();
        workloads.dedup();
        let repetitions = parse_u64_env("CHIPCOMPOSER_PROBE_REPETITIONS", 3, 1, 1000)? as u32;
        let duration_ms = parse_u64_env("CHIPCOMPOSER_PROBE_DURATION_MS", 10_000, 1, 86_400_000)?;
        let warmup_ms = parse_u64_env("CHIPCOMPOSER_PROBE_WARMUP_MS", 2_000, 2_000, 3_600_000)?;
        let sample_rate = parse_optional_u32_env("CHIPCOMPOSER_PROBE_SAMPLE_RATE")?;
        let buffer_frames = parse_optional_u32_env("CHIPCOMPOSER_PROBE_BUFFER_FRAMES")?;
        Ok(ProbeConfig {
            devices: device_tokens,
            workloads,
            paths,
            repetitions,
            duration: Duration::from_millis(duration_ms),
            warmup: Duration::from_millis(warmup_ms),
            sample_rate,
            buffer_frames,
        })
    }

    fn print_probe_config(config: &ProbeConfig) {
        println!(
            "probe_config: workloads={:?} paths={:?} devices={:?} repetitions={} duration_ms={} warmup_ms={} sample_rate={:?} buffer_frames={:?}",
            config
                .workloads
                .iter()
                .map(|w| w.name())
                .collect::<Vec<_>>(),
            config.paths.iter().map(|p| p.label()).collect::<Vec<_>>(),
            config.devices,
            config.repetitions,
            config.duration.as_millis(),
            config.warmup.as_millis(),
            config.sample_rate,
            config.buffer_frames,
        );
    }

    fn print_cpal_enumeration() {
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

    fn print_supported_configs_for_device(device_label: &str) {
        let host = cpal::default_host();
        let device = if device_label == "default" {
            host.default_output_device()
        } else {
            host.output_devices()
                .ok()
                .and_then(|mut devices| devices.find(|device| device.to_string() == device_label))
        };
        let Some(device) = device else {
            println!("device_configs: device={device_label:?} not found in enumeration");
            return;
        };
        match device.default_output_config() {
            Ok(config) => println!(
                "device_configs: device={device_label:?} default_sample_rate={} channels={} sample_format={:?}",
                config.sample_rate(),
                config.channels(),
                config.sample_format()
            ),
            Err(error) => println!(
                "device_configs: device={device_label:?} default_output_config=ERR {error:?}"
            ),
        }
        match device.supported_output_configs() {
            Ok(ranges) => {
                let mut count = 0usize;
                // format -> (min_rate, max_rate, min_channels, max_channels, count)
                let mut by_format =
                    std::collections::BTreeMap::<String, (u32, u32, u16, u16, usize)>::new();
                for range in ranges {
                    count += 1;
                    let entry = by_format
                        .entry(format!("{:?}", range.sample_format()))
                        .or_insert((
                            range.min_sample_rate(),
                            range.max_sample_rate(),
                            range.channels(),
                            range.channels(),
                            0,
                        ));
                    entry.0 = entry.0.min(range.min_sample_rate());
                    entry.1 = entry.1.max(range.max_sample_rate());
                    entry.2 = entry.2.min(range.channels());
                    entry.3 = entry.3.max(range.channels());
                    entry.4 += 1;
                }
                for (format, (min_rate, max_rate, min_channels, max_channels, ranges_count)) in
                    by_format
                {
                    println!(
                        "  supported_format_summary: format={format} range_count={ranges_count} channels={min_channels}..={max_channels} rates={min_rate}..={max_rate}"
                    );
                }
                println!("device_configs: device={device_label:?} supported_range_count={count}");
            }
            Err(error) => println!(
                "device_configs: device={device_label:?} supported_output_configs=ERR {error:?}"
            ),
        }
    }

    fn start_probe_stream(
        path: PathKind,
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
    ) -> Result<ProbeStream, AudioOutputError> {
        match path {
            PathKind::Controller => {
                CpalPlaybackController::start(config, timeline, TimelineContextFactory)
                    .map(|stream| ProbeStream::Controller(Box::new(stream)))
            }
            PathKind::Stream => AudioStreamHandle::start(config, timeline, TimelineContextFactory)
                .map(|stream| ProbeStream::Handle(Box::new(stream))),
        }
    }

    /// Historical legacy helper retained for the empty-timeline baseline.
    fn run_measurement<T: ProbedStream>(
        label: &str,
        device: &str,
        requested_rate: Option<u32>,
        requested_buffer: Option<u32>,
        duration: Duration,
        start: impl FnOnce() -> Result<T, AudioOutputError>,
    ) -> Result<(), String> {
        let spec = MeasurementSpec {
            workload_name: "empty-triangle-reset".to_owned(),
            fixture_sha256: String::new(),
            timeline_hash: String::new(),
            compilation_hash: String::new(),
            path_label: label.to_owned(),
            device: device.to_owned(),
            requested_sample_rate: requested_rate,
            requested_buffer_frames: requested_buffer,
            duration,
            warmup: Duration::from_millis(2_000),
            repetition: 1,
            repetitions: 1,
        };
        match measure_stream(&spec, start) {
            Ok(_) => Ok(()),
            Err(error) => Err(measurement_error_text(&error)),
        }
    }

    #[test]
    fn triangle_reset_baseline_matches_approved_c2_reference() {
        verify_triangle_reset_baseline();
    }

    #[test]
    #[ignore = "hardware CPAL callback baseline; run explicitly with --features callback-probe -- --ignored --exact probe::tests::cpal_callback_baseline_48k --nocapture"]
    fn cpal_callback_baseline_48k() {
        let _hardware_guard = HARDWARE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        print_environment(
            "historical empty/triangle-reset diagnostic baseline (NOT representative C4 five-channel evidence)",
        );
        println!(
            "scope_note: historical empty-timeline/triangle-reset diagnostic baseline only; NOT representative C4 five-channel evidence; NOT representative_workload_result."
        );
        println!(
            "instrumentation_overhead_ns_per_callback={:.1}",
            calibrate_instrumentation_overhead_ns()
        );
        verify_triangle_reset_baseline();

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

    #[test]
    #[ignore = "hardware-gated representative workload baseline; run explicitly: cargo test --release -p nes-audio-output --features callback-probe -- --ignored --exact probe::tests::cpal_representative_workload_baseline --nocapture"]
    fn cpal_representative_workload_baseline() {
        let _hardware_guard = HARDWARE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let config = match parse_probe_config() {
            Ok(config) => config,
            Err(error) => panic!("invalid probe configuration: {error}"),
        };
        print_environment("representative workload baseline");
        print_probe_config(&config);
        println!(
            "instrumentation_overhead_ns_per_callback={:.1}",
            calibrate_instrumentation_overhead_ns()
        );

        // Verify fixture hashes and compiled production identities on the test thread.
        let strict_sha = test_workloads::sha256_hex(test_workloads::STRICT_PROJECT_JSON.as_bytes());
        let stress_sha = test_workloads::sha256_hex(test_workloads::STRESS_PROJECT_JSON.as_bytes());
        assert_eq!(
            strict_sha,
            test_workloads::STRICT_PROJECT_SHA256,
            "strict fixture SHA-256 mismatch"
        );
        assert_eq!(
            stress_sha,
            test_workloads::STRESS_PROJECT_SHA256,
            "stress fixture SHA-256 mismatch"
        );
        let strict = test_workloads::strict_compiled();
        let stress = test_workloads::stress_compiled();
        assert_eq!(
            strict.timeline().content_hash(),
            test_workloads::STRICT_TIMELINE_HASH,
            "strict compiled timeline hash mismatch"
        );
        assert_eq!(
            stress.timeline().content_hash(),
            test_workloads::STRESS_TIMELINE_HASH,
            "stress compiled timeline hash mismatch"
        );
        println!(
            "workload strict: fixture_sha256={} timeline_hash={} compilation_content_hash={} operations={} loop_range={:?}",
            strict_sha,
            test_workloads::hex(&strict.timeline().content_hash()),
            test_workloads::hex(&strict.identity().content_hash),
            strict.timeline().operations().len(),
            strict.loop_range(),
        );
        println!(
            "workload stress: fixture_sha256={} timeline_hash={} compilation_content_hash={} operations={} loop_range={:?}",
            stress_sha,
            test_workloads::hex(&stress.timeline().content_hash()),
            test_workloads::hex(&stress.identity().content_hash),
            stress.timeline().operations().len(),
            stress.loop_range(),
        );

        print_cpal_enumeration();

        let mut measured_repetitions = 0usize;
        let mut config_failures: Vec<String> = Vec::new();
        let mut runtime_failures: Vec<String> = Vec::new();

        for workload in &config.workloads {
            let (workload_name, compiled, fixture_sha, timeline_hash, compilation_hash) =
                match workload {
                    WorkloadId::Strict => (
                        "strict",
                        &strict,
                        strict_sha.clone(),
                        test_workloads::hex(&strict.timeline().content_hash()),
                        test_workloads::hex(&strict.identity().content_hash),
                    ),
                    WorkloadId::Stress => (
                        "stress",
                        &stress,
                        stress_sha.clone(),
                        test_workloads::hex(&stress.timeline().content_hash()),
                        test_workloads::hex(&stress.identity().content_hash),
                    ),
                };
            for device_label in &config.devices {
                print_supported_configs_for_device(device_label);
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
                    let mut reps = Vec::new();
                    for repetition in 1..=config.repetitions {
                        let spec = MeasurementSpec {
                            workload_name: workload_name.to_owned(),
                            fixture_sha256: fixture_sha.clone(),
                            timeline_hash: timeline_hash.clone(),
                            compilation_hash: compilation_hash.clone(),
                            path_label: path.label().to_owned(),
                            device: device_label.clone(),
                            requested_sample_rate: config.sample_rate,
                            requested_buffer_frames: config.buffer_frames,
                            duration: config.duration,
                            warmup: config.warmup,
                            repetition,
                            repetitions: config.repetitions,
                        };
                        let timeline = Box::new(compiled.timeline().clone());
                        let audio_config_for_rep = audio_config.clone();
                        let path_for_rep = *path;
                        let outcome = measure_stream(&spec, move || {
                            start_probe_stream(path_for_rep, &audio_config_for_rep, timeline)
                        });
                        match outcome {
                            Ok(rep) => {
                                measured_repetitions += 1;
                                reps.push(rep);
                            }
                            Err(MeasurementError::Configuration(message)) => {
                                println!(
                                    "configuration_failure: workload={workload_name} path={} device={device_label:?} repetition={repetition}: {message}",
                                    path.label()
                                );
                                config_failures.push(format!(
                                    "{workload_name}/{}/{device_label}/{repetition}: {message}",
                                    path.label(),
                                ));
                            }
                            Err(MeasurementError::Runtime(message)) => {
                                println!(
                                    "measurement_failure: workload={workload_name} path={} device={device_label:?} repetition={repetition}: {message}",
                                    path.label()
                                );
                                runtime_failures.push(format!(
                                    "{workload_name}/{}/{device_label}/{repetition}: {message}",
                                    path.label(),
                                ));
                            }
                        }
                    }
                    if !reps.is_empty()
                        && let Err(message) = print_aggregate(
                            workload_name,
                            device_label,
                            path.label(),
                            config.sample_rate,
                            config.buffer_frames,
                            &reps,
                        )
                    {
                        runtime_failures.push(format!(
                            "{workload_name}/{}/{device_label}: {message}",
                            path.label()
                        ));
                    }
                }
            }
        }

        println!("\nloadavg_after={:?}", read_trimmed("/proc/loadavg"));
        println!(
            "measurement_summary: measured_repetitions={measured_repetitions} configuration_failures={} measurement_failures={}",
            config_failures.len(),
            runtime_failures.len()
        );
        if !config_failures.is_empty() {
            println!("configuration_failures={config_failures:?}");
        }
        if !runtime_failures.is_empty() {
            println!("measurement_failures={runtime_failures:?}");
        }
        if measured_repetitions == 0 || !config_failures.is_empty() || !runtime_failures.is_empty()
        {
            println!(
                "representative_workload_result=FAIL measured_repetitions={measured_repetitions} configuration_failures={} measurement_failures={}",
                config_failures.len(),
                runtime_failures.len()
            );
            panic!(
                "representative workload probe failures: measured_repetitions={measured_repetitions} configuration_failures={config_failures:?} measurement_failures={runtime_failures:?}"
            );
        }
        println!("representative_workload_result=PASS");
    }

    #[test]
    #[ignore = "host-dependent CPAL lifecycle/recovery and invalid-config test; run explicitly: cargo test --release -p nes-audio-output --features callback-probe -- --ignored --exact probe::tests::cpal_driver_lifecycle_recovery_and_invalid_config --nocapture"]
    fn cpal_driver_lifecycle_recovery_and_invalid_config() {
        let _hardware_guard = HARDWARE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        print_environment("host-dependent lifecycle/recovery");
        println!(
            "scope: deterministic engine recovery policy is covered by normal tests; this ignored test exercises the real device adapter start/recover_device/resume and typed invalid-config failures. It does not perform or claim a physical device unplug/loss."
        );
        let strict = test_workloads::strict_compiled();
        let strict_sha = test_workloads::sha256_hex(test_workloads::STRICT_PROJECT_JSON.as_bytes());
        assert_eq!(strict_sha, test_workloads::STRICT_PROJECT_SHA256);
        assert_eq!(
            strict.timeline().content_hash(),
            test_workloads::STRICT_TIMELINE_HASH
        );
        let device_label = env_string("CHIPCOMPOSER_PROBE_DEVICES")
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
            "lifecycle_config: device={device_label:?} requested_sample_rate={:?} requested_buffer_frames={:?}",
            config.requested_sample_rate, config.requested_buffer_frames
        );
        let controller = CpalPlaybackController::start(
            &config,
            Box::new(strict.timeline().clone()),
            TimelineContextFactory,
        )
        .expect("start controller on real device");
        println!(
            "lifecycle_started: negotiated={:?} latency_ns={:?}",
            controller.negotiated_format(),
            controller.last_callback_latency_ns()
        );
        let mut start_position = 0u64;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            let state = controller.latest_state();
            start_position = state.position_cycle;
            if start_position > 0 {
                break;
            }
        }
        let state_before = controller.latest_state();
        println!("lifecycle_before_recover: state={state_before:?}");
        assert_eq!(state_before.transport, TransportState::Playing);
        assert!(
            start_position > 0,
            "no callbacks observed before recovery; cannot verify position preservation"
        );
        let last_position = controller.latest_state().position_cycle;
        controller
            .recover_device(
                &config,
                Box::new(strict.timeline().clone()),
                TimelineContextFactory,
            )
            .expect("recover_device on same device");
        let mut recovered_state = controller.latest_state();
        for _ in 0..80 {
            recovered_state = controller.latest_state();
            if recovered_state.transport == TransportState::Paused
                && recovered_state.position_cycle >= last_position
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let recovery_position_delta = recovered_state.position_cycle.saturating_sub(last_position);
        println!(
            "lifecycle_after_recover: state={recovered_state:?} last_position={last_position} recovered_position={} recovery_position_delta={recovery_position_delta} (Seek ResetVoices + Pause; recovered position may advance past the earlier snapshot until the old stream stops)",
            recovered_state.position_cycle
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
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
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

        // Host-dependent invalid configuration: record the typed error (never panic in adapter).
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
                        "invalid_config[{index}] requested_rate={:?} requested_buffer={:?} -> host accepted config (recorded, not claimed as rejected); negotiated={:?}",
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
        println!("lifecycle_result=PASS (host-dependent; no physical unplug claimed)");
    }
}
