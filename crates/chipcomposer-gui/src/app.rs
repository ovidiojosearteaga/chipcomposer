//! egui/eframe application shell, dock panels, and accessible editor controls.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Id, RichText, Role, Ui, WidgetInfo, WidgetText};
use egui_dock::{DockArea, DockState, Style, TabViewer};
use nes_domain::{
    AnalysisStage, CompositionMode, Diagnostic, DomainCommand, EffectRegistry, InstrumentId,
    InstrumentParameters, PatternId, ProjectLocation, RowIndex, RuleLayer, SectionId, Severity,
    SongId,
};
use nes_hardware::Channel;

use crate::editor::{EditorState, StatusKind};
use crate::piano_roll::PianoRollState;
use crate::tracker::{self, CellField, TrackerState};
use crate::workspace::{LayoutError, PanelTab, WorkspaceLayout, default_layout_path};

/// User-adjustable prototype appearance settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UiSettings {
    /// Use a high-contrast visual palette and bright focus treatment.
    pub high_contrast: bool,
    /// Use enlarged UI text via egui zoom.
    pub large_text: bool,
}

/// Pending workspace-layout command requested by the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAction {
    /// Persist current dock layout.
    Save,
    /// Restore the default layout.
    Reset,
}

/// GUI-local form and view state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlState {
    /// Package path input for Open.
    pub open_path: String,
    /// Package path input for Save.
    pub save_path: String,
    /// New-pattern name input.
    pub create_pattern_name: String,
    /// New-pattern row-count input.
    pub create_pattern_rows: String,
    /// New-pattern channel selection.
    pub create_pattern_channel: Channel,
    /// Resize-pattern row-count input.
    pub resize_pattern_rows: String,
    /// Rename-pattern text input.
    pub rename_pattern: String,
    /// Selected instrument in the inspector.
    pub selected_instrument: Option<InstrumentId>,
    /// Pending toolbar layout action.
    pub pending_layout_action: Option<LayoutAction>,
    /// Last workspace-layout notice.
    pub layout_notice: Option<String>,
    /// Whether replacing a dirty project with a new project awaits confirmation.
    pub pending_new_project_confirmation: bool,
}

impl Default for ControlState {
    fn default() -> Self {
        Self {
            open_path: String::new(),
            save_path: String::new(),
            create_pattern_name: String::new(),
            create_pattern_rows: "16".to_owned(),
            create_pattern_channel: Channel::Pulse1,
            resize_pattern_rows: String::new(),
            rename_pattern: String::new(),
            selected_instrument: None,
            pending_layout_action: None,
            layout_notice: None,
            pending_new_project_confirmation: false,
        }
    }
}

/// All state owned by the panel tree.
#[derive(Default)]
pub struct PanelsState {
    /// Headless editor/domain/persistence state.
    pub editor: EditorState,
    /// Tracker selection and input state.
    pub tracker: TrackerState,
    /// Piano-roll selection, zoom, scroll, and drag state.
    pub piano_roll: PianoRollState,
    /// GUI form/control state.
    pub controls: ControlState,
    /// Requested appearance settings.
    pub settings: UiSettings,
    /// Last appearance settings applied to the context.
    pub applied_settings: Option<UiSettings>,
}

/// Complete application state for the native shell and kittest harnesses.
pub struct AppState {
    /// Docked workspace layout.
    pub dock: DockState<PanelTab>,
    /// Panel/editor state.
    pub panels: PanelsState,
    /// Optional layout-cache path.
    pub layout_path: Option<PathBuf>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            dock: WorkspaceLayout::default_layout().dock,
            panels: PanelsState::default(),
            layout_path: None,
        }
    }
}

impl AppState {
    /// Create an application with the default workspace layout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Load a workspace layout if possible, otherwise retain the default layout.
    pub fn load_or_default_layout(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        match WorkspaceLayout::load_file(&path) {
            Ok(layout) => {
                self.dock = layout.dock;
                self.panels.controls.layout_notice =
                    Some(format!("Loaded workspace layout from {}", path.display()));
            }
            Err(error) => {
                self.dock = WorkspaceLayout::default_layout().dock;
                self.panels.controls.layout_notice =
                    Some(format!("Using default workspace layout ({error})"));
            }
        }
        self.layout_path = Some(path);
    }

