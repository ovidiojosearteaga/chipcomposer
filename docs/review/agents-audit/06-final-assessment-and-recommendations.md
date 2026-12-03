# Final Assessment and Recommendations

## Overall verdict: REVISION REQUIRED

The design’s responsibility decomposition is substantially sound and its OpenCode compatibility claims are mostly accurate. It needs corrections before implementation: restore technical Rust architecture review as a distinct role, make permissions enforce their stated boundaries, and clarify several cross-agent contracts. No agent definitions or OpenCode configuration should be created as a consequence of this audit alone.

## Findings by severity

### High

**H-01 — Rust architecture expertise was removed with the Architect role.**
The Orchestrator is rightly responsible for decomposition, coordination, integration, and human escalation. That does not substitute for Rust-specific technical review. The removal conflicts with `docs/14-agent-work-breakdown.md` and overloads a coordination profile. Restore a Rust Architect subagent with advisory authority only; the human remains final approver.

**H-02 — The blueprint’s example does not enforce its no-write claim.**
The sample denies `edit` but leaves `shell` and `external_directory` unspecified. OpenCode’s current default permissions are broad allow, shell runs with host authority, and file path permissions do not prevent shell side effects. The project’s current config does not fix this. Also, `grep` permission resources match the search expression rather than its path. Correct the effective rules and acceptance checks; do not describe the example as read-only until verified.

### Medium

**M-01 — Several contract ownership handoffs are ambiguous.**
Clarify who implements the `nes-hardware` tables, how the `nes-audio-output` adapter shares Engine-owned APIs, and who owns MIDI application routing/recording/quantization. Make one accountable owner explicit for each shared contract.

**M-02 — QA scope can be read as product acceptance authority.**
Keep QA independent and evidence-focused. QA reports evidence status and discrepancies; it does not define requirements, hardware truth, acceptance thresholds, licensing, or final release/product acceptance.

### Low

**L-01 — `AGENTS.md` §L is stale for Skills.**
The five Skills exist and load; no project agents exist. The “at last inspection” wording is historically qualified, so this is not a false claim about the current agent tree, but it should be updated separately so readers do not miss the Skills.

**L-02 — The protocol is a disciplined manual workflow, not native orchestration.**
Native subagents do not pass full parent context, enforce file ownership, create task DAGs, merge changes, or automatically assign worktrees. The design recognizes this; retain the caveat in implementation-facing descriptions and task protocols.

## Recommended final agent responsibility matrix

The recommended mature system has **10 agent profiles: one primary and nine subagents**. File paths below remain proposals, not authorization to create a Rust workspace.

| Profile / mode | Accountable responsibility | Boundary and approval rule |
|---|---|---|
| **ChipComposer Orchestrator** / `primary` | Intake, task graph, delegation packets, dependency ordering, session follow-up, conflict coordination, integration checklist, human decision requests, final report. | Workflow owner, not unilateral architecture/product/license authority. No implementation writes by default; shell must be separately restricted. |
| **Rust Architect** / `subagent` | Rust architecture and cross-layer review: crate/module/API direction, ownership/borrowing, concurrency/`Send`/`Sync`, dependency/unsafe/FFI implications, architecture and migration analysis. | Advisory; may draft a proposal only when authorized. Never approves an ADR, dependency, contract, license, or architecture. |
| **Hardware Research and Tables** / `subagent` | NESdev-sourced hardware facts, region/revision scope, provenance/uncertainty, approved `nes-hardware` tables/types, hardware expectation proposals. | Implements only approved sourced contracts. Does not own domain/engine semantics, renderer policy, driver rules, or independent final verification. |
| **Audio Core / Output Developer** / `subagent` | `nes-apu` and `nes-audio-output` implementations: APU/render behavior, callback path, device adaptation/recovery, RT resource lifecycle. | Output adapter implements Engine-owned interface; Hardware sets sourced expectation; Engine/Architect review shared contracts; QA reviews evidence. |
| **Sequencer / Engine Developer** / `subagent` | `nes-engine`: canonical compiler, musical timing/effects, transport, seek/snapshots, headless/offline processing. | Owns musical execution, not APU registers or domain schema. Export reuses its compiler; Output consumes its published RT/controller contract. |
| **Music Domain Developer** / `subagent` | `nes-domain`: canonical project entities/events, commands/transactions, validation, project/preset codec and migrations. | Owns stored musical truth, not GUI projection, APU state, effect execution, or native adapter behavior. |
| **GUI Developer** / `subagent` | `chipcomposer-gui`: views/view models, interaction, accessibility, application orchestration against published APIs/mocks. | Does not define canonical rules, hardware facts, or exporter internals. Human/product owner resolves UX/product-policy questions. |
| **MIDI Integration Developer** / `subagent` | `nes-midi` backend, lifecycle, bounded timestamped capture, and adapter tests. | App routing/mapping/recording/quantization and timestamp policy must follow separately approved Domain/Engine/application contracts; no direct callback-to-APU path. |
| **Export / Driver Developer** / `subagent` | `nes-export`, artifact layouts/encoders, driver profile content and ABI mapping, provenance and independent artifact hooks. | Reuses Engine semantics. FamiStudio remains blocked pending technical, legal/licensing, and human approval gates. |
| **QA & Verification** / `subagent` | Independent acceptance-evidence review, reproducibility, test/fixture provenance, discrepancy reporting, and narrowly assigned test harness work. | No production behavior ownership, self-approval, oracle invention, threshold setting, license approval, or release approval. |

