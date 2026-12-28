//! Background project package read/write jobs for the Beta GUI.
//!
//! Save and Open use the existing native Project JSON v2 package codec via
//! `nes-domain` on a bounded background worker. Results carry the originating
//! session/revision/generation and are applied only when they still match the
//! active editor state; stale completions never replace newer edits.

use std::path::PathBuf;

use nes_domain::{
    FileProjectStore, LoadSource, LoadedProject, ProjectCodec, ProjectStore, SaveReceipt,
};

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::{EditorState, OpenOutcome, ProjectSnapshot};

enum EditorJob {
    Save {
        generation: u64,
        session_id: u64,
        snapshot: Box<ProjectSnapshot>,
        path: PathBuf,
    },
    Open {
        generation: u64,
        session_id: u64,
        revision: u64,
        path: PathBuf,
    },
}

enum EditorJobResult {
    Save {
        generation: u64,
        session_id: u64,
        revision: u64,
        path: PathBuf,
        outcome: Result<SaveReceipt, String>,
    },
    Open {
        generation: u64,
        session_id: u64,
        revision: u64,
        path: PathBuf,
        outcome: Result<Box<(FileProjectStore, LoadedProject)>, String>,
    },
}

fn run_editor_job(job: EditorJob) -> EditorJobResult {
    match job {
        EditorJob::Save {
            generation,
            session_id,
            snapshot,
            path,
        } => {
            let snapshot = *snapshot;
            let revision = snapshot.revision;
            let outcome = (|| {
                let mut codec = ProjectCodec::new();
                for (asset_path, bytes) in &snapshot.assets {
                    codec
                        .insert_asset(asset_path.clone(), bytes.clone())
                        .map_err(|error| error.to_string())?;
                }
                let encoded = codec
                    .encode(&snapshot.project)
                    .map_err(|error| error.to_string())?;
                codec
                    .write_encoded_atomic(&encoded, &path)
                    .map_err(|error| error.to_string())
            })();
            EditorJobResult::Save {
                generation,
                session_id,
                revision,
                path,
                outcome,
            }
        }
        EditorJob::Open {
            generation,
            session_id,
            revision,
            path,
        } => {
            let outcome = (|| {
                let mut store = FileProjectStore::new();
                let loaded = store.load(LoadSource::File(path.clone()))?;
                Ok::<_, nes_domain::ProjectLoadError>((store, loaded))
            })()
            .map(Box::new)
            .map_err(|error| error.to_string());
            EditorJobResult::Open {
                generation,
                session_id,
                revision,
                path,
                outcome,
            }
        }
    }
}

/// Result that affects the GUI after applying a background editor job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorJobCompletion {
    /// Save succeeded and updated the active editor state.
    Saved {
        /// Destination path.
        path: PathBuf,
    },
    /// Open succeeded and replaced the active editor state.
    Opened {
        /// Package path opened.
        path: PathBuf,
        /// Load outcome.
        outcome: OpenOutcome,
    },
    /// Save failed; the active project/revision were preserved.
    SaveFailed,
    /// Open failed; the active project/revision were preserved.
    OpenFailed,
}

struct PendingSave {
    generation: u64,
    session_id: u64,
    revision: u64,
    path: PathBuf,
}

struct PendingOpen {
    generation: u64,
    session_id: u64,
    revision: u64,
    path: PathBuf,
}

/// Owns bounded background Save/Open slots.
pub struct EditorJobs {
    slot: BackgroundSlot<EditorJob, EditorJobResult>,
    next_generation: u64,
    pending_save: Option<PendingSave>,
    pending_open: Option<PendingOpen>,
    last_error: Option<String>,
}

impl Default for EditorJobs {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorJobs {
    /// Create empty background editor job state.
    pub fn new() -> Self {
        Self {
            slot: BackgroundSlot::new(run_editor_job, true),
            next_generation: 1,
            pending_save: None,
            pending_open: None,
            last_error: None,
        }
    }

    /// Whether a save or open is queued/in progress.
    pub fn is_busy(&self) -> bool {
        self.pending_save.is_some() || self.pending_open.is_some()
    }

    /// Whether a save is pending.
    pub fn is_saving(&self) -> bool {
        self.pending_save.is_some()
    }

    /// Whether an open is pending.
    pub fn is_opening(&self) -> bool {
        self.pending_open.is_some()
    }

    /// Latest background job error/notice for non-applied completions.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether the UI should keep repainting while jobs are pending.
    pub fn needs_repaint(&self) -> bool {
        self.slot.is_busy() || self.is_busy()
    }

    fn next_generation(&mut self) -> u64 {
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1);
        generation
    }

