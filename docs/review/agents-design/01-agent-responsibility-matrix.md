# ChipComposer — Agent Responsibility Matrix

**Status:** corrected role and ownership proposal only. No role approves or supersedes project contracts. All crate paths below are proposed paths, not a claim that the workspace exists.

## Ten profiles and boundaries

### 1. ChipComposer Orchestrator — `primary`

- **Owns:** task intake/decomposition, task contracts, delegation, dependencies, file ownership, progress/status, integration plan, conflict escalation, and requesting human approval.
- **Must not own:** specialist technical judgment, Rust architecture approval, contract authorship by default, product/hardware/license decisions, or specialist implementation paths.
- **Writes:** none by default. A human may authorize an exact document/integration path as a separate task, but the Orchestrator is not the routine implementation owner.
- **Skills:** `chipcomposer-rust-architecture` for status-aware routing; other Skills only for a specific handoff. A Skill is guidance, not authority.

### 2. Rust Architect — `subagent`

- **Owns:** Rust crate/module boundaries, public/internal API review, dependency direction/evaluation, ownership/borrowing strategy, concurrency and thread-safety, error architecture, architecture compliance, and technical review of cross-component contracts.
- **Must not own:** task decomposition, delegation, progress tracking, integration coordination, user approval, product/domain/hardware truth, or unilateral ADR/API approval.
- **Writes:** read-only by default. An ADR/API proposal may be drafted only with explicit human authorization and an exact path; it remains a proposal.
- **Skills:** required `chipcomposer-rust-architecture`; load `chipcomposer-realtime-audio`, `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, or `chipcomposer-audio-verification` only when the reviewed boundary needs that specialty.

### 3. Hardware Research Specialist — `subagent`

- **Owns:** source-led base-APU behavior, NESdev/source provenance, NTSC/PAL and revision scope, uncertainties, and proposed hardware expectations/trace cases.
- **Must not own:** hardware-table code, domain/engine semantics, renderer policy, driver capabilities, product policy, or final independent test verification.
- **Writes:** task-specific research output only at an explicitly assigned location; no default edits to specifications, ADRs, or Skills.
- **Skills:** required `chipcomposer-nes-apu-hardware`; conditional `chipcomposer-audio-verification` for evidence selection and `chipcomposer-rust-architecture` for a shared-contract/status issue.

### 4. NES APU/Output Specialist — `subagent`

- **Owns:** sole proposed code ownership for `nes-hardware` compatibility-table implementation, plus `nes-apu` and `nes-audio-output`: APU state/render behavior, output adaptation, callback/resource boundaries, and device recovery.
- **Must not own:** source interpretation as the final hardware authority, musical scheduling/compiler semantics, domain schema, GUI, or driver/game CPU claims.
- **Contract split:** implements only values/rules backed by reviewed hardware evidence and approved contracts. Hardware Research reviews semantic correctness; Sequencing reviews engine compatibility; Rust Architect reviews API/architecture; QA independently reviews evidence.
- **Skills:** `chipcomposer-nes-apu-hardware` for APU behavior; `chipcomposer-realtime-audio` for callback/device work; `chipcomposer-audio-verification` for trace/PCM/RT claims; `chipcomposer-rust-architecture` for shared API/dependency changes.

### 5. Sequencing Specialist — `subagent`

- **Owns:** `nes-engine`; canonical project-to-timeline compiler, tick/effect execution, transport, seek/snapshot semantics, playback context/controller contract, and headless offline processing.
- **Must not own:** APU register implementation, domain schema/codec, device adaptation, GUI policy, or a competing exporter compiler.
- **Contract split:** proposes and implements the engine side of the proposed Engine/Output boundary; Output consumes it. Hardware and Domain reviewers cover their respective semantics.
- **Skills:** conditional `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, and `chipcomposer-audio-verification`; `chipcomposer-rust-architecture` for cross-crate/API changes.

### 6. Music Domain Developer — `subagent`

- **Owns:** `nes-domain`; canonical project/music entities, commands/transactions, validation, project/preset codec, migrations, and conversion of interpreted application input into canonical commands/events.
- **Must not own:** APU state/register behavior, tick/effect execution, GUI view state, native MIDI callbacks, device state, or driver runtime code.
- **MIDI boundary:** owns canonical validation/conversion after the application has selected a route and supplied an approved timing/quantization result. It does not decide the routing or timestamp policy.
- **Skills:** required `chipcomposer-music-domain`; conditional Rust Architecture for shared APIs/formats, Hardware for chip-derived validation, Audio Verification for audio/compiler fixtures.

### 7. GUI Developer — `subagent`

