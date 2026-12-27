# M2 Criterion 4 — Real-Time Audio Performance and Reliability Evidence

- **Date:** 2026-12-26
- **Scope:** M2 Criterion 4 only (`Steady-state callback allocation guard reports
  zero; initial latency/CPU/xrun baseline approved`).
- **Preserved work:** M1 remains accepted/closed; M2 Criteria 1, 2, and 3
  evidence and status are untouched; M3 remains its recorded implementation
  status. No APU behavior, reference fixture, PCM parity, comparison tolerance,
  GUI, MIDI, or unrelated functionality was changed. Criterion 5 remains
  separate and is not addressed or accepted here.
- **Raw evidence:** [`verification/m2-c4/`](../../verification/m2-c4/README.md)
  (environment/topology captures, raw logs, hashes, reproduction commands).
- **Independent QA verdict:** **PASS** in
  [`milestone-2-criterion-4-independent-qa.md`](milestone-2-criterion-4-independent-qa.md)
  (technical criteria met; owner baseline approval subsequently recorded in
  `milestone-2-owner-decisions.md` §6).
- **Current Criterion 4 status:** **PASS** (technical evidence reproduced by
  independent QA PASS; owner approved the measured baseline and fixture scope
  on 2026-12-26; see §12).

## 1. Files changed and purpose

| Path | Purpose |
|---|---|
| `crates/nes-engine/src/context.rs` | `SliceDmcMemory` represents empty DMC memory as `None` (no `Arc::from([])` allocation on `Stop`/reset); bounded callback `Seek` state machine with fixed cycle/operation budgets; exact-cycle pending replay application; pending-seek private checkpoint state; direct/offline seek remains synchronous. |
| `crates/nes-audio-output/src/lib.rs` | Requested-rate negotiation skips adapter-unsupported sample formats; `DeviceErrorState::clear_last_error` on recovery; documented `AudioStreamHandle::submit` overflow behavior; declared test-only modules. |
| `crates/nes-audio-output/src/controller.rs` | Recovery pre-applies initial `Play`/`Seek+Pause` commands off-RT with a bounded seed guard; monotonic cancelled-generation watermark with acquire/release handoff; callback event-drop counter surfaced as `QueueOverflow`; serialized control-plane `ControlPlane` and atomic recovery/fail-closed lifecycle. |
| `crates/nes-audio-output/src/probe.rs` | Test-only `callback-probe` instrumentation: allocation and derived-deallocation tracking, fixed atomic histograms, armed/warm-up error separation, representative/stress workload hardware protocol, fail-on-dirty-run checks, lifecycle/invalid-config test. |
| `crates/nes-audio-output/src/test_alloc.rs` | Test-only allocation + deallocation assertion helper and TLS warm-up. |
| `crates/nes-audio-output/src/test_workloads.rs` | Test-only production-compiler workload helpers for strict/stress fixtures, hashes, SHA-256 utility. |
| `crates/nes-audio-output/src/controller_c4_tests.rs` | C4 callback-path allocation/deallocation, queue saturation, replacement/retirement/cancellation, recovery/fail-closed, event-drop, seed-guard tests. |
| `crates/nes-audio-output/tests/output.rs` | Strengthened format conversion allocation/deallocation coverage across i16/u16/f32, channels, and chunk sizes. |
| `crates/nes-audio-output/tests/c4_seek.rs` | Large bounded-seek tests for both policies, loops, `SetLoop` mid-pending, paused/panic ordering, checkpoint restore, dense operation budget, small-seek/offline compatibility. |
| `crates/nes-audio-output/tests/c4_workloads.rs` | Fixture/compiled-identity pins, five-channel/DMC/effect/reuse/loop coverage assertions, stress derivation equality, public `DeviceFormatConverter` allocation guard. |
| `crates/nes-audio-output/tests/common/mod.rs` | Shared integration-test compile/profile/assets/hash helpers. |
| `crates/nes-audio-output/tests/fixtures/c4/stress_project.json` + `README.md` | Deterministic stress fixture derived from the unchanged strict fixture, with documented transform and hashes. |
| `crates/nes-audio-output/tests/hardware.rs` | Ignored host-dependent uninstrumented public-API workload baseline and lifecycle/recovery/invalid-config tests. |

