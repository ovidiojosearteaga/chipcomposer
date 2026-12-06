# Proposed Contract Freeze Inventory

**Date:** 2026-12-04
**Status:** **Proposed for owner review. NOT FROZEN.**
**Related decisions:** OD-01 through OD-12, D-13 through D-15.

> **Superseded for the 2026-12-06 closure:** this earlier broad Rust/domain
> inventory is retained as historical proposal, not as the current approval
> target. ODR-01 authorizes Project JSON Schema v2 and its documented
> compatibility behavior only; the current exact wire-level inventory is
> `12-project-json-v2-freeze-inventory.md`. Do not treat any proposed-stable
> Rust API row below as included in Record A.
**Related evidence:** `docs/implementation/milestone-1-remediation/00-owner-decisions.md`, `01-remediation-backlog.md`, and the Milestone 1 audit reports.

> This inventory is not a freeze record and does not grant Phase 0 exit or
> Milestone 1 acceptance. A contract becomes frozen only after the Rust Architect
> reviews the final surface, independent QA verifies implementation/evidence, the
> Orchestrator records the exact inventory, and the project owner approves a
> dated freeze record.

## 1. Legend

| Status | Meaning |
|---|---|
| **PS** | Proposed-stable for owner review if the listed shape and compatibility rules are accepted. Not frozen. |
| **PR** | Provisional; excluded from the scoped freeze until a later approved review. |
| **OOS** | Out of scope for the Milestone 1 domain scope; separate owner/gate. |

## 2. Scope rules

- The scoped freeze covers the core NES Music Domain entities/value objects,
  domain invariants and validated operations, core project persistence model,
  canonical project serialization, project format versioning/migrations, and core
  preset persistence guarantees.
- Diagnostics, compiler-facing diagnostics, driver content/capabilities, effect
  execution/runtime semantics, public codec implementation details,
  `ProjectSession` implementation-specific extensions, export ABI/provenance, and
  audio engine execution/scheduling remain provisional.
- `nes-hardware::Channel` and `Region` are transitively part of the domain public
  API and JSON (`channel`, `region`). Changing their meaning or serialized names
  is a breaking domain API/schema change even though the hardware crate is owned
  separately.
- The current project format is v2 and the current preset format is v1. Neither
  is frozen. `preset_metadata: null`, `LoadedPreset`, preset asset-path remapping,
  and preset-v1 first-schema/no-migration are settled implementation behaviors,
  not a separate freeze grant.

## 3. `nes-domain` inventory

### 3.1 Core identifiers and values

| Symbols | Status | Shape / notes |
|---|---|---|
| `ProjectId`, `SongId`, `SectionId`, `PatternId`, `InstrumentId`, `SampleId`, `RowIndex`, `TickIndex`, `MidiNote`, `PeriodIndex`, `DutyIndex`, `ArpeggioStep`, `FieldId` | **PS** | `#[serde(transparent)]` scalar newtypes. Tuple fields and `.0` remain public for diagnostic/test construction; range semantics are checked by validation/hardware passes. Adding validating constructors is additive. |
| `SectionColor` | **PS** | Transparent `u32` display color. |

### 3.2 Project and configuration

| Symbols | Status | Shape / notes |
|---|---|---|
| `Project` | **PS shape / PR mutation policy** | Canonical JSON shape is proposed-stable. Public fields remain for pre-freeze serialization/diagnostic construction; supported mutation is through `ProjectSession` commands. Field privatization/accessor migration is a freeze prerequisite not completed here. |
| `ProjectMetadata`, `HardwareProfile`, `BaseApuModel`, `AccuracyProfile` | **PS** | Canonical records/enums. `AccuracyProfile` behavior/exceptions remain PR. |
| `ExportConfiguration`, `DriverRef` | **PS** | Driver-only v2 scope per OD-09. NSF/game/render/MIDI groups are excluded and require a new format version. |
| `ValidationPreferences`, `CompositionMode`, `WarningSuppression`, `Extensions` | **PS shape** | Persisted validation configuration and namespaced extension map; rule values and suppression semantics remain PR. |

### 3.3 Songs, patterns, instruments, samples

| Symbols | Status | Shape / notes |
|---|---|---|
| `Song`, `Section`, `OrderRow`, `SongTiming`, `SongPosition`, `LoopPoint`, `LoopScope`, `RefreshProfile` | **PS** | Canonical arrangement/timing shape; invariants enforced by `validate_integrity`. |
| `Pattern`, `PatternRow`, `NoteEvent`, `NoteValue`, `Articulation`, `VolumeOperation`, `EffectEvent`, `EffectId`, `EffectOperand` | **PS** | Canonical pattern/event shape. Effect ID string values and driver mappings remain PR. |
| `Instrument`, `PresetMetadata`, `InstrumentParameters`, `InstrumentKind`, `PulseInstrument`, `PulseVolumeMode`, `EnvelopeSettings`, `SweepSettings`, `LengthPolicy`, `TriangleInstrument`, `TriangleRetriggerPolicy`, `NoiseInstrument`, `NoiseMode`, `NoiseVolumeMode`, `DmcInstrument`, `InstrumentSequences`, `MacroSequence<T>` | **PS** | Canonical instrument shape for base APU. Adding channel families is breaking; base-APU scope is ADR-014. |
| `DmcSample`, `SourceAudioAsset`, `DpcmVariant`, `ConvertedSampleRef`, `SamplePlacement`, `DpcmConversionSettings`, `DpcmSourceMode`, `DownmixMode`, `TrimRange`, `DpcmLengthPolicy` | **PS** | Canonical sample shape; conversion reproducibility semantics remain PS/PR per converter review. |

