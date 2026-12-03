# ChipComposer — Final Architecture Findings Remediation

**Status:** documentation-only remediation proposal. The ten-profile architecture is preserved. Ownership reassignment, source-document changes, profile implementation, and operational permission grants remain subject to explicit human approval. This report does not imply that any proposed change has been approved.

**Date:** 2026-12-03
**OpenCode inspected:** v2.4.3

## Outcome

- **H-01:** the three conflicts with `docs/14-agent-work-breakdown.md` are explicitly reconciled below. The proposed allocation and recommended replacement descriptions are documented; none is approved, and `docs/14` remains unchanged.
- **H-02:** a mandatory six-stage deny-first gate is specified in the permissions, implementation, and acceptance reports. Operational writes remain prohibited until per-profile validation evidence is reviewed and explicitly approved by a human.
- **M-01 preservation:** the evidence-only QA role and manual orchestration protocol remain clear and unchanged in substance. No resolved finding was reopened.
- No agent, `.opencode/agents/` directory, OpenCode configuration, permission test, or Rust development test was created or run.

## H-01 — Ownership reconciliation matrix

The current `docs/14` ownership plan remains the project source until its owner explicitly approves a controlled alignment. The proposal does not automatically override it.

| Reconciliation field | Hardware-table implementation | Orchestrator vs Rust Architect | GUI vs MIDI application routing |
|---|---|---|---|
| **Original responsibility in `docs/14`** | §§1–2 assign `nes-hardware` to the NES Hardware Specialist. §3 assigns region/channel/timer/table types to Hardware Specialist. §4 pairs Hardware Specialist with QA for facts, trace schema and test-ROM harness. §8 says hardware constants live in `nes-hardware`. | §1 assigns the Software Architect workspace, `docs/06`, `docs/16`, ADRs, and integration, including dependency direction, public APIs and version/change control. §2 assigns `docs/contracts` to Software Architect. §5 makes Architect the integration participant who approves contracts. §8 says only Architect merges contract-breaking changes. §9 escalates owner conflicts to Architect/QA. | §1 assigns both `nes-midi` and the app-routing adapter to MIDI, including mapping, monitoring, recording and quantization. §3 makes MIDI accountable for MIDI event/timestamp mapping, with GUI/Engine as reviewers or consumers. §§4–5 package device/routing work as a combined GUI/MIDI activity. |
| **Proposed ten-profile responsibility** | Hardware Research Specialist owns source-led technical evidence, citations, revision/region scope, uncertainties and expected traces. NES APU/Output Specialist is the sole proposed implementer of canonical `nes-hardware` tables, using approved evidence and contracts. | Orchestrator owns workflow coordination: decomposition, task contracts, delegation, dependencies, file ownership, integration tracking and human decision requests. Rust Architect owns Rust-architecture analysis and technical review, not task workflow, integration coordination, approval or merge authority. Contract owners draft their subject contracts; the human decides approval-gated changes. | MIDI Specialist owns OS protocol/device integration and conversion to normalized timestamped MIDI events. GUI owns application-level source/channel/instrument routing, settings, and preview-versus-recording selection. Music Domain owns canonical conversion/validation. Sequencing owns the engine clock boundary. |
| **Exact conflict** | The implementation owner changes from Hardware Specialist to NES APU/Output. Hardware evidence ownership remains separate from code ownership. | Workflow/integration coordination moves from Software Architect to Orchestrator; the Architect becomes advisory technical reviewer. Contract drafting becomes subject-owner-led, and `docs/14`'s Architect-only contract-breaking merge rule conflicts with the proposed human-gated integration process. | Application routing and mapping/recording/quantization support move from MIDI to GUI/Domain/Sequencing. MIDI retains wire/device interpretation and normalized event capture, not application routing or canonical musical meaning. |
| **Technical justification for the proposal** | Separating source interpretation from table implementation keeps hardware evidence distinct from the implementation and provides independent semantic, API, consumer-fit and QA review. One canonical table implementation remains in `nes-hardware`, consistent with `AGENTS.md` and `docs/06`; no copied tables are proposed. | Separating workflow from technical analysis avoids making the coordinator the sole Rust-architecture reviewer. Subject contract owners are closest to their semantics; the Architect reviews cross-boundary design; the human retains final authority. This does not grant the Orchestrator or Architect unilateral approval. | Separating the OS adapter from app behavior keeps device callbacks and normalized messages independent of GUI settings and project truth. `docs/06` and `docs/16` place application mapping in application/domain operations; canonical conversion stays in Domain, and timing policy remains an explicit dependency rather than a MIDI-local decision. |
| **Documents requiring alignment** | `docs/14` §§1–4 and §8; design reports `00`, `01`, `02`, `05`, `06`. `docs/06` §2 and `docs/16` §2 describe the canonical hardware boundary and should be checked for consistency, not silently changed. | `docs/14` §§1–3, §§5–6, §§8–9; design reports `00`, `01`, `02`, `05`, `06`. Review `docs/06`, `docs/16`, `docs/17`, and `docs/13` if a future decision changes application contracts or architecture. | `docs/14` §§1–5 and §7; design reports `00`, `01`, `02`, `05`, `06`. Review `docs/06` §§2, 4 and 6; `docs/16` §9; ADR-013 in `docs/17`; `docs/13` Phase 0/5; and `docs/15` R-08 before any timing-policy change. |
| **Human approval required?** | **Yes.** Human approval of the role reassignment and controlled alignment of `docs/14` are required before anyone implements `nes-hardware` tables under this proposal. | **Yes.** Human approval is required for the proposed role split and authority/merge change, followed by controlled alignment of `docs/14`. Any application architecture/API/ADR change remains subject to its separate project gates. | **Yes.** Human approval is required for the ownership reassignment and controlled alignment of `docs/14`. This does not decide timestamp calibration, quantization, or musical policy; those remain open. |
| **Recommended resolution / proposed replacement responsibility** | Replace the Hardware Specialist's code-ownership wording with: “Hardware Research owns source-backed hardware facts, scope and expected traces; it reviews semantic correctness but does not implement the compatibility tables.” Add: “NES APU/Output owns the single `nes-hardware` table implementation path and implements only values backed by reviewed evidence and an approved contract. Domain consumes the shared interface; Rust Architect reviews its boundary; QA independently reviews evidence.” If the human rejects this split, revise the design to retain Hardware as implementer while preserving independent evidence review. | Replace the Software Architect's combined remit with two descriptions: “Orchestrator coordinates task workflow, ownership, integration order and requests human decisions; no unilateral architecture or merge authority.” “Rust Architect provides Rust-architecture and cross-component contract analysis/review; may draft a proposal only when specifically authorized; no workflow, approval or merge authority.” Add: “The named contract owner drafts; affected owners review; Rust Architect reviews technical architecture; the human approves when a gate applies; the assigned owner performs authorized changes and the Orchestrator coordinates integration.” If rejected, revise the proposal to retain the current Architect allocation without merging it into the Orchestrator. | Replace MIDI's application-routing wording with: “MIDI owns `nes-midi` device/protocol lifecycle and normalized timestamped events only.” Add: “GUI owns configured routing and preview/record selection; Domain owns conversion/validation into canonical commands/events; Sequencing owns the engine clock interface. Timestamp calibration and quantization stay unresolved until approved.” If rejected, revise the design to retain MIDI's app-routing assignment without moving canonical semantics out of Domain. |

