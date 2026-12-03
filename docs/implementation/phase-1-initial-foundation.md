# Phase 1 — Initial Foundation Implementation Report

**Date:** 2026-12-03
**Scope:** First headless software milestone after documentation/architecture work.
**Status:** Implemented and locally verified; independent review sections below record the evidence supplied to the QA and Rust Architect profiles.

## 1. Selected vertical slice and justification

The repository contained no Cargo workspace, Rust source, or CI configuration. Following `docs/13-development-roadmap.md` §14 (“Domain Walking Skeleton + APU Trace Skeleton in parallel”), this milestone implements:

1. **Domain Walking Skeleton** — create a canonical project containing one song, one section, five channel patterns (Pulse 1, Pulse 2, Triangle, Noise, DMC), one instrument for each of the five channels, one DMC sample, structural validation, and deterministic save/reload through the native ZIP package.
2. **APU Trace Skeleton** — a cycle-stamped, headless pulse/triangle digital path with exact duty/triangle tables, timer sequencing, length/linear counters, envelope, sweep target mute, `$4015` status, and typed timeline errors.

This is the roadmap’s first implementation increment and establishes a real end-to-end foundation:

```text
public project model → validation → .chipcomposer package → reload → equality
hardware facts → cycle-stamped APU registers → digital trace assertions
```

It deliberately does not build empty placeholders for the remaining crates. GUI, sequencing/compiler, audio output, MIDI, export, noise, DMC, frame counter, mixer, and PCM rendering remain future increments.

## 2. Implemented functionality

### Domain

- Typed project-local IDs and channel/period/note value types.
- Canonical project model: metadata, hardware profile, songs, sections, order rows, reusable channel patterns, rows/notes/effects, channel-specific instruments, DMC sample metadata, export driver reference, validation preferences, extensions, and `next_id`.
- Serde policy: explicit tags, string channel/region names, unknown core fields rejected, extensions preserved.
- Deterministic structural validation:
  - duplicate/unallocated IDs and `next_id`;
  - song/section/order presence warnings;
  - pattern lengths, row ordering/bounds, effect-column ordering;
  - channel-compatible note values and instruments;
  - instrument parameter ranges and macro references;
  - DMC sample variant regions, hashes, legal `16L+1` lengths, rate/delta/placement ranges;
  - order-cell pattern existence/channel/truncation;
  - loop target/scope resolution;
  - suppression reason requirement.
- Native `.chipcomposer` codec:
  - `manifest.json`, `project.json`, referenced assets, `checksums.sha256`;
  - format/minimum-reader version checks and future-version rejection;
  - path traversal, duplicate entry, entry-count, per-entry, total-size, and actual-decompressed-size limits;
  - SHA-256 verification of `project.json` and every referenced asset;
  - deterministic ZIP metadata and deterministic semantic content hash;
  - canonical equality after encode → decode → encode;
  - atomic file save through a sibling temporary file and replace.

### APU

- Exact NTSC/PAL rational CPU clocks and pulse/triangle frequency/timer helpers in `nes-hardware`.
- Exact pulse duty sequences (duty 3 as complement of duty 1), triangle sequence, and length table.
- Pulse timer/duty sequencing at APU rate, length counter, envelope, sweep target/overflow mute, and `$4015` enable/status behavior.
- Triangle timer/sequencer at CPU rate, linear counter, length counter, reload flag, and held-DAC behavior.
- Monotonic CPU-cycle timeline enforcement and typed unsupported-register errors.
- Manual quarter/half-frame clock entry points for this skeleton.

## 3. Crate and module structure

```text
Cargo.toml                       workspace, shared dependency versions, lints
rust-toolchain.toml               pinned Rust 1.100.1
crates/
├── nes-hardware/
│   └── src/{lib,channel,clock,tables}.rs
├── nes-domain/
│   ├── src/{lib,ids,project,song,pattern,instrument,sample,validation,codec,serde_helpers}.rs
│   └── tests/walking_skeleton.rs
└── nes-apu/
    ├── src/{lib,error,envelope,sweep,pulse,triangle}.rs
    └── tests/pulse_triangle_trace.rs
```

Dependency direction verified by `cargo tree`:

```text
nes-hardware  (no project/GUI/APU dependencies)
    ↑
nes-domain    (project model, validation, codec)
    ↑
nes-apu       (register/cycle trace; no domain or GUI dependency)
```

`nes-domain` and `nes-apu` are siblings over `nes-hardware`; neither depends on the other. No GUI, audio-device, MIDI, or export dependency exists.

## 4. Important architectural decisions

- **Followed the roadmap’s first increment** rather than creating all eight proposed crates. Only crates needed by the slice were created.
- **Hardware facts stay in `nes-hardware`.** The domain serializes channel/region names through local Serde adapters, so `nes-hardware` remains free of project-format dependencies.
- **No APU state in the domain and no project song in the APU.** The boundary required by `docs/06-system-architecture.md` is preserved.
- **Project codec stays in `nes-domain`.** JSON is the canonical document; ZIP is the container. Assets are supplied through an in-memory `ProjectCodec` asset map for this milestone. A file-backed `ProjectStore`/asset store and other store implementations remain future work.
- **Validation is deterministic and provenance-labelled.** This milestone implements Integrity-layer structural rules only. Hardware/driver/Strict Target compatibility is not silently inferred.
- **APU frame events are explicit.** `clock_quarter_frame`/`clock_half_frame` are deliberate skeleton entry points. Automatic `$4017` sequencing is not implemented and `$4017` writes return a typed error instead of being ignored.
- **Deterministic reset and trace policy are labelled.** Triangle power-on phase and timer-retained phase resets are documented as skeleton policy, not claims of universal physical hardware state.
- **Dependencies are minimal and justified:** `serde`/`serde_json` for the documented JSON format; `zip` for the selected native container; `sha2`/`hex` for asset and package identity; `tempfile` for atomic save; `thiserror` for typed errors; `proptest` only for property tests. No C/C++ FFI, GUI, audio-device, MIDI, or driver dependency was introduced.

## 5. Files created

Workspace:

- `Cargo.toml`
- `Cargo.lock`
- `rust-toolchain.toml`
- `.gitignore`

Hardware:

- `crates/nes-hardware/Cargo.toml`
- `crates/nes-hardware/src/lib.rs`
- `crates/nes-hardware/src/channel.rs`
- `crates/nes-hardware/src/clock.rs`
- `crates/nes-hardware/src/tables.rs`

Domain:

- `crates/nes-domain/Cargo.toml`
- `crates/nes-domain/src/lib.rs`
- `crates/nes-domain/src/ids.rs`
- `crates/nes-domain/src/serde_helpers.rs`
- `crates/nes-domain/src/project.rs`
- `crates/nes-domain/src/song.rs`
- `crates/nes-domain/src/pattern.rs`
- `crates/nes-domain/src/instrument.rs`
- `crates/nes-domain/src/sample.rs`
- `crates/nes-domain/src/validation.rs`
- `crates/nes-domain/src/codec.rs`
- `crates/nes-domain/tests/walking_skeleton.rs`

APU:

- `crates/nes-apu/Cargo.toml`
- `crates/nes-apu/src/lib.rs`
- `crates/nes-apu/src/error.rs`
- `crates/nes-apu/src/envelope.rs`
- `crates/nes-apu/src/sweep.rs`
- `crates/nes-apu/src/pulse.rs`
- `crates/nes-apu/src/triangle.rs`
- `crates/nes-apu/tests/pulse_triangle_trace.rs`

Documentation / project entry point:

- `README.md` (updated with workspace layout and verification commands)
- `docs/implementation/phase-1-initial-foundation.md` (this report)

No existing specification, ADR, skill, agent profile, or asset file was modified.

## 6. Tests executed and actual results

All commands were run from the repository root by the Lead implementation owner.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed; no diff. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed; no warnings. |
| `cargo test --workspace --locked` | Passed: 33 tests, 0 failed. |
| `cargo build --workspace --locked` | Passed. |

Test breakdown:

- `nes-hardware`: 11 unit/property tests passed.
  - exact NTSC/PAL rational clocks;
  - pulse/triangle timer formulas and region differences;
  - pulse low-timer silence;
  - duty 3 complement of duty 1;
  - triangle sequence and length-table boundaries;
  - monotonic pulse-period property and triangle-frequency bound property.
