//! Transactional headless domain session.
//!
//! The session is the canonical edit boundary. It owns the mutable project, a
//! bounded snapshot history, and an injected driver provider. Structural
//! integrity errors always reject a transaction; Strict Target additionally
//! rejects error-severity static-hardware and driver-capability violations.
//! Composer mode commits structurally valid data and reports hardware/driver
//! diagnostics.
//!
//! History uses before-state snapshots with a bounded entry count. Sample bytes
//! live outside the project document, so undo does not duplicate them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::command::{ChangeSet, DomainCommand, EntityRef, InstrumentChange};
use crate::driver::{DriverProvider, validate_against_driver};
use crate::effect::EffectRegistry;
use crate::hardware_validation::validate_static_hardware;
use crate::ids::{InstrumentId, PatternId, RowIndex, SampleId, SectionId, SongId};
use crate::pattern::{Pattern, PatternRow};
use crate::preset::{PresetError, PresetPackage, import_preset_into};
use crate::project::{CompositionMode, DriverRef, Project};
use crate::song::{Section, Song, SongTiming};
use crate::validation::{
    AnalysisStage, Diagnostic, MAX_PATTERN_ROWS, ProjectLocation, RuleId, RuleLayer, Severity,
    ValidationReport, validate_integrity,
};

const DEFAULT_HISTORY_LIMIT: usize = 256;

/// Provisional default row count for newly created patterns/order rows.
const DEFAULT_ROW_COUNT: u32 = 64;

/// Failure to apply a domain transaction.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DomainError {
    /// Structural/document integrity failed in either mode.
    #[error("project integrity validation failed")]
    Integrity {
        /// Full validation report.
        report: ValidationReport,
    },
    /// Strict Target rejected a static-hardware or driver-capability violation.
    #[error("strict target validation failed")]
    StrictTarget {
        /// Full validation report.
        report: ValidationReport,
    },
    /// Strict Target could not resolve the selected driver.
    #[error("driver `{id}` version `{version}` is unavailable")]
    DriverUnavailable {
        /// Driver identifier.
        id: String,
        /// Driver version.
        version: String,
    },
    /// The command itself is malformed or targets a nonexistent entity.
    #[error("invalid domain command: {message}")]
    InvalidCommand {
        /// Command-specific explanation.
        message: String,
    },
    /// Preset import failed.
    #[error(transparent)]
    Preset(#[from] PresetError),
}

/// Failure to move through history.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HistoryError {
    /// No undo entry exists.
    #[error("nothing to undo")]
    NothingToUndo,
    /// No redo entry exists.
    #[error("nothing to redo")]
    NothingToRedo,
    /// The restored state failed validation.
    #[error(transparent)]
    Validation(#[from] DomainError),
}

/// Headless transactional project contract consumed by GUI and tests.
///
/// This core trait intentionally stays small. Optional capabilities such as
/// history-state queries and preset import are exposed through separate
/// extension traits, which remain provisional until the scoped contract review.
pub trait ProjectSession {
    /// Current committed project.
    fn project(&self) -> &Project;

    /// Current committed revision.
    fn revision(&self) -> u64;

    /// Apply one atomic command.
    fn apply(&mut self, command: DomainCommand) -> Result<ChangeSet, DomainError>;

    /// Undo one committed transaction.
    fn undo(&mut self) -> Result<ChangeSet, HistoryError>;

    /// Redo one undone transaction.
    fn redo(&mut self) -> Result<ChangeSet, HistoryError>;
}

/// Optional history-state queries for a [`ProjectSession`] implementation.
///
/// This extension trait is provisional. GUI and test consumers that need these
/// queries can bound on it without requiring them from every `ProjectSession`
/// implementation.
pub trait ProjectSessionHistory: ProjectSession {
    /// Whether an undo entry exists.
    fn can_undo(&self) -> bool;
    /// Whether a redo entry exists.
    fn can_redo(&self) -> bool;
}

