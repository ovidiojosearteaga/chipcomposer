# Record A — Project JSON Schema v2 Freeze Inventory

**Prepared:** 2026-12-06  
**Status:** **APPROVED / FROZEN** by the project owner on 2026-12-06, limited
strictly to this exact inventory and its stated guarantees and exclusions.  
**Scope authorization:** ODR-01 through ODR-07 in
[`00-owner-decisions.md`](00-owner-decisions.md).  
**Review evidence:** Rust Architect scope/implementation reviews
`09-rust-architect-contract-freeze-review.md` and
`11-rust-architect-implementation-review.md`; Music Domain reviews
`10-music-domain-contract-review.md` and
`14-music-domain-implementation-review.md`. The 09/10 reviews predate this
exact symbol inventory; 11 identified bounded corrections, and the targeted
recheck is recorded in `16-rust-architect-inventory-recheck.md`. Hardware label
and sequencing reviews are recorded in `17-hardware-schema-label-review.md` and
`18-sequencing-loop-review.md`. Focused independent QA passed
(`15-independent-qa-closure-review.md`), including a targeted ODR-06 wording
recheck; the project owner approved this exact inventory on 2026-12-06
(see §7).

> This record is a wire-format inventory, not a freeze of the complete Rust
> public API. It describes the implemented Project JSON v2 shape and the exact
> compatibility behavior approved by the project owner. It does not freeze
> validation-rule semantics, package codec implementation details, warning
> suppression behavior, compiler/runtime behavior, or driver ABI. Do not infer
> Phase 0 exit or Milestone 1 acceptance from this record.

## 1. Owner approval scope

The owner's approval applies only to:

1. the Project JSON v2 structures and serialized properties listed in §2;
2. the required/optional, tag, enum spelling, unknown-field, extension, and
   canonical-output rules listed in §§2–3;
3. the v1-to-v2 migration and documented historical effect limitation in §4;
4. the narrow, supporting package/store and in-process Diagnostic guarantees
   in §5.

The owner is **not** being asked to freeze Rust struct/enum visibility,
constructors, method signatures, complete command coverage, raw diagnostic
Serde, stable RuleId values, suppression semantics, concrete codec methods,
generic asset-byte transfer, domain validation as a whole, or engine/driver
behavior.

The numbered schema is the implementation-defined Serde JSON shape in
`crates/nes-domain`, not a separate JSON Schema-draft file. ZIP archive bytes,
compression, timestamps, and platform-specific archive metadata are not part of
this inventory.

## 2. Frozen Project JSON v2 symbol inventory

### 2.1 Notation and global Serde behavior

- **R** — required JSON property. A missing required property fails typed
  deserialization.
- **O** — optional value represented by `Option<T>`. Missing input is accepted
  as `None`. Unless otherwise noted, canonical serialization emits the property
  with `null` for `None`.
- **R-canonical / O-input** — canonical v2 output always emits the property,
  but the v2 reader accepts an omitted property as `None`.
- Struct and tagged-enum core payloads reject unknown fields. Unknown keys and
  values are accepted only inside the explicit `Extensions` maps described
  below.
- Serde's Rust visibility, public fields, constructors, and derive-generated
  Rust API are not frozen by these JSON guarantees.
- JSON integer properties deserialize to the declared Rust integer width. Any
  additional musical, hardware, driver, or resource validity rule is not made a
  schema rule merely because its field has an integer type.

### 2.2 Root and project configuration

All properties on the root `Project` object are required and emitted. The root
uses `#[serde(deny_unknown_fields)]`.

