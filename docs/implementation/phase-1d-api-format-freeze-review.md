# Phase 1D — API and Format Freeze Review

**Date:** 2026-12-03
**Scope:** Read-only contract review for a possible Phase 1 public-API and
project/preset-format freeze.
**Status:** **Review complete. Freeze NOT granted.** No schema, API, ADR, or
specification is marked frozen or approved by this document.

> **Remediation update (Phase 1E):** the actionable blockers were addressed in
> [phase-1e-freeze-remediation.md](phase-1e-freeze-remediation.md). The freeze
> remains ungranted pending the owner decisions in §6.

## 1. Review basis

Reviewed at commits `d610a9b` (Phase 1B) and `d6f7171` (Phase 1C):

- `crates/nes-domain/src/lib.rs` and all domain modules;
- `crates/nes-domain/tests/` fixtures and consumer tests;
- `docs/07-domain-model.md`, `docs/08-project-format.md`,
  `docs/10-hardware-validation-specification.md`,
  `docs/12-testing-strategy.md`, `docs/13-development-roadmap.md` (Phase 1),
  `docs/16-api-contracts.md`, and `docs/17-architecture-decision-records.md`;
- Phase 1B/1C implementation reports.

Dependency direction was checked with `cargo tree`: `nes-domain` depends on
`nes-hardware` and serialization/package dependencies only. It has no
GUI/APU/audio-device/MIDI/export dependency, and no GUI type appears in a domain
public API.

An independent read-only Rust Architect review was also performed. Its profile
denied access to `crates/**`, `Cargo.toml`, and `Cargo.lock`, so its findings are
document/report-based. The lead review inspected the source and ran the checks in
§9; source-level freeze certification still needs an agent/human with full read
access.

## 2. Verdict

**NOT READY for a full Phase 1 public-API/project-format freeze.**

**CONDITIONALLY READY to begin freeze remediation.** A scoped freeze may be
considered only after the normative documentation, governance/Phase 0 sequencing,
and the decisions in §6 are resolved. The blockers are mostly
contract/documentation/security-evidence gaps, not compilation defects. All
current checks pass (§9).

## 3. What is ready

| Area | State | Notes |
|---|---|---|
| Typed IDs and channel/region values | Ready | Stable, deterministic, hardware-owned where applicable. |
| Core project entity structure | Ready with documentation update | Songs/sections/orders/patterns/rows/notes/effects/instruments/samples. |
| Project format v2 | Conditionally ready | Real v1→v2 migration; golden fixture; normative docs still describe v1. |
| `ProjectStore` load/save boundary | Conditionally ready | Memory/file stores; atomic file writes; all-or-nothing asset load. |
| Default save/load security | Partially ready | Path/duplicate/case/symlink/ZIP-bomb/entry/size checks; JSON ceilings missing. |
| Golden all-entity fixture | Ready | Covers all current entity/note/effect/instrument forms and v2 metadata. |
| Structural integrity validation | Ready for current rules | References, IDs, rows, effects, samples, loops, timing, triangle volume. |
| Transaction/undo behavior | Ready for implemented commands | Candidate/validate/commit; bounded snapshot history. |
| Note/timer conversion | Ready as a domain utility | Derived display/conversion values; rounding policy provisional. |

## 4. Blocking findings

### B1 — `Diagnostic` is still an explicit subset

`Diagnostic` (`crates/nes-domain/src/validation.rs:149`) contains rule ID,
severity, layer, stage, message, and location. Its own doc comment
(`validation.rs:239`) says it does not yet carry rule versions, source
references, target identity, remediation, suppression, or non-strict loss
behavior.

`docs/07-domain-model.md` §11 and `docs/16-api-contracts.md` require the full
shared diagnostic schema for GUI/engine/export consumers. `ChangeSet`,
`LoadedProject`, `LoadedPreset`, and store warnings all expose this subset.

