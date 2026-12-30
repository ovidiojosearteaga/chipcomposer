# Public API and Data Contracts

**Status:** proposed Rust contracts for parallel implementation. Project JSON
Schema v2 has a separate owner-authorized freeze scope; this document does not
freeze the complete Rust public API.
**Language:** Rust. Snippets define responsibilities and semantics, not final code. Contract changes require updating this document and an ADR; parallel agents must not fork these interfaces locally.

## 1. Contract principles

- Core APIs are synchronous where deterministic and nonblocking at their declared layer; device/background orchestration lives in adapters/controllers.
- IDs and channel/profile types come from the domain/hardware crates, not duplicated GUI enums.
- Errors are typed and owned. No exception/panic protocol crosses threads or FFI.
- Real-time entry points are explicitly marked and have allocation/complexity guarantees.
- Offline functions receive all inputs explicitly; no global project, clock, or device singleton.
- Semantic versions apply to public Rust APIs during development; project format and driver ABI versions are separate.
- Public `Project` and entity fields remain public and the Rust API/source
  compatibility policy is provisional (owner decision ODR-02, 2026-12-06).
  `ProjectSession` commands provide validated transactions only for their
  implemented operations; they do not cover every possible mutation. Direct
  field mutation remains possible but is outside transaction, revision,
  validation, and history guarantees. None of these Rust API details is frozen
  by the Project JSON Schema v2 decision.
- Public command/change/error enums expected to grow are `#[non_exhaustive]`; consumers must include wildcard handling.

### Public field classification (owner decision OD-04, 2026-12-04)

The pre-freeze prototype classifies public types as follows:

| Category | Current treatment | Status |
|---|---|---|
| `Project` aggregate | Public fields remain. Read accessors (`id()`, `metadata()`, `hardware()`, `songs()`, `patterns()`, `instruments()`, `samples()`, `export()`, `validation()`, `extensions()`, `next_id()`) are available. Commands provide the supported transactional operations they implement, not complete mutation coverage. Field privatization is deferred. | **Provisional Rust API; JSON shape reviewed separately** |
| Invariant-bearing config | `NoteRange` currently has private fields and a fallible `new` that rejects an inverted range. | Implemented; Rust API provisional |
| Growth-sensitive config | `DriverProfile`, `DriverLimits`, and `EffectSpec` currently use `#[non_exhaustive]` with constructors. Content/semantics remain provisional. | Rust API and content provisional |
| Plain serialized records | `ProjectMetadata`, `HardwareProfile`, `Song`, `Section`, `Pattern`, `Instrument`, sample records, and similar structs keep public fields as serialization/read data. | Provisional read surface |
| IDs/indexes | Transparent tuple newtypes keep public `.0` for diagnostic construction; range validity is checked by validation, not by the constructor. | Provisional read surface |
| Enums | Struct-variant payload fields are inherently public; `validate_integrity` enforces semantic constraints. Growth uses `#[non_exhaustive]` where present. | Provisional |
| Services/state holders | `ProjectCodec`, `PresetCodec`, stores, providers, and registries keep private fields; stability is governed by OD-06/OD-08. | Provisional boundary |

This classification does not freeze any Rust field, method signature, command
set, constructor, or source-compatibility behavior. The exact Project JSON v2
wire inventory is a separate artifact.

### Owner-directed Project JSON v2 scope

The 2026-12-06 owner decision authorizes freezing the serialized Project JSON v2
representation and documented v1-to-v2 compatibility behavior only, after
approval of the exact inventory in
`docs/implementation/milestone-1-remediation/12-project-json-v2-freeze-inventory.md`.
It does not freeze this document's complete Rust API, public-field mutation,
command coverage, package codec implementation, validation-rule semantics,
compiler/runtime behavior, or driver contracts. The JSON wire representation
must remain compatible even if Rust types or their APIs later change.

## 2. Hardware contract (`nes-hardware`)

```rust
pub enum Region { Ntsc, Pal }
pub enum Channel { Pulse1, Pulse2, Triangle, Noise, Dmc }

/// Nominal CPU cycles per second, represented exactly as numerator / denominator.
pub struct CpuClockRate {
    pub numerator_hz: u64,
    pub denominator: u32,
}
pub struct PulseTimer(pub u16);  // validated raw 11-bit storage where appropriate
pub struct NoisePeriodIndex(pub u8);
pub struct DmcRateIndex(pub u8);

pub trait HardwareTables {
    fn cpu_clock_rate(self, region: Region) -> CpuClockRate;
    fn noise_period_cpu_cycles(self, region: Region, index: NoisePeriodIndex) -> u16;
    fn dmc_period_cpu_cycles(self, region: Region, index: DmcRateIndex) -> u16;
}
```

The actual API should expose associated constants/functions rather than an object-safe trait unless profiles require runtime extension. Nominal values are `19_687_500 / 11` Hz for NTSC and `53_203_425 / 32` Hz for PAL, as derived from the documented master clocks and CPU dividers. Cycle-to-output-frame conversion uses an integer rational phase accumulator; it must not round the region clock independently in each crate. Measured oscillator variation is an accuracy tolerance, not a reason to change the nominal constants. Tables have one canonical implementation and citations. Raw register value types allow documented silence/edge cases; domain validation decides whether they are musically acceptable.

## 3. Domain commands and queries (`nes-domain`)

```rust
pub trait ProjectSession {
    fn project(&self) -> &Project;
    fn revision(&self) -> u64;
    fn apply(&mut self, command: DomainCommand) -> Result<ChangeSet, DomainError>;
    fn undo(&mut self) -> Result<ChangeSet, HistoryError>;
    fn redo(&mut self) -> Result<ChangeSet, HistoryError>;
}

pub struct ChangeSet {
    pub before_revision: u64,
    pub after_revision: u64,
    pub changed: Vec<EntityRef>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn validate_project(project: &Project, target: &DriverProfile) -> ValidationReport;

pub fn validate_project_with_effects(
    project: &Project,
    target: &DriverProfile,
    registry: &EffectRegistry,
) -> ValidationReport;

pub trait DriverProvider: Send + Sync {
    fn resolve(&self, driver: &DriverRef) -> Result<DriverProfile, DriverResolutionError>;
}
```

The core session trait stays small. Optional capabilities are separate,
provisional extension traits:

```rust
pub trait ProjectSessionHistory: ProjectSession {
    fn can_undo(&self) -> bool;
    fn can_redo(&self) -> bool;
}

pub trait PresetImportSession: ProjectSession {
    fn import_preset(
        &mut self,
        preset: PresetPackage,
        unresolved_samples: &BTreeMap<SampleId, SampleId>,
    ) -> Result<(ChangeSet, PresetImportResult), DomainError>;
}
```

