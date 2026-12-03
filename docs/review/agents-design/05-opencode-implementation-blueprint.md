# ChipComposer — OpenCode Implementation Blueprint

**Status:** future implementation design only. Do not create these files until the design is reviewed and authorized.

## 1. Exact proposed structure

```text
.opencode/
├── agents/                                  # future; currently absent
│   ├── chipcomposer-orchestrator.md         # primary
│   ├── chipcomposer-apu-hardware.md         # subagent
│   ├── chipcomposer-audio-core.md            # subagent
│   ├── chipcomposer-engine.md                # subagent
│   ├── chipcomposer-music-domain.md           # subagent
│   ├── chipcomposer-gui.md                   # subagent
│   ├── chipcomposer-midi.md                  # subagent
│   ├── chipcomposer-export-driver.md          # subagent
│   └── chipcomposer-qa.md                     # subagent
├── skills/                                   # existing; preserve unchanged
│   ├── chipcomposer-nes-apu-hardware/
│   ├── chipcomposer-realtime-audio/
│   ├── chipcomposer-rust-architecture/
│   ├── chipcomposer-music-domain/
│   └── chipcomposer-audio-verification/
└── opencode.jsonc                            # optional future project config
```

Do not add a generic router service, plugin, MCP server, skills index, duplicate spec bundle, or generated directory. Agent and Skill discovery are native; avoid project config unless it is needed to choose the default agent or establish reviewed top-level policy.

## 2. Current V2 format and fields

Supported project-local Markdown path: `.opencode/agents/<id>.md`. The path produces the case-sensitive agent ID unless frontmatter `name` overrides it. The optional `name` is an **ID override**, not a separate display-name field; OpenCode has no documented independent `display_name` property. Use descriptive IDs and `description`.

Supported/relevant current Markdown frontmatter:

- `description`: task-selection description; especially important for subagents.
- `mode`: `primary`, `subagent`, or `all`; use one primary, eight subagents.
- `model`: optional `provider/model` plus a catalog-supported variant.
- `permissions`: ordered V2 rules.
- `steps`: optional positive maximum tool/model steps.
- `hidden`, `color`, `disabled`: available only if a concrete UX need exists.
- `name`: optional ID override, not needed in this design.

The Markdown body is the system prompt. In JSONC agent entries, `system` holds the prompt. Project instructions, loaded Skills, and other OpenCode instruction sources continue to be added.

Do **not** use V1 `prompt`, `temperature`, `top_p`, `permission`, `tools`, `disable`, or `maxSteps` fields in new V2 agent definitions. Do not assume agent-specific temperature exists. Agent `request` headers/body overlays are documented as currently preserved but not sent by the V2 runner; do not rely on them.

`mode: primary`/`default_agent` is supported. A primary agent can launch subagents if its `subagent` permission permits the target. Custom subagents use their own configured permissions; they do not automatically receive a restrictive copy of the parent's permissions. Default nesting depth is one; additionally deny `subagent` in all child definitions.

## 3. Representative, version-accurate fragment

This fragment demonstrates supported fields only; actual paths/model choices must be reviewed:

```md
---
description: Coordinates ChipComposer tasks, contracts, specialist handoffs, and approval gates
mode: primary
permissions:
  - action: edit
    resource: "*"
    effect: deny
  - action: subagent
    resource: "*"
    effect: deny
  - action: subagent
    resource: "chipcomposer-*"
    effect: allow
  - action: question
    resource: "*"
    effect: allow
---

Coordinate work under the task lifecycle. Read AGENTS.md and applicable
specifications/ADRs before delegation. Do not approve architecture, licensing,
target compatibility, or project-scope changes; ask the human when a gate applies.
```

Agent permissions are ordered; the later specific subagent rule re-allows project specialist IDs after the broad deny. The primary above cannot edit files; integrate through the accountable owner. If a future task explicitly requires primary editing, implement a narrowly scoped, reviewed exception rather than granting all-path edits. This also keeps “coordination” separate from implementation ownership.

