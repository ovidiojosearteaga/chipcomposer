//! Songs, sections, arrangement, timing, and loops.

use serde::{Deserialize, Serialize};

use crate::ids::{PatternId, RowIndex, SectionId, SongId};
use crate::project::Extensions;

/// One song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Song {
    /// Song identity.
    pub id: SongId,
    /// Display name.
    pub name: String,
    /// Tick/row timing.
    pub timing: SongTiming,
    /// Ordered sections.
    pub sections: Vec<Section>,
    /// Loop declarations.
    pub loops: Vec<LoopPoint>,
    /// Preserved extension data.
    pub extensions: Extensions,
}

/// A named arrangement section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Section identity.
    pub id: SectionId,
    /// Display name.
    pub name: String,
    /// Optional UI color.
    pub color: Option<SectionColor>,
    /// Ordered rows in the five-channel matrix.
    pub orders: Vec<OrderRow>,
}

/// Display color encoded as `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SectionColor(pub u32);

/// One order row with one optional pattern per channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderRow {
    /// Number of rows this order contributes.
    pub row_count: u32,
    /// Pattern references in canonical channel order.
    pub cells: [Option<PatternId>; 5],
}

/// Tick and refresh timing for a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SongTiming {
    /// Repeating nonempty groove in ticks per row.
    pub ticks_per_row: Vec<u8>,
    /// Rows per beat used for nominal BPM display.
    pub rows_per_beat: u8,
    /// Refresh source.
    pub refresh: RefreshProfile,
}

/// Music refresh selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RefreshProfile {
    /// Region/driver standard refresh.
    Standard,
    /// Custom refresh period in microseconds. Driver support is separate.
    CustomRefresh {
        /// Period in microseconds.
        period_us: u32,
    },
}

/// A song position in arrangement coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SongPosition {
    /// Section identity.
    pub section: SectionId,
    /// Order-row index within the section.
    pub order: u32,
    /// Row index within the order row.
    pub row: RowIndex,
}

/// A loop declaration and its destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopPoint {
    /// Loop scope.
    pub scope: LoopScope,
    /// Destination inside the declared scope.
    pub target: SongPosition,
}

/// Loop scope. At coincident boundaries order beats section beats song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LoopScope {
    /// Whole-song loop.
    Song,
    /// Section-scoped loop.
    Section {
        /// Section identity.
        section: SectionId,
    },
    /// Order-scoped loop.
    Order {
        /// Section identity.
        section: SectionId,
        /// Order-row index.
        order: u32,
    },
}
