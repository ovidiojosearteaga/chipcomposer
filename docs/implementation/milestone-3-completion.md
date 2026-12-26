# Milestone 3 Completion Report — M4 Handoff

**Date:** 2026-12-26
**Scope:** Owner-authorized completion of Mandatory Milestone 3 (roadmap Phase 3 —
Audio Core and Domain integration) using the existing Phase 3 implementation and
the recovery audit at `milestone-3-recovery-audit.md`.
**Authorization exception:** The owner explicitly authorized continuing M3
implementation while Milestone 2 remains blocked. M2 status, criteria, fixtures,
and the M2 DMC comparator were not changed. M2 remains **BLOCKED / not accepted**.

## 1. Implemented changes

### 1.1 Compiler and effect execution (`crates/nes-engine`)

- Added `src/effect.rs`: versioned engine-owned `EffectExecutionRegistry`,
  `EffectDescriptor`, and explicit `EffectExecution` behavior (`PitchSlideUp`,
  `PitchSlideDown`, `PitchBend`, `SetVolume`). The compiler dispatches on the
  registry descriptor instead of hardcoding effect-ID matches. Unknown effects,
  operand mismatches, channel mismatches, and missing effect instruments fail
  closed. Registry version and deterministic content hash are included in
  compilation identity.
- `src/compiler.rs`:
  - `CompilationRequest` now carries the injected exact `DriverProfile` and
    project revision; `compile_song` takes `&EffectExecutionRegistry` plus asset
    bytes. Driver reference mismatch, revision mismatch, and driver capability
    errors (`validate_against_driver`) are typed compile errors.
  - Added `CompiledMetadata` (song, region, refresh, full duration, loop range,
    compiler/effect/driver versions, diagnostics) and expanded
    `CompilationIdentity` with effect-registry version/hash and driver profile
    version/hash plus explicit optional driver source/binary hashes (`None`,
    never fabricated).
  - Fixed pulse and triangle timer-high writes to preserve the shared
    length-counter load bits. Replaced the triangle timer write that incorrectly
    targeted noise registers (`$400C/$400D`) with correct `$400A/$400B` writes.
  - Fixed macro pitch/arpeggio restoration when an offset returns to zero.
  - Effect timing is descriptor-driven: `Sustained` effects execute per tick;
    `Immediate`/`OneShot` effects execute only on the row trigger tick.
  - Added explicit warning diagnostic for relative driver-level volume
    operations with no strict direct-engine mapping instead of silently
    approximating them.
  - DMC compilation validates 64-byte address alignment and length-register
    range and reports the actual overlapping/overflowing sample ID.
  - Removed timeline truncation after a selected loop boundary. The full song
    remains compiled; the engine loops only the selected range when loop
    playback is enabled. Order/pattern-local, section, and song scopes compile
    with `Order > Section > Song` precedence.
- `src/timeline.rs` / `src/context.rs`: timelines preserve operations after a
  loop boundary; loop-enabled playback wraps within `[start, end)` and skips
  later operations, while disabling loop playback reaches the preserved tail.
- `src/controller.rs`: added `ReplaceErrorKind::{QueueFull, Busy}`; the mock
  controller now models transport commands, bounded event replacement, queue
  overflow counting, and stale/cancelled/installed cancellation outcomes.

### 1.2 Audio output / real-time controller (`crates/nes-audio-output`)

- Added callback-safe `DeviceErrorState` mapping CPAL errors to
  `DeviceErrorCode::{StreamError, Xrun, DeviceUnavailable, DeviceChanged}` with
  error/xrun counters; controller/stream expose `device_error()`,
  `xrun_count()`, `callback_error_count()`, and `queue_overflow_count()`.
- Added host callback latency observation (`last_callback_latency_ns`) and
  documented its measurement boundary (CPAL callback-to-playback timestamp
  estimate only; excludes physical DAC/device latency).
- `CpalPlaybackController` now reconciles installed generations so repeated
  replacement works, reserves generations (`Reserved`/`Queued` state), returns
  `QueueFull` with context+permit ownership when the bounded replacement queue
  is full, and emits observable `Underrun`, `DeviceChanged`, `EngineError`, and
  `QueueOverflow` events.
- Added control-thread `recover_device` rebuild API using `Seek` with
  `ResetVoices` at the last acknowledged cycle followed by `Pause`; unknown
  devices fail closed with `AudioOutputError::NoDevice`. Physical device
  recovery remains host-dependent and unexecuted here.
