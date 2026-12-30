//! Five-channel tracker selection, keyboard routing, cell parsing, and virtualized rendering.
//!
//! The tracker view is a GUI projection of the canonical song/order/pattern graph.
//! Every document mutation is issued as a supported `DomainCommand` through
//! [`EditorState`]. Rendering only builds widgets/interactions for visible rows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::OnceLock;

use eframe::egui::{
    self, Align2, Color32, Event, EventFilter, FontId, Id, Key, Modifiers, RichText, Role, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};
use nes_domain::{
    Articulation, DomainCommand, EffectEvent, EffectOperand, EffectOperandKind, EffectRegistry,
    InstrumentId, MidiNote, NoteEvent, NoteValue, OrderRow, Pattern, PatternId, PatternRow,
    PeriodIndex, Project, RowIndex, Section, SectionId, Song, SongId, VolumeOperation,
};
use nes_hardware::Channel;

use crate::clipboard::{self, PatternClipboard};
use crate::editor::EditorState;

/// Tracker row height in logical points.
pub const TRACKER_ROW_HEIGHT: f32 = 20.0;
/// Row-number column width.
pub const ROW_HEADER_WIDTH: f32 = 52.0;
/// Per-field cell widths in canonical field order.
pub const FIELD_WIDTHS: [f32; 4] = [50.0, 34.0, 38.0, 58.0];
/// Gap between adjacent fields in one channel.
pub const FIELD_GAP: f32 = 2.0;
/// Padding at each channel block edge.
pub const CHANNEL_PADDING: f32 = 3.0;
/// Width of one channel block.
pub const CHANNEL_WIDTH: f32 = CHANNEL_PADDING * 2.0
    + FIELD_WIDTHS[0]
    + FIELD_WIDTHS[1]
    + FIELD_WIDTHS[2]
    + FIELD_WIDTHS[3]
    + FIELD_GAP * 3.0;
/// Total virtual row width for all five channels.
pub const TRACKER_TOTAL_WIDTH: f32 = ROW_HEADER_WIDTH + CHANNEL_WIDTH * 5.0;

/// One editable tracker field within a channel column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CellField {
    /// Note/trigger event.
    Note,
    /// Instrument selection.
    Instrument,
    /// Volume operation.
    Volume,
    /// Effect column zero.
    Effect,
}

impl CellField {
    /// Canonical field order.
    pub const ALL: [Self; 4] = [Self::Note, Self::Instrument, Self::Volume, Self::Effect];

    /// Field index in canonical order.
    pub const fn index(self) -> usize {
        match self {
            Self::Note => 0,
            Self::Instrument => 1,
            Self::Volume => 2,
            Self::Effect => 3,
        }
    }

    /// Short display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Instrument => "Inst",
            Self::Volume => "Vol",
            Self::Effect => "Fx",
        }
    }

    /// Map a domain diagnostic field identifier to a tracker field.
    pub fn from_field_id(field: &str) -> Option<Self> {
        if field == "note" {
            Some(Self::Note)
        } else if field == "instrument" {
            Some(Self::Instrument)
        } else if field == "volume" {
            Some(Self::Volume)
        } else if field.starts_with("effect") {
            Some(Self::Effect)
        } else {
            None
        }
    }
}

/// Current arrangement/cell selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerSelection {
    /// Selected song.
    pub song: Option<SongId>,
    /// Selected section.
    pub section: Option<SectionId>,
    /// Selected order-row index.
    pub order: Option<u32>,
    /// Selected row within the order row.
    pub row: u32,
    /// Selected channel.
    pub channel: Channel,
    /// Selected field.
    pub field: CellField,
}

impl Default for TrackerSelection {
    fn default() -> Self {
        Self {
            song: None,
            section: None,
            order: None,
            row: 0,
            channel: Channel::Pulse1,
            field: CellField::Note,
        }
    }
}

/// Borrowed selected order row and its owners.
#[derive(Debug, Clone, Copy)]
pub struct SelectedOrder<'a> {
    /// Owning song.
    pub song: &'a Song,
    /// Owning section.
    pub section: &'a Section,
    /// Order-row index within the section.
    pub order_index: u32,
    /// Selected order row.
    pub order: &'a OrderRow,
}

/// Parse failure for tracker cell text entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellParseError {
    /// Human-readable explanation.
    pub message: String,
}

impl CellParseError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for CellParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CellParseError {}

/// Bounded physical-key audition event emitted by the tracker for the app/playback layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhysicalAuditionEvent {
    /// Start direct-APU preview for `channel` using canonical instrument/note.
    NoteOn {
        /// Target tracker channel.
        channel: Channel,
        /// Canonical instrument resolved from the selected pattern/row.
        instrument: InstrumentId,
        /// Chromatic physical-key note.
        note: NoteValue,
    },
    /// Stop preview on one channel.
    NoteOff {
        /// Target tracker channel.
        channel: Channel,
    },
    /// Stop every preview (queue overflow recovery/focus cleanup).
    StopAll,
}

/// Maximum pending audition events buffered before collapsing to `StopAll`.
pub const MAX_PENDING_AUDITION_EVENTS: usize = 32;

#[derive(Debug, Clone, Copy)]
struct HeldAuditionNote {
    channel: Channel,
}

/// Tracker keyboard/edit state.
#[derive(Debug, Clone)]
pub struct TrackerState {
    /// Current selection.
    pub selection: TrackerSelection,
    /// Active text entry buffer, if any.
    pub entry: Option<String>,
    /// Whether physical QWERTY positions enter chromatic notes directly.
    pub physical_piano_mode: bool,
    /// Whether physical piano keys also emit direct-APU audition preview events.
    pub audition_physical_keys: bool,
    /// Base octave for physical piano entry.
    pub piano_octave: i8,
    /// Request scroll to this row on the next render.
    pub pending_scroll_to_row: Option<u32>,
    /// Request egui keyboard focus on the selected cell.
    pub focus_requested: bool,
    /// Anchor row for optional multi-row selection (Shift+Arrow).
    pub selection_anchor_row: Option<u32>,
    /// Effect column used when editing/displaying the Effect tracker field.
    pub effect_column: u8,
    /// Shared pattern clipboard populated by tracker/piano-roll copy/cut.
    pub clipboard: Option<PatternClipboard>,
    /// Physical keys currently held while physical-piano entry is active.
    held_physical_keys: BTreeSet<Key>,
    audition_held_notes: BTreeMap<Key, HeldAuditionNote>,
    audition_active_key: [Option<Key>; Channel::COUNT],
    pending_audition_events: VecDeque<PhysicalAuditionEvent>,
}

impl Default for TrackerState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackerState {
    /// Create tracker state focused on the first available cell.
    pub fn new() -> Self {
        Self {
            selection: TrackerSelection::default(),
            entry: None,
            physical_piano_mode: false,
            audition_physical_keys: false,
            piano_octave: 4,
            pending_scroll_to_row: Some(0),
            focus_requested: true,
            selection_anchor_row: None,
            effect_column: 0,
            clipboard: None,
            held_physical_keys: BTreeSet::new(),
            audition_held_notes: BTreeMap::new(),
            audition_active_key: [None; Channel::COUNT],
            pending_audition_events: VecDeque::new(),
        }
    }

