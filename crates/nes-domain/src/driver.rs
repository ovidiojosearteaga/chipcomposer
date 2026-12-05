//! Injected, versioned driver profiles and driver-capability diagnostics.
//!
//! A driver profile describes runtime capabilities. It is resolved from a
//! provider, never trusted from a project file, and never substitutes for APU
//! hardware facts. The structure is deliberately minimal and provisional; it
//! grows only with documented driver rules and fixtures.

use std::collections::{BTreeMap, BTreeSet};

use nes_hardware::{Channel, Region};

use crate::ids::MidiNote;
use crate::pattern::EffectId;
use crate::project::{DriverRef, Project};
use crate::validation::{
    AnalysisStage, Diagnostic, ProjectLocation, RuleId, RuleLayer, Severity, ValidationReport,
    validate_integrity,
};

/// A driver-provided musical note range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteRange {
    lowest: MidiNote,
    highest: MidiNote,
}

impl NoteRange {
    /// Construct an inclusive note range, rejecting an inverted order.
    pub fn new(lowest: MidiNote, highest: MidiNote) -> Result<Self, NoteRangeError> {
        if lowest.0 > highest.0 {
            return Err(NoteRangeError::Inverted { lowest, highest });
        }
        Ok(Self { lowest, highest })
    }

    /// Lowest supported MIDI note.
    pub const fn lowest(self) -> MidiNote {
        self.lowest
    }

    /// Highest supported MIDI note.
    pub const fn highest(self) -> MidiNote {
        self.highest
    }

    /// Whether `note` is inside the inclusive range.
    pub const fn contains(self, note: MidiNote) -> bool {
        note.0 >= self.lowest.0 && note.0 <= self.highest.0
    }
}

/// Failure to construct a valid note range.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NoteRangeError {
    /// Lowest note is above the highest note.
    #[error("note range is inverted: lowest {lowest:?} exceeds highest {highest:?}")]
    Inverted {
        /// Lowest note supplied.
        lowest: MidiNote,
        /// Highest note supplied.
        highest: MidiNote,
    },
}

/// Driver software/resource limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DriverLimits {
    /// Maximum songs in one project.
    pub max_songs: usize,
    /// Maximum rows in one pattern or order row.
    pub max_pattern_rows: u32,
    /// Maximum order rows in one song.
    pub max_orders_per_song: u32,
    /// Maximum instruments in one project.
    pub max_instruments: usize,
    /// Maximum DMC samples in one project.
    pub max_samples: usize,
}

impl DriverLimits {
    /// Construct a driver limit set.
    pub const fn new(
        max_songs: usize,
        max_pattern_rows: u32,
        max_orders_per_song: u32,
        max_instruments: usize,
        max_samples: usize,
    ) -> Self {
        Self {
            max_songs,
            max_pattern_rows,
            max_orders_per_song,
            max_instruments,
            max_samples,
        }
    }
}

/// Capabilities of one exact driver version.
///
/// This is not a serialized project authority and does not encode source or
/// binary provenance; those fields belong to the driver registry/export
/// contracts. The profile is injected into the domain transaction layer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DriverProfile {
    /// Exact driver identity this profile describes.
    pub reference: DriverRef,
    /// Capability-profile version.
    pub profile_version: u32,
    /// Supported hardware regions.
    pub supported_regions: BTreeSet<Region>,
    /// Supported APU channels.
    pub supported_channels: BTreeSet<Channel>,
    /// Whether arbitrary song refresh profiles are representable.
    pub supports_custom_refresh: bool,
    /// Optional driver note range; `None` means no additional range rule.
    pub note_range: Option<NoteRange>,
    /// Effect IDs the exact driver version can execute.
    pub supported_effects: BTreeSet<EffectId>,
    /// Driver software/resource limits.
    pub limits: DriverLimits,
}

