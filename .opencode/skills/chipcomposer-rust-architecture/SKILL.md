---
name: ChipComposer Rust Architecture
description: Use for Rust architecture, crate or dependency boundaries, shared API and contract changes, unsafe or FFI proposals, or questions about whether a documented decision is approved. Preserve headless core/domain boundaries and check ADR status and gates before acting.
---

# ChipComposer Rust Architecture

## Purpose

Guide status-aware Rust architecture and cross-module changes without turning a proposal, recommendation, or provisional choice into an approved decision.

## Use when

Load this Skill for architecture, crate, public API, dependency, unsafe/FFI, integration, or shared-contract work, and whenever approval status is unclear. Do not load it for ordinary local Rust changes that do not cross these boundaries.

## Scope and handoffs

This Skill owns architecture boundaries, decision-status checks, change control, and Rust/dependency review prompts. It does not own musical-domain meaning, NES hardware facts, detailed callback verification, or authority to approve decisions.

For a distinct concern, load `chipcomposer-music-domain` for canonical musical semantics, `chipcomposer-nes-apu-hardware` for hardware evidence, `chipcomposer-realtime-audio` for callback/resource constraints, or `chipcomposer-audio-verification` for evidence. Do not load all Skills by default. Skill availability does not change module or contract ownership.

## Technical baseline

- Rust is the mandatory primary language for first-party desktop, domain, audio, sequencing, GUI, MIDI, export, and verification logic. A 6502 runtime is a separate target artifact, not an alternative desktop implementation.
- Preserve Audio Core First: the NES Audio Core and NES Music Domain are headless and independent of the GUI. The engine may translate domain intent; the lower-level APU must not import songs, patterns, instruments, GUI, filesystem, or device code.
- The proposed component/crate layout and dependency directions are documented in `docs/06-system-architecture.md`; check current repository manifests and approval before creating or freezing any workspace or crate boundary.
- `AGENTS.md` is the permanent project-wide instruction source. Numbered specifications and ADRs are not blanket approval. In `docs/17-architecture-decision-records.md`, “Accepted” means recommended for approval; the ADR document itself is a proposed consolidation. Check owner approval records and stated gates.
- APU implementation, GUI framework, and performance/platform choices remain subject to their documented approval gates. FamiStudio Sound Engine 4.5.4 remains a provisional investigation candidate, not an approved production driver. FamiStudio adoption, production integration, or redistribution requires successful technical/architectural evaluation, completed legal and licensing review, AND explicit human approval after review of both findings. All three gates are mandatory and cumulative; no single gate can substitute for another.
  - Technical/architectural evaluation must assess compatibility with ChipComposer's architecture, musical domain, and export model; performance and resource requirements; integration feasibility; and maintenance implications.
  - Legal/licensing review must verify the exact engine version and its applicable license, redistribution permissions and restrictions, attribution requirements, required notices, and other third-party obligations. Distinguish the engine's license from the broader FamiStudio project's license.
  - A responsible human must explicitly approve adoption after reviewing the technical and legal findings. Technical feasibility is not approval, and an agent must never independently approve adoption.

## Mandatory rules

1. Follow `AGENTS.md`; never let this Skill override it or an authoritative contract.
2. Do not infer formal approval from “Accepted,” “recommended,” a roadmap task, an audit recommendation, or a proposed spec. Preserve unresolved status and ask for the required decision.
3. Keep GUI types and state out of core/domain public APIs. Keep canonical hardware facts, domain intent, engine execution, and device adaptation in their respective boundaries.
4. Do not add a dependency, non-Rust application layer, unsafe code, or FFI as a convenience. Review evidence, ownership/safety, maintenance, licensing, platform/native surface, and real-time behavior; follow the approval/ADR requirements in `AGENTS.md`.
5. Do not create a competing interpretation of shared semantics, APIs, or formats. Stop when a requested change needs an unapproved contract or architecture decision.

## Workflow

1. Read `AGENTS.md` and `docs/README.md`; identify the task's actual boundary and authoritative documents.
2. Check the current repository, including manifests and existing consumers. Read relevant status labels, the ADR preamble and entry, owner approval evidence, roadmap dependencies, risks, and gates. Use `docs/review/10-specification-change-log.md` to understand dispositions of the historical reviews.
3. Trace dependency direction and all affected contracts, consumers, mocks, fixtures, tests, and documentation. Confirm the change does not move GUI concerns into headless APIs or duplicate a canonical implementation.
4. If the task changes a public contract or architecture, obtain authorization before implementation. Prepare the required ADR/contract change with rationale, alternatives, compatibility/migration consequences, affected owners, and validation; do not silently edit authoritative documents.
5. Review a proposed dependency or unsafe/FFI boundary against measured need, safe Rust alternatives, licensing, platform/transitive native requirements, ownership, unwinding, and real-time implications. Do not select one on behalf of the project.
6. If evidence conflicts or approval is missing, report the exact documents/sections, the blocked decision, and safe work that can proceed independently. Do not invent a local rule to unblock it.

## Common mistakes

- Treating the eight-crate diagram as authorization to create a workspace.
- Treating an ADR marked “Accepted” as formally approved without its status convention and owner record.
- Putting GUI/device state in a headless contract, or domain musical data in the APU layer.
- Duplicating hardware tables, validation semantics, or the canonical compiler in another module.
- Assuming Rust `Send`/`Sync`, a lock-free label, or a dependency's popularity establishes real-time safety.
- Treating FamiStudio's pinned source revision as production approval, or claiming strict export before compiler, parity, provenance, profile, and human license/notice gates pass.

## Validation and reporting

Before completion, verify the dependency direction and public boundaries, list affected consumers/contracts/fixtures, and run only relevant checks available in the repository. State commands and results, tests not run, approval still outstanding, and any conflict or gate that blocks the change. Never claim an unrun check passed.

## Authoritative references

- `AGENTS.md` — permanent project-wide rules and approval discipline.
- `docs/README.md` — vocabulary and contract-change policy.
- `docs/06-system-architecture.md` — proposed components, crate responsibilities, and dependency direction.
- `docs/11-export-specification.md` — driver candidate, source/binary provenance, license/notice, and export requirements.
- `docs/13-development-roadmap.md` — phase dependencies and gates.
- `docs/14-agent-work-breakdown.md` — proposed ownership and integration boundaries.
- `docs/15-risks-and-open-questions.md` — unresolved human decisions and technical questions.
- `docs/16-api-contracts.md` — proposed shared interfaces and their semantics.
- `docs/17-architecture-decision-records.md` — decision status conventions and gates.
- `docs/18-rust-technology-stack.md` — research candidates, not dependency approval.
- `docs/review/10-specification-change-log.md` — applied corrections and remaining gates.
