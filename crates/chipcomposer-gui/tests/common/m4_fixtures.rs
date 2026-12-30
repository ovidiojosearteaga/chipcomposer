//! Deterministic M4 standard/stress fixtures for GUI benchmark/virtualization
//! tests. These are test-support project builders, not production defaults.
//!
//! Scope notes (docs/04 §1):
//! - The standard fixture matches the structural UI fields of docs/04 §1
//!   (5 songs, 32 orders/song, 64 rows/order, 5 channels, 32 instruments,
//!   4 DMC samples × 2,033 bytes = 8,132 bytes, all 16L+1). The "10 minutes of
//!   rendered audio" field is an audio/real-time workload (NFR-AUD-006), not a
//!   GUI fixture property; it is not built here.
//! - The stress fixture is a **structural UI fixture** for maximum domain
//!   orders/patterns/rows/effect columns and maximum sample-record count/length.
//!   Its DMC records use synthetic hashes and overlapping placements with no
//!   packaged assets; it is not a hardware-valid largest DMC bank/package
//!   fixture. A real largest bank layout depends on an approved driver/layout
//!   (docs/10 notes total DMC memory is driver/mapper dependent and no
//!   production driver is approved). Instruments stay at the docs/04 standard
//!   fixture count of 32; the stress fixture definition does not call for a
//!   1,024-instrument UI stress case.

use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, Articulation, BaseApuModel, CompositionMode, ConvertedSampleRef,
    DmcInstrument, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, EffectEvent, EffectId, EffectOperand, ExportConfiguration,
    HardwareProfile, Instrument, InstrumentId, InstrumentParameters, InstrumentSequences,
    LengthPolicy, MidiNote, NoiseInstrument, NoiseMode, NoiseVolumeMode, NoteEvent, NoteValue,
    OrderRow, Pattern, PatternId, PatternRow, PeriodIndex, Project, ProjectId, ProjectMetadata,
    PulseInstrument, PulseVolumeMode, RefreshProfile, RowIndex, SampleId, SamplePlacement, Section,
    SectionId, Song, SongId, SongTiming, SourceAudioAsset, TriangleInstrument,
    ValidationPreferences, VolumeOperation,
};
use nes_hardware::{Channel, Region};
use sha2::{Digest, Sha256};

use chipcomposer_gui::editor::beta_driver_ref;

/// Standard fixture matching docs/04 §1: 5 songs, 32 orders/song, 64 rows/order,
/// 5 channels, 32 instruments, 4 DMC samples of 2,033 bytes each.
pub struct StandardFixture {
    /// Canonical project.
    pub project: Project,
    /// Package assets referenced by samples.
    pub assets: BTreeMap<String, Vec<u8>>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn deterministic_bytes(seed: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|index| seed.wrapping_add((index as u8).wrapping_mul(37)))
        .collect()
}

fn empty_sequences() -> InstrumentSequences {
    InstrumentSequences {
        volume: None,
        duty: None,
        arpeggio: None,
        pitch: None,
    }
}

