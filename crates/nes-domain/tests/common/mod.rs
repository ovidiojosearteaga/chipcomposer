//! Shared headless project fixtures for domain integration tests.

#![allow(dead_code)]

use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, ArpeggioStep, Articulation, BaseApuModel, CompositionMode, ConvertedSampleRef,
    DmcInstrument, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, DriverLimits, DriverProfile, DriverRef, EffectEvent, EffectId,
    EffectOperand, EnvelopeSettings, ExportConfiguration, Extensions, HardwareProfile, Instrument,
    InstrumentId, InstrumentParameters, InstrumentSequences, LengthPolicy, MacroSequence, MidiNote,
    NoiseInstrument, NoiseMode, NoiseVolumeMode, NoteEvent, NoteValue, OrderRow, Pattern,
    PatternId, PatternRow, PeriodIndex, Project, ProjectId, ProjectMetadata, PulseInstrument,
    PulseVolumeMode, RefreshProfile, RowIndex, RuleId, SampleId, SamplePlacement, Section,
    SectionColor, SectionId, Song, SongId, SongTiming, SourceAudioAsset, SweepSettings,
    TriangleInstrument, TriangleRetriggerPolicy, ValidationPreferences, VolumeOperation,
    WarningSuppression,
};
use nes_hardware::{Channel, Region};
use sha2::{Digest, Sha256};

/// Deterministic source asset bytes used by the fixture.
pub const SOURCE_BYTES: [u8; 17] = [0x55; 17];
/// Deterministic NTSC converted DMC bytes.
pub const NTSC_BYTES: [u8; 17] = [0xAA; 17];
/// Deterministic PAL converted DMC bytes.
pub const PAL_BYTES: [u8; 33] = [0xBB; 33];

fn hash_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// The fixture's driver reference.
pub fn driver_ref() -> DriverRef {
    DriverRef {
        id: "test-driver".to_owned(),
        version: "1".to_owned(),
    }
}

/// A permissive headless driver profile for a fixture that intentionally covers
/// multiple channels and custom refresh.
pub fn driver_profile() -> DriverProfile {
    DriverProfile {
        reference: driver_ref(),
        profile_version: 1,
        supported_regions: [Region::Ntsc, Region::Pal].into_iter().collect(),
        supported_channels: Channel::ALL.into_iter().collect(),
        supports_custom_refresh: true,
        note_range: Some(nes_domain::NoteRange {
            lowest: MidiNote(24),
            highest: MidiNote(96),
        }),
        supported_effects: [
            "pitch.slide_up",
            "pitch.slide_down",
            "pitch.bend",
            "x.example.none",
            "x.example.word",
            "x.example.pair",
        ]
        .into_iter()
        .map(|id| nes_domain::EffectId(id.to_owned()))
        .collect(),
        limits: DriverLimits {
            max_songs: 16,
            max_pattern_rows: 1024,
            max_orders_per_song: 65_536,
            max_instruments: 64,
            max_samples: 64,
        },
    }
}

/// A registry containing the provisional built-ins plus the fixture's custom
/// example effects.
pub fn effect_registry() -> nes_domain::EffectRegistry {
    let mut registry = nes_domain::EffectRegistry::with_provisional_builtins();
    let channels: std::collections::BTreeSet<Channel> = Channel::ALL.into_iter().collect();
    for (id, mnemonic, operand) in [
        ("x.example.none", "XNO", nes_domain::EffectOperandKind::None),
        ("x.example.word", "XWD", nes_domain::EffectOperandKind::Word),
        ("x.example.pair", "XPR", nes_domain::EffectOperandKind::Pair),
    ] {
        registry.insert(nes_domain::EffectSpec {
            id: nes_domain::EffectId(id.to_owned()),
            mnemonic: mnemonic.to_owned(),
            operand,
            channels: channels.clone(),
            timing: nes_domain::EffectTiming::Immediate,
            description: "fixture-only example effect".to_owned(),
        });
    }
    registry
}

