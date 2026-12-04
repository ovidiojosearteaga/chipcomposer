//! Typed domain edit commands and change reporting.
//!
//! A command is stored musical intent, never GUI state. Commands are applied by
//! [`crate::DomainSession`]; the public fields on [`crate::Project`] are not a
//! stable mutation API. This command surface is provisional and grows with the
//! documented tracker/arranger workflow.

use nes_hardware::Channel;

use crate::ids::{InstrumentId, PatternId, RowIndex, SectionId, SongId};
use crate::instrument::{InstrumentParameters, InstrumentSequences};
use crate::pattern::{EffectEvent, NoteEvent};
use crate::project::{CompositionMode, DriverRef};
use crate::song::{LoopPoint, SongTiming};
use crate::validation::Diagnostic;

/// One atomic domain edit. [`DomainCommand::Batch`] applies its children as one
/// transaction and one history item.
#[derive(Debug, Clone, PartialEq)]
pub enum DomainCommand {
    /// Set or clear the note/trigger at one pattern row.
    SetNote {
        /// Target pattern.
        pattern: PatternId,
        /// Target row.
        row: RowIndex,
        /// New note, or `None` for no new trigger.
        note: Option<NoteEvent>,
    },
    /// Set or clear the instrument selection at one pattern row.
    SetInstrument {
        /// Target pattern.
        pattern: PatternId,
        /// Target row.
        row: RowIndex,
        /// New instrument, or `None`.
        instrument: Option<InstrumentId>,
    },
    /// Set or clear one ordered effect column at a pattern row.
    SetEffect {
        /// Target pattern.
        pattern: PatternId,
        /// Target row.
        row: RowIndex,
        /// Target column. Must equal the supplied event's column.
        column: u8,
        /// New effect, or `None` to clear the column.
        effect: Option<EffectEvent>,
    },
    /// Resize one pattern. Rows at or beyond the new length are removed.
    ResizePattern {
        /// Target pattern.
        pattern: PatternId,
        /// New row count.
        rows: u32,
    },
    /// Set or clear one channel pattern reference in an order cell.
    SetOrderPattern {
        /// Target song.
        song: SongId,
        /// Target section.
        section: SectionId,
        /// Order-row index.
        order: u32,
        /// Target channel.
        channel: Channel,
        /// New pattern, or `None`.
        pattern: Option<PatternId>,
    },
    /// Change the row count of one order row.
    SetOrderRowCount {
        /// Target song.
        song: SongId,
        /// Target section.
        section: SectionId,
        /// Order-row index.
        order: u32,
        /// New row count.
        row_count: u32,
    },
    /// Replace one song's tick/refresh timing.
    SetSongTiming {
        /// Target song.
        song: SongId,
        /// New timing.
        timing: SongTiming,
    },
    /// Replace one song's loop declarations.
    SetSongLoops {
        /// Target song.
        song: SongId,
        /// New loop list.
        loops: Vec<LoopPoint>,
    },
    /// Update one instrument field.
    UpdateInstrument {
        /// Target instrument.
        instrument: InstrumentId,
        /// Field change.
        change: InstrumentChange,
    },
    /// Switch the single validation mode source.
    SetCompositionMode {
        /// New mode.
        mode: CompositionMode,
    },
    /// Select an exact driver/version reference.
    SetDriver {
        /// New driver reference.
        driver: DriverRef,
    },
    /// Apply a list of commands atomically as one history item.
    Batch {
        /// Human-readable batch label.
        label: String,
        /// Commands applied in order.
        commands: Vec<DomainCommand>,
    },
}

/// One instrument field update.
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentChange {
    /// Replace the display name.
    Name(String),
    /// Replace tags.
    Tags(Vec<String>),
    /// Replace channel-family parameters.
    Parameters(InstrumentParameters),
    /// Replace driver macro sequences.
    Sequences(InstrumentSequences),
}

/// Stable reference to an entity affected by a transaction.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityRef {
    /// Project-wide metadata/settings.
    Project,
    /// Song identity.
    Song(SongId),
    /// Section identity within a song.
    Section {
        /// Owning song.
        song: SongId,
        /// Section identity.
        section: SectionId,
    },
    /// Reusable pattern.
    Pattern(PatternId),
    /// Instrument.
    Instrument(InstrumentId),
    /// DMC sample.
    Sample(crate::ids::SampleId),
    /// Export/driver configuration.
    Export,
    /// Validation preferences or mode.
    Validation,
}

/// Result of one committed transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeSet {
    /// Revision before the transaction.
    pub before_revision: u64,
    /// Revision after the transaction.
    pub after_revision: u64,
    /// Directly changed entities. Reused-pattern uses are indirect and are not
    /// separate entities.
    pub changed: Vec<EntityRef>,
    /// Diagnostics for the committed state under the active mode/target.
    pub diagnostics: Vec<Diagnostic>,
}
