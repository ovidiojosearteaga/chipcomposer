# Milestone 1 Closure — Independent QA Review

**Date:** 2026-12-06  
**Mode:** Focused, read-only closure verification against ODR-01–ODR-07  
**Disposition:** **Focused pass — no concrete in-scope defect identified.** This
is not Record A approval, Record B acceptance, or Phase 0 exit.

## 1. Scope and decision boundaries

This review checks the exact Project JSON v2 inventory and Serde behavior,
historical v1 migration evidence, preset extension package/store behavior,
store/Diagnostic boundaries, status chronology, and the commands in Record B.
The controlling decisions are the 2026-12-06 addendum in
`00-owner-decisions.md` §§7 (ODR-01–ODR-07). I did not reopen those decisions,
or require a complete Rust API freeze, generic asset transfer, Diagnostic
Serde/suppression stability, historical effect execution compatibility, or
GUI/MIDI/audio/runtime/production work.

## 2. Findings

### 2.1 Project JSON v2 inventory and Serde behavior — PASS

Record A §2 enumerates the serialized Project graph, nested fields and variants,
integer/string representations, optional fields, and the permitted extension
maps. Inspection matched the inventory to the implementation:

- The root fields match `crates/nes-domain/src/project.rs:23–48`; nested
  project data is represented in `song.rs`, `pattern.rs`, `instrument.rs`,
  `sample.rs`, and the project-persisted suppression types in
  `validation.rs:335–382`.
- `TickIndex` is not used by a serialized Project field or nested Project type;
  its definition at `ids.rs:40–43` is correctly described as excluded, not
  frozen.
- Ordinary `Option<T>` Project fields accept absent/null input and serialize
  `None` as `null`; `Instrument.preset_metadata` is correctly distinguished as
  omitted-input-compatible but always emitted canonically. The explicit test
  cases are in `tests/walking_skeleton.rs:463–488, 511–589`.
- `EffectOperand::None` accepts absent or explicit-null `value` and emits
  `{"type":"none"}` canonically; implementation is at `pattern.rs:179–227`,
  with the focused assertion at `walking_skeleton.rs:500–509`.
- Strict private wire types reject extra fields on unit tagged variants while
  retaining the existing emitted form. The all-Project-tagged-variant test is
  at `walking_skeleton.rs:686–790`; remaining strict payload coverage and the
  checksum-corrected nested package-load rejection are at
  `walking_skeleton.rs:792–838` and the earlier package-load case.
- Opaque extension maps are limited to `Project.extensions`, `Song.extensions`,
  and `Instrument.extensions` (`project.rs:15–16`, `project.rs:45`,
  `song.rs:21–24`, `instrument.rs:29–30`). Their preservation is covered by
  `walking_skeleton.rs::extensions_are_preserved_at_documented_scopes` and the
  generated-project round-trip test.

The inventory’s exclusions in Record A §§1 and 6 are consistent with ODR-01:
no complete Rust API, command coverage, validation policy/catalog, runtime,
compiler, or driver behavior is presented as frozen. The distinction between
JSON syntax/compatibility and semantic validation is maintained.

### 2.2 Historical v1 migration — PASS

`migration.rs:83–97` adds `preset_metadata: null` only when absent and does not
rewrite other JSON values. `tests/migration_golden.rs:82–159` checks the
migration report, equality with the canonical v2 golden, and equality of the
historical JSON with the golden after only that insertion. It also checks
canonical output and deterministic package resave. The fixture identity was
reproducibly confirmed:

| Fixture | Bytes | SHA-256 |
|---|---:|---|
| `all_entities_v1.json` | 13,447 | `14e5a20c7e656e725b2fffbf633c0ad4e44f17067cf28655a683df590bcbd321` |
| `all_entities_v1_migrated_v2.json` | 13,601 | `03addf21a2b3de90139d414e2f1d8c801de48d6a2b7839885dbe4253db315593` |

`migration_golden.rs:161–201` separately verifies structural validity, the
current effect validator’s `EFFECT-OPERAND`, and the same incompatibility from
`DomainSession::new`. This matches ODR-06: original effect information is
retained; structural migration may succeed without promising current execution
compatibility; the semantic limitation is reported rather than normalized or
discarded.

### 2.3 Preset extensions and store boundary — PASS

`PresetPackage.extensions` is explicitly `#[serde(skip)]`
(`preset.rs:26–52`), so direct Serde is not represented as a lossless
persistence path. The package codec carries nonempty extensions in
`extensions.json`, mirrors keys in the manifest, verifies checksums, and rejects
missing/mismatched extension declarations (`preset_codec.rs:70–80, 101–115,
210–247`). Memory and file-backed store behavior is covered by
`tests/preset.rs::preset_extensions_survive_round_trip_without_changing_instrument_document`
and `::file_preset_store_round_trips_metadata_and_assets` (lines 335–368 and
561–592).

Import deliberately leaves the new Project instrument extension map empty and
returns `PRESET-EXTENSIONS-NOT-IMPORTED` when extension keys exist
(`preset.rs:360–455`; test `preset_import_preserves_extensions_in_the_package_only`,
`tests/preset.rs:494–526`). This makes omission explicit without claiming merge
or transfer. `ProjectStore` and `PresetStore` expose package load/save only;
generic asset-byte insertion/retrieval/transfer remains deferred
(`persistence.rs:3–9, 76–92`; `preset.rs:111–125`), as required by ODR-04.

### 2.4 Diagnostic boundary — PASS

