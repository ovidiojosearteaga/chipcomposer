# Domain Model

**Status:** proposed logical schema  
**Notation:** Rust snippets are interface sketches, not implementation. `Vec`, `String`, and numeric constraints describe ownership and serialization; implementation may use validated newtypes without changing semantics.

> **Pre-freeze implementation note (2026-12-03):** the headless implementation
> currently uses project format v2 and adds optional instrument
> `preset_metadata`, expanded create/delete/volume commands, and independent
> `DuplicatePattern` content. `EffectTiming` is structural metadata for
> validation/display; execution/tick descriptors remain `nes-engine` policy.
> The sketches below remain the proposed baseline and are not frozen.

## 1. Design rules

- Stable typed IDs connect entities; array positions are never permanent references.
- The implemented `DomainCommand` set provides validated transactional operations for a supported subset of composition edits. It is not complete coverage of every possible `Project` mutation; command/API coverage remains provisional.
- Channel-specific types prevent impossible controls from appearing generic. Serialization still requires channel/kind cross-validation.
- Musical events are row/tick based. Piano-roll note spans are derived by pairing note-ons with cuts/retrigger/order boundaries.
- Hardware profiles describe the APU/region; driver profiles describe runtime capabilities. Neither is inferred from the other.
- Project validation is deterministic and independent of whether an audio device is open.
- Public `Project` fields remain available and the Rust domain source API is
  provisional. `ProjectSession` commands are the supported, tested transactional
  mutation path for the operations they currently implement; they do not cover
  every field or possible mutation. Direct field mutation is possible but is
  outside transaction, revision, validation, and history guarantees. The
  Project JSON Schema v2 freeze is separate from this Rust API and mutation
  policy.

## 2. Entity relationship diagram

```mermaid
erDiagram
    PROJECT ||--|{ SONG : contains
    PROJECT ||--|{ PATTERN : owns
    PROJECT ||--|{ INSTRUMENT : owns
    PROJECT ||--|{ DMC_SAMPLE : owns
    PROJECT ||--|| EXPORT_CONFIG : stores
    PROJECT }o--|| HARDWARE_PROFILE : selects
    SONG ||--|{ SECTION : orders
    SECTION ||--|{ ORDER_ROW : contains
    ORDER_ROW }o--o| PATTERN : references_per_channel
    PATTERN ||--|{ ROW : contains
    ROW ||--o| NOTE_EVENT : may_trigger
    ROW ||--o{ EFFECT_EVENT : may_execute
    ROW }o--o| INSTRUMENT : selects
    INSTRUMENT }o--o| DMC_SAMPLE : references
    SONG ||--|| SONG_TIMING : uses
    EXPORT_CONFIG }o--|| DRIVER_PROFILE : selects
```

## 3. Identifiers and common values

```rust
pub struct ProjectId(pub u32);
pub struct SongId(pub u32);
pub struct SectionId(pub u32);
pub struct PatternId(pub u32);
pub struct InstrumentId(pub u32);
pub struct SampleId(pub u32);

pub use nes_hardware::{Channel, Region}; // canonical hardware-owned types; not duplicate domain enums

pub struct RowIndex(pub u32);
pub struct TickIndex(pub u64);
pub struct MidiNote(pub u8);       // 0..=127; validation is channel/region-specific
pub struct PeriodIndex(pub u8);    // 0..=15 where used by Noise/DMC
```

IDs are allocated by the persisted global `next_id` counter shared by all entity kinds and are not reused during a project's lifetime, including after deletion/undo. A project-local `u32` is sufficient for deterministic human-readable files and tests. Project identity across exports can use a separate UUID if collaboration requires it later; that is not necessary for internal references.

`Channel` ordering is fixed as Pulse 1, Pulse 2, Triangle, Noise, DMC for arrays and UI. Serialization uses names, not numeric discriminants, to remain readable and robust.

## 4. Project

