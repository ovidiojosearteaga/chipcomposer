//! Background project validation for the Beta GUI.
//!
//! Validation uses the existing `nes-domain` rule layers (integrity, driver,
//! static hardware, provisional effect registry) and never duplicates hardware
//! or driver rules in the GUI. Requests hand an immutable shared project
//! snapshot to a bounded single-flight worker without cloning the project or
//! asset store on the GUI thread. Results are generation/session/revision
//! checked so superseded, cancelled, or stale work cannot publish obsolete
//! reports.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use nes_domain::{
    Diagnostic, DriverProfile, EffectRegistry, Project, Severity, validate_project,
    validate_static_hardware,
};

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::EditorState;

/// Coarse progress stage for the bounded validation worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValidationStage {
    /// Request accepted and waiting for a worker slot.
    Queued,
    /// Running project/driver validation.
    DomainDriver,
    /// Running static hardware validation.
    StaticHardware,
    /// Running provisional effect-registry validation.
    EffectRegistry,
    /// Worker completed its validation stages.
    Complete,
}

impl ValidationStage {
    /// Stable user-facing label for progress presentation.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::DomainDriver => "domain/driver checks",
            Self::StaticHardware => "static hardware checks",
            Self::EffectRegistry => "effect registry checks",
            Self::Complete => "complete",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Queued => 0,
            Self::DomainDriver => 1,
            Self::StaticHardware => 2,
            Self::EffectRegistry => 3,
            Self::Complete => 4,
        }
    }

    fn from_code(value: u8) -> Self {
        match value {
            1 => Self::DomainDriver,
            2 => Self::StaticHardware,
            3 => Self::EffectRegistry,
            4 => Self::Complete,
            _ => Self::Queued,
        }
    }
}

struct ValidationJob {
    generation: u64,
    session_id: u64,
    revision: u64,
    project: Arc<Project>,
    driver: DriverProfile,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
    delay: Option<Duration>,
}

enum ValidationOutcome {
    Completed(Vec<Diagnostic>),
    Cancelled,
}

struct ValidationJobResult {
    generation: u64,
    session_id: u64,
    revision: u64,
    outcome: ValidationOutcome,
}

fn cancelled(job: &ValidationJob) -> bool {
    job.cancel.load(Ordering::Acquire)
}

fn cancelled_result(job: &ValidationJob) -> ValidationJobResult {
    ValidationJobResult {
        generation: job.generation,
        session_id: job.session_id,
        revision: job.revision,
        outcome: ValidationOutcome::Cancelled,
    }
}