No new dependencies, unsafe code, public API shape changes, or changes to
`Cargo.toml`/`Cargo.lock`, M1/M3/GUI/MIDI/APU code, or existing fixtures.

## 2. Callback safety review and corrections

The real-time callback path was inspected end-to-end:

- `build_stream`/`build_controller_stream_typed` callback closures:
  latency timestamp arithmetic and relaxed atomics only; no formatting,
  logging, allocation, or locking.
- `DeviceFormatConverter::render_into_with_commands`:
  preallocated scratch + bounded chunking for arbitrary host slice sizes; no
  allocation, locks, or logging.
- `ControllerShared::process`: bounded `rtrb` replacement/retirement/event
  rings and atomics; deferred retirement preserves ownership on a full
  retirement ring; replaced/cancelled contexts are not dropped in the callback;
  event-ring full drop is counted (`callback_event_drops`) and surfaced as
  `QueueOverflow`.
- CPAL error callback: atomic `DeviceErrorState::record` only (CPAL's own error
  value/Cow drops happen inside the CPAL call boundary; no adapter allocation).
- `TimelineContext::process_mono_frames`: command drain capped at
  `COMMAND_BUDGET = 16`; rendering bounded by requested frames plus scheduled
  operations in those frames; `Play`/`Pause`/`Stop`/`SetLoop`/`PanicSilence`
  bounded; `apply_operation` clone is a stack enum.

Corrections implemented:

1. **No-DMC Stop/reset allocation:** `TimelineContext::make_apu` previously
   called `SliceDmcMemory::empty()` which constructed `Arc::from([])` on every
   `Stop`/reset for timelines without DMC. `SliceDmcMemory` now holds
   `Option<Arc<[u8]>>` (`None` for empty), so no allocation or deallocation
   occurs.
2. **Unbounded callback `Seek`:** both `ResetVoices` (`advance_to(abs cycle)`
   from 0) and `ReplayFromStart` (replay operations from start) could perform
   target/timeline-proportional work in the callback. `TimelineContext` now
   creates a stack-only `PendingSeek` state and progresses it with fixed
   `SEEK_CYCLE_BUDGET = 262_144` cycles and `SEEK_OPERATION_BUDGET = 512`
   operations per callback, emitting silence while pending and converging
   exactly to direct `seek_with_policy` for both policies (including loops,
   `SetLoop` mid-pending via exact-cycle `apply_operation_at`, paused/panic,
   latest-seek replacement, `Stop` cancellation, and checkpoint restore).
   Small seeks complete synchronously; direct/offline seek remains synchronous.
3. **Recovery seek off-RT:** `CpalPlaybackController::start` and
   `recover_device` seed initial transport commands (`Play` or
   `Seek(ResetVoices)+Pause`) on the prepared context off-RT with a bounded
   iteration guard and typed failure; the new callback ring starts empty.
4. **Cancelled-generation overwrite:** replaced single-generation equality with
   a monotonic `cancelled_through` watermark (`fetch_max` AcqRel, callback
   `Acquire`), so an earlier cancellation cannot be lost when a later
   cancellation arrives.
5. **Silent callback event loss:** callback event-ring overflow now increments a
   shared atomic drop counter; control drains it into `QueueOverflow`; capacity
   policy is documented (bounded 64-event ring, latest identity remains in
   `latest_state()`).
6. **Recovery lifecycle/ownership:** all control methods serialize on one
   `ControlPlane` mutex (callback never takes it). Recovery stops/drops the old
   stream first, reads the final acknowledged position, reclaims old
   retirements/events, preserves old callback events into control storage,
   cancels/clears pending queued replacements, prepares/seeds the new stream
   off-RT, swaps all fields atomically, then plays. Open/play failure or a
   poisoned control mutex fails closed with typed behavior and no stale usable
   ring; retry recovery remains possible.
