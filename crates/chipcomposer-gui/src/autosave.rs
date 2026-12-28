//! Background autosave and explicit session recovery for the Beta GUI.
//!
//! Autosave uses the existing native Project JSON v2 package codec through
//! [`nes_domain::ProjectCodec`] for the project payload; it never defines a
//! second project serialization format. Encoding and file I/O run on a bounded
//! background slot. The canonical package bytes and a small recovery metadata
//! header are committed together as one atomically replaced recovery artifact,
//! so a failed or interrupted commit always leaves the previous valid recovery
//! intact. Recovery is always explicit: it is never applied silently and never
//! overwrites the original project file.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use nes_domain::{
    FileProjectStore, LoadedProject, Project, ProjectCodec, SaveReceipt, project_asset_paths,
};
use serde::{Deserialize, Serialize};

use crate::background::{BackgroundSlot, SlotPoll};
use crate::editor::{EditorState, OpenOutcome, ProjectSnapshot};

/// Default host state directory for autosave/recovery data.
///
/// Uses `XDG_STATE_HOME/chipcomposer/recovery`, then
/// `$HOME/.local/state/chipcomposer/recovery`, then the platform temp
/// directory. The GUI constructor leaves autosave disabled unless the host
/// explicitly configures a directory; `main` enables this default.
pub fn default_recovery_dir() -> PathBuf {
    if let Ok(state_home) = std::env::var("XDG_STATE_HOME")
        && !state_home.trim().is_empty()
    {
        return PathBuf::from(state_home)
            .join("chipcomposer")
            .join("recovery");
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("chipcomposer")
            .join("recovery");
    }
    std::env::temp_dir().join("chipcomposer").join("recovery")
}

/// Single recovery artifact file name inside the recovery directory.
///
/// The artifact contains one canonical `.chipcomposer` package payload plus
/// its recovery metadata header; it is replaced atomically as one file.
pub const RECOVERY_FILE: &str = "recovery.chipcomposer";
const RECOVERY_MAGIC: &[u8; 8] = b"CCRECOV1";
const RECOVERY_HEADER_LEN: usize = 8 + 4 + 8;
const RECOVERY_METADATA_VERSION: u32 = 1;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Recovery metadata recorded in the recovery artifact header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryMetadata {
    /// Recovery metadata format version.
    pub format_version: u32,
    /// Session identity of the editor instance that wrote the autosave.
    pub session_id: u64,
    /// Project revision contained in the recovery package.
    pub revision: u64,
    /// Revision last saved/opened before the autosave was taken.
    pub saved_revision: u64,
    /// Original project source path, when the session had one.
    pub source_path: Option<PathBuf>,
}

impl RecoveryMetadata {
    fn for_snapshot(snapshot: &ProjectSnapshot) -> Self {
        Self {
            format_version: RECOVERY_METADATA_VERSION,
            session_id: snapshot.session_id,
            revision: snapshot.revision,
            saved_revision: snapshot.saved_revision,
            source_path: snapshot.source_path.clone(),
        }
    }
}

/// Result of publishing one autosave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryWriteOutcome {
    /// The recovery artifact was published.
    Written(SaveReceipt),
    /// A newer request arrived before publication; the stale write was skipped.
    Stale,
}

/// Fully loaded and metadata-validated recovery data.
#[derive(Debug, Clone)]
pub struct RecoveryData {
    /// Validated recovery metadata.
    pub metadata: RecoveryMetadata,
    /// Stable identity derived from the exact committed recovery artifact.
    pub artifact_id: u64,
    /// Concrete domain store holding the package's referenced assets.
    pub store: FileProjectStore,
    /// Parsed project and load warnings.
    pub loaded: LoadedProject,
}

/// Result of scanning a recovery directory.
#[derive(Debug, Clone)]
pub enum RecoveryScan {
    /// No recovery data exists.
    Missing,
    /// A complete, checksum-valid recovery artifact was loaded.
    Valid(Box<RecoveryData>),
    /// A recovery artifact exists but is incomplete, malformed, or incompatible.
    Invalid(String),
}

/// Recovery storage seam used by the default filesystem implementation and
/// deterministic fault/delay-injection tests.
pub trait RecoveryStore: Send + Sync {
    /// Atomically publish an autosave snapshot unless `latest_seq` moved past
    /// `seq` before publication.
    fn write(
        &self,
        dir: &Path,
        project: &Project,
        assets: &BTreeMap<String, Vec<u8>>,
        metadata: &RecoveryMetadata,
        latest_seq: &AtomicU64,
        seq: u64,
    ) -> Result<RecoveryWriteOutcome, String>;

    /// Remove published recovery data.
    fn clear(&self, dir: &Path) -> Result<(), String>;

    /// Scan and validate a recovery directory.
    fn scan(&self, dir: &Path) -> RecoveryScan;
}

