# Milestone 1 Remediation — Rust Architect Follow-up Review

**Date:** 2026-12-06  
**Reviewer:** Rust Architect (read-only advisory review)  
**Baseline HEAD:** `2dc68be5756430691314e2138e699a6d389ca9b1e98cea1f89dbda3e8591a2eb`  
**Scope:** Authorized loop-invariant, nested-Serde, and migration/session follow-up changes; related unresolved API and persistence boundaries  
**Status:** Findings and owner decisions below are advisory. No API/schema is approved or frozen.

> This review did not edit source or specification files, stage or commit changes,
> or certify the milestone. The only file created for this review is this report.

## 1. Summary

The loop-scope validation implements the documented uniqueness invariant without
changing public types or command signatures. Its scope key is injective across
the current `LoopScope` variants, and the diagnostic matches the owner-authorized
ID and classification. The direct validation and atomic `SetSongLoops` tests
cover rejection and preservation of project/history state.

The `deny_unknown_fields` additions enforce the existing project-format rule
that unknown core fields fail to load. They do not change serialized output or
the known schema shape; they do make previously tolerated unknown input fail.
The explicitly authorized strict behavior for `PresetSampleAsset`,
`SuppressionScope`, and `ProjectLocation` is present. `ProjectLocation` now also
rejects unknown fields when directly deserialized for diagnostics; that
consequence was disclosed and accepted. The changes do not settle whether direct
diagnostic Serde is a stable wire contract.

The v1 fixture test and the added `docs/08-project-format.md` note make a narrow,
accurate claim: migration and structural validation pass, while current
provisional effect validation prevents `DomainSession::new` in Composer mode.
They do not normalize the historical effect or claim it is editable.

The reviewed changes do not resolve the public Rust mutation policy, diagnostic
and suppression stability, or the asset-transfer gap in the generic store
traits. Those remain owner decisions before any relevant API/schema freeze.

## 2. Evidence and affected paths

Read the applicable repository instructions and contracts: `AGENTS.md`,
`docs/README.md`, `docs/07-domain-model.md`, `docs/08-project-format.md`,
`docs/13-development-roadmap.md`, `docs/16-api-contracts.md`, and
`docs/17-architecture-decision-records.md`. Read the current owner record,
backlog, proposed freeze inventory, independent QA report, final remediation
report, and owner freeze review under
`docs/implementation/milestone-1-remediation/`.

The reviewed working-tree diff contains changes in:

- `crates/nes-domain/src/validation.rs`
- `crates/nes-domain/src/instrument.rs`
- `crates/nes-domain/src/pattern.rs`
- `crates/nes-domain/src/song.rs`
- `crates/nes-domain/src/preset.rs`
- `crates/nes-domain/tests/walking_skeleton.rs`
- `crates/nes-domain/tests/session.rs`
- `crates/nes-domain/tests/migration_golden.rs`
- `docs/08-project-format.md`

Relevant unchanged consumers/boundaries include `crates/nes-domain/src/session.rs`,
`crates/nes-domain/src/persistence.rs`, `crates/nes-domain/src/preset.rs`,
`crates/nes-domain/src/preset_codec.rs`, and `crates/nes-domain/src/project.rs`.
The domain remains headless; no dependency direction or crate boundary changed.

## 3. Findings

### 3.1 Loop-scope uniqueness

`crates/nes-domain/src/validation.rs` (`validate_songs`, around line 1157)
builds an internal `BTreeSet` key as `(scope_discriminant, section_id, order)`.
The discriminants `0`, `1`, and `2` separate song, section, and order scopes.
For a song scope the other fields are fixed; for a section scope the section ID
distinguishes scopes; for an order scope both section ID and order distinguish
scopes. Thus distinct current scopes cannot collide, and equal scopes do collide.
The mapping does not require adding `Ord`/`Hash` to the public `LoopScope` API.
The validator still calls `validate_loop_point` for every entry, so duplicate
scope reporting does not suppress target-integrity checks.

On each repeated key, validation emits `DOMAIN-LOOP-SCOPE-DUPLICATE` with
`Severity::Error`, `RuleLayer::Integrity`, `AnalysisStage::SchemaReference`,
and `ProjectLocation::Song { song }`. This matches the explicitly authorized
diagnostic boundary. `tests/walking_skeleton.rs` covers direct rejection and
acceptance of distinct Song/Section/Order scopes. `tests/session.rs` verifies
that `SetSongLoops` rejects atomically, retaining project, revision, undo
length, and redo length.

**Assessment:** Correct for the present enum and contract. The set performs
`O(n log n)` work in the number of loops and introduces no mutation. As a
test-strengthening implication—not a correctness defect—add duplicate Section
and Order scope cases if the owner/QA wants field-by-field regression coverage;
the current duplicate cases exercise Song scope, while the distinct-scope case
exercises the section/order key fields.