7. **Requested-rate negotiation:** explicit requested rates skip ranges whose
   sample format the adapter cannot convert (`I16`/`U16`/`F32`), avoiding a
   selected-unsupported-format `UnsupportedSampleFormat` failure; range order
   is preserved and actual negotiated format is always reported.

## 3. Allocation/deallocation instrumentation methodology

- `allocation-counter` 0.8.1 is a test-only dev-dependency. `measure` reports
  `count_total` and signed `count_current = allocations - deallocations`;
  derived deallocations = `count_total - count_current` (and bytes analogously),
  so both fresh allocations and pure deallocations are detected. TLS is warmed
  outside measured closures; closures contain only callback work and
  preallocated buffers.
- The ignored `callback-probe` hardware probe compiles only under
  `#[cfg(all(test, feature = "callback-probe"))]`; the callback uses only
  relaxed atomics, fixed-capacity histograms, `Instant`, and the allocation
  guard. Printing, file reads, snapshotting, and vector allocation are on the
  test thread. Per-callback allocations/deallocations, bytes, max per callback,
  nonzero callbacks, and combined `steady_state_clean` are recorded and
  required true for PASS.
- Probe calibration overhead on the test thread was about 2.48–2.51 µs per
  callback. The measured callback execution region includes the work plus two
  `Instant` reads and the allocation guard; probe histogram/atomic updates and
  CPAL worker I/O are outside the execution region but inside callback
  thread time. Callback-thread CPU from `/proc/self/task/<tid>/schedstat`
  includes CPAL/backend work; process CPU sums all threads. Percentages are of
  one logical CPU core.
- Deterministic automated regression tests run without a device and cover
  normal playback, loop/silence, variable host block partitions, sample
  formats/channels, command drain including queue saturation, small seek,
  replacement/retirement saturation and cancellation, no-DMC Stop, and both
  workloads through `TimelineContext`/`DeviceFormatConverter`/controller
  callback path. All assert zero allocations and zero deallocations.
- Uninstrumented public-API confirmation (`tests/hardware.rs`, no
  `callback-probe` feature) runs the same compiled workloads/configs with
  2 s warm-up + 10 s measurement and confirms negotiated format, latency,
  xrun/error counts, controller position progress, and CPU.

## 4. Representative workloads and hashes

Both workloads are compiled through the production `compile_song` +
`EffectExecutionRegistry::with_provisional_builtins()` + test driver profile
(assets bytes in `tests/common/mod.rs`), prepared with
`TimelineContextFactory` in `BandLimitedBox4` mode and loop enabled.

| Workload | Fixture SHA-256 | Timeline content hash | Compilation identity hash | Ops | Loop range |
|---|---|---|---|---|---|
| strict (normal) | `83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d` | `65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1` | `02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80` | 633 | `(1193181, 2416193)` |
| stress (derived) | `1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78` | `28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92` | `6fc9e9deba76dac2baaa6110682f827c7a4a9e27be99bdd49bc04cb3fdb1cd48` | 3141 | `(0, 1909090)` |

Verified in tests: all five channels enabled (`$4015` bits `0x1F`), active
pulse1/pulse2 voices, triangle, noise, DMC playback with preloaded memory,
note starts/cuts/releases, instrument/voice changes, all four effects,
pattern reuse/order transitions, and nonzero progression across loop end. The
stress fixture is a deterministic transform of the unchanged M3 strict fixture
(derivation re-derived and equality-tested in `c4_workloads.rs`).

**Scope deviation:** these are C4 representative/derived fixtures (2 songs,
5 patterns, 5–6 instruments, 1 DMC sample, loop-based capture), not the NFR §1
standard fixture (5 songs, 32 orders, 64 rows, 5 channels, 32 instruments, 4
DMC samples, 10 minutes) or the maximum stress fixture. Adopting them as
reference workloads is part of the owner baseline decision in §10.

