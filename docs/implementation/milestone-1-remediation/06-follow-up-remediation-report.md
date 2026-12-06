# Milestone 1 Remediation Follow-up Report

**Date:** 2026-12-06  
**Baseline HEAD:** `2dc68be5756430691314e2138e699a6d389ca9b1e98cea1f89dbda3e8591a2eb`  
**Initial working tree:** clean; `main` was two commits ahead of `origin/main`  
**Status:** Follow-up changes verified by Rust Architect review and independent QA  
**Contract freeze:** **NOT GRANTED**  
**Phase 0:** **NOT EXITED**  
**Milestone 1:** **NOT ACCEPTED**

> This is a remediation and evidence report, not a freeze, Phase 0 exit, or
> milestone acceptance record. No files were staged, committed, pushed, reset,
> or discarded. The earlier reports remain unchanged.

## 1. Scope and owner authorization

Work was limited to unambiguous corrections against the existing domain-model
and project-format requirements, documentation of an existing migration
limitation, and evidence review. The owner explicitly authorized:

- `DOMAIN-LOOP-SCOPE-DUPLICATE` as an Error / Integrity /
  SchemaReference diagnostic located at the containing song;
- strict unknown-field handling for `PresetSampleAsset`, `SuppressionScope`,
  and `ProjectLocation`, including the disclosed consequence that direct
  `ProjectLocation` diagnostic deserialization now rejects unknown fields.

No ProjectStore/PresetStore trait, public method signature, project schema
shape, format version, effect-registry behavior, or compatibility policy was
changed. The proposed freeze inventory was not edited.

## 2. Remediation and evidence by finding

| Finding | Outcome | Evidence |
|---|---|---|
| At most one loop per `LoopScope` was documented but not enforced. | Implemented. `validate_integrity` detects duplicate Song, Section, and Order scope keys. The approved diagnostic is emitted for duplicates; target validation still runs for every loop. | `tests/walking_skeleton.rs`: `validation_rejects_duplicate_loop_scopes_at_the_song`, `validation_accepts_distinct_loop_scopes`. |
| `SetSongLoops` could accept duplicate scopes without transaction rollback. | Implemented and tested. Rejection preserves project contents, revision, undo and redo lengths, and history availability. | `tests/session.rs`: `duplicate_song_loop_scopes_reject_transaction_without_changing_history`. |
| Nested tagged payloads could accept unknown core fields. | Implemented strict unknown-field rejection for project/preset tagged payloads, including `InstrumentParameters`, `PulseVolumeMode`, `NoiseVolumeMode`, `NoteValue`, `VolumeOperation`, `EffectOperand`, `RefreshProfile`, `LoopScope`, `PresetSampleAsset`, `SuppressionScope`, and `ProjectLocation`. Canonical forms remain accepted. | `tests/walking_skeleton.rs`: `tagged_enum_payloads_reject_unknown_core_fields_and_accept_known_forms`, `remaining_tagged_enum_payloads_reject_unknown_fields`. QA notes there are no individual unknown-field cases for `RefreshProfile` and `VolumeOperation`; their declarations have the strict attribute, and this did not fail the stated representative-payload criterion. |
| Historical v1 migration could succeed while `DomainSession` initialization failed under the provisional registry. | Behavior is documented and tested. The historical project migrates and passes structural integrity, but `DomainSession::new` rejects it in Composer mode with `EFFECT-OPERAND`. Historical effects are not normalized and validation is not bypassed. The compatibility policy remains an owner decision. | `tests/migration_golden.rs`: exact canonical v2 golden and `historical_v1_effect_semantics_are_documented_as_limited_not_normalized`; `docs/08-project-format.md` §5. |
| Generic store traits lack generic asset transfer. | Unchanged by design; no trait was changed unilaterally. Options and compatibility consequences are in §5. | Rust Architect review `07-rust-architect-followup-review.md`, §4.4. |
| Proposed API/schema inventory and freeze scope remain unsettled. | Unchanged by design. No freeze or acceptance claim was added and `02-proposed-freeze-inventory.md` was not edited. | Rust Architect review §4; independent QA review §3. |
| Migration-golden evidence chronology differed between prior reports. | Independently reconciled. The current 13,601-byte golden has no trailing newline and the exact-byte assertion passes. The earlier 2026-12-04 QA note records the pre-fix discrepancy and remains preserved as historical evidence. | `08-independent-qa-followup-review.md` §4 and `tests/migration_golden.rs`; prior QA report `03-independent-qa-review.md` was not changed. |

## 3. Independent reviews

- **Rust Architect:** `07-rust-architect-followup-review.md`. It found the
  loop-key mapping correct for the current enum; strict Serde changes aligned
  with the documented unknown-core-field rule; and the migration/session note
  accurate. It identified owner decisions still needed for Rust mutation versus
  serialized-schema boundaries, diagnostic/suppression stability, and raw
  Serde versus package behavior. Its store-asset recommendation is advisory
  only.