This is a role matrix, not a requirement to run all profiles for each task. For the present documentation-only repository state, a phased rollout can initially use Orchestrator, Rust Architect, Hardware Research, and QA; add implementation profiles only after project owners approve the relevant architecture and actual code/contracts exist.

## Required corrections before implementation

1. Revise the executive architecture and responsibility matrix to distinguish Orchestrator workflow ownership from Rust Architect technical review. Update the nine-profile count to ten or document an explicit, human-approved alternative without silently dropping the architect responsibility.
2. Amend the permission blueprint so each profile has an explicit effective shell policy and external-directory policy. Ensure the Orchestrator’s read-only claim cannot be bypassed via shell; account for global policies, ordered rules, saved approvals, and client behavior.
3. Document the grep-path limitation and test the selected policy. Do not claim path-level least privilege where the permission resource is not a path.
4. Reconcile ownership for `nes-hardware` implementation, Engine/Output shared interfaces, and MIDI application routing/timestamp policy. Name an accountable drafter and reviewers for each contract.
5. State consistently that QA verifies evidence but does not define requirements, acceptance thresholds, human approvals, or release acceptance.
6. Retain the fresh-context/manual orchestration caveats. Use a no-write barrier and confirmed session directory before any manually moved child performs isolated worktree edits.
7. Before configuring model IDs or rules, recheck the then-installed OpenCode version, official V2 docs/schema, discovered tools, effective project/global permissions, model availability, and client support for interactive questions.
8. Keep all agent changes separately authorized. Do not infer approval of the proposed eight-crate workspace, APIs, ADRs, dependencies, GUI/APU candidates, FamiStudio, or project licensing.

## Optional improvements that can wait

- Phase the profile files so currently unused MIDI, GUI, or export roles are added when those workstreams begin.
- Add a short ownership/handoff diagram for Engine→Output, Domain/Engine→MIDI routing, and Hardware→APU verification.
- Record model-selection rationale after observing real workload and tool compatibility; do not guess prices or permanently pin an unverified model catalog.
- Periodically refresh the stale “at last inspection” note in `AGENTS.md` through a separate authorized documentation change.
- Consider targeted task templates for hardware claims, RT evidence, domain migrations, and export parity after the first real project tasks show which fields are consistently needed.

## OpenCode capabilities: verified vs unverified

**Locally verified:** installed version v2.4.3; `debug agents` shows built-ins only; current config sources do not include a project agent/config; all five Skills exist and loaded in this session; the model catalog command returns entries; no MCP servers are configured.

**Checked against official V2 documentation:** custom primary/subagent profiles; parent-selected child agents with fresh context and session IDs; permission ordering and child-specific policies; Skill discovery/on-demand loading; static agent model references and inheritance; `default_agent`; worktree and session-movement tools; client-dependent question UI; shell’s host authority.

**Not exercised:** custom profile parsing/effective permissions; actual project delegation; child model behavior; permission negative tests; per-agent Skill filtering; interactive question approvals in a target client; manual child-to-worktree movement/race prevention; simultaneous writers or integration. The audit did not install agents, modify config, or spawn subagents.

## Validation and limitations

All seven source design reports and the relevant project instructions, Skills, architecture/API/roadmap/ADR documents, and audit/research corrections were inspected. No Rust workspace or source was found, so no Cargo, application, or development tests were run. This report does not claim that any proposed agent workflow passed its future acceptance plan.
