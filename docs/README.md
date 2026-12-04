# ChipComposer Technical Blueprint

This directory is the research, product, hardware, UX, Rust architecture, verification, and delivery blueprint for **ChipComposer**. A first headless prototype now exists under `crates/`; see [Implementation Status](implementation/README.md). The numbered specifications remain the written baseline and are not approved merely because implementation exists.

**Research baseline:** 2026-12-01  
**Primary implementation language:** Rust (mandatory)  
**Repository starting point:** greenfield except for the root README; a first headless prototype now exists under `crates/`. A supplied visual reference became available during the review at `assets/a_wide_screenshot_of_a_dark_themed_music_tracker_d.png`; it remains unchanged and informs the UX direction.

## 1. Recommended reading order

1. [Product Vision](00-product-vision.md) — purpose, users, scope, non-goals, success criteria.
2. [Hardware Research](01-hardware-research.md) — cited NESdev behavior and hardware/product distinctions.
3. [Existing Solutions](02-existing-solutions-analysis.md) — FamiTracker, 0CC-FamiTracker, FamiStudio, DefleMask.
4. [System Architecture](06-system-architecture.md) and [Rust Technology Stack](18-rust-technology-stack.md) — component boundaries and selections.
5. [Domain Model](07-domain-model.md), [Project Format](08-project-format.md), [API Contracts](16-api-contracts.md) — shared implementation contracts.
6. [Audio Engine](09-audio-engine-specification.md), [Hardware Validation](10-hardware-validation-specification.md), [Export](11-export-specification.md) — engine/target specifications.
7. [Functional](03-functional-requirements.md) and [Non-functional Requirements](04-non-functional-requirements.md), [UX/UI](05-ux-ui-specification.md) — product acceptance and interaction details.
8. [Testing](12-testing-strategy.md), [Roadmap](13-development-roadmap.md), [Agent Work Breakdown](14-agent-work-breakdown.md) — execution and release gates.
9. [Risks/Open Questions](15-risks-and-open-questions.md) and [ADRs](17-architecture-decision-records.md) — uncertainties, alternatives and decision rationale.

## 2. Document index

| File | Purpose | Primary consumers |
|---|---|---|
| `00-product-vision.md` | Product identity, users, scope, hardware/software layers and mandatory success milestones | All agents/product |
| `01-hardware-research.md` | Exact APU channels/timers/counters/DMC/DMA/frame/mixer behavior with NESdev citations and uncertainties | Hardware, audio, validation, QA |
| `02-existing-solutions-analysis.md` | Verified workflows/exports/architecture/licenses of four existing tools and adoption opportunities | Product, UI, export, architect |
| `03-functional-requirements.md` | Stable requirement IDs for song/pattern/roll/instruments/audio/validation/MIDI/export/project | All implementation and QA |
| `04-non-functional-requirements.md` | Measurable/provisional latency, determinism, performance, reliability, platform and Rust safety requirements | Architect, audio, UI, QA |
| `05-ux-ui-specification.md` | Information architecture, wireframes, reusable components, workflows, shortcuts and accessibility | UI, domain, product |
| `06-system-architecture.md` | Eight-crate workspace, dependency/thread/data diagrams, RT callback and mocking boundaries | Architect and all developers |
| `07-domain-model.md` | Entities/relationships, illustrative Rust types, arrangement/timing/instrument/sample/validation invariants | Domain, engine, export, UI |
| `08-project-format.md` | `.chipcomposer` JSON+ZIP/assets, versioning/migrations, integrity/security/atomic save and presets | Domain, QA, export |
| `09-audio-engine-specification.md` | APU reuse strategy, channels, sequencing/transport, mixer/render/RT/offline/device behavior | Audio, engine, QA |
| `10-hardware-validation-specification.md` | Composer/Strict behavior, stable rule catalogs, provenance, incremental analysis and remediation | Hardware, domain, engine, UI |
| `11-export-specification.md` | WAV/NSF/game/DMC/MIDI formats, driver strategy, ABI/layout and independent verification | Export, engine, QA |
| `12-testing-strategy.md` | Unit/property/integration/reference/audio/RT/GUI/export tests and production gates | QA and every owner |
| `13-development-roadmap.md` | Audio-core-first phases, dependencies, parallel workstreams and six mandatory milestones | Product, architect, all agents |
| `14-agent-work-breakdown.md` | Roles, crate/contract ownership, dependency matrix, integration sequence and conflict controls | Architect and agent coordinators |
| `15-risks-and-open-questions.md` | Risk mitigations, assumptions, human decisions and technical investigation questions | Product, architect, owners |
| `16-api-contracts.md` | Public Rust APIs/data semantics, commands/events, RT contracts, mocks and driver ABI | All implementation agents |
| `17-architecture-decision-records.md` | Major decisions, alternatives, consequences and provisional selection gates | Architect and reviewers |
| `18-rust-technology-stack.md` | Researched egui/Iced/Slint, CPAL, MIDI, RT, persistence/testing and native Rust APU options | Architect, UI, audio, MIDI |

