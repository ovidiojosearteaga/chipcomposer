# Milestone 1 Remediation Backlog

**Date:** 2026-12-04
**Status:** Planning baseline. No contract is frozen. Milestone 1 remains **NOT ACCEPTED**.
**Inputs:** `docs/review/milestone-1-final-audit/00`–`07`, `08-owner-decision-packet.md`, and `docs/implementation/milestone-1-remediation/00-owner-decisions.md`.

> This backlog authorizes work only within the owner decisions recorded in
> `00-owner-decisions.md`. It does not authorize a freeze, Phase 0 exit, or
> Milestone 1 acceptance. Tasks marked **ARCH** require Rust Architect review
> before their contract is treated as stable. All implementation tasks require
> independent QA verification after completion; QA does not implement fixes.

**Status (2026-12-04):** implementation tasks A1–A7, B1–B4, C1–C5, D2–D4, and
E1 are implemented. D1 is partially implemented: the public-type classification,
`Project` read accessors, `NoteRange` invariant, and growth-sensitive driver/
effect shapes are done; full `Project` field privatization remains a documented
freeze prerequisite requiring explicit owner acceptance. F1 command evidence is
recorded; F2 Rust Architect review and F3 independent QA are recorded, including
a narrow QA recheck that resolved the D-1 byte-golden finding. F4 remains the
final owner-facing summary/freeze review.

## 1. Scope boundaries

**In scope**

- M1-F01 through M1-F10 remediation as authorized.
- OD-01 through OD-12 and D-13 through D-15.
- Contract/specification reconciliation without declaring a freeze.
- Domain behavior, persistence/migration evidence, error typing, preset
  extension preservation, documentation/status synchronization.
- Independent verification and a proposed freeze inventory.

**Out of scope**

- Phase 0 exit or formal baseline acceptance.
- Milestone 1 acceptance.
- Freezing any public API, schema, driver/effect contract, or diagnostic schema.
- Full diagnostic implementation beyond a minimal versioned envelope.
- Full driver ABI/provenance or effect execution semantics.
- CPU simulation, runtime hardware emulation, export implementation, GUI, MIDI.
- Committing, pushing, resetting, or discarding existing work.
- Rewriting historical audit reports or prior implementation reports.

## 2. Task graph

### A. Contract and specification reconciliation

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **A1** | All decisions | Record owner decisions verbatim; no approval or freeze implied. | `docs/implementation/milestone-1-remediation/00-owner-decisions.md` | Orchestrator | — | Decisions, constraints, and non-acceptance boundary recorded. | Docs review | No | Yes |
| **A2** | M1-F01/F03; OD-02/OD-03 | Add the staged Phase 0 → Phase 1 contract sequence; keep Phase 0 exit and freeze open; reconcile roadmap contradiction without changing gate meaning. | `docs/13-development-roadmap.md` | Orchestrator | A1 | Roadmap states the staged process, current pre-gate status, and that no freeze is granted. | Docs review | Yes | Yes |
| **A3** | M1-F01/F07; OD-03–OD-09, OD-12 | Reconcile domain/API/architecture contracts: scoped stable scope, provisional list, public-field policy, `ProjectSession` extension surface, codec status, minimal versioned diagnostic, driver/effect ownership, `EffectTiming`, driver-only export config. | `docs/07-domain-model.md`, `docs/16-api-contracts.md`, `docs/06-system-architecture.md` (only if needed) | Orchestrator + Music Domain + Rust Architect | A1, A2 | Each affected contract is labeled stable-for-review, provisional, or out of scope; no freeze claim; source terminology matches. | Docs review | Yes | Yes |
| **A4** | M1-F01/F05; OD-09/OD-11; D-15 | Reconcile project/preset format: driver-only v2, future version plan, preset extension preservation, historical v1 golden policy, schema-vs-effect-semantics limitation. | `docs/08-project-format.md`, `docs/16-api-contracts.md` | Orchestrator + Music Domain | A1, A2 | Format docs describe implemented v2/v1 behavior and explicitly distinguish schema evidence from current effect semantics. | Docs review | Yes | Yes |
| **A5** | M1-F03/F10; OD-10 | Record accepted prototype limitations for fuzzing, crash durability, security hardening, dependency review; keep license/distribution gates open. | `docs/15-risks-and-open-questions.md`, `docs/implementation/README.md` | Orchestrator | A1 | Limitations are explicit; no claim of passed validation; license gate remains open. | Docs review | No | Yes |
| **A6** | M1-F01/F03/F07; OD-02/OD-03/OD-08/OD-12 | Reconcile existing ADRs; add only a non-redundant ADR if the staged ratification/scoped freeze needs one. Do not duplicate specs. | `docs/17-architecture-decision-records.md` | Rust Architect + Orchestrator | A2–A4 | ADR status labels and consequences match owner decisions; no premature “frozen” language. | Docs review | Yes | Yes |
| **A7** | M1-F01; OD-03 | Produce an exact symbol/type-level proposed freeze inventory with stable/provisional/out-of-scope status and owner-approval requirement. | `docs/implementation/milestone-1-remediation/02-proposed-freeze-inventory.md` | Orchestrator + Rust Architect | A3, A4, A6 | Inventory names exact symbols/types, exclusions, compatibility rules, and explicitly says “proposed, not frozen.” | Docs review | Yes | Yes |

