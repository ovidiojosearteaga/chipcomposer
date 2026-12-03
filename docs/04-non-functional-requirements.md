# Non-functional Requirements

**Status:** proposed budgets and verification plan  
**Interpretation:** Targets marked **Gate** are release acceptance criteria. Targets marked **Provisional** require a Phase 0/1 measurement spike and human approval of reference hardware; they are not represented as measured facts.

## 1. Measurement baseline

Performance numbers are meaningless without a workload and platform. Phase 0 SHALL define:

- Reference desktops for Windows, macOS, and Linux, including CPU, RAM, OS, audio API/device, and build profile.
- A **standard fixture**: 5 songs, 32 order rows/song, 64 rows/order, 5 channels, 32 instruments, 4 DMC samples of 2,033 bytes each (8,132 bytes total, all satisfying `16L+1`), and 10 minutes of rendered audio.
- A **stress fixture**: maximum supported orders/patterns/effects and the largest permitted DMC bank layout.
- Optimized Rust builds for runtime measurements; debug builds for developer tests only.
- Warm/cold I/O distinction and at least 10 measured runs for latency/CPU percentiles.

No arbitrary “gaming PC” assumption is used. If a target cannot be met on agreed hardware, the team changes the approved target or scope through an ADR rather than hiding the result.

## 2. Audio latency and real-time safety

| ID | Requirement | Type / justification |
|---|---|---|
| NFR-AUD-001 | Support 48 kHz and 44.1 kHz output where the selected device allows it; use the device's supported format rather than requiring one fixed rate. | Gate: CPAL/device variability. |
| NFR-AUD-002 | Provide a low-latency preset targeting a 256-frame callback at 48 kHz (5.33 ms buffer duration) and a conservative preset near 512–1024 frames. | Provisional: actual end-to-end latency includes device/API and cannot be inferred solely from buffer size. |
| NFR-AUD-003 | Measure note-command-to-first-nonzero-output latency separately from device-reported latency; publish median, p95, and p99 for each supported backend. | Gate: prevents misleading latency claims. |
| NFR-AUD-004 | The audio callback SHALL perform no filesystem/network/GUI calls, blocking locks, waits, logging, or unbounded loops; it SHALL NOT allocate or deallocate after stream initialization and warm-up. | Gate: RT safety and glitch prevention. |
| NFR-AUD-005 | Preallocate command/event queues, sequence state, mixer/resampler buffers, sample memory references, DMC reader storage, and any mono-to-device scratch for the active snapshot. The engine's canonical output is mono `i16`, one value per frame; the output adapter handles negotiated channel interleaving and sample format. | Gate: bounded callback work and explicit units. |
| NFR-AUD-006 | Complete a representative 10-minute stress-fixture playback with zero application-caused underruns on reference systems and record any device underrun separately. | Gate after baseline approval. |
| NFR-AUD-007 | A full queue SHALL trigger a defined coalescing/drop policy and diagnostic; it SHALL NOT block the producer or callback. Meter/position events are coalesced before transport/error events. | Gate. |
| NFR-AUD-008 | Offline and real-time paths SHALL share APU/sequencer state transitions and canonical mono PCM semantics; differences are limited to output scheduling/device format adaptation and explicitly selected renderer configuration. | Gate. |
| NFR-AUD-009 | The callback SHALL derive frames from the actual host slice and negotiated channel count. Requested CPAL buffer size is advisory; variable callback sizes SHALL be handled without allocation, deallocation, blocking, or assumptions that exceed the supplied slice. | Gate: host callback sizes are not guaranteed to match a request. |

**Why 256 frames:** it is a common, measurable low-latency starting point, not a promise of universal round-trip latency. Users on unstable devices can select larger buffers. The application reports buffer frames and measured latency rather than displaying “5 ms” as total latency.

## 3. Playback determinism and accuracy

