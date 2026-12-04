# Phase 1B — Persistence Boundary and Transactional Domain Session

**Date:** 2026-12-03
**Scope:** Second headless domain increment after the initial foundation.
**Status:** **Complete for the declared prototype scope.** This remains a **pre-gate prototype**. It does not approve Phase 0, freeze project format v1, resolve ADR-006, or claim external APU conformance.

## 1. Selected increment and justification

`docs/implementation/README.md` recorded **Phase 1B — Persistence boundary +
transactional domain session** as the next milestone. Its declared scope was:

1. a `ProjectStore` boundary with memory and file implementations;
2. `ProjectSession` commands plus undo/redo;
3. Strict/Composer transaction behavior;
4. migrations and golden fixtures;
5. a public consumer test.

This report covers exactly that scope. It deliberately does not add GUI, engine,
APU noise/DMC, PCM, MIDI, or export code.

## 2. Implemented functionality

### 2.1 Persistence boundary

- Added `ProjectStore` with `LoadSource::{Bytes, File}` and
  `SaveTarget::{Memory, File}`.
- Added `LoadedProject` (project, optional migration report, warnings) and
  `SaveReceipt` (bytes written, semantic content hash).
- Added `MemoryProjectStore` and `FileProjectStore`.
  - Both validate and encode before publishing.
  - File targets use the existing sibling-temporary-file atomic replacement.
  - Memory saves retain the encoded package and content hash for in-process
    callers and tests.
  - Both stores expose their last encoded package/content hash.
- Made package decode all-or-nothing for the asset cache: a failed load no
  longer clears or partially replaces assets loaded by an earlier save/load.
- Kept `ProjectCodec` public but provisional, with `ProjectStore` as the stable
  consumer boundary.

### 2.2 Migration pipeline

- Added a deterministic sequential JSON migration pipeline:
  `format version → step vN→vN+1 → … → current Project`.
- Added typed failures for missing steps, invalid chains, and step failures.
- Added `MigrationReport` to successful migrated loads.
- The built-in chain is intentionally **empty** because format version 1 is the
  first implemented schema; no historical production schema exists to migrate.
  The sequential, failure, and backward-chain semantics are proven with
  synthetic unit-test steps. Adding a real historical step later requires the
  golden before/after fixture specified by `docs/08-project-format.md`.

### 2.3 Transactional session

- Added the `ProjectSession` contract and `DomainSession` implementation.
- Supported commands:
  - `SetNote`
  - `SetInstrument`
  - `SetEffect` (with the documented column/event agreement check)
  - `ResizePattern`
  - `SetOrderPattern`
  - `SetOrderRowCount`
  - `SetSongTiming`
  - `SetSongLoops`
  - `UpdateInstrument` (`Name`, `Tags`, `Parameters`, `Sequences`)
  - `SetCompositionMode`
  - `SetDriver`
  - `Batch` (atomic, one history item)
- Every command mutates a candidate clone; the session commits only after
  validation succeeds.
- `ChangeSet` reports before/after revisions, deterministic changed entity
  references, and committed-state diagnostics.
- Revisions increment on committed edits, undo, and redo. A true no-op command
  returns the current revision and does not add history.
- Undo/redo restores canonical project data and revalidates before assignment.
- History is a bounded snapshot stack (default 256 entries). Snapshot-based
  history is a provisional implementation detail; sample bytes remain outside
  the project document, so undo does not duplicate asset bytes.
- The implemented command set is not yet the complete Phase 1 command surface.
  Commands to add/remove songs, sections, orders, patterns, samples, and volume
  operations, plus pattern duplication/import, remain for a later increment.

### 2.4 Strict/Composer transactions

- Added an injected `DriverProvider` contract and a deterministic
  `StaticDriverProvider` for headless tests/adapters.
- Added a minimal provisional `DriverProfile` with:
  - exact `DriverRef` and profile version;
  - supported regions and channels;
  - custom-refresh support;
  - optional note range;
  - song/pattern/order/instrument/sample limits.
- Structural integrity errors always reject a transaction in both modes.
- Strict Target additionally rejects driver-capability errors and fails closed
  when the selected driver cannot be resolved.
- Composer mode commits structurally valid, driver-incompatible values and
  returns driver diagnostics. An unresolved driver produces a warning
  (`DRV-DRIVER-UNAVAILABLE`).
- Composer→Strict mode switching and Strict driver changes are atomic: a
  rejected switch leaves the mode, project, revision, and history unchanged.
- Driver diagnostics remain primary-layer `Driver`/`DriverCapability`; they are
  never relabeled as hardware facts.
- Current driver rules: `DRV-REGION`, `DRV-CHANNEL`, `DRV-TEMPO`,
  `DRV-NOTE-RANGE`, `DRV-LIMIT`, and `DRV-DRIVER-UNAVAILABLE`.

### 2.5 Golden fixture and consumer test

- Added a checked-in all-entity format-v1 golden project fixture:
  `crates/nes-domain/tests/fixtures/all_entities_v1.json`.
