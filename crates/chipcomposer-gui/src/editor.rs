//! Headless Beta editor state: native package persistence and domain transactions.
//!
//! This module owns no GUI state. It constructs a candidate concrete store and
//! `DomainSession` on open, swaps them into active state only after both succeed,
//! applies supported `DomainCommand` transactions, and saves through the same
//! concrete store that holds the active package assets. It does not compile,
//! render, or touch the audio engine.
//!
//! The `EditorState::open_path`/`save_path` methods remain synchronous
//! convenience APIs for tests and external callers. The GUI uses the bounded
//! background jobs in `crate::project_io` and `crate::autosave` for package
//! reads, writes, and autosave so the UI thread does not perform file I/O.
//! `docs/16-api-contracts.md` background-persistence contract remains a
//! proposed/unfrozen surface; no new persistence format was added.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nes_domain::{
    ChangeSet, Diagnostic, DomainCommand, DomainError, DomainSession, DriverLimits, DriverProfile,
    DriverProvider, DriverRef, DriverResolutionError, EffectRegistry, FileProjectStore,
    HistoryError, LoadSource, LoadedProject, MigrationReport, Project, ProjectLoadError,
    ProjectSaveError, ProjectSession, ProjectStore, SaveReceipt, SaveTarget, StaticDriverProvider,
};
use nes_hardware::{Channel, Region};

use crate::new_project::new_empty_project;

/// Clearly non-production driver identifier used only by the internal Beta editor.
///
/// No production driver profile is approved. This injected profile exists so the
/// Composer-mode prototype can initialize sessions and report driver diagnostics
/// without inferring capabilities from project data.
pub const BETA_DRIVER_ID: &str = "chipcomposer-beta-provisional";
/// Clearly non-production driver version used only by the internal Beta editor.
pub const BETA_DRIVER_VERSION: &str = "0";

/// Return the Beta-only injected driver reference.
pub fn beta_driver_ref() -> DriverRef {
    DriverRef {
        id: BETA_DRIVER_ID.to_owned(),
        version: BETA_DRIVER_VERSION.to_owned(),
    }
}

/// Build the Beta-only provisional driver profile.
///
/// This is an internal prototype composition profile, not a production driver
/// capability claim. It permits both regions, all five base channels, and the
/// provisional built-in effects so the GUI can report diagnostics through the
/// existing domain transaction layer.
pub fn beta_driver_profile() -> DriverProfile {
    let effects = EffectRegistry::with_provisional_builtins()
        .specs()
        .map(|spec| spec.id.clone())
        .collect::<BTreeSet<_>>();
    let regions = BTreeSet::from([Region::Ntsc, Region::Pal]);
    let channels = Channel::ALL.into_iter().collect::<BTreeSet<_>>();
    DriverProfile::new(
        beta_driver_ref(),
        1,
        regions,
        channels,
        true,
        None,
        effects,
        DriverLimits::new(256, 1024, 65_536, 1024, 1024),
    )
}

/// Build the static provider injected into every Beta session.
pub fn beta_driver_provider() -> StaticDriverProvider {
    let mut provider = StaticDriverProvider::new();
    provider.insert(beta_driver_profile());
    provider
}

/// Severity of a non-domain UI status message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    /// Informational operation result.
    Info,
    /// Non-fatal UI warning.
    Warning,
    /// Failed operation or rejected edit.
    Error,
}

/// Human-readable operation status displayed by the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    /// Message severity.
    pub kind: StatusKind,
    /// Message text.
    pub text: String,
}

impl StatusMessage {
    /// Create an informational message.
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Info,
            text: text.into(),
        }
    }

    /// Create a warning message.
    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Warning,
            text: text.into(),
        }
    }

    /// Create an error message.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            kind: StatusKind::Error,
            text: text.into(),
        }
    }
}

/// Result of a successful open or new-project operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenOutcome {
    /// Format migration report when a historical package was loaded and migrated.
    pub migration: Option<MigrationReport>,
    /// Count of non-blocking load warnings.
    pub warning_count: usize,
    /// Loaded/committed project revision.
    pub revision: u64,
}

