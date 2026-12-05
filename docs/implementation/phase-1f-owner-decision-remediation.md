# Phase 1F — Owner-Decision Remediation

**Date:** 2026-12-04
**Status:** Implementation complete; Rust Architect review and independent QA recorded; **no freeze**, **no Phase 0 exit**, **Milestone 1 remains NOT ACCEPTED**.
**Decision record:** `docs/implementation/milestone-1-remediation/00-owner-decisions.md`
**Backlog:** `docs/implementation/milestone-1-remediation/01-remediation-backlog.md`
**Proposed freeze inventory:** `docs/implementation/milestone-1-remediation/02-proposed-freeze-inventory.md`

## 1. Scope applied

The owner decisions OD-01 through OD-12 and D-13 through D-15 were applied within
the authorized remediation scope:

- staged Phase 0 → Phase 1 contract process documented; Phase 0 exit and freeze
  remain open;
- scoped contract inventory proposed, not frozen;
- Strict Target static-hardware validation added;
- genuine historical v1 migration fixture and canonical v2 golden added;
- typed package failures added;
- preset opaque extensions preserved through `extensions.json`;
- `EffectTiming` reconciled as structural/display metadata;
- `NoteRange` invariant and growth-sensitive driver/effect shapes addressed;
- session extension traits added;
- driver-only `ExportConfiguration` v2 documented;
- stale status text synchronized;
- Phase 3 compiler remains explicitly provisional, with its driver/effect gaps
  documented rather than hidden.

## 2. Implementation changes

### 2.1 Strict Target static hardware (M1-F02 / D-14)

Added `crates/nes-domain/src/hardware_validation.rs` with
`validate_static_hardware(project)`:

- `HW-PULSE-TIMER-RANGE` — Error, pulse timer would exceed 11 bits;
- `HW-TRI-TIMER-RANGE` — Error, triangle timer would exceed 11 bits;
- `HW-PULSE-LOW-TIMER` — Warning for representable timers `0..=7`;
- `HW-DMC-REGION-VARIANT` — Error in Strict Target, Warning in Composer, for
  DMC samples referenced by a DMC instrument;
- `HW-DMC-WRAP` — Warning when a referenced converted placement crosses
  `$FFFF`; the catalog's strict driver-memory-map condition is not enforceable
  until a driver layout contract exists, so no Strict enforcement is claimed.

`DomainSession` now uses one `validate_in_mode` helper for transactions, undo/redo,
and initial state. Integrity/effect errors still reject in both modes; Strict
Target rejects hardware/driver errors atomically; Composer commits with
diagnostics. Existing note/channel, DMC length/rate/placement, and driver-limit
checks remain in their existing integrity/driver layers.

Deferred as ambiguous or out of Phase 1 scope: `HW-TRI-ULTRASONIC` (no numeric
threshold), pulse sweep warning rules (effective `sweep: None` policy), triangle
counter-zero semantics, driver memory/cycle rules, and sequence-applicability
matrix.

Tests added in `crates/nes-domain/tests/session.rs` and unit tests in
`hardware_validation.rs` cover boundaries, NTSC/PAL, Strict rollback, Composer
diagnostics, initial-state validation, low-timer warning, and DMC active-region
variant.

### 2.2 Historical v1 migration evidence (M1-F05 / D-15)

Added:

- `crates/nes-domain/tests/fixtures/all_entities_v1.json` — genuine historical
  fixture recovered from repository commit `d610a9b`;
- `crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json` — canonical
  v2 result produced by the checked-in migration and store save path, verified
  byte-for-byte against `serde_json::to_string_pretty` output;
- `crates/nes-domain/tests/migration_golden.rs` — verifies migration report,
  structural validity, identity/asset/extension preservation, and deterministic
  resave.

The test explicitly documents that historical effect operand content is not valid
under the current provisional effect registry and is not normalized. This is a
semantic compatibility limitation, not a schema migration failure.

### 2.3 Typed package errors (M1-F06 / D-13)

Added public `PackageFailure` and `PackageFailureKind` in
`crates/nes-domain/src/package.rs` with structured `kind`, `path`, `limit`,
`count`, `message`, and source access. `ProjectSaveError::Package` and
`PresetError::Package` now carry the typed failure instead of `String`.
`ProjectSaveError::JsonLimit(String)` and `ProjectLoadError::JsonLimit(String)`
were removed in favor of the typed package failure. Direct `Zip`/`Json` wrapper
variants remain provisional and are excluded from the proposed freeze until
separately reviewed.

