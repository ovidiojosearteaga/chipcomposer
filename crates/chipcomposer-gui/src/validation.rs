//! Background project validation for the Beta GUI.
//!
//! Validation uses the existing `nes-domain` rule layers (integrity, driver,
//! static hardware, provisional effect registry) and never duplicates hardware
//! or driver rules in the GUI. Results are revision/session checked so a stale
//! report cannot be presented for a newer project revision.

use nes_domain::{
    Diagnostic, DriverProfile, EffectRegistry, Project, Severity, validate_project,
    validate_static_hardware,
};

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::EditorState;

struct ValidationJob {
    generation: u64,
    session_id: u64,
    revision: u64,
    project: Project,
    driver: DriverProfile,
}

struct ValidationJobResult {
    generation: u64,
    session_id: u64,
    revision: u64,
    outcome: Result<Vec<Diagnostic>, String>,
}

fn run_validation_job(job: ValidationJob) -> ValidationJobResult {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let driver_report = validate_project(&job.project, &job.driver);
    diagnostics.extend(driver_report.diagnostics);
    let hardware_report = validate_static_hardware(&job.project);
    diagnostics.extend(hardware_report.diagnostics);
    let effect_report = EffectRegistry::with_provisional_builtins().validate(&job.project);
    diagnostics.extend(effect_report.diagnostics);
    ValidationJobResult {
        generation: job.generation,
        session_id: job.session_id,
        revision: job.revision,
        outcome: Ok(diagnostics),
    }
}

/// Current validation report and its project revision.
#[derive(Debug, Clone)]
pub struct ValidationSnapshot {
    /// Editor session identity that produced the report.
    pub session_id: u64,
    /// Project revision validated.
    pub revision: u64,
    /// Domain validation diagnostics for this revision.
    pub diagnostics: Vec<Diagnostic>,
}

impl ValidationSnapshot {
    /// Error count.
    pub fn error_count(&self) -> usize {
        count_severity(&self.diagnostics, Severity::Error)
    }
    /// Warning count.
    pub fn warning_count(&self) -> usize {
        count_severity(&self.diagnostics, Severity::Warning)
    }
    /// Info count.
    pub fn info_count(&self) -> usize {
        count_severity(&self.diagnostics, Severity::Info)
    }
}

fn count_severity(diagnostics: &[Diagnostic], severity: Severity) -> usize {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == severity)
        .count()
}

/// Bounded background validation manager.
pub struct ValidationManager {
    slot: BackgroundSlot<ValidationJob, ValidationJobResult>,
    next_generation: u64,
    pending: Option<(u64, u64, u64)>,
    last_report: Option<ValidationSnapshot>,
    last_error: Option<String>,
}

impl Default for ValidationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ValidationManager {
    /// Create a manager with no pending report.
    pub fn new() -> Self {
        Self {
            slot: BackgroundSlot::new(run_validation_job, false),
            next_generation: 1,
            pending: None,
            last_report: None,
            last_error: None,
        }
    }

    /// Whether validation work is pending.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.slot.is_busy()
    }

    /// Revision currently being validated, if any.
    pub fn pending_revision(&self) -> Option<u64> {
        self.pending.map(|(_, _, revision)| revision)
    }

    /// Latest applied validation snapshot.
    pub fn last_report(&self) -> Option<&ValidationSnapshot> {
        self.last_report.as_ref()
    }

    /// Latest validation request/worker error.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether the last report belongs to the current editor session/revision.
    pub fn is_current_for(&self, editor: &EditorState) -> bool {
        self.last_report.as_ref().is_some_and(|snapshot| {
            snapshot.session_id == editor.session_id()
                && Some(snapshot.revision) == editor.revision()
        })
    }

    /// Request validation on a bounded background worker.
    pub fn request_validation(&mut self, editor: &EditorState) -> Result<(), String> {
        let Some(snapshot) = editor.snapshot() else {
            return Err("No project is open.".to_owned());
        };
        let driver = match editor.resolve_driver(&snapshot.project.export.driver) {
            Ok(driver) => driver,
            Err(error) => {
                let message = format!("driver unavailable: {error}");
                self.last_error = Some(message.clone());
                return Err(message);
            }
        };
        self.next_generation = self.next_generation.wrapping_add(1);
        let generation = self.next_generation;
        let revision = snapshot.revision;
        let session_id = snapshot.session_id;
        let job = ValidationJob {
            generation,
            session_id,
            revision,
            project: snapshot.project,
            driver,
        };
        match self.slot.submit(job) {
            Ok(_) => {
                self.pending = Some((generation, session_id, revision));
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                let message = format!("failed to start validation worker: {error}");
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Poll the validation worker and apply only matching current results.
    pub fn poll(&mut self, editor: &EditorState) {
        loop {
            match self.slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if self.pending.take().is_some() {
                        self.last_error =
                            Some("validation worker terminated unexpectedly".to_owned());
                    }
                }
                SlotPoll::Ready(result) => {
                    let matches_pending =
                        self.pending.is_some_and(|(generation, session, revision)| {
                            generation == result.generation
                                && session == result.session_id
                                && revision == result.revision
                        });
                    if !matches_pending {
                        continue;
                    }
                    self.pending = None;
                    if editor.session_id() != result.session_id
                        || editor.revision() != Some(result.revision)
                    {
                        // Stale result for a newer active session/revision:
                        // discard without mutating project or report state.
                        continue;
                    }
                    match result.outcome {
                        Ok(diagnostics) => {
                            self.last_report = Some(ValidationSnapshot {
                                session_id: result.session_id,
                                revision: result.revision,
                                diagnostics,
                            });
                            self.last_error = None;
                        }
                        Err(message) => self.last_error = Some(message),
                    }
                }
            }
        }
    }
}

/// Shared helper to create a report from an already resolved driver (used only
/// by tests/consumers that need synchronous verification against the same
/// domain functions as the worker).
pub fn validate_with_domain_rules(project: &Project, driver: &DriverProfile) -> Vec<Diagnostic> {
    let mut diagnostics = validate_project(project, driver).diagnostics;
    diagnostics.extend(validate_static_hardware(project).diagnostics);
    diagnostics.extend(
        EffectRegistry::with_provisional_builtins()
            .validate(project)
            .diagnostics,
    );
    diagnostics
}