## 5. Hardware/backend/device configurations actually tested

- **Host:** Arch Linux, kernel `7.3.10-rt2-arch1-1-rt`, AMD Ryzen 7 5700U,
  16 logical CPUs, all CPUs `powersave` governor, platform profile absent,
  shared loadavg ~3.6 before primary / ~0.4 after; frequency observed
  ~1.93–3.80 GHz.
- **Build:** optimized `--release` (`debug_assertions=false`), locked
  workspace, system toolchain **rustc/cargo 1.101.0**; repo pins `1.100.1` and
  `rustup` is unavailable, so pinned-toolchain verification is not claimed.
  CPAL 0.18.2 default features (ALSA host only; `cpal_available_hosts =
  ["ALSA"]`). No `realtime` feature; `jackd`/`pulseaudio` ran `SCHED_OTHER`
  RTPRIO 0.
- **Physical path:** Focusrite Scarlett Solo 4th Gen (`card 0 [Gen]`, USB
  audio). During the JACK run the CPAL JACK client ports `out_000/out_001`
  were connected to `system:playback_1/2`; `/proc/asound/card0/pcm0p/sub0/`
  showed `S32_LE`, 2 ch, 48 kHz, period 512, buffer 1024, owned by `jackd`
  (`jackd -dalsa -dhw:Gen -r48000 -p512 -n2`, JACK2 1.9.22). For PulseAudio,
  default sink `jack_out` (`module-jack-sink`, float32le 2ch 48000 Hz) was
  RUNNING and connected to `system:playback_1/2`.
- **Configurations:**
  1. **Primary:** `JACK Audio Connection Kit` ALSA plugin, requested sample
     rate 48,000 Hz, requested buffer hint 512 frames; negotiated 48,000 Hz,
     2 channels, F32; actual callback frames min/mean/max = 512/512/512.
  2. **Secondary:** `PulseAudio Sound Server` ALSA plugin, device default rate
     (negotiated 48,000 Hz, 2 channels, F32), requested buffer hint 256 frames;
     actual callback frames min/mean/max = 170/170/170 (hint is advisory).
  3. Lifecycle/invalid-config tests used device default configuration
     (negotiated 48,000 Hz, 2 channels, F32).

This is **topology/path-level physical-device exercise**, not analog/DAC or
round-trip audio verification. Physical device unplug/device loss was not
performed and is not claimed.

## 6. Measurement protocol

- Prebuilt release test binaries before measurement; exact environment and
  source/tree hashes captured in `environment_before.txt`/`after.txt`.
- One ignored hardware test per invocation, sequentially, `--test-threads=1`.
- For each measurement stream: warm-up at least 2,000 ms and at least 100
  callbacks (observed ~189–190 callbacks on JACK, ~574 on PulseAudio), excluded
  from measurement; then armed 10,000 ms window. 10 repetitions per
  workload/path/device for the probe protocol; 3 repetitions for uninstrumented
  confirmation.
- Reported: negotiated format, actual callback frame distribution, callback
  count, allocations/deallocations and bytes, callback body execution
  min/mean/p95/p99/max, over-25/50/100% of actual callback period counts,
  callback-interval distribution and late counts, CPAL callback→playback
  timestamp latency, process and callback-thread CPU (percent of one core and
  per-callback), CPAL errors/XRUNs, device error state, queue overflow,
  controller position progress, fixture/timeline hashes, environment/CPU
  metadata, instrumentation overhead calibration.
- PASS requires zero steady-state allocations/deallocations, zero warm-up and
  armed CPAL errors/XRUNs, zero device-error deltas/last error, zero queue
  overflow, latency present, controller position progress, and no configuration
  failures.

## 7. Latency, CPU, callback timing, XRUN, and error measurements

### 7.1 Primary JACK probe (48 kHz, 512-frame callbacks, 10 repeats each)

