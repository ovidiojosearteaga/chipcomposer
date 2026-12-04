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
        if !folded_names.insert(name.to_ascii_lowercase()) {
            return Err(PackageError::CaseCollidingEntry { path: name });
        }
        if entries.contains_key(&name) {
            return Err(PackageError::DuplicateEntry { path: name });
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
        entries.insert(name, data);
    }
    Ok(entries)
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