| Serialized object/type | Exact v2 properties or enum values | Serde and schema notes |
|---|---|---|
| `Project` (`project.rs`) | `id: ProjectId`; `metadata: ProjectMetadata`; `hardware: HardwareProfile`; `songs: Vec<Song>`; `patterns: Vec<Pattern>`; `instruments: Vec<Instrument>`; `samples: Vec<DmcSample>`; `export: ExportConfiguration`; `validation: ValidationPreferences`; `extensions: Extensions`; `next_id: u32` | All **R**. Unknown root properties fail. Empty arrays/maps are allowed by the JSON shape; deeper document validity is separate. |
| `ProjectMetadata` | `title`, `author`, `copyright`, `comments`, `created_with`: string; `revision: u64` | All **R**; unknown properties fail. `created_with` is data, not a runtime selector. |
| `HardwareProfile` | `model: BaseApuModel`; `accuracy: AccuracyProfile` | Both **R**. There is no serialized `region` property. |
| `BaseApuModel` | `Rp2a03` → `"rp2a03"`; `Rp2a07` → `"rp2a07"` | Exact string enum; other values fail. Region is derived from model. |
| `AccuracyProfile` | `DocumentedDigital` → `"documented_digital"`; `ConsoleCompatiblePreview` → `"console_compatible_preview"` | Exact string enum; does not establish an analog/console-identity claim. |
| `ExportConfiguration` | `driver: DriverRef` | `driver` **R**; no NSF/game/render/MIDI option groups in v2. |
| `DriverRef` | `id: String`; `version: String` | Both **R**. Driver meaning/provenance remains outside this schema freeze. |
| `ValidationPreferences` | `mode: CompositionMode`; `suppressions: Vec<WarningSuppression>` | Both **R**. This freezes the JSON shape, not suppression application, lifecycle, or RuleId policy. |
| `CompositionMode` | `Composer` → `"composer"`; `StrictTarget` → `"strict_target"` | Exact string enum; other values fail. |
| `WarningSuppression` | `rule_id: RuleId` (JSON string); `scope: SuppressionScope`; `reason: String` | All **R**. RuleId values and suppression semantics are provisional; this row freezes only the encoded v2 shape. |

### 2.3 Identifiers, channels, regions, and scalar values

| Serialized type | JSON representation |
|---|---|
| `ProjectId`, `SongId`, `SectionId`, `PatternId`, `InstrumentId`, `SampleId`, `RowIndex`, `MidiNote`, `PeriodIndex`, `DutyIndex`, `ArpeggioStep` (`ids.rs`) | `#[serde(transparent)]` integer: respectively `u32`, `u32`, `u32`, `u32`, `u32`, `u32`, `u32`, `u8`, `u8`, `u8`, `i8`. `TickIndex` is not present in the Project JSON object graph and is excluded. |
| `FieldId`, `EffectId`, `RuleId` | `#[serde(transparent)]` string. `RuleId` JSON values are not a stable rule catalog. |
| `SectionColor` | `#[serde(transparent)] u32`, documented display encoding `0xRRGGBB`. |
| `Channel` | Custom string serializer/parser: `"pulse1"`, `"pulse2"`, `"triangle"`, `"noise"`, `"dmc"`. Numeric discriminants and other strings are rejected. |
| `Region` | Custom string serializer/parser: `"ntsc"` or `"pal"`. |

`Channel` and `Region` belong to `nes-hardware`; their serialized spellings
above are the Project JSON occurrences implemented by
`serde_helpers::{channel,region}`. This does not freeze hardware behavior,
tables, or additional Rust APIs.

### 2.4 Songs and arrangement

| Serialized object/type | Exact properties or variants | Requiredness and Serde behavior |
|---|---|---|
| `Song` (`song.rs`) | `id: SongId`; `name: String`; `timing: SongTiming`; `sections: Vec<Section>`; `loops: Vec<LoopPoint>`; `extensions: Extensions` | All **R**; unknown properties fail. |
| `Section` | `id: SectionId`; `name: String`; `color: Option<SectionColor>`; `orders: Vec<OrderRow>` | `id`, `name`, `orders` **R**; `color` **O**, missing/null accepted and canonical `None` emits `null`. |
| `OrderRow` | `row_count: u32`; `cells: [Option<PatternId>; 5]` | Both **R**. `cells` has exactly five elements in canonical channel order; each element is an ID or `null`. |
| `SongTiming` | `ticks_per_row: Vec<u8>`; `rows_per_beat: u8`; `refresh: RefreshProfile` | All **R**. Timing validity is handled by validation, not JSON shape. |
| `RefreshProfile` | Internally tagged by `"type"`: `"standard"`; `"custom_refresh"` with `period_us: u32` | `custom_refresh.period_us` **R**. Unknown variant/payload properties fail, including on the no-payload `standard` variant. |
| `SongPosition` | `section: SectionId`; `order: u32`; `row: RowIndex` | All **R**; unknown properties fail. |
| `LoopPoint` | `scope: LoopScope`; `target: SongPosition` | Both **R**; unknown properties fail. |
| `LoopScope` | Internally tagged by `"type"`: `"song"`; `"section"` with `section: SectionId`; `"order"` with `section: SectionId`, `order: u32` | Payload properties are **R** where present. Unknown fields fail, including on `"song"`. |