`DomainSession` implements both and retains its inherent convenience methods.
GUI code that needs history can bound on `ProjectSessionHistory`; mocks that
only support core edits implement `ProjectSession` alone. The extension traits
and concrete extras remain provisional until reviewed.

> **M4 provisional extension (2026-12-29, unfrozen):** `DomainSession::project_arc()`
> returns an immutable `Arc<Project>` copy-on-write snapshot for background work
> without cloning the project document. It is a proposed additive Rust API and
> does not change Project JSON v2 or any serialized format. See §15.

`validate_project` covers document integrity and driver capability. Effect
operand/channel rules require `validate_project_with_effects` with the active
`EffectRegistry`. Static hardware rules are a separate
`validate_static_hardware(project)` pass applied by the transaction layer; this
keeps Composer able to retain target-unsupported values while Strict Target
rejects them before commit. A consumer performing Strict preflight with
`validate_project` alone will therefore miss static-hardware errors and must
combine the passes (the `DomainSession` transaction path already does). In the
implementation, `DomainSession` applies the registry and static-hardware pass
during every transaction. A successful Composer-mode `ChangeSet` may contain
`Severity::Error` hardware/driver diagnostics by design; `ValidationReport::is_valid()`
is not the commit decision in Composer mode. `EffectTiming` is a
structural/display classification; tick execution descriptors remain
engine-owned.

### Transaction semantics

- `ProjectSession` is constructed with an injected `DriverProvider`. Each transaction resolves `project.export.driver` to an exact `DriverProfile` (or fails closed if Strict Target and the driver is unavailable); no GUI registry lookup or `nes-domain → nes-export` dependency is introduced.
- `apply` reads the single source of truth from `project.validation.mode`; callers cannot supply a conflicting mode. Structural/integrity errors always fail. Strict Target fails any error-severity hardware/driver violation; diagnostics retain the primary layer so a driver restriction is never presented as an APU fact. Composer mode may commit musically unsupported but structurally representable values. `DriverProfile` is a shared headless type defined in `nes-domain`; its versioned content is supplied by the selected driver registry.
- Switching Composer→Strict Target is a domain command that first validates the entire project against the active target. Existing errors reject the switch and leave the project in Composer mode; switching Strict Target→Composer is allowed. A driver/profile change in Strict Target mode is likewise atomic and rejected if the new target has errors.
- A failed Strict Target transaction leaves project and history unchanged and returns diagnostics. If the Strict Target driver cannot be resolved, `DriverUnavailable` takes precedence over the hardware/driver report, matching the pre-existing precedence; the unresolved-driver error identifies the missing target. Composer mode reports an unavailable driver as a warning and continues.
- `ChangeSet` identifies all indirect changes (for example, reused pattern references are not separate entity mutations but affected song locations can be queried).
- Undo/redo uses the same validation/integrity path and cannot produce dangling IDs.
- `DomainSession::new` validates the initial state. In Strict Target an invalid initial state returns `StrictTarget`/`DriverUnavailable`; in Composer it may compute hardware/driver diagnostics but the constructor returns only the session, so those initial diagnostics are not surfaced. Consumers should use transaction `ChangeSet.diagnostics` for Composer diagnostics.

### Implemented command coverage (provisional Rust API)

The current `DomainCommand` variants support:

- pattern row note, instrument, volume, and effect edits; pattern create,
  duplicate, rename, resize, and guarded delete;
- song create, rename, guarded delete; section create, rename, guarded delete;
  order-row create, delete, pattern-cell and row-count changes;
- song timing and loop replacement; sample import/delete; instrument name,
  tags, preset metadata, parameter, and sequence updates;
- composition-mode and driver changes; atomic command batches.

`InstrumentChange` currently supports `Name`, `Tags`, `PresetMetadata`,
`Parameters`, and `Sequences`. Tests exercise representative transaction,
validation, undo/redo, batch atomicity, preset-import, and failure-rollback
paths. This is a description of implemented operations, not complete coverage of
every possible `Project` mutation. There are no current commands for general
project metadata, hardware, project/song/instrument extensions, section/order
reordering, or every validation preference/suppression edit. Public-field edits
remain possible but do not pass through `ProjectSession` guarantees. The
command/session API remains provisional and is not included in the JSON schema
freeze.

### Diagnostic envelope

```rust
pub const DIAGNOSTIC_SCHEMA_VERSION: u32 = 1;

impl Diagnostic {
    pub const SCHEMA_VERSION: u32 = DIAGNOSTIC_SCHEMA_VERSION;
}
```

**Owner decision ODR-03 (2026-12-06):** the approved stable in-process
`Diagnostic` representation consists only of `rule_id`, `severity`, `layer`,
`stage`, `message`, and `location`. `DIAGNOSTIC_SCHEMA_VERSION` /
`Diagnostic::SCHEMA_VERSION` is a Rust constant, not a serialized version field.
This decision does not establish diagnostic Serde or wire compatibility, a
message-value compatibility guarantee, long-term `RuleId` values,
warning-suppression behavior/persistence, or future compiler diagnostic
completeness. Diagnostics themselves are not stored
in project/preset packages. `RuleId` appears as a JSON string inside the
Project-v2 `WarningSuppression` shape; its serialized type is part of that
schema, but the set and stability of identifier values and suppression
semantics remain provisional.

### Project persistence

```rust
pub trait ProjectStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedProject, ProjectLoadError>;
    fn save(&mut self, project: &Project, target: SaveTarget) -> Result<SaveReceipt, ProjectSaveError>;
}

pub struct LoadedProject {
    pub project: Project,
    pub migration: Option<MigrationReport>,
    pub warnings: Vec<Diagnostic>,
}
```

File-backed implementation runs on a background job. An in-memory implementation supports GUI/domain tests. The verified package path validates project structure and required assets, checks hashes, reports v1 migration, preserves extensions, and uses atomic file replacement; exact test evidence and limits are in the scoped inventory. `ProjectStore` exposes package load/save only and does not provide generic asset-byte insertion/retrieval. Concrete asset operations remain provisional; no complete generic DMC asset-transfer guarantee is made. `PresetStore` has the same asset-boundary exclusion.

`ProjectCodec` and `PresetCodec` remain public but provisional; the package
behavior is separate from their implementation details and from the Rust API
freeze. The supported preset-extension guarantee is package/store round-trip
through the optional `extensions.json` entry. Direct Serde serialization of
`PresetPackage` is not a lossless persistence interface because its `extensions`
field is skipped. Import does not merge extensions into the project instrument;
when present, it reports `PRESET-EXTENSIONS-NOT-IMPORTED` rather than silently
discarding them.

### Package failure contract

