# Export Specification

**Status:** proposed  
**Principle:** editable project, rendered audio, playable NSF, embeddable game data, DMC bytes, and MIDI interchange are different artifacts with different guarantees.

## 1. Common export pipeline

```mermaid
flowchart LR
    P[Immutable source revision] --> K{Export target}
    K -->|Native project / preset| I[Integrity + asset validation]
    I -->|blocking error| R[Report; no success artifact]
    I -->|valid| S[Lossless serialization to staging]
    K -->|Musical / render target| C[Compile target songs]
    C --> V[Hardware + driver + target validation]
    V -->|blocking error| R
    V -->|valid / acknowledged loss plan| G[Generate into staging]
    S --> M[Manifest + content hashes]
    G --> M
    M --> Q[Required independent verification]
    Q --> A[Atomic publish / receipt]
```

Every export request freezes project revision, project-format/application/exporter versions, driver ID/version/source hash, hardware region, compiler version and options. The public pipeline is explicitly `prepare_export` (freeze and review the loss plan) followed by `execute_export` (apply policy/acknowledgement, verify, publish). Background export is cancellable between bounded work units.

### 1.1 Export policy state machine

- **Lossless persistence:** valid only for Native Project and Instrument Preset. Integrity/schema/asset errors block, but musical strict-incompatibility does not: all source values and validation preferences/suppressions are preserved without waiver or lowering. Diagnostics are deterministically recomputed for the active target on load rather than treated as stale serialized truth. Ordinary project Save uses `ProjectStore` with the same semantics.
- **Strict:** for musical/render targets, every error-severity diagnostic blocks publication, including integrity, musical hardware/driver, export/layout and required-verification errors.
- **Acknowledged non-strict:** only a musical Hardware/Driver diagnostic whose rule metadata provides `non_strict_loss: Some(...)` is waivable. The exporter first produces a complete loss plan containing each affected location, rule, loss behavior and resulting artifact difference. The request must include `AcknowledgedNonStrict { accepted_rules, loss_plan_hash }` matching that exact plan. A changed plan requires new acknowledgement; a boolean is not sufficient.

Integrity/schema/reference errors, missing/corrupt assets, invalid register/data encoding, invalid NSF/header/bank/ABI data, DMC address/length/memory/layout overflow, mapper/vector conflicts, output I/O failures and required-verification failures **always block**. There is no waiver that writes malformed or physically unaddressable output. Native project/preset export is always lossless and does not use musical waivers.

| Target | Permitted acknowledged loss | Never waived |
|---|---|---|
| WAV | Use the same declared Composer-preview lowering: silence/omit an unrepresentable note, omit an unsupported effect, or use a declared approximation; report every difference | Invalid project/assets/render configuration and I/O |
| NSF | Omit/silence/approximate only enumerated musical events/effects, then compile a valid executable with valid registers/data; manifest compares it with source | Header/INIT/PLAY/bank/ABI/register/DMC layout and required playback verification |
| Game integration | Same enumerated musical lowering as NSF, with a source→runtime loss report | Native ABI/feature flags/memory/mapper/vector/DMC lifetime/layout and clean-build verification |
| Raw DMC + metadata | None; conversion already happened as an explicit domain operation | Length/address/alignment/hash/conversion/layout errors |
| MIDI | Documented omission/approximation of musical events plus the normal MIDI loss report | Invalid project/tempo data and SMF encoding/parser validation |

The manifest always contains source format identity (`NesStudioProject { format_version }` or `NesStudioInstrumentPreset { format_version }`), `application_version`, `exporter_version`, `compiler_version`, artifact/SHA-256 hashes, songs, region/timing, driver/source version and feature configuration, DMC layout, export policy, validation results/suppressions, renderer versions where applicable, and verification tool/version/results. `loss_plan_hash` is present **only** for `AcknowledgedNonStrict`; LosslessPersistence and Strict have no acknowledgement hash. WAV/MIDI/raw-DMC exports therefore receive a manifest sidecar even though their primary formats cannot embed these fields. WAV/MIDI/raw-DMC exports therefore receive a manifest sidecar even though their primary formats cannot embed these fields. Paths are portable and can be redacted in shared reports.

## 2. Native project export

