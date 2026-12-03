//! Channel patterns, rows, notes, and stored effects.

use serde::{Deserialize, Serialize};

use crate::ids::{FieldId, InstrumentId, MidiNote, PatternId, PeriodIndex, RowIndex};

/// A reusable, channel-specific event stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    /// Pattern identity.
    pub id: PatternId,
    /// Display name.
    pub name: String,
    /// Owning channel. Order cells must match this channel.
    #[serde(with = "crate::serde_helpers::channel")]
    pub channel: nes_hardware::Channel,
    /// Number of rows in this pattern.
    pub row_count: u32,
    /// Sparse or dense rows; omitted rows are empty.
    pub rows: Vec<PatternRow>,
}

/// One nonempty pattern row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternRow {
    /// Row index.
    pub row: RowIndex,
    /// Note/trigger event.
    pub note: Option<NoteEvent>,
    /// Instrument selection.
    pub instrument: Option<InstrumentId>,
    /// Volume operation.
    pub volume: Option<VolumeOperation>,
    /// Stored effects ordered by unique column.
    pub effects: Vec<EffectEvent>,
}

/// A note or explicit stop event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteEvent {
    /// Note value.
    pub value: NoteValue,
    /// Articulation.
    pub articulation: Articulation,
}

/// Channel-specific note value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NoteValue {
    /// Chromatic note for pulse/triangle.
    Chromatic {
        /// MIDI note number.
        midi: MidiNote,
    },
    /// Noise period selection.
    Noise {
        /// Period index `0..=15`.
        period: PeriodIndex,
    },
    /// DMC rate selection.
    Dmc {
        /// Rate index `0..=15`.
        rate: PeriodIndex,
    },
    /// Explicit cut.
    Cut,
    /// Explicit release.
    Release,
}

/// Note articulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Articulation {
    /// Ordinary retrigger.
    Normal,
    /// No ordinary retrigger where the channel/driver supports it.
    Legato,
}

/// Stored volume operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VolumeOperation {
    /// Set a channel/driver volume.
    Set {
        /// Requested volume value.
        value: u8,
    },
    /// Relative driver-level volume change.
    DriverOffset {
        /// Signed offset.
        offset: i8,
    },
}

/// One stored effect event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectEvent {
    /// Unique column index within the row.
    pub column: u8,
    /// Stable registry key.
    pub effect: EffectId,
    /// Effect operand.
    pub operand: EffectOperand,
}

/// Stable effect registry key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EffectId(pub String);

/// Effect operand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum EffectOperand {
    /// No operand.
    None,
    /// One byte.
    Byte(u8),
    /// One word.
    Word(u16),
    /// Two nibbles in high/low order.
    Pair {
        /// High nibble/byte.
        high: u8,
        /// Low nibble/byte.
        low: u8,
    },
    /// Signed operand.
    Signed(i16),
}

impl PatternRow {
    /// Construct an empty row with a row index.
    pub fn empty(row: RowIndex) -> Self {
        Self {
            row,
            note: None,
            instrument: None,
            volume: None,
            effects: Vec::new(),
        }
    }

    /// Construct a note row.
    pub fn with_note(row: RowIndex, note: NoteEvent, instrument: Option<InstrumentId>) -> Self {
        Self {
            row,
            note: Some(note),
            instrument,
            volume: None,
            effects: Vec::new(),
        }
    }
}

impl EffectEvent {
    /// Diagnostic field name for a stored effect.
    pub fn field_id(&self) -> FieldId {
        FieldId::new(format!("effect:{}", self.column))
    }
}
