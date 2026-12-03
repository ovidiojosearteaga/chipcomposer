# Rust Technology Stack

**Research snapshot:** 2026-12-01  
**Policy:** Rust is mandatory for application/domain/audio/sequencing/UI logic. Versions below are checked research points, not instructions to install dependencies. Phase 0 must resolve one compatible version tier and lock it.

## 1. Recommended stack

| Layer | Recommendation | Role | License checked / integration note |
|---|---|---|---|
| Language/build | Stable Rust, Cargo workspace, pinned `rust-toolchain.toml` | All desktop/headless components | Rust MIT/Apache; exact MSRV/release policy in ADR |
| GUI | `eframe` / `egui` 0.37 research tier + `egui_dock` 0.22 | Native desktop, custom editors, docking | egui/eframe MIT or Apache-2.0; egui_dock MIT |
| GUI testing/accessibility | `egui_kittest`, AccessKit metadata | Semantic UI tests and platform accessibility | Validate actual NVDA/VoiceOver/Orca behavior |
| Audio output | CPAL 0.18 research tier | Device enumeration and callback output | Apache-2.0; native backends isolated in `nes-audio-output` |
| APU starting point | `tetanes-core` 1.0.0, exact-pinned prototype behind `nes-apu` trait | Native Rust five-channel APU reference/implementation candidate | MIT or Apache-2.0; direct `Apu` API requires `unstable`, outside semver |
| MIDI I/O | `midir` | Discovery, connections, raw timestamped messages | Native backends isolated in `nes-midi` |
| MIDI messages/SMF | `midly` | Live message parsing and Standard MIDI File export | `wmidi` is alternative if SMF support were removed |
| RT communication | `rtrb` SPSC + atomics/latest-value slots | Bounded wait-free RT queues | Exactly one producer/consumer per queue; no contained-type drops in RT |
| Background jobs | `crossbeam-channel` bounded channels | Compile/export/I/O workers | Not used as an RT guarantee |
| Serialization | Serde + `serde_json`, `toml` | Project JSON and settings TOML | Versioned schemas/migrations; canonical map ordering |
| Package/assets | `zip`, `sha2` | `.chipcomposer` container and SHA-256 asset integrity | Path/bomb/resource validation mandatory |
| WAV | `hound` | WAV import/export integer/float PCM | Small Rust library; finalize errors checked |
| Errors | `thiserror`; `anyhow` only at executable boundary | Typed recoverable errors | No user-input panics |
| Tests | `cargo test`, `proptest`, `egui_kittest` | Unit/integration/property/UI semantics | Hardware ROMs/traces are versioned fixtures |
| Benchmarks | Criterion + custom RT allocation/callback harness | Performance regression | Criterion alone does not prove RT safety |
| Supply chain | `cargo-deny`, `cargo-about` or approved equivalents | License/advisory/duplicate review | Release tooling, not runtime |

## 2. GUI evaluation

