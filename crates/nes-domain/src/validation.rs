//! Deterministic structural validation for the canonical project.
//!
//! This module validates document integrity and the invariants that do not
//! require a resolved driver profile: references, channel compatibility, row and
//! effect ordering, identifier allocation, timing shape, loop targets, sample
//! metadata, and DMC length legality. Static hardware rules live in
//! [`crate::hardware_validation`], and driver capability checks live in
//! [`crate::driver`]; neither is silently implied here.

use std::collections::{BTreeMap, BTreeSet};

use nes_hardware::Channel;
use serde::{Deserialize, Deserializer, Serialize};

use crate::ids::{FieldId, InstrumentId, PatternId, PeriodIndex, SampleId, SectionId, SongId};
use crate::instrument::{Instrument, InstrumentParameters, InstrumentSequences, LengthPolicy};
use crate::pattern::{NoteValue, Pattern, VolumeOperation};
use crate::project::{Project, WarningSuppression};
use crate::sample::DmcSample;

/// Diagnostic rule identifier.
///
/// The JSON string representation is used by project suppressions. The
/// long-term stability and lifecycle policy for individual rule values remains
/// provisional; only the six-field in-process diagnostic core is approved as a
/// stable boundary for Milestone 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RuleId(pub String);

impl RuleId {
    /// Construct a rule identifier.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Informational.
    Info,
    /// Non-blocking concern.
    Warning,
    /// Blocking integrity or compatibility error.
    Error,
}

/// Primary provenance layer for a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleLayer {
    /// Document integrity.
    Integrity,
    /// APU/hardware behavior.
    Hardware,
    /// Target driver capability.
    Driver,
    /// Export/layout behavior.
    Export,
    /// Emulation/render adaptation.
    Emulation,
    /// Optional product policy.
    ProductPolicy,
}

/// Analysis stage that produced a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStage {
    /// Schema and reference checking.
    SchemaReference,
    /// Static hardware rules.
    StaticHardware,
    /// Driver capability checks.
    DriverCapability,
    /// Compiled timeline checks.
    CompiledTimeline,
    /// Export layout checks.
    ExportLayout,
    /// Measured runtime checks.
    MeasuredRuntime,
}

/// Location of a diagnostic in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum ProjectLocation {
    /// Song-level location.
    Song {
        /// Song identity.
        song: SongId,
    },
    /// Section-level location.
    Section {
        /// Song identity.
        song: SongId,
        /// Section identity.
        section: SectionId,
    },
    /// Order cell.
    Cell {
        /// Song identity.
        song: SongId,
        /// Section identity.
        section: SectionId,
        /// Order-row index.
        order: u32,
        /// Channel.
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
    },
    /// Pattern use at an order cell.
    PatternUse {
        /// Song identity.
        song: SongId,
        /// Section identity.
        section: SectionId,
        /// Order-row index.
        order: u32,
        /// Channel.
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
        /// Pattern identity.
        pattern: PatternId,
    },
    /// One pattern event field.
    Event {
        /// Pattern identity.
        pattern: PatternId,
        /// Row index.
        row: crate::ids::RowIndex,
        /// Field name.
        field: FieldId,
    },
    /// Instrument-level location.
    Instrument {
        /// Instrument identity.
        instrument: InstrumentId,
    },
    /// Sample-level location.
    Sample {
        /// Sample identity.
        sample: SampleId,
    },
    /// Export configuration.
    Export,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum ProjectLocationWire {
    Song {
        song: SongId,
    },
    Section {
        song: SongId,
        section: SectionId,
    },
    Cell {
        song: SongId,
        section: SectionId,
        order: u32,
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
    },
    PatternUse {
        song: SongId,
        section: SectionId,
        order: u32,
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
        pattern: PatternId,
    },
    Event {
        pattern: PatternId,
        row: crate::ids::RowIndex,
        field: FieldId,
    },
    Instrument {
        instrument: InstrumentId,
    },
    Sample {
        sample: SampleId,
    },
    Export {},
}

impl<'de> Deserialize<'de> for ProjectLocation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match ProjectLocationWire::deserialize(deserializer)? {
            ProjectLocationWire::Song { song } => Self::Song { song },
            ProjectLocationWire::Section { song, section } => Self::Section { song, section },
            ProjectLocationWire::Cell {
                song,
                section,
                order,
                channel,
            } => Self::Cell {
                song,
                section,
                order,
                channel,
            },
            ProjectLocationWire::PatternUse {
                song,
                section,
                order,
                channel,
                pattern,
            } => Self::PatternUse {
                song,
                section,
                order,
                channel,
                pattern,
            },
            ProjectLocationWire::Event {
                pattern,
                row,
                field,
            } => Self::Event {
                pattern,
                row,
                field,
            },
            ProjectLocationWire::Instrument { instrument } => Self::Instrument { instrument },
            ProjectLocationWire::Sample { sample } => Self::Sample { sample },
            ProjectLocationWire::Export {} => Self::Export,
        })
    }
}

