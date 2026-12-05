//! Canonical headless NES music domain.
//!
//! The domain owns project/music data, structural validation, transactional
//! edits, and the native project codec. It has no dependency on the APU
//! implementation, audio devices, MIDI backends, or GUI. Instrument/effect
//! *execution* belongs to `nes-engine`.

#![forbid(unsafe_code)]

mod package;
mod serde_helpers;

pub mod codec;
pub mod command;
pub mod driver;
pub mod effect;
pub mod hardware_validation;
pub mod ids;
pub mod instrument;
pub mod migration;
pub mod pattern;
pub mod persistence;
pub mod preset;
pub mod preset_codec;
pub mod project;
pub mod sample;
pub mod session;
pub mod song;
pub mod store;
pub mod timing;
pub mod validation;

pub use codec::{
    EncodedProject, ProjectCodec, ProjectLoadError, ProjectSaveError, project_asset_paths,
};
pub use command::{ChangeSet, DomainCommand, EntityRef, InstrumentChange};
pub use driver::{
    DriverLimits, DriverProfile, DriverProvider, DriverResolutionError, NoteRange, NoteRangeError,
    StaticDriverProvider, validate_against_driver, validate_project,
};
pub use effect::{
    EffectOperandKind, EffectRegistry, EffectSpec, EffectTiming, validate_project_with_effects,
};
pub use hardware_validation::validate_static_hardware;
pub use ids::{
    ArpeggioStep, DutyIndex, FieldId, InstrumentId, MidiNote, PatternId, PeriodIndex, ProjectId,
    RowIndex, SampleId, SectionId, SongId, TickIndex,
};
pub use instrument::{
    DmcInstrument, EnvelopeSettings, Instrument, InstrumentKind, InstrumentParameters,
    InstrumentSequences, LengthPolicy, MacroSequence, NoiseInstrument, NoiseMode, NoiseVolumeMode,
    PresetMetadata, PulseInstrument, PulseVolumeMode, SweepSettings, TriangleInstrument,
    TriangleRetriggerPolicy,
};
pub use migration::{CURRENT_FORMAT_VERSION, MigrationError, MigrationReport};
pub use package::{PackageFailure, PackageFailureKind};
pub use pattern::{
    Articulation, EffectEvent, EffectId, EffectOperand, NoteEvent, NoteValue, Pattern, PatternRow,
    VolumeOperation,
};
pub use persistence::{LoadSource, LoadedProject, ProjectStore, SaveReceipt, SaveTarget};
pub use preset::{
    LoadedPreset, PresetError, PresetImportResult, PresetPackage, PresetSampleAsset,
    PresetSampleReference, PresetStore, import_preset_into, validate_preset,
};
pub use preset_codec::{EncodedPreset, FilePresetStore, MemoryPresetStore, PresetCodec};
pub use project::{
    AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration, Extensions,
    HardwareProfile, Project, ProjectMetadata, ValidationPreferences, WarningSuppression,
};
pub use sample::{
    ConvertedSampleRef, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, SamplePlacement, SourceAudioAsset, TrimRange,
};
pub use session::{
    DomainError, DomainSession, HistoryError, PresetImportSession, ProjectSession,
    ProjectSessionHistory,
};
pub use song::{
    LoopPoint, LoopScope, OrderRow, RefreshProfile, Section, SectionColor, Song, SongPosition,
    SongTiming,
};
pub use store::{FileProjectStore, MemoryProjectStore};
pub use timing::{
    MAX_TIMER, NoteTimer, convert_pulse_note, convert_triangle_note, midi_note_frequency_hz,
};
pub use validation::{
    AnalysisStage, DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, MAX_INSTRUMENTS_PER_PROJECT,
    MAX_ORDERS_PER_SONG, MAX_PATTERN_ROWS, MAX_PATTERNS_PER_PROJECT, MAX_SAMPLES_PER_PROJECT,
    MAX_SECTIONS_PER_SONG, MAX_SONGS_PER_PROJECT, MAX_TOTAL_PATTERN_ROWS, ProjectLocation, RuleId,
    RuleLayer, Severity, SuppressionScope, ValidationReport, validate_integrity,
};
