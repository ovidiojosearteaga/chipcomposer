//! Pattern clipboard planning using only supported domain commands.
//!
//! Copy/cut capture canonical [`PatternRow`] content from an existing project
//! and paste plans one atomic `Batch` of `SetNote`/`SetInstrument`/`SetVolume`/
//! `SetEffect` commands. No GUI-local musical model or validation rules are
//! introduced; all mutations still go through `EditorState`/`DomainCommand`.

use std::fmt;

use nes_domain::{
    DomainCommand, EffectEvent, InstrumentId, NoteEvent, NoteValue, Pattern, PatternId, PatternRow,
    Project, RowIndex, VolumeOperation,
};
use nes_hardware::Channel;

use crate::piano_roll::{derive_note_blocks, is_stop_value};

/// One copied row relative to the clipboard origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardRow {
    /// Relative row offset from the clipboard start.
    pub offset: u32,
    /// Note/trigger event.
    pub note: Option<NoteEvent>,
    /// Instrument selection.
    pub instrument: Option<InstrumentId>,
    /// Volume operation.
    pub volume: Option<VolumeOperation>,
    /// Stored effects in canonical column order.
    pub effects: Vec<EffectEvent>,
}

impl ClipboardRow {
    fn empty(offset: u32) -> Self {
        Self {
            offset,
            note: None,
            instrument: None,
            volume: None,
            effects: Vec::new(),
        }
    }

    fn from_pattern_row(offset: u32, row: &PatternRow) -> Self {
        Self {
            offset,
            note: row.note.clone(),
            instrument: row.instrument,
            volume: row.volume.clone(),
            effects: row.effects.clone(),
        }
    }
}

/// Channel-bound clipboard content captured from canonical pattern rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternClipboard {
    /// Source pattern channel; pasting requires a matching destination channel.
    pub channel: Channel,
    /// Source pattern identity (informational).
    pub source_pattern: PatternId,
    /// Number of relative rows in the selection.
    pub span_rows: u32,
    /// Copied rows, one per relative offset `0..span_rows`.
    pub rows: Vec<ClipboardRow>,
    /// Optional explicit stop to preserve a note block's duration at the end.
    pub end_stop: Option<NoteValue>,
}

/// Clipboard planning failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardError {
    /// Target pattern does not exist.
    PatternMissing(PatternId),
    /// Clipboard contains no rows.
    Empty,
    /// A row is outside the pattern.
    RowOutOfRange {
        /// Requested row.
        row: u32,
        /// Pattern length.
        row_count: u32,
    },
    /// An inclusive range is reversed.
    InvalidRange {
        /// Start row.
        start: u32,
        /// Inclusive end row.
        end: u32,
    },
    /// No editable note onset exists at the row.
    NoNoteAtRow {
        /// Requested onset row.
        row: u32,
    },
    /// The clipboard channel cannot be pasted into the destination pattern.
    ChannelMismatch {
        /// Clipboard source channel.
        source: Channel,
        /// Destination pattern channel.
        destination: Channel,
    },
    /// Paste would extend past the destination pattern.
    DestinationOutOfRange {
        /// Destination start row.
        start: u32,
        /// Required span in rows.
        span: u32,
        /// Destination pattern length.
        row_count: u32,
    },
    /// Clipboard contains an instrument reference absent from the project.
    MissingInstrument(InstrumentId),
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PatternMissing(id) => write!(formatter, "Pattern #{} does not exist.", id.0),
            Self::Empty => formatter.write_str("The clipboard is empty."),
            Self::RowOutOfRange { row, row_count } => write!(
                formatter,
                "Row {row} is outside pattern length {row_count}."
            ),
            Self::InvalidRange { start, end } => {
                write!(formatter, "Selection range {start}..={end} is invalid.")
            }
            Self::NoNoteAtRow { row } => {
                write!(formatter, "No editable note starts at row {row}.")
            }
            Self::ChannelMismatch {
                source,
                destination,
            } => write!(
                formatter,
                "Cannot paste {} content into a {} pattern.",
                crate::tracker::channel_full_name(*source),
                crate::tracker::channel_full_name(*destination)
            ),
            Self::DestinationOutOfRange {
                start,
                span,
                row_count,
            } => write!(
                formatter,
                "Paste at row {start} needs {span} rows but the pattern has {row_count}."
            ),
            Self::MissingInstrument(id) => {
                write!(formatter, "Instrument #{:03} does not exist.", id.0)
            }
        }
    }
}

impl std::error::Error for ClipboardError {}

fn pattern(project: &Project, id: PatternId) -> Result<&Pattern, ClipboardError> {
    project
        .patterns
        .iter()
        .find(|pattern| pattern.id == id)
        .ok_or(ClipboardError::PatternMissing(id))
}

