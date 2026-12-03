# Skills, Models, and Project Consistency

## Five existing Skills

All five expected files are present under `.opencode/skills/`. The corrected matrix and implementation blueprint use their exact path-derived IDs and allocate them selectively; a permission allowlist is not represented as proof that a Skill was loaded.

| Skill ID | Proposal mapping | Assessment |
|---|---|---|
| `chipcomposer-audio-verification` | QA for audio/APU/engine/RT/target claims; implementers and reviewers when evidence work requires it | Correct. It records reproducible evidence, distinguishes traces from PCM, and does not set thresholds or approve hardware/driver claims. |
| `chipcomposer-music-domain` | Music Domain Developer required; Sequencing, GUI, MIDI, Export, or Architect only for domain/API boundaries | Correct. It protects canonical, headless musical truth and does not make GUI/MIDI the domain owner. |
| `chipcomposer-nes-apu-hardware` | Hardware Research required; APU/Output for APU behavior; other roles only for hardware-dependent review | Correct. Research owns source-led expectations and uncertainty; it does not approve implementation or product policy. |
| `chipcomposer-realtime-audio` | APU/Output for callback/output work; Sequencing and MIDI for actual RT boundaries; others conditionally | Correct and appropriately scoped to callback, queues, ownership, and recovery. |
| `chipcomposer-rust-architecture` | Rust Architect required; Orchestrator for status-aware routing; specialists when an API/architecture gate applies | Correct. The dedicated Architect gets the required Skill; the Skill is not treated as approval authority. |

The Orchestrator’s routing use of Rust Architecture does not require loading all Skills. GUI has none by default, and every specialist’s additional Skills are conditional on the touched boundary. Required Skills are to be named in task instructions and loaded on demand; no native preload or task-packet guarantee is claimed. This is context-efficient and faithful to the current Skills.

## Model selection and context discipline

The design uses complexity, risk, context, invocation frequency, and review independence to justify stronger reasoning for Rust architecture, hardware conflicts, RT/cycle-level work, driver ABI/parity, and high-risk verification; bounded deterministic work can use an efficient capable model or inherit the session model. It avoids launching all ten profiles or loading all project documents into every session.

It assigns no model IDs, prices, quotas, context sizes, or availability guarantees. It correctly describes static per-agent selection/inheritance and directs future implementers to check the then-current catalog. Optional model diversity for QA is not treated as an oracle. **No unsupported current availability or price assumption found.**

## Project authority, status, and conflicts

- The corrected reports do not present proposed APIs or architecture as approved. This is consistent with `AGENTS.md`, `docs/06-system-architecture.md`, `docs/16-api-contracts.md`, and the preamble of `docs/17-architecture-decision-records.md`.
- The existing ADR label “Accepted” is not treated as human approval. Provisional APU/GUI/driver choices, workspace ownership, platform/accuracy/performance decisions, MIDI timing, and licensing remain gated.
- The human remains the final authority; neither Architect, Orchestrator, QA, nor a Skill may override project specifications or approval rules.
- The hardware-table conflict with `docs/14` is explicitly disclosed and gated. The separate Architect/integration and MIDI application-routing conflicts with `docs/14` are not explicitly reconciled in the corrected proposal; see `02-architecture-and-ownership-acceptance.md`.
- `AGENTS.md` §L’s first bullet is stale about project-local Skills. The design and correction report record this accurately and leave it unmodified, as required. Its controlled correction remains a separate authorized task.

## Research limitations

The role proposal preserves source-led evidence and uncertainty rather than claiming unresolved hardware research is closed. Current project sources continue to note base-scope limitations, revision-dependent behavior, and open DMA/CPU questions. For example, the DMC research inventory reports that the dedicated CPU-variants article is not present in the local snapshot; the DMA report identifies unknown RP2A07 susceptibility to the stop-timing bugs. The agent proposal does not claim to resolve either question. Such limitations must continue to be carried into task contracts when a work item depends on them.

## Acceptance result

- **Skills mapping: PASS.**
- **Model/context policy: PASS.**
- **Project authority/status discipline: PASS with source-ownership conflicts outstanding.**
- **`AGENTS.md` stale statement: correctly documented, not modified; separate authorization remains necessary.**