### 2.5 Patterns, notes, volumes, and stored effects

| Serialized object/type | Exact properties or variants | Requiredness and Serde behavior |
|---|---|---|
| `Pattern` (`pattern.rs`) | `id: PatternId`; `name: String`; `channel: Channel`; `row_count: u32`; `rows: Vec<PatternRow>` | All **R**; unknown properties fail. |
| `PatternRow` | `row: RowIndex`; `note: Option<NoteEvent>`; `instrument: Option<InstrumentId>`; `volume: Option<VolumeOperation>`; `effects: Vec<EffectEvent>` | `row`, `effects` **R**; the three `Option` properties **O** and canonically emitted as null when absent. |
| `NoteEvent` | `value: NoteValue`; `articulation: Articulation` | Both **R**. |
| `NoteValue` | Internally tagged by `"type"`: `"chromatic"` with `midi: MidiNote`; `"noise"` with `period: PeriodIndex`; `"dmc"` with `rate: PeriodIndex`; `"cut"`; `"release"` | Variant payload properties **R** where present. Unknown fields fail, including unit variants. |
| `Articulation` | `"normal"`; `"legato"` | Exact string enum. |
| `VolumeOperation` | Internally tagged by `"type"`: `"set"` with `value: u8`; `"driver_offset"` with `offset: i8` | Payload property **R**. Unknown payload fields fail. |
| `EffectEvent` | `column: u8`; `effect: EffectId` (string); `operand: EffectOperand` | All **R**; effect registry meanings/semantics are provisional. |
| `EffectOperand` | Adjacent tags: `"type"` plus `"value"` where applicable. `"none"` canonically has no `value`; `"byte"` has integer `u8`; `"word"` has integer `u16`; `"pair"` has object `{ "high": u8, "low": u8 }`; `"signed"` has integer `i16`. | Exact tag/value names. For `"none"`, the reader accepts both a missing `value` and explicit `"value": null`, but canonical serialization omits it. Unknown outer or pair-payload properties fail. The custom deserializer preserves existing emitted forms while rejecting extra fields. |

### 2.6 Instruments and sequences

| Serialized object/type | Exact properties or variants | Requiredness and Serde behavior |
|---|---|---|
| `Instrument` (`instrument.rs`) | `id: InstrumentId`; `name: String`; `tags: Vec<String>`; `preset_metadata: Option<PresetMetadata>`; `parameters: InstrumentParameters`; `sequences: InstrumentSequences`; `extensions: Extensions` | All required in canonical output. `preset_metadata` is **O-input / R-canonical**: missing or null is accepted as `None`; canonical output emits null for `None`. Other properties are **R**. Unknown fields fail. |
| `PresetMetadata` | `author`, `description`, `created_with`: string | All **R**; unknown fields fail. |
| `InstrumentParameters` | Internally tagged by `"type"`; each variant has required `instrument` payload: `"pulse"` → `PulseInstrument`; `"triangle"` → `TriangleInstrument`; `"noise"` → `NoiseInstrument`; `"dmc"` → `DmcInstrument` | Tag and payload **R**; unknown variant/payload properties fail. |
| `PulseInstrument` | `duty: DutyIndex`; `volume_mode: PulseVolumeMode`; `sweep: Option<SweepSettings>`; `length: LengthPolicy` | `duty`, `volume_mode`, `length` **R**; `sweep` **O**, canonical `null`. |
| `PulseVolumeMode` | Internally tagged by `"type"`: `"constant"` with `volume: u8`; `"hardware_envelope"` with `settings: EnvelopeSettings`; `"driver_sequence"` | Payload **R** where present; extra properties fail, including on `"driver_sequence"`. |
| `EnvelopeSettings` | `period: u8`; `looped: bool`; `start_on_note: bool` | All **R**. |
| `SweepSettings` | `period: u8`; `negate: bool`; `shift: u8`; `enabled: bool` | All **R**. |
| `LengthPolicy` | `halt: bool`; `index: Option<u8>` | `halt` **R**; `index` **O**, canonical `null`. |
| `TriangleInstrument` | `linear_counter: u8`; `control: bool`; `length: LengthPolicy`; `retrigger: TriangleRetriggerPolicy` | All **R**. |
| `TriangleRetriggerPolicy` | `"restart_linear_counter"`; `"continue_linear_counter"` | Exact string enum. |
| `NoiseInstrument` | `mode: NoiseMode`; `volume_mode: NoiseVolumeMode`; `length: LengthPolicy` | All **R**. |
| `NoiseMode` | `"normal"`; `"short"` | Exact string enum. |
| `NoiseVolumeMode` | Same JSON variants/payloads as `PulseVolumeMode` | Exact tags and strict payload handling as above. |
| `DmcInstrument` | `sample: SampleId`; `looped: bool`; `initial_output: Option<u8>` | `sample`, `looped` **R**; `initial_output` **O**, canonical `null`. |
| `InstrumentSequences` | `volume: Option<MacroSequence<u8>>`; `duty: Option<MacroSequence<DutyIndex>>`; `arpeggio: Option<MacroSequence<ArpeggioStep>>`; `pitch: Option<MacroSequence<i16>>` | Each property is **O**; missing/null accepted and canonical `None` emitted as null. |
| `MacroSequence<T>` | `steps: Vec<T>`; `loop_point: Option<u32>`; `release_point: Option<u32>`; `speed_ticks: u8` | `steps`, `speed_ticks` **R**; loop/release properties **O**, canonical `null`. Unknown properties fail. |

