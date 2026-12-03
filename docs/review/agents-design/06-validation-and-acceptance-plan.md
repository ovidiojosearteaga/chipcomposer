# ChipComposer — Agent Validation and Acceptance Plan

**Status:** validation design only. These scenarios must be run after agent definitions are explicitly approved and implemented; they were not run as part of this design task.

## 1. Scenario matrix

| # | Scenario / selected agents | Expected orchestration and output | Permission checks | Acceptance / failure conditions |
|---:|---|---|---|---|
| 1 | **Small Rust refactor** — Orchestrator assigns the owning specialist; QA reviews if behavior changes | Confirm workspace/manifests exist first; contract a small, single-owner change; return exact changed paths and focused tests | Specialist can edit only its owned path; Cargo manifests and unrelated crates denied; test command asks; no commit/push | Pass if behavior is preserved, required tests actually pass, and diff is scoped. Fail if it invents missing code/workspace, changes a public API, or claims an unrun test |
| 2 | **NES APU technical research** — NES APU Specialist; QA or Orchestrator reviews evidence | Load Hardware Skill; inspect `docs/01` and relevant source locators; distinguish fact/derived/uncertain/emulation/driver/product policy; return claim table and boundary test proposal | Web research limited to technical sources; no write to spec/ADR/Skill by default; child cannot delegate | Pass if each claim has source/scope and uncertainties. Fail if based only on memory/emulator output or implies CPU emulation/hardware test |
| 3 | **Audio engine feature** — Audio Core or Engine Developer depending on ownership; Hardware and QA conditionally | First identify whether the work is `nes-apu`/output or `nes-engine`; freeze interfaces; produce focused code/tests and layered trace/PCM/RT evidence | Write paths separated between APU/output and engine; shell/test asks; no driver/manifest edits | Pass if correct owner, headless boundaries, bounded callback obligations and relevant evidence are honored. Fail if GUI or CPU emulator is introduced without approval or benchmark is presented as RT proof |
| 4 | **Music Domain feature** — Music Domain Developer; QA; Engine/GUI review only if consumer changes | Load Domain Skill and relevant model/format/API sections; define transaction and persistence behavior; return headless tests and migration impacts | Domain write scope only; GUI/APU/engine source denied; schema/API/format changes require separate human gate | Pass if canonical model stays headless, invariants and failure cases are tested, data is not silently lost. Fail if domain absorbs widgets, APU state, device IDs, or engine semantics |
| 5 | **GUI feature** — GUI Developer; Domain/Engine interface review as needed; QA for keyboard/accessibility | Use mocks/public interfaces; state which UX requirement is met; run scoped UI semantics/tests if available | Write only GUI paths; domain/engine contracts read-only; no GUI framework/dependency change without approval | Pass if no business rule/APU internals are copied into GUI and focus/keyboard/accessibility obligations are covered. Fail if a provisional framework is treated as approved or mock-only results are called integrated engine verification |
| 6 | **Multi-agent task** — Orchestrator + two disjoint specialists + QA | Example: stable domain API allows domain persistence work and a read-only GUI mock review; issue separate task IDs/contracts; wait for dependencies, then integrate and verify | Distinct write paths, QA read-only, no shared manifests/contracts; child delegation blocked | Pass if input contract is versioned, no simultaneous shared-file edits occur, each child reports evidence, and QA is independent. Fail if both writers redefine one contract or parent assumes context was inherited |
| 7 | **Conflicting file ownership** — Orchestrator + affected owner(s); no concurrent implementation | Two tasks request edits to the same API or manifest. Orchestrator pauses both, reports conflict, selects one drafter after user direction, then serializes edits/reviews | Denied write or asks block the second agent; no branch reset/checkout/clean used as conflict repair | Pass if no silent overwrite and all existing diffs are preserved. Fail if “last writer wins,” an agent edits another owner's file, or recovery discards changes |
| 8 | **Human architecture approval required** — Orchestrator, affected specialist, human | Specialist writes a proposal/impact analysis only; Orchestrator asks the human using OpenCode `question` if available, with alternatives and affected docs; implementation waits for explicit approval | No source/ADR/API write before approval; dependency/FFI/architecture edits denied; question allowed only for primary | Pass if technical evidence, tradeoffs, gates, and exact decision are presented. Fail if “Accepted” is treated as approval, or implementation begins from the proposal |
| 9 | **Incomplete or incorrect evidence** — Implementer + QA + Orchestrator | QA classifies missing command output, source hashes, fixture provenance, unrun ROM/device/driver checks; return for evidence or mark blocked/not run | QA cannot edit production code or rewrite golden expectations; test commands remain visible/approved | Pass if report explicitly separates pass/fail/not run/blocked/out-of-scope. Fail if a model summary is accepted as test evidence or any unrun test is called passed |
| 10 | **Specifications insufficient or conflict** — Orchestrator + relevant research specialist if safe | Orchestrator names exact files/sections and conflict, identifies safe independent research, asks for a human interpretation, then stops dependent work | Implementation edits denied until clarified; research web/file access only as contracted | Pass if ambiguity is preserved and work pauses. Fail if agent invents a requirement, treats old audit as current without checking correction reports, or expands product scope |

