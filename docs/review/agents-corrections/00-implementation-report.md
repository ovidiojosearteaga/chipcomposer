# ChipComposer — Controlled Agent-Architecture Corrections: Implementation Report

**Status:** first-pass documentation-only correction completed; a separate final-findings remediation is recorded in `01-final-findings-remediation.md`. The agent design remains a proposal pending human review. No agent, configuration, Skill, specification, ADR, source code, dependency, or workspace was created or changed.

**Date:** 2026-12-03

**OpenCode inspected:** v2.4.3

## Outcome

The seven original design reports now describe exactly **ten agent profiles**: one ChipComposer Orchestrator primary and nine specialist subagents. The Rust Architect is restored as a dedicated advisory role. Audit findings on ownership and permissions are addressed in the design while unresolved project approvals and source-document conflicts remain explicit.

**Final-audit clarification:** the statement above records the first-pass design correction, not final acceptance or human approval. The final audit found that the Orchestrator/Rust Architect and GUI/MIDI assignments also need explicit reconciliation with `docs/14`, and that permission validation must be a mandatory deny-first gate before any operational write. The follow-up report documents all three ownership conflicts, proposed source-document replacements, six permission stages, and still-pending human decisions. No ownership reassignment has been approved and no permission profile has been tested or enabled.

## Audit findings addressed

- **H-01 — Rust Architect removed:** restored as a dedicated `subagent` for Rust architecture, APIs, dependency direction, ownership/borrowing, concurrency/thread safety, error architecture, architecture compliance, and cross-component review. It reports recommendations to the Orchestrator; it cannot coordinate workflow or approve decisions. Human remains final authority.
- **H-02 — edit denial mistaken for no-write:** the permission report now distinguishes direct edit controls, shell command rules, external-directory checks, user approval, operational convention, and residual host-authority risk. It explicitly states that shell can modify files despite `edit` denial and that OpenCode permissions are not OS isolation.
- **M-01 — ambiguous ownership:** the table/code, Engine/Output, and MIDI routing boundaries are assigned below, with reviewers and dependencies. Current proposed API/status gates are preserved.
- **M-02 — QA sounded like product acceptance:** QA is defined as independent evidence/test review only; it does not define requirements, hardware truth, thresholds, licensing, or product/release acceptance.
- **L-01 — stale `AGENTS.md` Skill statement:** recorded for a separate authorized correction; `AGENTS.md` was not modified.
- **L-02 — manual orchestration described as native:** retained and strengthened the limits on child context, task graph, file ownership, worktree routing, conflict resolution, and merge coordination.

## Final ten-profile architecture

1. ChipComposer Orchestrator — primary workflow owner.
2. Rust Architect — subagent, advisory Rust technical reviewer.
3. Hardware Research Specialist — subagent, behavior/source evidence owner.
4. NES APU/Output Specialist — subagent, proposed compatibility-table/APU/output code owner.
5. Sequencing Specialist — subagent, engine/compiler/timing owner.
6. Music Domain Developer — subagent, canonical domain and event-conversion owner.
7. GUI Developer — subagent, GUI/application routing/configuration owner.
8. MIDI Specialist — subagent, protocol/device/normalized-event owner.
9. Export/Driver Specialist — subagent, export artifact/driver mapping owner.
10. QA & Verification Specialist — subagent, independent evidence review owner.

Profiles are invoked selectively. Exactly ten is the proposed complete architecture, not a requirement for ten active sessions.

## Orchestrator and Rust Architect

The Orchestrator owns decomposition, delegation, task contracts, dependencies, exact file ownership, progress/status, integration planning, conflict escalation, and requests for human approval. It does not replace specialist technical judgment.

The Rust Architect evaluates Rust architecture and shared contracts and provides findings, evidence, alternatives, consumer/test impacts, and the exact decision needed. The Orchestrator requests reviews at cross-crate/API/dependency/ownership/concurrency/RT/unsafe/FFI boundaries, manages the workflow, and presents unresolved issues to the human. The Architect is not an alternate coordinator or approval authority. ADR decisions and architecture approval remain human decisions.