- **Owns:** `chipcomposer-gui`; widgets, view models, interaction/accessibility, application controller/wiring, app-level MIDI routing, and configuration/presentation for audio/MIDI devices and routing options.
- **Must not own:** canonical music rules/events, hardware tables, APU/engine internals, MIDI protocol callbacks, exporter layouts, or GUI types in headless APIs.
- **MIDI boundary:** selects configured source/channel/instrument route and preview-versus-recording action, then calls published Domain/Engine APIs. Does not invent mapping, quantization, or event semantics.
- **Skills:** none by default; conditional `chipcomposer-music-domain`, `chipcomposer-rust-architecture`, `chipcomposer-realtime-audio`, `chipcomposer-nes-apu-hardware`, and `chipcomposer-audio-verification` only for the touched boundary.

### 8. MIDI Specialist — `subagent`

- **Owns:** `nes-midi`; OS device enumeration/lifecycle, protocol message interpretation into normalized timestamped events, bounded callback timestamp/enqueue, and adapter/mock tests.
- **Must not own:** GUI routing/settings, canonical song truth, MIDI-to-domain conversion, clock calibration/quantization policy, APU access, or direct callback-to-audio behavior.
- **Skills:** `chipcomposer-realtime-audio` for callback/queue work; conditional `chipcomposer-music-domain` for the event handoff, `chipcomposer-rust-architecture` for API changes, and `chipcomposer-audio-verification` for measured timing claims.

### 9. Export/Driver Specialist — `subagent`

- **Owns:** `nes-export`, artifact layouts/encoders, WAV/DPCM/MIDI/NSF/game packaging, driver profile content and ABI mapping, provenance, and independent artifact-verification adapters.
- **Must not own:** canonical compiler/effect semantics, domain truth, driver adoption approval, or claims beyond verified target scope.
- **Dependency:** consumes the Sequencing Specialist's canonical compiler/fixtures; driver capability content is distinct from hardware tables and domain-owned shared profile types.
- **Skills:** `chipcomposer-rust-architecture` for boundaries/gates and `chipcomposer-audio-verification` for parity/export evidence; conditional `chipcomposer-music-domain` and `chipcomposer-nes-apu-hardware`. FamiStudio's technical, legal/licensing, and human approval gates remain cumulative.

### 10. QA & Verification Specialist — `subagent`