- **NFR-DET-001 (Gate):** Given identical register writes with CPU-cycle timestamps, memory image, region, reset state, and renderer version, two offline runs produce byte-identical integer APU traces and PCM output on supported platforms.
- **NFR-DET-002 (Gate):** No wall clock, hash iteration order, thread scheduling, uninitialized memory, or audio-device timing influences offline rendering.
- **NFR-DET-003 (Gate):** Floating-point use is excluded from APU state transitions. Any floating-point UI calculation is quantized before entering the engine. Output resampling uses versioned deterministic coefficients.
- **NFR-DET-004 (Gate):** The accuracy profile and known omissions are explicit. Hardware tests distinguish digital behavior from analog filtering; an emulator's PCM is not presumed to be a physical-console absolute reference.
- **NFR-DET-005 (Gate):** Seek and loop behavior is deterministic, including LFSR, envelope, length/linear counters, DMC bytes, and delta output state.
- **NFR-DET-006 (Gate):** Exported-driver and direct-engine register timelines have identical operations/order and musical semantics for the strict conformance corpus. Semantic mismatches always block release. Only explicitly enumerated, ADR-approved CPU-cycle timing tolerances may pass, with fixture-specific bounds and no omitted/extra operations.

## 4. CPU and memory

| ID | Target | Rationale / verification |
|---|---|---|
| NFR-PRF-001 | **Provisional Gate:** APU + sequencer real-time processing uses less than 5% of one reference CPU core at 48 kHz for the standard fixture and less than 25% for the stress fixture. | Leaves substantial time for OS audio, UI, and slower devices; Criterion microbenchmarks plus whole-stream profiling establish feasibility. |
| NFR-PRF-002 | Callback execution p99 is below 25% and maximum below 50% of callback duration for the standard fixture. | Avoids operating near deadline; maximum still must be interpreted alongside OS scheduling. |
| NFR-PRF-003 | **Provisional:** idle editor memory below 256 MiB and standard project below 512 MiB, excluding OS/GPU shared resources. | Generous desktop ceiling, to be reduced after baseline. DMC source WAVs may dominate and are reported separately. |
| NFR-PRF-004 | Project and sample memory use are visible before export; DMC layout bounds are hard limits derived from hardware/driver, not performance preferences. | Hardware correctness. |
| NFR-PRF-005 | No unbounded growth of undo history, event queues, diagnostic lists, or audio buffers. Limits and compaction policies are configurable/tested. | Long-session stability. |
| NFR-PRF-006 | A 60-minute soak test shows no monotonic heap growth after warm-up beyond an agreed measurement tolerance. | Detects leaked snapshots, device reconnects, and event retention. |

## 5. UI responsiveness and scalability

- **NFR-UI-001 (Gate):** Pointer/keyboard edits update visible state in the next rendered frame under the standard fixture; p95 main-thread application work is below 16.7 ms at 60 Hz on reference systems.
- **NFR-UI-002 (Gate):** Tracker and arrangement render only visible rows/cells; the stress fixture does not create one GUI widget per project event.
- **NFR-UI-003 (Gate):** Project load/save, DMC conversion, full validation, NSF export, and offline rendering run off the UI thread with progress/cancellation and no blocking modal wait.
- **NFR-UI-004 (Provisional):** A warm project load of the standard fixture completes within 500 ms and save within 250 ms on reference SSD systems; actual source-WAV copying is measured and reported separately.
- **NFR-UI-005 (Gate):** Device loss, malformed project data, and failed export produce actionable errors, not a frozen UI or panic.
- **NFR-UI-006 (Gate):** All primary editing workflows are keyboard operable, have visible focus, and do not rely solely on channel color.

## 6. Reliability and error handling

- **NFR-REL-001:** Public module boundaries return typed errors (`thiserror` or equivalent); panics indicate programmer defects, not malformed user input.
- **NFR-REL-002:** Save uses temporary-file flush, atomic rename/replace semantics appropriate to the OS, and preserves the previous file on serialization failure.
- **NFR-REL-003:** Recovery data has its own version and checksum. Corrupt recovery data does not prevent a new project from opening.
- **NFR-REL-004:** Background jobs have ownership tokens so results from an old project/device cannot mutate a newly opened project.
- **NFR-REL-005:** Audio/MIDI disconnect and reconnect are tested while playing, recording, idle, and exporting.
- **NFR-REL-008:** Audio-device loss or negotiated rate/channel change pauses at the last acknowledged song position, rebuilds device-specific output state off-RT, and resumes with deterministic `ResetVoices` unless a complete checkpoint is explicitly supported. The UI and diagnostics SHALL not claim exact APU-state continuation when using reset-voices recovery.
- **NFR-REL-006:** Export writes to a staging location and publishes artifacts only after required validation and writing succeed.
- **NFR-REL-007:** Diagnostics never include credentials, arbitrary network data, or unnecessary personal paths in shared reports; paths can be redacted.