### 3.2 Unknown fields in tagged payloads

`docs/08-project-format.md` §4 states that unknown core fields are load errors
and that forward-compatible opaque data belongs in `extensions`. The diff adds
`deny_unknown_fields` to these tagged enums:

- `InstrumentParameters`, `PulseVolumeMode`, `NoiseVolumeMode`
  (`instrument.rs`);
- `NoteValue`, `VolumeOperation`, `EffectOperand` (`pattern.rs`);
- `RefreshProfile`, `LoopScope` (`song.rs`);
- `PresetSampleAsset` (`preset.rs`);
- `ProjectLocation`, `SuppressionScope` (`validation.rs`).

This is a Serde input-acceptance change, not a field/variant/tag or emitted JSON
shape change. Canonical known payloads continue to use their existing tags and
fields. Previously ignored extra payload fields will now produce deserialization
errors, consistent with the written core-field rule. That also means a future
core-field addition still needs the documented format-version/migration
treatment; this attribute does not itself freeze a schema or version.

The explicitly approved types and consequences are:

- `PresetSampleAsset`: rejects unknown fields in preset tagged payloads.
- `SuppressionScope`: rejects unknown fields in project-persisted suppressions.
- `ProjectLocation`: rejects unknown fields for direct deserialization as well
  as when nested in `SuppressionScope::ExactInstance`. Diagnostics are not saved
  in project/preset packages, but public diagnostic Serde can be used directly;
  that strictness was disclosed and accepted.

**Test/evidence note:** `tests/walking_skeleton.rs` covers known and unknown
payloads for the main instrument, note, loop, effect-operand, preset-asset,
suppression, and location paths. It does not directly test unknown payloads for
each changed enum (`NoiseVolumeMode`, `VolumeOperation`, and `RefreshProfile`
are examples). It also exercises direct Serde types rather than a full package
load containing an unknown nested field. These are reasonable additional tests
for QA if exhaustive per-type and package-boundary evidence is required; the
Serde behavior is directly relevant to the codecs’ parse path.

**Assessment:** In scope for enforcing the existing nested-core-field rule.
No project/preset schema shape changed. `ProjectLocation` and
`SuppressionScope` strictness is correctly called out as a Rust deserialization
boundary, not hidden as a serialization-only change.

### 3.3 Historical v1 migration and session limitation

`crates/nes-domain/tests/migration_golden.rs` now asserts that the loaded v1
fixture is in Composer mode and passes `validate_integrity`, then demonstrates
that the provisional effect registry produces `EFFECT-OPERAND` and that
`DomainSession::new` returns `DomainError::Integrity` containing that
diagnostic. It uses the existing historical fixture and does not rewrite it.

`docs/08-project-format.md` §5 accurately distinguishes successful schema
migration/structural integrity from editable-session initialization. In
particular, it does not claim that migration guarantees session compatibility,
that every v1 effect is valid under current semantics, or that migration
normalizes or bypasses validation.

**Assessment:** No overclaim identified in the changed test or documentation.
This remains a real compatibility policy decision: whether to accept this
pre-gate limitation or later specify a compatibility path. The current review
does not authorize normalization or change the effect registry.

## 4. Unresolved boundaries for owner review

### 4.1 Rust mutation API versus serialized project schema

`docs/07-domain-model.md` §1 and `docs/16-api-contracts.md` §1 explicitly say
that public fields are a provisional read/serialization surface and that
supported document mutation goes through `ProjectSession`. In the implementation,
`Project` and nested records still have public fields, and callers can construct
or mutate an owned project before passing it to a session. The read accessors do
not prevent that. The current `DomainCommand` set also does not cover every
documented edit.

**Human decision needed:** define whether any future ratification covers only
the JSON/package schema, the current Rust source shape, or a validated mutation
guarantee as well. If direct field access remains, specify its exclusion from
the supported mutation contract; if encapsulation is required, authorize a
construction/access/edit plan and accept the source-compatibility consequences.
This review makes neither choice.

### 4.2 Diagnostics and persisted suppressions

`Diagnostic::SCHEMA_VERSION` / `DIAGNOSTIC_SCHEMA_VERSION` in
`validation.rs` are constants, not a serialized version field. `Diagnostic`
itself has `deny_unknown_fields`; the changed `ProjectLocation` type is also
strict. Thus direct diagnostic JSON is not an open-ended forward-compatible
wire format merely because the Rust constant is named “schema version”.
Separately, `WarningSuppression.rule_id` is persisted in project validation
preferences (`project.rs`), while `RuleId` is a string and
`validate_suppression` currently checks only that a reason is nonempty
(`validation.rs`). Unknown, renamed, or removed rule IDs and suppression
matching/version behavior are not defined by the reviewed changes.