impl DriverProfile {
    /// Construct a provisional driver capability profile.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        reference: DriverRef,
        profile_version: u32,
        supported_regions: BTreeSet<Region>,
        supported_channels: BTreeSet<Channel>,
        supports_custom_refresh: bool,
        note_range: Option<NoteRange>,
        supported_effects: BTreeSet<EffectId>,
        limits: DriverLimits,
    ) -> Self {
        Self {
            reference,
            profile_version,
            supported_regions,
            supported_channels,
            supports_custom_refresh,
            note_range,
            supported_effects,
            limits,
        }
    }
}

/// Failure to resolve a driver reference.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DriverResolutionError {
    /// No profile is registered for the exact reference.
    #[error("driver `{id}` version `{version}` is not registered")]
    NotFound {
        /// Driver identifier.
        id: String,
        /// Driver version.
        version: String,
    },
}

/// Resolves an exact driver reference to its capability profile.
pub trait DriverProvider: Send + Sync {
    /// Resolve an exact driver/version pair.
    fn resolve(&self, driver: &DriverRef) -> Result<DriverProfile, DriverResolutionError>;
}

/// Deterministic in-process driver registry for headless tests and adapters.
#[derive(Debug, Default, Clone)]
pub struct StaticDriverProvider {
    profiles: BTreeMap<(String, String), DriverProfile>,
}

impl StaticDriverProvider {
    /// Create an empty provider.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register or replace one exact profile. Returns the previous entry.
    pub fn insert(&mut self, profile: DriverProfile) -> Option<DriverProfile> {
        let key = (
            profile.reference.id.clone(),
            profile.reference.version.clone(),
        );
        self.profiles.insert(key, profile)
    }
}

impl DriverProvider for StaticDriverProvider {
    fn resolve(&self, driver: &DriverRef) -> Result<DriverProfile, DriverResolutionError> {
        self.profiles
            .get(&(driver.id.clone(), driver.version.clone()))
            .cloned()
            .ok_or_else(|| DriverResolutionError::NotFound {
                id: driver.id.clone(),
                version: driver.version.clone(),
            })
    }
}

/// Full validation against project integrity and one exact driver profile.
///
/// Structural integrity diagnostics come first, followed by deterministic
/// driver-capability diagnostics. Neither layer is relabeled as the other.
pub fn validate_project(project: &Project, target: &DriverProfile) -> ValidationReport {
    let mut report = validate_integrity(project);
    let driver_report = validate_against_driver(project, target);
    report.diagnostics.extend(driver_report.diagnostics);
    report
}

