//! Accessible, mock-backed piano-roll projection of canonical patterns.
//!
//! The piano roll is a GUI projection of one arrangement occurrence's channel
//! pattern. It never owns musical data and never mutates [`Project`] fields
//! directly: every edit is planned from the canonical pattern rows and applied
//! as a supported [`DomainCommand`] through [`EditorState`].
//!
//! Canonical notes have no stored duration field. A note span starts at a
//! non-stop note onset and ends at the next note event (`Cut`, `Release`, or a
//! retrigger) or at the pattern end. Resizing therefore inserts, moves, or
//! clears explicit `Cut`/`Release` events through `SetNote` commands instead of
//! inventing a parallel duration model.

use std::fmt;
use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, PointerButton, Rect, RichText, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use nes_domain::{
    Articulation, DomainCommand, NoteEvent, NoteValue, Pattern, PatternId, Project, RowIndex,
};
use nes_hardware::Channel;

use crate::clipboard;
use crate::editor::EditorState;
use crate::tracker::{self, CellField, TrackerState};

/// Base horizontal width of one musical row at 100% zoom.
pub const BASE_ROW_WIDTH: f32 = 16.0;
/// Base vertical height of one pitch/period row at 100% zoom.
pub const BASE_PITCH_HEIGHT: f32 = 12.0;
/// Width of the fixed pitch keyboard column.
pub const KEYBOARD_WIDTH: f32 = 92.0;
/// Height of the fixed beat/measure timeline header.
pub const TIMELINE_HEIGHT: f32 = 20.0;
/// Minimum piano-roll zoom multiplier.
pub const MIN_ZOOM: f32 = 0.5;
/// Maximum piano-roll zoom multiplier.
pub const MAX_ZOOM: f32 = 2.0;
/// MIDI pitch placed at the top of the initial chromatic view (C5).
pub const DEFAULT_TOP_PITCH: u8 = 72;
/// Number of chromatic pitch rows for pulse/triangle channels (MIDI 0..=127).
pub const CHROMATIC_PITCH_ROWS: u8 = 128;
/// Number of period/rate rows for noise and DMC channels.
pub const PERIOD_PITCH_ROWS: u8 = 16;
const RESIZE_HANDLE_WIDTH: f32 = 8.0;
const DEFAULT_ROWS_PER_BEAT: u32 = 4;
const BEATS_PER_MEASURE: u32 = 4;
const DEFAULT_NOTE_VALUE: NoteValue = NoteValue::Cut;

/// A failure while planning or applying a piano-roll edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PianoRollError {
    /// No project is open.
    NoProject,
    /// No note is selected for an edit that needs one.
    NoNoteSelected,
    /// The active channel/order cell has no assigned pattern.
    NoActivePattern,
    /// A row lies outside the pattern length.
    RowOutOfRange {
        /// Requested row.
        row: u32,
        /// Pattern row count.
        row_count: u32,
    },
    /// A pitch/period index is outside the channel's supported range.
    PitchOutOfRange {
        /// Channel being edited.
        channel: Channel,
        /// Requested pitch or period index.
        pitch: u8,
    },
    /// A target row already stores a note event.
    RowOccupied {
        /// Occupied row.
        row: u32,
    },
    /// The source row has no non-stop note event.
    NoNoteAtRow {
        /// Source row.
        row: u32,
    },
    /// A resize target is outside the pattern or not after the onset.
    ResizeOutOfBounds {
        /// Note onset row.
        source_row: u32,
        /// Requested exclusive end row.
        desired_end_row: u32,
        /// Pattern row count.
        row_count: u32,
    },
    /// A move target is outside the pattern rows.
    MoveOutOfBounds {
        /// Note onset row.
        source_row: u32,
        /// Requested target row (signed to report negative attempts).
        target_row: i64,
        /// Pattern row count.
        row_count: u32,
    },
    /// Moving a note with a trailing stop would push that stop past its limit.
    TrailingStopOutOfBounds {
        /// Note onset row.
        source_row: u32,
        /// Requested target row.
        target_row: u32,
    },
    /// The selected note value has no pitch/period mapping for the channel.
    UnsupportedNote {
        /// Row containing the unsupported note.
        row: u32,
    },
}

impl fmt::Display for PianoRollError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => formatter.write_str("No project is open."),
            Self::NoNoteSelected => formatter.write_str("Select a note in the piano roll first."),
            Self::NoActivePattern => {
                formatter.write_str("No pattern is assigned to the active channel cell.")
            }
            Self::RowOutOfRange { row, row_count } => write!(
                formatter,
                "Row {row} is outside the pattern length {row_count}."
            ),
            Self::PitchOutOfRange { channel, pitch } => write!(
                formatter,
                "Pitch/period index {pitch} is outside the {} range.",
                tracker::channel_full_name(*channel)
            ),
            Self::RowOccupied { row } => write!(
                formatter,
                "Row {row} already contains a note event; move or delete it first."
            ),
            Self::NoNoteAtRow { row } => {
                write!(formatter, "No editable note starts at row {row}.")
            }
            Self::ResizeOutOfBounds {
                source_row,
                desired_end_row,
                row_count,
            } => write!(
                formatter,
                "Cannot resize the note at row {source_row} to end at {desired_end_row} (pattern rows 1..={row_count})."
            ),
            Self::MoveOutOfBounds {
                source_row,
                target_row,
                row_count,
            } => write!(
                formatter,
                "Cannot move the note from row {source_row} to row {target_row}; pattern rows are 0..{}.",
                row_count.saturating_sub(1)
            ),
            Self::TrailingStopOutOfBounds {
                source_row,
                target_row,
            } => write!(
                formatter,
                "Cannot move the note from row {source_row} to row {target_row} without pushing its end past the pattern or next note."
            ),
            Self::UnsupportedNote { row } => {
                write!(
                    formatter,
                    "The note at row {row} cannot be edited on this channel."
                )
            }
        }
    }
}

impl std::error::Error for PianoRollError {}

/// One non-stop note span derived from canonical pattern rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteBlock {
    /// Inclusive onset row.
    pub onset_row: u32,
    /// Exclusive end row (next note event or pattern end).
    pub end_row: u32,
    /// Canonical note value.
    pub value: NoteValue,
    /// Channel pitch (MIDI note) or period/rate index.
    pub pitch: u8,
    /// Canonical articulation.
    pub articulation: Articulation,
}

impl NoteBlock {
    /// Graphical duration in pattern rows.
    pub fn duration_rows(&self) -> u32 {
        self.end_row.saturating_sub(self.onset_row)
    }
}

/// Which note edge is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteDragKind {
    /// Move the note onset horizontally and/or vertically.
    Move,
    /// Resize the trailing note span.
    Resize,
}

/// In-progress note drag state owned by the GUI.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteDragState {
    /// Pattern containing the dragged note.
    pub pattern: PatternId,
    /// Onset row when the drag began.
    pub source_row: u32,
    /// Pitch/period index when the drag began.
    pub source_pitch: u8,
    /// Current exclusive end row when the drag began.
    pub end_row: u32,
    /// Move or resize.
    pub kind: NoteDragKind,
    /// Total horizontal drag delta in points.
    pub delta_x: f32,
    /// Total vertical drag delta in points.
    pub delta_y: f32,
}

/// Piano-roll selection, zoom, scroll, and drag state.
#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollState {
    /// Selected note onset row in the active pattern.
    pub selected_note_row: Option<u32>,
    /// Pattern that owns the selected onset row.
    pub selected_note_pattern: Option<PatternId>,
    /// Zoom multiplier applied to row width and pitch height.
    pub zoom: f32,
    /// Request the initial useful pitch range on the next frame.
    pub pending_initial_scroll: bool,
    /// Last horizontal scroll offset, used to keep the timeline aligned.
    pub horizontal_scroll_offset: f32,
    /// Active note drag, if any.
    pub drag: Option<NoteDragState>,
}

impl Default for PianoRollState {
    fn default() -> Self {
        Self::new()
    }
}

impl PianoRollState {
    /// Create piano-roll state with the default zoom and no selection.
    pub fn new() -> Self {
        Self {
            selected_note_row: None,
            selected_note_pattern: None,
            zoom: 1.0,
            pending_initial_scroll: true,
            horizontal_scroll_offset: 0.0,
            drag: None,
        }
    }