    /// Schedule a Save of the active editor snapshot to `path`.
    pub fn request_save(&mut self, editor: &EditorState, path: PathBuf) -> Result<(), String> {
        let snapshot = editor
            .snapshot()
            .ok_or_else(|| "Save failed: no project is open".to_owned())?;
        let generation = self.next_generation();
        let pending = PendingSave {
            generation,
            session_id: snapshot.session_id,
            revision: snapshot.revision,
            path: path.clone(),
        };
        let job = EditorJob::Save {
            generation,
            session_id: snapshot.session_id,
            snapshot: Box::new(snapshot),
            path,
        };
        match self.slot.submit(job) {
            Ok(_) => {
                self.pending_save = Some(pending);
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                let message = format!("failed to start save worker: {error}");
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Schedule an Open of `path`, loading the package off the GUI thread.
    pub fn request_open(&mut self, editor: &EditorState, path: PathBuf) -> Result<(), String> {
        let session_id = editor.session_id();
        let revision = editor.revision().unwrap_or(0);
        let generation = self.next_generation();
        let pending = PendingOpen {
            generation,
            session_id,
            revision,
            path: path.clone(),
        };
        let job = EditorJob::Open {
            generation,
            session_id,
            revision,
            path,
        };
        match self.slot.submit(job) {
            Ok(_) => {
                self.pending_open = Some(pending);
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                let message = format!("failed to start open worker: {error}");
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Poll completed background jobs and apply matching results to `editor`.
    ///
    /// Stale results (generation mismatch or changed session/revision) are
    /// discarded without modifying current state.
    pub fn poll(&mut self, editor: &mut EditorState) -> Option<EditorJobCompletion> {
        let mut completion = None;
        loop {
            match self.slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if self.pending_save.take().is_some() {
                        let message = "save worker terminated unexpectedly".to_owned();
                        self.last_error = Some(message.clone());
                        editor.report_ui_error(format!("Save failed: {message}"));
                        completion = Some(EditorJobCompletion::SaveFailed);
                    }
                    if self.pending_open.take().is_some() {
                        let message = "open worker terminated unexpectedly".to_owned();
                        self.last_error = Some(message.clone());
                        editor.report_ui_error(format!("Open failed: {message}"));
                        completion = Some(EditorJobCompletion::OpenFailed);
                    }
                }
                SlotPoll::Ready(result) => {
                    if let Some(event) = self.handle_result(result, editor) {
                        completion = Some(event);
                    }
                }
            }
        }
        completion
    }

    fn handle_result(
        &mut self,
        result: EditorJobResult,
        editor: &mut EditorState,
    ) -> Option<EditorJobCompletion> {
        match result {
            EditorJobResult::Save {
                generation,
                session_id,
                revision,
                path,
                outcome,
            } => {
                let matches = self
                    .pending_save
                    .as_ref()
                    .is_some_and(|pending| pending.generation == generation);
                if !matches {
                    return None;
                }
                let pending = self.pending_save.take().expect("matched above");
                if pending.session_id != session_id
                    || pending.revision != revision
                    || pending.path != path
                {
                    return None;
                }
                match outcome {
                    Ok(receipt) => {
                        if editor.apply_save_success(session_id, revision, path.clone(), &receipt) {
                            self.last_error = None;
                            Some(EditorJobCompletion::Saved { path })
                        } else {
                            self.last_error = Some(
                                "save result discarded: session changed while saving".to_owned(),
                            );
                            None
                        }
                    }
                    Err(message) => {
                        let applied = editor
                            .apply_save_failure(session_id, format!("Save failed: {message}"));
                        if applied {
                            self.last_error = Some(message);
                            Some(EditorJobCompletion::SaveFailed)
                        } else {
                            None
                        }
                    }
                }
            }
            EditorJobResult::Open {
                generation,
                session_id,
                revision,
                path,
                outcome,
            } => {
                let matches = self
                    .pending_open
                    .as_ref()
                    .is_some_and(|pending| pending.generation == generation);
                if !matches {
                    return None;
                }
                let pending = self.pending_open.take().expect("matched above");
                if pending.session_id != session_id
                    || pending.revision != revision
                    || pending.path != path
                {
                    return None;
                }
                if editor.session_id() != session_id || editor.revision() != Some(revision) {
                    let message = "Open result discarded: project changed while opening".to_owned();
                    editor.apply_open_failure(session_id, message.clone());
                    self.last_error = Some(message);
                    return None;
                }
                match outcome {
                    Ok(boxed) => {
                        let (store, loaded) = *boxed;
                        match editor.apply_loaded_candidate(store, loaded, path.clone()) {
                            Ok(outcome) => {
                                self.last_error = None;
                                Some(EditorJobCompletion::Opened { path, outcome })
                            }
                            Err(_) => {
                                self.last_error = Some("Open failed".to_owned());
                                Some(EditorJobCompletion::OpenFailed)
                            }
                        }
                    }
                    Err(message) => {
                        editor.apply_open_failure(session_id, format!("Open failed: {message}"));
                        self.last_error = Some(message);
                        Some(EditorJobCompletion::OpenFailed)
                    }
                }
            }
        }
    }
}