    /// Save the current dock layout to a path.
    pub fn save_layout(&self, path: &Path) -> Result<(), LayoutError> {
        let layout = WorkspaceLayout {
            dock: self.dock.clone(),
        };
        layout.save_file(path)
    }

    /// Reset the workspace layout to the default four-panel arrangement.
    pub fn reset_layout(&mut self) {
        self.dock = WorkspaceLayout::default_layout().dock;
    }
}

/// Render the complete application inside an existing root `Ui`.
pub fn render_app(ui: &mut egui::Ui, state: &mut AppState) {
    apply_appearance(ui.ctx(), &mut state.panels);
    handle_tracker_keyboard(ui.ctx(), &mut state.panels);

    egui::Panel::top("chipcomposer_beta_top_bar").show(ui, |ui| {
        render_top_bar(ui, &mut state.panels);
    });
    process_layout_action(ui.ctx(), state);

    egui::Panel::bottom("chipcomposer_beta_status_bar").show(ui, |ui| {
        render_status_bar(ui, &mut state.panels);
    });

    egui::CentralPanel::default().show(ui, |ui| {
        let AppState { dock, panels, .. } = state;
        let mut viewer = PanelViewer { panels };
        DockArea::new(dock)
            .style(Style::from_egui(ui.style().as_ref()))
            .show_close_buttons(true)
            .show_add_buttons(false)
            .show_inside(ui, &mut viewer);
    });
    render_new_project_confirmation(ui.ctx(), &mut state.panels);
}

fn apply_appearance(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        settings,
        applied_settings,
        ..
    } = panels;
    if applied_settings.as_ref() == Some(settings) {
        return;
    }
    ctx.set_zoom_factor(if settings.large_text { 1.25 } else { 1.0 });
    let mut visuals = egui::Visuals::dark();
    if settings.high_contrast {
        visuals.override_text_color = Some(Color32::WHITE);
        visuals.panel_fill = Color32::BLACK;
        visuals.window_fill = Color32::BLACK;
        visuals.extreme_bg_color = Color32::BLACK;
        visuals.faint_bg_color = Color32::from_gray(18);
        visuals.widgets.noninteractive.bg_fill = Color32::BLACK;
        visuals.widgets.inactive.bg_fill = Color32::from_gray(18);
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.hovered.bg_fill = Color32::from_gray(42);
        visuals.widgets.active.bg_fill = Color32::from_gray(58);
        visuals.selection.bg_fill = Color32::from_rgb(0x00, 0x3A, 0x7A);
        visuals.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
        visuals.window_stroke = egui::Stroke::new(1.0, Color32::WHITE);
    }
    ctx.set_visuals(visuals);
    *applied_settings = Some(settings.clone());
}

fn handle_tracker_keyboard(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor, tracker, ..
    } = panels;
    if editor.project().is_none() || ctx.text_edit_focused() || ctx.any_popup_open() {
        return;
    }
    let selected_id = tracker::cell_widget_id(
        tracker.selection.row,
        tracker.selection.channel,
        tracker.selection.field,
    );
    if ctx.memory(|memory| memory.focused()) != Some(selected_id) {
        return;
    }
    let events = ctx.input(|input| input.events.clone());
    if events.is_empty() {
        return;
    }
    if tracker.handle_events(&events, editor) {
        ctx.request_repaint();
    }
}