```rust
#[non_exhaustive]
pub enum PackageFailureKind {
    Io, Zip, TooManyEntries, TooLarge,
    UnsafeAssetPath, SymlinkEntry, CaseCollidingEntry, DuplicateEntry,
    MalformedEntryName, MalformedChecksums, SuspiciousCompressionRatio,
    JsonDepthExceeded, JsonStringTooLarge,
}

pub struct PackageFailure { /* private fields */ }

impl PackageFailure {
    pub fn kind(&self) -> PackageFailureKind;
    pub fn path(&self) -> Option<&str>;
    pub fn limit(&self) -> Option<usize>;
    pub fn count(&self) -> Option<usize>;
    pub fn message(&self) -> &str;
}
```

**Owner decision D-13 (2026-12-04):** package-level failures use the typed
`PackageFailure`/`PackageFailureKind` shape instead of opaque strings. The
display `message` is non-contractual; match on `kind()` and structured
path/limit/count accessors. `ProjectLoadError` retains its existing specific
path/checksum/version variants; JSON-limit failures use the typed package
failure. Direct `Zip`/`Json` wrapper variants on load/save/preset errors remain
provisional and are excluded from the scoped freeze until separately reviewed.
This is not a complete package-error freeze.

### Instrument preset persistence

```rust
pub trait PresetStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedPreset, PresetError>;
    fn save(&mut self, preset: &PresetPackage, target: SaveTarget) -> Result<SaveReceipt, PresetError>;
}

pub struct LoadedPreset {
    pub preset: PresetPackage,
    pub warnings: Vec<Diagnostic>,
}

pub struct PresetPackage {
    pub name: String,
    pub tags: Vec<String>,
    pub channel: Channel,
    pub metadata: PresetMetadata,
    pub parameters: InstrumentParameters,
    pub sequences: InstrumentSequences,
    pub sample_assets: Vec<PresetSampleAsset>,
    // Carried in the optional `extensions.json` package entry, not in
    // instrument.json. The field is serde-skipped so the preset document
    // schema does not change.
    pub extensions: Extensions,
}

pub struct PresetMetadata {
    pub author: String,
    pub description: String,
    pub created_with: String,
}

pub enum PresetSampleAsset {
    Embedded(DmcSample),
    Unresolved(PresetSampleReference),
}

pub struct PresetSampleReference {
    pub preset_local_id: SampleId,
    pub name: String,
    pub source_sha256: Option<[u8; 32]>,
    pub converted_sha256: Option<[u8; 32]>,
}

pub struct PresetImportResult {
    pub instrument: InstrumentId,
    pub sample_id_map: Vec<(SampleId, SampleId)>, // preset-local → newly allocated project ID
    pub asset_path_map: Vec<(String, String)>,    // package asset path → new project asset path
    pub warnings: Vec<Diagnostic>,
}
```

`PresetPackage` currently derives `PartialEq` only (the extension map contains
JSON values), and `extensions` is `#[serde(skip)]`. Direct `serde_json`
round-tripping of `PresetPackage` therefore omits extensions; only
`PresetStore`/`PresetCodec` preserve them. Adding the public `extensions` field
was a pre-freeze source break for struct-literal consumers; the record is not
`#[non_exhaustive]` and its final stable shape still requires review.

Preset decode validates format/minimum-reader versions, name/tags/channel/metadata and asset hashes without mutating the open project. **Owner decision OD-11 (2026-12-04):** opaque namespaced preset extensions are preserved in an optional `extensions.json` package entry; manifest `extensions` names mirror the keys. The extension map is not written into `instrument.json`, so the preset document schema is unchanged. A package without `extensions.json` still loads with an empty map. If the manifest declares extension names, the entry is required and its key set must match the manifest names; a names-only package or a missing/mismatched entry is a typed `PresetError` rather than silent normalization. Import preserves the package but does **not** auto-merge extension data into the project instrument; that remains an explicit limitation. Import is one domain transaction that allocates new project-local instrument/sample IDs, remaps DMC references, remaps embedded asset paths under the new sample ID, and returns the ID/path maps plus unresolved-asset diagnostics. Self-contained DMC presets include source+converted assets. `Unresolved` records the preset-local ID and available content hashes explicitly; the user must map it to a verified existing sample or approve an imported replacement before commit. Every `DmcInstrument.sample` reference is remapped through the returned ID map, and an unresolved reference can never silently point at an unrelated project sample.

## 4. APU register/cycle contract (`nes-apu`)

```rust
pub trait DmcMemory {
    /// Nonblocking, allocation-free, exactly one byte. Called only with valid mapped addresses.
    fn read_dmc(&mut self, cpu_address: u16) -> u8;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DmcFetch {
    /// Modeled APU reader request/service cycle; not a CPU DMA get-cycle.
    pub cpu_cycle: u64,
    /// CPU address supplied to `DmcMemory::read_dmc`.
    pub address: u16,
}

pub trait DmcFetchObserver {
    /// Observe one APU-side reader-fetch event (cycle/address only).
    fn dmc_fetch(&mut self, fetch: DmcFetch);
}

/// Historical trait name remains re-exported; implementations must use the
/// `dmc_fetch` method and the new fetch-only semantics.
pub use DmcFetchObserver as DmaObserver;

pub struct ApuConfig {
    pub region: Region,
    pub output_sample_rate: u32,
    pub rendering: RenderingMode,
}

pub enum ApuTimelineError {
    NonMonotonicCycle { last_cycle: u64, requested_cycle: u64 },
}

pub struct Apu<M, D> {
    memory: M,
    observer: D,
    // private channel/timing/mixer state
}

impl<M: DmcMemory, D: DmcFetchObserver> Apu<M, D> {
    pub fn new(config: ApuConfig, memory: M, observer: D) -> Self;
    pub fn reset(&mut self, reset: ResetKind);
    pub fn write_register(
        &mut self, cycle: u64, address: u16, value: u8,
    ) -> Result<(), ApuTimelineError>;
    pub fn read_register(
        &mut self, cycle: u64, address: u16, cpu_open_bus: u8,
    ) -> Result<u8, ApuTimelineError>;
    pub fn render_mono_frames(&mut self, output: &mut [i16]);
    pub fn digital_state(&self) -> ApuDigitalState;
}
```

### APU semantics