/// Version marker for the approved in-process diagnostic core.
///
/// This is not a serialized version field or wire-format guarantee. Diagnostics
/// are not persisted in project or preset packages.
pub const DIAGNOSTIC_SCHEMA_VERSION: u32 = 1;

/// One deterministic diagnostic.
///
/// **Approved in-process core:** `rule_id`, `severity`, `layer`, `stage`,
/// `message`, and `location`. Additional fields are provisional and may be
/// added under `#[non_exhaustive]`; consumers must not treat them as frozen.
/// The Serde implementation does not establish a diagnostic wire contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Rule identifier; individual values and their long-term stability remain provisional.
    pub rule_id: RuleId,
    /// Severity.
    pub severity: Severity,
    /// Primary provenance layer.
    pub layer: RuleLayer,
    /// Analysis stage.
    pub stage: AnalysisStage,
    /// Human-readable message.
    pub message: String,
    /// Optional project location.
    pub location: Option<ProjectLocation>,
}

impl Diagnostic {
    /// In-process diagnostic core version marker; not serialized.
    pub const SCHEMA_VERSION: u32 = DIAGNOSTIC_SCHEMA_VERSION;

    /// Construct a diagnostic for adapters/compilers that share the domain
    /// diagnostic contract.
    pub fn new(
        rule_id: RuleId,
        severity: Severity,
        layer: RuleLayer,
        stage: AnalysisStage,
        message: impl Into<String>,
        location: Option<ProjectLocation>,
    ) -> Self {
        Self {
            rule_id,
            severity,
            layer,
            stage,
            message: message.into(),
            location,
        }
    }
}

/// Result of a deterministic validation pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ValidationReport {
    /// Diagnostics in deterministic traversal order.
    pub diagnostics: Vec<Diagnostic>,
}

impl ValidationReport {
    /// Whether there are no error-severity diagnostics.
    pub fn is_valid(&self) -> bool {
        !self
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }

    /// Number of error-severity diagnostics.
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count()
    }

    /// Error-severity diagnostics.
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
    }

    /// Warning-severity diagnostics.
    pub fn warnings(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Warning)
    }
}

/// Scope of a warning suppression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum SuppressionScope {
    /// One exact location.
    ExactInstance {
        /// Location.
        location: ProjectLocation,
    },
    /// One channel.
    Channel {
        /// Channel.
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
    },
    /// The whole rule.
    Rule,
    /// The whole project.
    Project,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum SuppressionScopeWire {
    ExactInstance {
        location: ProjectLocation,
    },
    Channel {
        #[serde(with = "crate::serde_helpers::channel")]
        channel: Channel,
    },
    Rule {},
    Project {},
}

impl<'de> Deserialize<'de> for SuppressionScope {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match SuppressionScopeWire::deserialize(deserializer)? {
            SuppressionScopeWire::ExactInstance { location } => Self::ExactInstance { location },
            SuppressionScopeWire::Channel { channel } => Self::Channel { channel },
            SuppressionScopeWire::Rule {} => Self::Rule,
            SuppressionScopeWire::Project {} => Self::Project,
        })
    }
}

/// Maximum software rows per pattern/order row (a product limit, not APU fact).
pub const MAX_PATTERN_ROWS: u32 = 1024;

/// Maximum orders per song (a software resource limit).
pub const MAX_ORDERS_PER_SONG: u32 = 65_536;

/// Maximum songs in one project (a software resource limit).
pub const MAX_SONGS_PER_PROJECT: usize = 256;

/// Maximum sections in one song.
pub const MAX_SECTIONS_PER_SONG: usize = 4096;

/// Maximum reusable patterns in one project.
pub const MAX_PATTERNS_PER_PROJECT: usize = 4096;

/// Maximum instruments in one project.
pub const MAX_INSTRUMENTS_PER_PROJECT: usize = 1024;

/// Maximum DMC samples in one project.
pub const MAX_SAMPLES_PER_PROJECT: usize = 1024;

/// Maximum total declared pattern rows across one project.
pub const MAX_TOTAL_PATTERN_ROWS: u64 = 1_000_000;

