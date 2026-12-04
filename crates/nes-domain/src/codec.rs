//! Native `.chipcomposer` package codec.
//!
//! The package is a ZIP containing `manifest.json`, `project.json`, referenced
//! asset bytes, and `checksums.sha256`. Loading verifies format versions, path
//! safety, resource limits, checksums, and structural integrity before returning
//! a project. Saving is atomic for file targets on the current platform.
//!
//! Asset bytes are supplied and returned through [`ProjectCodec`]. A future
//! file-backed asset store can implement the same persistence contract without
//! changing the project document.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub use crate::migration::MigrationReport;
use crate::migration::{MigrationError, migrate_value};
pub use crate::persistence::{LoadedProject, SaveReceipt};
use crate::project::Project;
use crate::validation::{ValidationReport, validate_integrity};

const FORMAT: &str = "chipcomposer-project";
const FORMAT_VERSION: u32 = 1;
const MANIFEST_FILE: &str = "manifest.json";
const PROJECT_FILE: &str = "project.json";
const CHECKSUMS_FILE: &str = "checksums.sha256";
const MAX_ENTRIES: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
const MAX_COMPRESSION_RATIO: u64 = 1000;

/// A successfully encoded package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedProject {
    /// Complete ZIP bytes.
    pub bytes: Vec<u8>,
    /// Semantic content hash (not compressed ZIP bytes).
    pub content_hash: [u8; 32],
}

/// In-memory asset store plus package codec.
#[derive(Debug, Default, Clone)]
pub struct ProjectCodec {
    assets: BTreeMap<String, Vec<u8>>,
}