- `cycle` is monotonically nondecreasing CPU-cycle time in the selected region. Same-cycle operations preserve caller order. A timestamp lower than the last processed cycle returns `ApuTimelineError::NonMonotonicCycle`; the APU never silently reorders or wraps time. External traces are validated before playback. The real-time engine only submits compiler-validated timelines.
- The implementation advances state deterministically to each operation. Register behavior and write timing follow cited NESdev documentation and the declared accuracy profile.
- `$4015` read side effects and status bits are implemented in the APU, not inferred by the sequencer. The caller supplies the pre-read CPU open-bus byte; the APU returns documented status bits and the open-bus value on bit 5. A status read reports the current frame-IRQ flag and arms its clear for the next APU get cycle on the deterministic phase-0 grid (even=get/odd=put: a get-cycle read arms the clear two CPU cycles later, a put-cycle read arms it on the following get cycle); a frame-counter IRQ set event on that clear cycle wins and leaves the flag set, and a same-cycle assertion read reports bit 6 set and leaves it pending. A status read does not clear DMC IRQ. DMC IRQ clears on any `$4015` write or when `$4010` IRQ enable is cleared.
- The M2 DMC observer reports only the APU model's sample-reader fetch request: modeled request/service cycle and CPU address. That timestamp is not a CPU-bus DMA get-cycle, and the observer does not report stall duration or model CPU read/write arbitration, OAM-DMA interaction, register conflicts, or game-cycle timing. Implementations used during real-time rendering must remain bounded, nonblocking, and allocation-free.
- `DmaObserver` is a historical re-export name only. Existing implementations of the former `dmc_dma(start_cycle, stalled_cpu_cycles)` method are not source-compatible with `DmcFetchObserver::dmc_fetch`; they must migrate to the fetch-only event. The complete Rust API remains proposed/pre-gate, with no source-compatibility freeze.
- `DmcMemory` returns from preloaded immutable memory in RT. File/device-backed implementations are forbidden in the callback adapter.
- `render_mono_frames` is allocation-free and writes exactly one signed-16-bit sample per mono output frame. It is bounded by the requested frame count plus pending DMC requests. Rendering configuration errors are rejected at initialization, never as partial ambiguous output.
- `ApuDigitalState` is a test/debug snapshot with a stable schema, not a GUI mutable state reference.
- Base mixed hardware output is mono. Device interleaving and channel duplication belong to `nes-audio-output`, not this API; per-channel stems are separate deterministic renders or explicitly documented taps, not fake stereo hardware.

Canonical API PCM is signed 16-bit mono, one element per frame, with versioned fixed scaling, matching offline rendering and golden hashes. `nes-audio-output` converts those frames to the negotiated CPAL device format. Any additional floating-point tap is diagnostic/convenience output and is not the canonical regression interface.

> **M4 provisional observation extension (2026-12-29, unfrozen):** `ApuChannelOutputs`
> (`pulse1`/`pulse2`/`triangle`/`noise` raw 0..=15 DAC mixer inputs and `dmc`
> raw 0..=127), `Apu::current_channel_outputs()`, and allocation-free
> `Apu::render_mono_frames_with_tap(...)` are implemented for runtime monitoring;
> `render_mono_frames` delegates with a no-op tap so canonical PCM/state
> semantics are unchanged. They are proposed additive APIs, not frozen. See §15.

## 5. Compiled playback data (`nes-engine`)

```rust
pub struct CompilationRequest {
    pub project_revision: u64,
    pub song: SongId,
    pub driver: DriverProfile, // resolved/injected exact target; hardware comes from project.hardware
    pub options: CompileOptions,
}

pub struct CompiledSong {
    pub identity: CompilationIdentity,
    pub metadata: CompiledMetadata,
    // private immutable timeline, effect programs, sample memory, seek checkpoints
}

pub struct CompilationIdentity {
    pub project_revision: u64,
    pub compiler_version: u32,
    pub effect_registry_version: u32,
    pub hardware_model: BaseApuModel,
    pub driver: DriverRef,
    pub driver_profile_version: u32,
    pub driver_source_hash: [u8; 32],
    pub driver_binary_hash: [u8; 32],
    pub content_hash: [u8; 32],
}

pub fn compile_song(
    project: &Project,
    request: CompilationRequest,
    effects: &EffectExecutionRegistry,
) -> Result<CompiledSong, CompileError>;
```

`CompiledSong` is immutable after publication. It owns or strongly references all memory needed for playback. It contains no GUI references, paths requiring runtime I/O, or unbounded callback commands. The proposed contract resolves the target through `DriverProvider` and supplies both that exact `DriverProfile` and the engine's versioned `EffectExecutionRegistry`; the compiler performs no hidden registry/GUI lookup. `content_hash` covers canonical musical input, `project.hardware`, exact driver profile, compiler/effect execution registry versions, and sample bytes.

> **Current implementation warning:** `CompilationIdentity` currently hashes
> project revision, song, region, refresh, timeline, and a driver reference only.
> It does not yet include driver-profile content, effect-execution registry
> version, or export provenance. It must not be treated as a target/parity or
> export cache key until M1-F04 alignment is completed.

The compiler resolves note-to-timer conversion, groove/tick timing, effect programs, instrument semantics, loop targets, DMC placement, and seek checkpoints. Diagnostics returned with a successful Composer-mode compilation are part of `CompiledMetadata`; strict errors return no snapshot.

> **Pre-freeze implementation note (2026-12-04):** the engine compiler covers
> notes, hardware instrument parameters, DMC samples, grooves, four initial
> effects, instrument volume/duty/arpeggio/pitch macros, and order/section/song
> loop ranges; the engine context provides checkpoint/replay seek. It does
> **not** yet accept the injected
> `DriverProfile`/`EffectExecutionRegistry` shown above, does not expose the
> proposed driver-provenance identity fields, and still hardcodes the initial
> effect subset. Those gaps are provisional Phase 3 limitations, not an accepted
> replacement contract. Other effect-registry entries and target-driver encoding
> remain open. Mock and CPAL-backed `PlaybackController` implementations are
> present; real-device recovery/latency evidence and a real target/direct
> fixture corpus are not yet present. No direct-vs-exported parity claim is made.

## 6. Offline engine contract

```rust
pub struct RenderRequest {
    pub sample_rate: u32,
    pub start: SongPosition,
    pub duration: RenderDuration,
    pub loop_count: u32,
    pub channels: ChannelRenderSelection,
    pub rendering: RenderingMode,
}

pub enum RenderDuration {
    Ticks(u64),
    Frames(u64),
    UntilSongEnd { tail_frames: u64 },
}

pub struct RenderResult {
    pub pcm: Vec<i16>, // mono: one sample per output frame
    pub sample_rate: u32,
    pub trace_hash: [u8; 32],
    pub diagnostics: Vec<Diagnostic>,
}

pub fn render_offline(
    song: &CompiledSong,
    request: &RenderRequest,
) -> Result<RenderResult, RenderError>;
```

- Execution is single-threaded deterministic at the engine level, even if outer export jobs run concurrently.
- `Frames` uses exact output-frame stopping; `UntilSongEnd` defines loop behavior and tail explicitly to avoid infinite songs.
- Channel isolation is a render option and must not alter APU state/DMC DMA timing of the mixed run. Muted stem output is preferably produced by taps or independent renders with identical register timelines.
- `pcm` allocation is allowed offline. Streaming `RenderSink` is added for large exports to avoid holding the entire song in memory.