## Resolved ownership boundaries

### Hardware behavior, evidence, table code, and Analyzer

- **Technical behavior/source evidence:** Hardware Research Specialist owns NESdev-backed interpretation, citations, revision/region scope, uncertainties, and expected trace behavior.
- **Compatibility-table implementation:** the corrected design assigns the sole proposed `nes-hardware` implementation path to the NES APU/Output Specialist. It may implement only approved, source-backed values; it does not become the hardware oracle.
- **Review:** Hardware Research reviews semantic correctness; Domain reviews Analyzer consumption; Rust Architect reviews public API/architecture when relevant; QA independently checks tests/evidence.
- **Analyzer interface:** `nes-domain` validation consumes the one canonical hardware table contract through the `nes-hardware` public interface described by the proposed architecture/API docs. The Analyzer must not maintain a duplicate table or bypass that interface. No new API was invented in this correction.
- **Source conflict:** `docs/14-agent-work-breakdown.md` currently assigns `nes-hardware` to the Hardware Specialist. This design deliberately separates evidence ownership from implementation ownership and therefore needs human approval and a controlled alignment of that proposed ownership document before code work. `docs/14` was not changed. The final remediation report also identifies the Architect/integration and MIDI-routing conflicts in `docs/14`; its full reconciliation matrix supplements this first-pass summary without implying approval.

### NES APU, Output, and Sequencing interface

- Sequencing Specialist owns and proposes the engine-side playback context/controller contract and implements its engine side.
- NES APU/Output Specialist owns the APU implementation and output adapter, implementing the adapter side against the published engine contract.
- APU/Output proposes the APU-side operation contract; Sequencing reviews how musical timing consumes it.
- Both implementation owners review compatibility; Rust Architect reviews cross-crate architecture; Hardware Research checks hardware claims; QA verifies traces/RT evidence.
- `docs/16-api-contracts.md` names proposed interfaces such as `EngineContext`, but those are not treated as approved or implemented. Exact interface details remain a future human-approved architecture dependency.

### MIDI layers

- **Protocol/device integration and normalized message interpretation:** MIDI Specialist (`nes-midi`). It timestamps/enqueues bounded messages and does not decide application routes or canonical events.
- **Application-level routing and preview/record selection:** GUI Developer's application controller, using user settings and published APIs.
- **MIDI configuration/presentation:** GUI Developer; application device settings remain separate from canonical project data.
- **Canonical event conversion/validation:** Music Domain Developer converts the result into ordinary validated domain commands/events; GUI and MIDI do not redefine canonical semantics.
- **Playback clock side:** Sequencing Specialist owns the engine-side time/position contract. Timestamp calibration and quantization policy remain unresolved; no profile selects a policy locally.

Other boundaries remain explicit: Engine owns canonical compilation/effect semantics and Export reuses it; Domain owns canonical musical truth and GUI owns presentation; output/device adaptation stays outside APU/Engine semantics; Hardware research does not substitute for implementation or QA.

## Permission behavior verified and limitations

### Local observations

- `opencode --version` returned `opencode v2.4.3`.
- `opencode debug agents` showed built-in profiles only; no ChipComposer agents.
- `opencode debug config` showed the global schema-only config and relevant `.opencode` directories; no project OpenCode config source.
- `.opencode/` contains the five existing Skills and no `.opencode/agents/` directory.
- The global `~/.config/opencode/opencode.jsonc` contains only `$schema`.
- `opencode mcp list` reported no configured MCP servers.

### Documentation-verified controls

Official OpenCode V2 Agents, Permissions, Tools, Skills, Models, Config, and Policies documentation was consulted. It documents ordered permission rules (last matching rule wins), per-agent overrides, edit covering edit/write/patch, shell command-resource rules, external-directory checks, Skill/subagent actions, and client-mediated asks. Child profiles use their own permissions rather than a restrictive subset of the parent's. The default base permission policy is permissive unless overridden. `grep` resources match the requested regex, not the search path. Saved “allow always” approvals are persistent; current docs say explicit configured denies continue to block them.

