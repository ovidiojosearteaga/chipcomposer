# Milestone 2 Owner Decisions — DMC Scope and Composition Reference

- **Decision date:** 2026-12-22
- **Decision source:** explicit owner direction following review of
  `docs/review/m2-owner-decision-package.md`
- **Status:** DMC dispositions recorded; bounded independent-reference
  feasibility study and independent QA/Hardware Research follow-up reviews
  completed; no candidate selected or validated by execution; **M2 remains
  BLOCKED**.

This record captures owner decisions for M2 criteria 2 and 5. It does not change
the five criteria, make the exact rsemu comparator pass, establish hardware
truth, approve a reference implementation, or authorize M2 acceptance or M3.

## 1. DMC dispositions

| Decision | Owner disposition | Preserved boundary |
|---|---|---|
| **DMC-1 — 18 service-policy records** | Accepted as documented limitations within the approved APU-side DMC observer scope. Keep ChipComposer's synchronous APU-side fetch policy; do not change it to match rsemu's cycle-3 harness completion. | No claim of hardware DMA timing equivalence. The exact fetch/status mismatches remain visible. |
| **DMC-2 — 90 reset/output-unit phase records** | Accepted as a deterministic initialization-policy difference. Preserve ChipComposer's existing reset policy; do not adopt rsemu's initial phase merely to remove mismatches. | No claim of universal physical reset-phase conformance. The exact phase differences remain visible. |
| **DMC-3 — 7 fixture-horizon records** | Accepted as insufficient evidence about the final loop event, not as a separate behavior defect. | Preserve the current fixture and all records. Do not extend, retime, or replace the fixture in this decision step. |

Together, these 115 records are classified as **non-tracker-critical within the
explicitly approved APU-side scope**. This disposition neither suppresses the
records nor changes the comparator: the exact comparison still fails with 115
mismatches. No record is normalized, shifted, excluded, or reclassified as a
hardware pass.

## 2. Composition decisions

| Decision | Owner direction | Scope and limitation |
|---|---|---|
| **COMP-1 — Exact v1 input** | Approved direct APU-level replay of the unchanged v1 composition fixture. | Test deterministic APU rendering under the exact abstract event schedule. CPU-emittability and production-driver scheduling are not requirements for this M2 comparison. Preserve every write and read, cycle, value/open-bus input, and same-cycle array order; no retiming, projection, or schedule change. |
| **COMP-2 — Feasibility study** | Authorized a bounded independent-reference feasibility study. | Research an independently implemented, version-pinned APU reference/harness for the unchanged v1 input. This authorizes research and technical evaluation only, not integration. |
| **COMP-3 — Evidence required** | Criterion 5 evidence must include both (a) independent digital comparison of all five channels and the combined nonlinear mixer, and (b) reproducible PCM/filter comparison. | Record sample rate, phase, format, scaling, and filter configuration. Any fixture-specific tolerance must be justified by controlled evidence; no numeric tolerance is set here. Separate channel matches alone are insufficient. `BandLimitedBox4` remains provisional pending independent validation. |

### COMP-2 candidate capability checklist

A candidate/harness is suitable for the next owner decision only if its
feasibility evidence addresses:

1. every unchanged v1 operation at its exact cycle, including tied writes in
   stable array order and the `$4015` status read at cycle 2,500,000 with
   `open_bus=0x20` and its read semantics;
2. NTSC and PAL execution with explicit reset state and cycle origin;
3. digital output/state for Pulse 1, Pulse 2, Triangle, Noise, and DMC;
4. an explicit DMC memory image/address mapping and byte-service policy;
5. reproducible synchronized checkpoints after all due operations;
6. combined nonlinear mixer output; and
7. reproducible PCM/filter output and configuration. If the candidate cannot
   provide a comparable PCM result, record that it cannot satisfy COMP-3; do
   not add a separate renderer/reference without further owner authorization.

The evaluation must identify exact version/source provenance, license and
redistribution considerations, API/CLI, reproducibility steps, and limitations.
It must distinguish reference capability from observed validation and must not
claim physical hardware truth.

## 3. Prohibited work and status gates

- Do not alter the five original M2 acceptance criteria.
- Do not change the DMC comparator, its fixture, the v1 composition schedule, or
  either local golden to obtain a pass.
- Do not add a production dependency, new public API or crate boundary, replace
  the current APU, or begin integration under this feasibility authorization.
- Do not treat feasibility, reference self-goldens, or separate channel tests
  as independent composition evidence.
- M1 remains accepted and closed.
- The initial callback baseline remains approved only for its documented
  workload and environment.
- ADR-006 remains provisional.
- Do not start or extend M3.

Criterion 2's exact comparator remains failed, but the owner has classified the
115 residual records as non-tracker-critical within the approved scope.
Criterion 5 remains blocked until the authorized independent composition
evidence exists and is reviewed. Overall M2 remains **BLOCKED** and is not
READY FOR OWNER ACCEPTANCE.

## 4. Feasibility-study result

**Status:** bounded source-only feasibility review complete. Candidate findings,
source/provenance and license considerations, capabilities, and limitations are recorded in
[`milestone-2-independent-reference-feasibility.md`](milestone-2-independent-reference-feasibility.md).

The study found two plausible Rust APU options for a separately authorized
test-harness evaluation—TetaNES `tetanes-core` 1.0.0 and RustyNES
`rustynes-apu` v3.8.0—but neither has a ready exact-v1 adapter or execution
evidence. The source-only review did not establish that either meets all of
COMP-3. Reviewers also reported conflicting Git commit identifiers for both
Rust candidates; exact provenance must be reconciled before further evaluation.
TetaNES overlaps ADR-006's provisional production candidate, and RustyNES has
GPL and source-lineage review requirements. MesenCE has no suitable route
through its existing unmodified interfaces. No candidate is selected. A new
harness, dependency, candidate build, license review, or integration is outside
the completed authorization and requires a separate owner decision.