```rust
pub trait RenderSink {
    fn write_frames(&mut self, frames: &[i16]) -> Result<(), RenderSinkError>;
}

pub fn render_to_sink(
    song: &CompiledSong,
    request: &RenderRequest,
    sink: &mut dyn RenderSink,
) -> Result<RenderSummary, RenderError>;
```

The sink is never used in a real-time callback.

## 7. Real-time controller contract

The GUI depends on a mockable controller, not CPAL or concrete APU types.

```rust
pub trait EngineContextFactory {
    /// Control/job thread only: performs all allocation and sample/buffer preparation.
    fn prepare(
        &self,
        song: Box<CompiledSong>,
        config: &RealtimePrepareConfig,
    ) -> Result<PreparedRealtimeContext, PrepareError>;
}

pub struct PreparedRealtimeContext {
    pub identity: CompilationIdentity,
    pub context: Box<dyn EngineContext>,
}

pub struct ReplacementPermit { /* non-cloneable control-thread reservation token */ }

pub trait PlaybackController: Send + Sync {
    fn submit(&self, command: PlaybackCommand) -> Result<(), SubmitError>;
    fn reserve_replacement(&self) -> Result<ReplacementPermit, ReserveError>;
    fn replace_context(
        &self,
        replacement: PreparedRealtimeContext,
        permit: ReplacementPermit,
    ) -> Result<(), ReplaceError>;
    fn cancel_replacement(&self, identity: &CompilationIdentity) -> CancelOutcome;
    fn latest_state(&self) -> PlaybackUiState;
    fn try_drain_events(&self, output: &mut Vec<EngineEvent>) -> EventDrain;
}

pub enum PlaybackCommand {
    Play { scope: PlaybackScope },
    Pause,
    Stop,
    Seek { position: SongPosition, policy: SeekPolicy },
    SetLoop { enabled: bool },
    PreviewNote { channel: Channel, note: PreviewNote, instrument: InstrumentId },
    PreviewStop { channel: Channel },
    SetMonitorGain { milli_db: i32 },
    PanicSilence,
}

pub enum SeekPolicy {
    ResetVoices,
    ReconstructFromCheckpoint,
}

pub enum EngineEvent {
    TransportChanged(TransportState),
    Position(SongPosition),
    Underrun { count: u32 },
    QueueOverflow { dropped: u32 },
    DeviceChanged(DeviceState),
    EngineError(EngineErrorCode),
    SnapshotInstalled(CompilationIdentity),
    SnapshotRejected { identity: CompilationIdentity, kind: ReplaceErrorKind },
    SnapshotCancelled(CompilationIdentity),
}

pub struct PrepareError {
    pub kind: PrepareErrorKind,
    pub rejected_song: Box<CompiledSong>, // preparation failure returns ownership off-RT
}

pub struct ReplaceError {
    pub kind: ReplaceErrorKind,
    pub replacement: PreparedRealtimeContext,
    pub permit: ReplacementPermit, // caller may retry or cancel/drop both on control thread
}

pub enum CancelOutcome { CancellationRequested, AlreadyInstalled, NotPending }
```

### Submission and replacement guarantees

- `submit` is nonblocking and does not allocate on the RT side. UI-side conversion to fixed-size command happens before enqueue.
- Full queue returns `SubmitError::Full`; UI may coalesce redundant preview/position commands but must surface failed transport commands.
- `EngineContextFactory::prepare` runs entirely off-RT and returns a fully allocated `PreparedRealtimeContext`; preparation failure returns the input song to the caller.
- The control thread then calls `reserve_replacement`. If no retirement permit/queue capacity is available, it defers installation while retaining the prepared context; it never sends an unreserved replacement.
- `replace_context` transfers context+permit. The callback installs at a bounded safe point and uses the reserved permit to return the old context for non-RT destruction. A synchronous rejection returns both context and permit so the caller may retry, or drop/cancel them on the control thread and release capacity there.
- `cancel_replacement` marks a pending generation cancelled. `AlreadyInstalled` does not roll back playback. If a device closes or an accepted generation is cancelled/rejected before installation, the adapter returns context+permit through the non-RT reclaimer before emitting `SnapshotRejected`/`SnapshotCancelled`; events contain identity/error only, never an object to drop. Permits are released only on the control thread after their associated context/replacement is safely reclaimed.
- `latest_state` reads coalesced atomics/latest-value storage, not a lock on APU state.
- `try_drain_events` runs on UI/control thread and has a bounded output capacity in the concrete implementation.
- `PanicSilence` has priority: it zeros host monitor output and suspends processing as defined in the Audio Engine specification. It does not claim to clear triangle/DMC DAC state or physically reset a device; the next Play follows the deterministic reset/resume policy.

### Mock controller

`MockPlaybackController` supports:

- scriptable `PlaybackUiState` and event injection;
- recording commands/replacement identities for assertions;
- full-queue/device-error simulation;
- deterministic manual `advance_row()` for GUI tests;
- no threads/audio/MIDI dependencies.

> **M4 provisional controller extensions (2026-12-29, unfrozen):**
> - The prototype `PlaybackCommand` refines the illustrative snippet above:
>   `PreviewNote(PreviewNoteCommand)` and `PreviewStop(PreviewStopCommand)` carry
>   bounded precompiled register writes (`PreviewWrites`, max 8) instead of a
>   channel/note/instrument payload. `PreviewNoteCommand`/`PreviewStopCommand`,
>   `PreviewRegisterWrite`/`PreviewWrites`, `PreviewError`, and
>   `preview_note_command(project, channel, instrument, &NoteValue)` are proposed
>   additive APIs; no `SetMonitorGain` command/UI gain control was added.
> - `PlaybackController::latest_monitor() -> Option<MonitorSnapshot>` and
>   `EngineContext::take_channel_levels() -> Option<ChannelLevels>` are defaulted
>   trait methods returning `None` unless implemented, preserving existing
>   custom/mock implementers. `MockPlaybackController::script_monitor(Option<MonitorSnapshot>)`
>   is a test seam. `ChannelLevels`/`MonitorSnapshot` are exported from `nes-engine`.
>   See §15 for field/lifecycle semantics. Nothing here is approved or frozen.

## 8. Headless engine processing and output adapter (`nes-engine`, `nes-audio-output`)

Defined in `nes-engine` and used by both offline rendering and the device adapter:

```rust
pub trait EngineContext: Send {
    /// Allocation-free; writes one mono i16 value per requested output frame.
    /// Bounded by frames + fixed command budget.
    fn process_mono_frames(
        &mut self,
        output_frames: &mut [i16],
        commands: &mut impl CommandSource,
    );
}
```