    /// Current row width in points.
    pub fn row_width(&self) -> f32 {
        BASE_ROW_WIDTH * self.zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Current pitch row height in points.
    pub fn pitch_height(&self) -> f32 {
        BASE_PITCH_HEIGHT * self.zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Clear note selection and any in-progress drag.
    pub fn clear_selection(&mut self) {
        self.selected_note_row = None;
        self.selected_note_pattern = None;
        self.drag = None;
    }

    /// Reset view-local state after opening a different package.
    pub fn reset_for_open(&mut self) {
        self.clear_selection();
        self.zoom = 1.0;
        self.pending_initial_scroll = true;
        self.horizontal_scroll_offset = 0.0;
    }

    /// Select a note onset explicitly, if it exists in the active pattern.
    pub fn select_note(&mut self, pattern: PatternId, row: u32) {
        self.selected_note_pattern = Some(pattern);
        self.selected_note_row = Some(row);
    }

    /// Ensure the selection/drag resolves inside the current active pattern.
    pub fn sync_to_project(&mut self, tracker: &TrackerState, project: &Project) {
        let pattern = tracker.selected_channel_pattern(project);
        let pattern_id = pattern.map(|pattern| pattern.id);
        if self.selected_note_pattern != pattern_id {
            self.selected_note_pattern = pattern_id;
            self.selected_note_row = None;
        }
        if let Some(row) = self.selected_note_row {
            let valid = pattern
                .and_then(|pattern| note_event_at(pattern, row))
                .is_some_and(|event| !is_stop_value(&event.value));
            if !valid {
                self.selected_note_row = None;
            }
        }
        let drag_invalid = self.drag.as_ref().is_some_and(|drag| {
            pattern_id != Some(drag.pattern)
                || pattern
                    .and_then(|pattern| note_event_at(pattern, drag.source_row))
                    .is_none_or(|event| is_stop_value(&event.value))
        });
        if drag_invalid {
            self.drag = None;
        }
    }

    /// Selected derived block for the current active pattern, if any.
    pub fn selected_block(&self, tracker: &TrackerState, project: &Project) -> Option<NoteBlock> {
        let pattern = tracker.selected_channel_pattern(project)?;
        let row = self.selected_note_row?;
        if self
            .selected_note_pattern
            .is_some_and(|pattern_id| pattern_id != pattern.id)
        {
            return None;
        }
        derive_note_blocks(pattern)
            .into_iter()
            .find(|block| block.onset_row == row)
    }

    /// Textual description of the current piano-roll selection.
    pub fn selected_note_summary(&self, tracker: &TrackerState, project: &Project) -> String {
        let pattern = tracker.selected_channel_pattern(project);
        let Some(pattern) = pattern else {
            return "No pattern is assigned to the active channel cell.".to_owned();
        };
        let Some(block) = self.selected_block(tracker, project) else {
            return "No note selected. Click a note block to edit it.".to_owned();
        };
        let articulation = if block.articulation == Articulation::Legato {
            " legato"
        } else {
            ""
        };
        format!(
            "Selected note: {}{} at row {:04}, duration {} row(s) (rows {:04}..{:04}) in {} pattern #{} {}",
            pitch_label(pattern.channel, block.pitch),
            articulation,
            block.onset_row,
            block.duration_rows(),
            block.onset_row,
            block.end_row,
            tracker::channel_full_name(pattern.channel),
            pattern.id.0,
            pattern.name
        )
    }

    /// Insert a note at a pattern row and channel pitch/period index.
    pub fn insert_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        pitch: u8,
        row: u32,
    ) -> bool {
        self.execute(editor, tracker, PianoRollAction::Insert { row, pitch })
    }

    /// Move the selected note by whole-row and pitch/period steps.
    pub fn move_selected_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        row_delta: i32,
        pitch_delta: i32,
    ) -> bool {
        self.execute(
            editor,
            tracker,
            PianoRollAction::MoveSelected {
                row_delta,
                pitch_delta,
            },
        )
    }