fn run_validation_job(job: ValidationJob) -> ValidationJobResult {
    job.stage
        .store(ValidationStage::DomainDriver.code(), Ordering::Relaxed);
    if let Some(delay) = job.delay {
        // Test seam: bounded cancellable delay before the first validator.
        let deadline = Instant::now() + delay;
        while Instant::now() < deadline {
            if cancelled(&job) {
                return cancelled_result(&job);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            std::thread::sleep(remaining.min(Duration::from_millis(5)));
        }
    }
    if cancelled(&job) {
        return cancelled_result(&job);
    }

    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let driver_report = validate_project(job.project.as_ref(), &job.driver);
    diagnostics.extend(driver_report.diagnostics);
    if cancelled(&job) {
        return cancelled_result(&job);
    }

    job.stage
        .store(ValidationStage::StaticHardware.code(), Ordering::Relaxed);
    let hardware_report = validate_static_hardware(job.project.as_ref());
    diagnostics.extend(hardware_report.diagnostics);
    if cancelled(&job) {
        return cancelled_result(&job);
    }

    job.stage
        .store(ValidationStage::EffectRegistry.code(), Ordering::Relaxed);
    let effect_report = EffectRegistry::with_provisional_builtins().validate(job.project.as_ref());
    diagnostics.extend(effect_report.diagnostics);
    if cancelled(&job) {
        return cancelled_result(&job);
    }

    job.stage
        .store(ValidationStage::Complete.code(), Ordering::Relaxed);
    ValidationJobResult {
        generation: job.generation,
        session_id: job.session_id,
        revision: job.revision,
        outcome: ValidationOutcome::Completed(diagnostics),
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

struct ValidationRequestState {
    generation: u64,
    session_id: u64,
    revision: u64,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
}

struct InFlightValidation {
    generation: u64,
    session_id: u64,
    revision: u64,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
}

/// Bounded background validation manager.
pub struct ValidationManager {
    slot: BackgroundSlot<ValidationJob, ValidationJobResult>,
    next_generation: u64,
    pending: Option<ValidationRequestState>,
    in_flight: Option<InFlightValidation>,
    last_report: Option<ValidationSnapshot>,
    last_error: Option<String>,
    last_cancelled_revision: Option<u64>,
    last_discarded_revision: Option<u64>,
    test_delay: Option<Duration>,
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
            in_flight: None,
            last_report: None,
            last_error: None,
            last_cancelled_revision: None,
            last_discarded_revision: None,
            test_delay: None,
        }
    }

    /// Create a manager with a cancellable worker delay (deterministic tests).
    pub fn with_delay(delay: Duration) -> Self {
        let mut manager = Self::new();
        manager.test_delay = Some(delay);
        manager
    }

    /// Whether validation work is pending/running or a cancelled worker is
    /// still finishing its bounded work.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.in_flight.is_some() || self.slot.is_busy()
    }

    /// Whether a worker is currently executing.
    pub fn is_running(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Whether cancellation was requested and the worker has not finished yet.
    pub fn is_cancelling(&self) -> bool {
        self.pending.is_none()
            && self
                .in_flight
                .as_ref()
                .is_some_and(|flight| flight.cancel.load(Ordering::Acquire))
    }

    /// Revision currently being validated, if any.
    pub fn pending_revision(&self) -> Option<u64> {
        self.pending
            .as_ref()
            .map(|request| request.revision)
            .or_else(|| self.in_flight.as_ref().map(|flight| flight.revision))
    }

    /// Current worker progress stage, when work is active.
    ///
    /// A newer queued request reports `Queued` even while a superseded older
    /// worker is still unwinding.
    pub fn current_stage(&self) -> Option<ValidationStage> {
        let stage = self
            .pending
            .as_ref()
            .map(|request| &request.stage)
            .or_else(|| self.in_flight.as_ref().map(|flight| &flight.stage))?;
        Some(ValidationStage::from_code(stage.load(Ordering::Relaxed)))
    }

    /// Revision of the most recent explicit/automatic cancellation, if any.
    pub fn last_cancelled_revision(&self) -> Option<u64> {
        self.last_cancelled_revision
    }

    /// Revision whose completed result was discarded because it became stale.
    pub fn last_discarded_revision(&self) -> Option<u64> {
        self.last_discarded_revision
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

    /// Cancel pending/in-flight validation and invalidate its result.
    ///
    /// Cancellation is cooperative between bounded validation stages; an
    /// already-publishing result is prevented from applying by the generation
    /// and pending-request guards. Returns whether there was work to cancel.
    pub fn cancel(&mut self) -> bool {
        let had_work = self.pending.is_some() || self.in_flight.is_some() || self.slot.is_busy();
        if !had_work {
            return false;
        }
        let mut cancelled_revision = None;
        if let Some(request) = self.pending.take() {
            request.cancel.store(true, Ordering::Release);
            cancelled_revision = Some(request.revision);
        }
        if let Some(flight) = self.in_flight.as_ref() {
            flight.cancel.store(true, Ordering::Release);
            cancelled_revision.get_or_insert(flight.revision);
        }
        self.next_generation = self.next_generation.wrapping_add(1);
        self.slot.cancel_queued();
        self.last_cancelled_revision = cancelled_revision;
        self.last_error = None;
        true
    }

    /// Request validation on a bounded background worker.
    ///
    /// The project snapshot is shared via `Arc` rather than cloned on the GUI
    /// thread. If a worker is already running, the newest request replaces any
    /// queued request; older in-flight results are invalidated by generation.
    pub fn request_validation(&mut self, editor: &EditorState) -> Result<(), String> {
        let Some(project) = editor.shared_project() else {
            return Err("No project is open.".to_owned());
        };
        let driver = match editor.resolve_driver(&project.export.driver) {
            Ok(driver) => driver,
            Err(error) => {
                let message = format!("driver unavailable: {error}");
                self.last_error = Some(message.clone());
                return Err(message);
            }
        };
        let revision = project.metadata.revision;
        let session_id = editor.session_id();
        self.next_generation = self.next_generation.wrapping_add(1);
        let generation = self.next_generation;
        let cancel = Arc::new(AtomicBool::new(false));
        let stage = Arc::new(AtomicU8::new(ValidationStage::Queued.code()));
        let request = ValidationRequestState {
            generation,
            session_id,
            revision,
            cancel: Arc::clone(&cancel),
            stage: Arc::clone(&stage),
        };
        let job = ValidationJob {
            generation,
            session_id,
            revision,
            project,
            driver,
            cancel,
            stage,
            delay: self.test_delay,
        };
        match self.slot.submit(job) {
            Ok(started) => {
                if started {
                    self.in_flight = Some(InFlightValidation {
                        generation,
                        session_id,
                        revision,
                        cancel: Arc::clone(&request.cancel),
                        stage: Arc::clone(&request.stage),
                    });
                }
                self.pending = Some(request);
                self.last_error = None;
                self.last_cancelled_revision = None;
                self.last_discarded_revision = None;
                Ok(())
            }
            Err(error) => {
                let message = format!("failed to start validation worker: {error}");
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    fn promote_queued_to_in_flight(&mut self) {
        if self.in_flight.is_none()
            && self.slot.has_in_flight()
            && let Some(request) = self.pending.as_ref()
        {
            self.in_flight = Some(InFlightValidation {
                generation: request.generation,
                session_id: request.session_id,
                revision: request.revision,
                cancel: Arc::clone(&request.cancel),
                stage: Arc::clone(&request.stage),
            });
        }
    }

    fn cancel_stale_work(&mut self, editor: &EditorState) {
        let pending_stale = self.pending.as_ref().is_some_and(|request| {
            request.session_id != editor.session_id() || editor.revision() != Some(request.revision)
        });
        if pending_stale {
            self.cancel();
            return;
        }
        if let Some(flight) = self.in_flight.as_ref()
            && (flight.session_id != editor.session_id()
                || editor.revision() != Some(flight.revision))
            && !flight.cancel.swap(true, Ordering::AcqRel)
        {
            // Only cancel the older in-flight worker; a queued request for the
            // current editor revision remains valid and will start next.
            self.last_cancelled_revision = Some(flight.revision);
        }
    }

    /// Poll the validation worker and apply only matching current results.
    pub fn poll(&mut self, editor: &EditorState) {
        // A session replacement invalidates any previous-session report.
        if self
            .last_report
            .as_ref()
            .is_some_and(|report| report.session_id != editor.session_id())
        {
            self.last_report = None;
        }
        self.cancel_stale_work(editor);

        loop {
            match self.slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    let failed = self.in_flight.take();
                    let mut failed_matching_pending = false;
                    if let Some(flight) = failed {
                        if self
                            .pending
                            .as_ref()
                            .is_some_and(|request| request.generation == flight.generation)
                        {
                            self.pending = None;
                            self.last_error =
                                Some("validation worker terminated unexpectedly".to_owned());
                            failed_matching_pending = true;
                        } else {
                            self.last_discarded_revision = Some(flight.revision);
                        }
                    }
                    if !self.slot.has_in_flight()
                        && let Some(request) = self.pending.take()
                    {
                        // Covers a worker-spawn failure on a queued request
                        // (BackgroundSlot reports Panicked once with no
                        // in-flight worker). Never leave the manager stuck busy.
                        if self.last_error.is_none() {
                            self.last_error = Some(
                                "validation worker could not start or terminated unexpectedly"
                                    .to_owned(),
                            );
                        }
                        if !failed_matching_pending {
                            self.last_discarded_revision = Some(request.revision);
                        }
                    }
                    self.promote_queued_to_in_flight();
                }
                SlotPoll::Ready(result) => {
                    let matches_in_flight = self
                        .in_flight
                        .as_ref()
                        .is_some_and(|flight| flight.generation == result.generation);
                    if matches_in_flight {
                        self.in_flight = None;
                    }
                    let matches_pending = self.pending.as_ref().is_some_and(|request| {
                        request.generation == result.generation
                            && request.session_id == result.session_id
                            && request.revision == result.revision
                    });
                    if matches_pending {
                        let _ = self.pending.take();
                        if editor.session_id() != result.session_id
                            || editor.revision() != Some(result.revision)
                        {
                            // Stale result for a newer active session/revision:
                            // discard without mutating project or report state.
                            self.last_discarded_revision = Some(result.revision);
                        } else {
                            match result.outcome {
                                ValidationOutcome::Completed(diagnostics) => {
                                    self.last_report = Some(ValidationSnapshot {
                                        session_id: result.session_id,
                                        revision: result.revision,
                                        diagnostics,
                                    });
                                    self.last_error = None;
                                    self.last_cancelled_revision = None;
                                }
                                ValidationOutcome::Cancelled => {
                                    self.last_cancelled_revision = Some(result.revision);
                                }
                            }
                        }
                    } else {
                        // Superseded or cancelled result cannot publish.
                        self.last_discarded_revision = Some(result.revision);
                    }
                    self.promote_queued_to_in_flight();
                }
            }
        }
    }
}

impl Drop for ValidationManager {
    fn drop(&mut self) {
        // Request cooperative cancellation of detached bounded worker work
        // without blocking the GUI thread.
        if let Some(request) = self.pending.as_ref() {
            request.cancel.store(true, Ordering::Release);
        }
        if let Some(flight) = self.in_flight.as_ref() {
            flight.cancel.store(true, Ordering::Release);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::EditorState;
    use std::time::Duration;

    fn test_editor() -> EditorState {
        let mut editor = EditorState::new();
        editor.new_project().unwrap();
        editor
    }

    #[test]
    fn worker_panic_clears_pending_and_reports_terminal_error() {
        let editor = test_editor();
        let mut manager = ValidationManager::new();
        manager.slot = BackgroundSlot::new(
            |_job: ValidationJob| -> ValidationJobResult { panic!("injected worker panic") },
            false,
        );
        manager.request_validation(&editor).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            manager.poll(&editor);
            if !manager.is_busy() {
                break;
            }
            assert!(Instant::now() < deadline, "panicking worker did not settle");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(manager.pending.is_none());
        assert!(manager.in_flight.is_none());
        assert!(
            manager
                .last_error()
                .is_some_and(|error| error.contains("terminated unexpectedly"))
        );
        assert!(manager.last_report().is_none());
    }

    #[test]
    fn spawn_failure_on_queued_request_does_not_wedge_pending_state() {
        let editor = test_editor();
        let mut manager = ValidationManager::new();
        manager.pending = Some(ValidationRequestState {
            generation: 7,
            session_id: editor.session_id(),
            revision: editor.revision().unwrap(),
            cancel: Arc::new(AtomicBool::new(false)),
            stage: Arc::new(AtomicU8::new(ValidationStage::Queued.code())),
        });
        manager
            .slot
            .set_spawn_error_for_test("simulated spawn failure".to_owned());
        manager.poll(&editor);
        assert!(manager.pending.is_none());
        assert!(!manager.is_busy());
        assert!(
            manager
                .last_error()
                .is_some_and(|error| error.contains("could not start or terminated"))
        );
    }

    #[test]
    fn drop_requests_cancellation_for_detached_worker() {
        let editor = test_editor();
        let mut manager = ValidationManager::with_delay(Duration::from_millis(50));
        manager.request_validation(&editor).unwrap();
        let cancel = Arc::clone(&manager.in_flight.as_ref().expect("worker in flight").cancel);
        assert!(!cancel.load(Ordering::Acquire));
        drop(manager);
        assert!(cancel.load(Ordering::Acquire));
    }
}
