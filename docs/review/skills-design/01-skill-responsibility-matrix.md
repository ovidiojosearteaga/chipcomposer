# ChipComposer — Skill Responsibility Matrix

**Status:** proposed design. The matrix assigns instructional ownership only; it does not change crate, agent, or specification ownership.

## 1. Responsibility boundaries

| Skill | Owns | Explicitly does not own | Trigger when |
|---|---|---|---|
| `chipcomposer-nes-apu-hardware` | NESdev-backed base-APU facts; NTSC/PAL and register/channel behavior; separation of hardware facts from emulation, driver, and product policy; uncertainty and citation practice. | Product musical rules, sequencing/effects, driver capabilities, renderer choices, RT architecture, or declaring a candidate emulator accurate. | Changing/reviewing hardware tables, APU behavior, hardware diagnostics, channel representation, accuracy claims, or a test whose expected result depends on hardware facts. |
| `chipcomposer-realtime-audio` | RT callback limits; bounded processing and queue reasoning; off-RT preparation/reclamation; ownership handoff; canonical mono-frame/device adaptation boundary; device recovery; RT review procedure. | APU semantics, music timing, choosing a backend/dependency, general performance targets, or proving hardware accuracy. | Touching the callback, engine RT context, command/event queues, snapshot replacement, audio output adapter, variable callback formats, or device loss/reconfiguration. |
| `chipcomposer-rust-architecture` | Rust as the primary desktop implementation language; dependency direction and headless boundaries; status-aware decision and ADR/contract workflow; dependency/unsafe/FFI review procedure; cross-module change control. | Domain schema semantics, NES technical facts, callback test implementation, choosing unapproved dependencies, or granting approval. | Architecture/API/crate/dependency changes, integration across owners, shared contract changes, unsafe/FFI proposals, or ambiguity about approval status. |
| `chipcomposer-music-domain` | Canonical musical document model and invariants; commands/transactions/history; pattern reuse and monophony; groove/loop position semantics; validation provenance; project/preset persistence and migration boundaries. | APU state/register behavior; execution of effects and tick schedules; GUI widgets/view state; driver-specific behavior beyond consuming an injected profile. | Editing domain entities, commands, validation, tracker/piano-roll semantics, project format/migrations, presets, or model-level tests. |
| `chipcomposer-audio-verification` | Test selection, deterministic fixture provenance, evidence recording, digital-trace-first comparison, renderer regression, block-size equivalence, RT allocation/deadline evidence, and direct-engine/target parity reporting. | Defining expected hardware behavior, setting unapproved budgets/tolerances, changing implementation contracts, declaring a provisional driver approved, or owning every UI/domain test. | Adding/reviewing APU, engine, audio, RT, reference, golden, export-parity, or performance tests; reporting an accuracy or determinism claim. |

## 2. Cross-cutting handoffs

