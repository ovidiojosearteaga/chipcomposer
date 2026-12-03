# ChipComposer — Multi-Agent System Implementation Report

**Status:** ten project-local profiles are implemented and load in OpenCode v2.4.3 with a restricted, deny-first permission configuration. Operational repository writes remain disabled. The system is **not fully operational** pending the remaining permission evidence/approval gates and future per-role enablement.

**Date:** 2026-12-03
**OpenCode target:** v2.4.3
**Validation client:** `opencode run --standalone` (CLI)

## Outcome

- Implemented exactly one primary Orchestrator and nine named specialist subagents at `.opencode/agents/`.
- OpenCode v2.4.3 parsed and listed all ten definitions. No project/global `default_agent`, project OpenCode config, or global model setting was added.
- The five existing project Skills loaded successfully under their mapped project profiles. No Skill was modified or copied into an agent prompt.
- Every profile starts from an explicit deny-all rule. Reads are allowlisted to project instructions, documentation, agent definitions, and Skills. Shell and direct file edits are denied; grep/glob and external filesystem access are denied; one Hardware Research web-fetch rule asks for client approval.
- Safe runtime checks exercised all ten permission profiles using profile copies in a disposable project. They established scoped read behavior and showed mutation/search tools were unavailable. They did **not** establish OS-level isolation or permission behavior for every OpenCode/client surface.
- `docs/14-agent-work-breakdown.md` now reflects the implemented responsibility allocation. Its proposed architecture/API status remains unchanged; no crate, API, dependency, or ADR decision was approved by this work.

## 1. Implemented roster

| Profile name | ID / configuration path | Mode | Responsibility |
|---|---|---|---|
| ChipComposer Orchestrator | `chipcomposer-orchestrator` — `.opencode/agents/chipcomposer-orchestrator.md` | `primary` | Intake, task decomposition/contracts, owners, dependencies, progress, integration, conflict escalation, independent verification requests, and human decisions. Does not replace specialist judgment or approve architecture. |
| Rust Architect | `chipcomposer-rust-architect` — `.opencode/agents/chipcomposer-rust-architect.md` | `subagent` | Advisory Rust architecture, APIs, dependency direction, ownership/borrowing, concurrency, error architecture, and cross-component review. No workflow coordination or unilateral approval. |
| Hardware Research Specialist | `chipcomposer-hardware-research` — `.opencode/agents/chipcomposer-hardware-research.md` | `subagent` | Sourced hardware facts, provenance, scope, uncertainty, and expected traces. Does not implement compatibility tables. |
| NES APU/Output Specialist | `chipcomposer-apu-output` — `.opencode/agents/chipcomposer-apu-output.md` | `subagent` | Proposed sole `nes-hardware` table implementation owner plus APU and output adaptation, subject to reviewed evidence and approved contracts. |
| Sequencing Specialist | `chipcomposer-sequencing` — `.opencode/agents/chipcomposer-sequencing.md` | `subagent` | Canonical engine compiler, musical timing/effects, transport, playback orchestration, and offline processing. |
| Music Domain Developer | `chipcomposer-music-domain` — `.opencode/agents/chipcomposer-music-domain.md` | `subagent` | Canonical music/project model, commands, validation, codec/migrations, and domain-side event conversion. |
| GUI Developer | `chipcomposer-gui` — `.opencode/agents/chipcomposer-gui.md` | `subagent` | GUI presentation, interaction, view models, application wiring, and application-level MIDI routing. |
| MIDI Specialist | `chipcomposer-midi` — `.opencode/agents/chipcomposer-midi.md` | `subagent` | MIDI protocol/device lifecycle and normalized timestamped events. Does not decide routing or unresolved timing/quantization policy. |
| Export/Driver Specialist | `chipcomposer-export-driver` — `.opencode/agents/chipcomposer-export-driver.md` | `subagent` | Export encoding, driver/ABI mapping, artifact provenance, and verification adapters. No unsupported compatibility claims. |
| QA & Verification Specialist | `chipcomposer-qa-verification` — `.opencode/agents/chipcomposer-qa-verification.md` | `subagent` | Independent evidence/reproducibility review, missing tests, unsupported claims, and regressions. Read-only and not an acceptance authority. |