    /// Change the selected note's exclusive end row by a delta.
    pub fn resize_selected_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        end_delta: i32,
    ) -> bool {
        self.execute(
            editor,
            tracker,
            PianoRollAction::ResizeSelected { end_delta },
        )
    }

    /// Resize the selected note to an explicit exclusive end row.
    pub fn resize_selected_note_to(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        end_row: u32,
    ) -> bool {
        self.execute(
            editor,
            tracker,
            PianoRollAction::ResizeSelectedTo { end_row },
        )
    }

    /// Delete the selected note and any trailing stop event owned by its span.
    pub fn delete_selected_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
    ) -> bool {
        self.execute(editor, tracker, PianoRollAction::DeleteSelected)
    }

    /// Copy the selected derived note block (including duration/events) into
    /// the shared pattern clipboard.
    pub fn copy_selected_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
    ) -> bool {
        let result = {
            let Some(project) = editor.project() else {
                return report_error(editor, PianoRollError::NoProject);
            };
            let Some(pattern) = tracker.selected_channel_pattern(project) else {
                return report_error(editor, PianoRollError::NoActivePattern);
            };
            let Some(row) = self.selected_note_row else {
                return report_error(editor, PianoRollError::NoNoteSelected);
            };
            clipboard::copy_note_block(project, pattern.id, row)
        };
        match result {
            Ok(clipboard) => {
                let rows = clipboard.span_rows;
                tracker.clipboard = Some(clipboard);
                editor.report_ui_info(format!("Copied note ({rows} row(s))."));
                true
            }
            Err(error) => {
                editor.report_ui_error(format!("Copy note failed: {error}"));
                false
            }
        }
    }

    /// Cut the selected derived note block through an atomic domain command.
    pub fn cut_selected_note(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
    ) -> bool {
        let result = {
            let Some(project) = editor.project() else {
                return report_error(editor, PianoRollError::NoProject);
            };
            let Some(pattern) = tracker.selected_channel_pattern(project) else {
                return report_error(editor, PianoRollError::NoActivePattern);
            };
            let Some(row) = self.selected_note_row else {
                return report_error(editor, PianoRollError::NoNoteSelected);
            };
            clipboard::plan_cut_note_block(project, pattern.id, row)
        };
        match result {
            Ok((clipboard, command)) => {
                if let Some(command) = command
                    && let Err(error) = editor.apply(command)
                {
                    editor.report_ui_error(format!("Cut note failed: {error}"));
                    return false;
                }
                let rows = clipboard.span_rows;
                tracker.clipboard = Some(clipboard);
                self.selected_note_row = None;
                self.sync_after_command(editor, tracker);
                editor.report_ui_info(format!("Cut note ({rows} row(s))."));
                true
            }
            Err(error) => {
                editor.report_ui_error(format!("Cut note failed: {error}"));
                false
            }
        }
    }

    /// Paste clipboard content at the selected note row (or tracker row if no
    /// note is selected).
    pub fn paste_clipboard(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
    ) -> bool {
        let Some(clipboard) = tracker.clipboard.clone() else {
            editor.report_ui_error("Clipboard is empty.");
            return false;
        };
        let dest_row = self.selected_note_row.unwrap_or(tracker.selection.row);
        let Some((pattern_id, planned)) = ({
            let Some(project) = editor.project() else {
                return report_error(editor, PianoRollError::NoProject);
            };
            let Some(pattern) = tracker.selected_channel_pattern(project) else {
                return report_error(editor, PianoRollError::NoActivePattern);
            };
            let pattern_id = pattern.id;
            match clipboard::plan_paste(project, pattern_id, dest_row, &clipboard) {
                Ok(command) => Some((pattern_id, command)),
                Err(error) => {
                    editor.report_ui_error(format!("Paste failed: {error}"));
                    None
                }
            }
        }) else {
            return false;
        };
        match planned {
            Some(command) => match editor.apply(command) {
                Ok(_) => {
                    self.selected_note_pattern = Some(pattern_id);
                    self.selected_note_row = clipboard
                        .rows
                        .first()
                        .filter(|row| row.note.is_some())
                        .map(|_| dest_row);
                    tracker.selection.row = dest_row;
                    tracker.selection.field = CellField::Note;
                    self.sync_after_command(editor, tracker);
                    editor.report_ui_info(format!(
                        "Pasted {} row(s) at row {}.",
                        clipboard.span_rows, dest_row
                    ));
                    true
                }
                Err(error) => {
                    editor.report_ui_error(format!("Paste failed: {error}"));
                    false
                }
            },
            None => false,
        }
    }

    /// Assign an existing pattern to the active order cell.
    pub fn assign_pattern(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        pattern: PatternId,
    ) -> bool {
        self.execute(editor, tracker, PianoRollAction::AssignPattern(pattern))
    }

    fn execute(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        action: PianoRollAction,
    ) -> bool {
        match action {
            PianoRollAction::CopySelectedNote => self.copy_selected_note(editor, tracker),
            PianoRollAction::CutSelectedNote => self.cut_selected_note(editor, tracker),
            PianoRollAction::PasteClipboard => self.paste_clipboard(editor, tracker),
            PianoRollAction::AssignPattern(pattern) => {
                let result = {
                    let Some(project) = editor.project() else {
                        return report_error(editor, PianoRollError::NoProject);
                    };
                    let Some(order) = tracker.selected_order(project) else {
                        return report_error(editor, PianoRollError::NoActivePattern);
                    };
                    let channel = tracker.selection.channel;
                    let current = order.order.cells[channel.index()];
                    if current == Some(pattern) {
                        return false;
                    }
                    Ok(DomainCommand::SetOrderPattern {
                        song: order.song.id,
                        section: order.section.id,
                        order: order.order_index,
                        channel,
                        pattern: Some(pattern),
                    })
                };
                match result {
                    Ok(command) => match editor.apply(command) {
                        Ok(_) => {
                            self.clear_selection();
                            self.sync_after_command(editor, tracker);
                            true
                        }
                        Err(_) => false,
                    },
                    Err(error) => report_error(editor, error),
                }
            }
            PianoRollAction::Insert { row, pitch } => {
                let result = with_active_pattern(editor, tracker, |pattern| {
                    let command = plan_insert_note(pattern, row, pitch)?;
                    Ok((pattern.id, command))
                });
                match result {
                    Ok((pattern_id, command)) => match editor.apply(command) {
                        Ok(_) => {
                            self.selected_note_pattern = Some(pattern_id);
                            self.selected_note_row = Some(row);
                            tracker.selection.row = row;
                            tracker.selection.field = CellField::Note;
                            self.sync_after_command(editor, tracker);
                            true
                        }
                        Err(_) => false,
                    },
                    Err(error) => report_error(editor, error),
                }
            }
            PianoRollAction::DeleteSelected => {
                let Some(source_row) = self.selected_note_row else {
                    return report_error(editor, PianoRollError::NoNoteSelected);
                };
                let result = with_active_pattern(editor, tracker, |pattern| {
                    let command = plan_delete_note(pattern, source_row)?;
                    Ok((pattern.id, command))
                });
                match result {
                    Ok((pattern_id, command)) => match editor.apply(command) {
                        Ok(_) => {
                            self.selected_note_pattern = Some(pattern_id);
                            self.selected_note_row = None;
                            self.sync_after_command(editor, tracker);
                            true
                        }
                        Err(_) => false,
                    },
                    Err(error) => report_error(editor, error),
                }
            }
            PianoRollAction::MoveSelected {
                row_delta,
                pitch_delta,
            } => {
                let Some(source_row) = self.selected_note_row else {
                    return report_error(editor, PianoRollError::NoNoteSelected);
                };
                let result = with_active_pattern(editor, tracker, |pattern| {
                    let Some(event) = note_event_at(pattern, source_row) else {
                        return Err(PianoRollError::NoNoteAtRow { row: source_row });
                    };
                    if is_stop_value(&event.value) {
                        return Err(PianoRollError::NoNoteAtRow { row: source_row });
                    }
                    let source_pitch = pitch_index_of(&event.value)
                        .ok_or(PianoRollError::UnsupportedNote { row: source_row })?;
                    let target_row_i = i64::from(source_row) + i64::from(row_delta);
                    if target_row_i < 0 || target_row_i >= i64::from(pattern.row_count) {
                        return Err(PianoRollError::MoveOutOfBounds {
                            source_row,
                            target_row: target_row_i,
                            row_count: pattern.row_count,
                        });
                    }
                    let target_row = target_row_i as u32;
                    let target_pitch_i = i64::from(source_pitch) + i64::from(pitch_delta);
                    let max_pitch = i64::from(pitch_row_count(pattern.channel).saturating_sub(1));
                    if target_pitch_i < 0 || target_pitch_i > max_pitch {
                        return Err(PianoRollError::PitchOutOfRange {
                            channel: pattern.channel,
                            pitch: target_pitch_i.clamp(0, i64::from(u8::MAX)) as u8,
                        });
                    }
                    let target_pitch = target_pitch_i as u8;
                    let command = plan_move_note(pattern, source_row, target_row, target_pitch)?;
                    Ok(command.map(|command| (pattern.id, command, target_row)))
                });
                match result {
                    Ok(Some((pattern_id, command, target_row))) => match editor.apply(command) {
                        Ok(_) => {
                            self.selected_note_pattern = Some(pattern_id);
                            self.selected_note_row = Some(target_row);
                            tracker.selection.row = target_row;
                            tracker.selection.field = CellField::Note;
                            self.sync_after_command(editor, tracker);
                            true
                        }
                        Err(_) => false,
                    },
                    Ok(None) => false,
                    Err(error) => report_error(editor, error),
                }
            }
            PianoRollAction::ResizeSelected { end_delta } => {
                let Some(source_row) = self.selected_note_row else {
                    return report_error(editor, PianoRollError::NoNoteSelected);
                };
                let result = with_active_pattern(editor, tracker, |pattern| {
                    let block = derive_note_blocks(pattern)
                        .into_iter()
                        .find(|block| block.onset_row == source_row)
                        .ok_or(PianoRollError::NoNoteAtRow { row: source_row })?;
                    let desired = i64::from(block.end_row) + i64::from(end_delta);
                    let desired =
                        desired.clamp(i64::from(source_row) + 1, i64::from(pattern.row_count));
                    let command = plan_resize_note(pattern, source_row, desired as u32)?;
                    Ok(command.map(|command| (pattern.id, command)))
                });
                self.finish_resize(editor, tracker, result)
            }
            PianoRollAction::ResizeSelectedTo { end_row } => {
                let Some(source_row) = self.selected_note_row else {
                    return report_error(editor, PianoRollError::NoNoteSelected);
                };
                let result = with_active_pattern(editor, tracker, |pattern| {
                    let desired = i64::from(end_row)
                        .clamp(i64::from(source_row) + 1, i64::from(pattern.row_count))
                        as u32;
                    let command = plan_resize_note(pattern, source_row, desired)?;
                    Ok(command.map(|command| (pattern.id, command)))
                });
                self.finish_resize(editor, tracker, result)
            }
        }
    }

    fn finish_resize(
        &mut self,
        editor: &mut EditorState,
        tracker: &mut TrackerState,
        result: Result<Option<(PatternId, DomainCommand)>, PianoRollError>,
    ) -> bool {
        match result {
            Ok(Some((pattern_id, command))) => match editor.apply(command) {
                Ok(_) => {
                    self.selected_note_pattern = Some(pattern_id);
                    self.sync_after_command(editor, tracker);
                    true
                }
                Err(_) => false,
            },
            Ok(None) => false,
            Err(error) => report_error(editor, error),
        }
    }

    fn sync_after_command(&mut self, editor: &EditorState, tracker: &mut TrackerState) {
        if let Some(project) = editor.project() {
            tracker.sync_to_project(project);
            self.sync_to_project(tracker, project);
        }
    }
}

fn report_error(editor: &mut EditorState, error: PianoRollError) -> bool {
    editor.report_ui_error(error.to_string());
    false
}

fn with_active_pattern<T>(
    editor: &EditorState,
    tracker: &TrackerState,
    plan: impl FnOnce(&Pattern) -> Result<T, PianoRollError>,
) -> Result<T, PianoRollError> {
    let Some(project) = editor.project() else {
        return Err(PianoRollError::NoProject);
    };
    let Some(pattern) = tracker.selected_channel_pattern(project) else {
        return Err(PianoRollError::NoActivePattern);
    };
    plan(pattern)
}

