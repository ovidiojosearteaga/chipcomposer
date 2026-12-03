# ChipComposer — Permissions and Parallelism

**Status:** design proposal only. Permissions here are a future least-privilege blueprint, not a change to the installed OpenCode configuration.

## 1. OpenCode permission model and limits

OpenCode V2 uses ordered permission rules with `action`, `resource`, and `effect` (`allow`, `ask`, `deny`). The **last matching rule wins**. Relevant actions include `read`, `edit`, `glob`, `grep`, `shell`, `subagent`, `skill`, `question`, `webfetch`, `websearch`, `external_directory`, and MCP server/tool actions. `edit` permissions govern edit/write/patch tools.

Important limitations for ChipComposer:

- A child does not inherit the parent's effective permissions as a restrictive subset. Give each subagent its own rules.
- File patterns can deny edits outside an agent's owned paths, but task-specific ownership is not dynamically encoded by the task contract.
- `shell` executes with the host user's authority. Command scanning is best-effort; do not treat it as a sandbox or allow broad shell access.
- A shell command can mutate files even when edit/write/patch permissions deny those paths. Keep shell at `ask` by default; avoid blanket shell allows.
- External paths have an `external_directory` check. Ask/deny by default; allow only a reviewed source directory when needed.
- Saved “allow always” patterns persist. Review their scope; do not use them to grant broad future writes.

## 2. Least-privilege matrix

`R` = read; `W` = write only in assigned paths and only under a task contract; `Ask` = request per operation; `D` = deny. A user can still explicitly authorize a task-specific exception.

| Role | Repository reads | Writes | Shell/build/test | Web research | Skills | Delegation / question |
|---|---|---|---|---|---|---|
| Orchestrator | R across relevant project docs/status; avoid secrets | D for implementation paths; `Ask` only for an explicitly authorized integration/document path | Ask; allow a small read-only Git inspection set only if desired | Ask/allow for task-relevant sources | Allow only the five project Skill IDs, loaded selectively | May launch named project subagents; may ask user |
| NES APU Specialist | R for hardware specs, research, relevant code/fixtures | W only `nes-hardware/**` or an assigned trace fixture path; no default edits to specs, ADRs, Skills | Ask; read-only commands only without prompt; test execution asks | Allow/ask NESdev and relevant technical sources; no arbitrary download/execute | Hardware required; verification/architecture conditional | No child delegation; no direct user questions |
| Audio Core Developer | R relevant hardware/API/RT docs, APU/output source/tests | W only `nes-apu/**`, `nes-audio-output/**`, assigned tests | Ask for build/tests/benchmarks; deny package-install and destructive shell patterns | Deny unless research task requires it | RT + hardware where relevant; verification/architecture as needed | No child delegation or direct question |
| Sequencer/Engine Developer | R relevant domain/APU/API/engine contracts | W only `nes-engine/**`, assigned engine tests | Ask for tests/benchmarks; no manifest/dependency update | Deny unless authorized research | Conditional domain, hardware, RT, verification, architecture | No child delegation or direct question |
| Music Domain Developer | R domain/project-format/API/requirements and relevant source | W only `nes-domain/**` and assigned domain tests | Ask for tests; package changes denied absent approval | Deny unless a specific source task | Domain required; architecture/hardware/verification conditional | No child delegation or direct question |
| GUI Developer | R UX/domain/engine public interfaces and GUI source | W only `chipcomposer-gui/**`, assigned UI tests | Ask for tests/build; no native dependency changes without approval | Deny unless task needs UX/library research | None by default; domain/architecture/RT conditional | No child delegation or direct question |
| MIDI Integration Developer | R MIDI/API/domain/RT/engine interface | W only `nes-midi/**` and assigned routing/tests | Ask for tests; no device discovery beyond task consent | Ask/deny by default; research only when requested | RT/domain/architecture/verification conditional | No child delegation or direct question |
| Export/Driver Developer | R export/API/roadmap/ADR/driver research and relevant source | W only `nes-export/**`, assigned export tests/artifacts; `driver/**` only after all relevant gates | Ask; no dependency install, driver build/download, or artifact publication without approval | Ask for target-source/license research | Architecture + verification; domain/hardware conditional | No child delegation or direct question |
| QA & Verification | R full task diff, tests, evidence, relevant docs | D for production source; W only explicit test/fixture/verification paths | Ask for tests/benchmarks/external tools | Ask/allow only if the task explicitly needs external oracle/source research | Verification required for audio claims; subject Skills conditional | No child delegation or direct question |

The precise source patterns must be verified against actual future paths. A missing Cargo workspace means do not pre-authorize `Cargo.toml`, `Cargo.lock`, toolchain, CI, or crate paths as if they were current files.

## 3. Protected operations and project-wide defaults

Recommended policy for future implementation:

- **No commit or push:** deny `git commit*`, `git push*`, and release/tag publication. No agent commits unless the user explicitly authorizes a later task.
- **No destructive Git by default:** deny `git reset*`, `git clean*`, `git checkout*`, and commands that discard/untrack work. Use non-interactive inspection commands; ask the user before recovery actions.
- **No package mutation:** deny/ask for `cargo add`, `cargo update`, `cargo install`, `rustup`, and any package manager. Dependency additions require technical/platform/maintenance and license review plus human approval as project rules require.
- **No broad shell approval:** use `ask` by default. Read-only inspection (`git status`, `git diff`, scoped `git log`) can be explicitly allowed after evaluating the actual command resource. Build/test commands execute code and remain approval-gated unless the owner chooses a narrower trusted policy.
- **No external directory access by default:** deny or ask. Web sources are read-only; downloaded code, binaries, ROMs, and driver artifacts are never executed or integrated without explicit review.
- **No MCP or plugin expansion:** none is configured in the inspected environment. Do not add an MCP server/plugin or grant its tools without explicit user authorization and a need analysis.
- **No governance edits by default:** deny edits to `AGENTS.md`, `.opencode/skills/**`, `docs/**` specifications/ADRs, project OpenCode configuration, and lock/manifests, except a separately authorized task with a named path and review.
- **No agent may change another agent's owned files.** If the boundary is insufficient, stop and obtain reassignment; do not broaden permissions silently.
- **Third-party driver protection:** FamiStudio adoption/integration/redistribution stays blocked until technical/architectural evaluation, legal/licensing review, and explicit human approval all pass. Research does not imply permission to download, build, vendor, or distribute it.

## 4. Representative V2 rule shape

The future profile should use current V2 permissions, not deprecated V1 `permission`, `tools`, or `bash` fields:

```yaml
---
description: Implements only assigned ChipComposer APU/output tasks
mode: subagent
permissions:
  - action: edit
    resource: "*"
    effect: deny
  - action: edit
    resource: "crates/nes-apu/**"
    effect: allow
  - action: edit
    resource: "crates/nes-audio-output/**"
    effect: allow
  - action: subagent
    resource: "*"
    effect: deny
  - action: question
    resource: "*"
    effect: deny
  - action: shell
    resource: "*"
    effect: ask
---

Follow the task contract. Stop when a change requires an unapproved shared API,
dependency, architecture, accuracy profile, or driver decision.
```

This is illustrative, not a ready-to-install agent. Later matching rules override earlier ones; project/global policy and saved approvals also affect effective permissions. Shell-deny rules should be designed carefully because a shell script is not equivalent to a file edit permission check.

## 5. Parallelism policy

### Safe to run concurrently

- Independent read-only research or specification reviews, each with a separate question and output.
- QA review of a stable interface while a developer works in disjoint implementation paths, provided QA is read-only and does not rewrite expected fixtures.
- Domain and APU spike work only after their shared inputs/contracts are approved and their paths are distinct, matching the roadmap's Phase 0/1/2 split.
- GUI mock work against a frozen public/mock interface while headless implementation proceeds elsewhere.
- Independent tests on stable interfaces if test commands do not change tracked shared files.

### Must be serial by default

- Multiple writers to the same file, shared API, hardware table, fixture schema, Cargo manifest/lockfile, ADR, specification, Skill, or root config.
- Any task where implementation meaning depends on an unsettled contract or architecture choice.
- Compiler/domain/driver changes that jointly determine strict semantics or output compatibility.
- Conflict resolution, shared-file integration, or acceptance-threshold decisions.
- Revisions to canonical golden traces/PCM and the code they verify.

### Worktree and shared-checkout limitation

OpenCode has native worktree management and session movement, but the documented `subagent` call itself has no worktree/directory parameter and does not promise automatic isolation. Therefore:

1. **Default:** one writer at a time in the shared project location; other parallel agents are read-only.
2. Parallel writes are permitted only when paths are disjoint, contracts are frozen, path permissions are narrow, and the orchestrator verifies the actual session working directories are isolated or the disjoint writes cannot race.
3. Do not assume merely creating a worktree routes a child into it. If isolation cannot be confirmed before the child acts, serialize the work.
4. Integrate worktree results only after owner review, status/diff inspection, and downstream tests. Never use forced worktree removal to discard agent work without human approval.

External schedulers, custom plugins, and orchestration services are not recommended for v1 of this design.

## 6. Conflict prevention and recovery

- Assign one accountable owner and one write area per task. Shared contracts have one drafter and named reviewers.
- Freeze interfaces and mocks before parallel implementation; require versioned task inputs rather than relying on prompt memory.
- Keep integration checkpoints at each dependency boundary; run headless domain/engine tests before GUI wiring and independent export checks after artifacts exist.
- Before reassignment, inspect the current diff and status. Preserve all user and agent edits; never reset/clean/check out to make the tree look tidy.
- If an agent touches forbidden files, stop its task, record the path and diff, and ask before reverting or moving anything.
- For a test failure, preserve raw output and classify the cause. Do not change reference behavior or expected output simply to clear the failure.

## 7. Git policy

All agents may inspect Git state when allowed. No agent stages, commits, pushes, tags, or changes branches by default. The orchestrator reports an unstaged diff and current status; staging/commit is a separate user-directed action. Before final delivery, compare changed paths with the task contract and distinguish pre-existing changes from task output.
