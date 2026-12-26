# Functional Requirements

**Status:** proposed  
**Convention:** `SHALL` denotes an acceptance requirement; `SHOULD` denotes a prioritized capability with an explicit fallback. Requirement IDs are stable and should be referenced by implementation tasks and tests.

## 1. Cross-cutting behavior

| ID | Requirement | Acceptance evidence |
|---|---|---|
| FR-CORE-001 | The system SHALL edit and validate a project without creating a GUI, audio stream, or MIDI connection. | Headless integration test constructs, edits, validates, saves, and reloads a fixture. |
| FR-CORE-002 | Tracker and piano roll SHALL mutate the same canonical project through domain commands. | Equivalent edits produce equivalent serialized event state and playback timeline. |
| FR-CORE-003 | Every destructive or structural edit SHALL be undoable/redoable, except explicitly non-document operations such as device selection. | Command-history tests, including compound paste/resize and instrument changes. |
| FR-CORE-004 | All user-facing diagnostics SHALL include stable rule/error ID, severity, source layer, project location, explanation, and where possible a corrective action. | Diagnostic schema snapshots and GUI navigation test. |
| FR-CORE-005 | The five base channels SHALL be explicitly identified as Pulse 1, Pulse 2, Triangle, Noise, and DMC; no expansion channel is implicitly available. | Domain and UI fixture for base profile. |
| FR-CORE-006 | A failed load, validation, device operation, or export SHALL leave the existing project and last valid playback snapshot usable. | Failure-injection integration tests. |

## 2. Song Editor and arrangement

### 2.1 Functional specification

- **FR-SONG-001:** A project SHALL contain one or more songs so that multi-song NSF export is representable. A new project contains one song.
- **FR-SONG-002:** A song SHALL contain an ordered list of named sections. Built-in labels include Intro, Verse, Chorus, Bridge, and Outro; users may rename, recolor, reorder, duplicate, insert, and delete sections.
- **FR-SONG-003:** A section SHALL contain one or more order rows. Each order row references a channel pattern independently for each of the five channels, enabling per-channel pattern reuse.
- **FR-SONG-004:** Pattern references SHALL share content by default: editing a reused pattern updates all its uses and the UI makes that fact visible. “Duplicate pattern” creates independent content. A “duplicate before edit” action, if offered, SHALL be explicit and SHALL NOT silently perform copy-on-write.
- **FR-SONG-005:** Each order row SHALL have a declared row count. Events beyond a referenced pattern's own length are empty; events beyond the order-row length are invalid rather than silently played.
- **FR-SONG-006:** A song SHALL support a song loop target and section/order loop points. Each target must resolve inside its declared scope; at coincident boundaries, Order takes precedence over Section, which takes precedence over Song. Playback must not create an unbounded UI event stream.
- **FR-SONG-007:** Song timing SHALL use explicit ticks per row or a finite groove of ticks per row, rows per beat, and a refresh/timing profile. Groove phase SHALL be indexed by the absolute song-row ordinal across section/order boundaries; seek and loop-back SHALL derive phase from the destination position. The UI SHALL derive nominal BPM and show when requested BPM is not exact.
- **FR-SONG-008:** The UI SHALL support play, pause, stop, loop-pattern, loop-section, follow-playhead, previous/next order, and seek to order/row.
- **FR-SONG-009:** The arrangement view SHALL show section blocks, order rows, five channel cells, reuse counts, loop markers, and validation badges.
- **FR-SONG-010:** Section duplication SHALL offer “reuse referenced patterns” and “deep-copy patterns”; neither choice occurs ambiguously.

### 2.2 Acceptance criteria

1. Reusing one pattern in two sections and editing it changes both; duplicating it first changes only the requested reference.
2. Seeking to any valid order/row produces the same following register timeline as playing to that position from a defined seek state, subject to documented channel-reconstruction rules.
3. A groove such as `[6, 6, 4, 4]` repeats deterministically and displays its effective BPM separately from its tick pattern.
4. The same arrangement position uses the same groove phase when reached by linear playback, seek, or a loop-back.
5. Deleting a section either remaps affected loops using an explicit dialog or is rejected; no dangling reference is saved.