**Why it blocks:** freezing `ChangeSet`/validation/store contracts now would
freeze an acknowledged partial diagnostic contract and force a later breaking
expansion for Phase 3/6/8.

### B2 — Effect registry is not part of transaction/Strict validation

`EffectRegistry::validate` (`effect.rs`) checks operand shape and channel
applicability, but `DomainSession::validate_candidate` (`session.rs:164`) runs
only structural integrity plus driver capability. `validate_against_driver`
checks only whether the driver lists the effect ID.

A Strict Target transaction can therefore commit an effect whose stored operand
or channel is registry-invalid if the driver profile happens to list that ID.
`validate_project` also lacks the registry parameter needed to run these rules.

**Why it blocks:** Strict Target is not fully strict for effect data, and the
"full validation" contract is ambiguous.

### B3 — `DriverProfile` is deliberately minimal and provisional

`DriverProfile` (`driver.rs:57`) currently contains supported regions/channels,
custom-refresh support, optional note range, supported effect IDs, and basic
limits. It does not contain the source/binary hashes, ABI/entry points, memory
layout, DMC banking/lifetime rules, cycle budgets, refresh/tempo modes, seek/loop
semantics, or per-effect operand capabilities required by
`docs/16-api-contracts.md` §11.

**Why it blocks:** freezing it would lock an incomplete driver capability
contract before Phase 3 compiler/export integration.

### B4 — Preset API has contract deviations and an asset-path gap

- `docs/16-api-contracts.md` defines `PresetStore::load` as returning
  `PresetPackage`; the implementation returns `LoadedPreset` with warnings
  (`preset.rs`, `preset_codec.rs`). The richer return is reasonable but is a
  contract change.
- `PresetError::Package(String)` collapses lower-level package failures into a
  string, weakening typed error guarantees.
- `import_preset_into` allocates new sample IDs but keeps the preset's embedded
  asset paths. A preset exported from another project can therefore collide with
  an existing project asset path on import, causing an integrity rejection. The
  import path does not deterministically remap asset paths to new sample IDs.
- Preset import is a concrete `DomainSession` method, not part of
  `ProjectSession`, so GUI code using the trait cannot depend on it.

**Why it blocks:** the preset store/import contract is not yet stable enough to
freeze.

### B5 — Command/change API growth policy is undefined

`DomainCommand` (`command.rs:21`), `EntityRef` (`command.rs:242`), `ChangeSet`
(`command.rs:268`), and `InstrumentChange` are not `#[non_exhaustive]`. The
command set already grew in Phase 1C. `docs/07-domain-model.md` §12 still shows
`DuplicatePattern { source, deep }`; the implementation deliberately uses
`DuplicatePattern { source }` for independent content, and adds create/delete,
volume, and preset/sample commands not shown in that sketch.

**Why it blocks:** freezing an enum with an undefined growth policy makes every
future command a breaking change, while leaving it non-exhaustive makes consumer
matches already fragile.

### B6 — `Project` fields are public mutable contract

`Project` and its child entities expose public fields; `docs/07-domain-model.md`
and the Phase 1B report say callers must not treat this as a stable mutation API.
There are no accessors or private-field boundary.

**Why it blocks:** a freeze must state whether public fields are a supported
read/write contract or a read-only-by-convention surface.

### B7 — `ExportConfiguration` is incomplete relative to the entity model

`ExportConfiguration` (`project.rs:117`) stores only the driver reference.
`docs/07-domain-model.md` §10 shows `nsf`, `game`, `render`, and `midi` option
groups. Freezing format v2 now would either lock the partial schema or require a
later version bump for export options.

**Why it blocks:** a whole-project-format freeze cannot ignore a planned core
field group.

### B8 — Security, fuzz, and property evidence is incomplete

`package.rs` enforces entry count, per-entry size, total size, compression
ratio, path safety, duplicate/case/symlink detection. Still missing:

- JSON depth/string-length/entity-count ceilings required by
  `docs/08-project-format.md` §8 and `docs/12-testing-strategy.md`;