/// Default filesystem recovery store using the canonical project codec.
#[derive(Debug, Default, Clone, Copy)]
pub struct FilesystemRecoveryStore;

impl RecoveryStore for FilesystemRecoveryStore {
    fn write(
        &self,
        dir: &Path,
        project: &Project,
        assets: &BTreeMap<String, Vec<u8>>,
        metadata: &RecoveryMetadata,
        latest_seq: &AtomicU64,
        seq: u64,
    ) -> Result<RecoveryWriteOutcome, String> {
        let mut codec = ProjectCodec::new();
        for (path, bytes) in assets {
            codec
                .insert_asset(path.clone(), bytes.clone())
                .map_err(|error| format!("autosave asset staging failed: {error}"))?;
        }
        let encoded = codec
            .encode(project)
            .map_err(|error| format!("autosave encode failed: {error}"))?;
        if latest_seq.load(Ordering::Acquire) != seq {
            return Ok(RecoveryWriteOutcome::Stale);
        }
        let metadata_bytes = serde_json::to_vec(metadata)
            .map_err(|error| format!("autosave metadata encode failed: {error}"))?;
        let envelope = encode_recovery_artifact(&metadata_bytes, &encoded.bytes)?;
        fs::create_dir_all(dir).map_err(|error| format!("autosave directory error: {error}"))?;
        let path = dir.join(RECOVERY_FILE);
        let committed = write_atomic_checked(&path, &envelope, || {
            Ok(latest_seq.load(Ordering::Acquire) == seq)
        })
        .map_err(|error| format!("autosave artifact write failed: {error}"))?;
        if !committed {
            return Ok(RecoveryWriteOutcome::Stale);
        }
        Ok(RecoveryWriteOutcome::Written(SaveReceipt {
            bytes_written: envelope.len() as u64,
            content_hash: encoded.content_hash,
        }))
    }

    fn clear(&self, dir: &Path) -> Result<(), String> {
        match fs::remove_file(dir.join(RECOVERY_FILE)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("recovery clear failed: {error}")),
        }
        let _ = fs::File::open(dir).and_then(|directory| directory.sync_all());
        Ok(())
    }

    fn scan(&self, dir: &Path) -> RecoveryScan {
        let path = dir.join(RECOVERY_FILE);
        match fs::read(&path) {
            Ok(bytes) => match load_recovery_artifact(&bytes) {
                Ok(mut data) => {
                    data.artifact_id = artifact_fingerprint(&bytes);
                    RecoveryScan::Valid(Box::new(data))
                }
                Err(message) => RecoveryScan::Invalid(message),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => RecoveryScan::Missing,
            Err(error) => RecoveryScan::Invalid(format!("recovery read failed: {error}")),
        }
    }
}

fn encode_recovery_artifact(
    metadata_bytes: &[u8],
    package_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    let metadata_len = u32::try_from(metadata_bytes.len())
        .map_err(|_| "recovery metadata is too large".to_owned())?;
    let mut artifact = Vec::with_capacity(
        RECOVERY_HEADER_LEN
            .saturating_add(metadata_bytes.len())
            .saturating_add(package_bytes.len()),
    );
    artifact.extend_from_slice(RECOVERY_MAGIC);
    artifact.extend_from_slice(&metadata_len.to_le_bytes());
    artifact.extend_from_slice(&(package_bytes.len() as u64).to_le_bytes());
    artifact.extend_from_slice(metadata_bytes);
    artifact.extend_from_slice(package_bytes);
    Ok(artifact)
}