**Open precision rule:** arbitrary seek cannot reconstruct every prior free-running LFSR/DMC state without simulating history. The seek contract in [API Contracts](16-api-contracts.md) defines deterministic reset/reconstruction behavior and exposes any audible difference.

## 3. Pattern Editor / tracker

### 3.1 Data and display

- **FR-PAT-001:** The tracker SHALL display row numbers and five channel columns, each with note, instrument, volume where meaningful, and one or more driver-supported effect columns.
- **FR-PAT-002:** Channel columns SHALL have channel-specific editors. Triangle does not present an ordinary volume register; DMC presents sample/rate/loop concepts rather than a pulse-style pitch envelope.
- **FR-PAT-003:** Each row event SHALL distinguish empty, note-on, note-off/cut, release where supported, and no-change. Empty and stop are not interchangeable.
- **FR-PAT-004:** Note display SHALL support configurable sharps/flats and hexadecimal row numbers without changing stored note/timer values.
- **FR-PAT-005:** Users SHALL configure pattern/order-row length within documented limits. Resizing reports whether events are removed and makes the operation one undo step.
- **FR-PAT-006:** Users SHALL create, rename, duplicate, clear, resize, and delete patterns. Deletion checks all arrangement references.

### 3.2 Editing

- **FR-PAT-010:** Keyboard entry SHALL support computer-keyboard note input, octave selection, instrument selection, step advance, note cut, effect entry, and channel-specific value validation.
- **FR-PAT-011:** Navigation SHALL support arrows, page up/down, home/end, next/previous channel and field, next/previous order, and configurable edit step.
- **FR-PAT-012:** Selection SHALL support cells, rectangular blocks, whole channels, whole patterns, and discontiguous note selection in piano roll. Tracker clipboard content retains channel and field types.
- **FR-PAT-013:** Copy/cut/paste SHALL validate incompatible channel data. Paste offers reject, remap compatible fields, or paste-as-text where meaningful; it never silently converts triangle volume into a nonexistent hardware control.
- **FR-PAT-014:** Pattern playback SHALL support current pattern, current section, and whole-song scopes, with visible scope state.
- **FR-PAT-015:** Entry during playback SHALL update future playback through the snapshot/command contract without blocking the audio callback.
- **FR-PAT-016:** Effects SHALL have a registry containing mnemonic, numeric encoding, applicable channels, operand schema, driver support, a structural timing/display classification, and documentation. Execution scheduling belongs to the engine, not the registry metadata.

### 3.3 Acceptance criteria

- A 64-row pattern can be entered, selected, copied, resized, undone, and redone entirely by keyboard.
- An invalid effect operand identifies its exact channel/row/column and does not reach the APU as an arbitrary accidental write in Strict Target mode.
- Scrolling uses visible-row virtualization; display cost is not proportional to total project rows.

## 4. Hardware-aware piano roll

- **FR-ROLL-001:** The piano roll SHALL be a projection of one selected arrangement occurrence `{song, section, order, channel, pattern}`, with an option to display other channels as read-only ghost notes. Boundary continuation is occurrence-specific; content edits affect every reuse and display the reuse count.
- **FR-ROLL-002:** Notes SHALL have graphical onset and duration. Editing duration creates the appropriate note-cut/release event for the selected driver instead of storing a fictitious hardware duration register.
- **FR-ROLL-003:** The editor SHALL provide snap to row/subdivision where supported, quantization, selection, move, resize, duplicate, delete, and transpose. Every operation is a domain command and undoable.
- **FR-ROLL-004:** Note range display SHALL show channel-valid, inaudible, driver-unavailable, and approximate noise/DMC mappings distinctly.
- **FR-ROLL-005:** A channel SHALL remain monophonic in both modes. An overlapping drag/paste gesture SHALL display a proposed resolution (later note retrigger, earlier note cut, or user-selected alternative) before commit; hidden polyphonic note data SHALL NOT be stored. Composer mode may retain other unsupported values such as out-of-range pitches or driver-unsupported effects with diagnostics.
- **FR-ROLL-006:** Chord/channel-assignment assistance SHALL distribute selected notes only to explicit available channels, respecting instrument and range choices. It SHALL show the proposed per-channel result before commit and SHALL NOT claim to preserve voices when insufficient channels exist.
- **FR-ROLL-007:** Noise note entry SHALL select a named/perceived pitch mapping to one of the hardware period indices, with the mapping labeled approximate and driver-dependent.
- **FR-ROLL-008:** DMC note entry SHALL select a sample and playback-rate index; arbitrary chromatic transposition is not implied.
- **FR-ROLL-009:** MIDI input and live preview SHALL use the same range/channel validation as mouse entry.
- **FR-ROLL-010:** The roll SHALL expose underlying tracker events for the selected note so users can understand generated cuts and effects.