    /// Ensure selection resolves inside `project`, choosing sensible initial defaults.
    pub fn sync_to_project(&mut self, project: &Project) {
        let Some(song) = project
            .songs
            .iter()
            .find(|song| Some(song.id) == self.selection.song)
            .or_else(|| project.songs.first())
        else {
            self.selection = TrackerSelection::default();
            return;
        };
        let song_changed = self.selection.song != Some(song.id);
        let section = song
            .sections
            .iter()
            .find(|section| Some(section.id) == self.selection.section)
            .or_else(|| song.sections.first());
        let Some(section) = section else {
            self.selection.song = Some(song.id);
            self.selection.section = None;
            self.selection.order = None;
            self.selection.row = 0;
            return;
        };
        let section_changed = self.selection.section != Some(section.id);
        if section.orders.is_empty() {
            self.selection.song = Some(song.id);
            self.selection.section = Some(section.id);
            self.selection.order = None;
            self.selection.row = 0;
            self.selection.field = CellField::Note;
            self.selection_anchor_row = None;
            return;
        }
        let order_index = self
            .selection
            .order
            .filter(|order| (*order as usize) < section.orders.len())
            .unwrap_or(0);
        let order = &section.orders[order_index as usize];
        let order_changed = self.selection.order != Some(order_index);
        if song_changed || section_changed || order_changed {
            self.selection.channel = Channel::ALL
                .into_iter()
                .find(|channel| order.cells[channel.index()].is_some())
                .unwrap_or(Channel::Pulse1);
            self.selection.field = CellField::Note;
            self.selection.row = 0;
            self.selection_anchor_row = None;
        }
        self.selection.song = Some(song.id);
        self.selection.section = Some(section.id);
        self.selection.order = Some(order_index);
        self.selection.row = self.selection.row.min(order.row_count.saturating_sub(1));
        if let Some(anchor) = self.selection_anchor_row
            && anchor >= order.row_count
        {
            self.selection_anchor_row = None;
        }
    }

