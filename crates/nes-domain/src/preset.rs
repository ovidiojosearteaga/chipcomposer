//! Instrument preset package model, validation, import, and store contract.
//!
//! A preset is an independent, versioned `.chipinst` package. Import into a
//! project is a deterministic operation that allocates new project-local IDs and
//! remaps embedded or explicitly resolved DMC sample references. The generic
//! [`PresetStore`] exposes package load/save but not generic asset-byte transfer;
//! concrete asset operations remain provisional.

use std::collections::{BTreeMap, BTreeSet};

use nes_hardware::Channel;
use serde::{Deserialize, Serialize};

use crate::ids::{InstrumentId, SampleId};
use crate::instrument::{
    DmcInstrument, Instrument, InstrumentParameters, InstrumentSequences, PresetMetadata,
};
use crate::persistence::{LoadSource, SaveReceipt, SaveTarget};
use crate::project::{Extensions, Project};
use crate::sample::DmcSample;
use crate::validation::{
    AnalysisStage, Diagnostic, MAX_SAMPLES_PER_PROJECT, RuleId, RuleLayer, Severity,
    ValidationReport, validate_sample,
};

/// An independent instrument preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetPackage {
    /// Preset display name.
    pub name: String,
    /// User tags.
    pub tags: Vec<String>,
    /// Instrument family/channel.
    #[serde(with = "crate::serde_helpers::channel")]
    pub channel: Channel,
    /// Package provenance metadata.
    pub metadata: PresetMetadata,
    /// Channel-specific parameters.
    pub parameters: InstrumentParameters,
    /// Driver macro sequences.
    pub sequences: InstrumentSequences,
    /// Embedded or unresolved DMC sample material.
    pub sample_assets: Vec<PresetSampleAsset>,
    /// Opaque namespaced third-party preset data. Carried in the optional
    /// `extensions.json` package entry, not in `instrument.json`, so the preset
    /// document schema does not change. Preserved on supported package
    /// load/save round-trips; import does not merge it into the project and
    /// reports that omission in its warnings.
    #[serde(skip)]
    pub extensions: Extensions,
}

/// Sample material carried by a preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum PresetSampleAsset {
    /// Fully embedded sample metadata and package assets.
    Embedded(DmcSample),
    /// A reference that the importing project must resolve explicitly.
    Unresolved(PresetSampleReference),
}

/// Explicit unresolved sample reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetSampleReference {
    /// Preset-local sample identity.
    pub preset_local_id: SampleId,
    /// Human-readable sample name.
    pub name: String,
    /// Optional expected source SHA-256.
    #[serde(
        default,
        with = "crate::serde_helpers::option_sha256",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_sha256: Option<[u8; 32]>,
    /// Optional expected converted SHA-256.
    #[serde(
        default,
        with = "crate::serde_helpers::option_sha256",
        skip_serializing_if = "Option::is_none"
    )]
    pub converted_sha256: Option<[u8; 32]>,
}

/// Result of importing a preset into one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetImportResult {
    /// Newly allocated project instrument.
    pub instrument: InstrumentId,
    /// Preset-local → project-local sample mappings.
    pub sample_id_map: Vec<(SampleId, SampleId)>,
    /// Preset package asset path → new project asset path mappings.
    pub asset_path_map: Vec<(String, String)>,
    /// Non-blocking preset diagnostics.
    pub warnings: Vec<Diagnostic>,
}

/// Loaded preset plus warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPreset {
    /// Parsed preset package.
    pub preset: PresetPackage,
    /// Non-blocking validation warnings.
    pub warnings: Vec<Diagnostic>,
}

/// Preset package load/save boundary.
///
/// The generic trait does not expose asset-byte insertion or retrieval. That
/// transfer capability is deferred for Milestone 1; current asset operations
/// belong to concrete stores/codecs.
pub trait PresetStore {
    /// Load one complete preset package.
    fn load(&mut self, source: LoadSource) -> Result<LoadedPreset, PresetError>;

    /// Validate, encode, and save one preset package.
    fn save(
        &mut self,
        preset: &PresetPackage,
        target: SaveTarget,
    ) -> Result<SaveReceipt, PresetError>;
}

