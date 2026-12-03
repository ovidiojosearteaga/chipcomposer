# Model Efficiency and Project Consistency

## Model selection and token efficiency

The proposal is appropriately capability-based rather than pinning model IDs, prices, or unsupported variants. OpenCode V2 supports static per-agent models and model variants exposed by the current catalog. A child with no model inherits its parent’s session model. The documented subagent invocation does not choose a different model per call; there is no native task-aware model router. The current model list was checked locally, but it does not establish price, context limits, tool reliability, or future availability.

Recommendations:

1. Do not assign a “strong” model to every specialist by default. Start with intentional inheritance; add static per-agent choices only where task experience justifies the extra model/config maintenance.
2. The Rust Architect and QA roles merit strong reasoning for cross-layer/contract or high-risk review, but should be invoked only for those tasks. Routine code edits, formatting, and evidence capture do not require a separate high-reasoning profile.
3. If independent review uses another model, treat that as a diversity aid, not proof. Test results and reproducible evidence establish claims.
4. Do not rely on `request.body.temperature`, legacy `temperature`/`top_p`, or guessed `#high`/`#low` variants. The current docs explicitly describe request overlays as not sent by the session runner and variants as catalog-specific.
5. Budget for context duplication: child sessions start fresh. Provide task IDs, exact files/sections, scope, upstream contract, write paths, acceptance and evidence—not the full parent conversation or every specification. Use the compact completion format and bounded follow-ups.
6. Delegate only when expertise, independence, or reduced latency outweighs packet preparation, duplicated reads, follow-up, and integration. The existence of ten profiles does not imply ten simultaneous sessions.

Skill loading is efficient for this project: the bodies are loaded on demand, descriptions are available for discovery, and the three supporting references are not automatic. The existing Skills audit estimated approximately 4,576 words in the bodies and found this acceptable under selective loading. Some repeated safety reminders are intentional; no new generic Rust/GUI/MIDI Skill is warranted.

## Project-document consistency

### Rust Architect vs Orchestrator

The design contradicts the role structure in `docs/14-agent-work-breakdown.md`, which assigns a Software Architect workspace/API/ADR/integration ownership. The Orchestrator’s workflow duties are not an equivalent technical responsibility. This is the main architecture inconsistency and is addressed in [02](02-orchestrator-and-rust-architect-review.md).

### Ownership matrix

The new matrix needs three clarifications against `docs/06-system-architecture.md`, `docs/14-agent-work-breakdown.md`, and `docs/16-api-contracts.md`:

- The Hardware Specialist is described as research-only in its role row but owns `nes-hardware` in the path table. Define its approved code ownership for hardware tables/types or assign that implementation separately.
- Audio Core owns `nes-audio-output`, while Engine owns the shared context/controller surface that Output consumes. Define implementation-vs-contract ownership and review direction.
- MIDI owns the backend adapter, but the owner for app routing, mapping, recording, and quantization is not explicit. The MIDI agent must not invent timestamp policy or canonical command semantics.

### Agent Skills and authority

The five existing Skills and current AGENTS instructions agree on Rust-first implementation, headless core/domain boundaries, canonical Engine compiler, source-led hardware facts, RT safeguards, and evidence reporting. They do not authorize agents to change specs/ADRs or approve architecture, licensing, or product policy. The proposed design correctly preserves this, though the Orchestrator/Rust Architect responsibilities should be made explicit.

### `AGENTS.md` §L stale statement

`AGENTS.md` §L currently says: “No project-local Skills or specialized agents were found at last inspection; do not assume one exists.” This is now **stale for Skills**: five project Skills exist under `.opencode/skills/` and load in the current OpenCode session. It remains accurate that no ChipComposer agent definitions were found. Because “at last inspection” makes it a historical statement and the next line says to use a relevant Skill/agent only if present, this is a low-severity maintenance issue, not evidence that the Skills do not exist. Recheck the live tree; correct the line only with separate authorization. It was not edited here.

### Research/audit chronology

The agent design correctly warns against repeating the older “detailed DMA snapshot missing” finding. The current `docs/review/dmc-dma-research/05-final-research-assessment.md`, `docs/review/dmc-dma-audit/04-final-assessment.md`, and `docs/review/dmc-dma-corrections/00-implementation-report.md` establish that the local detailed DMA article is present at revision 23450 and that earlier absence claims are stale. They also preserve open CPU-variant, RP2A07, and simplified-fetch audio-equivalence questions. The design’s warning in `06-validation-and-acceptance-plan.md` is consistent with that corrected chronology.

Historical `docs/review/agents-md-audit/*` reports predate Skills implementation and report no Skills then. Use the current Skills implementation report and live files, not those historical snapshots, for current presence.

## Current implementation state

No `Cargo.toml`, Rust source file, ChipComposer agent definition, or project OpenCode config was found during this audit. This matches the project instructions’ no-workspace/no-source baseline. The project still has proposed/gated architecture docs; an agent-system approval does not approve the workspace, APIs, framework, APU candidate, FamiStudio driver, performance policy, or project license.
