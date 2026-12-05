//! Static hardware compatibility validation for domain transactions.
//!
//! This pass is separate from [`crate::validate_integrity`]. Integrity errors
//! reject in both composition modes; static-hardware errors are committed in
//! Composer mode with diagnostics and rejected by Strict Target before commit.
//!
//! The implemented subset is intentionally bounded to documented, statically
//! decidable rules. Compiler, driver-layout, measured-runtime, and effect
//! execution rules do not belong here. Ambiguous warning-only rules remain
//! deferred until their policy is documented.

use std::collections::BTreeSet;

use nes_hardware::Channel;

use crate::ids::{FieldId, SampleId};
use crate::pattern::NoteValue;
use crate::project::{CompositionMode, Project};
use crate::timing::{convert_pulse_note, convert_triangle_note};
use crate::validation::{
    AnalysisStage, Diagnostic, ProjectLocation, RuleId, RuleLayer, Severity, ValidationReport,
};

/// Validate documented static hardware rules against the project region.
///
/// The pass is deterministic: patterns and samples are visited in stored order.
/// It does not resolve a driver, simulate CPU/DMA timing, or execute effects.
pub fn validate_static_hardware(project: &Project) -> ValidationReport {
    let region = project.hardware.model.region();
    let mut diagnostics = Vec::new();

    for pattern in &project.patterns {
        for row in &pattern.rows {
            let Some(note) = &row.note else {
                continue;
            };
            let NoteValue::Chromatic { midi } = &note.value else {
                continue;
            };
            let location = Some(ProjectLocation::Event {
                pattern: pattern.id,
                row: row.row,
                field: FieldId::new("note"),
            });
            match pattern.channel {
                Channel::Pulse1 | Channel::Pulse2 => {
                    let timer = convert_pulse_note(region, *midi);
                    if timer.is_out_of_range() {
                        push_hardware(
                            &mut diagnostics,
                            "HW-PULSE-TIMER-RANGE",
                            Severity::Error,
                            format!(
                                "MIDI note {} requires timer period {} on {region}, outside the 11-bit range 0..=2047",
                                midi.0, timer.required_period
                            ),
                            location,
                        );
                    } else if timer.pulse_muted {
                        push_hardware(
                            &mut diagnostics,
                            "HW-PULSE-LOW-TIMER",
                            Severity::Warning,
                            format!(
                                "MIDI note {} quantizes to pulse timer {}, which is in the documented 0..=7 silence range on {region}",
                                midi.0,
                                timer.timer.unwrap_or_default()
                            ),
                            location,
                        );
                    }
                }
                Channel::Triangle => {
                    let timer = convert_triangle_note(region, *midi);
                    if timer.is_out_of_range() {
                        push_hardware(
                            &mut diagnostics,
                            "HW-TRI-TIMER-RANGE",
                            Severity::Error,
                            format!(
                                "MIDI note {} requires timer period {} on {region}, outside the 11-bit range 0..=2047",
                                midi.0, timer.required_period
                            ),
                            location,
                        );
                    }
                }
                Channel::Noise | Channel::Dmc => {}
            }
        }
    }

    let referenced_samples: BTreeSet<SampleId> = project
        .instruments
        .iter()
        .filter_map(|instrument| match &instrument.parameters {
            crate::instrument::InstrumentParameters::Dmc { instrument } => Some(instrument.sample),
            _ => None,
        })
        .collect();

    for sample in &project.samples {
        if !referenced_samples.contains(&sample.id) {
            continue;
        }
        let location = Some(ProjectLocation::Sample { sample: sample.id });
        if !sample
            .variants
            .iter()
            .any(|variant| variant.conversion.region == region)
        {
            let (rule, severity) = match project.validation.mode {
                CompositionMode::StrictTarget => ("HW-DMC-REGION-VARIANT", Severity::Error),
                CompositionMode::Composer => ("HW-DMC-REGION-VARIANT", Severity::Warning),
            };
            push_hardware(
                &mut diagnostics,
                rule,
                severity,
                format!(
                    "DMC sample {} has no converted variant for the active {region} region",
                    sample.id.0
                ),
                location.clone(),
            );
        }
        for variant in &sample.variants {
            for placement in &variant.placements {
                let last_address = u32::from(placement.cpu_address)
                    .saturating_add(variant.converted.byte_len.saturating_sub(1));
                if variant.converted.byte_len > 0 && last_address > u32::from(u16::MAX) {
                    push_hardware(
                        &mut diagnostics,
                        "HW-DMC-WRAP",
                        Severity::Warning,
                        format!(
                            "DMC sample {} variant for {} crosses $FFFF and wraps to the documented $8000 DMC window",
                            sample.id.0, variant.conversion.region
                        ),
                        location.clone(),
                    );
                    break;
                }
            }
        }
    }

    ValidationReport { diagnostics }
}

