//! `.chipinst` instrument preset package codec and stores.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::package;
use crate::persistence::{LoadSource, SaveReceipt, SaveTarget};
use crate::preset::{
    LoadedPreset, PresetError, PresetPackage, PresetSampleAsset, PresetStore, validate_preset,
};

const PRESET_FORMAT: &str = "chipcomposer-instrument";
const PRESET_FORMAT_VERSION: u32 = 1;
const MANIFEST_FILE: &str = "manifest.json";
const INSTRUMENT_FILE: &str = "instrument.json";
const EXTENSIONS_FILE: &str = "extensions.json";
const CHECKSUMS_FILE: &str = "checksums.sha256";

/// A successfully encoded preset package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedPreset {
    /// Complete ZIP bytes.
    pub bytes: Vec<u8>,
    /// Semantic content hash.
    pub content_hash: [u8; 32],
}

/// In-memory asset cache plus preset package codec.
#[derive(Debug, Default, Clone)]
pub struct PresetCodec {
    assets: BTreeMap<String, Vec<u8>>,
}

impl PresetCodec {
    /// Create an empty codec.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an embedded preset asset.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), PresetError> {
        let path = path.into();
        if package::validate_asset_path(&path).is_err() {
            return Err(PresetError::UnsafeAssetPath { path });
        }
        self.assets.insert(path, bytes);
        Ok(())
    }

    /// Look up an asset.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.assets.get(path).map(Vec::as_slice)
    }

    /// Encode a validated preset package.
    pub fn encode(&self, preset: &PresetPackage) -> Result<EncodedPreset, PresetError> {
        let report = validate_preset(preset);
        if !report.is_valid() {
            return Err(PresetError::InvalidPreset { report });
        }

        let instrument_json = serde_json::to_vec_pretty(preset)?;
        let preset_value = serde_json::to_value(preset)?;
        package::validate_json_value(&preset_value)?;
        let extensions_json = if preset.extensions.is_empty() {
            None
        } else {
            let value = serde_json::to_value(&preset.extensions)?;
            package::validate_json_value(&value)?;
            Some(serde_json::to_vec_pretty(&preset.extensions)?)
        };
        let referenced = referenced_assets(preset)?;
        let mut checksums = BTreeMap::new();
        checksums.insert(
            INSTRUMENT_FILE.to_owned(),
            package::sha256(&instrument_json),
        );
        if let Some(bytes) = &extensions_json {
            checksums.insert(EXTENSIONS_FILE.to_owned(), package::sha256(bytes));
        }
        for (path, declared) in referenced {
            let bytes = self
                .assets
                .get(&path)
                .ok_or_else(|| PresetError::MissingAsset { path: path.clone() })?;
            let computed = package::sha256(bytes);
            if !declared.eq_ignore_ascii_case(&hex::encode(computed)) {
                return Err(PresetError::AssetHashMismatch { path });
            }
            checksums.insert(path, computed);
        }

        let manifest = PresetManifest {
            format: PRESET_FORMAT.to_owned(),
            format_version: PRESET_FORMAT_VERSION,
            minimum_reader_version: PRESET_FORMAT_VERSION,
            created_by: format!("ChipComposer {}", env!("CARGO_PKG_VERSION")),
            instrument_file: INSTRUMENT_FILE.to_owned(),
            extensions: preset.extensions.keys().cloned().collect(),
        };
        let manifest_json = serde_json::to_vec_pretty(&manifest)?;

        let mut entries = BTreeMap::new();
        entries.insert(MANIFEST_FILE.to_owned(), manifest_json);
        entries.insert(INSTRUMENT_FILE.to_owned(), instrument_json);
        if let Some(bytes) = extensions_json {
            entries.insert(EXTENSIONS_FILE.to_owned(), bytes);
        }
        for path in checksums.keys() {
            if path == INSTRUMENT_FILE || path == EXTENSIONS_FILE {
                continue;
            }
            let bytes = self
                .assets
                .get(path)
                .ok_or_else(|| PresetError::MissingAsset { path: path.clone() })?;
            entries.insert(path.clone(), bytes.clone());
        }
        entries.insert(
            CHECKSUMS_FILE.to_owned(),
            package::checksum_text(&checksums).into_bytes(),
        );
        let bytes = package::write_entries(&entries)?;
        let content_hash = semantic_hash(
            entries
                .get(INSTRUMENT_FILE)
                .map(Vec::as_slice)
                .unwrap_or_default(),
            &checksums,
        );
        Ok(EncodedPreset {
            bytes,
            content_hash,
        })
    }

    /// Decode a preset package, replacing the codec's asset cache on success.
    pub fn decode(&mut self, bytes: &[u8]) -> Result<LoadedPreset, PresetError> {
        let entries = package::read_entries(bytes)?;
        let manifest: PresetManifest =
            serde_json::from_slice(entries.get(MANIFEST_FILE).ok_or_else(|| {
                PresetError::MissingEntry {
                    path: MANIFEST_FILE.to_owned(),
                }
            })?)?;
        if manifest.format != PRESET_FORMAT {
            return Err(PresetError::UnsupportedFormat {
                format: manifest.format,
            });
        }
        if manifest.minimum_reader_version > PRESET_FORMAT_VERSION {
            return Err(PresetError::UpgradeRequired {
                minimum_reader_version: manifest.minimum_reader_version,
                reader_version: PRESET_FORMAT_VERSION,
            });
        }
        if manifest.format_version > PRESET_FORMAT_VERSION {
            return Err(PresetError::FutureVersion {
                format_version: manifest.format_version,
                reader_version: PRESET_FORMAT_VERSION,
            });
        }
        if manifest.format_version < PRESET_FORMAT_VERSION {
            return Err(PresetError::NoMigration {
                from_version: manifest.format_version,
                to_version: PRESET_FORMAT_VERSION,
            });
        }
        if manifest.instrument_file != INSTRUMENT_FILE {
            return Err(PresetError::MissingEntry {
                path: manifest.instrument_file,
            });
        }

        let instrument_bytes =
            entries
                .get(INSTRUMENT_FILE)
                .ok_or_else(|| PresetError::MissingEntry {
                    path: INSTRUMENT_FILE.to_owned(),
                })?;
        let instrument_value: serde_json::Value = serde_json::from_slice(instrument_bytes)?;
        package::validate_json_value(&instrument_value)?;
        let mut preset: PresetPackage = serde_json::from_value(instrument_value)?;
        let checksums =
            package::parse_checksums(entries.get(CHECKSUMS_FILE).ok_or_else(|| {
                PresetError::MissingEntry {
                    path: CHECKSUMS_FILE.to_owned(),
                }
            })?)?;
        let expected =
            checksums
                .get(INSTRUMENT_FILE)
                .ok_or_else(|| PresetError::MissingChecksum {
                    path: INSTRUMENT_FILE.to_owned(),
                })?;
        if *expected != package::sha256(instrument_bytes) {
            return Err(PresetError::ChecksumMismatch {
                path: INSTRUMENT_FILE.to_owned(),
            });
        }

        let manifest_extensions: BTreeSet<String> = manifest.extensions.iter().cloned().collect();
        let extension_entry = entries.get(EXTENSIONS_FILE);
        let mut extension_keys = BTreeSet::new();
        if let Some(extension_bytes) = extension_entry {
            let expected =
                checksums
                    .get(EXTENSIONS_FILE)
                    .ok_or_else(|| PresetError::MissingChecksum {
                        path: EXTENSIONS_FILE.to_owned(),
                    })?;
            if *expected != package::sha256(extension_bytes) {
                return Err(PresetError::ChecksumMismatch {
                    path: EXTENSIONS_FILE.to_owned(),
                });
            }
            let value: serde_json::Value = serde_json::from_slice(extension_bytes)?;
            package::validate_json_value(&value)?;
            preset.extensions = serde_json::from_value(value)?;
            extension_keys = preset.extensions.keys().cloned().collect();
        }

        if !manifest_extensions.is_empty() && extension_entry.is_none() {
            return Err(PresetError::MissingEntry {
                path: EXTENSIONS_FILE.to_owned(),
            });
        }
        if manifest_extensions != extension_keys {
            return Err(PresetError::ExtensionManifestMismatch {
                missing: manifest_extensions
                    .difference(&extension_keys)
                    .cloned()
                    .collect(),
                unexpected: extension_keys
                    .difference(&manifest_extensions)
                    .cloned()
                    .collect(),
            });
        }

        let referenced = referenced_assets(&preset)?;
        let mut assets = BTreeMap::new();
        for (path, declared) in &referenced {
            let asset_bytes = entries
                .get(path)
                .ok_or_else(|| PresetError::MissingEntry { path: path.clone() })?;
            let expected = checksums
                .get(path)
                .ok_or_else(|| PresetError::MissingChecksum { path: path.clone() })?;
            let actual = package::sha256(asset_bytes);
            if *expected != actual {
                return Err(PresetError::ChecksumMismatch { path: path.clone() });
            }
            if !declared.eq_ignore_ascii_case(&hex::encode(actual)) {
                return Err(PresetError::AssetHashMismatch { path: path.clone() });
            }
            assets.insert(path.clone(), asset_bytes.clone());
        }

        let report = validate_preset(&preset);
        if !report.is_valid() {
            return Err(PresetError::InvalidPreset { report });
        }
        self.assets = assets;
        Ok(LoadedPreset {
            preset,
            warnings: report.warnings().cloned().collect(),
        })
    }

    /// Encode and atomically replace `target`.
    pub fn save_atomic(
        &self,
        preset: &PresetPackage,
        target: &Path,
    ) -> Result<SaveReceipt, PresetError> {
        let encoded = self.encode(preset)?;
        self.write_encoded_atomic(&encoded, target)
    }

    /// Atomically replace `target` with already encoded package bytes.
    pub fn write_encoded_atomic(
        &self,
        encoded: &EncodedPreset,
        target: &Path,
    ) -> Result<SaveReceipt, PresetError> {
        let parent = target
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(&encoded.bytes)?;
        temporary.as_file_mut().sync_all()?;
        temporary
            .persist(target)
            .map_err(|error| PresetError::Io(error.error))?;
        #[cfg(unix)]
        if let Ok(directory) = std::fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(SaveReceipt {
            bytes_written: encoded.bytes.len() as u64,
            content_hash: encoded.content_hash,
        })
    }

    /// Load a preset package from a file.
    pub fn load_file(&mut self, path: &Path) -> Result<LoadedPreset, PresetError> {
        let bytes = std::fs::read(path)?;
        self.decode(&bytes)
    }
}