- `nes-apu`: 11 integration tests passed.
  - pulse timer/duty timing and period;
  - low-timer silence;
  - sweep target overflow mute even when disabled;
  - pulse 1 vs pulse 2 negation;
  - triangle sequence and held DAC;
  - length/halt, envelope start, linear-counter gating;
  - `$4015` status/open-bus bit;
  - non-monotonic cycle and unsupported-register errors;
  - same-cycle write order.
- `nes-domain`: 11 integration tests passed.
  - five-channel fixture validates cleanly;
  - ZIP round-trip and asset loading;
  - deterministic encoding/content hash;
  - atomic save/load;
  - tampered asset rejection;
  - path traversal rejection;
  - dangling order reference blocked on save;
  - wrong channel pattern rejected;
  - duplicate effect columns rejected;
  - unknown core fields rejected;
  - future package format rejected.
- Doc tests: 0 tests, as expected for the current public surface.

No test was skipped or ignored. No external emulator/ROM, audio device, GUI, MIDI, NSF, or hardware test was run; those are out of this increment’s scope.

## 7. QA findings

**Review provenance:** QA/Verification was asked to review the supplied command evidence and the implementation report. The profile is read-only and cannot execute shell commands or edit files. Its verdict therefore applies to the evidence supplied by the implementation owner, not to an independent re-execution.

**QA verdict:** Pending independent QA response; to be recorded after review.

## 8. Rust Architect findings

**Review provenance:** Rust Architect was asked to review the documented crate boundaries, public API summary, dependency direction, and error/persistence decisions against `docs/06-system-architecture.md`, `docs/16-api-contracts.md`, and ADR status.

**Architect verdict:** Pending Rust Architect response; to be recorded after review.

## 9. Permission limitations

- The repository’s specialist profiles deny shell, edit, Code Mode, and child delegation. The task instructions prohibit modifying `.opencode/agents/` to bypass restrictions, so no profile was changed.
- Implementation ownership therefore remained with the Lead. This report does not claim that a specialist implementation agent wrote the files.
- Independent QA and Rust Architect reviews were requested through the read-only profiles. They can inspect specifications and this report but cannot run the test commands themselves; exact command results are supplied above.
- No global OpenCode configuration was changed.

## 10. Known limitations

### Domain

- No transactional `ProjectSession`, command application, undo/redo, or property tests for command inversion yet.
- No resolved `DriverProfile` provider or hardware/driver Strict Target transaction behavior; only Integrity-layer structural validation exists.
- No schema migrations, migration fixtures, preset package, autosave/recovery, or file-backed asset store.
- `ExportConfiguration` currently stores the driver reference only; export option groups are deferred and will require a documented format-version review.
- Source-WAV/DPCM conversion, DMC asset decoding, and multi-region export completeness are not implemented.
- The project format is pre-freeze; schema changes still require the documented contract/ADR process.
- No `cargo deny`/license inventory or CI workflow was added in this increment.

### APU

- Only Pulse 1, Pulse 2, and Triangle are implemented.
- Noise, DMC, frame counter (`$4017`), mixer, resampler, band-limiting, PCM rendering, CPU bus, DMA, and ROM/trace differential conformance are absent.
- Quarter/half-frame events are supplied manually; automatic frame sequencing is not present.
- Sweep divider/update behavior is implemented at the documented target/overflow level but not yet validated against a full sweep conformance corpus.
- Triangle phase/timer behavior while halted and deterministic reset state are declared skeleton policy, not complete hardware conformance.
- No claim is made that the implementation passes NESdev test ROMs, AccuracyCoin, or an independent emulator trace corpus.

## 11. Recommended next milestone

Complete the Phase 1 domain transaction layer before broadening the APU:

1. Introduce a headless `ProjectSession` with typed commands, atomic validation, change sets, undo/redo, and property tests for command inversion and reference integrity.
2. Add injected `DriverRef → DriverProfile` resolution and Strict/Composer transaction behavior without making `nes-domain` depend on export code.
3. Freeze the first project-format schema with migrations and golden fixtures; add a file-backed asset store and preset package tests.
4. In parallel, extend the APU trace skeleton with the frame counter and noise channel, then add a pinned digital trace corpus before DMC/mixer/PCM work.

The next mandatory integrated milestone should remain domain round-trip/transaction completeness followed by validated headless audio, not a GUI demo.