/// Run only driver-capability checks.
pub fn validate_against_driver(project: &Project, target: &DriverProfile) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let region = project.hardware.model.region();

    if !target.supported_regions.contains(&region) {
        push_driver(
            &mut diagnostics,
            "DRV-REGION",
            format!("driver does not support project region {region}"),
            None,
        );
    }

    if project.songs.len() > target.limits.max_songs {
        push_driver(
            &mut diagnostics,
            "DRV-LIMIT",
            format!(
                "project has {} songs; driver limit is {}",
                project.songs.len(),
                target.limits.max_songs
            ),
            None,
        );
    }
    if project.instruments.len() > target.limits.max_instruments {
        push_driver(
            &mut diagnostics,
            "DRV-LIMIT",
            format!(
                "project has {} instruments; driver limit is {}",
                project.instruments.len(),
                target.limits.max_instruments
            ),
            None,
        );
    }
    if project.samples.len() > target.limits.max_samples {
        push_driver(
            &mut diagnostics,
            "DRV-LIMIT",
            format!(
                "project has {} DMC samples; driver limit is {}",
                project.samples.len(),
                target.limits.max_samples
            ),
            None,
        );
    }

    for pattern in &project.patterns {
        let location = ProjectLocation::Event {
            pattern: pattern.id,
            row: crate::ids::RowIndex(0),
            field: crate::ids::FieldId::new("channel"),
        };
        if !target.supported_channels.contains(&pattern.channel) {
            push_driver(
                &mut diagnostics,
                "DRV-CHANNEL",
                format!(
                    "pattern {} uses {}, which the driver does not support",
                    pattern.id.0, pattern.channel
                ),
                Some(location.clone()),
            );
        }
        if pattern.row_count > target.limits.max_pattern_rows {
            push_driver(
                &mut diagnostics,
                "DRV-LIMIT",
                format!(
                    "pattern {} has {} rows; driver limit is {}",
                    pattern.id.0, pattern.row_count, target.limits.max_pattern_rows
                ),
                Some(ProjectLocation::Event {
                    pattern: pattern.id,
                    row: crate::ids::RowIndex(0),
                    field: crate::ids::FieldId::new("row_count"),
                }),
            );
        }
        if let Some(range) = target.note_range {
            for row in &pattern.rows {
                if let Some(note) = &row.note
                    && let crate::pattern::NoteValue::Chromatic { midi } = &note.value
                    && !range.contains(*midi)
                {
                    push_driver(
                        &mut diagnostics,
                        "DRV-NOTE-RANGE",
                        format!(
                            "MIDI note {} is outside driver range {}..={}",
                            midi.0,
                            range.lowest().0,
                            range.highest().0
                        ),
                        Some(ProjectLocation::Event {
                            pattern: pattern.id,
                            row: row.row,
                            field: crate::ids::FieldId::new("note"),
                        }),
                    );
                }
            }
        }
        for row in &pattern.rows {
            for effect in &row.effects {
                if !target.supported_effects.contains(&effect.effect) {
                    push_driver(
                        &mut diagnostics,
                        "DRV-EFFECT",
                        format!("driver does not support effect `{}`", effect.effect.0),
                        Some(ProjectLocation::Event {
                            pattern: pattern.id,
                            row: row.row,
                            field: crate::ids::FieldId::new(format!("effect:{}", effect.column)),
                        }),
                    );
                }
            }
        }
    }

    for song in &project.songs {
        let mut orders = 0u32;
        for section in &song.sections {
            orders = orders.saturating_add(section.orders.len() as u32);
            for (index, order) in section.orders.iter().enumerate() {
                if order.row_count > target.limits.max_pattern_rows {
                    push_driver(
                        &mut diagnostics,
                        "DRV-LIMIT",
                        format!(
                            "order row {index} in song {} has {} rows; driver limit is {}",
                            song.id.0, order.row_count, target.limits.max_pattern_rows
                        ),
                        Some(ProjectLocation::Section {
                            song: song.id,
                            section: section.id,
                        }),
                    );
                }
            }
        }
        if orders > target.limits.max_orders_per_song {
            push_driver(
                &mut diagnostics,
                "DRV-LIMIT",
                format!(
                    "song {} has {orders} order rows; driver limit is {}",
                    song.id.0, target.limits.max_orders_per_song
                ),
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
        if !target.supports_custom_refresh
            && matches!(
                song.timing.refresh,
                crate::song::RefreshProfile::CustomRefresh { .. }
            )
        {
            push_driver(
                &mut diagnostics,
                "DRV-TEMPO",
                "driver does not support a custom refresh period",
                Some(ProjectLocation::Song { song: song.id }),
            );
        }
    }

    ValidationReport { diagnostics }
}

fn push_driver(
    diagnostics: &mut Vec<Diagnostic>,
    rule_id: &str,
    message: impl Into<String>,
    location: Option<ProjectLocation>,
) {
    diagnostics.push(Diagnostic {
        rule_id: RuleId::new(rule_id),
        severity: Severity::Error,
        layer: RuleLayer::Driver,
        stage: AnalysisStage::DriverCapability,
        message: message.into(),
        location,
    });
}

#[cfg(test)]
mod tests {
    use super::{NoteRange, NoteRangeError};
    use crate::ids::MidiNote;

    #[test]
    fn inverted_note_range_is_rejected() {
        assert!(matches!(
            NoteRange::new(MidiNote(72), MidiNote(60)),
            Err(NoteRangeError::Inverted { .. })
        ));
        let range = NoteRange::new(MidiNote(60), MidiNote(72)).unwrap();
        assert_eq!(range.lowest(), MidiNote(60));
        assert_eq!(range.highest(), MidiNote(72));
        assert!(range.contains(MidiNote(60)));
        assert!(range.contains(MidiNote(72)));
        assert!(!range.contains(MidiNote(59)));
    }
}