/// Memory-backed preset store.
#[derive(Debug, Default, Clone)]
pub struct MemoryPresetStore {
    codec: PresetCodec,
    package: Option<Vec<u8>>,
    content_hash: Option<[u8; 32]>,
}

impl MemoryPresetStore {
    /// Create an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an embedded asset.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), PresetError> {
        self.codec.insert_asset(path, bytes)
    }

    /// Look up a loaded or inserted asset.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.codec.asset(path)
    }

    /// Last encoded package.
    pub fn package_bytes(&self) -> Option<&[u8]> {
        self.package.as_deref()
    }

    /// Last semantic content hash.
    pub fn content_hash(&self) -> Option<[u8; 32]> {
        self.content_hash
    }
}

impl PresetStore for MemoryPresetStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedPreset, PresetError> {
        let bytes = read_source(source)?;
        self.codec.decode(&bytes)
    }

    fn save(
        &mut self,
        preset: &PresetPackage,
        target: SaveTarget,
    ) -> Result<SaveReceipt, PresetError> {
        let encoded = self.codec.encode(preset)?;
        let receipt = match target {
            SaveTarget::Memory => SaveReceipt {
                bytes_written: encoded.bytes.len() as u64,
                content_hash: encoded.content_hash,
            },
            SaveTarget::File(path) => self.codec.write_encoded_atomic(&encoded, &path)?,
        };
        self.content_hash = Some(encoded.content_hash);
        self.package = Some(encoded.bytes);
        Ok(receipt)
    }
}

