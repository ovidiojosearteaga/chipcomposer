# Record B — Milestone 1 Acceptance

**Prepared:** 2026-12-06  
**Status:** **ACCEPTED** by the project owner on 2026-12-06, following Record A
approval. This acceptance is limited to the stated Milestone 1 scope and
documented limitations.  
**Separate freeze record:** [Record A — Project JSON Schema v2 Freeze
Inventory](12-project-json-v2-freeze-inventory.md).  
**Phase 0:** **NOT EXITED**; no Phase 0 decision is requested or implied here.

> This is the owner-facing evidence packet and records the owner's Record B
> acceptance in §7. Record A's Project JSON v2 approval and Record B's Milestone
> 1 acceptance are separate decisions. Phase 0 exit is not granted here.

## 1. Owner decisions applied

The controlling closure decisions are recorded in
[`00-owner-decisions.md`](00-owner-decisions.md), addendum ODR-01–ODR-07:

- Project JSON Schema v2 and documented compatibility only; complete Rust API
  stability excluded.
- Existing public Project fields may remain; API/source compatibility and
  command completeness remain provisional.
- Six-field in-process Diagnostic representation only; serialization, RuleId
  values, warning suppression, and future compiler diagnostics remain
  provisional.
- Generic store asset-byte transfer deferred; package/store guarantees are
  narrowly described.
- Preset extensions are preserved through the package/store path only. Direct
  `PresetPackage` Serde is not a lossless persistence interface. Import does not
  merge extensions and now reports when it does not carry them into Project.
- Historical v1 migration may succeed structurally while current effect
  semantics reject session initialization; original information is preserved
  and incompatibility reported without normalization.
- Phase 0 exit and Milestone 1 acceptance are separate owner decisions.

## 2. Milestone 1 criteria and evidence

The current criteria are the Phase 1 acceptance bullets in
`docs/13-development-roadmap.md` §3, as reconciled to the explicit owner
decisions above.

| Criterion | Evidence and result | Status |
|---|---|---|
| Golden all-entity Project round-trip and migrations pass. | `tests/golden_fixture.rs`: builder/schema equality, structural validation, store round-trip, deterministic package save/load/save. `tests/migration_golden.rs`: genuine historical v1 fixture, migration report, exact canonical v2 golden, IDs/assets/extensions, effect-data preservation, deterministic resave. Focused command results are recorded in §5. | **Implementation/evidence complete.** |
| Strict/Composer transaction behavior and undo/redo/property tests pass. | `tests/session.rs` covers Strict rejection/atomicity, Composer diagnostics, undo/redo, batch rollback, preset import, and duplicate-loop transaction rollback. `tests/walking_skeleton.rs` covers duplicate Song/Section/Order loop scopes and nested JSON payload validation. `tests/property_roundtrip.rs` covers generated valid Project round-trips. | **Implementation/evidence complete.** |
| `nes-domain` has no dependency on APU, engine, audio output, CPAL, MIDI, or GUI. | `cargo tree -p nes-domain -e normal`; final observed output is recorded in §5. | **Confirmed by observed command output.** |
| Project JSON schema is frozen for Phase 3 consumers; changes require contract review. | Exact symbol-level inventory: [Record A](12-project-json-v2-freeze-inventory.md). Owner approval is limited to this JSON-only scope; a complete Rust API freeze is explicitly excluded. | **Record A approved; schema frozen within the exact inventory.** |

The Rust API remains provisional by owner decision; this record does not claim
that all fields, mutations, commands, or Rust signatures are frozen.

## 3. Technical baseline reconciliation