```rust
pub struct Project {
    pub id: ProjectId,
    pub metadata: ProjectMetadata,
    pub hardware: HardwareProfile,
    pub songs: Vec<Song>,
    pub patterns: Vec<Pattern>,
    pub instruments: Vec<Instrument>,
    pub samples: Vec<DmcSample>,
    pub export: ExportConfiguration,
    pub validation: ValidationPreferences,
    pub extensions: Extensions,
    pub next_id: u32,
}

pub struct ProjectMetadata {
    pub title: String,
    pub author: String,
    pub copyright: String,
    pub comments: String,
    pub created_with: String,
    pub revision: u64,
}

pub struct HardwareProfile {
    pub model: BaseApuModel,
    pub accuracy: AccuracyProfile,
}

pub enum BaseApuModel { Rp2a03, Rp2a07 }
pub enum AccuracyProfile { DocumentedDigital, ConsoleCompatiblePreview }

impl BaseApuModel {
    pub fn region(&self) -> Region {
        match self { Self::Rp2a03 => Region::Ntsc, Self::Rp2a07 => Region::Pal }
    }
}
```

- `revision` increments on each committed document transaction and selects compilation/validation cache keys.
- `created_with` is informational, not used to choose behavior after migration.
- Hardware profile changes trigger full recompilation and revalidation because period/timing results differ.
- Expansion audio is not a hidden enum variant in v1. A future major profile extension must revise compiler, validation, UI, and export together.

## 5. Song, sections, and arrangement

```rust
pub struct Song {
    pub id: SongId,
    pub name: String,
    pub timing: SongTiming,
    pub sections: Vec<Section>,
    pub loops: Vec<LoopPoint>,
    pub extensions: Extensions,
}

pub struct Section {
    pub id: SectionId,
    pub name: String,
    pub color: Option<SectionColor>,
    pub orders: Vec<OrderRow>,
}

pub struct OrderRow {
    pub row_count: u32,
    pub cells: [Option<PatternId>; 5],
}

pub struct SongTiming {
    pub ticks_per_row: Vec<u8>, // nonempty finite groove; each value validated > 0
    pub rows_per_beat: u8,
    pub refresh: RefreshProfile,
}

pub enum RefreshProfile {
    Standard,                         // selected region's driver refresh
    CustomRefresh { period_us: u32 }, // target support required; not an APU timer claim
}

pub struct SongPosition {
    pub section: SectionId,
    pub order: u32,
    pub row: RowIndex,
}

pub struct LoopPoint {
    pub scope: LoopScope,
    pub target: SongPosition,
}

pub enum LoopScope {
    Song,
    Section { section: SectionId },
    Order { section: SectionId, order: u32 },
}
```

### Arrangement invariants

- A project contains at least one song; a song at least one section; a section at least one order row in a valid nonempty composition.
- `row_count` and pattern lengths have explicit configured upper bounds to prevent resource exhaustion. The initial recommended maximum is 1024 rows/order and 65,536 orders/song, subject to performance/resource tests; these are software limits, not APU facts.
- Every pattern reference resolves and matches the cell's channel.
- An event at or beyond its pattern `row_count` is invalid. A referenced pattern longer than the order row produces a truncation diagnostic; Strict Target rejects rather than silently clipping. A shorter pattern contributes no further events after its final row, but an already active note continues until a later cut/retrigger/driver termination rather than being implicitly silenced.
- There is at most one loop per `LoopScope`; each target resolves to a position inside its declared scope (song, section, or order). At a loop boundary, the most specific applicable scope takes precedence: order, then section, then song. A target loop repeats until disabled or the playback scope changes. Export drivers that cannot represent a nested scope reject it rather than silently changing the loop. Deleting/reordering sections or orders must remap all scopes/targets transactionally or be rejected with affected loop diagnostics; dangling loops are never saved.
- Empty channel cells contribute no new pattern events; they do not implicitly cut a sounding note or reset channels unless the driver contract explicitly says so.

### Timing semantics

One tick is one invocation of the engine/driver music update. `ticks_per_row` is a repeating groove indexed by the **absolute song-row ordinal**: the sum of `row_count` values from the beginning of the song to the current row, including section/order boundaries. Its phase is derived from the arrangement position, not wall time or callback count. Starting the song begins at ordinal zero; seeking or looping to a position uses that position's canonical ordinal, so the same arrangement position has the same groove phase. With `R` rows per beat, constant `S` ticks/row, and refresh `F` Hz:

```text
nominal BPM = 60 × F / (S × R)
```

For a groove, BPM is a nominal average over the full groove; instantaneous row durations differ. BPM editing searches supported speed/groove values and shows the exact result. Standard NSF refresh rates and game vblank timing are driver/export concerns; APU frame-counter ticks are not automatically the music tick.