/// Optional preset-import capability for a [`ProjectSession`] implementation.
///
/// This extension trait is provisional and intentionally separate from the core
/// session contract.
pub trait PresetImportSession: ProjectSession {
    /// Import an instrument preset as one atomic transaction.
    fn import_preset(
        &mut self,
        preset: PresetPackage,
        unresolved_samples: &BTreeMap<SampleId, SampleId>,
    ) -> Result<(ChangeSet, crate::preset::PresetImportResult), DomainError>;
}

/// Real headless session implementation.
pub struct DomainSession {
    project: Arc<Project>,
    drivers: Box<dyn DriverProvider>,
    effect_registry: EffectRegistry,
    undo: Vec<Arc<Project>>,
    redo: Vec<Arc<Project>>,
    history_limit: usize,
}

impl DomainSession {
    /// Create a session with the default bounded history and provisional
    /// built-in effect registry.
    pub fn new(
        project: Project,
        drivers: impl DriverProvider + 'static,
    ) -> Result<Self, DomainError> {
        Self::with_effect_registry_and_history_limit(
            project,
            drivers,
            EffectRegistry::with_provisional_builtins(),
            DEFAULT_HISTORY_LIMIT,
        )
    }

    /// Create a session with an explicit history entry limit and the
    /// provisional built-in effect registry.
    pub fn with_history_limit(
        project: Project,
        drivers: impl DriverProvider + 'static,
        history_limit: usize,
    ) -> Result<Self, DomainError> {
        Self::with_effect_registry_and_history_limit(
            project,
            drivers,
            EffectRegistry::with_provisional_builtins(),
            history_limit,
        )
    }

    /// Create a session with an explicit effect registry.
    pub fn with_effect_registry(
        project: Project,
        drivers: impl DriverProvider + 'static,
        effect_registry: EffectRegistry,
    ) -> Result<Self, DomainError> {
        Self::with_effect_registry_and_history_limit(
            project,
            drivers,
            effect_registry,
            DEFAULT_HISTORY_LIMIT,
        )
    }

    /// Create a session with explicit effect registry and history limit.
    pub fn with_effect_registry_and_history_limit(
        project: Project,
        drivers: impl DriverProvider + 'static,
        effect_registry: EffectRegistry,
        history_limit: usize,
    ) -> Result<Self, DomainError> {
        if history_limit == 0 {
            return Err(DomainError::InvalidCommand {
                message: "history limit must be greater than zero".to_owned(),
            });
        }
        let drivers: Box<dyn DriverProvider> = Box::new(drivers);
        validate_initial_state(&project, drivers.as_ref(), &effect_registry)?;
        Ok(Self {
            project: Arc::new(project),
            drivers,
            effect_registry,
            undo: Vec::new(),
            redo: Vec::new(),
            history_limit,
        })
    }

    /// Cheap immutable project snapshot for background validation/workers.
    ///
    /// Committed edits replace the session's `Arc` with a new project, so a
    /// retained snapshot is immutable and does not require cloning the project
    /// document on the control/GUI thread.
    pub fn project_arc(&self) -> Arc<Project> {
        Arc::clone(&self.project)
    }

    /// Number of undo entries currently held.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Number of redo entries currently held.
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Whether an undo entry exists.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether a redo entry exists.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn push_undo(&mut self, project: Arc<Project>) {
        self.undo.push(project);
        while self.undo.len() > self.history_limit {
            self.undo.remove(0);
        }
    }

    fn push_redo(&mut self, project: Arc<Project>) {
        self.redo.push(project);
        while self.redo.len() > self.history_limit {
            self.redo.remove(0);
        }
    }

    /// Import an instrument preset as one atomic transaction.
    ///
    /// Embedded samples receive new project-local IDs. Unresolved samples must
    /// be mapped through `unresolved_samples` to existing project samples.
    pub fn import_preset(
        &mut self,
        preset: PresetPackage,
        unresolved_samples: &BTreeMap<SampleId, SampleId>,
    ) -> Result<(ChangeSet, crate::preset::PresetImportResult), DomainError> {
        let before = Arc::clone(&self.project);
        let mut candidate = (*before).clone();
        let result = import_preset_into(&mut candidate, preset, unresolved_samples)?;
        let change = self.commit(before, candidate)?;
        Ok((change, result))
    }

