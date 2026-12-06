# Milestone 1 — Rust Architect Contract-Freeze Review

**Date:** 2026-12-06  
**Reviewer:** Rust Architect (read-only advisory review)  
**Inspected HEAD:** `2dc68be5756430691314e2138e699a6d389ca9b1e98cea1f89dbda3e8591a2eb`  
**Status:** Advisory review of the owner-directed, JSON-only freeze scope; this report does not certify Milestone 1 or Phase 0.

## 1. Question and owner-directed status

The question is whether the current source, tests, and proposed inventory can
support freezing **Project JSON Schema v2 and its documented compatibility
behavior only**, without freezing the complete Rust public API.

The current owner direction controls this review:

- Public Rust `Project` fields and incomplete command coverage remain accepted
  prototype/provisional surface, not part of this freeze.
- The only stable `Diagnostic` scope is its six-field **in-process** core:
  `rule_id`, `severity`, `layer`, `stage`, `message`, and `location`.
  Diagnostic Serde, rule-ID values, and suppression semantics remain provisional.
- Generic asset-byte transfer is deferred and outside the frozen guarantees of
  `ProjectStore`/`PresetStore`.
- Preset extension preservation is a package/store guarantee through
  `extensions.json`, not a direct `PresetPackage` Serde guarantee.
- Historical v1 migration must preserve its original effect information and
  explicitly report current semantic incompatibility; it must not rewrite
  effects. The accepted limitation is schema migration/load success followed
  by `EFFECT-OPERAND` failure at effect/session validation.
- Phase 0 exit and Milestone 1 acceptance remain separate owner decisions.

No prior unresolved choice is reopened here. The concrete discrepancy is that
the current proposed inventory still describes a broad Rust API freeze and
therefore cannot be adopted unchanged as the exact JSON-only inventory.

## 2. Findings and evidence

### 2.1 Project JSON v2 is separable from the Rust API

The serialized root shape is implemented by `Project` in
`crates/nes-domain/src/project.rs:23-48`; its fields align with the v2
`project.json` example in `docs/08-project-format.md:77-95`. Nested document
records are in `song.rs`, `pattern.rs`, `instrument.rs`, `sample.rs`, and
`validation.rs`. `serde_helpers.rs` serializes hardware channel/region values
as named strings. The public fields do not need to become Rust API guarantees
for their current serialized names and document meaning to be frozen.

The native codec serializes `Project` as pretty JSON
(`crates/nes-domain/src/codec.rs:77-87`) and parses the package document after
manifest/version handling and migration (`codec.rs:146-194`). The root and
nested records use `deny_unknown_fields`; tagged payload enums also reject
unknown fields. Unknown data is preserved only through the explicit project,
song, and instrument extension maps, consistent with `docs/08-project-format.md
§4, §6`. Existing evidence includes:

- `tests/golden_fixture.rs:18-28, 45-78`: builder-to-v2 JSON equality, store
  round-trip, and deterministic package round-trip;
- `tests/walking_skeleton.rs:456-461, 464-589`: root and representative tagged
  payload unknown-field rejection with canonical known payload acceptance;
- `tests/property_roundtrip.rs`: generated project round-trips.

Canonical output and accepted input should be stated separately in the exact
inventory. In particular, `Instrument.preset_metadata` has
`#[serde(default)]` in `instrument.rs:19-24`: canonical v2 serialization writes
the field, including `null` when absent, while current Serde also accepts an
omitted optional value as `None`. The v1 migration inserts `null` before
deserialization. This is compatible with the documented optional-field rule,
but a freeze record should not accidentally turn “always emitted canonically”
into “missing v2 input is rejected.”

No Rust source-compatibility guarantee follows from these JSON checks. The
owner-directed freeze can name wire fields, serialized enum forms, extension
locations, unknown-core-field behavior, version rules, and canonical JSON
behavior while explicitly excluding public field visibility, constructors,
command coverage, and other Rust signatures.

### 2.2 Historical v1 migration preserves the effect information and reports the limitation

`crates/nes-domain/src/migration.rs:83-97` only inserts
`preset_metadata: null` where absent; it does not rewrite effect IDs or
operands. The genuine historical source and migrated golden retain matching
effect operands, for example `pitch.slide_down` with a `word` operand and
`volume.set` with a `pair` operand at
`tests/fixtures/all_entities_v1.json:163-189` and
`tests/fixtures/all_entities_v1_migrated_v2.json:163-189`.

