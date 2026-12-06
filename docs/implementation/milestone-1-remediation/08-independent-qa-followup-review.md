# Milestone 1 Remediation Follow-up — Independent QA Review

**Date:** 2026-12-06  
**Baseline HEAD:** `2dc68be5756430691314e2138e699a6d389ca9b1e98cea1f89dbda3e8591a2eb`  
**Verdict:** Follow-up acceptance criteria verified; this is not a contract-freeze, Phase 0 exit, or Milestone 1 acceptance.

> Independent, read-only verification of the follow-up. At inspection start,
> HEAD matched the stated baseline and the nine implementation/documentation
> paths below were unstaged modifications. No implementation, test, fixture,
> specification, inventory, or prior QA report was changed. This report is the
> only authored repository file. No staging, commit, reset, or discard occurred.
> A final status check also showed the separate untracked
> `07-rust-architect-followup-review.md`; it was not present in the initial
> status, and this QA pass did not author, inspect, or modify it.

## 1. Finding-by-finding verification

### 1 — Duplicate loop scopes in integrity validation: PASS

`validate_songs` tracks a distinct key for Song, Section, and Order scopes and
emits `DOMAIN-LOOP-SCOPE-DUPLICATE` as an error located at the containing song
(`crates/nes-domain/src/validation.rs:1160–1177`). The direct validation test
asserts Error / Integrity / SchemaReference and the song location; a separate
test confirms distinct Song, Section, and Order scopes remain valid
(`crates/nes-domain/tests/walking_skeleton.rs:790–866`).

### 2 — Atomic `SetSongLoops` rejection: PASS

The test prepares both undo and redo history, attempts duplicate Song scopes,
checks the integrity rule, and compares project contents, revision, undo length,
redo length, and history availability before and after the rejection
(`crates/nes-domain/tests/session.rs:585–655`). `SetSongLoops` applies through
the normal transaction-validation path (`crates/nes-domain/src/session.rs:796–798`).

### 3 — Unknown fields in tagged payloads: PASS, with test-scope note

All eleven internally/adjacently tagged enum declarations in the affected
domain types now use `deny_unknown_fields` (`instrument.rs:47,125,225`;
`pattern.rs:52,87,121–127`; `song.rs:69,104`; `validation.rs:83,244`;
`preset.rs:53`). This implements the rule in `docs/08-project-format.md:123–130`
that unknown core fields fail rather than being silently dropped.

Tests accept canonical known forms and reject unknown fields for
`InstrumentParameters` (including nested `PulseVolumeMode`),
`NoteValue`, `LoopScope`, `EffectOperand`, `PresetSampleAsset`,
`SuppressionScope`, and direct `ProjectLocation` deserialization
(`crates/nes-domain/tests/walking_skeleton.rs:464–589`). This covers the
acceptance-listed payloads. `RefreshProfile` and `VolumeOperation` also received
the strict Serde attribute, but do not have individual unknown-field test cases;
that is a non-blocking test-breadth limitation, not an observed behavior defect.

### 4 — Historical v1 migration and semantic limitation: PASS

The unchanged historical fixture is consumed by the passing migration test;
authenticity is supported by the prior QA report's recorded byte/hash comparison
to repository history, rather than a new history operation in this pass. The
test verifies the migration report,
structural validity, preserved identity/assets/extensions, and exact canonical
pretty-JSON bytes via comparison against the checked-in v2 golden
(`crates/nes-domain/tests/migration_golden.rs:81–141`). The separate test
confirms Composer mode, structural validity, the `EFFECT-OPERAND` registry
error, and `DomainSession::new` failure with that integrity diagnostic
(`migration_golden.rs:143–182`). No migration normalization or validation
bypass was observed.

The unresolved compatibility policy is accurately labeled as an owner decision
in `docs/08-project-format.md:151–169`; the new pre-gate limitation note at
`:162–169` explains that schema migration/load does not guarantee editable
session construction.

