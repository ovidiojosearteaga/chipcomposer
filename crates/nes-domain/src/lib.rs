//! Canonical headless NES music domain.
//!
//! The domain owns project/music data, structural validation, transactional
//! edits, and the native project codec. It has no dependency on the APU
//! implementation, audio devices, MIDI backends, or GUI. Instrument/effect
//! *execution* belongs to `nes-engine`.

#![forbid(unsafe_code)]

mod serde_helpers;

pub mod codec;
pub mod command;
pub mod driver;
pub mod ids;
pub mod instrument;
pub mod migration;
pub mod pattern;
pub mod persistence;
pub mod project;
pub mod sample;
pub mod session;
pub mod song;
pub mod store;
pub mod validation;

pub use codec::{
    EncodedProject, ProjectCodec, ProjectLoadError, ProjectSaveError, project_asset_paths,
};
pub use command::{ChangeSet, DomainCommand, EntityRef, InstrumentChange};
pub use driver::{
    DriverLimits, DriverProfile, DriverProvider, DriverResolutionError, NoteRange,
    StaticDriverProvider, validate_against_driver, validate_project,
};
pub use ids::{
    ArpeggioStep, DutyIndex, FieldId, InstrumentId, MidiNote, PatternId, PeriodIndex, ProjectId,
    RowIndex, SampleId, SectionId, SongId, TickIndex,
};
pub use instrument::{
    DmcInstrument, EnvelopeSettings, Instrument, InstrumentKind, InstrumentParameters,
    InstrumentSequences, LengthPolicy, MacroSequence, NoiseInstrument, NoiseMode, NoiseVolumeMode,
    PulseInstrument, PulseVolumeMode, SweepSettings, TriangleInstrument, TriangleRetriggerPolicy,
};
pub use migration::{CURRENT_FORMAT_VERSION, MigrationError, MigrationReport};
pub use pattern::{
    Articulation, EffectEvent, EffectId, EffectOperand, NoteEvent, NoteValue, Pattern, PatternRow,
    VolumeOperation,
};
pub use persistence::{LoadSource, LoadedProject, ProjectStore, SaveReceipt, SaveTarget};
pub use project::{
    AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration, Extensions,
    HardwareProfile, Project, ProjectMetadata, ValidationPreferences, WarningSuppression,
};
pub use sample::{
    ConvertedSampleRef, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, SamplePlacement, SourceAudioAsset, TrimRange,
};
pub use session::{DomainError, DomainSession, HistoryError, ProjectSession};
pub use song::{
    LoopPoint, LoopScope, OrderRow, RefreshProfile, Section, SectionColor, Song, SongPosition,
    SongTiming,
};
pub use store::{FileProjectStore, MemoryProjectStore};
pub use validation::{
    AnalysisStage, Diagnostic, MAX_ORDERS_PER_SONG, MAX_PATTERN_ROWS, ProjectLocation, RuleId,
    RuleLayer, Severity, SuppressionScope, ValidationReport, validate_integrity,
};
