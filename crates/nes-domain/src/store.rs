//! In-memory and file-backed [`ProjectStore`] implementations.

use std::path::PathBuf;

use crate::codec::{ProjectCodec, ProjectLoadError, ProjectSaveError};
use crate::persistence::{LoadSource, LoadedProject, ProjectStore, SaveReceipt, SaveTarget};

/// Memory-backed store for GUI/domain tests and in-process persistence.
///
/// The store keeps the last encoded package so callers can inspect or forward it
/// without touching the filesystem. Assets stay in the codec between load and
/// save.
#[derive(Debug, Default, Clone)]
pub struct MemoryProjectStore {
    codec: ProjectCodec,
    package: Option<Vec<u8>>,
    content_hash: Option<[u8; 32]>,
}

impl MemoryProjectStore {
    /// Create an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an asset by portable package-relative path.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), ProjectSaveError> {
        self.codec.insert_asset(path, bytes)
    }

    /// Look up a loaded or inserted asset.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.codec.asset(path)
    }

    /// Last package produced by [`ProjectStore::save`].
    pub fn package_bytes(&self) -> Option<&[u8]> {
        self.package.as_deref()
    }

    /// Last semantic content hash produced by [`ProjectStore::save`].
    pub fn content_hash(&self) -> Option<[u8; 32]> {
        self.content_hash
    }
}

impl ProjectStore for MemoryProjectStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedProject, ProjectLoadError> {
        let bytes = read_source(source)?;
        self.codec.decode(&bytes)
    }

    fn save(
        &mut self,
        project: &crate::project::Project,
        target: SaveTarget,
    ) -> Result<SaveReceipt, ProjectSaveError> {
        let encoded = self.codec.encode(project)?;
        let receipt = match target {
            SaveTarget::Memory => save_receipt(&encoded),
            SaveTarget::File(path) => self.codec.write_encoded_atomic(&encoded, &path)?,
        };
        self.content_hash = Some(encoded.content_hash);
        self.package = Some(encoded.bytes);
        Ok(receipt)
    }
}

/// File-backed store using atomic whole-package replacement.
#[derive(Debug, Default, Clone)]
pub struct FileProjectStore {
    codec: ProjectCodec,
    package: Option<Vec<u8>>,
    content_hash: Option<[u8; 32]>,
}

impl FileProjectStore {
    /// Create an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an asset by portable package-relative path.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), ProjectSaveError> {
        self.codec.insert_asset(path, bytes)
    }

    /// Look up a loaded or inserted asset.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.codec.asset(path)
    }

    /// Last encoded package cache from an in-memory save.
    pub fn package_bytes(&self) -> Option<&[u8]> {
        self.package.as_deref()
    }

    /// Last semantic content hash produced by [`ProjectStore::save`].
    pub fn content_hash(&self) -> Option<[u8; 32]> {
        self.content_hash
    }

    /// Convenience path save.
    pub fn save_file(
        &mut self,
        project: &crate::project::Project,
        path: impl Into<PathBuf>,
    ) -> Result<SaveReceipt, ProjectSaveError> {
        self.save(project, SaveTarget::file(path))
    }

    /// Convenience path load.
    pub fn load_file(
        &mut self,
        path: impl Into<PathBuf>,
    ) -> Result<LoadedProject, ProjectLoadError> {
        self.load(LoadSource::file(path))
    }
}

impl ProjectStore for FileProjectStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedProject, ProjectLoadError> {
        let bytes = read_source(source)?;
        self.codec.decode(&bytes)
    }

    fn save(
        &mut self,
        project: &crate::project::Project,
        target: SaveTarget,
    ) -> Result<SaveReceipt, ProjectSaveError> {
        let encoded = self.codec.encode(project)?;
        let receipt = match target {
            SaveTarget::Memory => save_receipt(&encoded),
            SaveTarget::File(path) => self.codec.write_encoded_atomic(&encoded, &path)?,
        };
        self.content_hash = Some(encoded.content_hash);
        self.package = Some(encoded.bytes);
        Ok(receipt)
    }
}

fn read_source(source: LoadSource) -> Result<Vec<u8>, ProjectLoadError> {
    match source {
        LoadSource::Bytes(bytes) => Ok(bytes),
        LoadSource::File(path) => Ok(std::fs::read(path)?),
    }
}

fn save_receipt(encoded: &crate::codec::EncodedProject) -> SaveReceipt {
    SaveReceipt {
        bytes_written: encoded.bytes.len() as u64,
        content_hash: encoded.content_hash,
    }
}