impl ProjectCodec {
    /// Create an empty codec.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an asset by portable package-relative path.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), ProjectSaveError> {
        let path = path.into();
        if validate_asset_path(&path).is_err() {
            return Err(ProjectSaveError::UnsafeAssetPath { path });
        }
        self.assets.insert(path, bytes);
        Ok(())
    }

    /// Look up an asset by path.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.assets.get(path).map(Vec::as_slice)
    }

    /// All known assets.
    pub fn assets(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.assets
    }

    /// Encode a project and its referenced assets as a deterministic package.
    pub fn encode(&self, project: &Project) -> Result<EncodedProject, ProjectSaveError> {
        let report = validate_integrity(project);
        if !report.is_valid() {
            return Err(ProjectSaveError::InvalidProject { report });
        }

        let project_json = serde_json::to_vec_pretty(project)?;
        let referenced = referenced_assets(project).map_err(ProjectSaveError::from)?;

        let mut checksums = BTreeMap::new();
        checksums.insert(PROJECT_FILE.to_owned(), sha256(&project_json));
        for (path, declared) in referenced {
            let bytes = self
                .assets
                .get(&path)
                .ok_or_else(|| ProjectSaveError::MissingAsset { path: path.clone() })?;
            let computed = sha256(bytes);
            if !declared.eq_ignore_ascii_case(&hex::encode(computed)) {
                return Err(ProjectSaveError::AssetHashMismatch {
                    path,
                    declared,
                    computed: hex::encode(computed),
                });
            }
            checksums.insert(path, computed);
        }

        let checksum_text = checksums
            .iter()
            .map(|(path, hash)| format!("{}  {}\n", hex::encode(hash), path))
            .collect::<String>();
        let manifest = Manifest {
            format: FORMAT.to_owned(),
            format_version: FORMAT_VERSION,
            minimum_reader_version: FORMAT_VERSION,
            created_by: format!("ChipComposer {}", env!("CARGO_PKG_VERSION")),
            project_file: PROJECT_FILE.to_owned(),
            extensions: Vec::new(),
        };
        let manifest_json = serde_json::to_vec_pretty(&manifest)?;

        let mut cursor = Cursor::new(Vec::new());
        {
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .last_modified_time(zip::DateTime::default());
            let mut writer = ZipWriter::new(&mut cursor);
            writer.start_file(MANIFEST_FILE, options)?;
            writer.write_all(&manifest_json)?;
            writer.start_file(PROJECT_FILE, options)?;
            writer.write_all(&project_json)?;
            for path in checksums.keys() {
                if path == PROJECT_FILE {
                    continue;
                }
                let bytes = self
                    .assets
                    .get(path)
                    .ok_or_else(|| ProjectSaveError::MissingAsset { path: path.clone() })?;
                writer.start_file(path, options)?;
                writer.write_all(bytes)?;
            }
            writer.start_file(CHECKSUMS_FILE, options)?;
            writer.write_all(checksum_text.as_bytes())?;
            writer.finish()?;
        }

        let bytes = cursor.into_inner();
        let content_hash = semantic_hash(&project_json, &checksums);
        Ok(EncodedProject {
            bytes,
            content_hash,
        })
    }

    /// Decode a package, replacing the codec's asset map.
    pub fn decode(&mut self, bytes: &[u8]) -> Result<LoadedProject, ProjectLoadError> {
        let mut assets = BTreeMap::<String, Vec<u8>>::new();
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        if archive.len() > MAX_ENTRIES {
            return Err(ProjectLoadError::TooManyEntries {
                count: archive.len(),
            });
        }

        let mut entries = BTreeMap::<String, Vec<u8>>::new();
        let mut folded_names = BTreeSet::new();
        let mut total_bytes = 0u64;
        for index in 0..archive.len() {
            let entry = archive.by_index(index)?;
            let name = entry
                .name()
                .map_err(|_| ProjectLoadError::MalformedEntryName)?
                .into_owned();
            if validate_asset_path(&name).is_err() {
                return Err(ProjectLoadError::UnsafeAssetPath { path: name });
            }
            if entry.is_symlink() {
                return Err(ProjectLoadError::SymlinkEntry { path: name });
            }
            if !folded_names.insert(name.to_ascii_lowercase()) {
                return Err(ProjectLoadError::CaseCollidingEntry { path: name });
            }
            if entries.contains_key(&name) {
                return Err(ProjectLoadError::DuplicateEntry { path: name });
            }
            let declared_size = entry.size();
            if declared_size > MAX_ENTRY_BYTES {
                return Err(ProjectLoadError::TooLarge);
            }
            let compressed_size = entry.compressed_size();
            if declared_size > 0
                && (compressed_size == 0
                    || declared_size > compressed_size.saturating_mul(MAX_COMPRESSION_RATIO))
            {
                return Err(ProjectLoadError::SuspiciousCompressionRatio { path: name });
            }
            // Do not trust the declared uncompressed size: cap the actual
            // decompressed read as well, so a crafted header cannot force an
            // unbounded allocation.
            let mut limited = entry.take(MAX_ENTRY_BYTES + 1);
            let mut data = Vec::with_capacity(declared_size as usize);
            limited.read_to_end(&mut data)?;
            if data.len() as u64 > MAX_ENTRY_BYTES {
                return Err(ProjectLoadError::TooLarge);
            }
            total_bytes = total_bytes
                .checked_add(data.len() as u64)
                .ok_or(ProjectLoadError::TooLarge)?;
            if total_bytes > MAX_TOTAL_BYTES {
                return Err(ProjectLoadError::TooLarge);
            }
            entries.insert(name, data);
        }

        let manifest_bytes =
            entries
                .get(MANIFEST_FILE)
                .ok_or_else(|| ProjectLoadError::MissingEntry {
                    path: MANIFEST_FILE.to_owned(),
                })?;
        let manifest: Manifest = serde_json::from_slice(manifest_bytes)?;
        if manifest.format != FORMAT {
            return Err(ProjectLoadError::UnsupportedFormat {
                format: manifest.format,
            });
        }
        if manifest.minimum_reader_version > FORMAT_VERSION {
            return Err(ProjectLoadError::UpgradeRequired {
                minimum_reader_version: manifest.minimum_reader_version,
                reader_version: FORMAT_VERSION,
            });
        }
        if manifest.format_version > FORMAT_VERSION {
            return Err(ProjectLoadError::FutureVersion {
                format_version: manifest.format_version,
                reader_version: FORMAT_VERSION,
            });
        }
        if manifest.project_file != PROJECT_FILE {
            return Err(ProjectLoadError::UnsupportedProjectFile {
                path: manifest.project_file,
            });
        }

        let project_bytes =
            entries
                .get(PROJECT_FILE)
                .ok_or_else(|| ProjectLoadError::MissingEntry {
                    path: PROJECT_FILE.to_owned(),
                })?;
        let (project, migration) = if manifest.format_version == FORMAT_VERSION {
            (serde_json::from_slice(project_bytes)?, None)
        } else {
            let value: serde_json::Value = serde_json::from_slice(project_bytes)?;
            let (value, migration) = migrate_value(value, manifest.format_version, FORMAT_VERSION)?;
            (serde_json::from_value(value)?, migration)
        };

        let checksum_bytes =
            entries
                .get(CHECKSUMS_FILE)
                .ok_or_else(|| ProjectLoadError::MissingEntry {
                    path: CHECKSUMS_FILE.to_owned(),
                })?;
        let checksums = parse_checksums(checksum_bytes)?;

        let project_expected =
            checksums
                .get(PROJECT_FILE)
                .ok_or_else(|| ProjectLoadError::MissingChecksum {
                    path: PROJECT_FILE.to_owned(),
                })?;
        let project_actual = sha256(project_bytes);
        if project_expected != &project_actual {
            return Err(ProjectLoadError::ChecksumMismatch {
                path: PROJECT_FILE.to_owned(),
                expected: hex::encode(project_expected),
                actual: hex::encode(project_actual),
            });
        }

        let referenced = referenced_assets(&project).map_err(ProjectLoadError::from)?;
        for (path, declared) in &referenced {
            let asset_bytes = entries
                .get(path)
                .ok_or_else(|| ProjectLoadError::MissingEntry { path: path.clone() })?;
            let expected = checksums
                .get(path)
                .ok_or_else(|| ProjectLoadError::MissingChecksum { path: path.clone() })?;
            let actual = sha256(asset_bytes);
            if expected != &actual {
                return Err(ProjectLoadError::ChecksumMismatch {
                    path: path.clone(),
                    expected: hex::encode(expected),
                    actual: hex::encode(actual),
                });
            }
            if !declared.eq_ignore_ascii_case(&hex::encode(actual)) {
                return Err(ProjectLoadError::AssetHashMismatch {
                    path: path.clone(),
                    declared: declared.clone(),
                    actual: hex::encode(actual),
                });
            }
            assets.insert(path.clone(), asset_bytes.clone());
        }

        let report = validate_integrity(&project);
        if !report.is_valid() {
            return Err(ProjectLoadError::InvalidProject { report });
        }
        self.assets = assets;
        let warnings = report.warnings().cloned().collect();
        Ok(LoadedProject {
            project,
            migration,
            warnings,
        })
    }

    /// Encode and atomically replace `target`.
    pub fn save_atomic(
        &self,
        project: &Project,
        target: &Path,
    ) -> Result<SaveReceipt, ProjectSaveError> {
        let encoded = self.encode(project)?;
        self.write_encoded_atomic(&encoded, target)
    }

    /// Atomically replace `target` with already encoded package bytes.
    ///
    /// This keeps validation/encoding single-pass for stores that need the
    /// encoded bytes for both an in-memory cache and a file target.
    pub fn write_encoded_atomic(
        &self,
        encoded: &EncodedProject,
        target: &Path,
    ) -> Result<SaveReceipt, ProjectSaveError> {
        let parent = target
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(&encoded.bytes)?;
        temporary.as_file_mut().sync_all()?;
        temporary
            .persist(target)
            .map_err(|error| ProjectSaveError::Io(error.error))?;

        #[cfg(unix)]
        if let Ok(directory) = std::fs::File::open(parent) {
            let _ = directory.sync_all();
        }

        Ok(SaveReceipt {
            bytes_written: encoded.bytes.len() as u64,
            content_hash: encoded.content_hash,
        })
    }

    /// Load a package from a file.
    pub fn load_file(&mut self, path: &Path) -> Result<LoadedProject, ProjectLoadError> {
        let bytes = std::fs::read(path)?;
        self.decode(&bytes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    format_version: u32,
    minimum_reader_version: u32,
    created_by: String,
    project_file: String,
    #[serde(default)]
    extensions: Vec<String>,
}

/// Save failure.
#[derive(Debug, thiserror::Error)]
pub enum ProjectSaveError {
    /// Filesystem failure.
    #[error("project I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON encoding failure.
    #[error("project JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// ZIP encoding failure.
    #[error("project ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// The project has integrity errors.
    #[error("project integrity validation failed")]
    InvalidProject {
        /// Full validation report.
        report: ValidationReport,
    },
    /// A referenced asset is missing from the in-memory asset store.
    #[error("required asset `{path}` is unavailable")]
    MissingAsset {
        /// Missing path.
        path: String,
    },
    /// An asset path is not a safe relative package path.
    #[error("unsafe asset path `{path}`")]
    UnsafeAssetPath {
        /// Rejected path.
        path: String,
    },
    /// Declared asset hash differs from the bytes supplied.
    #[error("asset `{path}` hash mismatch: declared {declared}, computed {computed}")]
    AssetHashMismatch {
        /// Asset path.
        path: String,
        /// Declared hash.
        declared: String,
        /// Computed hash.
        computed: String,
    },
}

/// Load failure.
#[derive(Debug, thiserror::Error)]
pub enum ProjectLoadError {
    /// Filesystem failure.
    #[error("project I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// ZIP decoding failure.
    #[error("project ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// JSON decoding failure.
    #[error("project JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Project schema migration failure.
    #[error(transparent)]
    Migration(#[from] MigrationError),
    /// The package is not a ChipComposer project.
    #[error("unsupported project format `{format}`")]
    UnsupportedFormat {
        /// Observed format identifier.
        format: String,
    },
    /// The reader needs an upgrade.
    #[error(
        "project requires reader schema {minimum_reader_version}, this reader is {reader_version}"
    )]
    UpgradeRequired {
        /// Required minimum reader version.
        minimum_reader_version: u32,
        /// Current reader version.
        reader_version: u32,
    },
    /// The project was written by a newer schema.
    #[error(
        "project format version {format_version} is newer than reader version {reader_version}"
    )]
    FutureVersion {
        /// Project format version.
        format_version: u32,
        /// Current reader version.
        reader_version: u32,
    },
    /// The manifest points at a nonstandard project file.
    #[error("unsupported project file `{path}`")]
    UnsupportedProjectFile {
        /// Manifest path.
        path: String,
    },
    /// A required package entry is missing.
    #[error("required package entry `{path}` is missing")]
    MissingEntry {
        /// Missing path.
        path: String,
    },
    /// A required checksum is missing.
    #[error("required checksum for `{path}` is missing")]
    MissingChecksum {
        /// Missing path.
        path: String,
    },
    /// A package entry path is unsafe.
    #[error("unsafe package path `{path}`")]
    UnsafeAssetPath {
        /// Rejected path.
        path: String,
    },
    /// A package entry appears more than once.
    #[error("duplicate package entry `{path}`")]
    DuplicateEntry {
        /// Duplicate path.
        path: String,
    },
    /// Two package entries differ only by case.
    #[error("case-colliding package entry `{path}`")]
    CaseCollidingEntry {
        /// Colliding path.
        path: String,
    },
    /// A package entry is a symbolic link.
    #[error("symbolic-link package entry `{path}` is not supported")]
    SymlinkEntry {
        /// Rejected path.
        path: String,
    },
    /// A package entry has an implausible compression ratio.
    #[error("package entry `{path}` has a suspicious compression ratio")]
    SuspiciousCompressionRatio {
        /// Rejected path.
        path: String,
    },
    /// A package exceeds resource limits.
    #[error("package exceeds supported resource limits")]
    TooLarge,
    /// The checksum file is malformed.
    #[error("malformed checksums file")]
    MalformedChecksums,
    /// A ZIP entry name is malformed.
    #[error("malformed package entry name")]
    MalformedEntryName,
    /// A package has too many entries.
    #[error("package has too many entries: {count}")]
    TooManyEntries {
        /// Observed entry count.
        count: usize,
    },
    /// A checksum does not match.
    #[error("checksum mismatch for `{path}`: expected {expected}, actual {actual}")]
    ChecksumMismatch {
        /// Asset path.
        path: String,
        /// Expected hash.
        expected: String,
        /// Actual hash.
        actual: String,
    },
    /// A declared content hash does not match the package bytes.
    #[error("asset `{path}` hash mismatch: declared {declared}, actual {actual}")]
    AssetHashMismatch {
        /// Asset path.
        path: String,
        /// Declared hash.
        declared: String,
        /// Actual hash.
        actual: String,
    },
    /// The decoded project has integrity errors.
    #[error("project integrity validation failed")]
    InvalidProject {
        /// Full validation report.
        report: ValidationReport,
    },
}