### 3.4 Validation and diagnostics

| Symbols | Status | Shape / notes |
|---|---|---|
| `RuleId`, `ProjectLocation`, `SuppressionScope` | **PS shape** | Persisted in project suppressions/rule references; rule **values** remain PR. |
| `Severity`, `RuleLayer`, `AnalysisStage` | **PS shape** | Stable classification names for the diagnostic core. |
| `Diagnostic` | **PR** | OD-07 minimal versioned envelope: stable core = `rule_id`, `severity`, `layer`, `stage`, `message`, `location`; `DIAGNOSTIC_SCHEMA_VERSION = 1` / `Diagnostic::SCHEMA_VERSION = 1`. Full future fields and compiler-facing completeness remain PR. |
| `ValidationReport` | **PR** | Diagnostics are not persisted in project/preset packages. |
| `MAX_PATTERN_ROWS`, `MAX_ORDERS_PER_SONG`, `MAX_SONGS_PER_PROJECT`, `MAX_SECTIONS_PER_SONG`, `MAX_PATTERNS_PER_PROJECT`, `MAX_INSTRUMENTS_PER_PROJECT`, `MAX_SAMPLES_PER_PROJECT`, `MAX_TOTAL_PATTERN_ROWS` | **PS values** | Software resource limits, not hardware facts. Changing values changes accepted documents. |
| `validate_integrity` | **PS** | Structural rejection semantics; diagnostic output remains PR. |
| `validate_static_hardware` | **PR** | New Phase 1 timer/DMC region/wrap pass. DMC region/wrap checks apply only to samples referenced by DMC instruments; DMC wrap is warning-only because the strict driver-memory-map condition is not enforceable. Rule subset and severity policy remain subject to review. |

### 3.5 Driver and effect capability

| Symbols | Status | Shape / notes |
|---|---|---|
| `NoteRange` | **PS shape** | Private fields + fallible `new` rejecting inverted ranges; accessors `lowest`, `highest`, `contains`. |
| `NoteRangeError` | **PS shape** | Invalid-range constructor failure. |
| `DriverLimits`, `DriverProfile` | **PR content / PS growth shape** | `#[non_exhaustive]` + constructors. Driver content/capabilities remain provisional until the Phase 0 technical baseline. |
| `DriverProvider`, `DriverResolutionError`, `StaticDriverProvider`, `validate_against_driver`, `validate_project` | **PR** | Driver capability/provider contract remains provisional. |
| `EffectOperandKind`, `EffectTiming`, `EffectSpec`, `EffectRegistry`, `validate_project_with_effects` | **PR** | OD-08/OD-12. `EffectTiming` is structural/display metadata; execution/scheduling belongs to `nes-engine`. `PerTick` was renamed `Sustained`; content remains provisional. |

### 3.6 Persistence, presets, and migration

| Symbols | Status | Shape / notes |
|---|---|---|
| `ProjectStore`, `LoadSource`, `SaveTarget`, `LoadedProject`, `SaveReceipt` | **PS** | Headless persistence boundary; `LoadedProject.warnings` inner diagnostic shape PR. |
| `MemoryProjectStore`, `FileProjectStore` | **PS** | Concrete implementations of the persistence boundary; extra inherent methods remain PR. |
| `ProjectLoadError`, `ProjectSaveError` | **PS shape / PR third-party wrappers** | Domain-specific variants and typed `PackageFailure` (including JSON-limit failures) are PS shape. Direct `Zip`/`Json` wrapper variants remain PR and excluded from the scoped freeze until reviewed. |
| `PackageFailure`, `PackageFailureKind` | **PS shape** | Typed package failure per D-13; display `message` is non-contractual. `Kind::Io` is currently unreachable through the public mappings (top-level `Io` is used); `ProjectSaveError::Zip`/`PresetError::Zip` appear dead while `ProjectLoadError::Zip` remains live. Record these as PR/dead before freeze. |
| `MigrationReport`, `MigrationError`, `CURRENT_FORMAT_VERSION` | **PS** | v1→v2 behavior and version reporting; historical golden evidence in `tests/migration_golden.rs`. |
| `PresetStore`, `LoadedPreset`, `PresetPackage`, `PresetSampleAsset`, `PresetSampleReference`, `PresetImportResult`, `validate_preset`, `import_preset_into` | **PS shape / PR details** | Core preset persistence. Opaque extensions are carried in optional `extensions.json`, not `instrument.json`; import does not auto-merge them. `PresetPackage` is `PartialEq` only and `extensions` is `#[serde(skip)]`, so direct serde round-trips are lossy; only store/codec preserves extensions. The added public field is a pre-freeze source break and the record is not `#[non_exhaustive]`. Manifest extension names must match the entry keys. Preset v1 is the first schema; no historical preset migration. |
| `PresetError` | **PS shape / PR third-party wrappers** | Typed `Package(PackageFailure)` plus `NoMigration` and `ExtensionManifestMismatch`; direct `Zip`/`Json` wrappers remain PR. |