enum PianoRollAction {
    Insert { row: u32, pitch: u8 },
    MoveSelected { row_delta: i32, pitch_delta: i32 },
    ResizeSelected { end_delta: i32 },
    ResizeSelectedTo { end_row: u32 },
    DeleteSelected,
    CopySelectedNote,
    CutSelectedNote,
    PasteClipboard,
    AssignPattern(PatternId),
}

/// Whether a canonical value is an explicit stop event.
pub fn is_stop_value(value: &NoteValue) -> bool {
    matches!(value, NoteValue::Cut | NoteValue::Release)
}

/// Supported pitch/period index range for a channel.
pub fn pitch_range(channel: Channel) -> RangeInclusive<u8> {
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => 0..=127,
        Channel::Noise | Channel::Dmc => 0..=15,
    }
}

/// Number of pitch/period rows for a channel.
pub fn pitch_row_count(channel: Channel) -> u8 {
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => CHROMATIC_PITCH_ROWS,
        Channel::Noise | Channel::Dmc => PERIOD_PITCH_ROWS,
    }
}

/// Convert a channel pitch/period index to a canonical note value.
pub fn pitch_value(channel: Channel, pitch: u8) -> Result<NoteValue, PianoRollError> {
    if !pitch_range(channel).contains(&pitch) {
        return Err(PianoRollError::PitchOutOfRange { channel, pitch });
    }
    Ok(match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => NoteValue::Chromatic {
            midi: nes_domain::MidiNote(pitch),
        },
        Channel::Noise => NoteValue::Noise {
            period: nes_domain::PeriodIndex(pitch),
        },
        Channel::Dmc => NoteValue::Dmc {
            rate: nes_domain::PeriodIndex(pitch),
        },
    })
}

/// Channel pitch/period index for a non-stop note value.
pub fn pitch_index_of(value: &NoteValue) -> Option<u8> {
    match value {
        NoteValue::Chromatic { midi } => Some(midi.0),
        NoteValue::Noise { period } => Some(period.0),
        NoteValue::Dmc { rate } => Some(rate.0),
        NoteValue::Cut | NoteValue::Release => None,
    }
}

/// Display label for one channel pitch/period row.
pub fn pitch_label(channel: Channel, pitch: u8) -> String {
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => chromatic_pitch_label(pitch),
        Channel::Noise => format!("P{pitch:02}"),
        Channel::Dmc => format!("R{pitch:02}"),
    }
}

/// Compact chromatic note name with octave, e.g. `C4` or `C#4`.
pub fn chromatic_pitch_label(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(midi / 12) - 1;
    format!("{}{octave}", NAMES[(midi % 12) as usize])
}

fn pitch_axis_title(channel: Channel) -> &'static str {
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => "Pitch",
        Channel::Noise => "Noise period",
        Channel::Dmc => "DMC rate",
    }
}

fn is_black_key(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

/// Derive all non-stop note spans from a canonical pattern.
pub fn derive_note_blocks(pattern: &Pattern) -> Vec<NoteBlock> {
    let events: Vec<(u32, &NoteEvent)> = pattern
        .rows
        .iter()
        .filter_map(|row| row.note.as_ref().map(|event| (row.row.0, event)))
        .collect();
    let mut blocks = Vec::new();
    for (index, (row, event)) in events.iter().enumerate() {
        if is_stop_value(&event.value) {
            continue;
        }
        let Some(pitch) = pitch_index_of(&event.value) else {
            continue;
        };
        let end_row = events
            .get(index + 1)
            .map(|(next, _)| *next)
            .unwrap_or(pattern.row_count);
        if end_row <= *row {
            continue;
        }
        blocks.push(NoteBlock {
            onset_row: *row,
            end_row,
            value: event.value.clone(),
            pitch,
            articulation: event.articulation,
        });
    }
    blocks
}

fn note_event_at(pattern: &Pattern, row: u32) -> Option<&NoteEvent> {
    pattern
        .rows
        .binary_search_by_key(&row, |stored| stored.row.0)
        .ok()
        .and_then(|index| pattern.rows[index].note.as_ref())
}

fn next_non_stop_note_row(pattern: &Pattern, after_row: u32) -> Option<u32> {
    pattern.rows.iter().find_map(|row| {
        (row.row.0 > after_row)
            .then_some(row.note.as_ref())
            .flatten()
            .filter(|event| !is_stop_value(&event.value))
            .map(|_| row.row.0)
    })
}

fn stop_rows_between(pattern: &Pattern, after_row: u32, before_row: u32) -> Vec<(u32, NoteValue)> {
    pattern
        .rows
        .iter()
        .filter(|row| row.row.0 > after_row && row.row.0 < before_row)
        .filter_map(|row| {
            row.note.as_ref().and_then(|event| {
                is_stop_value(&event.value).then(|| (row.row.0, event.value.clone()))
            })
        })
        .collect()
}

/// Plan a note insertion through `SetNote`.
pub fn plan_insert_note(
    pattern: &Pattern,
    row: u32,
    pitch: u8,
) -> Result<DomainCommand, PianoRollError> {
    if row >= pattern.row_count {
        return Err(PianoRollError::RowOutOfRange {
            row,
            row_count: pattern.row_count,
        });
    }
    let value = pitch_value(pattern.channel, pitch)?;
    if note_event_at(pattern, row).is_some() {
        return Err(PianoRollError::RowOccupied { row });
    }
    Ok(DomainCommand::SetNote {
        pattern: pattern.id,
        row: RowIndex(row),
        note: Some(NoteEvent {
            value,
            articulation: Articulation::Normal,
        }),
    })
}

/// Plan a note deletion through `SetNote` (including its trailing stops).
pub fn plan_delete_note(pattern: &Pattern, row: u32) -> Result<DomainCommand, PianoRollError> {
    if row >= pattern.row_count {
        return Err(PianoRollError::RowOutOfRange {
            row,
            row_count: pattern.row_count,
        });
    }
    let Some(event) = note_event_at(pattern, row) else {
        return Err(PianoRollError::NoNoteAtRow { row });
    };
    if is_stop_value(&event.value) {
        return Err(PianoRollError::NoNoteAtRow { row });
    }
    let next_non_stop = next_non_stop_note_row(pattern, row).unwrap_or(pattern.row_count);
    let stops = stop_rows_between(pattern, row, next_non_stop);
    let mut commands = Vec::new();
    for (stop_row, _) in stops {
        commands.push(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(stop_row),
            note: None,
        });
    }
    commands.push(DomainCommand::SetNote {
        pattern: pattern.id,
        row: RowIndex(row),
        note: None,
    });
    Ok(match commands.len() {
        1 => commands.pop().expect("one command"),
        _ => DomainCommand::Batch {
            label: "Delete note".to_owned(),
            commands,
        },
    })
}

