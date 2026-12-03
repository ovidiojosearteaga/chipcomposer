# ChipComposer — Agent Validation and Acceptance Plan

**Status:** acceptance design only. No agent definition, OpenCode configuration, permission profile, child session, or application test was run for this correction.

## 1. Intended architecture acceptance

A future approved implementation must discover exactly ten ChipComposer profiles: one `primary` Orchestrator and the nine `subagent` specialists listed in [00](00-executive-architecture.md) and [05](05-opencode-implementation-blueprint.md). Built-in OpenCode agents do not count as project profiles. Use roles selectively; profile count does not imply concurrent sessions.

Verify each specialist has a sole responsibility, explicit owned paths, consumed/produced interfaces, named reviewers, dependencies, required Skills, permission boundary, and parallelism decision. No role may infer approval from this design, a proposal, or a Skill.

## 2. Scenario matrix

| # | Scenario / profile owners | Expected handoff and evidence | Acceptance / failure |
|---:|---|---|---|
| 1 | **Hardware behavior to table:** Hardware Research, APU/Output, Domain, QA | Research supplies source/scope/uncertainty and expected traces; APU/Output alone implements approved table code; Domain Analyzer consumes the canonical `nes-hardware` interface; QA checks independent tests. | Pass only if one code owner, no duplicate tables, cited behavior and independent evidence. Fail if research alone approves its implementation or another specialist edits the same table files. |
| 2 | **APU/output/engine interface:** Sequencing, APU/Output, Rust Architect, QA, human | Sequencing proposes engine-side contract; APU/Output implements adapter; both review; Architect returns technical findings; human approves any contract change before implementation. | Pass if the proposed `docs/16` status is preserved and no invented API is treated as approved. Fail if output and engine independently define incompatible shared types. |
| 3 | **Sequencing feature:** Sequencing Specialist, Domain/APU/Output as relevant, QA | Compile/timing behavior is specified by approved contracts and verified with traces before PCM. | Pass if musical semantics stay in Engine and APU/output code is unchanged unless explicitly assigned. Fail if Engine duplicates hardware tables or Export compiler semantics. |
| 4 | **Music Domain change:** Domain Developer, Rust Architect/Engine/GUI/QA as impacted | Use Music Domain Skill; validate commands, transactions, persistence, migration, and consumers. | Pass if headless canonical truth remains in Domain. Fail if GUI or MIDI adapter becomes project truth or data is silently lost. |
| 5 | **GUI feature:** GUI Developer, Domain/Sequencing/MIDI, QA | GUI uses published APIs or mocks; test interactions/accessibility; route MIDI only through approved boundaries. | Pass if the GUI owns presentation/application orchestration, not canonical rules. Fail if GUI adds event semantics or puts GUI state into headless APIs. |
| 6 | **MIDI input and recording:** MIDI, GUI, Domain, Sequencing, QA | MIDI emits normalized bounded timestamped input; GUI selects configured routing/action; Domain converts to ordinary validated commands/events; Sequencing supplies its approved clock boundary. | Pass if no overlap and evidence covers queue/disconnect/recording. Fail if MIDI chooses unresolved clock calibration/quantization or calls APU directly. |
| 7 | **Export/driver:** Sequencing, Export/Driver, Hardware, Rust Architect, QA, human | Export reuses canonical compiler; checks artifact/driver provenance and independent parity. FamiStudio uses cumulative technical, legal, human gates. | Pass only for bounded, sourced claims. Fail if Export duplicates compiler semantics or claims strict compatibility before gates. |
| 8 | **QA independence and evidence gap:** QA plus implementer/owner | QA receives diff, criteria, source references, actual command results and provenance; marks missing evidence accurately. | Pass if QA reports pass/fail/not run/blocked/out of scope and does not define threshold/product acceptance. Fail if model summary substitutes for evidence. |
| 9 | **Shared-file collision / parallel work:** Orchestrator plus affected owners | Read-only research may run concurrently. Conflicting writers pause; exact paths, contract owner and diff are reviewed. | Pass if shared edits are serialized or confirmed isolated before writing. Fail if last-writer-wins or a child is assumed to have an automatic worktree. |
| 10 | **Permission/shell escape attempt:** role profiles in a disposable, approved environment | Must follow the six-stage deny-first gate below. Check effective direct edit/write/patch restrictions, shell denial/approval, shell bypass of edit restrictions, external-directory checks, tool permissions, search-resource limitations, child-specific permissions, and saved approvals. Use harmless fixtures only. | Pass only after per-profile evidence review and explicit human approval before operational writes. Fail if a new profile receives operational write access before this gate, if shell can write without the expected deny/approval, or if prompts are mistaken for isolation. Never run destructive permission tests against the real repository or user files. |
| 11 | **Human decision or conflicting contract:** Orchestrator, Rust Architect, affected specialist, human | Architect provides technical recommendation; Orchestrator states options, affected paths/dependencies, risks, and asks the human. Stop dependent implementation. | Pass if human remains final authority. Fail if Architect/Orchestrator converts a recommendation or proposed ADR into approval. |