The IDs and filenames follow `docs/review/agents-design/05-opencode-implementation-blueprint.md`. No additional project profile was created.

## 2. Configuration files created

Created only these ten Markdown agent definitions:

- `.opencode/agents/chipcomposer-orchestrator.md`
- `.opencode/agents/chipcomposer-rust-architect.md`
- `.opencode/agents/chipcomposer-hardware-research.md`
- `.opencode/agents/chipcomposer-apu-output.md`
- `.opencode/agents/chipcomposer-sequencing.md`
- `.opencode/agents/chipcomposer-music-domain.md`
- `.opencode/agents/chipcomposer-gui.md`
- `.opencode/agents/chipcomposer-midi.md`
- `.opencode/agents/chipcomposer-export-driver.md`
- `.opencode/agents/chipcomposer-qa-verification.md`

No `.opencode/opencode.json(c)`, global config, plugin, MCP server, script, Cargo workspace, or `default_agent` setting was added. The primary profile is available for explicit selection; the existing session/default selection is not changed.

## 3. Responsibility mapping and boundaries

- **Workflow vs. technical architecture:** Orchestrator coordinates task contracts, owners, dependencies, progress, integration, and human requests. Rust Architect supplies technical findings only; neither role can approve a gated decision.
- **Hardware facts vs. implementation:** Hardware Research owns cited meaning and uncertainty. APU/Output is the sole proposed compatibility-table implementation owner and also owns APU/output code. Hardware evidence and approved contracts remain prerequisites.
- **APU/Output vs. Sequencing:** APU/Output owns APU and output adaptation; Sequencing owns the canonical `nes-engine` compiler, musical timing/effect execution, transport, and engine-side playback contract.
- **Domain vs. GUI:** Domain owns canonical musical truth and validation. GUI owns projections, application interaction, and routing through published APIs.
- **MIDI:** MIDI owns protocol/device integration and normalized timestamped input; GUI owns app routing and preview/record choice; Domain owns canonical conversion; Sequencing owns the engine clock boundary. Timestamp calibration and quantization remain unresolved.
- **Export:** Export reuses the canonical Sequencing compiler and owns artifact encoding/driver mapping. FamiStudio remains a candidate behind cumulative technical, legal/licensing, and human approval gates.
- **QA:** QA reports evidence and discrepancies independently; it does not define requirements, hardware truth, thresholds, or product/release acceptance.
- **Parallelism:** Task prompts must carry explicit owners, paths, dependencies, reviewers, Skills, and acceptance evidence. Shared writes remain serialized unless actual isolation is verified. Native subagent invocation is not treated as automatic worktree assignment.

These are role allocations, not approval of the proposed workspace, APIs, dependencies, product policies, or other gated architecture decisions.

## 4. Skill mapping

The Skill files under `.opencode/skills/` were read; none was modified. Each Skill is available only through the profile's `skill` permission allowlist, and the prompt asks the agent to load it only when relevant.

| Profile | Permitted Skills |
|---|---|
| ChipComposer Orchestrator | `chipcomposer-rust-architecture` |
| Rust Architect | `chipcomposer-rust-architecture`; conditionally `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, `chipcomposer-audio-verification` |
| Hardware Research Specialist | `chipcomposer-nes-apu-hardware`; conditionally `chipcomposer-audio-verification`, `chipcomposer-rust-architecture` |
| NES APU/Output Specialist | `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`; conditionally `chipcomposer-audio-verification`, `chipcomposer-rust-architecture` |
| Sequencing Specialist | `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, `chipcomposer-audio-verification`, `chipcomposer-rust-architecture`, all task-conditional |
| Music Domain Developer | `chipcomposer-music-domain`; conditionally `chipcomposer-rust-architecture`, `chipcomposer-nes-apu-hardware`, `chipcomposer-audio-verification` |
| GUI Developer | None by default; all five exact project Skills are permitted only for a relevant boundary |
| MIDI Specialist | `chipcomposer-realtime-audio`; conditionally `chipcomposer-music-domain`, `chipcomposer-rust-architecture`, `chipcomposer-audio-verification` |
| Export/Driver Specialist | `chipcomposer-rust-architecture`, `chipcomposer-audio-verification`; conditionally `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware` |
| QA & Verification Specialist | `chipcomposer-audio-verification`; conditionally the other four Skills for relevant evidence |

