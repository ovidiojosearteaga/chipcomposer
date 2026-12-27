# M2 Criterion 4 — Raw Measurement Preservation and Reproduction

This directory preserves the raw C4 real-time callback measurements and
environment/topology metadata collected on 2026-12-26. The implementation and
analysis record is
[`docs/implementation/milestone-2-criterion-4-implementation-and-evidence.md`](../../docs/implementation/milestone-2-criterion-4-implementation-and-evidence.md).

## Contents

| Path | Purpose |
|---|---|
| `environment_before.txt` | Tree/commit/diff/source hashes, toolchain, kernel, CPU, governor, loadavg, JACK/PulseAudio processes/scheduling, ALSA/PulseAudio/JACK topology before measurement |
| `environment_after.txt` | Same state captured after measurement |
| `topology_during_jack.txt` | Topology captured while the primary JACK probe was running (live CPAL JACK client port connections and Scarlett ALSA hardware parameters) |
| `topology_during_pulseaudio.txt` | Topology captured while the secondary PulseAudio probe was running (`jack_out` RUNNING and JACK graph connections) |
| `logs/jack_primary_probe.log` | Primary JACK 48 kHz/512 probe: 10 repetitions × 10 s × strict/stress × controller/stream (40/40 PASS) |
| `logs/pulseaudio_probe_default_256.log` | Secondary PulseAudio default-rate/256-hint probe: 38 clean repetitions + 2 preserved warm-up CPAL BackendError failures (test exits 101; raw failure preserved) |
| `logs/jack_uninstrumented.log` | Uninstrumented public-API confirmation on JACK 48 kHz/512: 3 repetitions × 10 s × strict/stress × controller/stream (12/12 PASS) |
| `logs/pulseaudio_uninstrumented.log` | Uninstrumented public-API confirmation on PulseAudio default/256: 12/12 PASS |
| `logs/jack_lifecycle_probe.log` | Host JACK lifecycle/recovery/invalid-config probe (`callback-probe` build) |
| `logs/jack_lifecycle_hardware.log` | Host JACK lifecycle/recovery/invalid-config uninstrumented public-API test |
| `logs/pulseaudio_lifecycle_probe.log` | Host PulseAudio lifecycle/recovery/invalid-config probe |
| `logs/pulseaudio_lifecycle_hardware.log` | Host PulseAudio lifecycle/recovery/invalid-config uninstrumented public-API test |
| `qa_logs/` | Independent QA raw logs (workspace/release tests, QA JACK 40/40 probe, uninstrumented/lifecycle runs, PulseAudio spot-checks, topology snapshot) |
| `SHA256SUMS.txt` | SHA-256 of every other file in this directory (including QA logs) |

## Exact final verification commands and results

Run from the repository root on the system toolchain **rustc/cargo 1.101.0**
(the repo pins `1.100.1`, but `rustup` is unavailable in this environment).

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --locked` | PASS |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p nes-audio-output --all-targets --features callback-probe --locked -- -D warnings` | PASS |
| `cargo test --workspace --locked --no-fail-fast` | **401 passed, 0 failed, 5 ignored** |
| `cargo test --release -p nes-audio-output -p nes-engine --locked --no-fail-fast` | **102 passed, 0 failed, 4 ignored** |

## Workload hashes

| Workload | Fixture SHA-256 | Compiled timeline content hash | Compilation identity hash | Ops | Loop range |
|---|---|---|---|---|---|
| strict (normal) | `83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d` | `65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1` | `02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80` | 633 | `(1193181, 2416193)` |
| stress (derived) | `1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78` | `28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92` | `6fc9e9deba76dac2baaa6110682f827c7a4a9e27be99bdd49bc04cb3fdb1cd48` | 3141 | `(0, 1909090)` |

Both are compiled with the production compiler, `BandLimitedBox4` rendering,
`loop_enabled=true`, and `TimelineContextFactory` preparation. They are
representative/derived C4 fixtures, **not** the full NFR §1 standard/stress
fixtures.

## Reproduction (one ignored hardware test per invocation, sequentially)

`tests/hardware.rs` is a separate process from the lib-test probe binary. Run
exactly one ignored hardware test at a time with `--test-threads=1`; do not run
concurrent builds, audio clients, or other measurements during an armed window.

Prebuild release binaries first:

```bash
cargo test --release -p nes-audio-output --features callback-probe --lib --locked --no-run
cargo test --release -p nes-audio-output --test hardware --locked --no-run
```

### Primary JACK probe (48 kHz / 512 frames)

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

### Secondary PulseAudio probe (device default 48 kHz, buffer hint 256)

```bash
CHIPCOMPOSER_PROBE_DEVICES='PulseAudio Sound Server' \
CHIPCOMPOSER_PROBE_WORKLOADS='strict,stress' \
CHIPCOMPOSER_PROBE_PATHS='controller,stream' \
CHIPCOMPOSER_PROBE_BUFFER_FRAMES=256 \
CHIPCOMPOSER_PROBE_REPETITIONS=10 \
CHIPCOMPOSER_PROBE_DURATION_MS=10000 \
CHIPCOMPOSER_PROBE_WARMUP_MS=2000 \
cargo test --release --locked -p nes-audio-output --features callback-probe --lib \
  -- --ignored --exact probe::tests::cpal_representative_workload_baseline \
  --nocapture --test-threads=1
```