### Chord assistance policy

The assistant is deterministic and non-generative in its first version. It sorts selected notes, filters candidate channels by user-enabled assignments and valid ranges, avoids channels already occupied unless replacement is approved, and presents assignments. Remaining notes are reported. Arpeggiation is offered only as an explicit, visible effect, never as simultaneous channel polyphony.

## 5. Instrument Editor and presets

### 5.1 Shared requirements

- **FR-INS-001:** Instruments SHALL have stable IDs, names, channel type, channel-specific parameters, optional macro/sequence data, tags, and preset metadata.
- **FR-INS-002:** Presets SHALL be importable/exportable independently of a project, with schema version, channel validation, and referenced-sample handling.
- **FR-INS-003:** Parameter graphs SHALL show volume/duty/arpeggio/pitch sequences where supported, hardware envelope shape, sweep direction/target, and counter settings. Graphs are views of typed parameters, not a second data model.
- **FR-INS-004:** Instrument audition SHALL support note-on, note-off, and changing parameters during a held note where hardware/driver semantics allow it.
- **FR-INS-005:** Unsupported parameter combinations SHALL identify whether hardware, selected driver, or instrument mode prevents them.

### 5.2 Pulse

- **FR-INS-010:** Pulse instruments SHALL support all four hardware duty sequence indices, displayed as 12.5%, 25%, 50%, and inverted 25% (25% low-phase naming may be shown with a waveform), never mislabeled as an ordinary independent 75% duty capability.
- **FR-INS-011:** Volume SHALL distinguish constant-volume mode from hardware envelope mode; software volume sequences are labeled driver processing and have explicit interaction rules.
- **FR-INS-012:** Envelope controls SHALL expose divider/period, start behavior, loop, and the relationship between envelope loop and length-counter halt.
- **FR-INS-013:** Sweep controls SHALL expose enabled, divider/period, negate, shift, channel-specific negate behavior, target period calculation, and silence warnings.
- **FR-INS-014:** Length behavior SHALL expose table-based length load, enable/halt semantics, and driver note-cut policy.
- **FR-INS-015:** Frequency controls SHALL expose note, resulting 11-bit timer value, resulting frequency, region, and out-of-range/silent states.

### 5.3 Triangle

- **FR-INS-020:** Triangle instruments SHALL expose timer/note, linear-counter reload value and control flag, length behavior, retrigger policy, and counter sequencing.
- **FR-INS-021:** The UI SHALL NOT present a triangle volume slider as an APU feature. Articulation that requires driver tricks or DMC-level tradeoffs must be separately named and warned.
- **FR-INS-022:** Note halt/cut previews SHALL make clear that stopping counters freezes the DAC at its current step rather than guaranteeing immediate zero output.

### 5.4 Noise

- **FR-INS-030:** Noise instruments SHALL expose all 16 period indices for the selected region, long/short LFSR mode, constant volume or envelope, length behavior, and optional driver sequences.
- **FR-INS-031:** The period table SHALL show hardware timer period and region; continuous frequency entry is quantized and visibly identified as such.