fn artifact_fingerprint(bytes: &[u8]) -> u64 {
    // Stable, deterministic non-cryptographic identity for the exact
    // committed artifact bytes. Used only to detect candidate/artifact drift
    // before applying recovery; package checksums still verify project data.
    let mut first = 0xcbf2_9ce4_8422_2325_u64;
    let mut second = 0x8422_2325_cbf2_9ce4_u64;
    for &byte in bytes {
        first ^= u64::from(byte);
        first = first.wrapping_mul(0x0000_0100_0000_01b3);
        second = second.wrapping_mul(0x0000_0100_0000_01b3);
        second ^= u64::from(byte).wrapping_add(0x9e37_79b9);
    }
    first.rotate_left(17) ^ second ^ (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

fn decode_recovery_artifact(bytes: &[u8]) -> Result<(RecoveryMetadata, &[u8]), String> {
    if bytes.len() < RECOVERY_HEADER_LEN {
        return Err("incomplete recovery file: header is truncated".to_owned());
    }
    if &bytes[..8] != RECOVERY_MAGIC {
        return Err("recovery file is malformed: unknown header magic".to_owned());
    }
    let metadata_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let package_len = u64::from_le_bytes([
        bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18], bytes[19],
    ]);
    let package_len = usize::try_from(package_len)
        .map_err(|_| "incomplete recovery file: package length overflow".to_owned())?;
    let expected = RECOVERY_HEADER_LEN
        .checked_add(metadata_len)
        .and_then(|value| value.checked_add(package_len))
        .ok_or_else(|| "incomplete recovery file: length overflow".to_owned())?;
    if bytes.len() != expected {
        return Err(format!(
            "incomplete recovery file: expected {expected} bytes, found {}",
            bytes.len()
        ));
    }
    let metadata_start = RECOVERY_HEADER_LEN;
    let package_start = metadata_start + metadata_len;
    let metadata: RecoveryMetadata = serde_json::from_slice(&bytes[metadata_start..package_start])
        .map_err(|error| format!("recovery metadata is malformed: {error}"))?;
    Ok((metadata, &bytes[package_start..]))
}

fn load_recovery_artifact(bytes: &[u8]) -> Result<RecoveryData, String> {
    let (metadata, package_bytes) = decode_recovery_artifact(bytes)?;
    if metadata.format_version != RECOVERY_METADATA_VERSION {
        return Err(format!(
            "incompatible recovery metadata version {} (supported: {})",
            metadata.format_version, RECOVERY_METADATA_VERSION
        ));
    }
    let mut codec = ProjectCodec::new();
    let loaded = codec
        .decode(package_bytes)
        .map_err(|error| format!("recovery package is invalid: {error}"))?;
    if loaded.migration.is_some() {
        return Err("incompatible recovery package: unexpected format migration".to_owned());
    }
    if metadata.revision != loaded.project.metadata.revision {
        return Err(format!(
            "inconsistent recovery data: metadata revision {} does not match package revision {}",
            metadata.revision, loaded.project.metadata.revision
        ));
    }
    if metadata.saved_revision > metadata.revision {
        return Err(format!(
            "inconsistent recovery data: saved revision {} exceeds project revision {}",
            metadata.saved_revision, metadata.revision
        ));
    }
    // Verify the package contains exactly the assets referenced by the loaded
    // project (the canonical codec already verified checksums/hashes).
    let referenced = project_asset_paths(&loaded.project);
    for path in &referenced {
        if codec.asset(path).is_none() {
            return Err(format!(
                "incomplete recovery package: missing referenced asset `{path}`"
            ));
        }
    }
    let mut store = FileProjectStore::new();
    for (path, bytes) in codec.assets() {
        store
            .insert_asset(path.clone(), bytes.clone())
            .map_err(|error| format!("recovery asset staging failed: {error}"))?;
    }
    Ok(RecoveryData {
        metadata,
        artifact_id: 0,
        store,
        loaded,
    })
}

fn write_atomic_checked<F>(path: &Path, bytes: &[u8], before_rename: F) -> std::io::Result<bool>
where
    F: FnOnce() -> std::io::Result<bool>,
{
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("recovery");
    let temporary = parent.join(format!(
        ".{file_name}.tmp-{}-{sequence}",
        std::process::id()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if !before_rename()? {
            let _ = fs::remove_file(&temporary);
            return Ok(false);
        }
        fs::rename(&temporary, path)?;
        if let Ok(directory) = fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        let _ = fs::remove_file(&temporary);
    }
    result
}

struct RecoveryApplyJob {
    generation: u64,
    dir: PathBuf,
    store: Arc<dyn RecoveryStore>,
}

struct RecoveryApplyResult {
    generation: u64,
    scan: RecoveryScan,
}

fn run_recovery_apply_job(job: RecoveryApplyJob) -> RecoveryApplyResult {
    let scan = job.store.scan(&job.dir);
    RecoveryApplyResult {
        generation: job.generation,
        scan,
    }
}

struct PendingRecoveryApply {
    generation: u64,
    expected_metadata: RecoveryMetadata,
    expected_artifact_id: u64,
    artifact_epoch: u64,
    editor_session_id: u64,
    editor_revision: Option<u64>,
}

struct WriteJob {
    seq: u64,
    dir: PathBuf,
    store: Arc<dyn RecoveryStore>,
    metadata: RecoveryMetadata,
    project: Project,
    assets: BTreeMap<String, Vec<u8>>,
    latest_seq: Arc<AtomicU64>,
}

struct ClearJob {
    seq: u64,
    dir: PathBuf,
    store: Arc<dyn RecoveryStore>,
}

struct ScanJob {
    dir: PathBuf,
    store: Arc<dyn RecoveryStore>,
    artifact_epoch: u64,
}

enum AutosaveJob {
    Write(Box<WriteJob>),
    Clear(ClearJob),
    Scan(ScanJob),
}

enum AutosaveResult {
    Write {
        seq: u64,
        session_id: u64,
        revision: u64,
        outcome: Result<RecoveryWriteOutcome, String>,
    },
    Clear {
        seq: u64,
        outcome: Result<(), String>,
    },
    Scan {
        artifact_epoch: u64,
        scan: RecoveryScan,
    },
}

fn run_job(job: AutosaveJob) -> AutosaveResult {
    match job {
        AutosaveJob::Write(job) => {
            let job = *job;
            let outcome = job.store.write(
                &job.dir,
                &job.project,
                &job.assets,
                &job.metadata,
                &job.latest_seq,
                job.seq,
            );
            AutosaveResult::Write {
                seq: job.seq,
                session_id: job.metadata.session_id,
                revision: job.metadata.revision,
                outcome,
            }
        }
        AutosaveJob::Clear(job) => AutosaveResult::Clear {
            seq: job.seq,
            outcome: job.store.clear(&job.dir),
        },
        AutosaveJob::Scan(job) => AutosaveResult::Scan {
            artifact_epoch: job.artifact_epoch,
            scan: job.store.scan(&job.dir),
        },
    }
}

/// Autosave operation status shown by the GUI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AutosaveStatus {
    /// Autosave is not configured.
    #[default]
    Disabled,
    /// Configured and idle.
    Idle,
    /// A snapshot is being written on a background worker.
    Saving,
    /// The latest editable state was autosaved at this revision.
    Saved {
        /// Autosaved project revision.
        revision: u64,
    },
    /// The latest autosave attempt failed; the in-memory project is preserved.
    Failed(String),
}

/// Public recovery availability state for UI/host integration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RecoveryState {
    /// Recovery is disabled or no recovery data was discovered.
    #[default]
    Unavailable,
    /// A background recovery scan is in progress.
    Scanning,
    /// Explicit recovery is available for this metadata.
    Available(RecoveryMetadata),
    /// The accepted candidate is being re-validated against the current
    /// recovery artifact before it is applied.
    Applying(RecoveryMetadata),
    /// Recovery data exists but is malformed, incomplete, or incompatible.
    Invalid(String),
    /// Recovery data was applied to the editor at this revision.
    Applied {
        /// Recovered project revision.
        revision: u64,
    },
}

