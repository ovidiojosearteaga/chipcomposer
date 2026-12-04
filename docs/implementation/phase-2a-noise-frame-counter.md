# Phase 2A — Noise Channel and Frame Counter

**Date:** 2026-12-03
**Scope:** Next headless APU trace increment after Phase 1E.
**Status:** **Complete for the declared prototype scope.** This remains a
pre-gate trace/fallback APU. ADR-006, external ROM/emulator conformance, mixer,
PCM, and hardware-accuracy claims remain open.

## 1. Implemented

### 1.1 Hardware facts (`nes-hardware`)

- Added the exact NTSC/PAL noise period tables and
  `noise_period_cpu_cycles(region, index)`.
- Added `FrameMode`, `FrameCounterEvent`, and exact NTSC/PAL four-step and
  five-step event tables, including IRQ and wrap events.
- Export tests cover all table values, event positions, flags, and wrap points.

### 1.2 Noise channel (`nes-apu`)

- `$400C` control: halt/envelope loop, constant-volume select, volume/envelope
  divider.
- `$400E` period/mode: 4-bit period index and normal/short LFSR mode; the mode
  change does not reset the LFSR.
- `$400F` length index: loads the length table only when `$4015` bit 3 is set and
  starts the envelope.
- 15-bit LFSR with normal feedback `bit0 XOR bit1` and short feedback
  `bit0 XOR bit6`; output gated by length and LFSR bit 0.
- Noise envelope and length counter use the existing envelope/length behavior.
- `$4015` status bit 3 reports a nonzero noise length; disabling clears it.
- Deterministic reset policy: LFSR starts at 1. The documentation conflict about
  physical power-up LFSR state is explicitly labeled; this is not a physical
  conformance claim.
- Period writes reset the noise timer phase in this skeleton; mode changes do
  not reset the LFSR.
- Added public `NoiseState`/`NoiseLfsrMode` debug snapshots.

### 1.3 Frame counter (`nes-apu`)

- Automatic quarter/half frame sequencing driven by the exact region/mode event
  tables.
- `$4017` writes are delayed by the documented 3/4-cycle phase-dependent window.
  This skeleton uses a deterministic policy: 4 cycles when the APU half-cycle
  phase is 0, otherwise 3 cycles.
- M=1 (five-step/external synchronization) applies immediate quarter+half clocks
  when the delayed write takes effect.
- Frame IRQ assertion at the documented four-step positions, IRQ inhibit, and
  IRQ clear on `$4017` inhibit write.
- `$4015` bit 6 reports and clears the pending frame IRQ. DMC IRQ bit 7 remains
  zero until DMC lands.
- Added public `FrameCounterState` debug snapshot and re-exported `FrameMode`.

### 1.4 APU integration

- `ApuDigitalState` now includes noise and frame-counter state.
- `advance_to` splits channel advancement at exact frame events instead of
  applying frame clocks only at the final target cycle.
- Register support now includes `$400C`, `$400E`, `$400F`, and `$4017`.
- `$4015` write/read handles the noise enable/status bit and frame IRQ.
- Existing pulse/triangle behavior and reference traces remain green.

## 2. Tests

New tests:

- `nes-hardware`: noise period tables, frame event tables/flags/wrap.
- `nes-apu` unit tests: normal 32,767-step LFSR cycle, short 93-step reset cycle,
  mode-change LFSR preservation, output gating, region period selection,
  frame-sequence wrap, delayed write, IRQ inhibit.
- `crates/nes-apu/tests/noise_frame_counter_trace.rs`:
  - noise LFSR/output checkpoints for the first 15 shifts;
  - short-sequence length;
  - noise length/halt/enable/status;
  - NTSC/PAL noise periods;
  - NTSC frame events and frame-IRQ read-clear;
  - PAL event positions;
  - IRQ inhibit;
  - M=1 immediate quarter/half clocks and no IRQ;
  - 3/4-cycle delayed-write phase policy.

Existing pulse/triangle and domain tests remain green.

## 3. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **150 passed, 0 failed, 1 ignored** (golden regeneration helper). |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed: advisories, bans, licenses, sources all ok. |

No external ROM/emulator trace corpus, audio device, mixer, PCM, DMC, or real
hardware was run.

## 4. Retained limitations and uncertainty

- The initial LFSR state is a deterministic skeleton policy, not a physical
  power-up claim; the documentation conflict is recorded in `docs/01`.
- The 3/4-cycle `$4017` write delay uses a phase-derived skeleton policy, not a
  full physical write-timing model.
- Frame event ordering when a delayed write coincides with an event is a
  deterministic implementation choice, not an external-conformance claim.
- M=1 short-mode entry can produce either the 31- or 93-step cycle depending on
  LFSR state; only the reset-state 93-step case is directly traced.
- Earliest letterless RP2A03 periodic-noise variant differences are not
  supported.
- DMC, mixer, resampler, PCM rendering, and external conformance remain absent.

## 5. Next

Continue Phase 2A with DMC output/reader/loop/IRQ plus the nonlinear mixer and
integer PCM trace path, or begin Phase 2B sequencing after the owner/freeze
decisions are recorded. The APU remains a trace/fallback path until ADR-006 is
resolved.
