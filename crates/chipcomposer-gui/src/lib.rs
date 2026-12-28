//! ChipComposer internal Beta GUI prototype.
//!
//! The GUI is a leaf: it consumes the headless `nes-domain` transaction and
//! native persistence APIs, owns only view/selection/workspace state, and does
//! not compile, render, or play audio. See
//! `docs/implementation/beta-gui-framework-spike-report.md` for the current
//! framework evaluation and limitations.

#![forbid(unsafe_code)]

pub mod app;
pub mod autosave;
mod background;
pub mod editor;
pub mod new_project;
pub mod piano_roll;
pub mod playback;
pub mod project_io;
pub mod tracker;
pub mod workspace;

pub use app::{AppState, PanelsState, UiSettings, render_app};
pub use autosave::{
    AutosaveManager, AutosaveStatus, FilesystemRecoveryStore, RecoveryData, RecoveryMetadata,
    RecoveryScan, RecoveryState, RecoveryStore, RecoveryWriteOutcome, default_recovery_dir,
};
pub use editor::{
    BETA_DRIVER_ID, BETA_DRIVER_VERSION, EditorError, EditorState, ProjectSnapshot, StatusKind,
    StatusMessage, beta_driver_provider, beta_driver_ref,
};
pub use piano_roll::PianoRollState;
pub use playback::{
    CompileSummary, DEFAULT_MOCK_SAMPLE_RATE, DeviceHandle, DeviceOpener, DeviceRecovery,
    DeviceStatus, PLAYBACK_RENDERING_MODE, PlaybackError, PlaybackManager, PlaybackNotification,
};
pub use project_io::{EditorJobCompletion, EditorJobs};
pub use tracker::TrackerState;
pub use workspace::{PanelTab, WorkspaceLayout};
