# Milestone 1 Remediation — Final Report

**Date:** 2026-12-04
**Repository:** `/home/ovidio/Projects/chipcomposer`
**HEAD:** `4c53672` (working tree intentionally dirty with remediation changes)
**Status:** Remediation complete for owner review.
**Milestone 1:** **NOT ACCEPTED**
**Phase 0:** **NOT EXITED**
**Contract freeze:** **NOT GRANTED**

> No files were staged, committed, pushed, reset, or discarded. Historical audit
> reports under `docs/review/milestone-1-final-audit/` were preserved.

---

## 1. Owner decisions applied

All recorded owner directions were applied within the authorized scope.

| Decision | Applied direction |
|---|---|
| **OD-01** | Remediation performed only as pre-gate prototype work; no Phase 0 exit or baseline acceptance claimed. |
| **OD-02** | Staged Phase 0 technical baseline → consistency review → Phase 1 scoped ratification → owner-approved freeze documented in `docs/13-development-roadmap.md`. |
| **OD-03** | Scoped-freeze classification and proposed symbol inventory created; no contract frozen. |
| **OD-04** | Public-type classification documented; `Project` read accessors added; `NoteRange` made private with fallible constructor. Full `Project` field privatization remains deferred. |
| **OD-05** | Core `ProjectSession` kept small; `ProjectSessionHistory` and `PresetImportSession` extension traits added. |
| **OD-06** | `ProjectCodec`/`PresetCodec` remain public but explicitly provisional; stores remain the intended stable boundary. |
| **OD-07** | Minimal versioned diagnostic envelope: `DIAGNOSTIC_SCHEMA_VERSION = 1`, six-field stable core, future fields provisional. |
| **OD-08** | `DriverProfile`, `DriverLimits`, and `EffectSpec` are `#[non_exhaustive]` with constructors; content/semantics remain provisional. |
| **OD-09** | Driver-only `ExportConfiguration` v2 documented; future export groups require a new format version. |
| **OD-10** | Prototype limitations for fuzzing, crash durability, security hardening, and external dependency review recorded; license/distribution gates remain open. |
| **OD-11** | Opaque preset extensions preserved through optional `extensions.json`; manifest/entry consistency enforced. |
| **OD-12** | `EffectTiming` is structural/display metadata; `PerTick` renamed `Sustained`; engine retains execution/scheduling ownership. |
| **D-13** | Typed `PackageFailure`/`PackageFailureKind`; opaque `Package(String)` and `JsonLimit(String)` removed from current source. |
| **D-14** | Strict Target static-hardware pass implemented and integrated atomically. |
| **D-15** | Genuine historical v1 fixture and byte-exact canonical v2 golden added; historical effect operands not normalized. |

---

## 2. Finding status

| Finding | Status |
|---|---|
| **M1-F01** — API/schema freeze | **Addressed within scope; not frozen.** Scoped inventory and status classification recorded in `02-proposed-freeze-inventory.md`. |
| **M1-F02** — Strict Target static hardware | **Fixed for the documented unambiguous subset.** Timer range, pulse low-timer warning, referenced-sample DMC active-region variant, and DMC wrap warning. Ambiguous rules deferred. |
| **M1-F03** — Phase 0/Phase 1 governance | **Addressed within scope.** Staged process recorded; Phase 0 exit remains open. |
| **M1-F04** — Phase 3 provisional contracts | **Addressed within scope.** Compiler API/identity gaps explicitly marked provisional; driver/effect injection deferred. |
| **M1-F05** — historical v1 evidence | **Fixed.** Genuine fixture, canonical v2 golden, migration report, identity/asset/extension preservation, deterministic resave, and semantic limitation covered. |
| **M1-F06** — package errors | **Fixed for package-level failures.** Typed `PackageFailure`; direct `Zip`/`Json` wrappers remain provisional. |
| **M1-F07** — `EffectTiming` | **Fixed.** Structural/display semantics, `Sustained`, and engine ownership documented. |
| **M1-F08** — stale status text | **Fixed for inspected contradictions.** Historical reports preserved. |
| **M1-F09** — `FilePresetStore` | **Fixed.** Direct file save/load, metadata/assets, validation-failure, and Unix write-failure evidence. |
| **M1-F10** — formal acceptance record | **Open.** None exists and none is claimed. |

---

## 3. Implemented changes

### 3.1 Strict Target static hardware (M1-F02 / D-14)

Added `crates/nes-domain/src/hardware_validation.rs` with
`validate_static_hardware(project)`:

- `HW-PULSE-TIMER-RANGE` — Error; pulse timer exceeds 11 bits.
- `HW-TRI-TIMER-RANGE` — Error; triangle timer exceeds 11 bits.
- `HW-PULSE-LOW-TIMER` — Warning; representable pulse timer in `0..=7`.
- `HW-DMC-REGION-VARIANT` — Error in Strict Target, Warning in Composer, for
  DMC samples referenced by a DMC instrument lacking the active-region variant.