    fn commit(
        &mut self,
        before: Arc<Project>,
        mut candidate: Project,
    ) -> Result<ChangeSet, DomainError> {
        if documents_equal(before.as_ref(), &candidate) {
            let report = self.validate_candidate(&before)?;
            return Ok(ChangeSet {
                before_revision: before.metadata.revision,
                after_revision: before.metadata.revision,
                changed: Vec::new(),
                diagnostics: report.diagnostics,
            });
        }

        candidate.metadata.revision = before.metadata.revision.saturating_add(1);
        let report = self.validate_candidate(&candidate)?;
        let changed = changed_entities(before.as_ref(), &candidate);
        let before_revision = before.metadata.revision;
        self.project = Arc::new(candidate);
        self.redo.clear();
        self.push_undo(before);
        Ok(ChangeSet {
            before_revision,
            after_revision: self.revision(),
            changed,
            diagnostics: report.diagnostics,
        })
    }

    fn validate_candidate(&self, candidate: &Project) -> Result<ValidationReport, DomainError> {
        validate_in_mode(candidate, self.drivers.as_ref(), &self.effect_registry)
    }

    fn restore(&mut self, snapshot: Arc<Project>) -> Result<ChangeSet, HistoryError> {
        let before = Arc::clone(&self.project);
        let before_revision = before.metadata.revision;
        let mut restored = (*snapshot).clone();
        restored.metadata.revision = before_revision.saturating_add(1);
        let report = match self.validate_candidate(&restored) {
            Ok(report) => report,
            Err(error) => {
                self.undo.push(snapshot);
                return Err(HistoryError::Validation(error));
            }
        };
        let changed = changed_entities(before.as_ref(), &restored);
        self.project = Arc::new(restored);
        Ok(ChangeSet {
            before_revision,
            after_revision: self.project.metadata.revision,
            changed,
            diagnostics: report.diagnostics,
        })
    }
}

impl ProjectSession for DomainSession {
    fn project(&self) -> &Project {
        self.project.as_ref()
    }

    fn revision(&self) -> u64 {
        self.project.metadata.revision
    }

    fn apply(&mut self, command: DomainCommand) -> Result<ChangeSet, DomainError> {
        let before = Arc::clone(&self.project);
        let mut candidate = (*before).clone();
        apply_command(&mut candidate, &command)?;
        self.commit(before, candidate)
    }

    fn undo(&mut self) -> Result<ChangeSet, HistoryError> {
        let Some(snapshot) = self.undo.pop() else {
            return Err(HistoryError::NothingToUndo);
        };
        let before = Arc::clone(&self.project);
        match self.restore(snapshot) {
            Ok(changeset) => {
                self.push_redo(before);
                Ok(changeset)
            }
            Err(error) => Err(error),
        }
    }

    fn redo(&mut self) -> Result<ChangeSet, HistoryError> {
        let Some(snapshot) = self.redo.pop() else {
            return Err(HistoryError::NothingToRedo);
        };
        let before = Arc::clone(&self.project);
        let mut restored = (*snapshot).clone();
        restored.metadata.revision = before.metadata.revision.saturating_add(1);
        let report = match self.validate_candidate(&restored) {
            Ok(report) => report,
            Err(error) => {
                self.redo.push(snapshot);
                return Err(HistoryError::Validation(error));
            }
        };
        let changed = changed_entities(before.as_ref(), &restored);
        let before_revision = before.metadata.revision;
        self.project = Arc::new(restored);
        self.push_undo(before);
        Ok(ChangeSet {
            before_revision,
            after_revision: self.revision(),
            changed,
            diagnostics: report.diagnostics,
        })
    }
}

impl ProjectSessionHistory for DomainSession {
    fn can_undo(&self) -> bool {
        DomainSession::can_undo(self)
    }

    fn can_redo(&self) -> bool {
        DomainSession::can_redo(self)
    }
}

impl PresetImportSession for DomainSession {
    fn import_preset(
        &mut self,
        preset: PresetPackage,
        unresolved_samples: &BTreeMap<SampleId, SampleId>,
    ) -> Result<(ChangeSet, crate::preset::PresetImportResult), DomainError> {
        DomainSession::import_preset(self, preset, unresolved_samples)
    }
}

