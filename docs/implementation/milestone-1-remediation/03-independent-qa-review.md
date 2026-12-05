# Milestone 1 Remediation — Independent QA Review

**Date:** 2026-12-04
**Reviewer:** Independent QA (read-only verification; did not author the remediation)
**HEAD:** `4c53672d73cdba93b0e90215044ed856605ab4e19bbb80689df633ad6e49d0c5` (branch `main`)
**Working tree:** dirty by design; remediation changes present. No staging, no commits, no push.
**Verdict:** Remediation is substantially complete and **ready to enter owner freeze review** subject to the noted evidence-wording correction and explicit acceptance of deferrals. **Milestone 1 is NOT ACCEPTED.** No contract is frozen and Phase 0 has NOT exited.

> This review is independent. No implementation, test, fixture, manifest, specification, or existing report was edited. The only file created is this report. No fixes are proposed as applied changes; defects are reported to the Orchestrator.

## 1. Independence and scope

Verified against the current tree: M1-F01–M1-F10, decisions D-13/D-14/D-15 and OD-04/05/07/08/09/11/12, freeze/acceptance claims, dependency isolation, documentation status, and the required command set. Historical reports under `docs/review/milestone-1-final-audit/` and prior implementation reports were checked for preservation only.

## 2. Commands executed and observed results

All run from `/home/ovidio/Projects/chipcomposer`.

| Command | Result |
|---|---|
| `git status --porcelain=v1` | 37 changed/untracked entries; 0 staged (`git diff --cached` empty); HEAD unchanged |
| `git diff --check` | exit 0 (no whitespace errors) |
| `cargo fmt --all -- --check` | **PASS**, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS**, exit 0 |
| `cargo test --workspace --locked` | **PASS**, exit 0 — **243 passed, 0 failed, 1 ignored** (ignored = `golden_fixture.rs::regenerate_golden_fixture`) |
| `cargo tree -p nes-domain -e normal` | **PASS** — deps: `hex`, `nes-hardware`, `serde`, `serde_json`, `sha2`, `tempfile`, `thiserror`, `zip`. No `nes-apu`, `nes-engine`, `nes-audio-output`, CPAL, MIDI, export, or GUI |
| `cargo build --workspace --locked` | **PASS**, exit 0 |
| `cargo doc --workspace --no-deps --locked` | **PASS**, exit 0 |
| `cargo deny check` | **NOT RUN** — `cargo-deny` not installed in this environment |

Additional independent checks:

- Fixture authenticity: `git show d610a9b:crates/nes-domain/tests/fixtures/all_entities_v1.json` is byte-identical to the checked-in `all_entities_v1.json` (both SHA-256 `14e5a20c7e656e725b2fffbf633c0ad4e44f17067cf28655a683df590bcbd321`).
- Independent reproduction of the v1→v2 path (throwaway crate under `/tmp`, no repo writes): migration report is `Some(MigrationReport { from_version: 1, to_version: 2 })`; loaded `Project` is semantically equal to the checked-in golden; structural checks preserve `id=1`, `next_id=100`, 2 songs, 5 patterns, 5 instruments, 1 sample, source path `assets/samples/60/source.wav`, and extension `org.example.project = {"v":1}`.
- Unix write-failure test ran for real (uid 1000, not root): `file_preset_write_failure_preserves_the_previous_target ... ok`.

## 3. Finding-by-finding verdict

| Finding | Verdict | Basis |
|---|---|---|
| **M1-F01** API/schema freeze | **Addressed within scope; not frozen** | Exact symbol inventory exists (`02-proposed-freeze-inventory.md`) and states “NOT FROZEN.” No freeze claim. `Project` field privatization deferred and documented (see Defect D-3). |
| **M1-F02** Strict Target static hardware | **Fixed for the documented unambiguous subset** | `hardware_validation.rs` implements timer-range, low-timer, DMC region-variant, DMC wrap; atomic Strict rejection and Composer commit-with-diagnostics proven in `session.rs` tests. Ambiguous rules explicitly deferred. |
| **M1-F03** Phase 0/Phase 1 governance | **Addressed within scope** | Staged ratification documented (`docs/13`); Phase 0 exit explicitly open. |
| **M1-F04** Phase 3 consumes provisional contracts | **Addressed within scope** | Compiler docs/API now labeled provisional; gaps (driver profile injection, effect registry, identity fields) documented, not hidden. |
| **M1-F05** historical v1 migration evidence | **Fixed** | Genuine `d610a9b` fixture preserved; canonical v2 golden; migration report, identity/asset/extension preservation, deterministic resave, and documented effect-semantic limitation all covered. See Defect D-1 for a byte-level evidence-wording nit. |
| **M1-F06** package errors | **Fixed for package-level failures** | `PackageFailure`/`PackageFailureKind` typed with accessors/source; `Package(String)`/`JsonLimit(String)` absent; direct `Zip`/`Json` wrappers remain (documented provisional). |
| **M1-F07** `EffectTiming` inconsistency | **Fixed in source/docs** | `PerTick`→`Sustained`; structural/display wording in `effect.rs`, docs; engine ownership stated. |
| **M1-F08** stale status text | **Fixed for inspected contradictions** | `AGENTS.md` five-crate consistency; root README, implementation README, compiler, migration, persistence comments, and Phase 3 report synchronized; historical reports untouched. |
| **M1-F09** `FilePresetStore` evidence | **Fixed** | Direct file save/load, metadata/assets, validation-failure-preserves-target, and Unix write-failure tests exist and pass (write-failure actually executed). |
| **M1-F10** formal acceptance record | **Open** | No acceptance record exists, and none is claimed. Correct state. |