/// Preset, package, or import failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PresetError {
    /// Preset validation failed.
    #[error("preset validation failed")]
    InvalidPreset {
        /// Full validation report.
        report: ValidationReport,
    },
    /// A required unresolved sample mapping was not supplied.
    #[error("preset sample {preset_local_id:?} (`{name}`) is unresolved")]
    UnresolvedSample {
        /// Preset-local sample ID.
        preset_local_id: SampleId,
        /// Preset sample name.
        name: String,
    },
    /// The selected unresolved target does not exist in the project.
    #[error("resolved sample target {target:?} does not exist in the project")]
    UnresolvedTargetMissing {
        /// Missing project sample.
        target: SampleId,
    },
    /// The selected unresolved target does not match the reference hashes.
    #[error("resolved sample target {target:?} does not match the preset sample hashes")]
    UnresolvedHashMismatch {
        /// Preset-local sample ID.
        preset_local_id: SampleId,
        /// Selected project sample.
        target: SampleId,
    },
    /// The project-local ID space is exhausted.
    #[error("project-local ID space is exhausted")]
    IdSpaceExhausted,
    /// Filesystem failure.
    #[error("preset I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// ZIP failure.
    #[error("preset ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// JSON failure.
    #[error("preset JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// A typed lower-level package failure.
    #[error(transparent)]
    Package(crate::package::PackageFailure),
    /// No supported preset migration exists for the package version.
    #[error("no preset migration from format version {from_version} to {to_version}")]
    NoMigration {
        /// Package format version.
        from_version: u32,
        /// Reader preset format version.
        to_version: u32,
    },
    /// Manifest extension names and `extensions.json` keys disagree.
    #[error("preset manifest extension names do not match extensions.json")]
    ExtensionManifestMismatch {
        /// Manifest names missing from the extension entry.
        missing: Vec<String>,
        /// Extension entry keys not declared in the manifest.
        unexpected: Vec<String>,
    },
    /// The package is not an instrument preset.
    #[error("unsupported preset format `{format}`")]
    UnsupportedFormat {
        /// Observed format identifier.
        format: String,
    },
    /// The package requires a newer reader.
    #[error(
        "preset requires reader schema {minimum_reader_version}, this reader is {reader_version}"
    )]
    UpgradeRequired {
        /// Required minimum reader version.
        minimum_reader_version: u32,
        /// Current reader version.
        reader_version: u32,
    },
    /// The package was written by a newer schema.
    #[error("preset format version {format_version} is newer than reader {reader_version}")]
    FutureVersion {
        /// Package format version.
        format_version: u32,
        /// Current reader version.
        reader_version: u32,
    },
    /// A required entry is missing.
    #[error("required preset entry `{path}` is missing")]
    MissingEntry {
        /// Missing path.
        path: String,
    },
    /// A required checksum is missing.
    #[error("required preset checksum for `{path}` is missing")]
    MissingChecksum {
        /// Missing path.
        path: String,
    },
    /// A checksum does not match.
    #[error("preset checksum mismatch for `{path}`")]
    ChecksumMismatch {
        /// Asset path.
        path: String,
    },
    /// A declared content hash does not match the package bytes.
    #[error("preset asset `{path}` hash mismatch")]
    AssetHashMismatch {
        /// Asset path.
        path: String,
    },
    /// A referenced asset is missing from the codec's asset cache.
    #[error("required preset asset `{path}` is unavailable")]
    MissingAsset {
        /// Missing path.
        path: String,
    },
    /// An asset path is not a safe relative package path.
    #[error("unsafe preset asset path `{path}`")]
    UnsafeAssetPath {
        /// Rejected path.
        path: String,
    },
}

impl From<crate::package::PackageError> for PresetError {
    fn from(error: crate::package::PackageError) -> Self {
        match error {
            crate::package::PackageError::Io(error) => Self::Io(error),
            crate::package::PackageError::UnsafeAssetPath { path } => {
                Self::UnsafeAssetPath { path }
            }
            other => Self::Package(other.into()),
        }
    }
}