/// Owns background autosave and explicit recovery probing.
pub struct AutosaveManager {
    dir: Option<PathBuf>,
    store: Arc<dyn RecoveryStore>,
    slot: BackgroundSlot<AutosaveJob, AutosaveResult>,
    apply_slot: BackgroundSlot<RecoveryApplyJob, RecoveryApplyResult>,
    apply_generation: u64,
    pending_apply: Option<PendingRecoveryApply>,
    artifact_epoch: u64,
    latest_seq: Arc<AtomicU64>,
    next_seq: u64,
    last_requested: Option<(u64, u64)>,
    last_autosaved: Option<(u64, u64)>,
    wrote_recovery: bool,
    status: AutosaveStatus,
    last_error: Option<String>,
    recovery_state: RecoveryState,
    candidate: Option<RecoveryData>,
    recovery_pending_clear: bool,
}

impl Default for AutosaveManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AutosaveManager {
    /// Create a disabled autosave manager (no filesystem access).
    pub fn new() -> Self {
        Self::with_disabled_store(Arc::new(FilesystemRecoveryStore))
    }

    fn with_disabled_store(store: Arc<dyn RecoveryStore>) -> Self {
        Self {
            dir: None,
            store,
            slot: BackgroundSlot::new(run_job, true),
            apply_slot: BackgroundSlot::new(run_recovery_apply_job, false),
            apply_generation: 1,
            pending_apply: None,
            artifact_epoch: 0,
            latest_seq: Arc::new(AtomicU64::new(0)),
            next_seq: 1,
            last_requested: None,
            last_autosaved: None,
            wrote_recovery: false,
            status: AutosaveStatus::Disabled,
            last_error: None,
            recovery_state: RecoveryState::Unavailable,
            candidate: None,
            recovery_pending_clear: false,
        }
    }

    /// Create a manager configured with a recovery directory and the default
    /// filesystem store, starting an asynchronous recovery scan.
    pub fn with_recovery_dir(dir: impl Into<PathBuf>) -> Self {
        let mut manager = Self::new();
        manager.configure(dir);
        manager
    }

    /// Create a manager with an injected recovery store (tests/fault
    /// injection). Starts an asynchronous scan when `dir` is configured.
    pub fn with_store(dir: impl Into<PathBuf>, store: Arc<dyn RecoveryStore>) -> Self {
        let mut manager = Self::with_disabled_store(store);
        manager.configure(dir);
        manager
    }

    /// Enable autosave/recovery for a directory and start scanning existing
    /// recovery data on a background worker.
    pub fn configure(&mut self, dir: impl Into<PathBuf>) {
        self.slot.cancel_queued();
        self.cancel_pending_apply();
        self.artifact_epoch = self.artifact_epoch.wrapping_add(1);
        self.next_seq = self.next_seq.wrapping_add(1);
        self.latest_seq.store(self.next_seq, Ordering::Release);
        self.dir = Some(dir.into());
        self.status = AutosaveStatus::Idle;
        self.last_error = None;
        self.last_requested = None;
        self.last_autosaved = None;
        self.wrote_recovery = false;
        self.candidate = None;
        self.recovery_pending_clear = false;
        self.request_scan();
    }