/// A simple pulse preset used by session/package tests.
pub fn pulse_preset() -> nes_domain::PresetPackage {
    nes_domain::PresetPackage {
        name: "Imported Lead".to_owned(),
        tags: vec!["lead".to_owned(), "imported".to_owned()],
        channel: Channel::Pulse1,
        metadata: nes_domain::PresetMetadata {
            author: "ChipComposer".to_owned(),
            description: "imported preset".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
        },
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(2),
                volume_mode: PulseVolumeMode::Constant { volume: 15 },
                sweep: None,
                length: LengthPolicy {
                    halt: false,
                    index: None,
                },
            },
        },
        sequences: empty_sequences(),
        sample_assets: Vec::new(),
    }
}

/// Asset bytes referenced by [`all_entities_project`].
pub fn fixture_assets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (
            "assets/samples/60/source.wav".to_owned(),
            SOURCE_BYTES.to_vec(),
        ),
        ("assets/samples/60/ntsc.dmc".to_owned(), NTSC_BYTES.to_vec()),
        ("assets/samples/60/pal.dmc".to_owned(), PAL_BYTES.to_vec()),
    ])
}

fn empty_sequences() -> InstrumentSequences {
    InstrumentSequences {
        volume: None,
        duty: None,
        arpeggio: None,
        pitch: None,
    }
}

fn note(value: NoteValue, articulation: Articulation) -> NoteEvent {
    NoteEvent {
        value,
        articulation,
    }
}

