# Orchestration and OpenCode Compatibility

## Local verification

Checked on 2026-12-03:

| Check | Observation |
|---|---|
| `opencode --version` | `2.4.3` |
| `opencode debug agents` | Built-in agents only; no ChipComposer custom agent definitions. The visible built-ins include Build/Plan primaries and General/Explore subagents. |
| `opencode debug config` | Shows the global schema-only `~/.config/opencode/opencode.jsonc`, the global `.opencode` directory, and the repository `.opencode` directory; no project `opencode.json(c)` source is listed. |
| Project files | `.opencode` contains `skills/`; no `.opencode/agents/` or project OpenCode config was found. |
| `opencode mcp list` | No MCP servers configured. |
| `opencode models` | An enabled catalog was returned. It is an environment snapshot, not a guarantee of future access, reasoning quality, or pricing. |
| Skill loading | All five project Skill IDs were loadable through the Skill tool in this session. This does not test future per-agent permission rules. |

Official V2 pages for [Agents](https://opencode.ai/docs/agents/), [Tools](https://opencode.ai/docs/tools/), [Permissions](https://opencode.ai/docs/permissions/), [Skills](https://opencode.ai/docs/skills/), [Models](https://opencode.ai/docs/models/), and [Config](https://opencode.ai/docs/config/) were fetched and checked against the proposal.

## Native capabilities and manual protocol

The reports use supported concepts correctly:

- Custom agents are supported as `.opencode/agents/<id>.md` Markdown files or config entries, with `primary`, `subagent`, or `all` modes. Markdown body supplies the system prompt. Path-derived IDs apply unless `name` overrides the ID.
- A `primary` may invoke configured `subagent` profiles through the native subagent tool. It supplies agent ID, description, and prompt. Children start with fresh context in their own session and run in the background; the parent receives an idle report and can follow up by session ID.
- The parent’s `subagent` permission controls which IDs it can launch. A child uses its own configured permissions; it does not receive the parent’s permissions as a restrictive subset.
- Default subagent nesting depth is one. Child-level `subagent` deny rules are a valid additional guard.
- Skills are discovered and advertised by ID/description when allowed; a model loads the body with the Skill tool. Agent definitions do not have a native “preload this Skill” field. Permission allowlisting plus prompt instructions is the correct pattern.
- Agent-level model references are supported. An unconfigured child inherits the parent session model. The documented subagent call does not provide a per-call model override.
- Permissions are ordered allow/ask/deny rules; last matching rule wins. `edit` covers edit/write/patch. Model request body/header overlays are preserved but current runner docs say they are not sent; agent `temperature` is not a supported current control.
- `default_agent` selects the primary for sessions that have not already selected one. Existing sessions may retain their stored selection.
- OpenCode has worktree-management and session-movement tools, but a subagent call has no documented worktree/directory argument and does not automatically route a child into an isolated tree.

The lifecycle, task packet, dependency DAG, file-owner assignment, report format, merge policy, escalation, and evidence review in the proposal are **project procedures implemented by prompts and human/tool coordination**, not native OpenCode primitives. There is no built-in typed task schema, ownership lock, merge queue, task board, automatic conflict resolver, or evidence oracle. A child going idle is not proof of completion. Cancellation does not roll back file changes.

## Permission and tool caveats

OpenCode permissions are not an OS sandbox. Locally, the built-in Build agent shows broad allow rules; the installed global config has no project policy that makes it restrictive. The future profiles must define their own effective rules rather than relying on a restrictive parent. The blueprint is right to require review of global rules and saved approvals.

Two additional details matter:

1. Current docs say the built-in default policy is allow unless a rule changes it. The Orchestrator example denies `edit` but does not include a `shell` rule or `external_directory` rule. If installed by itself, it does **not** prevent shell-based file changes or external path access. The prose least-privilege matrix says shell should ask and external paths should ask/deny, but the representative config must implement that.
2. `grep` permission resources match the requested regular expression, not the `path` argument. A profile cannot claim that `grep` is restricted to `docs/**` merely by setting a path-looking permission resource. Either accept and document broad repository grep, deny grep and use explicit reads, or define another tested access policy. Shell scanner checks are best effort; shell retains the host user’s filesystem/process/network authority.

The question tool is documented, but its interactive UI depends on the client. If unavailable, the protocol must stop and return the decision request; it cannot assume a child can obtain human approval. The design generally says “if available,” which is appropriate. The audit did not exercise an interactive approval from an actual child session.

## Worktree/parallelism behavior

The design is accurate that worktree creation alone does not attach a new child to that location. Session movement exists as a separate capability, but moving a running child after launch can race with writes. If future parallel writers are moved manually, first require a no-write barrier, confirm the child’s session and actual directory, then authorize the write phase. This workflow was not tested here. Defaulting to one writer at a time is safer and consistent with the shared-contract roadmap.

Safe concurrent work remains mostly read-only research/review or disjoint writes against frozen contracts in confirmed isolated locations. Serialize shared APIs, manifests/lockfiles, ADRs/specifications, golden fixtures, canonical compiler/driver semantics, and any work with unresolved requirements.

## Not verified by this audit

No custom profile was installed, so this audit did not test actual agent discovery, permission resolution for the proposed profiles, blocked versus allowed paths, child delegation, model selection on a child, Skill permission filtering, an interactive `question` client, a child moved into a worktree, or a two-writer integration. The acceptance plan is right to treat these as future tests; implementation must not claim they already passed.