fn process_layout_action(ctx: &egui::Context, state: &mut AppState) {
    let Some(action) = state.panels.controls.pending_layout_action.take() else {
        return;
    };
    match action {
        LayoutAction::Save => {
            let path = state
                .layout_path
                .clone()
                .unwrap_or_else(default_layout_path);
            match state.save_layout(&path) {
                Ok(()) => {
                    state.layout_path = Some(path.clone());
                    state.panels.controls.layout_notice =
                        Some(format!("Saved workspace layout to {}", path.display()));
                }
                Err(error) => {
                    state.panels.controls.layout_notice =
                        Some(format!("Workspace layout save failed: {error}"));
                }
            }
        }
        LayoutAction::Reset => {
            state.reset_layout();
            state.panels.controls.layout_notice =
                Some("Workspace layout reset to default layout".to_owned());
            if let Some(path) = state.layout_path.clone()
                && let Err(error) = state.save_layout(&path)
            {
                state.panels.controls.layout_notice =
                    Some(format!("Workspace layout reset; save failed: {error}"));
            }
        }
    }
    ctx.request_repaint();
}

fn start_new_project(
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    controls: &mut ControlState,
) -> bool {
    if editor.new_project().is_err() {
        return false;
    }
    tracker.selection = Default::default();
    tracker.entry = None;
    piano_roll.reset_for_open();
    if let Some(project) = editor.project() {
        tracker.sync_to_project(project);
        piano_roll.sync_to_project(tracker, project);
    }
    tracker.pending_scroll_to_row = Some(tracker.selection.row);
    tracker.focus_requested = true;
    controls.selected_instrument = None;
    controls.open_path.clear();
    controls.save_path.clear();
    controls.resize_pattern_rows.clear();
    controls.rename_pattern.clear();
    controls.pending_new_project_confirmation = false;
    true
}

fn render_new_project_confirmation(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        ..
    } = panels;
    if !controls.pending_new_project_confirmation {
        return;
    }
    let mut cancel = false;
    let mut discard = false;
    let modal = egui::Modal::new(Id::unique(
        "chipcomposer_beta_new_project_confirmation",
    ))
    .show(
        ctx,
        |ui| {
            ui.set_max_width(460.0);
            ui.heading("Unsaved changes");
            ui.label(
                "The current project has unsaved changes. Creating a new project will discard them.",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui.button("Discard and create new project").clicked() {
                    discard = true;
                }
            });
        },
    );
    if modal.should_close() || cancel {
        controls.pending_new_project_confirmation = false;
    }
    if discard {
        start_new_project(editor, tracker, piano_roll, controls);
    }
}

