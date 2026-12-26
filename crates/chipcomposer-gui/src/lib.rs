//! ChipComposer internal Beta GUI prototype.
//!
//! The GUI is a leaf: it consumes the headless `nes-domain` transaction and
//! native persistence APIs, owns only view/selection/workspace state, and does
//! not compile, render, or play audio. See
//! `docs/implementation/beta-gui-framework-spike-report.md` for the current
//! framework evaluation and limitations.

#![forbid(unsafe_code)]

pub mod app;
pub mod editor;
pub mod new_project;
pub mod piano_roll;
pub mod tracker;
pub mod workspace;

pub use app::{AppState, PanelsState, UiSettings, render_app};
pub use editor::{
    BETA_DRIVER_ID, BETA_DRIVER_VERSION, EditorError, EditorState, StatusKind, StatusMessage,
    beta_driver_provider, beta_driver_ref,
};
pub use piano_roll::PianoRollState;
pub use tracker::TrackerState;
pub use workspace::{PanelTab, WorkspaceLayout};
