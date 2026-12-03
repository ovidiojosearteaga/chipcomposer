# ChipComposer — Model Selection and Token Efficiency

**Status:** capability-based model policy proposal. No model IDs, prices, quotas, context sizes, or availability guarantees are selected here.

## 1. OpenCode constraints verified for the design

OpenCode V2 agent definitions support a static per-agent `model` reference, optionally with a catalog-supported variant. A subagent without its own model inherits the parent session model. The documented native subagent invocation supplies agent ID, description, and prompt; it does not provide a per-call model override or task-aware model router. Variants are catalog-specific and must be checked when configuring.

No exact model or price is inferred from this environment. Model choice must be checked in the target project's `/models` or `opencode models` at implementation time. The current OpenCode agent docs do not make legacy `temperature`/`top_p` fields or request overlays a dependable per-agent control; do not use them as a selection strategy.

## 2. Selection principles

Choose by **reasoning complexity, task size, context requirement, technical risk, invocation frequency, and independent-review need**:

- Use a capable, context-suitable model for cross-layer design, ambiguous sources, API/concurrency/RT analysis, target ABI/parity, and independent high-risk review.
- Use a less costly capable coding/reasoning option for bounded local implementation, straightforward UI work, and mechanical tasks when evidence is machine-checkable.
- Match context to the exact relevant specifications and source set. A larger context window is not a reason to send every project document to every agent.
- Let deterministic tests, source provenance, and independent parsers establish evidence; model confidence is not evidence.
- Configure a static per-role model only when recurring workload and evaluation justify its maintenance. Otherwise inherit deliberately from the session model.
- A ten-profile architecture is not a ten-session requirement. Delegate only when expertise, independence, or latency reduction exceeds context-copying and integration costs.

## 3. Role-level rationale (no IDs assigned)

| Profile | Selection rationale |
|---|---|
| **ChipComposer Orchestrator** | Needs reliable planning, status/gate reasoning, concise packets, and conflict escalation. Use stronger reasoning for cross-layer tasks; routine progress summaries do not need the highest tier. It should retain summaries and decision state, not all specialist reasoning. |
| **Rust Architect** | Explicitly merits strong Rust/API/concurrency reasoning for infrequent but high-consequence shared-contract, dependency, ownership, error, and RT architecture review. Invoke only at those boundaries; use an independent technical recommendation and evidence, not an autonomous approval. Routine local edits do not justify it. |
| **Hardware Research Specialist** | Needs accurate source comparison, uncertainty handling, and revision scope. Use stronger reasoning for conflicting/revision-sensitive claims; simple lookups can use a capable lower tier if citations are checked directly. |
| **NES APU/Output Specialist** | Needs coding competence for bounded implementation; stronger reasoning for cycle-level APU, DMC, output-interface, callback ownership, resource retirement, and device recovery. Separate the hardware oracle from the implementer. |
| **Sequencing Specialist** | Needs coding capability for local engine tasks; stronger reasoning for canonical musical semantics, timing/seek, effect execution, shared interface design, and direct/export parity. |
| **Music Domain Developer** | Needs sound invariant/API reasoning for commands and persistence; stronger reasoning for schema, transaction, migration, and unknown-data preservation changes. |
| **GUI Developer** | An efficient coding model is sufficient for isolated views; stronger reasoning is useful for accessibility, keyboard/focus behavior, complex application wiring, and boundary changes. |
| **MIDI Specialist** | Efficient coding capability for adapter lifecycle; stronger reasoning for queue cardinality, timestamp/clock relationships, and recovery. Do not use a model to decide unresolved calibration or quantization policy. |
| **Export/Driver Specialist** | Strong reasoning is warranted for ABI, target data mapping, loss policy, provenance, parity, and licensing-gate analysis. A capable standard coding model can handle bounded approved encoders. |
| **QA & Verification Specialist** | Select for careful specification/evidence review and tool-use reliability. For high-risk independent review, a distinct model may reduce shared assumptions if available, but a different model is not an oracle. Actual test output and provenance remain decisive. |

## 4. Escalation, de-escalation, and independence

Escalate to a stronger reasoning profile and/or the human when contracts conflict, sources disagree, a change crosses a shared API, revision-sensitive hardware or DMC timing is claimed, RT ownership/allocation is unclear, a migration could lose data, or Strict Target/driver parity/license provenance is at stake. If the uncertainty is an owner decision, more model reasoning does not resolve it.

De-escalate for local deterministic work with narrow acceptance criteria. A formatting task, exact documentation edit, or test-command execution usually does not need a separate high-reasoning profile.

OpenCode does not support a per-call model switch for an already launched child in the documented tool. A configured profile's model is static; an omitted child model inherits the parent session model. If a task needs another model, use a separately selected session/profile only through an authorized workflow; do not spawn duplicate “cheap/deep” agents by default. QA model diversity is optional and subordinate to evidence independence.

## 5. Preventing Orchestrator context accumulation

1. Child sessions start with fresh context; provide the exact task contract and relevant files/sections instead of relying on parent history.
2. The Orchestrator keeps a concise task ledger: owner, paths, dependencies, status, review findings, actual evidence, and decision needed.
3. Ask each specialist for the compact completion format in `02-orchestration-protocol.md`. Follow up only for a missing requirement, source locator, path, or command result.
4. Pass findings between specialists as concise, cited outputs; do not copy all transcripts, all Skills, all specs, or every specialist's analysis into one context.
5. Route only the relevant reviewers. For example, a GUI layout task does not need Hardware or Export; a hardware fact lookup does not need every implementation specialist.
6. Keep canonical facts in project specifications and Skill references. Skills and supporting references are loaded on demand, not pasted as duplicate prompt libraries.
7. Use tools for reproducible checks. The Orchestrator reports only observed command output and does not infer a pass from a child summary.

## 6. Configuration-time maintenance

Before adding any static model choice, inspect the current project catalog and provider/tool support; compare on representative tasks by quality, context fit, reliability, and frequency. Record the rationale, not a price claim. Recheck model/variant availability when the configuration is reviewed. Do not store credentials, assume quotas/prices, pin an unavailable variant, or use model settings as an authority gate.