fn render_top_bar(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        settings,
        ..
    } = panels;
    ui.horizontal_wrapped(|ui| {
        ui.strong("ChipComposer Beta");
        ui.label("Internal prototype — no audible playback, MIDI, or musical export");
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("New Project").clicked() {
            if editor.is_dirty() {
                controls.pending_new_project_confirmation = true;
            } else {
                start_new_project(editor, tracker, piano_roll, controls);
            }
        }
        ui.separator();
        let path_label = ui.label("Project package path");
        let open_response = ui
            .add(
                egui::TextEdit::singleline(&mut controls.open_path)
                    .hint_text("path/to/project.chipcomposer")
                    .desired_width(300.0),
            )
            .labelled_by(path_label.id);
        let open_enter =
            open_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if ui.button("Open").clicked() || open_enter {
            let path = controls.open_path.trim().to_owned();
            if path.is_empty() {
                editor.report_ui_error("Enter a project package path to open.");
            } else if editor.open_path(&path).is_ok() {
                piano_roll.reset_for_open();
                if let Some(project) = editor.project() {
                    tracker.sync_to_project(project);
                    piano_roll.sync_to_project(tracker, project);
                }
                tracker.entry = None;
                tracker.pending_scroll_to_row = Some(tracker.selection.row);
                tracker.focus_requested = true;
                controls.selected_instrument = None;
                if controls.save_path.trim().is_empty() {
                    controls.save_path = path;
                }
                controls.resize_pattern_rows.clear();
                controls.rename_pattern.clear();
            }
        }
        if ui.button("Save layout").clicked() {
            controls.pending_layout_action = Some(LayoutAction::Save);
        }
        if ui.button("Reset layout").clicked() {
            controls.pending_layout_action = Some(LayoutAction::Reset);
        }
        if ui.button("Focus tracker").clicked() {
            tracker.focus_requested = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        let save_path_label = ui.label("Save package path");
        ui.add(
            egui::TextEdit::singleline(&mut controls.save_path)
                .hint_text("path/to/save.chipcomposer")
                .desired_width(300.0),
        )
        .labelled_by(save_path_label.id);
        if ui.button("Save").clicked() {
            let destination = if !controls.save_path.trim().is_empty() {
                Some(controls.save_path.trim().to_owned())
            } else if let Some(source) = editor.source_path() {
                Some(source.to_string_lossy().into_owned())
            } else if !controls.open_path.trim().is_empty() {
                Some(controls.open_path.trim().to_owned())
            } else {
                None
            };
            match destination {
                Some(destination) => {
                    if editor.save_path(&destination).is_ok() {
                        controls.save_path = destination;
                    }
                }
                None => editor.report_ui_error("Enter a destination package path before saving."),
            }
        }
        ui.separator();
        if ui
            .add_enabled(editor.can_undo(), egui::Button::new("Undo"))
            .clicked()
            && editor.undo().is_ok()
            && let Some(project) = editor.project()
        {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
        if ui
            .add_enabled(editor.can_redo(), egui::Button::new("Redo"))
            .clicked()
            && editor.redo().is_ok()
            && let Some(project) = editor.project()
        {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
        ui.separator();
        ui.checkbox(&mut settings.high_contrast, "High contrast");
        ui.checkbox(&mut settings.large_text, "Large text");
    });
    if let Some(notice) = &controls.layout_notice {
        ui.small(notice);
    }
}

fn render_status_bar(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor, tracker, ..
    } = panels;
    ui.horizontal_wrapped(|ui| {
        let status = editor.status();
        let color = match status.kind {
            StatusKind::Info => ui.visuals().text_color(),
            StatusKind::Warning => ui.visuals().warn_fg_color,
            StatusKind::Error => ui.visuals().error_fg_color,
        };
        let response = ui.label(RichText::new(&status.text).color(color));
        let text = status.text.clone();
        response.widget_info(move || WidgetInfo::labeled(Role::Status, true, text.clone()));
        if let Some(project) = editor.project() {
            ui.separator();
            ui.label(format!("Revision {}", project.metadata.revision));
            if editor.is_dirty() {
                ui.label("Modified");
            }
            ui.separator();
            let summary = tracker.selected_cell_summary(project);
            ui.label(RichText::new(summary).monospace());
        } else {
            ui.separator();
            ui.label("No project open");
        }
    });
}

struct PanelViewer<'a> {
    panels: &'a mut PanelsState,
}

impl TabViewer for PanelViewer<'_> {
    type Tab = PanelTab;

    fn id(&mut self, tab: &mut Self::Tab) -> Id {
        Id::unique(("chipcomposer_beta_panel", *tab))
    }

    fn title(&mut self, tab: &mut Self::Tab) -> WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Self::Tab) {
        match tab {
            PanelTab::Arrangement => show_arrangement_panel(ui, self.panels),
            PanelTab::PianoRoll => show_piano_roll_panel(ui, self.panels),
            PanelTab::Tracker => show_tracker_panel(ui, self.panels),
            PanelTab::Inspector => show_inspector_panel(ui, self.panels),
            PanelTab::Diagnostics => show_diagnostics_panel(ui, self.panels),
        }
    }

    fn scroll_bars(&self, _tab: &Self::Tab) -> [bool; 2] {
        [false, false]
    }
}

fn show_tracker_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        settings,
        ..
    } = panels;
    tracker::show_tracker(ui, editor, tracker, settings.high_contrast);
}

fn show_piano_roll_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        settings,
        ..
    } = panels;
    crate::piano_roll::show_piano_roll(ui, editor, tracker, piano_roll, settings.high_contrast);
}

enum SelectionRequest {
    Song(SongId),
    Section(SongId, SectionId),
    OrderCell {
        song: SongId,
        section: SectionId,
        order: u32,
        channel: Channel,
    },
}

