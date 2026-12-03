# ChipComposer — OpenCode Implementation Blueprint

**Status:** future implementation design only. This correction does not create `.opencode/agents/`, change OpenCode configuration, or test an agent profile.

## 1. Intended profile set

When separately approved for implementation, the design contains exactly one primary and nine subagents:

| Profile | Intended ID / Markdown file | Mode | Main focus |
|---|---|---|---|
| ChipComposer Orchestrator | `chipcomposer-orchestrator.md` | `primary` | Workflow, task contracts, delegation, dependencies, status, integration, escalation, human approval requests |
| Rust Architect | `chipcomposer-rust-architect.md` | `subagent` | Rust architecture and cross-component contract review |
| Hardware Research Specialist | `chipcomposer-hardware-research.md` | `subagent` | Hardware facts, source evidence, scope, uncertainty, expectations |
| NES APU/Output Specialist | `chipcomposer-apu-output.md` | `subagent` | Approved `nes-hardware` table code, APU implementation, output adapter |
| Sequencing Specialist | `chipcomposer-sequencing.md` | `subagent` | Canonical compiler, sequencing, transport, engine-side playback contract |
| Music Domain Developer | `chipcomposer-music-domain.md` | `subagent` | Canonical project model, commands, validation, persistence, event conversion |
| GUI Developer | `chipcomposer-gui.md` | `subagent` | Views, app settings/presentation, application routing/wiring |
| MIDI Specialist | `chipcomposer-midi.md` | `subagent` | MIDI protocol/device adapter and normalized timestamped events |
| Export/Driver Specialist | `chipcomposer-export-driver.md` | `subagent` | Artifact encoding, driver mapping/ABI, provenance |
| QA & Verification Specialist | `chipcomposer-qa-verification.md` | `subagent` | Independent evidence/test review and discrepancies |

Names and paths are proposals, not installed IDs. This full role architecture is not a requirement to invoke every profile for every task. Do not add a generic Rust coder or a duplicate architect/coordinator.

## 2. Supported OpenCode V2 definition model

Installed v2.4.3 CLI help/debug, its release-tagged agent/permission schemas and runtime sources, and current official V2 documentation were checked on 2026-12-03. The live official pages are not version-tagged; the v2.4.3 tag confirms the agent and permission schema used for this proposal. Recheck the installed schema/docs before implementation. They document project-local Markdown definitions at `.opencode/agents/<id>.md` and config-defined agents. In Markdown, the body supplies the system prompt. The documented fields relevant here are `description`, `mode` (`primary`, `subagent`, `all`), `model`, `permissions`, and optional `steps`, `hidden`, `color`, `disabled`, or `name` ID override.

- Use one `mode: primary` and nine `mode: subagent` profiles. A subagent is child-session-only; parent subagent permission determines selectable IDs.
- The documented default subagent nesting depth is one. Keep child delegation denied as an additional profile rule rather than relying only on that default.
- Use only a catalog-supported static `model` reference when explicitly selected. An omitted child model inherits the parent's session model; subagent calls do not have a per-call model override.
- Use current `permissions` rules, not legacy V1 `permission`, `tools`, `bash`, `prompt`, `temperature`, `top_p`, `disable`, or `maxSteps` fields.
- Permission actions/resources and limits are detailed in [03](03-permissions-and-parallelism.md). Permission snippets are intentionally omitted here: a Markdown example can look enforceable while shell remains host-authority.
- Agent-specific permissions do not inherit as a restrictive subset from the parent. Effective global rules, agent rules, and saved approvals must be reviewed together.
- Agent definitions do not have a native Skills preload field. Grant only relevant Skill IDs using the `skill` permission and instruct the specialist to load the relevant Skill through the Skill tool.
- `default_agent` is optional future project config. It selects a primary for sessions that have not already selected one; it does not replace an existing session's stored selection.

Do not rely on `request.body`/header overlays as a per-agent runtime setting; current V2 docs state the session runner preserves these values but does not send them. Do not invent config properties or assume a field is effective without checking the v2.4.3 schema/docs at implementation time.

## 3. Skills mapping

The five existing Skills remain unchanged. The exact mapping is in [01-agent-responsibility-matrix.md](01-agent-responsibility-matrix.md); summary:

| Profile(s) | Relevant Skills |
|---|---|
| Orchestrator | `chipcomposer-rust-architecture` for contract/status routing; other exact IDs only for a specific handoff |
| Rust Architect | `chipcomposer-rust-architecture`; `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, or `chipcomposer-audio-verification` only for the reviewed boundary |
| Hardware Research Specialist | `chipcomposer-nes-apu-hardware`; `chipcomposer-audio-verification` as needed |
| NES APU/Output Specialist | `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`; `chipcomposer-audio-verification` for claims; `chipcomposer-rust-architecture` for shared interfaces |
| Sequencing Specialist | `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, and `chipcomposer-audio-verification` conditionally by task; `chipcomposer-rust-architecture` for shared contracts |
| Music Domain Developer | `chipcomposer-music-domain`; `chipcomposer-rust-architecture`, `chipcomposer-nes-apu-hardware`, or `chipcomposer-audio-verification` only when relevant |
| GUI Developer | None by default; `chipcomposer-music-domain`, `chipcomposer-rust-architecture`, `chipcomposer-realtime-audio`, `chipcomposer-nes-apu-hardware`, or `chipcomposer-audio-verification` only for a real boundary |
| MIDI Specialist | `chipcomposer-realtime-audio`; `chipcomposer-music-domain`, `chipcomposer-rust-architecture`, and `chipcomposer-audio-verification` conditionally |
| Export/Driver Specialist | `chipcomposer-rust-architecture`, `chipcomposer-audio-verification`; `chipcomposer-music-domain` and `chipcomposer-nes-apu-hardware` conditionally |
| QA & Verification Specialist | `chipcomposer-audio-verification` for audio/APU/engine/RT/target claims; `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, `chipcomposer-music-domain`, and `chipcomposer-rust-architecture` conditionally |

A permission allowlist only makes a Skill available; it does not prove it was loaded. The prompt/task contract must name exact IDs and instruct loading when required. Skill content is guidance, never project authority; supporting references are not automatically loaded.

## 4. Permissions and tool access blueprint

Future profiles should use explicit least privilege and avoid inherited/default assumptions. For each profile:

- Begin in the restricted stage: direct edit/write/patch and shell are denied by default. A narrowly scoped staging write may be subject to explicit human approval, but this does not enable operational work.
- Follow all six mandatory stages in [03](03-permissions-and-parallelism.md) and [06](06-validation-and-acceptance-plan.md). No operational write access may be enabled before disposable tests, per-profile evidence review, and explicit human approval.
- Deny unneeded actions; inspect the effective direct edit paths, external-directory behavior, all active rules, saved approvals, and agent-specific overrides.
- Keep shell denied for read-only roles wherever practical. If implementation or test execution needs shell, ask for each narrowly scoped command; never describe this as per-path isolation.
- Do not use `edit: deny` as proof that an agent is unable to write: shell can modify files. `external_directory` and command scanning have the limitations in section 03.
- Keep children from launching children; restrict Orchestrator delegation to the nine named profile IDs.
- Separate `question` permission from shell/tool permission prompts. Human question UI and approval handling are client-dependent; on unavailable approval, stop and report.
- Do not launch constrained work with CLI `--auto`: installed v2.4.3 help says it auto-approves permissions that are not explicitly denied.
- If Code Mode `execute` is available, nested tool actions still require their own permissions. Denying `execute` may expose tools directly; also deny the underlying action that must remain blocked.
- Treat Git destructive/commit/push commands, dependency changes, artifact publication, and external tool execution as explicitly supervised operations. A command-specific pattern is not an OS boundary.
- Review global/system policy, agent-specific rules, and persistent “allow always” patterns before use.
- Treat operational enablement as an explicit, per-profile human decision followed by minimum-capability changes and revalidation. A permission failure returns that profile to restricted mode; OpenCode does not provide this project gate or an automatic rollback.

The target per-role controls are not enforcement guarantees until implemented and tested on the installed OpenCode/client environment. This design creates no config, fixture, or temporary agent test.

## 5. Native capabilities versus manual conventions

| Capability | Status |
|---|---|
| Markdown/JSONC agent definitions; `primary`, `subagent`, `all` modes | Native/documented |
| Parent selection of child profile; child session ID and later follow-up | Native/documented |
| Fresh child context; parent must supply task-specific context | Native/documented |
| Per-agent model references/inheritance | Native/documented; not dynamic per call |
| Ordered permission rules and per-agent overrides | Native/documented; not OS sandboxing |
| Skill discovery and on-demand `skill` loading | Native/documented; no preload field |
| Interactive `question` and permission approval | Native but client-dependent |
| Worktree create/list/remove and session movement | Native management tools; not automatic child assignment |
| Task graph, typed task contract, file ownership lock, reviewer workflow, progress board | Manual project convention; not native |
| Automatic per-child worktree, merge queue, conflict resolution, evidence oracle | Not provided by documented subagent call |

OpenCode does not promise full parent-context inheritance, safe concurrent writes, file ownership enforcement, or rollback on child cancellation. If a child is manually moved into a worktree, impose a no-write barrier and verify its actual location before allowing writes.

## 6. Environment verification and implementation gate

Local read-only inspection on 2026-12-03:

- `opencode --version` → `2.4.3`.
- `opencode debug agents` → built-in profiles only; no ChipComposer agents.
- `opencode debug config` → global schema-only config plus global/project `.opencode` directories; no project OpenCode config source.
- `opencode --help` → `--auto` auto-approves permissions that are not explicitly denied; it is unsuitable wherever an `ask` prompt is the gate.
- `.opencode/` contains the five existing Skills; no `.opencode/agents/` directory was present.
- `opencode mcp list` → no configured MCP servers.
- The global `~/.config/opencode/opencode.jsonc` contains only `$schema`.
- The v2.4.3 release-tagged source/schema confirms supported agent permission rules and the distinction between agent permissions, saved approvals, and host-executed shell. The current official V2 permission docs additionally describe shell scanner and external-directory limitations.

These checks do not test a custom profile's effective permissions, denied shell/path behavior, Skill allowlists, question UI, child model behavior, or child-to-worktree movement. No agent definition or permission configuration was created/tested. The official live V2 docs are not version-tagged, and inspection of release-tagged source/schema is not a behavior test of a future custom profile or target client.

Before future implementation, recheck installed version, official V2 docs/schema, discovered tools/Skills, effective policy sources and approvals, model catalog, and the intended client's permission/question behavior. Implementation remains blocked on human approval of this proposal and unresolved project architecture/contracts. The existing `AGENTS.md` §L Skill-presence statement needs a separate authorized correction; do not modify it as part of this design.