/// Run deterministic structural validation.
///
/// Warnings do not make the report invalid. Strict Target acceptance is the
/// session transaction layer combining integrity, effect, static-hardware, and
/// driver checks; it is not an alternative interpretation of this pass.
///
/// `Diagnostic` is a forward-compatible subset of the full shared diagnostic
/// schema: it carries stable rule IDs, severity, layer, stage, message, and
/// location, but not yet rule versions, source references, target identity, or
/// non-strict loss behavior. This API is not frozen and must not be treated as
/// the final diagnostic contract by GUI/engine/export consumers.
pub fn validate_integrity(project: &Project) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let mut seen_ids = BTreeMap::<u32, &'static str>::new();
    let mut max_id = project.id.0;

    record_id(&mut diagnostics, &mut seen_ids, project.id.0, "project");

    for song in &project.songs {
        record_id(&mut diagnostics, &mut seen_ids, song.id.0, "song");
        max_id = max_id.max(song.id.0);
        for section in &song.sections {
            record_id(&mut diagnostics, &mut seen_ids, section.id.0, "section");
            max_id = max_id.max(section.id.0);
        }
    }
    for pattern in &project.patterns {
        record_id(&mut diagnostics, &mut seen_ids, pattern.id.0, "pattern");
        max_id = max_id.max(pattern.id.0);
    }
    for instrument in &project.instruments {
        record_id(
            &mut diagnostics,
            &mut seen_ids,
            instrument.id.0,
            "instrument",
        );
        max_id = max_id.max(instrument.id.0);
    }
    for sample in &project.samples {
        record_id(&mut diagnostics, &mut seen_ids, sample.id.0, "sample");
        max_id = max_id.max(sample.id.0);
    }

    if project.next_id == 0 || project.next_id <= max_id {
        push(
            &mut diagnostics,
            "DOMAIN-ID-NEXT",
            Severity::Error,
            format!(
                "next_id {} must be greater than every allocated id (maximum {})",
                project.next_id, max_id
            ),
            None,
        );
    }

    if project.songs.is_empty() {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-EMPTY",
            Severity::Error,
            "a project must contain at least one song",
            None,
        );
    }
    if project.songs.len() > MAX_SONGS_PER_PROJECT {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-LIMIT",
            Severity::Error,
            format!(
                "project has {} songs; maximum is {MAX_SONGS_PER_PROJECT}",
                project.songs.len()
            ),
            None,
        );
    }
    if project.patterns.len() > MAX_PATTERNS_PER_PROJECT {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-LIMIT",
            Severity::Error,
            format!(
                "project has {} patterns; maximum is {MAX_PATTERNS_PER_PROJECT}",
                project.patterns.len()
            ),
            None,
        );
    }
    if project.instruments.len() > MAX_INSTRUMENTS_PER_PROJECT {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-LIMIT",
            Severity::Error,
            format!(
                "project has {} instruments; maximum is {MAX_INSTRUMENTS_PER_PROJECT}",
                project.instruments.len()
            ),
            None,
        );
    }
    if project.samples.len() > MAX_SAMPLES_PER_PROJECT {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-LIMIT",
            Severity::Error,
            format!(
                "project has {} DMC samples; maximum is {MAX_SAMPLES_PER_PROJECT}",
                project.samples.len()
            ),
            None,
        );
    }
    let total_pattern_rows = project
        .patterns
        .iter()
        .map(|pattern| u64::from(pattern.row_count))
        .sum::<u64>();
    if total_pattern_rows > MAX_TOTAL_PATTERN_ROWS {
        push(
            &mut diagnostics,
            "DOMAIN-PROJECT-LIMIT",
            Severity::Error,
            format!(
                "project declares {total_pattern_rows} pattern rows; maximum is {MAX_TOTAL_PATTERN_ROWS}"
            ),
            None,
        );
    }

    let patterns: BTreeMap<_, _> = project.patterns.iter().map(|p| (p.id, p)).collect();
    let instruments: BTreeMap<_, _> = project
        .instruments
        .iter()
        .map(|instrument| (instrument.id, instrument))
        .collect();
    let samples: BTreeMap<_, _> = project
        .samples
        .iter()
        .map(|sample| (sample.id, sample))
        .collect();

    validate_patterns(&mut diagnostics, &patterns, &instruments);
    validate_instruments(&mut diagnostics, project, &samples);
    validate_samples(&mut diagnostics, project);
    validate_songs(&mut diagnostics, project, &patterns);
    validate_suppressions(&mut diagnostics, project);

    ValidationReport { diagnostics }
}

fn record_id(
    diagnostics: &mut Vec<Diagnostic>,
    seen: &mut BTreeMap<u32, &'static str>,
    id: u32,
    kind: &'static str,
) {
    if let Some(previous) = seen.insert(id, kind) {
        push(
            diagnostics,
            "DOMAIN-ID-DUPLICATE",
            Severity::Error,
            format!("duplicate project-local id {id} used by {previous} and {kind}"),
            None,
        );
    }
}

