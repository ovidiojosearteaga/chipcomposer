# ChipComposer — Agent Responsibility Matrix

**Status:** design proposal only. Agent roles do not approve or supersede project contracts.

## Responsibility and ownership matrix

| Agent / mode | Owns and produces | Must not own | Typical input → output | Skills |
|---|---|---|---|---|
| **ChipComposer Orchestrator** / primary | Request classification; task graph and contracts; routing; conflict/approval escalation; integration checkpoints; concise delivery report | Unilateral architecture, ADR, product, dependency, license, or compatibility decisions; routine implementation of specialist-owned files | User goal + repository/status evidence → task packets, decision requests, integrated report | Required when status/contract boundaries matter: `chipcomposer-rust-architecture`. Conditional: any other Skill needed to judge a specific handoff. No default loading of all five. |
| **NES APU Specialist** / subagent | Source-led base-APU research; NTSC/PAL and register/channel facts; evidence class, citations, revision scope, uncertainty; proposed hardware expectations and trace cases | Musical/domain semantics, engine behavior, driver capabilities, renderer/product policy, setting architecture, or claims that a proposed interpretation authorizes a contract change | Bounded hardware question + source set → claim/evidence table, unresolved points, trace/test expectations | Required: `chipcomposer-nes-apu-hardware`. Conditional: `chipcomposer-audio-verification` for tests/evidence; `chipcomposer-rust-architecture` for shared contracts/status. RT and Music Domain Skills are not normal loads. |
| **Audio Core Developer** / subagent | If/when approved: `nes-apu` and `nes-audio-output`; channel/register state, DMC reader/output implementation, mixer/renderer, adapter, callback/resource ownership | Song/pattern semantics or compiler/effect execution; GUI; CPU instruction emulation as an assumed preview requirement; dependency or accuracy-profile approval | Approved APU/output contract + trace fixtures → focused Rust changes, tests, RT evidence, known limitations | Required for callback/queue/device work: `chipcomposer-realtime-audio`; required for APU behavior work: `chipcomposer-nes-apu-hardware`; conditional for trace/PCM/performance evidence: `chipcomposer-audio-verification`; Rust Architecture for API/dependency changes. Music Domain only for an actual boundary handoff. |
| **Sequencer/Engine Developer** / subagent | If/when approved: `nes-engine`; canonical project-to-timeline compiler; musical tick/effect execution; transport, seek, snapshots, headless offline and playback context | APU register implementation, domain schema/codec, GUI policy, competing exporter semantics, full CPU emulation without an approved requirement | Approved domain/APU contracts + song fixtures → compiler/engine changes, timeline/register traces, integration tests | Conditional by work: `chipcomposer-music-domain` for domain semantics; `chipcomposer-nes-apu-hardware` for translated hardware behavior; `chipcomposer-realtime-audio` for callback contexts/snapshots; `chipcomposer-audio-verification` for trace/block/parity claims; Rust Architecture for contract changes. Do not load all by default. |
| **Music Domain Developer** / subagent | If/when approved: `nes-domain`; canonical project entities, commands/transactions, invariant/validation logic, project/preset codec and migrations, headless fixtures | APU state/register behavior; musical effect execution; GUI selection/view models; device/backend details; trusted executable behavior supplied by a project file | Approved domain contracts + fixtures → domain changes, migration/round-trip/property tests, API notes | Required: `chipcomposer-music-domain`. Conditional: `chipcomposer-rust-architecture` for shared API/format/status; hardware Skill for chip-derived validation; Audio Verification when fixtures support audio/compiler claims. |
| **GUI Developer** / subagent | If/when approved: `chipcomposer-gui`; widgets, view models, keyboard/focus, accessibility, layout, user workflows, application wiring to published APIs | Canonical music rules, hardware tables, APU/engine internals, target exporter internals, GUI types in headless APIs | UX requirements + mocks/public APIs → GUI-only changes, keyboard/accessibility tests, mock state coverage | None by default. Conditional: `chipcomposer-music-domain` for edit/projection semantics; `chipcomposer-rust-architecture` for dependency/API boundaries; `chipcomposer-realtime-audio` for playback/device wiring; Hardware Skill for displaying factual values; Audio Verification only for an audio-facing acceptance claim. |
| **MIDI Integration Developer** / subagent | If/when approved: `nes-midi` adapter, device lifecycle, timestamp/enqueue behavior, mock input, routing integration under an approved event contract | Canonical song truth, APU implementation, GUI-owned state, independent timestamp policy decisions, or a direct MIDI callback-to-APU shortcut | Approved MIDI event/timestamp contract + mock → adapter/routing changes, bounded-callback tests, disconnect/queue-full evidence | None by default. Conditional: `chipcomposer-realtime-audio` for bounded callback/queue paths; `chipcomposer-music-domain` for mapping; `chipcomposer-rust-architecture` for adapter/API contracts; Audio Verification for measured timing/preview claims. Hardware Skill not normally needed. |
| **Export/Driver Developer** / subagent | If/when approved: `nes-export`, data encoders, WAV/DPCM/MIDI/NSF/game packaging, target manifests, driver profile content and ABI mapping | Reimplementing canonical compiler/effect rules; changing domain truth; declaring a provisional runtime approved; equating NSF with game ROM or APU-only estimates with game timing | Approved export contract + compiled fixtures + exact target provenance → export changes, independent artifact checks, loss/provenance reports | `chipcomposer-rust-architecture` for boundaries/gates; `chipcomposer-audio-verification` for export/parity evidence. Conditional: Music Domain for input semantics, Hardware for hardware-vs-driver claims. RT only for callback code (normally not). |
| **QA & Verification** / subagent | Independent review of tests/results; claim-to-evidence traceability; reproducibility/provenance; discrepancy reports; assigned test-only fixtures/harness updates | Solely approving its own test changes; changing production behavior to match one oracle; defining hardware truth, unapproved thresholds, release/license approval, or broad source rewrites | Implementation diff + acceptance contract → independent findings and pass/fail/not-run/blocked/out-of-scope matrix | Required for audio/APU/engine/RT/target claims: `chipcomposer-audio-verification`. Conditional: Hardware for expected behavior; RT for callback review; Music Domain for canonical fixtures; Rust Architecture for contracts/status. Routine GUI/domain tests need only the relevant subject context. |