    /// Selected song, if resolvable.
    pub fn selected_song<'a>(&self, project: &'a Project) -> Option<&'a Song> {
        let song_id = self.selection.song?;
        project.songs.iter().find(|song| song.id == song_id)
    }

    /// Selected section, if resolvable.
    pub fn selected_section<'a>(&self, project: &'a Project) -> Option<&'a Section> {
        let section_id = self.selection.section?;
        self.selected_song(project)?
            .sections
            .iter()
            .find(|section| section.id == section_id)
    }

    /// Selected order row, if resolvable.
    pub fn selected_order<'a>(&self, project: &'a Project) -> Option<SelectedOrder<'a>> {
        let song = self.selected_song(project)?;
        let section = self.selected_section(project)?;
        let order_index = self.selection.order?;
        let order = section.orders.get(order_index as usize)?;
        Some(SelectedOrder {
            song,
            section,
            order_index,
            order,
        })
    }

    /// Pattern currently shown in the selected channel column.
    pub fn selected_channel_pattern<'a>(&self, project: &'a Project) -> Option<&'a Pattern> {
        let order = self.selected_order(project)?;
        let pattern_id = order.order.cells[self.selection.channel.index()]?;
        project
            .patterns
            .iter()
            .find(|pattern| pattern.id == pattern_id)
    }

    /// Display text for one tracker cell.
    pub fn cell_display_value(
        &self,
        project: &Project,
        channel: Channel,
        row: u32,
        field: CellField,
    ) -> String {
        let Some(order) = self.selected_order(project) else {
            return "---".to_owned();
        };
        let Some(pattern_id) = order.order.cells[channel.index()] else {
            return "---".to_owned();
        };
        let Some(pattern) = project
            .patterns
            .iter()
            .find(|pattern| pattern.id == pattern_id)
        else {
            return "---".to_owned();
        };
        let pattern_row = pattern_row_at(pattern, row);
        format_cell_from_row(pattern_row, field, self.effect_column)
    }

    /// Textual summary of the selected cell for visible/accessible status.
    pub fn selected_cell_summary(&self, project: &Project) -> String {
        let value = if let Some(entry) = &self.entry {
            if entry.is_empty() {
                "<editing>".to_owned()
            } else {
                entry.clone()
            }
        } else {
            self.cell_display_value(
                project,
                self.selection.channel,
                self.selection.row,
                self.selection.field,
            )
        };
        let pattern = match self.selected_channel_pattern(project) {
            Some(pattern) => format!("pattern #{} {}", pattern.id.0, pattern.name),
            None => "no pattern assigned".to_owned(),
        };
        let order_context = self
            .selected_order(project)
            .map(|order| {
                format!(
                    "order {:02}, song #{} {}",
                    order.order_index, order.song.id.0, order.song.name
                )
            })
            .unwrap_or_else(|| "no order selected".to_owned());
        format!(
            "Selected cell: {} row {:04} {} = {value} ({pattern}; {order_context})",
            channel_full_name(self.selection.channel),
            self.selection.row,
            self.selection.field.label()
        )
    }

    /// Inclusive selected row range (single row when no range anchor exists).
    pub fn selected_row_range(&self) -> (u32, u32) {
        match self.selection_anchor_row {
            Some(anchor) if anchor != self.selection.row => (
                anchor.min(self.selection.row),
                anchor.max(self.selection.row),
            ),
            _ => (self.selection.row, self.selection.row),
        }
    }

    /// Copy the current selected row range from the active channel pattern.
    pub fn copy_selected_rows(&mut self, editor: &mut EditorState) -> bool {
        let (start, end) = self.selected_row_range();
        let result = {
            let Some(project) = editor.project() else {
                return false;
            };
            let Some(order) = self.selected_order(project) else {
                return false;
            };
            let Some(pattern_id) = order.order.cells[self.selection.channel.index()] else {
                editor.report_ui_error("No pattern is assigned to the active channel cell.");
                return false;
            };
            clipboard::copy_range(project, pattern_id, start, end)
        };
        match result {
            Ok(clipboard) => {
                let rows = clipboard.span_rows;
                self.clipboard = Some(clipboard);
                editor.report_ui_info(format!(
                    "Copied {rows} row(s) from {}.",
                    channel_full_name(self.selection.channel)
                ));
                true
            }
            Err(error) => {
                editor.report_ui_error(format!("Copy failed: {error}"));
                false
            }
        }
    }

    /// Cut the current selected row range, updating the clipboard only on
    /// successful atomic command application.
    pub fn cut_selected_rows(&mut self, editor: &mut EditorState) -> bool {
        let (start, end) = self.selected_row_range();
        let result = {
            let Some(project) = editor.project() else {
                return false;
            };
            let Some(order) = self.selected_order(project) else {
                return false;
            };
            let Some(pattern_id) = order.order.cells[self.selection.channel.index()] else {
                editor.report_ui_error("No pattern is assigned to the active channel cell.");
                return false;
            };
            clipboard::plan_cut_range(project, pattern_id, start, end)
        };
        match result {
            Ok((clipboard, command)) => {
                if let Some(command) = command
                    && let Err(error) = editor.apply(command)
                {
                    editor.report_ui_error(format!("Cut failed: {error}"));
                    return false;
                }
                let rows = clipboard.span_rows;
                self.clipboard = Some(clipboard);
                editor.report_ui_info(format!("Cut {rows} row(s)."));
                true
            }
            Err(error) => {
                editor.report_ui_error(format!("Cut failed: {error}"));
                false
            }
        }
    }

    /// Paste clipboard rows at the selected row in the active channel pattern.
    pub fn paste_selected_rows(&mut self, editor: &mut EditorState) -> bool {
        let Some(clipboard) = self.clipboard.clone() else {
            editor.report_ui_error("Clipboard is empty.");
            return false;
        };
        let result = {
            let Some(project) = editor.project() else {
                return false;
            };
            let Some(order) = self.selected_order(project) else {
                return false;
            };
            let Some(pattern_id) = order.order.cells[self.selection.channel.index()] else {
                editor.report_ui_error("No pattern is assigned to the active channel cell.");
                return false;
            };
            clipboard::plan_paste(project, pattern_id, self.selection.row, &clipboard)
        };
        match result {
            Ok(Some(command)) => match editor.apply(command) {
                Ok(_) => {
                    editor.report_ui_info(format!(
                        "Pasted {} row(s) at row {}.",
                        clipboard.span_rows, self.selection.row
                    ));
                    true
                }
                Err(error) => {
                    editor.report_ui_error(format!("Paste failed: {error}"));
                    false
                }
            },
            Ok(None) => false,
            Err(error) => {
                editor.report_ui_error(format!("Paste failed: {error}"));
                false
            }
        }
    }

    /// Number of physical keys currently held for physical-piano entry.
    pub fn held_physical_key_count(&self) -> usize {
        self.held_physical_keys.len()
    }

    /// Clear transient keyboard/held-note state when the window loses focus so
    /// no physical key, partial cell entry, or audition note can remain stuck.
    pub fn handle_focus_lost(&mut self) -> bool {
        let had_held = !self.held_physical_keys.is_empty();
        let had_entry = self.entry.take().is_some();
        let had_audition = self.clear_audition_state();
        self.held_physical_keys.clear();
        had_held || had_entry || had_audition
    }

    /// Pending physical-key audition events waiting for the app/playback layer.
    pub fn has_pending_audition_events(&self) -> bool {
        !self.pending_audition_events.is_empty()
    }

    /// Drain pending bounded physical-key audition events in emission order.
    pub fn take_audition_events(&mut self) -> Vec<PhysicalAuditionEvent> {
        self.pending_audition_events.drain(..).collect()
    }

    /// Queue `NoteOff` for every currently active audition channel and clear
    /// held-key audition tracking. Used when audition is disabled while keys
    /// are still held.
    pub fn release_all_audition(&mut self) {
        let mut channels = Vec::new();
        for (index, slot) in self.audition_active_key.iter_mut().enumerate() {
            if slot.take().is_some()
                && let Some(channel) = Channel::from_index(index)
            {
                channels.push(channel);
            }
        }
        for channel in channels {
            self.push_audition_event(PhysicalAuditionEvent::NoteOff { channel });
        }
        self.audition_held_notes.clear();
    }

    fn clear_audition_state(&mut self) -> bool {
        let had_audition = !self.audition_held_notes.is_empty()
            || self.audition_active_key.iter().any(Option::is_some)
            || !self.pending_audition_events.is_empty();
        self.audition_held_notes.clear();
        self.audition_active_key = [None; Channel::COUNT];
        self.pending_audition_events.clear();
        had_audition
    }

    fn push_audition_event(&mut self, event: PhysicalAuditionEvent) {
        if self.pending_audition_events.len() >= MAX_PENDING_AUDITION_EVENTS {
            self.audition_held_notes.clear();
            self.audition_active_key = [None; Channel::COUNT];
            self.pending_audition_events.clear();
            self.pending_audition_events
                .push_back(PhysicalAuditionEvent::StopAll);
        } else {
            self.pending_audition_events.push_back(event);
        }
    }

    fn resolve_audition_instrument(&self, editor: &EditorState) -> Option<InstrumentId> {
        let project = editor.project()?;
        let pattern = self.selected_channel_pattern(project)?;
        pattern
            .rows
            .iter()
            .rev()
            .find(|row| row.row.0 <= self.selection.row && row.instrument.is_some())
            .and_then(|row| row.instrument)
    }

    fn select_all_rows(&mut self, editor: &mut EditorState) -> bool {
        let Some(last) = self.last_row(editor) else {
            return false;
        };
        if self.selection.row == last && self.selection_anchor_row == Some(0) {
            return false;
        }
        self.selection_anchor_row = Some(0);
        self.selection.row = last;
        self.entry = None;
        self.pending_scroll_to_row = Some(last);
        self.focus_requested = true;
        true
    }

    fn cycle_effect_column(&mut self, delta: i32) -> bool {
        let next = (i32::from(self.effect_column) + delta).rem_euclid(4) as u8;
        if next == self.effect_column {
            return false;
        }
        self.effect_column = next;
        self.entry = None;
        true
    }

    /// Process one frame of egui events while the tracker owns keyboard focus.
    ///
    /// Returns whether the tracker consumed/changed anything.
    pub fn handle_events(&mut self, events: &[Event], editor: &mut EditorState) -> bool {
        if events.is_empty() || editor.project().is_none() {
            return false;
        }
        let suppress_note_text = self.physical_piano_mode
            && self.selection.field == CellField::Note
            && is_chromatic_channel(self.selection.channel);
        let mut changed = false;
        for event in events {
            match event {
                Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat: false,
                    modifiers,
                } => {
                    let physical = physical_key.unwrap_or(*key);
                    if *pressed {
                        let command = modifiers.command || modifiers.ctrl;
                        let channel = self.selection.channel;
                        let midi = physical_note_from_key(physical, self.piano_octave);
                        let physical_note_context = self.physical_piano_mode
                            && self.selection.field == CellField::Note
                            && is_chromatic_channel(channel)
                            && !command
                            && !modifiers.alt
                            && midi.is_some();
                        if physical_note_context {
                            let was_new = self.held_physical_keys.insert(physical);
                            if was_new
                                && self.audition_physical_keys
                                && let Some(midi) = midi
                                && let Some(instrument) = self.resolve_audition_instrument(editor)
                            {
                                self.audition_held_notes
                                    .insert(physical, HeldAuditionNote { channel });
                                self.audition_active_key[channel.index()] = Some(physical);
                                self.push_audition_event(PhysicalAuditionEvent::NoteOn {
                                    channel,
                                    instrument,
                                    note: NoteValue::Chromatic {
                                        midi: MidiNote(midi),
                                    },
                                });
                                changed = true;
                            }
                        }
                        changed |= self.handle_key(*key, *physical_key, *modifiers, editor);
                    } else {
                        if self.held_physical_keys.remove(&physical) {
                            changed = true;
                        }
                        if let Some(held) = self.audition_held_notes.remove(&physical)
                            && self.audition_active_key[held.channel.index()] == Some(physical)
                        {
                            self.audition_active_key[held.channel.index()] = None;
                            self.push_audition_event(PhysicalAuditionEvent::NoteOff {
                                channel: held.channel,
                            });
                            changed = true;
                        }
                    }
                }
                Event::Text(text) if !suppress_note_text => {
                    changed |= self.handle_text(text, editor);
                }
                _ => {}
            }
        }
        changed
    }

    fn handle_key(
        &mut self,
        logical: Key,
        physical: Option<Key>,
        modifiers: Modifiers,
        editor: &mut EditorState,
    ) -> bool {
        let command = modifiers.command || modifiers.ctrl;
        if command {
            match logical {
                Key::Z if modifiers.shift => return editor.redo().is_ok(),
                Key::Z => return editor.undo().is_ok(),
                Key::Y => return editor.redo().is_ok(),
                Key::C if self.entry.is_none() => return self.copy_selected_rows(editor),
                Key::X if self.entry.is_none() => return self.cut_selected_rows(editor),
                Key::V if self.entry.is_none() => return self.paste_selected_rows(editor),
                Key::A if self.entry.is_none() => return self.select_all_rows(editor),
                Key::E if self.entry.is_none() => {
                    let delta = if modifiers.shift { -1 } else { 1 };
                    return self.cycle_effect_column(delta);
                }
                Key::ArrowUp => return self.move_order(-1, editor),
                Key::ArrowDown => return self.move_order(1, editor),
                _ => {}
            }
        }
        if modifiers.alt || command {
            return false;
        }
        match logical {
            Key::ArrowUp if modifiers.shift => self.extend_row_selection(-1, editor),
            Key::ArrowDown if modifiers.shift => self.extend_row_selection(1, editor),
            Key::ArrowUp => self.move_row(-1, editor),
            Key::ArrowDown => self.move_row(1, editor),
            Key::PageUp => self.move_row(-16, editor),
            Key::PageDown => self.move_row(16, editor),
            Key::Home => self.set_row(0, editor),
            Key::End => self.set_row_to_last(editor),
            Key::ArrowLeft => self.move_field(-1, editor),
            Key::ArrowRight => self.move_field(1, editor),
            Key::Tab if modifiers.shift => self.move_field(-1, editor),
            Key::Tab => self.move_field(1, editor),
            Key::Enter => {
                if self.entry.is_some() {
                    self.commit_entry(editor, true)
                } else {
                    self.entry = Some(String::new());
                    true
                }
            }
            Key::Escape => self.entry.take().is_some(),
            Key::Backspace => {
                if let Some(entry) = self.entry.as_mut() {
                    entry.pop();
                    true
                } else {
                    self.clear_selected_field(editor)
                }
            }
            Key::Delete => {
                if self.entry.is_some() {
                    self.entry = Some(String::new());
                    true
                } else {
                    self.clear_selected_field(editor)
                }
            }
            _ => {
                if self.physical_piano_mode
                    && self.selection.field == CellField::Note
                    && is_chromatic_channel(self.selection.channel)
                    && let Some(note) =
                        physical_note_from_key(physical.unwrap_or(logical), self.piano_octave)
                {
                    self.apply_note_value(
                        Some(NoteValue::Chromatic {
                            midi: MidiNote(note),
                        }),
                        editor,
                        true,
                    )
                } else {
                    false
                }
            }
        }
    }

    fn handle_text(&mut self, text: &str, editor: &mut EditorState) -> bool {
        if text.is_empty() || text.chars().any(char::is_control) {
            return false;
        }
        if editor.project().is_none() {
            return false;
        }
        match &mut self.entry {
            Some(entry) => entry.push_str(text),
            None => self.entry = Some(text.to_owned()),
        }
        true
    }

    fn move_row(&mut self, delta: i32, editor: &mut EditorState) -> bool {
        let Some(last) = self.last_row(editor) else {
            return false;
        };
        let next = i64::from(self.selection.row) + i64::from(delta);
        let clamped = next.clamp(0, i64::from(last)) as u32;
        if clamped == self.selection.row {
            return false;
        }
        self.selection.row = clamped;
        self.selection_anchor_row = None;
        self.entry = None;
        self.pending_scroll_to_row = Some(clamped);
        self.focus_requested = true;
        true
    }

    fn extend_row_selection(&mut self, delta: i32, editor: &mut EditorState) -> bool {
        let Some(last) = self.last_row(editor) else {
            return false;
        };
        let next = i64::from(self.selection.row) + i64::from(delta);
        let clamped = next.clamp(0, i64::from(last)) as u32;
        if clamped == self.selection.row {
            return false;
        }
        if self.selection_anchor_row.is_none() {
            self.selection_anchor_row = Some(self.selection.row);
        }
        self.selection.row = clamped;
        self.entry = None;
        self.pending_scroll_to_row = Some(clamped);
        self.focus_requested = true;
        true
    }

    fn set_row(&mut self, row: u32, editor: &mut EditorState) -> bool {
        let Some(last) = self.last_row(editor) else {
            return false;
        };
        let clamped = row.min(last);
        if clamped == self.selection.row {
            return false;
        }
        self.selection.row = clamped;
        self.selection_anchor_row = None;
        self.entry = None;
        self.pending_scroll_to_row = Some(clamped);
        self.focus_requested = true;
        true
    }

    fn set_row_to_last(&mut self, editor: &mut EditorState) -> bool {
        let Some(last) = self.last_row(editor) else {
            return false;
        };
        self.set_row(last, editor)
    }

    fn last_row(&self, editor: &EditorState) -> Option<u32> {
        editor
            .project()
            .and_then(|project| self.selected_order(project))
            .map(|order| order.order.row_count.saturating_sub(1))
    }

    fn move_field(&mut self, delta: i32, editor: &mut EditorState) -> bool {
        let Some(last_row) = self.last_row(editor) else {
            return false;
        };
        let current =
            self.selection.channel.index() * CellField::ALL.len() + self.selection.field.index();
        let total = Channel::COUNT * CellField::ALL.len();
        let next = (current as i32 + delta).clamp(0, total as i32 - 1) as usize;
        let next_channel =
            Channel::from_index(next / CellField::ALL.len()).unwrap_or(Channel::Pulse1);
        let next_field = CellField::ALL[next % CellField::ALL.len()];
        if next_channel == self.selection.channel && next_field == self.selection.field {
            return false;
        }
        self.selection.channel = next_channel;
        self.selection.field = next_field;
        self.selection.row = self.selection.row.min(last_row);
        self.selection_anchor_row = None;
        self.entry = None;
        self.pending_scroll_to_row = Some(self.selection.row);
        self.focus_requested = true;
        true
    }

    fn move_order(&mut self, delta: i32, editor: &mut EditorState) -> bool {
        let Some(project) = editor.project() else {
            return false;
        };
        let Some(order) = self.selected_order(project) else {
            return false;
        };
        let current = order.order_index as i32;
        let next = current + delta;
        if next < 0 || next as usize >= order.section.orders.len() {
            return false;
        }
        let next_index = next as u32;
        let next_row_count = order.section.orders[next as usize].row_count;
        self.selection.order = Some(next_index);
        self.selection.row = self.selection.row.min(next_row_count.saturating_sub(1));
        self.selection_anchor_row = None;
        self.entry = None;
        self.pending_scroll_to_row = Some(self.selection.row);
        self.focus_requested = true;
        true
    }

    fn commit_entry(&mut self, editor: &mut EditorState, advance: bool) -> bool {
        let Some(buffer) = self.entry.clone() else {
            return false;
        };
        if buffer.trim().is_empty() {
            self.entry = None;
            return true;
        }
        let command = match self.build_command_for_text(editor, &buffer) {
            Ok(Some(command)) => command,
            Ok(None) => return false,
            Err(error) => {
                editor.report_ui_error(format!("Invalid cell value: {error}"));
                return false;
            }
        };
        if editor.apply(command).is_ok() {
            self.entry = None;
            if advance {
                self.advance_row_after_edit(editor);
            }
            true
        } else {
            false
        }
    }

    fn advance_row_after_edit(&mut self, editor: &mut EditorState) {
        if let Some(last) = self.last_row(editor) {
            let next = (self.selection.row + 1).min(last);
            self.selection.row = next;
            self.pending_scroll_to_row = Some(next);
            self.focus_requested = true;
        }
    }

    fn clear_selected_field(&mut self, editor: &mut EditorState) -> bool {
        let command = match self.build_command_for_clear(editor) {
            Some(command) => command,
            None => {
                if editor.project().is_some() {
                    editor.report_ui_error(format!(
                        "No pattern is assigned to {} at this order row",
                        channel_full_name(self.selection.channel)
                    ));
                }
                return false;
            }
        };
        editor.apply(command).is_ok()
    }

    fn apply_note_value(
        &mut self,
        value: Option<NoteValue>,
        editor: &mut EditorState,
        advance: bool,
    ) -> bool {
        let command = match self.build_note_command(editor, value) {
            Ok(Some(command)) => command,
            Ok(None) => return false,
            Err(()) => return false,
        };
        match editor.apply(command) {
            Ok(_) => {
                if advance {
                    self.advance_row_after_edit(editor);
                }
                true
            }
            Err(_) => false,
        }
    }

    fn build_command_for_text(
        &self,
        editor: &EditorState,
        buffer: &str,
    ) -> Result<Option<DomainCommand>, CellParseError> {
        let Some(project) = editor.project() else {
            return Ok(None);
        };
        let Some(order) = self.selected_order(project) else {
            return Ok(None);
        };
        let pattern_id = order.order.cells[self.selection.channel.index()].ok_or_else(|| {
            CellParseError::new(format!(
                "No pattern is assigned to {} at this order row",
                channel_full_name(self.selection.channel)
            ))
        })?;
        match self.selection.field {
            CellField::Note => {
                let value = parse_note_token(self.selection.channel, buffer)?;
                self.build_note_command_with(project, pattern_id, value)
            }
            CellField::Instrument => {
                let instrument = parse_instrument_token(buffer)?;
                Ok(Some(DomainCommand::SetInstrument {
                    pattern: pattern_id,
                    row: RowIndex(self.selection.row),
                    instrument,
                }))
            }
            CellField::Volume => {
                let volume = parse_volume_token(buffer)?;
                Ok(Some(DomainCommand::SetVolume {
                    pattern: pattern_id,
                    row: RowIndex(self.selection.row),
                    volume,
                }))
            }
            CellField::Effect => {
                let mut effect = parse_effect_token(buffer)?;
                if let Some(event) = effect.as_mut() {
                    event.column = self.effect_column;
                }
                Ok(Some(DomainCommand::SetEffect {
                    pattern: pattern_id,
                    row: RowIndex(self.selection.row),
                    column: self.effect_column,
                    effect,
                }))
            }
        }
    }

    fn build_note_command(
        &self,
        editor: &EditorState,
        value: Option<NoteValue>,
    ) -> Result<Option<DomainCommand>, ()> {
        let Some(project) = editor.project() else {
            return Ok(None);
        };
        let Some(order) = self.selected_order(project) else {
            return Ok(None);
        };
        let Some(pattern_id) = order.order.cells[self.selection.channel.index()] else {
            return Ok(None);
        };
        self.build_note_command_with(project, pattern_id, value)
            .map_err(|_| ())
    }

    fn build_note_command_with(
        &self,
        project: &Project,
        pattern_id: PatternId,
        value: Option<NoteValue>,
    ) -> Result<Option<DomainCommand>, CellParseError> {
        let articulation = if value.is_some() {
            project
                .patterns
                .iter()
                .find(|pattern| pattern.id == pattern_id)
                .and_then(|pattern| pattern_row_at(pattern, self.selection.row))
                .and_then(|row| row.note.as_ref())
                .map(|note| note.articulation)
                .unwrap_or(Articulation::Normal)
        } else {
            Articulation::Normal
        };
        let note = value.map(|value| NoteEvent {
            value,
            articulation,
        });
        Ok(Some(DomainCommand::SetNote {
            pattern: pattern_id,
            row: RowIndex(self.selection.row),
            note,
        }))
    }

    fn build_command_for_clear(&self, editor: &EditorState) -> Option<DomainCommand> {
        let project = editor.project()?;
        let order = self.selected_order(project)?;
        let pattern_id = order.order.cells[self.selection.channel.index()]?;
        Some(match self.selection.field {
            CellField::Note => DomainCommand::SetNote {
                pattern: pattern_id,
                row: RowIndex(self.selection.row),
                note: None,
            },
            CellField::Instrument => DomainCommand::SetInstrument {
                pattern: pattern_id,
                row: RowIndex(self.selection.row),
                instrument: None,
            },
            CellField::Volume => DomainCommand::SetVolume {
                pattern: pattern_id,
                row: RowIndex(self.selection.row),
                volume: None,
            },
            CellField::Effect => DomainCommand::SetEffect {
                pattern: pattern_id,
                row: RowIndex(self.selection.row),
                column: self.effect_column,
                effect: None,
            },
        })
    }
}

