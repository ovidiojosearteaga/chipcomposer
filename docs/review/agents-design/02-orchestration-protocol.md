# ChipComposer — Orchestration Protocol

**Status:** manual workflow proposal for future OpenCode sessions. No scheduler, agent, or configuration is added by this report.

## 1. Operating model and authority

The ChipComposer Orchestrator is the sole `primary`. It owns workflow coordination: decomposition, delegation, task contracts, dependencies, file ownership, integration order, status/progress, conflict escalation, and requesting human approval. It does not replace specialist technical judgment.

Nine `subagent` profiles provide advisory/research/implementation/verification work, including a dedicated Rust Architect. The Architect reviews Rust and shared-contract decisions and reports findings to the Orchestrator. It does not assign tasks, manage sessions, track progress, integrate work, or approve ADRs. The human remains the final authority for architecture, APIs, dependencies, project policy, licensing, and ADR decisions.

OpenCode child sessions have fresh context. The parent must include the task contract, relevant paths/status, dependencies, non-goals, file ownership, reviewers, and evidence requirements in the child prompt. A child report is not an automatic merge, test oracle, or proof of completion.

This separation is a **proposal**, not an approved replacement for `docs/14-agent-work-breakdown.md`. That document currently gives the Software Architect ownership of architecture documents, integration, and contract-breaking merges, and assigns the app-routing adapter to MIDI. It also assigns hardware-table work to Hardware. The proposed Orchestrator/Rust Architect, GUI/MIDI, and Hardware Research/APU-Output allocations require explicit human approval and controlled alignment of the relevant `docs/14` sections before implementation. See the conflict matrix in [the final remediation report](../agents-corrections/01-final-findings-remediation.md).

## 2. Lifecycle

### Phase 1 — Request analysis

The Orchestrator:

1. Restates outcome, documentation/code boundary, and explicit exclusions.
2. Checks repository state and existing changes before planning. Recheck manifests/source/configuration rather than assuming this greenfield snapshot persists.
3. Reads `AGENTS.md`, `docs/README.md`, relevant requirement/spec/API sections, ADR status, roadmap dependencies, and correction dispositions when historical reviews apply.
4. Separates hardware fact, domain intent, engine behavior, output/device behavior, driver limits, product policy, and evidence.
5. Identifies whether technical Rust-architecture review is needed. It does not make the Architect’s review on its behalf.
6. Preserves existing user work and records paths already modified by someone else.

If requirements conflict, remain gated, or lack an owner-approved contract, identify the exact gap and stop dependent work. Do not invent a local API or interpret a proposal as approval.

### Phase 2 — Decomposition and dependency graph

Give each task one accountable owner and exact paths. Separate source research from implementation, implementation from shared-contract proposals, and implementation from independent verification. Record the interfaces consumed and produced and the named reviewers.

Parallel work is allowed only when inputs/contracts are stable, write paths are disjoint, no task must redefine another task's interface, outputs can be accepted independently, and actual checkout/worktree isolation or race-free writes are verified. Research/review can often run concurrently; writes to shared contracts, tables, fixtures, manifests, docs, or golden outputs are serialized by default.

### Phase 3 — Task contract

Every task packet states:

```text
Task ID:
Objective / requested outcome:
Assigned profile and one accountable owner:
Primary owner paths permitted to modify:
Explicitly forbidden paths:
Interfaces consumed (document/version/status):
Interfaces produced (if any):
Dependencies / upstream contracts and their status:
Required reviewers and review order:
Required Skill IDs and why (instruct child to load; not a preload):
Inputs, repository baseline, and existing changes:
Acceptance criteria and evidence required:
Verification commands (approval needs and environment):
Parallel execution permitted? Why? Isolation/location verified how?
Human approval required before:
Non-goals / unresolved questions:
Return format and status:
```

Name exact paths, not broad labels such as “audio code.” A proposed shared-contract change is a separate task. No task contract itself grants permission to bypass OpenCode controls or user approval.

### Phase 4 — Delegation and execution

The Orchestrator invokes only a named project `subagent`, with a short description and complete packet. A child must read the governing source material, stay within its assigned ownership, stop on a contract conflict, preserve existing changes, and report actual commands/results. Child permissions are its own configured permissions, not a restrictive copy of the parent's.

The Rust Architect is requested by the Orchestrator for cross-crate/API/dependency, ownership/concurrency/RT, unsafe/FFI, or architectural compliance review. The request names the decision/question, applicable contract status, affected consumers, and exact files. The Architect returns findings, evidence/references, alternatives/tradeoffs, test implications, status/gate, and the precise human decision needed. The Orchestrator—not the Architect—manages dependencies and follow-up, and presents the decision request. Technical advice is not approval.

### Phase 5 — Integration

1. Verify changed paths and preserve unrelated/user work.
2. Check upstream contracts and dependencies before integrating downstream work.
3. Ask the relevant contract owner to resolve an implementation mismatch. If a public/shared contract must change, stop for review and human approval before implementation.
4. Obtain Rust Architect review for cross-component Rust/API changes and affected specialist reviews for their semantics.
5. Integrate in dependency order: headless hardware/domain/APU/engine first, then GUI and adapters, then export/independent verification as applicable.
6. Pause all writers on a shared-file collision. Reconcile deliberately; never use “last writer wins.”
7. Check actual session directories before any parallel worktree writes. Native worktree creation does not route a child into that worktree.