### 5.5 DMC

- **FR-INS-040:** DMC instruments SHALL reference a sample asset and expose rate index, loop, initial delta output where supported, and playback trigger policy.
- **FR-INS-041:** WAV import SHALL accept documented PCM formats, preserve the source asset, display resampling/conversion settings, and provide before/after preview.
- **FR-INS-042:** DPCM conversion SHALL be deterministic for fixed source bytes, sample format conversion, resampler version, and encoder settings.
- **FR-INS-043:** Sample configuration SHALL validate legal start-address/length alignment and show bytes, aligned size, CPU address range, bank/layout use, and project total.
- **FR-INS-044:** Sample preview SHALL indicate rate, loop, duration, and estimated CPU DMA impact; it SHALL NOT imply that arbitrary WAV playback is possible.

## 6. APU Audio Core and sequencing

- **FR-AUD-001:** The APU implementation SHALL model independent pulse 1/2, triangle, noise, and DMC state, including documented timers, counters, envelope, sweep, length, frame counter, status, and register effects required by the selected accuracy profile.
- **FR-AUD-002:** NTSC/PAL CPU clocks, frame timing, noise periods, DMC rates, and refresh assumptions SHALL be selected by hardware profile.
- **FR-AUD-003:** Mixing SHALL implement documented nonlinear pulse and triangle/noise/DMC paths before output filtering/resampling.
- **FR-AUD-004:** DMC playback SHALL use a preloaded memory-reader interface and a bounded observer for the APU model's DMC sample-reader fetch requests rather than reading files or project objects from the audio callback. The observer reports only modeled reader requests; it does not claim CPU stall duration, bus arbitration, OAM-DMA interaction, or game-cycle timing without a separately defined CPU bus schedule.
- **FR-AUD-005:** The engine SHALL schedule domain events into timestamped register/tick operations and use the same deterministic scheduler for real-time and offline rendering.
- **FR-AUD-006:** Offline rendering SHALL support sample rate, channel format, duration/loop count, dither policy if any, and optional channel isolation; fixed inputs produce identical integer-core traces and deterministic PCM within the documented renderer.
- **FR-AUD-007:** Real-time output SHALL support device selection, supported sample rates/formats, buffer configuration, recovery from device errors, and underrun reporting.
- **FR-AUD-008:** Transport SHALL support play/pause/stop/seek, pattern/section/song scope, loop controls, note preview, and emergency silence.
- **FR-AUD-009:** APU state, sequencing, device output, and GUI SHALL remain separately testable.
- **FR-AUD-010:** Semantic differences between interactive register sequencing and exported-driver playback—including omitted/extra register operations or changed musical behavior—SHALL be release-blocking. Only explicitly enumerated, approved CPU-cycle timing tolerances with identical operation order and musical semantics MAY pass, and each tolerance SHALL have a documented fixture and ADR.

## 7. Hardware Compatibility Analyzer

- **FR-VAL-001:** Rules SHALL be pure, stable-ID, unit-tested functions wherever possible, with provenance links to [Hardware Research](01-hardware-research.md) or a driver contract.
- **FR-VAL-002:** Composer mode SHALL permit explicitly marked target-incompatible experiments while displaying errors/warnings; it SHALL NOT falsely mark the project target-compatible. Export eligibility is governed separately by the enumerated waiver/loss policy.
- **FR-VAL-003:** Strict Target mode SHALL reject edits that cannot be represented by the selected hardware and driver, or return them as transactional validation failures before commit. Diagnostics SHALL identify whether the constraint is Hardware, Driver, or another layer.
- **FR-VAL-004:** Validation SHALL include invalid timer/range states, unsupported effect/instrument combinations, channel monophony, counter/length conflicts, DMC address/length/memory limits, unresolved references, timing support, and export-specific constraints.
- **FR-VAL-005:** DMC analysis SHALL distinguish digital channel behavior, nonlinear mix interaction, DMA-induced driver timing risk, and actual measured/estimated driver cycle budgets.
- **FR-VAL-006:** Users SHALL filter by severity/channel/section/rule, navigate to the source, inspect documentation, and suppress eligible warnings per project with a recorded reason. Hardware errors cannot be suppressed in strict export.
- **FR-VAL-007:** Validation results SHALL be incremental and keyed to affected entities; opening the panel does not trigger audio playback.