/// Plan a note move through `SetNote`/`Batch`, moving trailing stops with it.
pub fn plan_move_note(
    pattern: &Pattern,
    source_row: u32,
    target_row: u32,
    target_pitch: u8,
) -> Result<Option<DomainCommand>, PianoRollError> {
    if source_row >= pattern.row_count {
        return Err(PianoRollError::RowOutOfRange {
            row: source_row,
            row_count: pattern.row_count,
        });
    }
    if target_row >= pattern.row_count {
        return Err(PianoRollError::RowOutOfRange {
            row: target_row,
            row_count: pattern.row_count,
        });
    }
    let Some(source_event) = note_event_at(pattern, source_row) else {
        return Err(PianoRollError::NoNoteAtRow { row: source_row });
    };
    if is_stop_value(&source_event.value) {
        return Err(PianoRollError::NoNoteAtRow { row: source_row });
    }
    let new_value = pitch_value(pattern.channel, target_pitch)?;
    if target_row == source_row {
        if new_value == source_event.value {
            return Ok(None);
        }
        return Ok(Some(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(source_row),
            note: Some(NoteEvent {
                value: new_value,
                articulation: source_event.articulation,
            }),
        }));
    }

    let next_non_stop = next_non_stop_note_row(pattern, source_row).unwrap_or(pattern.row_count);
    let stops = stop_rows_between(pattern, source_row, next_non_stop);
    let delta = i64::from(target_row) - i64::from(source_row);
    let mut removed_rows = vec![source_row];
    let mut moved_stops = Vec::new();
    for (stop_row, stop_value) in &stops {
        removed_rows.push(*stop_row);
        let new_stop = i64::from(*stop_row) + delta;
        if new_stop <= i64::from(target_row) || new_stop > i64::from(next_non_stop) {
            return Err(PianoRollError::TrailingStopOutOfBounds {
                source_row,
                target_row,
            });
        }
        if new_stop == i64::from(next_non_stop) {
            continue;
        }
        if new_stop < 0 || new_stop >= i64::from(pattern.row_count) {
            return Err(PianoRollError::TrailingStopOutOfBounds {
                source_row,
                target_row,
            });
        }
        moved_stops.push((new_stop as u32, stop_value.clone()));
    }

    let mut added_rows: Vec<u32> = vec![target_row];
    added_rows.extend(moved_stops.iter().map(|(row, _)| *row));
    added_rows.sort_unstable();
    for pair in added_rows.windows(2) {
        if pair[0] == pair[1] {
            return Err(PianoRollError::TrailingStopOutOfBounds {
                source_row,
                target_row,
            });
        }
    }
    for row in &pattern.rows {
        if row.note.is_none() || removed_rows.contains(&row.row.0) {
            continue;
        }
        if added_rows.contains(&row.row.0) {
            return Err(PianoRollError::RowOccupied { row: row.row.0 });
        }
    }

    let mut clear_rows = removed_rows;
    clear_rows.sort_unstable();
    clear_rows.dedup();
    let mut commands = Vec::new();
    for clear_row in clear_rows {
        commands.push(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(clear_row),
            note: None,
        });
    }
    commands.push(DomainCommand::SetNote {
        pattern: pattern.id,
        row: RowIndex(target_row),
        note: Some(NoteEvent {
            value: new_value,
            articulation: source_event.articulation,
        }),
    });
    for (row, value) in moved_stops {
        commands.push(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(row),
            note: Some(NoteEvent {
                value,
                articulation: Articulation::Normal,
            }),
        });
    }
    Ok(Some(DomainCommand::Batch {
        label: "Move note".to_owned(),
        commands,
    }))
}

/// Plan a note resize by inserting, moving, or clearing explicit stop events.
pub fn plan_resize_note(
    pattern: &Pattern,
    source_row: u32,
    desired_end_row: u32,
) -> Result<Option<DomainCommand>, PianoRollError> {
    if source_row >= pattern.row_count {
        return Err(PianoRollError::RowOutOfRange {
            row: source_row,
            row_count: pattern.row_count,
        });
    }
    let Some(source_event) = note_event_at(pattern, source_row) else {
        return Err(PianoRollError::NoNoteAtRow { row: source_row });
    };
    if is_stop_value(&source_event.value) {
        return Err(PianoRollError::NoNoteAtRow { row: source_row });
    }
    if desired_end_row <= source_row || desired_end_row > pattern.row_count {
        return Err(PianoRollError::ResizeOutOfBounds {
            source_row,
            desired_end_row,
            row_count: pattern.row_count,
        });
    }
    let next_non_stop = next_non_stop_note_row(pattern, source_row).unwrap_or(pattern.row_count);
    let max_end = next_non_stop.min(pattern.row_count);
    let desired = desired_end_row
        .min(max_end)
        .max(source_row.saturating_add(1));
    let stops = stop_rows_between(pattern, source_row, max_end);
    let stop_value = stops
        .first()
        .map(|(_, value)| value.clone())
        .unwrap_or(DEFAULT_NOTE_VALUE);

    let mut commands = Vec::new();
    for (stop_row, _) in &stops {
        if *stop_row != desired {
            commands.push(DomainCommand::SetNote {
                pattern: pattern.id,
                row: RowIndex(*stop_row),
                note: None,
            });
        }
    }
    if desired < max_end && note_event_at(pattern, desired).is_none() {
        commands.push(DomainCommand::SetNote {
            pattern: pattern.id,
            row: RowIndex(desired),
            note: Some(NoteEvent {
                value: stop_value,
                articulation: Articulation::Normal,
            }),
        });
    }
    Ok(match commands.len() {
        0 => None,
        1 => commands.pop(),
        _ => Some(DomainCommand::Batch {
            label: "Resize note".to_owned(),
            commands,
        }),
    })
}

pub(crate) fn note_block_id(pattern: PatternId, row: u32) -> Id {
    Id::unique(("chipcomposer_beta_piano_roll_note", pattern.0, row))
}

fn piano_roll_key_id(channel: Channel, pitch: u8) -> Id {
    Id::unique(("chipcomposer_beta_piano_roll_key", channel.index(), pitch))
}

struct Palette {
    header_bg: Color32,
    keyboard_bg: Color32,
    white_key: Color32,
    black_key: Color32,
    white_key_text: Color32,
    black_key_text: Color32,
    grid_bg: Color32,
    grid_black_row: Color32,
    grid_line: Color32,
    beat_line: Color32,
    measure_line: Color32,
    text: Color32,
    muted_text: Color32,
    focus: Color32,
    block_border: Color32,
    handle: Color32,
}

impl Palette {
    fn new(high_contrast: bool) -> Self {
        if high_contrast {
            Self {
                header_bg: Color32::BLACK,
                keyboard_bg: Color32::BLACK,
                white_key: Color32::from_gray(235),
                black_key: Color32::from_gray(45),
                white_key_text: Color32::BLACK,
                black_key_text: Color32::WHITE,
                grid_bg: Color32::BLACK,
                grid_black_row: Color32::from_gray(16),
                grid_line: Color32::from_gray(70),
                beat_line: Color32::from_gray(130),
                measure_line: Color32::WHITE,
                text: Color32::WHITE,
                muted_text: Color32::from_gray(210),
                focus: Color32::from_rgb(0xFF, 0xEE, 0x00),
                block_border: Color32::WHITE,
                handle: Color32::WHITE,
            }
        } else {
            Self {
                header_bg: Color32::from_rgb(0x10, 0x14, 0x1A),
                keyboard_bg: Color32::from_rgb(0x12, 0x16, 0x1D),
                white_key: Color32::from_rgb(0xE8, 0xEC, 0xF2),
                black_key: Color32::from_rgb(0x22, 0x28, 0x33),
                white_key_text: Color32::from_rgb(0x10, 0x14, 0x1A),
                black_key_text: Color32::from_rgb(0xD5, 0xDB, 0xE3),
                grid_bg: Color32::from_rgb(0x16, 0x1B, 0x22),
                grid_black_row: Color32::from_rgb(0x12, 0x16, 0x1C),
                grid_line: Color32::from_rgb(0x2A, 0x32, 0x3D),
                beat_line: Color32::from_rgb(0x4A, 0x55, 0x64),
                measure_line: Color32::from_rgb(0x93, 0xC5, 0xFD),
                text: Color32::from_rgb(0xE5, 0xE7, 0xEB),
                muted_text: Color32::from_rgb(0x8B, 0x93, 0x9E),
                focus: Color32::from_rgb(0x93, 0xC5, 0xFD),
                block_border: Color32::from_rgb(0x0B, 0x0E, 0x12),
                handle: Color32::from_rgb(0xF8, 0xFA, 0xFC),
            }
        }
    }
}

fn block_rect(
    grid_rect: Rect,
    row_width: f32,
    pitch_height: f32,
    pitch_count: u8,
    block: &NoteBlock,
) -> Rect {
    let x = grid_rect.left() + block.onset_row as f32 * row_width;
    let visual_row = i32::from(pitch_count) - 1 - i32::from(block.pitch);
    let y = grid_rect.top() + visual_row.max(0) as f32 * pitch_height;
    let width = (block.duration_rows().max(1) as f32) * row_width;
    Rect::from_min_size(pos2(x, y), vec2(width, pitch_height))
}