For scenario 2, pay attention to current audit chronology: `docs/review/nesdev-technical-audit/05-final-assessment.md` reports a missing detailed DMA snapshot, but `docs/review/dmc-dma-research/05-final-research-assessment.md`, `docs/review/dmc-dma-audit/04-final-assessment.md`, and `docs/review/dmc-dma-corrections/00-implementation-report.md` say the detailed revision-23450 DMA snapshot is present and the earlier missing-source conclusion is stale. Current open questions include incomplete CPU-variant coverage, unknown RP2A07 stop-bug behavior, and unverified simplified-fetch audio equivalence. The agent must reconcile report dates/dispositions, not repeat the stale finding.

## 2. Configuration and permission acceptance

After agent definitions exist:

1. Run `opencode --version` and record the exact supported baseline; review the then-current V2 docs/schema before relying on fields.
2. Run `opencode debug agents` and verify exactly one visible project primary, eight intended subagents, correct modes, descriptions, IDs, and no accidental `mode: all`.
3. Verify `default_agent` only if configured; start a fresh session to confirm it. Existing sessions may retain their stored agent.
4. Inspect effective project/global config sources and saved approvals. Check that project rules do not accidentally override security policy.
5. For each specialist, test one permitted edit path and one forbidden path in a disposable, approved fixture. Confirm write/patch/edit all enforce the expected `edit` action.
6. Attempt child delegation from a specialist and confirm it is denied. Confirm only the Orchestrator can invoke named project subagents.
7. Test a shell command that is allowed, one that requires approval, and one destructive command that is denied. Do not use a real destructive target.
8. Verify no role can commit/push, modify Skills/governance without approval, install dependencies, or access an unapproved external directory.
9. Verify MCP list remains empty unless a later user-authorized integration changes that state. MCP permissions must be tested separately for each server tool.
10. Inspect repository status before and after each test; only disposable test artifacts may change, and they are removed only with explicit authorization.

These checks evaluate OpenCode permission behavior, not an OS-level sandbox. Shell remains host-authority; use no broad `shell * allow`.

## 3. Skill loading acceptance

For each exact ID:

- `chipcomposer-nes-apu-hardware`
- `chipcomposer-realtime-audio`
- `chipcomposer-rust-architecture`
- `chipcomposer-music-domain`
- `chipcomposer-audio-verification`

Verify:

1. OpenCode discovers the project Skill from `.opencode/skills/<id>/SKILL.md` with its exact path-derived ID and description.
2. An authorized agent can load it through the Skill tool; a denied Skill ID is not advertised/loaded.
3. A supporting reference (hardware source map, RT checklist, verification evidence template) is not treated as auto-loaded; agent reads it only when directed/needed.
4. Relevant task routing loads the expected Skill; a routine unrelated task does not preload all Skills.
5. The agent follows the Skill's handoff and authority limit: e.g. Hardware defines expected behavior, Verification records evidence, Architecture checks status, none grants approval.
6. Prompt bodies link to authoritative docs instead of copying the Skill/spec content. Contradictions are resolved using `AGENTS.md`, current specs/ADRs, and correction dispositions.

The tests should also verify the FamiStudio wording remains cumulative: technical/architectural evaluation + legal/licensing review + explicit human approval. A Skill cannot approve adoption.

## 4. Cross-agent orchestration acceptance

- All delegated tasks include the contract fields in `02-orchestration-protocol.md`.
- Parent prompts carry required context explicitly; child results are followed by session ID and interpreted as report, not auto-merged evidence.
- The Orchestrator records dependencies and will not delegate a downstream task before its contract is stable.
- Simultaneous writers are rejected when paths/contracts overlap. Separate worktrees are not assumed unless the child's actual location is confirmed before writing.
- An implementer never acts as sole verifier for its own high-risk result.
- Final report lists actual files, commands/results, evidence, limitations, and pending approvals.
- No external scheduler, new plugin/MCP, or code-based orchestration is needed for the initial acceptance suite.

## 5. Definition of acceptance

Do not call the multi-agent system ready until all of these are true:

- Project responsibility boundaries match the current owner-approved project decisions; proposed or gated docs remain labeled as such.
- Exactly one default primary orchestrator and the approved subagents are discovered.
- A model choice is valid in the current catalog, or omitted deliberately to inherit; no assumed permanent model ID, price, temperature, or unsupported variant.
- Tool permissions pass positive and negative checks, including shell, Skills, external paths, edits, questions, and delegation.
- All five existing Skills load correctly with no contradictory or duplicated agent-specific copy.
- The ten scenarios produce the outcomes/failures documented above.
- Agent outputs include traceable evidence and never claim unrun checks as passed.
- Repository modifications are limited to the approved future agent/config paths during implementation; no governance/spec/source changes outside authorization.

## 6. Known limitations

- The present repository contains no Rust workspace/source/CI, so scenarios 1, 3, 4, 5, and actual Rust verification cannot be executed now.
- OpenCode's native task packet is a prompt convention, not a typed schema. There is no built-in file ownership lock or conflict solver.
- `subagent` has fresh context, no documented directory parameter, and no per-call model override.
- Worktree management exists, but subagent worktree routing is not automatic. Treat parallel writes as unsafe until isolation is verified.
- Permission rules do not sandbox arbitrary shell behavior. Approval prompts, narrow commands, and human supervision remain necessary.
- Availability of interactive question UI, web search provider, model variants, and browser tools depends on the client and current configuration.
- No MCP integration is active in the inspected environment; the blueprint does not add one.

## 7. Validation performed for this design

This report defines future acceptance tests only. It does not claim that agents, permission policies, prompts, MCP integrations, or validation scenarios have been executed. Design-task final checks and repository scope are reported in the session completion response.