fn apply_selection_request(
    tracker: &mut TrackerState,
    editor: &EditorState,
    request: SelectionRequest,
) {
    match request {
        SelectionRequest::Song(song) => {
            tracker.selection.song = Some(song);
            tracker.selection.section = None;
            tracker.selection.order = None;
            tracker.selection.row = 0;
            tracker.selection.field = CellField::Note;
            tracker.entry = None;
            if let Some(project) = editor.project() {
                tracker.sync_to_project(project);
            }
            tracker.focus_requested = true;
        }
        SelectionRequest::Section(song, section) => {
            tracker.selection.song = Some(song);
            tracker.selection.section = Some(section);
            tracker.selection.order = None;
            tracker.selection.row = 0;
            tracker.selection.field = CellField::Note;
            tracker.entry = None;
            if let Some(project) = editor.project() {
                tracker.sync_to_project(project);
            }
            tracker.focus_requested = true;
        }
        SelectionRequest::OrderCell {
            song,
            section,
            order,
            channel,
        } => {
            tracker.selection.song = Some(song);
            tracker.selection.section = Some(section);
            tracker.selection.order = Some(order);
            tracker.selection.channel = channel;
            tracker.selection.row = 0;
            tracker.selection.field = CellField::Note;
            tracker.entry = None;
            tracker.pending_scroll_to_row = Some(0);
            tracker.focus_requested = true;
        }
    }
}