/// File-backed preset store.
#[derive(Debug, Default, Clone)]
pub struct FilePresetStore {
    codec: PresetCodec,
    package: Option<Vec<u8>>,
    content_hash: Option<[u8; 32]>,
}

impl FilePresetStore {
    /// Create an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an embedded asset.
    pub fn insert_asset(
        &mut self,
        path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<(), PresetError> {
        self.codec.insert_asset(path, bytes)
    }

    /// Look up a loaded or inserted asset.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.codec.asset(path)
    }

    /// Last encoded package cache.
    pub fn package_bytes(&self) -> Option<&[u8]> {
        self.package.as_deref()
    }

    /// Last semantic content hash.
    pub fn content_hash(&self) -> Option<[u8; 32]> {
        self.content_hash
    }

    /// Convenience path save.
    pub fn save_file(
        &mut self,
        preset: &PresetPackage,
        path: impl AsRef<Path>,
    ) -> Result<SaveReceipt, PresetError> {
        self.save(preset, SaveTarget::file(path.as_ref().to_path_buf()))
    }

    /// Convenience path load.
    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<LoadedPreset, PresetError> {
        self.load(LoadSource::file(path.as_ref().to_path_buf()))
    }
}

impl PresetStore for FilePresetStore {
    fn load(&mut self, source: LoadSource) -> Result<LoadedPreset, PresetError> {
        let bytes = read_source(source)?;
        self.codec.decode(&bytes)
    }

