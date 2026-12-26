//! Valid empty-project template for the Beta New Project workflow.
//!
//! The GUI never invents a partial document: this module constructs one
//! complete canonical [`Project`] using the public Music Domain data types,
//! and [`crate::editor::EditorState::new_project`] accepts it only after the
//! existing `DomainSession` initialization and validation path succeeds.

use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, BaseApuModel, CompositionMode, DriverRef, ExportConfiguration,
    HardwareProfile, OrderRow, Pattern, PatternId, Project, ProjectId, ProjectMetadata,
    RefreshProfile, Section, SectionId, Song, SongId, SongTiming, ValidationPreferences,
};
use nes_hardware::Channel;

/// Default row count for a new project's patterns and order rows.
pub const NEW_PROJECT_ROW_COUNT: u32 = 64;

/// Default project-local IDs reserved by the empty-project template.
const PROJECT_ID: ProjectId = ProjectId(1);
const SONG_ID: SongId = SongId(2);
const SECTION_ID: SectionId = SectionId(3);
const FIRST_PATTERN_ID: u32 = 4;

/// Construct a complete, structurally valid empty Project JSON v2 document.
///
/// The result contains one song, one section, one 64-row order row, and one
/// empty 64-row pattern per base channel assigned to that order row so the
/// tracker and piano roll can be used immediately. It has no notes,
/// instruments, samples, loops, or extensions.
pub fn new_empty_project(driver: DriverRef) -> Project {
    let patterns: Vec<Pattern> = Channel::ALL
        .into_iter()
        .enumerate()
        .map(|(index, channel)| Pattern {
            id: PatternId(FIRST_PATTERN_ID + index as u32),
            name: channel_pattern_name(channel).to_owned(),
            channel,
            row_count: NEW_PROJECT_ROW_COUNT,
            rows: Vec::new(),
        })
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
        instruments: Vec::new(),
        samples: Vec::new(),
        export: ExportConfiguration { driver },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id: FIRST_PATTERN_ID + Channel::COUNT as u32,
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
