# UX/UI Specification

**Status:** proposed design system and interaction contract  
**Visual reference:** [`assets/a_wide_screenshot_of_a_dark_themed_music_tracker_d.png`](../assets/a_wide_screenshot_of_a_dark_themed_music_tracker_d.png), supplied during the documentation review. It is directional inspiration, not a fixed implementation specification. The adopted hierarchy is its title/menu/transport bars, five channel strips, left song/pattern browser, dense central tracker, right instrument inspector, and bottom piano-roll/hardware-validation/APU-output panels. Its pixel-influenced typography, waveform channel icons, dark surfaces, and colored note/channel accents inform the design. Its visible “75%” duty label is corrected here to **inverted 25%** in accordance with NESdev; the reference image itself is unchanged.

## 1. Experience architecture

The application is a single-window desktop workspace with five primary modes:

1. **Compose** — arrangement, tracker, piano roll, instrument inspector, validation, meters.
2. **Instruments** — preset browser, channel-specific parameter editor, graphs, audition.
3. **Samples** — DMC source library, conversion, mapping, memory layout, preview.
4. **Arrange** — expanded song/section/order editor and reuse visualization.
5. **Export** — target selection, compatibility review, options, progress, verification results.

Hardware Analysis is available as a dockable panel in Compose and as a full review step in Export. Settings and project recovery are modal/page flows outside the main modes.

### Navigation hierarchy

```text
Application
├── Menu / command palette / global transport
├── Project tabs (optional; only one project is audio-active)
├── Mode switcher
│   ├── Compose
│   │   ├── Song structure
│   │   ├── Channel headers / meters
│   │   ├── Tracker ↔ Piano roll central editor
│   │   ├── Inspector (instrument / selection)
│   │   ├── Validation
│   │   └── Scope / oscilloscope / levels
│   ├── Instruments
│   ├── Samples
│   ├── Arrange
│   └── Export
└── Status bar (profile, driver, timing, devices, jobs, autosave)
```

Navigation does not duplicate musical state. Every mode receives selection and diagnostics from the application controller and issues the same domain/engine commands.

## 2. Design language

### 2.1 Color

A dark neutral background reserves saturation for information:

| Role | Proposed color | Non-color redundancy |
|---|---|---|
| Pulse 1 | yellow `#FACC15` | `P1` label and one-bar channel icon |
| Pulse 2 | orange `#FB923C` | `P2` label and two-bar channel icon |
| Triangle | green `#4ADE80` | `TRI` and triangle icon |
| Noise | off-white `#E5E7EB` | `NOI` and noise icon |
| DMC | cyan `#38BDF8` | `DMC` and sample icon |
| Error | red | error icon, stable rule ID |
| Warning | yellow-orange | warning icon |
| Info/driver | blue-gray | layer badge |

Exact colors are provisional and must pass WCAG contrast checks for text and focus indicators. Channel colors also appear as thin column strips and keyboard-lane markers, not full saturated backgrounds. Selected, muted, invalid, and playing states use shape/border/text in addition to color.

### 2.2 Typography and density

- UI text: highly legible sans or system font with adjustable scale.
- Tracker values: monospace tabular numerals.
- Pixel-inspired display face: optional, only for logo/section headings; never required for small effect operands or diagnostic text.
- Density presets: Comfortable, Compact, Tracker. Row height and keyboard increments remain configurable.
- Hardware values can be shown as tooltips/inspector fields (`C-4 · timer 0x1FD · 440 Hz`) without crowding every cell.

### 2.3 Motion and sound

- Playhead animation follows engine positions but is interpolated only visually; seeking/editing uses authoritative positions.
- No flashing required for warnings or playback. Reduced-motion setting disables animated meters/playhead smoothing.
- UI navigation does not emit notes unless audition is explicitly enabled.

## 3. Main Compose workspace

### Text wireframe