### 2.4 Preset extension preservation (OD-11)

`PresetPackage` now carries an opaque `Extensions` map. The codec stores it in an
optional `extensions.json` package entry rather than changing `instrument.json`.
Manifest `extensions` names mirror the keys. Decode verifies the extension
checksum and preserves the map; packages without the entry load with an empty map.
Import does not auto-merge preset extensions into project instruments; that
limitation is documented and tested. `PresetPackage` is now `PartialEq` only
(the extension map contains JSON values), `extensions` is `#[serde(skip)]` so
direct serde round-trips are lossy, and adding the public field was a pre-freeze
source break; only the store/codec preserves extensions. Manifest extension names
must match the entry keys, or decode fails with a typed error.

`FilePresetStore` now has direct save/load, metadata/asset round-trip,
validation-failure-preserves-target, and Unix read-only-directory write-failure
tests (M1-F09). The write-failure test skips when run as root because root can
write through a `0o555` directory.

### 2.5 Effect timing and driver/effect shape (OD-08 / OD-12 / M1-F07)

- `EffectTiming::PerTick` renamed to `Sustained`.
- `EffectTiming`, `EffectSpec.timing`, and the module docs now state structural /
  display classification only.
- `EffectSpec`, `DriverProfile`, and `DriverLimits` are `#[non_exhaustive]` with
  constructors.
- `NoteRange` now has private fields and a fallible `new` that rejects inverted
  ranges; accessors expose lowest/highest/contains.
- Driver content, effect semantics, ABI, and provenance remain provisional.

### 2.6 Session/API boundaries (OD-04 / OD-05 / OD-07)

- Core `ProjectSession` remains unchanged and small.
- Added `ProjectSessionHistory` and `PresetImportSession` extension traits;
  `DomainSession` implements both while retaining inherent convenience methods.
- Added `DIAGNOSTIC_SCHEMA_VERSION = 1` and `Diagnostic::SCHEMA_VERSION = 1`.
  The stable core is the existing six fields; future fields remain provisional.
- Added `Project` read accessors. Public fields remain for pre-freeze
  serialization/diagnostic construction; field privatization is documented as a
  freeze prerequisite, not completed here.

### 2.7 Contract and status documentation

Updated `docs/03`, `docs/07`, `docs/08`, `docs/10`, `docs/13`, `docs/15`,
`docs/16`, `docs/17`, `docs/implementation/README.md`, the Phase 3 report,
`AGENTS.md`, and `README.md` for:

- staged Phase 0/Phase 1 ratification;
- scoped-freeze status and exclusions;
- driver-only `ExportConfiguration` v2 and future version requirement;
- preset `extensions.json`;
- historical v1 golden policy;
- diagnostic envelope;
- typed package errors;
- `EffectTiming` ownership;
- Phase 3 provisional status;
- current five-crate/feature status.

## 3. Verification evidence

All commands were run from the repository root on 2026-12-04.

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS — 243 passed, 0 failed, 1 ignored** |
| `cargo tree -p nes-domain -e normal` | **PASS** — no `nes-apu`, `nes-engine`, `nes-audio-output`, CPAL, MIDI, export, or GUI dependency |
| `cargo build --workspace --locked` | **PASS** |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| `cargo deny check` | **NOT RUN** — `cargo-deny` is not installed in this environment |

The ignored test is the explicit v2 golden-fixture regeneration helper. It was
not run. Historical fixtures were not regenerated to make tests pass; the v1 file
was recovered byte-for-byte from git history and the expected v2 file is the
canonical result of the checked-in migration.

## 4. Finding status