| Baseline comparison | Observed implementation | Closure disposition |
|---|---|---|
| Approved Project JSON v2 shape vs Serde structures | `Project` and nested song, pattern, instrument, sample, and persisted validation-suppression types implement the wire shape inventoried in Record A. Explicit extension maps are the only opaque/extensible document locations. | Exact fields, tags, options, enums, helpers, and exclusions are enumerated in Record A. |
| Symbol-level inventory vs serialized Project graph | `TickIndex` is a public transparent newtype but has no occurrence in any serialized Project field or nested Project type. `EffectOperand::None` accepts absent or explicit-null `value`; canonical serialization omits `value`. | `TickIndex` is removed from the frozen JSON symbol list. Explicit-null acceptance is documented and covered by `effect_operand_none_accepts_explicit_null_but_serializes_canonically_without_value`. |
| Unknown core fields vs nested enum parsing | The existing strict attributes covered structured tagged payloads, but unit variants could accept extra fields. A complete variant test exposed this discrepancy. | Added private strict wire deserializers for unit tagged variants without changing canonical JSON. Tests cover every current Project tagged variant and a real package-load failure for an unknown nested unit-variant field. |
| Canonical v2 vs optional/default fields | `preset_metadata` is always emitted in canonical v2 output but is accepted as omitted input due to `#[serde(default)]`. Other `Option` fields accept omitted input and canonicalize to `null` unless explicitly skipped. | Documented the distinction and added focused omission/canonical-output tests. Existing all-entity and v1 migration fixtures remain unchanged. |
| Future-version policy vs code | The v2 reader rejects any `format_version > 2`; there is no compatible read path for a higher format version with a lower minimum-reader requirement. | Clarified the current behavior in `docs/08-project-format.md`; no speculative future compatibility path added. |
| Migration implementation vs historical v1 information | v1→v2 adds missing `preset_metadata: null`; effect IDs and operands are not rewritten. Structural load succeeds, while provisional effect validation/session initialization reports `EFFECT-OPERAND`. | Accepted as the explicit ODR-06 limitation. Test compares the historical v1 JSON with the canonical v2 golden after only the permitted insertion and asserts the semantic failure. Earlier reports 06–08 recorded the decision as open before this addendum; they remain unchanged historical snapshots. The controlling current decision is ODR-06 in `00-owner-decisions.md`, also reflected in the current format documentation and specialist reviews. |
| Package/store behavior vs generic asset transfer | Project/preset package stores validate package contents, required asset references/hashes, and verified save/load behavior. Generic `ProjectStore`/`PresetStore` methods do not provide asset-byte insertion/retrieval or cross-store transfer. | Existing package guarantees retained and documented; generic asset exchange explicitly deferred. No AssetStore architecture added. |
| Preset extension behavior vs direct Serde | Preset codecs carry nonempty extensions via `extensions.json` and manifest keys/checksums. `PresetPackage.extensions` is Serde-skipped; import does not merge it into Project. | Added file-backed extension round-trip evidence and an explicit `PRESET-EXTENSIONS-NOT-IMPORTED` warning. Direct Serde is explicitly excluded from the lossless guarantee. |
| Diagnostic core vs diagnostic wire/suppression behavior | `Diagnostic` has six fields and derives Serde, but the schema-version constant is not a serialized version field. `RuleId` is persisted as a string in Project suppression records. | Six-field in-process representation is the only approved stable diagnostic boundary; comments/docs no longer imply wire or RuleId value stability. Suppression semantics remain provisional. |
| Diagnostic wording/status | `docs/07-domain-model.md` previously called the six fields a stable "schema-version-1 core"; that overstated an in-process-only decision. | Updated to ODR-03 wording; diagnostic wire compatibility remains excluded. |
| Review evidence attribution | Reviews 09/10 were scope/implementation reviews predating the exact Record A inventory; review 11 identified the bounded corrections above. | Inventory distinguishes prior scope reviews from the exact-inventory recheck. Focused QA passed; Record B is recorded in §7, and both owner decisions are recorded in §8 of the owner decision record. |
| Validation and runtime semantics vs JSON shape | Structural validation runs on package save/load, and transactions run their current validation passes. These are distinct from syntactic JSON deserialization and the Project JSON schema. | Validation policy/catalog, target-driver effects, compiler/runtime behavior, and full suppression policy are not presented as frozen by Record A. Existing relevant tests remain part of the Milestone 1 evidence. |
| Hardware-derived serialized labels | Hardware Research review `17-hardware-schema-label-review.md` found the `rp2a03`/`rp2a07` region mapping, five channel strings, and `ntsc`/`pal` strings match source and cited scope. | No mismatch found. A direct `rp2a07` serialized-string regression case is not present; source declares the explicit rename and an existing Strict test exercises `Rp2a07` behavior. Logged as a non-blocking evidence-breadth note, not an external hardware/APU claim. |
| Lossless persistence wording vs historical editability | Project package migration preserves the original Project JSON and required assets, but ODR-06 permits an historical effect to fail the current effect/session validator after structural migration. | Clarified the Project Format and Export specification to distinguish lossless document persistence from guaranteed current Composer session/editability. QA's targeted ODR-06 recheck passed; no code contract changed. |

## 4. Accepted limitations and deferred work

- The Rust domain API, public-field mutation, and complete command coverage are
  provisional.
- The six-field `Diagnostic` core is in-process only. Diagnostic Serde,
  diagnostic wire compatibility, RuleId value lifecycle, suppression behavior,
  and future compiler diagnostic completeness are provisional.
- Project/preset store traits do not provide generic asset-byte insertion,
  retrieval, or transfer. Concrete asset operations remain provisional.
- Direct Serde round-tripping of `PresetPackage` does not guarantee extension
  preservation. Preset package/store round-trip is the supported guarantee.
