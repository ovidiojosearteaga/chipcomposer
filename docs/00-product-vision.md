# ChipComposer — Product Vision

**Status:** proposed blueprint  
**Project name:** ChipComposer  
**Repository name:** `chipcomposer`  
**Primary implementation language:** Rust (mandatory)

## 1. Purpose

ChipComposer is a desktop composition environment for music that can actually be produced by the original Nintendo Entertainment System's Ricoh 2A03/2A07 audio processing unit (APU). It combines a tracker, a channel-aware piano roll, NES instrument editing, deterministic audio rendering, hardware diagnostics, MIDI input, NSF export, and explicit game-development export workflows.

The product's differentiator is not an “8-bit” aesthetic. It is the ability to move between an accessible musical representation and the actual capabilities of two pulse channels, one triangle channel, one noise channel, and one delta modulation channel (DMC), without pretending that those channels are general-purpose polyphonic synthesizers.

## 2. Design principles

1. **Hardware truth before visual convenience.** Every editor exposes channel constraints. A chord cannot silently become polyphony on one pulse channel; triangle has no ordinary volume register; noise uses discrete hardware periods.
2. **Audio Core first.** The domain and audio engine work in tests and headless rendering without a window, audio device, MIDI device, or GUI dependency.
3. **One domain, multiple projections.** Tracker and piano roll edit the same canonical events. Neither maintains a private musical document.
4. **Separate hardware, driver, editor, and emulation rules.** Diagnostics state their source and severity. A driver restriction is never described as an APU law. “Strict Target” means representable by the selected hardware profile and selected driver.
5. **Deterministic by construction.** Integer APU state and explicit sample scheduling make offline rendering reproducible; ambiguous real-time behavior is not used as the rendering oracle.
6. **Fast, nonblocking interaction.** UI, filesystem, MIDI discovery, and device operations never run in the real-time audio callback.
7. **Interchange without false promises.** NSF is a playable music program, not a patched game ROM. MIDI is a lossy interchange view, not the project source of truth.
8. **Native Rust by default.** Native interoperability is exceptional, justified, bounded, and documented. Code intended to execute on the NES's 6502 is a target-runtime artifact, not a replacement for the Rust desktop application.
9. **Progressive disclosure.** A novice can enter notes and choose presets; an expert can inspect timers, register behavior, effects, memory use, and validation provenance.
10. **No hidden export degradation.** If playback, strict validation, or an export target cannot represent an edit, the application identifies the difference before export.

## 3. Target users

| Persona | Need | Product response |
|---|---|---|
| Chiptune composer | Fast entry, effects, reusable instruments, reliable sound | Tracker-first workflow, shortcuts, channel scopes, accurate APU, NSF |
| DAW-oriented musician | Visual durations, quantization, MIDI keyboard | Hardware-aware piano roll, assisted channel assignment, visible mono limits |
| NES game developer | Predictable driver ABI and memory footprint | Game-data export, symbol/linker manifest, DMC budget, cycle/timing diagnostics |
| Learner | Understand why a configuration works | Contextual explanations linked to hardware rules and safe presets |
| Advanced sound designer | Direct hardware and sequence control | Envelope/sweep/counter settings, effect lanes, register/timer inspection |

## 4. Product scope

### 4.1 Initial release scope

- Base NES APU: pulse 1, pulse 2, triangle, noise, and DMC.
- NTSC and PAL hardware profiles.
- Songs, named sections, order-based arrangement, reusable patterns, loops, tempo/speed/groove representation.
- Tracker editing, per-channel piano roll, instruments, presets, undo/redo.
- Deterministic offline WAV rendering and low-latency device playback.
- Project persistence with explicit format versions and migrations.
- Static and playback-aware hardware/driver validation, including Composer and Strict Target modes.
- MIDI input, preview, recording, quantization, and monitoring.
- DMC source import, deterministic DPCM conversion, preview, and memory reporting.
- Native project, NSF, game-integration data, DMC data, WAV, and lossy MIDI export.
- Independent verification of generated NSF and register/audio behavior.

