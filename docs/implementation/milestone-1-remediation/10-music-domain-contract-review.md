# Milestone 1 Remediation — Music-Domain Contract Review

**Date:** 2026-12-06  
**Review mode:** Read-only, bounded domain review  
**Status:** No domain-specific objection to the proposed **Project JSON Schema v2-only** review scope. This is not a Rust API freeze, Phase 0 exit, or Milestone 1 acceptance.

## 1. Scope applied

This review covers canonical serialized Project v2 data and invariants, the
implemented/tested mutation surface, nested tagged-enum unknown-field handling,
package load/save preservation, historical v1 migration and semantic reporting,
preset extension round-trips, and the deferred generic asset-byte boundary.

The controlling owner decisions for this review are:

- The scoped freeze under consideration is Project JSON Schema v2 only, not the
  Rust source API. Public `Project` fields and incomplete command coverage remain
  provisional/accepted for this scope.
- The stable `Diagnostic` boundary is the six-field in-process core only.
- Generic asset-byte transfer is deferred and outside the store-trait freeze.
- Preset extensions are guaranteed through the package/store path, not direct
  `PresetPackage` Serde.
- Historical v1 migration may pass structural validation while current effect
  semantics reject session construction; that incompatibility must remain
  identifiable and explicit, with no normalization or data loss.
- Phase 0 exit and Milestone 1 acceptance are separate decisions.

## 2. Canonical Project v2 and preservation

The serialized `Project` root in `crates/nes-domain/src/project.rs` contains the
documented identity, metadata, hardware, songs, patterns, instruments, samples,
driver selection, validation preferences, extensions, and `next_id`. The
corresponding song, pattern, instrument, sample, and value records are in
`song.rs`, `pattern.rs`, `instrument.rs`, and `sample.rs`. Version-2
`Instrument.preset_metadata` is serialized as nullable metadata; the v1
migration explicitly materializes `null`.

The all-entity fixture and package evidence are concrete:

- `tests/fixtures/all_entities_v2.json` is checked against the builder by
  `golden_fixture_matches_the_builder`.
- `golden_fixture_round_trips_through_the_store` checks decoded Project
  equality and a loaded sample asset.
- `golden_fixture_round_trips_byte_identically` checks deterministic package
  save/load/save.
- `extensions_are_preserved_at_documented_scopes` in
  `tests/walking_skeleton.rs` checks project, song, and instrument extension
  values.
- `tests/property_roundtrip.rs::generated_valid_projects_round_trip` exercises
  generated valid multi-song projects through `MemoryProjectStore`.

`validate_integrity` checks document/reference invariants including global ID
uniqueness and `next_id`, pattern row/effect ordering and bounds, channel/kind
references, timing shape, loop targets and unique loop scopes, instrument/sample
references, and sample metadata/layout constraints. `ProjectCodec::encode`
validates before writing; `ProjectCodec::decode` parses the current schema (or
migrates an older one), validates referenced asset hashes and structural
integrity, and only then replaces its in-memory asset cache. `store.rs` and
`tests/store.rs::failed_load_does_not_replace_previous_assets` provide evidence
that a failed load does not replace the prior asset cache.

No Project v2 schema or data-preservation defect was identified in these paths.
This assessment does not imply that every policy or semantic validation pass is
part of native persistence: Composer-compatible, structurally representable
data is retained rather than normalized on save.

## 3. Nested enums and unknown core fields

The relevant tagged enum declarations now deny unknown payload fields:
`InstrumentParameters`, `PulseVolumeMode`, `NoiseVolumeMode`,
`NoteValue`, `VolumeOperation`, `EffectOperand`, `RefreshProfile`,
`LoopScope`, `PresetSampleAsset`, `ProjectLocation`, and
`SuppressionScope`. Their enclosing project records also deny unknown core
fields. In `ProjectCodec::decode`, current-version `project.json` is deserialized
into the typed model before it can be returned; unknown typed fields therefore
fail load instead of being silently dropped and later resaved.

Evidence includes `tagged_enum_payloads_reject_unknown_core_fields_and_accept_known_forms`,
`remaining_tagged_enum_payloads_reject_unknown_fields`, and
`unknown_core_fields_are_rejected_by_deserialization` in
`tests/walking_skeleton.rs`, plus the canonical package round-trip tests above.
The tests exercise the Serde types directly rather than rebuilding a complete
ZIP package with an unknown nested field. Also, the current suite has no
individual adversarial unknown-field case for `RefreshProfile` or
`VolumeOperation`; their declarations do carry `deny_unknown_fields`.
These are evidence-breadth limitations, not observed implementation defects:
the codec uses the same typed deserialization path.

## 4. Implemented mutation surface (not a completeness claim)

