# System Architecture

**Status:** proposed architecture  
**Mandatory rule:** Rust is the application implementation language. Neither the Audio Core nor the Music Domain depends on the GUI.

## 1. Architectural overview

ChipComposer is a modular monolith delivered as one desktop application. Headless Rust libraries own hardware, music, sequencing, emulation, and export. Native I/O adapters isolate operating-system audio/MIDI APIs. There is no browser frontend, network service, plugin IPC, or microservice boundary.

```mermaid
flowchart TB
    subgraph GUI["ChipComposer GUI (Rust)"]
        VIEWS[Tracker / Piano roll / Arrangement / Inspectors]
        CTRL[Application controller<br/>commands, undo, selection, jobs]
        VIEWS --> CTRL
    end

    subgraph DOMAIN["NES Music Domain (headless Rust)"]
        MODEL[Project / Song / Pattern / Instrument / Sample]
        VALID[Pure validation and migrations]
        STORE[Native project codec]
    end

    subgraph CORE["NES Audio Core (headless Rust)"]
        COMP[Compile immutable playback snapshots]
        SEQ[Tick/effect sequencer and transport]
        APU[Cycle/register-level APU + mixer]
        REND[Deterministic sample renderer]
        COMP --> SEQ --> APU --> REND
    end

    subgraph IO["Native I/O adapters"]
        OUT[CPAL output stream]
        MIDI[MIDI input adapter]
    end

    EXPORT[Export service<br/>NSF / game data / WAV / MIDI / DMC]
    REF[Independent players / emulators<br/>verification only]

    CTRL --> MODEL
    CTRL --> VALID
    CTRL --> COMP
    CTRL --> SEQ
    CTRL --> EXPORT
    STORE --> MODEL
    SEQ <--> OUT
    MIDI --> CTRL
    EXPORT --> REF
    APU -. register/PCM conformance .-> REF
```

### Three major product components

- **NES Music Domain:** `nes-domain`, supported by `nes-hardware` and its native project codec. Owns musical information and pure validation.
- **NES Audio Core:** `nes-engine` plus `nes-apu`; `nes-audio-output` is an optional adapter for real-time device output. It sequences and renders without a GUI.
- **ChipComposer GUI:** `chipcomposer-gui`, consuming domain/engine APIs and platform adapters. It does not own APU behavior or duplicate validation.

## 2. Workspace and crate responsibilities

The suggested nine tiny crates from the initial brief are consolidated into eight crates with meaningful dependency/platform boundaries. Project serialization remains in the domain because its version/migration logic is inseparable from domain evolution; hardware facts receive a small foundational crate because APU, domain validation, and export all need the same constants.

```text
chipcomposer/
├── Cargo.toml                 # workspace, shared dependencies/profiles
├── rust-toolchain.toml
├── crates/
│   ├── nes-hardware/          # regions, clocks, register/timer tables, rule provenance types
│   ├── nes-domain/            # project model, commands, validation, project/preset codec
│   ├── nes-apu/               # register-level APU, DMC reader/DMA hooks, mixer, APU-cycle-to-PCM renderer
│   ├── nes-engine/            # domain→timeline compiler, sequencer, transport, offline render
│   ├── nes-audio-output/      # CPAL adapter, RT handoff and device recovery
│   ├── nes-midi/              # midir adapter, bounded event capture, mapping types
│   ├── nes-export/            # WAV/manifest/NSF/game-data/DMC/MIDI exporters
│   └── chipcomposer-gui/      # eframe/egui application and executable
├── driver/                    # target 6502 runtime source/binary and ABI docs; not desktop Rust
├── docs/
└── verification/              # provenance-controlled ROMs/traces/audio fixtures, as licensing permits
```