- `HW-DMC-WRAP` — Warning when a referenced converted placement crosses `$FFFF`.
  The catalog’s strict driver-memory-map condition is not enforceable without a
  driver layout contract; no Strict enforcement is claimed.

`DomainSession` now uses one `validate_in_mode` helper for transactions,
undo/redo, and initial state. Strict rejects hardware/driver errors atomically;
Composer commits with diagnostics.

Deferred as ambiguous or out of Phase 1 scope: `HW-TRI-ULTRASONIC`, pulse sweep
warning rules, triangle counter-zero semantics, driver memory/cycle rules, and
sequence-applicability validation.

### 3.2 Historical v1 migration (M1-F05 / D-15)

Added:

- `crates/nes-domain/tests/fixtures/all_entities_v1.json` — genuine historical
  fixture recovered byte-for-byte from commit `d610a9b`;
- `crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json` —
  byte-exact canonical v2 output (13,601 bytes, no trailing newline);
- `crates/nes-domain/tests/migration_golden.rs` — migration report, structural
  validity, byte-level canonical equality, identity/asset/extension preservation,
  deterministic resave, and documented effect-semantic limitation.

Historical effect operands are not normalized to satisfy the current provisional
registry.

### 3.3 Typed package errors (M1-F06 / D-13)

Added public `PackageFailure` and `PackageFailureKind` with structured
`kind`/`path`/`limit`/`count` accessors and non-contractual display text.
`ProjectSaveError`, `ProjectLoadError`, and `PresetError` use typed
`PackageFailure` for package-level failures. `Package(String)` and
`JsonLimit(String)` are no longer present in current source.

Direct `Zip`/`Json` wrapper variants remain provisional and are excluded from
the proposed freeze until separately reviewed.

### 3.4 Preset extension preservation (OD-11)

`PresetPackage` carries opaque extensions in an optional `extensions.json`
package entry, not `instrument.json`. The manifest extension names mirror the
entry keys; decode requires the entry when names are declared and rejects
missing/mismatched key sets. Extension checksums and semantic hashes are covered
by tests.

Known shape constraints:

- `PresetPackage` is `PartialEq` only (extension values are JSON).
- `extensions` is `#[serde(skip)]`, so direct serde round-trips are lossy; only
  `PresetStore`/`PresetCodec` preserve extensions.
- Adding the public field was a pre-freeze source break; the record is not
  `#[non_exhaustive]`.
- Import does not auto-merge preset extensions into project instruments.

`FilePresetStore` has direct save/load, metadata/asset, validation-failure, and
Unix write-failure tests (M1-F09).

### 3.5 Effect timing and driver/effect shape (OD-08 / OD-12 / M1-F07)

- `EffectTiming::PerTick` renamed to `Sustained`.
- `EffectTiming`, `EffectSpec.timing`, and module docs state structural/display
  classification only.
- `EffectSpec`, `DriverProfile`, and `DriverLimits` are `#[non_exhaustive]` with
  constructors.
- `NoteRange` uses private fields and a fallible `new` rejecting inverted ranges.
- Driver content, effect semantics, ABI, and provenance remain provisional.

### 3.6 Session/API boundaries (OD-04 / OD-05 / OD-07)

- Core `ProjectSession` remains unchanged and small.
- Added `ProjectSessionHistory` and `PresetImportSession` extension traits.
- Added `DIAGNOSTIC_SCHEMA_VERSION = 1` and `Diagnostic::SCHEMA_VERSION = 1`.
- Added `Project` read accessors. Public fields remain for pre-freeze
  serialization/diagnostic construction; field privatization is a documented
  freeze prerequisite.

### 3.7 Contract/status documentation

Updated:

- `docs/03-functional-requirements.md`
- `docs/07-domain-model.md`
- `docs/08-project-format.md`
- `docs/10-hardware-validation-specification.md`
- `docs/13-development-roadmap.md`
- `docs/15-risks-and-open-questions.md`
- `docs/16-api-contracts.md`
- `docs/17-architecture-decision-records.md`
- `docs/implementation/README.md`
- `docs/implementation/phase-3-domain-engine-integration.md`
- `AGENTS.md`
- `README.md`

---

## 4. Contracts still provisional

- Full API/schema freeze and the scoped-freeze record.
- `Diagnostic` fields beyond the six-field schema-version-1 core; compiler-facing
  diagnostics.
- Driver content, ABI, provenance, licensing, and memory-map rules.
- Effect execution/runtime scheduling and full effect-registry semantics.
- `ProjectCodec`/`PresetCodec` implementation details.
- `DomainSession` implementation extras and history counts.
- `Project` field encapsulation/mutation policy.
- Phase 3 compiler identity, target-driver encoding/parity, and effect-execution
  registry.