- Preserved bounded queues, deferred retirement, and off-RT reclamation.

### 1.3 Fixtures, tests, and example

- Added `crates/nes-engine/tests/fixtures/m3/strict_project.json` derived from
  the canonical all-entity fixture (domain fixture untouched) with reused
  patterns, all four strict effects including `volume.set`, macros, groove,
  all loop scopes, DMC memory/placement, and a tail section after the loop
  boundary.
- Added `crates/nes-engine/tests/fixtures/m3/semantic_gap_corpus.json`: explicit
  direct-vs-exported semantic-gap fixture corpus with hardware/driver
  assumptions, disposition owners/statuses, and no fabricated target traces.
- Added/expanded tests:
  - `nes-engine/tests/compiler.rs` — register-level assertions for effects,
    macros/release, groove timing, loop scopes/tail preservation, DMC writes,
    timer length bits, driver/registry fail-closed behavior, identity
    provenance, driver limits, pattern truncation.
  - `nes-engine/tests/controller.rs` — repeated generation-safe replacement,
    stale permits, bounded queue saturation/recovery, transport parity.
  - `nes-engine/tests/engine.rs` — loop tail behavior and deterministic
    `ResetVoices` recovery policy.
  - `nes-engine/tests/semantic_gap.rs` — executes every corpus fixture, verifies
    no parity claim, and asserts explicit missing/blocked exported states.
  - `nes-engine/tests/public_consumer.rs` — public-API-only consumer workflow
    (compile, controller replacement/commands, offline render, save/reload,
    deterministic recompile).
  - `nes-audio-output/src/controller.rs` — normal/repeated replacement,
    deferred retirement without callback destruction, allocation-counter zero
    steady-state allocations across replacement/retirement/commands, replacement
    and command queue saturation/recovery, callback error/xrun/latency
    observability, recovery failure path, mock-vs-CPAL control parity, and
    direct-vs-CPAL callback PCM trace parity for identical compiled input.
- Added runnable public-API example:
  `crates/nes-engine/examples/play_song.rs`
  (`cargo run -p nes-engine --example play_song --locked`).

### 1.4 Documentation

- Added this completion report.
- Updated `docs/implementation/README.md` M3 status row/note and recorded the
  owner-authorized M3 continuation exception without changing M2 status.

## 2. Acceptance criteria A1–A4

| Criterion | Status | Evidence |
|---|---|---|
| **A1** Public external-consumer test uses no private types. | **MET** | `crates/nes-engine/tests/public_consumer.rs` is an integration-test crate using only public `nes-domain`/`nes-engine` APIs (`ProjectStore`, `validate_integrity`, `compile_song`, `EffectExecutionRegistry`, `TimelineContextFactory`, `MockPlaybackController`, `PlaybackController`, `render_offline`). It exercises compilation, controller replacement/commands, manual stepping, offline rendering, save/reload, and deterministic identity/hash equality. The runnable example uses only public APIs as well. |
| **A2** Reused patterns/instruments/DMC and all initial strict effects compile correctly. | **MET** | `crates/nes-engine/tests/compiler.rs` asserts exact register writes/cycles for reused pattern triggers across order/section reuse, instruments (pulse/triangle/noise/DMC), macros with loop/release points, groove absolute row-ordinal timing, DMC register writes/memory image, `volume.set` immediate timing, sustained `pitch.slide_up`/`slide_down`/`pitch.bend`, and pulse/triangle timer-length bits. `semantic_gap.rs` re-executes supported cases against the strict fixture. |
| **A3** Snapshot replacement/retirement passes allocation/queue-saturation tests. | **MET** | `nes-audio-output` tests exercise the actual `ControllerShared`/callback path: repeated generation-safe replacement; deferred retirement when the retirement queue is full with zero callback destruction and control-thread reclamation; `allocation_counter` zero allocations across callback processing with replacement, retirement, and command draining; replacement-queue `QueueFull` ownership return/retry recovery; command-queue saturation/overflow/recovery; mock controller repeated replacements and saturation. |
| **A4** Direct/exported semantic gaps have explicit fixtures and owners; no hidden parity claim. | **MET** | `crates/nes-engine/tests/fixtures/m3/semantic_gap_corpus.json` plus `tests/semantic_gap.rs`. The corpus explicitly records hardware/driver assumptions, direct checks, missing target-trace status, owners, disposition status, and approval basis for 12 cases covering effects, macros, groove, reuse/truncation, loop scopes/tail, DMC, hardware sweep, custom effect rejection, nested loop scopes, and pattern truncation. Every case asserts `compare_traces(direct, None) == MissingTarget`, no target hash, and no fabricated external reference. The corpus is explicitly labeled self-generated own deterministic expectations, not independent validation. |