These are recommended descriptions for a future, human-authorized edit to `docs/14`; they are not adopted text. This remediation does not edit `docs/14`, specifications, APIs, or ADRs. If a selected resolution changes a project architecture/API contract, the applicable approval and ADR gates must be handled separately.

## H-02 — Mandatory deny-first permission gate

The gate applies **before operational write access is granted to any implemented profile**. Gate tracking is a manual project convention. OpenCode does not automatically advance a profile from restricted to operational mode.

1. **Restricted profile creation**
   - Create a new profile with direct edit/write/patch denied by default and shell denied by default.
   - A staging write that cannot be avoided must require explicit human approval; never grant broad write access by default.
   - Deny or explicitly control any other enabled tool, MCP, or plugin that can mutate files or state.
   - Do not use `--auto` where an `ask` approval is intended to gate an action.
   - The profile is not authorized for operational repository writes.

2. **Effective permission inspection**
   - Record the OpenCode version and active client.
   - Inspect the effective direct edit permissions, shell permissions, all tool permissions, and any MCP/plugin tools.
   - Inspect every active configuration/policy source exposed by the deployment, rule order, permission inheritance, agent-specific overrides, and child-specific permissions.
   - Inspect saved approvals, approval behavior, external-directory controls, and Git commands as shell commands (not a separate Git permission).
   - Confirm that a child does not inherit the parent's agent-specific permissions as a restrictive subset.
   - Separate direct enforcement, approval prompts, and operational conventions in the report.