## 3. Document relationships

```mermaid
flowchart TB
    V[00 Vision] --> H[01 Hardware]
    V --> E[02 Existing solutions]
    H --> F[03 Functional requirements]
    E --> F
    F --> U[05 UX/UI]
    F --> N[04 Non-functional]
    H --> A[06 Architecture]
    N --> A
    T[18 Rust stack] --> A
    A --> D[07 Domain model]
    A --> C[16 API contracts]
    D --> P[08 Project format]
    D --> AU[09 Audio engine]
    H --> AU
    H --> HV[10 Hardware validation]
    D --> HV
    AU --> X[11 Export]
    HV --> X
    C --> QA[12 Testing]
    AU --> QA
    X --> QA
    QA --> R[13 Roadmap]
    R --> W[14 Agent work]
    ADR[17 ADRs] -. decisions .-> A
    Q[15 Risks/open questions] -. gates .-> R
```

## 4. Stable vocabulary

- **APU:** original base NES audio hardware; expansion audio is excluded from v1.
- **Hardware rule:** documented APU/CPU behavior with NESdev provenance.
- **Emulation/render policy:** deterministic reset, band limiting, resampling, output filter or comparison choice.
- **Driver rule:** restriction/ABI/data semantics of a selected 6502 sound engine.
- **Product policy:** editor preference such as conservative audible range or chord assignment.
- **Tick:** one engine/driver music update; not automatically an APU frame-counter tick.
- **Strict Target:** compatibility with the selected hardware profile and selected driver; a driver limitation is not an APU limitation.
- **Pattern:** channel-specific reusable row-event stream referenced by an order cell.
- **Snapshot:** immutable compiled playback state prepared outside the audio callback.
- **Strict:** representable by the selected hardware+driver+target; hardware-valid quirks may remain warnings.
- **NSF:** executable 6502 music program plus data and 128-byte header, not generic note data or a patched game.
- **Game integration:** driver-specific data/source/ABI/memory/banking/cycle contract for a developer-controlled build.

## 5. Contract change policy

Requirement IDs, rule IDs, domain schema, public APIs, effect semantics and driver ABIs are shared contracts. Implementation agents must not independently redefine them. A contract change requires:

1. an ADR or update to an existing ADR;
2. update of affected docs and mocks/fixtures in the same change;
3. review by contract owner and dependent module owners;
4. migration/compatibility plan and headless integration tests;
5. revalidation of dependent roadmap gates.

Provisional technology selections are explicitly gated in [ADRs](17-architecture-decision-records.md) and [Risks](15-risks-and-open-questions.md). Hardware statements are not provisional design preferences; where documentation conflicts or revisions differ, the uncertainty is identified in [Hardware Research](01-hardware-research.md).