Additional checks: mock-vs-CPAL parity and direct-vs-CPAL callback PCM parity
use the same compiled strict input; physical-device validation is explicitly
separated from these deterministic software tests.

## 3. Commands executed and results

All commands were run from the repository root on 2026-12-26.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **Passed** |
| `cargo check --workspace --locked` | **Passed** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **Passed** |
| `cargo test --workspace --locked --no-fail-fast` | **350 passed, 1 failed, 1 ignored**. The only failure is the pre-existing, unrelated M2 exact rsemu comparator: `nes-apu --test m2_rsemu_dmc_reference::chipcomposer_dmc_output_status_and_request_trace_matches_rsemu_reference` (`crates/nes-apu/tests/m2_rsemu_dmc_reference.rs:1233`, 115 exact mismatches). It was not modified or normalized. All M1/M3/GUI/other APU/domain/engine/output test targets passed. |
| `cargo test -p nes-engine -p nes-audio-output --locked --no-fail-fast` | **Passed** (all M3 engine/audio-output tests: 13 compiler, 10 controller, 13 engine, golden/M2 fixtures, public consumer, semantic gap, 15 audio-output unit, 7 output integration). |
| `cargo test --release -p nes-engine -p nes-audio-output --locked --no-fail-fast` | **Passed** (release-mode real-time/allocation, replacement/queue, parity, compiler, fixture tests). |
| `cargo run -p nes-engine --example play_song --locked` | **Passed**; produced compiled snapshot, installed mock snapshot, 2048 playback/offline frames with matching PCM, save/reload, and explicit `Err(Full)` saturation behavior. |

## 4. Remaining limitations and unverified behavior

- **M2 remains BLOCKED / not accepted**; the exact M2 DMC comparator failure is
  visible and unchanged. M3 implementation was authorized as an explicit
  exception; this report does not accept M2 or weaken M2 criteria.
- **No physical CPAL device test** was available in this environment. Real
  device playback, physical device-loss/reconfiguration, host xrun timing, and
  hardware callback deadlines remain unverified; only deterministic software
  controller/callback/format/error/latency-observation paths and the
  `recover_device` failure path were exercised. `recover_device` host behavior
  and real-device latency require reference-hardware validation.
- **No approved target driver or exported trace exists.** Driver source/binary
  hashes are recorded as `None`; strict exported parity remains blocked and no
  `Match` parity claim is made. The FamiStudio candidate remains provisional and
  unapproved; hardware-sweep and nested-loop driver gaps remain explicit pending
  gate items.
- **Driver-level relative volume** (`VolumeOperation::DriverOffset`) has no
  strict direct-engine mapping; it is explicitly diagnosed as ignored, not
  silently approximated.
- **DMC placement selection** uses the first declared placement for the active
  region; full driver-bank/layout mapping remains an export/driver concern.
- **Direct/exported fixtures are self-generated deterministic checks**, not
  external/reference validation. Independent emulator/hardware validation and
  reference-trace comparison remain future work.
- Existing `docs/16-api-contracts.md` proposed driver-provenance/hash fields
  require export/driver approval to populate real source/binary hashes; the
  implementation records `None` explicitly rather than inventing provenance.

## 5. Exact M4 handoff readiness

**M3 implementation acceptance criteria A1–A4 are met with the deterministic
in-repo evidence above.** The public compiler/effect-registry/snapshot/
controller APIs, mock/CPAL controller contract, bounded queue/replacement/
retirement behavior, fixture corpus, and runnable example are ready for M4
consumption against `MockPlaybackController` and the headless engine APIs.

**Readiness status: READY FOR M4 MOCK-BACKED HANDOFF; NOT READY FOR PRODUCTION
STRICT EXPORT OR PHYSICAL-DEVICE VALIDATION.** M2 remains BLOCKED/not accepted,
Phase 0 driver/profile/license/device gates remain open, and M4 entry itself
still requires the owner's roadmap/governance authorization. M4 must not treat
M3 as a production-driver or strict-export baseline, and must not re-open or
relax M2 acceptance criteria.
