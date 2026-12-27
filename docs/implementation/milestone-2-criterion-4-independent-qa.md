# M2 Criterion 4 — Independent QA Verification Report

- **Date:** 2026-12-26
- **Scope:** Independent QA for **M2 Criterion 4 only**
  (`Steady-state callback allocation guard reports zero; initial
  latency/CPU/xrun baseline approved`), for the working tree at HEAD
  `da1496386ea4bda546d2967a808435677fedefff5e3150071c1e952af8a4ab3d` with the
  uncommitted C4 changes and the implementation record
  [`milestone-2-criterion-4-implementation-and-evidence.md`](milestone-2-criterion-4-implementation-and-evidence.md).
- **Independence:** I am the QA/verification session. I did not implement,
  modify, fix, or stage any implementation, test, fixture, verification log,
  documentation, manifest, or lockfile. I only ran commands, inspected
  code/specs, and wrote this report plus my own raw logs under
  `verification/m2-c4/qa_logs/`. `verification/m2-c4/SHA256SUMS.txt` was not
  modified. I did not author any C4 implementation.
- **Toolchain:** system `rustc 1.101.0 (4fe83d837 2026-12-22) (Arch Linux rust
  1:1.101.0-1)` / `cargo 1.101.0 (6b5fa4792 2026-12-16)`; `rustup` unavailable;
  repository pins `rust-toolchain.toml` channel `1.100.1`. **Pinned-toolchain
  behavior was not verified and is not claimed.**
- **Working-tree integrity at QA start:** All source/untracked C4 file SHA-256
  hashes and the tracked diff hash matched `verification/m2-c4/environment_before.txt`
  and `environment_after.txt` (e.g. tracked diff
  `5809b784e4aab78ba05e8ca311948a678e2c9209f16591525c8e5309f33ada2e`,
  `controller.rs` `820362da...`, `lib.rs` `44ff42a0...`, `probe.rs`
  `d327f92a...`, `context.rs` `fc42dc36...`, `Cargo.lock` `fe2d557b...`).
  Source hashes were rechecked after my test runs and were unchanged.
- **Independent QA verdict (explicit):** **QA VERDICT: PASS (technical criteria
  met; subject to the explicitly identified owner baseline approval).**

## 1. Governance note and baseline scope

The previously approved C4 baseline is the limited two-run silent 48 kHz
baseline recorded in `docs/implementation/phase-2b-headless-engine-audio-output.md`
§6 and `docs/review/milestone-2-remediation-report.md` §5. Section 10 of the C4
implementation record proposes a new measured baseline and fixture scope
(representative/derived C4 fixtures, JACK 48 kHz/512 primary, 10 repetitions ×
10 s, callback-thread targets, errors/XRUN policy, scope limits). **Owner
approval of that proposed baseline and fixture scope is not recorded and is not
assumed here.** My technical verdict evaluates reproducibility against the
proposed §10 baseline; Criterion 4 cannot be marked closed/PASS in the project
record until the owner records that separate baseline/fixture-scope decision.

## 2. Source, specification, and evidence documents reviewed

- `AGENTS.md`; `docs/12-testing-strategy.md` §7; `docs/04-non-functional-requirements.md`
  §2/§4/§8; `docs/09-audio-engine-specification.md` §7/§9;
  `docs/16-api-contracts.md` §7/§8; `docs/17-architecture-decision-records.md`
  ADR-005/ADR-007.
- `docs/implementation/milestone-2-criterion-4-implementation-and-evidence.md`;
  `verification/m2-c4/README.md`, `environment_before.txt`, `environment_after.txt`,
  `topology_during_jack.txt`, `topology_during_pulseaudio.txt`, all eight
  preserved logs, and `SHA256SUMS.txt`.
- Working-tree diff (5 modified files) and all untracked C4 files:
  `crates/nes-engine/src/context.rs`,
  `crates/nes-audio-output/src/{controller.rs,lib.rs,format.rs,probe.rs,controller_c4_tests.rs,test_alloc.rs,test_workloads.rs}`,
  `crates/nes-audio-output/tests/{output.rs,c4_seek.rs,c4_workloads.rs,hardware.rs,common/mod.rs,fixtures/c4/README.md,fixtures/c4/stress_project.json}`.
