# ChipComposer — Milestone 1 Independent Acceptance Audit

**Audit date:** 2026-12-04

**Repository state audited:** `main` at `4c53672` (`update permissions in agents`); the tracked working tree was clean at audit start.
**Verdict:** **NOT ACCEPTED**

## Verdict basis

The mandatory Phase 1 acceptance gate is not satisfied. Current-format domain round-trips, the checked-in v2 all-entity fixture, transaction/history tests, and dependency isolation are evidenced. However:

1. The roadmap-required public API and JSON-schema freeze has **not** been granted. `docs/07-domain-model.md`, `docs/08-project-format.md`, and `docs/16-api-contracts.md` remain proposed; both Phase 1D and Phase 1E explicitly state that no freeze was granted.
2. The documented Strict Target contract includes hardware and driver compatibility, but current domain transactions run integrity/effect checks and a limited driver profile only. Static hardware timer-range rules specified for Phase 1 are not connected to the transaction path.
3. Migration behavior is tested, but the v1 input is generated dynamically from the v2 project and the required checked-in historical all-entity v1 fixture is absent.
4. The Phase 0 / Phase 1 freeze sequence remains explicitly unresolved, while Phase 3 code already consumes the unapproved domain API.

Passing automated tests do not waive those acceptance and approval gates. The current implementation is a substantial prototype, but it is not an approved Milestone 1 baseline.

## Acceptance-matrix count

| Status | Count |
|---|---:|
| MET | 4 |
| PARTIALLY MET | 3 |
| NOT MET | 3 |
| NOT VERIFIED | 1 |
| OWNER DECISION REQUIRED | 2 |
| NOT APPLICABLE | 0 |

The matrix contains 13 criteria. See [01 — Acceptance Matrix](01-acceptance-matrix.md) for criterion-level evidence.

## High-severity findings

- **M1-F01 — API and persistence contracts are not frozen.** This directly fails a mandatory M1 criterion.
- **M1-F02 — Strict Target omits documented Phase 1 static hardware checks.** Current transactional validation does not enforce hardware timer representability.
- **M1-F03 — Phase 0/Phase 1 freeze governance and Phase 0 exit are unresolved.** No owner approval is inferred from implementation reports or ADR labels.
- **M1-F04 — Phase 3 consumes provisional/incomplete contracts.** This violates the roadmap dependency; the Phase 3 report itself says target-driver parity is absent and Mandatory Milestone 3 is incomplete.

Medium findings include the missing checked-in migration fixture, incompletely typed package errors, the `EffectTiming` documentation/API mismatch, stale status text, and missing file-preset-store test evidence. Full details and proposed next actions are in [06 — Findings and Remediation Backlog](06-findings-and-remediation-backlog.md).

## Public contract and Phase 3 assessment

**The public API and persistence contracts are not frozen or formally approved.** The current JSON format is v2 and its migration, metadata null form, and many serialization behaviors are implemented and tested; these facts do not equal contract approval. Public fields, codec visibility, partial diagnostics, the minimal `DriverProfile`, the driver-only `ExportConfiguration`, and some session/error surfaces still prevent consumers from relying on a complete stable contract.

**Phase 3 cannot safely treat the current contracts as stable consumers.** Its prototype already compiles directly from `nes-domain` types, but the API/schema freeze was a Phase 1 gate. The prototype should remain explicitly provisional until the owner resolves freeze scope and dependent owners review compatibility.

## Owner decisions

The principal decisions are: formal Phase 0/M1 authorization; resolution of the Phase 0 versus Phase 1 freeze sequence; the scope/version of any freeze; public-field/session/codec boundaries; diagnostic and driver/effect contract scope; `ExportConfiguration` completeness; and acceptance of remaining security/license/dependency gates. The register in [05 — Owner Decision Register](05-owner-decision-register.md) distinguishes unresolved decisions from matters already documented, such as explicit `preset_metadata: null`, `LoadedPreset`, asset-path remapping, and the first-schema preset-v1 policy.

## Verification and independent QA

Executed during this audit:

- `cargo fmt --all -- --check` — exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- `cargo test --workspace --locked` — exit 0; **210 passed, 0 failed, 1 ignored**.
- `cargo tree -p nes-domain -e normal` — exit 0; no prohibited runtime-layer dependency.

The independent QA specialist independently agreed that the contract freeze is unmet, the normal dependency graph is isolated, and the v1 migration input is dynamically generated rather than a checked-in fixture. QA did not rerun the Rust tests; the Orchestrator’s current execution is reported separately from QA’s review. No implementation remediation was started.

The Rust Architect’s separate read-only API review agreed that freeze authority and sequencing remain unresolved. It additionally confirmed the public-field policy is unenforced, `DriverProfile` is a public non-`#[non_exhaustive]` struct with an incomplete shape, the Phase 3 compiler omits proposed driver/effect-registry inputs and profile provenance, and `EffectTiming` remains semantically ambiguous across source and documents. The Architect ran no tests and made no changes; its findings are reconciled in reports 02, 05, 06, and 07.

## Report index

- [00 — Executive Summary](00-executive-summary.md)
- [01 — Acceptance Matrix](01-acceptance-matrix.md)
- [02 — API and Persistence Contract Audit](02-api-and-persistence-contract-audit.md)
- [03 — Domain and Dependency Audit](03-domain-and-dependency-audit.md)
- [04 — Test and Verification Evidence](04-test-and-verification-evidence.md)
- [05 — Owner Decision Register](05-owner-decision-register.md)
- [06 — Findings and Remediation Backlog](06-findings-and-remediation-backlog.md)
- [07 — QA Independent Review](07-qa-independent-review.md)

**Scope confirmation:** only these eight requested audit reports were created. No Rust source, tests, fixtures, manifests, lockfile, existing documentation, skills, agent profiles, or configuration was edited. No files were staged or committed. Recommended actions below are not authorization to remediate.