| Crate | Owns | Must not own/depend on |
|---|---|---|
| `nes-hardware` | NTSC/PAL constants, period tables, register/value types, hardware rule IDs, profile primitives | GUI, audio devices, Serde project documents, sequencer policy |
| `nes-domain` | Entities/IDs, edit commands, instrument/effect structural data, shared driver-profile types, project format/migrations, static validation | APU implementation, effect execution algorithms, CPAL, MIDI, GUI |
| `nes-apu` | APU state, cycle stepping, DMC memory trait, modeled APU-side reader-fetch events (no CPU stall timing), nonlinear mixer, deterministic mono PCM rendering and band-limiting | Domain patterns/songs, GUI, filesystem, device streams, WAV file I/O, source-WAV-to-DPCM conversion |
| `nes-engine` | Effect/tick semantics, playback compiler/snapshot, transport, live commands, headless `EngineContext`, offline rendering, engine diagnostics | GUI, OS audio/MIDI, native project UI |
| `nes-audio-output` | Adapts `nes-engine::EngineContext` to CPAL; stream configuration, RT queue ownership, non-RT snapshot destruction, underrun/device reporting | Domain editing, GUI widgets, offline-renderer ownership |
| `nes-midi` | Device discovery, callback timestamping/enqueue, input mapping | APU registers, GUI widgets, project serialization |
| `nes-export` | Headless WAV file encoding, manifest/NSF/game-data/DMC/MIDI exporters, source-WAV-to-DPCM resampling/conversion, target encoders/layout, driver packaging, verification adapters | GUI, APU-cycle-to-PCM rendering, real-time callback, audio device output |
| `chipcomposer-gui` | Views/view models, selection, undo UI, jobs, workspace, application wiring | Hardware tables, direct register emulation, exporter file layout internals |

### Workspace dependency direction

```mermaid
flowchart LR
    H[nes-hardware]
    D[nes-domain]
    A[nes-apu]
    E[nes-engine]
    O[nes-audio-output]
    M[nes-midi]
    X[nes-export]
    G[chipcomposer-gui]

    H --> D
    H --> A
    H --> D --> E
    A --> E
    H --> X
    D --> X
    E --> X
    E --> O
    D --> M
    D --> G
    E --> G
    O --> G
    M --> G
    X --> G
```

The arrows mean “is depended on by” (for example, `nes-domain` depends on `nes-hardware`). No path leads from a core crate to the GUI. `chipcomposer-gui` should normally use `nes-hardware` types re-exported by domain/engine rather than adding another direct dependency. `nes-export` uses the engine's canonical playback compiler so direct render and export share effect/timing semantics.

## 3. Layer boundaries

### 3.1 Hardware facts vs domain rules

`nes-hardware` defines factual values such as CPU clock, timer width, noise/DMC tables, and mixer equations. `nes-domain` decides whether a project value is valid for a selected profile and emits diagnostics. `nes-apu` implements behavior but does not decide whether a composer ought to use it.

### 3.2 Domain vs engine

The domain stores musical intent and explicit effects. The engine converts a frozen domain revision into a `CompiledSong`:

- ordered ticks and CPU-cycle timestamps;
- channel state machines and effect programs;
- instrument snapshots and resolved DMC bytes;
- deterministic seek checkpoints;
- diagnostics for timing/driver constraints;
- preallocated buffers and lookup data needed during playback.

The domain does not contain sample-rate buffers or per-sample APU state. The engine does not rewrite the project when it quantizes/compiles a value; diagnostics explain any loss.

### 3.3 Engine vs APU

The APU accepts register writes at CPU-cycle timestamps and produces samples. The sequencer decides *why* and *when* a write occurs. This separation permits register-level conformance tests independent of music semantics and lets NSF driver traces be played through the same APU.

### 3.4 Export boundary

NSF/game export requires target 6502 code. The desktop/exporter remains Rust; the NES runtime is either an approved third-party driver or a small project-owned 6502 assembly implementation. This is not an application-language exception: machine code executing on the NES cannot be native desktop Rust. Its source, binary provenance, license, ABI, and conformance corpus are versioned explicitly.

The direct Rust sequencer is the interactive engine. Before strict export is production-ready, the target driver must produce equivalent required behavior under the conformance suite. An optional driver-runtime verification adapter may execute the actual driver in an emulator; it does not replace APU tests.

## 4. Threading and ownership model

```mermaid
sequenceDiagram
    actor User
    participant UI as UI/control thread
    participant Job as Compile/job thread
    participant RT as CPAL audio callback
    participant APU as APU state (RT-owned)
    participant MIDI as MIDI callback

    User->>UI: Edit / Play / Seek
    UI->>UI: Validate + mutate project + undo transaction
    UI->>Job: Freeze domain revision and compile
    Job->>Job: Allocate/resolve samples, effects, checkpoints
    Job-->>UI: Result<CompiledSong, Diagnostics>
    UI->>RT: Reserved retirement permit + bounded handoff<br/>of new preallocated RT context
    Note over RT: Swap ownership only; return old context<br/>using reserved capacity for non-RT destruction
    loop Each device callback
        RT->>RT: Drain bounded fixed-size commands
        RT->>APU: Advance sequencer/APU to requested samples
        APU-->>RT: Fill preallocated output slice
        RT-->>UI: Coalesced position/meters + bounded events
    end
    MIDI->>UI: Timestamp + bounded enqueue only
    UI->>RT: Preview/transport command after mapping/validation
```