- **Owns:** independent test/evidence review, reproducibility/provenance, discrepancy reporting, and narrowly assigned test-harness/fixture changes.
- **Must not own:** requirements, hardware truth, expected behavior alone, unapproved thresholds, production behavior, self-approval, licensing, product acceptance, or release approval.
- **Independence:** the implementer is not the sole verifier. Hardware expectations come from sourced evidence; QA checks traceability and execution. QA may not change a golden merely to remove a failure.
- **Skills:** required `chipcomposer-audio-verification` for APU/engine/RT/target or accuracy claims; conditional `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, `chipcomposer-music-domain`, and `chipcomposer-rust-architecture` for the relevant evidence.

## Proposed file ownership (one writer per path)

| Proposed path / artifact | Sole implementation owner | Required reviewers / consumers |
|---|---|---|
| `crates/nes-hardware/**` compatibility table implementation | NES APU/Output Specialist | Hardware Research (semantic evidence), Rust Architect (API/architecture), Domain (Analyzer consumption), QA (independent tests) |
| Hardware source research and task evidence | Hardware Research Specialist; exact output path assigned per task | APU/Output, Domain, Export, QA as relevant; never treated as approval |
| `crates/nes-apu/**`, `crates/nes-audio-output/**` | NES APU/Output Specialist | Hardware Research, Sequencing, Rust Architect, QA |
| `crates/nes-engine/**` | Sequencing Specialist | Domain, APU/Output, Export, Rust Architect, QA |
| `crates/nes-domain/**` | Music Domain Developer | Sequencing, GUI, Export, Rust Architect, QA |
| `crates/chipcomposer-gui/**` | GUI Developer | Domain, Sequencing, MIDI, QA |
| `crates/nes-midi/**` | MIDI Specialist | GUI (routing consumer), Domain (conversion consumer), Sequencing (clock contract), QA |
| `crates/nes-export/**`, `driver/**` | Export/Driver Specialist (`driver/**` only after all gates) | Sequencing, Hardware Research, Rust Architect, QA, human licensing/target approval |
| `verification/**` and assigned test harness paths | QA & Verification Specialist | Relevant subject owner; Hardware reviews hardware provenance. QA does not solely verify its own fixture changes. |
| Architecture/API/ADR proposals | Contract owner drafts; Rust Architect reviews; Orchestrator coordinates | Affected specialists; human approves where required |
| Task graph, status and integration record | Orchestrator | Human and affected owners |

## Reconciliation with `docs/14-agent-work-breakdown.md`

The path and role assignments above remain proposals. They do not automatically replace existing project authority. The following three conflicts are explicitly disclosed; the complete matrix, technical rationale, proposed replacement descriptions, and approval requirements are in [the final remediation report](../agents-corrections/01-final-findings-remediation.md).

| Conflict | Existing `docs/14` assignment | Proposed ten-profile assignment | Status |
|---|---|---|---|
| Hardware tables | §§1–3 assign `nes-hardware`, hardware tables/types, and the shared table contract to the Hardware Specialist. | Hardware Research owns facts/evidence; NES APU/Output implements the sole canonical tables against approved evidence/contracts. | Proposed reassignment; human approval and controlled `docs/14` alignment required before table code. |
| Architect and integration | §§1–2 and 5–9 give the Software Architect architecture-document, integration, contract-stewardship, and contract-breaking merge responsibilities. | Orchestrator coordinates task workflow and integration; Rust Architect provides technical analysis/review; contract owners draft; the human approves gated decisions. | Proposed responsibility split; human approval and controlled `docs/14` alignment required. |
| MIDI routing | §§1, 3–5 include the app-routing adapter and event/timestamp mapping in MIDI ownership, with GUI/Engine as reviewers or consumers. | MIDI owns device/protocol integration and normalized timestamped events; GUI owns application routing/configuration; Domain owns canonical conversion; Sequencing owns the engine clock boundary. | Proposed reassignment; human approval and controlled `docs/14` alignment required. Timing/quantization policy remains open. |

Until the human resolves these discrepancies and the owner-controlled documentation is aligned, no implementation may rely on the proposed reallocation. If a reassignment is not approved, revise this proposal to conform; do not silently alter `docs/14`.

## Shared interface and cross-agent review rules

| Boundary | Proposer / contract owner | Implementation owners | Review and approval |
|---|---|---|---|
| Hardware tables → `nes-domain` Analyzer | Hardware facts from Hardware Research; public table contract owned by its approved contract owner | APU/Output implements the one canonical `nes-hardware` interface; Domain consumes it in validation | Hardware reviews meaning; Domain reviews consumer fit; Architect reviews public boundary; QA checks sourced tests; human approves contract changes |
| `nes-apu` ↔ `nes-engine` | APU/Output proposes APU operation contract; Sequencing owns engine scheduling contract | APU/Output implements APU side; Sequencing translates musical timing into calls/operations | Both owners review order/timing; Hardware reviews facts; Architect reviews shared API; QA verifies traces |
| `nes-engine` ↔ `nes-audio-output` | Sequencing Specialist proposes engine-side context/controller contract | Sequencing implements engine side; APU/Output implements output adapter | Both owners review compatibility; Architect reviews contract; RT Skill and QA guide/evaluate evidence; human approves contract changes |
| MIDI backend → app routing → Domain | MIDI owns normalized event boundary; GUI owns application routing contract; Domain owns canonical conversion | MIDI backend; GUI controller/configuration; Domain command conversion | Sequencing reviews clock dependency; Architect reviews cross-crate contract; QA checks event/timing evidence; unresolved policy goes to human |
| Engine → Export/Driver | Sequencing owns canonical compiler semantics; Export owns target encoding/ABI | Engine and Export implement only their sides | Engine/Export agree fixtures and parity; Hardware reviews hardware claims; Architect reviews API; QA independently verifies artifacts; human approves target/license gates |
| Domain → GUI | Domain owns commands/data; GUI owns projection and application interaction | Domain API; GUI view-model/interaction | Domain reviews meaning, GUI reviews usability, Architect reviews API if changed; human resolves product/UX policy |

The names in `docs/16-api-contracts.md` are proposed contracts, not new APIs approved by this matrix. A contract change has one accountable drafter, affected-owner reviews, Rust Architect review, explicit human approval when gated, and serialized edits to shared files.

If owners cannot resolve a compatibility mismatch from the approved contract and evidence, they record alternatives and impacts; the Rust Architect provides technical review; the Orchestrator pauses dependent work and presents the issue to the human. The human resolves approval-gated cross-component changes. Neither Architect nor Orchestrator may unilaterally freeze a disputed contract.

## Skills are knowledge guides, not authority

The exact project Skill IDs are `chipcomposer-audio-verification`, `chipcomposer-music-domain`, `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, and `chipcomposer-rust-architecture`. The matrix assigns them selectively above. OpenCode has no native Skills preload field: a permission allowlist makes a Skill available, while task instructions must request loading it. Availability or loading does not approve a contract; `AGENTS.md`, applicable current specifications, and approved ADRs remain authoritative.
