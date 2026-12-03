# ChipComposer — Independent Multi-Agent Architecture Audit

**Audit date:** 2026-12-03
**Scope:** the seven reports in `docs/review/agents-design/`, project instructions and Skills, relevant architecture/API/roadmap/ADR documents, related research/audit corrections, and locally verifiable OpenCode V2 behavior.
**Change boundary:** this audit creates only the seven reports in `docs/review/agents-audit/`.

## Verdict: REVISION REQUIRED

The proposal has a strong foundation: the domain, APU, engine, GUI, MIDI, export, and evidence boundaries largely follow the proposed project architecture; Skills are treated as guidance rather than authority; human approval and open technical gates are mostly preserved; and the reports correctly describe native OpenCode delegation as manual coordination rather than a scheduler.

It is **not ready to implement unchanged**. Two corrections are blocking:

1. Restore a dedicated **Rust Architect** advisory role. The proposed Orchestrator is responsible for workflow and coordination, while `docs/14-agent-work-breakdown.md` assigns technical architecture and shared-contract stewardship to a Software Architect. Coordination overlap does not remove the need for Rust architecture expertise. The Architect must recommend and review, not approve.
2. Make permissions in the actual agent definitions match the stated least-privilege policy. The blueprint’s Orchestrator example denies `edit` but does not restrict `shell` or `external_directory`. Current OpenCode defaults are permissive unless overridden, and shell has host-user authority. Therefore that fragment does not enforce its claim that the Orchestrator cannot write files. Also, a `grep` permission is matched against the search expression, not the search path, so it cannot by itself enforce path-limited reads.

The design’s nine proposed profiles are not excessive for the mature product boundary map, and collapsing several of the specialist lanes would create real ownership conflicts. The recommended final architecture is **10 profiles**: one Orchestrator primary, one Rust Architect subagent, and the eight proposed specialist subagents. Use them selectively; do not launch or load every profile for every task. A staged rollout can define only the roles needed for the current phase.

## Findings by severity

| Severity | Finding | Disposition |
|---|---|---|
| **High** | Rust Architect was removed by conflating coordination with technical architecture review. This conflicts with the explicit Software Architect ownership in `docs/14-agent-work-breakdown.md` and leaves the Orchestrator carrying too much cross-layer technical analysis. | Restore an advisory Rust Architect subagent with a bounded remit and explicit human approval boundary. |
| **High** | The example permission profile does not enforce the stated no-write/read-boundary claims: shell and external-directory access are not denied or asked, while installed OpenCode’s default policy is broad allow. `grep` rules cannot be scoped by path. | Correct the blueprint, define effective per-agent/global rules, and test them before implementation use. |
| **Medium** | Specialist boundaries are mostly sound, but ownership is inconsistent or incomplete for hardware-table implementation, the Engine/Output shared API, and MIDI application routing/recording. | Reconcile the responsibility matrix with `docs/06`, `docs/14`, and `docs/16`; name one owner for each handoff. |
| **Medium** | QA’s broad “acceptance reporting” wording risks conflating evidence review with requirements, product acceptance, and human release approval. Its boundaries are described elsewhere but should be consistent throughout. | Define QA as independent evidence/test review; the human or named product owner accepts requirements and release claims. |
| **Low** | `AGENTS.md` §L’s “at last inspection” statement is historically qualified but now stale for Skills and can mislead readers who do not recheck discovery. | Correct only in a separately authorized documentation task; it was not changed in this audit. |
| **Low** | Context passing, task contracts, model routing, and integration are prompt/session conventions, not native OpenCode workflow guarantees. The proposal mostly acknowledges this, but implementation must not describe it as enforced automation. | Keep these constraints visible in agent prompts, acceptance tests, and future documentation. |

## OpenCode evidence summary

Locally verified on the audit date: `opencode --version` reports **v2.4.3**; `opencode debug agents` lists built-in profiles only, with no ChipComposer agents; `.opencode/agents/` and project `opencode.json(c)` files are absent; all five project Skills are present and loadable; `opencode models` returns an environment-specific enabled catalog; and `opencode mcp list` reports no configured servers. `opencode debug config` shows the global schema-only configuration and the project `.opencode` directory, not a project agent/config file.

The official OpenCode V2 agents, tools, Skills, permissions, models, and config documentation was checked. Native agents, subagent sessions, Skills, permission rules, model references, questions (client-dependent), worktree management, and session movement are documented. Child context, write ownership, worktree routing, task graphs, and merges are not automatically provided. See [03](03-orchestration-and-opencode-compatibility.md) for what was and was not verified.

## Readiness

The **responsibility design is a sound starting point**, but the two High findings and the ownership clarifications must be addressed before agent definitions or OpenCode permissions are implemented. This verdict does not approve the proposed Rust workspace, architecture, crate boundaries, technology choices, Skills, APIs, ADRs, or any unresolved product/licensing decision. No application tests were run or claimed.