`command.rs::DomainCommand` currently provides note/instrument/volume/effect
edits; pattern resize/create/delete/duplicate/rename; song/section/order-row
create/delete/rename and order-cell/row-count edits; song timing/loops; sample
import/delete; instrument field changes; composition-mode and driver changes;
and atomic `Batch`. `session.rs` applies these through a transaction path.

Representative tests include `note_edit_reports_changed_pattern_and_advances_revision`,
`undo_and_redo_restore_canonical_documents`, `batch_is_atomic_and_one_history_item`,
`failed_batch_leaves_the_project_and_history_untouched`,
`pattern_create_duplicate_rename_and_guarded_delete`,
`song_section_and_order_commands_are_transactional`,
`sample_import_allocates_a_new_id_and_delete_is_guarded`,
`volume_edits_are_undoable`, and
`duplicate_song_loop_scopes_reject_transaction_without_changing_history`.
Strict/Composer behavior is exercised by
`composer_commits_driver_errors_and_strict_rejects_the_switch` and
`strict_transaction_rolls_back_on_driver_error`.

This is the implemented and tested surface, not a demand for full command
coverage. Some serialized Project state has no corresponding command, and
public mutable fields remain available; neither is treated here as a JSON
Schema v2 objection or Rust API freeze prerequisite under the owner decision.

## 5. Historical v1 migration and current effect semantics

`migration.rs::migrate_v1_to_v2` adds only the nullable
`preset_metadata` field and does not rewrite effect data. In
`tests/migration_golden.rs::historical_v1_fixture_migrates_to_canonical_v2_and_resaves_deterministically`,
the genuine historical fixture is compared with the checked-in canonical v2
result, and identity, asset references, extensions, migration reporting, and
deterministic resave are checked.

`historical_v1_effect_semantics_are_documented_as_limited_not_normalized`
confirms the migrated project is structurally valid in Composer mode, while
`EffectRegistry::with_provisional_builtins().validate` reports
`EFFECT-OPERAND` and `DomainSession::new` returns that diagnostic as
`DomainError::Integrity`. The data is not normalized or bypassed.
`docs/08-project-format.md` §5 explicitly records this pre-gate limitation.

Reporting boundary: `ProjectCodec::decode` populates `LoadedProject.warnings`
from structural integrity validation; the effect-semantic incompatibility is
reported by effect validation/session initialization, not included in the
migration report or load warnings. The current fail-closed path remains
identifiable and explicit at that semantic boundary. Consumers must handle the
session-construction error rather than interpreting successful schema migration
as proof of editability.

## 6. Preset extensions, diagnostics, and asset-byte boundary

`PresetPackage.extensions` is `#[serde(skip)]` in `preset.rs`. That is consistent
with the reviewed guarantee: `PresetCodec::encode`/`decode` store extensions in
the separate `extensions.json` entry, mirror keys in the manifest, and verify
its checksum. `tests/preset.rs::preset_extensions_survive_round_trip_without_changing_instrument_document`,
the manifest mismatch/missing-entry/checksum tests, and
`preset_import_preserves_extensions_in_the_package_only` cover this package
path and the intentional no-auto-merge behavior. Direct Serde serialization of
`PresetPackage` does not preserve `extensions`; this is documented in
`docs/16-api-contracts.md` §3 and is not an objection under the stated boundary.

The only stable `Diagnostic` contract considered here is the six-field
in-process envelope (`rule_id`, `severity`, `layer`, `stage`, `message`,
`location`). Although the type derives Serde and carries a schema-version
constant, diagnostics are not persisted in project/preset packages; this review
does not infer a diagnostic wire format or additional value-stability promises.

`ProjectStore` and `PresetStore` expose package load/save but not generic asset
byte transfer. Concrete codecs/stores own asset insertion and retrieval, and
preset import returns ID/path maps without transferring embedded bytes into
project storage. This is an acknowledged deferred capability boundary, not a
reason to widen or freeze the generic traits in this review. The traits must not
be represented as a complete generic DMC asset-transfer API.

## 7. Review conclusion and verification boundary

Within the scoped Project JSON Schema v2 review, no substantive blocking
domain-contract objection was identified. The explicit limitations above remain
visible: incomplete mutation coverage is provisional, the generic asset-byte
capability is deferred, preset extension preservation is package/store-only,
and historical v1 effect semantics can block session initialization after a
successful structural migration.

This review did not run Cargo commands; it inspected the working-tree source,
tests, fixtures, and current documentation. The latest follow-up QA report
(`08-independent-qa-followup-review.md`) records its verification separately;
those results are not represented here as newly run. This report grants no
freeze, does not certify Milestone 1 acceptance, and makes no Phase 0 exit
determination.
