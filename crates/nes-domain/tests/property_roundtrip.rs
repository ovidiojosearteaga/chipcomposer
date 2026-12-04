//! Property-based canonical round-trip for generated valid projects.

mod common;

use std::collections::BTreeMap;

use common::{all_entities_project, fixture_assets};
use nes_domain::{
    AccuracyProfile, Articulation, BaseApuModel, CompositionMode, DmcInstrument, DriverRef,
    EffectEvent, EffectId, EffectOperand, ExportConfiguration, HardwareProfile, Instrument,
    InstrumentId, InstrumentParameters, InstrumentSequences, LengthPolicy, LoadSource,
    MemoryProjectStore, MidiNote, NoiseInstrument, NoiseMode, NoiseVolumeMode, NoteEvent,
    NoteValue, OrderRow, Pattern, PatternId, PatternRow, PeriodIndex, Project, ProjectId,
    ProjectMetadata, ProjectStore, PulseInstrument, PulseVolumeMode, RefreshProfile, RowIndex,
    SampleId, SaveTarget, Section, SectionId, Song, SongId, SongTiming, TriangleInstrument,
    TriangleRetriggerPolicy, ValidationPreferences, validate_integrity,
};
use nes_hardware::Channel;
use proptest::prelude::*;

fn allocate(next: &mut u32) -> u32 {
    let id = *next;
    *next += 1;
    id
}

fn empty_sequences() -> InstrumentSequences {
    InstrumentSequences {
        volume: None,
        duty: None,
        arpeggio: None,
        pitch: None,
    }
}

fn instrument_for(channel: Channel, id: InstrumentId, sample: SampleId) -> Instrument {
    let parameters = match channel {
        Channel::Pulse1 | Channel::Pulse2 => InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(channel.index() as u8),
                volume_mode: PulseVolumeMode::Constant { volume: 15 },
                sweep: None,
                length: LengthPolicy {
                    halt: false,
                    index: None,
                },
            },
        },
        Channel::Triangle => InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: false,
                    index: None,
                },
                retrigger: TriangleRetriggerPolicy::RestartLinearCounter,
            },
        },
        Channel::Noise => InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Normal,
                volume_mode: NoiseVolumeMode::Constant { volume: 10 },
                length: LengthPolicy {
                    halt: false,
                    index: None,
                },
            },
        },
        Channel::Dmc => InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample,
                looped: false,
                initial_output: Some(64),
            },
        },
    };
    Instrument {
        id,
        name: format!("{channel} instrument"),
        tags: vec!["generated".to_owned()],
        preset_metadata: None,
        parameters,
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    }
}

fn note_for(channel: Channel, offset: u8) -> NoteValue {
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => NoteValue::Chromatic {
            midi: MidiNote(48 + channel.index() as u8 + offset % 24),
        },
        Channel::Noise => NoteValue::Noise {
            period: PeriodIndex((offset + channel.index() as u8) % 16),
        },
        Channel::Dmc => NoteValue::Dmc {
            rate: PeriodIndex((offset + channel.index() as u8) % 16),
        },
    }
}

fn effect_for(channel: Channel) -> Option<EffectEvent> {
    let (id, operand) = match channel {
        Channel::Pulse1 | Channel::Pulse2 => ("pitch.slide_up", EffectOperand::Byte(1)),
        Channel::Triangle => ("pitch.slide_down", EffectOperand::Byte(1)),
        Channel::Noise => ("volume.set", EffectOperand::Byte(10)),
        Channel::Dmc => return None,
    };
    Some(EffectEvent {
        column: 0,
        effect: EffectId(id.to_owned()),
        operand,
    })
}