fn existing_row(pattern: &Pattern, row: u32) -> Option<&PatternRow> {
    pattern
        .rows
        .binary_search_by_key(&row, |stored| stored.row.0)
        .ok()
        .map(|index| &pattern.rows[index])
}

fn note_at(pattern: &Pattern, row: u32) -> Option<&NoteEvent> {
    existing_row(pattern, row).and_then(|stored| stored.note.as_ref())
}

fn capture_row(pattern: &Pattern, offset: u32, row: u32) -> ClipboardRow {
    existing_row(pattern, row)
        .map(|stored| ClipboardRow::from_pattern_row(offset, stored))
        .unwrap_or_else(|| ClipboardRow::empty(offset))
}

fn validate_range(pattern: &Pattern, start: u32, end: u32) -> Result<(), ClipboardError> {
    if start > end {
        return Err(ClipboardError::InvalidRange { start, end });
    }
    if start >= pattern.row_count {
        return Err(ClipboardError::RowOutOfRange {
            row: start,
            row_count: pattern.row_count,
        });
    }
    if end >= pattern.row_count {
        return Err(ClipboardError::RowOutOfRange {
            row: end,
            row_count: pattern.row_count,
        });
    }
    Ok(())
}

/// Copy an inclusive row range from a pattern.
pub fn copy_range(
    project: &Project,
    pattern_id: PatternId,
    start_row: u32,
    end_row_inclusive: u32,
) -> Result<PatternClipboard, ClipboardError> {
    let pattern = pattern(project, pattern_id)?;
    validate_range(pattern, start_row, end_row_inclusive)?;
    let span_rows = end_row_inclusive - start_row + 1;
    let mut rows = Vec::with_capacity(span_rows as usize);
    for offset in 0..span_rows {
        rows.push(capture_row(pattern, offset, start_row + offset));
    }
    Ok(PatternClipboard {
        channel: pattern.channel,
        source_pattern: pattern.id,
        span_rows,
        rows,
        end_stop: None,
    })
}

/// Copy one derived piano-roll note block, preserving its duration.
pub fn copy_note_block(
    project: &Project,
    pattern_id: PatternId,
    onset_row: u32,
) -> Result<PatternClipboard, ClipboardError> {
    let pattern = pattern(project, pattern_id)?;
    if onset_row >= pattern.row_count {
        return Err(ClipboardError::RowOutOfRange {
            row: onset_row,
            row_count: pattern.row_count,
        });
    }
    let Some(block) = derive_note_blocks(pattern)
        .into_iter()
        .find(|block| block.onset_row == onset_row)
    else {
        return Err(ClipboardError::NoNoteAtRow { row: onset_row });
    };
    let span_rows = block.duration_rows();
    let mut rows = Vec::with_capacity(span_rows as usize);
    for offset in 0..span_rows {
        rows.push(capture_row(pattern, offset, onset_row + offset));
    }
    let end_stop = Some(if block.end_row < pattern.row_count {
        note_at(pattern, block.end_row)
            .filter(|event| is_stop_value(&event.value))
            .map(|event| event.value.clone())
            .unwrap_or(NoteValue::Cut)
    } else {
        // Preserve the block's duration when pasted earlier in a pattern:
        // plan_paste omits the stop when the pasted block ends at the
        // destination pattern boundary.
        NoteValue::Cut
    });
    Ok(PatternClipboard {
        channel: pattern.channel,
        source_pattern: pattern.id,
        span_rows,
        rows,
        end_stop,
    })
}

fn row_clear_commands(pattern: &Pattern, row: u32) -> Vec<DomainCommand> {
    let mut commands = Vec::new();
    if let Some(stored) = existing_row(pattern, row) {
        if stored.note.is_some() {
            commands.push(DomainCommand::SetNote {
                pattern: pattern.id,
                row: RowIndex(row),
                note: None,
            });
        }
        if stored.instrument.is_some() {
            commands.push(DomainCommand::SetInstrument {
                pattern: pattern.id,
                row: RowIndex(row),
                instrument: None,
            });
        }
        if stored.volume.is_some() {
            commands.push(DomainCommand::SetVolume {
                pattern: pattern.id,
                row: RowIndex(row),
                volume: None,
            });
        }
        for effect in &stored.effects {
            commands.push(DomainCommand::SetEffect {
                pattern: pattern.id,
                row: RowIndex(row),
                column: effect.column,
                effect: None,
            });
        }
    }
    commands
}