- `sha256sum -c verification/m2-c4/SHA256SUMS.txt`: all 12 files **OK**.
- Independent SHA-256 of fixtures:
  `strict_project.json` = `83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d`,
  `stress_project.json` = `1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78`.

## 3. Commands actually run (QA, distinct from owner logs)

Raw logs are in `verification/m2-c4/qa_logs/` (hashes in §9).

| Command (from repo root) | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS, exit 0 |
| `cargo check --workspace --locked` | PASS, exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS, exit 0 |
| `cargo clippy -p nes-audio-output --all-targets --features callback-probe --locked -- -D warnings` | PASS, exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | **401 passed, 0 failed, 5 ignored**, exit 0 |
| `cargo test --release -p nes-audio-output -p nes-engine --locked --no-fail-fast` | **102 passed, 0 failed, 4 ignored**, exit 0 |
| `cargo test --release -p nes-audio-output --features callback-probe --lib --locked --no-run` | PASS, exit 0 (prebuilt before hardware runs) |
| `cargo test --release -p nes-audio-output --test hardware --locked --no-run` | PASS, exit 0 |
| Primary JACK probe (exact env/command below) | **PASS, 40/40 repetitions**, exit 0, 485.34 s |
| `CHIPCOMPOSER_PROBE_DEVICES='JACK Audio Connection Kit' cargo test --release --locked -p nes-audio-output --features callback-probe --lib -- --ignored --exact probe::tests::cpal_driver_lifecycle_recovery_and_invalid_config --nocapture --test-threads=1` | PASS, exit 0 |
| `CHIPCOMPOSER_HARDWARE_DEVICES='JACK Audio Connection Kit' cargo test --release --locked -p nes-audio-output --test hardware -- --ignored --exact host_dependent_lifecycle_recovery_and_invalid_config --nocapture --test-threads=1` | PASS, exit 0 |
| JACK uninstrumented confirmation (3 repetitions × strict/stress × controller/stream) | **PASS, 12/12 runs**, exit 0, 145.75 s |
| PulseAudio secondary probe spot-check (1 repetition × strict/stress × controller/stream, default rate, buffer hint 256) | PASS, 4/4 runs, exit 0, 48.43 s (spot check only; see §6) |
| PulseAudio lifecycle probe + hardware + uninstrumented 1-repetition spot-check | PASS, exit 0 (lifecycle 2/2; uninstrumented 4/4, 48.28 s) |

The 5 workspace ignored tests are the 2 composition-fixture regeneration tests,
1 domain golden-fixture regeneration test, and the 2 ignored hardware tests. The
4 release-package ignored tests are the 2 composition-fixture regeneration tests
and the 2 ignored hardware tests. No unrelated test failures were observed.

### 3.1 Exact primary hardware command/environment and raw log

```bash
CHIPCOMPOSER_PROBE_DEVICES='JACK Audio Connection Kit' \
CHIPCOMPOSER_PROBE_WORKLOADS='strict,stress' \
CHIPCOMPOSER_PROBE_PATHS='controller,stream' \
CHIPCOMPOSER_PROBE_SAMPLE_RATE=48000 \
CHIPCOMPOSER_PROBE_BUFFER_FRAMES=512 \
CHIPCOMPOSER_PROBE_REPETITIONS=10 \
CHIPCOMPOSER_PROBE_DURATION_MS=10000 \
CHIPCOMPOSER_PROBE_WARMUP_MS=2000 \
cargo test --release --locked -p nes-audio-output --features callback-probe --lib \
  -- --ignored --exact probe::tests::cpal_representative_workload_baseline \
  --nocapture --test-threads=1
```

- QA raw log: `verification/m2-c4/qa_logs/jack_primary_probe.log`
- SHA-256: `b6939b352ef75e4b1626146b2a6f5f13109425e1c5a48b0fc71bb4e41db56386`
- Started `2026-12-26T19:09:11-05:00`, finished `19:17:17-05:00`, exit 0.
- Host readings at start/end: loadavg `2.65 1.61 1.63` / `0.87 1.47 1.60`;
  kernel `7.3.10-rt2-arch1-1-rt`; AMD Ryzen 7 5700U, 16 logical CPUs,
  `powersave` governor; `jackd` pid 1402 `SCHED_OTHER` RTPRIO 0 (CPAL `realtime`
  off; ALSA host only). Live topology captured during the run
  (`verification/m2-c4/qa_logs/topology_during_qa_jack.txt`) showed the CPAL
  client `nes_audio_output-d6eb88bc15faa4:out_000/out_001` connected to
  `system:playback_1/2`, Scarlett Solo card 0 `S32_LE`, 48 kHz, period 512,
  buffer 1024, `jackd` owner pid 1402.

