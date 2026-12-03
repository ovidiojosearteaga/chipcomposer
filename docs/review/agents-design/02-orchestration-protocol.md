# ChipComposer — Orchestration Protocol

**Status:** design proposal only. This protocol describes future use of native OpenCode sessions and tools; no orchestration code or configuration is added.

## 1. Operating model

The ChipComposer Orchestrator is the sole `primary` coordinator. It may launch only named specialist `subagent` profiles with the native `subagent` tool. All agents run under project-wide `AGENTS.md`, obey the current status of specifications/ADRs, and stop at unresolved contracts. The default OpenCode nesting depth is one; specialist permissions should also deny `subagent`, preventing recursion even if the global depth is later increased.

OpenCode child sessions have fresh context. The parent must include the task contract, relevant paths/status, non-goals, file ownership, and evidence requirements in the delegation prompt. A child report arrives when it becomes idle; the parent may continue it by session ID. Do not assume it has read the complete parent conversation or can see a task board.

## 2. Lifecycle

### Phase 1 — Request analysis

The Orchestrator:

1. Restates the requested outcome and any explicit scope restrictions.
2. Classifies it as research, design, implementation, documentation, testing, or mixed.
3. Checks repository state first. In the current checkout there is no Cargo workspace/source/CI; that state must be rechecked before future code work.
4. Reads `AGENTS.md`, `docs/README.md`, relevant requirement/spec/API sections, ADR status, roadmap dependencies, and `docs/review/10-specification-change-log.md` where historical reviews are relevant.
5. Distinguishes product policy, hardware fact, rendering policy, driver contract, and evidence. It does not treat “Accepted” in the proposed ADR compilation as owner approval.
6. Checks for user changes, uncommitted changes, existing owners, and protected paths before planning edits.

If requirements are insufficient, conflicting, rejected, or gated, it produces a precise gap/decision request and stops dependent implementation. Safe independent research may proceed only if the user asked for it and it cannot imply the missing decision.

### Phase 2 — Decomposition and dependency graph

Split work into tasks with one accountable owner each. Separate independent research from code, and separate API proposal from API implementation. Add dependencies (for example: approved domain/engine contracts before GUI real integration; trace format before APU and QA fixtures; export parity only after canonical compiler and target gates).

Parallelize only where:

- inputs/contracts are frozen;
- ownership paths do not overlap;
- no task needs to change another task's expected interface;
- the tasks can be independently accepted; and
- the same mutable checkout cannot produce a write collision.

Default to serial work for public APIs, manifests/dependencies, architecture documents, shared fixtures, the canonical compiler, driver profile content, or any task with unresolved meaning.

### Phase 3 — Task contracts

Every delegated packet uses this complete template:

```text
Task ID:
Objective / requested outcome:
Assigned agent:
Required Skills (exact IDs) and reason:
Relevant specifications / ADRs / status / sections:
Input artifacts and repository baseline:
Dependencies / upstream contracts:
Permitted write paths:
Explicitly forbidden paths:
Read-only research paths or external sources:
Expected outputs:
Acceptance criteria:
Verification commands/evidence:
Human approval required before:
Non-goals / unresolved questions:
Return format and status:
```

Contracts name exact paths where possible, not vague “audio code” or “the API.” A proposed contract change is a separate task and is not included in an implementation task unless the human explicitly authorizes it.

### Phase 4 — Delegated execution

The Orchestrator calls the native `subagent` tool with the chosen agent ID, short description, and complete packet. It should not send a vague “implement X” prompt. Child agents:

- acknowledge objective, paths, and exclusions before making a consequential change;
- read their required source specifications and relevant Skill(s);
- modify only permitted owned paths;
- stop on unexpected shared-contract or architecture changes;
- do not ask the user to approve decisions directly; report a blocker to the Orchestrator;
- do not commit, push, reset, clean, or discard work;
- return actual evidence and changed paths, not a claim of success without commands/results.

The Orchestrator checks each child report against its packet. “Idle” is not equivalent to “complete.” A partial or interrupted task is reported as partial/blocked and is not merged into the accepted result without review.

### Phase 5 — Integration

The Orchestrator owns the integration plan and acceptance coordination, not independent technical authority:

1. Confirm each output stays within owned files and does not overwrite pre-existing user work.
2. Integrate only after its upstream dependencies and task contract are met.
3. Have the relevant owner resolve implementation/API mismatch. If it changes a public contract, stop and request the required review/approval; do not invent a compatibility shim to bypass it.
4. Re-run affected downstream checks in dependency order: headless domain/APU/engine, then GUI and adapters, then export/independent verification as applicable.
5. Record shared-file conflicts and resolve them sequentially with the current owner. Never accept “last writer wins.”
6. Verify repository diff/status and preserve changes outside the task.

