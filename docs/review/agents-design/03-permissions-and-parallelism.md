# ChipComposer — Permissions and Parallelism

**Status:** corrected policy design only. No project/global OpenCode configuration or agent definition is created or tested here.

## 1. OpenCode v2.4.3 permission evidence

The installed CLI reports `opencode v2.4.3`. On 2026-12-03, the v2.4.3 release-tagged agent/permission schemas and runtime sources were checked alongside the current official OpenCode V2 Permissions, Agents, Tools, and Policies documentation (the live docs are not version-tagged). The local CLI shows built-in profiles only; `debug config` shows a schema-only global config and no project config. No custom profile was installed or behavior-tested, so each future effective profile must still pass acceptance tests in its actual target client.

| Control | What OpenCode enforces | Limitation |
|---|---|---|
| `edit` | Matches target paths for `edit`, `write`, and `patch`; ordered rules, last matching rule wins. | Does not control shell side effects. It is not a filesystem sandbox. |
| `shell` | Matches scanner-produced command text. Command-specific patterns are supported; compound commands may produce multiple checks. Ask/deny/allow can be set per resource. | Runs with host-user filesystem/process/network authority. The scanner and path inference are best-effort; scripts, interpreters, alternate tools, or an approved command can bypass edit-path intentions. |
| `external_directory` | Checks external directories for direct read/edit/write/patch and checks shell working directory and directories inferred by its scanner. | Default is permissive unless overridden. Inference is best-effort and does not sandbox arbitrary shell operations or reliably prevent all external access. |
| `read` | Matches a normalized internal path or canonical external path; external-directory check also applies. | Broad read grants expose all matching files; ask/deny on external directories is needed for paths outside location/worktree. |
| `grep` | Resource is the requested regular expression. | It is **not the `path` argument**; a grep rule cannot enforce a search-path boundary. |
| `glob` | Resource is the requested glob pattern. | It is not a general filesystem sandbox or a verified path-parameter boundary. Do not claim per-directory read isolation through `glob`/`grep` patterns. |
| `subagent` | Resource is the requested child agent ID. The primary can be limited to named profiles; children can deny delegation. | A child uses its own configured rules, not a restrictive subset of the parent's permissions. |
| `skill` | Resource is a Skill ID; allow/ask/deny affects advertisement/loading. | Allowing a Skill does not force the agent to load it. There is no native Skills-preload field. |
| `question` / approval | `question` is a tool; an `ask` permission waits for a client decision. | Interactive UI behavior depends on the client. A permission prompt is not a sandbox and can be approved. |
| Global/agent rules | Global rules and agent-specific rules combine; agent rules apply after global rules. OpenCode's base policy is broadly permissive unless overridden. | A parent cannot restrict a child by prompt or inherited effective permissions. Review all config sources and saved approvals. |

The local built-in profiles include broad permissions; the current global file is schema-only and no project policy narrows them. Therefore no role may rely on current defaults. The default custom-agent permission baseline must be explicitly restricted in a future, reviewed definition.

The installed CLI also documents `--auto` as auto-approving permissions that are not explicitly denied. Do not use `--auto` for a constrained profile task: an `ask` rule is not a meaningful approval checkpoint when the invocation auto-approves it. Explicit denies still need to be reviewed as part of the effective policy.

Code Mode (`execute`) does not turn nested tool calls into an unpermissioned path: current Tools documentation says nested built-in/MCP tools still enforce their own action rules. Denying `execute` removes Code Mode but may expose its tools directly, so deny the underlying `shell`, edit, or MCP actions as well when those actions must be blocked.

### User approval and saved approvals

An `ask` result requires the connected client/user to decide. “Allow once” is temporary; “Allow always” saves a project-scoped approval pattern. Saved approvals and config precedence must be reviewed before use. Current documentation says an explicit configured `deny` is not overridden by a saved approval. If the client cannot present or resolve a prompt, stop and report the blocker.

A command-specific `shell` rule can narrow which commands are offered, and `external_directory` can require/deny access to named external directories. Neither makes shell execution safe by itself. Git commit/push/reset/clean/checkout are shell commands, not a separately enforced Git capability; deny shell or require per-command approval rather than claiming a complete Git sandbox.

### Mandatory deny-first permission gate

Operational write access is **forbidden** until all six stages below are complete for each profile. This is a project acceptance gate, not a native OpenCode workflow or automatic mode transition.