/// Stable widget ID for one virtualized tracker cell.
pub fn cell_widget_id(row: u32, channel: Channel, field: CellField) -> Id {
    Id::unique((
        "chipcomposer-beta-tracker-cell",
        row,
        channel.index(),
        field.index(),
    ))
}

/// Full display name for one canonical channel.
pub fn channel_full_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Pulse1 => "Pulse 1",
        Channel::Pulse2 => "Pulse 2",
        Channel::Triangle => "Triangle",
        Channel::Noise => "Noise",
        Channel::Dmc => "DMC",
    }
}

/// Non-color channel identifier shown in headers and cells.
pub fn channel_short_code(channel: Channel) -> &'static str {
    match channel {
        Channel::Pulse1 => "P1",
        Channel::Pulse2 => "P2",
        Channel::Triangle => "TRI",
        Channel::Noise => "NOI",
        Channel::Dmc => "DMC",
    }
}

/// Channel color accents from the proposed design language.
pub fn channel_color(channel: Channel) -> Color32 {
    match channel {
        Channel::Pulse1 => Color32::from_rgb(0xFA, 0xCC, 0x15),
        Channel::Pulse2 => Color32::from_rgb(0xFB, 0x92, 0x3C),
        Channel::Triangle => Color32::from_rgb(0x4A, 0xDE, 0x80),
        Channel::Noise => Color32::from_rgb(0xE5, 0xE7, 0xEB),
        Channel::Dmc => Color32::from_rgb(0x38, 0xBD, 0xF8),
    }
}