    fn save(
        &mut self,
        preset: &PresetPackage,
        target: SaveTarget,
    ) -> Result<SaveReceipt, PresetError> {
        let encoded = self.codec.encode(preset)?;
        let receipt = match target {
            SaveTarget::Memory => SaveReceipt {
                bytes_written: encoded.bytes.len() as u64,
                content_hash: encoded.content_hash,
            },
            SaveTarget::File(path) => self.codec.write_encoded_atomic(&encoded, &path)?,
        };
        self.content_hash = Some(encoded.content_hash);
        self.package = Some(encoded.bytes);
        Ok(receipt)
    }
}

fn read_source(source: LoadSource) -> Result<Vec<u8>, PresetError> {
    match source {
        LoadSource::Bytes(bytes) => Ok(bytes),
        LoadSource::File(path) => Ok(std::fs::read(path)?),
    }
}

fn referenced_assets(preset: &PresetPackage) -> Result<BTreeMap<String, String>, PresetError> {
    let mut assets = BTreeMap::new();
    for asset in &preset.sample_assets {
        if let PresetSampleAsset::Embedded(sample) = asset {
            insert_asset_reference(&mut assets, &sample.source.path, &sample.source.sha256)?;
            for variant in &sample.variants {
                insert_asset_reference(
                    &mut assets,
                    &variant.converted.path,
                    &variant.converted.sha256,
                )?;
            }
        }
    }
    Ok(assets)
}

fn insert_asset_reference(
    assets: &mut BTreeMap<String, String>,
    path: &str,
    hash: &str,
) -> Result<(), PresetError> {
    if package::validate_asset_path(path).is_err() {
        return Err(PresetError::UnsafeAssetPath {
            path: path.to_owned(),
        });
    }
    if let Some(previous) = assets.insert(path.to_owned(), hash.to_owned())
        && !previous.eq_ignore_ascii_case(hash)
    {
        return Err(PresetError::AssetHashMismatch {
            path: path.to_owned(),
        });
    }
    Ok(())
}