The current `Diagnostic` has exactly the six ODR-03 fields
(`validation.rs:239–292`), and the accompanying comments distinguish the
in-process core from Serde/wire guarantees. Record A §5.3 and §6 likewise leave
Diagnostic serialization, long-term `RuleId` values, suppression behavior, and
compiler completeness provisional. The project-persisted suppression shape is
listed only as part of Project JSON v2; this does not incorrectly freeze its
semantics.

### 2.5 Documentation, chronology, and gates — PASS

ODR-01–ODR-07 are recorded in `00-owner-decisions.md:309–371`. Record A is
explicitly pending owner approval (`12-project-json-v2-freeze-inventory.md:3–15,
344–356`); Record B and Phase 0 are separate and pending
(`13-milestone-1-acceptance-preparation.md:1–13, 139–155`). The roadmap
(`docs/13-development-roadmap.md:94–110`), ADR status note
(`docs/17-architecture-decision-records.md:11–17`), and format limitation
(`docs/08-project-format.md:180–191`) agree.

The earlier broad inventory is explicitly superseded for this closure
(`02-proposed-freeze-inventory.md:7–19`). Record B §3 identifies reports 06–08
as earlier snapshots in which the historical limitation remained open; it
states that the new ODR-06 controls without rewriting those historical reports
(`13-milestone-1-acceptance-preparation.md:62`). Thus the chronology does not
create a current conflicting decision.

## 3. Verification commands

All commands below were run from the repository root during this independent
review. Every exact required and focused command listed in Record B §5 was run.

| Exact command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0; no warnings |
| `cargo test --workspace --locked` | **PASS**, 255 passed, 0 failed, 1 ignored (explicit golden regeneration helper) |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `cargo tree -p nes-domain -e normal` | **PASS**, exit 0; output contains `nes-hardware` and support/persistence dependencies, with no APU, engine, audio output, CPAL, MIDI, export, or GUI crate |
| `cargo deny check` | **PASS**, exit 0; advisories, bans, licenses, and sources `ok`; duplicate-entry warnings for `jni-sys` 0.3.1/0.4.1, `syn` 2.0.119/3.0.10, `thiserror` 1.0.69/2.0.21, and `thiserror-impl` 1.0.69/2.0.21 |
| `git diff --check` | **PASS**, exit 0 |
| `cargo test -p nes-domain --test walking_skeleton --locked` | **PASS**, 37 passed |
| `cargo test -p nes-domain --test golden_fixture --locked` | **PASS**, 4 passed, 1 ignored regeneration helper |
| `cargo test -p nes-domain --test migration_golden --locked` | **PASS**, 2 passed |
| `cargo test -p nes-domain --test preset --locked` | **PASS**, 16 passed |
| `cargo test -p nes-domain --test store --locked` | **PASS**, 10 passed |
| `cargo test -p nes-domain --test session --locked` | **PASS**, 34 passed |

Fixture verification command:
`sha256sum crates/nes-domain/tests/fixtures/all_entities_v1.json crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json && wc -c crates/nes-domain/tests/fixtures/all_entities_v1.json crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json`
matched the sizes and hashes in §2.2.

## 4. Worktree integrity and disposition

At the start of this QA invocation, the worktree already contained unstaged
changes in:

- `crates/nes-domain/src/{instrument,pattern,persistence,preset,song,validation}.rs`
- `crates/nes-domain/tests/{migration_golden,preset,session,walking_skeleton}.rs`
- `docs/{07-domain-model,08-project-format,13-development-roadmap,16-api-contracts,17-architecture-decision-records}.md`
- `docs/implementation/README.md`
- `docs/implementation/milestone-1-remediation/{00-owner-decisions,02-proposed-freeze-inventory}.md`
- untracked remediation reports `06`–`14` and `16`

`git diff --cached --stat` was empty at inspection. No implementation,
fixture, manifest, decision, Record A, Record B, or other report was edited by
this QA. No staging, commit, reset, or discard was performed. A separate
untracked `17-hardware-schema-label-review.md` and
`18-sequencing-loop-review.md` appeared in the status inspections after the
initial status; neither was authored or modified here, and they are not part of
this focused review. The only path authored by this invocation is this report.

**Final QA disposition:** focused pass; no concrete in-scope defect found.
Record A owner approval and Record B owner approval remain pending. Phase 0 has
not exited, and this QA report does not accept Milestone 1. External hardware,
driver-parity, device, fuzzing, licensing, and production checks are not claimed
by this closure review.

## 5. Targeted ODR-06 documentation correction recheck — 2026-12-06

This is the authorized narrow post-QA recheck, not a second closure review.
`docs/08-project-format.md` §12 now limits `.chipcomposer` to preservation of
the Project document and required assets, and explicitly says this does not
guarantee that historical effects execute or that every structurally migrated
file initializes `DomainSession`. `docs/11-export-specification.md` §2 makes
the same distinction between lossless Project persistence and current
Composer/session editability. The previous unqualified editable-project
reconstruction claim is absent from both checked sections.

This wording is consistent with ODR-06 (`00-owner-decisions.md:355–363`) and
the existing `migration_golden` evidence: structural migration preserves the
original effect data after only the permitted `preset_metadata: null`
insertion (`tests/migration_golden.rs:82–123`), while effect validation and
`DomainSession::new` report `EFFECT-OPERAND` (`migration_golden.rs:161–201`).
`git diff --check -- docs/08-project-format.md docs/11-export-specification.md`
passed. No Cargo commands were rerun, as requested. **Disposition: correction
is consistent with ODR-06; no further in-scope defect identified.**