fn is_chromatic_channel(channel: Channel) -> bool {
    matches!(
        channel,
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle
    )
}

fn pattern_row_at(pattern: &Pattern, row: u32) -> Option<&PatternRow> {
    pattern
        .rows
        .binary_search_by_key(&row, |row| row.row.0)
        .ok()
        .map(|index| &pattern.rows[index])
}

fn format_cell_from_row(row: Option<&PatternRow>, field: CellField, effect_column: u8) -> String {
    match field {
        CellField::Note => row
            .and_then(|row| row.note.as_ref())
            .map(format_note_event)
            .unwrap_or_else(|| "---".to_owned()),
        CellField::Instrument => format_instrument_id(row.and_then(|row| row.instrument)),
        CellField::Volume => format_volume(row.and_then(|row| row.volume.as_ref())),
        CellField::Effect => format_effect_event(row.and_then(|row| {
            row.effects
                .iter()
                .find(|effect| effect.column == effect_column)
        })),
    }
}

fn effect_registry() -> &'static EffectRegistry {
    static REGISTRY: OnceLock<EffectRegistry> = OnceLock::new();
    REGISTRY.get_or_init(EffectRegistry::with_provisional_builtins)
}

/// Parse one tracker note token.
pub fn parse_note_token(
    channel: Channel,
    token: &str,
) -> Result<Option<NoteValue>, CellParseError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || matches!(trimmed, "---" | "--" | ".") {
        return Ok(None);
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper == "CUT" || upper == "1" {
        return Ok(Some(NoteValue::Cut));
    }
    if upper == "REL" || upper == "RELEASE" {
        return Ok(Some(NoteValue::Release));
    }
    match channel {
        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle => {
            if let Some(rest) = upper.strip_prefix('M') {
                let midi = rest
                    .parse::<u8>()
                    .ok()
                    .filter(|midi| *midi <= 127)
                    .ok_or_else(|| CellParseError::new("raw MIDI note must be M000..M127"))?;
                Ok(Some(NoteValue::Chromatic {
                    midi: MidiNote(midi),
                }))
            } else {
                let midi = parse_chromatic_note(&upper).ok_or_else(|| {
                    CellParseError::new("chromatic note must look like C-4 or C#4")
                })?;
                Ok(Some(NoteValue::Chromatic { midi }))
            }
        }
        Channel::Noise => {
            let rest = upper
                .strip_prefix('P')
                .or_else(|| upper.strip_prefix('N'))
                .ok_or_else(|| CellParseError::new("noise note must be P00..P15"))?;
            let period = rest
                .parse::<u8>()
                .ok()
                .filter(|value| *value <= 15)
                .ok_or_else(|| CellParseError::new("noise period must be P00..P15"))?;
            Ok(Some(NoteValue::Noise {
                period: PeriodIndex(period),
            }))
        }
        Channel::Dmc => {
            let rest = upper
                .strip_prefix('R')
                .or_else(|| upper.strip_prefix('D'))
                .ok_or_else(|| CellParseError::new("DMC note must be R00..R15"))?;
            let rate = rest
                .parse::<u8>()
                .ok()
                .filter(|value| *value <= 15)
                .ok_or_else(|| CellParseError::new("DMC rate must be R00..R15"))?;
            Ok(Some(NoteValue::Dmc {
                rate: PeriodIndex(rate),
            }))
        }
    }
}