Defined in `nes-audio-output`, which depends on `nes-engine`:

```rust
pub struct AudioOutputConfig {
    pub device: Option<DeviceSelector>,
    pub requested_sample_rate: Option<u32>,
    pub requested_buffer_frames: Option<u32>,
}

pub struct NegotiatedAudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: AudioSampleFormat,
}

pub enum AudioSampleFormat { I16, U16, F32 }

pub struct AudioStreamHandle {
    // non-RT ownership/control; concrete fields private
}

impl AudioStreamHandle {
    pub fn negotiated_format(&self) -> NegotiatedAudioFormat;
}
```

Offline rendering calls `EngineContext::process_mono_frames` directly in `nes-engine`; it never imports the output crate. Its input/output slice length is a count of mono frames, not interleaved samples or bytes. `nes-audio-output` owns the negotiated sample rate, channel count, and sample format; it maps canonical mono frames to the device’s interleaved buffer and converts sample representation. Any scratch buffer is allocated before stream start. The callback derives frame count from the actual host slice and negotiated channel count; requested buffer size is not treated as a guaranteed callback size. If needed, the adapter processes the actual callback in bounded chunks no larger than its preallocated scratch capacity; it never grows that buffer in the callback. Work is bounded by the actual callback frames plus the fixed command budget, with no allocation/deallocation. CPAL error callbacks communicate bounded static errors to the control thread. Stream construction/destruction and device discovery are not RT.

Device loss or a change of negotiated rate/channel format pauses transport at the last acknowledged song position and stops the old stream on the control thread. The adapter rebuilds the device-specific conversion state off-RT. Resume uses `SeekPolicy::ResetVoices` at that position unless a complete, supported checkpoint is explicitly available; exact oscillator/DMC continuation is not claimed by default. A short host-output ramp may suppress a click but does not advance or alter APU state. Offline rendering remains unaffected.

> **M4 provisional monitor extension (2026-12-29, unfrozen):** the prototype adds
> `AudioStreamHandle::latest_monitor() -> Option<MonitorSnapshot>` plus coherent
> once-per-callback monitor publication and invalidation on stream pause/retire,
> recovery/fatal fault, and generation/epoch changes. `CpalPlaybackController`
> implements the same `PlaybackController::latest_monitor` defaulted method; the
> internal `MonitorState`/accumulator types are private. This is a proposed
> additive public method, not approved or frozen. See §15 and `docs/09` §6.3/§7.

## 9. MIDI contract (`nes-midi`)

```rust
pub struct TimestampedMidi {
    pub source: MidiSourceId,
    pub message: MidiMessage,
    pub arrival: MidiTimestamp,
}

pub trait MidiInput {
    fn list_inputs(&mut self) -> Result<Vec<MidiPortInfo>, MidiError>;
    fn connect(&mut self, port: MidiSourceId, sink: MidiEventSink) -> Result<MidiConnection, MidiError>;
}

pub enum MidiMessage {
    NoteOn { channel: u8, key: u8, velocity: u8 },
    NoteOff { channel: u8, key: u8, velocity: u8 },
    ControlChange { channel: u8, controller: u8, value: u8 },
    PitchBend { channel: u8, value: i16 },
}
```

Backend callback only timestamps/enqueues bounded data. Mapping to APU channel/instrument, quantization, recording, and validation are application/domain operations. Timestamps use a monotonic clock and an explicit calibration relationship to playback position; wall-clock time is not serialized as song timing.

## 10. Export contract (`nes-export`)

```rust
pub struct ExportPlanRequest {
    pub target: ExportTarget,
    pub project_revision: u64,
    pub driver: DriverRef,
    pub resolved_driver: Option<DriverProfile>, // required for musical targets; optional for lossless persistence
}

pub struct PreparedExport {
    pub request: ExportPlanRequest,
    pub source_format: ExportSourceFormat,
    pub loss_plan: LossPlan,
    pub loss_plan_hash: [u8; 32], // hashes even an empty plan; emitted only for non-strict policy
    // private frozen source/compiled payload; no mutable GUI references
}

pub struct LossPlan {
    pub diagnostics: Vec<Diagnostic>,
    pub changes: Vec<ExportLoss>, // exact source→output omissions/approximations for review
}

pub fn prepare_export(
    project: &Project,
    request: ExportPlanRequest,
) -> Result<PreparedExport, ExportError>;

pub struct ExportRequest {
    pub prepared: PreparedExport,
    pub policy: ExportPolicy,
    pub destination: ExportDestination,
}

pub fn execute_export(request: ExportRequest) -> Result<ExportReceipt, ExportError>;

pub enum ExportPolicy {
    LosslessPersistence, // NativeProject/InstrumentPreset only; musical errors are preserved, integrity errors block
    Strict,              // musical/render targets; every error blocks
    AcknowledgedNonStrict(NonStrictAcknowledgement),
}

pub enum ExportPolicyKind { LosslessPersistence, Strict, AcknowledgedNonStrict }

pub struct NonStrictAcknowledgement {
    pub accepted_rules: Vec<RuleId>,
    pub accepted_loss_plan_hash: [u8; 32],
}

pub enum ExportTarget {
    NativeProject,
    InstrumentPreset(PresetExportOptions),
    Wav(RenderRequest),
    Nsf(NsfExportOptions),
    GameIntegration(GameExportOptions),
    DmcData(DmcExportOptions),
    Midi(MidiExportOptions),
}

pub enum ExportSourceFormat {
    ChipComposerProject { format_version: u32 },
    ChipComposerInstrumentPreset { format_version: u32 },
}

pub struct ExportManifest {
    pub source_format: ExportSourceFormat,
    pub application_version: String,
    pub exporter_version: String,
    pub compiler_version: u32,
    pub driver: DriverRef,
    pub policy: ExportPolicyKind,
    pub loss_plan_hash: Option<[u8; 32]>, // Some only for AcknowledgedNonStrict
    pub artifacts: Vec<ArtifactInfo>,
    // target/timing/layout/validation/verification fields follow the common schema
}

pub struct ExportReceipt {
    pub artifacts: Vec<ArtifactInfo>,
    pub manifest: ExportManifest,
    pub verification: VerificationReport,
    pub warnings: Vec<Diagnostic>,
    pub applied_losses: Vec<Diagnostic>,
}

pub trait ExportVerifier {
    fn verify(
        &mut self,
        artifact: &ArtifactInfo,
        target: &VerificationTarget,
    ) -> Result<VerificationReport, VerifyError>;
}

pub enum VerificationTarget {
    Nsf(NsfVerification),
    GameIntegration(GameVerification), // clean toolchain, mapper/ABI, DMC lifetime and workload context
    Wav(RenderVerification),
    Dmc(DmcVerification),
    Midi(MidiVerification),
    NativeRoundTrip(NativeVerification),
}
```