## 6. Patterns, rows, and note events

Patterns are channel-specific to support independent reuse in the five-column order matrix.

```rust
pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    pub channel: Channel,
    pub row_count: u32,
    pub rows: Vec<PatternRow>, // sparse representation permitted; missing row = all empty
}

pub struct PatternRow {
    pub row: RowIndex,
    pub note: Option<NoteEvent>,
    pub instrument: Option<InstrumentId>,
    pub volume: Option<VolumeOperation>,
    pub effects: Vec<EffectEvent>,
}

pub struct NoteEvent {
    pub value: NoteValue,
    pub articulation: Articulation,
}

pub enum NoteValue {
    Chromatic(MidiNote),
    Noise { period: PeriodIndex },
    Dmc { rate: PeriodIndex },
    Cut,
    Release,
}

pub enum Articulation { Normal, Legato }

pub enum VolumeOperation {
    Set(u8),                  // valid range depends on channel/driver; not Triangle APU volume
    DriverOffset(i8),         // explicitly software/driver behavior
}
```

### Note and duration rules

- Empty `note` means no new trigger. `Cut` and `Release` are distinct explicit events.
- A piano roll is opened for an **arrangement occurrence** `{song, section, order, channel, pattern}`, not merely a pattern ID. A span starts at a non-stop note and ends at the next cut/release/retrigger or defined driver termination in the compiled occurrence sequence. At an order boundary the roll shows a continuation marker when the note persists into the next occurrence; it does not invent a cut. Hardware counters can still end sound earlier than the graphical span.
- Pattern-content edits affect every reuse of that pattern, while terminal-duration/continuation visualization is occurrence-specific. Inserting a cut at the pattern's terminal row is a normal pattern edit and therefore affects every reuse; the UI warns about the reuse count before committing it.
- A channel pattern represents one monophonic event stream. Overlapping graphical notes cannot be stored as simultaneous independent voices. The editor requests retrigger/cut resolution before committing overlaps.
- `Chromatic` is valid only on pulse/triangle. `Noise` selects one of 16 period indices; perceived-pitch labels are a mapping aid. `Dmc` selects one of 16 rates; the instrument selects the sample.
- Instrument change without note-on is legal when the driver defines it; otherwise validation marks it unsupported rather than assuming immediate register behavior.
- `Legato` means no ordinary retrigger only where the channel/driver supports it. It cannot bypass counter/timer requirements.

This is a deliberately explicit model: it can store unsupported configurations for Composer-mode diagnostics, but its types do not invent extra channels or triangle volume.

## 7. Effects

```rust
pub struct EffectEvent {
    pub column: u8,
    pub effect: EffectId,
    pub operand: EffectOperand,
}

pub struct EffectId(pub String); // stable registry key, e.g. "pitch.slide_up"

pub enum EffectOperand {
    None,
    Byte(u8),
    Word(u16),
    Pair { high: u8, low: u8 },
    Signed(i16),
}
```

The registry—not an open-ended match in the GUI—defines applicability, encoding, a structural timing/display classification, and driver support. It does not define execution scheduling. Registry keys are strings in files to permit graceful unknown-effect diagnostics. Built-in IDs are stable and namespaced; project-specific extensions use `x.<namespace>.<name>` and are rejected by strict drivers that do not implement them.

**Boundary note:** the implementation's `EffectTiming` value is a structural
classification used for validation/display. It is not an engine execution
descriptor; tick scheduling and effect execution semantics remain owned by
`nes-engine`.

Effects are ordered within a row by the stored `column` index. Rows are validated so effect columns are unique and sorted; duplicate columns are integrity errors rather than relying on incidental `Vec` order. `DomainCommand::SetEffect` must use the same column as a supplied `EffectEvent` (or the transaction is rejected), preventing command/event disagreement. Multiple writes to the same register/state on one tick follow documented compiler column ordering and generate a warning if musically ambiguous.

## 8. Instruments