Sources: [eframe crate](https://crates.io/crates/eframe), [egui](https://github.com/emilk/egui), [egui_dock](https://docs.rs/egui_dock/latest/egui_dock/), [Iced 0.14](https://github.com/iced-rs/iced/releases/tag/0.14.0), [Iced canvas](https://docs.rs/iced/latest/iced/widget/canvas/trait.Program.html), [Slint](https://github.com/slint-ui/slint), [Slint licensing](https://github.com/slint-ui/slint/blob/master/LICENSE.md).

| Criterion | egui/eframe | Iced | Slint |
|---|---|---|---|
| Desktop/cross-platform | Mature native Windows/macOS/Linux; also other targets | Windows/macOS/Linux/web; architecture still evolving | Broad desktop/mobile/embedded/web |
| Tracker/piano-roll custom draw | Excellent `Painter`/custom `Widget`; virtualize visible content | Strong `canvas::Program` and custom widgets; more plumbing | Paths/images/custom wgpu possible; avoid thousands of declarative objects |
| Docking | `egui_dock` tabs/splits/persistence/in-window floating | `PaneGrid` basic splits/drag; complete docking is app work | No comparably mature official general dock found |
| Keyboard | Logical + native physical key data, repeat/release; central router required | Rich logical/physical/location/repeat data | Logical key bindings; physical layout limitation for musical typing |
| Accessibility | Native AccessKit and `egui_kittest`; custom canvas semantics still required | No shipped AccessKit integration found in checked 0.14; issue remained open | Strong declarative accessible properties; custom work still required |
| Rendering/performance | Immediate rebuild can be wasteful; cull/cache/on-demand repaint | Reactive rendering/canvas cache; custom invalidation care | Retained reactive properties; Rust↔DSL model bridge |
| Maintainability | Simple Rust UI and fast editor iteration; APIs in flux, upgrade tier together | Elm/MVU fits commands but more custom widget complexity | Separate DSL/generated bindings and docking cost |
| License | MIT/Apache-2.0; dock MIT | MIT | GPLv3, royalty-free with terms/attribution, or commercial |

### Recommendation

Select **egui/eframe + egui_dock**, subject to a Phase 0 vertical slice. It offers the lowest combined risk for dense custom canvases, docking, physical-key musical input, native accessibility, and permissive licensing without a JavaScript frontend.

Important limits:

- `egui_dock` floating surfaces are in-window `egui::Window`s, not automatically native tear-off OS windows. Native multi-viewport drag/docking is separate work and post-MVP.
- Immediate mode does not justify one widget per pattern cell. Implement virtualized canvases and cache static text/backgrounds.
- AccessKit does not make a painted tracker accessible automatically. Expose current cell/row/channel/value/actions and test real screen readers.
- egui/eframe/egui_dock versions are upgraded as one tested tier.

**Fallback:** Iced if the spike reveals an insurmountable egui input/rendering issue and its accessibility gap is resolved or explicitly accepted. Slint is not preferred because docking/physical-input and licensing add friction.

## 3. Audio output evaluation

Source: [CPAL repository/release](https://github.com/RustAudio/cpal/releases/tag/v0.18.2), [CPAL buffer size](https://docs.rs/cpal/latest/cpal/enum.BufferSize.html).

**CPAL** is the recommended output library, not an APU emulator. It provides device/config enumeration and callback output over ALSA/CoreAudio/WASAPI and optional JACK/PipeWire/PulseAudio/ASIO paths depending on platform/features.

- Requested fixed buffer sizes are not guaranteed; handle variable callback lengths and supported formats.
- Device-reported buffer size is not total latency.
- CPAL native dependencies remain behind `nes-audio-output`; the core renders to integer blocks without CPAL.
- A JACK adapter is an optional future backend if shared audio/MIDI clocks become necessary.

| Alternative | Why not default |
|---|---|
| `rust-jack` | Useful pro-audio option/shared clock, but needs running native JACK server and is not zero-config cross-platform |
| Rodio | Playback/mixing facade over CPAL; its decoder/mixer adds little to deterministic APU generation |
| `cubeb` | Mixed C/C++/Rust native interoperability with no demonstrated need |
| SDL audio | Native SDL dependency and no compelling advantage for this engine |
| Direct ALSA/CoreAudio/WASAPI | Excess maintenance before a CPAL limitation is demonstrated |

## 4. MIDI evaluation

Sources: [midir](https://github.com/Boddlnagg/midir), [wmidi](https://github.com/RustAudio/wmidi), [midly](https://github.com/kovaxis/midly).

- **midir:** OS device discovery/input, raw bytes and timestamps. Hot-plug behavior and timestamp epoch need application testing/policy. It is not a portable scheduled-output solution.
- **midly:** live-message parsing and SMF read/write; `LiveEvent` is designed for use with `midir`. Selected so live input and `.mid` export share parsing.
- **wmidi:** compact typed allocation-free MIDI 1.0 message codec, good RT choice, but no device I/O or SMF. Use instead only if its API wins a prototype and SMF export uses another deliberate solution.

MIDI callback events go into their own bounded queue. Do not merge arbitrary OS callbacks into a single-producer `rtrb` queue. A Phase 0 spike must define whether onset is next audio buffer or platform-calibrated timestamp mapping; JACK is the fallback for tighter shared timing.

## 5. Real-time ownership/communication

Sources: [rtrb](https://docs.rs/rtrb/latest/rtrb/), [ringbuf](https://github.com/agerasev/ringbuf), [crossbeam](https://github.com/crossbeam-rs/crossbeam).

`rtrb` provides fixed-capacity wait-free SPSC operations and fits UI→audio commands, MIDI→control input, audio→UI telemetry, and old-context return. `ringbuf` is an alternative if static storage/direct ring access is needed. `crossbeam-channel` serves background workers, not a claimed RT wait-free boundary.

Rules:

- fixed-size commands only; large state is precompiled ownership handoff;
- latest-value atomics/slots for position/meters instead of event floods;
- full/empty behavior is explicit and measured;
- no `Arc` final drop, `Vec` growth, or other deallocation in callback;
- old snapshots return to a non-RT reclaimer;
- test with an allocation guard during edits, preview, snapshot replacement, and device variability.

## 6. Serialization and supporting libraries

- **Serde JSON:** canonical project entities/migrations. Explicit tags, stable IDs, integer timing and resource limits.
- **TOML:** application settings. `toml_edit` only if preserving user comments/layout is required.
- **ZIP + SHA-256:** single-file project with separate binary source/converted sample assets. Defend against traversal, duplicate paths and decompression bombs.
- **postcard:** optional short-lived internal binary data only; non-self-describing schema makes it unsuitable as sole long-term project format.
- **rkyv:** not v1; zero-copy archives add schema/validation/unsafe scrutiny without measured need.
- **thiserror:** narrow crate errors; `anyhow` may add context at the executable boundary without replacing typed public errors.
- **hound:** PCM WAV input/output. APU-cycle-to-PCM rendering is owned by `nes-apu`/`nes-engine`; versioned source-WAV-to-DPCM resampling/conversion is owned by ChipComposer's `nes-export` crate.

## 7. Testing tools

- `cargo test` for unit/integration/doc tests.
- **proptest** over QuickCheck for constrained valid projects, register streams, commands and shrinking; persist regression seeds.
- **Criterion** for render/serialize/queue benchmarks, plus dedicated callback allocation/deadline tests.
- `egui_kittest` for accessible roles/names/actions, backed by native screen-reader smoke tests.
- Golden trace/PCM fixtures and independently executed test ROMs/NSF players provide hardware/export verification that property tests cannot.

## 8. Native Rust APU candidates

| Candidate | Checked facts | Assessment |
|---|---|---|
| [TetaNES `tetanes-core`](https://github.com/lukexor/tetanes) | 1.0.0 checked 2026-11-24; five channels, NTSC/PAL/Dendy, nonlinear mixer, band-limited synthesis, filters, DMC, APU test manifest; MIT/Apache-2.0 | **Recommended first prototype.** Direct component access uses `unstable`; exact-pin and wrap. Validate 10,000-cycle synthesis batching, allocation and instrumentation. |
| [RustyNES `rustynes-apu`](https://github.com/doublegate/RustyNES/tree/main/crates/rustynes-apu) | Dedicated no_std+alloc/forbid-unsafe APU, broad tests, active; GPL-3.0-or-later; no crates.io package found | Strong modular alternative only if project distribution is GPL-compatible; pinned revision and license decision required |
| [Rustico](https://github.com/zeta0134/rustico) | MIT, audio-focused, active; upstream warns unstable API, DMC/DMA/mixer inaccuracies and no PAL | Secondary reference, not default accuracy base |
| [rusticnes-core](https://github.com/zeta0134/rusticnes-core) | Archived 2024; documented mixer/filter/DMC-delay gaps | Do not adopt |
| Other emulator repositories | Various activity/licenses, often monolithic | Reference only unless a standalone audit demonstrates fit |

### Reuse strategy

1. Application owns the stable `nes-apu` contract; no third-party type leaks beyond it.
2. Exact-pin `tetanes-core` for the prototype and run the accuracy/RT corpus.
3. If it fits, retain it with deliberate upgrades. If the full dependency/unstable API is the main issue, minimally vendor permitted APU modules with notices and upstream revision under an ADR.
4. Compare `rustynes-apu` only after a GPL decision.
5. Write a fresh implementation only when measured API/accuracy/RT deficiencies outweigh the substantial edge-case cost.

Reference [MesenCE](https://github.com/nesdev-org/MesenCE) is C++/GPL-3.0 and remains an external development oracle, not a linked application dependency.

## 9. Target 6502 and external tooling boundary

NSF/game artifacts need 6502 machine code. This is target runtime, not desktop application implementation. The provisional initial runtime is the [FamiStudio Sound Engine release 4.5.4](https://github.com/BleuBleu/FamiStudio/tree/07b8c22c6c84e568ee405301737056fd53998ca5), with a constrained ChipComposer driver profile and explicit source notice review. A CA65/other assembler may be build tooling if required; generated export does not require an assembler on a composer's machine when verified prebuilt binaries are packaged. Game-source export documents the assembler requirement. The candidate pin does not imply legal approval or strict-profile acceptance.

No C++ core, C# application, JavaScript frontend, or C++ APU FFI is recommended. External emulators/players execute as independent verification tools with explicit licenses.

## 10. Native interoperability inventory and justification

“Rust-native” describes the application implementation, not the absence of operating-system ABIs. The anticipated native boundaries are limited to the following; the lockfile review must identify the actual transitive native libraries per target.

| Boundary | Technical justification | Ownership/safety and distribution policy |
|---|---|---|
| CPAL → OS audio backends (WASAPI/CoreAudio/ALSA and optional JACK/PipeWire/ASIO paths) | Cross-platform low-latency device discovery and callback output cannot be implemented portably without OS audio APIs. | Isolated in `nes-audio-output`; no backend pointer/handle enters domain/APU/GUI contracts. Stream callbacks cannot unwind across the backend; owned Rust state has clear lifetime. Prefer maintained safe wrappers, audit backend build/link requirements, and avoid optional native backends unless needed. |
| `midir` → OS MIDI backends (CoreMIDI/ALSA/WinMM or WinRT/JACK as selected) | MIDI device discovery and timestamped input are OS services; a portable pure-Rust userspace replacement is not technically available. | Isolated in `nes-midi`; backend callbacks only copy/timestamp bounded bytes and never call project/GUI/APU code. Connection/thread affinity and callback lifetime are owned by the adapter. |
| eframe/winit/wgpu/epaint → OS windowing, GPU and platform libraries | Native desktop windows, input, accessibility and accelerated rendering require platform frameworks/drivers. | Isolated below `chipcomposer-gui`; no native window/GPU handles cross domain or audio APIs. Software rendering/fallback and each OS backend are tested. Unsafe third-party internals are dependency-reviewed rather than rewritten in the application. |
| CA65 or another assembler, if selected | Produces required 6502 target machine code from approved assembly; it is not a desktop runtime library. | External build-time process with pinned version and reproducible binary hashes. No FFI and no assembler requirement for ordinary NSF export when verified prebuilt target artifacts are packaged. Game-source export documents its toolchain. |
| MesenCE/NSFPlay/FCEUX/Nintendulator and test-ROM toolchains | Independent verification has more value when the reference is not linked into or implemented by the product under test. | External development/test processes only, with separate licenses/provenance. No C++ objects, FFI, emulator code or GPL reference code enter the Rust application. |
| Future native codec/DSP library | None approved: WAV/DPCM/rendering needs are covered by Rust code and `hound`. | A new native dependency requires measured benefit, ADR, safe ownership/thread/unwind boundary, license review and a Rust alternative comparison. Default is rejection. |

All original core crates default to `#![forbid(unsafe_code)]`. Safe wrappers do not eliminate the need to audit unsafe code inside dependencies, but they confine native handles and callback lifetimes to the adapters above. No non-Rust APU, music engine, sequencer, exporter, or GUI application layer is planned.

## 11. Phase 0 technology gates

1. Virtualized tracker and piano roll sustain agreed workload on all desktop OSes.
2. Physical-key note-on/off, focus loss, text fields, IME/non-US layouts and shortcuts behave without stuck notes.
3. AccessKit semantic grid works with NVDA/VoiceOver/Orca; docking layout persists.
4. Candidate APU passes chosen versioned ROM/trace corpus and can serve low-latency callbacks without allocation.
5. One register log produces identical offline and manually stepped RT PCM.
6. CPAL variable callbacks/formats/device loss are handled; MIDI timestamp policy is measured.
7. Snapshot replacement/reclamation is allocation-free in RT under queue saturation.
8. Project-format ZIP security and atomic-save prototypes pass; full codec and sequential migration acceptance is a Phase 1 gate.
9. FamiStudio Sound Engine 4.5.4 at commit `07b8c22c6c84e568ee405301737056fd53998ca5` passes compiler mapping, memory/ABI, feature-flag, and parity gates; exact source/binary notices are inventoried and the project owner approves distribution terms.