fn push_hardware(
    diagnostics: &mut Vec<Diagnostic>,
    rule_id: &str,
    severity: Severity,
    message: impl Into<String>,
    location: Option<ProjectLocation>,
) {
    diagnostics.push(Diagnostic {
        rule_id: RuleId::new(rule_id),
        severity,
        layer: RuleLayer::Hardware,
        stage: AnalysisStage::StaticHardware,
        message: message.into(),
        location,
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use nes_hardware::{Channel, Region};

    use super::validate_static_hardware;
    use crate::ids::{InstrumentId, PatternId, ProjectId, RowIndex, SampleId, SectionId, SongId};
    use crate::instrument::{DmcInstrument, Instrument, InstrumentParameters, InstrumentSequences};
    use crate::pattern::{Articulation, NoteEvent, NoteValue, Pattern, PatternRow};
    use crate::project::{
        AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration,
        HardwareProfile, Project, ProjectMetadata, ValidationPreferences,
    };
    use crate::song::{OrderRow, RefreshProfile, Section, Song, SongTiming};

    fn project_with_note(
        model: BaseApuModel,
        mode: CompositionMode,
        channel: Channel,
        midi: u8,
    ) -> Project {
        Project {
            id: ProjectId(1),
            metadata: ProjectMetadata {
                title: "hardware".to_owned(),
                author: String::new(),
                copyright: String::new(),
                comments: String::new(),
                created_with: "test".to_owned(),
                revision: 0,
            },
            hardware: HardwareProfile {
                model,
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
                    note: Some(NoteEvent {
                        value: NoteValue::Chromatic {
                            midi: crate::ids::MidiNote(midi),
                        },
                        articulation: Articulation::Normal,
                    }),
                    instrument: None,
                    volume: None,
                    effects: Vec::new(),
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
                mode,
                suppressions: Vec::new(),
            },
            extensions: BTreeMap::new(),
            next_id: 5,
        }
    }

    fn add_referenced_dmc_sample(
        project: &mut Project,
        id: u32,
        region: Region,
        byte_len: u32,
        address: u16,
    ) {
        project.samples.push(crate::sample::DmcSample {
            id: SampleId(id),
            name: format!("sample {id}"),
            source: crate::sample::SourceAudioAsset {
                path: format!("assets/samples/{id}/source.wav"),
                sha256: "0".repeat(64),
                format: "wav".to_owned(),
            },
            variants: vec![crate::sample::DpcmVariant {
                conversion: crate::sample::DpcmConversionSettings {
                    source_mode: crate::sample::DpcmSourceMode::WavPcm,
                    region,
                    downmix: crate::sample::DownmixMode::Mono,
                    trim_frames: None,
                    gain_milli_db: 0,
                    resampler: "none".to_owned(),
                    resampler_version: "1".to_owned(),
                    target_rate_index: crate::ids::PeriodIndex(3),
                    initial_delta: 64,
                    length_policy: crate::sample::DpcmLengthPolicy::RejectIfIllegal,
                },
                converted: crate::sample::ConvertedSampleRef {
                    path: format!("assets/samples/{id}/{}.dmc", region.as_str()),
                    sha256: "1".repeat(64),
                    byte_len,
                    encoder_version: "test".to_owned(),
                },
                placements: vec![crate::sample::SamplePlacement {
                    driver_bank: 0,
                    cpu_address: address,
                }],
            }],
        });
        project.instruments.push(Instrument {
            id: InstrumentId(id),
            name: format!("dmc instrument {id}"),
            tags: Vec::new(),
            preset_metadata: None,
            parameters: InstrumentParameters::Dmc {
                instrument: DmcInstrument {
                    sample: SampleId(id),
                    looped: false,
                    initial_output: None,
                },
            },
            sequences: InstrumentSequences {
                volume: None,
                duty: None,
                arpeggio: None,
                pitch: None,
            },
            extensions: BTreeMap::new(),
        });
    }

    #[test]
    fn ntsc_pulse_timer_boundary_matches_conversion() {
        let rejected = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            32,
        );
        let report = validate_static_hardware(&rejected);
        assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE")
        );

        let accepted = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            33,
        );
        let report = validate_static_hardware(&accepted);
        assert!(report.errors().next().is_none(), "{report:?}");
    }

    #[test]
    fn pal_pulse_timer_boundary_and_low_timer_warning() {
        let rejected = project_with_note(
            BaseApuModel::Rp2a07,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            31,
        );
        let report = validate_static_hardware(&rejected);
        assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-TIMER-RANGE")
        );

        let low_timer = project_with_note(
            BaseApuModel::Rp2a07,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            127,
        );
        let report = validate_static_hardware(&low_timer);
        assert!(report.is_valid(), "{report:?}");
        assert!(
            report
                .warnings()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-PULSE-LOW-TIMER")
        );
    }

    #[test]
    fn triangle_timer_boundary_is_channel_specific() {
        let rejected = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Triangle,
            20,
        );
        let report = validate_static_hardware(&rejected);
        assert!(
            report
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-TRI-TIMER-RANGE")
        );

        let accepted = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Triangle,
            21,
        );
        let report = validate_static_hardware(&accepted);
        assert!(report.errors().next().is_none(), "{report:?}");
    }

    #[test]
    fn unreferenced_dmc_sample_is_not_target_validated() {
        let mut project = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            60,
        );
        add_referenced_dmc_sample(&mut project, 9, Region::Pal, 17, 0xC000);
        project.instruments.clear();
        let report = validate_static_hardware(&project);
        assert!(report.is_valid(), "{report:?}");
        assert!(
            !report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-DMC-REGION-VARIANT")
        );
    }

    #[test]
    fn referenced_dmc_wrap_is_a_warning_not_an_error() {
        let mut project = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            60,
        );
        add_referenced_dmc_sample(&mut project, 9, Region::Ntsc, 65, 0xFFC0);
        let report = validate_static_hardware(&project);
        assert!(report.is_valid(), "{report:?}");
        assert!(
            report
                .warnings()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-DMC-WRAP")
        );
    }

    #[test]
    fn dmc_region_variant_is_strict_error_and_composer_warning() {
        let mut project = project_with_note(
            BaseApuModel::Rp2a03,
            CompositionMode::StrictTarget,
            Channel::Pulse1,
            60,
        );
        project.samples.push(crate::sample::DmcSample {
            id: SampleId(9),
            name: "pal only".to_owned(),
            source: crate::sample::SourceAudioAsset {
                path: "assets/samples/9/source.wav".to_owned(),
                sha256: "0".repeat(64),
                format: "wav".to_owned(),
            },
            variants: vec![crate::sample::DpcmVariant {
                conversion: crate::sample::DpcmConversionSettings {
                    source_mode: crate::sample::DpcmSourceMode::WavPcm,
                    region: Region::Pal,
                    downmix: crate::sample::DownmixMode::Mono,
                    trim_frames: None,
                    gain_milli_db: 0,
                    resampler: "none".to_owned(),
                    resampler_version: "1".to_owned(),
                    target_rate_index: crate::ids::PeriodIndex(3),
                    initial_delta: 64,
                    length_policy: crate::sample::DpcmLengthPolicy::RejectIfIllegal,
                },
                converted: crate::sample::ConvertedSampleRef {
                    path: "assets/samples/9/pal.dmc".to_owned(),
                    sha256: "1".repeat(64),
                    byte_len: 17,
                    encoder_version: "test".to_owned(),
                },
                placements: vec![crate::sample::SamplePlacement {
                    driver_bank: 0,
                    cpu_address: 0xC000,
                }],
            }],
        });
        project.instruments.push(Instrument {
            id: InstrumentId(8),
            name: "dmc instrument".to_owned(),
            tags: Vec::new(),
            preset_metadata: None,
            parameters: InstrumentParameters::Dmc {
                instrument: DmcInstrument {
                    sample: SampleId(9),
                    looped: false,
                    initial_output: None,
                },
            },
            sequences: InstrumentSequences {
                volume: None,
                duty: None,
                arpeggio: None,
                pitch: None,
            },
            extensions: BTreeMap::new(),
        });

        let strict = validate_static_hardware(&project);
        assert!(
            strict
                .errors()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-DMC-REGION-VARIANT")
        );

        project.validation.mode = CompositionMode::Composer;
        let composer = validate_static_hardware(&project);
        assert!(composer.is_valid(), "{composer:?}");
        assert!(
            composer
                .warnings()
                .any(|diagnostic| diagnostic.rule_id.0 == "HW-DMC-REGION-VARIANT")
        );
    }
}