Native `.chipcomposer` is the only lossless Project persistence format. It uses `LosslessPersistence`: integrity errors block, but Strict Target-incompatible Composer values are preserved rather than rejected or lowered. This data-preservation guarantee does not imply that every historical effect is executable by the current Composer implementation or that every migrated project initializes a `DomainSession`; see [Project Format](08-project-format.md) §5. It preserves the JSON document, binary source/converted samples, and version/migration data through atomic save. “Export project package” may include presets/manifests but must not strip source assets, hardware parameters, or validation preferences/suppressions; a separate manifest can capture the current diagnostic report.

## 3. WAV/audio export

Options:

- song selection, start/end or loop count and tail;
- sample rate (44.1/48 kHz minimum where renderer supports), 16-bit PCM default and optional 32-bit float;
- master mono or duplicated stereo file; channel stems;
- renderer mode/version and optional console filter preset;
- the common manifest sidecar is mandatory; optional WAV-native metadata tags are separate.

Master output uses full nonlinear mixing. Stems preserve identical register/DMA timing. There are two distinct options:

1. **Isolated channel tap:** full APU/mixer runs; selected channel's contribution is tapped with documented nonlinear limitation.
2. **Solo render:** other channel outputs muted at mixer input; easier to audition but not the same mix and must be labeled.

No implicit normalization. Optional gain/dither is explicit. `hound::finalize` and all write/flush errors are checked before publication.

## 4. NSF export