### 2.7 DMC sample metadata and conversion settings

| Serialized object/type | Exact properties or variants | Requiredness and Serde behavior |
|---|---|---|
| `DmcSample` (`sample.rs`) | `id: SampleId`; `name: String`; `source: SourceAudioAsset`; `variants: Vec<DpcmVariant>` | All **R**; unknown properties fail. |
| `SourceAudioAsset` | `path: String`; `sha256: String`; `format: String` | All **R**. Package asset/hash validation is separately described in §5. |
| `DpcmVariant` | `conversion: DpcmConversionSettings`; `converted: ConvertedSampleRef`; `placements: Vec<SamplePlacement>` | All **R**. |
| `ConvertedSampleRef` | `path: String`; `sha256: String`; `byte_len: u32`; `encoder_version: String` | All **R**. |
| `SamplePlacement` | `driver_bank: u32`; `cpu_address: u16` | Both **R**. Driver-layout semantics are not frozen here. |
| `DpcmConversionSettings` | `source_mode: DpcmSourceMode`; `region: Region`; `downmix: DownmixMode`; `trim_frames: Option<TrimRange>`; `gain_milli_db: i32`; `resampler: String`; `resampler_version: String`; `target_rate_index: PeriodIndex`; `initial_delta: u8`; `length_policy: DpcmLengthPolicy` | All except `trim_frames` **R**; `trim_frames` **O**, canonical `null`. `region` uses the custom `"ntsc"`/`"pal"` string adapter. |
| `DpcmSourceMode` | `"wav_pcm"`; `"raw_dmc_passthrough"` | Exact string enum. |
| `DownmixMode` | Externally tagged: `"left"`, `"right"`, `"mean"`, `"mono"`; or `{ "channel": u8 }` | Exact known forms; the external enum representation accepts one variant key. |
| `TrimRange` | `start_frame: u64`; `end_frame_exclusive: u64` | Both **R**. |
| `DpcmLengthPolicy` | `"reject_if_illegal"`; `"pad_to_legal"`; `"truncate_to_legal"` | Exact string enum. |

### 2.8 Project-persisted suppression scope

Only the following `ProjectLocation` representation is included in this schema
inventory: its occurrence at
`validation.suppressions[].scope.location` for
`SuppressionScope::ExactInstance`. Its diagnostic use is not a diagnostic wire
contract.

| Serialized object/type | Exact properties or variants | Requiredness and Serde behavior |
|---|---|---|
| `SuppressionScope` | Internally tagged by `"type"`: `"exact_instance"` with `location: ProjectLocation`; `"channel"` with `channel: Channel`; `"rule"`; `"project"` | Payload **R** where present. Unknown properties fail, including on unit variants. |
| Project-persisted `ProjectLocation` | Internally tagged by `"type"`: `"song"` with `song: SongId`; `"section"` with `song`, `section`; `"cell"` with `song`, `section`, `order: u32`, `channel`; `"pattern_use"` with those fields plus `pattern: PatternId`; `"event"` with `pattern`, `row: RowIndex`, `field: FieldId`; `"instrument"` with `instrument: InstrumentId`; `"sample"` with `sample: SampleId`; `"export"` | Variant properties **R** where present. Unknown properties fail, including on `"export"`. This row freezes the nested Project JSON occurrence, not the complete Rust enum or Diagnostic Serde behavior. |

