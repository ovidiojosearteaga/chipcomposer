# Phase 1 — Initial Foundation Implementation Report

**Date:** 2026-12-03
**Scope:** First headless implementation prototype after documentation/architecture work.
**Status:** First milestone implementation **complete for the declared prototype scope**; Lead-verified and independently reviewed in report/evidence form by the read-only QA and Rust Architect profiles. This remains a **pre-gate prototype**: it does not satisfy full Phase 1 acceptance, freeze the project schema, or evidence the Phase 0 exit gate.

## 1. Selected vertical slice and justification

The repository contained no Cargo workspace, Rust source, or CI configuration. Following `docs/13-development-roadmap.md` §14 (“Domain Walking Skeleton + APU Trace Skeleton in parallel”), this increment implements:

1. **Domain Walking Skeleton** — one canonical project with one song, one section, five channel patterns (Pulse 1, Pulse 2, Triangle, Noise, DMC), one instrument for each of the five channels, one DMC sample metadata record, structural validation, and save/reload through the native ZIP package.
2. **APU Trace Skeleton** — a cycle-stamped, headless pulse/triangle digital path with documented duty/triangle/length tables, timer sequencing, length/linear counters, envelope, sweep target mute, `$4015` status, and typed timeline errors.

This establishes a real end-to-end foundation:

```text
public project model → validation → .chipcomposer package → reload → equality
hardware facts → cycle-stamped APU registers → digital trace assertions
```

It deliberately does not build empty placeholders for the remaining crates. GUI, sequencing/compiler, audio output, MIDI, export, APU noise/DMC execution, frame counter, mixer, and PCM rendering remain future increments.

`docs/13` §14 places this first milestone after Phase 0 approval. No Phase 0 approval record exists in the repository, so this work is recorded as a **prototype**, not as Phase 0/1 gate acceptance. The fresh `nes-apu` code is a trace/fallback skeleton, not a decision to supersede the provisional TetaNES-first strategy in ADR-006.

### Scope clarifications

- Domain DMC sample metadata is in scope because the five-channel walking skeleton needs a DMC instrument reference. APU DMC/noise execution and DMC DMA are out of scope.
- The roadmap’s mock `PlaybackController` is not delivered; GUI work was excluded from this increment.
- The roadmap’s hand-written cycle-stamped pulse/triangle trace comparison is met by `crates/nes-apu/tests/pulse_triangle_reference.rs`, which records region, deterministic reset model, CPU/APU alignment, ordered writes, and expected state. It is documentation-derived, not an external emulator/ROM corpus; no external conformance claim is made.

## 2. Implemented functionality

### Domain

- Typed project-local IDs and channel/period/note value types.
- Canonical project model: metadata, hardware profile, songs, sections, order rows, reusable channel patterns, rows/notes/effects, channel-specific instruments, DMC sample metadata, export driver reference, validation preferences, extensions, and `next_id`.
- Serde policy: explicit tags, string channel names, unknown core fields rejected, extensions preserved at project/song/instrument scopes.
- `hardware.region` is derived from `hardware.model`; it is not serialized a second time. Per-variant DMC `conversion.region` is serialized because it is part of that asset's identity.
- Structural validation:
  - duplicate/unallocated IDs and `next_id`;
  - song/section/order presence warnings;
  - timing/groove shape, pattern lengths, row ordering/bounds, effect-column ordering;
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
  - load-time structural validation before returning a project;
  - content hash over encoded project JSON plus asset digests;
  - canonical equality after encode → decode → encode for the pinned implementation;
  - atomic file replacement through a sibling temporary file, `sync_all`, and `persist`; Unix directory sync is attempted. This is not tested crash durability and does not implement `.bak` retention or failure injection.
- `#![forbid(unsafe_code)]` is set in all three core crates. No `unwrap`/`expect` appears in non-test source; the only occurrences are in unit-test modules for fixed, proven representable values.

### APU