fn apply_commands(
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    commands: Vec<DomainCommand>,
) {
    for command in commands {
        if editor.apply(command).is_ok()
            && let Some(project) = editor.project()
        {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
    }
}

fn show_arrangement_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        ..
    } = panels;
    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    };
    let mut selection_request: Option<SelectionRequest> = None;
    let mut commands: Vec<DomainCommand> = Vec::new();
    let mut ui_error: Option<String> = None;

    ui.heading("Songs");
    for song in &project.songs {
        let selected = tracker.selection.song == Some(song.id);
        if ui
            .selectable_label(selected, format!("{} (#{})", song.name, song.id.0))
            .clicked()
        {
            selection_request = Some(SelectionRequest::Song(song.id));
        }
    }

    let selected_song = project
        .songs
        .iter()
        .find(|song| Some(song.id) == tracker.selection.song)
        .or_else(|| project.songs.first());
    if let Some(song) = selected_song {
        ui.separator();
        ui.heading(format!("Sections — {}", song.name));
        for section in &song.sections {
            let selected = tracker.selection.section == Some(section.id);
            if ui
                .selectable_label(selected, format!("{} (#{})", section.name, section.id.0))
                .clicked()
            {
                selection_request = Some(SelectionRequest::Section(song.id, section.id));
            }
        }
        let selected_section = song
            .sections
            .iter()
            .find(|section| Some(section.id) == tracker.selection.section)
            .or_else(|| song.sections.first());
        if let Some(section) = selected_section {
            ui.separator();
            ui.heading("Order matrix");
            egui::ScrollArea::vertical()
                .id_salt("order_matrix_scroll")
                .max_height(220.0)
                .show(ui, |ui| {
                    for (order_index, order) in section.orders.iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.monospace(format!("{:02} ({:>4})", order_index, order.row_count));
                            for channel in Channel::ALL {
                                let pattern = order.cells[channel.index()].and_then(|id| {
                                    project.patterns.iter().find(|pattern| pattern.id == id)
                                });
                                let text = match pattern {
                                    Some(pattern) => format!(
                                        "{}:{}",
                                        tracker::channel_short_code(channel),
                                        pattern.name
                                    ),
                                    None => {
                                        format!("{}:---", tracker::channel_short_code(channel))
                                    }
                                };
                                let selected = tracker.selection.order == Some(order_index as u32)
                                    && tracker.selection.channel == channel;
                                if ui.selectable_label(selected, text).clicked() {
                                    selection_request = Some(SelectionRequest::OrderCell {
                                        song: song.id,
                                        section: section.id,
                                        order: order_index as u32,
                                        channel,
                                    });
                                }
                            }
                        });
                    }
                });

            ui.separator();
            ui.heading("Pattern actions");
            let selected_order_index = tracker
                .selection
                .order
                .filter(|order| (*order as usize) < section.orders.len())
                .unwrap_or(0);
            let current_pattern = tracker.selected_channel_pattern(project);
            match current_pattern {
                Some(pattern) => ui.label(format!(
                    "Current pattern: #{} {} ({} rows, {})",
                    pattern.id.0,
                    pattern.name,
                    pattern.row_count,
                    tracker::channel_full_name(pattern.channel)
                )),
                None => ui.label("No pattern assigned to the selected channel cell."),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label("Assign pattern to selected cell:");
                for pattern in project
                    .patterns
                    .iter()
                    .filter(|pattern| pattern.channel == tracker.selection.channel)
                {
                    let selected = current_pattern.is_some_and(|current| current.id == pattern.id);
                    if ui
                        .selectable_label(selected, format!("#{} {}", pattern.id.0, pattern.name))
                        .clicked()
                    {
                        commands.push(DomainCommand::SetOrderPattern {
                            song: song.id,
                            section: section.id,
                            order: selected_order_index,
                            channel: tracker.selection.channel,
                            pattern: Some(pattern.id),
                        });
                    }
                }
                if ui.button("Clear cell").clicked() {
                    commands.push(DomainCommand::SetOrderPattern {
                        song: song.id,
                        section: section.id,
                        order: selected_order_index,
                        channel: tracker.selection.channel,
                        pattern: None,
                    });
                }
            });

            if let Some(pattern) = current_pattern {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Duplicate pattern").clicked() {
                        commands.push(DomainCommand::DuplicatePattern { source: pattern.id });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let rows_label = ui.label("Resize rows");
                    ui.add(
                        egui::TextEdit::singleline(&mut controls.resize_pattern_rows)
                            .hint_text("e.g. 64")
                            .desired_width(70.0),
                    )
                    .labelled_by(rows_label.id);
                    if ui.button("Resize pattern").clicked() {
                        match controls.resize_pattern_rows.trim().parse::<u32>() {
                            Ok(rows) => commands.push(DomainCommand::ResizePattern {
                                pattern: pattern.id,
                                rows,
                            }),
                            Err(_) => {
                                ui_error = Some(
                                    "Pattern row count must be an unsigned integer".to_owned(),
                                );
                            }
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let name_label = ui.label("Rename pattern");
                    ui.add(
                        egui::TextEdit::singleline(&mut controls.rename_pattern)
                            .hint_text("new name")
                            .desired_width(150.0),
                    )
                    .labelled_by(name_label.id);
                    if ui.button("Rename pattern").clicked() {
                        let name = controls.rename_pattern.trim().to_owned();
                        if name.is_empty() {
                            ui_error = Some("Enter a pattern name before renaming.".to_owned());
                        } else {
                            commands.push(DomainCommand::SetPatternName {
                                pattern: pattern.id,
                                name,
                            });
                        }
                    }
                });
            }

            ui.separator();
            ui.heading("Create pattern");
            ui.horizontal_wrapped(|ui| {
                let name_label = ui.label("New pattern name");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.create_pattern_name)
                        .hint_text("name")
                        .desired_width(150.0),
                )
                .labelled_by(name_label.id);
                let rows_label = ui.label("New pattern rows");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.create_pattern_rows)
                        .hint_text("16")
                        .desired_width(60.0),
                )
                .labelled_by(rows_label.id);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Channel:");
                for channel in Channel::ALL {
                    if ui
                        .selectable_label(
                            controls.create_pattern_channel == channel,
                            tracker::channel_short_code(channel),
                        )
                        .clicked()
                    {
                        controls.create_pattern_channel = channel;
                    }
                }
                if ui.button("Create pattern").clicked() {
                    let name = controls.create_pattern_name.trim().to_owned();
                    if name.is_empty() {
                        ui_error = Some("Enter a pattern name before creating.".to_owned());
                    } else {
                        match controls.create_pattern_rows.trim().parse::<u32>() {
                            Ok(rows) => commands.push(DomainCommand::CreatePattern {
                                name,
                                channel: controls.create_pattern_channel,
                                rows,
                            }),
                            Err(_) => {
                                ui_error = Some(
                                    "Pattern row count must be an unsigned integer".to_owned(),
                                );
                            }
                        }
                    }
                }
            });
        }
    }

    if let Some(request) = selection_request {
        apply_selection_request(tracker, editor, request);
    }
    apply_commands(editor, tracker, piano_roll, commands);
    if let Some(message) = ui_error {
        editor.report_ui_error(message);
    }
}