    /// Disable autosave/recovery.
    pub fn disable(&mut self) {
        self.dir = None;
        self.slot.cancel_queued();
        self.apply_slot.cancel_queued();
        self.cancel_pending_apply();
        self.artifact_epoch = self.artifact_epoch.wrapping_add(1);
        self.next_seq = self.next_seq.wrapping_add(1);
        self.latest_seq.store(self.next_seq, Ordering::Release);
        self.status = AutosaveStatus::Disabled;
        self.recovery_state = RecoveryState::Unavailable;
        self.candidate = None;
        self.last_requested = None;
        self.last_autosaved = None;
        self.wrote_recovery = false;
    }

    /// Configured recovery directory, if enabled.
    pub fn recovery_dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Current autosave status.
    pub fn status(&self) -> &AutosaveStatus {
        &self.status
    }

    /// Whether an autosave write is queued or in progress.
    pub fn is_saving(&self) -> bool {
        matches!(self.status, AutosaveStatus::Saving) || self.slot.is_busy()
    }

    /// Latest autosave/recovery failure.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Latest successfully autosaved `(session_id, revision)`.
    pub fn last_autosaved(&self) -> Option<(u64, u64)> {
        self.last_autosaved
    }

    /// Current recovery availability state.
    pub fn recovery_state(&self) -> &RecoveryState {
        &self.recovery_state
    }

    /// Whether the UI should keep repainting while background work runs.
    pub fn needs_repaint(&self) -> bool {
        self.slot.is_busy() || self.apply_slot.is_busy() || self.pending_apply.is_some()
    }

    /// Whether a recovery candidate is available or still being validated.
    pub fn is_applying_recovery(&self) -> bool {
        self.pending_apply.is_some()
    }

    /// Whether applying recovery would replace unsaved active edits.
    pub fn recovery_requires_confirmation(&self, editor: &EditorState) -> bool {
        editor.is_dirty() && matches!(self.recovery_state, RecoveryState::Available(_))
    }

    fn next_sequence(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.latest_seq.store(seq, Ordering::Release);
        seq
    }