- Preset extension import does not merge extension values into Project
  instruments; the current import reports that omission. An import namespace or
  merge policy is deferred.
- Historical v1 structural migration does not guarantee current Composer
  session/effect execution compatibility. `EFFECT-OPERAND` is explicitly
  reported; no data rewriting is performed.
- Complete hardware-rule catalogs, driver ABI/provenance, compiler/runtime
  semantics, target parity, external hardware/emulator conformance, licensing,
  GUI, MIDI, and production readiness remain separate work/gates.
- Phase 0 exit is not part of this acceptance packet and remains a separate
  owner decision.

## 5. Verification evidence

The required commands were run after implementation/specification changes and
before focused QA. The results below are observed local command results; they
are not independent QA certification.

| Exact command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS**, 255 passed, 0 failed, 1 ignored. The ignored test is the explicit golden-fixture regeneration helper. |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `cargo tree -p nes-domain -e normal` | **PASS**, exit 0. Output contains `nes-hardware`, Serde/JSON, hashing, temporary-file, error, and ZIP crates; no APU, engine, audio output, CPAL, MIDI, export, or GUI dependency. |
| `git diff --check` | **PASS**, exit 0 |
| `cargo deny check` | **PASS**, exit 0; advisories, bans, licenses, and sources all `ok`. Duplicate-entry warnings remain for `jni-sys` (0.3.1/0.4.1), `syn` (2.0.119/3.0.10), `thiserror` (1.0.69/2.0.21), and `thiserror-impl` (1.0.69/2.0.21). |

Focused Project/domain commands:

| Exact command | Observed result |
|---|---|
| `cargo test -p nes-domain --test walking_skeleton --locked` | **PASS**, 37 passed, 0 failed |
| `cargo test -p nes-domain --test golden_fixture --locked` | **PASS**, 4 passed, 0 failed, 1 ignored regeneration helper |
| `cargo test -p nes-domain --test migration_golden --locked` | **PASS**, 2 passed, 0 failed |
| `cargo test -p nes-domain --test preset --locked` | **PASS**, 16 passed, 0 failed |
| `cargo test -p nes-domain --test store --locked` | **PASS**, 10 passed, 0 failed |
| `cargo test -p nes-domain --test session --locked` | **PASS**, 34 passed, 0 failed |

The workspace command includes all unit/integration suites and property tests.
The ignored golden regeneration helper is not part of acceptance and will not be
run.

## 6. Specialist and independent review

| Review | Status |
|---|---|
| Rust Architect bounded review of owner-directed JSON-only scope | `09-rust-architect-contract-freeze-review.md` |
| Music Domain bounded review of schema, session, migration, and persistence | `10-music-domain-contract-review.md` |
| Rust Architect implementation review of strict unit-variant deserialization and exact inventory | `11-rust-architect-implementation-review.md`; identified bounded corrections, now applied |
| Rust Architect targeted recheck of the four inventory/status corrections | `16-rust-architect-inventory-recheck.md`; no remaining objection in that bounded scope |
| Music Domain follow-up review of preset extension import disclosure and file-store evidence | `14-music-domain-implementation-review.md`; no substantive objection |
| Hardware Research review of frozen hardware-derived wire labels | `17-hardware-schema-label-review.md`; no mismatch; notes non-blocking coverage gap for a focused `rp2a07` wire test |
| Sequencing review of loop uniqueness implementation/tests vs schema freeze boundary | `18-sequencing-loop-review.md`; no defect; loop validation is not part of Record A |
| One focused independent QA closure review | `15-independent-qa-closure-review.md`; focused pass, no concrete in-scope defect; one ODR-06 wording correction received targeted QA recheck |

Substantive objections and any one-time in-scope correction will be recorded
with concrete evidence. No general audit cycle is authorized.

## 7. Milestone 1 recommendation and owner sign-off

**Recommendation before sign-off:** The technical baseline and required local
checks pass, and focused independent QA passed. The recommendation was to accept
Milestone 1 after separate Record A and Record B owner decisions.

**Record A decision:** Approved on 2026-12-06; see
[Record A](12-project-json-v2-freeze-inventory.md).

**Record B decision:** ☒ Accept Milestone 1  
☐ Reject  
☐ Defer

Owner comments/accepted limitations: Accepted within the stated Milestone 1
scope and limitations documented in this record. No production-readiness,
external hardware-conformance, driver-parity, GUI/MIDI-completion, or deferred-
work claim is implied.

Owner name/role: Project owner (explicit acceptance recorded by Orchestrator)
Date: 2026-12-06

This decision does not approve Phase 0 exit.