- duplicate-entry and symlink-entry tests (implementation exists, evidence
  does not);
- arbitrary valid-project `deserialize(serialize(project))` property test;
- crash-durability / interrupted-write injection beyond ordinary I/O failure;
- fuzz or corpus-driven package testing;
- preset package resource-limit/corruption tests beyond one tamper case.

**Why it blocks:** a format freeze is a promise about untrusted-input behavior,
not only about successful round-trips.

### B9 — Normative format/domain documents still describe v1

`docs/08-project-format.md` now has a pre-freeze note about v2, but its normative
manifest example, version classes, and `project.json` example still describe
format v1. `docs/07-domain-model.md` does not show the new instrument
`preset_metadata` field or the expanded command set.

**Why it blocks:** the source of truth would not describe the schema being
frozen.

### B10 — Preset/effect registries are not freeze-ready

- Built-in effect entries are explicitly provisional (`effect.rs:92`) and cover
  only IDs already used as examples.
- There is no exhaustive effect ID/encoding/applicability registry, and no
  driver operand/encoding mapping.
- Preset format v1 is the first schema, has no historical migration fixture, and
  its metadata/driver-import policy needs approval.

**Why it blocks:** freezing the preset/effect contracts now would freeze
placeholder data.

### B11 — Public codec visibility is unresolved

`ProjectCodec` and `PresetCodec` are public; both are documented as provisional.
They expose `EncodedProject`/`EncodedPreset` and their error surface, while
`ProjectStore`/`PresetStore` are intended as the consumer boundary. No decision
records whether the codecs should be hidden or frozen.

**Why it blocks:** public API freeze must include or exclude these types
deliberately.

### B12 — Dependency/license/CI gates remain open

No `cargo deny`, license inventory, advisory review, or CI workflow exists.
`tempfile` brings transitive platform crates (`getrandom`, `libc`, `rustix`).
These were previously recorded as prototype-only dependencies.

**Why it blocks:** the project cannot call the workspace a frozen baseline or
release gate without dependency/license approval.

### B13 — Recorded "do not freeze" decisions conflict with Phase 1 acceptance

`docs/implementation/README.md` currently says not to freeze format v2 or the
diagnostic schema, while `docs/13-development-roadmap.md` line 73 makes a frozen
public API/JSON schema a Phase 1 acceptance criterion. Both statements cannot
govern at once.

**Why it blocks:** the owner must explicitly supersede the recorded decision or
defer the acceptance criterion. An agent must not silently resolve this conflict.

### B14 — Phase 0 sequencing gate is unresolved

`docs/13-development-roadmap.md` §2 places project-format, effect-registry, and
driver-profile/ABI freeze in Phase 0. Phase 0 exit approval and those contract
freeze items are still open.

**Why it blocks:** a Phase 1D freeze signed now would pre-empt or bypass the
Phase 0 sequencing gate unless the owner explicitly authorizes that order.

### B15 — `EffectTiming` ownership is ambiguous

`docs/06-system-architecture.md` assigns domain effect structural data to
`nes-domain` and effect execution/tick descriptors to `nes-engine`.
`docs/07-domain-model.md` says the registry defines effect timing, and Phase 1C
added `EffectTiming` in `nes-domain`.

**Why it blocks:** if `EffectTiming` carries execution semantics, the domain
registry duplicates an engine-owned descriptor and creates a boundary conflict.
The owner/architect must decide whether it is structural metadata or engine
execution data before the effect registry is frozen.

### B16 — Stale contract names remain in `docs/16`

`docs/16-api-contracts.md` still names `ExportSourceFormat::NesStudioProject`
and `NesStudioInstrumentPreset`, while `docs/08-project-format.md` records that
the `nes-studio-*` names were never released and that ChipComposer names are
authoritative.

**Why it blocks:** a frozen contract set cannot retain superseded identifiers
without an explicit compatibility/migration rule.