## 4. Instrumentation and pass-criteria review

### 4.1 Allocation/deallocation guard validity

- `test_alloc.rs` derives deallocations as `count_total - count_current` (and
  bytes analogously). I inspected `allocation-counter 0.8.1` source
  (`allocator.rs`/`lib.rs`): `alloc` increments `count_total`/`count_current`
  and `dealloc` decrements `count_current`; the allocator is thread-local and
  `measure` resets the active TLS slot. Therefore a pure deallocation yields
  `count_total = 0`, `count_current = -1`, and the derived count is `1`.
- I empirically confirmed this outside the repository with an isolated crate
  (`/tmp/opencode/alloccheck`, not a repo change) after a TLS warm:
  pure allocation → `(total=1, current=1, derived_dealloc=0)`;
  alloc+dealloc → `(1, 0, 1)`;
  pure pre-existing dealloc → `(0, -1, 1)`;
  empty closure after warm → all zero. `ALLOC_GUARD_CHECK=PASS`.
- TLS is warmed outside measured closures in both unit paths (`warm()` /
  `warm_alloc_tls()` / explicit `measure(|| {})`) and on the CPAL callback
  thread by the probe's `STATE_WARMUP` callbacks (observed 189–190 warm-up
  callbacks before arming, >100 minimum). `run_callback` in armed state wraps
  only `work` plus `Instant` reads in `allocation_counter::measure`; probe
  atomics/histograms are outside the measured closure and are fixed-size
  statics with no heap allocation.
- Both allocation and pure-deallocation predicates are required for PASS
  (`steady_state_allocations_zero` and `steady_state_deallocations_zero`);
  `steady_state_clean` requires both and `callbacks > 0`.

### 4.2 Callback-path audit (allocation/deallocation/locks/logging/unbounded work)

Inspected end-to-end: `build_stream`/`build_controller_stream_typed` callbacks,
`DeviceFormatConverter::render_into[_with_commands]`, `ControllerShared::process`
(replacement pop/cancel watermark, deferred retirement, event ring overflow),
`TimelineContext::process_mono_frames`/`progress_pending_seek`/`apply_command`,
and `Apu` state.

- **No-DMC `Stop`/reset:** `SliceDmcMemory` stores `Option<Arc<[u8]>>`; empty DMC
  memory is `None` (no empty `Arc` allocation/deallocation). For DMC timelines,
  `make_apu` clones the Arc (refcount only; timeline retains an owner, so
  replacing the old APU does not free it). No heap allocation/deallocation in
  Stop/reset/seek reset.
- **Bounded callback `Seek`:** `PendingSeek` is stack state with fixed
  `SEEK_CYCLE_BUDGET = 262_144` and `SEEK_OPERATION_BUDGET = 512`; the replay
  path decrements the cycle budget and caps operations; `ResetAdvance`/
  `FinalAdvance` advance at most the cycle budget per call and return pending
  when not converged. `apply_operation_at` clones a Copy-like two-variant enum.
  No vector growth or unbounded loop in callback. Direct/offline seek remains
  synchronous.
- **Replacement/retirement/events:** `ControllerShared` uses bounded `rtrb`
  rings + atomics only. Deferred retirement retains ownership on a full
  retirement ring; cancelled/replaced contexts move to deferred retirement and
  are never dropped in the callback. `EngineEvent::SnapshotInstalled` contains
  `TimelineIdentity`, which is `Copy` (`[u8;32]`, `u32`, `Region`), so dropping a
  full-ring event does not deallocate. Event-ring saturation increments an
  atomic drop counter surfaced as `QueueOverflow`.
- **Commands:** `TransportCommand` is `Copy`; `CommandSource::pop_command` and
  `apply_command` are allocation-free; command drain is capped at
  `COMMAND_BUDGET = 16`.
- **Callback closure prologue:** latency timestamp arithmetic + relaxed atomic
  stores only; no formatting, logging, allocation, or locking. The control-plane
  `Mutex` is never acquired by the callback.