### B. Domain behavior corrections

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **B1** | M1-F02; D-14 | Add a static-hardware validation pass for documented Phase 1 rules, especially pulse/triangle timer representability, and integrate it into the transaction path. Strict rejects atomically; Composer commits with diagnostics. | `crates/nes-domain/src/validation.rs` or new `hardware_validation.rs`, `session.rs`, `lib.rs`, `tests/session.rs`/new hardware tests | Music Domain + Hardware Research | Hardware report; A3 | Documented rules implemented with correct rule IDs/layers/stages; no CPU/emulation; Strict rollback and Composer behavior proven. | Unit/integration tests for boundaries, NTSC/PAL, pulse/triangle, atomicity | Yes | Yes |
| **B2** | M1-F01; OD-05 | Keep core `ProjectSession` small; add a separate extension trait for optional history/preset-import capabilities; preserve existing consumer usability. | `crates/nes-domain/src/session.rs`, `lib.rs`, `tests/session.rs`, `tests/public_api.rs` | Music Domain | A3 | Core trait unchanged in scope; extension trait implemented; concrete extras remain provisional; mocks/GUI can use either. | Trait/consumer tests | Yes | Yes |
| **B3** | M1-F01/F04; OD-07 | Introduce a minimal explicitly versioned `Diagnostic` envelope with documented stable fields and provisional exclusions. Update internal constructors and Phase 3 diagnostic use. | `crates/nes-domain/src/validation.rs`, `session.rs`, `driver.rs`, `effect.rs`, `preset.rs`, `crates/nes-engine/src/compiler.rs`, tests | Music Domain + Sequencing + Rust Architect | A3 | Version marker exists; stable vs provisional fields documented; existing diagnostics remain compatible; no full future schema invented. | Domain/engine diagnostic tests | Yes | Yes |
| **B4** | M1-F07; OD-12 | Reconcile `EffectTiming` source/API terminology as structural/display metadata; ensure no domain execution/scheduling implication; document engine ownership. | `crates/nes-domain/src/effect.rs`, `docs/06`, `docs/07`, `docs/16`, effect tests | Music Domain + Sequencing | A3 | Domain docs/source consistently say structural; engine owns execution descriptors; any rename is reviewed for source impact. | Effect registry tests | Yes | Yes |