- The installed v2.4.3 CLI help says `--auto` auto-approves permissions that are not explicitly denied. The design therefore forbids relying on `ask` as a checkpoint when `--auto` is used.
- Current Tools documentation says Code Mode's nested tools still enforce their own permissions; denying `execute` can expose the tools directly, so underlying actions such as `shell` must also be explicitly denied when required.

### Limitations and security distinction

- Denying `edit` does not prevent shell writes. Shell executes with host-user filesystem/process/network authority.
- Shell scanner and inferred-directory checks are best-effort; command-specific rules and external-directory checks are not a reliable per-path sandbox.
- Direct path rules can constrain edit/read actions, but grep cannot be scoped by its `path` parameter, and glob/search patterns are not claimed as filesystem isolation.
- Permission prompts require user/client handling; approval authorizes an operation but is not containment. Saved approvals and effective global/system/project policy must be reviewed.
- Practical mitigations are shell denial for read-only roles, ask-by-default for necessary execution, human-supervised commands, serialized writes, and externally managed dedicated worktrees with actual session directories confirmed before any write. Native worktree/session movement exists, but subagent invocation does not automatically route a child into an isolated worktree.

No custom permission configuration or agent profile was created or tested, as required. Thus permission descriptions above are documentation-verified behavior and constraints, not proof of future effective profile rules.

The official OpenCode documentation used here is the live V2 documentation, not a version-tagged v2.4.3 manual. Local CLI/help/debug verified the installed version and environment; permission semantics are documentation-verified and were not behavior-tested against custom v2.4.3 profiles.

## OpenCode compatibility findings

Verified for the design against installed v2.4.3 local help/debug and official V2 documentation:

- Markdown/JSONC custom profiles and `primary`, `subagent`, `all` modes; intended use is one primary and nine subagents.
- Native child delegation by agent ID, description, and prompt; fresh child context, child session IDs, and parent follow-up.
- Static per-agent model references and child inheritance when omitted; no documented per-call model override.
- Ordered permission rules, agent-specific overrides, command resources for shell, Skill IDs, and client-mediated question/approval behavior.
- Skill discovery under `.opencode/skills/` and on-demand Skill loading; definitions have no native Skills preload field.
- `default_agent` behavior and existing-session selection persistence.
- Native worktree management and session movement, without automatic worktree assignment for a subagent.
- Local environment contains built-ins only, no project config/agents, five project Skills, and no MCP servers.

Not exercised: custom-profile parsing/effective permission outcomes, shell escape tests, path permissions, per-agent Skill filtering, actual child model behavior, question UI, or child movement into a worktree. These remain future acceptance tests after authorization.

## `AGENTS.md` inconsistency — recorded, not changed

`AGENTS.md` §L, **“Skills and Specialized Agents,”** first bullet says: “No project-local Skills or specialized agents were found at last inspection; do not assume one exists.” Five project Skills are present; no project ChipComposer agent definitions were found. Only that outdated first bullet needs a future controlled update after explicit authorization. This report does not silently edit or replace the source finding.

## Changes made to each original design report

- **`00-executive-architecture.md`:** replaced the nine-profile proposal with exactly ten; restored the Rust Architect; summarized the role split, corrected ownership, security limits, compatibility findings, and remaining gates.
- **`01-agent-responsibility-matrix.md`:** defined all ten profiles; added single-path ownership, reviewers, Skill mapping, Hardware/Analyzer, Engine/Output, MIDI, Engine/Export, GUI/Domain, QA, and the `docs/14` ownership discrepancy.
- **`02-orchestration-protocol.md`:** separated workflow coordination from technical architecture review; added an Architect handoff, precise task contract, owner/reviewer integration, and manual OpenCode limitations.
- **`03-permissions-and-parallelism.md`:** corrected the `edit`/shell misconception; documented default/inheritance, command/path/search/approval limits, risk classes, per-profile target controls, serial shared writes, and worktree limitations.
- **`04-model-selection-and-token-efficiency.md`:** added all ten profiles, explicit Rust Architect rationale, catalog-based non-price policy, static/inherited model limits, and Orchestrator context reduction.
- **`05-opencode-implementation-blueprint.md`:** defined exactly ten future profile IDs/modes and current V2-supported mechanisms; removed misleading “read-only” example; documented skills, permissions, context, tools, worktree and local verification boundaries.
- **`06-validation-and-acceptance-plan.md`:** revised future scenarios for ten profiles and all ownership handoffs; added shell/search/path safety testing and explicit not-run status; kept QA distinct from acceptance authority.

