//! Project root and cross-cutting configuration.

use std::collections::BTreeMap;

use nes_hardware::Region;
use serde::{Deserialize, Serialize};

use crate::ids::ProjectId;
use crate::instrument::Instrument;
use crate::pattern::Pattern;
use crate::sample::DmcSample;
use crate::song::Song;
use crate::validation::{RuleId, SuppressionScope};

/// Forward-compatible namespaced extension data. Unknown keys are preserved.
pub type Extensions = BTreeMap<String, serde_json::Value>;

/// Canonical editable ChipComposer project.
///
/// The project is the root of the persisted document. It contains musical
/// intent only; APU state, audio buffers, device handles, and GUI selection do
/// not belong here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// Project identity.
    pub id: ProjectId,
    /// Human-facing metadata.
    pub metadata: ProjectMetadata,
    /// Hardware model and accuracy profile.
    pub hardware: HardwareProfile,
    /// Songs in this project.
    pub songs: Vec<Song>,
    /// Reusable channel patterns.
    pub patterns: Vec<Pattern>,
    /// Instruments.
    pub instruments: Vec<Instrument>,
    /// DMC sample metadata and converted variants.
    pub samples: Vec<DmcSample>,
    /// Export/driver selection.
    pub export: ExportConfiguration,
    /// Validation mode and suppressions.
    pub validation: ValidationPreferences,
    /// Preserved third-party extension data.
    pub extensions: Extensions,
    /// Next project-local ID to allocate. Never reused during a project's life.
    pub next_id: u32,
}

impl Project {
    /// Project identity.
    pub const fn id(&self) -> ProjectId {
        self.id
    }

    /// Human-facing metadata.
    pub const fn metadata(&self) -> &ProjectMetadata {
        &self.metadata
    }

    /// Hardware profile.
    pub const fn hardware(&self) -> &HardwareProfile {
        &self.hardware
    }

    /// Songs.
    pub fn songs(&self) -> &[Song] {
        &self.songs
    }

    /// Reusable patterns.
    pub fn patterns(&self) -> &[Pattern] {
        &self.patterns
    }

    /// Instruments.
    pub fn instruments(&self) -> &[Instrument] {
        &self.instruments
    }

    /// DMC samples.
    pub fn samples(&self) -> &[DmcSample] {
        &self.samples
    }

    /// Export/driver configuration.
    pub const fn export(&self) -> &ExportConfiguration {
        &self.export
    }

    /// Validation preferences.
    pub const fn validation(&self) -> &ValidationPreferences {
        &self.validation
    }

    /// Preserved extension data.
    pub const fn extensions(&self) -> &Extensions {
        &self.extensions
    }

    /// Next project-local ID.
    pub const fn next_id(&self) -> u32 {
        self.next_id
    }
}

/// Human-facing project metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectMetadata {
    /// Project title.
    pub title: String,
    /// Author name.
    pub author: String,
    /// Copyright notice.
    pub copyright: String,
    /// Free-form comments.
    pub comments: String,
    /// Application version that created the document. Informational only.
    pub created_with: String,
    /// Committed document revision. Incremented by domain transactions.
    pub revision: u64,
}

/// Hardware model and declared accuracy profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardwareProfile {
    /// Base APU model.
    pub model: BaseApuModel,
    /// Accuracy profile selected for this project.
    pub accuracy: AccuracyProfile,
}

/// Base APU model. Expansion audio is deliberately absent from v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaseApuModel {
    /// NTSC RP2A03.
    #[serde(rename = "rp2a03")]
    Rp2a03,
    /// PAL RP2A07.
    #[serde(rename = "rp2a07")]
    Rp2a07,
}

impl BaseApuModel {
    /// Region derived from the model, never serialized as a second value.
    pub const fn region(self) -> Region {
        match self {
            Self::Rp2a03 => Region::Ntsc,
            Self::Rp2a07 => Region::Pal,
        }
    }
}

/// Declared emulation accuracy profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccuracyProfile {
    /// Documented digital behavior, without analog console claims.
    #[serde(rename = "documented_digital")]
    DocumentedDigital,
    /// Console-compatible preview profile.
    #[serde(rename = "console_compatible_preview")]
    ConsoleCompatiblePreview,
}

/// Export/driver configuration.
///
/// Milestone 1 stores the selected driver reference only. NSF/game/render/MIDI
/// option groups are deferred until the export milestone and the project format
/// is frozen; adding them later requires a documented format-version bump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportConfiguration {
    /// Selected driver reference.
    pub driver: DriverRef,
}

/// Versioned driver reference resolved through an injected provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverRef {
    /// Stable driver identifier.
    pub id: String,
    /// Driver version string.
    pub version: String,
}

/// Validation mode and warning suppressions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationPreferences {
    /// Active composition mode.
    pub mode: CompositionMode,
    /// User warning suppressions. Strict errors are never suppressible.
    pub suppressions: Vec<WarningSuppression>,
}

/// Composition validation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompositionMode {
    /// Commit representable data and report compatibility diagnostics.
    #[serde(rename = "composer")]
    Composer,
    /// Reject hardware/driver errors before commit.
    #[serde(rename = "strict_target")]
    StrictTarget,
}

/// A user-requested warning suppression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarningSuppression {
    /// Rule being suppressed.
    pub rule_id: RuleId,
    /// Scope of the suppression.
    pub scope: SuppressionScope,
    /// Required human-readable reason.
    pub reason: String,
}