/// Validate a preset without mutating a project.
pub fn validate_preset(preset: &PresetPackage) -> ValidationReport {
    let mut diagnostics = Vec::new();

    if !preset.parameters.supports_channel(preset.channel) {
        push_preset(
            &mut diagnostics,
            "PRESET-CHANNEL",
            Severity::Error,
            format!(
                "instrument parameters are not valid on preset channel {}",
                preset.channel
            ),
        );
    }

    let mut sample_ids = BTreeSet::new();
    let mut folded_paths = BTreeSet::new();
    if preset.sample_assets.len() > MAX_SAMPLES_PER_PROJECT {
        push_preset(
            &mut diagnostics,
            "PRESET-SAMPLE-LIMIT",
            Severity::Error,
            format!(
                "preset has {} samples; maximum is {MAX_SAMPLES_PER_PROJECT}",
                preset.sample_assets.len()
            ),
        );
    }
    for asset in &preset.sample_assets {
        match asset {
            PresetSampleAsset::Embedded(sample) => {
                if !sample_ids.insert(sample.id) {
                    push_preset(
                        &mut diagnostics,
                        "PRESET-SAMPLE-DUPLICATE",
                        Severity::Error,
                        format!("duplicate preset sample id {}", sample.id.0),
                    );
                }
                validate_sample(&mut diagnostics, sample, &None, &mut folded_paths);
            }
            PresetSampleAsset::Unresolved(reference) => {
                if !sample_ids.insert(reference.preset_local_id) {
                    push_preset(
                        &mut diagnostics,
                        "PRESET-SAMPLE-DUPLICATE",
                        Severity::Error,
                        format!("duplicate preset sample id {}", reference.preset_local_id.0),
                    );
                }
                if reference.name.trim().is_empty() {
                    push_preset(
                        &mut diagnostics,
                        "PRESET-SAMPLE-NAME",
                        Severity::Error,
                        "unresolved preset samples require a name",
                    );
                }
            }
        }
    }

    if let InstrumentParameters::Dmc { instrument } = &preset.parameters
        && !sample_ids.contains(&instrument.sample)
    {
        push_preset(
            &mut diagnostics,
            "PRESET-SAMPLE-MISSING",
            Severity::Error,
            format!(
                "DMC instrument references preset sample {} but no sample asset exists",
                instrument.sample.0
            ),
        );
    }

    ValidationReport { diagnostics }
}

