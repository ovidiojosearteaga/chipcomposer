# Phase 2A — DMC, Mixer, and Integer PCM

**Date:** 2026-12-03
**Scope:** Complete the remaining Phase 2A APU primitive after noise/frame
counter.
**Status:** **Complete for the declared prototype scope.** Pre-gate
trace/fallback APU; no external ROM/emulator conformance or ADR-006 approval.

## 1. Implemented

### 1.1 DMC

- NTSC/PAL DMC rate tables and `dmc_rate_cpu_cycles`.
- `$4010` IRQ/loop/rate control, `$4011` direct 7-bit load, `$4012` address
  decoding (`$C000 + 64A`), `$4013` length decoding (`16L+1`).
- `$4015` DMC enable/status: bit 4 bytes remaining; bit 7 sample-end IRQ, cleared
  by a status read.
- 7-bit output level with conditional ±2 deltas: subtract only at level ≥2, add
  only at level ≤125, otherwise unchanged; no wrap/saturation.
- Byte buffer, eight-bit output shift, empty-buffer silence, loop reload, and
  reader address wrap from `$FFFF` to `$8000`.
- Nonblocking `DmcMemory` trait, `DmaObserver` notification hook, and
  `NullDmcMemory`/`NullDmaObserver` defaults.
- `Apu` is generic over `DmcMemory`/`DmaObserver`; `Apu::new` keeps the existing
  simple constructor, `Apu::with_dmc_memory` injects custom hooks.

### 1.2 Nonlinear mixer

- Versioned integer fixed-point implementation of the documented nonlinear pulse
  and TND formulas (`MIXER_VERSION = 1`).
- Inputs: pulse 1/2, triangle, noise `0..=15`, DMC `0..=127`.
- Silence maps to exactly zero; canonical output is signed 16-bit mono.
- Fixed-point result is within a small documented unit tolerance of the
  floating-point reference formula.

### 1.3 PCM rendering

- `Apu::render_mono_frames` renders canonical mono `i16` frames.
- Exact rational CPU-cycle phase accumulator based on the region clock and
  selected sample rate; no per-crate floating rounding.
- `Apu::sample_rate`/`set_sample_rate`, default 44,100 Hz.
- Output is invariant under arbitrary output block partitioning.
- `Apu::with_dmc_memory_and_sample_rate` configures custom DMC hooks and rate.

### 1.4 Trace/PCM fixture harness

- Added a versioned JSON register-log fixture
  (`crates/nes-apu/tests/fixtures/representative_trace_v1.json`) with region,
  sample rate, DMC memory, writes, frames, and PCM SHA-256.
- The harness applies the register log, renders canonical PCM, and checks the
  little-endian `i16` digest.
- This is a self-golden regression fixture, not an external conformance corpus.

## 2. Tests

New/updated:

- DMC unit tests: address/length encoding, direct load, conditional delta,
  non-loop IRQ, loop reload, reader wrap.
- DMC APU tests: status/IRQ read-clear, custom memory/observer, direct load
  contribution to PCM.
- Mixer tests: silence, documented formula tolerance, monotonicity, maximum
  levels.
- PCM tests: block-partition invariance, silence, pulse/DMC contribution, and
  one-second rational phase coverage.
- Golden trace fixture test.
- Existing pulse/triangle/noise/frame-counter/domain tests remain green.

## 3. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **169 passed, 0 failed, 1 ignored**. |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed earlier for the same dependency set. |

## 4. Retained limitations

- DMC memory is fetched synchronously when the output unit needs a byte; the
  reader does not model arbitrary CPU read schedules or full DMA stalls. The
  `DmaObserver` reports a fixed 4-cycle hook only as an observation.
- No CPU bus/DMA stall integration, OAM DMA interaction, or game-cycle proof.
- No band-limiting/resampling/filter stage yet; PCM is the direct nonlinear
  mixer output at the requested canonical sample rate. `nes-audio-output` is not
  implemented.
- No external ROM/emulator trace or PCM conformance claim.
- DMC loop/IRQ coverage is documented-model regression, not hardware capture.

## 5. Next

Phase 2B: headless sequencer/renderer and a bounded real-time context, followed
by the CPAL adapter only after dependency/device gates are reviewed.

## 6. Milestone 2 remediation addendum (2026-12-22)

The original report above records the 2026-12-03 prototype state; its DMC IRQ,
output-unit, and fixed-stall-observer descriptions are historical and are
superseded by the bounded remediation described in
[`../review/milestone-2-remediation-report.md`](../review/milestone-2-remediation-report.md).
The remediation corrected DMC eight-bit LSB-first consumption, status-read and
IRQ-clear behavior, buffered output on disable/re-enable, and observer scope.
It added regression tests for fetch-event timestamps under batched advancement,
empty-buffer intervals, address wrap, and NTSC/PAL edges. The observer now
reports modeled APU-side sample-reader fetches only; it is not a CPU/DMA stall
model. A subsequent owner-authorized correction clocks the DMC timer only on
the existing every-second-CPU-cycle APU phase grid and preserves the current
countdown on `$4010` writes; focused odd/even phase and rate-change tests pass.
The exact rsemu comparison still reports 115 discrepancies. The owner
authorized a complete exact refresh of the v1/v2 engine composition PCM,
checkpoint, and provisional Box4 own-goldens without changing their schedules;
the refreshed tests pass locally and are not an independent reference. The M2
independent digital-reference and representative-composition gates remain
unresolved; no hardware-conformance or analog/console-identity claim is made.