#[derive(Debug)]
enum AssetReferenceError {
    UnsafePath(String),
    HashConflict {
        path: String,
        declared: String,
        computed: String,
    },
}

impl From<AssetReferenceError> for ProjectSaveError {
    fn from(error: AssetReferenceError) -> Self {
        match error {
            AssetReferenceError::UnsafePath(path) => Self::UnsafeAssetPath { path },
            AssetReferenceError::HashConflict {
                path,
                declared,
                computed,
            } => Self::AssetHashMismatch {
                path,
                declared,
                computed,
            },
        }
    }
}

impl From<AssetReferenceError> for ProjectLoadError {
    fn from(error: AssetReferenceError) -> Self {
        match error {
            AssetReferenceError::UnsafePath(path) => Self::UnsafeAssetPath { path },
            AssetReferenceError::HashConflict {
                path,
                declared,
                computed,
            } => Self::AssetHashMismatch {
                path,
                declared,
                actual: computed,
            },
        }
    }
}

fn referenced_assets(project: &Project) -> Result<BTreeMap<String, String>, AssetReferenceError> {
    let mut assets = BTreeMap::new();
    for sample in &project.samples {
        insert_asset_reference(&mut assets, &sample.source.path, &sample.source.sha256)?;
        for variant in &sample.variants {
            insert_asset_reference(
                &mut assets,
                &variant.converted.path,
                &variant.converted.sha256,
            )?;
        }
    }
    Ok(assets)
}

