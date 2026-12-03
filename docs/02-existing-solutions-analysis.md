# Existing NES Composition Software Analysis

**Research date:** 2026-12-01  
**Method:** official product documentation, official releases/repositories, and source files where available. Feature statements are source-backed; strengths/opportunities are product assessments, not claims about code quality.

## 1. Summary comparison

| Product | Primary workflow | Verified native/runtime technology | Notable exports | Primary lesson for ChipComposer |
|---|---|---|---|---|
| FamiTracker | Frames/orders + channel patterns + hexadecimal effects | Windows MFC/C++; 6502 CA65 driver; GPL-2.0 source | FTM, NSF, WAV, NES/PRG, BIN, ASM, DMC, text | Precise tracker control and unusually complete low-level export |
| 0CC-FamiTracker | FamiTracker plus advanced editing/effects/grooves/multichip | Windows MFC C++17; 6502 driver; GPL-2.0 | NSF/NSFe, WAV, NES/PRG/BIN/ASM, text/CSV/JSON | Preview/export parity and advanced editing |
| FamiStudio | Named patterns + sequencer + graphical piano roll | C#/.NET 8, native support libraries; MIT application repository; separately noticed permissive 6502 engine source | NSF/NSFe, WAV/MP3/OGG, ROM/FDS, game assembly, VGM, MIDI, DMC | Best game-integration pipeline and approachable editing |
| DefleMask | Multi-system tracker + independent channel pattern matrix | Current core source/language not publicly verified; embedded emulator cores | DMF, NSF, WAV, VGM, ROM/other system formats | Dense cross-target workflow and flexible channel ordering |

ChipComposer should not clone any one product. Its opportunity is a native-Rust, cross-platform environment combining exact tracker semantics, a hardware-honest piano roll, declarative validation, deterministic verification, and a first-class game-developer manifest.

## 2. FamiTracker

