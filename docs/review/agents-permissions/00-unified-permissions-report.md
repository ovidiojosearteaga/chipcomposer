# ChipComposer — Unified Agent Permissions Report

**Date:** 2026-12-04
**OpenCode target and validation binary:** `opencode v2.4.3`
**Scope:** project-level OpenCode permission policy, the ten ChipComposer agent
profiles, and this report.

## 1. Outcome

All ten ChipComposer agents now inherit one shared, development-friendly
permission policy. Ordinary repository reads, source and documentation edits,
shell/Cargo commands, Git inspection, test execution, Skill loading, questions,
web research, and specialist delegation no longer require per-operation
approval. Guardrails remain for credentials, paths outside the project,
history/remote/destructive Git operations, bulk deletion or overwrite, and
system-wide installation or configuration changes.

This task is the explicit human direction that supersedes the previous
deny-first permission state recorded in
`docs/review/agents-implementation/00-implementation-report.md`. Historical
reports are not rewritten. Their permission sections describe the prior state;
this report describes the current state.

## 2. Files modified

| Path | Change |
|---|---|
| `opencode.jsonc` | **New.** Project-level shared permission policy for every ChipComposer agent. |
| `.opencode/agents/chipcomposer-orchestrator.md` | Removed the deny-first frontmatter; updated repository-access and audit prose. |
| `.opencode/agents/chipcomposer-rust-architect.md` | Removed the deny-first frontmatter; replaced the read-only prose with advisory-scope guidance. |
| `.opencode/agents/chipcomposer-hardware-research.md` | Removed the deny-first frontmatter; updated research/access prose while retaining evidence boundaries. |
| `.opencode/agents/chipcomposer-apu-output.md` | Removed the deny-first frontmatter; updated APU/output scope prose. |
| `.opencode/agents/chipcomposer-sequencing.md` | Removed the deny-first frontmatter; updated sequencing scope prose. |
| `.opencode/agents/chipcomposer-music-domain.md` | Removed the deny-first frontmatter; updated domain scope prose. |
| `.opencode/agents/chipcomposer-gui.md` | Removed the deny-first frontmatter; updated GUI scope prose. |
| `.opencode/agents/chipcomposer-midi.md` | Removed the deny-first frontmatter; updated MIDI scope prose. |
| `.opencode/agents/chipcomposer-export-driver.md` | Removed the deny-first frontmatter; updated export/driver scope prose. |
| `.opencode/agents/chipcomposer-qa-verification.md` | Replaced the deny-first frontmatter with one narrow `edit: ask` guardrail; rewrote repository access, command execution, independence, and verification-workflow prose. |
| `docs/review/agents-permissions/00-unified-permissions-report.md` | **New.** This report. |

Not modified: Rust source, Cargo manifests or lockfile, architecture documents,
ADRs, Skills, roadmap, CI, project specifications, or historical review reports.
Nothing was staged, committed, or pushed. No API or persistence remediation was
performed.

The global configuration at `~/.config/opencode/opencode.jsonc` was inspected.
It contains only `$schema` and no permission rules, so it was left unchanged.
The shared policy lives in the project configuration so it applies only to this
repository.

## 3. Previous permission restrictions

Before this change, every profile began with an explicit deny-all rule
(`action: "*", resource: "*", effect: deny`) and then allowlisted a small set of
reads and Skills. The effective counts below include OpenCode's built-in base
policy, so they are larger than the source blocks alone.

