# ChipComposer `AGENTS.md` — Detailed Findings

## F-01 — Proposed workspace is described as approved

- **File and section:** `AGENTS.md` §B rules 1–3 and §C Cargo workspace rule; `docs/06-system-architecture.md` §2; `docs/17-architecture-decision-records.md` preamble and ADR-002.
- **Severity:** High
- **Classification:** Contradiction; unsupported decision
- **Description:** §C says “Use the approved Cargo workspace structure” in `docs/06-system-architecture.md`. That source is explicitly marked **proposed architecture**. The preamble to `docs/17-architecture-decision-records.md` says its “Accepted” status means recommended by the blueprint for approval, not independent evidence of human approval. The repository currently has no Cargo workspace. §B also tells agents not to treat proposals as approved, so the file gives conflicting instructions.
- **Technical justification:** An agent could interpret the eight-crate layout as an authorization to create a workspace or freeze crate boundaries before the proposed architecture and Phase 0 gates are approved. This conflicts with the project’s own “do not assume provisional decisions are final” rule and the stated no-implementation readiness boundary.
- **Recommended correction:** Change “approved Cargo workspace structure” to “proposed workspace layout.” Tell agents to inspect actual manifests when present and to avoid creating or freezing the workspace until the owner approves the architecture/gate. Clarify §B that numbered documents are the **current written baseline**, while each document’s status, ADR status, and explicit gates determine what is binding.

## F-02 — Persistent instructions duplicate detailed specifications

- **File and section:** `AGENTS.md` §§E–H, with overlap across §§A, D, and K; `docs/01-hardware-research.md`, `docs/04-non-functional-requirements.md`, `docs/09-audio-engine-specification.md`, `docs/11-export-specification.md`, and `docs/12-testing-strategy.md`.
- **Severity:** Medium
- **Classification:** Token inefficiency; redundancy
- **Description:** The file is 225 lines and 2,236 words. It repeats lists of APU behaviors, callback prohibitions, testing categories, and driver constraints that are already documented in detail in `docs/01-hardware-research.md`, `docs/04-non-functional-requirements.md`, `docs/09-audio-engine-specification.md`, `docs/11-export-specification.md`, and `docs/12-testing-strategy.md`.
- **Technical justification:** OpenCode loads root `AGENTS.md` as persistent project guidance. Repeated detail increases the context paid on routine tasks and creates another place to update when specifications change. The summary is useful, but many sub-bullets can be replaced by a short invariant plus a link.
- **Recommended correction:** Keep mandatory invariants and specialized gotchas (Rust-only desktop, core/domain GUI independence, no RT blocking/allocation/I/O, hardware-vs-driver distinction, explicit test reporting, provisional driver status). Shorten channel-level and test taxonomies to references to the relevant specifications. See [Token Efficiency Review](03-token-efficiency-review.md).

## F-03 — Repository-state statement is stale

- **File and section:** `AGENTS.md` §A, “Current state.”
- **Severity:** Low
- **Classification:** Documentation reference problem
- **Description:** “The repository contains specifications only” is no longer literally true: the repository also contains `AGENTS.md`, the review set, `README.md`, and a visual asset. It is accurate that no application source, Cargo workspace, or Rust modules were found.
- **Technical justification:** Agents may wrongly infer that the audit/change-log material or project assets are absent, or that the file itself was not added.
- **Recommended correction:** State that no application source, Cargo manifest, or CI configuration was found at the last inspection, and direct agents to re-check before assuming the implementation state.

## Correct and acceptable instructions

These sections are supported by the current project documents and should remain:

- **§A:** Rust as mandatory primary language, base APU scope, and Audio Core First.
- **§B:** Consult specifications/ADRs/API contracts/roadmap; surface conflicts and missing information rather than inventing answers. The historical-audit/change-log distinction is correct.
- **§D:** APU and domain must be GUI-independent; GUI must not duplicate emulation; canonical engine compiler and documented crate direction.
- **§E:** Pulse duty 3 is inverted 25%; triangle has no ordinary volume register; hardware uncertainty and emulator-vs-hardware limits are correctly distinguished.
- **§F:** Bounded callback, no blocking/I/O/allocation, off-RT ownership reclamation, mono-frame boundary, and device-recovery policy reflect the updated contracts.
- **§G–H:** Typed errors, warning discipline, relevant tests, and explicit report of tests not run are appropriate.
- **§I–J:** Scope control, explicit authorization before spec changes, and reporting are consistent with the project’s contract-change policy.
- **§K:** Rust desktop application versus separate 6502 artifact, provisional FamiStudio status, licensing/provenance, and NSF/game distinction are accurate.
- **§L:** OpenCode-compatible Skill/subagent guidance is conditional; it does not invent a project-local Skill.
- **§M:** Completion criteria correctly require verification and honest reporting.
