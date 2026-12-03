# Agent-Oriented Work Breakdown

**Status:** proposed ownership and integration plan  
**Universal instruction:** Rust is mandatory for application code. Target 6502 assembly and external verification tools are explicit target/test boundaries, not alternative desktop implementations. No agent may unilaterally change shared contracts.

## 1. Roles and module ownership

| Agent role | Primary ownership | Responsibilities | Required outputs |
|---|---|---|---|
| ChipComposer Orchestrator | Task workflow, task contracts, dependencies, file ownership, progress, integration coordination | Decomposes requests, assigns needed specialists, serializes conflicts, requests human decisions and independent verification | Task packets, ownership/dependency ledger, integration/status report |
| Rust Architect | Advisory Rust architecture and cross-component contract review | Reviews crate/API boundaries, dependency direction, ownership/borrowing, concurrency, error architecture, and consistency; does not coordinate workflow or approve decisions | Technical findings, risks, alternatives, consumer/test impacts, precise human decision needed |
| Hardware Research Specialist | `docs/01` evidence, NES hardware facts and expected traces; no hardware-table implementation ownership | NESdev research, region/revision scope, provenance, uncertainties, semantic review | Cited findings, trace expectations, evidence/uncertainty report |
| NES APU/Output Specialist | Sole proposed implementation owner for `nes-hardware` compatibility tables; `nes-apu`, `nes-audio-output` | Implements approved evidence-backed tables; APU state/render behavior, device adaptation, callback/resource boundaries, recovery | Headless APU/render tests, trace evidence, RT allocation/deadline reports |
| Music Domain Developer | `nes-domain` | Entities/commands/undo, project/preset codec/migrations, static validation, fixtures | Public domain API, canonical packages, property/round-trip tests |
| Sequencing Specialist | `nes-engine` | Canonical compiler, effects/timing/transport/seek, snapshots, engine-side playback contract, offline renderer | CompiledSong fixtures, register timelines, mock engine, integration tests |
| GUI Developer | `chipcomposer-gui`, including application-level MIDI routing | Views, view models, interaction/accessibility, application wiring/settings, configured routing and preview-versus-recording selection through published APIs | Accessible UI, keyboard workflows, routing/controller tests |
| MIDI Specialist | `nes-midi` device/protocol adapter and normalized timestamped events only | Discovery/connect/hotplug, protocol interpretation, timestamp capture/enqueue, adapter tests | MIDI mock, normalized-event/lifecycle tests, measured timing evidence |
| Export/Driver Specialist | `nes-export`, `driver/` packaging | WAV encoding and source-WAV-to-DPCM conversion, Rust driver-data compiler, NSF/WAV/MIDI/DMC/game exports, driver ABI/feature flags, manifests; FamiStudio Sound Engine 4.5.4 at commit `07b8c22c6c84e568ee405301737056fd53998ca5` remains a candidate | Deterministic converter fixtures, driver provenance/notice evidence, clean-build example, artifact-verification report |
| QA & Verification Specialist | `verification`, assigned test harnesses and evidence review | Independent review of validation, provenance, missing tests, unsupported claims, and regressions; no implementation acceptance authority | Reproducible evidence report and discrepancy triage |

The ten-profile allocation separates workflow coordination (Orchestrator) from advisory Rust architecture review (Rust Architect), hardware evidence (Hardware Research) from canonical table implementation (APU/Output), and MIDI device/protocol integration from application routing and domain conversion. These role assignments do not approve proposed crate boundaries, APIs, dependencies, or other gated project decisions. A named contract owner drafts subject semantics; Rust Architect reviews technical architecture; the human approves when a gate applies; Orchestrator coordinates the workflow.

## 2. Ownership boundaries

```text
nes-hardware       NES APU/Output Specialist (canonical table implementation)
hardware evidence  Hardware Research Specialist
nes-domain         Music Domain Developer
nes-apu            NES APU/Output Specialist
nes-engine         Sequencing Specialist
nes-audio-output   NES APU/Output Specialist
nes-midi           MIDI Specialist (protocol/device and normalized events)
nes-export         Export/Driver Specialist
chipcomposer-gui   GUI Developer (application-level MIDI routing)
driver/            Export/Driver Specialist (target artifact only and only after gates)
verification/      QA & Verification Specialist (hardware provenance reviewed by Hardware Research)
contract drafts    Subject owner; Rust Architect reviews; human approves gated changes
task/integration ledger ChipComposer Orchestrator
```

Small cross-cutting edits use an explicit change request and owner review. Generated files identify their generator/version and are not manually edited by another agent.

## 3. Interface ownership matrix

