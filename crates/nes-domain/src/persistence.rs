//! Persistence boundary shared by domain consumers and GUI/background jobs.
//!
//! [`ProjectStore`] is the intended headless persistence boundary for loading
//! and saving native projects; its stable scope is proposed for owner review and
//! is not frozen. The concrete [`crate::ProjectCodec`] remains provisional;
//! memory and file stores are provided here. A future asset store can implement
//! the same trait without changing the project document.

use std::path::PathBuf;

use crate::codec::{ProjectLoadError, ProjectSaveError};
use crate::migration::MigrationReport;
use crate::project::Project;
use crate::validation::Diagnostic;

/// Where a project is loaded from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadSource {
    /// A complete package already held in memory.
    Bytes(Vec<u8>),
    /// A native `.chipcomposer` package on disk.
    File(PathBuf),
}

impl LoadSource {
    /// Construct a byte source.
    pub fn bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self::Bytes(bytes.into())
    }

    /// Construct a file source.
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File(path.into())
    }
}

/// Where a project is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveTarget {
    /// Keep the encoded package in the store so tests and in-process callers
    /// can retrieve it without touching the filesystem.
    Memory,
    /// Atomically replace a native `.chipcomposer` package on disk.
    File(PathBuf),
}

impl SaveTarget {
    /// Construct a file target.
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File(path.into())
    }
}

/// Result of loading a package.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedProject {
    /// Parsed canonical project.
    pub project: Project,
    /// Migration details when an older schema was upgraded.
    pub migration: Option<MigrationReport>,
    /// Non-blocking diagnostics produced by load-time validation.
    pub warnings: Vec<Diagnostic>,
}

/// Receipt for a successful save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveReceipt {
    /// Number of package bytes produced.
    pub bytes_written: u64,
    /// Semantic content hash (not compressed ZIP bytes).
    pub content_hash: [u8; 32],
}

/// Headless project load/save boundary.
///
/// Implementations own their asset cache. Load is all-or-nothing: a failed load
/// must not discard or replace previously loaded assets, and a failed save must
/// not publish a partial target.
pub trait ProjectStore {
    /// Load one complete package.
    fn load(&mut self, source: LoadSource) -> Result<LoadedProject, ProjectLoadError>;

    /// Validate, encode, and save one complete project.
    fn save(
        &mut self,
        project: &Project,
        target: SaveTarget,
    ) -> Result<SaveReceipt, ProjectSaveError>;
}