| Finding | Status after remediation |
|---|---|
| **M1-F01** — API/schema freeze | **Addressed within scope; not frozen.** Scoped inventory and exact provisional/stable classification recorded; owner approval still required. |
| **M1-F02** — Strict Target static hardware | **Fixed for the documented unambiguous Phase 1 subset.** Ambiguous rules documented as deferred. |
| **M1-F03** — Phase 0/Phase 1 governance | **Owner decision recorded; Phase 0 exit remains open.** No exit/acceptance claimed. |
| **M1-F04** — Phase 3 consumes provisional contracts | **Addressed as explicit provisional status and documented gaps.** Compiler API/effect-registry injection remains deferred. |
| **M1-F05** — historical v1 fixture | **Fixed.** Genuine v1 fixture, canonical v2 golden, migration-report/preservation/determinism tests, semantic limitation documented. |
| **M1-F06** — package errors | **Fixed for package-level failures.** Typed `PackageFailure`; third-party wrappers remain provisional. |
| **M1-F07** — `EffectTiming` inconsistency | **Fixed in source/docs.** Structural/display semantics and engine ownership documented; `PerTick` renamed `Sustained`. |
| **M1-F08** — stale status text | **Fixed for the inspected contradictions.** Historical reports preserved. |
| **M1-F09** — `FilePresetStore` evidence | **Fixed.** Direct file save/load and failure-preserves-target tests added. |
| **M1-F10** — formal acceptance record | **Remains open.** This is not an acceptance record; owner acceptance is still required. |

## 5. Contracts remaining provisional

- `Diagnostic` beyond the six-field schema-version-1 core and all
  compiler-facing diagnostic completeness.
- `DriverProfile` content/capabilities, driver ABI, provenance, licensing, memory
  maps, and export mappings.
- `EffectRegistry` content and effect execution/runtime scheduling.
- `ProjectCodec`/`PresetCodec` implementation details; stores are the intended
  boundary.
- `DomainSession` implementation-specific extras and history counts.
- `Project` field encapsulation/accessor migration.
- Phase 3 compiler request/identity, target-driver encoding/parity, and effect
  execution registry.
- Third-party `Zip`/`Json` wrapper error variants.
- Ambiguous static-hardware warning rules listed in §2.1.
- Preset import extension merge policy.

## 6. Freeze and acceptance state

- **Freeze ready for owner approval:** **NO.** The proposed inventory and
  independent reviews exist, but owner approval is absent. The inventory also
  records that `Project` field privatization is deferred; the owner must
  explicitly accept that deferral before any scoped freeze can include the
  mutation policy.
- **Phase 0 exited:** **NO.**
- **Milestone 1 accepted:** **NO — remains NOT ACCEPTED.**

## 7. Remaining limitations and risks

- No external hardware/console/emulator conformance claim.
- `cargo deny`/license/advisory review not rerun; license decision remains open.
- Project field encapsulation is documented but not completed.
- Driver/effect/compiler contracts remain provisional.
- Historical v1 effects are schema-valid but not semantically valid under the
  current provisional effect registry.
- Preset extensions are preserved in the package but not merged during import.
- Ambiguous hardware warning rules and Phase 6 compiled rules remain deferred.

## 8. Independent review record

**Rust Architect review:** recorded separately by the Rust Architect. Its findings
were addressed in this remediation: DMC referenced-sample scope, preset
manifest/entry integrity, extension checksum/content-hash tests, `PresetPackage`
shape documentation, extension-trait status, DMC wrap strict-conditional
limitation, `StrictTarget` documentation, stale “timing semantics” wording,
`cargo deny` status wording, and Composer/preflight diagnostic clarity.

**Independent QA:** `docs/implementation/milestone-1-remediation/03-independent-qa-review.md`.
QA ran `cargo fmt`, Clippy, the full workspace suite (243 passed, 0 failed, 1
ignored), the dependency tree, build, and docs; it did not run `cargo deny`
because the tool is unavailable. QA found:

- **D-1 (fixed after review; QA rechecked):** the migration golden now has no
  trailing newline and `migration_golden.rs` asserts byte-exact equality with
  canonical `serde_json::to_string_pretty` output. QA’s narrow recheck confirmed
  the 13,601-byte golden is byte-identical both to the migrated project output
  and to the store’s saved `project.json`.
- **D-2 (documented):** Composer initial-state diagnostics are not surfaced by the
  constructor; use transaction `ChangeSet.diagnostics`. Documented in docs/16.
- **D-3 (owner decision pending):** `Project` field privatization is deferred and
  requires explicit owner acceptance before a scoped freeze that includes the
  mutation policy.
- **D-4 (disclosed):** potential dead/unreachable package-error variants are
  labeled provisional/dead in the proposed freeze inventory.

**QA verdict:** ready to enter owner freeze review conditionally; **not ready for
Milestone 1 acceptance**, no freeze granted, Phase 0 not exited.
