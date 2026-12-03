# Agent-Oriented Work Breakdown

**Status:** proposed ownership and integration plan  
**Universal instruction:** Rust is mandatory for application code. Target 6502 assembly and external verification tools are explicit target/test boundaries, not alternative desktop implementations. No agent may unilaterally change shared contracts.

## 1. Roles and module ownership

| Agent role | Primary ownership | Responsibilities | Required outputs |
|---|---|---|---|
| Software Architect | Workspace, `docs/06`, `docs/16`, ADRs, integration | Dependency direction, public APIs, effect/driver registry contracts, version/change control | Contract diffs, ADRs, consumer tests, integration reviews |
| NES Hardware Specialist | `nes-hardware`, `docs/01`, hardware rule metadata | NESdev research, region/tables/registers/timing, provenance and uncertainties, ROM corpus | Cited constants/tests, trace fixtures, accuracy exception register |
| Audio Engine Developer | `nes-apu`, `nes-audio-output` | APU adaptation/implementation, mixer and APU-cycle-to-PCM renderer, DMC reader/DMA, CPAL stream, RT safety | Headless APU/render tests, RT allocation/deadline reports |
| Music Domain Developer | `nes-domain` | Entities/commands/undo, project/preset codec/migrations, static validation, fixtures | Public domain API, canonical packages, property/round-trip tests |
| Sequencer/Engine Developer | `nes-engine` | Domain compiler, effects/macros/timing/transport/seek, snapshots, headless `EngineContext`, mock/real controllers, offline renderer | CompiledSong fixtures, register timelines, mock engine, integration tests |
| Desktop UI Developer | `chipcomposer-gui` | egui workspace, tracker/roll/arrangement/instruments/sample/analysis/export views, accessibility | Virtualized accessible UI, keyboard workflows, mock-driven tests |
| MIDI Integration Developer | `nes-midi` and app routing adapter | Discovery/connect/hotplug, timestamp/enqueue, mapping/monitor/recording/quantization support | MIDI mock, timestamp policy, lifecycle/latency tests |
| Export/Driver Developer | `nes-export`, `driver/` packaging | Accountable for WAV file encoding and source-WAV-to-DPCM resampling/conversion plus Rust driver-data compiler, NSF/WAV/MIDI/DMC/game exports, driver ABI/feature flags, manifests; profile candidate is FamiStudio Sound Engine 4.5.4 at commit `07b8c22c6c84e568ee405301737056fd53998ca5` | Deterministic converter fixtures, pinned driver provenance/notice inventory, clean-build example, independent verification reports |
| QA / Audio Validation Engineer | `verification`, CI/performance tests | ROM/reference/PCM comparisons, RT guard/soak, export matrix, platform/device/accessibility validation | Versioned corpus, release gates, discrepancy triage |

The sequencer role is separated from the brief's general audio role because it is the main integration point; one person/agent may hold both roles only if workload allows without merging APU and musical semantics.

## 2. Ownership boundaries

```text
nes-hardware       Hardware Specialist
nes-domain         Domain Developer
nes-apu            Audio Engine Developer
nes-engine         Sequencer/Engine Developer
nes-audio-output   Audio Engine Developer
nes-midi           MIDI Developer
nes-export         Export/Driver Developer
chipcomposer-gui   Desktop UI Developer
driver/            Export/Driver Developer (target assembly only)
verification/      QA Engineer (fixture provenance jointly reviewed by Hardware)
docs/contracts     Software Architect (domain experts review their sections)
```

Small cross-cutting edits use an explicit change request and owner review. Generated files identify their generator/version and are not manually edited by another agent.

## 3. Interface ownership matrix

| Shared contract | Accountable owner | Required reviewers | Consumers |
|---|---|---|---|
| Region/channel/timer/table types | Hardware Specialist | Audio, Domain, QA | All core/export |
| Domain entities/commands/IDs | Domain Developer | Architect, Engine, UI | Engine, MIDI, Export, GUI |
| Diagnostic/rule IDs | Hardware: hardware IDs; Domain: integrity/static IDs; Engine: compiled/playback IDs; Export: target/layout IDs | Architect, UI, QA | All |
| Project/preset JSON/ZIP/migrations | Domain Developer | Architect, QA, Export | GUI, Export |
| APU register/cycle/DMC APIs | Audio Engine Developer | Hardware, Engine, QA | Engine, verification |
| Effect structural IDs/operand data | Domain Developer (`nes-domain` shared types) | Engine, Driver, UI | Engine, validation, GUI, export |
| Effect execution/tick descriptors | Engine Developer (`nes-engine`) | Driver, Domain, Hardware, UI | GUI, validation, export |
| `CompiledSong`/snapshot identity/`EngineContext` | Engine Developer | Audio, Driver, QA | Audio output, offline renderer, Export, GUI |
| `PlaybackController`/events | Engine Developer | UI, Audio, MIDI | GUI, CPAL adapter |
| MIDI event/timestamp mapping | MIDI Developer | Engine, UI, QA | GUI/engine commands |
| Shared `DriverProfile` types / versioned capability content | Domain owns headless types; Export/Driver owns content and ABI/data mappings | Engine, Hardware, QA | Compiler, validation, export |
| DPCM converter/WAV processing | Export/Driver Developer (`nes-export`, off-RT) | Audio, Domain, QA | GUI sample workflow, engine assets, export |
| Export manifest/receipts | Export/Driver Developer | UI, QA, Domain | GUI, release tooling |
| GUI view models/mock states | UI Developer | Engine, Domain | GUI tests/prototypes |

## 4. Dependency and parallelization matrix

**I** = independent after Phase 0 contracts; **D** = depends on listed implementation; **M** = can use mocks immediately; **C** = contract/research only until dependency stabilizes.