Theoretical callback-buffer duration = `512 / 48_000 = 10.6667 ms`.
CPAL callback→playback timestamp = 10.6667 ms (min/mean/max all identical; this
is the host callback-to-playback estimate, not DAC/round-trip latency). The
JACK server was configured with 2 periods (`-n2`, 21.333 ms graph buffering),
which CPAL does not report as a single timestamp.

| Workload / path | Reps | Callbacks | Alloc/dealloc | Exec mean / p99 upper / max (µs) | p99 / max vs period | Callback-thread CPU (% one core) | Process CPU (% one core) | CPAL errors/XRUNs | Queue overflow |
|---|---:|---:|---|---:|---|---:|---:|---|---|
| strict / CpalPlaybackController | 10 | 9,376 | 0 / 0 | 234.0 / ≤306 / 937.7 | 2.87% / 8.79% | 2.907% | 3.747% | 0 / 0 | 0 |
| strict / AudioStreamHandle | 10 | 9,377 | 0 / 0 | 235.9 / ≤304 / 585.5 | 2.85% / 5.49% | 2.892% | 3.683% | 0 / 0 | n/a |
| stress / CpalPlaybackController | 10 | 9,377 | 0 / 0 | 283.4 / ≤354 / 556.3 | 3.32% / 5.22% | 3.355% | 4.121% | 0 / 0 | 0 |
| stress / AudioStreamHandle | 10 | 9,378 | 0 / 0 | 286.4 / ≤359 / 864.7 | 3.37% / 8.11% | 3.337% | 4.133% | 0 / 0 | n/a |

- All 40/40 repetitions passed; `steady_state_clean=true`, armed and warm-up
  CPAL errors 0, device-error deltas 0, callback interval late-1.5x/2x counts 0,
  overflow callbacks 0, `over_25pct/50pct/100pct = 0` in every aggregate.
- Interval min/mean/max for strict controller: 9,229.5 / 10,666.1 / 11,812.3 µs;
  stress controller 9,463.4 / 10,666.6 / 11,607.3 µs. The JACK path showed
  stable periodic callbacks.
- Instrumentation overhead calibrated at ~2,505.5 ns/callback.

### 7.2 Secondary PulseAudio probe (default 48 kHz, 256-frame hint → 170 actual, 10 repeats)

Theoretical callback-buffer duration = `170 / 48_000 = 3.5417 ms`. CPAL
callback→playback latency was ~44.4–60.3 ms (min/mean/max across aggregates),
reflecting PulseAudio/JACK buffering and plugin path, not a one-period delay.

The preserved run (`logs/pulseaudio_probe_default_256.log`) attempted 40
repetitions: **38 clean + 2 warm-up CPAL BackendError failures**:

- `stress/CpalPlaybackController` repetition 1: 332 warm-up CPAL
  `BackendError` callbacks (kind code 10, non-XRUN), `device_error =
  StreamError`; armed window 0 errors; `steady_state_clean=true`.
- `stress/AudioStreamHandle` repetition 9: 55 warm-up CPAL `BackendError`
  callbacks (kind code 10), `device_error = StreamError`; armed window 0
  errors; `steady_state_clean=true`.
- The hardened harness correctly returned `representative_workload_result=FAIL`
  and exit code 101; the failing run is retained, not hidden or averaged out.

Aggregate over the 38 clean repetitions:

| Workload / path | Reps | Callbacks | Alloc/dealloc | Exec mean / p99 upper / max (µs) | p99 / max vs period | Callback-thread CPU | Process CPU | CPAL errors/XRUNs (armed) |
|---|---:|---:|---|---:|---|---:|---:|---|
| strict / CpalPlaybackController | 10 | 28,239 | 0 / 0 | 79.6 / ≤133 / 511.2 | 3.76% / 14.43% | 3.538% | 5.763% | 0 / 0 |
| strict / AudioStreamHandle | 10 | 28,238 | 0 / 0 | 78.5 / ≤133 / 527.3 | 3.76% / 14.89% | 3.525% | 5.757% | 0 / 0 |
| stress / CpalPlaybackController | 9 | 25,398 | 0 / 0 | 94.8 / ≤155 / 219.6 | 4.38% / 6.20% | 3.923% | 6.257% | 0 / 0 |
| stress / AudioStreamHandle | 9 | 25,419 | 0 / 0 | 95.6 / ≤156 / 213.0 | 4.41% / 6.01% | 3.958% | 6.216% | 0 / 0 |