### C. Persistence and migration corrections

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **C1** | M1-F05; D-15 | Add the genuine historical v1 fixture recovered from `d610a9b` and a checked-in expected canonical v2 migration result. No fabricated v1 by stripping v2 fields. Document effect-semantic limitation. | `crates/nes-domain/tests/fixtures/all_entities_v1.json`, expected migrated v2 fixture, `tests/store.rs` or new migration test | Music Domain + QA | A4 | Historical fixture is byte-preserved from git; migration report, IDs/assets/extensions preservation, deterministic resave proven; semantic limitation documented and not normalized. | Migration/golden tests | No | Yes |
| **C2** | M1-F01; OD-11 | Add opaque preset extension storage, round-trip preservation, and import behavior; no silent discard. | `crates/nes-domain/src/preset.rs`, `preset_codec.rs`, `tests/preset.rs` | Music Domain | A3, A4 | Extensions survive package encode/decode and import as documented; unknown extension payload is preserved; no silent loss. | Preset round-trip/extension tests | Yes | Yes |
| **C3** | M1-F09 | Add direct `FilePresetStore` tests: save/load, metadata/assets, failure-safe replacement, atomic path behavior. | `crates/nes-domain/tests/preset.rs` or new `tests/preset_store.rs` | Music Domain | C2 | File store exercised directly, not only memory store; failure leaves prior target intact. | File-store integration tests | No | Yes |
| **C4** | M1-F06; D-13 | Replace opaque `Package(String)` public errors with typed package-error information; avoid exposing unstable third-party types. | `crates/nes-domain/src/package.rs`, `codec.rs`, `preset.rs`, `preset_codec.rs`, `lib.rs`, tests | Music Domain + Rust Architect | A3 | Public errors carry typed, stable categories and useful detail; third-party internals are not the permanent contract; existing mappings tested. | Error mapping tests | Yes | Yes |
| **C5** | M1-F01; OD-09 | Document and test driver-only `ExportConfiguration` v2; state inclusions/exclusions and future version requirement. | `crates/nes-domain/src/project.rs` comments, `docs/07`, `docs/08`, `docs/16`, golden/round-trip tests | Music Domain + Export Driver | A4 | Docs and code agree on driver-only v2; no speculative fields; future version plan documented. | Round-trip/unknown-field tests | Yes | Yes |

### D. API and error-contract corrections

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **D1** | M1-F01; OD-04 | Classify public domain types by invariants; implement encapsulation/accessors only where justified; document intentional public mutable data. Do not blindly privatize. | `crates/nes-domain/src/{project,instrument,song,pattern,sample,ids,session}.rs`, `lib.rs`, tests | Music Domain + Rust Architect | A3 | Written classification; invariant-bearing types have private fields/accessors or an explicit documented exception; Serde compatibility preserved; no unnecessary broad breakage. | API/consumer/Serde tests | Yes | Yes |
| **D2** | M1-F01; OD-06 | Keep codecs public but explicitly provisional; document `ProjectStore`/`PresetStore` as intended stable boundaries; no breaking visibility change. | `crates/nes-domain/src/{lib,codec,preset_codec,persistence}.rs`, `docs/16` | Music Domain | A3 | Codec docs/API labels match decision; no visibility removal; consumers can rely on stores. | Public API tests | Yes | Yes |
| **D3** | M1-F01/F07; OD-08 | Review and, only if justified, stabilize type shape (`#[non_exhaustive]`/constructors) for `DriverProfile`, `DriverLimits`, `NoteRange`, and effect specs while keeping content/semantics provisional. | `crates/nes-domain/src/{driver,effect}.rs`, tests | Music Domain + Rust Architect | A3, A6 | Type-shape decision documented; additive growth policy clear; no claim of frozen content; source-breakage assessed. | Driver/effect tests | Yes | Yes |
| **D4** | M1-F04; OD-08/OD-12 | Align Phase 3 compiler with approved boundaries: truthful module/API docs, provisional status, and either (a) documented provisional divergence or (b) injected driver/effect descriptors if architect-approved. Do not claim a frozen compiler contract. | `crates/nes-engine/src/compiler.rs`, `crates/nes-engine/tests/*`, `docs/implementation/phase-3-domain-engine-integration.md`, `docs/16` | Sequencing + Rust Architect | B3, B4, D3 | Compiler docs match implemented macros/checkpoint/effect behavior; driver/effect gaps explicitly provisional; consumer impact documented; no false stability claim. | Compiler/consumer tests | Yes | Yes |

