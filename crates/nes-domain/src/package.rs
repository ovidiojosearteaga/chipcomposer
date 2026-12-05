//! Shared ZIP package security, checksum, and deterministic-write helpers.
//!
//! Project and preset packages are untrusted input. Both use these helpers so
//! path, duplicate, size, compression, and checksum rules cannot diverge.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub(crate) const MAX_ENTRIES: usize = 10_000;
pub(crate) const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub(crate) const MAX_COMPRESSION_RATIO: u64 = 1000;
pub(crate) const MAX_JSON_DEPTH: usize = 64;
pub(crate) const MAX_JSON_STRING_BYTES: usize = 16 * 1024 * 1024;

/// Stable, public classification of a package failure.
///
/// This enum is intentionally independent of the `zip`/`serde_json` error
/// types so the persistence surface does not promise third-party internals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackageFailureKind {
    /// Filesystem failure.
    Io,
    /// ZIP encoding/decoding failure.
    Zip,
    /// Too many archive entries.
    TooManyEntries,
    /// A package resource or size limit was exceeded.
    TooLarge,
    /// An unsafe package path was rejected.
    UnsafeAssetPath,
    /// A symbolic-link entry was rejected.
    SymlinkEntry,
    /// A case-colliding entry was rejected.
    CaseCollidingEntry,
    /// A duplicate entry was rejected.
    DuplicateEntry,
    /// A malformed entry name was rejected.
    MalformedEntryName,
    /// A malformed checksum file was rejected.
    MalformedChecksums,
    /// An implausible compression ratio was rejected.
    SuspiciousCompressionRatio,
    /// JSON nesting exceeded the supported ceiling.
    JsonDepthExceeded,
    /// A JSON string exceeded the supported ceiling.
    JsonStringTooLarge,
}

/// Typed public package failure with non-contractual display text.
#[derive(Debug, thiserror::Error)]
#[error("package failure: {message}")]
#[non_exhaustive]
pub struct PackageFailure {
    kind: PackageFailureKind,
    path: Option<String>,
    limit: Option<usize>,
    count: Option<usize>,
    message: String,
    #[source]
    source: Option<Box<dyn std::error::Error + Send + Sync + 'static>>,
}

impl PackageFailure {
    /// Stable failure classification.
    pub const fn kind(&self) -> PackageFailureKind {
        self.kind
    }

    /// Rejected or affected package path, when applicable.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Applied resource limit, when applicable.
    pub const fn limit(&self) -> Option<usize> {
        self.limit
    }

    /// Observed count, when applicable.
    pub const fn count(&self) -> Option<usize> {
        self.count
    }

    /// Non-contractual human-readable detail.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Package-level validation or I/O failure.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PackageError {
    /// Filesystem failure.
    #[error("package I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// ZIP encoding/decoding failure.
    #[error("package ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// Too many archive entries.
    #[error("package has too many entries: {count}")]
    TooManyEntries {
        /// Observed entry count.
        count: usize,
    },
    /// A package exceeds resource limits.
    #[error("package exceeds supported resource limits")]
    TooLarge,
    /// A package entry path is unsafe.
    #[error("unsafe package path `{path}`")]
    UnsafeAssetPath {
        /// Rejected path.
        path: String,
    },
    /// A package entry is a symbolic link.
    #[error("symbolic-link package entry `{path}` is not supported")]
    SymlinkEntry {
        /// Rejected path.
        path: String,
    },
    /// Two package entries differ only by case.
    #[error("case-colliding package entry `{path}`")]
    CaseCollidingEntry {
        /// Colliding path.
        path: String,
    },
    /// A package entry appears more than once.
    #[error("duplicate package entry `{path}`")]
    DuplicateEntry {
        /// Duplicate path.
        path: String,
    },
    /// A ZIP entry name is malformed.
    #[error("malformed package entry name")]
    MalformedEntryName,
    /// The checksum file is malformed.
    #[error("malformed checksums file")]
    MalformedChecksums,
    /// A package entry has an implausible compression ratio.
    #[error("package entry `{path}` has a suspicious compression ratio")]
    SuspiciousCompressionRatio {
        /// Rejected path.
        path: String,
    },
    /// JSON nesting exceeds the supported ceiling.
    #[error("JSON nesting exceeds {limit} levels")]
    JsonDepthExceeded {
        /// Applied limit.
        limit: usize,
    },
    /// A JSON string exceeds the supported ceiling.
    #[error("JSON string exceeds {limit} bytes")]
    JsonStringTooLarge {
        /// Applied limit.
        limit: usize,
    },
}