Official references: [site](http://www.famitracker.com/), [downloads](http://www.famitracker.com/downloads.php), [official source archive](http://www.famitracker.com/files/FamiTracker.Source-v0.4.6.zip), [NSF driver archive](http://www.famitracker.com/files/FamiTracker.NSF.Driver-v2.11.zip), [archival source mirror/readme](https://github.com/HertzDevil/famitracker-all).

### Verified capabilities

- Stable official release 0.4.6 (2015-02-04), Windows, MadTracker-inspired MFC UI.
- Frame/order matrix selects a pattern independently for each channel. Pattern editor has note/octave, instrument, volume, and effect columns; QWERTY/MIDI entry, selections, cut/release, interpolation, mute/solo.
- Stable source constants include up to 128 frames, 128 patterns/channel, 256 rows/pattern, 64 songs, and four effect columns/channel. These are application limits, not APU limits.
- Persistent MOD-inspired effects include arpeggio, slides, portamento, vibrato/tremolo, volume slide, jumps, speed/tempo, delay/cut, fine pitch, hardware sweep, and DPCM controls.
- Standard instruments provide frame-rate volume, arpeggio, pitch/high-speed pitch, and duty/noise sequences with graphical/MML-like editing. DPCM instruments map samples to keys/pitches; WAV conversion is built in.
- Stable 0.4.6 supports base channels and one of VRC6/VRC7/FDS/MMC5/N163; N163 channel count configurable. Expansion/PAL limitations are documented.
- Exports: native `.ftm`, `.fti`, `.dmc`, WAV, NSF, playable NES/PRG, raw music BIN + DPCM, CA65 ASM, text; command-line export. Stable menus/source do not provide Standard MIDI File export.
- Source toolchain is Visual C++ 2008/MFC/DirectX with CA65 target driver. Official readme states GPL-2.0, with third-party notices requiring separate review.

Documentation sources: [pattern editor](https://raw.githubusercontent.com/HertzDevil/famitracker-all/master/hlp/pattern_editor.htm), [effects](https://raw.githubusercontent.com/HertzDevil/famitracker-all/master/hlp/effect_list.htm), [instruments](https://raw.githubusercontent.com/HertzDevil/famitracker-all/master/hlp/instruments.htm), [NSF export](https://raw.githubusercontent.com/HertzDevil/famitracker-all/master/hlp/nsf_export.htm), [command line](https://raw.githubusercontent.com/HertzDevil/famitracker-all/master/hlp/command_line.htm).

### Assessment

**Strengths:** direct relationship to a real driver; efficient dense editing; broad hardware effects; excellent NSF/ROM/BIN/ASM outputs and automation.

**Limitations/opportunities:** legacy Windows/MFC experience; driver integration requires assembly/memory knowledge; no modern MIDI-file/stem interchange; compatibility and validation are largely user-driven.

**Adopt:** independent channel orders, persistent effects, low-level exports, headless automation.  
**Improve:** cross-platform scalable UI, explicit target diagnostics, stable versioned interchange, documented game ABI/manifest.

## 3. 0CC-FamiTracker

Official references: [repository/manual](https://github.com/HertzDevil/0CC-FamiTracker), [0CC readme](https://raw.githubusercontent.com/HertzDevil/0CC-FamiTracker/master/0CC-readme.txt), [driver](https://github.com/HertzDevil/0CC-FT-NSF-Driver).

### Verified capabilities

- HertzDevil modification based on FamiTracker 0.5.0 beta 5; manual identifies 0.3.15.3 (2018-05-20). Its stated goal includes features/fixes that work in exported NSFs.
- Adds scoped find/replace, transpose, split/polyphonic preview, bookmarks, compact view, multi-frame selections, paste modes, channel-state recall, register/waveform/memory visualizations.
- Adds grooves/groove effect, detune/linear pitch, echo buffer, hardware envelope/length controls, delayed release, channel volume/transpose, chip-specific effects, arpeggio schemes, and instrument recording.
- Independent expansion selection and ad-hoc multichip NSF; S5B support. This is a driver configuration, not proof all chip combinations existed or are resource-compatible on one cartridge.
- Compatibility is nuanced: vanilla/0.5-beta/0CC behavior and file support differ; some exported-driver bounds checks/timing differ from the editor.
- Exports FTM/0CC, NSF/NSFe, WAV, NES/BIN/PRG/ASM, text, experimental JSON, CSV and MML clipboard. No documented Standard MIDI File export.
- Windows MFC C++17/DirectSound application; application and 6502 driver GPL-2.0.

### Assessment

**Strengths:** export parity as a feature rule; advanced grooves/detune/hardware controls; powerful search/bookmark/channel-state tools; deep experimentation.

**Limitations/opportunities:** old legacy UI/codebase; several partial compatibility modes; multichip/resource complexity; some safety validation is absent from exported drivers.

**Adopt:** automated preview/export parity, grooves, arpeggio schemes, bookmarks/find/transpose, channel-state inspection.  
**Improve:** one compatibility matrix spanning project/application/driver/hardware, with resource validation at edit and export rather than relying on runtime safety checks.

## 4. FamiStudio

Official references: [site](https://famistudio.org/), [manual basics](https://famistudio.org/doc/basics), [sequencer](https://famistudio.org/doc/sequencer), [piano roll](https://famistudio.org/doc/pianoroll), [export](https://famistudio.org/doc/export), [sound engine](https://famistudio.org/doc/soundengine), [repository](https://github.com/BleuBleu/FamiStudio).

### Verified capabilities

- Official site listed 4.5.4 (2026-11-12) at research time.
- Project explorer holds songs, instruments, DPCM samples and reusable arpeggios. Named patterns are arranged in a graphical sequencer; pattern instances are linked by default with independent copies available.
- Piano roll edits duration, release, attack, slide target, instrument and arpeggio associations plus effect/envelope tracks. Desktop supports mouse/QWERTY/MIDI; mobile has touch workflows.
- Two timing models: FamiStudio BPM/groove/frame editing and FamiTracker speed/tempo. This is useful but conceptually significant for interchange.
- Instruments use duty/volume/pitch/arpeggio envelopes; DPCM processing preserves source and supports resampling, alignment/padding, trimming, processing, key mapping, loop and initial value.
- Base and many expansions are supported. Documentation candidly describes multi-expansion historical/resource limits, configurable expansion volume, period clamp/wrap differences, and seek/phase timing differences.
- Exports native FMS, NSF/NSFe, WAV/MP3/OGG, NES/FDS, sound-engine assembly (FamiStudio engine/FamiTone2), DMC, VGM, MIDI, and lossy/limited text forms. MIDI export requires FamiStudio tempo.
- Main application is C#/.NET 8 with native support libraries; repository is MIT. Sound-engine assembly carries its own permissive redistribution notice, which must be preserved in game source distributions.

### Game integration

The FamiStudio Sound Engine is a modified FamiTone2 descendant used by NSF/ROM export and homebrew games. It supports CA65/CC65, NESASM, ASM6, SDAS and C bindings; music/SFX APIs, PAL/NTSC, DPCM banking and configurable features. Export logs identify `FAMISTUDIO_USE_XXX` flags. Data used with required features disabled can BRK or behave undefined. The standard game engine allows at most one expansion; a separate multi-expansion variant serves NSF.

Sources: [DPCM](https://famistudio.org/doc/dpcm), [configuration](https://famistudio.org/doc/config), [CLI](https://famistudio.org/doc/cmdline), [pinned 4.5.4 SoundEngine source](https://github.com/BleuBleu/FamiStudio/tree/07b8c22c6c84e568ee405301737056fd53998ca5/SoundEngine), [repository license](https://github.com/BleuBleu/FamiStudio/blob/07b8c22c6c84e568ee405301737056fd53998ca5/LICENSE).

### Assessment

**Strengths:** approachable duration-based editing; excellent source-preserving DPCM workflow; strongest game-developer story with configurable runtime, bindings, demos, CLI and resource flags; honest documentation of conversion/accuracy limits.

**Limitations/opportunities:** two tempo models complicate semantics; some exports are tempo/platform-dependent; “all features” depends on runtime flags and RAM/CPU budget; multi-expansion editor configurations exceed standard game/ROM targets.

**Adopt:** one canonical document with visual notes and precise effect view; source-preserving sample processing; linked patterns; editor→data→configurable runtime pipeline; CLI and stems.  
**Improve:** generate runtime configuration and a machine/human-readable integration manifest together, rather than relying on users to transcribe log flags.

## 5. DefleMask

Official references: [site](https://www.deflemask.com/), [manual](https://www.deflemask.com/manual.pdf), [changelog](https://www.deflemask.com/changelog.txt), [legacy terms](https://www.deflemask.com/get_legacy/).

### Verified capabilities

- Official changelog listed v2.0.7 (2026-11-04); current product supports Windows/macOS/Linux/iOS/Android. Current version is commercial; Legacy is free, unsupported and 32-bit-only.
- Shared tracker across multiple systems; Pattern Matrix permits independent per-channel order, aliases/clone-on-write and up to four effect columns. Docking/floating instrument editor, piano, per-channel scopes, skins, live editing and MIDI recording are documented.
- STD macro, FM, wavetable and sample instrument editors; speed A/B, base time, region/custom clock and row count.
- Targets include NES (+VRC7/+FDS), Genesis, SMS, Game Boy, PC Engine, C64, arcade, Neo Geo and MSX2. Sound uses embedded emulator cores. Documentation exposes target-specific shared-resource behavior rather than a uniform virtual chip.
- Exports DMF/DMP, WAV, VGM, NSF for NES and ROM/target-specific formats. Current official manual/site documents MIDI input but not Standard MIDI File export. There is no uniform NES assembly/game-runtime SDK equivalent to FamiStudio's documented pipeline.
- No official full current application source repository was found; its main implementation language/internal architecture/source license are therefore **unverified**. Third-party core notices do not establish the whole application's license.

### Assessment

**Strengths:** broad hardware/platform coverage; consistent tracker vocabulary; flexible pattern aliases/order; live emulation and instrument editing; ROM builders.

**Limitations/opportunities:** shared UI can obscure target-specific resource constraints; game integration is less uniform/documented; closed core limits architectural/license evaluation; Legacy must not be confused with current product.

**Adopt:** independent channel orders, clone-on-write, live editing, per-channel visualization and clear per-target export matrix.  
**Improve:** make game integration and capability diagnostics as explicit as composition rather than treating “ROM exported” as integration. Collaboration is out of ChipComposer v1 scope.

## 6. Feature adoption matrix

| Capability | Adopt? | ChipComposer interpretation |
|---|---|---|
| Independent channel pattern orders | Yes | Five typed pattern references per order row; reuse visible |
| Hexadecimal effect columns | Yes | Versioned effect registry with exact timing and driver support |
| Visual note durations | Yes | Derived from canonical note/cut/retrigger events, not a separate song |
| Named linked pattern instances | Yes | Reuse by default; explicit deep duplicate |
| Grooves | Yes | Finite ticks-per-row sequence; derived nominal BPM |
| Instrument sequences | Yes | Clearly labeled driver programs, distinct from hardware envelope |
| Non-destructive DPCM source processing | Yes | Preserve source, settings, converted bytes and hashes |
| Bookmarks/find/replace | Post-MVP unless low cost | Domain commands and scoped queries; not core engine dependency |
| Instrument recording | Later | Requires trusted register/state capture; not MVP |
| Per-channel oscilloscopes/stems | Yes, bounded | Visualization off RT; stems preserve identical APU timing |
| Runtime feature flags | Yes | Generated manifest + source/linker configuration + resource costs |
| Expansion audio | No v1 | Base APU only; avoids multiplying validation/driver scope |
| Real-time collaboration | No v1 | Deterministic local domain first |
| Video export | Later | Secondary to verified NSF/game/audio outputs |

## 7. Product opportunities

1. **Hardware-honest dual editing:** combine FamiStudio approachability and tracker precision without internal conversion loss.
2. **Declarative target capabilities:** hardware facts and driver restrictions are separate data/contracts used by every editor/export.
3. **Export parity by test:** adopt 0CC's principle and make direct-engine vs target-driver conformance a release gate.
4. **Integration as a deliverable:** generate ABI, symbols, memory map, feature flags, DMC layout, timing/cycle report and example build configuration.
5. **Reproducibility:** versioned native package, deterministic rendering, content hashes, conversion/export manifests, headless automation.
6. **Contextual learning:** warnings explain hardware vs driver vs product policy and navigate to exact edit locations.
7. **Modern native Rust implementation:** memory-safe core, independent headless crates and isolated OS integration rather than a legacy UI-centric design.

## 8. Licensing implications for ChipComposer

- Do not copy GPL-2.0 FamiTracker/0CC code or driver into a permissively intended ChipComposer without an explicit project-license decision and compliance analysis. Behavioral research and independent implementation from hardware documentation are different from source reuse.
- FamiStudio's application repository is MIT-licensed; its sound-engine source has a distinct permissive notice. Every distributed file and third-party component must be inventoried and the target notice plan reviewed. Adopting its engine also means adopting its data/ABI/feature model or writing a compiler to it.
- DefleMask is useful for workflow research only; no assumption of source availability or reuse rights is made.
- Emulator/player references require separate licenses and should remain test-only unless approved for distribution.
- The project's own license and whether a GPL driver is acceptable are human decisions recorded in [Risks and Open Questions](15-risks-and-open-questions.md).