3. **Controlled, non-destructive tests**
   - Use a disposable OpenCode project with harmless sentinel files and a separate disposable external directory. Never use the ChipComposer checkout or real user files as test targets.
   - Test expected allowed and denied direct edit/write/patch operations on exact fixture paths.
   - Test shell denial or approval separately, including a harmless shell attempt to write a denied fixture. This explicitly checks whether shell can bypass direct edit restrictions.
   - Test direct path rules, shell scanner/path inference, external-directory behavior, and the target client's `ask`/reject behavior.
   - Inspect or exercise permission inheritance, agent overrides, and any additional enabled tools. For Code Mode, verify both `execute` and the underlying tools.
   - Check harmless read-only Git inspection. Verify write-type Git requests are denied or require approval without executing a mutation. Do not execute commit, push, reset, clean, checkout, or other destructive Git operations against the real repository.
   - Confirm that `grep` matches the search expression, not its `path`; do not claim that `grep` or `glob` provides path isolation.
   - Expected results that differ from policy are failures, not permission to broaden access. Do not use destructive permission tests.

4. **Per-profile evidence review**
   - Create one report per profile with the tested configuration, OpenCode version and client, effective permissions, test cases and results, known limitations, and unresolved security risks.
   - QA & Verification independently reviews the evidence.
   - The Orchestrator tracks gate state and blocks dependent tasks.
   - Rust Architect reviews configuration consistency where relevant.
   - QA remains evidence-only; neither QA nor Rust Architect grants operational access.

5. **Explicit human approval**
   - Operational writes remain disabled until a human explicitly approves that profile's permission evidence.
   - No test result, report, Orchestrator status, or OpenCode behavior automatically grants approval or enables operational writes.

6. **Incremental enablement**
   - After approval, grant only the minimum required write capabilities and paths.
   - Keep shell denied unless an approved task demonstrates a need for a narrowly reviewed command.
   - Reinspect and revalidate after every material permission, tool, policy, saved-approval, client, or version change.
   - Any unexpected access or failed test immediately returns that profile to restricted mode pending revalidation and human review. OpenCode is not assumed to roll back permissions automatically.

### OpenCode v2.4.3 capability and limitation boundary

Local checks returned `opencode v2.4.3`; `opencode --help` states that `--auto` auto-approves permissions that are not explicitly denied. `opencode debug agents` showed built-in profiles only, and `opencode debug config` showed a global schema-only configuration with no project config. The v2.4.3 release-tagged source/schema confirms agent permission rules, agent-specific permission lists, and permission evaluation; current official V2 documentation describes the detailed `edit`, `shell`, `external_directory`, and search-resource behavior. The official live documentation is not version-tagged.

OpenCode permissions control tool calls; they are not an OS sandbox. `edit` restrictions do not block shell side effects. Shell executes with host-user filesystem/process/network authority, while command scanning and inferred path checks are best-effort. If a required restriction cannot be enforced by OpenCode, keep shell disabled or use a separately managed and independently verified OS/container/workspace boundary. Do not claim filesystem isolation based on OpenCode rules or a limited disposable test.

No custom profile was created, no effective custom permissions were inspected, and no shell/path/approval behavior was tested in this remediation.

## M-01 — Preserve resolved findings

The prior resolution that QA is an independent, evidence-only reviewer remains clear in `01-agent-responsibility-matrix.md` and `02-orchestration-protocol.md`: QA reports evidence and discrepancies and does not define requirements, hardware truth, acceptance thresholds, licensing, or product/release approval.

The manual orchestration protocol also remains clear: task contracts, ownership, dependency graphs, progress, integration, and review flow are project conventions, not native OpenCode scheduling or file-lock guarantees. Children start with fresh context, and native subagent invocation does not assign a worktree. This task only clarified source ownership conflicts and added the permission gate; it did not redesign either resolved finding or modify previous audit reports.