/// A structurally valid project covering every current entity, note, effect,
/// instrument, and operand form.
pub fn all_entities_project() -> Project {
    let extensions: Extensions = BTreeMap::from([(
        "org.example.project".to_owned(),
        serde_json::json!({"v": 1}),
    )]);

    let pulse_one = Pattern {
        id: PatternId(4),
        name: "Pulse 1 A".to_owned(),
        channel: Channel::Pulse1,
        row_count: 16,
        rows: vec![
            PatternRow {
                row: RowIndex(0),
                note: Some(note(
                    NoteValue::Chromatic { midi: MidiNote(60) },
                    Articulation::Normal,
                )),
                instrument: Some(InstrumentId(40)),
                volume: None,
                effects: vec![
                    EffectEvent {
                        column: 0,
                        effect: EffectId("pitch.slide_up".to_owned()),
                        operand: EffectOperand::Byte(1),
                    },
                    EffectEvent {
                        column: 1,
                        effect: EffectId("pitch.slide_down".to_owned()),
                        operand: EffectOperand::Byte(1),
                    },
                    EffectEvent {
                        column: 2,
                        effect: EffectId("x.example.pair".to_owned()),
                        operand: EffectOperand::Pair { high: 1, low: 2 },
                    },
                    EffectEvent {
                        column: 3,
                        effect: EffectId("pitch.bend".to_owned()),
                        operand: EffectOperand::Signed(-4),
                    },
                ],
            },
            PatternRow {
                row: RowIndex(4),
                note: None,
                instrument: None,
                volume: None,
                effects: vec![EffectEvent {
                    column: 0,
                    effect: EffectId("x.example.word".to_owned()),
                    operand: EffectOperand::Word(0x1234),
                }],
            },
            PatternRow {
                row: RowIndex(8),
                note: Some(note(
                    NoteValue::Chromatic { midi: MidiNote(67) },
                    Articulation::Legato,
                )),
                instrument: None,
                volume: Some(VolumeOperation::Set { value: 9 }),
                effects: vec![
                    EffectEvent {
                        column: 0,
                        effect: EffectId("pitch.slide_up".to_owned()),
                        operand: EffectOperand::Byte(2),
                    },
                    EffectEvent {
                        column: 1,
                        effect: EffectId("x.example.none".to_owned()),
                        operand: EffectOperand::None,
                    },
                ],
            },
        ],
    };

    let pulse_two = Pattern {
        id: PatternId(5),
        name: "Pulse 2 A".to_owned(),
        channel: Channel::Pulse2,
        row_count: 16,
        rows: vec![
            PatternRow::with_note(
                RowIndex(0),
                note(
                    NoteValue::Chromatic { midi: MidiNote(64) },
                    Articulation::Normal,
                ),
                Some(InstrumentId(44)),
            ),
            PatternRow {
                row: RowIndex(8),
                note: Some(note(NoteValue::Cut, Articulation::Normal)),
                instrument: None,
                volume: Some(VolumeOperation::DriverOffset { offset: -2 }),
                effects: Vec::new(),
            },
        ],
    };

    let triangle = Pattern {
        id: PatternId(6),
        name: "Triangle A".to_owned(),
        channel: Channel::Triangle,
        row_count: 16,
        rows: vec![
            PatternRow::with_note(
                RowIndex(0),
                note(
                    NoteValue::Chromatic { midi: MidiNote(48) },
                    Articulation::Normal,
                ),
                Some(InstrumentId(41)),
            ),
            PatternRow {
                row: RowIndex(4),
                note: Some(note(NoteValue::Cut, Articulation::Normal)),
                instrument: None,
                volume: None,
                effects: Vec::new(),
            },
            PatternRow {
                row: RowIndex(8),
                note: Some(note(
                    NoteValue::Chromatic { midi: MidiNote(53) },
                    Articulation::Legato,
                )),
                instrument: None,
                volume: None,
                effects: Vec::new(),
            },
        ],
    };

    let noise = Pattern {
        id: PatternId(7),
        name: "Noise A".to_owned(),
        channel: Channel::Noise,
        row_count: 16,
        rows: vec![
            PatternRow::with_note(
                RowIndex(0),
                note(
                    NoteValue::Noise {
                        period: PeriodIndex(5),
                    },
                    Articulation::Normal,
                ),
                Some(InstrumentId(42)),
            ),
            PatternRow {
                row: RowIndex(8),
                note: Some(note(NoteValue::Release, Articulation::Normal)),
                instrument: None,
                volume: None,
                effects: Vec::new(),
            },
        ],
    };

    let dmc = Pattern {
        id: PatternId(8),
        name: "DMC A".to_owned(),
        channel: Channel::Dmc,
        row_count: 16,
        rows: vec![
            PatternRow::with_note(
                RowIndex(0),
                note(
                    NoteValue::Dmc {
                        rate: PeriodIndex(3),
                    },
                    Articulation::Normal,
                ),
                Some(InstrumentId(43)),
            ),
            PatternRow {
                row: RowIndex(8),
                note: Some(note(NoteValue::Cut, Articulation::Normal)),
                instrument: None,
                volume: None,
                effects: Vec::new(),
            },
        ],
    };

    let pulse_instrument = Instrument {
        id: InstrumentId(40),
        name: "Pulse Lead".to_owned(),
        tags: vec!["lead".to_owned(), "bright".to_owned()],
        preset_metadata: Some(nes_domain::PresetMetadata {
            author: "ChipComposer".to_owned(),
            description: "Golden lead preset".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
        }),
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(2),
                volume_mode: PulseVolumeMode::Constant { volume: 15 },
                sweep: Some(SweepSettings {
                    period: 2,
                    negate: false,
                    shift: 1,
                    enabled: true,
                }),
                length: LengthPolicy {
                    halt: true,
                    index: Some(3),
                },
            },
        },
        sequences: InstrumentSequences {
            volume: Some(MacroSequence {
                steps: vec![15, 8, 0],
                loop_point: Some(1),
                release_point: Some(2),
                speed_ticks: 2,
            }),
            duty: Some(MacroSequence {
                steps: vec![nes_domain::DutyIndex(2), nes_domain::DutyIndex(1)],
                loop_point: Some(0),
                release_point: None,
                speed_ticks: 1,
            }),
            arpeggio: Some(MacroSequence {
                steps: vec![ArpeggioStep(0), ArpeggioStep(4), ArpeggioStep(7)],
                loop_point: None,
                release_point: Some(1),
                speed_ticks: 1,
            }),
            pitch: Some(MacroSequence {
                steps: vec![0, -1, 1],
                loop_point: Some(0),
                release_point: None,
                speed_ticks: 3,
            }),
        },
        extensions: BTreeMap::from([(
            "org.example.instrument".to_owned(),
            serde_json::json!({"role": "lead"}),
        )]),
    };

    let triangle_instrument = Instrument {
        id: InstrumentId(41),
        name: "Triangle Bass".to_owned(),
        tags: vec!["bass".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: false,
                    index: Some(1),
                },
                retrigger: TriangleRetriggerPolicy::RestartLinearCounter,
            },
        },
        sequences: empty_sequences(),
        extensions: Extensions::new(),
    };

    let noise_instrument = Instrument {
        id: InstrumentId(42),
        name: "Noise Hat".to_owned(),
        tags: vec!["percussion".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Short,
                volume_mode: NoiseVolumeMode::HardwareEnvelope {
                    settings: EnvelopeSettings {
                        period: 4,
                        looped: true,
                        start_on_note: true,
                    },
                },
                length: LengthPolicy {
                    halt: false,
                    index: Some(2),
                },
            },
        },
        sequences: empty_sequences(),
        extensions: Extensions::new(),
    };

    let dmc_instrument = Instrument {
        id: InstrumentId(43),
        name: "DMC Kick".to_owned(),
        tags: vec!["percussion".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample: SampleId(60),
                looped: true,
                initial_output: Some(64),
            },
        },
        sequences: empty_sequences(),
        extensions: Extensions::new(),
    };

    let pulse_sequence_instrument = Instrument {
        id: InstrumentId(44),
        name: "Pulse Sequence".to_owned(),
        tags: Vec::new(),
        preset_metadata: None,
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(1),
                volume_mode: PulseVolumeMode::DriverSequence,
                sweep: None,
                length: LengthPolicy {
                    halt: false,
                    index: None,
                },
            },
        },
        sequences: empty_sequences(),
        extensions: Extensions::new(),
    };

    let sample = DmcSample {
        id: SampleId(60),
        name: "Kick".to_owned(),
        source: SourceAudioAsset {
            path: "assets/samples/60/source.wav".to_owned(),
            sha256: hash_hex(&SOURCE_BYTES),
            format: "wav".to_owned(),
        },
        variants: vec![
            DpcmVariant {
                conversion: DpcmConversionSettings {
                    source_mode: DpcmSourceMode::WavPcm,
                    region: Region::Ntsc,
                    downmix: DownmixMode::Mean,
                    trim_frames: Some(nes_domain::TrimRange {
                        start_frame: 0,
                        end_frame_exclusive: 16,
                    }),
                    gain_milli_db: -3000,
                    resampler: "test-resampler".to_owned(),
                    resampler_version: "1".to_owned(),
                    target_rate_index: PeriodIndex(3),
                    initial_delta: 64,
                    length_policy: DpcmLengthPolicy::RejectIfIllegal,
                },
                converted: ConvertedSampleRef {
                    path: "assets/samples/60/ntsc.dmc".to_owned(),
                    sha256: hash_hex(&NTSC_BYTES),
                    byte_len: 17,
                    encoder_version: "test-encoder-1".to_owned(),
                },
                placements: vec![SamplePlacement {
                    driver_bank: 0,
                    cpu_address: 0xC000,
                }],
            },
            DpcmVariant {
                conversion: DpcmConversionSettings {
                    source_mode: DpcmSourceMode::RawDmcPassthrough,
                    region: Region::Pal,
                    downmix: DownmixMode::Mono,
                    trim_frames: None,
                    gain_milli_db: 0,
                    resampler: "none".to_owned(),
                    resampler_version: "1".to_owned(),
                    target_rate_index: PeriodIndex(4),
                    initial_delta: 32,
                    length_policy: DpcmLengthPolicy::PadToLegal,
                },
                converted: ConvertedSampleRef {
                    path: "assets/samples/60/pal.dmc".to_owned(),
                    sha256: hash_hex(&PAL_BYTES),
                    byte_len: 33,
                    encoder_version: "test-encoder-1".to_owned(),
                },
                placements: vec![SamplePlacement {
                    driver_bank: 1,
                    cpu_address: 0xC040,
                }],
            },
        ],
    };

    let song = Song {
        id: SongId(2),
        name: "All Entities".to_owned(),
        timing: SongTiming {
            ticks_per_row: vec![6, 4, 5],
            rows_per_beat: 4,
            refresh: RefreshProfile::Standard,
        },
        sections: vec![Section {
            id: SectionId(3),
            name: "Main".to_owned(),
            color: Some(SectionColor(0x33_66_99)),
            orders: vec![
                OrderRow {
                    row_count: 16,
                    cells: [
                        Some(PatternId(4)),
                        Some(PatternId(5)),
                        Some(PatternId(6)),
                        Some(PatternId(7)),
                        Some(PatternId(8)),
                    ],
                },
                OrderRow {
                    row_count: 8,
                    cells: [
                        Some(PatternId(4)),
                        None,
                        Some(PatternId(6)),
                        None,
                        Some(PatternId(8)),
                    ],
                },
            ],
        }],
        loops: vec![
            nes_domain::LoopPoint {
                scope: nes_domain::LoopScope::Song,
                target: nes_domain::SongPosition {
                    section: SectionId(3),
                    order: 0,
                    row: RowIndex(0),
                },
            },
            nes_domain::LoopPoint {
                scope: nes_domain::LoopScope::Section {
                    section: SectionId(3),
                },
                target: nes_domain::SongPosition {
                    section: SectionId(3),
                    order: 0,
                    row: RowIndex(4),
                },
            },
            nes_domain::LoopPoint {
                scope: nes_domain::LoopScope::Order {
                    section: SectionId(3),
                    order: 0,
                },
                target: nes_domain::SongPosition {
                    section: SectionId(3),
                    order: 0,
                    row: RowIndex(8),
                },
            },
        ],
        extensions: BTreeMap::from([(
            "org.example.song".to_owned(),
            serde_json::json!({"mood": "test"}),
        )]),
    };

    let second_song = Song {
        id: SongId(20),
        name: "Second Song".to_owned(),
        timing: SongTiming {
            ticks_per_row: vec![3],
            rows_per_beat: 8,
            refresh: RefreshProfile::CustomRefresh { period_us: 16_667 },
        },
        sections: vec![Section {
            id: SectionId(21),
            name: "B".to_owned(),
            color: None,
            orders: vec![OrderRow {
                row_count: 16,
                cells: [
                    Some(PatternId(4)),
                    None,
                    Some(PatternId(6)),
                    None,
                    Some(PatternId(8)),
                ],
            }],
        }],
        loops: Vec::new(),
        extensions: Extensions::new(),
    };

    Project {
        id: ProjectId(1),
        metadata: ProjectMetadata {
            title: "All Entities".to_owned(),
            author: "ChipComposer".to_owned(),
            copyright: "test".to_owned(),
            comments: "golden fixture".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
            revision: 7,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs: vec![song, second_song],
        patterns: vec![pulse_one, pulse_two, triangle, noise, dmc],
        instruments: vec![
            pulse_instrument,
            triangle_instrument,
            noise_instrument,
            dmc_instrument,
            pulse_sequence_instrument,
        ],
        samples: vec![sample],
        export: ExportConfiguration {
            driver: driver_ref(),
        },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: vec![WarningSuppression {
                rule_id: RuleId::new("DOMAIN-ORDER-PATTERN-TRUNCATED"),
                scope: nes_domain::SuppressionScope::Rule,
                reason: "fixture intentionally exercises suppression storage".to_owned(),
            }],
        },
        extensions,
        next_id: 100,
    }
}