### 3.7 Transactions and public codecs

| Symbols | Status | Shape / notes |
|---|---|---|
| `DomainCommand`, `InstrumentChange`, `EntityRef`, `ChangeSet` | **PS shape** | Commands are the validated-operation surface; `ChangeSet.diagnostics` inner shape PR. Growth uses `#[non_exhaustive]`. |
| `ProjectSession` | **PS** | Small core trait: project/revision/apply/undo/redo. |
| `ProjectSessionHistory`, `PresetImportSession` | **PR** | Optional capability extension traits; code/docs/README describe them as provisional. History counts and concrete extras remain inherent/PR. |
| `DomainError`, `HistoryError` | **PS shape** | Error categories; `StrictTarget` covers static-hardware and driver-capability rejection. Inner diagnostic/report details PR. |
| `DomainSession` constructors, history counts, inherent preset import | **PR** | OD-05 implementation-specific extras remain provisional. |
| `ProjectCodec`, `EncodedProject`, `project_asset_paths`, `PresetCodec`, `EncodedPreset`, `MemoryPresetStore`, `FilePresetStore` | **PR** | OD-06: public but explicitly provisional; stores are the intended boundary. |

### 3.8 Timing conversion

| Symbols | Status | Shape / notes |
|---|---|---|
| `NoteTimer`, `MAX_TIMER`, `convert_pulse_note`, `convert_triangle_note`, `midi_note_frequency_hz` | **PR** | Rounding policy is explicitly provisional; D-14 uses the conversion result for static timer-range validation. |

## 4. Out-of-scope symbols

| Area | Status | Reason |
|---|---|---|
| `nes-engine` `COMPILER_VERSION`, `CompilationRequest`, `CompileOptions`, `CompilationIdentity`, `CompiledSong`, `CompileError`, `compile_song`, effect execution/transport/seek | **PR / OOS** | M1-F04; Phase 3 remains a prototype. `CompilationIdentity` is not a target/parity/export cache key. |
| `nes-apu`, `nes-audio-output`, `nes-export`, `nes-midi`, `chipcomposer-gui` | **OOS** | Separate crate/gate ownership; not part of the Milestone 1 domain freeze. |
| Phase 0/1 freeze record, Phase 0 exit, Milestone 1 acceptance | **Owner gate** | Not granted by this inventory. |

## 5. Compatibility and migration rules proposed for the freeze

1. Project format v2 remains the current writer/reader format; v1 loads through
   the deterministic `preset_metadata: null` migration.
2. The genuine historical v1 fixture and canonical migrated v2 result are the
   migration golden evidence. Historical effect content is not normalized; its
   semantic limitation is documented.
3. Canonical v2 JSON always writes `preset_metadata`, using `null` when absent.
4. Preset format v1 remains the first preset schema. Opaque preset extensions use
   the optional `extensions.json` package entry; the instrument document schema is
   unchanged. No historical preset migration exists.
5. `ExportConfiguration` v2 contains `driver` only. Adding export groups requires a
   new project-format version and migration review.
6. Public codecs remain available but provisional; `ProjectStore`/`PresetStore`
   are the intended stability boundary.
7. `Diagnostic` consumers may rely only on the six-field schema-version-1 core;
   all other fields and compiler-facing completeness are provisional.
8. `EffectTiming` is structural/display metadata only; engine execution descriptors
   and scheduling remain engine-owned.
9. `DriverProfile` content/capabilities remain provisional; domain does not own
   ABI, provenance, licensing, or export mappings.
10. `Project` field encapsulation/accessor migration is a freeze prerequisite not
    completed by this remediation; the inventory records the current read surface
    as provisional.

## 6. Required approvals before any freeze

- Rust Architect review of the exact final symbol surface and compatibility rules.
- Independent QA verification of implementation, tests, migration/golden evidence,
  public/private API decisions, dependency isolation, and documentation.
- Orchestrator’s exact freeze inventory and change record.
- Project owner’s dated approval of the scoped freeze and any accepted
  limitations.
- Separate Phase 0 exit/baseline decision remains open.

**No contract in this document is frozen.**
