# ChipComposer — Agent Skill Mapping

**Status:** proposed usage mapping only. No agents are created or configured by this document.

## 1. Principles

- Role names below come from the **proposed** ownership plan in `docs/14-agent-work-breakdown.md`; they are not existing agent definitions.
- Skills are available by relevance, not mandatory bundles. Do not preload all five Skills for every role or require a role to read a Skill body on unrelated work.
- Root `AGENTS.md` applies to every agent and remains the home of global project rules.
- Skill loading does not grant authority to edit another owner's contract, change an ADR, approve a dependency/license, or bypass a roadmap gate.
- A specialist agent can hold multiple Skills where a task genuinely crosses boundaries; maintain the module/contract owner split in the work-breakdown document.

## 2. Role-to-Skill mapping

| Proposed specialist role (`docs/14`) | Primary Skill(s) | Conditional Skills | Why / boundary |
|---|---|---|---|
| **Software Architect** | `chipcomposer-rust-architecture` | `chipcomposer-music-domain` for domain/API contracts; `chipcomposer-realtime-audio` for thread/RT boundary changes; `chipcomposer-audio-verification` when reviewing gate evidence; hardware Skill for architecture decisions grounded in APU facts. | Owns dependency direction, public contracts, ADR/change control, integration. Does not become the implementer of every domain or audio detail. |
| **NES Hardware Specialist** | `chipcomposer-nes-apu-hardware` | `chipcomposer-audio-verification` for trace fixtures, test ROMs, and discrepancy reports; Rust Architecture for contract changes. | Owns research, tables, rule provenance, and hardware evidence. Does not own musical semantics or RT implementation. |
| **Audio Engine Developer** | `chipcomposer-realtime-audio` | `chipcomposer-nes-apu-hardware` for APU behavior; `chipcomposer-audio-verification` for traces, render regression, allocation/deadline evidence; Rust Architecture for APU/output API changes. | Covers both APU/renderer and output adapter in the proposed breakdown, but hardware semantics and RT safety remain separate concerns. |
| **Music Domain Developer** | `chipcomposer-music-domain` | Rust Architecture for shared API/format/contract changes; hardware Skill for hardware-based validation rules; audio verification when a domain fixture participates in compiler/render tests. | Owns canonical entities, commands, validation, persistence, migrations, and fixtures; not APU or GUI logic. |
| **Sequencer/Engine Developer** | `chipcomposer-music-domain` when consuming or changing domain contracts | `chipcomposer-nes-apu-hardware` for translated behavior; `chipcomposer-realtime-audio` for `EngineContext`/snapshot/RT integration; `chipcomposer-audio-verification` for tick/register traces, seek, block equivalence, and parity; Rust Architecture for compiler/API changes. | The engine owns musical execution semantics. Loading the domain Skill does not transfer those execution algorithms to the domain. |
| **Desktop UI Developer** | None by default; `chipcomposer-music-domain` for canonical edit/projection behavior | Rust Architecture for GUI/core boundaries; RT Audio when wiring playback commands, transport, or device state; Hardware when showing hardware facts; Audio Verification for audio-facing UI acceptance evidence. | Avoids paying audio/hardware context for routine UI work. Views issue commands and must not duplicate domain validation or APU rules. |
| **MIDI Integration Developer** | None by default | Rust Architecture for adapter/API boundaries; RT Audio for bounded callback/queue/timestamp paths; Music Domain for mapping into canonical events; Audio Verification for cross-clock or live-preview tests. | MIDI is an adapter and mapping workflow, not another owner of song truth or APU capabilities. |
| **Export/Driver Developer** | Rust Architecture for boundaries, provenance, and gate handling | Music Domain for input/project semantics; Hardware for distinguishing chip from runtime limitations; Audio Verification for direct-vs-driver parity and independent artifact tests; RT only if touching live callback (normally not). | Driver/compiler/export ownership stays at export boundary. FamiStudio remains provisional, requiring its technical and human gates. |
| **QA / Audio Validation Engineer** | `chipcomposer-audio-verification` | Hardware for expected behavior and provenance; RT for safe interpretation of callback evidence; Rust Architecture when a test exposes an unresolved contract/status issue; Domain for canonical fixture semantics. | Owns versioned corpus and evidence reporting, not implementation semantics or unapproved thresholds. |

## 3. Example loading decisions

| Task | Load | Usually do not load |
|---|---|---|
| Correct the pulse duty table or test duty-3 output | Hardware; Audio Verification if changing tests | Music Domain, unless a domain/UI representation also changes; RT unless callback ownership changes |
| Review snapshot handoff for a callback allocation | RT Audio; Audio Verification for test evidence; Rust Architecture if API changes | Hardware, unless a hardware behavior question is involved |
| Add a project command to resize a pattern | Music Domain; Rust Architecture if a shared public contract changes | RT Audio, hardware, audio verification unless the change affects the compiled timeline |
| Record a mixer golden result | Audio Verification; Hardware for expected digital inputs; RT only if callback output is under test | Rust Architecture absent a boundary change |
| Review strict export compatibility with the provisional driver | Rust Architecture; Music Domain for source semantics; Hardware for APU-vs-driver distinctions; Audio Verification for parity | RT Audio unless live callback code is affected |
| Add a MIDI timestamp queue | RT Audio for bounded callback mechanics; Rust Architecture for adapter contract; Music Domain for event mapping | Hardware unless mapping claims concern APU capability |
| Change only a tracker color or panel layout | None | All five, unless it changes a referenced domain/hardware semantic |

## 4. Agent creation boundary

If agent definitions are authorized in a future task, first reconcile them with the current status and ownership document. This mapping does not recommend agent IDs, models, permissions, tool grants, or prompt contents. Agent Skill permissions must allow the relevant Skills without granting broader filesystem, shell, or architecture authority by implication.