Note: the preserved run in `logs/pulseaudio_probe_default_256.log` exited 101
because 2 of 40 stress repetitions observed warm-up CPAL `BackendError`
callbacks (332 and 55, kind code 10, armed window zero) and the hardened
harness fails any dirty run. This is intentionally retained as observed
secondary-backend instability; it is not averaged away or hidden.

### Uninstrumented public-API confirmation

```bash
CHIPCOMPOSER_HARDWARE_DEVICES='JACK Audio Connection Kit' \
CHIPCOMPOSER_HARDWARE_WORKLOADS='strict,stress' \
CHIPCOMPOSER_HARDWARE_PATHS='controller,stream' \
CHIPCOMPOSER_HARDWARE_SAMPLE_RATE=48000 \
CHIPCOMPOSER_HARDWARE_BUFFER_FRAMES=512 \
CHIPCOMPOSER_HARDWARE_REPETITIONS=3 \
CHIPCOMPOSER_HARDWARE_DURATION_MS=10000 \
CHIPCOMPOSER_HARDWARE_WARMUP_MS=2000 \
cargo test --release --locked -p nes-audio-output --test hardware \
  -- --ignored --exact uninstrumented_hardware_workload_baseline \
  --nocapture --test-threads=1
```

For PulseAudio use `CHIPCOMPOSER_HARDWARE_DEVICES='PulseAudio Sound Server'`,
omit `CHIPCOMPOSER_HARDWARE_SAMPLE_RATE`, and set
`CHIPCOMPOSER_HARDWARE_BUFFER_FRAMES=256`.

### Host lifecycle/recovery/invalid-config

```bash
CHIPCOMPOSER_PROBE_DEVICES='JACK Audio Connection Kit' \
cargo test --release --locked -p nes-audio-output --features callback-probe --lib \
  -- --ignored --exact probe::tests::cpal_driver_lifecycle_recovery_and_invalid_config \
  --nocapture --test-threads=1

CHIPCOMPOSER_HARDWARE_DEVICES='JACK Audio Connection Kit' \
cargo test --release --locked -p nes-audio-output --test hardware \
  -- --ignored --exact host_dependent_lifecycle_recovery_and_invalid_config \
  --nocapture --test-threads=1
```

Use `PulseAudio Sound Server` in the same environment variable for the
secondary device.

## Environment and topology summary

- Host: Arch Linux, kernel `7.3.10-rt2-arch1-1-rt`, AMD Ryzen 7 5700U, 16
  logical CPUs, `powersave` governor (all CPUs), loadavg at primary start
  `3.61 4.95 4.83` and after measured window `0.40 1.31 3.03`.
- Toolchain: system `rustc 1.101.0` / `cargo 1.101.0`; `rust-toolchain.toml`
  pins `1.100.1`, but `rustup` is unavailable. Pinned-toolchain verification
  was not performed.
- CPAL 0.18.2 default features: ALSA host only (`cpal_available_hosts:
  ["ALSA"]`); “JACK Audio Connection Kit” and “PulseAudio Sound Server” are
  ALSA plugin PCMs.
- JACK path during primary run: JACK2 1.9.22 `jackd -dalsa -dhw:Gen -r48000
  -p512 -n2`; Scarlett Solo 4th Gen card 0; `/proc/asound/card0/pcm0p/sub0/`
  showed `S32_LE`, 2 channels, 48000 Hz, period 512, buffer 1024; CPAL's JACK
  client ports `out_000/out_001` connected to `system:playback_1/2` in
  `topology_during_jack.txt`.
- PulseAudio path during secondary run: PulseAudio 17.0-134 default sink
  `jack_out` (`module-jack-sink`, float32le 2ch 48000 Hz) RUNNING, connected via
  `PulseAudio JACK Sink:front-left/right` to `system:playback_1/2`.
- Scheduling: `jackd` pid 1402 and `pulseaudio` pid 1023 ran as `SCHED_OTHER`
  (RTPRIO 0); CPAL `realtime` feature was not enabled. No hard-real-time
  scheduling claim.
- Upstream requirement for a reproducible run: record the tree/diff/source
  hashes, `Cargo.lock` hash, toolchain, kernel/CPU/governor/loadavg, audio
  process/scheduling state, topology before/during/after, and exact env/command.
  `environment_before.txt`, `environment_after.txt`, and the two
  `topology_during_*.txt` files here serve that purpose for this measurement.


## Independent QA and owner closure

- Independent QA report:
  [`docs/implementation/milestone-2-criterion-4-independent-qa.md`](../../docs/implementation/milestone-2-criterion-4-independent-qa.md)
  — **QA VERDICT: PASS (technical criteria met)**, with independent raw logs in
  `qa_logs/` (including `qa_logs/jack_primary_probe.log`, SHA-256
  `b6939b352ef75e4b1626146b2a6f5f13109425e1c5a48b0fc71bb4e41db56386`,
  reproducing 40/40 clean JACK repetitions).
- Owner approved the §10 baseline/scope on 2026-12-26 in
  [`docs/implementation/milestone-2-owner-decisions.md`](../../docs/implementation/milestone-2-owner-decisions.md)
  §6. Criterion 4 is PASS within that documented scope; M2 overall remains not
  accepted and Criterion 5 remains separate.