/// Import a preset into a project atomically.
///
/// Embedded samples receive new project-local IDs. Unresolved preset samples
/// must be mapped explicitly through `unresolved_samples` to an existing
/// project sample. The caller should run this inside a domain transaction so a
/// validation failure leaves the open project untouched.
pub fn import_preset_into(
    project: &mut Project,
    preset: PresetPackage,
    unresolved_samples: &BTreeMap<SampleId, SampleId>,
) -> Result<PresetImportResult, PresetError> {
    let report = validate_preset(&preset);
    if !report.is_valid() {
        return Err(PresetError::InvalidPreset { report });
    }
    let mut warnings = report.warnings().cloned().collect::<Vec<_>>();
    let unimported_extensions = preset.extensions.keys().cloned().collect::<Vec<_>>();

    let mut sample_id_map = BTreeMap::new();
    let mut asset_path_map = Vec::new();
    for asset in &preset.sample_assets {
        match asset {
            PresetSampleAsset::Embedded(sample) => {
                let new_id = SampleId(allocate_id(project)?);
                let mut embedded = sample.clone();
                embedded.id = new_id;

                let new_source = remapped_source_path(new_id, sample);
                asset_path_map.push((sample.source.path.clone(), new_source.clone()));
                embedded.source.path = new_source;
                for variant in &sample.variants {
                    let new_path = remapped_variant_path(new_id, variant.conversion.region);
                    asset_path_map.push((variant.converted.path.clone(), new_path.clone()));
                }
                for variant in &mut embedded.variants {
                    variant.converted.path =
                        remapped_variant_path(new_id, variant.conversion.region);
                }

                sample_id_map.insert(sample.id, new_id);
                project.samples.push(embedded);
            }
            PresetSampleAsset::Unresolved(reference) => {
                let target = unresolved_samples.get(&reference.preset_local_id).ok_or(
                    PresetError::UnresolvedSample {
                        preset_local_id: reference.preset_local_id,
                        name: reference.name.clone(),
                    },
                )?;
                let target_sample = project
                    .samples
                    .iter()
                    .find(|sample| sample.id == *target)
                    .ok_or(PresetError::UnresolvedTargetMissing { target: *target })?;
                if !optional_sha256_matches(reference.source_sha256, &target_sample.source.sha256)
                    || !reference.converted_sha256.is_none_or(|declared| {
                        target_sample
                            .variants
                            .iter()
                            .any(|variant| hex_string_matches(declared, &variant.converted.sha256))
                    })
                {
                    return Err(PresetError::UnresolvedHashMismatch {
                        preset_local_id: reference.preset_local_id,
                        target: *target,
                    });
                }
                sample_id_map.insert(reference.preset_local_id, *target);
            }
        }
    }

    let mut parameters = preset.parameters;
    if let InstrumentParameters::Dmc {
        instrument: DmcInstrument { sample, .. },
    } = &mut parameters
    {
        *sample = *sample_id_map
            .get(sample)
            .ok_or(PresetError::UnresolvedSample {
                preset_local_id: *sample,
                name: "DMC instrument sample".to_owned(),
            })?;
    }

    let instrument_id = InstrumentId(allocate_id(project)?);
    project.instruments.push(Instrument {
        id: instrument_id,
        name: preset.name,
        tags: preset.tags,
        preset_metadata: Some(preset.metadata),
        parameters,
        sequences: preset.sequences,
        extensions: BTreeMap::new(),
    });

    if !unimported_extensions.is_empty() {
        warnings.push(Diagnostic {
            rule_id: RuleId::new("PRESET-EXTENSIONS-NOT-IMPORTED"),
            severity: Severity::Warning,
            layer: RuleLayer::ProductPolicy,
            stage: AnalysisStage::SchemaReference,
            message: format!(
                "preset extensions were not imported: {}",
                unimported_extensions.join(", ")
            ),
            location: Some(crate::validation::ProjectLocation::Instrument {
                instrument: instrument_id,
            }),
        });
    }

    Ok(PresetImportResult {
        instrument: instrument_id,
        sample_id_map: sample_id_map.into_iter().collect(),
        asset_path_map,
        warnings,
    })
}