| Work item | Primary Skill | Consult another Skill when | Boundary / handoff |
|---|---|---|---|
| Add a pulse, triangle, noise, DMC, frame, or status behavior | NES APU Hardware | Audio Verification for traces; RT Audio if callback path changes | Hardware Skill establishes sourced expected behavior. Implementation remains in its project-owned layer; verification records evidence. |
| Change an APU-only timing assumption or discuss DMC timing risk | NES APU Hardware | Audio Verification; Rust Architecture if scope/API changes | Separate documented APU behavior from CPU/driver/game scheduling. Never extrapolate game safety from an APU-only model. |
| Change callback processing, ownership, queue capacity, or snapshot retirement | Real-Time Audio | Rust Architecture for interface/dependency changes; Audio Verification for proof | RT Skill defines safe review questions; test Skill selects allocation, queue, block, deadline, and device tests. |
| Change audio output format or device recovery | Real-Time Audio | Audio Verification; Rust Architecture if public contract changes | Engine canonical output stays mono `i16`, one value per frame; device mapping belongs to the adapter unless an approved contract says otherwise. |
| Change notes, events, patterns, effects as stored data, or project edits | Music Domain | Rust Architecture for shared API/format changes; Hardware for hardware constraints | Domain owns stored intent and structural constraints; engine execution semantics remain elsewhere. |
| Add/modify a domain diagnostic | Music Domain | NES APU Hardware for hardware provenance; Audio Verification for rule tests | Keep primary provenance layer and stable rule/contract references; do not relabel driver or product restrictions as hardware facts. |
| Change compiler, effect execution, register timeline, seek, or direct/export semantics | Rust Architecture | Music Domain for inputs; Hardware for APU facts; Audio Verification for parity | Domain model is input; engine semantics are not duplicated in GUI/export. The canonical compiler and parity gate remain as documented. |
| Make or review an accuracy/determinism/performance claim | Audio Verification | Hardware for the claim's expected behavior; RT for callback safety | Claim only what the fixture, environment, tool versions, and comparison policy demonstrate. |
| Driver/NSF/game integration or target profile work | Rust Architecture | Domain for driver-neutral data; Hardware for APU meanings; Audio Verification for mapping/parity/provenance | All skills must retain provisional driver status and explicit human/license gates. No Skill authorizes production use. |
| GUI projection or UI workflow | Music Domain | Rust Architecture for dependency direction; RT for playback adapter boundaries | UI consumes domain/engine APIs; it does not own domain truth, hardware tables, or APU behavior. No dedicated GUI Skill is proposed. |

## 3. Overlap resolution rules

1. **Hardware fact versus musical policy:** `chipcomposer-nes-apu-hardware` points to `docs/01-hardware-research.md`; `chipcomposer-music-domain` points to the relevant domain or functional contract. If a concern is genuinely mixed, preserve both layers in diagnostics rather than forcing one owner to absorb the other.
2. **RT invariant versus verification:** `chipcomposer-realtime-audio` states what the callback is permitted to do and how to inspect ownership. `chipcomposer-audio-verification` states which tests/evidence demonstrate compliance. Neither claims the other’s responsibility.
3. **Architecture versus domain API:** `chipcomposer-rust-architecture` controls the process and boundaries of a shared-contract change. `chipcomposer-music-domain` explains the canonical domain semantics. Contract edits still require the authorization and traceability required by project instructions.
4. **Driver limits versus APU limits:** Hardware Skill covers APU facts; domain/architecture cover driver profile usage and contract boundaries; verification covers parity. Keep the driver layer distinct and provisional where applicable.
5. **One test does not imply one owner:** a test can require a domain fixture, hardware reference, RT harness, and verification evidence. Skills give complementary instructions; crate and agent ownership continue to come from approved project decisions, not from Skill loading.
6. **No default all-Skills load:** use the most specific Skill first and load another only when the task crosses that boundary. The root `AGENTS.md` remains the global rule source.

## 4. Candidate disposition

| Initial candidate | Disposition | Reason |
|---|---|---|
| `nes-apu-hardware` | Retain; ID becomes `chipcomposer-nes-apu-hardware`. | Hardware facts have unique evidence/provenance needs and cannot be safely collapsed into generic audio engineering. |
| `realtime-audio-engineering` | Retain, slightly shorten ID to `chipcomposer-realtime-audio`. | RT safety and callback lifecycle need a dedicated trigger and actionable checklist; avoid naming it as general audio DSP. |
| `rust-architecture` | Retain; ID becomes `chipcomposer-rust-architecture`. | Status checks, boundary discipline, ADR handling, and Rust-specific integration cut across module roles. |
| `music-domain-modeling` | Retain, shorten ID to `chipcomposer-music-domain`. | Canonical musical semantics are distinct from APU register behavior and UI projections. |
| `audio-testing` | Retain the need, rename/refocus to `chipcomposer-audio-verification`. | “Testing” is too broad and suggests ownership of all QA; the defined specialty is deterministic, traceable audio/engine/RT/target evidence. |

No separate Skills are recommended for GUI implementation, MIDI, export, a particular APU library, or the 6502 driver. Those would create crate-level fragmentation or risk converting provisional choices into prescriptive instructions.