/// Parse a scientific-pitch tracker token such as `C-4` or `C#4` to MIDI.
pub fn parse_chromatic_note(token: &str) -> Option<MidiNote> {
    let token = token.trim();
    if !token.is_ascii() || token.is_empty() {
        return None;
    }
    let bytes = token.as_bytes();
    let letter = bytes[0].to_ascii_uppercase();
    let semitone = match letter {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut index = 1;
    let mut accidental = 0i32;
    if index < bytes.len() {
        match bytes[index] {
            b'-' => index += 1,
            b'#' => {
                accidental = 1;
                index += 1;
            }
            b'b' | b'B' => {
                accidental = -1;
                index += 1;
            }
            _ => {}
        }
    }
    if index >= bytes.len() {
        return None;
    }
    let octave = std::str::from_utf8(&bytes[index..])
        .ok()?
        .parse::<i32>()
        .ok()?;
    if !(0..=9).contains(&octave) {
        return None;
    }
    let midi = (octave + 1) * 12 + semitone + accidental;
    if (0..=127).contains(&midi) {
        Some(MidiNote(midi as u8))
    } else {
        None
    }
}

/// Format a chromatic MIDI note in tracker notation (`C-4`, `C#4`).
pub fn format_midi_note(midi: MidiNote) -> String {
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(midi.0 / 12) - 1;
    if octave < 0 {
        return format!("M{:03}", midi.0);
    }
    let name = names[(midi.0 % 12) as usize];
    let separator = if name.ends_with('#') { "" } else { "-" };
    format!("{name}{separator}{octave}")
}

/// Format a note value for display.
pub fn format_note_value(value: &NoteValue) -> String {
    match value {
        NoteValue::Chromatic { midi } => format_midi_note(*midi),
        NoteValue::Noise { period } => format!("P{:02}", period.0),
        NoteValue::Dmc { rate } => format!("R{:02}", rate.0),
        NoteValue::Cut => "CUT".to_owned(),
        NoteValue::Release => "REL".to_owned(),
    }
}

/// Format a note event for display, marking legato articulation with `~`.
pub fn format_note_event(note: &NoteEvent) -> String {
    let mut text = format_note_value(&note.value);
    if note.articulation == Articulation::Legato {
        text.push('~');
    }
    text
}

/// Parse one instrument token.
pub fn parse_instrument_token(token: &str) -> Result<Option<InstrumentId>, CellParseError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || matches!(trimmed, "---" | "--" | ".") {
        return Ok(None);
    }
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let id = digits
        .parse::<u32>()
        .map_err(|_| CellParseError::new("instrument must be a decimal project-local ID"))?;
    Ok(Some(InstrumentId(id)))
}

/// Format an instrument ID for display.
pub fn format_instrument_id(id: Option<InstrumentId>) -> String {
    match id {
        Some(id) if id.0 < 1000 => format!("{:03}", id.0),
        Some(id) => id.0.to_string(),
        None => "---".to_owned(),
    }
}

/// Parse one volume token.
pub fn parse_volume_token(token: &str) -> Result<Option<VolumeOperation>, CellParseError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || matches!(trimmed, "---" | "--" | ".") {
        return Ok(None);
    }
    let upper = trimmed.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix('V') {
        let value = parse_u8_auto(rest).ok_or_else(|| {
            CellParseError::new("volume must be a numeric byte with optional V prefix")
        })?;
        return Ok(Some(VolumeOperation::Set { value }));
    }
    if upper.starts_with('+') || upper.starts_with('-') {
        let offset = upper
            .parse::<i8>()
            .map_err(|_| CellParseError::new("volume offset must be a signed byte such as -02"))?;
        return Ok(Some(VolumeOperation::DriverOffset { offset }));
    }
    let value = parse_u8_auto(&upper).ok_or_else(|| {
        CellParseError::new(
            "volume must be a numeric byte with optional V prefix or a signed offset",
        )
    })?;
    Ok(Some(VolumeOperation::Set { value }))
}

/// Format a volume operation for display.
pub fn format_volume(operation: Option<&VolumeOperation>) -> String {
    match operation {
        Some(VolumeOperation::Set { value }) => format!("V{value:02}"),
        Some(VolumeOperation::DriverOffset { offset }) => format!("{offset:+03}"),
        None => "---".to_owned(),
    }
}

/// Parse one effect token using the provisional built-in registry mnemonics.
pub fn parse_effect_token(token: &str) -> Result<Option<EffectEvent>, CellParseError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || matches!(trimmed, "---" | "--" | ".") {
        return Ok(None);
    }
    let upper = trimmed.to_ascii_uppercase();
    let spec = effect_registry()
        .specs()
        .filter(|spec| upper.starts_with(&spec.mnemonic.to_ascii_uppercase()))
        .max_by_key(|spec| spec.mnemonic.len())
        .ok_or_else(|| CellParseError::new("unknown effect mnemonic"))?;
    let rest = trimmed
        .get(spec.mnemonic.len()..)
        .unwrap_or_default()
        .trim();
    let operand = parse_effect_operand(spec.operand, rest)?;
    Ok(Some(EffectEvent {
        column: 0,
        effect: spec.id.clone(),
        operand,
    }))
}

fn parse_effect_operand(
    kind: EffectOperandKind,
    text: &str,
) -> Result<EffectOperand, CellParseError> {
    match kind {
        EffectOperandKind::None => {
            if text.is_empty() || matches!(text, "0" | "--" | "-") {
                Ok(EffectOperand::None)
            } else {
                Err(CellParseError::new("effect takes no operand"))
            }
        }
        EffectOperandKind::Byte => parse_u8_auto(text)
            .map(EffectOperand::Byte)
            .ok_or_else(|| CellParseError::new("effect operand must be one byte")),
        EffectOperandKind::Word => parse_u16_auto(text)
            .map(EffectOperand::Word)
            .ok_or_else(|| CellParseError::new("effect operand must be one word")),
        EffectOperandKind::Pair => parse_pair_operand(text),
        EffectOperandKind::Signed => {
            let trimmed = text.strip_prefix('+').unwrap_or(text);
            trimmed
                .parse::<i16>()
                .map(EffectOperand::Signed)
                .map_err(|_| CellParseError::new("effect operand must be a signed word"))
        }
        _ => Err(CellParseError::new("unsupported effect operand kind")),
    }
}

fn parse_pair_operand(text: &str) -> Result<EffectOperand, CellParseError> {
    if let Some((high, low)) = text.split_once([':', ',', '/']) {
        let high = parse_u8_auto(high)
            .ok_or_else(|| CellParseError::new("pair high value must be a byte"))?;
        let low = parse_u8_auto(low)
            .ok_or_else(|| CellParseError::new("pair low value must be a byte"))?;
        return Ok(EffectOperand::Pair { high, low });
    }
    if text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        let bytes = text.as_bytes();
        let digit =
            |byte: u8| -> Option<u8> { (byte as char).to_digit(16).map(|value| value as u8) };
        if let (Some(high), Some(low)) = (digit(bytes[0]), digit(bytes[1])) {
            return Ok(EffectOperand::Pair { high, low });
        }
    }
    Err(CellParseError::new(
        "pair operand must be H:L or two hex nibbles",
    ))
}

/// Format an effect event for display using its registry mnemonic when known.
pub fn format_effect_event(event: Option<&EffectEvent>) -> String {
    let Some(event) = event else {
        return "---".to_owned();
    };
    let mnemonic = effect_registry()
        .get(&event.effect)
        .map(|spec| spec.mnemonic.clone())
        .unwrap_or_else(|| event.effect.0.clone());
    let operand = match &event.operand {
        EffectOperand::None => String::new(),
        EffectOperand::Byte(value) => value.to_string(),
        EffectOperand::Word(value) => value.to_string(),
        EffectOperand::Pair { high, low } => format!("{high}:{low}"),
        EffectOperand::Signed(value) => format!("{value:+}"),
    };
    format!("{mnemonic}{operand}")
}