- The fixture covers two songs, multiple sections/orders/loops, all five
  channel patterns, all note values (`Chromatic`, `Noise`, `Dmc`, `Cut`,
  `Release`), both articulations, all effect operand forms, all instrument
  kinds, macro sequences, a warning suppression, project/song/instrument
  extensions, and NTSC/PAL DMC variants.
- The fixture is checked against the Rust builder, validated structurally and
  against a driver profile, and round-tripped through the store.
- Added an external-consumer-style test that uses only public `nes_domain` APIs
  to load, edit, save, reload, undo, and save again.

## 3. Files created or modified

Domain source:

- `crates/nes-domain/src/lib.rs`
- `crates/nes-domain/src/codec.rs`
- `crates/nes-domain/src/persistence.rs` (new)
- `crates/nes-domain/src/store.rs` (new)
- `crates/nes-domain/src/migration.rs` (new)
- `crates/nes-domain/src/command.rs` (new)
- `crates/nes-domain/src/driver.rs` (new)
- `crates/nes-domain/src/session.rs` (new)

Domain tests/fixtures:

- `crates/nes-domain/tests/common/mod.rs` (new)
- `crates/nes-domain/tests/store.rs` (new)
- `crates/nes-domain/tests/session.rs` (new)
- `crates/nes-domain/tests/public_api.rs` (new)
- `crates/nes-domain/tests/golden_fixture.rs` (new)
- `crates/nes-domain/tests/fixtures/all_entities_v1.json` (new)

Documentation:

- `README.md`
- `docs/implementation/README.md`
- `docs/implementation/phase-1b-persistence-session.md` (this report)

No numbered specification, ADR, skill, agent profile, APU source, or hardware
table was modified.

## 4. Architectural decisions and retained limits

- **Persistence contract:** `ProjectStore` is now the consumer boundary;
  `ProjectCodec` remains provisional. This follows the recorded Phase 1B
  direction and `docs/16-api-contracts.md`.
- **Driver profiles are injected data.** A project cannot install executable
  driver behavior or make serialized capability claims authoritative.
- **The driver profile is minimal and provisional.** Effects, macros, DMC
  memory layout, cycle budgets, seek/loop support, and source/binary provenance
  are not yet modeled. No FamiStudio profile is approved.
- **History uses bounded snapshots.** This is simple and exact but not the
  final memory model. A future increment can replace it with inverse commands
  or bounded patches without changing the public transaction semantics.
- **The migration chain is empty for v1.** Do not invent a historical schema.
  The pipeline, sequential application, and failure behavior are tested; real
  migration fixtures arrive with the first real format change.
- **No project-format freeze.** The golden fixture is a regression artifact, not
  an approval of schema v1.
- **The command surface is intentionally incomplete.** Only commands with clear
  documented semantics were implemented. Ambiguous commands such as
  `DuplicatePattern { deep }` were deferred rather than given invented
  semantics.

## 5. Tests executed and results

All commands were run from the repository root by the implementation agent.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed; no diff. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed; no warnings. |
| `cargo test --workspace --locked` | **89 passed, 0 failed, 1 ignored** (the explicitly ignored golden-fixture regeneration test). |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |

New domain evidence:

- `store.rs` (6 tests): memory/file save-load; file-store memory cache; failed
  load preserves prior assets; unsupported migration version is a typed error;
  invalid project is not saved.
- `session.rs` (16 tests): revision/change reporting; exact undo/redo; per-rule
  Strict rejection for region, channel, tempo, note range, and limits; order-row
  limit; Strict rollback preserving revision/history; Composer commit with
  driver diagnostics; integrity rejection in Composer; batch atomicity/history;
  bounded history; no-op behavior; two proptest command-inversion cases.
- `golden_fixture.rs` (4 tests + 1 ignored): fixture/builder equality, structural
  and driver validation, store round-trip, and byte-identical resave.
- `public_api.rs` (1 test): public consumer load/edit/save/reload/undo/save.
- Migration unit tests (5): current version, sequential steps, missing step,
  failing step, and backward chain.

Existing tests: 25 domain walking-skeleton tests, 13 hardware tests, and 19 APU
trace/reference tests remained green.

No GUI, audio device, MIDI, export, NSF, hardware, emulator corpus, process-crash
durability, `cargo deny`, or license audit was executed. Those remain outside
this increment.

## 6. Milestone completion assessment

| Completion criterion | Status |
|---|---|
| `ProjectStore` memory/file boundary | Yes. |
| `ProjectSession` commands and undo/redo | Yes for the implemented command subset; documented deferrals remain. |
| Strict/Composer transaction behavior | Yes for the current minimal driver-capability rules. |
| Migrations/golden fixtures | Sequential pipeline plus synthetic tests and a golden v1 all-entity fixture. No historical schema exists yet. |
| Public consumer test | Yes. |
| Project compiles | Yes. |
| Relevant tests pass | Yes: 89 passed, 1 ignored regeneration helper. |
| No unrelated features introduced | Yes: no GUI, APU, audio, MIDI, or export changes. |
| Changes documented | Yes. |

**Milestone conclusion:** Phase 1B is complete for its declared prototype scope
and can hand off to the next increment. It is not Phase 0/Phase 1 acceptance,
not a project-format freeze, and not an approval of a production driver or APU.
