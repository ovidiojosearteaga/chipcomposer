# Milestone 1 — Owner Decision Record

**Date recorded:** 2026-12-04
**Recorded by:** ChipComposer Orchestrator
**Current status (2026-12-06):** Record A approved for its exact inventory; Record B accepted; Milestone 1 **ACCEPTED**; Phase 0 **NOT EXITED**.

> This record transcribes the project owner's approved directions for Milestone 1
> remediation. It is not an acceptance record, an ADR approval, a freeze record, or
> a Phase 0 exit. Audit reports `docs/review/milestone-1-final-audit/00`–`07`
> remain the authoritative baseline for the findings.

## 1. Scope and constraints

- Read the complete Milestone 1 audit reports and Owner Decision Packet.
- Preserve all existing working-tree changes and historical audit reports.
- Treat M1-F01 through M1-F10 as the authoritative finding baseline.
- Do not silently expand the approved scope.
- Do not mark provisional contracts frozen prematurely.
- Do not claim Phase 0 exit or Milestone 1 acceptance.
- Do not commit, push, reset, or discard user changes.
- Require Rust Architect review for architectural/API decisions.
- Require independent QA verification after implementation.
- Implementation agents must not certify their own work.

## 2. Approved owner decisions

### OD-01 — Phase 0 exit and baseline

Authorize remediation and development against the current workspace as a
pre-gate prototype.

- Phase 0 has **not** formally exited.
- The workspace is **not** a formally accepted project baseline.
- The current implementation may be improved, tested, and reviewed.
- Formal baseline acceptance remains pending the required gates.

### OD-02 — Phase 0 / Phase 1 freeze sequence

Use a staged contract process:

1. Establish the Phase 0 technical baseline for project format, effect registry,
   driver ABI, and required mocks.
2. Validate consistency between those contracts and the actual implementation.
3. Ratify the appropriate public API and schema scope during Phase 1.
4. Only then mark the approved contracts frozen.

Reconcile contradictory roadmap requirements without silently changing the
meaning of existing phase gates.

### OD-03 — Scoped contract freeze

Adopt a scoped freeze rather than freezing the entire public API.

Intended stable scope:

- core NES Music Domain entities and value objects;
- domain invariants and validated operations;
- core project persistence model;
- canonical project serialization;
- project format versioning and migration guarantees;
- core preset persistence guarantees, subject to OD-11.

Keep provisional until separately reviewed:

- diagnostic completeness and compiler-facing diagnostics;
- driver-specific content and capabilities;
- effect execution registry and runtime semantics;
- public codec implementation details;
- `ProjectSession` implementation-specific extensions;
- export ABI and provenance details;
- audio engine execution and scheduling behavior.

Produce an exact symbol/type-level freeze inventory before declaring any contract
frozen.

### OD-04 — Public entity fields

Prefer encapsulation for domain invariants.

For types whose invariants must be preserved:

- prefer private fields;
- provide public read access through accessors;
- route mutations through validated domain operations;
- preserve Serde serialization compatibility where possible;
- avoid unnecessary source-breaking changes outside the approved contract scope.

Do not blindly make every field private. Classify each public type according to
its invariants and actual consumer requirements. Document intentional public
mutable data separately when it has no domain invariant.

### OD-05 — ProjectSession interface

Keep the core `ProjectSession` contract small and focused.

- Do not add every history-state or preset-import operation to the core trait.
- Use a separate extension trait for optional session capabilities where a
  stable abstraction is actually needed.
- Keep implementation-specific `DomainSession` functionality provisional until
  reviewed.
- Remain usable by future GUI consumers and test mocks.

### OD-06 — ProjectCodec and PresetCodec visibility

Keep the existing public codecs available for now, but explicitly provisional.

- Do not promise them as stable public APIs.
- Prefer `ProjectStore` and `PresetStore` as the stable persistence abstraction
  boundaries.
- Do not introduce a breaking visibility change without a demonstrated
  architectural need.

### OD-07 — Diagnostic schema

Adopt a minimal, explicitly versioned `Diagnostic` envelope.

- Document guarantees and exclusions.
- Do not implement every possible future compiler diagnostic field prematurely.
- Ensure Phase 3 consumers can distinguish stable diagnostic information from
  provisional extensions.

### OD-08 — DriverProfile and effect registry

Freeze only the reviewed type shape where appropriate.

- Keep driver-specific content and effect-registry semantics provisional until
  the Phase 0 technical baseline has been validated.
- Domain owns hardware capability concepts and domain-level constraints.
- Export infrastructure owns driver ABI, output provenance, and export-specific
  execution details.
- Audio engine owns effect execution and runtime scheduling.
- Do not let the domain acquire runtime engine responsibilities.
- Do not claim the current `DriverProfile` or effect registry is fully frozen.

### OD-09 — ExportConfiguration