## 5. Non-blocking findings

1. `ProjectSession` (`session.rs:82`) matches the documented trait, but the
   concrete `DomainSession` adds `can_undo`, `can_redo`, `undo_len`, `redo_len`,
   `with_history_limit`, and `import_preset`. Decide whether GUI mock parity
   needs those on a trait.
2. History is bounded by entry count, not memory bytes. A large project can still
   make 256 snapshots expensive; document or add a byte budget.
3. `ProjectLoadError` and `ProjectSaveError` are not `#[non_exhaustive]`; future
   package errors would be breaking additions.
4. `NoteTimer` uses `f64` for equal-tempered display/conversion and a
   round-to-nearest policy. It is not serialized; document it as a derived,
   versioned conversion policy if the engine depends on it.
5. `CreateSong` uses provisional defaults (`[6]` ticks/row, 64 rows). This is a
   product default, not an APU fact; document it.
6. `PresetMetadata` field names (`author`, `description`, `created_with`) are
   implementation choices not yet in the normative docs.
7. `PresetPackage` has no `extensions` field while projects do; decide whether
   preset extension preservation is required.
8. `EffectRegistry`/`DriverProfile` are runtime-injected and not serialized,
   which is correct; ensure no consumer treats them as project data.
9. The `Project` `PartialEq` includes `metadata.revision`; tests normalize it.
   Document canonical equality versus revision equality if consumers rely on it.
10. Package content hashes are semantic and do not include ZIP metadata; this is
    correct per `docs/08`, but must remain documented as the identity contract.
11. Project samples store SHA-256 as lowercase hex strings; preset sample
    references expose `Option<[u8; 32]>` and serialize as hex. The normative docs
    should state the canonical JSON representation and normalization rule.
12. Preset format v1 has no migration history. Document explicitly that v1 is the
    first schema, older versions are rejected, and future versions are rejected
    until a real migration exists.
13. The independent architect review could not read `crates/**` or manifests. Its
    verdict is document/report-based; source-level certification still depends on
    a full-read-access review or the lead evidence in §9.

## 6. Owner decisions required

The following are **not decided by this review**:

1. **Freeze scope:** full Phase 1 API/format, or a scoped freeze of the stable
   entity/persistence contract while diagnostics/driver/effects remain
   provisional?
2. **Format v2 adoption:** approve v2 as the Phase 1 implementation schema and
   update `docs/07`/`docs/08` normative examples and version classes.
3. **`preset_metadata` canonical form:** omit `None` fields (current
   `skip_serializing_if`) or always serialize explicit `null`? Confirm metadata
   field names.
4. **`Project` public-field policy:** freeze public fields as a read/write
   contract, or refactor to private fields/accessors?
5. **Command growth policy:** `#[non_exhaustive]` enums, versioned command
   namespaces, or an explicit "additive variants are allowed" policy; reconcile
   `DuplicatePattern` and the expanded command list with `docs/07`.
6. **`ProjectSession` surface:** keep only the documented trait methods and
   concrete extras, or add undo-state/preset-import methods to a stable trait?
7. **`Diagnostic` timing:** keep provisional until the full schema lands
   (recommended), or expand it before any freeze.
8. **Driver/effect freeze timing:** define the complete `DriverProfile` and
   effect registry before Phase 3, and integrate registry validation into
   Strict Target transactions.
9. **Codec visibility:** freeze `ProjectCodec`/`PresetCodec` publicly, or hide
   them behind stores and freeze only the store boundary?
10. **Preset import asset policy:** remap embedded asset paths to new project
    sample IDs, reject collisions, or require the caller to provide a mapping.
11. **PresetStore return type:** keep `LoadedPreset` and update `docs/16`, or
    return `PresetPackage` plus diagnostics through another contract.
12. **Security/property/fuzz plan:** approve JSON depth/entity ceilings, fuzz
    scope, crash-durability tests, and the arbitrary-project property test.