fn validate_patterns(
    diagnostics: &mut Vec<Diagnostic>,
    patterns: &BTreeMap<crate::ids::PatternId, &Pattern>,
    instruments: &BTreeMap<InstrumentId, &Instrument>,
) {
    for pattern in patterns.values() {
        if pattern.row_count == 0 || pattern.row_count > MAX_PATTERN_ROWS {
            push(
                diagnostics,
                "DOMAIN-PATTERN-LENGTH",
                Severity::Error,
                format!(
                    "pattern length {} is outside the supported 1..={} range",
                    pattern.row_count, MAX_PATTERN_ROWS
                ),
                Some(ProjectLocation::Event {
                    pattern: pattern.id,
                    row: crate::ids::RowIndex(0),
                    field: FieldId::new("row_count"),
                }),
            );
        }

        let mut previous_row = None;
        for row in &pattern.rows {
            if row.row.0 >= pattern.row_count {
                push(
                    diagnostics,
                    "DOMAIN-PATTERN-ROW-BOUNDS",
                    Severity::Error,
                    format!(
                        "row {} is outside pattern length {}",
                        row.row.0, pattern.row_count
                    ),
                    Some(ProjectLocation::Event {
                        pattern: pattern.id,
                        row: row.row,
                        field: FieldId::new("row"),
                    }),
                );
            }
            if let Some(previous) = previous_row
                && row.row.0 <= previous
            {
                push(
                    diagnostics,
                    "DOMAIN-PATTERN-ROW-ORDER",
                    Severity::Error,
                    "pattern rows must be strictly increasing and unique",
                    Some(ProjectLocation::Event {
                        pattern: pattern.id,
                        row: row.row,
                        field: FieldId::new("row"),
                    }),
                );
            }
            previous_row = Some(row.row.0);

            if let Some(note) = &row.note {
                validate_note(diagnostics, pattern, row.row, &note.value);
            }

            if let Some(instrument_id) = row.instrument {
                match instruments.get(&instrument_id) {
                    None => push(
                        diagnostics,
                        "DOMAIN-PATTERN-INSTRUMENT-MISSING",
                        Severity::Error,
                        format!("instrument {} does not exist", instrument_id.0),
                        Some(ProjectLocation::Event {
                            pattern: pattern.id,
                            row: row.row,
                            field: FieldId::new("instrument"),
                        }),
                    ),
                    Some(instrument)
                        if !instrument.parameters.supports_channel(pattern.channel) =>
                    {
                        push(
                            diagnostics,
                            "DOMAIN-PATTERN-INSTRUMENT-CHANNEL",
                            Severity::Error,
                            format!(
                                "instrument {} is not valid on {}",
                                instrument_id.0, pattern.channel
                            ),
                            Some(ProjectLocation::Instrument {
                                instrument: instrument_id,
                            }),
                        );
                    }
                    Some(_) => {}
                }
            }

            if let Some(volume) = &row.volume {
                let location = Some(ProjectLocation::Event {
                    pattern: pattern.id,
                    row: row.row,
                    field: FieldId::new("volume"),
                });
                if pattern.channel == Channel::Triangle
                    && matches!(volume, VolumeOperation::Set { .. })
                {
                    push(
                        diagnostics,
                        "DOMAIN-TRIANGLE-VOLUME",
                        Severity::Error,
                        "triangle has no conventional APU volume register",
                        location.clone(),
                    );
                }
                if let VolumeOperation::Set { value } = volume
                    && *value > 15
                {
                    push(
                        diagnostics,
                        "DOMAIN-VOLUME-RANGE",
                        Severity::Error,
                        format!("volume {value} is outside 0..=15"),
                        location,
                    );
                }
            }

            let mut previous_column = None;
            for effect in &row.effects {
                if let Some(previous) = previous_column
                    && effect.column <= previous
                {
                    push(
                        diagnostics,
                        "DOMAIN-PATTERN-EFFECT-COLUMN",
                        Severity::Error,
                        "effect columns must be strictly increasing and unique",
                        Some(ProjectLocation::Event {
                            pattern: pattern.id,
                            row: row.row,
                            field: FieldId::new("effects"),
                        }),
                    );
                }
                previous_column = Some(effect.column);
            }
        }
    }
}

