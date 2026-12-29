//! Arrangement projection helpers and view state.
//!
//! Arrangement data lives exclusively in the canonical project (`Song`,
//! `Section`, `OrderRow`, `Pattern`). These helpers compute display/navigation
//! information from that data and never invent a parallel song model.

use std::collections::BTreeMap;
use std::sync::Arc;

use nes_domain::{Pattern, PatternId, Project, Section, Song};
use nes_hardware::Channel;

/// Beats per measure used for arrangement timeline display.
pub const BEATS_PER_MEASURE: u64 = 4;

/// Revision/session key for bounded arrangement-summary caches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArrangementCacheKey {
    session_id: u64,
    revision: u64,
}

/// GUI-local arrangement selection/filter state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArrangementState {
    /// Pattern selected in the pattern browser for occurrence navigation.
    pub selected_pattern: Option<PatternId>,
    /// Optional channel filter for the pattern browser.
    pub pattern_filter: Option<Channel>,
    use_counts_key: Option<ArrangementCacheKey>,
    use_counts: Arc<BTreeMap<PatternId, usize>>,
    occurrences_key: Option<(ArrangementCacheKey, PatternId, usize)>,
    occurrences: Arc<(usize, Vec<PatternOccurrence>)>,
}

impl ArrangementState {
    /// Create empty arrangement view state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep selection valid after edits/undo/redo/project replacement.
    pub fn sync_to_project(&mut self, project: &Project) {
        if let Some(selected) = self.selected_pattern
            && !project
                .patterns
                .iter()
                .any(|pattern| pattern.id == selected)
        {
            self.selected_pattern = None;
        }
    }

    /// Reset navigation state after opening/replacing a project.
    pub fn reset_for_open(&mut self) {
        self.selected_pattern = None;
        self.pattern_filter = None;
        self.use_counts_key = None;
        self.use_counts = Arc::new(BTreeMap::new());
        self.occurrences_key = None;
        self.occurrences = Arc::new((0, Vec::new()));
    }

    /// Return cached pattern use counts for this session/revision.
    ///
    /// The full project scan runs once per committed revision and is reused
    /// for subsequent frames; callers must pass the editor session/revision
    /// that produced `project`.
    pub fn pattern_use_counts_snapshot(
        &mut self,
        project: &Project,
        session_id: u64,
        revision: u64,
    ) -> Arc<BTreeMap<PatternId, usize>> {
        let key = ArrangementCacheKey {
            session_id,
            revision,
        };
        if self.use_counts_key != Some(key) {
            self.use_counts = Arc::new(pattern_use_counts(project));
            self.use_counts_key = Some(key);
        }
        Arc::clone(&self.use_counts)
    }

    /// Return cached limited occurrences for one pattern at this session/revision.
    pub fn pattern_occurrences_snapshot(
        &mut self,
        project: &Project,
        session_id: u64,
        revision: u64,
        pattern_id: PatternId,
        limit: usize,
    ) -> Arc<(usize, Vec<PatternOccurrence>)> {
        let key = (
            ArrangementCacheKey {
                session_id,
                revision,
            },
            pattern_id,
            limit,
        );
        if self.occurrences_key != Some(key) {
            self.occurrences = Arc::new(pattern_occurrences_limited(project, pattern_id, limit));
            self.occurrences_key = Some(key);
        }
        Arc::clone(&self.occurrences)
    }
}

/// Computed timeline span for one order row in a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderTimelineRow {
    /// Order-row index.
    pub order_index: u32,
    /// Inclusive absolute start row in the section.
    pub start_row: u64,
    /// Exclusive absolute end row in the section.
    pub end_row: u64,
    /// Inclusive first measure number shown for the order.
    pub measure_start: u64,
    /// Inclusive last measure number shown for the order.
    pub measure_end: u64,
    /// Order row length in rows.
    pub row_count: u32,
}

impl OrderTimelineRow {
    /// Human-readable row span.
    pub fn row_span_label(&self) -> String {
        if self.end_row > self.start_row {
            format!("rows {}..{}", self.start_row, self.end_row - 1)
        } else {
            format!("rows {}..{}", self.start_row, self.start_row)
        }
    }