### Threads

1. **UI/control thread:** owns mutable `Project`, selection, undo history, and application state. All document edits are transactional.
2. **Compilation/background workers:** project I/O, DMC conversion, full validation, snapshot compilation, exports. Results carry project/job generation IDs.
3. **Audio callback:** exclusively owns active real-time sequencer/APU/render context. It never waits for a worker.
4. **MIDI backend callbacks:** timestamp and push bounded input events; no project or audio operations.
5. **Optional independent verifier processes:** run NSF players/emulators outside the application and RT path.

### Snapshot handoff

A naive `Arc::swap` is not sufficient: dropping the last reference in the callback can deallocate. Approved strategy:

- compile `CompiledSong`, then use `EngineContextFactory` on a control/job thread to allocate all RT state/buffers and produce a `PreparedRealtimeContext`;
- before sending a replacement, the control thread reserves one retirement permit/capacity slot for the currently active context. If none is available, installation is deferred and the prepared context remains owned by the control thread;
- transfer the incoming context and its reserved permit through a bounded SPSC slot/queue;
- callback installs the new context and returns the old context using the reserved permit, making return-queue overflow impossible by construction;
- control thread drains and drops old contexts, then releases their retirement permits;
- if handoff cannot be accepted synchronously, the callback keeps the old context and the error returns the prepared replacement+permit to the caller for retry or off-RT cancellation/destruction;
- cancellation or device closure after acceptance returns the replacement+permit through the non-RT reclaimer before emitting rejection/cancellation; permits are released on the control thread only after associated resources are reclaimed;
- sample assets remain in immutable shared storage whose retirement is handled off-RT.

Small transport/note commands are fixed-size and contain no paths, strings, vectors, or file handles. Large changes always use prepared snapshot replacement.

On device loss or a negotiated rate/channel change, the control thread pauses at the last acknowledged song position and stops the old stream. Device-specific output conversion is rebuilt off-RT. Resume uses `ResetVoices` at that position unless the active APU provides a complete supported checkpoint; exact oscillator/DMC continuation is not presumed. This is a declared recovery policy, not a document edit or a hidden APU reset.

## 5. Audio callback contract

The callback MAY:

- read/writes its exclusively owned preallocated state;
- perform bounded arithmetic, table lookups, and fixed-capacity queue operations;
- process a bounded number of commands per callback with a documented deferral policy;
- advance a known number of CPU cycles/samples for the output frame count;
- read DMC bytes from immutable in-memory sample/ROM storage through a nonblocking trait;
- write atomics/coalesced meter and position state.

The callback MUST NOT:

- lock a mutex/rwlock, wait on a condition variable, or join a thread;
- allocate/deallocate, grow collections, clone strings, format diagnostics, or log;
- access files, network, GUI, MIDI devices, project databases, or device discovery;
- run DPCM conversion, compilation, full validation, or export;
- call an arbitrary user callback or virtual method with unbounded execution time;
- panic across an audio backend boundary.

A debug-only RT allocation counter/guard and callback benchmark are required. DMC memory reads are bounded to one byte per request and cannot perform I/O; unavailable data is a prevalidated engine error, not a reason to load memory in RT.

## 6. Commands, events, and data flow

### Document command flow

```text
Input → GUI gesture → DomainCommand → validation/transaction → Project revision
     → undo entry + changed-entity set → background incremental validation
     → playback snapshot invalidation/compile → bounded RT replacement
```

### Playback data flow

```text
Project revision
  → canonical pattern/order/effect compiler
  → tick timeline + instrument programs + sample memory + seek checkpoints
  → RT sequencer
  → cycle-stamped $4000–$4017 operations
  → APU channel units + frame counter + DMC reader
  → nonlinear mixer
  → deterministic APU-cycle-to-mono-PCM rendering/band-limit
  → CPAL adapter format/channel mapping or offline WAV file encoding
```

