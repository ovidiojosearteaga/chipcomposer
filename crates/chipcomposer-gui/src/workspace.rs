//! Bounded workspace-layout persistence and reset for the provisional dock candidate.
//!
//! The layout is application state, not project data. The internal JSON cache is
//! deliberately provisional: it evaluates `egui_dock` serialization and does not
//! establish the final application-settings format (still proposed as TOML).

use std::fmt;
use std::path::{Path, PathBuf};

use eframe::egui::Rect;
use egui_dock::{DockState, Node, NodeIndex};
use serde::{Deserialize, Serialize};

/// Dockable workspace panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelTab {
    /// Song/section/order matrix and pattern actions.
    Arrangement,
    /// Accessible pitch-by-time piano roll for the active channel pattern.
    PianoRoll,
    /// Virtualized five-channel tracker.
    Tracker,
    /// Selected cell/project/instrument information.
    Inspector,
    /// Command-result diagnostics.
    Diagnostics,
}

impl PanelTab {
    /// All panels in default-tab order.
    pub const ALL: [Self; 5] = [
        Self::Arrangement,
        Self::PianoRoll,
        Self::Tracker,
        Self::Inspector,
        Self::Diagnostics,
    ];

    /// Tab title.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Arrangement => "Arrangement",
            Self::PianoRoll => "Piano Roll",
            Self::Tracker => "Tracker",
            Self::Inspector => "Inspector",
            Self::Diagnostics => "Diagnostics",
        }
    }
}

/// Load/save failure for the bounded workspace layout cache.
#[derive(Debug)]
#[non_exhaustive]
pub enum LayoutError {
    /// Filesystem failure.
    Io(std::io::Error),
    /// Serialization/deserialization failure.
    Json(serde_json::Error),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "workspace layout I/O error: {error}"),
            Self::Json(error) => write!(formatter, "workspace layout JSON error: {error}"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<std::io::Error> for LayoutError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for LayoutError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// Serializable dock layout.
#[derive(Debug, Clone)]
pub struct WorkspaceLayout {
    /// Dock tree state.
    pub dock: DockState<PanelTab>,
}

impl Default for WorkspaceLayout {
    fn default() -> Self {
        Self::default_layout()
    }
}

impl WorkspaceLayout {
    /// Construct the default five-panel layout with the piano roll as the
    /// primary editor and the tracker and diagnostics kept visible below.
    pub fn default_layout() -> Self {
        let mut dock = DockState::new(vec![PanelTab::PianoRoll]);
        let main = dock.main_surface_mut();
        let [center_after_left, _arrangement] =
            main.split_left(NodeIndex::root(), 0.22, vec![PanelTab::Arrangement]);
        let [center_after_right, _inspector] =
            main.split_right(center_after_left, 0.76, vec![PanelTab::Inspector]);
        let [_piano_roll, bottom] =
            main.split_below(center_after_right, 0.74, vec![PanelTab::Tracker]);
        let [_tracker, _diagnostics] = main.split_right(bottom, 0.5, vec![PanelTab::Diagnostics]);
        Self { dock }
    }

    /// Reset to the default four-panel layout.
    pub fn reset(&mut self) {
        *self = Self::default_layout();
    }

    /// Serialize the bounded layout to JSON.
    ///
    /// `egui_dock` stores `Rect::NOTHING` (`INFINITY`) in unrendered nodes;
    /// serde_json cannot represent non-finite floats. We normalize frame-local
    /// rectangles before serializing because egui_dock recomputes them on draw.
    pub fn to_json(&self) -> Result<String, LayoutError> {
        let mut dock = self.dock.clone();
        for (_, node) in dock.iter_all_nodes_mut() {
            match node {
                Node::Leaf(leaf) => {
                    leaf.rect = Rect::ZERO;
                    leaf.viewport = Rect::ZERO;
                    leaf.scroll = 0.0;
                }
                Node::Horizontal(split) | Node::Vertical(split) => {
                    split.rect = Rect::ZERO;
                }
                Node::Empty => {}
            }
        }
        Ok(serde_json::to_string_pretty(&dock)?)
    }

    /// Restore a layout from JSON, falling back to an error without mutating self.
    pub fn from_json(text: &str) -> Result<Self, LayoutError> {
        let dock: DockState<PanelTab> = serde_json::from_str(text)?;
        Ok(Self { dock })
    }

    /// Save the small provisional layout cache directly.
    ///
    /// Unlike project saves, this cache does not use atomic replacement;
    /// corrupt or interrupted cache content falls back to the default layout
    /// on load and is not project data.
    pub fn save_file(&self, path: &Path) -> Result<(), LayoutError> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        let text = self.to_json()?;
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Load a layout from a file.
    pub fn load_file(path: &Path) -> Result<Self, LayoutError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_json(&text)
    }
}

/// Default internal Beta layout-cache path.
///
/// Override with `CHIPCOMPOSER_BETA_LAYOUT`. This is a provisional spike cache,
/// not the approved application-settings format.
pub fn default_layout_path() -> PathBuf {
    if let Some(path) = std::env::var_os("CHIPCOMPOSER_BETA_LAYOUT") {
        return PathBuf::from(path);
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg)
            .join("chipcomposer")
            .join("beta-workspace-layout.json");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("chipcomposer")
            .join("beta-workspace-layout.json");
    }
    PathBuf::from("chipcomposer-beta-workspace-layout.json")
}
