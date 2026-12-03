# ChipComposer — Multi-Agent System: Executive Architecture

**Status:** corrected design proposal only. This revision changes documentation only; it creates no agent definitions, OpenCode configuration, Skills, specifications, ADRs, or application code. The design is not itself approval of project architecture or contracts.

**Compatibility baseline inspected:** installed OpenCode v2.4.3; the v2.4.3 release-tagged source/schema and current official V2 documentation were checked 2026-12-03. No ChipComposer profile permissions were behavior-tested.

## Recommendation

Use **exactly ten agent profiles**: one primary ChipComposer Orchestrator and nine specialist subagents. Invoke only the specialists needed for a task; ten profiles do not mean ten concurrent sessions.

| Profile | Mode | Accountability |
|---|---|---|
| ChipComposer Orchestrator | `primary` | Task decomposition, delegation, task contracts, dependencies, file ownership, workflow/status, integration planning, conflict escalation, and requests for human approval. Not the technical authority for specialist decisions. |
| Rust Architect | `subagent` | Rust architecture and cross-component contract analysis; technical recommendations and review evidence only. Human approval remains final. |
| Hardware Research Specialist | `subagent` | Technical ownership of NES hardware behavior, source evidence, scope, revision qualifications, and expected hardware traces. No hardware-table implementation ownership. |
| NES APU/Output Specialist | `subagent` | Implementation of approved `nes-hardware` compatibility tables and the `nes-apu`/`nes-audio-output` components, each behind reviewed contracts. |
| Sequencing Specialist | `subagent` | `nes-engine`: canonical composition compiler, musical timing/effect execution, transport, playback orchestration, and offline processing. |
| Music Domain Developer | `subagent` | `nes-domain`: canonical project/music data, commands, validation, codec, migrations, and domain-side event conversion. |
| GUI Developer | `subagent` | `chipcomposer-gui`: views, view models, application settings/presentation, and application-level routing through published APIs. |
| MIDI Specialist | `subagent` | `nes-midi`: MIDI protocol/device lifecycle, normalized event interpretation, timestamps/enqueue, and adapter tests. |
| Export/Driver Specialist | `subagent` | `nes-export`, export artifacts, driver-profile content/ABI mapping, provenance, and target-artifact checks. |
| QA & Verification Specialist | `subagent` | Independent verification planning/review, reproducibility, test/fixture provenance, and discrepancy reporting. Not product or release approver. |

These roles follow the **proposed** architecture in `docs/06-system-architecture.md`, `docs/14-agent-work-breakdown.md`, and `docs/16-api-contracts.md`. Those documents and their status labels remain controlling; this correction does not approve their proposed workspace, APIs, crates, dependencies, or gated choices.

## Ownership reconciliation with project authority

The proposed role split does **not** silently supersede `docs/14-agent-work-breakdown.md`. Three source conflicts are now explicitly recorded: `docs/14` assigns `nes-hardware` table ownership to the Hardware Specialist; assigns architecture documents, integration, and contract-breaking merges to the Software Architect; and includes the app-routing adapter in MIDI ownership. This proposal instead separates hardware evidence from table implementation, Orchestrator workflow from Rust Architect technical review, and GUI routing from MIDI device/event integration. The full conflict matrix and proposed source-document wording are in [the final remediation report](../agents-corrections/01-final-findings-remediation.md).

The recommended allocations are proposals only. Human approval of the role reassignment and subsequent controlled alignment of the identified `docs/14` sections are required before implementation. If the human does not approve a proposed reassignment, the ten-profile design must be revised to conform; `docs/14` is not overridden by this report.

## Separation of workflow and technical architecture

- **Orchestrator:** owns the workflow. It decomposes requests, assigns one owner per task and path, tracks dependencies/progress, packages context, coordinates integration, escalates conflicts, and presents approval requests to the human. It may identify that a technical review is needed, but must not substitute its own specialist judgment for that review.
- **Rust Architect:** owns the quality of Rust-architecture analysis: crate/module and API boundaries, ownership/borrowing, concurrency/thread-safety, dependency and error architecture, and cross-component compliance. It supplies evidence, risks, and alternatives to the Orchestrator; it does not run the task graph, assign owners, coordinate sessions, approve a contract, or make an ADR decision.
- **Handoff:** the Orchestrator sends a scoped review request when a task crosses a crate/API boundary, changes a shared contract/dependency, raises concurrency/RT/unsafe/FFI questions, or creates an architectural conflict. The Architect returns findings and a specific human decision needed. The Orchestrator manages follow-up and asks the human; the human is final authority.

## Corrected cross-agent boundaries

