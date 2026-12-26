//! Deterministic local fixture data for the BETA-01 spike and focused GUI tests.
//!
//! This module exists only in integration-test support, not in the production
//! GUI library. It is UI/test fixture data, not a New Project factory and not
//! evidence of canonical composition correctness; the application opens native
//! packages through `ProjectStore`.

use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, Articulation, BaseApuModel, CompositionMode, ConvertedSampleRef,
    DmcInstrument, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, EffectEvent, EffectId, EffectOperand, EnvelopeSettings,
    ExportConfiguration, HardwareProfile, Instrument, InstrumentId, InstrumentParameters,
    InstrumentSequences, LengthPolicy, MacroSequence, MidiNote, NoiseInstrument, NoiseMode,
    NoiseVolumeMode, NoteEvent, NoteValue, OrderRow, Pattern, PatternId, PatternRow, PeriodIndex,
    Project, ProjectId, ProjectMetadata, PulseInstrument, PulseVolumeMode, RefreshProfile,
    RowIndex, SampleId, SamplePlacement, Section, SectionId, Song, SongId, SongTiming,
    SourceAudioAsset, SweepSettings, TriangleInstrument, TriangleRetriggerPolicy,
    ValidationPreferences, VolumeOperation,
};
use nes_hardware::{Channel, Region};

use chipcomposer_gui::editor::beta_driver_ref;

/// Source asset path used by the fixture sample.
pub const SOURCE_PATH: &str = "assets/samples/60/source.wav";
/// NTSC converted asset path used by the fixture sample.
pub const NTSC_PATH: &str = "assets/samples/60/ntsc.dmc";
/// PAL converted asset path used by the fixture sample.
pub const PAL_PATH: &str = "assets/samples/60/pal.dmc";

/// Asset bytes plus declared hashes for one fixture variant.
#[derive(Debug, Clone)]
pub struct FixtureAssetSet {
    /// Source WAV bytes.
    pub source: Vec<u8>,
    /// Source declared SHA-256 hex.
    pub source_sha256: String,
    /// NTSC converted bytes.
    pub ntsc: Vec<u8>,
    /// NTSC declared SHA-256 hex.
    pub ntsc_sha256: String,
    /// PAL converted bytes.
    pub pal: Vec<u8>,
    /// PAL declared SHA-256 hex.
    pub pal_sha256: String,
}

impl FixtureAssetSet {
    /// Default deterministic fixture bytes.
    pub fn default_fixture() -> Self {
        Self {
            source: vec![0x55; 17],
            source_sha256: "b3a8bdfcb922b1f7c24457761920f1da6a12079d719d2b740603fd9f8430914e"
                .to_owned(),
            ntsc: vec![0xAA; 17],
            ntsc_sha256: "8bc2f9347debccbc6296d74931951820dd222e4409283905bbab256206d01a5e"
                .to_owned(),
            pal: vec![0xBB; 33],
            pal_sha256: "33d2db65b1fa78e26f4e4e50465a7331dfac9f41b3b45202a71b059d5ac70538"
                .to_owned(),
        }
    }

    /// Distinct alternate bytes at the same package asset paths.
    pub fn alternate() -> Self {
        Self {
            source: vec![0x11; 17],
            source_sha256: "0948fbe0055fd5f1cf3f7e2a56099c0263f13bbfd387425fe8908dc1a6ac2422"
                .to_owned(),
            ntsc: vec![0x22; 17],
            ntsc_sha256: "002fd305d1316165c9d510f147c7793a5eb45a317b72ad01c5622852b96f2f9a"
                .to_owned(),
            pal: vec![0x33; 33],
            pal_sha256: "8f4586ad6506f229ea4df124694fe115c31a90f24cdc61e230ab54ca92999ef2"
                .to_owned(),
        }
    }

    /// Package asset bytes for loading into a concrete store.
    pub fn assets(&self) -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([
            (SOURCE_PATH.to_owned(), self.source.clone()),
            (NTSC_PATH.to_owned(), self.ntsc.clone()),
            (PAL_PATH.to_owned(), self.pal.clone()),
        ])
    }
}

/// Deterministic small fixture project.
pub fn fixture_project() -> Project {
    fixture_project_with_assets(&FixtureAssetSet::default_fixture(), 16, false)
}

/// Deterministic fixture project with an effect operand mismatch that passes
/// structural load but fails session initialization.
pub fn bad_effect_fixture_project() -> Project {
    fixture_project_with_assets(&FixtureAssetSet::default_fixture(), 16, true)
}

/// Deterministic large fixture project for virtualization evidence.
pub fn large_fixture_project(rows: u32) -> Project {
    fixture_project_with_assets(&FixtureAssetSet::default_fixture(), rows, false)
}

