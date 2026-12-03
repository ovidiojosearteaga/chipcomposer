//! DMC sample metadata and deterministic conversion settings.

use nes_hardware::Region;
use serde::{Deserialize, Serialize};

use crate::ids::{PeriodIndex, SampleId};

/// A DMC sample with source metadata and one or more converted variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DmcSample {
    /// Sample identity.
    pub id: SampleId,
    /// Display name.
    pub name: String,
    /// Preserved source asset.
    pub source: SourceAudioAsset,
    /// Converted variants. At least one is required for a valid sample.
    pub variants: Vec<DpcmVariant>,
}

/// Preserved source audio asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceAudioAsset {
    /// Portable package-relative path.
    pub path: String,
    /// SHA-256 of the source bytes.
    pub sha256: String,
    /// Source format label (for example `wav` or `dmc`).
    pub format: String,
}

/// One region-specific converted DMC variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DpcmVariant {
    /// Conversion settings that produced this variant.
    pub conversion: DpcmConversionSettings,
    /// Converted asset.
    pub converted: ConvertedSampleRef,
    /// Driver memory placements.
    pub placements: Vec<SamplePlacement>,
}

/// Converted DMC asset reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConvertedSampleRef {
    /// Portable package-relative path.
    pub path: String,
    /// SHA-256 of the converted bytes.
    pub sha256: String,
    /// Converted byte length.
    pub byte_len: u32,
    /// Encoder identity/version.
    pub encoder_version: String,
}

/// Driver memory placement for a converted sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplePlacement {
    /// Driver bank number.
    pub driver_bank: u32,
    /// CPU address.
    pub cpu_address: u16,
}

/// Complete deterministic conversion settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DpcmConversionSettings {
    /// Source interpretation.
    pub source_mode: DpcmSourceMode,
    /// Region whose DMC rate table is used.
    #[serde(with = "crate::serde_helpers::region")]
    pub region: Region,
    /// Downmix strategy for multi-channel sources.
    pub downmix: DownmixMode,
    /// Optional source frame trim.
    pub trim_frames: Option<TrimRange>,
    /// Fixed-point gain in milli-decibels.
    pub gain_milli_db: i32,
    /// Resampler identity.
    pub resampler: String,
    /// Resampler version.
    pub resampler_version: String,
    /// Target DMC rate index `0..=15`.
    pub target_rate_index: PeriodIndex,
    /// Initial delta level.
    pub initial_delta: u8,
    /// Length legality policy.
    pub length_policy: DpcmLengthPolicy,
}

/// Source interpretation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DpcmSourceMode {
    /// Decode PCM from a WAV source.
    WavPcm,
    /// Preserve already-encoded DMC bytes.
    RawDmcPassthrough,
}

/// Multi-channel source downmix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownmixMode {
    /// Use the left channel.
    Left,
    /// Use the right channel.
    Right,
    /// Average channels.
    Mean,
    /// Use an existing mono channel.
    Mono,
    /// Use one explicit channel index.
    Channel(u8),
}

/// Source frame trim range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrimRange {
    /// Inclusive start frame.
    pub start_frame: u64,
    /// Exclusive end frame.
    pub end_frame_exclusive: u64,
}

/// Converted-length legality policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DpcmLengthPolicy {
    /// Reject illegal lengths.
    RejectIfIllegal,
    /// Pad to the next legal length.
    PadToLegal,
    /// Truncate to a legal length.
    TruncateToLegal,
}
