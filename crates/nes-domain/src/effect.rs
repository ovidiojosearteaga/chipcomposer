//! Effect registry schema and static effect-data validation.
//!
//! Effects are stored domain data. The registry describes their stable identity,
//! operand shape, applicable channels, and a structural timing/display
//! classification. It does **not** execute or schedule effects; tick/effect
//! execution belongs to `nes-engine`.

use std::collections::{BTreeMap, BTreeSet};

use nes_hardware::Channel;

use crate::ids::FieldId;
use crate::pattern::{EffectId, EffectOperand};
use crate::project::Project;
use crate::validation::{
    AnalysisStage, Diagnostic, ProjectLocation, RuleId, RuleLayer, Severity, ValidationReport,
};

/// Operand shape accepted by one effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EffectOperandKind {
    /// No operand.
    None,
    /// One byte.
    Byte,
    /// One word.
    Word,
    /// High/low pair.
    Pair,
    /// Signed value.
    Signed,
}

impl EffectOperandKind {
    /// Whether a stored operand matches this shape.
    pub const fn matches(self, operand: &EffectOperand) -> bool {
        matches!(
            (self, operand),
            (Self::None, EffectOperand::None)
                | (Self::Byte, EffectOperand::Byte(_))
                | (Self::Word, EffectOperand::Word(_))
                | (Self::Pair, EffectOperand::Pair { .. })
                | (Self::Signed, EffectOperand::Signed(_))
        )
    }
}

/// Structural/display classification for effect metadata.
///
/// This enum does **not** schedule or execute effects. Tick/runtime behavior is
/// owned by `nes-engine` execution descriptors. The categories are descriptive
/// metadata used by editors, validation, and exporter capability mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EffectTiming {
    /// A one-row action category.
    Immediate,
    /// A value that may remain relevant across subsequent ticks; the engine
    /// decides actual scheduling and lifetime.
    Sustained,
    /// A finite one-shot action category.
    OneShot,
}

/// One registered effect capability.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EffectSpec {
    /// Stable registry key stored in projects.
    pub id: EffectId,
    /// Short display mnemonic.
    pub mnemonic: String,
    /// Required operand shape.
    pub operand: EffectOperandKind,
    /// Channels where the effect is structurally applicable.
    pub channels: BTreeSet<Channel>,
    /// Structural/display classification; not an execution schedule.
    pub timing: EffectTiming,
    /// Human-readable documentation summary.
    pub description: String,
}

impl EffectSpec {
    /// Construct a provisional effect capability descriptor.
    pub fn new(
        id: EffectId,
        mnemonic: impl Into<String>,
        operand: EffectOperandKind,
        channels: BTreeSet<Channel>,
        timing: EffectTiming,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id,
            mnemonic: mnemonic.into(),
            operand,
            channels,
            timing,
            description: description.into(),
        }
    }
}

/// Validate project integrity, one exact driver profile, and an effect registry.
///
/// [`crate::validate_project`] covers integrity plus driver capabilities;
/// this function additionally applies effect operand/channel rules.
pub fn validate_project_with_effects(
    project: &Project,
    target: &crate::driver::DriverProfile,
    registry: &EffectRegistry,
) -> ValidationReport {
    let mut report = crate::driver::validate_project(project, target);
    let effects = registry.validate(project);
    report.diagnostics.extend(effects.diagnostics);
    report
}

/// Deterministic effect registry.
#[derive(Debug, Default, Clone)]
pub struct EffectRegistry {
    specs: BTreeMap<EffectId, EffectSpec>,
}

impl EffectRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create the provisional built-in registry used by current fixtures.
    ///
    /// Production effect IDs, encodings, and driver mappings still require the
    /// documented registry/driver review. These entries are deliberately small
    /// and namespaced to the examples already present in the specification.
    pub fn with_provisional_builtins() -> Self {
        let mut registry = Self::new();
        let pitch_channels = BTreeSet::from([Channel::Pulse1, Channel::Pulse2, Channel::Triangle]);
        let volume_channels = BTreeSet::from([Channel::Pulse1, Channel::Pulse2, Channel::Noise]);
        registry.insert(EffectSpec {
            id: EffectId("pitch.slide_up".to_owned()),
            mnemonic: "PSU".to_owned(),
            operand: EffectOperandKind::Byte,
            channels: pitch_channels.clone(),
            timing: EffectTiming::Sustained,
            description: "Pitch slide upward by an unsigned step.".to_owned(),
        });
        registry.insert(EffectSpec {
            id: EffectId("pitch.slide_down".to_owned()),
            mnemonic: "PSD".to_owned(),
            operand: EffectOperandKind::Byte,
            channels: pitch_channels.clone(),
            timing: EffectTiming::Sustained,
            description: "Pitch slide downward by an unsigned step.".to_owned(),
        });
        registry.insert(EffectSpec {
            id: EffectId("pitch.bend".to_owned()),
            mnemonic: "PBN".to_owned(),
            operand: EffectOperandKind::Signed,
            channels: pitch_channels,
            timing: EffectTiming::Sustained,
            description: "Signed pitch bend step.".to_owned(),
        });
        registry.insert(EffectSpec {
            id: EffectId("volume.set".to_owned()),
            mnemonic: "VOL".to_owned(),
            operand: EffectOperandKind::Byte,
            channels: volume_channels,
            timing: EffectTiming::Immediate,
            description: "Set the active driver-level volume.".to_owned(),
        });
        registry
    }

    /// Register or replace one effect. Returns the previous entry.
    pub fn insert(&mut self, spec: EffectSpec) -> Option<EffectSpec> {
        self.specs.insert(spec.id.clone(), spec)
    }

    /// Look up an effect by stable ID.
    pub fn get(&self, id: &EffectId) -> Option<&EffectSpec> {
        self.specs.get(id)
    }

    /// All registered effects in stable ID order.
    pub fn specs(&self) -> impl Iterator<Item = &EffectSpec> {
        self.specs.values()
    }

    /// Validate all stored effect events against this registry.
    ///
    /// Unknown effects are warnings because Composer mode may preserve
    /// project-specific or not-yet-registered data. Operand-shape and channel
    /// mismatches are structural errors. Driver support is checked separately by
    /// [`crate::validate_against_driver`].
    pub fn validate(&self, project: &Project) -> ValidationReport {
        let mut diagnostics = Vec::new();
        for pattern in &project.patterns {
            for row in &pattern.rows {
                for effect in &row.effects {
                    let location = Some(ProjectLocation::Event {
                        pattern: pattern.id,
                        row: row.row,
                        field: FieldId::new(format!("effect:{}", effect.column)),
                    });
                    let Some(spec) = self.specs.get(&effect.effect) else {
                        push_effect(
                            &mut diagnostics,
                            "EFFECT-UNKNOWN",
                            Severity::Warning,
                            RuleLayer::Integrity,
                            format!(
                                "effect `{}` is not present in the registry",
                                effect.effect.0
                            ),
                            location,
                        );
                        continue;
                    };
                    if !spec.operand.matches(&effect.operand) {
                        push_effect(
                            &mut diagnostics,
                            "EFFECT-OPERAND",
                            Severity::Error,
                            RuleLayer::Integrity,
                            format!(
                                "effect `{}` does not accept the stored operand",
                                effect.effect.0
                            ),
                            location.clone(),
                        );
                    }
                    if !spec.channels.contains(&pattern.channel) {
                        push_effect(
                            &mut diagnostics,
                            "EFFECT-CHANNEL",
                            Severity::Error,
                            RuleLayer::Integrity,
                            format!(
                                "effect `{}` does not apply to {}",
                                effect.effect.0, pattern.channel
                            ),
                            location,
                        );
                    }
                }
            }
        }
        ValidationReport { diagnostics }
    }
}