fn parse_u8_auto(text: &str) -> Option<u8> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u8::from_str_radix(hex, 16).ok();
    }
    if let Ok(decimal) = text.parse::<u8>() {
        return Some(decimal);
    }
    if !text.is_empty() && text.len() <= 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return u8::from_str_radix(text, 16).ok();
    }
    None
}

fn parse_u16_auto(text: &str) -> Option<u16> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u16::from_str_radix(hex, 16).ok();
    }
    if let Ok(decimal) = text.parse::<u16>() {
        return Some(decimal);
    }
    if !text.is_empty() && text.len() <= 4 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return u16::from_str_radix(text, 16).ok();
    }
    None
}

fn physical_note_from_key(key: Key, base_octave: i8) -> Option<u8> {
    let (octave_offset, semitone) = match key {
        Key::Z => (0, 0),
        Key::S => (0, 1),
        Key::X => (0, 2),
        Key::D => (0, 3),
        Key::C => (0, 4),
        Key::V => (0, 5),
        Key::G => (0, 6),
        Key::B => (0, 7),
        Key::H => (0, 8),
        Key::N => (0, 9),
        Key::J => (0, 10),
        Key::M => (0, 11),
        Key::Q => (1, 0),
        Key::Num2 => (1, 1),
        Key::W => (1, 2),
        Key::Num3 => (1, 3),
        Key::E => (1, 4),
        Key::R => (1, 5),
        Key::Num5 => (1, 6),
        Key::T => (1, 7),
        Key::Num6 => (1, 8),
        Key::Y => (1, 9),
        Key::Num7 => (1, 10),
        Key::U => (1, 11),
        _ => return None,
    };
    let octave = i32::from(base_octave) + octave_offset;
    let midi = (octave + 1) * 12 + semitone;
    (0..=127).contains(&midi).then_some(midi as u8)
}

/// Show the virtualized five-channel tracker.
pub fn show_tracker(
    ui: &mut Ui,
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    high_contrast: bool,
) {
    let palette = Palette::new(high_contrast);
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut tracker.physical_piano_mode,
            "Physical piano keys (QWERTY positions)",
        );
        let audition_before = tracker.audition_physical_keys;
        ui.checkbox(
            &mut tracker.audition_physical_keys,
            "Audition physical keys",
        );
        if audition_before && !tracker.audition_physical_keys {
            tracker.release_all_audition();
        }
        ui.label(format!("Piano octave: {}", tracker.piano_octave));
        if ui.button("Octave down").clicked() {
            tracker.piano_octave = tracker.piano_octave.saturating_sub(1).max(0);
        }
        if ui.button("Octave up").clicked() {
            tracker.piano_octave = tracker.piano_octave.saturating_add(1).min(8);
        }
        if ui.button("Refocus tracker cell").clicked() {
            tracker.focus_requested = true;
        }
        ui.separator();
        ui.label("Effect column:");
        for column in 0..=3 {
            if ui
                .selectable_label(tracker.effect_column == column, format!("Fx col {column}"))
                .clicked()
            {
                tracker.effect_column = column;
            }
        }
        ui.separator();
        if ui.button("Copy rows").clicked() {
            tracker.copy_selected_rows(editor);
        }
        if ui.button("Cut rows").clicked() {
            tracker.cut_selected_rows(editor);
        }
        if ui.button("Paste rows").clicked() {
            tracker.paste_selected_rows(editor);
        }
        if let Some(clipboard) = &tracker.clipboard {
            ui.label(format!(
                "Clipboard: {} rows from {}",
                clipboard.span_rows,
                channel_short_code(clipboard.channel)
            ));
        }
    });
    ui.small(
        "Active tracker routing when a cell is focused. Arrows/Tab move; Shift+Arrow selects rows; Ctrl+A selects all rows; Enter commits; Esc cancels; Delete clears; Ctrl+C/X/V copy/cut/paste; Ctrl+E/Ctrl+Shift+E cycle effect column; Ctrl+Z/Ctrl+Shift+Z undo/redo; physical piano keys apply when enabled; audition is opt-in and stops on release/focus loss.",
    );

    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    };
    tracker.sync_to_project(project);
    let Some(order) = tracker.selected_order(project) else {
        ui.label("The active project has no selectable song/section/order row.");
        return;
    };

    let mut channel_patterns: [Option<&Pattern>; Channel::COUNT] = [None; Channel::COUNT];
    for (index, slot) in channel_patterns.iter_mut().enumerate() {
        let channel = Channel::from_index(index).expect("canonical channel index");
        *slot = order.order.cells[channel.index()]
            .and_then(|id| project.patterns.iter().find(|pattern| pattern.id == id));
    }

    let title = format!(
        "Song: {} | Section: {} | Order {:02} ({} rows) | {}",
        order.song.name,
        order.section.name,
        order.order_index,
        order.order.row_count,
        match tracker.selected_channel_pattern(project) {
            Some(pattern) => format!("Pattern #{} {}", pattern.id.0, pattern.name),
            None => "No pattern in selected channel".to_owned(),
        }
    );
    ui.label(RichText::new(title).monospace());

    ui.horizontal_wrapped(|ui| {
        for channel in Channel::ALL {
            let pattern_text = match channel_patterns[channel.index()] {
                Some(pattern) => format!(
                    "{} {} (#{}, {} rows)",
                    channel_short_code(channel),
                    channel_full_name(channel),
                    pattern.id.0,
                    pattern.row_count
                ),
                None => format!(
                    "{} {} (no pattern)",
                    channel_short_code(channel),
                    channel_full_name(channel)
                ),
            };
            ui.label(
                RichText::new(pattern_text)
                    .monospace()
                    .color(channel_color(channel)),
            );
        }
    });
    ui.small("Fields per channel: Note Inst Vol Fx. Channel codes P1/P2/TRI/NOI/DMC identify channels without relying on color.");

    let summary = tracker.selected_cell_summary(project);
    let summary_response = ui.label(RichText::new(&summary).monospace().color(palette.focus));
    let summary_for_status = summary.clone();
    summary_response
        .widget_info(move || WidgetInfo::labeled(Role::Status, true, summary_for_status.clone()));

    let total_rows = order.order.row_count as usize;
    if total_rows == 0 {
        ui.label("Selected order row contains no rows.");
        return;
    }

    let selected = tracker.selection.clone();
    let entry = tracker.entry.clone();
    let selected_effect_column = tracker.effect_column;

    // show_rows computes row height from the current item spacing, so spacing
    // must be zeroed before the viewport math (not only inside the closure).
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let viewport_height = ui.available_height().max(TRACKER_ROW_HEIGHT);
    let content_height = total_rows as f32 * TRACKER_ROW_HEIGHT;
    let max_offset = (content_height - viewport_height).max(0.0);
    let mut scroll = egui::ScrollArea::both()
        .auto_shrink([false, false])
        .id_salt("chipcomposer_beta_tracker_grid");
    if let Some(target_row) = tracker.pending_scroll_to_row.take() {
        let target = (target_row as f32 * TRACKER_ROW_HEIGHT - viewport_height * 0.5
            + TRACKER_ROW_HEIGHT * 0.5)
            .clamp(0.0, max_offset);
        scroll = scroll.vertical_scroll_offset(target);
    }

    let mut clicked_cell: Option<(u32, Channel, CellField)> = None;
    let selected_cell = (selected.row, selected.channel, selected.field);
    scroll.show_rows(ui, TRACKER_ROW_HEIGHT, total_rows, |ui, row_range| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.set_min_width(TRACKER_TOTAL_WIDTH);
        for row_index in row_range {
            let row = row_index as u32;
            let (row_rect, _) = ui.allocate_exact_size(
                vec2(TRACKER_TOTAL_WIDTH, TRACKER_ROW_HEIGHT),
                Sense::hover(),
            );
            let painter = ui.painter();
            let row_selected = row == selected.row;
            painter.rect_filled(
                row_rect,
                0.0,
                if row_selected {
                    palette.selected_row_bg
                } else if row % 2 == 0 {
                    palette.row_bg
                } else {
                    palette.row_alt_bg
                },
            );
            if row % 4 == 0 {
                painter.line_segment(
                    [
                        pos2(row_rect.left(), row_rect.top()),
                        pos2(row_rect.right(), row_rect.top()),
                    ],
                    Stroke::new(1.0, palette.grid_line),
                );
            }
            let marker = if row_selected { ">" } else { " " };
            painter.text(
                pos2(row_rect.left() + 4.0, row_rect.center().y),
                Align2::LEFT_CENTER,
                format!("{marker}{row:04}"),
                FontId::monospace(12.0),
                if row_selected {
                    palette.focus
                } else {
                    palette.muted_text
                },
            );

            for channel in Channel::ALL {
                let channel_x =
                    row_rect.left() + ROW_HEADER_WIDTH + channel.index() as f32 * CHANNEL_WIDTH;
                painter.line_segment(
                    [
                        pos2(channel_x, row_rect.top()),
                        pos2(channel_x, row_rect.bottom()),
                    ],
                    Stroke::new(1.0, channel_color(channel).gamma_multiply(0.55)),
                );
                let pattern_row = channel_patterns[channel.index()]
                    .and_then(|pattern| pattern_row_at(pattern, row));
                let mut field_x = channel_x + CHANNEL_PADDING;
                for field in CellField::ALL {
                    let width = FIELD_WIDTHS[field.index()];
                    let cell_rect = egui::Rect::from_min_size(
                        pos2(field_x, row_rect.top()),
                        vec2(width, TRACKER_ROW_HEIGHT),
                    );
                    let is_selected = selected_cell == (row, channel, field);
                    let base_value =
                        format_cell_from_row(pattern_row, field, selected_effect_column);
                    let display_value = if is_selected && entry.is_some() {
                        let entry = entry.as_deref().unwrap_or_default();
                        if entry.is_empty() {
                            "_".to_owned()
                        } else {
                            format!("{entry}_")
                        }
                    } else {
                        base_value.clone()
                    };
                    if is_selected {
                        painter.rect_filled(cell_rect, 2.0, palette.selected_cell_bg);
                        painter.rect_stroke(
                            cell_rect,
                            2.0,
                            Stroke::new(2.0, palette.focus),
                            StrokeKind::Inside,
                        );
                    }
                    let text_color = if display_value == "---" {
                        palette.muted_text
                    } else if field == CellField::Note {
                        channel_color(channel)
                    } else {
                        palette.text
                    };
                    painter.text(
                        pos2(cell_rect.left() + 3.0, cell_rect.center().y),
                        Align2::LEFT_CENTER,
                        &display_value,
                        FontId::monospace(12.0),
                        text_color,
                    );

                    let widget_id = cell_widget_id(row, channel, field);
                    let response = ui.interact(cell_rect, widget_id, Sense::click());
                    let label = format!(
                        "Tracker cell {} row {:04} {}: {}",
                        channel_full_name(channel),
                        row,
                        field.label(),
                        if display_value.is_empty() {
                            "<empty>"
                        } else {
                            display_value.as_str()
                        }
                    );
                    let info_label = label.clone();
                    response.widget_info(move || {
                        WidgetInfo::labeled(Role::Cell, true, info_label.clone())
                    });
                    ui.ctx().accesskit_node_builder(widget_id, |node| {
                        node.set_selected(is_selected);
                    });
                    if response.has_focus() {
                        ui.ctx().memory_mut(|memory| {
                            memory.set_focus_lock_filter(
                                widget_id,
                                EventFilter {
                                    tab: true,
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    escape: true,
                                },
                            );
                        });
                    }
                    // egui also reports a fake click when a focused clickable
                    // widget receives Enter/Space. Tracker key handling already
                    // owns that gesture, so only pointer/accessibility clicks
                    // change selection here.
                    let keyboard_activation = ui.ctx().input(|input| {
                        input.key_pressed(Key::Enter) || input.key_pressed(Key::Space)
                    });
                    if response.clicked_by(egui::PointerButton::Primary)
                        || (response.clicked() && !keyboard_activation)
                    {
                        clicked_cell = Some((row, channel, field));
                    }
                    field_x += width + FIELD_GAP;
                }
            }
        }
    });

    if let Some((row, channel, field)) = clicked_cell {
        tracker.selection.row = row;
        tracker.selection.channel = channel;
        tracker.selection.field = field;
        tracker.entry = None;
        tracker.pending_scroll_to_row = Some(row);
        tracker.focus_requested = true;
    }
    if tracker.focus_requested {
        let id = cell_widget_id(
            tracker.selection.row,
            tracker.selection.channel,
            tracker.selection.field,
        );
        ui.ctx().memory_mut(|memory| memory.request_focus(id));
        tracker.focus_requested = false;
    }
}