1. **Restricted profile creation.** Create future profiles in a disposable/approved staging setup with direct edit/write/patch denied by default and shell denied by default. If a staging action genuinely requires a write, make that exact action subject to an explicit human approval; do not grant broad write or shell access. Deny or explicitly control any other enabled tool, MCP, or plugin action capable of mutation. Do not use `--auto` to stand in for approval.
2. **Effective permission inspection.** Record the installed OpenCode version and active client; inspect the resolved profile's edit, shell, and other tool permissions; all active configuration and policy sources; rule order and permission inheritance; global/project rules and agent-specific overrides; child-specific permissions; saved approvals; Git-command treatment through shell; external-directory controls; and the actual approval behavior. OpenCode v2.4.3 agent permissions are evaluated for the selected agent: a child does not receive its parent's agent-specific rules as a restrictive subset. Common/global and agent-specific rules combine according to OpenCode's ordered-rule behavior. Distinguish tool enforcement from a prompt and from an operational convention.
3. **Controlled permission tests.** Use only harmless sentinel files and commands in a disposable test project and a separate disposable external directory—not the real repository or user files. Verify intended allowed and denied direct edit/write/patch actions, shell denial/approval, whether shell can write where direct edit is denied, path matching, external-directory checks, and any enabled MCP/plugin/tool permissions. Check harmless `git status` behavior and that write-type Git operations are denied or require approval without executing a mutation; never run destructive Git operations. Exercise the target client's approval prompt with a harmless command and reject/allow only inside the disposable environment. Verify inheritance and agent-specific overrides, including that parent restrictions do not automatically constrain child profiles. Search permissions must be tested/documented as resource checks, not path isolation.
4. **Evidence review.** Produce a validation report for every profile with the tested configuration, OpenCode version/client, effective permissions, test cases and observed results, known limitations, and unresolved security risks. QA & Verification independently reviews the evidence; the Orchestrator tracks each gate; Rust Architect reviews configuration consistency where relevant. These responsibilities do not make QA a product/release approver or the Architect an approver.
5. **Explicit human approval.** Keep operational writes disabled until the human explicitly approves that profile's permission evidence. No report, passing test, Orchestrator status, or OpenCode behavior may automatically transition a profile to operational mode.
6. **Incremental enablement.** Add only the minimum required write capability after approval; keep shell denied unless the approved task demonstrably requires a narrowly reviewed command. Reinspect and revalidate after every material configuration, tool, approval, client, or version change. On any failure or unexpected permission, immediately return the affected profile to the restricted configuration and repeat the gate; do not assume OpenCode performs an automatic rollback.

OpenCode v2.4.3 provides tool permission controls, not an operating-system sandbox. Its shell scanner and inferred-directory checks cannot establish arbitrary process, filesystem, or network isolation. If a task needs hard path isolation, deny shell or use a separately managed OS/container/workspace boundary and verify that boundary independently. Never describe OpenCode permissions alone as filesystem isolation.

## 2. Four distinct safeguard classes

1. **OpenCode-enforced controls:** direct tool permission rules; `edit` target-path restrictions; shell command rules; external-directory checks; child-ID and Skill-ID permissions. These constrain tool calls under the effective config, not OS authority.
2. **User approval:** `ask` for build/test/device/external research or other commands that execute code or have side effects. Approval means the user authorized that operation; it does not prove it cannot affect another path.
3. **Operational conventions:** one owner per task/path; exact task contracts; read-only reviewers; no commits/destructive commands; serialized shared-file writes; diff/status review; preserve user changes. Prompts and project procedure do not technically enforce these.
4. **Residual risk:** a shell command approved or allowed runs as the host user and can use other programs to read/write paths, modify Git state, access network/processes, or perform effects outside `edit` rules. OpenCode permissions alone are not OS-level filesystem/process/network isolation.

If hard per-path isolation is required, do not grant the profile shell access. Use an externally enforced OS/container/workspace boundary, or human-supervised commands. OpenCode's path rules alone are insufficient.

## 3. Proposed per-profile least privilege

All rows are future targets, not tested configurations. The complete permissions of each profile must pass the deny-first gate above after all active policy sources and saved approvals are included. Begin with explicit denial, then add only required direct tool actions and exact approved paths. Do not grant blanket shell access.