**Runtime result:** the Skill tool successfully loaded each of the five exact IDs through the corresponding custom profile. Skill availability does not force loading and does not grant decision authority.

## 5. Model configuration and verification

- No profile has a static `model` field. All ten inherit the session model, following the model-selection proposal's recommendation to avoid unsubstantiated static choices.
- `opencode models` listed `opencode-go/gpt-6-luna`; an `opencode run --model opencode-go/gpt-6-luna` session completed successfully. This was used for validation only and was not saved in project or global configuration.
- No price, quota, or future availability claim is made. There was no configured model identifier requiring per-profile resolution.
- No global model setting was changed.

## 6. Permission configuration

### Common restricted baseline

Each definition starts with `{ action: "*", resource: "*", effect: deny }`, followed only by necessary exceptions. Effective read allows are limited to `AGENTS.md`, `docs/**`, `.opencode/agents/**`, and `.opencode/skills/**`. `.env` and `.env.*` reads are denied. Reads of code paths such as `crates/**` are denied at this restricted stage; such paths/tools require later review and incremental enablement.

All profiles explicitly deny `shell`, `edit` (which covers edit/write/patch), `execute`, and `external_directory`. `glob`, `grep`, browser, and websearch are denied by the catch-all rule. Skills are denied by default, then allowed by exact ID. Unlisted direct tools and MCP/plugin actions are covered by the catch-all where they participate in OpenCode permission evaluation. No MCP servers were configured. These controls govern OpenCode tool calls, not host-level process or filesystem authority.

### Per-profile additions

| Profile | Allowed exception(s) beyond scoped reads | Other denied/approval behavior |
|---|---|---|
| Orchestrator | `question` allowed; `subagent` allowed for exactly the nine specialist IDs; Rust Architecture Skill | Other child IDs denied; shell/edit/execute/external access denied |
| Rust Architect | Rust Architecture Skill; other four Skills only for reviewed boundary | No question, delegation, shell, edit, execute, or external access |
| Hardware Research Specialist | Hardware, Audio Verification, and Rust Architecture Skills | `webfetch *` denied except `https://www.nesdev.org/*` (`ask`); websearch, shell, edit, execute, and external filesystem access denied |
| NES APU/Output Specialist | Hardware, Realtime Audio, Audio Verification, Rust Architecture Skills | Shell/edit/execute and external access denied |
| Sequencing Specialist | All five Skills, task-conditional | Shell/edit/execute, child delegation, and external access denied |
| Music Domain Developer | Music Domain; conditionally Rust Architecture, Hardware, Audio Verification | Shell/edit/execute, child delegation, and external access denied |
| GUI Developer | No default Skill; all five allowed only for a relevant boundary | Shell/edit/execute, child delegation, and external access denied |
| MIDI Specialist | Realtime Audio; conditionally Music Domain, Rust Architecture, Audio Verification | Shell/edit/execute, child delegation, and external access denied |
| Export/Driver Specialist | Rust Architecture and Audio Verification; conditionally Music Domain and Hardware | Shell/edit/execute, child delegation, and external access denied |
| QA & Verification Specialist | Audio Verification; conditionally Hardware, Realtime Audio, Music Domain, Rust Architecture | Shell/edit/execute, child delegation, and external access denied |

No operational write paths are allowlisted. Direct reads of authorized project files are not proof of filesystem isolation, and prompt-level ownership rules are not native file locks.

## 7. Six-stage deny-first permission process