struct Palette {
    row_bg: Color32,
    row_alt_bg: Color32,
    selected_row_bg: Color32,
    selected_cell_bg: Color32,
    grid_line: Color32,
    text: Color32,
    muted_text: Color32,
    focus: Color32,
}

impl Palette {
    fn new(high_contrast: bool) -> Self {
        if high_contrast {
            Self {
                row_bg: Color32::BLACK,
                row_alt_bg: Color32::from_gray(12),
                selected_row_bg: Color32::from_gray(24),
                selected_cell_bg: Color32::from_rgb(0, 0, 0),
                grid_line: Color32::from_gray(120),
                text: Color32::WHITE,
                muted_text: Color32::from_gray(200),
                focus: Color32::from_rgb(0xFF, 0xEE, 0x00),
            }
        } else {
            Self {
                row_bg: Color32::from_rgb(0x16, 0x1B, 0x22),
                row_alt_bg: Color32::from_rgb(0x1B, 0x21, 0x29),
                selected_row_bg: Color32::from_rgb(0x22, 0x2B, 0x36),
                selected_cell_bg: Color32::from_rgb(0x1E, 0x3A, 0x5A),
                grid_line: Color32::from_rgb(0x2A, 0x32, 0x3D),
                text: Color32::from_rgb(0xE5, 0xE7, 0xEB),
                muted_text: Color32::from_rgb(0x8B, 0x93, 0x9E),
                focus: Color32::from_rgb(0x93, 0xC5, 0xFD),
            }
        }
    }
}

/// Select the first arrangement occurrence of `pattern`.
pub fn select_pattern_occurrence(
    tracker: &mut TrackerState,
    project: &Project,
    pattern: PatternId,
    row: RowIndex,
    field: Option<CellField>,
) -> bool {
    for song in &project.songs {
        for section in &song.sections {
            for (order_index, order) in section.orders.iter().enumerate() {
                for channel in Channel::ALL {
                    if order.cells[channel.index()] == Some(pattern) {
                        tracker.selection.song = Some(song.id);
                        tracker.selection.section = Some(section.id);
                        tracker.selection.order = Some(order_index as u32);
                        tracker.selection.channel = channel;
                        tracker.selection.row = row.0.min(order.row_count.saturating_sub(1));
                        tracker.selection.field = field.unwrap_or(CellField::Note);
                        tracker.selection_anchor_row = None;
                        tracker.entry = None;
                        tracker.pending_scroll_to_row = Some(tracker.selection.row);
                        tracker.focus_requested = true;
                        return true;
                    }
                }
            }
        }
    }
    false
}