fn wrap_batch(label: impl Into<String>, mut commands: Vec<DomainCommand>) -> Option<DomainCommand> {
    match commands.len() {
        0 => None,
        1 => commands.pop(),
        _ => Some(DomainCommand::Batch {
            label: label.into(),
            commands,
        }),
    }
}

/// Plan a cut of an inclusive row range, returning clipboard content and one
/// atomic clear command.
pub fn plan_cut_range(
    project: &Project,
    pattern_id: PatternId,
    start_row: u32,
    end_row_inclusive: u32,
) -> Result<(PatternClipboard, Option<DomainCommand>), ClipboardError> {
    let clipboard = copy_range(project, pattern_id, start_row, end_row_inclusive)?;
    let pattern = pattern(project, pattern_id)?;
    let mut commands = Vec::new();
    for row in start_row..=end_row_inclusive {
        commands.extend(row_clear_commands(pattern, row));
    }
    Ok((clipboard, wrap_batch("Cut rows", commands)))
}

/// Plan a cut of one derived note block, returning clipboard content and one
/// atomic clear command.
pub fn plan_cut_note_block(
    project: &Project,
    pattern_id: PatternId,
    onset_row: u32,
) -> Result<(PatternClipboard, Option<DomainCommand>), ClipboardError> {
    let clipboard = copy_note_block(project, pattern_id, onset_row)?;
    let pattern = pattern(project, pattern_id)?;
    let mut commands = Vec::new();
    for row in onset_row..(onset_row + clipboard.span_rows) {
        commands.extend(row_clear_commands(pattern, row));
    }
    let boundary_row = onset_row + clipboard.span_rows;
    if boundary_row < pattern.row_count
        && note_at(pattern, boundary_row).is_some_and(|event| is_stop_value(&event.value))
    {
        commands.push(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(boundary_row),
            note: None,
        });
    }
    Ok((clipboard, wrap_batch("Cut note", commands)))
}

/// Plan one atomic paste of clipboard content at `dest_start_row`.
pub fn plan_paste(
    project: &Project,
    dest_pattern_id: PatternId,
    dest_start_row: u32,
    clipboard: &PatternClipboard,
) -> Result<Option<DomainCommand>, ClipboardError> {
    if clipboard.span_rows == 0 || clipboard.rows.is_empty() {
        return Err(ClipboardError::Empty);
    }
    let pattern = pattern(project, dest_pattern_id)?;
    if clipboard.channel != pattern.channel {
        return Err(ClipboardError::ChannelMismatch {
            source: clipboard.channel,
            destination: pattern.channel,
        });
    }
    let end = u64::from(dest_start_row) + u64::from(clipboard.span_rows);
    if end > u64::from(pattern.row_count) {
        return Err(ClipboardError::DestinationOutOfRange {
            start: dest_start_row,
            span: clipboard.span_rows,
            row_count: pattern.row_count,
        });
    }
    for copied in &clipboard.rows {
        if let Some(instrument) = copied.instrument
            && !project
                .instruments
                .iter()
                .any(|candidate| candidate.id == instrument)
        {
            return Err(ClipboardError::MissingInstrument(instrument));
        }
    }

    let mut commands = Vec::new();
    for (offset, copied) in clipboard.rows.iter().enumerate() {
        let dest_row = dest_start_row + u32::try_from(offset).unwrap_or(u32::MAX);
        commands.extend(row_clear_commands(pattern, dest_row));
        if let Some(note) = &copied.note {
            commands.push(DomainCommand::SetNote {
                pattern: pattern.id,
                row: RowIndex(dest_row),
                note: Some(note.clone()),
            });
        }
        if let Some(instrument) = copied.instrument {
            commands.push(DomainCommand::SetInstrument {
                pattern: pattern.id,
                row: RowIndex(dest_row),
                instrument: Some(instrument),
            });
        }
        if let Some(volume) = &copied.volume {
            commands.push(DomainCommand::SetVolume {
                pattern: pattern.id,
                row: RowIndex(dest_row),
                volume: Some(volume.clone()),
            });
        }
        for effect in &copied.effects {
            commands.push(DomainCommand::SetEffect {
                pattern: pattern.id,
                row: RowIndex(dest_row),
                column: effect.column,
                effect: Some(effect.clone()),
            });
        }
    }

    if let Some(stop) = &clipboard.end_stop {
        let end_row = dest_start_row + clipboard.span_rows;
        if end_row < pattern.row_count {
            commands.push(DomainCommand::SetNote {
                pattern: pattern.id,
                row: RowIndex(end_row),
                note: Some(NoteEvent {
                    value: stop.clone(),
                    articulation: nes_domain::Articulation::Normal,
                }),
            });
        }
    }

    Ok(wrap_batch("Paste clipboard", commands))
}