### UI event flow

The engine emits bounded `TransportChanged`, `Position`, `VoiceActivity`, `MeterBlock`, `Underrun`, `DeviceChanged`, and `EngineError` events. Position/meters use latest-value atomics or replaceable slots; important errors use a bounded queue with overflow counters. UI polling does not affect engine time. The engine's canonical audio blocks are mono signed-16-bit frames; the output adapter alone handles negotiated device channels and sample format.

## 7. Effects and driver capability registry

Versioned descriptors prevent five editors and exporters from implementing conflicting rules, but their ownership is split by layer:

- **`nes-domain` defines shared contract types:** `EffectId`, operand schema, display mnemonic, applicable channels, structural validation, `DriverProfile`, `DriverRef`, and capability-field types. It stores effect *data*, not tick execution algorithms.
- **The Engine Developer owns execution descriptors in `nes-engine`:** each `EffectExecutionDescriptor` references an `EffectId` and defines tick/on-row/continuous behavior, persistence/cancellation, compiler key, and direct-engine register semantics.
- **The Export/Driver Developer owns versioned driver capability content:** exact driver data encoding, effect mappings, feature flags, ABI and resource limits. These values are deserialized into the shared `nes-domain::DriverProfile` and injected into domain/engine by application composition; `nes-domain` never depends on `nes-export` to obtain them.

A `DriverProfile` declares refresh/custom-timing support, RAM/ROM/zero-page use, maximum songs/instruments/orders/patterns, DMC banking/layout, effect support, and initialization/play ABI. Domain validation consumes a profile reference for static checks; engine compilation consumes the same profile plus execution descriptors; export consumes it for target encoding. Hardware diagnostics remain independent. No registry type is defined in the GUI or made export-dependent, so the dependency direction remains acyclic.

The implementation's `EffectTiming`/`EffectOperandKind` registry fields are structural metadata for validation and display only. They do not define tick execution; `EffectExecutionDescriptor` remains engine-owned.

## 8. Mocking and parallel development

- `PlaybackController` has an in-memory mock with scripted positions/events and no CPAL dependency.
- `ProjectStore` has memory and temporary-directory implementations; migration fixtures are plain packages.
- `DmcMemory` has byte-slice fixtures and fault-injection tests outside RT.
- `MidiInput` has a deterministic event-source mock.
- `ExportVerifier` has a mock plus opt-in real external-tool tests.
- APU tests use direct register traces without domain or sequencer.
- Engine fixtures use a small manually authored domain song and expected tick/register trace.

Contracts and fixtures are merged before parallel feature work. Agents may add implementation behind a contract but may not independently change shared types.

## 9. Error and recovery architecture

- Domain errors: schema, reference, value, validation, migration.
- Engine errors: compile, unsupported timing/effect, snapshot handoff, renderer configuration.
- Platform errors: no device, disconnected, unsupported stream, callback underrun.
- Export errors: validation blocked, driver unavailable, layout overflow, verifier failure, I/O.

Errors cross threads as typed, owned data outside RT. The RT callback converts failures into bounded static error codes; the control thread attaches context and text. Opening a new project invalidates old jobs using generation IDs. Device failure leaves offline edit/render available.

## 10. Accuracy and verification architecture

Three comparisons are kept separate:

1. **Digital APU conformance:** register/cycle input → channel counters/status/digital output state; compare against documented tests and a pinned reference emulator.
2. **Renderer conformance:** identical digital output and mixer/resampler configuration → PCM; compare own golden hashes and reference output only under equivalent filtering.
3. **Composition/driver conformance:** domain song → tick/register behavior in direct engine and exported driver; compare at a documented cycle tolerance and investigate semantic differences.

This avoids declaring arbitrary emulator WAV samples “hardware truth.” Full details are in [Testing Strategy](12-testing-strategy.md).

## 11. Build and feature boundaries

- Default core tests are pure Rust and headless.
- `nes-audio-output` and `nes-midi` isolate native backend dependencies.
- Reference-emulator integration is an optional test/verification feature, never required for normal application builds.
- `driver/` target assembly has its own reproducible build/provenance; an external assembler such as `ca65`, if selected, is build tooling with an ADR and license review, not a desktop runtime dependency.
- Release builds strip device/UI functionality from headless render/export tests rather than conditionally changing musical semantics.