### 2.9 Explicitly extensible data

`Extensions` is `BTreeMap<String, serde_json::Value>` and occurs at:

- `Project.extensions`;
- `Song.extensions`;
- `Instrument.extensions`.

These are intentional opaque extension locations. Their arbitrary namespaced
keys and nested JSON values are not unknown core fields; current project
load/save preserves them. All other unknown core properties/variant payload
properties fail. Package resource limits still apply to JSON size/depth; those
limits are not a guarantee of any specific extension namespace semantics.

## 3. Canonical serialization and unknown-field behavior

1. `ProjectCodec::encode` serializes the Project using pretty JSON. The schema
   inventory freezes its JSON properties, names, tag/content placement, typed
   values, nullability, extension locations, and the current pretty-JSON
   canonical object produced by the codec. The `project.json` package entry has
   no appended newline because it is produced by `serde_json::to_vec_pretty`;
   the checked-in `all_entities_v2.json` fixture has its fixture-format trailing
   LF. Neither behavior implies ZIP-byte identity.
2. `all_entities_v2.json` remains the current all-entity fixture. Its builder
   equality test protects canonical emitted content. The package store
   save/load/save test protects deterministic package behavior; it does not
   promise platform-independent ZIP byte identity.
3. `Instrument.preset_metadata` always appears in canonical v2 output (object or
   `null`). An omitted value is nevertheless accepted on v2 input because of
   `#[serde(default)]`; the implementation does not invent an input rejection.
4. Optional `Option<T>` fields accept absent or `null` input. Canonical output
   emits `null`, except the preset-reference SHA-256 optional fields in the
   preset model, which are outside Project JSON v2 and use
   `skip_serializing_if = "Option::is_none"`.
5. Unknown fields are rejected on `Project`, all nested project structs, and
   tagged enum payloads. Strict private wire deserializers represent unit
   variants as empty payloads for deserialization so extra fields on those
   variants cannot be ignored while preserving their existing emitted JSON.
6. Only the explicit extension maps are opaque/extensible. Unknown format
   versions are not treated as compatible merely because a minimum-reader
   value permits them.

Supporting implementation and tests:

| Behavior | Implementation | Evidence |
|---|---|---|
| Canonical current v2 fixture and entity coverage | `project.rs`, `song.rs`, `pattern.rs`, `instrument.rs`, `sample.rs`, `serde_helpers.rs` | `tests/golden_fixture.rs::golden_fixture_matches_the_builder`; `tests/golden_fixture.rs::golden_fixture_round_trips_through_the_store`; `tests/golden_fixture.rs::golden_fixture_round_trips_byte_identically` |
| Unknown top-level and nested object fields rejected | Serde declarations in project/entity source | `tests/walking_skeleton.rs::unknown_core_fields_are_rejected_by_deserialization`; `tests/walking_skeleton.rs::nested_unknown_project_fields_fail_package_load_instead_of_being_resaved` |
| Tagged enum payloads, including every currently serialized Project tagged variant, reject extras | `instrument.rs`, `pattern.rs`, `song.rs`, `validation.rs` deserializers | `tests/walking_skeleton.rs::all_project_tagged_enum_variants_reject_unknown_payload_fields`; `tagged_enum_payloads_reject_unknown_core_fields_and_accept_known_forms` |
| Explicit opaque extension values survive document/package use | `Project.extensions`, `Song.extensions`, `Instrument.extensions` | `tests/walking_skeleton.rs::extensions_are_preserved_at_documented_scopes`; `tests/property_roundtrip.rs::generated_valid_projects_round_trip` |

## 4. Frozen v1-to-v2 compatibility guarantees