- **CPAL error callback:** adapter code calls `probe::record_error` (relaxed
  atomics, gated by probe state) and `DeviceErrorState::record` (atomics) only.
  **Caveat/limitation:** the `cpal::Error` value passed by CPAL and its possible
  `Cow` payload are dropped at the CPAL error-closure boundary, and this error
  closure is not allocation-instrumented. No adapter allocation is performed;
  this remains a CPAL-boundary limitation recorded in the evidence record and
  below.
- **Probe measurement boundary:** the measured region is the adapter callback
  body plus `Instant` reads; CPAL/ALSA internal wrapper work (and CPAL/ALSA
  worker I/O) is outside the allocation guard. Callback-thread CPU is sampled
  from `/proc/self/task/<tid>/schedstat` and therefore includes CPAL/backend
  worker time. This is documented in the log `measurement_boundary` line.
- **Instrumentation compromise:** probe code is compiled only under
  `cfg(all(test, feature = "callback-probe"))`; production builds are unaffected;
  no unsafe code was added to project crates (`allocation-counter` is an
  existing test-only dev-dependency that uses a `GlobalAlloc` wrapper; Cargo
  manifests/lockfile unchanged).

### 4.3 Automated regression coverage inspected

- `controller_c4_tests.rs`: representative/stress playback through prepared
  `TimelineContext` + `ControllerShared` callback with variable blocks/formats;
  command drain/saturation/recovery; no-DMC Stop/reset/seeks; repeated
  replacement/deferred retirement; retirement saturation with no callback drops;
  cancelled replacement; replacement queue saturation/retry; monotonic
  cancellation watermark; callback event-ring saturation/drop counter; recovery
  detach/reclaim/field swap; recovery failure fail-closed; poisoned control
  plane; stalled seed guard; initial-command seeding.
- `tests/c4_seek.rs`: large bounded seek convergence vs direct seek for both
  policies with/without loops, paused progression, dense operation budget,
  checkpoint restore mid-seek, latest-seek replacement and Stop cancellation,
  SetLoop/Panic ordering, synchronous small seek plus offline compatibility;
  every measured callback asserts zero alloc/dealloc and silence while pending.
- `tests/c4_workloads.rs`: pinned strict/stress fixture and compiled hashes
  (timeline + compilation identity), SHA-256 self-check, all-five-channel/DMC/
  effect/instrument/voice/note cut/release/pattern reuse/loop coverage, stress
  derivation equality, and real-timeline public converter zero alloc/dealloc.
- `tests/output.rs`: i16/u16/f32 × 1/2/3 channels × block sizes including
  larger-than-scratch; restored warm-up and deallocation assertions.
- `tests/hardware.rs`: uninstrumented public-API baseline + host lifecycle/
  invalid-config; ignored by default, no probe feature.

## 5. Representative workload verification

- Both workloads compile through production `compile_song` +
  `EffectExecutionRegistry::with_provisional_builtins()` + test driver profile
  and `TimelineContextFactory` at 48 kHz, `BandLimitedBox4`, loop enabled.
- Fixture SHA-256s independently computed and match the pins above.
- QA probe run printed and asserted:
  - strict: timeline hash `65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1`,
    compilation identity `02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80`,
    633 ops, loop `(1193181, 2416193)`;
  - stress: timeline hash `28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92`,
    compilation identity `6fc9e9deba76dac2baaa6110682f827c7a4a9e27be99bdd49bc04cb3fdb1cd48`,
    3141 ops, loop `(0, 1909090)`.
- `c4_workloads` tests passed in debug and release, asserting all five channels
  enabled (`$4015` bits `0x1F`), active pulse/triangle/noise/DMC writes, preloaded
  DMC memory, notes starts/cuts/releases, varying voice/macro/effect control
  values, all four registered effects, pattern reuse/order transitions, loop
  crossing with nonzero audio, and stress derivation equality.
- Hardware probe uses the real `CpalPlaybackController::start` and
  `AudioStreamHandle::start` with `TimelineContextFactory`; the callback wrapper
  invokes the same `render_into_with_commands`/`shared.process` path. I found no
  synthetic callback bypass of the engine in the hardware evidence path. (Unit
  tests call the same private `ControllerShared::process` callback body without
  a CPAL device; that is deterministic regression coverage, not a substitute for
  the hardware probe.)

## 6. Hardware baseline reproduction (primary JACK)

