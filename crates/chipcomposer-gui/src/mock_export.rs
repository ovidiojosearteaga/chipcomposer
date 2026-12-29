//! Mock export seam for M4 failure-injection acceptance coverage.
//!
//! This is deliberately not a production exporter and writes no artifacts.
//! It exercises the same failure-preservation contract an exporter will use:
//! background work on an owned project snapshot, domain integrity validation,
//! bounded job state, explicit success/failure feedback, and session/revision
//! checked results. Real exporter implementation, provenance, and failure
//! recovery remain Phase 8 scope.

use std::fmt;
use std::time::Duration;

use nes_domain::validate_integrity;

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::EditorState;

/// Deterministic failure injection modes for the mock export job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MockExportFailure {
    /// Run the normal mock success path.
    #[default]
    None,
    /// Inject a simulated validation failure after domain integrity checks.
    InjectedValidation,
    /// Inject a simulated staging/write failure.
    InjectedWrite,
    /// Inject a simulated post-write verification failure.
    InjectedVerification,
}

impl MockExportFailure {
    /// All modes in UI order.
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::InjectedValidation,
        Self::InjectedWrite,
        Self::InjectedVerification,
    ];

    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No injected failure",
            Self::InjectedValidation => "Injected validation failure",
            Self::InjectedWrite => "Injected write failure",
            Self::InjectedVerification => "Injected verification failure",
        }
    }
}

/// Mock export failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MockExportError {
    /// Domain integrity validation rejected the snapshot.
    IntegrityFailed(String),
    /// Injected validation failure.
    InjectedValidation,
    /// Injected staging/write failure.
    InjectedWrite,
    /// Injected verification failure.
    InjectedVerification,
    /// Result was discarded because the active session/revision changed.
    Discarded,
}

impl fmt::Display for MockExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IntegrityFailed(message) => {
                write!(formatter, "project integrity validation failed: {message}")
            }
            Self::InjectedValidation => {
                formatter.write_str("injected mock-export validation failure")
            }
            Self::InjectedWrite => formatter.write_str("injected mock-export write failure"),
            Self::InjectedVerification => {
                formatter.write_str("injected mock-export verification failure")
            }
            Self::Discarded => formatter
                .write_str("project changed while mock export was running; result discarded"),
        }
    }
}

impl std::error::Error for MockExportError {}

/// Successful mock export receipt (no artifacts are written).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockExportReceipt {
    /// Frozen project revision.
    pub revision: u64,
    /// Mock target label.
    pub target: &'static str,
    /// Song count in the exported snapshot.
    pub songs: usize,
    /// Pattern count in the exported snapshot.
    pub patterns: usize,
    /// Instrument count in the exported snapshot.
    pub instruments: usize,
    /// Explicit statement that no file was written.
    pub artifacts_written: usize,
}

/// Mock export status shown by the UI/job center.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MockExportStatus {
    /// No mock export has been requested.
    #[default]
    Idle,
    /// A mock export is running for this revision.
    Running {
        /// Frozen revision.
        revision: u64,
    },
    /// The last mock export succeeded.
    Succeeded(MockExportReceipt),
    /// The last mock export failed; project/session are preserved.
    Failed {
        /// Frozen revision.
        revision: u64,
        /// Failure message.
        message: String,
    },
    /// The last mock export result was discarded because project state changed.
    Discarded {
        /// Frozen revision that was discarded.
        revision: u64,
    },
}

struct MockExportJob {
    generation: u64,
    session_id: u64,
    revision: u64,
    project: nes_domain::Project,
    failure: MockExportFailure,
    delay: Option<Duration>,
}

struct MockExportJobResult {
    generation: u64,
    session_id: u64,
    revision: u64,
    outcome: Result<MockExportReceipt, MockExportError>,
}

fn run_mock_export(job: MockExportJob) -> MockExportJobResult {
    if let Some(delay) = job.delay {
        std::thread::sleep(delay);
    }
    let report = validate_integrity(&job.project);
    let outcome = if !report.is_valid() {
        Err(MockExportError::IntegrityFailed(format!(
            "{} integrity error(s)",
            report.error_count()
        )))
    } else {
        match job.failure {
            MockExportFailure::None => Ok(MockExportReceipt {
                revision: job.revision,
                target: "mock-export-v1 (no artifact written)",
                songs: job.project.songs.len(),
                patterns: job.project.patterns.len(),
                instruments: job.project.instruments.len(),
                artifacts_written: 0,
            }),
            MockExportFailure::InjectedValidation => Err(MockExportError::InjectedValidation),
            MockExportFailure::InjectedWrite => Err(MockExportError::InjectedWrite),
            MockExportFailure::InjectedVerification => Err(MockExportError::InjectedVerification),
        }
    };
    MockExportJobResult {
        generation: job.generation,
        session_id: job.session_id,
        revision: job.revision,
        outcome,
    }
}