`tests/migration_golden.rs:81-141` compares the migrated project with the
checked-in canonical v2 golden, checks identity/assets/extensions, then
resaves and reloads deterministically. Its second test
(`migration_golden.rs:143-182`) confirms structural validity, the
`EFFECT-OPERAND` semantic failure, and `DomainSession::new` rejection. The
source of that failure is the current provisional built-in registry
(`effect.rs:137-173, 221-232`), invoked by the default session constructor
(`session.rs:141-153, 185-199`).

The reporting boundary is important: `ProjectStore::load` / codec decode checks
structural integrity, not the provisional effect registry. The semantic
incompatibility is reported when that registry is run and is returned during
session construction. `docs/08-project-format.md:151-172` now makes this
distinction explicit and says the migration neither normalizes effects nor
bypasses validation. The reviewed source/test/docs therefore support the
owner-accepted limitation without claiming that successful package load makes
the project editable.

### 2.3 Diagnostic core and persisted project suppression data are distinct

`validation.rs:147-179` defines the six fields and version constant; the type
derives Serde and has `deny_unknown_fields`, but the constant is not a serialized
wire-version field. Diagnostics are not saved in project/preset packages
(`docs/16-api-contracts.md:147-154`). The six-field guarantee can remain
in-process only; the derived diagnostic Serde behavior is not thereby a
wire-format contract.

By contrast, `WarningSuppression` is part of `Project` JSON:
`project.rs:189-219` serializes its `rule_id`, `scope`, and `reason`, and
`SuppressionScope`/nested `ProjectLocation` define encoded enum shapes. Thus a
JSON-v2 inventory must include the current persisted shape and field/tag
spellings. That does **not** freeze the set or meaning of rule IDs, their
stability over time, suppression matching behavior, or direct diagnostic
serialization.

There is a wording mismatch to keep from becoming an accidental guarantee:
`validation.rs:21-24, 161-164` documents `RuleId` / `Diagnostic.rule_id` as a
“Stable diagnostic rule identifier,” while the current owner direction leaves
rule-ID values provisional. This is documentation language, not evidence that
the registry is complete or already frozen; the owner decision controls. The
exact inventory/report should explicitly distinguish the six-field in-process
field from the provisional stability of its values.

### 2.4 Stores and preset extensions

The generic traits expose domain package operations, not generic byte transfer:
`ProjectStore` in `persistence.rs:74-89` has `load` and `save`, and
`LoadedProject` contains project/migration/warnings but no asset bytes
(`persistence.rs:54-63`). `PresetStore` in `preset.rs:108-119` similarly has
package load/save. Concrete codecs and stores own asset caches and provide
inherent insertion/lookup methods (`codec.rs:41-74`; `store.rs:20-38, 81-99`;
`preset_codec.rs:32-60, 322-359, 386-423`). Preset import returns ID/path
remappings but does not transfer bytes (`preset.rs:338-438`). This matches the
owner decision to defer generic asset-byte transfer; it is not a missing
guarantee in the JSON schema and must not be silently added to a frozen store
claim.

Preset extension behavior is consistent with the owner boundary:
`PresetPackage.extensions` is `#[serde(skip)]` (`preset.rs:24-49`);
`PresetCodec` writes/loads the map through `extensions.json` and manifests its
keys (`preset_codec.rs:63-118, 210-247`). Tests verify store round-trip,
separation from `instrument.json`, key/checksum errors, and deterministic
resave (`tests/preset.rs:335-368, 370-479`). Direct `PresetPackage` Serde
therefore does not preserve extensions, as also explicitly documented in
`docs/16-api-contracts.md:257-264`. The package/store-only guarantee is
well-supported; no broader direct-Serde guarantee should be inferred.

## 3. Exact-inventory consistency and status

`docs/implementation/milestone-1-remediation/02-proposed-freeze-inventory.md`
is not an exact inventory for the current owner-directed scope if adopted
unchanged:

- §§3.1-3.5 enumerate many Rust symbols and mark them proposed-stable, including
  IDs, entities, values, methods, validation functions, and diagnostic
  classifications. The owner decision freezes Project JSON v2, not those Rust
  APIs.
- §3.6 marks `ProjectStore`, `PresetStore`, result types, and related services
  proposed-stable. It does not state the new explicit exclusion of generic
  asset-byte transfer from their frozen guarantees.
- §3.4 lists `RuleId`, `ProjectLocation`, and `SuppressionScope` as proposed
  stable. The JSON-v2 serialized suppression shape must be distinguished from
  provisional rule-ID values and suppression semantics; direct diagnostic
  Serde is excluded.
- §5.10 makes Project field encapsulation a freeze prerequisite, which is not
  part of the current JSON-only freeze decision.

The inventory can be reconciled without reopening those decisions: make the
inventory wire-format based (root/nested fields, enum encodings, null/default
and unknown-field behavior, extension maps, v2 writer/reader compatibility,
and documented v1 migration), list package/store guarantees separately from
Rust API signatures, and mark excluded/provisional semantics explicitly. Keep
compressed ZIP-byte identity out of the promise: `docs/08-project-format.md
§2` makes it secondary and defines reproducibility by content/semantic identity.

Status text in the earlier owner record and follow-up reports predates the
current owner instruction: `00-owner-decisions.md:5`, reports `06`, `07`, and
`08`, and `docs/13-development-roadmap.md:47-55, 98-101` say no freeze has been
granted. Treat those statements as stale only with respect to the newly directed
scoped freeze. They remain correct that Phase 0 exit and Milestone 1 acceptance
are separate and have not been granted by this review.

## 4. Risks, alternatives, and test implications

**Risks if the inventory is left broad:** a JSON-schema freeze could be read as
freezing public Rust fields, command coverage, diagnostic wire behavior, rule
IDs/suppression semantics, or generic asset transfer despite the owner’s
exclusions. Conversely, an inventory that omits the encoded suppression shape
or optional/null behavior would underspecify actual v2 JSON compatibility.

**Bounded alternatives:**

1. Use a JSON/package-compatibility inventory with explicit wire-level
   guarantees and exclusions. This matches the owner decision and lets the Rust
   representation evolve, subject to preserving the frozen format.
2. Expand to a Rust API freeze or generic asset capability. That would be a
   materially broader contract with source-compatibility/ownership consequences
   and is contrary to the current owner scope; it is not recommended here.

**Test implications:** existing evidence covers canonical v2 JSON, package
round-trips, unknown-field rejection, v1 structural migration, preservation of
legacy effect values, and explicit semantic failure. No new test is required by
this advisory review. When recording the exact freeze, retain tests that
separately assert canonical emitted JSON and accepted legacy input; do not make
direct diagnostic Serde, rule-ID stability, generic asset transfer, or direct
`PresetPackage` extension preservation acceptance criteria. The current
follow-up QA report `08-independent-qa-followup-review.md` records its own
verification; I did not run or certify QA.

## 5. Precise human decision and verification performed

The owner scope decision is already explicit; **no additional policy decision
is requested** on Rust API inclusion, asset bytes, diagnostic Serde/rule IDs,
preset extensions, or the accepted v1 semantic limitation. The remaining
administrative action is for the Orchestrator to produce/update the exact
wire-format inventory and synchronize superseded “no freeze” status text with
that decision. Separate explicit owner decisions are still required for Phase
0 exit and Milestone 1 acceptance; this review makes neither.

Read-only inspection only. Shell commands executed:

- `git status --short && git diff --stat && git diff -- docs/implementation/milestone-1-remediation`
- `git diff -- crates/nes-domain/src crates/nes-domain/tests docs/08-project-format.md docs/implementation/README.md && git diff --no-index /dev/null docs/implementation/milestone-1-remediation/07-rust-architect-followup-review.md; true`
- `git rev-parse HEAD && git status --short`
- `git status --short && git diff --stat`

HEAD matched the baseline above. Existing modified and untracked paths were
preserved, including the subsequently visible untracked
`10-music-domain-contract-review.md`. No Cargo tests, format check, Clippy,
`git diff --check`, or QA run was performed by this review. No source, spec,
inventory, owner record, or prior report was edited; this file is the only
authored path.
