# ChipComposer — Multi-Agent System: Executive Architecture

**Status:** design proposal only. No agent definitions, project OpenCode configuration, Skills, specifications, ADRs, or application code are created or changed by this report.

**Compatibility baseline inspected:** OpenCode v2.4.3, 2026-12-03.

## Recommendation

Adopt **nine project-local agents**: one primary ChipComposer Orchestrator and eight specialist subagents. Fold the proposed Rust Architect role into the Orchestrator's architecture/status gatekeeping instead of creating a second authority over the same coordination work. Retain separate APU, sequencer, domain, UI, MIDI, export, hardware-research, and verification roles because the project documents assign them materially different contracts and risks.

| Agent | OpenCode mode | Main boundary |
|---|---|---|
| ChipComposer Orchestrator | `primary` | Request triage, task contracts, delegation, integration coordination, approval packets, and final report |
| NES APU Specialist | `subagent` | NESdev-backed hardware facts, tables, scope, provenance, and uncertainty |
| Audio Core Developer | `subagent` | `nes-apu` and `nes-audio-output`: APU/render implementation, callback, and device adapter |
| Sequencer/Engine Developer | `subagent` | `nes-engine`: canonical compiler, musical execution, transport, offline processing, and snapshots |
| Music Domain Developer | `subagent` | `nes-domain`: canonical project data, commands, validation, codec, and migrations |
| GUI Developer | `subagent` | `chipcomposer-gui`: views, view models, interactions, accessibility, and application wiring |
| MIDI Integration Developer | `subagent` | `nes-midi` adapter and approved routing integration; not canonical musical truth |
| Export/Driver Developer | `subagent` | `nes-export`, export artifacts, driver mapping, ABI/provenance, and target verification hooks |
| QA & Verification | `subagent` | Independent review, test evidence, discrepancy tracking, and acceptance reporting |

This is a role design, not approval of the proposed eight-crate workspace or a claim that those crates exist. The repository currently has no Cargo workspace, Rust source, or CI configuration. `docs/06-system-architecture.md`, `docs/14-agent-work-breakdown.md`, and the ADRs remain proposed/gated according to their own status language and `AGENTS.md`.

## Why this shape

1. **One primary coordinator, not two architects.** OpenCode supports custom `mode: primary` agents and `default_agent`. The Orchestrator should be the default primary. It performs the Rust Architecture Skill's status-aware coordination and prepares human decision requests; it does not have authority to approve architecture or licenses. A separate Rust Architect subagent would duplicate task decomposition, contract review, and escalation without acquiring decision authority.
2. **Keep the Audio Core and sequencer separate.** `docs/14` calls sequencing the integration point and warns against merging APU and musical semantics. The Audio Core Developer owns lower-level APU/render/device concerns; the Sequencer/Engine Developer owns `nes-engine` musical timing and compilation.
3. **Retain MIDI and export lanes.** Both have distinct adapters/artifacts, contracts, phase gates, and recurring acceptance work. MIDI has device callbacks, timestamp policy, and bounded queues. Export has different artifact guarantees and the unresolved driver/conformance/licensing gate.
4. **QA is independent, not an implementation approver.** Implementers provide test results; QA independently reviews evidence and may own narrowly assigned test/fixture changes. Neither QA nor an agent can turn a passing local test into project-owner approval.
5. **Use Skills for reusable knowledge, agents for ownership.** Preserve all five existing Skills and load them on demand. Do not create GUI, MIDI, generic Rust, or per-crate Skills.

## Architectural invariants agents must preserve