| Profile | Direct edits | Shell | External directories | Other controls |
|---|---|---|---|---|
| ChipComposer Orchestrator | Deny by default | Deny by default; no implementation shell | Deny by default | Allow only relevant reads, named nine `subagent` IDs, and `question` if client supports it. |
| Rust Architect | Deny by default; exact authorized proposal path only | Deny by default | Deny by default | Read relevant contracts; no child delegation or direct approval request. |
| Hardware Research Specialist | Deny code/spec edits by default; task evidence path only if separately authorized | Deny for read-only research | Deny local external paths; web source access separately reviewed | Hardware Skill; web access only for evidence task. |
| NES APU/Output Specialist | Allow only assigned `nes-hardware/**`, `nes-apu/**`, `nes-audio-output/**` and explicitly assigned test paths | Ask for each approved build/test/inspection command; no broad allow | Deny unless exact fixture/source directory is approved | No contract/spec/dependency edits without separate authorization. |
| Sequencing Specialist | Allow only assigned `nes-engine/**` and engine tests | Ask for each approved command | Deny unless explicitly needed | No domain/APU/output ownership; no broad manifest write. |
| Music Domain Developer | Allow only assigned `nes-domain/**` and domain tests | Ask for tests/approved commands | Deny unless explicitly needed | No GUI/APU/engine implementation writes. |
| GUI Developer | Allow only assigned `chipcomposer-gui/**` and UI tests | Ask for tests/approved commands | Deny unless explicitly needed | No domain truth or core API writes. |
| MIDI Specialist | Allow only assigned `nes-midi/**` and adapter tests | Ask for tests/approved commands | Deny unless explicit device fixture path is approved | No app routing/UI or domain truth writes. |
| Export/Driver Specialist | Allow only assigned `nes-export/**`; `driver/**` only after required gates | Ask for build/test/target commands | Deny unless exact reviewed source/fixture directory is approved | No dependency install/download/publication or license approval. |
| QA & Verification Specialist | Deny production edits; test/fixture paths only with explicit assignment | Ask for tests/verification commands | Deny unless exact external fixture/tool path is approved | Read implementation diff; no self-approval or golden changes to force pass. |

The `edit` path allowlist protects only edit/write/patch calls. It does not restrict shell. Do not grant shell `allow` based on a claimed file-path boundary. If command-specific shell allowances are later considered, test exact scanner behavior on the installed version and review the command's full effects. For a profile that must not execute shell, use shell `deny`, not edit denial alone.

## 4. Read/search policy limitation

OpenCode's `grep` resource matches a regex, not the path parameter. `glob` permission matches a requested pattern but is not a verified path sandbox. Therefore the design does not claim that search tools are restricted to a particular directory. Either accept and document repository-wide search visibility for that role, deny `grep`/`glob` and use explicitly scoped `read` calls where practical, or use an externally enforced workspace boundary. Do not write path-looking `grep` rules and call them path isolation.

## 5. File ownership and task permissions

An implementation task contract must name: one primary owner; exact writable paths; forbidden paths; consumed/produced interfaces and status; reviewers; dependencies; commands/evidence; permission approvals; and parallelism/isolation decision. Future proposed path owners are in [01-agent-responsibility-matrix.md](01-agent-responsibility-matrix.md). The exact paths do not currently exist as a Cargo workspace and are not pre-authorized now.

- One agent owns each implementation path for a task. Ownership is a human/project convention, not a native OpenCode file lock.
- Shared contracts, hardware tables, manifests/lockfiles, ADRs/specifications, common fixtures and golden traces have one drafter and are modified serially.
- QA is read-only for production behavior and expected hardware results; separately assigned test-only edits do not make QA the sole verifier of those edits.
- No role stages, commits, pushes, resets, cleans, checks out/discards, installs dependencies, or publishes artifacts by default. Shell approval does not mean these actions are intrinsically safe.

## 6. Parallelism and worktrees

### Good candidates for concurrent read-only work

Independent hardware-source research, separate specification reviews, review of a stable interface, and distinct evidence collection can proceed concurrently if each has a separate question/output and no shared edits. Research parallelism is not concurrent implementation.

### Implementation parallelism

Allow concurrent implementation only when contracts and fixtures are frozen, exact write paths are disjoint, tasks are independently acceptable, and actual session locations/isolation are confirmed before any write. Otherwise serialize. Shared-file modifications are always serialized unless isolation and conflict prevention are verified.

### Worktree limitation

OpenCode documents worktree management and session movement, but native `subagent` invocation has no worktree/directory argument and does not automatically attach a child to an isolated worktree. Creating a worktree does not route a child there.

Practical mitigation: use dedicated worktrees managed by the user or an external workflow; start the child in the correct worktree or impose a no-write barrier, move the session only under supervision, and confirm the child’s actual directory before authorizing writes. Session movement while a child may write can race. If location/isolation is not confirmed, allow at most one writer in the shared checkout. Never force-remove worktree changes without explicit approval.

## 7. Conflict prevention and recovery

Pause affected writers on an unexpected shared-path edit. Inspect repository status/diff and preserve all existing work. The path owner and affected contract reviewers reconcile the change; the Orchestrator coordinates but does not make technical decisions. Do not use reset/clean/checkout as conflict repair. Report exact scope breaches and ask before reverting or moving user/agent work.