`prepare_export` receives an immutable project snapshot, not a live mutable GUI project. Native/preset preparation branches directly to integrity/asset validation and lossless serialization data; musical preparation requires `resolved_driver` and compiles through the injected engine/profile contracts. It returns either a non-waivable error or a frozen payload plus reviewable `LossPlan` and hash. Preparation and payload destruction occur off-RT.

`execute_export` validates the target/policy combination, acknowledgement and fresh prepared identity before writing. LosslessPersistence is valid only for native/preset and preserves Strict Target-incompatible musical values and validation preferences/suppressions; diagnostics are recomputed on load. Strict export blocks every error in the prepared plan. AcknowledgedNonStrict accepts only musical Hardware/Driver diagnostics with `non_strict_loss: Some(...)` covered by `accepted_rules`, and `accepted_loss_plan_hash` must equal the prepared hash. Integrity/export/layout/encoding/asset/required-verification errors always block.

Execution writes to staging, invokes target-appropriate independent verification (NSF, clean game build/runtime, WAV, DMC, MIDI, or native round-trip), records all applied losses, and only then publishes. Cancellation cleans staging and never reports success. The manifest stores `ExportPolicyKind` and a single `loss_plan_hash`: `Some(prepared.loss_plan_hash)` only for AcknowledgedNonStrict, otherwise `None`.

### 10.1 Headless DPCM conversion contract

Owned by `nes-export`; called by the GUI/sample workflow on a background job, never from the RT callback:

```rust
pub trait DpcmConverter {
    fn convert(
        &self,
        source: &SourceAudioData,
        settings: &DpcmConversionSettings,
    ) -> Result<ConvertedDmc, DpcmError>;
}

pub enum SourceAudioData {
    WavPcm { sample_rate: u32, channels: u16, frames_i32: Vec<i32> },
    RawDmc { bytes: Vec<u8> },
}

pub struct ConvertedDmc {
    pub region: Region, // must equal settings.region
    pub bytes: Vec<u8>,
    pub sha256: [u8; 32],
    pub encoder_version: String,
    pub warnings: Vec<Diagnostic>,
}
```

The same source, region, settings and converter version produce identical bytes; the returned region must equal `settings.region`. WAV decoding/encoding via `hound` and file I/O stay outside this pure conversion boundary. Raw passthrough validates legal encoding without silently changing bytes. The Export/Driver Developer is accountable; Audio and QA review DSP/hardware conformance.

## 11. Driver ABI contract (target runtime, versioned independently)

**Owner decision OD-08 (2026-12-04):** `DriverProfile`, `DriverLimits`, and
`EffectSpec` are growth-sensitive and use `#[non_exhaustive]` plus constructors.
`NoteRange` uses private fields and a fallible constructor so an inverted range
cannot silently disable note validation. These type-shape changes do **not**
freeze driver content, effect semantics, ABI data, or provenance. Domain
`DriverProfile` remains a capability projection; ABI, source/binary hashes,
licensing, memory maps, and export mappings remain export/driver-owned.

Each supported `DriverProfile` SHALL publish:

- driver ID/version and source/binary hashes/license;
- supported hardware regions and refresh/custom-rate behavior;
- init entry address/calling convention (including song/region registers), play entry, and other entry points;
- load origin, fixed/banked memory map, NSF banking needs;
- zero-page/RAM size and ranges, stack/interrupt assumptions, register preservation;
- maximum execution cycles for INIT and PLAY under a documented worst-case fixture;
- song/instrument/pattern/effect data encoding and limits;
- DMC address/length/loop/rate/IRQ/banking rules and reserved memory;
- seek/loop behavior and state reset semantics;
- exported symbols, linker configuration requirements, and game integration example.

The provisional candidate is FamiStudio Sound Engine release 4.5.4, pinned to commit `07b8c22c6c84e568ee405301737056fd53998ca5`. The profile must record the default 17-song/64-instrument limits, optional extended limits and feature flags, C0–B7 note range, one selected tempo mode, and currently documented unsupported hardware sweep semantics. Do not mark the profile approved until its data compiler and strict conformance corpus pass and the project owner approves the source/binary license-notice plan.

The Rust compiler and 6502 driver share conformance fixtures, not Rust types across the binary boundary. A manifest maps domain/effect IDs to driver encodings. No assumption is made that another NES game uses this ABI.

## 12. Position and timing contract

- `SongPosition` identifies section/order/row; `TickPosition` adds groove/tick offset for smooth engine transitions.
- Groove phase is derived from the absolute song-row ordinal: sum all preceding order-row `row_count` values from song start, then add the current row. The groove entry is `ordinal % ticks_per_row.len()`. Order/section boundaries continue the ordinal; seeking or looping to a position derives the same phase from that destination. A tempo-changing effect, if supported by the selected driver, must declare whether it changes only subsequent tick intervals or also replaces the base groove; the execution descriptor is the single source of that rule.
- At coincident loop boundaries the most specific applicable scope is selected, in order `Order > Section > Song`. A loop destination must remain within its declared scope. Drivers unable to represent a requested scope reject the target.
- UI `Position` events are informational and may be coalesced. Domain edits use explicit positions, not the last displayed playhead.
- Standard timing uses region/driver refresh. APU frame IRQ and sequencer tick are distinct unless a specific driver uses and documents that mechanism.
- Seek checkpoint stores all channel state needed by the declared policy. `ResetVoices` is deterministic but may differ from play-through; `ReconstructFromCheckpoint` must include frame counter, LFSR/noise state, DMC state, envelopes, sweeps, counters, and active effect programs or disclose the omitted accuracy.

## 13. Compatibility matrix for mocks

| Consumer | Required trait/fixture | Real implementation |
|---|---|---|
| GUI tracker/roll | `ProjectSession`, `PlaybackController` | Domain session + CPAL adapter |
| Arrangement/validation | `validate_project`, diagnostic fixtures | Pure domain + driver registry |
| Engine | `DmcMemory`, register trace fixture | In-memory sample/ROM map |
| MIDI mapping | `MidiInput`, scripted timestamped messages | `midir` adapter |
| Export UI | `ExportVerifier`, staged receipts | External player/emulator adapter |
| Offline render | `CompiledSong`, golden song fixtures | Rust sequencer + APU |

## 14. Contract acceptance tests

1. A third-party-style test crate uses only public APIs to construct, compile, render, save, and reload a song.
2. GUI tests run against mocks with no core implementation linked beyond domain types.
3. APU tests run without domain/engine/GUI dependencies.
4. The same compiled song produces a known trace hash through offline and manually stepped RT contexts.
5. Queue saturation, snapshot retirement, and device errors meet their nonblocking semantics.
6. Strict and Composer transactions demonstrate identical structural integrity but different acceptance of unsupported musical configurations.