PulseAudio callback intervals were bursty (mean ~3,539 µs but p95 upper
~11,000 µs; ~8,400–9,367 late-1.5x/2x intervals per 10 s) while callback
execution remained well below the 3.54 ms period and armed CPAL errors were
zero. The two warm-up `BackendError` failures are a real observed secondary
backend instability; PulseAudio is not proposed as an approved stable baseline
from this run.

### 7.3 Uninstrumented public-API confirmation

Both devices with 2 s warm-up + 10 s measurement, 3 repeats × strict/stress ×
controller/stream (12 runs each), no `callback-probe`:

- **JACK 48 kHz/512:** 12/12 runs PASS; negotiated 48 kHz/2ch/F32; xrun 0,
  callback errors 0, device_error None, queue overflow 0, latency 10.6667 ms;
  process CPU 3.61–4.31%, callback-thread CPU 2.80–3.67%; warm-up position
  progressed (e.g., +3.57–3.61M cycles); controller positions advanced during
  measurement.
- **PulseAudio default/256:** 12/12 runs PASS; negotiated 48 kHz/2ch/F32; xrun
  0, callback errors 0, device_error None, queue overflow 0, latency
  54.92–55.81 ms; process CPU 5.80–6.53%, callback-thread CPU 3.49–4.22%;
  controller positions advanced during warm-up/measurement.

This confirms the instrumented measurements are not an artifact of probe
bookkeeping, and no uninstrumented run observed CPAL errors on either device in
this 3-repeat confirmation.

### 7.4 Comparison with provisional NFR targets

NFR-PRF-001 provisional target: APU+sequencer processing <5% of one reference
core for standard and <25% for stress at 48 kHz. Measured **callback-thread**
CPU (includes CPAL/ALSA worker work) was 2.89–3.35% on JACK and 3.53–3.96% on
PulseAudio, below 5% for both workloads; process CPU (includes test harness and
plugin process threads) was 3.68–4.13% JACK and 5.76–6.26% PulseAudio and is
reported separately.

NFR-PRF-002: callback execution p99 <25% and max <50% of callback duration.
Measured JACK p99 ≤3.37%, max ≤8.79% of the 10.667 ms callback period;
PulseAudio p99 ≤4.41%, max ≤14.89% of the 3.542 ms callback period. Both meet
the provisional target in every aggregate, with `over_25pct/50pct/100pct = 0`.

NFR-AUD-006 (10-minute stress playback zero application-caused underruns) is a
**post-baseline gate** and was not run; the measurements here are 10 s armed
windows with 2 s warm-up.

## 8. Queue saturation, replacement/retirement, and lifecycle results

Deterministic automated tests (non-ignored, debug and release) passed:

- Command queue saturation/overflow/recovery; replacement queue saturation
  returns context+permit and recovers; repeated replacement and generation-safe
  installation; stale/cancelled permit behavior; cancellation watermark
  blocks older cancelled replacements until a newer generation installs;
  deferred retirement and full retirement queue preserve contexts without
  callback destruction; callback event-ring saturation increments a bounded
  diagnostic and preserves latest installed identity; no-DMC Stop/reset and
  small seek allocate/deallocate zero; large bounded seek convergence and
  checkpoint restore; stalled-context seed guard fails closed; recovery
  detach/preserve/atomic-swap/fail-closed/poisoned-control-mutex tests.

Host lifecycle tests (ignored, separately run, JACK and PulseAudio, both probe
and uninstrumented builds) passed:

- Start/play representative strict workload, `recover_device` on the same
  device, transport paused at last acknowledged position (`recovery_position_delta
  = 0` in all four runs; assertions allow `>=` for legitimate in-flight
  advance), `last_callback_latency_ns` reset to `None`, resume progressed.