fn pulse_instrument(id: u32) -> Instrument {
    Instrument {
        id: InstrumentId(id),
        name: format!("Pulse {id}"),
        tags: vec!["pulse".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex((id % 4) as u8),
                volume_mode: PulseVolumeMode::Constant { volume: 12 },
                sweep: None,
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    }
}

fn triangle_instrument(id: u32) -> Instrument {
    Instrument {
        id: InstrumentId(id),
        name: format!("Triangle {id}"),
        tags: vec!["triangle".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
                retrigger: nes_domain::TriangleRetriggerPolicy::RestartLinearCounter,
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    }
}

fn noise_instrument(id: u32) -> Instrument {
    Instrument {
        id: InstrumentId(id),
        name: format!("Noise {id}"),
        tags: vec!["noise".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Normal,
                volume_mode: NoiseVolumeMode::Constant { volume: 10 },
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    }
}

fn dmc_instrument(id: u32, sample: SampleId) -> Instrument {
    Instrument {
        id: InstrumentId(id),
        name: format!("DMC {id}"),
        tags: vec!["dmc".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample,
                looped: false,
                initial_output: Some(64),
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    }
}

fn base_patterns(row_count: u32, effect_columns: u8) -> Vec<Pattern> {
    let effects_for = |channel: Channel| -> Vec<EffectEvent> {
        let candidates = [
            ("pitch.slide_up", EffectOperand::Byte(1)),
            ("pitch.slide_down", EffectOperand::Byte(1)),
            ("pitch.bend", EffectOperand::Signed(1)),
            ("volume.set", EffectOperand::Byte(8)),
        ];
        let allowed: Vec<usize> = match channel {
            Channel::Pulse1 | Channel::Pulse2 => (0..4).collect(),
            Channel::Triangle => (0..3).collect(),
            Channel::Noise => vec![3],
            Channel::Dmc => Vec::new(),
        };
        allowed
            .into_iter()
            .take(usize::from(effect_columns))
            .enumerate()
            .map(|(column, index)| EffectEvent {
                column: column as u8,
                effect: EffectId(candidates[index].0.to_owned()),
                operand: candidates[index].1.clone(),
            })
            .collect()
    };
    let pulse_rows = |id: u32| -> Vec<PatternRow> {
        vec![
            PatternRow {
                row: RowIndex(0),
                note: Some(NoteEvent {
                    value: NoteValue::Chromatic { midi: MidiNote(60) },
                    articulation: Articulation::Normal,
                }),
                instrument: Some(InstrumentId(id)),
                volume: Some(VolumeOperation::Set { value: 9 }),
                effects: effects_for(Channel::Pulse1),
            },
            PatternRow {
                row: RowIndex((row_count / 2).min(row_count.saturating_sub(1))),
                note: Some(NoteEvent {
                    value: NoteValue::Chromatic { midi: MidiNote(64) },
                    articulation: Articulation::Normal,
                }),
                instrument: Some(InstrumentId(id)),
                volume: None,
                effects: Vec::new(),
            },
        ]
    };
    vec![
        Pattern {
            id: PatternId(10),
            name: "Pulse 1 Base".to_owned(),
            channel: Channel::Pulse1,
            row_count,
            rows: pulse_rows(40),
        },
        Pattern {
            id: PatternId(11),
            name: "Pulse 2 Base".to_owned(),
            channel: Channel::Pulse2,
            row_count,
            rows: pulse_rows(41),
        },
        Pattern {
            id: PatternId(12),
            name: "Triangle Base".to_owned(),
            channel: Channel::Triangle,
            row_count,
            rows: vec![PatternRow {
                row: RowIndex(0),
                note: Some(NoteEvent {
                    value: NoteValue::Chromatic { midi: MidiNote(48) },
                    articulation: Articulation::Legato,
                }),
                instrument: Some(InstrumentId(50)),
                volume: None,
                effects: effects_for(Channel::Triangle),
            }],
        },
        Pattern {
            id: PatternId(13),
            name: "Noise Base".to_owned(),
            channel: Channel::Noise,
            row_count,
            rows: vec![PatternRow {
                row: RowIndex(0),
                note: Some(NoteEvent {
                    value: NoteValue::Noise {
                        period: PeriodIndex(5),
                    },
                    articulation: Articulation::Normal,
                }),
                instrument: Some(InstrumentId(58)),
                volume: None,
                effects: effects_for(Channel::Noise),
            }],
        },
        Pattern {
            id: PatternId(14),
            name: "DMC Base".to_owned(),
            channel: Channel::Dmc,
            row_count,
            rows: vec![PatternRow {
                row: RowIndex(0),
                note: Some(NoteEvent {
                    value: NoteValue::Dmc {
                        rate: PeriodIndex(3),
                    },
                    articulation: Articulation::Normal,
                }),
                instrument: Some(InstrumentId(66)),
                volume: None,
                effects: Vec::new(),
            }],
        },
    ]
}

fn sample(
    id: u32,
    byte_len: u32,
    ntsc_path: &str,
    ntsc_sha256: String,
    source_path: &str,
    source_sha256: String,
    address: u16,
) -> DmcSample {
    DmcSample {
        id: SampleId(id),
        name: format!("Sample {id}"),
        source: SourceAudioAsset {
            path: source_path.to_owned(),
            sha256: source_sha256,
            format: "wav".to_owned(),
        },
        variants: vec![DpcmVariant {
            conversion: DpcmConversionSettings {
                source_mode: DpcmSourceMode::RawDmcPassthrough,
                region: Region::Ntsc,
                downmix: DownmixMode::Mono,
                trim_frames: None,
                gain_milli_db: 0,
                resampler: "none".to_owned(),
                resampler_version: "1".to_owned(),
                target_rate_index: PeriodIndex(3),
                initial_delta: 64,
                length_policy: DpcmLengthPolicy::RejectIfIllegal,
            },
            converted: ConvertedSampleRef {
                path: ntsc_path.to_owned(),
                sha256: ntsc_sha256,
                byte_len,
                encoder_version: "m4-fixture-1".to_owned(),
            },
            placements: vec![SamplePlacement {
                driver_bank: 0,
                cpu_address: address,
            }],
        }],
    }
}

fn base_instruments(sample_ids: &[SampleId]) -> Vec<Instrument> {
    let mut instruments = Vec::with_capacity(32);
    let mut next_id = 40_u32;
    for _ in 0..10 {
        instruments.push(pulse_instrument(next_id));
        next_id += 1;
    }
    for _ in 0..8 {
        instruments.push(triangle_instrument(next_id));
        next_id += 1;
    }
    for _ in 0..8 {
        instruments.push(noise_instrument(next_id));
        next_id += 1;
    }
    for index in 0..6 {
        let sample = sample_ids[index % sample_ids.len()];
        instruments.push(dmc_instrument(next_id, sample));
        next_id += 1;
    }
    instruments
}

/// Build the docs/04 standard fixture project and package assets.
pub fn standard_fixture() -> StandardFixture {
    let mut assets = BTreeMap::new();
    let mut samples = Vec::new();
    for index in 0..4_u32 {
        let id = 100 + index;
        let source_path = format!("assets/samples/{id}/source.wav");
        let ntsc_path = format!("assets/samples/{id}/ntsc.dmc");
        let source = deterministic_bytes(17 + index as u8, 2033);
        let ntsc = deterministic_bytes(91 + index as u8, 2033);
        let source_sha = sha256_hex(&source);
        let ntsc_sha = sha256_hex(&ntsc);
        assets.insert(source_path.clone(), source);
        assets.insert(ntsc_path.clone(), ntsc);
        samples.push(sample(
            id,
            2033,
            &ntsc_path,
            ntsc_sha,
            &source_path,
            source_sha,
            0xC000 + (index as u16) * 0x800,
        ));
    }
    let sample_ids: Vec<_> = samples.iter().map(|sample| sample.id).collect();
    let instruments = base_instruments(&sample_ids);
    let patterns = base_patterns(64, 4);
    let mut songs = Vec::new();
    for song_index in 0..5_u32 {
        let song_id = SongId(2000 + song_index * 10);
        let section_id = SectionId(2001 + song_index * 10);
        let orders = (0..32)
            .map(|_| OrderRow {
                row_count: 64,
                cells: [
                    Some(PatternId(10)),
                    Some(PatternId(11)),
                    Some(PatternId(12)),
                    Some(PatternId(13)),
                    Some(PatternId(14)),
                ],
            })
            .collect();
        songs.push(Song {
            id: song_id,
            name: format!("Standard Song {}", song_index + 1),
            timing: SongTiming {
                ticks_per_row: vec![6],
                rows_per_beat: 4,
                refresh: RefreshProfile::Standard,
            },
            sections: vec![Section {
                id: section_id,
                name: "Main".to_owned(),
                color: None,
                orders,
            }],
            loops: Vec::new(),
            extensions: BTreeMap::new(),
        });
    }
    StandardFixture {
        project: Project {
            id: ProjectId(1),
            metadata: ProjectMetadata {
                title: "M4 Standard Fixture".to_owned(),
                author: "ChipComposer test fixture".to_owned(),
                copyright: String::new(),
                comments: "docs/04 standard fixture".to_owned(),
                created_with: "ChipComposer 0.1.0".to_owned(),
                revision: 1,
            },
            hardware: HardwareProfile {
                model: BaseApuModel::Rp2a03,
                accuracy: AccuracyProfile::DocumentedDigital,
            },
            songs,
            patterns,
            instruments,
            samples,
            export: ExportConfiguration {
                driver: beta_driver_ref(),
            },
            validation: ValidationPreferences {
                mode: CompositionMode::Composer,
                suppressions: Vec::new(),
            },
            extensions: BTreeMap::new(),
            next_id: 8000,
        },
        assets,
    }
}

/// Build the M4 stress fixture: maximum orders per song (65,536), maximum
/// patterns (4,096), maximum pattern rows per pattern (1,024), 4 effect
/// columns on applicable channels, and the maximum 1,024 DMC sample records at
/// the maximum legal 4,081-byte (16L+1) length.
///
/// This is a structural UI scalability fixture. DMC records deliberately use
/// synthetic hashes and overlapping placements without package assets: 1,024
/// maximum-length samples cannot be placed disjointly in the 16 KiB
/// `$C000…$FFFF` CPU address window (driver-banked layouts are driver/mapper
/// dependent and no production driver/layout is approved), and the true
/// "largest permitted DMC bank layout" requires an approved driver/layout
/// (docs/10). No hardware-valid bank/package claim is made.
pub fn stress_fixture_project() -> Project {
    let instruments = base_instruments(&[
        SampleId(6000),
        SampleId(6001),
        SampleId(6002),
        SampleId(6003),
    ]);
    let mut patterns = base_patterns(1024, 4);
    // Dense note content in the primary stress pattern so piano-roll
    // virtualization must avoid one widget per note event.
    for row in (2..1024_u32).step_by(2) {
        if row == 512 {
            continue;
        }
        patterns[0].rows.push(PatternRow {
            row: RowIndex(row),
            note: Some(NoteEvent {
                value: NoteValue::Chromatic {
                    midi: MidiNote(60 + (row % 12) as u8),
                },
                articulation: Articulation::Normal,
            }),
            instrument: Some(InstrumentId(40)),
            volume: None,
            effects: Vec::new(),
        });
    }
    patterns[0].rows.sort_by_key(|row| row.row.0);
    for index in 0..4091_u32 {
        patterns.push(Pattern {
            id: PatternId(1000 + index),
            name: format!("Extra {index}"),
            channel: Channel::Pulse1,
            row_count: 1,
            rows: Vec::new(),
        });
    }
    let mut samples = Vec::with_capacity(1024);
    for index in 0..1024_u32 {
        let id = 6000 + index;
        let source_path = format!("assets/stress/{id}/source.wav");
        let ntsc_path = format!("assets/stress/{id}/ntsc.dmc");
        samples.push(sample(
            id,
            4081,
            &ntsc_path,
            "00".repeat(32),
            &source_path,
            "00".repeat(32),
            0xC000 + ((index % 64) as u16) * 64,
        ));
    }
    let orders = (0..65_536_u32)
        .map(|_| OrderRow {
            row_count: 1024,
            cells: [
                Some(PatternId(10)),
                Some(PatternId(11)),
                Some(PatternId(12)),
                Some(PatternId(13)),
                Some(PatternId(14)),
            ],
        })
        .collect();
    Project {
        id: ProjectId(1),
        metadata: ProjectMetadata {
            title: "M4 Stress Fixture".to_owned(),
            author: "ChipComposer test fixture".to_owned(),
            copyright: String::new(),
            comments: "maximum orders/patterns/effect columns + max DMC sample records".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
            revision: 1,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs: vec![Song {
            id: SongId(2),
            name: "Stress Song".to_owned(),
            timing: SongTiming {
                ticks_per_row: vec![6],
                rows_per_beat: 4,
                refresh: RefreshProfile::Standard,
            },
            sections: vec![Section {
                id: SectionId(3),
                name: "Stress Section".to_owned(),
                color: None,
                orders,
            }],
            loops: Vec::new(),
            extensions: BTreeMap::new(),
        }],
        patterns,
        instruments,
        samples,
        export: ExportConfiguration {
            driver: beta_driver_ref(),
        },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id: 8000,
    }
}