### 6.1 Primary JACK probe results (QA, 40/40 PASS)

Theoretical callback period `512 / 48000 = 10.6667 ms`; negotiated format
`48000 Hz`, `2` channels, `F32`; actual callback frames min/mean/max
`512/512/512` in every repetition. Warm-up callbacks were `189–190` per
repetition; all 40 repetitions had `steady_state_clean=true`, zero warm-up and
armed CPAL errors/XRUNs, zero device-error deltas, zero queue overflow, and
controller position progress in all 20 controller repetitions.

| Workload / path | Reps | Callbacks | Alloc / dealloc | Exec min / mean / p95 upper / p99 upper / max (µs) | p99 / max vs period | Callback-thread CPU | Process CPU | CPAL errors/XRUN | Queue overflow | Latency min/mean/max (µs) |
|---|---:|---:|---|---:|---|---:|---:|---|---|---|
| strict / `CpalPlaybackController` | 10 | 9,371 | 0 / 0 | 90.835 / 229.669 / ≤285 / ≤310 / 865.871 | 2.91% / 8.12% | 2.809% | 3.631% | 0 / 0 | 0 | 10666.667 / 10666.667 / 10666.667 |
| strict / `AudioStreamHandle` | 10 | 9,373 | 0 / 0 | 89.910 / 218.802 / ≤288 / ≤331 / 896.994 | 3.10% / 8.41% | 2.652% | 3.471% | 0 / 0 | n/a | 10666.667 / 10666.667 / 10666.667 |
| stress / `CpalPlaybackController` | 10 | 9,374 | 0 / 0 | 108.131 / 277.946 / ≤343 / ≤369 / 662.211 | 3.46% / 6.21% | 3.248% | 4.040% | 0 / 0 | 0 | 10666.667 / 10666.667 / 10666.667 |
| stress / `AudioStreamHandle` | 10 | 9,376 | 0 / 0 | 108.690 / 275.914 / ≤340 / ≤364 / 816.220 | 3.41% / 7.65% | 3.234% | 4.053% | 0 / 0 | n/a | 10666.667 / 10666.667 / 10666.667 |

- All aggregates: `over_25pct=0`, `over_50pct=0`, `over_100pct=0`,
  `overflow_callbacks=0`, `late_1.5x=0`, `late_2x=0`.
- Callback interval ranges: strict/controller `9268.043 / 10670.805 / 12089.092 µs`;
  strict/stream `9196.188 / 10669.036 / 11860.895 µs`;
  stress/controller `8732.471 / 10668.515 / 12213.849 µs`;
  stress/stream `8944.040 / 10668.014 / 11897.935 µs` (min/mean/max).
- Controller armed position deltas were nonzero for every repetition (e.g.
  `17,888,182`–`17,907,273` cycles); all warm-up and armed CPAL error counters
  and device-error deltas were zero.
- Probe instrumentation calibration overhead: `2502.7 ns/callback` (owner
  preserved log: ~`2505.5 ns/callback`).
- Unfiltered reporting: exact min/mean/max values use `fetch_min/fetch_max` and
  atomics; histogram tails are reported as upper bounds (`<=`), overflow buckets
  are counted separately, and failed repetitions are retained and fail the run.
  No outlier trimming/filtering was found.

These independently reproduced the proposed §10 baseline: strict and stress
callback-thread CPU are below the proposed 5% / 25% targets (2.65–2.81% and
3.23–3.25%; process CPU 3.47–4.05% reported separately), p99 and max execution
are far below 25%/50% of the 10.667 ms period, zero steady-state allocations and
deallocations, zero errors/overflow, and 10.667 ms callback-to-playback estimate.
Variances vs owner logs (e.g. strict/controller mean 229.7 vs 234.0 µs; max
865.9 vs 937.7 µs; stress/stream max 816.2 vs 864.7 µs) are consistent with
shared-host scheduling; all conclusions and thresholds are unchanged.

### 6.2 Uninstrumented public-API confirmation

- JACK 48 kHz/512, 3 repetitions × strict/stress × controller/stream:
  **12/12 PASS** (QA log `qa_logs/jack_uninstrumented.log`); negotiated
  48 kHz/2ch/F32; xrun 0, callback errors 0, device_error None, queue overflow 0
  for controller; callback-to-playback latency `10,666,667 ns`; process CPU
  `3.67–4.21%`, callback-thread CPU `2.87–3.50%`; controller warm-up position
  progressed (`+3.57–3.61M` cycles) and measurement positions advanced.