- **Independent QA:** `08-independent-qa-followup-review.md`. It verified all
  seven follow-up criteria, the current exact-byte golden, dependency isolation,
  and every required command. It found no implementation defect against those
  criteria. The individual `RefreshProfile` and `VolumeOperation` unknown-field
  test cases remain a non-blocking evidence-breadth limitation; QA confirms
  both declarations have strict Serde handling.

Neither review grants a contract freeze, Phase 0 exit, or Milestone 1
acceptance.

## 4. Verification evidence

Commands were run from the repository root. Every required command exited 0.

| Exact command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS**, 248 passed, 0 failed, 1 ignored. The ignored test is the explicit golden-fixture regeneration helper. |
| `cargo tree -p nes-domain -e normal` | **PASS**, exit 0. No `nes-apu`, engine, audio-output, CPAL, MIDI, export, or GUI dependency. |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `cargo deny check` | **PASS**, exit 0: advisories, bans, licenses, and sources checks report `ok`. It emits duplicate-entry warnings for `jni-sys` (0.3.1/0.4.1), `syn` (2.0.119/3.0.10), `thiserror` (1.0.69/2.0.21), and `thiserror-impl` (1.0.69/2.0.21). |

Targeted commands also passed:

| Exact command | Observed result |
|---|---|
| `cargo test -p nes-domain --test walking_skeleton --locked` | **PASS**, 30 passed, 0 failed |
| `cargo test -p nes-domain --test session --locked` | **PASS**, 34 passed, 0 failed |
| `cargo test -p nes-domain --test migration_golden --locked` | **PASS**, 2 passed, 0 failed |
| `git diff --check` | **PASS**, exit 0 |

These are local code and documentation checks. CI, external hardware/emulator
conformance, fuzzing, licensing approval, and real-device verification were not
performed by this follow-up and remain separate gates.

## 5. Owner decisions and unresolved boundaries

### Generic project/preset asset transfer

The generic `ProjectStore` and `PresetStore` traits load/save domain package
objects but do not expose generic asset insertion, retrieval, or transfer.
Concrete stores/codecs own asset bytes; preset import returns ID/path mappings
but does not itself transfer embedded bytes into project storage.

| Option | Compatibility effect |
|---|---|
| Add required asset-bearing methods/fields to the existing traits/results. | A source-breaking change for downstream trait implementors and callers; also requires ownership, memory, error, and cross-store atomicity semantics. |
| Add a separate composable asset capability/transfer service. | Can preserve existing implementors; generic DMC workflows would require the additional capability, with path/hash validation and import atomicity specified separately. |
| Keep the current traits deliberately narrow and concrete asset methods provisional. | No immediate source break, but consumers cannot perform the full generic DMC asset workflow through those traits alone. |

The Rust Architect’s advisory recommendation is to **defer freezing the current
traits as complete DMC persistence boundaries** and evaluate a separate
composable asset capability before adding mandatory methods to the core traits.
The owner selected this direction for future design preparation on 2026-12-06.
This is not an approved API contract or authorization to implement it.

### Historical v1 compatibility

The current fail-closed behavior separates schema migration from current
provisional effect semantics: the historical fixture can migrate and pass
structural integrity but cannot initialize a Composer `DomainSession` because
of `EFFECT-OPERAND`.

On 2026-12-06, the owner accepted this fail-closed behavior as the current
pre-gate compatibility limitation. Any future compatibility path still
requires a separate specification, explicit mappings and tests, and approval.
No normalization or validation bypass is included or implied here.

### API, mutation, diagnostics, and serialization boundaries

The proposed public API/schema inventory remains **NOT FROZEN**. Owner review
still needs to distinguish:

- serialized project schema and package guarantees from the Rust source API;
- public `Project` and nested record fields from validated `ProjectSession`
  mutation (current command coverage is incomplete);
- the six-field diagnostic envelope and its constant version marker from any
  serialized diagnostic/wire-format promise;
- stability of diagnostic messages and `RuleId` values, including the policy
  for unknown/removed IDs persisted in `WarningSuppression`;
- package codec/store round-trips from direct Serde behavior. In particular,
  direct `PresetPackage` Serde omits `extensions`, while the package codec/store
  preserves `extensions.json`.

These questions remain provisional. Neither specialist review nor passing
tests ratifies or freezes them.

## 6. Changed paths

- `crates/nes-domain/src/instrument.rs`
- `crates/nes-domain/src/pattern.rs`
- `crates/nes-domain/src/preset.rs`
- `crates/nes-domain/src/song.rs`
- `crates/nes-domain/src/validation.rs`
- `crates/nes-domain/tests/migration_golden.rs`
- `crates/nes-domain/tests/session.rs`
- `crates/nes-domain/tests/walking_skeleton.rs`
- `docs/08-project-format.md`
- `docs/implementation/README.md`
- `docs/implementation/milestone-1-remediation/06-follow-up-remediation-report.md`
- `docs/implementation/milestone-1-remediation/07-rust-architect-followup-review.md`
- `docs/implementation/milestone-1-remediation/08-independent-qa-followup-review.md`

**Final status remains: contract freeze NOT GRANTED; Phase 0 NOT EXITED;
Milestone 1 NOT ACCEPTED.** Only a separate, explicit owner decision can
change those statuses. The Phase 0 exit remains a distinct owner decision.