fn validate_note(
    diagnostics: &mut Vec<Diagnostic>,
    pattern: &Pattern,
    row: crate::ids::RowIndex,
    value: &NoteValue,
) {
    let location = Some(ProjectLocation::Event {
        pattern: pattern.id,
        row,
        field: FieldId::new("note"),
    });
    match value {
        NoteValue::Chromatic { midi } => {
            if !matches!(
                pattern.channel,
                Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle
            ) {
                push(
                    diagnostics,
                    "DOMAIN-NOTE-CHANNEL",
                    Severity::Error,
                    "chromatic notes are valid only on pulse and triangle channels",
                    location.clone(),
                );
            }
            if midi.0 > 127 {
                push(
                    diagnostics,
                    "DOMAIN-NOTE-RANGE",
                    Severity::Error,
                    format!("MIDI note {} is outside 0..=127", midi.0),
                    location,
                );
            }
        }
        NoteValue::Noise { period } => {
            if pattern.channel != Channel::Noise {
                push(
                    diagnostics,
                    "DOMAIN-NOTE-CHANNEL",
                    Severity::Error,
                    "noise notes are valid only on the noise channel",
                    location.clone(),
                );
            }
            validate_period_index(diagnostics, *period, location);
        }
        NoteValue::Dmc { rate } => {
            if pattern.channel != Channel::Dmc {
                push(
                    diagnostics,
                    "DOMAIN-NOTE-CHANNEL",
                    Severity::Error,
                    "DMC notes are valid only on the DMC channel",
                    location.clone(),
                );
            }
            validate_period_index(diagnostics, *rate, location);
        }
        NoteValue::Cut | NoteValue::Release => {}
    }
}

fn validate_period_index(
    diagnostics: &mut Vec<Diagnostic>,
    index: PeriodIndex,
    location: Option<ProjectLocation>,
) {
    if index.0 > 15 {
        push(
            diagnostics,
            "DOMAIN-PERIOD-RANGE",
            Severity::Error,
            format!("period index {} is outside 0..=15", index.0),
            location,
        );
    }
}

fn validate_instruments(
    diagnostics: &mut Vec<Diagnostic>,
    project: &Project,
    samples: &BTreeMap<SampleId, &DmcSample>,
) {
    for instrument in &project.instruments {
        let location = Some(ProjectLocation::Instrument {
            instrument: instrument.id,
        });
        match &instrument.parameters {
            InstrumentParameters::Pulse { instrument: pulse } => {
                if pulse.duty.0 > 3 {
                    push(
                        diagnostics,
                        "DOMAIN-INSTRUMENT-DUTY",
                        Severity::Error,
                        format!("pulse duty {} is outside 0..=3", pulse.duty.0),
                        location.clone(),
                    );
                }
                match &pulse.volume_mode {
                    crate::instrument::PulseVolumeMode::Constant { volume } => {
                        validate_volume(
                            diagnostics,
                            *volume,
                            "pulse constant volume",
                            location.clone(),
                        );
                    }
                    crate::instrument::PulseVolumeMode::HardwareEnvelope { settings } => {
                        validate_envelope(diagnostics, settings.period, location.clone());
                    }
                    crate::instrument::PulseVolumeMode::DriverSequence => {}
                }
                if let Some(sweep) = &pulse.sweep {
                    if sweep.period > 7 {
                        push(
                            diagnostics,
                            "DOMAIN-INSTRUMENT-SWEEP",
                            Severity::Error,
                            "sweep period is outside 0..=7",
                            location.clone(),
                        );
                    }
                    if sweep.shift > 7 {
                        push(
                            diagnostics,
                            "DOMAIN-INSTRUMENT-SWEEP",
                            Severity::Error,
                            "sweep shift is outside 0..=7",
                            location.clone(),
                        );
                    }
                }
                validate_length(diagnostics, &pulse.length, location.clone());
            }
            InstrumentParameters::Triangle {
                instrument: triangle,
            } => {
                if triangle.linear_counter > 127 {
                    push(
                        diagnostics,
                        "DOMAIN-INSTRUMENT-TRIANGLE",
                        Severity::Error,
                        "triangle linear counter is outside 0..=127",
                        location.clone(),
                    );
                }
                validate_length(diagnostics, &triangle.length, location.clone());
            }
            InstrumentParameters::Noise { instrument: noise } => {
                match &noise.volume_mode {
                    crate::instrument::NoiseVolumeMode::Constant { volume } => {
                        validate_volume(
                            diagnostics,
                            *volume,
                            "noise constant volume",
                            location.clone(),
                        );
                    }
                    crate::instrument::NoiseVolumeMode::HardwareEnvelope { settings } => {
                        validate_envelope(diagnostics, settings.period, location.clone());
                    }
                    crate::instrument::NoiseVolumeMode::DriverSequence => {}
                }
                validate_length(diagnostics, &noise.length, location.clone());
            }
            InstrumentParameters::Dmc { instrument: dmc } => {
                if !samples.contains_key(&dmc.sample) {
                    push(
                        diagnostics,
                        "DOMAIN-INSTRUMENT-SAMPLE-MISSING",
                        Severity::Error,
                        format!("DMC sample {} does not exist", dmc.sample.0),
                        location.clone(),
                    );
                }
                if let Some(output) = dmc.initial_output
                    && output > 127
                {
                    push(
                        diagnostics,
                        "DOMAIN-INSTRUMENT-DMC-OUTPUT",
                        Severity::Error,
                        "DMC initial output is outside 0..=127",
                        location.clone(),
                    );
                }
            }
        }
        validate_sequences(diagnostics, &instrument.sequences, location);
    }
}