The project roadmap's integration rule applies: shared contracts and fixtures are merged before parallel feature work; headless integration precedes GUI integration.

### Phase 6 — Independent verification

The implementing agent is not the sole verifier:

- QA & Verification receives the agreed acceptance criteria, implementation diff, source references, commands/results, and any claimed exception.
- QA independently reviews expected behavior and evidence. For hardware expectations it loads the Hardware Skill; for RT it loads the RT Skill; for audio/export claims it uses the Verification Skill.
- QA cannot silently edit expected results to make the implementation pass. Any fixture revision records rationale, provenance, and approval.
- The Orchestrator runs or confirms only the checks actually available and reports each as **pass**, **fail**, **not run**, **blocked**, or **out of scope**.
- Tests, ROMs, emulator/player comparisons, device runs, benchmarks, and physical hardware checks are different evidence classes. One does not imply another.

### Phase 7 — Human approval and delivery

The Orchestrator asks for a decision before any task proceeds across an approval gate. Required human approval includes:

| Change / claim | Human checkpoint |
|---|---|
| Architecture, crate boundaries, public APIs, shared event/diagnostic contracts, or ADR status | Approve the proposed contract/ADR before implementation |
| Product scope, hardware/driver compatibility profile, accuracy exceptions, or Strict Target guarantee | Approve the scope and evidence needed |
| Project format, migration/compatibility, or released data semantics | Approve the migration/compatibility plan |
| Significant dependency, APU/audio engine, GUI framework, native/FFI, toolchain, or licensing choice | Review technical, maintenance/platform, and license findings; approve before adoption |
| FamiStudio adoption, production integration, or redistribution | All three cumulative gates: technical/architectural evaluation; legal/licensing review; explicit human approval after reviewing both |
| Changes to `AGENTS.md`, Skills, specifications, ADRs, or OpenCode configuration | Explicitly authorize the governance/configuration change |
| Commit/push, destructive Git action, data deletion, or irreversible external effect | Explicit authorization for that exact action |
| Accuracy/performance/release claim | Approve only the bounded claim and evidence policy; hardware/device execution is not assumed |

Final report: outcome first; files actually changed; task IDs/owners; tests and exact commands with results; evidence/provenance; tests not run and reasons; known limitations; decisions still pending. Never say a test passed unless it was executed and passed.

## 3. Failure, cancellation, and reassignment

- **Incomplete report/evidence:** return the task to the same agent with a precise missing item or classify blocked; do not infer success.
- **Contradictory sources/contracts:** stop affected implementation; identify exact files/sections and ask the human. Do not choose an interpretation silently.
- **Agent scope breach:** stop that task, inspect the diff, preserve unrelated/user changes, and ask before any rollback. Reassign only after ownership and existing edits are understood.
- **Tool/test failure:** report raw outcome and distinguish an implementation defect from unavailable dependency/device/fixture. Do not rerun with changed assumptions to manufacture a pass.
- **Cancellation:** stop issuing follow-ups; inspect any partial diff and preserve it unless the user authorizes cleanup. OpenCode session cancellation does not imply rollback of file changes.
- **Conflicting edits:** pause all writers for affected paths, identify the latest accepted contract and owner, reconcile deliberately, then run downstream tests.
- **Unclear acceptance:** do not ask QA to invent a threshold. Escalate for a product/technical owner decision.

## 4. Delegation and result limits

Native OpenCode capabilities used:

- Custom `primary`/`subagent` Markdown agent profiles.
- Parent-controlled `subagent` invocation with agent ID, description, prompt; returned child session ID for follow-up.
- Skill loading through the `skill` tool.
- Ordered tool permissions and user-facing `question` prompts.

Not native guarantees:

- No automatic full-context inheritance, task-contract schema, ownership lock, merge queue, or correctness oracle.
- No automatic per-child worktree assignment in the documented `subagent` invocation.
- No authority for an agent to make the human's architectural or licensing decision.

The task packet and status convention are project-level protocols, not an OpenCode scheduler or distributed transaction system.

## 5. Compact child completion format

Every specialist returns:

```text
Task ID / status: complete | partial | blocked | failed
Outcome:
Files changed (or “none”):
Contract/requirement references:
Commands run and exact pass/fail result:
Evidence (fixture/source/version/hash/measurement as applicable):
Not run / blocked / out-of-scope checks and why:
Unexpected diffs or conflicts:
Approval needed / unresolved question:
```

For audio verification, also use the existing `chipcomposer-audio-verification` evidence template when the claim requires a reusable record. It does not set thresholds.