fn validate_initial_state(
    project: &Project,
    drivers: &dyn DriverProvider,
    effect_registry: &EffectRegistry,
) -> Result<(), DomainError> {
    validate_in_mode(project, drivers, effect_registry).map(|_| ())
}

fn validate_in_mode(
    project: &Project,
    drivers: &dyn DriverProvider,
    effect_registry: &EffectRegistry,
) -> Result<ValidationReport, DomainError> {
    let mut report = validate_integrity(project);
    let effects = effect_registry.validate(project);
    report.diagnostics.extend(effects.diagnostics);
    if !report.is_valid() {
        return Err(DomainError::Integrity { report });
    }

    let hardware = validate_static_hardware(project);
    let hardware_has_errors = !hardware.is_valid();
    report.diagnostics.extend(hardware.diagnostics);

    match drivers.resolve(&project.export.driver) {
        Ok(profile) => {
            let driver_report = validate_against_driver(project, &profile);
            let driver_has_errors = !driver_report.is_valid();
            report.diagnostics.extend(driver_report.diagnostics);
            if project.validation.mode == CompositionMode::StrictTarget
                && (hardware_has_errors || driver_has_errors)
            {
                return Err(DomainError::StrictTarget { report });
            }
        }
        Err(_) if project.validation.mode == CompositionMode::StrictTarget => {
            return Err(driver_unavailable(&project.export.driver));
        }
        Err(_) => {
            report
                .diagnostics
                .push(driver_unavailable_diagnostic(&project.export.driver));
        }
    }

    Ok(report)
}

fn driver_unavailable(driver: &DriverRef) -> DomainError {
    DomainError::DriverUnavailable {
        id: driver.id.clone(),
        version: driver.version.clone(),
    }
}

fn driver_unavailable_diagnostic(driver: &DriverRef) -> Diagnostic {
    Diagnostic {
        rule_id: RuleId::new("DRV-DRIVER-UNAVAILABLE"),
        severity: Severity::Warning,
        layer: RuleLayer::Driver,
        stage: AnalysisStage::DriverCapability,
        message: format!(
            "driver `{}` version `{}` is not registered; target validation was skipped",
            driver.id, driver.version
        ),
        location: Some(ProjectLocation::Export),
    }
}