```text
┌─────────────────────────────────────────────────────────────────────────────────────┐
│ File Edit View  | Compose Instruments Samples Arrange Export | profile/driver     │
├─────────────────────────────────────────────────────────────────────────────────────┤
│ ▶ ⏸ ■  scope:Song  order 03/20 row 18/63  BPM 150 (exact)  loop  CPU/device      │
├───────────────┬──────────────────────────────────────────────────────┬──────────────┤
│ SONG          │ P1      P2      TRI     NOI     DMC                  │ INSPECTOR    │
│ Intro    0–1  │ ● meter  ● meter ● meter ● meter ● meter  [solo/mute] │ Instrument   │
│ Verse    2–5  ├────┬────┬────┬───┬───┬────┬────┬───┬───┬────────────┤ parameters   │
│ Chorus   6–9  │Row │Note│Inst│Vol│Fx │Note│Inst│...│...│ sample/rate │ Envelope     │
│ ...           │000 │C-4 │ 01 │ F │...│--- │ -- │...│...│ kick  0F    │ Sweep        │
│ [+ section]   │001 │--- │ -- │ . │...│E-4 │ 02 │...│...│ ---    --   │ Length       │
│               │... virtualized rows; current row and playhead distinct│              │
├───────────────┴──────────────────────────────────────────────────────┴──────────────┤
│ [Tracker | Piano roll]  selected channel P1; ghosts P2/TRI; snap 1 row; mono status  │
│ graphical roll when selected; vertical channel range and warnings                    │
├───────────────────────────────────────┬──────────────────────────────────────────────┤
│ VALIDATION (2 errors, 4 warnings)     │ VISUALIZATION                                │
│ HW-PULSE-LOW-TIMER P1 row 18 [Go to]  │ oscilloscope / spectrum / channel activity   │
│ DRV-EFFECT: effect unavailable        │ optional; rendering never blocks audio       │
└───────────────────────────────────────┴──────────────────────────────────────────────┘
│ NTSC | Strict Target | FamiStudio pinned profile | 48 kHz/256 | MIDI: Keys 1 | Saved ✓ │
```

### Panel behavior

- Panels are resizable and dockable; default layout works without rearrangement.
- A panel may be detached only if window lifecycle and keyboard focus remain understandable. Detached windows are post-MVP unless the framework spike confirms robust support.
- Save/restore workspace layout separately from project. “Reset workspace” recovers inaccessible panels.
- Tracker and piano roll share the central editor tabs/split view. On small screens, inspector and validation become drawers rather than illegible compressed columns.
- Channel headers support mute/solo as **monitoring controls**, clearly marked as not exported hardware register operations. The strict export manifest ignores monitor mute/solo unless a specific render option includes it.

## 4. Component hierarchy and reusable components

```text
AppShell
├── MenuBar / CommandPalette / ShortcutManager
├── TransportBar
│   ├── TransportButtons
│   ├── PlaybackScopeSelector
│   ├── PositionDisplay
│   └── TimingDisplay
├── WorkspaceDock
│   ├── SectionTree / OrderMatrix
│   ├── ChannelStrip[5]
│   │   ├── ChannelBadge / MonitorControls / LevelMeter
│   │   └── ActivityIndicator
│   ├── TrackerGrid
│   │   ├── RowHeader / ChannelColumn / CellEditor / EffectEditor
│   │   └── SelectionModel / ClipboardController
│   ├── PianoRoll
│   │   ├── PianoKeyboard / Grid / NoteRect / GhostNotes
│   │   └── RangeOverlay / QuantizeControls
│   ├── Inspector
│   │   └── ChannelInstrumentEditor[5]
│   ├── DiagnosticList / DiagnosticDetails
│   └── ScopeView
└── StatusBar / JobCenter / ToastManager
```

Reusable primitives:

- `ChannelBadge`, `HardwareValue`, `RuleBadge`, `ValidatedField`, `ParameterGraph`, `SequenceEditor`, `Knob/Slider` with typed numeric entry, `PresetBrowser`, `VirtualGrid`, `SelectionController`, `TransportControl`, `LevelMeter`, `JobProgress`, and `ConfirmDestructiveDialog`.
- `VirtualGrid` supplies virtualization, not music behavior. Tracker and order matrix own their cell adapters.
- `ValidatedField` consumes rule results and displays source-layer badges consistently.
- `ParameterGraph` supports envelope, duty, arpeggio, and pitch sequences through typed adapters.
- Reusable components depend on view models and commands, never concrete GUI-global project references.

## 5. Screen specifications

### 5.1 Compose / tracker

- Left: collapsible section/order navigation; selected order and loops visible.
- Center: five channel columns, current edit cell, current playback row, selection rectangle, loop markers.
- Right: selected instrument or cell details; timer/register view can be expanded.
- Bottom: switch to piano roll, diagnostics, visualization.
- Keyboard focus is unambiguous between tracker cell, text field, piano roll, and global transport. Space behavior is configurable when editing text.

### 5.2 Piano roll