### 4.2 Explicit non-goals for the initial release

- Cartridge expansion audio (VRC6, VRC7, MMC5, FDS, N163, Sunsoft 5B, and similar). Expansion support would require separate domain, UI, emulation, validation, and driver profiles.
- A general-purpose DAW, VST/AU/CLAP hosting, mixing console, or arbitrary polyphonic synthesizer.
- Automatic conversion of arbitrary audio or MIDI into musically good NES arrangements.
- Arbitrary patching of an existing game ROM. Game integration exports documented inputs for a developer-controlled build.
- A universal data format compatible with every NES sound driver.
- Bit-identical analog output from every real console, emulator, and recording device.
- Mobile or web applications.
- Online collaboration or a service/microservice backend.

## 5. Hardware and software boundary

The APU is only one part of an NES music system. Four layers are named consistently throughout the documentation:

| Layer | Meaning | Examples |
|---|---|---|
| **Hardware** | Documented APU/CPU behavior | Timer widths, counters, frame sequencer, DMC DMA, nonlinear mixer |
| **Emulation/rendering** | Choices made to reproduce hardware digitally | Output sample rate, band limiting, resampling, CPU-cycle alignment |
| **Sound driver** | 6502 code and data conventions used at runtime | Tick rate, supported effects, RAM use, instrument encoding, DMC banking |
| **ChipComposer policy** | Editor or export restrictions chosen by this product | Pattern schema, validation strictness, channel assignment assistance |

A validation item must identify its layer. For example, “one note at a time on pulse 1” is a channel limitation; “effect X is unavailable in the selected driver” is not an APU limitation.

## 6. Experience goals

- A new user can load a preset, enter a monophonic line, and hear the intended channel without learning register addresses.
- An experienced tracker user can perform primary entry and navigation without a mouse.
- A DAW user can draw a note and immediately see its channel, duration representation, and any range conflict.
- Every warning offers a concrete location, reason, rule source, and safe corrective action.
- Editing a project never requires an audio device. Headless rendering never requires a desktop session.
- Export reports exactly which profile, driver, timing mode, sample data, and compatibility results were used.

## 7. Success criteria

The blueprint is successful when specialized implementers can build separate modules against stable contracts without redesigning shared entities. The product is functionally successful when all six mandatory milestones below are met:

1. A complete multi-song composition round-trips through the native project format with no hardware-specific data loss.
2. The Audio Core renders representative note/effect/sample sequences headlessly and passes documented APU conformance tests.
3. Domain playback and APU playback integrate through versioned Rust APIs and deterministic fixtures.
4. The GUI tracker foundation controls playback and edits patterns against both mock and real engine implementations. The complete tracker+piano-roll+instrument+MIDI workflow is accepted separately after Phase 5.
5. Composer and Strict Target modes identify and, where required, reject invalid configurations with traceable rule IDs.
6. Exported NSF/game data is executed or consumed by independent tools and matches the defined compatibility contract.

Detailed acceptance gates are in [Functional Requirements](03-functional-requirements.md), [Non-functional Requirements](04-non-functional-requirements.md), and [Testing Strategy](12-testing-strategy.md).

## 8. Repository starting point

Initial inspection on 2026-12-01 found only `README.md` (`# chipcomposer`, `ChipComposer`) and Git metadata: no source code, existing technical stack, or documentation convention. This is therefore a greenfield design. The README is intentionally unchanged; all blueprint material is added under `docs/`. A supplied visual reference became available during the documentation review at `assets/a_wide_screenshot_of_a_dark_themed_music_tracker_d.png`; it is preserved unchanged and used as directional inspiration in [UX/UI Specification](05-ux-ui-specification.md).

## 9. Document map

Start with [the documentation index](README.md). Hardware claims and citations live in [Hardware Research](01-hardware-research.md); implementation choices and alternatives are recorded in [Architecture Decision Records](17-architecture-decision-records.md); unresolved decisions are not hidden in requirements but collected in [Risks and Open Questions](15-risks-and-open-questions.md).