    fn request_scan(&mut self) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        self.recovery_state = RecoveryState::Scanning;
        self.candidate = None;
        let job = AutosaveJob::Scan(ScanJob {
            dir,
            store: Arc::clone(&self.store),
            artifact_epoch: self.artifact_epoch,
        });
        if let Err(error) = self.slot.submit(job) {
            let message = format!("failed to start recovery scan worker: {error}");
            self.recovery_state = RecoveryState::Invalid(message.clone());
            self.last_error = Some(message);
        }
    }

    /// Cancel/clear recovery files after an explicit New/Open project
    /// replacement (but not after applying recovery itself).
    pub fn on_project_replaced(&mut self) {
        // Invalidate any queued/in-flight autosave snapshot from the session
        // being replaced so it cannot publish after the replacement.
        self.slot.cancel_queued();
        self.next_seq = self.next_seq.wrapping_add(1);
        self.latest_seq.store(self.next_seq, Ordering::Release);
        self.last_requested = None;
        self.last_autosaved = None;
        self.wrote_recovery = false;
        if self.pending_apply.take().is_some() {
            self.apply_generation = self.apply_generation.wrapping_add(1);
            self.apply_slot.cancel_queued();
            if let RecoveryState::Applying(metadata) = &self.recovery_state {
                self.recovery_state = RecoveryState::Available(metadata.clone());
            }
        }
        let keep_recovery_probe = matches!(
            self.recovery_state,
            RecoveryState::Scanning | RecoveryState::Available(_) | RecoveryState::Invalid(_)
        );
        if self.dir.is_some() && !keep_recovery_probe {
            self.candidate = None;
            self.recovery_state = RecoveryState::Unavailable;
            self.request_clear();
        }
        if matches!(self.status, AutosaveStatus::Saved { .. }) {
            self.status = AutosaveStatus::Idle;
        }
    }

    fn request_clear(&mut self) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        self.invalidate_candidate_for_artifact_change();
        let seq = self.next_sequence();
        self.recovery_pending_clear = true;
        let job = AutosaveJob::Clear(ClearJob {
            seq,
            dir,
            store: Arc::clone(&self.store),
        });
        if let Err(error) = self.slot.submit(job) {
            let message = format!("failed to start recovery clear worker: {error}");
            self.last_error = Some(message);
        }
    }

    /// Observe the active editor once per frame/control tick.
    ///
    /// Dirty revisions are autosaved once; unchanged clean or already-requested
    /// states are no-ops. Rendering/writing happens on the background worker.
    pub fn observe_editor(&mut self, editor: &EditorState) {
        if self.dir.is_none() {
            self.status = AutosaveStatus::Disabled;
            return;
        }
        let Some(snapshot) = editor.snapshot() else {
            return;
        };
        let key = (snapshot.session_id, snapshot.revision);
        if editor.is_dirty() {
            self.recovery_pending_clear = false;
            if self.last_requested != Some(key) {
                self.last_requested = Some(key);
                self.submit_write(snapshot);
            }
        }
    }

    fn submit_write(&mut self, snapshot: ProjectSnapshot) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        let seq = self.next_sequence();
        let metadata = RecoveryMetadata::for_snapshot(&snapshot);
        let job = AutosaveJob::Write(Box::new(WriteJob {
            seq,
            dir,
            store: Arc::clone(&self.store),
            metadata,
            project: snapshot.project,
            assets: snapshot.assets,
            latest_seq: Arc::clone(&self.latest_seq),
        }));
        match self.slot.submit(job) {
            Ok(_) => {
                self.status = AutosaveStatus::Saving;
                self.last_error = None;
            }
            Err(error) => {
                let message = format!("failed to start autosave worker: {error}");
                self.status = AutosaveStatus::Failed(message.clone());
                self.last_error = Some(message);
            }
        }
    }

    /// Notify autosave that a package Save succeeded. When the editor is clean,
    /// the recovery file is cleared off-thread; newer unsaved edits keep
    /// recovery data alive.
    pub fn on_save_success(&mut self, editor: &EditorState) {
        if self.dir.is_none() {
            return;
        }
        if !editor.is_dirty() && !self.recovery_pending_clear {
            self.wrote_recovery = false;
            self.last_requested = Some((editor.session_id(), editor.revision().unwrap_or(0)));
            self.request_clear();
            self.status = AutosaveStatus::Idle;
        }
    }

    /// Request explicit recovery of the currently displayed candidate.
    ///
    /// The candidate is re-validated against the current recovery artifact on
    /// a background worker before it is applied. When the active session has
    /// unsaved changes, `confirm_replace_dirty` must be `true` (the UI asks the
    /// user first); otherwise this returns an error and preserves both the
    /// current session and the candidate.
    pub fn request_apply_recovery(
        &mut self,
        editor: &EditorState,
        confirm_replace_dirty: bool,
    ) -> Result<(), String> {
        if editor.is_dirty() && !confirm_replace_dirty {
            return Err(
                "active project has unsaved changes; explicit confirmation is required".to_owned(),
            );
        }
        if self.pending_apply.is_some() {
            return Err("recovery validation is already in progress".to_owned());
        }
        let Some(candidate) = self.candidate.as_ref() else {
            return Err("no recovery data is available".to_owned());
        };
        if !matches!(
            &self.recovery_state,
            RecoveryState::Available(metadata) if metadata == &candidate.metadata
        ) {
            return Err("no current validated recovery candidate is available".to_owned());
        }
        let Some(dir) = self.dir.clone() else {
            return Err("recovery is not configured".to_owned());
        };
        let metadata = candidate.metadata.clone();
        let expected_artifact_id = candidate.artifact_id;
        self.apply_generation = self.apply_generation.wrapping_add(1);
        let generation = self.apply_generation;
        let processing_metadata = metadata.clone();
        let pending = PendingRecoveryApply {
            generation,
            expected_metadata: metadata.clone(),
            expected_artifact_id,
            artifact_epoch: self.artifact_epoch,
            editor_session_id: editor.session_id(),
            editor_revision: editor.revision(),
        };
        self.pending_apply = Some(pending);
        self.recovery_state = RecoveryState::Applying(metadata.clone());
        self.last_error = None;
        let job = RecoveryApplyJob {
            generation,
            dir,
            store: Arc::clone(&self.store),
        };
        match self.apply_slot.submit(job) {
            Ok(_) => Ok(()),
            Err(error) => {
                self.pending_apply = None;
                self.recovery_state = RecoveryState::Available(processing_metadata);
                Err(format!(
                    "failed to start recovery validation worker: {error}"
                ))
            }
        }
    }

    /// Poll background autosave/recovery work and apply a validated recovery
    /// candidate to `editor` when it is still current.
    pub fn poll_with_editor(
        &mut self,
        editor: &mut EditorState,
    ) -> Option<Result<OpenOutcome, String>> {
        self.poll(editor);
        self.poll_recovery_apply(editor)
    }

    /// Poll background autosave/recovery work, applying status updates only for
    /// the current session/revision.
    pub fn poll(&mut self, editor: &EditorState) {
        loop {
            match self.slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    let message = "background autosave/recovery worker failed".to_owned();
                    if matches!(self.recovery_state, RecoveryState::Scanning) {
                        self.recovery_state = RecoveryState::Invalid(message.clone());
                    }
                    if matches!(self.status, AutosaveStatus::Saving) {
                        self.status = AutosaveStatus::Failed(message.clone());
                    }
                    self.last_error = Some(message);
                }
                SlotPoll::Ready(result) => self.handle_result(result, editor),
            }
        }
    }

    fn poll_recovery_apply(
        &mut self,
        editor: &mut EditorState,
    ) -> Option<Result<OpenOutcome, String>> {
        loop {
            match self.apply_slot.poll() {
                SlotPoll::Pending => break,
                SlotPoll::Panicked => {
                    if let Some(pending) = self.pending_apply.take() {
                        self.restore_candidate_after_apply_failure(&pending);
                        let message = "recovery validation worker terminated unexpectedly";
                        self.last_error = Some(message.to_owned());
                        return Some(Err(message.to_owned()));
                    }
                }
                SlotPoll::Ready(result) => {
                    let Some(pending) = self.pending_apply.as_ref() else {
                        continue;
                    };
                    if pending.generation != result.generation {
                        continue;
                    }
                    let pending = self.pending_apply.take().expect("matched pending apply");
                    return Some(self.finish_recovery_apply(pending, result.scan, editor));
                }
            }
        }
        None
    }

    fn finish_recovery_apply(
        &mut self,
        pending: PendingRecoveryApply,
        scan: RecoveryScan,
        editor: &mut EditorState,
    ) -> Result<OpenOutcome, String> {
        let project_changed = editor.session_id() != pending.editor_session_id
            || editor.revision() != pending.editor_revision;
        let epoch_changed = self.artifact_epoch != pending.artifact_epoch;
        match scan {
            RecoveryScan::Valid(data) => {
                let metadata = data.metadata.clone();
                let artifact_id = data.artifact_id;
                let same_candidate = !epoch_changed
                    && artifact_id == pending.expected_artifact_id
                    && metadata == pending.expected_metadata
                    && self.candidate.as_ref().is_some_and(|candidate| {
                        candidate.artifact_id == artifact_id && candidate.metadata == metadata
                    });
                if !same_candidate {
                    self.candidate = Some(*data);
                    self.recovery_state = RecoveryState::Available(metadata);
                    let message =
                        "recovery data changed since it was scanned; candidate refreshed and requires confirmation again"
                            .to_owned();
                    self.last_error = Some(message.clone());
                    return Err(message);
                }
                if project_changed {
                    // Validate/refresh candidate metadata but preserve newer
                    // active work instead of replacing it.
                    self.candidate = Some(*data);
                    self.recovery_state = RecoveryState::Available(pending.expected_metadata);
                    let message =
                        "active project changed while recovery was validating; recovery was not applied"
                            .to_owned();
                    self.last_error = Some(message.clone());
                    return Err(message);
                }
                self.apply_validated_recovery_data(editor, *data)
            }
            RecoveryScan::Missing => {
                self.candidate = None;
                self.recovery_state = RecoveryState::Unavailable;
                let message = "recovery data is no longer available".to_owned();
                self.last_error = Some(message.clone());
                Err(message)
            }
            RecoveryScan::Invalid(message) => {
                self.candidate = None;
                self.recovery_state = RecoveryState::Invalid(message.clone());
                let error = format!("recovery validation failed: {message}");
                self.last_error = Some(error.clone());
                Err(error)
            }
        }
    }

    fn restore_candidate_after_apply_failure(&mut self, pending: &PendingRecoveryApply) {
        if self
            .candidate
            .as_ref()
            .is_some_and(|candidate| candidate.metadata == pending.expected_metadata)
        {
            self.recovery_state = RecoveryState::Available(pending.expected_metadata.clone());
        } else {
            self.candidate = None;
            self.recovery_state = RecoveryState::Unavailable;
        }
    }

    fn apply_validated_recovery_data(
        &mut self,
        editor: &mut EditorState,
        data: RecoveryData,
    ) -> Result<OpenOutcome, String> {
        let metadata = data.metadata.clone();
        let original_source = metadata.source_path.clone();
        match editor.restore_recovered(
            data.store,
            data.loaded,
            metadata.saved_revision,
            original_source,
        ) {
            Ok(outcome) => {
                // Any pre-recovery autosave snapshot belongs to the replaced
                // session; invalidate it so it cannot publish over recovery.
                self.slot.cancel_queued();
                self.next_seq = self.next_seq.wrapping_add(1);
                self.latest_seq.store(self.next_seq, Ordering::Release);
                self.candidate = None;
                self.recovery_state = RecoveryState::Applied {
                    revision: outcome.revision,
                };
                self.last_requested = Some((editor.session_id(), outcome.revision));
                self.last_autosaved = Some((editor.session_id(), outcome.revision));
                self.wrote_recovery = true;
                self.status = AutosaveStatus::Idle;
                self.last_error = None;
                Ok(outcome)
            }
            Err(error) => {
                let message = format!("Recovery failed: {error}");
                self.candidate = None;
                self.recovery_state = RecoveryState::Invalid(message.clone());
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    fn cancel_pending_apply(&mut self) {
        self.apply_generation = self.apply_generation.wrapping_add(1);
        self.pending_apply = None;
    }

    fn invalidate_candidate_for_artifact_change(&mut self) {
        self.artifact_epoch = self.artifact_epoch.wrapping_add(1);
        self.apply_generation = self.apply_generation.wrapping_add(1);
        self.apply_slot.cancel_queued();
        self.pending_apply = None;
        self.candidate = None;
        self.recovery_state = RecoveryState::Unavailable;
    }

    /// Explicitly discard/reject available recovery data.
    pub fn discard_recovery(&mut self) {
        self.cancel_pending_apply();
        self.candidate = None;
        self.recovery_state = RecoveryState::Unavailable;
        self.last_error = None;
        if self.dir.is_some() {
            self.wrote_recovery = false;
            self.request_clear();
            self.status = AutosaveStatus::Idle;
        }
    }

    fn handle_result(&mut self, result: AutosaveResult, editor: &EditorState) {
        match result {
            AutosaveResult::Write {
                seq,
                session_id,
                revision,
                outcome,
            } => {
                if seq != self.latest_seq.load(Ordering::Acquire) {
                    return;
                }
                match outcome {
                    Ok(RecoveryWriteOutcome::Written(_receipt)) => {
                        self.wrote_recovery = true;
                        self.last_autosaved = Some((session_id, revision));
                        self.last_error = None;
                        let still_current = editor.session_id() == session_id
                            && editor.revision() == Some(revision);
                        if still_current && editor.is_dirty() {
                            self.status = AutosaveStatus::Saved { revision };
                        } else if !self.slot.is_busy() {
                            self.status = AutosaveStatus::Idle;
                        }
                        // The underlying artifact changed: any previously
                        // displayed recovery candidate is stale.
                        self.invalidate_candidate_for_artifact_change();
                    }
                    Ok(RecoveryWriteOutcome::Stale) => {
                        // A newer request superseded this write; if no newer
                        // work remains queued, keep the previous valid file.
                        if !self.slot.is_busy() {
                            self.status = AutosaveStatus::Idle;
                        }
                    }
                    Err(message) => {
                        self.status = AutosaveStatus::Failed(message.clone());
                        self.last_error = Some(message);
                    }
                }
            }
            AutosaveResult::Clear { seq, outcome } => {
                if seq != self.latest_seq.load(Ordering::Acquire) {
                    return;
                }
                self.recovery_pending_clear = false;
                match outcome {
                    Ok(()) => {
                        self.last_error = None;
                        self.candidate = None;
                        if !matches!(self.recovery_state, RecoveryState::Scanning)
                            && !matches!(self.recovery_state, RecoveryState::Applied { .. })
                        {
                            self.recovery_state = RecoveryState::Unavailable;
                        }
                        if !self.wrote_recovery {
                            self.status = AutosaveStatus::Idle;
                        }
                    }
                    Err(message) => {
                        self.last_error = Some(message);
                        if matches!(self.status, AutosaveStatus::Idle) {
                            self.status =
                                AutosaveStatus::Failed(self.last_error.clone().unwrap_or_default());
                        }
                    }
                }
            }
            AutosaveResult::Scan {
                artifact_epoch,
                scan,
            } => {
                if artifact_epoch != self.artifact_epoch {
                    return;
                }
                match scan {
                    RecoveryScan::Missing => {
                        self.candidate = None;
                        self.recovery_state = RecoveryState::Unavailable;
                    }
                    RecoveryScan::Valid(data) => {
                        let metadata = data.metadata.clone();
                        self.candidate = Some(*data);
                        self.recovery_state = RecoveryState::Available(metadata);
                    }
                    RecoveryScan::Invalid(message) => {
                        self.candidate = None;
                        self.recovery_state = RecoveryState::Invalid(message);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn interrupted_atomic_commit_preserves_previous_recovery_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RECOVERY_FILE);
        assert!(write_atomic_checked(&path, b"previous-valid", || Ok(true)).unwrap());
        let error = write_atomic_checked(&path, b"new-partial", || {
            Err(io::Error::other("simulated interruption before commit"))
        })
        .unwrap_err();
        assert!(error.to_string().contains("simulated interruption"));
        assert_eq!(fs::read(&path).unwrap(), b"previous-valid");
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(entries.len(), 1, "temporary artifact must be cleaned up");
    }

    #[test]
    fn stale_atomic_commit_discards_partial_write_without_replacing_previous() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RECOVERY_FILE);
        assert!(write_atomic_checked(&path, b"previous-valid", || Ok(true)).unwrap());
        assert!(!write_atomic_checked(&path, b"stale-new", || Ok(false)).unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"previous-valid");
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(
            entries.len(),
            1,
            "stale temporary artifact must be cleaned up"
        );
    }
}