fn push_effect(
    diagnostics: &mut Vec<Diagnostic>,
    rule_id: &str,
    severity: Severity,
    layer: RuleLayer,
    message: impl Into<String>,
    location: Option<ProjectLocation>,
) {
    diagnostics.push(Diagnostic {
        rule_id: RuleId::new(rule_id),
        severity,
        layer,
        stage: AnalysisStage::SchemaReference,
        message: message.into(),
        location,
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use nes_hardware::Channel;

    use super::{EffectOperandKind, EffectRegistry, EffectSpec, EffectTiming};
    use crate::ids::{PatternId, ProjectId, RowIndex, SectionId, SongId};
    use crate::pattern::{EffectEvent, EffectId, EffectOperand, Pattern, PatternRow};
    use crate::project::{
        AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration,
        HardwareProfile, Project, ProjectMetadata, ValidationPreferences,
    };
    use crate::song::{OrderRow, RefreshProfile, Section, Song, SongTiming};

    fn project_with_effects(effects: Vec<EffectEvent>, channel: Channel) -> Project {
        Project {
            id: ProjectId(1),
            metadata: ProjectMetadata {
                title: "effects".to_owned(),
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
                        cells: [Some(PatternId(4)), None, None, None, None],
                    }],
                }],
                loops: Vec::new(),
                extensions: BTreeMap::new(),
            }],
            patterns: vec![Pattern {
                id: PatternId(4),
                name: "pattern".to_owned(),
                channel,
                row_count: 16,
                rows: vec![PatternRow {
                    row: RowIndex(0),
                    note: None,
                    instrument: None,
                    volume: None,
                    effects,
                }],
            }],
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
            next_id: 5,
        }
    }

    fn effect(id: &str, operand: EffectOperand) -> EffectEvent {
        EffectEvent {
            column: 0,
            effect: EffectId(id.to_owned()),
            operand,
        }
    }

    #[test]
    fn builtins_validate_matching_operands_and_channels() {
        let registry = EffectRegistry::with_provisional_builtins();
        let project = project_with_effects(
            vec![effect("pitch.slide_up", EffectOperand::Byte(1))],
            Channel::Pulse1,
        );
        let report = registry.validate(&project);
        assert!(report.diagnostics.is_empty(), "{report:?}");
    }

    #[test]
    fn unknown_effects_are_warnings_for_composer_data() {
        let registry = EffectRegistry::with_provisional_builtins();
        let project = project_with_effects(
            vec![effect("x.example.custom", EffectOperand::None)],
            Channel::Pulse1,
        );
        let report = registry.validate(&project);
        assert_eq!(report.error_count(), 0);
        assert!(
            report
                .warnings()
                .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-UNKNOWN")
        );
    }

    #[test]
    fn operand_and_channel_mismatches_are_errors() {
        let registry = EffectRegistry::with_provisional_builtins();
        let project = project_with_effects(
            vec![effect("pitch.slide_up", EffectOperand::Word(1))],
            Channel::Noise,
        );
        let report = registry.validate(&project);
        assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-OPERAND")
        );
        assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "EFFECT-CHANNEL")
        );
    }

    #[test]
    fn registry_replacement_is_deterministic() {
        let mut registry = EffectRegistry::new();
        let spec = EffectSpec {
            id: EffectId("x.example.effect".to_owned()),
            mnemonic: "X".to_owned(),
            operand: EffectOperandKind::Pair,
            channels: [Channel::Triangle].into_iter().collect(),
            timing: EffectTiming::OneShot,
            description: "test".to_owned(),
        };
        assert!(registry.insert(spec.clone()).is_none());
        assert_eq!(registry.get(&spec.id), Some(&spec));
        assert_eq!(registry.specs().count(), 1);
    }
}