## 7. Compatibility and portability

- **NFR-PLAT-001 (Gate):** Current stable Rust is pinned by `rust-toolchain.toml`; minimum supported Rust version is recorded and changed deliberately.
- **NFR-PLAT-002 (Gate):** Initial release supports agreed 64-bit Windows, macOS, and Linux targets. Exact OS versions and Apple Silicon support are human release decisions, not assumed from library advertising.
- **NFR-PLAT-003:** Core crates build and tests run headlessly on CI without an audio/MIDI device. Platform I/O smoke tests run on native runners or manually documented rigs.
- **NFR-PLAT-004:** No core module depends on GUI, CPAL, or `midir`; feature flags isolate platform dependencies.
- **NFR-PLAT-005:** Files use explicit UTF-8, case-sensitive IDs, portable relative asset paths, and defined handling for path separators and non-ASCII names.
- **NFR-PLAT-006:** Endianness, integer widths, sample format, and channel order are explicit in serialized binary artifacts.

## 8. Rust safety, ownership, and concurrency

- **NFR-RST-001:** `#![forbid(unsafe_code)]` is the default in domain, hardware rules, sequencer, export, and APU crates. Any exception requires an ADR, narrow module, safety invariant, and tests/Miri where applicable.
- **NFR-RST-002:** `Send`/`Sync` requirements are explicit. The real-time engine state is owned by the audio callback; the UI never holds `&mut` references into it.
- **NFR-RST-003:** Project edits occur on the UI/control domain through commands. Compilation creates immutable playback snapshots; snapshot replacement uses ownership transfer and deferred destruction outside the callback.
- **NFR-RST-004:** Bounded SPSC queues are preferred for single-producer/single-consumer RT paths. General MPMC queues or mutexes require justification and contention testing.
- **NFR-RST-005:** `Arc` use does not imply RT safety: the final strong reference must not be dropped in the callback. Old snapshots/buffers return to a control thread for destruction.
- **NFR-RST-006:** FFI, if approved, is isolated in a separate adapter with documented ownership, thread affinity, null/error handling, unwinding rules, and license. No C++ objects cross public domain APIs.
- **NFR-RST-007:** Unsafe dependencies are reviewed rather than assuming a safe Rust wrapper makes the native implementation safe.

## 9. Dependencies, build, and supply chain

- Use a Cargo workspace with shared dependency versions and release profiles.
- Pin exact lockfile state for application builds; CI checks `--locked`.
- Evaluate license, maintenance, platform support, transitive native dependencies, and RT behavior before adoption.
- Generate a dependency/license inventory (`cargo deny`, `cargo about`, or approved equivalent) as a release artifact. Tooling does not become a runtime dependency.
- Avoid a native dependency when a maintained pure-Rust choice meets accuracy and performance requirements.
- Keep reference emulators and proprietary tools test-only unless a separate ADR approves distribution.
- No network access is needed to open, play, or export a project after installation.

## 10. Testing and documentation quality

- **NFR-QA-001:** Every hardware rule has at least one positive and one negative unit test and a citation.
- **NFR-QA-002:** Every public contract has a mock/fixture and consumer test; shared interfaces change only through an architect-reviewed ADR/contract edit.
- **NFR-QA-003:** CI runs formatting, linting, unit/integration tests, headless golden tests, and workspace dependency checks. Native device tests are separately labeled.
- **NFR-QA-004:** Property tests cover serialization round-trips, timer conversions, pattern operations, DMC layout, and command history invariants.
- **NFR-QA-005:** Regression fixtures include provenance, region, versions, input hashes, expected traces/PCM hashes or tolerances, and regeneration instructions.
- **NFR-QA-006:** Public APIs and all diagnostic IDs are documented. Architecture docs are updated in the same change as a contract modification.

## 11. Maintainability limits

These are review heuristics, not vanity metrics:

- A crate exists for an independent dependency boundary, platform isolation, or reusable headless capability—not one per struct.
- Hardware constants have one source of truth. GUI code contains no timer tables or channel rules.
- Domain serialization does not leak GUI types, device IDs, or CPAL/MIDI values.
- Effects and driver capabilities are data-driven registries, not unrelated conditionals across five editors.
- Complex APU behavior includes citations next to the implementation and test name.
- Performance optimization requires a benchmark and must preserve deterministic traces.