- Exact NTSC/PAL rational CPU clocks and pulse/triangle frequency/timer helpers in `nes-hardware`.
- Documented pulse duty sequences (all four regression-tested; duty 3 is the complement of duty 1), triangle sequence, and all 32 length-table values.
- Pulse timer/duty sequencing at APU rate, length counter, envelope start/decay/loop/constant behavior, sweep target/overflow/zero-shift/negative-clamp behavior, and `$4015` enable/status behavior.
- Triangle timer/sequencer at CPU rate, linear counter, length counter, sustained reload flag, and held-DAC behavior.
- Monotonic CPU-cycle timeline enforcement with non-mutating errors, typed unsupported-register errors, and same-cycle write order.
- Manual quarter/half-frame clock entry points for this skeleton.
- `$4015` bit 5 is taken from the caller-supplied pre-read CPU open-bus byte; it is not approximated. Frame/DMC IRQ bits are reported as zero.
- Public state/error types are `#[non_exhaustive]` where future fields/variants are expected.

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
        nes-hardware
        /          \
  nes-domain      nes-apu
```

`nes-domain` and `nes-apu` are siblings over `nes-hardware`; neither depends on the other. No GUI, audio-device, MIDI, or export dependency exists.

## 4. Important architectural decisions

- **Followed the roadmap’s first increment** rather than creating all eight proposed crates. Only crates needed by the slice were created.
- **Hardware facts stay in `nes-hardware`.** The domain serializes channel/region names through local Serde adapters, so `nes-hardware` remains free of project-format dependencies.
- **No APU state in the domain and no project song in the APU.** The boundary required by `docs/06-system-architecture.md` is preserved.
- **Project codec stays in `nes-domain`.** JSON is the canonical document; ZIP is the container. Assets are supplied through an in-memory `ProjectCodec` asset map for this milestone. The documented `ProjectStore` trait, memory/file store implementations, and streaming asset store remain future work. The concrete codec is a provisional API, not a contract freeze.
- **Validation is deterministic and provenance-labelled.** This milestone implements Integrity-layer structural rules only. `Diagnostic` is a forward-compatible subset of the full shared schema: rule ID, severity, layer, stage, message, and location are present; rule versions, source references, target identity, remediation, and non-strict loss behavior are not yet implemented. `validate_integrity` is public for tests but is not the final GUI/engine diagnostic contract.
- **`Project` is a plain data type.** Structural invariants are checked at validation/load/save boundaries. `ProjectSession` will own transactional mutation and undo/redo; callers must not treat public fields as a stable mutation API.
- **APU frame events are explicit.** `clock_quarter_frame`/`clock_half_frame` are deliberate skeleton/test entry points, not the production engine interface. Automatic `$4017` sequencing is not implemented and `$4017` writes return a typed error instead of being ignored.
- **ADR-006 remains unresolved.** The fresh Rust `nes-apu` code is a trace/fallback skeleton. It is not the production APU selection and does not reject or replace the provisional `tetanes-core` reuse prototype.
- **Deterministic reset and trace policy are labelled.** Triangle power-on phase and timer-retained phase resets are skeleton policy, not claims of universal physical hardware state.
- **Dependencies are minimal and justified:** `serde`/`serde_json` for the documented JSON format; `zip` for the native container with `default-features = false` and `deflate-flate2-zlib-rs` (pure-Rust `zlib-rs` backend); `sha2`/`hex` for asset and package identity; `tempfile` for atomic save; `thiserror` for typed errors; `proptest` as a dev-dependency only. No project-authored C/C++ FFI, GUI, audio-device, MIDI, or driver dependency was introduced. Transitive native/platform bindings (for example `libc`/`getrandom`) still require dependency and license review.
- **Package identity is content-based.** The content hash covers project JSON and asset digests. Byte-identical ZIP output is asserted only for the pinned implementation; `docs/08` correctly treats compressed ZIP bytes as secondary to content identity.

## 5. Files created or modified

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
- `crates/nes-apu/tests/pulse_triangle_reference.rs`

Documentation / project entry point:

- `README.md` (workspace layout and verification commands)
- `docs/implementation/README.md` (milestone status and next-milestone entry point)
- `docs/implementation/phase-1-initial-foundation.md` (this report)

No existing specification, ADR, skill, agent profile, or asset file was modified.

## 6. Tests executed and actual results

All commands were run from the repository root by the Lead implementation owner. QA did not re-execute them; results are Lead-reported. The QA and Rust Architect profiles could not read `crates/**` or manifests, so their source-level verification is limited to the supplied report/API summary.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed; no diff. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed; no warnings. |
| `cargo test --workspace --locked` | Passed: 57 tests, 0 failed. |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |

Test breakdown:

- `nes-hardware`: 13 unit/property tests passed.
  - exact NTSC/PAL rational clocks;
  - pulse/triangle timer formulas and region differences;
  - pulse low-timer silence;
  - all four duty sequences and all 32 length-table values;
  - triangle sequence and length-table boundaries;
  - monotonic pulse-period property and triangle-frequency bound property.
- `nes-apu`: 19 integration tests passed.
  - pulse timer/duty timing and period, all four duty traces;
  - low-timer silence;
  - sweep target overflow mute even when disabled, zero-shift full-period subtraction, negative-target clamp;
  - pulse 1 vs pulse 2 negation;
  - triangle sequence and held DAC;
  - length/halt, enable/disable/re-enable, envelope start/decay/loop/constant;
  - triangle linear-counter gating and sustained reload flag;
  - `$4015` lengths, open-bus bit 5, and zero IRQ/DMC bits;
  - non-monotonic cycle (non-mutating), unsupported registers, same-cycle order;
  - hand-authored pulse/triangle reference trace.
- `nes-domain`: 25 integration tests passed.
  - five-channel fixture validates cleanly;
  - ZIP round-trip and asset loading;
  - content/encoding determinism;
  - ZIP compression-ratio (ZIP-bomb) rejection;
  - atomic save/load happy path and failure path (no partial target published);
  - tampered asset rejection;
  - save-side and load-side path traversal, absolute path, drive-prefix, backslash, and case-collision rejection;
  - dangling order reference blocked on save and load;
  - wrong channel pattern, duplicate effect columns, duplicate IDs, invalid `next_id`;
  - timing/groove, row order/bounds, instrument/sample ranges, loop targets;
  - truncation warning semantics;
  - unknown core fields and future package format;
  - extension preservation at documented scopes;
  - derived hardware region not serialized twice;
  - non-ASCII asset paths;
  - case-colliding sample paths rejected before save.
- Doc tests: 0 tests, as expected for the current public surface.

### Validation/test traceability

| Rule family | Named evidence |
|---|---|
| IDs and `next_id` | `validation_rejects_duplicate_ids_and_invalid_next_id` |
| Timing/groove | `validation_rejects_bad_timing_and_row_order` |
| Pattern row order/bounds | `validation_rejects_bad_timing_and_row_order` |
| Effect columns | `duplicate_effect_columns_are_rejected` |
| Instrument ranges | `validation_rejects_instrument_and_sample_ranges` |
| Sample regions/lengths/placements | `validation_rejects_instrument_and_sample_ranges` |
| Loop targets/scopes | `validation_rejects_invalid_loop_targets` |
| Order truncation | `order_truncation_is_a_warning_not_an_integrity_error` |
| References/channel compatibility | `dangling_order_reference_blocks_save`, `wrong_pattern_channel_is_rejected` |
| Extensions | `extensions_are_preserved_at_documented_scopes` |
| Derived hardware region | `hardware_region_is_derived_and_not_serialized` |
| Load-time integrity | `load_time_integrity_is_checked_before_returning_a_project` |
| Compression ratio | `zip_bomb_compression_ratio_is_rejected` |
| Atomic failure | `atomic_save_failure_does_not_publish_a_partial_target` |
| Path safety | `path_traversal_is_rejected_before_packaging`, `load_side_path_traversal_is_rejected` |
| Unknown fields/future format | `unknown_core_fields_are_rejected_by_deserialization`, `future_package_format_is_rejected` |
| Non-ASCII paths | `non_ascii_asset_paths_round_trip` |
| Asset identity | `tampered_asset_bytes_are_rejected`, `project_round_trips_through_zip_with_five_channels` |
| Five-channel round-trip | `project_round_trips_through_zip_with_five_channels` |
| APU reference trace | `hand_authored_pulse_triangle_reference_trace_matches` |

No test was skipped or ignored. No external emulator/ROM trace corpus, audio device, GUI, MIDI, NSF, real hardware, `cargo deny`, license audit, or CI run was performed; those are outside this increment’s executed evidence.

## 7. QA findings

**Review provenance:** QA/Verification reviewed the supplied command evidence and report. The profile is read-only and could not execute shell commands or read `crates/**`. Its verdict therefore applies to the supplied evidence, not to independent re-execution.

QA check summary:

| Check | QA verdict | Remediation status |
|---|---|---|
| Executed vs proposed evidence | Pass (labeling) | Confirmed; report now explicitly says QA did not re-execute. |
| Unsupported hardware/accuracy/determinism/format claims | Fail | Qualified “exact” table claims, ZIP identity, atomic-save scope, FFI claim, ADR-006 status, `$4015` bit 5, and derived-region wording. |
| Coverage vs slice acceptance criteria | Fail (partial milestone) | Added missing pulse/triangle and domain tests plus a hand-authored cycle-stamped reference trace. External emulator/ROM conformance remains out of scope and is not claimed. |
| Project-format security vs `docs/08` | Fail (evidence gap) | Added load-side traversal/absolute/drive/backslash/case-collision tests, ZIP compression-ratio test, load-time integrity test, and atomic-save failure test. Duplicate-entry detection is implemented but not test-constructible with the selected writer; symlink rejection is implemented but not test-covered; JSON depth/entity-count ceilings and crash-durability remain gaps. |
| Domain invariants vs `docs/07` | Partial / blocked | Added tests for IDs, timing, rows, instruments, samples, loops, truncation, extensions, case collisions, and load-time integrity. Commands/undo, migrations, Strict Target, and arbitrary-project property round-trip remain future work. |
| APU pulse/triangle vs `docs/01` | Fail for coverage; no false conformance claim | Added all-duty, envelope, length enable/disable, sweep zero-shift/clamp, triangle reload, status, and hand-authored reference-trace tests. Full sweep/frame conformance and external trace comparison remain gaps. |
| Limitations/gate labeling | Pass with caveats | Title/status now says pre-gate prototype; report explicitly says this does not satisfy Milestone 1, omits mock `PlaybackController`, and does not claim Phase 0 approval. |

QA’s retained high-priority gaps are recorded in §10. None is presented as a passed gate.

## 8. Rust Architect findings

**Review provenance:** Rust Architect reviewed the documented crate boundaries, public API summary, dependency direction, and report against `docs/06`, `docs/16`, ADR status, and the roadmap. The profile could not read `crates/**` or manifests and could not execute commands.

Architect conclusion: **no blocking crate-boundary or dependency-direction defect found.** The three-crate slice is internally coherent as a headless prototype: names/directions match the proposed layout, domain/APU separation is preserved, the codec follows the JSON+ZIP content model, and the APU avoids domain semantics.

Architect-raised decisions and dispositions:

1. **Phase 0 authorization/status** — still open. This report records the slice as a prototype, not an approved baseline.
2. **ADR-006 APU strategy** — still open. The fresh APU is now explicitly labelled a trace/fallback skeleton; extending it as production requires a new/superseding ADR and owner approval.
3. **Persistence contract (`ProjectCodec` vs `ProjectStore`)** — still open. `ProjectCodec` is explicitly provisional; the next milestone should add the documented `ProjectStore` boundary (memory + file stores) or bless the codec through contract review.
4. **Load-time validation / untrusted input** — load-time integrity validation is implemented and tested. Compression-ratio/ZIP-bomb, JSON depth/entity-count ceilings, duplicate/case-colliding paths, and atomic failure injection remain gaps.
5. **Validation diagnostic contract** — `Diagnostic` is explicitly a forward-compatible subset, and `validate_integrity` is not frozen. Shared-schema expansion remains a contract decision.

The owner recorded a direction for these decisions on 2026-12-03; see §12. Architect follow-ups addressed in this remediation: dependency diagram corrected; `ApuError`/state snapshots made `#[non_exhaustive]`; `advance_to` inclusivity/error non-mutation documented and tested; extensions tested at documented scopes; path/case/compression-ratio/load-time/atomic-failure tests added; `#![forbid(unsafe_code)]` and no non-test `unwrap`/`expect` confirmed by source search. Remaining follow-ups: duplicate-entry test construction, symlink-entry test, JSON depth/entity-count ceilings, and crash-durability scope.

## 9. Permission limitations

- The repository’s specialist profiles deny shell, edit, Code Mode, and child delegation. The task instructions prohibit modifying `.opencode/agents/` to bypass restrictions, so no profile was changed.
- Implementation ownership therefore remained with the Lead. This report does not claim that a specialist implementation agent wrote the files.
- Independent QA and Rust Architect reviews used read-only profiles. They could inspect specifications and this report but could not read `crates/**`/manifests or execute commands. Their verdicts are evidence reviews, not independent re-execution or source inspection.
- No global OpenCode configuration was changed.

## 10. Known limitations

### Gate/decision status

- Phase 0 approval is not evidenced; this is a pre-gate prototype.
- ADR-006 (TetaNES-first APU strategy) is unresolved; the fresh APU is a trace/fallback skeleton, not a production selection.
- `ProjectCodec` is a provisional persistence API; `ProjectStore` memory/file stores and the final load/save contract are not implemented.
- `Diagnostic` is a subset of the shared schema and is not frozen.
- The project format is pre-freeze; schema changes still require the documented contract/ADR process.

### Domain

- No transactional `ProjectSession`, command application, undo/redo, or property tests for command inversion yet.
- No resolved `DriverProfile` provider or hardware/driver Strict Target transaction behavior; only Integrity-layer structural validation exists.
- No schema migrations, migration fixtures, preset package, autosave/recovery, `.bak` retention, or file-backed asset store. Atomic replacement is tested only against ordinary I/O failure, not process crash/power loss.
- No arbitrary-project `deserialize(serialize(project))` property test. Duplicate-entry detection is implemented but not test-constructible with the selected writer; symlink rejection is implemented but not test-covered. JSON depth/entity-count ceilings and crash-durability are not tested.
- `ExportConfiguration` currently stores the driver reference only; export option groups are deferred.
- Source-WAV/DPCM conversion, DMC asset decoding, and multi-region export completeness are not implemented.
- No `cargo deny`/license inventory or CI workflow was added.

### APU

- Only Pulse 1, Pulse 2, and Triangle are implemented.
- Noise, DMC, frame counter (`$4017`), mixer, resampler, band-limiting, PCM rendering, CPU bus, DMA, and ROM/trace differential conformance are absent.
- Quarter/half-frame events are supplied manually; automatic frame sequencing is not present.
- Sweep divider/update behavior is implemented at the documented target/overflow/zero-shift/clamp level but not validated against a full sweep conformance corpus.
- Triangle phase/timer behavior while halted and deterministic reset state are declared skeleton policy, not complete hardware conformance.
- The `docs/13` §14 hand-written trace comparison is met by the self-authored reference fixture. No claim is made that the implementation passes NESdev test ROMs, AccuracyCoin, or an independent emulator trace corpus; that external corpus remains future work.

## 11. Milestone completion assessment

| Completion criterion | Status |
|---|---|
| Selected functionality implemented | Yes: five-channel domain walking skeleton, validation, package round-trip, and pulse/triangle trace skeleton. |
| Project compiles | Yes: `cargo build --workspace --locked`. |
| Relevant tests pass | Yes: 57 tests, 0 failed; formatting, Clippy, build, and docs also pass. |
| QA independently reviewed evidence | Yes, with the recorded limitation that QA could not read `crates/**` or execute commands. Findings were remediated or explicitly retained as gaps. |
| Rust Architect reviewed boundaries | Yes: no blocking crate-boundary/dependency-direction defect; open decisions recorded. |
| No unrelated features introduced | Yes: GUI, engine, output, MIDI, export, APU noise/DMC, frame counter, mixer, and PCM remain out of scope. |
| Changes documented | Yes: this report plus `docs/implementation/README.md`. |
| No unresolved critical implementation issue | None within the declared prototype scope. Open items are approval/contract gates and external-conformance work for the next milestone. |

**Milestone conclusion:** the initial foundation is complete as a pre-gate
prototype. It should not be cited as Phase 0 approval, Phase 1 acceptance, an
approved project-format freeze, or external APU conformance.

## 12. Recorded decisions (2026-12-03)

These are implementation-direction decisions recorded with project-owner
direction. They are not ADR approvals or Phase 0 exit approval.

| Decision | Recorded direction |
|---|---|
| Milestone status | Initial foundation is a **pre-gate prototype**, not an approved baseline. Phase 0 approval remains open. |
| APU strategy | Fresh Rust `nes-apu` remains a **trace/fallback skeleton**. ADR-006 and any production APU selection remain open. |
| Persistence boundary | Adopt `ProjectStore` in Phase 1B; keep `ProjectCodec` internal/provisional and add memory/file stores. Not implemented yet. |
| Project-format freeze | Do not freeze v1 yet. Freeze after migrations, presets, and golden fixtures are proven. |
| Diagnostic schema | Keep the current `Diagnostic` subset provisional; expand it during Phase 1B Strict/Composer and driver validation. Do not freeze it for GUI/engine/export consumers. |
| Dependency/license posture | Accept the provisional dependency set for the prototype. Run `cargo deny`/license/advisory review before calling the workspace a baseline or releasing. |
| External APU conformance | Hand-authored reference trace is accepted for this skeleton. External ROM/emulator conformance remains future work; no hardware-conformance claim. |
| Stale status docs | Authorized and updated: `docs/README.md` and `AGENTS.md` now reflect the three-crate prototype. |

**Remaining approval gates:** Phase 0 exit approval; ADR-006 production APU
selection; format-v1 freeze; dependency/license/advisory acceptance; external
APU conformance; and any shared ADRs/contracts still marked proposed or
provisional.

## 13. Recommended next milestone

Resolve the open contract decisions and complete the Phase 1 persistence/transaction boundary before broadening the APU:

1. Record whether this prototype is disposable or the intended baseline; if baseline, record Phase 0/ADR/dependency/license status.
2. Decide the persistence contract: keep `ProjectCodec` internal behind a stable `ProjectStore` trait, or bless the codec through `docs/16`/`docs/06` contract review. Add memory/file store implementations and migration-report fixtures.
3. Implement a headless `ProjectSession` with typed commands, atomic validation, change sets, undo/redo, and property tests for command inversion and reference integrity.
4. Add injected `DriverRef → DriverProfile` resolution and Strict/Composer transaction behavior without making `nes-domain` depend on export code.
5. Freeze the first project-format schema only after migrations and golden fixtures exist.
6. In parallel, extend the APU trace skeleton with the frame counter and noise channel, then add a pinned digital trace corpus before DMC/mixer/PCM work. Keep the fresh APU path provisional until ADR-006 is resolved.

The next mandatory integrated milestone should remain domain round-trip/transaction completeness followed by validated headless audio, not a GUI demo.