fn show_inspector_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        ..
    } = panels;
    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    };
    ui.heading("Selected cell");
    ui.monospace(tracker.selected_cell_summary(project));
    ui.separator();
    ui.heading("Project");
    ui.label(format!("Title: {}", project.metadata.title));
    ui.label(format!("Revision: {}", project.metadata.revision));
    ui.label(format!(
        "Mode: {}",
        match project.validation.mode {
            CompositionMode::Composer => "Composer",
            CompositionMode::StrictTarget => "Strict Target",
        }
    ));
    ui.label(format!(
        "Driver: {} {}",
        project.export.driver.id, project.export.driver.version
    ));
    ui.small("Composer mode is a prototype path; Strict Target compatibility and production drivers are not claimed.");
    ui.separator();
    ui.heading("Instruments");
    let mut selected_instrument = None;
    for instrument in &project.instruments {
        let selected = controls.selected_instrument == Some(instrument.id);
        if ui
            .selectable_label(
                selected,
                format!(
                    "#{:03} {} [{}]",
                    instrument.id.0,
                    instrument.name,
                    instrument_kind_label(&instrument.parameters)
                ),
            )
            .clicked()
        {
            selected_instrument = Some(instrument.id);
        }
    }
    if let Some(instrument) = selected_instrument {
        controls.selected_instrument = Some(instrument);
    }
    let mut pending_command = None;
    let mut ui_error = None;
    if ui.button("Set selected row instrument").clicked() {
        match (
            controls.selected_instrument,
            tracker.selected_channel_pattern(project),
        ) {
            (Some(instrument), Some(pattern)) => {
                pending_command = Some(DomainCommand::SetInstrument {
                    pattern: pattern.id,
                    row: RowIndex(tracker.selection.row),
                    instrument: Some(instrument),
                });
            }
            (None, _) => ui_error = Some("Select an instrument first.".to_owned()),
            (_, None) => {
                ui_error = Some("No pattern is assigned to the selected channel cell.".to_owned());
            }
        }
    }
    ui.separator();
    ui.heading("Effect mnemonics (provisional registry)");
    for spec in EffectRegistry::with_provisional_builtins().specs() {
        ui.small(format!(
            "{} — {} ({})",
            spec.mnemonic, spec.description, spec.id.0
        ));
    }

    if let Some(command) = pending_command {
        apply_commands(editor, tracker, piano_roll, vec![command]);
    }
    if let Some(message) = ui_error {
        editor.report_ui_error(message);
    }
}

fn instrument_kind_label(parameters: &InstrumentParameters) -> &'static str {
    match parameters {
        InstrumentParameters::Pulse { .. } => "Pulse",
        InstrumentParameters::Triangle { .. } => "Triangle",
        InstrumentParameters::Noise { .. } => "Noise",
        InstrumentParameters::Dmc { .. } => "DMC",
    }
}

enum DiagnosticNavigation {
    Event {
        pattern: PatternId,
        row: RowIndex,
        field: Option<CellField>,
    },
    Instrument(InstrumentId),
}

