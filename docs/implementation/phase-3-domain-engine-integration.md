# Phase 3 — Domain→Engine Integration (Initial Slice)

**Date:** 2026-12-03
**Scope:** Compile canonical project songs into immutable engine timelines, add
identity/content hashes, a mockable playback controller surface, and a public
headless consumer workflow.
**Status:** **Initial Phase 3 slice complete for the declared prototype scope;
Mandatory Milestone 3 is NOT fully met.** Instrument macros, target-driver
parity, checkpoint seek, and the real playback controller remain open.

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
  - a supported whole-song loop when its target is the first row.
- DMC samples are selected by active region and copied into an immutable
  preloaded memory image. Missing assets/variants/placements, illegal lengths,
  and overlaps are typed compile errors.
- Added `CompilationIdentity` with project revision, compiler version, hardware
  model, driver reference, timeline hash, and full content hash.
- Added `CompiledSong` as an immutable identity+timeline+diagnostics object.

### 1.2 Playback controller surface

- Added a mockable `PlaybackController` contract with:
  - bounded command submission;
  - replacement reservation/generation handling;
  - install/cancel outcomes;
  - coalesced `PlaybackUiState`;
  - bounded important-event draining.
- Added `MockPlaybackController` with scripted state, command recording,
  full-queue injection, event injection, and replacement bookkeeping.
- The mock is thread-safe and CPAL-free; it is the GUI test seam. A real
  CPAL-backed controller remains to be implemented in `nes-audio-output`/GUI
  integration.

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

- Instrument macro sequences are not executed; they produce
  `COMPILER-MACRO-UNSUPPORTED` warnings.
- Only a whole-song loop targeting the first row is represented at the timeline
  level; other loop scopes produce warnings and are not silently approximated.
- Unknown/custom effects are rejected by the strict compiler subset.
- No target-driver encoding or exported-vs-direct fixture comparison exists yet;
  no parity claim is made.

## 2. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **201 passed, 0 failed, 1 ignored**. |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed for the current dependency set. |

## 3. Retained limitations / Mandatory Milestone 3 gaps

- No complete instrument macro/effect runtime; only initial hardware parameters
  and the four named effects compile.
- No target `DriverProfile`/ABI encoding, exported-driver fixture, or
  direct-vs-exported semantic comparison.
- No checkpoint/snapshot seek; engine seek is `ResetVoices` only.
- No real `PlaybackController` backed by CPAL; only the mock contract.
- Loop/scopes are a single whole-song case; order/section/pattern scopes await
  compiler expansion.
- No GUI integration or public application workflow.
- The compiler uses standard refresh/region assumptions and must be revisited
  when the driver profile is approved.
- No external ROM/emulator or target-driver conformance claim.

## 4. Next

Expand Phase 3 with macro/effect execution, complete loop/scope compilation,
checkpoint seek, a CPAL-backed controller, and direct-vs-target-driver fixtures.
Phase 4 GUI work can begin against the mock controller only after the controller
and compiler contracts are reviewed.