### E. Documentation and status synchronization

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **E1** | M1-F08 | Fix stale workspace/feature/status text and source comments; preserve historical reports. | `AGENTS.md`, `README.md`, `docs/README.md`, `docs/implementation/README.md`, `crates/nes-engine/src/compiler.rs`, `crates/nes-domain/src/migration.rs`, `crates/nes-domain/src/persistence.rs` | Orchestrator | A2–A5, B/C/D | No stale five-vs-three-crate, macros/checkpoint, migration-v1, or “stable ProjectStore” claims remain; current status and pre-gate limits are accurate. | Docs review | No | Yes |
| **E2** | All | Add a current remediation report recording decisions applied, changes, tests, limitations, and open gates. | `docs/implementation/phase-1f-owner-decision-remediation.md`, `docs/implementation/README.md` | Orchestrator | B–D, F1 | Report is dated, links evidence, distinguishes fixed/open/provisional, and does not claim acceptance. | Docs review | No | Yes |

### F. Verification and acceptance evidence

| ID | Finding / decision | Work | Expected files | Owner | Depends on | Acceptance criteria | Tests | ARCH | QA |
|---|---|---|---|---|---|---|---|---|---|
| **F1** | All | Run the required verification set and targeted tests; record exact commands/results. | No source edits; evidence in E2 | Orchestrator | B–E | `cargo fmt`, Clippy, workspace tests, dependency tree, targeted migration/preset/session tests recorded with observed results. | Commands below | No | Yes |
| **F2** | M1-F01/F04/F07; OD-03–OD-12 | Independent Rust Architect review of API/architecture/contract changes and proposed freeze inventory. | Read-only report | Rust Architect | B–D, A7 | Findings/risks, consumer impacts, and freeze readiness recommendation recorded. | Review | Yes | No |
| **F3** | All | Independent QA verification of every remediated finding, atomicity, contracts, migration, public/private API, dependency isolation, tests/docs, and scope compliance. | Read-only report | QA | F1, F2 | QA verdict with evidence; defects returned to Orchestrator; no QA fixes. | Review | No | Yes |
| **F4** | M1-F10 | Final remediation summary and proposed freeze record; explicitly state what remains open and that M1 is not accepted. | `docs/implementation/milestone-1-remediation/03-final-summary.md` or equivalent | Orchestrator | F2, F3 | Final response/report states applied decisions, fixed/open findings, provisional contracts, tests, QA verdict, changed files, freeze readiness, and NOT ACCEPTED status. | Docs review | No | Yes |

## 3. Required command set

Run after implementation, before independent QA:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo tree -p nes-domain -e normal
```

Additional targeted checks when implemented:

```sh
cargo test -p nes-domain --test store --locked
cargo test -p nes-domain --test preset --locked
cargo test -p nes-domain --test session --locked
cargo test -p nes-engine --test compiler --locked
cargo test -p nes-engine --test public_consumer --locked
```

Do not regenerate historical fixtures to make tests pass. Do not report unrun
checks as passed.

## 4. Definition of done

A task is complete only when:

- its implementation matches the recorded owner decision and this backlog;
- affected tests and documentation are updated together;
- public API/schema changes have a compatibility/migration note;
- Rust Architect review is recorded where required;
- independent QA verification is recorded;
- no frozen/acceptance/Phase 0 exit claim is made.

## 5. Explicitly unresolved after this backlog

- Phase 0 exit and formal baseline acceptance.
- Any contract freeze, including the scoped freeze.
- Full diagnostic schema, full driver ABI/provenance, and effect execution
  semantics.
- Project license and third-party notice approval.
- External hardware/emulator/ROM conformance and distribution gates.
- Milestone 1 acceptance.