The stale Skills statement in `AGENTS.md` §L remains a separate authorized correction. `AGENTS.md` was not modified.

## Files modified

**Updated existing design reports (six authorized files):**

- `docs/review/agents-design/00-executive-architecture.md`
- `docs/review/agents-design/01-agent-responsibility-matrix.md`
- `docs/review/agents-design/02-orchestration-protocol.md`
- `docs/review/agents-design/03-permissions-and-parallelism.md`
- `docs/review/agents-design/05-opencode-implementation-blueprint.md`
- `docs/review/agents-design/06-validation-and-acceptance-plan.md`

**Updated existing correction report:**

- `docs/review/agents-corrections/00-implementation-report.md`

**Created exactly one new report:**

- `docs/review/agents-corrections/01-final-findings-remediation.md`

The unlisted design report `04-model-selection-and-token-efficiency.md`, all audit reports, `AGENTS.md`, `docs/14-agent-work-breakdown.md`, specifications, ADRs, Skills, configuration, and source code were not changed by this remediation.

## Remaining limitations and human decisions

- Human approval is still required for the ten-profile design and each of the three proposed ownership changes.
- Controlled alignment of the identified `docs/14` sections remains pending; until then the proposed ownership changes are not authority.
- No custom OpenCode profile or effective permission set exists in the inspected checkout. The six permission stages remain future acceptance work.
- No permission test has passed or failed because no permission tests were run. The report does not claim that shell writes, path restrictions, external-directory checks, inheritance, or approval prompts were behavior-tested.
- OpenCode tool rules do not provide OS-level filesystem/process/network isolation. Arbitrary shell effects remain a limitation; hard isolation requires shell denial or a separately enforced and verified environment.
- Other project gates—including architecture/API, MIDI timing/quantization, project license, platform, accuracy, and driver decisions—remain open under their authoritative documents.
- No Rust development tests are expected for this documentation-only task.

## Validation results

- **Authorized scope:** this pass changed the six listed design reports and the existing implementation report, and created this report. The pre-existing modification to design report `04-model-selection-and-token-efficiency.md` was present before this task and was not edited in this pass.
- **New report count:** exactly one new remediation report was created; the corrections directory contains `00-implementation-report.md` and this report.
- **Ten profiles:** checked across all seven design reports; the architecture remains one Orchestrator primary and nine subagents.
- **Previous audits:** SHA-256 checks for all seven `agents-audit` and six `agents-final-audit` reports match the pre-edit values; no previous audit report changed.
- **Whitespace:** `git diff --check` passed. An independent check of all 15 untracked Markdown files found valid UTF-8, final newlines, balanced code fences, and no remaining trailing whitespace, carriage returns, or tabs.
- **Permission behavior:** no custom profile permissions, shell/path restrictions, approval UI, or filesystem isolation were tested. These remain future Stage 3/4 validation work.
- **Rust tests:** not run; this is documentation-only work and no Cargo workspace is present.

These are documentation-scope validation results, not permission behavior tests.

## OpenCode references inspected

- [OpenCode v2.4.3 tagged agent schema](https://github.com/anomalyco/opencode/blob/v2.4.3/packages/schema/src/agent.ts)
- [OpenCode v2.4.3 tagged permission schema](https://github.com/anomalyco/opencode/blob/v2.4.3/packages/schema/src/permission.ts)
- [OpenCode v2.4.3 tagged permission runtime](https://github.com/anomalyco/opencode/blob/v2.4.3/packages/core/src/permission.ts)
- [OpenCode v2.4.3 tagged permission policy](https://github.com/anomalyco/opencode/blob/v2.4.3/packages/core/src/permission/policy.ts)
- [OpenCode v2.4.3 tagged config schema](https://github.com/anomalyco/opencode/blob/v2.4.3/packages/schema/src/config.ts)
- [Official V2 Permissions](https://opencode.ai/docs/permissions/), [Agents](https://opencode.ai/docs/agents/), [Tools](https://opencode.ai/docs/tools/), [Config](https://opencode.ai/docs/config/), and [Policies](https://opencode.ai/docs/policies/) documentation (live pages, not version-tagged).