**Human decision needed:** before freezing a diagnostic boundary, decide whether
version 1 describes only an in-process API or a serialized diagnostic format;
whether message text and rule-ID values are stable; and how stale/unknown
persisted suppression IDs are treated. The `ProjectLocation` strictness already
authorized does not answer these questions.

### 4.3 Serialization boundary and preset extensions

The format contract governs project/preset packages, but public types also
derive Serde and may be used directly. The reviewed changes preserve emitted
shape and enforce the format rule on nested tagged payloads. They do not resolve
whether direct Serde usage itself is a compatibility contract. Separately,
`PresetPackage.extensions` is `#[serde(skip)]`: direct `PresetPackage` Serde
round-trips omit extensions, while package `PresetCodec`/`PresetStore`
round-trips preserve the separate `extensions.json` entry. OD-11 and current
docs disclose this narrower package guarantee and the no-auto-merge import
limitation.

**Human decision needed:** state the exact future contract boundary—package
codec/store behavior, raw Serde values, or both—and keep the existing
`PresetPackage` direct-Serde limitation explicit unless broader preservation is
separately approved and designed.

### 4.4 Generic project/preset store asset transfer

`ProjectStore` (`persistence.rs`) loads/saves `Project` and returns
`LoadedProject` without asset bytes. Project asset insertion/retrieval is on
concrete stores. `PresetStore` (`preset.rs`) likewise returns a `PresetPackage`
whose embedded sample metadata refers to assets; concrete preset codec/store
methods own the bytes. Preset import returns ID/path mappings but does not, by
itself, transfer those bytes into project storage. Therefore a consumer using
only the generic traits cannot express the complete generic DMC asset
load/save/import workflow. This is consistent with the owner freeze review’s
finding that the intended store boundary remains incomplete; no trait change is
made here.

Viable options and compatibility consequences:

| Option | Benefits | Compatibility and design costs |
|---|---|---|
| Put asset-bearing load/save operations or asset bytes directly on the existing store traits/results | A single generic boundary can express complete package and DMC workflows. | Adding required trait methods breaks downstream implementors. Adding fields to public result/package structs can break struct literals and increases ownership/memory-transfer decisions. Atomicity across project metadata and asset bytes must be specified. |
| Add a separate, composable asset capability/interface or transfer service | Keeps the core metadata/persistence trait smaller; an additive capability can avoid changing existing trait implementors. It can expose asset transfer only to DMC workflows. | A store implementing only the existing trait still cannot promise DMC asset support. Capability composition, asset identity/path validation, errors, and atomic project/preset import behavior need a separate contract. |
| Deliberately keep the existing traits metadata/package-document-only and leave asset access concrete/provisional | Avoids immediate source changes and permits continued prototype work. | Must explicitly narrow the trait guarantee; generic consumers cannot claim full DMC asset persistence/import through `ProjectStore`/`PresetStore` alone. |

**Advisory recommendation—not an approved decision:** do not freeze either
store trait as a complete DMC persistence boundary yet. Prefer evaluating a
separate composable asset capability or transfer service over adding mandatory
asset methods to the core traits, because it can preserve existing implementors
and isolate asset ownership. This is a direction for owner/consumer review, not
a proposed trait signature or authorization to change APIs. Whichever option is
chosen must define atomicity and path/hash remapping across preset import.

## 5. Status, verification, and gates

At review time, `HEAD` remained the supplied baseline. The working tree contained
the nine authorized modified source/spec paths listed above, with no staged
diff. At final status inspection, the report created by this review and an
additional untracked path,
`docs/implementation/milestone-1-remediation/08-independent-qa-followup-review.md`,
were also visible. The latter was not read or modified by this review.
`git diff --check` completed without errors. No Cargo tests, format check,
Clippy, or build were run by this read-only review; the prior QA command results
in `03-independent-qa-review.md` and `04-final-remediation-report.md` predate
this follow-up delta and are not evidence that these new tests passed.

No finding in this report grants or implies an API/schema freeze, Phase 0 exit,
or Milestone 1 acceptance. The controlling owner/status records continue to say:

- **Contract freeze:** not granted.
- **Phase 0:** not exited.
- **Milestone 1:** **NOT ACCEPTED**.

## 6. Precise owner decisions requested

1. Define future freeze scope for Rust field mutation/source API separately from
   serialized project schema, including the status of incomplete validated
   command coverage.
2. Define diagnostic API versus wire-format guarantees, rule/message stability,
   and stale/unknown persisted suppression behavior.
3. Decide whether direct Serde is a supported persistence contract beyond the
   package codec/store behavior, including the already-disclosed preset-extension
   limitation.
4. Choose or defer the generic asset-transfer boundary for project and preset
   stores before treating those traits as a complete persistence abstraction.
5. Explicitly accept the historical v1 Composer-session limitation or authorize
   a separately specified compatibility policy; do not normalize historical
   effects under this review.

These are requests for owner decisions, not approvals or contract edits.