| Shared contract | Accountable owner | Required reviewers | Consumers |
|---|---|---|---|
| Hardware facts, region/channel/timer rules, and expected traces | Hardware Research Specialist (facts and evidence only) | NES APU/Output, Domain, QA | APU, Domain, Engine, Export |
| Canonical `nes-hardware` tables and public interface | APU/Output implements the sole table path; the approved contract owner drafts the interface | Hardware Research (meaning), Rust Architect (boundary), Domain (consumer fit), QA (evidence) | Domain Analyzer and other approved consumers |
| Domain entities/commands/IDs | Music Domain Developer | Rust Architect, Sequencing, GUI | Engine, MIDI handoff, Export, GUI |
| Diagnostic/rule IDs | Hardware: hardware IDs; Domain: integrity/static IDs; Engine: compiled/playback IDs; Export: target/layout IDs | Rust Architect, GUI, QA | All |
| Project/preset JSON/ZIP/migrations | Music Domain Developer | Rust Architect, QA, Export | GUI, Export |
| APU register/cycle/DMC APIs | NES APU/Output Specialist | Hardware Research, Sequencing, Rust Architect, QA | Engine, verification |
| Effect structural IDs/operand data | Music Domain Developer (`nes-domain` shared types) | Sequencing, Export/Driver, GUI | Engine, validation, GUI, export |
| Effect execution/tick descriptors | Sequencing Specialist (`nes-engine`) | Export/Driver, Domain, Hardware Research, GUI | GUI, validation, export |
| `CompiledSong`/snapshot identity/`EngineContext` | Sequencing Specialist | APU/Output, Export/Driver, QA | Audio output, offline renderer, Export, GUI |
| `PlaybackController`/events | Sequencing Specialist | GUI, APU/Output, MIDI | GUI, output adapter |
| MIDI protocol/device and normalized timestamped-event boundary | MIDI Specialist | GUI (routing), Domain (conversion), Sequencing (clock), QA | GUI application routing and approved downstream consumers |
| Shared `DriverProfile` types / versioned capability content | Domain owns headless types; Export/Driver owns content and ABI/data mappings | Sequencing, Hardware Research, QA | Compiler, validation, export |
| DPCM converter/WAV processing | Export/Driver Specialist (`nes-export`, off-RT) | APU/Output, Domain, QA | GUI sample workflow, engine assets, export |
| Export manifest/receipts | Export/Driver Specialist | GUI, QA, Domain | GUI, release tooling |
| GUI view models/application routing | GUI Developer | Sequencing, Domain, MIDI | GUI tests/prototypes |
| Task graph, status, and integration coordination | ChipComposer Orchestrator | Affected owners; Rust Architect for technical boundary review | Human and task participants |

Contract ownership and implementation ownership are distinct where noted. The correction does not invent an unapproved shared API or decide unresolved MIDI timestamp/quantization policy.

## 4. Dependency and parallelization matrix

**I** = independent after Phase 0 contracts; **D** = depends on listed implementation; **M** = can use mocks immediately; **C** = contract/research only until dependency stabilizes.

| Module/work | Hardware | Domain | APU | Engine | GUI | MIDI | Export |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Hardware-source research and expectations | **I** | C | D (facts) | C | – | – | C |
| Canonical hardware-table implementation | D (reviewed facts) | C (consumer) | **I** | C | – | – | C |
| Domain/model/codec | D (types) | **I** | – | C | M | C | C |
| APU primitive | D (facts) | – | **I** | C | – | – | – |
| Engine compiler/transport | D | D API/fixtures | D API | **D both** | M | C | C |
| GUI tracker/arrangement | – | M then D | – | M then D | **M first** | M | M |
| Piano roll/instruments | C | M then D | – | M for audition | **M first** | M | – |
| MIDI device/protocol and normalized events | – | C | – | C | M | **I/M** | – |
| Application MIDI routing and preview/record choice | – | D (conversion) | – | C (clock) | **I/M** | D (normalized events) | – |
| Static validation | D facts | D model | – | C | M | – | C |
| DMC converter/workflow | D facts | D assets | D preview | M | M | – | C |
| NSF/game exporter | C | D model | verification use | D compiler | M | – | **D Phase 3** |

### Safe initial parallel packages

1. Hardware Research Specialist + QA: cited facts, scope, expected traces, and test-ROM evidence; APU/Output owns canonical table code only under approved evidence/contracts.
2. Music Domain Developer: model/codec against approved schema.
3. NES APU/Output Specialist: APU/output work behind approved interfaces and source-backed expectations.
4. GUI Developer: virtualized tracker/roll/docking/accessibility against mocks.
5. MIDI Specialist: device/mock adapter and normalized timestamped events; GUI owns application routing, Domain owns canonical conversion, and Sequencing owns the engine clock boundary.
6. Export/Driver Specialist: FamiStudio 4.5.4 mapping/ABI/license-notice/prebuilt provenance proof, not a competing domain schema or approved production dependency until its gate passes.
7. Sequencing Specialist: scheduler/effect runtime against hand-written trace fixtures until domain/APU APIs merge.

No two agents should implement timer tables, effect semantics, project schema or driver feature detection independently.

## 5. Integration sequence

