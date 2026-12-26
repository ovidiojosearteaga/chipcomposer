# Phase 3 — Domain→Engine Prototype Integration

**Date:** 2026-12-03
**Scope:** Compile canonical project songs into immutable engine timelines, add
identity/content hashes, checkpoint/replay seek, mock and CPAL-backed playback
controllers, parity scaffolding, and a public headless consumer workflow.
**Status:** Historical prototype integration record. The owner-authorized
2026-12-26 M3 completion update, A1–A4 evidence, commands, and remaining gates
are recorded in [milestone-3-completion.md](milestone-3-completion.md). M2
remains BLOCKED/not accepted; physical-device and strict target/export parity
remain unverified.

> **Post-audit status (2026-12-04, historical):** Phase 3 remains a pre-gate prototype. The
> owner decisions keep driver content, effect-execution registry semantics, and
> audio engine execution/scheduling provisional. The compiler currently
> validates only structural integrity, does not consult a `DriverProfile` or
> effect-execution registry, and hardcodes four initial effects.
> `CompilationIdentity` is not a target/parity or export cache key. These are
> documented limitations, not a frozen contract. No Phase 3 stability claim is
> made.
>
> **2026-12-26 update:** The owner-authorized M3 implementation now injects
> `DriverProfile`/`EffectExecutionRegistry`, records provisional provenance, and
> is documented in [milestone-3-completion.md](milestone-3-completion.md). M2
> remains BLOCKED/not accepted and physical-device/strict target-export parity
> remain unverified.

## 1. Implemented

### 1.1 Domain→engine compiler

- Added `compile_song(project, request, assets)` in `nes-engine`.
- Traverses songs, sections, order rows, pattern references, pattern rows, and
  the tick groove.
- Uses exact rational CPU-cycle/tick accumulation from the region clock and
  standard NTSC 60 Hz / PAL 50 Hz refresh (or an explicit override).
- Compiles:
  - pulse 1/2 notes, duty, constant/envelope volume, length, sweep;
  - triangle notes, linear counter/control, length;
  - noise notes, LFSR mode/period, volume/envelope, length;
  - DMC notes, rate, loop, initial level, sample address/length, DMC enable;
  - shared/reused patterns and instruments;
  - initial strict effects `pitch.slide_up`, `pitch.slide_down`, `pitch.bend`,
    and `volume.set`;
  - instrument volume/duty/arpeggio/pitch macro sequences, including loop and
    release points;
  - order, section, and song loop scopes compiled to a timeline loop range,
    with unreachable later sections truncated at the loop end.
- DMC samples are selected by active region and copied into an immutable
  preloaded memory image. Missing assets/variants/placements, illegal lengths,
  and overlaps are typed compile errors.
- Added `CompilationIdentity` with project revision, compiler version, hardware
  model, driver reference, timeline hash, and full content hash.
- Added `CompiledSong` as an immutable identity+timeline+diagnostics object.

### 1.2 Playback controller surface

- Added `compare_traces` scaffolding: a missing target trace reports
  `MissingTarget` and never claims parity; matching/diverging target traces are
  explicit.
- Added seek policies: `ResetVoices` and deterministic `ReplayFromStart`
  reconstruction. Replay seek matches play-through APU state in tests.
- Added opaque full context checkpoints (`TimelineCheckpoint`) capturing APU,
  transport/render state; restore resume is PCM/state identical in tests.
- Added a mockable `PlaybackController` contract with:
  - bounded command submission;
  - replacement reservation/generation handling;
  - install/cancel outcomes;
  - coalesced `PlaybackUiState`;
  - bounded important-event draining.
- Added `MockPlaybackController` with scripted state, command recording,
  full-queue injection, event injection, and replacement bookkeeping.
- The mock is thread-safe and CPAL-free; it is the GUI test seam.
- Added `CpalPlaybackController` in `nes-audio-output`: CPAL stream, bounded
  command queue, generation-safe replacement queue, retirement/reclamation
  queue, callback event channel, atomic position/transport, and device-error
  flag. Replacement swap/cancel/retirement are unit-tested, including deferred
  retirement when the reclamation queue is full. Real-device playback and
  device-loss/xrun recovery were not executable here.

### 1.3 Public headless consumer workflow

- Added a public-API test that:
  - loads the all-entity project fixture through `ProjectStore`;
  - validates it;
  - compiles song 2 into a timeline;
  - renders band-limited PCM;
  - saves and reloads the project;
  - recompiles and verifies identity/timeline determinism.
- Added compiler tests for all-entity compilation, missing DMC assets, and a
  custom-refresh song.

### 1.4 Explicit semantic gaps

- Unknown/custom effects are rejected by the strict compiler subset.
- No target-driver encoding or real exported-trace fixture exists yet; the
  parity comparator intentionally reports `MissingTarget` until a target trace
  is supplied. No parity claim is made.
- Timelines truncate unreachable sections after a selected loop end; this is
  musically correct for the loop but means a later section is not compiled into
  that looped snapshot.
- Real-device playback, device-loss/xrun recovery, and latency baselines were
  not executed. Retirement queue overflow handling is a residual RT risk.
- Target-driver encoding and an exported trace corpus remain absent; the parity
  comparator reports `MissingTarget` until one exists.

## 2. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **210 passed, 0 failed, 1 ignored**. |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed for the current dependency set. |

## 3. Retained limitations / Mandatory Milestone 3 gaps

- The initial strict effect set is limited to four named effects; broader
  effect registry execution remains open.
- No target `DriverProfile`/ABI encoding, exported-driver fixture, or
  direct-vs-exported semantic comparison.
- Real CPAL device playback, device-loss/xrun recovery, and latency baselines
  were not executable in this environment.
- Retirement-queue overflow is deferred to an owned slot and retried on the
  callback until control-thread reclamation has capacity; the deferred context
  remains callback-owned until then.
- Loop scopes are compiled for order/section/song; later unreachable sections
  are truncated. Pattern-local playback scopes remain a transport concern.
- No GUI integration or public application workflow.
- The compiler uses standard refresh/region assumptions and must be revisited
  when the driver profile is approved.
- No external ROM/emulator or target-driver conformance claim.

## 4. Next

Expand Phase 3 with the remaining effect-registry execution and a real
direct-vs-target-driver fixture corpus; run CPAL device-loss/xrun/latency tests
on reference hardware.
Phase 4 GUI work can begin against the mock controller only after the controller
and compiler contracts are reviewed.