## 4. Decision-by-decision compliance

- **D-14:** `validate_static_hardware` (`hardware_validation.rs:28`) checks pulse/triangle 11-bit range, pulse `0..=7` low-timer warning, referenced-sample DMC active-region variant (Strict Error / Composer Warning), and DMC wrap Warning. Referenced samples are limited to DMC instruments (`:93–100`). `commit` validates before `self.project = candidate` and before `push_undo` (`session.rs:258–290`), so project/revision/undo/redo are unchanged on rejection; tests assert this (`tests/session.rs:805–866`). Composer commits with hardware diagnostics (`:891–913`). Initial-state validation `validate_initial_state` (`session.rs:392–398`). No CPU/emulation code added.
- **D-15:** fixture byte-identical to history; migration/golden test (`migration_golden.rs:80–135`) checks report, validity, identity/assets/extensions, deterministic resave; semantic limitation test (`:137–155`) confirms non-normalization.
- **D-13 / OD-11:** typed errors (`package.rs:20–94`, `codec.rs:362–364`, `preset.rs:165–167`); no `Package(String)`/`JsonLimit(String)`; preset extensions round-trip via `extensions.json` (`preset_codec.rs:73–129`, `:210–243`), manifest/entry consistency, checksum tamper, content-hash change, deterministic resave, empty-map omission, non-merge import all tested (`tests/preset.rs:335–519`). `PresetPackage` is `PartialEq` only with `#[serde(skip)]` extensions (`preset.rs:25,43–48`); source-break/lossy-serde documented.
- **OD-04/05:** `Project` read accessors (`project.rs:50–105`); field privatization deferral documented (`docs/16:14,23`). Core `ProjectSession` unchanged; `ProjectSessionHistory`/`PresetImportSession` extension traits (`session.rs:110,121,372–390`).
- **OD-07:** `DIAGNOSTIC_SCHEMA_VERSION=1`, `Diagnostic::SCHEMA_VERSION` (`validation.rs:151,160–178`); six-field core documented.
- **OD-08:** `DriverProfile`, `DriverLimits`, `EffectSpec` `#[non_exhaustive]` with constructors; `NoteRange` private fields + fallible `new` + accessors (`driver.rs:20–120`).
- **OD-09:** driver-only `ExportConfiguration` v2 documented in code (`project.rs:167–177`) and docs; future version requirement stated.
- **OD-12:** `EffectTiming` structural/display metadata; `Sustained`; engine owns execution.

## 5. Contract / freeze / acceptance state

- **No contract frozen.**
- **Phase 0 has NOT exited.**
- **Milestone 1 NOT ACCEPTED.**
- No changed/new document claims otherwise; historical reports were preserved.

## 6. Defects / discrepancies

1. **D-1 (minor evidence wording).** The checked-in `crates/nes-domain/tests/fixtures/all_entities_v1_migrated_v2.json` is 13,602 bytes and ends with a newline; the actual canonical `ProjectStore` save output is 13,601 bytes with no trailing newline. All 646 lines are otherwise identical and the parsed `Project` compares equal. `migration_golden.rs:94–95` compares parsed `Project`, not bytes. The remediation report’s claim that the file is the canonical save result is therefore true semantically but not byte-for-byte. Not a functional migration defect; the report/golden wording should be reconciled (or the golden regenerated canonically) before any freeze record cites byte-canonical evidence.
2. **D-2 (observation).** `validate_in_mode` computes Composer-mode hardware diagnostics during `DomainSession::new`, but the constructor returns only `Result<DomainSession, DomainError>`, so initial-state diagnostics are not surfaced. Strict initial-state rejection works. This is consistent with current API but should be stated explicitly if initial-state diagnostics are later promised.
3. **D-3 (owner-acceptance dependency, not a code defect).** `Project` field privatization is deferred; the inventory (`02-proposed-freeze-inventory.md:54,148–150`) makes it a freeze prerequisite. The owner must explicitly accept this deferral before any scoped freeze including mutation policy.
4. **D-4 (pre-freeze cleanup, already disclosed).** The inventory notes potentially unreachable/dead variants (`PackageFailureKind::Io` via public mappings; `ProjectSaveError::Zip`, `PresetError::Zip`). These are correctly labeled PR/dead; they should be resolved or explicitly accepted before freeze.

## 7. Evidence limitations and unrun checks

- `cargo deny check` not run (`cargo-deny` unavailable). License/advisory review remains open per OD-10.
- No external hardware/console/emulator conformance was performed or claimed.
- No fuzzing campaign, crash/durability proof, or security audit was performed.
- Cargo command results are from this environment (Rust toolchain as configured); CI was not executed.

## 8. QA verdict

- **Ready to enter owner freeze review?** **Yes, conditionally.** The remediation is complete and internally consistent enough for the owner to review the proposed inventory, subject to reconciling D-1 and explicitly accepting D-3/D-4. QA does **not** grant or recommend granting a freeze; that remains an owner decision after the recorded Architect review.
- **Ready for Milestone 1 acceptance?** **No.** M1-F10 has no acceptance record, the freeze is not granted, Phase 0 has not exited, and deferred items remain. Milestone 1 remains **NOT ACCEPTED**.