| Contract element | Exact guarantee | Implementation/evidence |
|---|---|---|
| Current version | Project writer/reader schema version is `CURRENT_FORMAT_VERSION = 2`. | `crates/nes-domain/src/migration.rs::CURRENT_FORMAT_VERSION`; `codec.rs::FORMAT_VERSION`. |
| Supported historical source | v1 is the only implemented historical Project schema. A v1 package with supported manifest fields migrates to v2. | `migration.rs::builtin_steps`; `tests/migration_golden.rs::historical_v1_fixture_migrates_to_canonical_v2_and_resaves_deterministically`. |
| v1→v2 structural transformation | For every instrument missing `preset_metadata`, add `preset_metadata: null`; preserve any existing value and all other JSON content. Malformed/missing instruments array or non-object instrument fails migration. | `migration.rs::migrate_v1_to_v2`; migration golden compares historical JSON plus only that inserted property against the checked-in migrated golden. |
| Migration report | Successful v1→v2 load returns `MigrationReport { from_version: 1, to_version: 2 }`; current v2 load has no migration report. | `codec.rs::decode`; `tests/migration_golden.rs`. |
| Canonical v2 result | `preset_metadata` is emitted for every instrument, as metadata or `null`; v1 and v2 golden evidence is deterministic. | `tests/fixtures/all_entities_v1.json` (13,447 bytes; SHA-256 `14e5a20c7e656e725b2fffbf633c0ad4e44f17067cf28655a683df590bcbd321`); `tests/fixtures/all_entities_v1_migrated_v2.json` (13,601 bytes; SHA-256 `03addf21a2b3de90139d414e2f1d8c801de48d6a2b7839885dbe4253db315593`); `tests/migration_golden.rs`. |
| Historical information | Historical effect IDs and operands are not rewritten. Migration structurally validates; the current provisional effect registry can then reject a historical operand with `EFFECT-OPERAND`, and Composer `DomainSession::new` returns the incompatibility. | `migration_golden.rs::historical_v1_effect_semantics_are_documented_as_limited_not_normalized`; current migrated golden retains source effect data. |
| Historical limitation | Structural migration does not promise that every historical effect is executable/editable. No normalization, silent loss, validation bypass, or full execution-compatibility claim is authorized. | ODR-06; `docs/08-project-format.md` §5; `tests/migration_golden.rs`. |
| Future versions | A v2 reader rejects any `format_version > 2`; higher `minimum_reader_version` yields `UpgradeRequired`, otherwise the current code returns `FutureVersion`. No forward-compatible read path is implemented. | `codec.rs::decode`; `tests/walking_skeleton.rs::future_package_format_is_rejected`; §3 of this inventory. |

## 5. Separate approved/supporting boundaries

### 5.1 Package and store persistence behavior

The following are supporting, verified package/store behaviors. They do not
make every public Rust method or concrete codec implementation a stable source
API, and do not freeze validation semantics wholesale:

- Project package load/save handles `manifest.json`, `project.json`, referenced
  asset entries, and `checksums.sha256`; project JSON is canonical v2 after
  successful migration/save.
- Load checks manifest/version, JSON/resource limits, project document parsing,
  required asset presence and checksums, and current structural integrity before
  returning a project. A failed load does not replace the concrete store's
  previous asset cache.
- File save uses the existing temporary-sibling/atomic-replacement path; tested
  failure cases leave the previous target intact.
- `ProjectStore` and `PresetStore` expose package load/save operations only.
  Their generic contracts do **not** provide generic asset-byte insertion,
  retrieval, or project↔preset asset transfer. Concrete asset operations remain
  provisional and the generic exchange boundary is deferred. No new `AssetStore`
  architecture is part of this approval.
- These persistence guarantees do not make `ProjectCodec`, `PresetCodec`,
  concrete store helper methods, or all public Rust signatures stable.

Evidence: `tests/store.rs::memory_store_saves_and_loads_a_complete_package`,
`failed_load_does_not_replace_previous_assets`,
`file_store_saves_atomically_and_loads_from_disk`,
`interrupted_save_does_not_replace_the_previous_target`,
`tests/golden_fixture.rs::golden_fixture_round_trips_byte_identically`.

### 5.2 Preset extension package/store guarantee

This is a package/store behavior, not Project JSON Schema v2 and not direct
Serde persistence:

- `.chipinst` preset format v1 stores nonempty opaque extensions in optional
  `extensions.json`, with extension names mirrored in the manifest and checksums
  verified. An absent entry represents an empty extension map. Declared/missing,
  unlisted, mismatched, or tampered extension entries fail rather than being
  merged or silently normalized.
- `PresetStore` package round-trip preserves extensions. This is tested through
  both memory and file-backed store paths.