- Invalid configurations: `requested_buffer_frames=0` produced typed
  `BuildStream("buffer size must be greater than 0")` on both devices;
  `requested_sample_rate=Some(1)` produced typed `NoStreamConfig` on JACK and
  was accepted as 1 Hz/1ch/I16 by the PulseAudio plugin (recorded as observed,
  not claimed rejected).
- No physical unplug, USB loss, PulseAudio sink migration, rate/channel change
  during playback, or automatic device-loss recovery was tested or claimed.

## 9. Verification commands and results

Run on the final working tree with system toolchain rustc/cargo 1.101.0:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked` | PASS |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p nes-audio-output --all-targets --features callback-probe --locked -- -D warnings` | PASS |
| `cargo test --workspace --locked --no-fail-fast` | **401 passed, 0 failed, 5 ignored** |
| `cargo test --release -p nes-audio-output -p nes-engine --locked --no-fail-fast` | **102 passed, 0 failed, 4 ignored** |
| `cargo test --release --locked -p nes-audio-output --features callback-probe --lib -- --ignored --exact probe::tests::cpal_representative_workload_baseline --nocapture --test-threads=1` (JACK primary) | PASS, 40/40 repetitions |
| same probe (PulseAudio secondary) | preserved FAIL, exit 101: 38/40 measured clean, 2 warm-up BackendError failures |
| `cargo test --release --locked -p nes-audio-output --test hardware -- --ignored --exact uninstrumented_hardware_workload_baseline --nocapture --test-threads=1` (JACK and PulseAudio) | PASS 12/12 each |
| lifecycle probe and hardware tests (JACK and PulseAudio) | PASS 4/4 |
| `cargo test --release -p nes-audio-output --test hardware --locked --no-fail-fast` (compiles ignored tests) | PASS |

The 5 ignored workspace tests are 2 pre-existing composition-fixture
regeneration tests and 2 ignored hardware tests, plus 1 pre-existing ignored
test in the workspace. All are intentionally not device tests run by default.

## 10. Proposed baseline and owner decision

Proposed initial C4 baseline — **owner approved on 2026-12-26** (recorded in
`milestone-2-owner-decisions.md` §6; the earlier limited two-run silent
baseline remains historical evidence only):

1. **Reference environment:** the documented Arch Linux host + JACK ALSA plugin
   + Focusrite Scarlett Solo 4th Gen path, release build, explicit 48 kHz /
   512-frame request, negotiated 48 kHz stereo F32, actual 512-frame
   callbacks, system toolchain 1.101.0 (pinned 1.100.1 unavailable).
2. **Reference workloads:** the pinned strict and derived C4 stress fixtures
   and compiled hashes in §4 (to be explicitly accepted as C4 representative
   workloads; not NFR §1 full fixtures).
3. **Zero allocation/deallocation:** steady-state callback allocations and
   deallocations = 0 for all exercised paths; automated and hardware guards
   must fail on any allocation, deallocation, or pure deallocation.
4. **CPU deadline targets:** callback-thread CPU <5% of one logical core for
   strict/representative and <25% for stress; callback execution p99 <25% and
   max <50% of the measured actual callback period; measured JACK values are
   far inside these bounds (§7.1). Process CPU is reported separately.
5. **Latency:** record measured theoretical callback-buffer duration and CPAL
   callback→playback estimate for the approved device/config (JACK 10.667 ms
   each), never claiming DAC/end-to-end/round-trip latency; no separate numeric
   latency threshold exists in the documents beyond the low-latency 256-frame
   and conservative 512–1024-frame presets (NFR-AUD-002).
6. **Errors/XRUNs:** zero CPAL-reported callback errors and XRUNs in warm-up
   and armed windows for the approved primary configuration; zero device-error
   deltas and queue overflow. Document that CPAL only observes ALSA
   plugin-boundary errors and host JACK/PulseAudio/ALSA internal underrun
   counters are unavailable on this host. PulseAudio is not approved as a clean
   baseline from this run because 2/40 stress repetitions observed warm-up
   CPAL `BackendError`; it remains documented secondary exploratory evidence.
