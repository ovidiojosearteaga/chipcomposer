# Sequencing Loop Review — At Most One Loop per `LoopScope`

**Date:** 2026-12-06  
**Reviewer:** Sequencing specialist (read-only bounded review)  
**Controlling decisions:** ODR-01 through ODR-07 in
[`00-owner-decisions.md`](00-owner-decisions.md)  
**Status:** Review evidence for Milestone 1 closure. This is **not** an
acceptance record, **not** a contract freeze, and **not** a Phase 0 exit.

## 1. Scope and method

This review covers only:

- the documented invariant "at most one loop per `LoopScope`"
  (`docs/07-domain-model.md:178`);
- the current validation key mapping for Song, Section, and Order scopes in
  `crates/nes-domain/src/validation.rs::validate_songs`;
- the direct duplicate-scope tests in
  `crates/nes-domain/tests/walking_skeleton.rs`;
- the `SetSongLoops` atomic-rollback test in
  `crates/nes-domain/tests/session.rs`;
- whether the closure records represent this invariant as frozen by Record A
  (Project JSON Schema v2).

The review is static. I did not edit implementation or specification files,
execute tests, stage/commit/reset, or perform a broad engine, hardware, API, or
QA audit. Test results reported in `13-milestone-1-acceptance-preparation.md`
are cited only as existing evidence; they were not re-run for this review.

## 2. Documented invariant

`docs/07-domain-model.md:178` states:

> There is at most one loop per `LoopScope`; each target resolves to a position
> inside its declared scope (song, section, or order).

Because loops are stored on `Song` (`crates/nes-domain/src/song.rs:15-22`), the
invariant is per song. `LoopScope` equality is the ordinary derived equality of
the three variants (`song.rs:121-139`): `Song` equals `Song`; `Section` values
compare by `section`; `Order` values compare by `section` and `order`; variants
do not compare equal across kinds.

`docs/16-api-contracts.md:822` documents the playback-side boundary: at
coincident boundaries the selected scope is `Order > Section > Song`, and a
loop destination must remain inside its declared scope. Unique scope keys are
the domain-side condition that prevents same-scope selection from depending on
the stored vector order. This review did not audit engine loop selection.

## 3. Validation key mapping

### 3.1 Mapping and distinctness

`crates/nes-domain/src/validation.rs:1281-1298` builds a per-song
`BTreeSet` keyed as follows:

| Documented scope | Internal key |
|---|---|
| `LoopScope::Song` | `(0, 0, 0)` |
| `LoopScope::Section { section }` | `(1, section.0, 0)` |
| `LoopScope::Order { section, order }` | `(2, section.0, order)` |

The mapping is injective for the current enum:

- The first element (`0`, `1`, `2`) separates Song, Section, and Order, so no
  cross-variant collision exists even when a section ID and order index are
  both `0`.
- Two Section scopes produce the same key exactly when their `SectionId`
  values are equal.
- Two Order scopes produce the same key exactly when both `SectionId` and
  order index are equal.
- Two Song scopes always produce the same key.

This matches the derived `LoopScope` equality described above. The `BTreeSet`
is declared inside the `for song in &project.songs` loop (`validation.rs:1281`),
so Song scopes in different songs are not compared against each other. Because
section IDs are project-global, that reset is not required for Section/Order
correctness, but it is required for the Song variant.

On each repeated key, validation emits `DOMAIN-LOOP-SCOPE-DUPLICATE` with
`Severity::Error`, `RuleLayer::Integrity`, `AnalysisStage::SchemaReference`, and
`ProjectLocation::Song { song }` (`validation.rs:1288-1296`). With *n*
same-scope entries, *n−1* diagnostics are emitted; the document is still
invalid, which is the relevant invariant outcome.

The duplicate check does not replace target validation:
`validate_loop_point` is called for every entry (`validation.rs:1297`), and it
independently checks target section/order/row resolution and containment within
the declared scope (`validation.rs:1302-1370`). Duplicate reporting therefore
does not mask dangling or out-of-scope targets.

### 3.2 Enforcement paths

The uniqueness rule is reached from the three relevant paths:

1. **Integrity validation:** `validate_integrity`
   (`validation.rs:420`) calls `validate_songs` at `validation.rs:555`.
2. **Package save/load:** `ProjectCodec::encode` validates before writing
   (`crates/nes-domain/src/codec.rs:79-82`); `decode` validates the parsed
   project before returning it and before replacing the asset cache
   (`codec.rs:245-248`). A duplicate-scope document is therefore not saved or
   loaded as a valid project.
3. **Session transactions:** `DomainSession::apply` clones the current project
   into `before` and a `candidate` (`crates/nes-domain/src/session.rs:325-330`),
   applies `SetSongLoops` to the candidate (`session.rs:796-798`), and calls
   `commit`. `commit` validates the candidate (`session.rs:259-287`);
   `validate_in_mode` returns `DomainError::Integrity` whenever integrity
   diagnostics contain an error (`session.rs:401-411`). The assignment
   `self.project = candidate` occurs only after validation succeeds
   (`session.rs:275-280`).

No bypass was found for the reviewed save, load, or transaction paths. Direct
mutation of public `Project` fields can still construct an unvalidated value;
that is the explicitly provisional Rust mutation surface under ODR-02, not a
claim of this review or of Record A.

## 4. Direct test evidence

### 4.1 Validation-layer tests

`crates/nes-domain/tests/walking_skeleton.rs`:

- `validation_rejects_invalid_loop_targets` (`:1091-1112`) rejects a missing
  target order (`DOMAIN-LOOP-ORDER-MISSING`) and an out-of-range target row
  (`DOMAIN-LOOP-ROW-MISSING`).