fn show_diagnostics_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        controls,
        ..
    } = panels;
    ui.heading("Diagnostics");
    ui.small("Load warnings and command-result diagnostics only; this is not a complete initial validation report.");
    let diagnostics = editor.diagnostics().to_vec();
    let mut pending_nav: Option<DiagnosticNavigation> = None;
    egui::ScrollArea::vertical()
        .id_salt("diagnostics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if diagnostics.is_empty() {
                ui.label("No diagnostics in the current result.");
            }
            for diagnostic in &diagnostics {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format_diagnostic(diagnostic)).monospace());
                    match &diagnostic.location {
                        Some(ProjectLocation::Event {
                            pattern,
                            row,
                            field,
                        }) => {
                            if ui
                                .small_button(format!("Go to #{} row {:04}", pattern.0, row.0))
                                .clicked()
                            {
                                pending_nav = Some(DiagnosticNavigation::Event {
                                    pattern: *pattern,
                                    row: *row,
                                    field: CellField::from_field_id(&field.0),
                                });
                            }
                        }
                        Some(ProjectLocation::Instrument { instrument }) => {
                            if ui
                                .small_button(format!("Select instrument #{:03}", instrument.0))
                                .clicked()
                            {
                                pending_nav = Some(DiagnosticNavigation::Instrument(*instrument));
                            }
                        }
                        _ => {}
                    }
                });
            }
        });
    if let Some(navigation) = pending_nav {
        match navigation {
            DiagnosticNavigation::Event {
                pattern,
                row,
                field,
            } => {
                if let Some(project) = editor.project() {
                    tracker::select_pattern_occurrence(tracker, project, pattern, row, field);
                }
            }
            DiagnosticNavigation::Instrument(instrument) => {
                controls.selected_instrument = Some(instrument);
            }
        }
    }
}

fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    format!(
        "[{}] {} {}/{}: {} — {}",
        severity_label(diagnostic.severity),
        diagnostic.rule_id.0,
        layer_label(diagnostic.layer),
        stage_label(diagnostic.stage),
        diagnostic.message,
        format_location(&diagnostic.location)
    )
}

fn format_location(location: &Option<ProjectLocation>) -> String {
    match location {
        None => "project".to_owned(),
        Some(ProjectLocation::Song { song }) => format!("song #{}", song.0),
        Some(ProjectLocation::Section { song, section }) => {
            format!("song #{} section #{}", song.0, section.0)
        }
        Some(ProjectLocation::Cell {
            song,
            section,
            order,
            channel,
        }) => format!(
            "song #{} section #{} order {} {}",
            song.0, section.0, order, channel
        ),
        Some(ProjectLocation::PatternUse {
            song,
            section,
            order,
            channel,
            pattern,
        }) => format!(
            "song #{} section #{} order {} {} pattern #{}",
            song.0, section.0, order, channel, pattern.0
        ),
        Some(ProjectLocation::Event {
            pattern,
            row,
            field,
        }) => format!("pattern #{} row {:04} field {}", pattern.0, row.0, field.0),
        Some(ProjectLocation::Instrument { instrument }) => {
            format!("instrument #{:03}", instrument.0)
        }
        Some(ProjectLocation::Sample { sample }) => format!("sample #{}", sample.0),
        Some(ProjectLocation::Export) => "export".to_owned(),
        Some(_) => "location".to_owned(),
    }
}

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "ERROR",
        Severity::Warning => "WARNING",
        Severity::Info => "INFO",
    }
}

fn layer_label(layer: RuleLayer) -> &'static str {
    match layer {
        RuleLayer::Integrity => "Integrity",
        RuleLayer::Hardware => "Hardware",
        RuleLayer::Driver => "Driver",
        RuleLayer::Export => "Export",
        RuleLayer::Emulation => "Emulation",
        RuleLayer::ProductPolicy => "ProductPolicy",
    }
}

fn stage_label(stage: AnalysisStage) -> &'static str {
    match stage {
        AnalysisStage::SchemaReference => "SchemaReference",
        AnalysisStage::StaticHardware => "StaticHardware",
        AnalysisStage::DriverCapability => "DriverCapability",
        AnalysisStage::CompiledTimeline => "CompiledTimeline",
        AnalysisStage::ExportLayout => "ExportLayout",
        AnalysisStage::MeasuredRuntime => "MeasuredRuntime",
    }
}