## 15. M4 prototype API extension reconciliation (provisional, unfrozen)

**Status:** Documentation reconciliation of existing prototype behavior only
(2026-12-29). **Nothing in this section is approved, frozen, or a new contract
requirement.** It does not approve ADR-004, ADR-006, ADR-011, or any other ADR;
it does not change Project JSON v2 or expand its approved freeze scope. The
proposal status of this document and the provisional status of the Rust APIs
remain unchanged. A future freeze requires separate owner/architect authorization
and ADR review; see `docs/17` ADR-018 and `docs/review/10-specification-change-log.md`.

The following additive APIs exist in the current M4 working tree and were
implemented and verified in the T5/A1 slices and QA records. They are recorded here
so the proposed-contract document does not silently lag implementation:

- **APU observation (`nes-apu`):** `ApuChannelOutputs` with public `pulse1`,
  `pulse2`, `triangle`, `noise` (`0..=15` raw mixer-input levels) and `dmc`
  (`0..=127` raw level); `Apu::current_channel_outputs()` returns a `Copy`
  snapshot; `Apu::render_mono_frames_with_tap(output, tap)` is allocation-free
  and invokes the tap at the existing subframe/output observation points.
  `render_mono_frames` delegates with a no-op tap and preserves golden PCM/state
  semantics. Triangle holds its deterministic reset baseline level in the tap
  when gated. These are observation surfaces, not a second renderer or hardware
  behavior change.
- **Engine monitoring (`nes-engine`):** `ChannelLevels` (`pulse1/pulse2/triangle/noise`
  normalized `raw * 65535 / 15`, `dmc` `raw * 65535 / 127`, `ZERO`, `get`,
  `merge_max`); `MonitorSnapshot` (`post_mix_peak`, `post_mix_rms`,
  `channel_levels`, `sequence`, `generation`, `stream_epoch`, `valid`, all fixed
  integer/fixed-point values); defaulted
  `EngineContext::take_channel_levels() -> Option<ChannelLevels>` (drains since
  previous drain; default `None`) and
  `PlaybackController::latest_monitor() -> Option<MonitorSnapshot>` (default
  `None`); `MockPlaybackController::script_monitor(Option<MonitorSnapshot>)`.
  `TimelineContext` accumulates bounded per-chunk observations and drains them
  after bounded processing; monitoring does not mutate APU/sequencer state or
  alter canonical PCM. Snapshot generation/stream epoch/validity accompany
  freshness checks on the consumer side (`docs/09` §6.3/§7).
- **Audio-output monitoring (`nes-audio-output`):**
  `AudioStreamHandle::latest_monitor() -> Option<MonitorSnapshot>` exposes the
  same coherent snapshot; `CpalPlaybackController::latest_monitor` implements
  the trait method. Publication is once per callback over preallocated fixed
  atomics from canonical mono `i16` pre-format-conversion post-mix peak/RMS
  plus merged engine channel levels. Pause/retire/recovery/fatal-fault paths
  invalidate/clear and advance the stream epoch; transient XRUNs leave the
  monitor intact. Internal `MonitorState`/accumulator types remain private.
  Dedicated `AudioStreamHandle` monitor/pause coverage is a non-blocking
  validation gap (T5 QA F3), not a contract change.
- **Domain snapshot (`nes-domain`):** `DomainSession::project_arc() -> Arc<Project>`
  returns a cheap immutable copy-on-write snapshot for background validation/
  workers; commits replace the session's `Arc` and retained snapshots remain
  immutable. No Project JSON v2/domain wire format or transaction semantics
  change.
- **GUI validation APIs (`chipcomposer-gui` prototype surface):**
  `EditorState::shared_project() -> Option<Arc<Project>>` (cheap snapshot for
  validation workers), `ValidationStage` (`Queued`, `DomainDriver`,
  `StaticHardware`, `EffectRegistry`, `Complete`), `ValidationSnapshot`
  (`session_id`, `revision`, `diagnostics` with counts), and `ValidationManager`
  lifecycle methods (`new`, `with_delay`, `is_busy`, `is_running`,
  `is_cancelling`, `pending_revision`, `current_stage`,
  `last_cancelled_revision`, `last_discarded_revision`, `last_report`,
  `last_error`, `is_current_for`, `cancel`, `request_validation`, `poll`). The
  worker uses only domain validators (`validate_project`, static hardware,
  provisional effect registry), bounded single-flight/newest-queued work, shared
  snapshots, stale/session/revision guards, cooperative cancellation, and
  terminal handling. These are unfrozen GUI-local surfaces; whether all are
  documented as public GUI contracts or only in implementation notes is an
  architect scope decision recorded in the M4 owner/architect decision record.
- **Preview APIs (`nes-engine`):** `MAX_PREVIEW_WRITES = 8`,
  `PreviewRegisterWrite`, `PreviewWrites` (Copy, bounded fixed capacity),
  `PreviewNoteCommand` (`channel`, `instrument`, `note_on`, `note_off`),
  `PreviewStopCommand` (`channel`, `note_off`),
  `PreviewError` (`InstrumentMissing`, `InstrumentChannelUnsupported`,
  `NoteChannelUnsupported`, `NoteOutOfRange`, `DmcPreviewUnsupported`,
  `WriteCapacityExceeded`), and
  `preview_note_command(project, channel, instrument, &NoteValue) -> Result<PreviewNoteCommand, PreviewError>`.
  `TransportCommand::PreviewNote(PreviewNoteCommand)`/`PreviewStop(PreviewStopCommand)`
  and `PlaybackCommand::PreviewNote/PreviewStop` carry bounded writes through
  the RT ring. Direct-APU preview reuses canonical compiler encoding; it does
  not compile patterns or claim export/target-driver parity. Prototype limits:
  opt-in physical-key audition, chromatic pulse/triangle only, DMC returns typed
  `DmcPreviewUnsupported`, requires an already-ready `PlaybackController`, and
  triangle stop uses canonical `$4008=0x00` (concurrent triangle preview can
  retain held-DAC state). Cleanup on release/focus loss/device disconnect/Stop/
  PanicSilence/project edit/fault/teardown is implemented; see `docs/09` §7 and
  `NATIVE_A1_VERIFICATION.md`. No `SetMonitorGain` command was added.

**Provisional status:** all items above are unfrozen prototype extensions.
`docs/16` remains proposed; no Rust API freeze/new ADR approval is implied;
Project JSON v2 approved freeze scope is unchanged; ADR-004/006/011 statuses
are unchanged. T5/A1 implementation is not reopened by this documentation.