impl From<PackageError> for PackageFailure {
    fn from(error: PackageError) -> Self {
        let message = error.to_string();
        match error {
            PackageError::Io(error) => Self {
                kind: PackageFailureKind::Io,
                path: None,
                limit: None,
                count: None,
                message,
                source: Some(Box::new(error)),
            },
            PackageError::Zip(error) => Self {
                kind: PackageFailureKind::Zip,
                path: None,
                limit: None,
                count: None,
                message,
                source: Some(Box::new(error)),
            },
            PackageError::TooManyEntries { count } => Self {
                kind: PackageFailureKind::TooManyEntries,
                path: None,
                limit: None,
                count: Some(count),
                message,
                source: None,
            },
            PackageError::TooLarge => Self {
                kind: PackageFailureKind::TooLarge,
                path: None,
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::UnsafeAssetPath { path } => Self {
                kind: PackageFailureKind::UnsafeAssetPath,
                path: Some(path),
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::SymlinkEntry { path } => Self {
                kind: PackageFailureKind::SymlinkEntry,
                path: Some(path),
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::CaseCollidingEntry { path } => Self {
                kind: PackageFailureKind::CaseCollidingEntry,
                path: Some(path),
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::DuplicateEntry { path } => Self {
                kind: PackageFailureKind::DuplicateEntry,
                path: Some(path),
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::MalformedEntryName => Self {
                kind: PackageFailureKind::MalformedEntryName,
                path: None,
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::MalformedChecksums => Self {
                kind: PackageFailureKind::MalformedChecksums,
                path: None,
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::SuspiciousCompressionRatio { path } => Self {
                kind: PackageFailureKind::SuspiciousCompressionRatio,
                path: Some(path),
                limit: None,
                count: None,
                message,
                source: None,
            },
            PackageError::JsonDepthExceeded { limit } => Self {
                kind: PackageFailureKind::JsonDepthExceeded,
                path: None,
                limit: Some(limit),
                count: None,
                message,
                source: None,
            },
            PackageError::JsonStringTooLarge { limit } => Self {
                kind: PackageFailureKind::JsonStringTooLarge,
                path: None,
                limit: Some(limit),
                count: None,
                message,
                source: None,
            },
        }
    }
}

/// Read and validate all ZIP entries into memory.
pub(crate) fn read_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, PackageError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_ENTRIES {
        return Err(PackageError::TooManyEntries {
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
            .map_err(|_| PackageError::MalformedEntryName)?
            .into_owned();
        if validate_asset_path(&name).is_err() {
            return Err(PackageError::UnsafeAssetPath { path: name });
        }
        if entry.is_symlink() {
            return Err(PackageError::SymlinkEntry { path: name });
        }
        let declared_size = entry.size();
        if declared_size > MAX_ENTRY_BYTES {
            return Err(PackageError::TooLarge);
        }
        let compressed_size = entry.compressed_size();
        if declared_size > 0
            && (compressed_size == 0
                || declared_size > compressed_size.saturating_mul(MAX_COMPRESSION_RATIO))
        {
            return Err(PackageError::SuspiciousCompressionRatio { path: name });
        }
        // Do not trust the declared uncompressed size: cap the actual
        // decompressed read as well, so a crafted header cannot force an
        // unbounded allocation.
        let mut limited = entry.take(MAX_ENTRY_BYTES + 1);
        let mut data = Vec::with_capacity(declared_size as usize);
        limited.read_to_end(&mut data)?;
        if data.len() as u64 > MAX_ENTRY_BYTES {
            return Err(PackageError::TooLarge);
        }
        total_bytes = total_bytes
            .checked_add(data.len() as u64)
            .ok_or(PackageError::TooLarge)?;
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(PackageError::TooLarge);
        }
        insert_entry(&mut entries, &mut folded_names, name, data)?;
    }
    Ok(entries)
}

fn insert_entry(
    entries: &mut BTreeMap<String, Vec<u8>>,
    folded_names: &mut BTreeSet<String>,
    name: String,
    data: Vec<u8>,
) -> Result<(), PackageError> {
    if entries.contains_key(&name) {
        return Err(PackageError::DuplicateEntry { path: name });
    }
    if !folded_names.insert(name.to_ascii_lowercase()) {
        return Err(PackageError::CaseCollidingEntry { path: name });
    }
    entries.insert(name, data);
    Ok(())
}

/// Write entries deterministically. Path order is the `BTreeMap` order.
pub(crate) fn write_entries(entries: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, PackageError> {
    for path in entries.keys() {
        if validate_asset_path(path).is_err() {
            return Err(PackageError::UnsafeAssetPath { path: path.clone() });
        }
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default());
        let mut writer = ZipWriter::new(&mut cursor);
        for (path, bytes) in entries {
            writer.start_file(path, options)?;
            writer.write_all(bytes)?;
        }
        writer.finish()?;
    }
    Ok(cursor.into_inner())
}

/// Render a sorted checksum file.
pub(crate) fn checksum_text(checksums: &BTreeMap<String, [u8; 32]>) -> String {
    checksums
        .iter()
        .map(|(path, hash)| format!("{}  {}\n", hex::encode(hash), path))
        .collect()
}

/// Parse a checksum file.
pub(crate) fn parse_checksums(bytes: &[u8]) -> Result<BTreeMap<String, [u8; 32]>, PackageError> {
    let text = std::str::from_utf8(bytes).map_err(|_| PackageError::MalformedChecksums)?;
    let mut checksums = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (hash, path) = line
            .split_once("  ")
            .ok_or(PackageError::MalformedChecksums)?;
        if hash.len() != 64 {
            return Err(PackageError::MalformedChecksums);
        }
        if validate_asset_path(path).is_err() {
            return Err(PackageError::UnsafeAssetPath {
                path: path.to_owned(),
            });
        }
        let mut digest = [0u8; 32];
        hex::decode_to_slice(hash, &mut digest).map_err(|_| PackageError::MalformedChecksums)?;
        if checksums.insert(path.to_owned(), digest).is_some() {
            return Err(PackageError::DuplicateEntry {
                path: path.to_owned(),
            });
        }
    }
    Ok(checksums)
}

/// SHA-256 digest.
pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Validate JSON depth and string-size ceilings on an already parsed value.
pub(crate) fn validate_json_value(value: &serde_json::Value) -> Result<(), PackageError> {
    validate_json_inner(value, 0)
}

fn validate_json_inner(value: &serde_json::Value, depth: usize) -> Result<(), PackageError> {
    if depth > MAX_JSON_DEPTH {
        return Err(PackageError::JsonDepthExceeded {
            limit: MAX_JSON_DEPTH,
        });
    }
    match value {
        serde_json::Value::String(text) if text.len() > MAX_JSON_STRING_BYTES => {
            Err(PackageError::JsonStringTooLarge {
                limit: MAX_JSON_STRING_BYTES,
            })
        }
        serde_json::Value::Array(items) => {
            for item in items {
                validate_json_inner(item, depth + 1)?;
            }
            Ok(())
        }
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                if key.len() > MAX_JSON_STRING_BYTES {
                    return Err(PackageError::JsonStringTooLarge {
                        limit: MAX_JSON_STRING_BYTES,
                    });
                }
                validate_json_inner(value, depth + 1)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Whether a path is a portable, relative, normalized package path.
pub(crate) fn validate_asset_path(path: &str) -> Result<(), ()> {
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{MAX_JSON_DEPTH, PackageError, validate_asset_path, validate_json_value};

    #[test]
    fn json_depth_ceiling_is_enforced() {
        let mut value = json!(0);
        for _ in 0..=MAX_JSON_DEPTH {
            value = json!([value]);
        }
        assert!(matches!(
            validate_json_value(&value),
            Err(PackageError::JsonDepthExceeded { .. })
        ));
    }

    #[test]
    fn json_string_ceiling_is_enforced() {
        let value = json!({ "text": "x".repeat(super::MAX_JSON_STRING_BYTES + 1) });
        assert!(matches!(
            validate_json_value(&value),
            Err(PackageError::JsonStringTooLarge { .. })
        ));
    }

    #[test]
    fn duplicate_entry_guard_rejects_repeated_names() {
        let mut entries = std::collections::BTreeMap::new();
        let mut folded = std::collections::BTreeSet::new();
        super::insert_entry(&mut entries, &mut folded, "dup.bin".to_owned(), vec![1]).unwrap();
        assert!(matches!(
            super::insert_entry(&mut entries, &mut folded, "dup.bin".to_owned(), vec![2]),
            Err(PackageError::DuplicateEntry { .. })
        ));
        assert!(matches!(
            super::insert_entry(&mut entries, &mut folded, "DUP.BIN".to_owned(), vec![3]),
            Err(PackageError::CaseCollidingEntry { .. })
        ));
    }

    #[test]
    fn package_paths_reject_traversal_and_absolute_forms() {
        for path in ["", "/absolute", "../x", "a/../b", "a//b", "C:/x", "a\\b"] {
            assert!(validate_asset_path(path).is_err(), "{path}");
        }
        assert!(validate_asset_path("assets/samples/1/source.wav").is_ok());
    }
}