Accept the current driver-oriented `ExportConfiguration` v2 scope.

- Document that future export configuration groups may require a new schema
  version.
- Do not silently add speculative NSF, game, rendering, or MIDI configuration
  fields to v2.
- Ensure the current contract explicitly documents what it includes and excludes.

### OD-10 — Security, fuzzing, crash durability, and licensing

For the current development prototype, accept explicitly documented limitations
in:

- fuzzing coverage;
- crash durability;
- security hardening;
- external dependency review.

Do not claim these areas have passed validation. Dependency and licensing review
remains a separate required gate before distribution or redistribution. This is
not approval of any third-party license, dependency, asset, or redistribution
right. The project's own licensing decision remains separate.

### OD-11 — Preset extension payloads

Preserve opaque preset extension payloads.

- Unknown extension data must not be silently discarded during supported
  load/save round trips.
- Document preservation guarantees and limitations.
- Add tests demonstrating the intended behavior.

### OD-12 — EffectTiming semantics

Treat domain `EffectTiming` as structural/display metadata.

- The domain must not imply that `EffectTiming` itself executes or schedules
  effects.
- Audio engine execution descriptors and scheduling semantics belong to the
  engine layer.
- Reconcile source documentation and public API terminology accordingly.

### D-13 — Package errors

Introduce typed package error variants.

- Preserve useful underlying error information where appropriate.
- Avoid exposing unstable third-party implementation details as the permanent
  public error contract.
- Keep error types compatible with the scoped API freeze.

### D-14 — Strict Target static hardware validation

Implement the documented static hardware validation rules in the Strict Target
transaction validation path.

At minimum, investigate and correctly address:

- timer representability;
- note and channel constraints;
- driver/profile limits;
- other documented static hardware constraints.

Requirements:

- use the authoritative hardware specification and NESdev evidence;
- validate before a transaction commits;
- invalid operations must not partially modify the session;
- Composer Mode retains its documented behavior;
- add accepted/rejected tests, including transaction atomicity;
- do not implement CPU simulation or runtime hardware emulation.

### D-15 — Historical v1 migration evidence

Use the genuine historical v1 fixture recovered from repository history as
migration evidence.

Adopt the schema/migration evidence approach:

- verify successful v1-to-v2 migration;
- verify migration reporting;
- verify identity, asset, and extension preservation where applicable;
- verify deterministic canonical v2 resave;
- separate schema compatibility from current effect-registry semantic validity.

Do not silently normalize historical effect operands to satisfy the current
registry. Do not claim every historical v1 effect is valid under current
provisional effect semantics. Document any such failure as a semantic
compatibility limitation. Future semantic normalization requires a separate
specification, explicit mappings, tests, and architecture review.

## 3. Remediation planning requirements

Produce a dependency-aware backlog covering M1-F01 through M1-F10, D-13 through
D-15, and OD-01 through OD-12. Group work as:

- A. Contract and specification reconciliation.
- B. Domain behavior corrections.
- C. Persistence and migration corrections.
- D. API and error-contract corrections.
- E. Documentation and status synchronization.
- F. Verification and acceptance evidence.

Every task must identify finding ID, expected files, responsible specialist,
dependencies, acceptance criteria, required tests, Rust Architect review need,
and QA verification need. Resolve documentation contradictions before treating
an affected contract as frozen. Do not create duplicate specifications or
redundant ADRs.

## 4. Validation and QA requirements