Primary references: [NESdev NSF](https://www.nesdev.org/wiki/NSF), [NSF v1.61 specification reproduced by FCEUX](https://fceux.com/web/help/NSFFormat.html).

### 4.1 NSF is executable, not just note data

An NSF contains a 128-byte header plus 6502 machine code/music/DMC data. A player maps it, calls `INIT`, then periodically calls `PLAY`. Therefore ChipComposer must package an approved target driver/wrapper and compiled data. Serializing domain JSON into an NSF container is not sufficient.

### 4.2 Conservative NSF1 header requirements

| Offset | Export requirement |
|---|---|
| `$00–$04` | `NESM` + `$1A` |
| `$05` | Version `$01` |
| `$06/$07` | Total songs; 1-based starting song |
| `$08–$0D` | Little-endian load, `INIT`, `PLAY` addresses mapped to executable driver |
| `$0E–$6D` | 32-byte title/artist/copyright fields, NUL terminated (31 content bytes maximum) with explicit encoding/truncation policy |
| `$6E–$6F` | NTSC PLAY period in microseconds |
| `$70–$77` | Eight initial 4 KiB bank values, or all zero for nonbanked |
| `$78–$79` | PAL PLAY period |
| `$7A` | NTSC, PAL, or dual region |
| `$7B` | Zero for base-APU v1; expansion flags only with future support |
| `$7C–$7F` | Zero for conservative NSF1 output |
| `$80…` | Driver/wrapper/music/sample payload |

Do not copy newer NSF2/program-length interpretations into reserved NSF1 bytes. Address ranges/padding/bank transitions are statically validated. NSF text encoding is an explicit product option; do not silently emit invalid UTF-8 assumptions into fixed byte fields.

### 4.3 Banking

- All bank bytes zero: copy payload contiguously at load address.
- Any nonzero: payload is contiguous 4 KiB banks, initial mapping controls `$5FF8–$5FFF` windows, with load-offset padding.
- `$5FF8–$5FFF` is an **NSF-player abstraction**, not a generic cartridge mapper feature. Game export uses actual mapper/bank callbacks instead.
- Validate every code/data/DMC reference under initial and runtime bank states. Exercise bank switching in independent playback.

FamiStudio provides a concrete wrapper/layout reference: [`nsf.s`](https://github.com/BleuBleu/FamiStudio/blob/master/FamiStudio/Nsf/nsf.s), [`nsf.cfg`](https://github.com/BleuBleu/FamiStudio/blob/master/FamiStudio/Nsf/nsf.cfg), and [export logic](https://github.com/BleuBleu/FamiStudio/blob/master/FamiStudio/Source/IO/NsfFile.cs). These are behavioral references, not C# code adopted into the Rust application.

### 4.4 INIT/PLAY ABI and region

For classic NSF players:

- `INIT`: `A = song index minus one`; `X = 0 NTSC / 1 PAL`; returns with `RTS`.
- Only `A` and `X` are guaranteed meaningful; the player owns the stack and driver must not initialize it in INIT/PLAY.
- `PLAY`: called at selected speed period and returns with `RTS`.
- RAM/APU initialization follows spec/player environment, but driver must be robust on hardware players rather than relying on permissive emulator behavior.

Speed words are periods in microseconds, not integer frame rates. Exporter deliberately computes the configured period; common approximate values must not replace exact profile requirements. Dual region requires correct region pitch/noise/DMC tables and timing, not merely setting the region byte.

### 4.5 NSF outputs

```text
song.nsf
song.nsf.manifest.json
song.nsf.verify.json       # independent player/emulator results, when run
optional: song.driver-map.json / symbols for diagnostics
```

## 5. Sound driver strategy

### 5.1 Provisional initial driver

The provisional first target is the **FamiStudio Sound Engine release 4.5.4**, pinned to repository commit `07b8c22c6c84e568ee405301737056fd53998ca5` (`BleuBleu/FamiStudio`, tag `4.5.4`). This is a source candidate, not an accepted production dependency. The pin makes the investigation reproducible; it does not waive the Phase 0 semantic-conformance or human licensing gate.

The upstream documentation describes these relevant capabilities/limits:

- Base APU channels, with DPCM support enabled through configuration; NTSC/PAL and DPCM-bank support are feature/configuration choices.
- The default export limits are 17 songs and 64 instruments; optional extended-instrument support raises the instrument limit to 256. The documented pitch range is C0–B7. These are driver limits, not APU limits.
- FamiTracker and FamiStudio tempo modes are mutually exclusive within one engine build/configuration. The driver update is called once per frame; target timing and tempo mapping must be verified, not inferred from the APU frame counter.
- Optional features require matching engine build flags. Missing flags can cause BRK/undefined behavior.
- Hardware sweep is not supported by FamiStudio’s documented import feature set. ChipComposer Strict Target must reject/warn on hardware-sweep-only semantics unless a source-level mapping test proves a faithful representation; do not silently approximate it as equivalent.
- The upstream sound-engine source header states: “Copying and distribution of this file, with or without modification, are permitted in any medium without royalty provided the copyright notice and this notice are preserved in all source code copies.” This is a separate grant/notice, distinct from the repository’s top-level MIT `LICENSE`. Preserve the exact notice for distributed source; have a human review whether the planned source/binary packaging complies and approve the notice plan.

References: [official engine documentation](https://famistudio.org/doc/soundengine/), [official export documentation](https://famistudio.org/doc/export/), [pinned engine source](https://github.com/BleuBleu/FamiStudio/blob/07b8c22c6c84e568ee405301737056fd53998ca5/SoundEngine/famistudio_ca65.s), [repository license](https://github.com/BleuBleu/FamiStudio/blob/07b8c22c6c84e568ee405301737056fd53998ca5/LICENSE), [FamiStudio import documentation (hardware sweep limitations)](https://famistudio.org/doc/import/).

ChipComposer’s Rust exporter must generate the driver’s native song-data representation and required feature configuration from its own domain. No stable external, driver-neutral binary data ABI is assumed. The first implementation gate must produce one minimal base-APU song, build/package the pinned driver with explicit configuration, execute it in an independent player, and compare the documented strict subset against the direct engine. Until that fixture passes and a capability profile is approved, the driver remains provisional and strict NSF/game export is not production-ready. Driver ID, commit, configuration hash, required feature flags, and binary hash are part of compilation/export identity. The engine’s native initialization ABI is not NSF’s INIT ABI; the wrapper adapts them.

### 5.2 Alternatives and constraints

| Driver | Assessment |
|---|---|
| FamiTone2 v1.15 | Official archive explicitly public domain; attractive restricted base-2A03 target, but limited feature subset must be enforced. [Project](https://shiru.untergrund.net/code.shtml), [archive](https://shiru.untergrund.net/files/src/famitone2.zip). |
| Official FamiTracker v2.11 driver | Separately distributed but archive has no explicit license grant according to research; do not adopt until permission/license is resolved. |
| bhop | MIT-0 clean-room candidate but upstream WIP/missing PAL/grooves/etc.; not initial full target. [Repository](https://github.com/zeta0134/bhop). |
| Project-owned 6502 driver | Maximum control but major new runtime/conformance project; only after FamiStudio mapping fails documented requirements and human approval. |

FamiTracker/0CC GPL source is not copied into a permissive runtime by default. The exact vendored driver revision, binary build provenance, notices and license inventory accompany distributed artifacts. A CA65 or other assembler is build tooling; NSF export can use verified prebuilt driver/wrapper objects so composers do not need assembler installation. Game-source export states its toolchain requirement.

### 5.3 Required driver profile

The initial FamiStudio candidate profile SHALL explicitly record at least:

- driver ID `famistudio-sound-engine`, source tag/commit above, assembler version, binary hash, and per-file license/notice provenance;
- base-APU-only configuration for v1; PAL/NTSC selection, DPCM configuration, and the exact supported tempo mode;
- 17-song/64-instrument defaults and explicit feature-gated extensions; C0–B7 note range;
- driver feature flags derived from the compiled song; unsupported hardware sweep and unmapped raw-register semantics as Strict Target failures;
- supported effect/macro semantics, data encoding, init/play/update ABI, DPCM layout/banking, and resource/cycle limits.

These are initial candidate capabilities, not immutable guarantees: the mapping spike and source review must confirm the pinned revision before a profile is marked approved.

Every driver profile declares:

- data schema/effect/tempo/instrument capabilities and limits;
- NSF wrapper and native init/play/update ABI;
- source revision/hash/license and prebuilt binary hash;
- required feature flags derived from song;
- ZP/BSS/stack/PRG/fixed-bank memory;
- mapper/music/DPCM bank callbacks;
- region/timing support;
- channel/SFX ownership;
- worst-case measurement method and integration symbols.

No universal NES driver assumption is permitted.

## 6. Game-integration export

### 6.1 Different contract from NSF

A real game additionally needs iNES/NES 2.0/mapper layout, reset/NMI/IRQ vectors, console/game loop, native driver ABI, currently mapped song/sample data, and CPU/RAM budgets. Renaming NSF to `.nes` or copying `$5FF8` banking into a game is invalid.

ChipComposer exports inputs for a developer-controlled build, not an arbitrary ROM patch:

```text
game-export/
├── music/<song-data>.bin and/or <song-data>.s
├── samples/<sample>.dmc
├── driver/
│   ├── NOTICE and exact source dependency/prebuilt artifacts as configured
│   └── required-features.inc / configuration manifest
├── linker/
│   ├── memory-layout.json
│   ├── symbols.inc / symbols.h where applicable
│   └── example.<selected-toolchain>.cfg
├── include/music_manifest.json
├── INTEGRATION.md
└── verification/register-trace-or-report.json
```

### 6.2 Integration manifest fields

- target assembler/linker and driver revision;
- init/play/pause/stop/update calls and register/pointer conventions;
- song indexes/names and data addresses/banks;
- required feature flags and unsupported feature report;
- zero-page/BSS/stack/code/data sizes and reserved ranges;
- mapper fixed/switchable window assumptions and music/DPCM callbacks;
- sample address/length/rate/loop/bank and required mapping lifetime;
- NMI/IRQ/update scheduling and register-preservation requirements;
- measured/worst-case update cycle results and unresolved game-specific risks;
- channel/SFX arbitration policy.

For FamiStudio specifically, native `famistudio_init` uses region in A and music pointer in X/Y; `famistudio_music_play` uses a zero-based song in A; `famistudio_update` is called once/frame, ideally at end of NMI. This differs from NSF INIT and must be generated correctly. Missing feature flags can cause BRK/undefined behavior, so flags are emitted with data, not only mentioned in logs.

### 6.3 Memory and cycle validation

- Driver and active music data remain mapped during init/update.
- Active DMC bank remains mapped for the entire independent APU fetch/playback period, even after driver return.
- `$FFFA–$FFFF` vectors are reserved in a native ROM; no sample overlap.
- Validate 64-byte starts, `16n+1` lengths, mapper windows and bank identity.
- NTSC/PAL total video-frame cycles (~29,780.5/~33,247.5) are not a free audio budget. Game logic, PPU/OAM/input/mapper work consume them.
- Measure worst-case PLAY/update across complete songs and inside the real game with DMC/OAM active. FamiTracker's published 1,200–2,000 average cycles applies only to that driver/version and is not reused as a FamiStudio guarantee.
- DMC DMA can disrupt cycle-timed raster code even when average frame budget fits. Report this separately from average audio cost.

A **demo ROM player** is post-v1 scope. If approved, it requires a new ADR and a distinct `ExportTarget::DemoRom` contract with explicit mapper/startup/vectors and independent emulator/hardware testing; it must never be aliased to NSF or arbitrary game integration.

## 7. DMC conversion and sample export

References: [NESdev APU DMC](https://www.nesdev.org/wiki/APU_DMC), [FamiStudio DPCM documentation](https://famistudio.org/doc/dpcm).

### 7.1 Rust conversion pipeline

1. Read source WAV/raw DMC into a background job; validate encoding/channel/sample rate.
2. Preserve original source bytes.
3. Select `conversion.region` and its documented NTSC/PAL DMC rate table, then apply explicitly configured downmix, fixed-point gain if any, trimming, resampling and initial delta policy. Region is part of the converted-variant identity.
4. Encode 1-bit deltas LSB-first into the 7-bit output model: subtract 2 only at level ≥2 and add 2 only at level ≤125; otherwise leave the level unchanged rather than arithmetically saturating it.
5. Apply the selected length policy: `RejectIfIllegal` is the raw-DMC default; `PadToLegal` appends the minimum legal padding, repeating the final delta bit to avoid introducing a new ramp where hardware permits; `TruncateToLegal` requires explicit user confirmation. Any result >4081 bytes is rejected for one hardware sample unless a separately validated driver-level segmentation feature is exported. Raw passthrough never silently pads or truncates.
6. Verify decoded delta stream against conversion expectations and store settings/encoder version/hash.

The initial encoder should be a deterministic greedy delta encoder with a documented decision rule; “best-sounding” psychoacoustic optimization is a separate versioned option. Resampling quality/rate selection is product policy. Bit reversal, if offered for interoperability, is a named transform, not normal hardware encoding.

### 7.2 DMC artifact

A raw-DMC export request selects exactly one region variant; it never chooses a variant implicitly. A dual-region NSF carries both required variants and selects according to the NSF region ABI. Raw `.dmc` contains bytes only. Its mandatory manifest/sidecar records the common version/export fields plus selected region, source/conversion hashes, byte length, address register/value, length register/value, rate index/region, loop, initial output, bank and alignment/padding. Users may copy the raw bytes elsewhere, but the exporter always emits the sidecar because `.dmc` alone is not self-describing for automatic game layout.

## 8. MIDI interchange export

References: [FamiStudio MIDI import](https://famistudio.org/doc/import/#midi), [MIDI export](https://famistudio.org/doc/export/#midi), [implementation](https://github.com/BleuBleu/FamiStudio/blob/master/FamiStudio/Source/IO/MidiFile.cs).

Use `midly` to write Standard MIDI File. Map each selected APU channel to a configured MIDI track/channel and instrument/program. Choose PPQN and convert absolute ticks/grooves to MIDI delta/tempo events with a documented approximation.

The pre-export loss report includes:

- pattern reuse flattened into notes;
- envelopes/macros/effects omitted or approximated;
- slides optionally mapped to pitch bend with range policy;
- noise period→note and DMC sample/rate→note/program mappings are conventions;
- no faithful DPCM audio/instrument data;
- channel monophony/cuts and overlap resolution;
- tempo/groove/custom refresh approximations and 16-MIDI-channel limit;
- velocity/volume mapping choices.

MIDI cannot round-trip a ChipComposer composition. Native project remains source of truth.

## 9. Independent verification

### NSF

1. Static header/payload/address/bank/metadata checks.
2. Play every song/loop/region/bank/DMC transition in [NSFPlay](https://github.com/bbbradsmith/nsfplay), automatable through its contrib renderer.
3. Cross-check a second independent emulator/player such as [MesenCE](https://github.com/nesdev-org/MesenCE) or FCEUX.
4. Compare register traces/semantics and audio under matched filter settings; do not require arbitrary emulator WAVs to be bit-identical.
5. Hardware/flash-cart player test is required for the strongest hardware-compatible claim, especially stack/ABI behavior.

### Game integration

- Assemble/link example in a clean documented toolchain.
- Run mapper/bank/vector/DMC-lifetime tests on independent emulator.
- Test actual game under worst load for game-specific certification; NSF success is insufficient.

External players/emulators are development/verification tools with their own licenses, not silently bundled runtime dependencies.

## 10. Export acceptance matrix

| Target | Mandatory acceptance |
|---|---|
| Native project | Full round-trip, migrations, source/converted hash identity, failure-safe save |
| WAV | Golden PCM/trace hash, block-size independence, correct master/stem labels |
| NSF | Static validation + independent playback of all songs/regions/banks + driver parity corpus |
| Game data | Clean example assembly/link/run + ABI/memory/DMC layout validation + integration manifest |
| DMC | Deterministic bytes, legal length/address/layout, independent decode comparison |
| MIDI | Independent SMF parser reads file; loss report covers all omitted/approximated semantics |
