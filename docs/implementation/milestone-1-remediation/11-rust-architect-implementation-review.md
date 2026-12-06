# Milestone 1 Closure — Rust Architect Implementation Review

**Date:** 2026-12-06  
**Review mode:** Bounded, read-only follow-up  
**Status:** Advisory review of the implementation delta and Record A inventory only. Record A remains **NOT FROZEN** pending owner sign-off; this review is not QA certification, Milestone 1 acceptance, or Phase 0 exit.

## 1. Question and controlling status

Does the current Rust delta and `12-project-json-v2-freeze-inventory.md`
faithfully describe the owner-authorized Project JSON v2 representation and its
compatibility behavior, without freezing the complete Rust API or unrelated
validation/runtime behavior?

The controlling directions are ODR-01 through ODR-07 in
`00-owner-decisions.md`: Project JSON v2 only; public fields and incomplete
command coverage remain provisional; the stable diagnostic boundary is the
six-field in-process representation; diagnostic Serde, RuleId values, and
suppression behavior remain provisional; generic asset transfer is deferred;
preset extensions are preserved through package/store behavior, not direct
Serde; historical v1 effect information is not rewritten and semantic
incompatibility remains explicitly identifiable; Phase 0 exit and Milestone 1
acceptance are separate owner decisions.

## 2. Implementation and evidence reviewed

### 2.1 Strict tagged-variant deserialization

The private wire enums in `instrument.rs`, `pattern.rs`, `song.rs`, and
`validation.rs` represent unit variants with empty struct payloads and use
`deny_unknown_fields`. The public enums retain their existing `Serialize`
derives and tag/rename attributes, so the reviewed delta does not alter their
emitted unit forms. The implementation and tests agree on the intended
known-form/unknown-payload behavior:

- `tests/walking_skeleton.rs::all_project_tagged_enum_variants_reject_unknown_payload_fields`
  supplies each current project tagged form—including unit variants—and tests
  that adding an unknown field fails.
- `tagged_enum_payloads_reject_unknown_core_fields_and_accept_known_forms`
  checks representative nested and adjacent-tagged forms.
- `nested_unknown_project_fields_fail_package_load_instead_of_being_resaved`
  changes a valid package’s nested `driver_sequence` payload, refreshes the
  project checksum, and checks that package load fails with a JSON error while
  the previously loaded asset cache remains intact.

No concrete mismatch was found between those cases and the private-wire
deserializers. This is source/test inspection, not an assertion that the tests
were executed.

### 2.2 Optional values and migration

The omitted-v2 and optional-field tests in `walking_skeleton.rs` match the
implementation: `preset_metadata` accepts omitted or `null` input and is emitted
canonically as `null`; other Project `Option` fields accept absent/`null` and
canonicalize to `null`. The inventory separately identifies the skipped preset
reference hashes, which are outside Project JSON v2.

`tests/migration_golden.rs` checks the v1 migration report, compares the
historical JSON to the migrated golden with only `preset_metadata: null`
inserted, preserves identity/assets/extensions, and checks deterministic
resave. Its separate semantic test confirms `EFFECT-OPERAND` during effect
validation and session initialization without rewriting historical operands.
This matches ODR-06 and the reporting boundary in `docs/08-project-format.md`.

Preset tests cover memory and file-backed package/store extension round-trips,
manifest/entry and checksum failures, and import that does not merge extensions
but returns `PRESET-EXTENSIONS-NOT-IMPORTED`. They do not claim direct
`PresetPackage` Serde is lossless. `tests/store.rs` supplies the cited project
package/cache and atomic-save cases; the generic stores are correctly described
as lacking generic asset-byte insertion/retrieval.

### 2.3 Concrete inventory corrections

1. **`TickIndex` is outside the Project JSON v2 object graph.** The inventory’s
   §2.3 scalar table lists `TickIndex` as a serialized v2 type. In the reviewed
   source it is defined in `crates/nes-domain/src/ids.rs` and re-exported, but
   has no occurrence in any serialized Project field or nested Project type
   (the only source references are its definition and re-export). Listing its
   standalone Serde form therefore reaches beyond the exact Project JSON v2
   inventory and could be read as freezing an unrelated Rust value type.
   **Correction:** remove it from §2.3, or explicitly mark it as excluded
   context rather than a Project JSON v2 symbol.