/// Build a fixture project with explicit assets, row count, and effect validity.
pub fn fixture_project_with_assets(
    assets: &FixtureAssetSet,
    row_count: u32,
    bad_effect: bool,
) -> Project {
    let rows = row_count.max(16);
    let patterns = vec![
        Pattern {
            id: PatternId(10),
            name: "Pulse 1 A".to_owned(),
            channel: Channel::Pulse1,
            row_count: rows,
            rows: pulse_rows(rows, bad_effect),
        },
        Pattern {
            id: PatternId(11),
            name: "Pulse 2 A".to_owned(),
            channel: Channel::Pulse2,
            row_count: rows,
            rows: sparse_rows(
                rows,
                Channel::Pulse2,
                InstrumentId(44),
                vec![
                    (
                        0,
                        NoteEvent::normal(NoteValue::Chromatic { midi: MidiNote(64) }),
                    ),
                    (8, NoteEvent::normal(NoteValue::Cut)),
                ],
            ),
        },
        Pattern {
            id: PatternId(12),
            name: "Triangle A".to_owned(),
            channel: Channel::Triangle,
            row_count: rows,
            rows: sparse_rows(
                rows,
                Channel::Triangle,
                InstrumentId(41),
                vec![
                    (
                        0,
                        NoteEvent::normal(NoteValue::Chromatic { midi: MidiNote(48) }),
                    ),
                    (4, NoteEvent::normal(NoteValue::Cut)),
                    (
                        8,
                        NoteEvent::legato(NoteValue::Chromatic { midi: MidiNote(53) }),
                    ),
                ],
            ),
        },
        Pattern {
            id: PatternId(13),
            name: "Noise A".to_owned(),
            channel: Channel::Noise,
            row_count: rows,
            rows: sparse_rows(
                rows,
                Channel::Noise,
                InstrumentId(42),
                vec![
                    (
                        0,
                        NoteEvent::normal(NoteValue::Noise {
                            period: PeriodIndex(5),
                        }),
                    ),
                    (8, NoteEvent::normal(NoteValue::Release)),
                ],
            ),
        },
        Pattern {
            id: PatternId(14),
            name: "DMC A".to_owned(),
            channel: Channel::Dmc,
            row_count: rows,
            rows: sparse_rows(
                rows,
                Channel::Dmc,
                InstrumentId(43),
                vec![
                    (
                        0,
                        NoteEvent::normal(NoteValue::Dmc {
                            rate: PeriodIndex(3),
                        }),
                    ),
                    (8, NoteEvent::normal(NoteValue::Cut)),
                ],
            ),
        },
    ];

    let instruments = vec![
        Instrument {
            id: InstrumentId(40),
            name: "Pulse Lead".to_owned(),
            tags: vec!["lead".to_owned()],
            preset_metadata: None,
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
                duty: None,
                arpeggio: None,
                pitch: None,
            },
            extensions: BTreeMap::new(),
        },
        Instrument {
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
            extensions: BTreeMap::new(),
        },
        Instrument {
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
            extensions: BTreeMap::new(),
        },
        Instrument {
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
            extensions: BTreeMap::new(),
        },
        Instrument {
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
            extensions: BTreeMap::new(),
        },
    ];

    let sample = DmcSample {
        id: SampleId(60),
        name: "Kick".to_owned(),
        source: SourceAudioAsset {
            path: SOURCE_PATH.to_owned(),
            sha256: assets.source_sha256.clone(),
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
                    resampler: "fixture-resampler".to_owned(),
                    resampler_version: "1".to_owned(),
                    target_rate_index: PeriodIndex(3),
                    initial_delta: 64,
                    length_policy: DpcmLengthPolicy::RejectIfIllegal,
                },
                converted: ConvertedSampleRef {
                    path: NTSC_PATH.to_owned(),
                    sha256: assets.ntsc_sha256.clone(),
                    byte_len: 17,
                    encoder_version: "fixture-encoder-1".to_owned(),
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
                    path: PAL_PATH.to_owned(),
                    sha256: assets.pal_sha256.clone(),
                    byte_len: 33,
                    encoder_version: "fixture-encoder-1".to_owned(),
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
        name: "Beta Song".to_owned(),
        timing: SongTiming {
            ticks_per_row: vec![6],
            rows_per_beat: 4,
            refresh: RefreshProfile::Standard,
        },
        sections: vec![Section {
            id: SectionId(3),
            name: "Main".to_owned(),
            color: Some(nes_domain::SectionColor(0x33_66_99)),
            orders: vec![
                OrderRow {
                    row_count: rows,
                    cells: [
                        Some(PatternId(10)),
                        Some(PatternId(11)),
                        Some(PatternId(12)),
                        Some(PatternId(13)),
                        Some(PatternId(14)),
                    ],
                },
                OrderRow {
                    row_count: rows,
                    cells: [
                        Some(PatternId(10)),
                        None,
                        Some(PatternId(12)),
                        None,
                        Some(PatternId(14)),
                    ],
                },
            ],
        }],
        loops: Vec::new(),
        extensions: BTreeMap::new(),
    };

    Project {
        id: ProjectId(1),
        metadata: ProjectMetadata {
            title: "Beta Fixture".to_owned(),
            author: "ChipComposer Beta".to_owned(),
            copyright: "internal prototype".to_owned(),
            comments: "deterministic Beta fixture".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
            revision: 7,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs: vec![song],
        patterns,
        instruments,
        samples: vec![sample],
        export: ExportConfiguration {
            driver: beta_driver_ref(),
        },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id: 100,
    }
}

fn empty_sequences() -> InstrumentSequences {
    InstrumentSequences {
        volume: None,
        duty: None,
        arpeggio: None,
        pitch: None,
    }
}

trait NoteEventExt {
    fn normal(value: NoteValue) -> NoteEvent;
    fn legato(value: NoteValue) -> NoteEvent;
}

impl NoteEventExt for NoteEvent {
    fn normal(value: NoteValue) -> NoteEvent {
        NoteEvent {
            value,
            articulation: Articulation::Normal,
        }
    }

    fn legato(value: NoteValue) -> NoteEvent {
        NoteEvent {
            value,
            articulation: Articulation::Legato,
        }
    }
}

fn pulse_rows(rows: u32, bad_effect: bool) -> Vec<PatternRow> {
    let mut result = Vec::new();
    let mut push = |row: u32,
                    note: Option<NoteEvent>,
                    instrument: Option<InstrumentId>,
                    volume: Option<VolumeOperation>,
                    effects: Vec<EffectEvent>| {
        if row < rows {
            result.push(PatternRow {
                row: RowIndex(row),
                note,
                instrument,
                volume,
                effects,
            });
        }
    };
    push(
        0,
        Some(NoteEvent::normal(NoteValue::Chromatic {
            midi: MidiNote(60),
        })),
        Some(InstrumentId(40)),
        None,
        vec![EffectEvent {
            column: 0,
            effect: EffectId("pitch.slide_up".to_owned()),
            operand: if bad_effect {
                EffectOperand::Word(1)
            } else {
                EffectOperand::Byte(1)
            },
        }],
    );
    push(
        4,
        Some(NoteEvent::normal(NoteValue::Chromatic {
            midi: MidiNote(64),
        })),
        Some(InstrumentId(40)),
        None,
        Vec::new(),
    );
    push(
        8,
        Some(NoteEvent::legato(NoteValue::Chromatic {
            midi: MidiNote(67),
        })),
        None,
        Some(VolumeOperation::Set { value: 9 }),
        Vec::new(),
    );
    push(
        12,
        Some(NoteEvent::normal(NoteValue::Cut)),
        None,
        None,
        Vec::new(),
    );
    let mut row = 32u32;
    let mut step = 0u32;
    while row < rows {
        let pitch = 60 + (step % 12) as u8;
        push(
            row,
            Some(NoteEvent::normal(NoteValue::Chromatic {
                midi: MidiNote(pitch),
            })),
            Some(InstrumentId(40)),
            None,
            Vec::new(),
        );
        row += 32;
        step += 1;
    }
    drop(push);
    result.sort_by_key(|row| row.row.0);
    result
}

fn sparse_rows(
    rows: u32,
    channel: Channel,
    instrument: InstrumentId,
    events: Vec<(u32, NoteEvent)>,
) -> Vec<PatternRow> {
    let mut result = events
        .into_iter()
        .filter(|(row, _)| *row < rows)
        .map(|(row, note)| {
            let is_stop = matches!(note.value, NoteValue::Cut | NoteValue::Release);
            PatternRow {
                row: RowIndex(row),
                note: Some(note),
                instrument: if is_stop { None } else { Some(instrument) },
                volume: None,
                effects: Vec::new(),
            }
        })
        .collect::<Vec<_>>();
    let mut row = 64u32;
    let mut step = 0u32;
    while row < rows {
        let value = match channel {
            Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => NoteValue::Chromatic {
                midi: MidiNote(60 + (step % 12) as u8),
            },
            Channel::Noise => NoteValue::Noise {
                period: PeriodIndex((step % 16) as u8),
            },
            Channel::Dmc => NoteValue::Dmc {
                rate: PeriodIndex((step % 16) as u8),
            },
        };
        result.push(PatternRow {
            row: RowIndex(row),
            note: Some(NoteEvent::normal(value)),
            instrument: Some(instrument),
            volume: None,
            effects: Vec::new(),
        });
        row += 64;
        step += 1;
    }
    result.sort_by_key(|row| row.row.0);
    result
}