```mermaid
sequenceDiagram
    participant O as Orchestrator
    participant R as Rust Architect
    participant H as Hardware Research
    participant A as APU/Output
    participant D as Domain
    participant E as Sequencing
    participant M as MIDI
    participant G as GUI
    participant X as Export/Driver
    participant Q as QA
    participant P as Project owner
    O->>H: Assign source/evidence task and exact output
    H-->>A: Reviewed hardware meaning and expected traces
    O->>R: Request technical review when boundary requires it
    R-->>O: Findings, alternatives, risks, decision needed
    O->>P: Request approval for gated shared contract
    P-->>O: Decision
    par Disjoint work after inputs/contracts are stable
        A->>A: Approved table/APU/output implementation
        D->>D: Domain model/codec/validation
        M->>M: MIDI device/protocol and normalized events
        G->>G: UI and app routing against published APIs
        X->>X: Export mapping/provenance against canonical engine
    end
    D-->>E: Domain fixtures and approved API
    A-->>E: APU interface and trace fixtures
    E->>E: Canonical compiler, timing, transport
    E-->>G: Published engine API
    M-->>G: Normalized input events
    G-->>D: Routed input through approved domain conversion
    E-->>X: Canonical compiler/timelines
    X-->>Q: Artifacts, provenance, and executed checks
    A-->>Q: Hardware/trace evidence
    E-->>Q: Engine test/evidence results
    Q-->>O: Independent findings and discrepancies
    O-->>P: Outcome, evidence, limitations, and pending decisions
```

Integration order: hardware/domain/APU contracts → domain and APU acceptance → engine integration → real GUI → complete validation/DMC → exporter → full release verification.

## 6. Agent task packet requirements

Every assignment must include:

- requirement IDs and phase/milestone;
- one accountable profile owner, exact owned paths, and forbidden paths;
- exact contract document versions/commit;
- input/output fixtures and error semantics;
- hardware citations or driver ABI references where applicable;
- allocation/threading constraints;
- dependencies, named reviewers, Skills to load, and whether parallel work is safe;
- tests/mocks/acceptance commands;
- documentation/ADR updates required;
- known open questions, human-approval gates, and explicit non-goals.

An agent receiving an ambiguous shared contract stops at its boundary and asks the Orchestrator to coordinate owner/Rust Architect review and any required human decision rather than inventing a parallel type.

## 7. Definition of done per agent

### All roles

- Rust formatting/lint/tests pass headlessly where applicable.
- No unauthorized dependency, unsafe code, FFI, license or public contract change.
- Requirement IDs link to tests; errors are typed/actionable.
- No blocking/IO/allocation introduced into RT callback.
- Docs and fixtures update with behavior; no private fork of shared models.

### Specialist additions

- **Hardware Research:** every fact has a NESdev citation; revision/uncertainty is marked.
- **NES APU/Output:** ROM/trace/PCM/block-size/RT allocation results included.
- **Music Domain:** round-trip/migration/undo/property tests and canonical fixture included.
- **Sequencing:** direct trace, snapshot identity, seek/effect timing and mock parity included.
- **GUI:** keyboard/focus/accessibility/virtualization and mock error-state tests included.
- **MIDI:** disconnect/queue-full/timestamp/zero-velocity Note On tests included.
- **Export/Driver:** clean independent consumer/player test and manifest/provenance included.
- **QA & Verification:** reference/ROM/tool versions and exact exceptions recorded; no unscoped “accurate” claim.

## 8. Conflict prevention rules

1. A named contract owner drafts; affected owners review; Rust Architect provides technical review; the human approves approval-gated changes. Orchestrator coordinates integration but neither Architect nor Orchestrator unilaterally approves or merges a disputed contract.
2. Domain events do not acquire GUI fields; GUI view models stay in `chipcomposer-gui`.
3. APU does not import domain notes/instruments; engine performs translation.
4. GUI and exporter call the same compiler/validator; neither reimplements effect behavior.
5. Hardware facts and expected traces are owned by Hardware Research; the sole canonical hardware-table implementation lives in `nes-hardware` under APU/Output ownership. Driver constants remain in versioned driver profiles.
6. Export does not alter canonical project state; fixes are separate explicit domain commands.
7. Test reference implementations remain external/test-only unless the required technical, safety, licensing, ADR, and human-approval gates for distribution/FFI pass.
8. Any new C/C++ dependency requires strong measured justification, FFI safety ADR and license review; default answer is no.

## 9. Escalation triggers

Stop dependent feature work and have the Orchestrator coordinate escalation to the relevant owner, Rust Architect, QA, and human as appropriate when:

- direct engine and target driver disagree on strict semantics;
- NESdev, test ROM and reference emulator disagree without a documented explanation;
- candidate APU allocates or buffers beyond approved RT budget;
- a shared API needs GUI/device concerns added to a headless crate;
- a project-format change would lose unknown data or break migrations;
- driver license/provenance is unresolved;
- NSF passes but game mapping/DMC lifetime/cycle budget is unverified;
- an agent needs to modify another owner's contract to complete local work;
- MIDI timestamp calibration or quantization policy is required but unresolved.

The Rust Architect supplies technical findings, QA reports evidence gaps, and the Orchestrator tracks the dependency and presents the decision request. None of these roles substitutes for the human's approval.