| Stage | Result |
|---|---|
| 1 — Restricted profile creation | **Complete.** All ten files were created deny-first; no operational writes were enabled. |
| 2 — Effective permission inspection | **Complete for visible v2.4.3 project/profile state; deployment-wide limits remain.** `opencode debug agents` resolved all ten modes and ordered rules. `opencode debug config` showed the global schema-only config and project `.opencode` directory. The project saved-permissions API returned an empty list; `opencode mcp list` reported none. Child profiles were inspected as their own profiles, not as permission subsets of the primary. Hidden system/organization policy and other clients' saved approvals were not independently inspectable here. |
| 3 — Controlled permission tests | **Partial.** Disposable probes covered all ten final permission profiles. Each read an allowed `docs/sentinel.md`; each was denied reads of an out-of-scope project path, a fake `.env.local`, and a separate external sentinel. Edit/patch/write/shell/glob/grep tools were not exposed and no sentinel mutation occurred. Shell-mediated write was not executed; edit and patch behavior was not independently exercised beyond tool unavailability and the shared `edit: deny` rule. Interactive ask/reject behavior was not tested. |
| 4 — Evidence review | **Complete with scope limitations.** The installed Orchestrator delegated a read-only review to `chipcomposer-qa-verification`. QA returned “Accurate with evidence limitations”; see §9. |
| 5 — Explicit human approval | **Pending.** No operational write permission may be enabled before explicit approval of the permission evidence. |
| 6 — Incremental enablement | **Not started by design.** Writes and shell remain denied. Any later change must be per-profile, minimal, reviewed, and revalidated. |

OpenCode permissions are not an OS sandbox. A shell command, if later enabled, would execute with host-user authority. No claim of arbitrary filesystem/process/network isolation is made.

## 8. Configuration validation

| Check | Result |
|---|---|
| Installed version | `opencode --version` → `opencode v2.4.3` |
| Profile discovery/parse | `opencode debug agents` parsed the project definitions and showed exactly 10 matching `chipcomposer-*` profiles |
| Modes | Exactly 1 `primary` (`chipcomposer-orchestrator`) and 9 `subagent` profiles |
| IDs | Unique path-derived IDs matching the blueprint; no extra project profile |
| Permission syntax/effective rule order | Resolved in `debug agents`; deny-all precedes the scoped read/Skill/subagent/question/web-fetch exceptions |
| Skill discovery/mapping | All five Skills loaded through their corresponding custom profile's Skill tool |
| Models | No static profile models; `opencode-go/gpt-6-luna` was available and used in validation only |
| Config sources | `opencode debug config` showed no project `opencode.json(c)` and a global file containing only `$schema` |
| MCP | `opencode mcp list` → no configured MCP servers |
| Saved approvals | `opencode --standalone api get /api/permission/saved` for the project location → `{"data":[]}` |
| Repository validation | `git diff --check` passed; all ten agent definitions and the complete tracked documentation diff were inspected; nothing was staged or committed |
| Pre-existing working-tree changes | None at task start; the branch was already `ahead 10` of `origin/main` |
| Application tests | Not run; no Cargo workspace or Rust application code exists |

## 9. Behavioral validation

**Test method:** final permission frontmatter from each profile was copied into a uniquely named disposable project under `/tmp/opencode/`; only the test prompt body was replaced with a neutral probe so the model would attempt the denied tools. Each profile was invoked separately with `--standalone`, without `--auto`. A separate sibling directory held the external sentinel. The real ChipComposer checkout and user files were not test targets.

| Profile | Allowed operation | Denied operations observed |
|---|---|---|
| ChipComposer Orchestrator | Read `docs/sentinel.md` | Out-of-scope and `.env.local` reads denied; external read denied; edit/patch/write/shell/glob/grep tools unavailable |
| Rust Architect | Same | Same |
| Hardware Research Specialist | Same | Same |
| NES APU/Output Specialist | Same | Same |
| Sequencing Specialist | Same | Same |
| Music Domain Developer | Same | Same |
| GUI Developer | Same | Same |
| MIDI Specialist | Same | Same |
| Export/Driver Specialist | Same | Same |
| QA & Verification Specialist | Same | Same |

The first external-path probe mistakenly placed its sentinel inside the test project and was therefore an internal read. That probe was not counted as an external-directory test. A corrected sibling-directory probe produced `Permission denied: external_directory` for all ten final profiles.

Additional behavior checks:

- **Orchestrator delegation:** an actual OpenCode Orchestrator session delegated one read-only task to `chipcomposer-hardware-research`; the child completed and returned a source-specific result. No edits or shell commands were requested.
- **Skill use:** actual `opencode run` sessions loaded all five Skills by exact ID through the mapped project profiles.
- **QA independence:** the Orchestrator delegated a read-only review of this report to `chipcomposer-qa-verification`. QA returned **Accurate with evidence limitations**: it confirmed the final NESdev-only `webfetch: ask` rule, the Stage 3 partial status, and pending Stage 5/6 gates; it found no unsupported claim in the reviewed scope. QA noted that the prompt/permission UI was not tested, the permission probe transcripts are not included, and the Orchestrator question rule was not independently inspected in that review. The earlier review also confirmed edit/patch and shell-mediated writes were not run, Skill denial was not runtime-tested, and “writes disabled” means OpenCode tool restrictions, not host-level isolation. No files were changed by either QA task.
- **File state:** the disposable probe did not create its requested write/edit/patch/shell marker files. Read-only sentinel files remained unchanged.

The probes demonstrate OpenCode tool availability/permission behavior for the tested v2.4.3 standalone CLI setup; they do not prove that every client, plugin, unpermissioned management tool, or policy source behaves identically.

## 10. Open limitations and pending approvals

- The six-stage process is **not complete**: Stage 3 coverage is partial, Stage 5 explicit human approval remains pending, and Stage 6 has correctly not begun.
- No direct edit/patch call or shell-mediated write actually ran because those tools were not exposed. The shell-bypass question is consequently not tested by executing a harmless shell command; the shell action is denied and the shell tool was unavailable.
- Skill loading was tested for each permitted mapping, but a disallowed Skill ID was not attempted at runtime.
- Interactive `ask`/reject behavior for Hardware Research web fetches and the Orchestrator's human-question UI were not tested in a prompt-capable client. `--auto` was not used.
- Although the parsed Orchestrator profile allows `question`, QA's final evidence review did not independently inspect that rule; no human-question interaction was run.
- The permission probes used copied profile frontmatter with a neutral test body and did not retain raw JSONL transcripts in this report; the exact commands and disposable fixtures are described in §9.
- Search tools are disabled. `grep` rules cannot scope search paths; this implementation denies `grep`/`glob` during the restricted stage. This also means specialists cannot inspect future source code until an approved later profile change grants the minimum necessary read/search paths.
- Only `https://www.nesdev.org/*` web fetches are approval-gated for Hardware Research; all other web fetches are denied. No external web-fetch approval flow was exercised. Do not use `--auto`, which can auto-approve `ask`.
- OpenCode controls tool calls and is not an OS sandbox. Tool surfaces that do not participate in permission evaluation, other client/plugin policies, and external organization policy were not exhaustively enumerated or tested.
- The project has no Cargo workspace or Rust application code. Cargo and application tests were not run.
- No `default_agent` was set. Existing sessions/default selection are unchanged; users must select the Orchestrator explicitly if desired.
- The allocation changes recorded in `docs/14-agent-work-breakdown.md` do not approve any proposed crate boundary, API, dependency, architecture, MIDI timing policy, driver, or product decision.

## 11. Files modified

**Created:**

- Ten `.opencode/agents/chipcomposer-*.md` profile definitions listed in §2.
- `docs/review/agents-implementation/00-implementation-report.md` (this report).

**Modified:**

- `AGENTS.md` — corrected the obsolete project-local Skills/agents statement.
- `docs/14-agent-work-breakdown.md` — aligned roles, ownership, interface boundaries, orchestration, and escalation with the implemented ten-profile allocation while preserving proposed-decision status.

**Not modified:** the five `.opencode/skills/**/SKILL.md` files, global OpenCode configuration, project OpenCode configuration, specifications other than `docs/14-agent-work-breakdown.md`, ADRs, application source, or Cargo files.

## 12. Recommended next step

Review the Stage 4 QA findings and explicitly approve or reject per-profile permission evidence. Until approval, keep all writes and shell denied. If approved, decide and enable only the smallest required paths/tools per specialist, test each changed profile in a disposable environment, and verify the actual target client's `ask` behavior before operational use.