## 8. MIDI integration

- **FR-MIDI-001:** The system SHALL enumerate, select, refresh, and monitor MIDI input devices and report connection loss without crashing playback.
- **FR-MIDI-002:** Note On/Off (including zero-velocity Note On), channel selection, velocity mapping policy, and optionally sustain/pitch controls SHALL have explicit mappings. Unsupported messages are ignored safely and counted in monitoring diagnostics if useful.
- **FR-MIDI-003:** Live preview SHALL route notes to an explicit APU channel and instrument; no MIDI channel is assumed to equal an APU channel by default.
- **FR-MIDI-004:** Recording SHALL timestamp against the song/engine clock, apply configurable input quantization, and produce ordinary domain events.
- **FR-MIDI-005:** Simultaneous MIDI notes SHALL follow the same mono/chord-assignment rules as piano-roll entry.
- **FR-MIDI-006:** MIDI device callbacks SHALL only timestamp and enqueue bounded messages; project mutation and audio-device work occur outside that callback.
- **FR-MIDI-007:** MIDI export SHALL be labeled lossy and include a report of omitted/approximated effects, noise/DMC mappings, tempo/groove changes, and channel assignment.

## 9. Export Manager

- **FR-EXP-001:** Export SHALL be asynchronous with progress, cancellation between deterministic work units, a reproducible manifest, and a final validation report.
- **FR-EXP-002:** Native project save/export SHALL preserve songs, patterns, events, instruments, profile, samples/source assets, validation suppressions, and export configuration.
- **FR-EXP-003:** WAV render SHALL use the headless engine and record renderer/profile/sample-rate settings in the mandatory common manifest sidecar; optional WAV-native metadata is separate.
- **FR-EXP-004:** NSF export SHALL include valid header metadata, load/init/play semantics, song selection, region/speed fields, banking when required, and executable 6502 driver/data. It SHALL be tested in at least one independent player/emulator.
- **FR-EXP-005:** Game integration SHALL export driver-compatible music data, required runtime artifacts or documented driver dependency, symbols/ABI, memory and linker layout, sample placement, initialization/play requirements, and integration instructions. It SHALL NOT claim to patch arbitrary ROMs.
- **FR-EXP-006:** DMC export SHALL support converted sample bytes plus address/length/rate/loop metadata and a layout manifest.
- **FR-EXP-007:** Strict export SHALL fail on every unresolved error, including integrity, musical hardware/driver, export/layout, and required-verification errors. Acknowledged non-strict export MAY waive only enumerated musical hardware/driver diagnostics with a declared loss behavior, after the user accepts the exact rule set and loss-plan hash. Output-validity, integrity, layout, encoding, asset, and required-verification errors SHALL always block; every produced artifact SHALL remain structurally valid and carry its loss report.
- **FR-EXP-008:** All artifacts SHALL identify project format version, application/exporter version, driver ID/version, hardware profile, and content hashes needed for reproducibility.

## 10. Settings and project management

- **FR-PROJ-001:** New/open/save/save-as/recent-project workflows SHALL protect unsaved changes and use atomic replacement for saves.
- **FR-PROJ-002:** Application settings (workspace, shortcuts, audio/MIDI devices, theme) SHALL be separate from project settings (timing, hardware profile, instruments, export target).
- **FR-PROJ-003:** Autosave/recovery SHALL write a separate recoverable snapshot and never replace the last valid project without a successful serialization.
- **FR-PROJ-004:** Project load SHALL run schema validation, referential validation, and version migration before replacing the current session.
- **FR-PROJ-005:** Audio/MIDI device settings SHALL be changeable without editing the musical document and SHALL NOT be required for offline operations.