- PulseAudio secondary spot-checks (default 48 kHz, buffer hint 256 → actual
  170 frames): probe 1 rep × 4 paths = **4/4 PASS** with 0 alloc/dealloc and
  expected ~44–58 ms host latency; lifecycle probe/hardware PASS; uninstrumented
  1 rep × 4 paths = **4/4 PASS**. These are spot checks only; they do not
  override the preserved secondary instability in §7 and do not establish
  PulseAudio as an approved clean baseline.

## 7. Preserved PulseAudio probe failure review

`verification/m2-c4/logs/pulseaudio_probe_default_256.log` (SHA-256
`130009194bee915768d6923e69ffe505226c6e85e9c441011f13bbf5de70e373`, verified
against `SHA256SUMS.txt`) was reviewed directly:

- 40 attempted repetitions; **38 measured clean + 2 warm-up CPAL BackendError
  failures**:
  - `stress/CpalPlaybackController` rep 1: 332 warm-up CPAL errors
    (`xrun=0`, `other=332`, kind code 10 = BackendError), armed window 0 errors,
    `steady_state_clean=true`, `device_error=StreamError`;
  - `stress/AudioStreamHandle` rep 9: 55 warm-up CPAL errors (`xrun=0`,
    `other=55`, kind code 10), armed window 0 errors,
    `steady_state_clean=true`, `device_error=StreamError`.
- Both failed repetitions print explicit `FAIL:` lines and
  `measurement_failure` records; `measurement_summary` reports
  `measured_repetitions=38 configuration_failures=0 measurement_failures=2`;
  `representative_workload_result=FAIL`; the test panics and exits `101`. The
  failures are **not hidden, filtered, or averaged away**.
- Clean aggregate rows (38 reps) are preserved separately and show zero
  allocations/deallocations and zero armed CPAL errors, with bursty callback
  intervals (~937 `late_1.5x/2x` intervals per 10 s) and ~44–59 ms host latency.
- **Judgment:** This is a real observed secondary-backend warm-up instability,
  not an implementation-compliance failure of the primary baseline. The
  evidence record correctly proposes JACK 48 kHz/512 as the approved primary
  baseline and explicitly declines to approve PulseAudio as a clean stable
  baseline. The preserved failure is accurately documented in §7.2/§10/§11 of
  the implementation record and in `verification/m2-c4/README.md`. The primary
  JACK baseline plus this documented secondary limitation and backend
  observability caveats satisfies C4's error/XRUN documentation condition.

## 8. Lifecycle, invalid configuration, and channel/sample coverage notes

- **JACK lifecycle (QA, both probe and uninstrumented):** PASS. Start at
  negotiated 48 kHz/2ch/F32; recovery paused at last acknowledged position with
  `recovery_position_delta=0`; `last_callback_latency_ns` reset to `None` after
  recovery; resume progressed. Invalid config: `requested_sample_rate=Some(1)`
  → typed `NoStreamConfig`; `requested_buffer_frames=Some(0)` → typed
  `BuildStream("buffer size must be greater than 0")`.
- **PulseAudio lifecycle (QA):** PASS with the same recovery behavior
  (`recovery_position_delta=0`, latency reset), `buffer=0` typed error; the
  `requested_sample_rate=Some(1)` request was accepted by the PulseAudio plugin
  as 1 Hz/1ch/I16 and recorded as observed, not claimed rejected.
- **Stale default-config latency observation:** both owner and my JACK
  uninstrumented lifecycle run (device default configuration, no explicit
  512-frame request) observed a stale/pathological CPAL latency estimate
  `682,666,667 ns` before recovery; this is why the baseline uses explicit
  512-frame streams reporting `10,666,667 ns`. This is documented, not concealed.
- **Not verified / not claimed:** physical unplug/device loss, PulseAudio sink
  migration, hot rate/channel change, automatic device-loss recovery, analog/DAC
  or round-trip latency, host JACK/PulseAudio/ALSA internal underrun counters,
  NFR-AUD-006 10-minute stress playback, 60-minute edit/play soak, cross-platform
  behavior, full NFR §1 standard/stress fixture sizes, and pinned 1.100.1
  toolchain behavior.

