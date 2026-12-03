# Agent Count and Responsibility Review

## Summary

The proposal’s eight specialist areas reflect real, recurring project boundaries rather than arbitrary one-agent-per-crate slicing. The count is defensible **if profiles are invoked only when needed**. The principal count defect is not an excess specialist: it is the removal of the technical Rust Architect role while keeping the Orchestrator responsible for contract management and integration.

**Recommendation:** retain all eight proposed specialist lanes and restore Rust Architect as a ninth subagent. With the primary Orchestrator, the mature-system design has **10 profiles**. Do not reduce the count by combining responsibilities that need independent evidence or distinct public contracts. Avoid a “one agent for every task” assumption: persistent profiles are available on demand, not a requirement to use them all.

## Proposed roles reviewed

| Proposed role | Distinct responsibility? | Overlap / coordination cost | Audit assessment |
|---|---|---|---|
| **ChipComposer Orchestrator** | Yes: intake, task decomposition, dependencies, delegation, user escalation, integration coordination, final report. | Significant context aggregation and follow-up work; should not also be the only Rust architecture reviewer. | Retain as the sole primary coordinator. Keep source writes denied by effective permissions, including shell. |
| **NES APU Specialist** | Yes: source-led hardware facts, regional/revision scope, provenance, uncertainty, and expected traces. | It is described mainly as research, but the file matrix makes it accountable for `nes-hardware`. | Retain, but define it as **Hardware Research and Tables** if it owns implementation of shared constants/rule metadata. Do not let research alone approve a contract or become the only test verifier. |
| **Audio Core Developer** | Yes: APU state/rendering and the device/RT adapter boundary. | The `nes-audio-output` crate consumes Engine interfaces owned by another specialist; this demands a named interface handoff and review. APU behavior and device callbacks also need different Skills. | Retain. Distinguish APU implementation from output-adapter implementation in task packets; route Engine API changes to the Engine owner and Architecture reviewer. |
| **Sequencer/Engine Developer** | Yes: canonical project-to-timeline compiler, musical timing/effect execution, transport, seek, snapshots, and offline processing. | High coupling to Domain, APU, Output, and Export; task dependencies must be explicit. | Retain separately from APU and Export. `docs/06`, `docs/14`, and `docs/16` make engine semantics a distinct responsibility and require Export to reuse the compiler. |
| **Music Domain Developer** | Yes: canonical stored project truth, commands, validation, codec, migrations. | GUI, MIDI, Engine, and Export all consume its contracts. | Retain. The GUI/MIDI agents must not make canonical musical meaning locally. |
| **GUI Developer** | Yes: views, interaction, accessibility, view models, and application wiring. | “Application wiring” reaches Domain, Engine, Output, MIDI, and Export. Product/UX decisions remain human-owned. | Retain. Use frozen interfaces/mocks for parallel work; do not assign UX policy or business rules to the GUI role. |
| **MIDI Integration Developer** | Yes: OS adapter lifecycle, timestamps, bounded capture, and input mapping integration. | The adapter’s event capture is distinct from app-level mapping/recording/quantization. The proposal names “approved routing integration” but no single owner for that application layer. | Retain as a recurring adapter boundary. Explicitly assign routing and recording between GUI/application orchestration and Domain/Engine contracts before those tasks. |
| **Export/Driver Developer** | Yes: target ABI/data layout, artifact encoding, provenance, and driver-specific compatibility. | Depends on Engine’s canonical semantics and Hardware’s facts; strict export has technical, evidence, and human licensing gates. | Retain separately. Do not merge with Engine or QA; this avoids competing compiler semantics and self-verification. |
| **QA & Verification** | Yes: independent review of requirements-to-evidence, tests, reproducibility, and discrepancies. | Very broad subject area: hardware, DSP, RT, GUI, MIDI, persistence, export, and platform/device evidence. It does not own the underlying truth or acceptance policy. | Retain as a review role, with scope assigned per task. “Acceptance” means evidence status, not requirement creation, release approval, or human acceptance. |

## Missing role: Rust Architect

`docs/14-agent-work-breakdown.md` explicitly assigns a **Software Architect** responsibility for crate boundaries, public APIs, dependency direction, ADR/change control, and integration. The proposal replaces that role with an Orchestrator whose remit is process coordination and who has no technical decision authority. Those are different kinds of work. A Rust Architect can evaluate module/API shape, ownership and borrowing, `Send`/`Sync` implications, concurrency, error boundaries, crate/dependency direction, and architecture fit—then provide a recommendation for the human decision-maker. Lack of final authority is not lack of value.

The Rust Architecture Skill is useful instruction, not a substitute for technical review or ownership. It contains no persistent agent execution, no independent analysis, and no authority. The architect role can be consulted only on cross-crate/API/dependency/RT boundaries, so it need not add overhead to routine local tasks.

## Specialist boundary assessment

- **APU/output vs sequencing:** correctly separate APU register/cycle/render and output-device/RT responsibilities from musical tick/effect/compiler semantics. Do not merge them through the umbrella term “audio engine.” Clarify that the Engine owns shared `EngineContext`/controller contracts while the output owner implements the adapter against them.
- **Domain vs MIDI:** correctly keep the MIDI callback/adapter out of canonical project truth. Clarify who owns MIDI-to-domain-command mapping, quantization/recording, and clock-to-playback policy. `docs/16-api-contracts.md` leaves mapping in application/domain operations, and the agent matrix should not imply the MIDI agent independently chooses timestamp policy.
- **Engine vs Export:** correctly keep one canonical compiler in Engine; Export owns encoding, layout, driver mappings, and artifact validation. Engine/Export must share frozen fixtures and parity criteria.
- **GUI vs Domain:** correctly put canonical events, commands, and validation in Domain and projections/interactions in GUI. The GUI can orchestrate published APIs but cannot add a second rules engine.
- **Hardware Research vs implementation:** source-led expectations should be independent of implementer confirmation. However, the proposed file matrix assigns `nes-hardware` to a research-only role. Either make the role explicitly accountable for implementing approved sourced tables/types or assign that implementation to a named code owner; retain independent QA of expected behavior.

## Smaller-architecture comparison

An aggressively reduced set of five or six broad profiles would save profile maintenance but force high-risk combinations: APU with sequencer, Engine with Export, Domain with GUI/MIDI, or implementation with QA. These combinations weaken independent verification and make shared contracts harder to police. They are not recommended as the steady-state design.

A practical lean alternative is **phased availability**: initially define/use only Orchestrator, Rust Architect, Hardware Research, and QA for the documentation/research phase; add or enable implementation specialists when approved code and contracts exist. That reduces near-term configuration and prompt maintenance without pretending responsibilities have merged. At full development scale, use the 10-profile matrix in [06](06-final-assessment-and-recommendations.md).

## Sources

`docs/review/agents-design/00-executive-architecture.md`, `01-agent-responsibility-matrix.md`, `docs/06-system-architecture.md`, `docs/14-agent-work-breakdown.md`, `docs/16-api-contracts.md`, `docs/13-development-roadmap.md`, and the five existing project Skills.