fn apply_command(project: &mut Project, command: &DomainCommand) -> Result<(), DomainError> {
    match command {
        DomainCommand::Batch { commands, .. } => {
            if commands.is_empty() {
                return Err(invalid("a batch must contain at least one command"));
            }
            for command in commands {
                apply_command(project, command)?;
            }
        }
        DomainCommand::SetNote { pattern, row, note } => {
            let pattern = pattern_mut(project, *pattern)?;
            {
                let row = row_mut(pattern, *row)?;
                row.note = note.clone();
            }
            cleanup_row(pattern, *row);
        }
        DomainCommand::SetInstrument {
            pattern,
            row,
            instrument,
        } => {
            let pattern = pattern_mut(project, *pattern)?;
            {
                let row = row_mut(pattern, *row)?;
                row.instrument = *instrument;
            }
            cleanup_row(pattern, *row);
        }
        DomainCommand::SetVolume {
            pattern,
            row,
            volume,
        } => {
            let pattern = pattern_mut(project, *pattern)?;
            {
                let row = row_mut(pattern, *row)?;
                row.volume = volume.clone();
            }
            cleanup_row(pattern, *row);
        }
        DomainCommand::SetEffect {
            pattern,
            row,
            column,
            effect,
        } => {
            let pattern = pattern_mut(project, *pattern)?;
            {
                let row = row_mut(pattern, *row)?;
                match effect {
                    Some(event) => {
                        if event.column != *column {
                            return Err(invalid(format!(
                                "effect column {} does not match command column {column}",
                                event.column
                            )));
                        }
                        match row
                            .effects
                            .binary_search_by_key(column, |stored| stored.column)
                        {
                            Ok(index) => row.effects[index] = event.clone(),
                            Err(index) => row.effects.insert(index, event.clone()),
                        }
                    }
                    None => {
                        if let Ok(index) = row
                            .effects
                            .binary_search_by_key(column, |stored| stored.column)
                        {
                            row.effects.remove(index);
                        }
                    }
                }
            }
            cleanup_row(pattern, *row);
        }
        DomainCommand::ResizePattern { pattern, rows } => {
            if *rows == 0 || *rows > MAX_PATTERN_ROWS {
                return Err(invalid(format!(
                    "pattern length {rows} is outside 1..={MAX_PATTERN_ROWS}"
                )));
            }
            let pattern = pattern_mut(project, *pattern)?;
            pattern.row_count = *rows;
            pattern.rows.retain(|row| row.row.0 < *rows);
        }
        DomainCommand::CreatePattern {
            name,
            channel,
            rows,
        } => {
            if *rows == 0 || *rows > MAX_PATTERN_ROWS {
                return Err(invalid(format!(
                    "pattern length {rows} is outside 1..={MAX_PATTERN_ROWS}"
                )));
            }
            let id = PatternId(allocate_id(project)?);
            project.patterns.push(Pattern {
                id,
                name: name.clone(),
                channel: *channel,
                row_count: *rows,
                rows: Vec::new(),
            });
        }
        DomainCommand::DeletePattern { pattern } => {
            let referenced = project.songs.iter().any(|song| {
                song.sections.iter().any(|section| {
                    section
                        .orders
                        .iter()
                        .any(|order| order.cells.contains(&Some(*pattern)))
                })
            });
            if referenced {
                return Err(invalid(format!(
                    "pattern {} is still referenced by an order cell",
                    pattern.0
                )));
            }
            let index = project
                .patterns
                .iter()
                .position(|stored| stored.id == *pattern)
                .ok_or_else(|| invalid(format!("pattern {} does not exist", pattern.0)))?;
            project.patterns.remove(index);
        }
        DomainCommand::DuplicatePattern { source } => {
            let source = project
                .patterns
                .iter()
                .find(|pattern| pattern.id == *source)
                .cloned()
                .ok_or_else(|| invalid(format!("pattern {} does not exist", source.0)))?;
            let id = PatternId(allocate_id(project)?);
            let mut duplicate = source;
            duplicate.id = id;
            duplicate.name = format!("{} copy", duplicate.name);
            project.patterns.push(duplicate);
        }
        DomainCommand::SetPatternName { pattern, name } => {
            pattern_mut(project, *pattern)?.name = name.clone();
        }
        DomainCommand::CreateSong { name } => {
            let song_id = SongId(allocate_id(project)?);
            let section_id = SectionId(allocate_id(project)?);
            project.songs.push(Song {
                id: song_id,
                name: name.clone(),
                timing: SongTiming {
                    ticks_per_row: vec![6],
                    rows_per_beat: 4,
                    refresh: crate::song::RefreshProfile::Standard,
                },
                sections: vec![Section {
                    id: section_id,
                    name: "Main".to_owned(),
                    color: None,
                    orders: vec![crate::song::OrderRow {
                        row_count: DEFAULT_ROW_COUNT,
                        cells: [None; 5],
                    }],
                }],
                loops: Vec::new(),
                extensions: BTreeMap::new(),
            });
        }
        DomainCommand::DeleteSong { song } => {
            let index = project
                .songs
                .iter()
                .position(|stored| stored.id == *song)
                .ok_or_else(|| invalid(format!("song {} does not exist", song.0)))?;
            project.songs.remove(index);
        }
        DomainCommand::SetSongName { song, name } => {
            song_mut(project, *song)?.name = name.clone();
        }
        DomainCommand::CreateSection { song, name } => {
            let section_id = SectionId(allocate_id(project)?);
            song_mut(project, *song)?.sections.push(Section {
                id: section_id,
                name: name.clone(),
                color: None,
                orders: vec![crate::song::OrderRow {
                    row_count: DEFAULT_ROW_COUNT,
                    cells: [None; 5],
                }],
            });
        }
        DomainCommand::DeleteSection { song, section } => {
            let stored = song_mut(project, *song)?;
            if stored
                .loops
                .iter()
                .any(|loop_point| loop_references_section(loop_point, *section))
            {
                return Err(invalid(format!(
                    "section {} is still referenced by a loop",
                    section.0
                )));
            }
            let index = stored
                .sections
                .iter()
                .position(|candidate| candidate.id == *section)
                .ok_or_else(|| {
                    invalid(format!(
                        "section {} does not exist in song {}",
                        section.0, song.0
                    ))
                })?;
            stored.sections.remove(index);
        }
        DomainCommand::SetSectionName {
            song,
            section,
            name,
        } => {
            section_mut(project, *song, *section)?.name = name.clone();
        }
        DomainCommand::CreateOrderRow {
            song,
            section,
            row_count,
        } => {
            if *row_count == 0 || *row_count > MAX_PATTERN_ROWS {
                return Err(invalid(format!(
                    "order row length {row_count} is outside 1..={MAX_PATTERN_ROWS}"
                )));
            }
            section_mut(project, *song, *section)?
                .orders
                .push(crate::song::OrderRow {
                    row_count: *row_count,
                    cells: [None; 5],
                });
        }
        DomainCommand::DeleteOrderRow {
            song,
            section,
            order,
        } => {
            let stored = song_mut(project, *song)?;
            if stored
                .loops
                .iter()
                .any(|loop_point| loop_references_order(loop_point, *section, *order))
            {
                return Err(invalid(format!(
                    "order row {order} is still referenced by a loop"
                )));
            }
            let section = stored
                .sections
                .iter_mut()
                .find(|candidate| candidate.id == *section)
                .ok_or_else(|| {
                    invalid(format!(
                        "section {} does not exist in song {}",
                        section.0, song.0
                    ))
                })?;
            if *order as usize >= section.orders.len() {
                return Err(invalid(format!("order row {order} does not exist")));
            }
            section.orders.remove(*order as usize);
        }
        DomainCommand::ImportSample { sample } => {
            let id = SampleId(allocate_id(project)?);
            let mut imported = sample.clone();
            imported.id = id;
            project.samples.push(imported);
        }
        DomainCommand::DeleteSample { sample } => {
            let referenced = project.instruments.iter().any(|instrument| {
                matches!(
                    &instrument.parameters,
                    crate::instrument::InstrumentParameters::Dmc {
                        instrument: crate::instrument::DmcInstrument { sample: used, .. }
                    } if used == sample
                )
            });
            if referenced {
                return Err(invalid(format!(
                    "sample {} is still referenced by a DMC instrument",
                    sample.0
                )));
            }
            let index = project
                .samples
                .iter()
                .position(|stored| stored.id == *sample)
                .ok_or_else(|| invalid(format!("sample {} does not exist", sample.0)))?;
            project.samples.remove(index);
        }
        DomainCommand::SetOrderPattern {
            song,
            section,
            order,
            channel,
            pattern,
        } => {
            let section = section_mut(project, *song, *section)?;
            let order = section
                .orders
                .get_mut(*order as usize)
                .ok_or_else(|| invalid(format!("order row {order} does not exist")))?;
            order.cells[channel.index()] = *pattern;
        }
        DomainCommand::SetOrderRowCount {
            song,
            section,
            order,
            row_count,
        } => {
            if *row_count == 0 || *row_count > MAX_PATTERN_ROWS {
                return Err(invalid(format!(
                    "order row length {row_count} is outside 1..={MAX_PATTERN_ROWS}"
                )));
            }
            let section = section_mut(project, *song, *section)?;
            let order = section
                .orders
                .get_mut(*order as usize)
                .ok_or_else(|| invalid(format!("order row {order} does not exist")))?;
            order.row_count = *row_count;
        }
        DomainCommand::SetSongTiming { song, timing } => {
            song_mut(project, *song)?.timing = timing.clone();
        }
        DomainCommand::SetSongLoops { song, loops } => {
            song_mut(project, *song)?.loops = loops.clone();
        }
        DomainCommand::UpdateInstrument { instrument, change } => {
            let instrument = instrument_mut(project, *instrument)?;
            match change {
                InstrumentChange::Name(name) => instrument.name = name.clone(),
                InstrumentChange::Tags(tags) => instrument.tags = tags.clone(),
                InstrumentChange::PresetMetadata(metadata) => {
                    instrument.preset_metadata = metadata.clone();
                }
                InstrumentChange::Parameters(parameters) => {
                    instrument.parameters = parameters.clone();
                }
                InstrumentChange::Sequences(sequences) => {
                    instrument.sequences = sequences.clone();
                }
            }
        }
        DomainCommand::SetCompositionMode { mode } => {
            project.validation.mode = *mode;
        }
        DomainCommand::SetDriver { driver } => {
            project.export.driver = driver.clone();
        }
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> DomainError {
    DomainError::InvalidCommand {
        message: message.into(),
    }
}

fn allocate_id(project: &mut Project) -> Result<u32, DomainError> {
    let id = project.next_id;
    project.next_id = id
        .checked_add(1)
        .ok_or_else(|| invalid("project-local ID space is exhausted"))?;
    Ok(id)
}

fn loop_references_section(loop_point: &crate::song::LoopPoint, section: SectionId) -> bool {
    if loop_point.target.section == section {
        return true;
    }
    match &loop_point.scope {
        crate::song::LoopScope::Section { section: scope }
        | crate::song::LoopScope::Order { section: scope, .. } => *scope == section,
        crate::song::LoopScope::Song => false,
    }
}

fn loop_references_order(
    loop_point: &crate::song::LoopPoint,
    section: SectionId,
    order: u32,
) -> bool {
    if loop_point.target.section == section && loop_point.target.order >= order {
        return true;
    }
    matches!(
        &loop_point.scope,
        crate::song::LoopScope::Order {
            section: scope_section,
            order: scope_order,
        } if *scope_section == section && *scope_order >= order
    )
}

fn pattern_mut(project: &mut Project, id: PatternId) -> Result<&mut Pattern, DomainError> {
    project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .ok_or_else(|| invalid(format!("pattern {} does not exist", id.0)))
}

fn song_mut(project: &mut Project, id: SongId) -> Result<&mut Song, DomainError> {
    project
        .songs
        .iter_mut()
        .find(|song| song.id == id)
        .ok_or_else(|| invalid(format!("song {} does not exist", id.0)))
}

fn section_mut(
    project: &mut Project,
    song_id: SongId,
    section_id: SectionId,
) -> Result<&mut Section, DomainError> {
    let song = song_mut(project, song_id)?;
    song.sections
        .iter_mut()
        .find(|section| section.id == section_id)
        .ok_or_else(|| {
            invalid(format!(
                "section {} does not exist in song {}",
                section_id.0, song_id.0
            ))
        })
}

fn instrument_mut(
    project: &mut Project,
    id: InstrumentId,
) -> Result<&mut crate::instrument::Instrument, DomainError> {
    project
        .instruments
        .iter_mut()
        .find(|instrument| instrument.id == id)
        .ok_or_else(|| invalid(format!("instrument {} does not exist", id.0)))
}

fn row_mut(pattern: &mut Pattern, row: RowIndex) -> Result<&mut PatternRow, DomainError> {
    if row.0 >= pattern.row_count {
        return Err(invalid(format!(
            "row {} is outside pattern length {}",
            row.0, pattern.row_count
        )));
    }
    let index = pattern
        .rows
        .partition_point(|existing| existing.row.0 < row.0);
    if index < pattern.rows.len() && pattern.rows[index].row == row {
        return Ok(&mut pattern.rows[index]);
    }
    pattern.rows.insert(index, PatternRow::empty(row));
    Ok(&mut pattern.rows[index])
}

fn cleanup_row(pattern: &mut Pattern, row: RowIndex) {
    if let Some(index) = pattern.rows.iter().position(|stored| stored.row == row) {
        let stored = &pattern.rows[index];
        if stored.note.is_none()
            && stored.instrument.is_none()
            && stored.volume.is_none()
            && stored.effects.is_empty()
        {
            pattern.rows.remove(index);
        }
    }
}

fn documents_equal(left: &Project, right: &Project) -> bool {
    left.id == right.id
        && metadata_equal(&left.metadata, &right.metadata)
        && left.hardware == right.hardware
        && left.songs == right.songs
        && left.patterns == right.patterns
        && left.instruments == right.instruments
        && left.samples == right.samples
        && left.export == right.export
        && left.validation == right.validation
        && left.extensions == right.extensions
        && left.next_id == right.next_id
}

fn metadata_equal(
    left: &crate::project::ProjectMetadata,
    right: &crate::project::ProjectMetadata,
) -> bool {
    left.title == right.title
        && left.author == right.author
        && left.copyright == right.copyright
        && left.comments == right.comments
        && left.created_with == right.created_with
}

fn changed_entities(before: &Project, after: &Project) -> Vec<EntityRef> {
    let mut changed = BTreeSet::new();

    if before.id != after.id
        || !metadata_equal(&before.metadata, &after.metadata)
        || before.hardware != after.hardware
        || before.extensions != after.extensions
        || before.next_id != after.next_id
    {
        changed.insert(EntityRef::Project);
    }
    if before.export != after.export {
        changed.insert(EntityRef::Export);
    }
    if before.validation != after.validation {
        changed.insert(EntityRef::Validation);
    }

    let before_songs: BTreeMap<_, _> = before.songs.iter().map(|song| (song.id, song)).collect();
    let after_songs: BTreeMap<_, _> = after.songs.iter().map(|song| (song.id, song)).collect();
    for id in before_songs
        .keys()
        .chain(after_songs.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        match (before_songs.get(&id), after_songs.get(&id)) {
            (Some(old), Some(new)) => {
                if old.name != new.name
                    || old.timing != new.timing
                    || old.loops != new.loops
                    || old.extensions != new.extensions
                {
                    changed.insert(EntityRef::Song(id));
                }
                let old_sections: BTreeMap<_, _> = old
                    .sections
                    .iter()
                    .map(|section| (section.id, section))
                    .collect();
                let new_sections: BTreeMap<_, _> = new
                    .sections
                    .iter()
                    .map(|section| (section.id, section))
                    .collect();
                for section_id in old_sections
                    .keys()
                    .chain(new_sections.keys())
                    .copied()
                    .collect::<BTreeSet<_>>()
                {
                    if old_sections.get(&section_id) != new_sections.get(&section_id) {
                        changed.insert(EntityRef::Section {
                            song: id,
                            section: section_id,
                        });
                    }
                }
            }
            _ => {
                changed.insert(EntityRef::Song(id));
            }
        }
    }

    changed.extend(changed_patterns(&before.patterns, &after.patterns));
    changed.extend(changed_instruments(&before.instruments, &after.instruments));
    changed.extend(changed_samples(&before.samples, &after.samples));

    changed.into_iter().collect()
}

fn changed_patterns(before: &[Pattern], after: &[Pattern]) -> Vec<EntityRef> {
    let old: BTreeMap<_, _> = before.iter().map(|entity| (entity.id, entity)).collect();
    let new: BTreeMap<_, _> = after.iter().map(|entity| (entity.id, entity)).collect();
    old.keys()
        .chain(new.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|id| old.get(id) != new.get(id))
        .map(EntityRef::Pattern)
        .collect()
}

fn changed_instruments(
    before: &[crate::instrument::Instrument],
    after: &[crate::instrument::Instrument],
) -> Vec<EntityRef> {
    let old: BTreeMap<_, _> = before.iter().map(|entity| (entity.id, entity)).collect();
    let new: BTreeMap<_, _> = after.iter().map(|entity| (entity.id, entity)).collect();
    old.keys()
        .chain(new.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|id| old.get(id) != new.get(id))
        .map(EntityRef::Instrument)
        .collect()
}

fn changed_samples(
    before: &[crate::sample::DmcSample],
    after: &[crate::sample::DmcSample],
) -> Vec<EntityRef> {
    let old: BTreeMap<_, _> = before.iter().map(|entity| (entity.id, entity)).collect();
    let new: BTreeMap<_, _> = after.iter().map(|entity| (entity.id, entity)).collect();
    old.keys()
        .chain(new.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|id| old.get(id) != new.get(id))
        .map(EntityRef::Sample)
        .collect()
}
