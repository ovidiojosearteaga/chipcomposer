# Milestone 1 Remediation — Music-Domain Implementation Follow-up Review

**Date:** 2026-12-06  
**Review mode:** Read-only, narrow follow-up  
**Status:** No substantive in-scope objection identified. This is not QA
certification, a contract freeze, Phase 0 exit, or Milestone 1 acceptance.

## 1. Scope and controlling decisions

Reviewed the current domain delta in `preset.rs`, `tests/preset.rs`,
`tests/migration_golden.rs`, and `tests/walking_skeleton.rs`, with the related
format/API/owner-decision documentation and
`10-music-domain-contract-review.md`.

The controlling boundaries are ODR-05 (preset extensions are preserved on
package/store round-trip only; direct `PresetPackage` Serde is not lossless;
import must neither silently merge nor discard extensions), ODR-06 (historical
v1 data remains identifiable and unnormalized, with semantic incompatibility
reported), and ODR-04 (no generic asset-byte transfer guarantee). ODR-01 through
ODR-03 and ODR-07 remain as described in the prior review: Project JSON v2 is
distinct from Rust API stability; public fields and command completeness remain
provisional; only the six-field in-process Diagnostic core is accepted; and
Phase 0 exit is separate from Milestone 1 acceptance.

## 2. Preset extension import and file-store evidence

`import_preset_into` captures the extension keys before consuming the package,
does not copy them into the new project's `Instrument.extensions`, and adds a
`PRESET-EXTENSIONS-NOT-IMPORTED` warning to the returned
`PresetImportResult.warnings` when the package has extensions. The updated
`preset_import_preserves_extensions_in_the_package_only` test checks both the
empty project-instrument extension map and the warning. This explicitly reports
the intentional non-merge at the import-result boundary; it does not claim that
the extension payload is retained in Project data.

The file-backed preset test now saves a package with a nonempty extension map
and checks that `load_file` returns that map. This is evidence for the approved
package/store round-trip guarantee, not direct Serde persistence or generic
asset-byte transfer. The explicit extension-map assertion avoids relying solely
on `PresetPackage`'s Serde-skipped field or its derived equality.

No substantive objection under ODR-05 or ODR-04.

## 3. Historical v1 preservation and semantic incompatibility

The migration test compares the historical v1 JSON with the canonical migrated
v2 golden after adding only the v2 `preset_metadata: null` field to the
historical representation. It also checks loaded-project equality with the
golden, canonical JSON output, structural validity, identity, asset reference,
and project extension values, followed by deterministic package resave. This is
sufficient evidence that the historical fixture's represented information,
including effect IDs and operands, is not normalized or discarded by this
migration.

The separate semantic test confirms Composer mode and structural validity,
then verifies `EFFECT-OPERAND` from effect validation and from
`DomainSession::new`. Thus successful structural migration is not presented as
semantic compatibility; the incompatibility is explicitly reported at the
documented validation/session boundary. No normalization or validation bypass
is evidenced.

No substantive objection under ODR-06. The distinction between migration/load
warnings and later effect/session diagnostics remains accurately described.

## 4. Nested JSON behavior

The added tests cover acceptance of omitted optional v2 fields with canonical
`null` output, known tagged-enum forms, unknown payload fields across the tested
tagged variants, and a nested unknown field rejected through package loading
after the test updates the package checksum. The package-load case also checks
that a failed load retains the prior asset cache. These tests are consistent
with the documented rule that unknown core fields—including tagged payload
fields—are rejected, while only explicit extension maps are opaque.

No substantive nested-JSON behavior or documentation mismatch identified in
the reviewed delta.

## 5. Verification boundary

No Cargo or QA commands were run. This review inspected the scoped source,
tests, and documentation only; it does not certify that tests pass or make any
QA, freeze, Phase 0, or Milestone 1 acceptance determination.