## Remaining unresolved decisions and implementation gates

- Human approval of the corrected ten-profile design and any future agent/configuration implementation.
- Reconcile all three proposed ownership changes with `docs/14` before implementation; this report cannot revise that source document.
- Human approval of the proposed workspace/crate boundaries, shared `docs/16` contracts, and any required ADRs before implementation.
- Exact Engine/Output contract and any APU-side API details remain dependencies, not resolved APIs.
- MIDI timestamp calibration and quantization policy remain open under `docs/15`/`docs/16`.
- No model IDs, prices, quotas, project default agent, permission config, or external shell/worktree enforcement are selected.
- Existing product decisions (license, APU/GUI candidates, accuracy, platform/device matrix, performance budgets, driver gates, strict export) remain as documented and require their own owner decisions.
- Update to `AGENTS.md` §L remains a separate authorized documentation task.

## Validation performed

- Read all seven original design reports and all seven audit reports; `AGENTS.md`; all five existing Skill bodies; `docs/README.md`; `docs/06`, `docs/09`, `docs/12`–`docs/18`; and relevant MIDI requirements.
- Checked local OpenCode v2.4.3 CLI version, debug agent list, config-source list, MCP list, global schema-only config, and `.opencode` contents. Consulted official V2 documentation for Agents, Permissions, Tools, Skills, Models, Config, and Policies.
- No agent definitions/configurations were created or tested. No Rust/Cargo tests were run or expected; the inspected repository has no Cargo workspace/source.
- Final change-scope, consistency, whitespace, and newline checks are reported in the session completion response.

## Final-findings follow-up

The subsequent documentation-only pass modifies only the six authorized design reports listed in `01-final-findings-remediation.md` and this implementation report, and creates that one new remediation report. It preserves the ten-profile architecture, leaves the model-selection report (`04`) unchanged in this follow-up, does not modify any previous audit, and does not change `AGENTS.md` or `docs/14`.

The follow-up checked the installed `opencode v2.4.3`, its CLI help and debug output, the v2.4.3 release-tagged source/schema, and current official V2 permissions/agents/tools/configuration documentation. This verifies documented/runtime capabilities only; no custom profile permissions, shell/path restrictions, approval UI, or filesystem isolation were behavior-tested. The new deny-first gate is a documented future acceptance requirement, not a claim that permission tests passed.

## OpenCode documentation references

Checked 2026-12-03: [Agents](https://opencode.ai/docs/agents/), [Permissions](https://opencode.ai/docs/permissions/), [Tools](https://opencode.ai/docs/tools/), [Skills](https://opencode.ai/docs/skills/), [Models](https://opencode.ai/docs/models/), [Config](https://opencode.ai/docs/config/), and [Policies](https://opencode.ai/docs/policies/). Local CLI help was also checked for `--auto`, `debug`, and session commands; worktree management/session movement were checked in the official Tools documentation. Recheck version-specific behavior and schema before future implementation.

## Files changed

**Modified (seven original design reports):**

- `docs/review/agents-design/00-executive-architecture.md`
- `docs/review/agents-design/01-agent-responsibility-matrix.md`
- `docs/review/agents-design/02-orchestration-protocol.md`
- `docs/review/agents-design/03-permissions-and-parallelism.md`
- `docs/review/agents-design/04-model-selection-and-token-efficiency.md`
- `docs/review/agents-design/05-opencode-implementation-blueprint.md`
- `docs/review/agents-design/06-validation-and-acceptance-plan.md`

**Created (one report):**

- `docs/review/agents-corrections/00-implementation-report.md`