```rust
pub struct Instrument {
    pub id: InstrumentId,
    pub name: String,
    pub tags: Vec<String>,
    pub preset_metadata: Option<PresetMetadata>, // format v2
    pub parameters: InstrumentParameters,
    pub sequences: InstrumentSequences,
    pub extensions: Extensions,
}

pub struct PresetMetadata {
    pub author: String,
    pub description: String,
    pub created_with: String,
}

pub enum InstrumentParameters {
    Pulse(PulseInstrument),
    Triangle(TriangleInstrument),
    Noise(NoiseInstrument),
    Dmc(DmcInstrument),
}

pub struct PulseInstrument {
    pub duty: DutyIndex,
    pub volume_mode: PulseVolumeMode,
    pub sweep: Option<SweepSettings>,
    pub length: LengthPolicy,
}

pub enum PulseVolumeMode {
    Constant { volume: u8 },
    HardwareEnvelope(EnvelopeSettings),
    DriverSequence, // values live in InstrumentSequences; driver required
}

pub struct EnvelopeSettings {
    pub period: u8,
    pub looped: bool,
    pub start_on_note: bool,
}

pub struct SweepSettings {
    pub period: u8,
    pub negate: bool,
    pub shift: u8,
    pub enabled: bool,
}

pub struct TriangleInstrument {
    pub linear_counter: u8,
    pub control: bool,
    pub length: LengthPolicy,
    pub retrigger: TriangleRetriggerPolicy,
}

pub struct NoiseInstrument {
    pub mode: NoiseMode,
    pub volume_mode: NoiseVolumeMode,
    pub length: LengthPolicy,
}

pub struct DmcInstrument {
    pub sample: SampleId,
    pub looped: bool,
    pub initial_output: Option<u8>,
}
```

`LengthPolicy`, `TriangleRetriggerPolicy`, and sequence structures are detailed by the engine/driver contract because note-cut behavior is runtime policy. A length-table index is validated against hardware; it is not stored as an arbitrary millisecond duration unless the compiler explicitly derives a table value.

### Instrument sequences

```rust
pub struct InstrumentSequences {
    pub volume: Option<MacroSequence<u8>>,
    pub duty: Option<MacroSequence<DutyIndex>>,
    pub arpeggio: Option<MacroSequence<ArpeggioStep>>,
    pub pitch: Option<MacroSequence<i16>>,
}

pub struct MacroSequence<T> {
    pub steps: Vec<T>,
    pub loop_point: Option<u32>,
    pub release_point: Option<u32>,
    pub speed_ticks: u8,
}
```

Sequences are driver programs, not extra APU registers. Only applicable sequences are accepted for an instrument kind. Arbitrary software volume sequence and hardware envelope are mutually exclusive unless a specific driver documents composition behavior.

## 9. DMC samples

```rust
pub struct DmcSample {
    pub id: SampleId,
    pub name: String,
    pub source: SourceAudioAsset,
    pub variants: Vec<DpcmVariant>, // at least one; unique conversion.region per sample
}

pub struct DpcmVariant {
    pub conversion: DpcmConversionSettings,
    pub converted: ConvertedSampleRef,
    pub placements: Vec<SamplePlacement>,
}

pub struct SourceAudioAsset {
    pub path: String,
    pub sha256: String,
    pub format: String,
}

pub struct ConvertedSampleRef {
    pub path: String,
    pub sha256: String,
    pub byte_len: u32,
    pub encoder_version: String,
}

pub struct SamplePlacement {
    pub driver_bank: u32,
    pub cpu_address: u16,
}

pub struct DpcmConversionSettings {
    pub source_mode: DpcmSourceMode,
    pub region: Region, // selects the documented NTSC/PAL DMC rate table and is part of asset identity
    pub downmix: DownmixMode,
    pub trim_frames: Option<TrimRange>,
    pub gain_milli_db: i32,
    pub resampler: String,
    pub resampler_version: String,
    pub target_rate_index: PeriodIndex,
    pub initial_delta: u8,
    pub length_policy: DpcmLengthPolicy,
}

pub enum DpcmSourceMode { WavPcm, RawDmcPassthrough }
pub enum DownmixMode { Left, Right, Mean, Mono, Channel(u8) }
pub struct TrimRange { pub start_frame: u64, pub end_frame_exclusive: u64 }
pub enum DpcmLengthPolicy { RejectIfIllegal, PadToLegal, TruncateToLegal }
```