- `PresetPackage.extensions` is `#[serde(skip)]`. Direct
  `Serialize`/`Deserialize` is **not guaranteed** to preserve extensions and is
  not advertised as a lossless persistence interface.
- Import does not merge preset extension keys into a project instrument; when
  extension keys are present it returns the provisional
  `PRESET-EXTENSIONS-NOT-IMPORTED` warning. Import namespace/merge policy
  remains deferred.
- Embedded preset asset bytes are still managed by concrete codec/store
  operations. The generic traits do not expose asset-byte transfer.

Evidence: `tests/preset.rs::preset_extensions_survive_round_trip_without_changing_instrument_document`,
`preset_extension_manifest_names_must_match_the_entry`,
`preset_manifest_names_require_an_extension_entry`,
`preset_extension_entry_without_manifest_names_is_rejected`,
`tampered_extension_payload_fails_checksum_verification`,
`extension_content_changes_the_semantic_content_hash_and_resaves_deterministically`,
`file_preset_store_round_trips_metadata_and_assets`,
`preset_import_preserves_extensions_in_the_package_only`.

### 5.3 Approved in-process Diagnostic core

The approved stable in-process `Diagnostic` representation is exactly:

| Field | In-process type |
|---|---|
| `rule_id` | `RuleId` |
| `severity` | `Severity` |
| `layer` | `RuleLayer` |
| `stage` | `AnalysisStage` |
| `message` | `String` |
| `location` | `Option<ProjectLocation>` |

The six field names and their in-process field types are the approved
representation. Current field-value enums are `Severity::{Info, Warning,
Error}`, `RuleLayer::{Integrity, Hardware, Driver, Export, Emulation,
ProductPolicy}`, and `AnalysisStage::{SchemaReference, StaticHardware,
DriverCapability, CompiledTimeline, ExportLayout, MeasuredRuntime}`.
`ProjectLocation`'s current variants are enumerated in §2.8 for its persisted
Project JSON occurrence; its Serde representation when used in `Diagnostic` is
not part of this boundary. The `Diagnostic` constructor/method surface is not
included in this six-field representation approval.

`DIAGNOSTIC_SCHEMA_VERSION` / `Diagnostic::SCHEMA_VERSION` is an in-process
constant, not a serialized version field. Diagnostic Serde, wire compatibility,
message-value compatibility, long-term `RuleId` value stability, suppression
matching/persistence, unknown or removed rule policy, and compiler-facing
completeness are not part of this approved representation. The serialized
`WarningSuppression` shape that appears in Project JSON v2 is enumerated in §2;
that does not freeze suppression semantics.

## 6. Explicit exclusions and deferred contracts

| Boundary | Status |
|---|---|
| Complete Rust public API, public-field visibility, constructors, accessor compatibility, `DomainCommand` completeness, `ProjectSession`, `DomainSession`, concrete methods | **Provisional; not part of Record A** |
| Package codec method signatures and concrete asset/cache methods | **Provisional** |
| Generic asset insertion/retrieval/transfer across `ProjectStore`/`PresetStore` | **Deferred; no generic guarantee** |
| Validation catalog, suppression matching/application/lifecycle, unknown/removed RuleId behavior, strict/composer policy beyond existing separately tested behavior | **Provisional; schema parsing does not freeze it** |
| Diagnostic Serde/wire schema, message text, long-term RuleId values, future compiler diagnostics | **Provisional** |
| Effect registry execution, sequencing/compiler, driver profile/ABI/provenance, hardware/runtime/driver output semantics | **Deferred/out of scope** |
| Preset direct Serde extension preservation or automatic extension merge into Project instruments | **Not guaranteed; merge policy deferred** |
| Phase 0 exit and Milestone 1 acceptance | **Separate owner gates; not granted by Record A** |

## 7. Owner decision

**Record A decision:** ☒ Approve this exact inventory  
☐ Reject  
☐ Defer

Owner comments/conditions: Approval is limited strictly to the serialized
Project JSON v2 contract and guarantees explicitly stated in this inventory;
documented exclusions and limitations remain in force.

Owner name/role: Project owner (explicit approval recorded by Orchestrator)
Date: 2026-12-06

Approval applies only to the inventory in this document and the separately
listed supporting guarantees. It does not itself grant Phase 0 exit or
Milestone 1 acceptance; Record B separately records Milestone 1 acceptance, and
Phase 0 remains not exited.