fn semantic_hash(instrument_json: &[u8], checksums: &BTreeMap<String, [u8; 32]>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-instrument-content-v1\n");
    hasher.update((instrument_json.len() as u64).to_le_bytes());
    hasher.update(instrument_json);
    for (path, hash) in checksums {
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update(hash);
    }
    hasher.finalize().into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetManifest {
    format: String,
    format_version: u32,
    minimum_reader_version: u32,
    created_by: String,
    instrument_file: String,
    #[serde(default)]
    extensions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use nes_hardware::Channel;

    use super::{MemoryPresetStore, PresetCodec};
    use crate::ids::{DutyIndex, SampleId};
    use crate::instrument::{
        InstrumentParameters, InstrumentSequences, LengthPolicy, PresetMetadata, PulseInstrument,
        PulseVolumeMode,
    };
    use crate::persistence::{LoadSource, SaveTarget};
    use crate::preset::{
        PresetError, PresetPackage, PresetSampleAsset, PresetSampleReference, PresetStore as _,
    };

    fn pulse_preset() -> PresetPackage {
        PresetPackage {
            name: "Lead".to_owned(),
            tags: vec!["lead".to_owned()],
            channel: Channel::Pulse1,
            metadata: PresetMetadata {
                author: "test".to_owned(),
                description: "test".to_owned(),
                created_with: "test".to_owned(),
            },
            parameters: InstrumentParameters::Pulse {
                instrument: PulseInstrument {
                    duty: DutyIndex(2),
                    volume_mode: PulseVolumeMode::Constant { volume: 15 },
                    sweep: None,
                    length: LengthPolicy {
                        halt: false,
                        index: None,
                    },
                },
            },
            sequences: InstrumentSequences {
                volume: None,
                duty: None,
                arpeggio: None,
                pitch: None,
            },
            sample_assets: Vec::new(),
            extensions: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn pulse_preset_round_trips_through_a_package() {
        let preset = pulse_preset();
        let mut codec = PresetCodec::new();
        let encoded = codec.encode(&preset).unwrap();
        let loaded = codec.decode(&encoded.bytes).unwrap();
        assert_eq!(loaded.preset, preset);
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn tampered_preset_payload_is_rejected() {
        let preset = pulse_preset();
        let mut codec = PresetCodec::new();
        let encoded = codec.encode(&preset).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(encoded.bytes)).unwrap();
        let mut rebuilt = Vec::new();
        {
            use std::io::{Read, Write};
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut rebuilt));
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).unwrap();
                let name = entry.name().unwrap().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "instrument.json" {
                    bytes[0] = b'[';
                }
                writer.start_file(name, options).unwrap();
                writer.write_all(&bytes).unwrap();
            }
            writer.finish().unwrap();
        }
        assert!(codec.decode(&rebuilt).is_err());
    }

    #[test]
    fn memory_preset_store_saves_and_loads() {
        let preset = pulse_preset();
        let mut store = MemoryPresetStore::new();
        store.save(&preset, SaveTarget::Memory).unwrap();
        let package = store.package_bytes().unwrap().to_vec();
        let loaded = store.load(LoadSource::Bytes(package)).unwrap();
        assert_eq!(loaded.preset, preset);
    }

    #[test]
    fn preset_asset_path_traversal_is_rejected() {
        let mut codec = PresetCodec::new();
        assert!(matches!(
            codec.insert_asset("../evil.dmc", vec![0]),
            Err(PresetError::UnsafeAssetPath { .. })
        ));
    }

    #[test]
    fn oversized_preset_sample_list_is_rejected() {
        let mut preset = pulse_preset();
        preset.sample_assets = (0..=crate::validation::MAX_SAMPLES_PER_PROJECT)
            .map(|index| {
                PresetSampleAsset::Unresolved(PresetSampleReference {
                    preset_local_id: SampleId(index as u32),
                    name: format!("sample {index}"),
                    source_sha256: None,
                    converted_sha256: None,
                })
            })
            .collect();
        let codec = PresetCodec::new();
        match codec.encode(&preset) {
            Err(PresetError::InvalidPreset { report }) => assert!(
                report
                    .errors()
                    .any(|d| { d.rule_id.0 == "PRESET-SAMPLE-LIMIT" })
            ),
            other => panic!("expected a preset sample-limit rejection, got {other:?}"),
        }
    }
}