- `validation_rejects_duplicate_loop_scopes_at_the_song` (`:1114-1148`) places
  two Song scopes with different targets and asserts the
  `DOMAIN-LOOP-SCOPE-DUPLICATE` rule, `Severity::Error`,
  `RuleLayer::Integrity`, `AnalysisStage::SchemaReference`, and
  `ProjectLocation::Song { song: SongId(2) }`.
- `validation_rejects_duplicate_section_and_order_loop_scopes` (`:1150-1192`)
  exercises duplicate Section scopes and duplicate Order scopes, each with two
  entries, and asserts `DOMAIN-LOOP-SCOPE-DUPLICATE` for both.
- `validation_accepts_distinct_loop_scopes` (`:1194-1235`) places one Song, one
  Section, and one Order scope in the same song, asserts the report is valid,
  and asserts no duplicate rule is emitted.

This directly covers all three current variants on the duplicate side and the
cross-variant distinctness case on the acceptance side.

### 4.2 `SetSongLoops` atomic rollback

`crates/nes-domain/tests/session.rs:584-655`
(`duplicate_song_loop_scopes_reject_transaction_without_changing_history`):

- It seeds both undo and redo history, then records project, revision, undo
  length, and redo length (`:588-611`).
- It applies `DomainCommand::SetSongLoops` with two `LoopScope::Song` entries
  (`:612-638`).
- It requires `DomainError::Integrity` containing
  `DOMAIN-LOOP-SCOPE-DUPLICATE` (`:639-647`).
- It asserts the project, revision, undo length, and redo length are unchanged,
  and that undo and redo remain available (`:649-654`).

That is direct evidence of transaction atomicity for the duplicate-scope
rejection, not merely that an error was returned.

**Coverage note (non-blocking):** the session test duplicates the Song scope
only. Section and Order duplicates are covered at the validation layer. Since
`commit` rejects any integrity error before assignment, the rollback property is
not scope-variant-specific; adding a Section/Order transaction case would
duplicate the same path rather than close a distinct correctness gap.

## 5. Closure-document boundary

Record A freezes only the Project JSON v2 representation and its documented
compatibility behavior. It does not freeze this validation invariant:

- `12-project-json-v2-freeze-inventory.md:103,109-110` list
  `Song.loops: Vec<LoopPoint>`, the `LoopPoint` fields, and the `LoopScope`
  tagged JSON variants. This is an array-shape and encoding inventory; `Vec`
  does not encode cardinality or uniqueness as a schema constraint.
- `12:62-64` states that an additional musical/hardware/driver/resource
  validity rule is not made a schema rule merely because a field has an
  integer type. `12:249-252` separates document parsing from "current
  structural integrity."
- `12:17-22` states the record is a wire-format inventory, not a freeze of
  validation semantics. `12:36-39` lists "domain validation as a whole" among
  the things the owner is **not** being asked to freeze. `12:338` marks the
  validation catalog as provisional with "schema parsing does not freeze it."
- `13-milestone-1-acceptance-preparation.md:46` cites the duplicate Song,
  Section, and Order loop tests as Milestone 1 transaction evidence, not as a
  frozen rule. `13:68` explicitly says validation policy/catalog is not
  presented as frozen by Record A.
- `15-independent-qa-closure-review.md:52-55` independently records that Record
  A's exclusions are consistent with ODR-01 and that "no complete Rust API,
  command coverage, validation policy/catalog, runtime, compiler, or driver
  behavior is presented as frozen."
- The earlier `02-proposed-freeze-inventory.md:70` arrangement row is explicitly
  superseded by ODR-01 and the 2026-12-06 closure (`02:7-12`); it is not part of
  Record A.

**Conclusion:** no reviewed closure document represents "at most one loop per
`LoopScope`" as frozen by Record A. Approving Record A would freeze the JSON
representation of `loops` and `LoopScope`, not the uniqueness rule. A v2
document containing duplicate scope objects can be syntactically parsed, but it
remains document-invalid and is rejected by load/save/transaction integrity
validation. That separation matches ODR-01's instruction to keep validation,
runtime, and compiler semantics distinct from the JSON schema freeze.

## 6. Bounded observations

No blocking objection.

1. The key mapping is correct for the current three-variant enum and matches
   derived `LoopScope` equality. Adding a future `LoopScope` variant would
   require updating both the JSON inventory and this internal key mapping; that
   is a separate schema/contract change, not an open defect.
2. The 07 specialist follow-up review's optional note that Section/Order
   duplicate cases might be missing (`07-rust-architect-followup-review.md:89-92`)
   is now satisfied by
   `validation_rejects_duplicate_section_and_order_loop_scopes`
   (`walking_skeleton.rs:1150-1192`). The 07 text is a historical review note,
   not a closure record, and no edit is required for this finding.
3. The session rollback test's Song-only duplicate case is sufficient for the
   atomicity claim because the rejection is validator-wide, as noted in §4.2.

## 7. Verdict and limits

For the reviewed scope, the documented uniqueness invariant is enforced
correctly at the Song, Section, and Order granularity; duplicate diagnostics
are deterministic and correctly classified; direct tests cover duplicate Song,
Section, and Order scopes plus the distinct-scope acceptance case; and the
`SetSongLoops` rollback test proves atomic rejection with history preserved.
The closure records do not claim this invariant is frozen by Record A.

This review therefore finds **no defect and no blocking objection** in the
reviewed loop-uniqueness path, and **does not require implementation, test, or
documentation changes**.

This review does not accept Milestone 1, approve or freeze Record A, grant
Phase 0 exit, certify test execution, or assess loop selection inside the
engine/compiler, loop remapping during section/order deletion or reordering,
hardware behavior, the complete validation catalog, or the Rust public API.