    /// Human-readable measure span.
    pub fn measure_span_label(&self) -> String {
        if self.measure_start == self.measure_end {
            format!("M{}", self.measure_start)
        } else {
            format!("M{}..M{}", self.measure_start, self.measure_end)
        }
    }
}

/// Compute order spans, measures, and section total rows.
pub fn order_timeline(song: &Song, section: &Section) -> Vec<OrderTimelineRow> {
    let rows_per_beat = u64::from(song.timing.rows_per_beat.max(1));
    let rows_per_measure = rows_per_beat.saturating_mul(BEATS_PER_MEASURE).max(1);
    let mut start = 0_u64;
    let mut rows = Vec::with_capacity(section.orders.len());
    for (index, order) in section.orders.iter().enumerate() {
        let end = start.saturating_add(u64::from(order.row_count));
        let measure_start = start / rows_per_measure + 1;
        let measure_end = if end > start {
            (end - 1) / rows_per_measure + 1
        } else {
            measure_start
        };
        rows.push(OrderTimelineRow {
            order_index: u32::try_from(index).unwrap_or(u32::MAX),
            start_row: start,
            end_row: end,
            measure_start,
            measure_end,
            row_count: order.row_count,
        });
        start = end;
    }
    rows
}

/// Compute one visible order timeline row without allocating the full section
/// timeline vector. Used by virtualized order-matrix rendering.
pub fn order_timeline_row(
    song: &Song,
    section: &Section,
    order_index: usize,
) -> Option<OrderTimelineRow> {
    if order_index >= section.orders.len() {
        return None;
    }
    let rows_per_beat = u64::from(song.timing.rows_per_beat.max(1));
    let rows_per_measure = rows_per_beat.saturating_mul(BEATS_PER_MEASURE).max(1);
    let mut start = 0_u64;
    for (index, order) in section.orders.iter().enumerate().take(order_index + 1) {
        let end = start.saturating_add(u64::from(order.row_count));
        if index == order_index {
            let measure_start = start / rows_per_measure + 1;
            let measure_end = if end > start {
                (end - 1) / rows_per_measure + 1
            } else {
                measure_start
            };
            return Some(OrderTimelineRow {
                order_index: u32::try_from(index).unwrap_or(u32::MAX),
                start_row: start,
                end_row: end,
                measure_start,
                measure_end,
                row_count: order.row_count,
            });
        }
        start = end;
    }
    None
}

/// Combined section total rows and measures in one traversal.
pub fn section_totals(song: &Song, section: &Section) -> (u64, u64) {
    let rows_per_beat = u64::from(song.timing.rows_per_beat.max(1));
    let rows_per_measure = rows_per_beat.saturating_mul(BEATS_PER_MEASURE).max(1);
    let rows = section_total_rows(section);
    let measures = if rows == 0 {
        0
    } else {
        (rows - 1) / rows_per_measure + 1
    };
    (rows, measures)
}

/// Total rows in a section.
pub fn section_total_rows(section: &Section) -> u64 {
    section.orders.iter().fold(0_u64, |total, order| {
        total.saturating_add(u64::from(order.row_count))
    })
}

/// Total measures in a section for display.
pub fn section_total_measures(song: &Song, section: &Section) -> u64 {
    let rows_per_measure = u64::from(song.timing.rows_per_beat.max(1))
        .saturating_mul(BEATS_PER_MEASURE)
        .max(1);
    let rows = section_total_rows(section);
    if rows == 0 {
        0
    } else {
        (rows - 1) / rows_per_measure + 1
    }
}

/// One arrangement occurrence of a reusable pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternOccurrence {
    /// Owning song identity.
    pub song_id: nes_domain::SongId,
    /// Owning song display name.
    pub song_name: String,
    /// Owning section identity.
    pub section_id: nes_domain::SectionId,
    /// Owning section display name.
    pub section_name: String,
    /// Order-row index.
    pub order_index: u32,
    /// Channel column assigned the pattern.
    pub channel: Channel,
}