An optional future config to select it as the default:

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "default_agent": "chipcomposer-orchestrator",
}
```

Agent Markdown files and Skills are auto-discovered without this config. `default_agent` affects sessions that have not already selected an agent; it does not replace the agent saved in existing sessions. Do not add `"experimental.subagent_depth"`: default depth one plus child-level deny is sufficient.

## 4. Agent definition specifications

| ID / file | Mode | Prompt focus | Model policy | Skill permission allowlist (not a preload list) | Write boundary |
|---|---|---|---|---|---|
| `chipcomposer-orchestrator` | `primary` | Lifecycle, task contracts, decision status, human escalation, handoff/evidence checks | Strong reasoning when the work is cross-layer; choose at implementation time | Rust Architecture normally; other four only when reviewing a specific concern | No source writes by default; delegate to owner |
| `chipcomposer-apu-hardware` | `subagent` | NESdev provenance, channel/timing scope, uncertainty, source contradictions | Strong for ambiguous/revision-sensitive claims; coding is secondary | Hardware; conditional Verification, Rust Architecture | Only future approved `nes-hardware`/trace paths |
| `chipcomposer-audio-core` | `subagent` | APU, render, callback/RT ownership, device adapter, no CPU-emulation scope creep | Coding-capable by default; stronger for APU/RT boundary work | RT Audio, Hardware; conditional Verification, Rust Architecture, Domain | `nes-apu`, `nes-audio-output`, assigned tests |
| `chipcomposer-engine` | `subagent` | Compiler, tick/effect execution, transport, seek, snapshots, headless engine | Coding-capable; stronger for shared semantics/parity | Conditional Domain, Hardware, RT, Verification, Rust Architecture | `nes-engine`, assigned tests |
| `chipcomposer-music-domain` | `subagent` | Stored intent, transactions, validation, persistence/migration | Coding-capable; stronger for schema/migration/shared contracts | Music Domain; conditional Rust Architecture, Hardware, Verification | `nes-domain`, assigned tests |
| `chipcomposer-gui` | `subagent` | GUI projections, tracker/roll, focus/keyboard, accessibility, application wiring | Efficient coding model; stronger for accessibility or boundary tasks | None by default; conditional Domain, Rust Architecture, RT, Hardware, Verification | `chipcomposer-gui`, assigned UI tests |
| `chipcomposer-midi` | `subagent` | OS MIDI boundary, bounded enqueue, timestamps, lifecycle, mapping integration | Coding model; stronger for clock/queue design | Conditional RT Audio, Domain, Rust Architecture, Verification | `nes-midi`, assigned routing/tests |
| `chipcomposer-export-driver` | `subagent` | Export formats, loss policy, ABI, driver profile/provenance/parity; preserve all gates | Strong for target semantics and license/provenance analysis | Rust Architecture and Verification; conditional Domain, Hardware | `nes-export`; `driver/` only after gates |
| `chipcomposer-qa` | `subagent` | Independent implementation/evidence review, actual command results, discrepancies | Capable reviewer, preferably independent from implementer where feasible | Verification; subject Skills conditional | Read-only by default; explicitly assigned tests/verification only |

V2 agent definitions do not have a `skills` field. Use the `skill` permission for an exact ID allowlist and let the agent load relevant Skills through the Skill tool. Do not preload all five bodies. Skills teach reusable method; specifications remain canonical.

## 5. Tools and permissions mapping

Use the V2 `permissions` rule array, not legacy `tools` booleans. Grant only what the role needs:

- Discovery: `read`, `glob`, `grep` for relevant paths; path reads do not replace file ownership.
- Editing: `edit` action scoped to the role's source/test area; deny elsewhere. `edit` covers edit/write/patch.
- Execution: `shell` defaults to `ask`; tests and benchmarks are executed only under a task contract. Avoid package-manager and arbitrary process permissions.
- Research: `webfetch`/`websearch` only to roles/tasks requiring external evidence; current web search provider may require separate setup/approval.
- Skills: allow exact Skill IDs required for that role; deny unrelated skills if the goal is strict isolation.
- Delegation: primary may allow the eight project subagents; all subagents deny `subagent`.
- Questions: allow the Orchestrator; subagents report blockers to the parent rather than issuing direct human approval prompts.
- Git: inspect status/diff/log only; deny commit, push, destructive reset/clean/checkout absent explicit authorization.
- MCP/browser/plugins: none configured as project integrations. Deny or leave unavailable unless separately approved.

File-path rules do not constrain shell side effects. Keep shell prompts, deny destructive command patterns, review project/global policies and saved approvals, and treat approvals as durable scope changes.

## 6. Skill mapping

| Agent | Required / normal | Conditional | Normally not loaded |
|---|---|---|---|
| Orchestrator | `chipcomposer-rust-architecture` for contract/status gates | Each other Skill only for the precise work being coordinated | All five as a default bundle |
| APU Specialist | `chipcomposer-nes-apu-hardware` | `chipcomposer-audio-verification`; `chipcomposer-rust-architecture` | RT, Music Domain |
| Audio Core | `chipcomposer-realtime-audio` for callback/device work; Hardware for hardware behavior | Verification, Rust Architecture; Music Domain for a true domain handoff | Music Domain for isolated APU work |
| Engine | None as a universal preload | Music Domain, Hardware, RT, Verification, Rust Architecture according to task | Irrelevant Skill bodies |
| Music Domain | `chipcomposer-music-domain` | Rust Architecture, Hardware, Verification | RT for headless model-only changes |
| GUI | None by default | Music Domain, Rust Architecture, RT, Hardware, Verification as needed | All five on a pure layout change |
| MIDI | None by default | RT, Music Domain, Rust Architecture, Verification | Hardware absent APU capability claims |
| Export/Driver | `chipcomposer-rust-architecture` for gates; `chipcomposer-audio-verification` for parity/export evidence | Music Domain, Hardware | RT absent callback changes |
| QA | `chipcomposer-audio-verification` for audio/engine/RT/target claims | Hardware, RT, Music Domain, Rust Architecture | Unrelated Skills |

Use `chipcomposer-nes-apu-hardware/references/hardware-source-map.md`, `chipcomposer-realtime-audio/references/rt-review-checklist.md`, and `chipcomposer-audio-verification/references/verification-evidence-template.md` only where their Skills direct. The references are not automatically loaded by OpenCode.

## 7. Compatibility and implementation sequence

Compatibility findings apply to installed v2.4.3 plus current official V2 documentation checked on 2026-12-03. Revalidate docs/schema before implementation because OpenCode evolves. The current directory and agent APIs do not imply that every project-selected client exposes the interactive `question` UI or browser. No custom agent, MCP server, or external orchestrator is currently configured.

The built-in V2 tool surface documented for agent use includes `read`, `glob`, `grep`, `edit`, `write`, `patch`, `shell`, `webfetch`, `websearch`, `question`, `skill`, `subagent`, and Code Mode `execute`; the exact catalog depends on client, model tool support, permissions, and enabled integrations. The browser namespace is available only when an OpenCode desktop browser is connected. MCP servers add separately permissioned tools; `opencode mcp list` reported **no configured MCP servers** in this environment. No project-local agent configuration exists. `opencode debug agents` showed the built-in Build/Plan primaries and Explore/General subagents, not project roles. The available model list is a current snapshot, not a guarantee or pricing statement.

Incremental rollout:

1. Human reviews this design, counts, role boundaries, and task protocol.
2. Add agent Markdown files only, beginning with a read-only Orchestrator and read-only QA/research profiles. Verify discovered IDs/modes/permissions.
3. Test Skill permission allowlists and actual on-demand loading with one test per Skill; do not copy Skill bodies into prompts.
4. Add scoped write permissions only after actual project source/contracts exist and owners are approved.
5. Add optional `.opencode/opencode.jsonc` with `default_agent` only if default selection is desired. Preserve unrelated/global settings; do not modify global config as part of project setup.
6. Run the acceptance scenarios in `06-validation-and-acceptance-plan.md`. Revisit models/variants and external tool permissions separately.

No phase creates an application workspace, dependency, runtime, or plugin.