### 5 — API and governance boundaries: PASS

No `ProjectStore` or `PresetStore` trait signatures changed. Their existing
definitions remain at `crates/nes-domain/src/persistence.rs:79–89` and
`crates/nes-domain/src/preset.rs:108–119`; the diff contains no changes to
either file. The proposed inventory is unmodified. The roadmap and owner review
continue to state Milestone 1 **NOT ACCEPTED**, Phase 0 **NOT EXITED**, and
contract freeze **NOT GRANTED** (`docs/13-development-roadmap.md:45–55, 98–101`;
`docs/implementation/milestone-1-remediation/05-owner-freeze-review.md:3–13`).

### 6 — Golden chronology: PASS; old report is historical

The former 13,602-byte/newline discrepancy in the 2026-12-04 report
(`03-independent-qa-review.md:70–75`) is not a current failure. The current
golden is 13,601 bytes, has no trailing newline (last byte `0x7d`, `}`), and
the byte-level assertion in `migration_golden.rs:97–101` passes. The old report
was left untouched and should be read as historical evidence; the later
remediation report’s correction at `04-final-remediation-report.md:216–225`
matches the current test.

### 7 — Dependency isolation and scope: PASS

`cargo tree -p nes-domain -e normal` shows the domain depends on `nes-hardware`
and its listed support/serialization/persistence crates, with no `nes-apu`,
`nes-engine`, `nes-audio-output`, CPAL, MIDI, export, or GUI dependency. No
manifest or lockfile change is present. The inspected changes are limited to
the five domain source files, three domain test files, and the labeled
`docs/08-project-format.md` compatibility note.

## 2. Commands and results

All commands ran from the repository root.

| Exact command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS**, exit 0 — **248 passed, 0 failed, 1 ignored**. The ignored test is the explicit golden-fixture regeneration helper. |
| `cargo tree -p nes-domain -e normal` | **PASS** — dependency isolation as summarized above. |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `cargo deny check` | **PASS**, exit 0. `advisories ok, bans ok, licenses ok, sources ok`; duplicate-entry warnings listed below. |
| `cargo test -p nes-domain --test walking_skeleton` | **PASS**, 30 passed, 0 failed |
| `cargo test -p nes-domain --test session` | **PASS**, 34 passed, 0 failed |
| `cargo test -p nes-domain --test migration_golden` | **PASS**, 2 passed, 0 failed |
| `git diff --check` | **PASS**, exit 0 |

`cargo deny check` reported duplicate lockfile versions for `jni-sys`
(0.3.1/0.4.1), `syn` (2.0.119/3.0.10), `thiserror` (1.0.69/2.0.21), and
`thiserror-impl` (1.0.69/2.0.21). These were warnings; the command completed
successfully.

## 3. Findings, decisions, and limitations

- **Implementation defects:** None found against the seven follow-up criteria.
- **Missing evidence:** No individual unknown-field test was added for
  `RefreshProfile` or `VolumeOperation`; their declarations do carry the strict
  Serde attribute. No other required verification command was unrun.
- **Owner decision still open:** Compatibility policy for historical v1 effect
  operands that are structurally valid but rejected by the current provisional
  registry/session remains unresolved. The implementation and documentation
  preserve this limitation without normalization.
- **Verification limits:** No external hardware/emulator/driver parity,
  fuzzing, licensing, or real-device verification was performed or is claimed;
  those are outside this follow-up’s acceptance criteria and remain separate
  gates.

## 4. QA verdict

The follow-up meets the stated implementation and evidence criteria. The
historical golden discrepancy is corrected in the current test and is not an
open current failure. This report does **not** certify contract freeze, Phase 0
exit, or Milestone 1 acceptance. Those remain separate owner decisions; the
repository’s existing **NOT ACCEPTED / NOT EXITED / NOT GRANTED** status must
remain in force.