- Source and each region-specific converted variant are separate content-addressed assets. `conversion.region` selects the NTSC/PAL rate table and is part of the variant identity/hash; each sample has at most one variant per region. Strict compilation selects the variant matching `project.hardware.model.region()` and reports a missing variant rather than using the wrong region's bytes. Dual-region NSF export requires both variants.
- Address and length encodings are derived/validated independently for each variant from its placements and byte count, not trusted as arbitrary serialized values. Different regions may require different lengths/layouts.
- Multiple placements can support driver banking but duplicate memory cost is reported per variant. Default strict profile uses the fixed DMC window supported by the selected driver.
- Encoder settings include all operations needed to reproduce converted bytes (source mode, downmix, trim, fixed-point gain, resample filter/version, length policy). No normalization, dither, or additional processing is implicit; adding it requires a versioned schema/converter change. Raw DMC passthrough preserves source bytes and validates their hardware encoding rather than secretly reconverting them.

## 10. Hardware/driver/export configuration

```rust
pub struct DriverRef {
    pub id: String,
    pub version: String,
}

// Project format v2 scope. Includes the selected driver only.
pub struct ExportConfiguration {
    pub driver: DriverRef,
}

// Future export groups are not v2 fields. Adding them requires a new project
// format version and migration review.
// pub struct FutureExportConfiguration {
//     pub driver: DriverRef,
//     pub nsf: NsfOptions,
//     pub game: GameIntegrationOptions,
//     pub render: RenderOptions,
//     pub midi: MidiExportOptions,
// }

pub enum CompositionMode { Composer, StrictTarget }

pub struct ValidationPreferences {
    pub mode: CompositionMode, // single source read by ProjectSession::apply and validate_project
    pub suppressions: Vec<WarningSuppression>,
}
```

**Owner decision OD-09 (2026-12-04):** the current driver-only
`ExportConfiguration` is the implemented v2 scope. It explicitly excludes
NSF/game/render/MIDI option groups. Adding any of those groups requires a new
project-format version and a documented format-version review. The owner has
authorized a Project JSON Schema v2-only freeze; the exact inventory, including
`ExportConfiguration`, remains subject to Record A owner approval. The
pseudo-type above is illustrative only and is not implemented.

A `DriverProfile` is resolved from a versioned registry, not serialized as trusted capabilities supplied by a project file. Custom drivers require a signed/trusted local registration decision or explicit user approval; loading a project never installs executable code.

## 11. Validation model

**Approved in-process core (owner decision ODR-03, 2026-12-06):**

```rust
pub const DIAGNOSTIC_SCHEMA_VERSION: u32 = 1;

pub struct Diagnostic {
    pub rule_id: RuleId,
    pub severity: Severity,
    pub layer: RuleLayer,
    pub stage: AnalysisStage,
    pub message: String,
    pub location: Option<ProjectLocation>,
}
```

The six fields above are the approved in-process representation only.
`DIAGNOSTIC_SCHEMA_VERSION` is a Rust constant, not a serialized version field.
Diagnostic Serde/wire compatibility, long-term `RuleId` values,
warning-suppression behavior/persistence, and compiler-facing completeness are
not part of this boundary. The following fuller sketch is a **future proposal**,
not an implemented contract; rule versions, related locations/layers, target
identity, source references, observed/expected values, remediation, loss
behavior, and full suppression metadata remain provisional. Diagnostics are
not persisted in project or preset packages.