/// Bounded background mock-export manager.
pub struct MockExportManager {
    slot: BackgroundSlot<MockExportJob, MockExportJobResult>,
    next_generation: u64,
    pending: Option<(u64, u64, u64)>,
    status: MockExportStatus,
    last_error: Option<String>,
    test_delay: Option<Duration>,
}

impl Default for MockExportManager {
    fn default() -> Self {
        Self::new()
    }
}

impl MockExportManager {
    /// Create an idle mock-export manager.
    pub fn new() -> Self {
        Self {
            slot: BackgroundSlot::new(run_mock_export, false),
            next_generation: 1,
            pending: None,
            status: MockExportStatus::Idle,
            last_error: None,
            test_delay: None,
        }
    }

    /// Create a manager with an explicit worker delay (tests).
    pub fn with_delay(delay: Duration) -> Self {
        let mut manager = Self::new();
        manager.test_delay = Some(delay);
        manager
    }

    /// Whether a background mock export is pending.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.slot.is_busy()
    }

    /// Current mock-export status.
    pub fn status(&self) -> &MockExportStatus {
        &self.status
    }

    /// Latest mock-export failure/error message.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether UI repaint should continue while export runs.
    pub fn needs_repaint(&self) -> bool {
        self.is_busy()
    }

    /// Request a mock export of the current editor snapshot.
    pub fn request_export(
        &mut self,
        editor: &EditorState,
        failure: MockExportFailure,
    ) -> Result<(), String> {
        let Some(snapshot) = editor.snapshot() else {
            return Err("No project is open.".to_owned());
        };
        if self.pending.is_some() {
            return Err("A mock export is already in progress.".to_owned());
        }
        self.next_generation = self.next_generation.wrapping_add(1);
        let generation = self.next_generation;
        let session_id = snapshot.session_id;
        let revision = snapshot.revision;
        let job = MockExportJob {
            generation,
            session_id,
            revision,
            project: snapshot.project,
            failure,
            delay: self.test_delay,
        };
        match self.slot.submit(job) {
            Ok(_) => {
                self.pending = Some((generation, session_id, revision));
                self.status = MockExportStatus::Running { revision };
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                let message = format!("failed to start mock export worker: {error}");
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Poll the worker; only apply results matching the active session/revision.
    /// Returns a notification for the matching completion when one occurred.
    pub fn poll(
        &mut self,
        editor: &EditorState,
    ) -> Option<Result<MockExportReceipt, MockExportError>> {
        let mut notification = None;
        loop {
            match self.slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if let Some((_, _, revision)) = self.pending.take() {
                        let message = "mock export worker terminated unexpectedly".to_owned();
                        self.last_error = Some(message.clone());
                        self.status = MockExportStatus::Failed { revision, message };
                    }
                }
                SlotPoll::Ready(result) => {
                    let matches = self.pending.is_some_and(|(generation, session, revision)| {
                        generation == result.generation
                            && session == result.session_id
                            && revision == result.revision
                    });
                    if !matches {
                        continue;
                    }
                    self.pending = None;
                    if editor.session_id() != result.session_id
                        || editor.revision() != Some(result.revision)
                    {
                        // Project changed while exporting; discard result.
                        self.status = MockExportStatus::Discarded {
                            revision: result.revision,
                        };
                        let error = MockExportError::Discarded;
                        self.last_error = Some(error.to_string());
                        notification = Some(Err(error));
                        continue;
                    }
                    match result.outcome {
                        Ok(receipt) => {
                            self.last_error = None;
                            self.status = MockExportStatus::Succeeded(receipt.clone());
                            notification = Some(Ok(receipt));
                        }
                        Err(error) => {
                            let message = error.to_string();
                            self.last_error = Some(message.clone());
                            self.status = MockExportStatus::Failed {
                                revision: result.revision,
                                message,
                            };
                            notification = Some(Err(error));
                        }
                    }
                }
            }
        }
        notification
    }
}