fn validate_volume(
    diagnostics: &mut Vec<Diagnostic>,
    volume: u8,
    label: &str,
    location: Option<ProjectLocation>,
) {
    if volume > 15 {
        push(
            diagnostics,
            "DOMAIN-INSTRUMENT-VOLUME",
            Severity::Error,
            format!("{label} is outside 0..=15"),
            location,
        );
    }
}

fn validate_envelope(
    diagnostics: &mut Vec<Diagnostic>,
    period: u8,
    location: Option<ProjectLocation>,
) {
    if period > 15 {
        push(
            diagnostics,
            "DOMAIN-INSTRUMENT-ENVELOPE",
            Severity::Error,
            "envelope period is outside 0..=15",
            location,
        );
    }
}

fn validate_length(
    diagnostics: &mut Vec<Diagnostic>,
    length: &LengthPolicy,
    location: Option<ProjectLocation>,
) {
    if let Some(index) = length.index
        && index > 31
    {
        push(
            diagnostics,
            "DOMAIN-INSTRUMENT-LENGTH",
            Severity::Error,
            "length index is outside 0..=31",
            location,
        );
    }
}

fn validate_sequences(
    diagnostics: &mut Vec<Diagnostic>,
    sequences: &InstrumentSequences,
    location: Option<ProjectLocation>,
) {
    validate_macro(diagnostics, &sequences.volume, location.clone());
    validate_macro(diagnostics, &sequences.duty, location.clone());
    validate_macro(diagnostics, &sequences.arpeggio, location.clone());
    validate_macro(diagnostics, &sequences.pitch, location);
}

fn validate_macro<T>(
    diagnostics: &mut Vec<Diagnostic>,
    sequence: &Option<crate::instrument::MacroSequence<T>>,
    location: Option<ProjectLocation>,
) {
    let Some(sequence) = sequence else {
        return;
    };
    if sequence.speed_ticks == 0 {
        push(
            diagnostics,
            "DOMAIN-INSTRUMENT-SEQUENCE",
            Severity::Error,
            "macro sequence speed must be greater than zero",
            location.clone(),
        );
    }
    for (label, point) in [
        ("loop", sequence.loop_point),
        ("release", sequence.release_point),
    ] {
        if let Some(point) = point
            && point as usize >= sequence.steps.len()
        {
            push(
                diagnostics,
                "DOMAIN-INSTRUMENT-SEQUENCE",
                Severity::Error,
                format!("{label} point {point} is outside the macro sequence"),
                location.clone(),
            );
        }
    }
}

fn validate_samples(diagnostics: &mut Vec<Diagnostic>, project: &Project) {
    let mut folded_paths = BTreeSet::new();
    for sample in &project.samples {
        let location = Some(ProjectLocation::Sample { sample: sample.id });
        validate_sample(diagnostics, sample, &location, &mut folded_paths);
    }
}

/// Validate one DMC sample's metadata and reference fields.
///
/// Shared with preset-package validation so project and preset packages cannot
/// drift on DMC length, hash, region, rate, or placement legality.
pub(crate) fn validate_sample(
    diagnostics: &mut Vec<Diagnostic>,
    sample: &DmcSample,
    location: &Option<ProjectLocation>,
    folded_paths: &mut BTreeSet<String>,
) {
    check_sample_path(diagnostics, folded_paths, &sample.source.path, location);
    if sample.source.path.is_empty() {
        push(
            diagnostics,
            "DOMAIN-SAMPLE-PATH",
            Severity::Error,
            "sample source path must not be empty",
            location.clone(),
        );
    }
    if !is_sha256_hex(&sample.source.sha256) {
        push(
            diagnostics,
            "DOMAIN-SAMPLE-HASH",
            Severity::Error,
            "sample source SHA-256 must be 64 hexadecimal characters",
            location.clone(),
        );
    }
    if sample.variants.is_empty() {
        push(
            diagnostics,
            "DOMAIN-SAMPLE-VARIANT-MISSING",
            Severity::Error,
            "a DMC sample requires at least one converted variant",
            location.clone(),
        );
    }

    let mut regions = BTreeSet::new();
    for variant in &sample.variants {
        check_sample_path(diagnostics, folded_paths, &variant.converted.path, location);
        if !regions.insert(variant.conversion.region) {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-REGION-DUPLICATE",
                Severity::Error,
                "a DMC sample may have at most one variant per region",
                location.clone(),
            );
        }
        if !is_sha256_hex(&variant.converted.sha256) {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-HASH",
                Severity::Error,
                "converted sample SHA-256 must be 64 hexadecimal characters",
                location.clone(),
            );
        }
        if variant.converted.path.is_empty() {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-PATH",
                Severity::Error,
                "converted sample path must not be empty",
                location.clone(),
            );
        }
        let byte_len = variant.converted.byte_len;
        if !(1..=4081).contains(&byte_len) || (byte_len - 1) % 16 != 0 {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-LENGTH",
                Severity::Error,
                format!("converted DMC length {byte_len} is not a legal 16L+1 value in 1..=4081"),
                location.clone(),
            );
        }
        if variant.conversion.target_rate_index.0 > 15 {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-RATE",
                Severity::Error,
                "DMC rate index is outside 0..=15",
                location.clone(),
            );
        }
        if variant.conversion.initial_delta > 127 {
            push(
                diagnostics,
                "DOMAIN-SAMPLE-DELTA",
                Severity::Error,
                "DMC initial delta is outside 0..=127",
                location.clone(),
            );
        }
        for placement in &variant.placements {
            let address = placement.cpu_address;
            if !(0xC000..=0xFFC0).contains(&address) || (address - 0xC000) % 64 != 0 {
                push(
                    diagnostics,
                    "DOMAIN-SAMPLE-PLACEMENT",
                    Severity::Error,
                    format!(
                        "DMC CPU address ${address:04X} must be 64-byte aligned in $C000..=$FFC0"
                    ),
                    location.clone(),
                );
            }
        }
    }
}