- Vertical axis displays conventional note names for pulse/triangle and named noise/DMC mappings for those channels.
- Horizontal axis is rows/beats aligned with tracker timing; order/section boundaries and loops remain visible. The header identifies the exact arrangement occurrence. Notes continuing into another order receive a continuation marker, and terminal edits warn when they change every reuse of the pattern.
- Notes are channel-colored with duration handles. Invalid ranges use hatch/icon and diagnostic tooltip.
- Ghost notes provide harmonic context but are not selectable with the active channel unless multi-channel edit is explicitly entered.
- Chord assist opens a preview table: source note → channel/instrument → timer/rate → conflict. Commit creates one undo command.
- An overlapping drag/paste gesture previews the proposed cut/retrigger resolution with dashed note outlines. Commit requires an explicit mono resolution in both modes; Composer mode does not store hidden polyphony, though it may retain other unsupported values with diagnostics.

### 5.3 Song arrangement

- Horizontal timeline of named sections; vertical channel lanes with order/pattern blocks.
- Reused patterns share a symbol and expose “N uses”; deep copies receive new IDs/names.
- Dragging an order block defaults to move/reorder, with explicit modifier/menu for copy-reference vs deep-copy.
- A right-side details panel shows length, timing, total ticks, loop destination, and validation summary.

### 5.4 Instrument editor

- Channel-compatible preset list with search/tags and favorite/default controls.
- Central graph(s), parameter controls, and live audition keyboard.
- “Hardware” vs “Driver sequence” groups have different headings. For example, pulse hardware envelope and software volume sequence cannot look like the same mechanism.
- Pulse duty shows actual waveform sequence, including inverted 25%.
- Triangle contains no conventional volume control.
- Noise displays discrete period index/table and long/short LFSR mode.
- DMC displays source → converted waveform/delta level, rate table, loop and memory use.
- Changes can audition without permanently replacing the saved preset until applied; project edit semantics remain undoable.

### 5.5 DMC sample manager

```text
Source library | Import settings | Source/converted preview | Rate/loop | Memory map
```

- Import reports source encoding, channels, sample rate, duration, and any downmix/resample operations.
- Users choose conversion settings and can compare source PCM with emulated DMC playback.
- Memory map shows `$C000–$FFFF` CPU region, fixed/banked driver layout, sample alignment, free gaps, and conflicts. It does not imply all 16 KiB is available when driver/vectors/code reserve space.
- Export displays address register value and length register value in addition to byte counts.

### 5.6 Hardware analysis

- Summary counts by Error, Warning, Info and by all six distinct layers: Integrity, Hardware, Driver, Export, Emulation, and Product Policy. A diagnostic shows one primary layer and any related provenance layers separately.
- Filters by song/section/channel/rule and “only current selection.”
- Detail contains observed value, allowed behavior, citation/driver reference, impact, and suggested fix.
- Strict Target mode changes edit transaction behavior, not just the color of the validation panel. Hardware and Driver errors remain distinctly labeled.
- Warning suppression requires scope and reason, appears in the project, and is listed in export review.

### 5.7 Export

Stepper:

1. **Target:** native package, WAV, NSF, game integration, DMC data, or MIDI.
2. **Configuration:** songs, region/profile, driver/version, timing, sample layout, destination, render settings.
3. **Compatibility:** grouped errors/warnings; Strict export blocks on errors. Lossless native persistence preserves Strict Target-incompatible source data. Non-strict musical export requires reviewing and accepting the exact omission/approximation plan; integrity/layout/output-validity errors always block.
4. **Run:** background progress and cancellation.
5. **Verify:** artifact hashes, independent NSF test result where automated, manifest and integration instructions.

NSF and game integration use separate target cards and explanatory text. MIDI export displays its loss report before saving.

## 6. Core workflows

### 6.1 First note

1. New Project selects NTSC or PAL and the default supported driver.
2. User selects Pulse 1 and a preset; range overlay appears.
3. Computer/MIDI note previews immediately through a bounded preview command.
4. Entry inserts a note-on at edit row, uses edit step to advance, and derives duration/cut when piano roll is used.
5. Strict Target validation accepts or rejects the transaction; Composer mode records the edit and displays a diagnostic.
6. Transport plays selected scope; position events update UI without sharing mutable engine state.

### 6.2 Compose a chord from a DAW-like selection