/// Result of a successful save operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveOutcome {
    /// Persistence receipt from the existing project store.
    pub receipt: SaveReceipt,
    /// Destination package path.
    pub path: PathBuf,
}

/// Failures returned by [`EditorState`] operations.
#[derive(Debug)]
#[non_exhaustive]
pub enum EditorError {
    /// An operation needed an active project but none is open.
    NoProject,
    /// Native package load failed.
    Load(ProjectLoadError),
    /// Package load succeeded but session initialization rejected it.
    SessionInit(DomainError),
    /// Native package save failed.
    Save(ProjectSaveError),
    /// A domain command transaction failed.
    Domain(DomainError),
    /// Undo/redo failed.
    History(HistoryError),
}

impl fmt::Display for EditorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => formatter.write_str("no project is open"),
            Self::Load(error) => write!(formatter, "{error}"),
            Self::SessionInit(error) => write!(formatter, "{error}"),
            Self::Save(error) => write!(formatter, "{error}"),
            Self::Domain(error) => write!(formatter, "{error}"),
            Self::History(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for EditorError {}

struct ActiveProject {
    store: FileProjectStore,
    session: DomainSession,
    source_path: Option<PathBuf>,
    saved_revision: u64,
    recovered: bool,
    recovered_from: Option<PathBuf>,
}

/// Owned, immutable snapshot of the active editable project and its assets.
///
/// Used to hand work to bounded background jobs. It is captured from canonical
/// domain state; workers never read mutable GUI/editor state.
#[derive(Debug, Clone)]
pub struct ProjectSnapshot {
    /// Session identity of the editor instance that produced the snapshot.
    pub session_id: u64,
    /// Project revision represented by the snapshot.
    pub revision: u64,
    /// Revision last saved/opened before this snapshot was taken.
    pub saved_revision: u64,
    /// Source/save path at snapshot time, if known.
    pub source_path: Option<PathBuf>,
    /// Canonical project document clone.
    pub project: Project,
    /// Present referenced asset bytes keyed by package-relative path.
    pub assets: BTreeMap<String, Vec<u8>>,
}

/// Headless Beta editor state.
///
/// Open operations use a separate candidate store and candidate session. Only a
/// fully successful load plus session initialization replaces active state. A
/// failed open, session initialization, edit, history move, or save leaves the
/// active project, revision/history, concrete asset store, and UI-facing state
/// untouched apart from reporting the operation failure.
pub struct EditorState {
    drivers: StaticDriverProvider,
    active: Option<ActiveProject>,
    session_id: u64,
    diagnostics: Vec<Diagnostic>,
    status: StatusMessage,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    /// Create an empty editor with the Beta-only injected driver provider.
    pub fn new() -> Self {
        Self::with_driver_provider(beta_driver_provider())
    }

    /// Create an empty editor with an explicit injected driver provider.
    pub fn with_driver_provider(drivers: StaticDriverProvider) -> Self {
        Self {
            drivers,
            active: None,
            session_id: 0,
            diagnostics: Vec::new(),
            status: StatusMessage::info("No project open"),
        }
    }

    /// Create a fresh valid empty Project JSON v2 project and open it.
    ///
    /// The new-project template is initialized as a fresh `DomainSession`
    /// before it replaces active state. A rejected template leaves the active
    /// project, revision/history, concrete asset store, and diagnostics
    /// unchanged apart from reporting the failure status.
    pub fn new_project(&mut self) -> Result<OpenOutcome, EditorError> {
        let project = new_empty_project(beta_driver_ref());
        let session = match DomainSession::new(project, self.drivers.clone()) {
            Ok(session) => session,
            Err(error) => {
                let details = diagnostics_for_domain_error(&error);
                let detail_text = details
                    .iter()
                    .map(|diagnostic| format!("{}: {}", diagnostic.rule_id.0, diagnostic.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                let message = if detail_text.is_empty() {
                    format!(
                        "New project failed: session initialization rejected the project: {error}"
                    )
                } else {
                    format!(
                        "New project failed: session initialization rejected the project: {error} ({detail_text})"
                    )
                };
                self.status = StatusMessage::error(message);
                return Err(EditorError::SessionInit(error));
            }
        };
        let revision = session.revision();
        self.session_id = self.session_id.wrapping_add(1);
        self.active = Some(ActiveProject {
            store: FileProjectStore::new(),
            session,
            source_path: None,
            saved_revision: revision,
            recovered: false,
            recovered_from: None,
        });
        self.diagnostics = Vec::new();
        self.status = StatusMessage::info(format!("Created new project (revision {revision})"));
        Ok(OpenOutcome {
            migration: None,
            warning_count: 0,
            revision,
        })
    }

    /// Load a native `.chipcomposer` package from a file path.
    ///
    /// Load uses a fresh concrete store and a fresh session. If either step
    /// fails, both candidates are discarded and active state is unchanged.
    pub fn open_path(&mut self, path: impl Into<PathBuf>) -> Result<OpenOutcome, EditorError> {
        let path = path.into();
        let mut candidate = FileProjectStore::new();
        let loaded = match candidate.load(LoadSource::File(path.clone())) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.status = StatusMessage::error(format!("Open failed: {error}"));
                return Err(EditorError::Load(error));
            }
        };
        self.apply_loaded_candidate(candidate, loaded, path)
    }

    /// Apply an already-loaded package candidate as the active project.
    ///
    /// Used by synchronous open and background package-load jobs. A failed
    /// session initialization leaves the active project, revision/history,
    /// assets, and diagnostics unchanged.
    pub fn apply_loaded_candidate(
        &mut self,
        store: FileProjectStore,
        loaded: LoadedProject,
        path: PathBuf,
    ) -> Result<OpenOutcome, EditorError> {
        let LoadedProject {
            project,
            migration,
            warnings,
        } = loaded;
        let session = match DomainSession::new(project, self.drivers.clone()) {
            Ok(session) => session,
            Err(error) => {
                let details = diagnostics_for_domain_error(&error);
                let detail_text = details
                    .iter()
                    .map(|diagnostic| format!("{}: {}", diagnostic.rule_id.0, diagnostic.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                let message = if detail_text.is_empty() {
                    format!("Open failed: session initialization rejected the project: {error}")
                } else {
                    format!(
                        "Open failed: session initialization rejected the project: {error} ({detail_text})"
                    )
                };
                // Keep the active session's diagnostics; the rejected
                // candidate's location must not be navigated against the
                // still-active project. The initialization error is reported
                // in the status message with its rule details.
                self.status = StatusMessage::error(message);
                return Err(EditorError::SessionInit(error));
            }
        };
        let revision = session.revision();
        let warning_count = warnings.len();
        self.session_id = self.session_id.wrapping_add(1);
        self.active = Some(ActiveProject {
            store,
            session,
            source_path: Some(path.clone()),
            saved_revision: revision,
            recovered: false,
            recovered_from: None,
        });
        self.diagnostics = warnings;
        self.status = StatusMessage::info(match &migration {
            Some(report) => format!(
                "Opened {} (migrated format v{} -> v{}, revision {revision})",
                path.display(),
                report.from_version,
                report.to_version
            ),
            None => format!("Opened {} (revision {revision})", path.display()),
        });
        Ok(OpenOutcome {
            migration,
            warning_count,
            revision,
        })
    }

    /// Restore a project from an explicitly accepted autosave recovery package.
    ///
    /// The restored project has no source path and never overwrites the
    /// original project file; the original remains untouched until the user
    /// explicitly saves. `saved_revision` comes from validated recovery
    /// metadata so unsaved edits remain marked dirty.
    pub fn restore_recovered(
        &mut self,
        store: FileProjectStore,
        loaded: LoadedProject,
        saved_revision: u64,
        original_source_path: Option<PathBuf>,
    ) -> Result<OpenOutcome, EditorError> {
        let LoadedProject {
            project,
            migration,
            warnings,
        } = loaded;
        let session = match DomainSession::new(project, self.drivers.clone()) {
            Ok(session) => session,
            Err(error) => {
                let details = diagnostics_for_domain_error(&error);
                let detail_text = details
                    .iter()
                    .map(|diagnostic| format!("{}: {}", diagnostic.rule_id.0, diagnostic.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                let message = if detail_text.is_empty() {
                    format!(
                        "Recovery failed: session initialization rejected the recovered project: {error}"
                    )
                } else {
                    format!(
                        "Recovery failed: session initialization rejected the recovered project: {error} ({detail_text})"
                    )
                };
                self.status = StatusMessage::error(message);
                return Err(EditorError::SessionInit(error));
            }
        };
        let revision = session.revision();
        let warning_count = warnings.len();
        let saved_revision = saved_revision.min(revision);
        self.session_id = self.session_id.wrapping_add(1);
        self.active = Some(ActiveProject {
            store,
            session,
            source_path: None,
            saved_revision,
            recovered: true,
            recovered_from: original_source_path.clone(),
        });
        self.diagnostics = warnings;
        self.status = StatusMessage::info(match &original_source_path {
            Some(path) => format!(
                "Recovered autosave at revision {revision} (original {} left untouched; choose Save path to keep)",
                path.display()
            ),
            None => format!("Recovered autosave at revision {revision} (choose Save path to keep)"),
        });
        Ok(OpenOutcome {
            migration,
            warning_count,
            revision,
        })
    }

    /// Save the active project to a native package path using the active store.
    pub fn save_path(&mut self, path: impl Into<PathBuf>) -> Result<SaveOutcome, EditorError> {
        let path = path.into();
        let Some(active) = self.active.as_mut() else {
            self.status = StatusMessage::error("Save failed: no project is open");
            return Err(EditorError::NoProject);
        };
        let result = {
            let ActiveProject {
                store,
                session,
                source_path,
                saved_revision,
                recovered,
                recovered_from,
            } = active;
            let revision = session.revision();
            match store.save(session.project(), SaveTarget::File(path.clone())) {
                Ok(receipt) => {
                    *source_path = Some(path.clone());
                    *saved_revision = revision;
                    *recovered = false;
                    *recovered_from = None;
                    Ok(receipt)
                }
                Err(error) => Err(error),
            }
        };
        match result {
            Ok(receipt) => {
                self.status = StatusMessage::info(format!(
                    "Saved {} ({} bytes, revision {})",
                    path.display(),
                    receipt.bytes_written,
                    self.revision().unwrap_or_default()
                ));
                Ok(SaveOutcome { receipt, path })
            }
            Err(error) => {
                self.status = StatusMessage::error(format!("Save failed: {error}"));
                Err(EditorError::Save(error))
            }
        }
    }

    /// Apply one supported domain command to the active session.
    pub fn apply(&mut self, command: DomainCommand) -> Result<ChangeSet, EditorError> {
        let Some(active) = self.active.as_mut() else {
            self.status = StatusMessage::error("Edit rejected: no project is open");
            return Err(EditorError::NoProject);
        };
        match active.session.apply(command) {
            Ok(change) => {
                self.diagnostics = change.diagnostics.clone();
                self.status = StatusMessage::info(format!(
                    "Committed revision {} ({} diagnostics)",
                    change.after_revision,
                    change.diagnostics.len()
                ));
                Ok(change)
            }
            Err(error) => {
                self.diagnostics = diagnostics_for_domain_error(&error);
                self.status = StatusMessage::error(format!("Edit rejected: {error}"));
                Err(EditorError::Domain(error))
            }
        }
    }

    /// Undo one committed transaction.
    pub fn undo(&mut self) -> Result<ChangeSet, EditorError> {
        let Some(active) = self.active.as_mut() else {
            self.status = StatusMessage::error("Undo failed: no project is open");
            return Err(EditorError::NoProject);
        };
        match active.session.undo() {
            Ok(change) => {
                self.diagnostics = change.diagnostics.clone();
                self.status =
                    StatusMessage::info(format!("Undone; now revision {}", change.after_revision));
                Ok(change)
            }
            Err(error) => {
                self.diagnostics = diagnostics_for_history_error(&error);
                self.status = StatusMessage::error(format!("Undo failed: {error}"));
                Err(EditorError::History(error))
            }
        }
    }

    /// Redo one undone transaction.
    pub fn redo(&mut self) -> Result<ChangeSet, EditorError> {
        let Some(active) = self.active.as_mut() else {
            self.status = StatusMessage::error("Redo failed: no project is open");
            return Err(EditorError::NoProject);
        };
        match active.session.redo() {
            Ok(change) => {
                self.diagnostics = change.diagnostics.clone();
                self.status =
                    StatusMessage::info(format!("Redone; now revision {}", change.after_revision));
                Ok(change)
            }
            Err(error) => {
                self.diagnostics = diagnostics_for_history_error(&error);
                self.status = StatusMessage::error(format!("Redo failed: {error}"));
                Err(EditorError::History(error))
            }
        }
    }

    /// Report a GUI-local input error without changing project or history.
    pub fn report_ui_error(&mut self, message: impl Into<String>) {
        self.status = StatusMessage::error(message);
    }

    /// Report a GUI-local informational message without changing project or history.
    pub fn report_ui_info(&mut self, message: impl Into<String>) {
        self.status = StatusMessage::info(message);
    }

    /// Monotonic session identity, incremented whenever the active project is
    /// replaced by New, Open, or recovery.
    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Whether the active project was restored from an autosave recovery.
    pub fn was_recovered(&self) -> bool {
        self.active.as_ref().is_some_and(|active| active.recovered)
    }

    /// Original project path recorded by recovery, if any.
    pub fn recovered_from(&self) -> Option<&Path> {
        self.active
            .as_ref()
            .and_then(|active| active.recovered_from.as_deref())
    }

    /// Cheap immutable shared project snapshot for background work that only
    /// needs the project document (for example validation).
    ///
    /// The domain session uses copy-on-write snapshots, so this returns an
    /// `Arc` clone without copying the project document or assets on the
    /// control/GUI thread. The returned project is immutable across later
    /// edits.
    pub fn shared_project(&self) -> Option<Arc<Project>> {
        self.active
            .as_ref()
            .map(|active| active.session.project_arc())
    }

    /// Owned snapshot suitable for handing to a background save/autosave job.
    pub fn snapshot(&self) -> Option<ProjectSnapshot> {
        let active = self.active.as_ref()?;
        let project = ProjectSession::project(&active.session).clone();
        let revision = project.metadata.revision;
        Some(ProjectSnapshot {
            session_id: self.session_id,
            revision,
            saved_revision: active.saved_revision,
            source_path: active.source_path.clone(),
            assets: self.active_asset_map(),
            project,
        })
    }

    /// Apply a completed background save only if it belongs to the active
    /// session. The in-memory project and newer edits are never replaced.
    pub fn apply_save_success(
        &mut self,
        session_id: u64,
        saved_revision: u64,
        path: PathBuf,
        receipt: &SaveReceipt,
    ) -> bool {
        if session_id != self.session_id {
            return false;
        }
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        let current_revision = ProjectSession::revision(&active.session);
        active.source_path = Some(path.clone());
        if saved_revision > active.saved_revision {
            active.saved_revision = saved_revision;
        }
        if active.saved_revision >= current_revision {
            active.recovered = false;
            active.recovered_from = None;
        }
        let clean = current_revision == active.saved_revision;
        let message = if clean {
            format!(
                "Saved {} ({} bytes, revision {saved_revision})",
                path.display(),
                receipt.bytes_written
            )
        } else {
            format!(
                "Saved {} ({} bytes, revision {saved_revision}); newer edits remain modified",
                path.display(),
                receipt.bytes_written
            )
        };
        self.status = StatusMessage::info(message);
        true
    }

    /// Report a background save failure for the active session without
    /// changing the project, revision, or saved revision.
    pub fn apply_save_failure(&mut self, session_id: u64, message: String) -> bool {
        if session_id != self.session_id {
            return false;
        }
        self.status = StatusMessage::error(message);
        true
    }

    /// Report a background open failure for the active session without
    /// changing the active project.
    pub fn apply_open_failure(&mut self, session_id: u64, message: String) -> bool {
        if session_id != self.session_id {
            return false;
        }
        self.status = StatusMessage::error(message);
        true
    }

    /// Resolve one exact driver reference through the same injected provider
    /// used by the active domain session.
    ///
    /// The production compiler needs the exact profile rather than inferring
    /// capabilities from project data.
    pub fn resolve_driver(
        &self,
        driver: &DriverRef,
    ) -> Result<DriverProfile, DriverResolutionError> {
        self.drivers.resolve(driver)
    }

    /// Active canonical project, if one is open.
    pub fn project(&self) -> Option<&Project> {
        self.active
            .as_ref()
            .map(|active| ProjectSession::project(&active.session))
    }

    /// Active committed revision, if a project is open.
    pub fn revision(&self) -> Option<u64> {
        self.active
            .as_ref()
            .map(|active| ProjectSession::revision(&active.session))
    }

    /// Revision last saved or opened.
    pub fn saved_revision(&self) -> Option<u64> {
        self.active.as_ref().map(|active| active.saved_revision)
    }

    /// Whether the active project has committed changes since last open/save.
    pub fn is_dirty(&self) -> bool {
        self.active.as_ref().is_some_and(|active| {
            ProjectSession::revision(&active.session) != active.saved_revision
        })
    }

    /// Whether an undo entry exists.
    pub fn can_undo(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.session.can_undo())
    }

    /// Whether a redo entry exists.
    pub fn can_redo(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.session.can_redo())
    }

    /// Active project source/save path, if known.
    pub fn source_path(&self) -> Option<&Path> {
        self.active
            .as_ref()
            .and_then(|active| active.source_path.as_deref())
    }

    /// Latest load warnings or command-result diagnostics.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Latest operation status.
    pub fn status(&self) -> &StatusMessage {
        &self.status
    }

    /// Read one asset byte slice from the active concrete store.
    pub fn store_asset(&self, path: &str) -> Option<&[u8]> {
        self.active
            .as_ref()
            .and_then(|active| active.store.asset(path))
    }

    /// Read all active asset paths and bytes for tests/inspection.
    pub fn active_asset_snapshot(&self) -> Vec<(String, Vec<u8>)> {
        let Some(active) = self.active.as_ref() else {
            return Vec::new();
        };
        nes_domain::project_asset_paths(ProjectSession::project(&active.session))
            .into_iter()
            .map(|path| {
                let bytes = active.store.asset(&path).map(<[u8]>::to_vec);
                (path, bytes.unwrap_or_default())
            })
            .collect()
    }

    /// Read all present active assets for compiler input.
    ///
    /// Missing referenced assets are omitted rather than represented as empty
    /// byte arrays, so the production compiler can report a typed missing-asset
    /// diagnostic instead of an encoding/length error.
    pub fn active_asset_map(&self) -> BTreeMap<String, Vec<u8>> {
        let Some(active) = self.active.as_ref() else {
            return BTreeMap::new();
        };
        nes_domain::project_asset_paths(ProjectSession::project(&active.session))
            .into_iter()
            .filter_map(|path| {
                active
                    .store
                    .asset(&path)
                    .map(|bytes| (path, bytes.to_vec()))
            })
            .collect()
    }
}

fn diagnostics_for_domain_error(error: &DomainError) -> Vec<Diagnostic> {
    match error {
        DomainError::Integrity { report } | DomainError::StrictTarget { report } => {
            report.diagnostics.clone()
        }
        _ => Vec::new(),
    }
}

fn diagnostics_for_history_error(error: &HistoryError) -> Vec<Diagnostic> {
    match error {
        HistoryError::Validation(domain) => diagnostics_for_domain_error(domain),
        _ => Vec::new(),
    }
}