/// All order cells referencing one pattern, in canonical song/section/order order.
pub fn pattern_occurrences(project: &Project, pattern_id: PatternId) -> Vec<PatternOccurrence> {
    let mut occurrences = Vec::new();
    for song in &project.songs {
        for section in &song.sections {
            for (order_index, order) in section.orders.iter().enumerate() {
                for channel in Channel::ALL {
                    if order.cells[channel.index()] == Some(pattern_id) {
                        occurrences.push(PatternOccurrence {
                            song_id: song.id,
                            song_name: song.name.clone(),
                            section_id: section.id,
                            section_name: section.name.clone(),
                            order_index: u32::try_from(order_index).unwrap_or(u32::MAX),
                            channel,
                        });
                    }
                }
            }
        }
    }
    occurrences
}

/// Number of nonempty canonical rows in a pattern.
pub fn pattern_nonempty_rows(pattern: &Pattern) -> usize {
    pattern
        .rows
        .iter()
        .filter(|row| {
            row.note.is_some()
                || row.instrument.is_some()
                || row.volume.is_some()
                || !row.effects.is_empty()
        })
        .count()
}

/// Number of note/trigger events in a pattern.
pub fn pattern_note_count(pattern: &Pattern) -> usize {
    pattern.rows.iter().filter(|row| row.note.is_some()).count()
}

/// Vectorized use counts for all patterns in one project traversal.
pub fn pattern_use_counts(project: &Project) -> std::collections::BTreeMap<PatternId, usize> {
    let mut counts = std::collections::BTreeMap::new();
    for song in &project.songs {
        for section in &song.sections {
            for order in &section.orders {
                for channel in Channel::ALL {
                    if let Some(pattern) = order.cells[channel.index()] {
                        *counts.entry(pattern).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    counts
}

/// Count occurrences and return at most `limit` deterministic occurrences.
pub fn pattern_occurrences_limited(
    project: &Project,
    pattern_id: PatternId,
    limit: usize,
) -> (usize, Vec<PatternOccurrence>) {
    let mut count = 0usize;
    let mut limited = Vec::new();
    for song in &project.songs {
        for section in &song.sections {
            for (order_index, order) in section.orders.iter().enumerate() {
                for channel in Channel::ALL {
                    if order.cells[channel.index()] == Some(pattern_id) {
                        count += 1;
                        if limited.len() < limit {
                            limited.push(PatternOccurrence {
                                song_id: song.id,
                                song_name: song.name.clone(),
                                section_id: section.id,
                                section_name: section.name.clone(),
                                order_index: u32::try_from(order_index).unwrap_or(u32::MAX),
                                channel,
                            });
                        }
                    }
                }
            }
        }
    }
    (count, limited)
}

/// Compact summary label for a pattern given a precomputed use count.
pub fn pattern_browser_label_with_uses(pattern: &Pattern, uses: usize) -> String {
    format!(
        "#{} {} [{}] {} rows, {} notes, {} nonempty rows, {} uses",
        pattern.id.0,
        pattern.name,
        crate::tracker::channel_short_code(pattern.channel),
        pattern.row_count,
        pattern_note_count(pattern),
        pattern_nonempty_rows(pattern),
        uses
    )
}

/// Compact summary label for a pattern in the browser.
pub fn pattern_browser_label(project: &Project, pattern: &Pattern) -> String {
    let uses = pattern_occurrences(project, pattern.id).len();
    format!(
        "#{} {} [{}] {} rows, {} notes, {} nonempty rows, {} uses",
        pattern.id.0,
        pattern.name,
        crate::tracker::channel_short_code(pattern.channel),
        pattern.row_count,
        pattern_note_count(pattern),
        pattern_nonempty_rows(pattern),
        uses
    )
}

/// Count how many order cells in a section reference a channel pattern.
pub fn order_cell_label(project: &Project, pattern_id: Option<PatternId>) -> String {
    match pattern_id {
        None => "---".to_owned(),
        Some(id) => match project.patterns.iter().find(|pattern| pattern.id == id) {
            Some(pattern) => format!("#{} {}", pattern.id.0, pattern.name),
            None => format!("#{} (missing pattern)", id.0),
        },
    }
}