1. User enters/selects simultaneous notes in a chord-assist scratch selection.
2. Assistant proposes P1/P2/TRI assignments and displays unassigned notes.
3. User accepts or edits assignments; no implicit instrument replacement occurs.
4. One domain command creates per-channel note/cut events.
5. Tracker and roll both show the resulting monophonic lines.

### 6.3 Design a pulse instrument

1. Choose duty and constant volume or hardware envelope.
2. Configure optional length/sweep and driver sequences.
3. Audition notes across range; warnings identify timer/sweep silence.
4. Save as project instrument or export a versioned preset.

### 6.4 Import and use DMC

1. Import WAV as a project asset; original bytes are preserved.
2. Configure conversion/resampling and rate/loop; inspect memory and DMA warnings.
3. Assign sample to DMC instrument and add DMC row events.
4. Preview and run validation; strict layout export rejects overflow/conflicts.

### 6.5 Export for a game

1. Select Game Integration and exact driver/version.
2. Review RAM/ROM/zeropage/cycle/ABI and DMC layout requirements.
3. Fix blocking diagnostics and choose build destination.
4. Export data, runtime artifacts or dependency instructions, symbols/linker examples, manifest, and verification traces.
5. Developer integrates these into a controlled NES build; ChipComposer does not modify an arbitrary ROM.

## 7. Keyboard shortcut proposal

Shortcuts are configurable and stored as application settings. macOS uses Command in place of Ctrl for application commands. The shortcut engine resolves conflicts and displays the active binding in tooltips.

| Action | Proposed binding |
|---|---|
| Play/pause (scope-dependent) | Space |
| Play song / stop | Shift+Space / Ctrl+Space |
| Panic silence | Ctrl+. |
| Follow playhead | F |
| Loop current scope | L |
| Octave down/up | F1/F2 or `[`/`]` (choose after conflict test) |
| Edit step down/up | Ctrl+[ / Ctrl+] |
| Note cut | `1` or backtick in note column, matching tracker convention setting |
| Navigation | arrows; PageUp/PageDown; Home/End |
| Next/previous channel field | Tab / Shift+Tab |
| Next/previous order | Ctrl+Down / Ctrl+Up |
| Undo/redo | Ctrl+Z / Ctrl+Shift+Z (Ctrl+Y alias on Windows/Linux) |
| Cut/copy/paste | Ctrl+X/C/V |
| Paste special/remap | Ctrl+Shift+V |
| Select all in current scope | Ctrl+A |
| Duplicate selection/pattern | Ctrl+D |
| Delete selection | Delete |
| Insert/delete row | Insert / Shift+Delete |
| Transpose semitone/octave | Ctrl+± / Ctrl+Shift+± |
| Quantize | Q |
| Toggle tracker/piano roll | Ctrl+Tab |
| Instruments / Samples / Arrange / Export | Ctrl+2/3/4/5; Compose Ctrl+1 |
| Command palette | Ctrl+Shift+P |
| Hardware panel | Ctrl+Shift+H |
| Save / Save As | Ctrl+S / Ctrl+Shift+S |
| Open / New | Ctrl+O / Ctrl+N |
| Mute/solo selected channel | M / S (only when not entering text) |

Musical computer-keyboard mappings use two rows (for example `Z S X D C…` lower octave and `Q 2 W 3 E…` upper octave), configurable for keyboard layout. Physical-key vs logical-key behavior needs a GUI framework spike and localization testing.

## 8. Accessibility and internationalization

- Full keyboard navigation, visible focus, semantic names for controls, and scalable text are release requirements.
- GUI framework proof of concept must test AccessKit/platform automation support, high contrast, screen-reader announcements for diagnostics, and custom grid navigation. A custom canvas alone is not considered accessible.
- Diagnostics and important values have textual equivalents to graphs and colors.
- Notes/effect mnemonics remain stable technical tokens; explanatory UI strings are externalized for future localization.
- Numeric entry supports locale-independent canonical storage; display localization must not change serialized values.

## 9. GUI implementation rules

- Views read immutable view snapshots and issue commands; they do not mutate APU registers or validate hardware independently.
- Audio visualization consumes bounded downsampled meter/scope events, never the full RT stream through an unbounded channel.
- Editing a value updates the document optimistically only through a validated domain transaction; playback receives a newly compiled snapshot or fixed-size live command.
- Mock engine fixtures support playing position, diagnostic, device-error, and disconnected states so all screens can be developed before the real engine is complete.
- Expensive graphs are cached by instrument revision; tracker/roll virtualization and keyboard focus are validated in the Phase 0 GUI spike.