fn insert_asset_reference(
    assets: &mut BTreeMap<String, String>,
    path: &str,
    hash: &str,
) -> Result<(), AssetReferenceError> {
    if validate_asset_path(path).is_err() {
        return Err(AssetReferenceError::UnsafePath(path.to_owned()));
    }
    if let Some(previous) = assets.insert(path.to_owned(), hash.to_owned())
        && !previous.eq_ignore_ascii_case(hash)
    {
        return Err(AssetReferenceError::HashConflict {
            path: path.to_owned(),
            declared: previous,
            computed: hash.to_owned(),
        });
    }
    Ok(())
}

fn parse_checksums(bytes: &[u8]) -> Result<BTreeMap<String, [u8; 32]>, ProjectLoadError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ProjectLoadError::MalformedChecksums)?;
    let mut checksums = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (hash, path) = line
            .split_once("  ")
            .ok_or(ProjectLoadError::MalformedChecksums)?;
        if hash.len() != 64 {
            return Err(ProjectLoadError::MalformedChecksums);
        }
        if validate_asset_path(path).is_err() {
            return Err(ProjectLoadError::UnsafeAssetPath {
                path: path.to_owned(),
            });
        }
        let mut digest = [0u8; 32];
        hex::decode_to_slice(hash, &mut digest)
            .map_err(|_| ProjectLoadError::MalformedChecksums)?;
        if checksums.insert(path.to_owned(), digest).is_some() {
            return Err(ProjectLoadError::DuplicateEntry {
                path: path.to_owned(),
            });
        }
    }
    Ok(checksums)
}

fn validate_asset_path(path: &str) -> Result<(), ()> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains('\0')
    {
        return Err(());
    }
    if path.as_bytes().get(1) == Some(&b':') {
        return Err(());
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(());
        }
    }
    Ok(())
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

fn semantic_hash(project_json: &[u8], checksums: &BTreeMap<String, [u8; 32]>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-project-content-v1\n");
    hasher.update((project_json.len() as u64).to_le_bytes());
    hasher.update(project_json);
    for (path, hash) in checksums {
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update(hash);
    }
    hasher.finalize().into()
}

/// Return the set of asset paths referenced by a project.
pub fn project_asset_paths(project: &Project) -> BTreeSet<String> {
    project
        .samples
        .iter()
        .flat_map(|sample| {
            std::iter::once(sample.source.path.clone()).chain(
                sample
                    .variants
                    .iter()
                    .map(|variant| variant.converted.path.clone()),
            )
        })
        .collect()
}