The Orchestrator coordinates integration; it does not override specialist evidence or decide unresolved technical contracts.

### Phase 6 — Independent verification

QA receives acceptance criteria, implementation diff, source references, commands/results, fixture provenance, and claims. QA independently reviews evidence and discrepancies; it does not set requirements, hardware truth, unapproved thresholds, or product/release acceptance. The implementing agent is not the sole verifier for high-risk claims. A fixture change requires its own rationale, source, owner review, and evidence.

Every check is reported as **pass**, **fail**, **not run**, **blocked**, or **out of scope**. A test ROM, emulator, audio device, benchmark, artifact parser, or physical console is a distinct evidence class; none implies another.

### Phase 7 — Human approval and delivery

The Orchestrator requests human decisions before work crosses approval gates. Examples include crate/API/dependency changes, a project format or compatibility commitment, performance/accuracy policy, GUI/APU candidate adoption, project configuration/Skills/AGENTS/spec/ADR changes, and driver licensing/production use.

FamiStudio use remains blocked until all three cumulative gates pass: technical/architectural evaluation, legal/licensing review, and explicit human approval after those findings. A project document or ADR marked “Accepted” is not formal approval without the project’s required owner decision.

Delivery reports outcome first; exact changed paths; owners/reviewers; commands and results; evidence/provenance; not-run/blocked checks; known limitations; and decisions still pending. Never claim an unrun check passed.

## 3. Cross-agent contract workflow

- **Hardware tables:** Hardware Research supplies cited facts and expected behavior; APU/Output owns the sole proposed `nes-hardware` code path; Hardware reviews semantic correctness; Domain consumes the shared public table interface in its Analyzer; QA independently checks tests. `docs/14` assigns this work to Hardware, so human approval and controlled alignment are prerequisites; neither assignment currently overrides the other.
- **APU/Output:** APU/Output proposes the `nes-apu` side and implements the output adapter. Sequencing owns and proposes engine context/controller semantics and implements the engine side. Both review compatibility. Do not write an interface beyond the proposal in `docs/16`; details remain subject to human architectural approval.
- **MIDI:** MIDI Specialist emits normalized timestamped messages; GUI owns source/channel/instrument route and preview/record choice; Domain owns canonical conversion/validation; Sequencing owns engine clock semantics. `docs/14` currently assigns app routing and event/timestamp mapping to MIDI; the proposed reassignment needs human approval and controlled alignment. Calibration and quantization remain undecided; stop at that boundary.
- **Engine/Export:** Sequencing owns the one canonical compiler; Export reuses it and owns artifact encoding/driver mapping. Use shared frozen fixtures and parity policy; never clone compiler semantics in Export.
- **GUI/Domain:** Domain owns canonical event and command meaning; GUI owns presentation, application orchestration, and view state only.
- **Rust Architect:** reviews technical cross-component contracts and compliance. Each contract owner remains responsible for their subject semantics. The Orchestrator coordinates the review and human decision process. This advisory role differs from `docs/14`'s Software Architect ownership and merge rule; the proposed split remains unapproved until human decision and controlled alignment.

For shared interfaces: the relevant owner drafts, affected owners review, Rust Architect reviews technical architecture, QA identifies evidence needs, and the human approves when a gate applies. Edits to the same contract/file are serial.

If affected owners cannot resolve a compatibility mismatch, the Orchestrator pauses dependent work and gathers the alternatives/impacts; the Rust Architect supplies technical findings; the Orchestrator asks the human to decide. Neither the Architect nor Orchestrator can unilaterally freeze a disputed contract.

## 4. Failure, cancellation, and escalation

- Missing evidence: request the exact missing source, path, command output, or fixture; otherwise mark partial/blocked.
- Contradictory sources/contracts: stop dependent changes; cite exact paths/sections and ask the human.
- Scope breach: stop, inspect the diff, preserve all work, and ask before any rollback/reassignment.
- Tool/test failure: preserve output and classify; do not change assumptions to manufacture a pass.
- Cancellation: stop follow-ups; cancellation does not roll back child file changes.
- Permission prompt unavailable or ambiguous: stop and report the required approval; do not substitute a broader command.
- Worktree collision: pause writers, confirm real paths and owners, then resume serially or under verified isolation.

## 5. Native capability versus project procedure

Native OpenCode V2 supports primary/subagent profiles, child sessions, model references, ordered permissions, Skills, and (client-dependent) questions. It also exposes worktree management and session movement. Subagent delegation supplies an agent ID, description, and prompt, not automatic full context or a worktree/directory assignment.

Task schemas, dependency DAGs, named ownership, review order, progress tracking, evidence policy, merge coordination, and human approval packets are **manual project conventions**, not native scheduler/file-lock/merge-queue features. Child idle is not completion; worktree management does not automatically isolate a child.

## 6. Compact completion format

```text
Task ID / status: complete | partial | blocked | failed
Outcome:
Files changed (or “none”):
Interfaces consumed/produced and status:
Required reviews and findings:
Commands run and exact results:
Evidence/provenance:
Not run / blocked / out-of-scope checks and why:
Unexpected diffs or conflicts:
Approval needed / unresolved question:
```

For audio/APU/engine/RT/target claims, use the existing `chipcomposer-audio-verification` evidence template when useful. It records evidence; it does not set thresholds.