## File ownership model for a future implementation

The paths below are **conditional ownership proposals**, following `docs/06` and `docs/14`; they are not authorization to create a workspace or crate:

| Area | Accountable specialist | Review/coordination |
|---|---|---|
| `nes-hardware` | NES APU Specialist | Audio Core + Domain + QA |
| `nes-apu`, `nes-audio-output` | Audio Core Developer | Hardware + Engine + QA |
| `nes-engine` | Sequencer/Engine Developer | Domain + Audio Core + Export + QA |
| `nes-domain` | Music Domain Developer | Engine + GUI + Export + Orchestrator |
| `chipcomposer-gui` | GUI Developer | Domain + Engine + QA |
| `nes-midi` | MIDI Integration Developer | Domain + Engine + GUI + QA |
| `nes-export`, `driver/` | Export/Driver Developer | Engine + Hardware + QA + human license/target review |
| verification corpus/acceptance harness | QA & Verification | Hardware provenance review; relevant implementation owners |
| ADR/API/architecture process | Orchestrator coordinates; relevant contract owner drafts | Affected specialists review; human approves where required |

`docs/16-api-contracts.md` and `docs/14-agent-work-breakdown.md` explicitly describe these interfaces as proposed. No agent owns another role's contract merely because it consumes it.

## Skill ownership and knowledge boundaries

| Skill ID | Instructional ownership | Not a substitute for |
|---|---|---|
| `chipcomposer-nes-apu-hardware` | Sourced base-APU facts, evidence classification, scope, uncertainty | APU implementation, product/driver policy, or formal hardware validation |
| `chipcomposer-realtime-audio` | Callback bounds, resource ownership, RT path review, device recovery | APU semantics, model choice, or proof of RT compliance |
| `chipcomposer-rust-architecture` | Rust boundaries, ADR/status checks, shared contract and dependency workflow | Human decision authority, domain semantics, or approval of a candidate |
| `chipcomposer-music-domain` | Canonical musical intent, domain invariants, validation/persistence | Engine execution, hardware state, or GUI state |
| `chipcomposer-audio-verification` | Test/evidence selection and reporting, trace-before-PCM, reproducibility | Expected hardware truth, unapproved thresholds, or all QA work |

Skill loading is task-specific. Existing Skill bodies point agents to the canonical specifications; do not paste hardware tables, API definitions, schema, complete test matrices, or Skill text into agent prompts. Additional authoritative knowledge stays in `docs/01`, `docs/03`–`docs/18`, `AGENTS.md`, and the source/research reports.

## Overlap and omission analysis

- **Rust Architect vs Orchestrator:** substantial overlap in decomposition, interface coordination, ADR/status checking, and integration. Fold the process role into the Orchestrator; route specialized contract questions to affected owners and human approval. The Rust Architecture Skill supplies reusable procedure.
- **Hardware vs Audio Core:** hardware establishes sourced expectations; Audio Core implements only against an approved contract. Hardware review is not an implementation sign-off.
- **Audio Core vs Sequencer:** keep them split: register/APU/render/device mechanics versus musical tick/effect/compiler semantics. Do not merge them through the generic phrase “audio engine.”
- **Domain vs GUI:** domain owns canonical data/commands and validation; GUI owns projection and interaction. GUI cannot define additional music truth.
- **Engine vs Export:** the engine owns canonical compilation. Export calls/reuses it and owns artifact encoding/layout; it does not create a second interpretation.
- **MIDI vs Domain/Engine/GUI:** MIDI owns the native adapter and event transport. Mapping to canonical commands and audio preview must use the approved domain/engine interfaces.
- **QA vs implementers:** QA is independent of the change author for verification, but it does not define requirements. Human acceptance remains separate.
- **Missing in the six-specialist proposal:** a distinct sequencer/engine owner and an export/driver owner. Both are explicitly separated in `docs/14`; combining either with domain/UI or lower-level APU code would blur primary contracts. MIDI is also a recurring standalone adapter boundary.
- **Not recommended as agents:** a generic Rust coder, one agent per crate, standalone GUI Skill, or autonomous “architect approval” bot. Those add routing/context cost without new authority or reusable technical knowledge.

## Human approval and escalation

All roles stop and ask the Orchestrator to obtain a human decision before changing architecture, public/shared APIs, domain/project formats, product scope, accepted compatibility guarantees, dependency/FFI/runtime selection, or governance/Skills. FamiStudio's three gates are cumulative. No role, including the Orchestrator and QA, may waive or satisfy the human-approval gate on the user's behalf.