7. **Scope:** host/workload/device/build-scoped; 10 repetitions × 10 s with 2 s
   warm-up; not a 10-minute NFR-AUD-006 soak, not cross-platform, not physical
   unplug/recovery, not analog/DAC verification, and not M2 overall or C5
   acceptance.

## 11. Limitations and unresolved items

- Independent QA verdict and owner baseline approval are still required before
  Criterion 4 can be marked PASS; see §12.
- PulseAudio secondary warm-up `BackendError` instability (2/40 probe
  repetitions; 12/12 uninstrumented confirmation clean) is preserved and
  unresolved; no host logging/configuration change was made.
- CPAL 0.18.2 ALSA-plugin error reporting is not an independent host underrun
  counter; QjackCtl message logging is disabled and no persistent JACK/PA/ALSA
  xrun counter was available. `/proc/asound` reflects `jackd`'s hardware
  stream, not CPAL plugin streams.
- No physical device unplug/device-loss, PulseAudio sink migration, hot
  rate/channel change, or automatic recovery was tested. `DeviceChanged` is
  synthesized in deterministic tests, not emitted by CPAL ALSA here.
- The JACK lifecycle test using device default configuration showed a stale
  CPAL callback→playback latency estimate of 682,666,667 ns (one observation;
  lifecycle tests do not use it as baseline latency), reinforcing that buffer
  configuration and negotiated format must be explicit and recorded; the
  primary baseline uses explicit 512-frame streams and reports 10.667 ms.
- `AudioStreamHandle` has no public position/callback-count API; uninstrumented
  stream confirmation checks callback timestamp/latency observation only, while
  controller confirmation also checks position progression and the probe counts
  every callback.
- Workloads are smaller than NFR §1 standard/stress fixtures and capture 10 s
  streams rather than 10-minute soak; NFR-AUD-006 and full fixture equivalence
  (if required) remain separate owner gates.
- Toolchain: system rustc/cargo 1.101.0 vs pinned `1.100.1`; `rustup`
  unavailable. Measurements are on an uncommitted working tree; source/diff
  hashes are recorded in `environment_before.txt`.
- Instrumentation measurements are host/load/thermals scoped; shared machine,
  powersave governor, non-RT `jackd`/PulseAudio, and CPAL `realtime` off.
- Legacy ignored `cpal_callback_baseline_48k` remains as a historical
  empty/triangle-reset diagnostic only, not representative C4 evidence; it was
  not run as C4 baseline.

## 12. Exact Criterion 4 status

**M2 Criterion 4 = PASS (on the owner-approved measured baseline and scope
recorded here).**

Evidence closure:

1. Independent QA reproduced the allocation/deallocation regression tests,
   workspace/release suites, representative JACK 40/40 hardware protocol,
   uninstrumented confirmation, and lifecycle checks, and returned **PASS** in
   [`milestone-2-criterion-4-independent-qa.md`](milestone-2-criterion-4-independent-qa.md)
   (raw QA logs under `verification/m2-c4/qa_logs/`).
2. The project owner approved the §10 baseline, thresholds, reference
   environment, representative/derived workload scope, and PulseAudio
   limitation on 2026-12-26 (`milestone-2-owner-decisions.md` §6).

All mandatory C4 conditions are met within the documented host/workload/build
limitations: zero steady-state callback allocations/deallocations across
required paths; credible test-only instrumentation; representative five-channel
playback through the production engine and CPAL callback path; reproducible
latency/CPU/XRUN measurements satisfying the approved baseline; documented
CPAL xrun-observability limits and preserved PulseAudio secondary instability;
verified queue saturation, replacement/retirement, and supported lifecycle
paths; and clean required test/lint/format results. This document does **not**
accept M2 overall and does not address Criterion 5; M2 remains not accepted
until Criterion 5 is separately resolved.