1. **Hardware tables:** Hardware Research owns technical meaning, citations, revision scope, and expected behavior. The APU/Output Specialist is the sole proposed software owner of compatibility-table implementation under `nes-hardware`; it implements only approved, source-backed values. Hardware Research reviews semantic correctness, the Rust Architect reviews code/API architecture when relevant, and QA independently checks evidence/tests. `nes-domain` validation consumes the one canonical table contract through the `nes-hardware` public interface; it does not copy tables. This role split is a proposal that must be reconciled with `docs/14-agent-work-breakdown.md` before implementation.
2. **APU/Output/Sequencing:** the APU/Output Specialist owns APU register/cycle/render behavior and output-device adaptation. The Sequencing Specialist owns musical timing and the engine-side playback context/controller contract. The Sequencing Specialist proposes the engine-side interface; it implements the engine side, while APU/Output implements the adapter side. Both review compatibility; the Rust Architect reviews shared-contract architecture; human approval is required before changing a proposed shared contract. `docs/16-api-contracts.md` remains a proposal, not an implemented or approved API.
3. **MIDI:** MIDI Specialist owns OS protocol/device integration and conversion of wire messages to normalized timestamped MIDI events. GUI owns application-level source/channel/instrument routing, preview-versus-recording selection, settings UI, and presentation. Music Domain owns conversion/validation into canonical domain commands/events. Sequencing owns the engine clock/playback-position side of any timing contract. Timestamp calibration and quantization policy remain a design dependency; no specialist may invent it.
4. **Other boundaries:** Domain owns musical truth; GUI projects it and calls published commands. Sequencing owns canonical compiler/effect execution; Export reuses it and owns artifact encoding/driver mapping. Hardware Research supplies facts, not implementation approval. Rust Architect reviews cross-component contracts; each contract's named owner drafts it; QA checks evidence, not requirements or acceptance thresholds.

## Governing invariants

- The desktop application remains Rust-first; 6502 runtime code, if approved, is a separate target artifact.
- NES Audio Core and NES Music Domain remain headless and GUI-independent. `nes-apu` does not import songs, GUI, filesystem, or device code.
- Base APU scope remains Pulse 1, Pulse 2, Triangle, Noise, and DMC; expansion audio is outside v1.
- Hardware behavior, emulation/render policy, driver limitations, product policy, and evidence are separate claims.
- APU-cycle-to-PCM rendering, source-WAV-to-DPCM conversion, and device-format adaptation remain in their documented layers.
- Export reuses the canonical engine compiler; it does not create a competing interpretation.
- QA reports evidence status and discrepancies. It does not define requirements, hardware truth, acceptance thresholds, licensing, or final product/release acceptance.
- FamiStudio Sound Engine 4.5.4 remains a candidate only. Technical/architectural evaluation, legal/licensing review, and explicit human approval are cumulative gates.

## OpenCode security and compatibility summary

Installed OpenCode reports v2.4.3. Local inspection found only built-in agent profiles, no project `.opencode/agents/` or project config, a global schema-only config, and no configured MCP servers. The five existing project Skills are present under `.opencode/skills/`. The v2.4.3 tagged source/schema and CLI help confirm custom-agent permission rules, distinct direct-edit and shell controls, and `--auto` behavior; this is capability inspection, not a test of custom effective permissions.

The V2 permission system is ordered and agent-specific rules can restrict direct tools, but the default base policy is permissive unless overridden. `edit` covers edit/write/patch; it does **not** prevent shell side effects. Shell commands run with host-user authority. Command matching/scanning and inferred external-directory checks are useful controls, not a filesystem sandbox. A `grep` permission matches the requested regular expression, not its `path`; it cannot enforce path-scoped search. The mandatory deny-first gate in [03](03-permissions-and-parallelism.md) requires restricted profile creation, effective-policy inspection, disposable tests, independent evidence review, explicit human approval, and incremental enablement before operational writes.

Native child sessions start with fresh context and use their own permissions; the parent selects the child profile but does not pass its effective permissions as a restrictive subset. OpenCode does not automatically create/assign a per-child worktree, task graph, file lock, merge queue, or correctness oracle. See [05](05-opencode-implementation-blueprint.md) for verified and untested behavior.

## Decisions and limitations still open

- Human approval of this ten-profile design and its future implementation.
- Human decision and controlled `docs/14-agent-work-breakdown.md` alignment for all three proposed ownership changes: hardware-table implementation, Orchestrator/Rust Architect split and contract integration, and GUI/MIDI application routing.
- Completion of the mandatory deny-first permission stages and explicit human approval before any operational write access. No profile permission test has been run.
- Human approval of architecture/API contracts in `docs/06`, `docs/16`, and applicable ADRs before implementation.
- Engine/output contract details, timestamp calibration/quantization policy, model IDs, `default_agent`, and any future permissions/worktree policy.
- Existing project decisions remain open independently: workspace approval, APU/GUI candidates, OS/device matrix, accuracy/performance policy, MIDI timing, project license, and driver/strict-export gates.

`AGENTS.md` §L (“Skills and Specialized Agents”) has an outdated first bullet saying project-local Skills were not found “at last inspection.” Five Skills now exist; no project agent definitions were found. This task does not edit `AGENTS.md`; record a separate controlled correction before relying on that historical line.

## Sources inspected

The seven original design reports and seven independent audit reports; `AGENTS.md`; all five existing Skills; `docs/06`, `docs/09`, `docs/12`–`docs/18`, `docs/README.md`, and the relevant MIDI requirements; local OpenCode v2.4.3 help/debug output; and official OpenCode V2 Agents, Permissions, Tools, Skills, Models, Config, and Policies documentation. No agent or configuration was created or tested.