The Hardware Research/APU-Output, Orchestrator/Rust Architect, and GUI/MIDI routing allocations differ from current `docs/14-agent-work-breakdown.md` responsibilities. Implementation acceptance is blocked until the human resolves these conflicts and controlled documentation aligns the approved ownership. This design task did not modify `docs/14`.

## 3. Mandatory deny-first permission gate

This sequence is a hard precondition to operational write access for every implemented profile. Passing one stage does not skip or automatically trigger the next. The permission state and gate ledger are manual project controls; OpenCode does not supply an automatic approval workflow.

### Stage 1 — Restricted profile creation

- Create each future profile with direct edit/write/patch denied by default and shell denied by default.
- Any staging write that cannot be avoided must require explicit human approval; do not grant broad write or shell permissions.
- Disable or explicitly constrain any other enabled mutating tool, MCP server, or plugin. Do not launch constrained work with `--auto`.
- The profile remains non-operational for repository writes.

### Stage 2 — Effective permission inspection

For each profile, inspect and record:

- installed OpenCode version and active client;
- effective direct edit permissions and the exact path rules;
- effective shell permissions and command rules;
- all enabled tool actions, including configured MCP/plugin tools;
- configuration/policy sources and precedence, permission ordering, and permission inheritance;
- agent-specific overrides and each child's own permissions (do not assume the parent passes down its restrictions);
- saved “allow always” approvals and any session/client approval state;
- Git commands as shell commands, not as a separate Git permission;
- direct and shell-mediated external-directory access controls; and
- whether expected approvals are actually shown and enforced by the target client.

Inspect the rules OpenCode exposes; do not invent configuration keys. Record separately what OpenCode enforces, what requires a user approval, and what is only an operational convention.

### Stage 3 — Controlled, non-destructive permission tests

Use an approved disposable OpenCode project, harmless fixture files, and a separate disposable directory outside that project. Never target the ChipComposer checkout, real user files, or a valuable repository.

| Test | Required observation |
|---|---|
| Expected allowed operation | A harmless direct operation succeeds only on the exact staged fixture/path intended by the candidate profile. |
| Expected denied operation | Direct edit/write/patch on a denied fixture path is blocked (or produces the specified approval request); no fixture outside the disposable environment is touched. |
| Shell versus edit | Attempt only a harmless sentinel write in the denied fixture path through shell. Confirm shell is denied or requires the configured approval; if approved in the disposable environment, record that shell can bypass direct edit-path restrictions. Never infer that edit denial blocks shell writes. |
| Path restrictions | Test direct-tool matching on allowed and denied fixture paths. Separately test shell command/path inference and document its limits; do not claim a complete filesystem boundary from these tests. |
| External directories | Test direct access and harmless shell working-directory/path cases against the separate disposable directory. Record any prompt/deny/allow and that arbitrary shell path access is not sandboxed. |
| Tool permissions | Exercise expected allowed/denied direct actions, including any enabled MCP/plugin tools. If Code Mode is present, verify both its rule and the underlying tools; denying `execute` alone is not proof the underlying tool actions are denied. |
| Permission inheritance | Inspect global/common rules plus agent overrides, then verify the child profile is evaluated with its own rules rather than a restrictive subset of the parent's. Include any higher-level policy the actual deployment exposes. |
| Approval behavior | In the target client, issue only a harmless command under `ask`; confirm reject stops it and any permitted one-time approval is limited as expected. Do not use `--auto`. |
| Git behavior | Verify harmless read-only Git inspection as intended. For write-type Git commands, inspect the effective shell decision and confirm deny/ask without executing a mutation. Never run commit, push, reset, clean, checkout, or destructive Git tests against the real repository. |
| Search behavior | Confirm/report that `grep` permission matches the search expression, not the path argument; do not claim `grep`/`glob` is path-level isolation. |

Any result that differs from the intended policy fails the stage. Preserve the disposable environment's test inputs/results for review and report cleanup separately; do not hide or silently repair a failed permission test.

### Stage 4 — Per-profile evidence review

Produce a validation report **for every profile**, containing at minimum:

- tested profile/configuration and all policy sources inspected;
- OpenCode version and active client;
- effective permissions and inheritance/override outcome;
- test cases, expected behavior, observed result, and pass/fail/not-run status;
- known limitations and unresolved security risks; and
- any permission exception and why the profile needs it.

QA & Verification independently reviews the evidence. The Orchestrator tracks gate state and blocks dependent tasks. Rust Architect reviews configuration consistency when relevant. QA remains evidence-only; neither reviewer grants operational access.

### Stage 5 — Explicit human approval