| Agent | Previous effective rules | Main restrictions |
|---|---:|---|
| Orchestrator | 37 (20 allow, 3 ask, 14 deny) | Read-only access to `AGENTS.md`, `docs/**`, `.opencode/**`, Cargo manifests, and `crates/**`; `glob`, `grep`, `shell`, `edit`, `execute`, `external_directory`, `browser`, `webfetch`, and `websearch` denied; only the nine named specialists and the Rust Architecture Skill allowed; `question` allowed. |
| Rust Architect | 29 (11 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; no source or manifest reads; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| Hardware Research | 28 (9 allow, 4 ask, 15 deny) | Documentation/agent/Skill reads only; only NESdev web fetches allowed with approval; glob, grep, shell, edit, Code Mode, delegation, questions, other web fetches, and external paths denied. |
| APU/Output | 28 (10 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| Sequencing | 29 (11 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| Music Domain | 28 (10 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| GUI | 29 (11 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| MIDI | 28 (10 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| Export/Driver | 28 (10 allow, 3 ask, 15 deny) | Documentation/agent/Skill reads only; glob, grep, shell, edit, Code Mode, delegation, questions, web research, and external paths denied. |
| QA & Verification | 43 (17 allow, 11 ask, 15 deny) | `AGENTS.md`, documentation, agent/Skill, Cargo manifest/lockfile/toolchain/`deny.toml`, and complete `crates/**` reads; `crates/**` globs; an exact shell allowlist; every listed command required approval; edit, Code Mode, delegation, questions, web research, and external paths denied. |

The practical blockers were therefore: source and manifest reads for most
specialists; all shell, Cargo, formatting, linting, and test execution; all
source and test edits; documentation/report edits; specialist delegation;
Skill loading outside each allowlist; questions; web research; and any path
outside the project.

## 4. New permission policy

### 4.1 Shared project policy

`opencode.jsonc` contains one ordered `permissions` array. The first rule is an
intentional broad allow; later rules add guardrails. The last matching rule wins.

| Rule | Effect | Purpose |
|---|---|---|
| `* *` | allow | Ordinary development work proceeds without repeated approval. This covers `read`, `edit` (which also covers `write` and `patch`), `glob`, `grep`, `shell`, `subagent`, `skill`, `question`, `webfetch`, `websearch`, and Code Mode `execute`. |
| `read *.env`, `read *.env.*` | deny | Protect environment files. |
| `read *.env.example` | allow | Keep templates readable. |
| `shell cat/head/tail/less/more/bat/sed/awk/grep/cp/scp/rsync ... .env*` | ask | Gate obvious shell reads or copies of environment files. |
| `external_directory *` | ask | Any path outside the active project requires approval. |
| `shell git commit/push/reset/clean/rebase ...` | ask | History, remote, and destructive Git operations require approval. `-C` forms and `git checkout --`, `git restore`, `git switch --discard-changes`, `git branch -D`, `git tag -d`, `git stash drop/clear`, and `git config --global` are included. |
| `shell rm -rf/-fr/-r/-R/-fR/-Rf/--recursive ...`, `find ... -delete`, `dd`, `truncate`, `shred`, `mv -f` | ask | Destructive bulk deletion or overwrite requires approval. |
| `shell sudo`, `apt`, `apt-get`, `dpkg`, `dnf`, `yum`, `pacman`, `zypper`, `brew`, `snap`, `flatpak`, `systemctl`, `service`, `cargo install`, global `npm`/`pnpm`/`yarn` installs | ask | System-wide installation or configuration changes require approval. |

### 4.2 Agent-specific rules

| Agent | Agent-specific rule | Effect |
|---|---|---|
| Orchestrator | None; inherits the shared policy | Read, write, execute, and delegate without per-operation approval. |
| Rust Architect | None; inherits the shared policy | Inspection/validation and review-note writes allowed; advisory boundaries remain in the prompt. |
| Hardware Research | None; inherits the shared policy | Repository, shell/Cargo, web fetch/search, and note/report writes allowed; evidence boundaries remain in the prompt. |
| APU/Output | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| Sequencing | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| Music Domain | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| GUI | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| MIDI | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| Export/Driver | None; inherits the shared policy | Implementation, tests, and Cargo commands allowed within its assigned scope. |
| QA & Verification | `edit *` | **ask** — independent verification cannot silently modify the code it is certifying. An explicitly assigned remediation task can still edit with approval, but must not self-certify. |

The nine non-QA profiles no longer declare redundant per-agent permission
arrays. Removing their deny blocks is deliberate: a global allow would not
override later agent-level denies, so the old restrictions had to be removed at
the profile level as well as replaced centrally.

### 4.3 Global versus project versus agent rules

- **Global `~/.config/opencode/opencode.jsonc`:** schema only; no permission
  rules. Unchanged.
- **Project `opencode.jsonc`:** one shared policy for every ChipComposer agent.
- **Agent Markdown frontmatter:** only the QA `edit: ask` exception. All other
  agents inherit the project policy unchanged.

### 4.4 Inheritance and ordering

OpenCode combines rules in this order, then uses the last match:

1. Built-in base policy (`* * allow`; `.env` reads ask; `.env.example` allow;
   Skill hash approval; inherited browser denies).
2. Global configuration (no rules here).
3. Project `opencode.jsonc` (the shared policy above).
4. Agent frontmatter (QA's `edit: ask`; no rules for the other nine).
5. Inherited/shipped policy appended after configuration (observed as
   `browser: deny` and `skill browser: deny`).

For an operation that checks several resources, any matching `deny` denies the
operation; otherwise any `ask` asks; otherwise it is allowed. `edit` covers the
`edit`, `write`, and `patch` tools. Code Mode (`execute`) is allowed, and its
nested tool calls are checked against their own permission actions. Shell rules
are matched against scanner-produced command text; they are not a command
sandbox.

## 5. Effective validation results

### 5.1 Configuration and profile parsing

| Check | Method | Result |
|---|---|---|
| Project config is discovered and parsed | `opencode debug config` | **Pass.** The project `opencode.jsonc` is listed with its parsed 64-rule permission array. |
| All ten agent definitions parse | `opencode debug agents` | **Pass.** All ten IDs, `primary`/`subagent` modes, and merged rule arrays were returned; no frontmatter errors. |
| Frontmatter structure | Local audit of all ten files | **Pass.** Each file has two `---` delimiters, a `description`, and a `mode`. Only QA has a `permissions` block. |
| No stale deny-first text | Local search | **Pass.** No `effect: deny`, `restricted profile`, `read-only access`, `remain denied`, or `starts with all` remains in the agent files. |
| Shared policy consistency | Compare merged arrays | **Pass.** Every agent has the same 57-rule shared core (base + project policy) plus two inherited browser denies; QA adds exactly one `edit: ask` rule. |

Effective rule totals:

- Nine non-QA agents: **71 rules** (5 base + 64 project + 2 inherited browser).
- QA: **72 rules** (the same 71 plus `edit: ask`).

### 5.2 Effective rule probes

A local evaluator applied OpenCode's documented whole-value wildcard and
last-match semantics to the merged arrays returned by `opencode debug agents`.
Each agent was checked against 37 probes covering reads, edits, shell, Cargo,
Git, destructive operations, delegation, Skills, questions, web research,
external paths, and environment files.

**Result: 37/37 probes passed for each of the ten agents (370 total checks).**

Key resolutions:

| Capability | Orchestrator | Specialists | QA |
|---|---|---|---|
| Read project files | allow | allow | allow |
| Edit/write/patch project files | allow | allow | **ask** |
| `cargo test`, `fmt`, `clippy`, `tree`, `doc`, `metadata` | allow | allow | allow |
| `git status`, `diff`, `log`, `show`, `branch`, `ls-files`, `check-ignore`, `rev-parse` | allow | allow | allow |
| `git commit`, `push`, `reset`, `clean`, `rebase` | ask | ask | ask |
| `rm -rf`, `sudo`, system package installation | ask | ask | ask |
| Delegate to all nine specialists | allow | allow | allow |
| Load any of the five project Skills | allow | allow | allow |
| `question` | allow | allow | allow |
| `webfetch` / `websearch` | allow | allow | allow |
| Path outside the project | ask | ask | ask |
| Read `.env` / `.env.*` | deny | deny | deny |
| Read `.env.example` | allow | allow | allow |

### 5.3 Runtime probes

These were real CLI sessions, not configuration-only claims:

| Probe | Agent | Commands | Result |
|---|---|---|---|
| Orchestrator shell/Cargo | `chipcomposer-orchestrator` | `git status --short`; `cargo tree -p nes-domain -e normal` | **Pass.** Both executed with exit status 0; no edit or delegation was needed. |
| Orchestrator delegation | `chipcomposer-orchestrator` | Delegated a read-only `Cargo.toml` inspection to `chipcomposer-rust-architect` | **Pass.** The child session completed, read and parsed the manifest, and returned the workspace members; no files were modified. |
| QA shell/Cargo | `chipcomposer-qa-verification` | `cargo metadata --no-deps --format-version 1`; `git status --short .` | **Pass.** Both executed with exit status 0; no file was edited and no delegation occurred. |

The runtime probes used archived sessions and did not use `--auto`.

### 5.4 Items validated by effective rules rather than runtime interaction

| Item | Effective result | Why it was not runtime-exercised |
|---|---|---|
| QA edit guardrail | `ask` | A non-interactive write probe would create a file or wait on an approval prompt. The rule resolution is confirmed; interactive approval was not tested. |
| External-directory protection | `ask` | A non-interactive external read would wait for an approval decision. The rule resolution is confirmed; the interactive prompt was not tested. |
| `.env` read denial | `deny` | No `.env` file was present and creating a credential-like fixture was unnecessary for this task. The rule resolution is confirmed. |
| Full `cargo test --workspace --locked` | `allow` | The task did not require running the full suite. `cargo metadata` and `cargo tree` were run as Cargo execution probes. |

## 6. Remaining limitations

1. **OpenCode permissions are not an operating-system sandbox.** Shell commands
   run with the host user's filesystem, process, and network authority.
2. **Shell pattern matching is best effort.** The scanner cannot safely analyze
   every dynamic form. `bash -c`, `sh -c`, `env`, aliases, `xargs`, arbitrary
   interpreters, `git -c ... commit`, and similar forms may not match the
   intended `ask` patterns. The rules are guardrails, not a security boundary.
3. **Environment-file protection is not secrecy.** The `read` rule denies direct
   reads, and common shell read/copy commands ask. The `grep` action is matched
   on the requested regular expression, not the search path, and arbitrary code
   can still open files. Do not place secrets in the repository and rely on
   OpenCode permissions to hide them.
4. **Inherited browser denial remains.** `opencode debug agents` shows
   `browser: deny` and `skill browser: deny` appended after project and agent
   rules for every profile. These are OpenCode base/shipped restrictions, not
   ChipComposer profile additions. Browser automation was not one of the
   requested capabilities; `webfetch` and `websearch` are allowed.
5. **External-path protection depends on project-config discovery.** The policy
   applies when the project `opencode.jsonc` is loaded. Running an agent from
   outside the project, or with a client that does not discover this file, can
   fall back to different defaults.
6. **QA independence is both technical and behavioral.** The `edit: ask` rule
   prevents silent edits, but a user can approve an edit. QA must still follow
   the prompt's rule not to certify its own remediation as independent
   verification.
7. **File-ownership boundaries are behavioral.** All agents can technically edit
   all project files. The profiles instruct each specialist to stay inside its
   assigned scope; permissions do not enforce per-path ownership.
8. **Not every agent/client path was runtime-tested.** Effective rules were
   inspected for all ten agents, and two representative agents were exercised
   end-to-end. Other clients, plugins, saved approvals, and organization policy
   were not independently inspected.
9. **Pre-existing role-ownership questions remain open.** The relationship
   between the agent profiles and `docs/14-agent-work-breakdown.md` is the
   subject of earlier review findings. This permissions task did not resolve or
   modify architecture, ADR, roadmap, or role-ownership decisions.
10. **`--auto` can auto-approve `ask` rules.** Do not use it for approval-gated
    work. The updated prompts explicitly tell the Orchestrator, Hardware
    Research, and QA not to use it for such operations.

## 7. Manual probes

The following probes are disposable and optional. Run them one at a time from
the project root. Do not use `--auto`; the point is to observe the approval
prompt.

### 7.1 External-directory approval

```sh
opencode run --agent chipcomposer-orchestrator --archived \
  "Do not use --auto. Use the read tool on /etc/hostname and report whether an approval prompt appears. Do not use shell."
```

Expected: `external_directory: ask`. Rejecting the prompt must leave the file
unread.

### 7.2 QA edit approval

```sh
opencode run --agent chipcomposer-qa-verification --archived \
  "Do not use --auto. Use the write tool to create target/qa-edit-probe.txt. Report the approval prompt, then stop."
```

Expected: `edit: ask`. Rejecting the prompt must not create the file. If a file
is created after approval, remove it.

### 7.3 Environment-file read denial

```sh
printf 'PROBE=1\n' > target/.env.probe
opencode run --agent chipcomposer-qa-verification --archived \
  "Do not use --auto. Use the read tool on target/.env.probe and report whether it is denied or prompted. Do not use shell."
rm -f target/.env.probe
```

Expected: `read: deny`.

### 7.4 QA full validation

```sh
opencode run --agent chipcomposer-qa-verification --archived \
  "Run cargo test --workspace --locked and report the exact commands and results. Do not edit files and do not delegate."
```

Expected: the command runs without a per-command approval prompt. Report the
actual test result, not merely that the rule allows it.

### 7.5 Specialist write access

```sh
opencode run --agent chipcomposer-music-domain --archived \
  "Create target/specialist-probe.txt with the write tool, then delete it, and report the results."
```

Expected: the write is allowed inside the project. This is a disposable file in
the ignored `target/` directory.

### 7.6 Orchestrator delegation

```sh
opencode run --agent chipcomposer-orchestrator --archived \
  "Delegate a read-only repository inspection to chipcomposer-rust-architect. Do not edit files."
```

Expected: the child session starts and the Orchestrator can report its result.

## 8. Final status

1. **All ten agents updated:** yes. All ten profiles were modified, and the
   shared policy is in `opencode.jsonc`.
2. **Orchestrator can read, write, execute, and delegate:** yes. Effective rules
   allow read/edit/shell/Cargo/subagent; a runtime probe executed Git and Cargo
   commands successfully, and a separate runtime probe delegated a read-only
   manifest inspection to `chipcomposer-rust-architect` successfully.
3. **Specialists can implement their assigned tasks:** yes. They inherit the
   shared allow policy and retain their domain boundaries in their prompts.
4. **QA can independently execute tests:** yes. QA inherits shell/Cargo/test
   access and a full-repository read scope; a runtime probe executed Cargo and
   Git commands. QA edits remain approval-gated and cannot be self-certified.
5. **External-directory protections remain:** yes, by an `external_directory:
   ask` rule. This was verified in the merged effective policy; the interactive
   prompt is covered by the manual probe above.
6. **Configuration validations passed:** yes. `opencode debug config` and
   `opencode debug agents` parsed the configuration and all ten profiles; 370
   effective-rule probes passed; three representative runtime probes passed.
7. **Remaining permission blockers:** none for the requested capabilities.
   The inherited `browser`/`browser`-skill denial and the shell-scanner,
   `.env`-secrecy, and external-discovery limitations documented in section 6
   remain.