- Rust remains the primary implementation language. Any 6502 driver is a separate target artifact.
- The NES Audio Core and NES Music Domain remain headless and GUI-independent. The GUI is a consumer, not the owner of musical rules or APU behavior.
- Composer Mode and Strict Target remain distinct. Strict Target validates against a selected hardware and driver profile; it does not mean full CPU emulation or physical NES testing.
- The five supported channels remain Pulse 1, Pulse 2, Triangle, Noise, and DMC. Expansion audio is out of v1 scope.
- Hardware facts, emulation/render policy, driver limitations, and product policy remain separate claims.
- APU-cycle-to-canonical-PCM rendering, source-WAV-to-DPCM conversion, and device-format adaptation stay in their documented layers.
- No APU-only test is used to claim arbitrary game CPU/DMC timing safety. The recent DMC research says a fixed APU trace does not inherently require a 6502 instruction emulator; exact fetch-availability claims still require a declared model.
- The pinned FamiStudio Sound Engine 4.5.4 is only a candidate. Adoption, production integration, or redistribution requires all three cumulative gates: technical/architectural evaluation, legal/licensing review, and explicit human approval.
- Digital traces precede filtered PCM comparisons. Tests and measurements must be reported as passed, failed, not run, blocked, or out of scope.

## OpenCode compatibility findings

- Installed command reports **OpenCode v2.4.3**. The official V2 agent, Skills, permissions, model, tools, and config documentation was checked for this design.
- Markdown agents in `.opencode/agents/<id>.md` are supported. Their frontmatter uses current agent fields; the Markdown body is the agent system prompt. Modes are `primary`, `subagent`, or `all`.
- The native `subagent` tool starts a fresh child session with the supplied prompt; the parent receives reports when the child becomes idle and can follow up by session ID. It does not automatically pass the full parent conversation or provide a task-specific working-directory argument.
- Child delegation is supported, but default nesting depth is one. Prohibit child delegation in agent permissions and retain the depth-one default; do not build a recursive agent tree.
- Skills are discovered from `.opencode/skills/`; their descriptions are advertised and their bodies are loaded only through the Skill tool. The current five project Skills use the supported structure.
- Per-agent model references are supported. There is no current per-agent temperature setting. The V2 docs state request body overlays are preserved but not sent by the current session runner; do not use `request.body.temperature` as if it worked.
- No project-local `opencode.json(c)` or `.opencode/agents/` files are present. No MCP servers are configured. `opencode models` reports the current enabled catalog, which is an environment snapshot, not a durable model selection.
- Built-in permissions are ordered allow/ask/deny rules, not a complete OS sandbox. Shell commands retain host authority, and file ownership in task prompts is not itself an OpenCode-enforced lock.
- `AGENTS.md` §L says no local Skills or agents were found “at last inspection.” That snapshot is now stale for Skills: the five project Skills listed in this design exist and were inspected. No project agent definitions were found.

## Benefits and tradeoffs

**Benefits:** clear ownership follows the proposed ChipComposer contracts; narrowly loaded Skills limit irrelevant context; a single orchestrator keeps task boundaries and approvals visible; research, implementation, and evidence are distinguishable; and the structure can be added incrementally.

**Tradeoffs:** nine profiles require maintenance; static agent permissions cannot dynamically encode each task's exact permitted file list; static subagent model settings do not provide a per-call model router; and native subagent calls do not automatically isolate parallel edits into worktrees. Default to sequential implementation, and parallelize writes only with explicit disjoint ownership and verified isolation.

## Decisions still requiring human review

- Whether to approve the agent count and the Orchestrator/Rust-Architect consolidation.
- Which model IDs/variants to configure after checking the actual catalog at implementation time.
- Whether to set `default_agent` in a future `.opencode/opencode.jsonc`, given that existing sessions retain their selected agent.
- Which future implementation directories and shell/test commands should be granted to each role once code and approved contracts exist.
- The project's already-open architecture, technology, platform, accuracy, license, driver, and performance decisions remain open independently of this agent-system design.

## Sources inspected

`AGENTS.md`; `docs/README.md`; `docs/06-system-architecture.md`; `docs/12-testing-strategy.md`; `docs/13-development-roadmap.md`; `docs/14-agent-work-breakdown.md`; `docs/15-risks-and-open-questions.md`; `docs/16-api-contracts.md`; `docs/17-architecture-decision-records.md`; `docs/18-rust-technology-stack.md`; all five current project Skills and their references; the current specification change log; relevant NESdev technical audit, DMC research/audit/correction, and Skills design/audit/correction reports; and the OpenCode V2 documentation.