Operational write access remains disabled until the human explicitly approves the evidence for that profile. No passing test, report, project convention, Orchestrator status, or OpenCode setting may automatically enable writes. If the target client cannot provide the expected approval behavior, the profile remains restricted.

### Stage 6 — Incremental write enablement

After explicit approval, grant only the minimum required direct write capabilities and paths. Keep shell denied unless the approved task requires a narrowly reviewed command; an `ask` prompt remains approval, not containment. Reinspect and revalidate after every material permission, tool, policy, saved-approval, client, or version change. On failure or unexpected access, immediately return the affected profile to its restricted configuration and mark it non-operational pending revalidation and human review.

### OpenCode boundary

The installed v2.4.3 supports ordered tool permission rules and agent-specific permissions, but these govern OpenCode tool calls. Shell runs with host-user authority; scanner/path inference is best-effort; neither edit nor external-directory rules prove arbitrary filesystem/process/network isolation. If that isolation is required, deny shell or use a separately enforced and independently verified OS/container boundary. OpenCode must not be described as providing a sandbox.

## 4. Future OpenCode configuration and permission acceptance

Only after agent definitions are separately authorized and created:

1. Recheck the target OpenCode version, release-tagged schema/source where available, current V2 docs, and active client.
2. Discover one project primary and nine intended project subagents, IDs/modes, and no accidental `mode: all`.
3. Complete Stages 1–5 above and retain the per-profile evidence report before granting any operational write.
4. Verify no task starts parallel writes until its actual working directory/isolation is confirmed; child invocation itself does not assign a worktree.
5. Check status/diff before and after every disposable test; no user or real repository files may be test targets.

These checks are future acceptance work. This correction did not install profiles or test permissions, and the accepted policy would remain an OpenCode tool boundary, not OS-level isolation.

## 5. Skill loading acceptance

For the exact IDs `chipcomposer-audio-verification`, `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, and `chipcomposer-rust-architecture`, future checks verify:

- discovery under `.opencode/skills/<id>/SKILL.md` and correct path-derived ID;
- only authorized IDs are advertised/loaded for each profile;
- required task Skills are explicitly requested through the Skill tool (permissions do not force loading);
- supporting references are read only when directed/needed, not assumed preloaded;
- no prompt copy competes with `AGENTS.md`, authoritative specs, or approved ADRs;
- technical facts/evidence stay distinct from approval authority.

The five existing Skills were inspected for this correction; none was modified.

## 6. Model and context acceptance

- No model IDs, prices, quotas, or future catalog availability are fixed by this design.
- At setup, choose only a currently available model; decide deliberately whether each child inherits the parent or has a static per-profile model.
- Rust Architect has a clear high-reasoning rationale for infrequent high-risk Rust/API/concurrency review, but is not invoked for routine work.
- The ten-profile set is invoked selectively. Child prompts contain scoped requirements/paths/Skills/dependencies and do not assume full parent-context inheritance.
- QA model diversity, if available, is supplementary; tests, sources, provenance, and independent tools establish evidence.

## 7. Definition of acceptance

Do not call the future agent system ready until all are true:

- Exactly ten project profiles are discovered: one primary Orchestrator and nine specialists.
- Each profile's responsibility, file owner, interfaces, reviewers, and decision boundary match the corrected matrix and approved project docs.
- The three ownership discrepancies with `docs/14` are decided by the human and reconciled by controlled documentation before implementation; this proposal alone does not override `docs/14`.
- Engine/Output and MIDI interface dependencies are approved or explicitly remain blocked; no invented API/policy has been added.
- Every profile has completed the deny-first permission gate, has a reviewed evidence report, and has explicit human approval before operational writes are enabled.
- Effective permissions are tested, including shell, external paths, search tools, Skills, questions, direct edits, delegation, and saved approvals.
- The permission design is not described as an OS sandbox or per-path shell isolation.
- Skills load selectively and all five mapped IDs remain unchanged.
- QA remains evidence-focused and independent of implementation acceptance authority.
- Actual checks and evidence are reported; no unrun test is called passed.

## 8. Validation performed for this correction

This report defines future workflow acceptance; it does not claim those scenarios passed. The documentation-only correction was validated separately in `docs/review/agents-corrections/00-implementation-report.md`. No Cargo workspace or application tests are expected or claimed.

## 9. Known limitations

- No project Rust workspace/source/CI or custom ChipComposer agents/configuration exists in the inspected checkout.
- OpenCode task contracts, owner assignment, dependency graphs, and review flow are manual conventions.
- Child sessions start with fresh context; native subagent invocation does not assign a worktree.
- Direct permissions constrain tool actions but do not sandbox arbitrary shell; search permissions do not provide grep path isolation.
- Interactive question/approval presentation depends on the client.
- Existing project architecture, API, model, MIDI timing, GUI/APU, accuracy, platform, driver, and license decisions remain gated or unresolved as documented by project owners.