| Module/work | Hardware | Domain | APU | Engine | GUI | MIDI | Export |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Hardware tables/rules | **I** | C | C | C | M | – | C |
| Domain/model/codec | D (types) | **I** | – | C | M | C | C |
| APU primitive | D (facts) | – | **I** | C | – | – | – |
| Engine compiler/transport | D | D API/fixtures | D API | **D both** | M | C | C |
| GUI tracker/arrangement | – | M then D | – | M then D | **M first** | M | M |
| Piano roll/instruments | C | M then D | – | M for audition | **M first** | M | – |
| MIDI adapter/routing | – | C | – | C | M | **I/M** | – |
| Static validation | D facts | D model | – | C | M | – | C |
| DMC converter/workflow | D facts | D assets | D preview | M | M | – | C |
| NSF/game exporter | C | D model | verification use | D compiler | M | – | **D Phase 3** |

### Safe initial parallel packages

1. Hardware Specialist + QA: facts, trace schema and test-ROM harness.
2. Domain Developer: model/codec against approved schema.
3. Audio Developer: APU candidate behind approved register/cycle API.
4. UI Developer: virtualized tracker/roll/docking/accessibility against mocks.
5. MIDI Developer: device/mock adapter and timestamp experiments.
6. Export Developer: FamiStudio 4.5.4 mapping/ABI/license-notice/prebuilt provenance proof, not a competing domain schema or approved production dependency until its gate passes.
7. Engine Developer: scheduler/effect runtime against hand-written trace fixtures until domain/APU APIs merge.

No two agents should implement timer tables, effect semantics, project schema or driver feature detection independently.

## 5. Integration sequence

```mermaid
sequenceDiagram
    participant A as Architect
    participant H as Hardware/QA
    participant D as Domain
    participant AU as APU/Audio
    participant E as Engine
    participant U as GUI/MIDI
    participant X as Export/Driver

    A->>H: Approve hardware/trace contracts
    A->>D: Approve domain/project contracts
    A->>AU: Approve APU/RT contracts
    A->>U: Publish mocks/view contracts
    A->>X: Publish driver/ABI research contracts
    par Independent implementation
        H->>H: Facts + conformance fixtures
        D->>D: Model + codec + validation
        AU->>AU: APU + renderer + output
        U->>U: GUI + MIDI against mocks
        X->>X: Driver mapping/provenance proof
    end
    H-->>AU: Trace corpus
    D-->>E: Domain fixtures/API
    AU-->>E: APU API/render fixtures
    E->>E: Compiler + real/mock controller
    E-->>U: Real playback integration
    E-->>X: Canonical compiler/timelines
    X-->>H: NSF/game artifacts for independent verification
    H-->>A: Release-gate report and discrepancies
```

Integration order: hardware/domain/APU contracts → domain and APU acceptance → engine integration → real GUI → complete validation/DMC → exporter → full release verification.

## 6. Agent task packet requirements

Every implementation assignment must include:

- requirement IDs and phase/milestone;
- owned crate/files and forbidden edit boundaries;
- exact contract document versions/commit;
- input/output fixtures and error semantics;
- hardware citations or driver ABI references where applicable;
- allocation/threading constraints;
- tests/mocks/acceptance commands;
- documentation/ADR updates required;
- known open questions and explicit non-goals.

An agent receiving an ambiguous shared contract stops at its boundary and requests architect resolution rather than inventing a parallel type.

## 7. Definition of done per agent

### All roles

- Rust formatting/lint/tests pass headlessly where applicable.
- No unauthorized dependency, unsafe code, FFI, license or public contract change.
- Requirement IDs link to tests; errors are typed/actionable.
- No blocking/IO/allocation introduced into RT callback.
- Docs and fixtures update with behavior; no private fork of shared models.

### Specialist additions

- **Hardware:** every fact has NESdev citation; revision/uncertainty is marked.
- **Audio:** ROM/trace/PCM/block-size/RT allocation results included.
- **Domain:** round-trip/migration/undo/property tests and canonical fixture included.
- **Engine:** direct trace, snapshot identity, seek/effect timing and mock parity included.
- **UI:** keyboard/focus/accessibility/virtualization and mock error-state tests included.
- **MIDI:** disconnect/queue-full/timestamp/zero-velocity Note On tests included.
- **Export:** clean independent consumer/player test and manifest/provenance included.
- **QA:** reference/ROM/tool versions and exact exceptions recorded; no unscoped “accurate” claim.

## 8. Conflict prevention rules

1. Only Architect merges contract-breaking changes, with an ADR and all affected owner reviews.
2. Domain events do not acquire GUI fields; GUI view models stay in `chipcomposer-gui`.
3. APU does not import domain notes/instruments; engine performs translation.
4. GUI and exporter call the same compiler/validator; neither reimplements effect behavior.
5. Hardware constants live in `nes-hardware`; driver constants in versioned driver profiles.
6. Export does not alter canonical project state; fixes are separate explicit domain commands.
7. Test reference implementations remain external/test-only unless Architect approves distribution/FFI.
8. Any new C/C++ dependency requires strong measured justification, FFI safety ADR and license review; default answer is no.

## 9. Escalation triggers

Stop feature work and escalate to Architect/QA when:

- direct engine and target driver disagree on strict semantics;
- NESdev, test ROM and reference emulator disagree without a documented explanation;
- candidate APU allocates or buffers beyond approved RT budget;
- a shared API needs GUI/device concerns added to a headless crate;
- a project-format change would lose unknown data or break migrations;
- driver license/provenance is unresolved;
- NSF passes but game mapping/DMC lifetime/cycle budget is unverified;
- an agent needs to modify another owner's contract to complete local work.