Required after implementation:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace --locked`
- `cargo tree -p nes-domain -e normal`
- relevant targeted tests and migration/golden tests.

Do not regenerate historical fixtures merely to make tests pass. Record exact
commands and observed results. Revalidate dependency isolation after all changes.

Independent QA must verify every remediated finding, transaction atomicity and
Strict Target behavior, API/persistence consistency, migration/golden evidence,
public/private API decisions, dependency isolation, tests, documentation, and no
unapproved scope expansion. QA must not implement its own corrections during
independent verification.

## 5. Freeze and acceptance restrictions

This authorization does not automatically freeze contracts.

Before any freeze:

- Rust Architect must review the proposed contract surface;
- QA must verify the corresponding implementation and evidence;
- the Orchestrator must provide an exact freeze inventory;
- the project owner must receive the proposed freeze record.

At the time this original record was issued, do not mark Milestone 1 ACCEPTED
or declare Phase 0 formally exited. The later explicit Record B acceptance is
recorded in §8; Phase 0 remains not exited. Do not mark Phase 2 or Phase 3
contracts stable merely because implementation tests pass.

## 6. Approved remediation workstreams

The owner authorized assessment and remediation of:

- the documented Strict Target hardware-validation gap (M1-F02);
- a genuine historical v1 migration fixture and before/after golden evidence
  (M1-F05), without fabricating it from v2;
- typed package-error behavior and approved public API boundaries;
- `EffectTiming` documentation/ownership consistency;
- direct `FilePresetStore` verification;
- Phase 3 compiler alignment with the approved driver/effect contracts;
- stale status text in `AGENTS.md`, `README.md`, implementation reports, and
  source comments.

Any new unresolved contract question must be returned to the project owner
rather than inventing a rule.

---

## 7. Owner decision addendum — Milestone 1 closure (2026-12-06)

**Recorded by:** Orchestrator from the explicit owner direction in the
Milestone 1 Closure and Scoped Contract Freeze task.
**Effect:** This addendum controls where earlier proposed inventories, follow-up
reports, or provisional wording conflict with the decisions below. Historical
reports remain unchanged evidence of their earlier status. It authorizes
preparing the exact freeze and acceptance records; Record A and Record B still
require separate explicit owner sign-off.

### ODR-01 — Project JSON v2 freeze scope

Freeze only the Project JSON Schema v2 representation and its documented
compatibility behavior. Do not freeze the complete Rust public API. Keep the
serialized Project JSON representation, Rust domain types/mutation API, package
persistence, validation semantics, and runtime/compiler behavior as distinct
boundaries. The exact JSON structures, fields, enum variants, required/optional
properties, Serde behavior, and compatibility guarantees must be listed
symbol-by-symbol in `12-project-json-v2-freeze-inventory.md`. No unrelated API or
runtime behavior is included.

### ODR-02 — Public fields and command coverage

Existing public `Project` and entity fields may remain public; full
privatization is deferred. Rust mutation/source compatibility remains
provisional. The command API is not claimed to cover every possible Project
mutation. Documentation shall describe existing accessors and the operations
actually supported/tested, without broad redesign.

### ODR-03 — Diagnostic boundary

The only approved stable in-process diagnostic boundary is the six-field
representation: `rule_id`, `severity`, `layer`, `stage`, `message`, and
`location`. Diagnostic Serde, diagnostic wire schema, long-term `RuleId` value
stability, warning-suppression persistence/behavior, unknown or removed rule
handling, and future compiler diagnostic completeness remain provisional.

### ODR-04 — Store asset transfer

Generic asset-byte transfer is outside the Milestone 1 `ProjectStore` and
`PresetStore` guarantees. Preserve verified project and preset package
persistence behavior, but do not claim that generic store traits provide
complete asset insertion or retrieval. Concrete asset operations remain
provisional where applicable. The missing generic asset-exchange boundary is
deferred. No new asset-store architecture is authorized absent a demonstrated
correctness blocker and further owner approval.

### ODR-05 — Preset extensions and direct Serde

The supported preset-extension preservation guarantee is the documented
package/store round-trip. Direct Serde serialization/deserialization of
`PresetPackage` is not guaranteed to preserve extensions and shall not be
advertised as a lossless persistence interface. Extensions must not be silently
merged into the project or silently discarded during import; the current
non-merge behavior must be explicit and reported.

### ODR-06 — Historical v1 limitation

Accept the documented historical v1 limitation provided the original historical
information, including effect IDs and operands, remains identifiable and is not
silently normalized or discarded. Structural migration may succeed without
guaranteeing that every historical effect is executable by the current Composer
implementation. Semantic incompatibility must be explicitly reported; the
current fixture reports `EFFECT-OPERAND` during effect validation/session
initialization. This is not full historical execution compatibility.

### ODR-07 — Phase 0 and Milestone 1 status

Phase 0 exit and Milestone 1 acceptance remain separate decisions. This closure
task authorizes the technical baseline and contract work for Milestone 1; it
does not authorize automatic Phase 0 exit or agent-declared Milestone 1
acceptance. Record A (contract freeze) and Record B (Milestone 1 acceptance)
remain separate owner approvals.

---

## 8. Owner sign-off — Record A and Record B (2026-12-06)

**Recorded by:** Orchestrator from the explicit project-owner approval in this
task.

- **Record A — APPROVED.** Approval is limited strictly to the serialized
  Project JSON v2 contract and guarantees explicitly stated in
  `12-project-json-v2-freeze-inventory.md`. Its documented exclusions and
  limitations remain in force; no additional API, validation, asset-transfer,
  preset-Serde/import, historical editability, byte-identity, hardware, driver,
  runtime, or licensing guarantee is approved.
- **Record B — ACCEPTED.** Milestone 1 is accepted based on the evidence and
  limitations documented in `13-milestone-1-acceptance-preparation.md`, within
  its stated scope. This does not imply production readiness, external hardware
  conformance, driver parity, GUI/MIDI completion, or deferred-work completion.
- **Phase 0 — NOT EXITED.** Phase 0 exit criteria and pending owner decisions
  remain separate open work.

This sign-off records the two separate owner decisions and supersedes the
pending approval status stated when ODR-07 and the closure packet were prepared.
It does not expand either approved scope or modify earlier reports as historical
evidence.