- Direct `Zip`/`Json` error wrapper variants and dead/unreachable package-error
  variants.
- Ambiguous static-hardware rules and the DMC wrap strict-driver-map condition.
- Preset import extension-merge policy.

---

## 5. Verification evidence

All commands were run from the repository root on 2026-12-04.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS — 243 passed, 0 failed, 1 ignored** |
| `cargo tree -p nes-domain -e normal` | **PASS** — no APU/engine/audio-output/CPAL/MIDI/export/GUI dependency |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `git diff --check` | **PASS** |
| `cargo deny check` | **NOT RUN** — `cargo-deny` is not installed |

The ignored test is the explicit v2 fixture regeneration helper. It was not run.
Historical fixtures were not regenerated to make tests pass.

---

## 6. Independent QA

QA report: `docs/implementation/milestone-1-remediation/03-independent-qa-review.md`.

QA independently ran the command set and confirmed:

- v1 fixture is byte-identical to `git show d610a9b:...`;
- migration reproduces the golden and preserves identity/assets/extensions;
- Strict atomicity, Composer diagnostics, typed errors, preset extensions, and
  dependency isolation;
- no frozen/Phase 0/M1 acceptance claims.

QA findings:

- **D-1 (fixed and rechecked):** golden trailing-newline mismatch. The golden is
  now 13,601 bytes with no trailing newline; `migration_golden.rs` enforces
  byte-exact canonical JSON.
- **D-2 (documented):** `DomainSession::new` does not surface Composer initial
  diagnostics; consumers use `ChangeSet.diagnostics`.
- **D-3 (owner acceptance pending):** `Project` field privatization is deferred.
- **D-4 (disclosed):** potential dead/unreachable package-error variants are
  labeled provisional/dead.

**QA verdict:** ready to enter owner freeze review **conditionally**; **not ready
for Milestone 1 acceptance**.

---

## 7. Files changed

### Modified

- `AGENTS.md`
- `README.md`
- `crates/nes-domain/src/codec.rs`
- `crates/nes-domain/src/driver.rs`
- `crates/nes-domain/src/effect.rs`
- `crates/nes-domain/src/lib.rs`
- `crates/nes-domain/src/migration.rs`
- `crates/nes-domain/src/package.rs`
- `crates/nes-domain/src/persistence.rs`
- `crates/nes-domain/src/preset.rs`
- `crates/nes-domain/src/preset_codec.rs`
- `crates/nes-domain/src/project.rs`
- `crates/nes-domain/src/session.rs`
- `crates/nes-domain/src/validation.rs`
- `crates/nes-domain/tests/common/mod.rs`
- `crates/nes-domain/tests/preset.rs`
- `crates/nes-domain/tests/public_api.rs`
- `crates/nes-domain/tests/session.rs`
- `crates/nes-domain/tests/store.rs`
- `crates/nes-engine/src/compiler.rs`
- `docs/03-functional-requirements.md`
- `docs/07-domain-model.md`
- `docs/08-project-format.md`
- `docs/10-hardware-validation-specification.md`
- `docs/13-development-roadmap.md`
- `docs/15-risks-and-open-questions.md`
- `docs/16-api-contracts.md`
- `docs/17-architecture-decision-records.md`
- `docs/implementation/README.md`
- `docs/implementation/phase-3-domain-engine-integration.md`

### Added

- `crates/nes-domain/src/hardware_validation.rs`
- `crates/nes-domain/tests/migration_golden.rs`
- `crates/nes-domain/tests/fixtures/all_entities_v1.json`
- `crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json`
- `docs/implementation/phase-1f-owner-decision-remediation.md`
- `docs/implementation/milestone-1-remediation/00-owner-decisions.md`
- `docs/implementation/milestone-1-remediation/01-remediation-backlog.md`
- `docs/implementation/milestone-1-remediation/02-proposed-freeze-inventory.md`
- `docs/implementation/milestone-1-remediation/03-independent-qa-review.md`

`docs/review/milestone-1-final-audit/` remains preserved as the pre-existing
untracked audit set, including the owner decision packet.

Nothing was staged. No commit or push was performed.

---

## 8. Freeze and acceptance state

- **Freeze ready for owner approval:** **NO.** A proposed inventory exists and QA
  considers it ready for owner review, but no owner-approved freeze record exists.
- **Owner acceptance of `Project` privatization deferral:** **pending.**
- **Phase 0 exited:** **NO.**
- **Milestone 1 accepted:** **NO — remains NOT ACCEPTED.**

The proposed freeze inventory is ready for owner review, not for a freeze grant.
Phase 0 exit and Milestone 1 acceptance remain separate owner decisions.