fn validate_songs(
    diagnostics: &mut Vec<Diagnostic>,
    project: &Project,
    patterns: &BTreeMap<PatternId, &Pattern>,
) {
    for song in &project.songs {
        if song.sections.len() > MAX_SECTIONS_PER_SONG {
            push(
                diagnostics,
                "DOMAIN-PROJECT-LIMIT",
                Severity::Error,
                format!(
                    "song {} has {} sections; maximum is {MAX_SECTIONS_PER_SONG}",
                    song.id.0,
                    song.sections.len()
                ),
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
        if song.timing.ticks_per_row.is_empty() {
            push(
                diagnostics,
                "DOMAIN-TIMING-GROOVE-EMPTY",
                Severity::Error,
                "ticks_per_row must contain at least one groove entry",
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
        if song.timing.ticks_per_row.contains(&0) {
            push(
                diagnostics,
                "DOMAIN-TIMING-GROOVE-ZERO",
                Severity::Error,
                "ticks_per_row entries must be greater than zero",
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
        if song.timing.rows_per_beat == 0 {
            push(
                diagnostics,
                "DOMAIN-TIMING-ROWS-PER-BEAT",
                Severity::Error,
                "rows_per_beat must be greater than zero",
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
        if song.sections.is_empty() {
            push(
                diagnostics,
                "DOMAIN-SONG-SECTIONS-EMPTY",
                Severity::Warning,
                "song has no sections yet",
                Some(ProjectLocation::Song { song: song.id }),
            );
        }

        let mut total_orders = 0u32;
        for section in &song.sections {
            if section.orders.is_empty() {
                push(
                    diagnostics,
                    "DOMAIN-SECTION-ORDERS-EMPTY",
                    Severity::Warning,
                    "section has no order rows yet",
                    Some(ProjectLocation::Section {
                        song: song.id,
                        section: section.id,
                    }),
                );
            }
            for (order_index, order) in section.orders.iter().enumerate() {
                total_orders = total_orders.saturating_add(1);
                if order.row_count == 0 || order.row_count > MAX_PATTERN_ROWS {
                    push(
                        diagnostics,
                        "DOMAIN-ORDER-LENGTH",
                        Severity::Error,
                        format!(
                            "order row length {} is outside 1..={}",
                            order.row_count, MAX_PATTERN_ROWS
                        ),
                        Some(ProjectLocation::Section {
                            song: song.id,
                            section: section.id,
                        }),
                    );
                }
                for (channel_index, cell) in order.cells.iter().enumerate() {
                    let Some(pattern_id) = cell else {
                        continue;
                    };
                    let Some(channel) = Channel::from_index(channel_index) else {
                        continue;
                    };
                    let location = ProjectLocation::Cell {
                        song: song.id,
                        section: section.id,
                        order: order_index as u32,
                        channel,
                    };
                    match patterns.get(pattern_id) {
                        None => push(
                            diagnostics,
                            "DOMAIN-ORDER-PATTERN-MISSING",
                            Severity::Error,
                            format!("pattern {} does not exist", pattern_id.0),
                            Some(location),
                        ),
                        Some(pattern) if pattern.channel != channel => push(
                            diagnostics,
                            "DOMAIN-ORDER-PATTERN-CHANNEL",
                            Severity::Error,
                            format!(
                                "pattern {} is for {} but is placed on {}",
                                pattern_id.0, pattern.channel, channel
                            ),
                            Some(location),
                        ),
                        Some(pattern) if pattern.row_count > order.row_count => push(
                            diagnostics,
                            "DOMAIN-ORDER-PATTERN-TRUNCATED",
                            Severity::Warning,
                            format!(
                                "pattern {} is longer than the {}-row order cell and will be truncated",
                                pattern_id.0, order.row_count
                            ),
                            Some(location),
                        ),
                        Some(_) => {}
                    }
                }
            }
        }
        if total_orders > MAX_ORDERS_PER_SONG {
            push(
                diagnostics,
                "DOMAIN-SONG-ORDER-LIMIT",
                Severity::Error,
                format!("song has {total_orders} orders; maximum is {MAX_ORDERS_PER_SONG}"),
                Some(ProjectLocation::Song { song: song.id }),
            );
        }

        let mut loop_scopes = BTreeSet::new();
        for loop_point in &song.loops {
            let scope_key = match &loop_point.scope {
                crate::song::LoopScope::Song => (0, 0, 0),
                crate::song::LoopScope::Section { section } => (1, section.0, 0),
                crate::song::LoopScope::Order { section, order } => (2, section.0, *order),
            };
            if !loop_scopes.insert(scope_key) {
                push(
                    diagnostics,
                    "DOMAIN-LOOP-SCOPE-DUPLICATE",
                    Severity::Error,
                    "song contains more than one loop for the same scope",
                    Some(ProjectLocation::Song { song: song.id }),
                );
            }
            validate_loop_point(diagnostics, song, loop_point);
        }
    }
}

fn validate_loop_point(
    diagnostics: &mut Vec<Diagnostic>,
    song: &crate::song::Song,
    loop_point: &crate::song::LoopPoint,
) {
    let target = loop_point.target;
    let location = Some(ProjectLocation::Song { song: song.id });
    let Some(section) = song
        .sections
        .iter()
        .find(|section| section.id == target.section)
    else {
        push(
            diagnostics,
            "DOMAIN-LOOP-SECTION-MISSING",
            Severity::Error,
            format!("loop target section {} does not exist", target.section.0),
            location.clone(),
        );
        return;
    };
    let Some(order) = section.orders.get(target.order as usize) else {
        push(
            diagnostics,
            "DOMAIN-LOOP-ORDER-MISSING",
            Severity::Error,
            format!("loop target order {} does not exist", target.order),
            location.clone(),
        );
        return;
    };
    if target.row.0 >= order.row_count {
        push(
            diagnostics,
            "DOMAIN-LOOP-ROW-MISSING",
            Severity::Error,
            format!(
                "loop target row {} is outside the {}-row order",
                target.row.0, order.row_count
            ),
            location.clone(),
        );
    }
    match &loop_point.scope {
        crate::song::LoopScope::Song => {}
        crate::song::LoopScope::Section { section: scope } if *scope != target.section => {
            push(
                diagnostics,
                "DOMAIN-LOOP-SCOPE",
                Severity::Error,
                "section loop target must be inside the declared section",
                location,
            );
        }
        crate::song::LoopScope::Order {
            section: scope_section,
            order: scope_order,
        } if *scope_section != target.section || *scope_order != target.order => {
            push(
                diagnostics,
                "DOMAIN-LOOP-SCOPE",
                Severity::Error,
                "order loop target must be inside the declared order",
                location,
            );
        }
        _ => {}
    }
}

fn validate_suppressions(diagnostics: &mut Vec<Diagnostic>, project: &Project) {
    for suppression in &project.validation.suppressions {
        validate_suppression(diagnostics, suppression);
    }
}

fn validate_suppression(diagnostics: &mut Vec<Diagnostic>, suppression: &WarningSuppression) {
    if suppression.reason.trim().is_empty() {
        push(
            diagnostics,
            "DOMAIN-SUPPRESSION-REASON",
            Severity::Error,
            "warning suppressions require a nonempty reason",
            None,
        );
    }
}

fn check_sample_path(
    diagnostics: &mut Vec<Diagnostic>,
    folded_paths: &mut BTreeSet<String>,
    path: &str,
    location: &Option<ProjectLocation>,
) {
    if path.is_empty() {
        return;
    }
    if !folded_paths.insert(path.to_ascii_lowercase()) {
        push(
            diagnostics,
            "DOMAIN-SAMPLE-PATH-COLLISION",
            Severity::Error,
            format!("asset path `{path}` collides with another asset path by case"),
            location.clone(),
        );
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn push(
    diagnostics: &mut Vec<Diagnostic>,
    rule_id: &str,
    severity: Severity,
    message: impl Into<String>,
    location: Option<ProjectLocation>,
) {
    diagnostics.push(Diagnostic {
        rule_id: RuleId::new(rule_id),
        severity,
        layer: RuleLayer::Integrity,
        stage: AnalysisStage::SchemaReference,
        message: message.into(),
        location,
    });
}