fn remapped_source_path(new_id: SampleId, sample: &DmcSample) -> String {
    let extension = std::path::Path::new(&sample.source.path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(|extension| format!(".{extension}"))
        .or_else(|| {
            if sample.source.format.is_empty() {
                None
            } else {
                Some(format!(".{}", sample.source.format))
            }
        })
        .unwrap_or_default();
    format!("assets/samples/{}/source{extension}", new_id.0)
}

fn remapped_variant_path(new_id: SampleId, region: nes_hardware::Region) -> String {
    format!("assets/samples/{}/{}.dmc", new_id.0, region.as_str())
}

fn allocate_id(project: &mut Project) -> Result<u32, PresetError> {
    let id = project.next_id;
    project.next_id = id.checked_add(1).ok_or(PresetError::IdSpaceExhausted)?;
    Ok(id)
}

fn optional_sha256_matches(declared: Option<[u8; 32]>, actual_hex: &str) -> bool {
    declared.is_none_or(|bytes| hex_string_matches(bytes, actual_hex))
}

fn hex_string_matches(bytes: [u8; 32], actual_hex: &str) -> bool {
    actual_hex.eq_ignore_ascii_case(&hex::encode(bytes))
}

fn push_preset(
    diagnostics: &mut Vec<Diagnostic>,
    rule_id: &str,
    severity: Severity,
    message: impl Into<String>,
) {
    diagnostics.push(Diagnostic {
        rule_id: RuleId::new(rule_id),
        severity,
        layer: RuleLayer::Integrity,
        stage: AnalysisStage::SchemaReference,
        message: message.into(),
        location: None,
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use nes_hardware::Channel;

    use super::{
        PresetError, PresetPackage, PresetSampleAsset, PresetSampleReference, import_preset_into,
        validate_preset,
    };
    use crate::ids::{DutyIndex, ProjectId, SampleId, SectionId, SongId};
    use crate::instrument::{
        DmcInstrument, InstrumentParameters, InstrumentSequences, LengthPolicy, PresetMetadata,
        PulseInstrument, PulseVolumeMode,
    };
    use crate::project::{
        AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration,
        HardwareProfile, Project, ProjectMetadata, ValidationPreferences,
    };
    use crate::song::{OrderRow, RefreshProfile, Section, Song, SongTiming};

    fn empty_project() -> Project {
        Project {
            id: ProjectId(1),
            metadata: ProjectMetadata {
                title: "empty".to_owned(),
                author: String::new(),
                copyright: String::new(),
                comments: String::new(),
                created_with: "test".to_owned(),
                revision: 0,
            },
            hardware: HardwareProfile {
                model: BaseApuModel::Rp2a03,
                accuracy: AccuracyProfile::DocumentedDigital,
            },
            songs: vec![Song {
                id: SongId(2),
                name: "song".to_owned(),
                timing: SongTiming {
                    ticks_per_row: vec![1],
                    rows_per_beat: 4,
                    refresh: RefreshProfile::Standard,
                },
                sections: vec![Section {
                    id: SectionId(3),
                    name: "section".to_owned(),
                    color: None,
                    orders: vec![OrderRow {
                        row_count: 16,
                        cells: [None; 5],
                    }],
                }],
                loops: Vec::new(),
                extensions: BTreeMap::new(),
            }],
            patterns: Vec::new(),
            instruments: Vec::new(),
            samples: Vec::new(),
            export: ExportConfiguration {
                driver: DriverRef {
                    id: "test".to_owned(),
                    version: "1".to_owned(),
                },
            },
            validation: ValidationPreferences {
                mode: CompositionMode::Composer,
                suppressions: Vec::new(),
            },
            extensions: BTreeMap::new(),
            next_id: 100,
        }
    }

    fn pulse_preset() -> PresetPackage {
        PresetPackage {
            name: "Lead".to_owned(),
            tags: vec!["lead".to_owned()],
            channel: Channel::Pulse1,
            metadata: PresetMetadata {
                author: "test".to_owned(),
                description: "test preset".to_owned(),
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
            extensions: BTreeMap::new(),
        }
    }

    #[test]
    fn channel_mismatch_is_a_preset_integrity_error() {
        let mut preset = pulse_preset();
        preset.channel = Channel::Noise;
        let report = validate_preset(&preset);
        assert!(report.errors().any(|d| d.rule_id.0 == "PRESET-CHANNEL"));
    }

    #[test]
    fn unresolved_dmc_sample_requires_an_explicit_mapping() {
        let mut preset = pulse_preset();
        preset.channel = Channel::Dmc;
        preset.parameters = InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample: SampleId(7),
                looped: false,
                initial_output: None,
            },
        };
        preset.sample_assets = vec![PresetSampleAsset::Unresolved(PresetSampleReference {
            preset_local_id: SampleId(7),
            name: "Kick".to_owned(),
            source_sha256: None,
            converted_sha256: None,
        })];
        let mut project = empty_project();
        match import_preset_into(&mut project, preset, &BTreeMap::new()) {
            Err(PresetError::UnresolvedSample {
                preset_local_id, ..
            }) => {
                assert_eq!(preset_local_id, SampleId(7));
            }
            other => panic!("expected an unresolved sample error, got {other:?}"),
        }
    }

    #[test]
    fn pulse_preset_import_allocates_a_new_instrument_id() {
        let mut project = empty_project();
        let next_id = project.next_id;
        let result = import_preset_into(&mut project, pulse_preset(), &BTreeMap::new()).unwrap();
        assert_eq!(result.instrument.0, next_id);
        assert_eq!(project.next_id, next_id + 1);
        assert_eq!(project.instruments.len(), 1);
        assert_eq!(
            project.instruments[0]
                .preset_metadata
                .as_ref()
                .unwrap()
                .author,
            "test"
        );
    }
}