## 9. QA raw log files and hashes

All are new QA-owned files under `verification/m2-c4/qa_logs/`; no
implementation-owner file was modified.

| QA file | SHA-256 |
|---|---|
| `env_and_prebuild.log` | `3b5f40d05ae7172bce3ce4ecd05519c69f7bed55a405fe80503f934ab3c98dbb` |
| `jack_lifecycle_hardware.log` | `ba698b68ba11d59d8a0a518221e1ebf00c45b09b8538d303e774a748446189d3` |
| `jack_lifecycle_probe.log` | `3fc93649d03730ed86619665cce6d13f0a56d44e563ca88a532195829af9d281` |
| `jack_primary_probe.log` | `b6939b352ef75e4b1626146b2a6f5f13109425e1c5a48b0fc71bb4e41db56386` |
| `jack_uninstrumented.log` | `d7e3d2f42703c9c598c1d94a3f02a6e81c009d815dc333e35ed8dd2779f7c068` |
| `pulseaudio_lifecycle_and_uninstrumented_spotcheck.log` | `3129b954c8419062f14b8d3de34a97709d433ce398e69e09f3b86b3f3984422c` |
| `pulseaudio_probe_spotcheck_1rep.log` | `4da1004c9862cd291df0f72b95d0298c284f48896f93e12ee3c42726e1d4e003` |
| `release_audio_engine_tests.log` | `b6a4ac6693179caadff62c204817cbea1fa435ee1db3621f30806040e428bbe7` |
| `topology_during_qa_jack.txt` | `337c79b8d1fe0119e8c4c3a7e146c4a4a8a9fac73bd07d1a4e1c47c79e029f64` |
| `workspace_clippy.log` | `2ccb20c0342c78035e75ed97fc8f6847ce62e08b2ca7f4b5211086cac3482390` |
| `workspace_fmt_check.log` | `4d405eaf9284a68ad91c7d150dd20aba311d5564db8a9678bb8a22bb05ebe217` |
| `workspace_tests_debug.log` | `cce8bd8c08f60aa96e1cecce32c7fd02497e2928d0a508f20e75e16cd5e5748d` |

`verification/m2-c4/SHA256SUMS.txt` remains owner-authored and unchanged;
Orchestrator can add these QA files after QA.

## 10. Acceptance condition table

| # | Mandatory C4 condition | Independent QA evidence / result | Status |
|---|---|---|---|
| 1 | Zero steady-state callback allocation/deallocation counts across required tested paths | Automated guard tests (debug + release) assert allocations and derived pure deallocations zero across representative/stress playback, command drain/saturation, replacement/retirement, cancellation, no-DMC stop/reset, bounded seek, variable block/format/channel conversion, event saturation. QA JACK hardware probe: all 40/40 repetitions zero allocations/deallocations; PA spot-check zero. Guard empirical pure-deallocation check passed. | **MET** |
| 2 | Credible instrumentation not compromising callback safety | Probe is test-only feature; callback uses relax atomics/fixed static histograms/`Instant`; TLS warmed before measurement; `allocation_counter` pure dealloc derivation verified; callback path audit found no adapter alloc/dealloc/locks/logging/unbounded work; CPAL error-closure boundary drop and non-instrumented CPAL/alsa wrapper are documented limitations. | **MET** |
| 3 | Representative five-channel playback through real engine/output path | Production-compiled strict + derived stress fixtures with verified SHA/timeline/compilation hashes; coverage tests assert all five channels, DMC, effects, note starts/cuts/releases, voice/pattern/loop behavior; real `TimelineContextFactory` + CPAL callback paths measured with no synthetic bypass. | **MET** |
| 4 | Reproducible latency/CPU measurements satisfying §10 proposed baseline | QA independently reproduced JACK 40/40: 48 kHz/2ch/F32, 512 frames, 10.667 ms callback-to-playback, callback-thread CPU 2.65–3.25%, p99 ≤3.46%, max ≤8.41% of period, zero errors/overflow, zero alloc/dealloc; matches §10 targets (strict <5%, stress <25%, p99 <25%, max <50%). Subject to owner approval of proposed baseline/fixture scope. | **MET (technical; owner baseline approval pending)** |
| 5 | XRUN/error behavior measured/documented with backend observability limitations | JACK probe/uninstrumented/lifecycle: zero CPAL errors/XRUNs, zero device-error deltas. Preserved PA probe failure (2/40 warm-up BackendError, exit 101) verified not hidden/averaged; PA correctly not proposed as clean baseline. CPAL ALSA-plugin-boundary-only observability, no host internal underrun counters, no unplug/analog claims explicitly documented. | **MET** |
| 6 | Queue saturation, replacement, retirement, supported lifecycle paths verified | Automated tests pass in debug/release for command/replacement/retirement/event saturation, cancellation watermark, recovery detach/fail-closed/poisoned control plane, stalled seed guard. Host lifecycle/invalid-config tests pass on JACK (probe + uninstrumented) and PulseAudio; recovery delta 0, latency reset, typed errors for invalid buffer/rate (PA rate 1 accepted documented). | **MET** |
| 7 | All required regression/workspace tests pass; unrelated failures separately identified | `cargo fmt --check`, `cargo check`, both clippy commands PASS; workspace tests 401 passed / 0 failed / 5 ignored; release audio-output+engine 102 passed / 0 failed / 4 ignored; ignored tests identified as pre-existing regeneration + hardware-gated. No unrelated failures. | **MET** |
| 8 | Independent QA explicit verdict | This QA-authored report, distinct raw logs, no implementation changes; verdict below. | **MET** |