13. **Dependency/license/CI gate:** approve or reject the provisional dependency
    set and require CI/`cargo deny` before baseline.
14. **Governance/Phase 0 sequencing:** explicitly resolve the "do not freeze"
    implementation decision versus the Phase 1 acceptance criterion, and decide
    whether a Phase 1D freeze may precede Phase 0 exit.
15. **Effect-timing ownership:** decide whether `EffectTiming` is structural
    metadata in `nes-domain` or execution semantics owned by `nes-engine`, and
    reconcile `docs/06`/`docs/07` accordingly.
16. **Hash encoding:** specify canonical project/preset SHA-256 JSON encoding and
    normalization.
17. **Preset v1 policy:** approve the first-schema/no-migration policy and future
    version rejection behavior.
18. **Stale names:** approve the `NesStudio*` → `ChipComposer` contract-name
    cleanup in `docs/16` before any freeze statement.

## 7. Recommended freeze strategy

**Recommended: a scoped freeze after decisions 1–5, 9–12, and 14–18.**

Freeze:
- typed IDs and canonical project entities (with docs updated to v2);
- project format v2 and the v1→v2 migration;
- `ProjectStore` load/save semantics and the golden fixture;
- the persistence error categories and asset identity rules.

Keep provisional:
- `Diagnostic` and the full validation schema;
- `DriverProfile` and the effect registry;
- `ProjectCodec`/`PresetCodec` public surface;
- `PresetStore` until its return/import-path contract is settled;
- `ProjectSession`/`DomainCommand` until the growth policy is recorded.

## 8. Proposed freeze checklist

1. Update `docs/07`, `docs/08`, and `docs/16` for v2, `preset_metadata`, expanded
   commands, and the preset-store return decision; record traceability.
2. Record owner decisions 1–13 in the implementation/status docs. Do not mark a
   freeze without explicit approval.
3. Add `#[non_exhaustive]` (or an equivalent documented growth policy) to public
   command/error enums that are expected to grow.
4. Integrate `EffectRegistry` validation into `DomainSession` and
   `validate_project`, or rename/document the functions so consumers do not
   assume effect validation.
5. Implement deterministic preset asset-path remapping on import and add a
   collision test.
6. Add JSON depth/string/entity-count ceilings and tests.
7. Add duplicate-entry and symlink-entry package tests.
8. Add an arbitrary valid-project property round-trip test.
9. Add crash-durability/interrupted-save tests.
10. Add preset package resource/corruption tests.
11. Add CI (`fmt`, Clippy, tests, docs) and a dependency/license/advisory gate.
12. Re-run the full verification suite and record the exact commit/fixtures.
13. Resolve the governance conflict and Phase 0 sequencing decision explicitly.
14. Record the effect-timing ownership decision and reconcile `docs/06`/`docs/07`.
15. Specify canonical hash encoding and preset v1 no-migration policy.
16. Clean up stale `NesStudio*` contract names in `docs/16`.

## 9. Verification evidence at review time

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | 118 passed, 0 failed, 1 ignored (golden regeneration). |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo tree -p nes-domain -e normal` | `nes-hardware` plus serialization/package crates; no GUI/APU/audio/MIDI/export dependency. |

No GUI, device, MIDI, export, external emulator/ROM, crash-durability,
fuzz, `cargo deny`, or license audit was run.

The independent Rust Architect review was read-only and document/report-based;
its profile denied `crates/**` and manifest access. The source inspection and
command evidence above are the lead review's, not the independent profile's.

## 10. Conclusion

The Phase 1 implementation is a coherent headless prototype and is close to a
scoped freeze. A full Phase 1 public-API/JSON freeze is **not** justified yet:
the governance/Phase 0 sequencing conflict, diagnostic schema, driver/effect
contracts (including effect-timing ownership), command growth policy, preset
store/import contract, export configuration completeness, stale contract names,
and security evidence still need owner decisions. No freeze is granted by this
review.