/// Render the interactive piano-roll panel.
pub fn show_piano_roll(
    ui: &mut Ui,
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    high_contrast: bool,
) {
    let palette = Palette::new(high_contrast);
    ui.strong("Piano roll");
    ui.small(
        "Click empty grid to insert; click/drag notes to select, move, or resize. Use transport controls to compile and preview.",
    );
    if editor.project().is_none() {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    }

    let mut pending_action: Option<PianoRollAction> = None;
    {
        let Some(project) = editor.project() else {
            return;
        };

        ui.horizontal_wrapped(|ui| {
            ui.label("Active channel:");
            let current = tracker.selection.channel;
            for channel in Channel::ALL {
                if ui
                    .selectable_label(
                        channel == current,
                        format!(
                            "{} {}",
                            tracker::channel_short_code(channel),
                            tracker::channel_full_name(channel)
                        ),
                    )
                    .clicked()
                    && channel != current
                {
                    tracker.selection.channel = channel;
                    tracker.selection.field = CellField::Note;
                    tracker.entry = None;
                    piano_roll.clear_selection();
                    piano_roll.pending_initial_scroll = true;
                    piano_roll.horizontal_scroll_offset = 0.0;
                }
            }
        });
        piano_roll.sync_to_project(tracker, project);

        let Some(order) = tracker.selected_order(project) else {
            ui.label("The active project has no selectable song/section/order row.");
            return;
        };
        let channel = tracker.selection.channel;
        let pattern = order.order.cells[channel.index()]
            .and_then(|id| project.patterns.iter().find(|pattern| pattern.id == id));

        ui.label(
            RichText::new(format!(
                "Song: {} | Section: {} | Order {:02} | Channel: {} {}",
                order.song.name,
                order.section.name,
                order.order_index,
                tracker::channel_short_code(channel),
                tracker::channel_full_name(channel)
            ))
            .monospace(),
        );

        let reuse_count = pattern
            .map(|pattern| {
                project
                    .songs
                    .iter()
                    .flat_map(|song| &song.sections)
                    .flat_map(|section| &section.orders)
                    .filter(|order| order.cells.contains(&Some(pattern.id)))
                    .count()
            })
            .unwrap_or(0);
        let pattern_label = match pattern {
            Some(pattern) => format!(
                "Active pattern: #{} {} ({} rows, {} reuse{})",
                pattern.id.0,
                pattern.name,
                pattern.row_count,
                reuse_count,
                if reuse_count == 1 { "" } else { "s" }
            ),
            None => "Active pattern: none assigned".to_owned(),
        };
        ui.label(
            RichText::new(pattern_label)
                .monospace()
                .color(tracker::channel_color(channel)),
        );

        let channel_patterns: Vec<&Pattern> = project
            .patterns
            .iter()
            .filter(|candidate| candidate.channel == channel)
            .collect();
        if channel_patterns.is_empty() {
            ui.small(format!(
                "No patterns exist for {} yet; create one in the Arrangement panel.",
                tracker::channel_full_name(channel)
            ));
        } else {
            let current_id = pattern.map(|pattern| pattern.id);
            if channel_patterns.len() <= 6 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Assign pattern to active cell:");
                    for candidate in &channel_patterns {
                        let selected = current_id == Some(candidate.id);
                        if ui
                            .selectable_label(
                                selected,
                                format!("Assign pattern #{} {}", candidate.id.0, candidate.name),
                            )
                            .clicked()
                            && !selected
                        {
                            pending_action = Some(PianoRollAction::AssignPattern(candidate.id));
                        }
                    }
                });
            } else {
                // Keep large pattern catalogs bounded: only visible rows create
                // interactive widgets.
                ui.label("Assign pattern to active cell:");
                ui.spacing_mut().item_spacing.y = 0.0;
                let row_height = 20.0;
                egui::ScrollArea::vertical()
                    .id_salt("chipcomposer_beta_piano_roll_pattern_assign")
                    .max_height(140.0)
                    .show_rows(ui, row_height, channel_patterns.len(), |ui, range| {
                        for index in range {
                            let candidate = channel_patterns[index];
                            let selected = current_id == Some(candidate.id);
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_height),
                                Sense::hover(),
                            );
                            let mut child = ui.new_child(
                                UiBuilder::new()
                                    .max_rect(rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            if child
                                .selectable_label(
                                    selected,
                                    format!(
                                        "Assign pattern #{} {}",
                                        candidate.id.0, candidate.name
                                    ),
                                )
                                .clicked()
                                && !selected
                            {
                                pending_action = Some(PianoRollAction::AssignPattern(candidate.id));
                            }
                        }
                    });
            }
        }

        match pattern {
            Some(pattern) => {
                show_pattern_grid(
                    ui,
                    tracker,
                    piano_roll,
                    pattern,
                    project,
                    &order,
                    &palette,
                    &mut pending_action,
                );
            }
            None => {
                ui.label(
                    "No pattern is assigned to the active channel/order cell. Assign one above or in the Arrangement panel.",
                );
            }
        }
    }

    if let Some(action) = pending_action {
        piano_roll.execute(editor, tracker, action);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_pattern_grid(
    ui: &mut Ui,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    pattern: &Pattern,
    project: &Project,
    order: &tracker::SelectedOrder<'_>,
    palette: &Palette,
    pending_action: &mut Option<PianoRollAction>,
) {
    {
        let summary = piano_roll.selected_note_summary(tracker, project);
        let summary_response = ui.label(
            RichText::new(summary.clone())
                .monospace()
                .color(palette.focus),
        );
        summary_response
            .widget_info(move || WidgetInfo::labeled(Role::Status, true, summary.clone()));
        let has_selection = piano_roll.selected_block(tracker, project).is_some();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(has_selection, egui::Button::new("Move note left"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::MoveSelected {
                    row_delta: -1,
                    pitch_delta: 0,
                });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Move note right"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::MoveSelected {
                    row_delta: 1,
                    pitch_delta: 0,
                });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Move note down"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::MoveSelected {
                    row_delta: 0,
                    pitch_delta: -1,
                });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Move note up"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::MoveSelected {
                    row_delta: 0,
                    pitch_delta: 1,
                });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Shorten note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::ResizeSelected { end_delta: -1 });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Lengthen note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::ResizeSelected { end_delta: 1 });
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Delete note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::DeleteSelected);
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Copy note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::CopySelectedNote);
            }
            if ui
                .add_enabled(has_selection, egui::Button::new("Cut note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::CutSelectedNote);
            }
            let has_clipboard = tracker.clipboard.is_some();
            if ui
                .add_enabled(has_clipboard, egui::Button::new("Paste note"))
                .clicked()
            {
                *pending_action = Some(PianoRollAction::PasteClipboard);
            }
            ui.separator();
            if ui.button("Zoom in").clicked() {
                piano_roll.zoom = (piano_roll.zoom * 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
            }
            if ui.button("Zoom out").clicked() {
                piano_roll.zoom = (piano_roll.zoom / 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
            }
            ui.label(format!("Zoom: {:.0}%", piano_roll.zoom * 100.0));
        });

        let row_width = piano_roll.row_width();
        let pitch_height = piano_roll.pitch_height();
        let pitch_count = pitch_row_count(pattern.channel);
        let row_count = pattern.row_count;
        let rows_per_beat = u32::from(order.song.timing.rows_per_beat.max(1));
        let rows_per_measure = rows_per_beat
            .saturating_mul(BEATS_PER_MEASURE)
            .max(DEFAULT_ROWS_PER_BEAT);

        // Fixed timeline header; horizontal scroll offset comes from the grid
        // scroll area's previous frame so the divisions stay aligned.
        let header_width = ui.available_width().max(1.0);
        let (timeline_rect, timeline_response) =
            ui.allocate_exact_size(vec2(header_width, TIMELINE_HEIGHT), Sense::hover());
        let timeline_label = format!(
            "Piano roll timeline, {} rows per beat, {} beats per measure",
            rows_per_beat, BEATS_PER_MEASURE
        );
        timeline_response
            .widget_info(move || WidgetInfo::labeled(Role::Label, true, timeline_label.clone()));
        let header_painter = ui.painter().with_clip_rect(timeline_rect);
        header_painter.rect_filled(timeline_rect, 0.0, palette.header_bg);
        let grid_clip_left = timeline_rect.left() + KEYBOARD_WIDTH;
        let grid_origin_x = grid_clip_left - piano_roll.horizontal_scroll_offset;
        let header_grid_left = grid_clip_left.min(timeline_rect.right());
        let header_grid_clip = Rect::from_min_max(
            pos2(header_grid_left, timeline_rect.top()),
            timeline_rect.max,
        );
        let header_grid_painter = ui.painter().with_clip_rect(header_grid_clip);
        header_painter.text(
            pos2(timeline_rect.left() + 5.0, timeline_rect.center().y),
            Align2::LEFT_CENTER,
            pitch_axis_title(pattern.channel),
            FontId::monospace(10.0),
            palette.muted_text,
        );
        let mut row = 0u32;
        let mut beat = 0u32;
        while row < row_count {
            let x = grid_origin_x + row as f32 * row_width;
            let beat_width = rows_per_beat as f32 * row_width;
            if x + beat_width >= grid_clip_left && x <= timeline_rect.right() {
                let beat_in_measure = beat % BEATS_PER_MEASURE;
                let measure = beat / BEATS_PER_MEASURE;
                let is_measure = beat_in_measure == 0;
                let stroke = if is_measure {
                    Stroke::new(1.5, palette.measure_line)
                } else {
                    Stroke::new(1.0, palette.beat_line)
                };
                header_grid_painter.line_segment(
                    [
                        pos2(x, timeline_rect.top()),
                        pos2(x, timeline_rect.bottom()),
                    ],
                    stroke,
                );
                let label = if is_measure {
                    format!("M{}", measure + 1)
                } else {
                    format!("{}", beat_in_measure + 1)
                };
                header_grid_painter.text(
                    pos2(x + 3.0, timeline_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::monospace(10.0),
                    if is_measure {
                        palette.text
                    } else {
                        palette.muted_text
                    },
                );
            }
            row = row.saturating_add(rows_per_beat);
            beat = beat.saturating_add(1);
        }

        let content_width = KEYBOARD_WIDTH + row_count as f32 * row_width;
        let content_height = pitch_count as f32 * pitch_height;
        let pending_initial_scroll = piano_roll.pending_initial_scroll;
        let mut scroll = egui::ScrollArea::both()
            .auto_shrink([false, false])
            .id_salt("chipcomposer_beta_piano_roll_grid");
        if pending_initial_scroll {
            let initial_offset = if pitch_count > PERIOD_PITCH_ROWS {
                (f32::from(pitch_count) - 1.0 - f32::from(DEFAULT_TOP_PITCH)).max(0.0)
                    * pitch_height
            } else {
                0.0
            };
            scroll = scroll
                .horizontal_scroll_offset(0.0)
                .vertical_scroll_offset(initial_offset);
        }

        let scroll_output = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let (content_rect, content_response) =
                ui.allocate_exact_size(vec2(content_width, content_height), Sense::hover());
            content_response.widget_info(|| {
                WidgetInfo::labeled(Role::Group, true, "Piano roll keyboard and grid")
            });
            let clip_rect = ui.clip_rect().intersect(content_rect);
            let painter = ui.painter().with_clip_rect(clip_rect);
            let keyboard_rect =
                Rect::from_min_size(content_rect.min, vec2(KEYBOARD_WIDTH, content_height));
            let grid_rect = Rect::from_min_size(
                pos2(content_rect.left() + KEYBOARD_WIDTH, content_rect.top()),
                vec2(row_count as f32 * row_width, content_height),
            );
            painter.rect_filled(keyboard_rect, 0.0, palette.keyboard_bg);
            painter.rect_filled(grid_rect, 0.0, palette.grid_bg);

            let chromatic = matches!(
                pattern.channel,
                Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle
            );
            for visual_row in 0..pitch_count {
                let pitch = pitch_count - 1 - visual_row;
                let y = grid_rect.top() + f32::from(visual_row) * pitch_height;
                let black = chromatic && is_black_key(pitch);
                let key_rect = Rect::from_min_size(
                    pos2(keyboard_rect.left(), y),
                    vec2(KEYBOARD_WIDTH, pitch_height),
                );
                painter.rect_filled(
                    key_rect,
                    0.0,
                    if black {
                        palette.black_key
                    } else {
                        palette.white_key
                    },
                );
                let row_rect = Rect::from_min_size(
                    pos2(grid_rect.left(), y),
                    vec2(grid_rect.width(), pitch_height),
                );
                painter.rect_filled(
                    row_rect,
                    0.0,
                    if black {
                        palette.grid_black_row
                    } else {
                        palette.grid_bg
                    },
                );
                let label = pitch_label(pattern.channel, pitch);
                let key_text_color = if black {
                    palette.black_key_text
                } else {
                    palette.white_key_text
                };
                painter.text(
                    pos2(key_rect.left() + 5.0, key_rect.center().y),
                    Align2::LEFT_CENTER,
                    &label,
                    FontId::monospace(10.0),
                    key_text_color,
                );
                let is_octave_boundary = chromatic && pitch % 12 == 0;
                painter.line_segment(
                    [
                        pos2(keyboard_rect.left(), y + pitch_height),
                        pos2(grid_rect.right(), y + pitch_height),
                    ],
                    Stroke::new(
                        if is_octave_boundary { 1.0 } else { 0.5 },
                        if is_octave_boundary {
                            palette.beat_line
                        } else {
                            palette.grid_line
                        },
                    ),
                );
                if key_rect.intersects(clip_rect) {
                    let key_id = piano_roll_key_id(pattern.channel, pitch);
                    let key_response = ui.interact(key_rect, key_id, Sense::hover());
                    let key_label = match pattern.channel {
                        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => {
                            format!("Piano key {label}")
                        }
                        Channel::Noise => format!("Noise period {label}"),
                        Channel::Dmc => format!("DMC rate {label}"),
                    };
                    let key_label_for_info = key_label.clone();
                    key_response.widget_info(move || {
                        WidgetInfo::labeled(Role::Label, true, key_label_for_info.clone())
                    });
                }
            }

            let first_column = ((clip_rect.left() - grid_rect.left()) / row_width)
                .floor()
                .max(0.0) as u32;
            let last_column = (((clip_rect.right() - grid_rect.left()) / row_width)
                .ceil()
                .min(row_count as f32))
            .max(0.0) as u32;
            for column in first_column..last_column {
                let x = grid_rect.left() + column as f32 * row_width;
                let is_measure = column % rows_per_measure == 0;
                let is_beat = column % rows_per_beat == 0;
                let (width, color) = if is_measure {
                    (1.5, palette.measure_line)
                } else if is_beat {
                    (1.0, palette.beat_line)
                } else {
                    (0.5, palette.grid_line)
                };
                painter.line_segment(
                    [pos2(x, grid_rect.top()), pos2(x, grid_rect.bottom())],
                    Stroke::new(width, color),
                );
            }
            painter.line_segment(
                [
                    pos2(grid_rect.left(), grid_rect.top()),
                    pos2(grid_rect.left(), grid_rect.bottom()),
                ],
                Stroke::new(1.0, palette.beat_line),
            );

            let grid_response = ui.interact(
                grid_rect,
                Id::unique(("chipcomposer_beta_piano_roll_grid_canvas", pattern.id.0)),
                Sense::click(),
            );
            let grid_label = format!(
                "Piano roll grid: {} {}, active pattern #{} {}, {} rows; click to insert note",
                tracker::channel_full_name(pattern.channel),
                if chromatic { "pitches" } else { "period rows" },
                pattern.id.0,
                pattern.name,
                row_count
            );
            grid_response
                .widget_info(move || WidgetInfo::labeled(Role::Canvas, true, grid_label.clone()));

            let blocks = derive_note_blocks(pattern);
            let drag_snapshot = piano_roll.drag.clone();
            let mut clicked_note = false;

            for block in &blocks {
                let rect = block_rect(grid_rect, row_width, pitch_height, pitch_count, block);
                if !rect.intersects(clip_rect) {
                    continue;
                }
                let selected = piano_roll.selected_note_pattern == Some(pattern.id)
                    && piano_roll.selected_note_row == Some(block.onset_row);
                let channel_color = tracker::channel_color(pattern.channel);
                let fill = if selected {
                    channel_color
                } else {
                    channel_color.gamma_multiply(0.72)
                };
                painter.rect_filled(rect.shrink(1.0), 2.0, fill);
                painter.rect_stroke(
                    rect.shrink(1.0),
                    2.0,
                    if selected {
                        Stroke::new(2.0, palette.focus)
                    } else {
                        Stroke::new(1.0, palette.block_border)
                    },
                    StrokeKind::Inside,
                );
                if rect.width() > 10.0 {
                    painter.line_segment(
                        [
                            pos2(rect.right() - 3.0, rect.top() + 2.0),
                            pos2(rect.right() - 3.0, rect.bottom() - 2.0),
                        ],
                        Stroke::new(1.5, palette.handle),
                    );
                }
                let text_painter = ui.painter().with_clip_rect(rect.shrink(2.0));
                text_painter.text(
                    pos2(rect.left() + 4.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    pitch_label(pattern.channel, block.pitch),
                    FontId::monospace(10.0),
                    Color32::BLACK,
                );

                let block_id = note_block_id(pattern.id, block.onset_row);
                let response = ui.interact(rect, block_id, Sense::click_and_drag());
                let label = format!(
                    "Piano roll note {} at row {:04}, duration {} rows, {}",
                    pitch_label(pattern.channel, block.pitch),
                    block.onset_row,
                    block.duration_rows(),
                    tracker::channel_full_name(pattern.channel)
                );
                let label_for_info = label.clone();
                response.widget_info(move || {
                    WidgetInfo::labeled(Role::Button, true, label_for_info.clone())
                });
                ui.ctx().accesskit_node_builder(block_id, |node| {
                    node.set_selected(selected);
                });

                if response.hovered() {
                    let near_handle = ui
                        .ctx()
                        .pointer_hover_pos()
                        .is_some_and(|pos| pos.x >= rect.right() - RESIZE_HANDLE_WIDTH);
                    ui.ctx().set_cursor_icon(if near_handle {
                        CursorIcon::ResizeHorizontal
                    } else if response.dragged() {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    });
                }
                if response.clicked_by(PointerButton::Primary) {
                    clicked_note = true;
                    select_note_in_ui(
                        piano_roll,
                        tracker,
                        pattern.id,
                        block.onset_row,
                        order.order.row_count,
                    );
                }
                if response.drag_started_by(PointerButton::Primary) {
                    clicked_note = true;
                    select_note_in_ui(
                        piano_roll,
                        tracker,
                        pattern.id,
                        block.onset_row,
                        order.order.row_count,
                    );
                    let press_origin = ui
                        .ctx()
                        .input(|input| input.pointer.press_origin())
                        .or_else(|| response.interact_pointer_pos());
                    let near_handle =
                        press_origin.is_some_and(|pos| pos.x >= rect.right() - RESIZE_HANDLE_WIDTH);
                    piano_roll.drag = Some(NoteDragState {
                        pattern: pattern.id,
                        source_row: block.onset_row,
                        source_pitch: block.pitch,
                        end_row: block.end_row,
                        kind: if near_handle {
                            NoteDragKind::Resize
                        } else {
                            NoteDragKind::Move
                        },
                        delta_x: 0.0,
                        delta_y: 0.0,
                    });
                }
                if response.dragged_by(PointerButton::Primary)
                    && let Some(drag) = piano_roll.drag.as_mut()
                    && drag.pattern == pattern.id
                    && drag.source_row == block.onset_row
                    && let Some(total) = response.total_drag_delta()
                {
                    drag.delta_x = total.x;
                    drag.delta_y = total.y;
                }
                if response.drag_stopped_by(PointerButton::Primary)
                    && let Some(drag) = piano_roll.drag.take()
                    && drag.pattern == pattern.id
                    && drag.source_row == block.onset_row
                {
                    match drag.kind {
                        NoteDragKind::Resize => {
                            let steps = (drag.delta_x / row_width).round() as i64;
                            let desired = (i64::from(drag.end_row) + steps)
                                .clamp(i64::from(block.onset_row) + 1, i64::from(row_count))
                                as u32;
                            if desired != drag.end_row {
                                *pending_action =
                                    Some(PianoRollAction::ResizeSelectedTo { end_row: desired });
                            }
                        }
                        NoteDragKind::Move => {
                            let row_steps = (drag.delta_x / row_width).round() as i64;
                            let pitch_steps = -(drag.delta_y / pitch_height).round() as i64;
                            let target_row = (i64::from(drag.source_row) + row_steps)
                                .clamp(0, i64::from(row_count.saturating_sub(1)))
                                as u32;
                            let max_pitch = i64::from(pitch_count.saturating_sub(1));
                            let target_pitch = (i64::from(drag.source_pitch) + pitch_steps)
                                .clamp(0, max_pitch)
                                as u32;
                            if target_row != drag.source_row
                                || target_pitch != u32::from(drag.source_pitch)
                            {
                                let row_delta = target_row as i32 - drag.source_row as i32;
                                let pitch_delta =
                                    target_pitch as i32 - i32::from(drag.source_pitch);
                                *pending_action = Some(PianoRollAction::MoveSelected {
                                    row_delta,
                                    pitch_delta,
                                });
                            }
                        }
                    }
                }
            }

            if let Some(drag) = &drag_snapshot
                && drag.pattern == pattern.id
                && let Some(source_block) = blocks
                    .iter()
                    .find(|block| block.onset_row == drag.source_row)
            {
                let preview_rect = match drag.kind {
                    NoteDragKind::Move => {
                        let row_steps = (drag.delta_x / row_width).round() as i32;
                        let pitch_steps = -(drag.delta_y / pitch_height).round() as i32;
                        let preview_row = (drag.source_row as i32 + row_steps)
                            .clamp(0, row_count.saturating_sub(1) as i32)
                            as u32;
                        let preview_pitch = (i32::from(drag.source_pitch) + pitch_steps)
                            .clamp(0, i32::from(pitch_count.saturating_sub(1)))
                            as u8;
                        let preview = NoteBlock {
                            onset_row: preview_row,
                            end_row: preview_row + source_block.duration_rows(),
                            value: source_block.value.clone(),
                            pitch: preview_pitch,
                            articulation: source_block.articulation,
                        };
                        Some(block_rect(
                            grid_rect,
                            row_width,
                            pitch_height,
                            pitch_count,
                            &preview,
                        ))
                    }
                    NoteDragKind::Resize => {
                        let steps = (drag.delta_x / row_width).round() as i64;
                        let desired = (i64::from(drag.end_row) + steps)
                            .clamp(i64::from(drag.source_row) + 1, i64::from(row_count))
                            as u32;
                        let preview = NoteBlock {
                            onset_row: drag.source_row,
                            end_row: desired,
                            value: source_block.value.clone(),
                            pitch: drag.source_pitch,
                            articulation: source_block.articulation,
                        };
                        Some(block_rect(
                            grid_rect,
                            row_width,
                            pitch_height,
                            pitch_count,
                            &preview,
                        ))
                    }
                };
                if let Some(preview_rect) = preview_rect {
                    painter.rect_stroke(
                        preview_rect.shrink(1.0),
                        2.0,
                        Stroke::new(2.0, palette.focus),
                        StrokeKind::Inside,
                    );
                }
            }

            if grid_response.clicked_by(PointerButton::Primary)
                && !clicked_note
                && let Some(pointer) = grid_response.interact_pointer_pos()
            {
                let pointer_on_note = blocks.iter().any(|block| {
                    block_rect(grid_rect, row_width, pitch_height, pitch_count, block)
                        .contains(pointer)
                });
                if !pointer_on_note {
                    let local = pointer - grid_rect.min;
                    if local.x >= 0.0 && local.y >= 0.0 {
                        let row_f = (local.x / row_width).floor();
                        let visual_f = (local.y / pitch_height).floor();
                        let pitch_f = f32::from(pitch_count) - 1.0 - visual_f;
                        if row_f >= 0.0
                            && row_f < row_count as f32
                            && pitch_f >= 0.0
                            && pitch_f < f32::from(pitch_count)
                        {
                            let row = row_f as u32;
                            let pitch = pitch_f as u8;
                            *pending_action = Some(PianoRollAction::Insert { row, pitch });
                            tracker.selection.row =
                                row.min(order.order.row_count.saturating_sub(1));
                        }
                    }
                }
            }
        });
        piano_roll.horizontal_scroll_offset = scroll_output.state.clamped_offset().x;
        if pending_initial_scroll {
            piano_roll.pending_initial_scroll = false;
        }
    }
}

fn select_note_in_ui(
    piano_roll: &mut PianoRollState,
    tracker: &mut TrackerState,
    pattern: PatternId,
    row: u32,
    order_row_count: u32,
) {
    piano_roll.selected_note_pattern = Some(pattern);
    piano_roll.selected_note_row = Some(row);
    tracker.selection.row = row.min(order_row_count.saturating_sub(1));
    tracker.selection.field = CellField::Note;
}