fn build_project(
    song_count: usize,
    sections_per_song: usize,
    patterns_per_channel: usize,
    rows: u32,
    ticks_per_row: Vec<u8>,
    note_offset: u8,
) -> Project {
    let fixture = all_entities_project();
    let mut next_id = 10u32;
    let sample_id = SampleId(allocate(&mut next_id));
    let mut sample = fixture.samples[0].clone();
    sample.id = sample_id;

    let mut instruments = Vec::new();
    let mut instrument_ids = BTreeMap::new();
    for channel in Channel::ALL {
        let id = InstrumentId(allocate(&mut next_id));
        instrument_ids.insert(channel, id);
        instruments.push(instrument_for(channel, id, sample_id));
    }

    let mut patterns = Vec::new();
    let mut pattern_ids: BTreeMap<Channel, Vec<PatternId>> = BTreeMap::new();
    for channel in Channel::ALL {
        let mut ids = Vec::new();
        for index in 0..patterns_per_channel {
            let id = PatternId(allocate(&mut next_id));
            ids.push(id);
            let instrument = instrument_ids[&channel];
            let mut pattern_rows = vec![PatternRow::with_note(
                RowIndex(0),
                NoteEvent {
                    value: note_for(channel, note_offset + index as u8),
                    articulation: Articulation::Normal,
                },
                Some(instrument),
            )];
            if let Some(effect) = effect_for(channel) {
                if rows > 1 {
                    pattern_rows.push(PatternRow {
                        row: RowIndex(1),
                        note: None,
                        instrument: None,
                        volume: None,
                        effects: vec![effect],
                    });
                } else {
                    pattern_rows[0].effects.push(effect);
                }
            }
            patterns.push(Pattern {
                id,
                name: format!("{channel} {index}"),
                channel,
                row_count: rows,
                rows: pattern_rows,
            });
        }
        pattern_ids.insert(channel, ids);
    }

    let mut songs = Vec::new();
    for song_index in 0..song_count {
        let song_id = SongId(allocate(&mut next_id));
        let mut sections = Vec::new();
        for section_index in 0..sections_per_song {
            let section_id = SectionId(allocate(&mut next_id));
            let mut cells = [None; 5];
            for channel in Channel::ALL {
                let ids = &pattern_ids[&channel];
                let index = (song_index + section_index + channel.index()) % ids.len();
                cells[channel.index()] = Some(ids[index]);
            }
            sections.push(Section {
                id: section_id,
                name: format!("section {section_index}"),
                color: None,
                orders: vec![OrderRow {
                    row_count: rows,
                    cells,
                }],
            });
        }
        songs.push(Song {
            id: song_id,
            name: format!("song {song_index}"),
            timing: SongTiming {
                ticks_per_row: ticks_per_row.clone(),
                rows_per_beat: 4,
                refresh: RefreshProfile::Standard,
            },
            sections,
            loops: Vec::new(),
            extensions: BTreeMap::new(),
        });
    }

    Project {
        id: ProjectId(1),
        metadata: ProjectMetadata {
            title: "generated".to_owned(),
            author: "proptest".to_owned(),
            copyright: String::new(),
            comments: String::new(),
            created_with: "ChipComposer test".to_owned(),
            revision: 0,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs,
        patterns,
        instruments,
        samples: vec![sample],
        export: ExportConfiguration {
            driver: DriverRef {
                id: "test-driver".to_owned(),
                version: "1".to_owned(),
            },
        },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id,
    }
}

fn store_with_assets() -> MemoryProjectStore {
    let mut store = MemoryProjectStore::new();
    for (path, bytes) in fixture_assets() {
        store.insert_asset(path, bytes).unwrap();
    }
    store
}

proptest! {
    #[test]
    fn generated_valid_projects_round_trip(
        song_count in 1usize..4,
        sections_per_song in 1usize..3,
        patterns_per_channel in 1usize..3,
        rows in 1u32..33,
        ticks_per_row in proptest::collection::vec(1u8..8, 1..5),
        note_offset in 0u8..24,
    ) {
        let project = build_project(
            song_count,
            sections_per_song,
            patterns_per_channel,
            rows,
            ticks_per_row,
            note_offset,
        );
        let report = validate_integrity(&project);
        prop_assert!(report.is_valid(), "{report:?}");

        let mut store = store_with_assets();
        store.save(&project, SaveTarget::Memory).unwrap();
        let package = store.package_bytes().unwrap().to_vec();
        let loaded = store.load(LoadSource::Bytes(package)).unwrap();
        prop_assert_eq!(loaded.project, project);
        prop_assert!(loaded.migration.is_none());
    }
}
