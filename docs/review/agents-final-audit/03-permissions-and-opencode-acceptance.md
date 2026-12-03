# Permissions and OpenCode Acceptance

## Evidence and version scope

The installed CLI reports `opencode v2.4.3` (independently checked for this audit). On 2026-12-03, the current official V2 Agents, Permissions, Tools, Skills, and Models pages were fetched and compared with the proposal. Those live pages are **unversioned**; they are not evidence that every documented behavior was tested against a custom profile on v2.4.3. The correction report records prior local CLI/help/debug inspection, but no custom ChipComposer profile exists and no effective custom permissions have been exercised.

This audit performed no destructive permission tests and did not install agents/configuration. Version-specific claims, including the `--auto` behavior cited from CLI help, must be rechecked against the target installed version/client before implementation.

## Permission claim audit

| Category | Accurate distinction in the corrected proposal | Acceptance assessment |
|---|---|---|
| **Direct tool enforcement** | Ordered, agent-specific permission rules can constrain direct actions. `edit` applies to direct edit/write/patch target paths; shell, search, external-directory, skill, and subagent actions have their own resources. | Accurately described as tool-action control, not OS authority. |
| **Approval prompts** | `ask` requires a client/user decision; UI support is client-dependent. Saved “allow always” approvals and config precedence matter. | Properly separated from containment. Approval authorizes an operation; it does not prove its effects are confined. |
| **Shell** | Shell commands are checked through scanner-produced text and inferred directories; checks are best-effort. Allowed/approved shell runs with host-user filesystem, process, and network authority. | Correctly states that denying `edit` does **not** prevent shell-based writes. A broad allowed/approved shell command can act outside direct edit-path intentions. |
| **External directories** | Direct read/edit/write/patch and shell working-directory/inferred-directory checks are distinct from shell command matching. Defaults and policy precedence must be reviewed. | Correctly says this is not a reliable general shell sandbox. |
| **Search** | `grep` permission resource is the requested expression, not its `path`; `glob` is not a general filesystem sandbox or verified path-parameter boundary. | Correctly avoids claiming path-scoped search isolation. |
| **Conventions** | One owner per path, exact task packets, serial shared writes, no destructive Git commands, status/diff review, and preserving user changes are process rules. | Correctly labelled non-native and non-enforced. |
| **Worktrees** | Native worktree management/session movement do not automatically attach a newly invoked child to a worktree. | Correctly requires actual session-directory confirmation and a no-write barrier before manual movement/write work. |

The proposal also accurately warns that child permissions are the child’s own effective rules, not a restrictive subset inherited from the parent; checks global/system/project rules and saved approvals; and distinguishes the `question` permission from shell/tool permission prompts. Current live V2 documentation inspected for this audit agrees with the cited direct-action, shell-authority, `grep`, child-permission, and worktree limitations.

## Is the proposed validation sufficient before granting write access?

**Not yet as written.** The policy report calls its permission matrix a future target, requires explicit least privilege, and rejects blanket shell access. The acceptance plan includes tests for direct allowed/denied paths, shell behavior, external-directory checks, search limitations, delegation, Skills, saved approvals, and the target client. This is an appropriate test inventory.

However, the sequence is not explicit enough to guarantee that operational write access is withheld until those tests pass. `06` says to perform checks after agent definitions are separately authorized and created, while `03` presents edit allowlists as target permissions. It never states an unambiguous **deny-first staging gate** that prevents a newly created write-enabled profile from being used before effective rules are validated.

Before any operational write grant, implementation should therefore require a documented sequence such as:

1. Create/inspect profiles in a disposable or otherwise approved validation environment, with direct edits and shell denied by default; do not authorize production work.
2. Inspect effective system/global/project/agent policies, ordering, saved approvals, tools/MCP exposure, active client, and installed version.
3. Use only harmless disposable fixtures to verify the intended direct edit/write/patch allow and deny cases, shell deny/ask behavior, external-directory checks, `grep`/`glob` limits, child delegation, Skill restrictions, and question handling.
4. Confirm the results and limitations, then grant only exact reviewed direct write paths. Recheck effective permissions after that grant; do not use `--auto` where an ask prompt is intended to gate execution.
5. If hard filesystem isolation is required, keep shell unavailable or use an externally enforced OS/container boundary. OpenCode path rules alone do not provide it.

This adds no destructive test and does not claim that such behavior has already been tested.

## Worktree/parallelism conclusion

The design correctly treats worktree assignment, locks, task graphs, and merge coordination as manual workflow, not subagent guarantees. Concurrent writers require frozen contracts, disjoint paths, and verified actual locations; otherwise serialize. Creating a worktree is not itself proof that a child is operating there.

## Acceptance result

- **Permission semantics and limitations: PASS as documentation.**
- **Future custom-profile permissions: NOT TESTED.**
- **Pre-write implementation gate: FAIL until deny-first staging and effective-policy validation are explicitly required before operational write access.**
