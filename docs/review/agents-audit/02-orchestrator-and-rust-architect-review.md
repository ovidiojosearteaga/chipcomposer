# Orchestrator and Rust Architect Review

## Decision

**Restore a dedicated Rust Architect subagent.** Keep the Orchestrator as the only primary coordinator. The Architect supplies technical analysis and review; the human remains the final authority for architecture, APIs, dependencies, licensing, product scope, and other approval-gated choices.

The proposal’s argument that an Architect would “duplicate the Orchestrator without gaining decision authority” is not persuasive. Decision authority and technical expertise are separate. A Rust Architect need not approve or authoritatively freeze a design to add value: it can expose ownership/lifetime problems, dependency cycles, unsafe/FFI risks, RT boundary defects, API leakage, and implications of shared contracts before an implementation is delegated.

## Separate the functions

| Orchestrator — workflow authority | Rust Architect — technical advisory |
|---|---|
| Restates user scope and restrictions. | Reviews crate/module/API boundaries against approved project rules. |
| Builds task/dependency graph; assigns one accountable owner per task. | Evaluates ownership/borrowing, error types, concurrency and `Send`/`Sync` boundaries, dependency fit, and Rust-specific integration risk. |
| Supplies complete, concise context packets; handles session follow-up. | Reviews proposed shared contracts and identifies affected consumers, tests, and migrations. |
| Tracks file ownership, permissions, progress, conflicts, and integration order. | Gives a reasoned technical assessment and alternatives; flags provisional/gated decisions. |
| Presents unresolved decisions to the human and waits. | Drafts or reviews an ADR/API proposal only when authorized; never marks it approved. |
| Confirms actual checks and reports status. | Advises which technical evidence is needed; does not certify unrun tests or replace QA. |

Both roles may inspect contracts and raise conflicts, but that is not duplicate ownership. The Orchestrator owns the process and response; the Architect owns the quality of Rust-architecture analysis. Relevant domain, hardware, RT, and export specialists remain owners of their subject-specific semantics.

## Reconcile with project documentation

`docs/14-agent-work-breakdown.md` assigns the Software Architect workspace/API/ADR/integration responsibilities and says the architect is the escalation point when an agent needs another owner’s contract. `docs/06-system-architecture.md` and `docs/16-api-contracts.md` make cross-crate direction, shared APIs, RT ownership, and one canonical compiler central risks. `AGENTS.md` requires status-aware ADR/API review and human approval. The proposal’s matrix instead assigns “ADR/API/architecture process” to the Orchestrator and says the relevant contract owner drafts. That is a reasonable workflow revision only if technical architecture review remains assigned; as written, the Rust Architect role is removed rather than cleanly split.

The documents are proposals and do not authorize a new workspace or contract. The Architect should preserve this status distinction and make no decision on behalf of the owner.

## Recommended Rust Architect limits

- **Mode:** `subagent`; no second primary and no autonomous “architect approval” bot.
- **Use for:** crate/dependency/API changes, shared contracts, thread/ownership boundaries, unsafe/FFI proposals, major integration conflicts, or decisions explicitly routed for technical analysis.
- **Do not use for:** routine local edits, ordinary formatting, or decisions that the current contracts already settle.
- **Writes:** read-only by default. If a human authorizes an ADR/API proposal, give it an exact path and explicit task permission; implementation and approval remain separate.
- **Skills:** load `chipcomposer-rust-architecture` for status and change-control method; conditionally load Music Domain, RT Audio, Hardware, or Audio Verification where the technical question crosses those boundaries.
- **Output:** issue, evidence/reference, affected boundary and consumers, alternatives/trade-offs, test implications, status/gate, and exact human decision needed.

This design limits token/context overhead and avoids a competing authority. Do not give the Architect broad write access to every specialist’s code or governance documents.

## Finding on Orchestrator overloading

The Orchestrator already owns triage, packet construction, delegation, failure/cancellation, progress follow-up, file-conflict handling, integration coordination, approval packets, and final reporting. Adding deep Rust API/ownership analysis makes this role both process manager and sole technical architect. That increases context switching and the risk that workflow pressure substitutes for independent technical challenge. Keeping a bounded Architect reviewer reduces that concentration; it does not eliminate the Orchestrator’s need to understand enough architecture to route and integrate work.

## Recommendation

Revise the executive rationale and responsibility matrix to name both roles, their handoff, and their limits. The Architect provides **advice and technical review only**; the Orchestrator packages the decision and obtains human approval. Neither role can formalize approval merely because an ADR or specification uses “Accepted.”