```rust
pub struct Diagnostic {
    pub rule_id: RuleId,
    pub rule_version: u32,
    pub severity: Severity,
    pub layer: RuleLayer,                 // primary provenance
    pub related_layers: Vec<RuleLayer>,   // e.g. Driver primary, Emulation related
    pub stage: AnalysisStage,
    pub target: Option<TargetIdentity>,
    pub source_references: Vec<SourceReference>,
    pub suppression: Option<WarningSuppression>,
    pub primary_location: Option<ProjectLocation>,
    pub related_locations: Vec<ProjectLocation>, // includes every reused-pattern occurrence
    pub observed: String,
    pub expected: Option<String>,
    pub message_key: String,
    pub remediation: Vec<Remediation>,
    pub non_strict_loss: Option<LossBehavior>, // None = never waivable
}

pub enum Severity { Info, Warning, Error }
pub enum RuleLayer { Integrity, Hardware, Driver, Export, Emulation, ProductPolicy }
pub enum AnalysisStage {
    SchemaReference,
    StaticHardware,
    DriverCapability,
    CompiledTimeline,
    ExportLayout,
    MeasuredRuntime,
}

pub struct TargetIdentity {
    pub hardware_model: BaseApuModel,
    pub driver: Option<DriverRef>,
    pub export_target: Option<String>,
}

pub struct SourceReference {
    pub authority: ReferenceAuthority,
    pub label: String,
    pub locator: String, // NESdev URL+section or versioned driver/export/product contract section
}

pub enum ReferenceAuthority { Nesdev, Driver, ExportContract, ProductPolicy, Verification }

pub struct WarningSuppression {
    pub rule_id: RuleId,
    pub scope: SuppressionScope,
    pub reason: String,
}

pub enum SuppressionScope {
    ExactInstance(ProjectLocation),
    Channel(Channel),
    Rule,
    Project,
}

pub enum LossBehavior {
    SilenceEvent,
    OmitEvent,
    OmitEffect,
    ApproximateValue,
    RenderComposerPreview,
}

pub enum ProjectLocation {
    Song { song: SongId },
    Section { song: SongId, section: SectionId },
    Cell { song: SongId, section: SectionId, order: u32, channel: Channel },
    PatternUse { song: SongId, section: SectionId, order: u32, channel: Channel, pattern: PatternId },
    Event { pattern: PatternId, row: RowIndex, field: FieldId },
    Instrument { instrument: InstrumentId },
    Sample { sample: SampleId },
    Export,
}
```

Strict Target validation occurs **before commit** and rejects errors as one transaction. Composer mode commits representable domain data with diagnostics. Export then follows the explicit `LosslessPersistence`, `Strict`, or `AcknowledgedNonStrict` state machine; native persistence preserves target-incompatible values, while musical targets apply their validation/waiver rules. Structural schema violations (bad references, wrong pattern channel, impossible enum constraints) are always rejected because they are document integrity, not creative experimentation.

## 12. Domain commands and history

```rust
pub enum DomainCommand {
    SetNote { pattern: PatternId, row: RowIndex, note: Option<NoteEvent> },
    SetInstrument { pattern: PatternId, row: RowIndex, instrument: Option<InstrumentId> },
    SetEffect { pattern: PatternId, row: RowIndex, column: u8, effect: Option<EffectEvent> },
    ResizePattern { pattern: PatternId, rows: u32 },
    SetOrderPattern { song: SongId, section: SectionId, order: u32, channel: Channel, pattern: Option<PatternId> },
    DuplicatePattern { source: PatternId, deep: bool },
    UpdateInstrument { instrument: InstrumentId, change: InstrumentChange },
    ImportSample { sample: DmcSample },
    Batch { label: String, commands: Vec<DomainCommand> },
}
```

`Batch` is atomic and one history item. The real command set also covers songs, sections, timing, loops, settings, and sample layout. Command application returns changed entity IDs and diagnostics. History stores inverse commands or before/after patches with bounded memory; large sample bytes are content-addressed rather than duplicated per undo step.

### Implemented command deltas (pre-freeze)

The prototype adds `SetVolume`, create/delete commands for songs, sections,
order rows, patterns, and samples, and preset import. `DuplicatePattern` is
implemented as `DuplicatePattern { source }` and always creates independent
pattern content; the earlier `deep` flag sketch is not implemented. Public
command/change enums are `#[non_exhaustive]` so additive variants remain
possible. These deltas require the Phase 1 freeze review decision recorded in
`docs/implementation/phase-1d-api-format-freeze-review.md`.

## 13. Domain invariants for implementation tests

1. Every reference resolves and has the expected channel/kind.
2. Project IDs are unique and counters exceed all allocated IDs.
3. Pattern rows are sorted, unique, and in bounds; effect events are sorted by unique column indices.
4. Order cells are channel compatible; loops and song positions resolve.
5. An instrument's sequences and sample references match its kind.
6. DMC variants have unique regions, matching converted assets/hashes and legal per-variant layouts; the active/dual export regions have required variants.
7. Applying then inverting any command restores byte-equivalent canonical domain state.
8. Saving/loading preserves canonical state, IDs, hardware values, and extensions.