2. **The accepted explicit-null form for `EffectOperand::None` is not stated.**
   In `pattern.rs`, `EffectOperandWire.value` is `Option<serde_json::Value>`.
   Serde maps both a missing `value` and `"value": null` to `None`, and the
   `EffectOperandTag::None` branch accepts either. Thus the reader currently
   accepts both `{"type":"none"}` and `{"type":"none","value":null}`; canonical
   serialization still emits the former. Inventory §2.5 says `"none"` has no
   `value`, while §3 describes the exact reader/canonical behavior. The existing
   test exercises the no-value form but not explicit `null`.
   **Correction:** make Record A explicit whether `value:null` is an accepted
   noncanonical v2 input. If accepted, document it and add a focused regression
   case; if rejected, the deserializer and test need a corresponding change
   before the inventory can claim that narrower input shape.

### 2.4 Status and review-provenance wording

- `docs/07-domain-model.md` §11 still calls the six fields “the stable
  schema-version-1 core.” That wording is stale/ambiguous under ODR-03, which
  approves only the six-field **in-process** representation and explicitly
  leaves diagnostic Serde/wire schema provisional. `docs/16-api-contracts.md`,
  `validation.rs`, and the inventory use the narrower wording. Synchronize §11
  with ODR-03; no new policy decision is needed.
- Inventory header lines 8–10 cite reports 09 and 10 as review evidence. Those
  reports predate the current `12` exact inventory: report 09 discusses the
  earlier broad `02-proposed-freeze-inventory.md`, and report 10 reviews the
  implementation/scope rather than this exact symbol list. They are useful
  background evidence but should not imply that either reviewed Record A as
  currently written. Attribute this direct inventory review to this report and
  keep final independent QA marked pending.
- The closure status in the owner addendum, roadmap, ADR note, and current
  inventory correctly keeps Record A pending, Phase 0 not exited, and Milestone
  1 not accepted. The exclusions for Rust API completeness, diagnostic Serde,
  rule/suppression semantics, generic asset transfer, and effect/runtime
  behavior are explicit. No broader Rust, validation, or runtime contract is
  presented as frozen, apart from the `TickIndex` inventory overreach above.

## 3. Risks, alternatives, and test implications

The two inventory corrections are bounded but material to an exact freeze:
including `TickIndex` could extend the schema decision to a standalone Rust
type; omitting the `EffectOperand::None` null input could leave compatibility
behavior underspecified. The alternatives for the latter are to document and
test the already accepted input form, or to reject it and test the stricter
reader behavior. The first preserves current acceptance; the second narrows
accepted input and would be a behavior change.

The diagnostic wording and review-evidence citation are documentation/status
corrections only. The existing nested-variant, package-load, migration, preset,
and store tests are aligned by inspection; the explicit `EffectOperand` null
case is the only test gap identified here.

## 4. Precise owner/Orchestrator action

Before Record A is offered for sign-off:

1. Remove or explicitly exclude `TickIndex` from the Project JSON v2 inventory.
2. Decide whether `{"type":"none","value":null}` is part of accepted v2 input,
   then align the inventory and a focused regression test with that decision.
3. Replace the stale “schema-version-1” wording in `docs/07-domain-model.md`
   with the approved in-process-only diagnostic status.
4. Qualify the 09/10 citations as prior scope/implementation reviews, not review
   of the exact current inventory; keep QA and owner sign-off explicitly
   pending.

No decision is requested here on API stabilization, asset architecture,
suppression policy, or historical effect normalization/compatibility beyond
ODR-06.

## 5. Verification boundary

Read-only inspection covered the specified implementation, test, specification,
owner-decision, prior-review, and inventory paths, plus the current diff. No
source, inventory, specification, owner record, or prior report was changed.
No tests, formatter, Clippy, or QA commands were run, as instructed. This review
does not certify their results or Milestone 1 closure.