## 11. Limitations and outstanding items

1. **Owner baseline/fixture approval:** The proposed §10 baseline and the
   acceptance of the representative/derived C4 fixtures (not full NFR §1
   standard/stress fixtures) require the project owner's separate recorded
   decision. This QA report does not grant that approval.
2. **Toolchain:** system rustc/cargo 1.101.0 vs pinned 1.100.1; `rustup`
   unavailable. Pinned-toolchain verification not performed.
3. **Host/scheduling:** shared Linux host, `powersave` governor, non-RT
   `jackd`/PulseAudio (`SCHED_OTHER`, RTPRIO 0), CPAL `realtime` feature off;
   measurements host/load/thermal scoped.
4. **Duration/fixtures:** 10 s armed windows with 2 s warm-up; not the 10-minute
   NFR-AUD-006 stress soak, 60-minute soak, or full NFR §1 standard/stress
   fixtures.
5. **Backend observability:** CPAL 0.18.2 reports only ALSA-plugin-boundary
   stream errors/XRUN; host JACK/PulseAudio/ALSA internal underrun counters are
   unavailable on this host; absence of CPAL errors is not proof of zero host
   underruns. The CPAL error callback value drop occurs at the CPAL boundary and
   is not allocation-instrumented; CPAL/alsa wrapper work is outside the
   allocation guard (callback-thread CPU includes it).
6. **Physical/device-loss scope:** no physical unplug, USB loss, PulseAudio sink
   migration, hot rate/channel change, or automatic device-loss recovery was
   tested or claimed; `DeviceChanged` is exercised only synthetically.
7. **PulseAudio secondary instability:** preserved 2/40 warm-up CPAL
   `BackendError` failures (exit 101) remain unresolved; PulseAudio is not an
   approved clean baseline. My 4/4 spot-check clean run does not erase that.
8. **`AudioStreamHandle` API:** no public position/callback-count API;
   uninstrumented stream confirmation observes callback timestamp/latency and
   CPU only, while the probe path counts every callback and interval.
9. **Latency boundary:** CPAL callback→playback estimate (`10.667 ms` on JACK
   512) is not DAC/end-to-end/round-trip latency; no analog/filter comparison.
10. **Stale default-config latency observation:** JACK default-config lifecycle
    test showed `682,666,667 ns` before recovery; baseline uses explicit
    512-frame streams and the anomaly is documented, not used as baseline.

## 12. Final independent QA verdict

**QA VERDICT: PASS (technical criteria met; subject to the explicitly identified
owner baseline approval).**

All technical acceptance conditions 1–8 are supported by independently executed
commands, code/specification inspection, reproduced JACK 40/40 hardware
measurements, independent workspace/release test passes, and review of the
preserved PulseAudio failure. No technical blocker was found. Consistent with
§10/§12 of the implementation record and current governance, Criterion 4 must
not be marked closed/approved in the project record until the project owner
approves the proposed measured baseline and fixture scope. This report records
only independent QA; it does not approve the baseline, M2 overall, or Criterion 5,
and it does not extend M3.
