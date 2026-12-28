//! New-project template for the Beta New Project workflow.
//!
//! The GUI never invents a partial document: this module constructs one
//! complete canonical [`Project`] using the public Music Domain data types,
//! and [`crate::editor::EditorState::new_project`] accepts it only after the
//! existing `DomainSession` initialization and validation path succeeds.
//!
//! New projects include one deterministic starter instrument for each non-DMC
//! channel and a row-0 instrument assignment in that channel's pattern, with
//! no note, volume, or effects. The assignment activates the starter instrument
//! for later rows so notes inserted through the tracker or piano roll are
//! immediately compilable and audible through the canonical engine without
//! hidden GUI semantics. DMC starter content is intentionally absent because a
//! new project has no DMC sample.

use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, DutyIndex, ExportConfiguration,
    HardwareProfile, Instrument, InstrumentId, InstrumentParameters, InstrumentSequences,
    LengthPolicy, NoiseInstrument, NoiseMode, NoiseVolumeMode, OrderRow, Pattern, PatternId,
    PatternRow, Project, ProjectId, ProjectMetadata, PulseInstrument, PulseVolumeMode,
    RefreshProfile, RowIndex, Section, SectionId, Song, SongId, SongTiming, TriangleInstrument,
    TriangleRetriggerPolicy, ValidationPreferences,
};
use nes_hardware::Channel;

/// Default row count for a new project's patterns and order rows.
pub const NEW_PROJECT_ROW_COUNT: u32 = 64;

/// Default project-local IDs reserved by the new-project template.
const PROJECT_ID: ProjectId = ProjectId(1);
const SONG_ID: SongId = SongId(2);
const SECTION_ID: SectionId = SectionId(3);
const FIRST_PATTERN_ID: u32 = 4;
const FIRST_INSTRUMENT_ID: u32 = FIRST_PATTERN_ID + Channel::COUNT as u32;
const STARTER_INSTRUMENT_COUNT: u32 = 4;

/// Construct a complete, structurally valid empty Project JSON v2 document.
///
/// The result contains one song, one section, one 64-row order row, and one
/// 64-row pattern per base channel assigned to that order row so the tracker
/// and piano roll can be used immediately. The non-DMC patterns include a
/// starter instrument (IDs 9..=12) activated by a row-0 instrument assignment
/// so newly inserted notes compile without hidden GUI semantics; the DMC
/// pattern stays empty because no DMC sample exists. It has no notes, samples,
/// loops, or extension data.
pub fn new_empty_project(driver: DriverRef) -> Project {
    let patterns: Vec<Pattern> = Channel::ALL
        .into_iter()
        .enumerate()
        .map(|(index, channel)| Pattern {
            id: PatternId(FIRST_PATTERN_ID + index as u32),
            name: channel_pattern_name(channel).to_owned(),
            channel,
            row_count: NEW_PROJECT_ROW_COUNT,
            rows: starter_pattern_rows(channel),
        })
        .collect();
    let instruments: Vec<Instrument> = Channel::ALL
        .into_iter()
        .filter_map(starter_instrument)
        .collect();
    let mut cells = [None; Channel::COUNT];
    for (index, channel) in Channel::ALL.into_iter().enumerate() {
        cells[channel.index()] = Some(PatternId(FIRST_PATTERN_ID + index as u32));
    }

    Project {
        id: PROJECT_ID,
        metadata: ProjectMetadata {
            title: "Untitled".to_owned(),
            author: String::new(),
            copyright: String::new(),
            comments: String::new(),
            created_with: format!("ChipComposer {}", env!("CARGO_PKG_VERSION")),
            revision: 0,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs: vec![Song {
            id: SONG_ID,
            name: "Song 1".to_owned(),
            timing: SongTiming {
                ticks_per_row: vec![6],
                rows_per_beat: 4,
                refresh: RefreshProfile::Standard,
            },
            sections: vec![Section {
                id: SECTION_ID,
                name: "Main".to_owned(),
                color: None,
                orders: vec![OrderRow {
                    row_count: NEW_PROJECT_ROW_COUNT,
                    cells,
                }],
            }],
            loops: Vec::new(),
            extensions: BTreeMap::new(),
        }],
        patterns,
        instruments,
        samples: Vec::new(),
        export: ExportConfiguration { driver },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id: FIRST_INSTRUMENT_ID + STARTER_INSTRUMENT_COUNT,
    }
}

fn channel_pattern_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Pulse1 => "Pulse 1",
        Channel::Pulse2 => "Pulse 2",
        Channel::Triangle => "Triangle",
        Channel::Noise => "Noise",
        Channel::Dmc => "DMC",
    }
}

fn starter_instrument_id(channel: Channel) -> Option<InstrumentId> {
    match channel {
        Channel::Pulse1 => Some(InstrumentId(FIRST_INSTRUMENT_ID)),
        Channel::Pulse2 => Some(InstrumentId(FIRST_INSTRUMENT_ID + 1)),
        Channel::Triangle => Some(InstrumentId(FIRST_INSTRUMENT_ID + 2)),
        Channel::Noise => Some(InstrumentId(FIRST_INSTRUMENT_ID + 3)),
        Channel::Dmc => None,
    }
}

fn starter_pattern_rows(channel: Channel) -> Vec<PatternRow> {
    match starter_instrument_id(channel) {
        Some(instrument) => vec![PatternRow {
            row: RowIndex(0),
            note: None,
            instrument: Some(instrument),
            volume: None,
            effects: Vec::new(),
        }],
        None => Vec::new(),
    }
}

fn starter_instrument(channel: Channel) -> Option<Instrument> {
    let id = starter_instrument_id(channel)?;
    let parameters = match channel {
        Channel::Pulse1 | Channel::Pulse2 => InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: DutyIndex(2),
                volume_mode: PulseVolumeMode::Constant { volume: 12 },
                sweep: None,
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
            },
        },
        Channel::Triangle => InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
                retrigger: TriangleRetriggerPolicy::RestartLinearCounter,
            },
        },
        Channel::Noise => InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Normal,
                volume_mode: NoiseVolumeMode::Constant { volume: 12 },
                length: LengthPolicy {
                    halt: true,
                    index: None,
                },
            },
        },
        Channel::Dmc => return None,
    };
    Some(Instrument {
        id,
        name: format!("{} Starter", channel_pattern_name(channel)),
        tags: Vec::new(),
        preset_metadata: None,
        parameters,
        sequences: InstrumentSequences {
            volume: None,
            duty: None,
            arpeggio: None,
            pitch: None,
        },
        extensions: BTreeMap::new(),
    })
}
