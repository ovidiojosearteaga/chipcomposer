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

use crate::arrangement::{self, ArrangementState};
use crate::autosave::{AutosaveManager, AutosaveStatus, RecoveryState};
use crate::editor::{EditorState, OpenOutcome, StatusKind};
use crate::mock_export::{MockExportFailure, MockExportManager, MockExportStatus};
use crate::piano_roll::PianoRollState;
use crate::playback::{DeviceStatus, LiveMonitorState, PlaybackManager};
use crate::project_io::{EditorJobCompletion, EditorJobs};
use crate::shortcuts::{ShortcutAction, ShortcutRouter};
use crate::tracker::{self, CellField, PhysicalAuditionEvent, TrackerState};
use crate::validation::ValidationManager;
use crate::workspace::{LayoutError, PanelTab, WorkspaceLayout, default_layout_path};

fn open_path_field_id() -> Id {
    Id::unique("chipcomposer_open_path_path")
}

/// Primary application modes from the proposed UX hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppMode {
    /// Compose workspace (default docked panels).
    #[default]
    Compose,
    /// Instrument inspection workspace.
    Instruments,
    /// DMC sample inspection workspace.
    Samples,
    /// Expanded arrangement workspace.
    Arrange,
    /// Export review and mock-export failure-injection workspace.
    Export,
}

impl AppMode {
    /// All modes in shortcut/tab order.
    pub const ALL: [Self; 5] = [
        Self::Compose,
        Self::Instruments,
        Self::Samples,
        Self::Arrange,
        Self::Export,
    ];

    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Compose => "Compose",
            Self::Instruments => "Instruments",
            Self::Samples => "Samples",
            Self::Arrange => "Arrange",
            Self::Export => "Export",
        }
    }
}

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
    /// Path awaiting confirmation before an Open replaces a dirty project.
    pub pending_open_confirmation: Option<String>,
    /// Whether recovery awaits explicit replacement confirmation for a dirty project.
    pub pending_recovery_confirmation: bool,
    /// Pattern selected for destructive deletion confirmation.
    pub pending_delete_pattern: Option<PatternId>,
    /// Transport seek destination input in absolute CPU cycles.
    pub seek_cycle: String,
    /// Effect column selected in the inspector/tracker editor (0..=3).
    pub effect_column: u8,
    /// Text token for inserting/editing an effect.
    pub effect_token: String,
    /// New song name form input.
    pub new_song_name: String,
    /// New section name form input.
    pub new_section_name: String,
    /// Section rename input.
    pub section_rename: String,
    /// Order-row row count form input.
    pub order_row_count: String,
    /// Requested output device name (empty = default device).
    pub audio_device: String,
    /// Mock export failure injection mode selected in Export mode.
    pub mock_export_failure: MockExportFailure,
    /// Request focus on the Open path field (shortcut/menu).
    pub pending_focus_open_path: bool,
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
            pending_open_confirmation: None,
            pending_recovery_confirmation: false,
            pending_delete_pattern: None,
            seek_cycle: "0".to_owned(),
            effect_column: 0,
            effect_token: String::new(),
            new_song_name: String::new(),
            new_section_name: String::new(),
            section_rename: String::new(),
            order_row_count: "64".to_owned(),
            audio_device: String::new(),
            mock_export_failure: MockExportFailure::None,
            pending_focus_open_path: false,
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
    /// Compilation/transport/audio orchestration state.
    pub playback: PlaybackManager,
    /// Background autosave and explicit recovery state.
    pub autosave: AutosaveManager,
    /// Background project package read/write jobs.
    pub jobs: EditorJobs,
    /// Arrangement view state (selected pattern/filter/navigation).
    pub arrangement: ArrangementState,
    /// Background domain validation manager.
    pub validation: ValidationManager,
    /// Background mock-export/failure-injection manager.
    pub mock_export: MockExportManager,
}

impl PanelsState {
    /// Clear transient keyboard/drag/preview state when the application window
    /// loses focus, preventing stuck physical-key/row-entry, drag, or preview
    /// notes on return.
    pub fn handle_window_focus_loss(&mut self) {
        let had_preview = self.playback.preview_active_channel_count() > 0;
        let _ = self.playback.stop_all_previews();
        let cleared_keys = self.tracker.handle_focus_lost();
        let cleared_drag = self.piano_roll.drag.take().is_some();
        if cleared_keys || cleared_drag || had_preview {
            self.editor
                .report_ui_info("Window focus lost: pending keyboard/drag/preview input cleared.");
        }
    }

    /// Clear tracker keyboard entry/held-key/preview state and any in-progress
    /// piano roll drag when egui keyboard focus moves away from the tracker
    /// cell (for example to another dock panel, a text field, or a dock drag).
    pub fn handle_widget_focus_lost(&mut self) {
        let _ = self.playback.stop_all_previews();
        let _ = self.tracker.handle_focus_lost();
        let _ = self.piano_roll.drag.take();
    }
}

/// Result of observing native window focus for one rendered pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowFocusObservation {
    /// Effective OS window focus after this pass's focus events.
    pub focused: bool,
    /// A focus-loss transition or `WindowFocused(false)` event occurred.
    pub lost_focus: bool,
    /// A focus-gain transition or `WindowFocused(true)` event occurred.
    pub gained_focus: bool,
    /// Keyboard input must be ignored for this pass (transition/unfocused).
    pub input_blocked: bool,
}

/// Complete application state for the native shell and kittest harnesses.
pub struct AppState {
    /// Docked workspace layout.
    pub dock: DockState<PanelTab>,
    /// Panel/editor state.
    pub panels: PanelsState,
    /// Optional layout-cache path.
    pub layout_path: Option<PathBuf>,
    /// Active primary application mode.
    pub mode: AppMode,
    /// Whether the Job center modal is open.
    pub show_job_center: bool,
    /// Whether the Settings modal is open.
    pub show_settings: bool,
    /// Whether the command palette modal is open.
    pub show_command_palette: bool,
    /// Whether the transport/monitor scope dialog is open.
    pub show_monitor: bool,
    /// Command palette filter query.
    pub command_palette_query: String,
    /// Currently selected match index in the command palette.
    pub command_palette_selection: usize,
    /// Request keyboard focus on the command-palette query field.
    pub command_palette_focus_requested: bool,
    /// Last observed window focus state (for focus-loss input cleanup).
    pub window_focused: bool,
    /// True while the current pass is a focus transition and keyboard input is
    /// quarantined.
    pub focus_transition_guard: bool,
    /// True while an input-method preedit is active; global shortcuts are
    /// suppressed until composition ends or the window loses focus.
    pub ime_composing: bool,
    /// Number of observed focus-loss transitions.
    pub focus_loss_count: u64,
    /// Number of observed focus-gain transitions.
    pub focus_gain_count: u64,
    /// Whether the tracker cell owned egui keyboard focus on the last pass.
    pub tracker_widget_focused: bool,
    /// Central application shortcut router.
    pub shortcuts: ShortcutRouter,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            dock: WorkspaceLayout::default_layout().dock,
            panels: PanelsState::default(),
            layout_path: None,
            mode: AppMode::Compose,
            show_job_center: false,
            show_settings: false,
            show_command_palette: false,
            show_monitor: false,
            command_palette_query: String::new(),
            command_palette_selection: 0,
            command_palette_focus_requested: false,
            window_focused: true,
            focus_transition_guard: false,
            ime_composing: false,
            focus_loss_count: 0,
            focus_gain_count: 0,
            tracker_widget_focused: false,
            shortcuts: ShortcutRouter::default(),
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

    /// Enable background autosave/recovery for an explicit recovery directory
    /// and start an asynchronous recovery scan.
    pub fn configure_autosave(&mut self, dir: impl Into<std::path::PathBuf>) {
        self.panels.autosave.configure(dir);
    }

    /// Enable background autosave/recovery using the host default state dir.
    pub fn configure_default_autosave(&mut self) {
        self.configure_autosave(crate::autosave::default_recovery_dir());
    }

    fn apply_window_focus(
        &mut self,
        focused: bool,
        saw_loss_event: bool,
        saw_gain_event: bool,
    ) -> WindowFocusObservation {
        let was_focused = self.window_focused;
        let lost_focus =
            (was_focused && !focused) || (saw_loss_event && (was_focused || saw_gain_event));
        let gained_focus =
            (!was_focused && focused) || (saw_gain_event && (!was_focused || saw_loss_event));
        if lost_focus {
            self.focus_loss_count = self.focus_loss_count.saturating_add(1);
        }
        if gained_focus {
            self.focus_gain_count = self.focus_gain_count.saturating_add(1);
        }
        let transition_guard = lost_focus || gained_focus || saw_loss_event || saw_gain_event;
        if transition_guard || !focused {
            self.panels.handle_window_focus_loss();
        }
        if lost_focus || !focused {
            self.ime_composing = false;
        }
        self.window_focused = focused;
        self.focus_transition_guard = transition_guard;
        WindowFocusObservation {
            focused,
            lost_focus,
            gained_focus,
            input_blocked: !focused || transition_guard,
        }
    }

    /// Observe native/egui window focus for the current rendered pass and
    /// apply focus-loss cleanup. Returns whether keyboard input is quarantined.
    pub fn observe_window_focus(&mut self, ctx: &egui::Context) -> WindowFocusObservation {
        let (focused, saw_loss_event, saw_gain_event) = ctx.input(|input| {
            let mut focused = input.focused && input.viewport().focused.unwrap_or(true);
            let mut saw_loss = false;
            let mut saw_gain = false;
            for event in &input.events {
                if let egui::Event::WindowFocused(value) = event {
                    focused = *value;
                    if *value {
                        saw_gain = true;
                    } else {
                        saw_loss = true;
                    }
                }
            }
            (focused, saw_loss, saw_gain)
        });
        self.apply_window_focus(focused, saw_loss_event, saw_gain_event)
    }

    /// Observe a native hidden/minimized eframe `App::logic` pass where no
    /// egui UI pass runs. Use only for the root viewport's focus state.
    pub fn observe_native_window_focus(&mut self, focused: bool) -> WindowFocusObservation {
        self.apply_window_focus(focused, false, false)
    }
}

fn observe_ime_composition(ctx: &egui::Context, state: &mut AppState) {
    let mut composing = state.ime_composing;
    let mut saw_event = false;
    ctx.input(|input| {
        for event in &input.events {
            match event {
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                    composing = !text.is_empty();
                    saw_event = true;
                }
                egui::Event::Ime(egui::ImeEvent::Commit(_)) => {
                    composing = false;
                    saw_event = true;
                }
                _ => {}
            }
        }
    });
    if saw_event {
        state.ime_composing = composing;
    }
}

/// Render the complete application inside an existing root `Ui`.
pub fn render_app(ui: &mut egui::Ui, state: &mut AppState) {
    apply_appearance(ui.ctx(), &mut state.panels);
    let focus = state.observe_window_focus(ui.ctx());
    if focus.input_blocked {
        quarantine_keyboard_input(ui.ctx());
        state.ime_composing = false;
    } else {
        observe_ime_composition(ui.ctx(), state);
    }
    let input_allowed = !focus.input_blocked;
    let recovery_completion = {
        let PanelsState {
            editor,
            playback,
            autosave,
            ..
        } = &mut state.panels;
        playback.poll_for_editor(editor);
        for notification in playback.drain_notifications() {
            match notification {
                crate::playback::PlaybackNotification::Compiled { summary } => editor
                    .report_ui_info(format!(
                        "Compiled song #{} (revision {}, {} cycles, {} operations)",
                        summary.song.0,
                        summary.revision,
                        summary.duration_cycles,
                        summary.operation_count
                    )),
                crate::playback::PlaybackNotification::CompileFailed { message } => {
                    editor.report_ui_error(format!("Compile failed: {message}"));
                }
                crate::playback::PlaybackNotification::PlaybackFailed { message } => {
                    editor.report_ui_error(format!("Playback failed: {message}"));
                }
                crate::playback::PlaybackNotification::DeviceFaulted { message, position } => {
                    editor.report_ui_error(format!(
                        "Audio device faulted at cycle {position}: {message}"
                    ))
                }
                crate::playback::PlaybackNotification::DeviceRecovered { position } => {
                    editor.report_ui_info(format!("Audio device recovered at cycle {position}"));
                }
                crate::playback::PlaybackNotification::RecoveryFailed { message } => {
                    editor.report_ui_error(message);
                }
            }
        }
        autosave.poll_with_editor(editor)
    };
    if let Some(result) = recovery_completion {
        handle_recovery_completion(&mut state.panels, result);
    }
    let completion = {
        let PanelsState {
            editor,
            autosave,
            jobs,
            ..
        } = &mut state.panels;
        autosave.observe_editor(editor);
        jobs.poll(editor)
    };
    if let Some(completion) = completion {
        handle_editor_completion(&mut state.panels, completion);
    }
    {
        let PanelsState {
            editor,
            validation,
            mock_export,
            ..
        } = &mut state.panels;
        validation.poll(editor);
        if let Some(outcome) = mock_export.poll(editor) {
            match outcome {
                Ok(receipt) => editor.report_ui_info(format!(
                    "Mock export completed for revision {} ({} songs, {} patterns, {} instruments; {} artifacts written)",
                    receipt.revision,
                    receipt.songs,
                    receipt.patterns,
                    receipt.instruments,
                    receipt.artifacts_written
                )),
                Err(error) => editor.report_ui_error(format!("Mock export failed: {error}")),
            }
        }
    }
    {
        let PanelsState {
            playback,
            autosave,
            jobs,
            validation,
            mock_export,
            ..
        } = &state.panels;
        if playback.needs_repaint()
            || autosave.needs_repaint()
            || jobs.needs_repaint()
            || validation.is_busy()
            || mock_export.needs_repaint()
        {
            ui.ctx().request_repaint();
        }
    }
    handle_global_shortcuts(ui.ctx(), state, input_allowed);
    handle_tracker_keyboard(ui.ctx(), &mut state.panels, input_allowed, state.mode);
    flush_audition_events(&mut state.panels);

    egui::Panel::top("chipcomposer_beta_top_bar").show(ui, |ui| {
        render_top_bar(ui, state);
    });
    process_layout_action(ui.ctx(), state);

    egui::Panel::bottom("chipcomposer_beta_status_bar").show(ui, |ui| {
        render_status_bar(ui, &mut state.panels);
    });

    egui::CentralPanel::default().show(ui, |ui| match state.mode {
        AppMode::Compose => {
            let AppState { dock, panels, .. } = state;
            let mut viewer = PanelViewer { panels };
            DockArea::new(dock)
                .style(Style::from_egui(ui.style().as_ref()))
                .show_close_buttons(true)
                .show_add_buttons(false)
                .show_inside(ui, &mut viewer);
        }
        AppMode::Arrange => {
            egui::ScrollArea::vertical()
                .id_salt("arrange_mode_scroll")
                .show(ui, |ui| show_arrangement_panel(ui, &mut state.panels));
        }
        AppMode::Instruments => show_inspector_panel(ui, &mut state.panels),
        AppMode::Samples => show_samples_mode(ui, &state.panels),
        AppMode::Export => show_export_mode(ui, &mut state.panels),
    });
    render_new_project_confirmation(ui.ctx(), &mut state.panels);
    render_open_confirmation(ui.ctx(), &mut state.panels);
    render_recovery_confirmation(ui.ctx(), &mut state.panels);
    render_delete_pattern_confirmation(ui.ctx(), &mut state.panels);
    render_job_center(ui.ctx(), state);
    render_monitor_modal(ui.ctx(), state);
    render_settings_modal(ui.ctx(), state);
    render_command_palette(ui.ctx(), state);
    update_widget_focus_state(ui.ctx(), state);
}

/// Drop keyboard/text/IME events while focus is unfocused or transitioning so
/// stale keys, repeats, or modal Enter/Escape handling cannot act on the wrong
/// frame. Pointer events are left intact for egui hit-testing.
fn quarantine_keyboard_input(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key { .. }
                    | egui::Event::Text(_)
                    | egui::Event::Ime(_)
                    | egui::Event::Paste(_)
                    | egui::Event::Copy
                    | egui::Event::Cut
            )
        });
        input.keys_down.clear();
    });
}

/// Clear transient tracker/drag state when egui widget focus leaves the
/// tracker cell (dock/tab/text-field focus changes) or when a non-piano-roll
/// drag (e.g. a dock tab/separator drag) takes over the pointer.
fn update_widget_focus_state(ctx: &egui::Context, state: &mut AppState) {
    if !state.window_focused || state.focus_transition_guard {
        state.panels.handle_window_focus_loss();
    }
    let tracker_focused =
        state.mode == AppMode::Compose && tracker_cell_focused(ctx, &state.panels, state.mode);
    if state.tracker_widget_focused && !tracker_focused {
        state.panels.handle_widget_focus_lost();
    }
    if let Some(drag) = state.panels.piano_roll.drag.as_ref() {
        let expected = crate::piano_roll::note_block_id(drag.pattern, drag.source_row);
        if let Some(dragged_id) = ctx.dragged_id()
            && dragged_id != expected
        {
            state.panels.piano_roll.drag = None;
        }
    }
    state.tracker_widget_focused = tracker_focused;
}

fn tracker_cell_focused(ctx: &egui::Context, panels: &PanelsState, mode: AppMode) -> bool {
    if mode != AppMode::Compose
        || panels.editor.project().is_none()
        || ctx.text_edit_focused()
        || ctx.any_popup_open()
    {
        return false;
    }
    let selected_id = tracker::cell_widget_id(
        panels.tracker.selection.row,
        panels.tracker.selection.channel,
        panels.tracker.selection.field,
    );
    ctx.memory(|memory| memory.focused()) == Some(selected_id)
}

fn handle_global_shortcuts(ctx: &egui::Context, state: &mut AppState, input_allowed: bool) {
    if !input_allowed || !state.window_focused || state.focus_transition_guard {
        return;
    }
    let confirmation_open = state.panels.controls.pending_new_project_confirmation
        || state.panels.controls.pending_open_confirmation.is_some()
        || state.panels.controls.pending_recovery_confirmation
        || state.panels.controls.pending_delete_pattern.is_some();
    if state.show_command_palette
        || state.show_settings
        || state.show_job_center
        || state.show_monitor
        || confirmation_open
    {
        return;
    }
    if state.ime_composing || ctx.text_edit_focused() || ctx.any_popup_open() {
        return;
    }
    if state.panels.tracker.entry.is_some() {
        return;
    }
    let tracker_focused = tracker_cell_focused(ctx, &state.panels, state.mode);
    let other_widget_focused = ctx.memory(|memory| memory.focused()).is_some() && !tracker_focused;
    let events = ctx.input(|input| input.events.clone());
    for event in events {
        if let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
        {
            let Some(action) = state.shortcuts.action_for(key, modifiers) else {
                continue;
            };
            if tracker_focused
                && matches!(
                    action,
                    ShortcutAction::Undo
                        | ShortcutAction::Redo
                        | ShortcutAction::Copy
                        | ShortcutAction::Cut
                        | ShortcutAction::Paste
                )
            {
                continue;
            }
            // Bare Space activates focused buttons/checkboxes/tabs; do not let
            // global Play/Pause double-fire. Ctrl+Space Stop remains global.
            let bare_space = key == egui::Key::Space
                && !modifiers.ctrl
                && !modifiers.command
                && !modifiers.mac_cmd
                && !modifiers.alt
                && !modifiers.shift;
            if other_widget_focused && bare_space {
                continue;
            }
            execute_shortcut_action(state, action);
        }
    }
}

fn set_app_mode(state: &mut AppState, mode: AppMode) {
    if state.mode != mode {
        state.mode = mode;
        state.ime_composing = false;
        state.panels.handle_widget_focus_lost();
    }
}

/// Execute one central shortcut/menu/palette action against the application.
pub fn execute_shortcut_action(state: &mut AppState, action: ShortcutAction) {
    match action {
        ShortcutAction::ModeCompose => set_app_mode(state, AppMode::Compose),
        ShortcutAction::ModeInstruments => set_app_mode(state, AppMode::Instruments),
        ShortcutAction::ModeSamples => set_app_mode(state, AppMode::Samples),
        ShortcutAction::ModeArrange => set_app_mode(state, AppMode::Arrange),
        ShortcutAction::ModeExport => set_app_mode(state, AppMode::Export),
        ShortcutAction::NewProject => request_new_project(&mut state.panels),
        ShortcutAction::FocusOpenPath => {
            state.panels.controls.pending_focus_open_path = true;
        }
        ShortcutAction::SaveProject => trigger_save(&mut state.panels),
        ShortcutAction::Undo => trigger_undo(&mut state.panels),
        ShortcutAction::Redo => trigger_redo(&mut state.panels),
        ShortcutAction::Copy => trigger_clipboard(&mut state.panels, ClipboardAction::Copy),
        ShortcutAction::Cut => trigger_clipboard(&mut state.panels, ClipboardAction::Cut),
        ShortcutAction::Paste => trigger_clipboard(&mut state.panels, ClipboardAction::Paste),
        ShortcutAction::Compile => trigger_compile(&mut state.panels),
        ShortcutAction::PlayPause => trigger_play_pause(&mut state.panels),
        ShortcutAction::Stop => trigger_stop(&mut state.panels),
        ShortcutAction::PanicSilence => trigger_panic(&mut state.panels),
        ShortcutAction::ToggleLoop => trigger_toggle_loop(&mut state.panels),
        ShortcutAction::FocusTracker => {
            state.panels.tracker.focus_requested = true;
        }
        ShortcutAction::CommandPalette => {
            state.show_command_palette = true;
            state.command_palette_query.clear();
            state.command_palette_selection = 0;
            state.command_palette_focus_requested = true;
        }
        ShortcutAction::ToggleMonitor => state.show_monitor = !state.show_monitor,
        ShortcutAction::ToggleJobCenter => state.show_job_center = !state.show_job_center,
        ShortcutAction::ToggleSettings => state.show_settings = !state.show_settings,
        ShortcutAction::SaveLayout => {
            state.panels.controls.pending_layout_action = Some(LayoutAction::Save);
        }
        ShortcutAction::ResetLayout => {
            state.panels.controls.pending_layout_action = Some(LayoutAction::Reset);
        }
    }
}

fn request_new_project(panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        playback,
        autosave,
        arrangement,
        ..
    } = panels;
    if editor.is_dirty() {
        controls.pending_new_project_confirmation = true;
    } else {
        start_new_project(
            editor,
            tracker,
            piano_roll,
            controls,
            playback,
            autosave,
            arrangement,
        );
    }
}

fn trigger_save(panels: &mut PanelsState) {
    let PanelsState {
        editor,
        controls,
        jobs,
        ..
    } = panels;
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
        Some(destination) => match jobs.request_save(editor, PathBuf::from(&destination)) {
            Ok(()) => editor.report_ui_info(format!("Saving {destination}...")),
            Err(error) => editor.report_ui_error(error),
        },
        None => editor.report_ui_error("Enter a destination package path before saving."),
    }
}

fn sync_editing_context(panels: &mut PanelsState, before_revision: Option<u64>) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        playback,
        arrangement,
        ..
    } = panels;
    if editor.revision() != before_revision {
        playback.on_project_edited();
        if let Some(project) = editor.project() {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
            arrangement.sync_to_project(project);
        }
    }
}

fn trigger_undo(panels: &mut PanelsState) {
    let before = panels.editor.revision();
    if panels.editor.undo().is_ok() {
        sync_editing_context(panels, before);
    }
}

fn trigger_redo(panels: &mut PanelsState) {
    let before = panels.editor.revision();
    if panels.editor.redo().is_ok() {
        sync_editing_context(panels, before);
    }
}

enum ClipboardAction {
    Copy,
    Cut,
    Paste,
}

fn trigger_clipboard(panels: &mut PanelsState, action: ClipboardAction) {
    let before = panels.editor.revision();
    let PanelsState {
        editor, tracker, ..
    } = panels;
    match action {
        ClipboardAction::Copy => {
            tracker.copy_selected_rows(editor);
        }
        ClipboardAction::Cut => {
            tracker.cut_selected_rows(editor);
        }
        ClipboardAction::Paste => {
            tracker.paste_selected_rows(editor);
        }
    }
    sync_editing_context(panels, before);
}

fn trigger_compile(panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        playback,
        ..
    } = panels;
    let song = current_song_id(editor, tracker);
    if let Err(error) = playback.request_compile(editor, song) {
        editor.report_ui_error(format!("Compile failed: {error}"));
    }
}

fn trigger_play_pause(panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        playback,
        ..
    } = panels;
    if playback.transport() == nes_engine::TransportState::Playing {
        if let Err(error) = playback.pause() {
            editor.report_ui_error(format!("Pause failed: {error}"));
        }
    } else {
        let song = current_song_id(editor, tracker);
        if let Err(error) = playback.request_play(editor, song) {
            editor.report_ui_error(format!("Play failed: {error}"));
        }
    }
}

fn trigger_stop(panels: &mut PanelsState) {
    if let Err(error) = panels.playback.stop() {
        panels
            .editor
            .report_ui_error(format!("Stop failed: {error}"));
    }
}

fn trigger_panic(panels: &mut PanelsState) {
    if let Err(error) = panels.playback.panic_silence() {
        panels
            .editor
            .report_ui_error(format!("Panic silence failed: {error}"));
    }
}

fn trigger_toggle_loop(panels: &mut PanelsState) {
    let enabled = !panels.playback.loop_enabled();
    if let Err(error) = panels.playback.set_loop(enabled) {
        panels
            .editor
            .report_ui_error(format!("Loop change failed: {error}"));
    }
}

fn handle_editor_completion(panels: &mut PanelsState, completion: EditorJobCompletion) {
    match completion {
        EditorJobCompletion::Saved { path } => {
            panels.controls.save_path = path.to_string_lossy().into_owned();
            panels.autosave.on_save_success(&panels.editor);
        }
        EditorJobCompletion::Opened { path, outcome } => {
            reset_after_project_replacement(panels, Some(path), outcome);
        }
        EditorJobCompletion::SaveFailed | EditorJobCompletion::OpenFailed => {}
    }
}

fn handle_recovery_completion(panels: &mut PanelsState, result: Result<OpenOutcome, String>) {
    match result {
        Ok(_) => {
            let PanelsState {
                editor,
                tracker,
                piano_roll,
                controls,
                playback,
                arrangement,
                ..
            } = panels;
            reset_after_recovery_fields(
                editor,
                tracker,
                piano_roll,
                controls,
                playback,
                arrangement,
            );
        }
        Err(error) => {
            panels
                .editor
                .report_ui_error(format!("Recovery failed: {error}"));
        }
    }
}

fn reset_after_project_replacement(
    panels: &mut PanelsState,
    path: Option<std::path::PathBuf>,
    outcome: OpenOutcome,
) {
    panels.playback.on_project_replaced();
    panels.autosave.on_project_replaced();
    panels.piano_roll.reset_for_open();
    if let Some(project) = panels.editor.project() {
        panels.tracker.sync_to_project(project);
        panels.piano_roll.sync_to_project(&panels.tracker, project);
    }
    panels.tracker.entry = None;
    panels.tracker.pending_scroll_to_row = Some(panels.tracker.selection.row);
    panels.tracker.focus_requested = true;
    panels.controls.selected_instrument = None;
    if let Some(path) = path {
        let text = path.to_string_lossy().into_owned();
        if panels.controls.save_path.trim().is_empty() {
            panels.controls.save_path = text;
        }
    }
    panels.controls.resize_pattern_rows.clear();
    panels.controls.rename_pattern.clear();
    panels.controls.seek_cycle = "0".to_owned();
    panels.controls.pending_open_confirmation = None;
    panels.controls.pending_recovery_confirmation = false;
    panels.controls.pending_delete_pattern = None;
    panels.controls.effect_token.clear();
    panels.controls.effect_column = 0;
    panels.tracker.clipboard = None;
    panels.arrangement.reset_for_open();
    let _ = outcome;
}

fn reset_after_recovery_fields(
    editor: &EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    controls: &mut ControlState,
    playback: &mut PlaybackManager,
    arrangement: &mut ArrangementState,
) {
    playback.on_project_replaced();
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
    controls.seek_cycle = "0".to_owned();
    controls.pending_open_confirmation = None;
    controls.pending_new_project_confirmation = false;
    controls.pending_recovery_confirmation = false;
    controls.pending_delete_pattern = None;
    controls.effect_token.clear();
    controls.effect_column = 0;
    tracker.clipboard = None;
    arrangement.reset_for_open();
}

fn start_open_job(editor: &mut EditorState, jobs: &mut EditorJobs, path: String) {
    let trimmed = path.trim().to_owned();
    if trimmed.is_empty() {
        editor.report_ui_error("Enter a project package path to open.");
        return;
    }
    match jobs.request_open(editor, std::path::PathBuf::from(&trimmed)) {
        Ok(()) => editor.report_ui_info(format!("Opening {trimmed}...")),
        Err(error) => editor.report_ui_error(format!("Open failed: {error}")),
    }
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

fn handle_tracker_keyboard(
    ctx: &egui::Context,
    panels: &mut PanelsState,
    input_allowed: bool,
    mode: AppMode,
) {
    if !input_allowed || mode != AppMode::Compose {
        return;
    }
    let PanelsState {
        editor,
        tracker,
        playback,
        ..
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
    let before_revision = editor.revision();
    if tracker.handle_events(&events, editor) {
        if editor.revision() != before_revision {
            playback.on_project_edited();
        }
        ctx.request_repaint();
    }
}

/// Apply bounded tracker preview events through the existing playback manager.
/// Preview never mutates the canonical project; typed preview errors remain
/// available via `PlaybackManager::preview_error` and are not turned into
/// project edits.
fn flush_audition_events(panels: &mut PanelsState) {
    if !panels.tracker.audition_physical_keys {
        panels.tracker.release_all_audition();
    }
    let events = panels.tracker.take_audition_events();
    if events.is_empty() {
        return;
    }
    let PanelsState {
        editor, playback, ..
    } = panels;
    for event in events {
        match event {
            PhysicalAuditionEvent::NoteOn {
                channel,
                instrument,
                note,
            } => {
                let _ = playback.preview_note(editor, channel, instrument, &note);
            }
            PhysicalAuditionEvent::NoteOff { channel } => {
                let _ = playback.preview_stop(channel);
            }
            PhysicalAuditionEvent::StopAll => {
                let _ = playback.stop_all_previews();
            }
        }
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
    playback: &mut PlaybackManager,
    autosave: &mut AutosaveManager,
    arrangement: &mut ArrangementState,
) -> bool {
    if editor.new_project().is_err() {
        return false;
    }
    playback.on_project_replaced();
    autosave.on_project_replaced();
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
    controls.pending_delete_pattern = None;
    controls.effect_token.clear();
    controls.effect_column = 0;
    controls.seek_cycle = "0".to_owned();
    tracker.clipboard = None;
    arrangement.reset_for_open();
    true
}

fn render_new_project_confirmation(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        playback,
        autosave,
        arrangement,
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
        start_new_project(
            editor,
            tracker,
            piano_roll,
            controls,
            playback,
            autosave,
            arrangement,
        );
    }
}

fn render_open_confirmation(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        controls,
        jobs,
        ..
    } = panels;
    if controls.pending_open_confirmation.is_none() {
        return;
    }
    let mut cancel = false;
    let mut discard = false;
    let modal =
        egui::Modal::new(Id::unique("chipcomposer_beta_open_confirmation")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("Unsaved changes");
            ui.label(
            "The current project has unsaved changes. Opening another project will discard them.",
        );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui.button("Discard and open project").clicked() {
                    discard = true;
                }
            });
        });
    if modal.should_close() || cancel {
        controls.pending_open_confirmation = None;
    }
    if discard && let Some(path) = controls.pending_open_confirmation.take() {
        start_open_job(editor, jobs, path);
    }
}

fn render_recovery_confirmation(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        controls,
        autosave,
        ..
    } = panels;
    if !controls.pending_recovery_confirmation {
        return;
    }
    if !matches!(autosave.recovery_state(), RecoveryState::Available(_)) {
        controls.pending_recovery_confirmation = false;
        return;
    }
    let mut cancel = false;
    let mut confirm = false;
    let modal = egui::Modal::new(Id::unique("chipcomposer_beta_recovery_confirmation")).show(
        ctx,
        |ui| {
            ui.set_max_width(480.0);
            ui.heading("Replace unsaved project with recovered autosave?");
            ui.label(
                "The current project has unsaved changes. Recovering the autosave will replace them. The recovery candidate is re-validated before applying.",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel recovery").clicked() {
                    cancel = true;
                }
                if ui.button("Discard and recover autosave").clicked() {
                    confirm = true;
                }
            });
        },
    );
    if modal.should_close() || cancel {
        controls.pending_recovery_confirmation = false;
    }
    if confirm {
        controls.pending_recovery_confirmation = false;
        if let Err(error) = autosave.request_apply_recovery(editor, true) {
            editor.report_ui_error(format!("Recovery failed: {error}"));
        }
    }
}

fn trigger_validation(panels: &mut PanelsState) {
    let PanelsState {
        editor, validation, ..
    } = panels;
    match validation.request_validation(editor) {
        Ok(()) => editor.report_ui_info(format!(
            "Validation started for revision {}...",
            editor.revision().unwrap_or(0)
        )),
        Err(error) => editor.report_ui_error(format!("Validation failed to start: {error}")),
    }
}

fn validation_status_text(validation: &ValidationManager, editor: &EditorState) -> String {
    if validation.is_cancelling() {
        format!(
            "Validation cancelling for revision {}...",
            validation.pending_revision().unwrap_or(0)
        )
    } else if validation.is_busy() {
        format!(
            "Validation running: {} for revision {}...",
            validation
                .current_stage()
                .map(|stage| stage.label())
                .unwrap_or("starting"),
            validation.pending_revision().unwrap_or(0)
        )
    } else if let Some(report) = validation.last_report() {
        if validation.is_current_for(editor) {
            format!(
                "Validation current for revision {}: {} errors, {} warnings, {} info",
                report.revision,
                report.error_count(),
                report.warning_count(),
                report.info_count()
            )
        } else if let Some(revision) = validation
            .last_cancelled_revision()
            .filter(|revision| *revision >= report.revision)
        {
            format!(
                "Validation cancelled for revision {revision} (previous report revision {} is stale)",
                report.revision
            )
        } else if let Some(revision) = validation
            .last_discarded_revision()
            .filter(|revision| *revision >= report.revision)
        {
            format!(
                "Validation superseded for revision {revision} (previous report revision {} is stale)",
                report.revision
            )
        } else {
            format!(
                "Validation stale for revision {}: {} errors, {} warnings, {} info",
                report.revision,
                report.error_count(),
                report.warning_count(),
                report.info_count()
            )
        }
    } else if let Some(revision) = validation.last_cancelled_revision() {
        format!("Validation cancelled for revision {revision}")
    } else if let Some(revision) = validation.last_discarded_revision() {
        format!("Validation superseded for revision {revision} (stale result discarded)")
    } else if let Some(error) = validation.last_error() {
        format!("Validation error: {error}")
    } else {
        "No validation result yet.".to_owned()
    }
}

fn validation_is_error_state(validation: &ValidationManager) -> bool {
    !validation.is_busy()
        && validation.last_report().is_none()
        && validation.last_cancelled_revision().is_none()
        && validation.last_discarded_revision().is_none()
        && validation.last_error().is_some()
}

fn trigger_mock_export(panels: &mut PanelsState) {
    let PanelsState {
        editor,
        controls,
        mock_export,
        ..
    } = panels;
    match mock_export.request_export(editor, controls.mock_export_failure) {
        Ok(()) => editor.report_ui_info("Mock export started (no artifacts written)..."),
        Err(error) => editor.report_ui_error(format!("Mock export failed to start: {error}")),
    }
}

fn show_samples_mode(ui: &mut Ui, panels: &PanelsState) {
    ui.heading("DMC sample library (inspection)");
    ui.small("Import/conversion workflow remains Phase 7 scope; this mode inspects canonical project samples/assets only.");
    let Some(project) = panels.editor.project() else {
        ui.label("No project open. Use New Project or Open.");
        return;
    };
    ui.label(format!("Samples: {}", project.samples.len()));
    if project.samples.is_empty() {
        ui.label("No DMC samples are stored in the active project.");
        return;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_height = 58.0;
        egui::ScrollArea::vertical()
            .id_salt("samples_mode_scroll")
            .max_height(ui.available_height().max(row_height))
            .show_rows(ui, row_height, project.samples.len(), |ui, range| {
                for index in range {
                    let sample = &project.samples[index];
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), row_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.label(
                                RichText::new(format!("#{} {}", sample.id.0, sample.name))
                                    .monospace(),
                            );
                            let source_present =
                                panels.editor.store_asset(&sample.source.path).is_some();
                            ui.small(format!(
                                "Source: {} [{}] hash {}{}",
                                sample.source.path,
                                sample.source.format,
                                &sample.source.sha256[..sample.source.sha256.len().min(12)],
                                if source_present {
                                    " (present)"
                                } else {
                                    " (missing)"
                                }
                            ));
                            if let Some(variant) = sample.variants.first() {
                                let bytes = panels
                                    .editor
                                    .store_asset(&variant.converted.path)
                                    .map(<[u8]>::len);
                                let suffix = if sample.variants.len() > 1 {
                                    format!("; plus {} more variant(s)", sample.variants.len() - 1)
                                } else {
                                    String::new()
                                };
                                ui.small(format!(
                                    "Variant {:?}: {} ({} bytes declared, stored={:?}, placements={}){suffix}",
                                    variant.conversion.region,
                                    variant.converted.path,
                                    variant.converted.byte_len,
                                    bytes,
                                    variant.placements.len()
                                ));
                            } else {
                                ui.small("No converted variants.");
                            }
                        },
                    );
                }
            });
    });
}

fn show_export_mode(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        controls,
        validation,
        mock_export,
        ..
    } = panels;
    ui.heading("Export review (foundation)");
    ui.small(
        "Real WAV/NSF/game/DMC/MIDI exporters and provenance are Phase 8 scope. This screen exposes canonical project export metadata, background domain validation, and the M4 mock-export failure-injection seam; no production export or strict-export parity is claimed.",
    );
    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open.");
        return;
    };
    let driver = format!(
        "{} {}",
        project.export.driver.id, project.export.driver.version
    );
    let region = project.hardware.model.region();
    let revision = project.metadata.revision;
    let mode = project.validation.mode;
    ui.label(format!("Revision: {revision}"));
    ui.label(format!("Region: {region:?} | Mode: {mode:?}"));
    ui.label(format!("Driver: {driver}"));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Run validation").clicked() {
            match validation.request_validation(editor) {
                Ok(()) => {
                    editor.report_ui_info(format!("Validation started for revision {revision}..."))
                }
                Err(error) => {
                    editor.report_ui_error(format!("Validation failed to start: {error}"))
                }
            }
        }
        if validation.is_busy() && ui.button("Cancel validation").clicked() && validation.cancel() {
            editor.report_ui_info("Validation cancellation requested".to_owned());
        }
        let status = validation_status_text(validation, editor);
        if validation_is_error_state(validation) {
            ui.label(RichText::new(status).color(ui.visuals().error_fg_color));
        } else {
            ui.label(status);
        }
    });
    ui.separator();
    ui.heading("Mock export failure injection");
    ui.small(
        "Mock export validates project integrity on a background worker and writes no artifacts.",
    );
    ui.horizontal_wrapped(|ui| {
        for failure in MockExportFailure::ALL {
            if ui
                .selectable_label(
                    controls.mock_export_failure == failure,
                    format!("Mock failure: {}", failure.label()),
                )
                .clicked()
            {
                controls.mock_export_failure = failure;
            }
        }
    });
    let disabled = mock_export.is_busy();
    if ui
        .add_enabled(!disabled, egui::Button::new("Run mock export"))
        .clicked()
    {
        match mock_export.request_export(editor, controls.mock_export_failure) {
            Ok(()) => editor.report_ui_info("Mock export started (no artifacts written)..."),
            Err(error) => editor.report_ui_error(format!("Mock export failed to start: {error}")),
        }
    }
    match mock_export.status() {
        MockExportStatus::Idle => {
            ui.label("Mock export: idle");
        }
        MockExportStatus::Running { revision } => {
            ui.label(format!("Mock export: running for revision {revision}"));
        }
        MockExportStatus::Succeeded(receipt) => {
            ui.label(format!(
                "Mock export: succeeded for revision {} (target: {}, {} songs, {} patterns, {} instruments, {} artifacts written)",
                receipt.revision,
                receipt.target,
                receipt.songs,
                receipt.patterns,
                receipt.instruments,
                receipt.artifacts_written
            ));
        }
        MockExportStatus::Failed { revision, message } => {
            ui.label(
                RichText::new(format!(
                    "Mock export: failed for revision {revision}: {message}"
                ))
                .color(ui.visuals().error_fg_color),
            );
        }
        MockExportStatus::Discarded { revision } => {
            ui.label(
                RichText::new(format!(
                    "Mock export: discarded stale result for revision {revision}"
                ))
                .color(ui.visuals().warn_fg_color),
            );
        }
    }
    if let Some(error) = mock_export.last_error() {
        ui.label(
            RichText::new(format!("Mock export error: {error}")).color(ui.visuals().error_fg_color),
        );
    }
}

fn render_job_center(ctx: &egui::Context, state: &mut AppState) {
    if !state.show_job_center {
        return;
    }
    let active_jobs = {
        let panels = &state.panels;
        usize::from(panels.jobs.is_busy())
            + usize::from(panels.autosave.is_saving())
            + usize::from(panels.playback.is_compiling())
            + usize::from(panels.playback.is_preparing())
            + usize::from(panels.playback.is_opening_device())
            + usize::from(panels.playback.is_recovering_device())
            + usize::from(panels.validation.is_busy())
            + usize::from(panels.mock_export.is_busy())
    };
    let io_status = {
        let jobs = &state.panels.jobs;
        if jobs.is_opening() {
            "Opening package (background)"
        } else if jobs.is_saving() {
            "Saving package (background)"
        } else {
            "Idle"
        }
    };
    let io_error = state.panels.jobs.last_error().map(str::to_owned);
    let autosave_status = format!("{:?}", state.panels.autosave.status());
    let autosave_error = state.panels.autosave.last_error().map(str::to_owned);
    let recovery_state = format!("{:?}", state.panels.autosave.recovery_state());
    let playback_compile = if state.panels.playback.is_compiling() {
        "Compiling (background)"
    } else if state.panels.playback.is_preparing() {
        "Preparing snapshot (background)"
    } else {
        "Idle"
    };
    let playback_device = format!("{:?}", state.panels.playback.device_status());
    let playback_error = state.panels.playback.last_error().map(str::to_owned);
    let validation_status = validation_status_text(&state.panels.validation, &state.panels.editor);
    let mock_status = format!("{:?}", state.panels.mock_export.status());
    let mock_error = state.panels.mock_export.last_error().map(str::to_owned);

    let mut close = false;
    let modal = egui::Modal::new(Id::unique("chipcomposer_job_center")).show(ctx, |ui| {
        ui.set_max_width(620.0);
        ui.heading(format!("Job center — {active_jobs} active job(s)"));
        ui.small("All background jobs own snapshots and are session/revision checked before applying results.");
        ui.separator();
        ui.label(RichText::new(format!("Project I/O: {io_status}")).monospace());
        if let Some(error) = &io_error {
            ui.label(RichText::new(format!("Project I/O last error: {error}")).monospace());
        }
        ui.label(RichText::new(format!("Autosave: {autosave_status}")).monospace());
        ui.label(RichText::new(format!("Recovery: {recovery_state}")).monospace());
        if let Some(error) = &autosave_error {
            ui.label(RichText::new(format!("Autosave last error: {error}")).monospace());
        }
        ui.label(RichText::new(format!("Playback compile/prepare: {playback_compile}")).monospace());
        ui.label(RichText::new(format!("Audio device lifecycle: {playback_device}")).monospace());
        if let Some(error) = &playback_error {
            ui.label(RichText::new(format!("Playback/device last error: {error}")).monospace());
        }
        ui.label(RichText::new(format!("Validation: {validation_status}")).monospace());
        ui.label(RichText::new(format!("Mock export: {mock_status}")).monospace());
        if let Some(error) = &mock_error {
            ui.label(RichText::new(format!("Mock export last error: {error}")).monospace());
        }
        ui.separator();
        if ui.button("Close job center").clicked() {
            close = true;
        }
    });
    if modal.should_close() || close || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.show_job_center = false;
    }
}

fn render_monitor_modal(ctx: &egui::Context, state: &mut AppState) {
    if !state.show_monitor {
        return;
    }
    let transport = match state.panels.playback.transport() {
        nes_engine::TransportState::Stopped => "Stopped",
        nes_engine::TransportState::Playing => "Playing",
        nes_engine::TransportState::Paused => "Paused",
        _ => "Unknown",
    };
    let cycle = state.panels.playback.position_cycle();
    let summary = state.panels.playback.compile_summary().cloned();
    let bins = state.panels.playback.output_activity_scope().copied();
    let channel_activity = state
        .panels
        .editor
        .project()
        .and_then(|project| {
            state.panels.tracker.selected_order(project).map(|order| {
                Channel::ALL
                    .into_iter()
                    .map(|channel| {
                        let pattern = order.order.cells[channel.index()].and_then(|id| {
                            project.patterns.iter().find(|pattern| pattern.id == id)
                        });
                        let percent = pattern
                            .map(|pattern| {
                                if pattern.row_count == 0 {
                                    0.0
                                } else {
                                    arrangement::pattern_nonempty_rows(pattern) as f32
                                        / pattern.row_count as f32
                                }
                            })
                            .unwrap_or(0.0);
                        (channel, pattern.map(|p| p.id), percent)
                    })
                    .collect::<Vec<_>>()
            })
        })
        .unwrap_or_default();
    let live_monitor = state.panels.playback.live_monitor();
    let live_scope: Vec<u16> = state.panels.playback.live_monitor_scope().to_vec();
    let device_status = format!("{:?}", state.panels.playback.device_status());
    let format = state.panels.playback.negotiated_format();
    let latency = state.panels.playback.callback_latency_ns();
    let xruns = state.panels.playback.xrun_count();
    let callback_errors = state.panels.playback.callback_error_count();
    let overflows = state.panels.playback.queue_overflow_count();
    let mut close = false;
    let modal = egui::Modal::new(Id::unique("chipcomposer_monitor_modal")).show(ctx, |ui| {
        ui.set_max_width(640.0);
        ui.heading("Transport monitor and scopes");
        ui.label(format!(
            "Scope: Song | Transport: {transport} | Cycle {cycle}{}",
            summary
                .as_ref()
                .map(|summary| format!(
                    " / {} ({} ops, loop {:?})",
                    summary.duration_cycles, summary.operation_count, summary.loop_range
                ))
                .unwrap_or_default()
        ));
        ui.separator();
        ui.heading("Live runtime audio monitor");
        match live_monitor {
            LiveMonitorState::Live(snapshot) => {
                ui.label(
                    "Runtime monitor: LIVE — actual audio-callback output (post-mix/pre-device gain) and engine channel DAC taps; not a physical DAC/analog measurement.",
                );
                let peak_fraction = f32::from(snapshot.post_mix_peak) / f32::from(u16::MAX);
                let rms_fraction = f32::from(snapshot.post_mix_rms) / f32::from(u16::MAX);
                let peak_label = format!(
                    "Live runtime post-mix peak {:.1}% RMS {:.1}% (sample {} gen {} epoch {})",
                    peak_fraction * 100.0,
                    rms_fraction * 100.0,
                    snapshot.sequence,
                    snapshot.generation,
                    snapshot.stream_epoch
                );
                monitor_bar(
                    ui,
                    peak_fraction,
                    ui.visuals().selection.bg_fill,
                    peak_label.clone(),
                );
                ui.label(peak_label);
                for channel in Channel::ALL {
                    let level = snapshot.channel_levels.get(channel);
                    let fraction = f32::from(level) / f32::from(u16::MAX);
                    let label = format!(
                        "Live runtime channel {} {} level {:.1}%",
                        tracker::channel_short_code(channel),
                        tracker::channel_full_name(channel),
                        fraction * 100.0
                    );
                    monitor_bar(ui, fraction, tracker::channel_color(channel), label.clone());
                    ui.label(label);
                }
                if live_scope.is_empty() {
                    ui.small("Live post-mix scope history is empty.");
                } else {
                    let width = ui.available_width().clamp(220.0, 560.0);
                    let (rect, response) = ui
                        .allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::hover());
                    let points = live_scope.len();
                    response.widget_info(move || {
                        WidgetInfo::labeled(
                            Role::Label,
                            true,
                            format!("Live runtime post-mix scope history, {points} samples"),
                        )
                    });
                    let painter = ui.painter();
                    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
                    let bar_width = rect.width() / points as f32;
                    for (index, value) in live_scope.iter().enumerate() {
                        let height = rect.height() * (f32::from(*value) / f32::from(u16::MAX));
                        let bar = egui::Rect::from_min_max(
                            egui::pos2(
                                rect.left() + index as f32 * bar_width,
                                rect.bottom() - height,
                            ),
                            egui::pos2(
                                rect.left() + (index + 1) as f32 * bar_width - 1.0,
                                rect.bottom(),
                            ),
                        );
                        painter.rect_filled(bar, 0.0, ui.visuals().selection.bg_fill);
                    }
                }
            }
            LiveMonitorState::Inactive { reason } => {
                let label = format!(
                    "Runtime monitor: inactive ({reason}). No live audio measurements are shown."
                );
                ui.label(label);
            }
            LiveMonitorState::Unsupported { reason } => {
                let label = format!(
                    "Runtime monitor: unavailable ({reason}). Compiled/project views below are not live audio."
                );
                ui.label(label);
            }
        }
        ui.separator();
        ui.label("Compiled timeline activity scope (compiled projection, not live audio):");
        if let (Some(bins), Some(summary)) = (bins, summary.as_ref()) {
            let width = ui.available_width().clamp(220.0, 560.0);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::hover());
            let percent = if summary.duration_cycles > 0 {
                (cycle.min(summary.duration_cycles) as f64 / summary.duration_cycles as f64 * 100.0)
                    .round()
            } else {
                0.0
            };
            response.widget_info(move || {
                WidgetInfo::labeled(
                    Role::Label,
                    true,
                    format!("Compiled timeline activity scope, position {percent:.0}%"),
                )
            });
            let painter = ui.painter();
            painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
            let max_bin = bins.iter().copied().max().unwrap_or(0).max(1) as f32;
            let bar_width = rect.width() / bins.len() as f32;
            for (index, value) in bins.iter().enumerate() {
                let height = rect.height() * (*value as f32 / max_bin);
                let bar = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + index as f32 * bar_width, rect.bottom() - height),
                    egui::pos2(rect.left() + (index + 1) as f32 * bar_width - 1.0, rect.bottom()),
                );
                painter.rect_filled(bar, 0.0, ui.visuals().selection.bg_fill);
            }
            if summary.duration_cycles > 0 {
                let cursor_x = rect.left()
                    + rect.width()
                        * (cycle.min(summary.duration_cycles) as f32
                            / summary.duration_cycles as f32);
                painter.line_segment(
                    [
                        egui::pos2(cursor_x, rect.top()),
                        egui::pos2(cursor_x, rect.bottom()),
                    ],
                    egui::Stroke::new(2.0, ui.visuals().warn_fg_color),
                );
            }
        } else {
            ui.label("No compiled timeline scope; compile the selected song to populate it.");
        }
        ui.separator();
        ui.label("Channel headers / project-pattern activity meters (project projection, not live audio levels):");
        for (channel, pattern, percent) in &channel_activity {
            let label = format!(
                "{} {}: {:.0}% pattern rows active ({})",
                tracker::channel_short_code(*channel),
                tracker::channel_full_name(*channel),
                percent * 100.0,
                pattern
                    .map(|id| format!("pattern #{}", id.0))
                    .unwrap_or_else(|| "no pattern".to_owned())
            );
            let (rect, response) = ui.allocate_exact_size(egui::vec2(180.0, 10.0), egui::Sense::hover());
            let label_for_info = label.clone();
            response.widget_info(move || WidgetInfo::labeled(Role::Label, true, label_for_info.clone()));
            let painter = ui.painter();
            painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
            let fill = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(rect.width() * percent.clamp(0.0, 1.0), rect.height()),
            );
            painter.rect_filled(fill, 2.0, tracker::channel_color(*channel).gamma_multiply(0.75));
            ui.label(label);
        }
        ui.separator();
        ui.label(format!("Audio device: {device_status}"));
        if let Some(format) = format {
            ui.label(format!(
                "Negotiated format: {} Hz, {} ch, {:?}",
                format.sample_rate, format.channels, format.sample_format
            ));
        }
        ui.label(format!(
            "Callback latency: {latency:?} ns | xruns: {xruns:?} | callback errors: {callback_errors:?} | queue overflows: {overflows:?}"
        ));
        ui.small("Live monitor reflects actual audio-callback output while ready and playing; compiled-timeline/project projections remain separate and are never substituted for live audio.");
        if ui.button("Close monitor").clicked() {
            close = true;
        }
    });
    if modal.should_close() || close || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.show_monitor = false;
    }
}

fn monitor_bar(ui: &mut Ui, fraction: f32, color: Color32, label: String) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(180.0, 10.0), egui::Sense::hover());
    let info_label = label.clone();
    response.widget_info(move || WidgetInfo::labeled(Role::Label, true, info_label.clone()));
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let fill = egui::Rect::from_min_size(
        rect.min,
        egui::vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
    );
    painter.rect_filled(fill, 2.0, color);
}

fn render_settings_modal(ctx: &egui::Context, state: &mut AppState) {
    if !state.show_settings {
        return;
    }
    let shortcut_rows: Vec<(String, String)> = state
        .shortcuts
        .bindings()
        .iter()
        .map(|binding| {
            (
                binding.label.to_owned(),
                state.shortcuts.binding_label(binding.action),
            )
        })
        .collect();
    let current_device = format!("{:?}", state.panels.playback.device_status());
    let configured_device = state
        .panels
        .playback
        .configured_output_device()
        .map(str::to_owned);
    let negotiated = state.panels.playback.negotiated_format();
    let PanelsState {
        editor,
        controls,
        settings,
        playback,
        ..
    } = &mut state.panels;
    let mut close = false;
    let mut apply_device = false;
    let modal = egui::Modal::new(Id::unique("chipcomposer_settings_modal")).show(ctx, |ui| {
        ui.set_max_width(520.0);
        ui.heading("Settings");
        ui.checkbox(&mut settings.high_contrast, "High contrast");
        ui.checkbox(&mut settings.large_text, "Large text");
        ui.separator();
        ui.heading("Audio output");
        ui.label(format!("Device status: {current_device}"));
        ui.label(format!(
            "Configured for next Play: {}",
            configured_device.as_deref().unwrap_or("system default")
        ));
        if let Some(format) = negotiated {
            ui.label(format!(
                "Active negotiated format: {} Hz, {} ch, {:?}",
                format.sample_rate, format.channels, format.sample_format
            ));
        }
        let device_label = ui.label("Output device name");
        ui.add(
            egui::TextEdit::singleline(&mut controls.audio_device)
                .hint_text("empty = system default device")
                .desired_width(260.0),
        )
        .labelled_by(device_label.id);
        if ui.button("Apply audio device").clicked() {
            apply_device = true;
        }
        ui.small("Applying releases any open device off-thread; the next Play opens the selected device.");
        ui.separator();
        ui.heading("Shortcuts");
        for (label, binding) in &shortcut_rows {
            ui.small(format!("{binding} — {label}"));
        }
        ui.separator();
        if ui.button("Close settings").clicked() {
            close = true;
        }
    });
    if modal.should_close() || close || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.show_settings = false;
    }
    if apply_device {
        let device = controls.audio_device.trim().to_owned();
        playback.configure_cpal_output(nes_audio_output::AudioOutputConfig {
            device: if device.is_empty() {
                None
            } else {
                Some(device.clone())
            },
            requested_sample_rate: None,
            requested_buffer_frames: None,
        });
        editor.report_ui_info(if device.is_empty() {
            "Audio output set to system default device".to_owned()
        } else {
            format!("Audio output set to device `{device}`")
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PaletteCommand {
    Action(ShortcutAction),
    RunValidation,
    RunMockExport,
}

fn command_palette_query_id() -> Id {
    Id::unique("chipcomposer_command_palette_query")
}

fn render_command_palette(ctx: &egui::Context, state: &mut AppState) {
    if !state.show_command_palette {
        return;
    }
    let mut commands: Vec<(String, PaletteCommand)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for binding in state.shortcuts.bindings() {
        if seen.insert(binding.action) {
            commands.push((
                format!(
                    "{} ({})",
                    binding.label,
                    state.shortcuts.binding_label(binding.action)
                ),
                PaletteCommand::Action(binding.action),
            ));
        }
    }
    commands.push(("Run validation".to_owned(), PaletteCommand::RunValidation));
    commands.push(("Run mock export".to_owned(), PaletteCommand::RunMockExport));
    let mut query = std::mem::take(&mut state.command_palette_query);
    let mut selection = state
        .command_palette_selection
        .min(commands.len().saturating_sub(1));
    let focus_requested = state.command_palette_focus_requested;
    let mut close = false;
    let mut selected: Option<PaletteCommand> = None;
    let modal = egui::Modal::new(Id::unique("chipcomposer_command_palette")).show(ctx, |ui| {
        ui.set_max_width(520.0);
        ui.heading("Command palette");
        ui.small(
            "Type to filter. Up/Down selects a match; Enter runs it; click also runs; Escape closes.",
        );
        let query_response = ui.add(
            egui::TextEdit::singleline(&mut query)
                .id(command_palette_query_id())
                .hint_text("type a command")
                .desired_width(480.0),
        );
        if focus_requested {
            query_response.request_focus();
        }
        if query_response.changed() {
            selection = 0;
        }
        if query_response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        ui.separator();
        let needle = query.trim().to_ascii_lowercase();
        let matches: Vec<&(String, PaletteCommand)> = commands
            .iter()
            .filter(|(label, _)| needle.is_empty() || label.to_ascii_lowercase().contains(&needle))
            .take(14)
            .collect();
        if matches.is_empty() {
            selection = 0;
            ui.label("No matching commands.");
        } else {
            let max_index = matches.len().saturating_sub(1);
            selection = selection.min(max_index);
            if query_response.has_focus() {
                let (up, down) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::ArrowUp),
                        input.key_pressed(egui::Key::ArrowDown),
                    )
                });
                if down {
                    selection = (selection + 1).min(max_index);
                }
                if up {
                    selection = selection.saturating_sub(1);
                }
            }
            for (index, entry) in matches.iter().enumerate() {
                let (label, command) = &**entry;
                if ui
                    .selectable_label(index == selection, label.as_str())
                    .clicked()
                {
                    selected = Some(*command);
                }
            }
            if (query_response.has_focus() || query_response.lost_focus())
                && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                selected = Some(matches[selection].1);
            }
            ui.small(format!(
                "Selected {}/{} ({})",
                selection + 1,
                matches.len(),
                matches[selection].0
            ));
        }
        if ui.button("Close command palette").clicked() {
            close = true;
        }
    });
    state.command_palette_focus_requested = false;
    if modal.should_close() || close || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.show_command_palette = false;
        state.command_palette_selection = 0;
    } else {
        state.command_palette_query = query;
        state.command_palette_selection = selection;
    }
    if let Some(command) = selected {
        state.show_command_palette = false;
        state.command_palette_query.clear();
        state.command_palette_selection = 0;
        match command {
            PaletteCommand::Action(action) => execute_shortcut_action(state, action),
            PaletteCommand::RunValidation => trigger_validation(&mut state.panels),
            PaletteCommand::RunMockExport => trigger_mock_export(&mut state.panels),
        }
    }
}

fn render_top_bar(ui: &mut Ui, state: &mut AppState) {
    let mut menu_action: Option<ShortcutAction> = None;
    ui.horizontal_wrapped(|ui| {
        ui.menu_button("File", |ui| {
            if ui.button("New Project").clicked() {
                menu_action = Some(ShortcutAction::NewProject);
                ui.close();
            }
            if ui.button("Open path").clicked() {
                menu_action = Some(ShortcutAction::FocusOpenPath);
                ui.close();
            }
            if ui.button("Save").clicked() {
                menu_action = Some(ShortcutAction::SaveProject);
                ui.close();
            }
            if ui.button("Save layout").clicked() {
                menu_action = Some(ShortcutAction::SaveLayout);
                ui.close();
            }
            if ui.button("Reset layout").clicked() {
                menu_action = Some(ShortcutAction::ResetLayout);
                ui.close();
            }
        });
        ui.menu_button("Edit", |ui| {
            for (label, action) in [
                ("Undo", ShortcutAction::Undo),
                ("Redo", ShortcutAction::Redo),
                ("Copy rows", ShortcutAction::Copy),
                ("Cut rows", ShortcutAction::Cut),
                ("Paste rows", ShortcutAction::Paste),
            ] {
                if ui.button(label).clicked() {
                    menu_action = Some(action);
                    ui.close();
                }
            }
        });
        ui.menu_button("Transport", |ui| {
            for (label, action) in [
                ("Compile", ShortcutAction::Compile),
                ("Play/Pause", ShortcutAction::PlayPause),
                ("Stop", ShortcutAction::Stop),
                ("Panic silence", ShortcutAction::PanicSilence),
                ("Toggle loop", ShortcutAction::ToggleLoop),
            ] {
                if ui.button(label).clicked() {
                    menu_action = Some(action);
                    ui.close();
                }
            }
        });
        ui.menu_button("View", |ui| {
            for (label, action) in [
                ("Transport monitor", ShortcutAction::ToggleMonitor),
                ("Job center", ShortcutAction::ToggleJobCenter),
                ("Settings", ShortcutAction::ToggleSettings),
                ("Command palette", ShortcutAction::CommandPalette),
                ("Focus tracker", ShortcutAction::FocusTracker),
            ] {
                if ui.button(label).clicked() {
                    menu_action = Some(action);
                    ui.close();
                }
            }
        });
        ui.separator();
        ui.label("Mode:");
        for mode in AppMode::ALL {
            if ui
                .selectable_label(state.mode == mode, mode.label())
                .clicked()
            {
                set_app_mode(state, mode);
            }
        }
        ui.separator();
        ui.strong("ChipComposer Beta");
    });
    if let Some(action) = menu_action {
        execute_shortcut_action(state, action);
    }
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        settings,
        playback,
        autosave,
        jobs,
        arrangement,
        ..
    } = &mut state.panels;
    ui.horizontal_wrapped(|ui| {
        if ui.button("New Project").clicked() {
            if editor.is_dirty() {
                controls.pending_new_project_confirmation = true;
            } else {
                start_new_project(
                    editor,
                    tracker,
                    piano_roll,
                    controls,
                    playback,
                    autosave,
                    arrangement,
                );
            }
        }
        ui.separator();
        let path_label = ui.label("Project package path");
        let open_response = ui
            .add(
                egui::TextEdit::singleline(&mut controls.open_path)
                    .id(open_path_field_id())
                    .hint_text("path/to/project.chipcomposer")
                    .desired_width(300.0),
            )
            .labelled_by(path_label.id);
        if controls.pending_focus_open_path {
            open_response.request_focus();
            controls.pending_focus_open_path = false;
        }
        let open_enter =
            open_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if ui.button("Open").clicked() || open_enter {
            let path = controls.open_path.trim().to_owned();
            if path.is_empty() {
                editor.report_ui_error("Enter a project package path to open.");
            } else if editor.is_dirty() {
                controls.pending_open_confirmation = Some(path);
            } else {
                start_open_job(editor, jobs, path);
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
                    match jobs.request_save(editor, std::path::PathBuf::from(&destination)) {
                        Ok(()) => editor.report_ui_info(format!("Saving {destination}...")),
                        Err(error) => editor.report_ui_error(error),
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
        {
            playback.on_project_edited();
            if let Some(project) = editor.project() {
                tracker.sync_to_project(project);
                piano_roll.sync_to_project(tracker, project);
            }
        }
        if ui
            .add_enabled(editor.can_redo(), egui::Button::new("Redo"))
            .clicked()
            && editor.redo().is_ok()
        {
            playback.on_project_edited();
            if let Some(project) = editor.project() {
                tracker.sync_to_project(project);
                piano_roll.sync_to_project(tracker, project);
            }
        }
        ui.separator();
        ui.checkbox(&mut settings.high_contrast, "High contrast");
        ui.checkbox(&mut settings.large_text, "Large text");
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Compile").clicked() {
            let song = current_song_id(editor, tracker);
            if let Err(error) = playback.request_compile(editor, song) {
                editor.report_ui_error(format!("Compile failed: {error}"));
            }
        }
        if ui.button("Play").clicked() {
            let song = current_song_id(editor, tracker);
            if let Err(error) = playback.request_play(editor, song) {
                editor.report_ui_error(format!("Play failed: {error}"));
            }
        }
        if ui.button("Pause").clicked()
            && let Err(error) = playback.pause()
        {
            editor.report_ui_error(format!("Pause failed: {error}"));
        }
        if ui.button("Stop").clicked()
            && let Err(error) = playback.stop()
        {
            editor.report_ui_error(format!("Stop failed: {error}"));
        }
        let recover_enabled = playback.can_recover_device();
        if ui
            .add_enabled(recover_enabled, egui::Button::new("Recover audio device"))
            .clicked()
        {
            let song = current_song_id(editor, tracker);
            match playback.request_recover_device(editor, song) {
                Ok(()) => editor.report_ui_info("Recovering audio device..."),
                Err(error) => editor.report_ui_error(format!("Recover failed: {error}")),
            }
        }
        let mut loop_enabled = playback.loop_enabled();
        if ui.checkbox(&mut loop_enabled, "Loop").changed()
            && let Err(error) = playback.set_loop(loop_enabled)
        {
            editor.report_ui_error(format!("Loop change failed: {error}"));
        }
        ui.separator();
        let seek_label = ui.label("Seek cycle");
        ui.add(
            egui::TextEdit::singleline(&mut controls.seek_cycle)
                .hint_text("0")
                .desired_width(90.0),
        )
        .labelled_by(seek_label.id);
        if ui.button("Seek").clicked() {
            match controls.seek_cycle.trim().parse::<u64>() {
                Ok(cycle) => match playback.seek_cycle(cycle) {
                    Ok(()) => editor.report_ui_info(format!("Seek requested at cycle {cycle}")),
                    Err(error) => editor.report_ui_error(format!("Seek failed: {error}")),
                },
                Err(_) => editor.report_ui_error("Seek cycle must be an unsigned integer."),
            }
        }
    });
    let recovery_state = autosave.recovery_state().clone();
    match recovery_state {
        RecoveryState::Scanning => {
            ui.small("Checking for recovery data...");
        }
        RecoveryState::Available(metadata) => {
            ui.horizontal_wrapped(|ui| {
                let source = metadata
                    .source_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "(new unsaved project)".to_owned());
                ui.label(format!(
                    "Recovery available: revision {} from {}",
                    metadata.revision, source
                ));
                if ui.button("Recover autosave").clicked() {
                    if autosave.recovery_requires_confirmation(editor) {
                        controls.pending_recovery_confirmation = true;
                    } else if let Err(error) = autosave.request_apply_recovery(editor, false) {
                        editor.report_ui_error(format!("Recovery failed: {error}"));
                    }
                }
                if ui.button("Discard recovery").clicked() {
                    controls.pending_recovery_confirmation = false;
                    autosave.discard_recovery();
                }
            });
        }
        RecoveryState::Applying(metadata) => {
            ui.label(format!(
                "Validating recovery data for revision {}...",
                metadata.revision
            ));
        }
        RecoveryState::Invalid(message) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Recovery data unusable: {message}"))
                        .color(ui.visuals().warn_fg_color),
                );
                if ui.button("Dismiss recovery error").clicked() {
                    autosave.discard_recovery();
                }
            });
        }
        RecoveryState::Unavailable | RecoveryState::Applied { .. } => {}
    }
    let status_line = playback.status_line();
    let response = ui.label(RichText::new(&status_line).monospace());
    response.widget_info(move || WidgetInfo::labeled(Role::Status, true, status_line.clone()));
    if let Some(notice) = &controls.layout_notice {
        ui.small(notice);
    }
}

fn current_song_id(editor: &EditorState, tracker: &TrackerState) -> Option<SongId> {
    let project = editor.project()?;
    tracker
        .selection
        .song
        .filter(|song| project.songs.iter().any(|candidate| candidate.id == *song))
        .or_else(|| project.songs.first().map(|song| song.id))
}

fn render_status_bar(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        playback,
        autosave,
        jobs,
        ..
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
            if editor.was_recovered() {
                ui.label(RichText::new("Recovered").color(ui.visuals().warn_fg_color));
            } else if editor.is_dirty() {
                if matches!(autosave.status(), AutosaveStatus::Failed(_)) {
                    let message = autosave
                        .last_error()
                        .or_else(|| match autosave.status() {
                            AutosaveStatus::Failed(message) => Some(message.as_str()),
                            _ => None,
                        })
                        .unwrap_or("autosave failed");
                    ui.label(
                        RichText::new(format!("Autosave failed: {message}"))
                            .color(ui.visuals().error_fg_color),
                    );
                } else if autosave.is_saving() {
                    ui.label("Saving");
                } else if matches!(autosave.status(), AutosaveStatus::Saved { .. }) {
                    ui.label("Modified (autosaved)");
                } else {
                    ui.label("Modified");
                }
            } else if editor.source_path().is_some() {
                ui.label("Saved");
            } else {
                ui.label("Unmodified");
            }
            if jobs.is_saving() {
                ui.label("Saving package...");
            } else if jobs.is_opening() {
                ui.label("Opening package...");
            }
            ui.separator();
            let summary = tracker.selected_cell_summary(project);
            let response = ui.label(RichText::new(summary.clone()).monospace());
            response.widget_info(move || {
                WidgetInfo::labeled(Role::Label, true, format!("Status bar: {summary}"))
            });
        } else {
            ui.separator();
            ui.label("No project open");
        }
        if let Some(error) = playback.last_error() {
            ui.separator();
            ui.label(
                RichText::new(format!("Playback error: {error}"))
                    .color(ui.visuals().error_fg_color),
            );
        }
        match playback.device_status() {
            DeviceStatus::Idle => {}
            DeviceStatus::Opening => {
                ui.separator();
                ui.label("Audio device opening");
            }
            DeviceStatus::Ready { .. } => {}
            DeviceStatus::Recovering { position } => {
                ui.separator();
                ui.label(format!("Audio device recovering at cycle {position}"));
            }
            DeviceStatus::Faulted {
                position,
                recoverable,
                ..
            } => {
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Audio device faulted at cycle {position} (recoverable: {recoverable})"
                    ))
                    .color(ui.visuals().error_fg_color),
                );
            }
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
        playback,
        ..
    } = panels;
    let before_revision = editor.revision();
    tracker::show_tracker(ui, editor, tracker, settings.high_contrast);
    if editor.revision() != before_revision {
        playback.on_project_edited();
    }
}

fn show_piano_roll_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        settings,
        playback,
        ..
    } = panels;
    let before_revision = editor.revision();
    crate::piano_roll::show_piano_roll(ui, editor, tracker, piano_roll, settings.high_contrast);
    if editor.revision() != before_revision {
        playback.on_project_edited();
    }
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
            tracker.selection_anchor_row = None;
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
            tracker.selection_anchor_row = None;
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
            tracker.selection_anchor_row = None;
            tracker.pending_scroll_to_row = Some(0);
            tracker.focus_requested = true;
        }
    }
}

fn apply_commands(
    editor: &mut EditorState,
    tracker: &mut TrackerState,
    piano_roll: &mut PianoRollState,
    playback: &mut PlaybackManager,
    commands: Vec<DomainCommand>,
) {
    let before_revision = editor.revision();
    for command in commands {
        if editor.apply(command).is_ok()
            && let Some(project) = editor.project()
        {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
    }
    if editor.revision() != before_revision {
        playback.on_project_edited();
    }
}

fn show_arrangement_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        playback,
        arrangement,
        ..
    } = panels;
    let cache_session = editor.session_id();
    let cache_revision = editor.revision().unwrap_or(0);
    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    };
    arrangement.sync_to_project(project);
    if arrangement.selected_pattern.is_none() {
        arrangement.selected_pattern = tracker.selected_channel_pattern(project).map(|p| p.id);
    }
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
            let (total_rows, total_measures) = arrangement::section_totals(song, section);
            ui.label(
                RichText::new(format!(
                    "Timeline: {} rows | {} measures | {} rows/beat | {} orders",
                    total_rows,
                    total_measures,
                    song.timing.rows_per_beat.max(1),
                    section.orders.len()
                ))
                .monospace(),
            );
            let transport = match playback.transport() {
                nes_engine::TransportState::Stopped => "Stopped",
                nes_engine::TransportState::Playing => "Playing",
                nes_engine::TransportState::Paused => "Paused",
                _ => "Unknown",
            };
            if let Some(summary) = playback.compile_summary()
                && summary.song == song.id
                && summary.duration_cycles > 0
            {
                let position = playback.position_cycle().min(summary.duration_cycles);
                let fraction = position as f32 / summary.duration_cycles as f32;
                ui.label(format!(
                    "Playback: {transport} | cycle {} of {} ({:.0}%)",
                    position,
                    summary.duration_cycles,
                    fraction * 100.0
                ));
                show_playback_progress(ui, fraction);
            } else {
                ui.label(format!(
                    "Playback: {transport} | cycle {}",
                    playback.position_cycle()
                ));
            }

            ui.separator();
            ui.heading("Order matrix");
            const ORDER_ROW_HEIGHT: f32 = 76.0;
            egui::ScrollArea::vertical()
                .id_salt("order_matrix_scroll")
                .max_height(76.0)
                .show_rows(
                    ui,
                    ORDER_ROW_HEIGHT,
                    section.orders.len(),
                    |ui, row_range| {
                        for order_index in row_range {
                            let order = &section.orders[order_index];
                            let timeline_row =
                                arrangement::order_timeline_row(song, section, order_index);
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), ORDER_ROW_HEIGHT),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        let timeline_text = timeline_row
                                            .map(|row| {
                                                format!(
                                                    "Order {:02} | {} | {} | {} rows",
                                                    row.order_index,
                                                    row.row_span_label(),
                                                    row.measure_span_label(),
                                                    row.row_count
                                                )
                                            })
                                            .unwrap_or_else(|| format!("Order {:02}", order_index));
                                        let order_selected =
                                            tracker.selection.order == Some(order_index as u32);
                                        if ui
                                            .selectable_label(
                                                order_selected,
                                                RichText::new(timeline_text).monospace(),
                                            )
                                            .clicked()
                                        {
                                            selection_request = Some(SelectionRequest::OrderCell {
                                                song: song.id,
                                                section: section.id,
                                                order: order_index as u32,
                                                channel: tracker.selection.channel,
                                            });
                                        }
                                        for channel in Channel::ALL {
                                            let pattern_id = order.cells[channel.index()];
                                            let text = format!(
                                                "{}: {}",
                                                tracker::channel_short_code(channel),
                                                arrangement::order_cell_label(project, pattern_id)
                                            );
                                            let selected = tracker.selection.order
                                                == Some(order_index as u32)
                                                && tracker.selection.channel == channel;
                                            if ui
                                                .selectable_label(selected, text)
                                                .on_hover_text(format!(
                                                    "Order {:02} {} — pattern {}",
                                                    order_index,
                                                    tracker::channel_full_name(channel),
                                                    pattern_id
                                                        .map(|id| format!("#{}", id.0))
                                                        .unwrap_or_else(|| "none".to_owned())
                                                ))
                                                .clicked()
                                            {
                                                selection_request =
                                                    Some(SelectionRequest::OrderCell {
                                                        song: song.id,
                                                        section: section.id,
                                                        order: order_index as u32,
                                                        channel,
                                                    });
                                            }
                                        }
                                    });
                                },
                            );
                        }
                    },
                );

            if let Some(pattern) = arrangement
                .selected_pattern
                .and_then(|id| project.patterns.iter().find(|pattern| pattern.id == id))
            {
                ui.label(
                    RichText::new(format!(
                        "Selected pattern: #{} {} [{}] — {} rows, {} notes, {} nonempty rows",
                        pattern.id.0,
                        pattern.name,
                        tracker::channel_short_code(pattern.channel),
                        pattern.row_count,
                        arrangement::pattern_note_count(pattern),
                        arrangement::pattern_nonempty_rows(pattern)
                    ))
                    .monospace(),
                );
                if pattern.rows.is_empty() {
                    ui.small("Empty pattern: no musical events stored.");
                }
                let occurrence_snapshot = arrangement.pattern_occurrences_snapshot(
                    project,
                    cache_session,
                    cache_revision,
                    pattern.id,
                    16,
                );
                let occurrence_count = occurrence_snapshot.0;
                let occurrences = &occurrence_snapshot.1;
                if occurrence_count == 0 {
                    ui.label("Unused pattern: not assigned to any arrangement cell.");
                } else {
                    ui.label(format!(
                        "Arrangement occurrences: {}{}",
                        occurrence_count,
                        if occurrence_count > occurrences.len() {
                            format!(" (showing first {})", occurrences.len())
                        } else {
                            " (click to navigate)".to_owned()
                        }
                    ));
                    egui::ScrollArea::vertical()
                        .id_salt("arrangement_occurrences_scroll")
                        .max_height(44.0)
                        .show(ui, |ui| {
                            for occurrence in occurrences {
                                let label = format!(
                                    "Occurrence: {} / {} / Order {:02} / {}",
                                    occurrence.song_name,
                                    occurrence.section_name,
                                    occurrence.order_index,
                                    tracker::channel_short_code(occurrence.channel)
                                );
                                if ui.button(label).clicked() {
                                    arrangement.selected_pattern = Some(pattern.id);
                                    selection_request = Some(SelectionRequest::OrderCell {
                                        song: occurrence.song_id,
                                        section: occurrence.section_id,
                                        order: occurrence.order_index,
                                        channel: occurrence.channel,
                                    });
                                }
                            }
                        });
                }
                let delete_enabled = occurrence_count == 0;
                if ui
                    .add_enabled(delete_enabled, egui::Button::new("Delete unused pattern"))
                    .clicked()
                {
                    controls.pending_delete_pattern = Some(pattern.id);
                }
            }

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
            let compatible_patterns: Vec<&nes_domain::Pattern> = project
                .patterns
                .iter()
                .filter(|pattern| pattern.channel == tracker.selection.channel)
                .collect();
            let current_pattern_id = current_pattern.map(|pattern| pattern.id);
            if compatible_patterns.len() <= 6 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Assign pattern to selected cell:");
                    for pattern in &compatible_patterns {
                        let selected = current_pattern_id == Some(pattern.id);
                        if ui
                            .selectable_label(
                                selected,
                                format!("#{} {}", pattern.id.0, pattern.name),
                            )
                            .clicked()
                        {
                            arrangement.selected_pattern = Some(pattern.id);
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
            } else {
                ui.label("Assign pattern to selected cell:");
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let row_height = 20.0;
                    egui::ScrollArea::vertical()
                        .id_salt("arrangement_assign_pattern_scroll")
                        .max_height(140.0)
                        .show_rows(ui, row_height, compatible_patterns.len(), |ui, range| {
                            for index in range {
                                let pattern = compatible_patterns[index];
                                let selected = current_pattern_id == Some(pattern.id);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), row_height),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .selectable_label(
                                                selected,
                                                format!("#{} {}", pattern.id.0, pattern.name),
                                            )
                                            .clicked()
                                        {
                                            arrangement.selected_pattern = Some(pattern.id);
                                            commands.push(DomainCommand::SetOrderPattern {
                                                song: song.id,
                                                section: section.id,
                                                order: selected_order_index,
                                                channel: tracker.selection.channel,
                                                pattern: Some(pattern.id),
                                            });
                                        }
                                    },
                                );
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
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
            }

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

            ui.separator();
            ui.heading("Arrangement structure");
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("New song name");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.new_song_name)
                        .hint_text("song name")
                        .desired_width(150.0),
                )
                .labelled_by(label.id);
                if ui.button("Create song").clicked() {
                    let name = controls.new_song_name.trim().to_owned();
                    if name.is_empty() {
                        ui_error = Some("Enter a song name before creating.".to_owned());
                    } else {
                        commands.push(DomainCommand::CreateSong { name });
                        controls.new_song_name.clear();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("New section name");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.new_section_name)
                        .hint_text("section name")
                        .desired_width(130.0),
                )
                .labelled_by(label.id);
                if ui.button("Create section").clicked() {
                    let name = controls.new_section_name.trim().to_owned();
                    if name.is_empty() {
                        ui_error = Some("Enter a section name before creating.".to_owned());
                    } else {
                        commands.push(DomainCommand::CreateSection {
                            song: song.id,
                            name,
                        });
                        controls.new_section_name.clear();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let selected_order_index = tracker
                    .selection
                    .order
                    .filter(|order| (*order as usize) < section.orders.len())
                    .unwrap_or(0);
                let rows_label = ui.label("Order row count");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.order_row_count)
                        .hint_text("64")
                        .desired_width(60.0),
                )
                .labelled_by(rows_label.id);
                if ui.button("Set order row count").clicked() {
                    match controls.order_row_count.trim().parse::<u32>() {
                        Ok(row_count) => commands.push(DomainCommand::SetOrderRowCount {
                            song: song.id,
                            section: section.id,
                            order: selected_order_index,
                            row_count,
                        }),
                        Err(_) => {
                            ui_error =
                                Some("Order row count must be an unsigned integer.".to_owned());
                        }
                    }
                }
                if ui.button("Add order row").clicked() {
                    let row_count = controls.order_row_count.trim().parse::<u32>().unwrap_or(64);
                    commands.push(DomainCommand::CreateOrderRow {
                        song: song.id,
                        section: section.id,
                        row_count,
                    });
                }
                if ui.button("Delete selected order row").clicked() {
                    commands.push(DomainCommand::DeleteOrderRow {
                        song: song.id,
                        section: section.id,
                        order: selected_order_index,
                    });
                }
            });

            ui.horizontal_wrapped(|ui| {
                let rename_label = ui.label("Rename section");
                ui.add(
                    egui::TextEdit::singleline(&mut controls.section_rename)
                        .hint_text("new section name")
                        .desired_width(150.0),
                )
                .labelled_by(rename_label.id);
                if ui.button("Rename section").clicked() {
                    let name = controls.section_rename.trim().to_owned();
                    if name.is_empty() {
                        ui_error = Some("Enter a section name before renaming.".to_owned());
                    } else {
                        commands.push(DomainCommand::SetSectionName {
                            song: song.id,
                            section: section.id,
                            name,
                        });
                        controls.section_rename.clear();
                    }
                }
                if ui.button("Delete section").clicked() {
                    commands.push(DomainCommand::DeleteSection {
                        song: song.id,
                        section: section.id,
                    });
                }
            });
        }
    }

    ui.separator();
    ui.heading("Pattern browser");
    ui.horizontal_wrapped(|ui| {
        ui.label("Browse channel:");
        if ui
            .selectable_label(arrangement.pattern_filter.is_none(), "All")
            .clicked()
        {
            arrangement.pattern_filter = None;
        }
        for channel in Channel::ALL {
            if ui
                .selectable_label(
                    arrangement.pattern_filter == Some(channel),
                    format!(
                        "Filter {} {}",
                        tracker::channel_short_code(channel),
                        tracker::channel_full_name(channel)
                    ),
                )
                .clicked()
            {
                arrangement.pattern_filter = Some(channel);
            }
        }
    });
    let pattern_use_counts =
        arrangement.pattern_use_counts_snapshot(project, cache_session, cache_revision);
    let filtered_patterns: Vec<&nes_domain::Pattern> = project
        .patterns
        .iter()
        .filter(|pattern| {
            arrangement
                .pattern_filter
                .is_none_or(|channel| pattern.channel == channel)
        })
        .collect();
    if filtered_patterns.is_empty() {
        ui.label("No patterns match the selected channel filter.");
    } else {
        egui::ScrollArea::vertical()
            .id_salt("pattern_browser_scroll")
            .max_height(180.0)
            .show_rows(ui, 20.0, filtered_patterns.len(), |ui, range| {
                for index in range {
                    let pattern = filtered_patterns[index];
                    let selected = arrangement.selected_pattern == Some(pattern.id);
                    let uses = pattern_use_counts.get(&pattern.id).copied().unwrap_or(0);
                    let label = arrangement::pattern_browser_label_with_uses(pattern, uses);
                    if ui.selectable_label(selected, label).clicked() {
                        arrangement.selected_pattern = Some(pattern.id);
                    }
                }
            });
    }
    if let Some(request) = selection_request {
        if let SelectionRequest::OrderCell {
            song: request_song,
            section: request_section,
            order: request_order,
            channel: request_channel,
        } = &request
            && let Some(song_data) = project
                .songs
                .iter()
                .find(|candidate| candidate.id == *request_song)
            && let Some(section_data) = song_data
                .sections
                .iter()
                .find(|candidate| candidate.id == *request_section)
            && let Some(order_data) = section_data.orders.get(*request_order as usize)
            && let Some(pattern_id) = order_data.cells[request_channel.index()]
        {
            arrangement.selected_pattern = Some(pattern_id);
        }
        apply_selection_request(tracker, editor, request);
    }
    apply_commands(editor, tracker, piano_roll, playback, commands);
    if let Some(message) = ui_error {
        editor.report_ui_error(message);
    }
}

fn show_playback_progress(ui: &mut Ui, fraction: f32) {
    let fraction = fraction.clamp(0.0, 1.0);
    let width = ui.available_width().clamp(120.0, 360.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 12.0), egui::Sense::hover());
    let percent = (fraction * 100.0).round();
    response.widget_info(move || {
        WidgetInfo::labeled(
            Role::Label,
            true,
            format!("Playback progress {percent:.0}%"),
        )
    });
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let filled =
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * fraction, rect.height()));
    painter.rect_filled(filled, 2.0, ui.visuals().selection.bg_fill);
}

fn render_delete_pattern_confirmation(ctx: &egui::Context, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        playback,
        ..
    } = panels;
    let Some(pattern_id) = controls.pending_delete_pattern else {
        return;
    };
    let pattern_name = editor
        .project()
        .and_then(|project| {
            project
                .patterns
                .iter()
                .find(|pattern| pattern.id == pattern_id)
                .map(|pattern| format!("#{} {}", pattern.id.0, pattern.name))
        })
        .unwrap_or_else(|| format!("#{}", pattern_id.0));
    let mut cancel = false;
    let mut confirm = false;
    let modal = egui::Modal::new(Id::unique(
        "chipcomposer_beta_delete_pattern_confirmation",
    ))
    .show(ctx, |ui| {
        ui.set_max_width(460.0);
        ui.heading("Delete unused pattern?");
        ui.label(format!(
            "Deleting unused pattern {pattern_name} removes its notes/events from the project. This can be undone with Undo."
        ));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
            if ui.button("Confirm delete pattern").clicked() {
                confirm = true;
            }
        });
    });
    if modal.should_close() || cancel {
        controls.pending_delete_pattern = None;
    }
    if confirm {
        controls.pending_delete_pattern = None;
        apply_commands(
            editor,
            tracker,
            piano_roll,
            playback,
            vec![DomainCommand::DeletePattern {
                pattern: pattern_id,
            }],
        );
    }
}

fn show_inspector_panel(ui: &mut Ui, panels: &mut PanelsState) {
    let PanelsState {
        editor,
        tracker,
        piano_roll,
        controls,
        playback,
        ..
    } = panels;
    let Some(project) = editor.project() else {
        ui.label("No project open. Use New Project or Open in the top bar.");
        return;
    };
    ui.heading("Selected cell");
    let selection_summary = tracker.selected_cell_summary(project);
    let selection_response = ui.monospace(&selection_summary);
    selection_response.widget_info(move || {
        WidgetInfo::labeled(
            Role::Label,
            true,
            format!("Inspector selection: {selection_summary}"),
        )
    });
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
    let mut pending_commands: Vec<DomainCommand> = Vec::new();
    let mut ui_error = None;
    if ui.button("Set selected row instrument").clicked() {
        match (
            controls.selected_instrument,
            tracker.selected_channel_pattern(project),
        ) {
            (Some(instrument), Some(pattern)) => {
                pending_commands.push(DomainCommand::SetInstrument {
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
    if let Some(pattern) = tracker.selected_channel_pattern(project) {
        let row = tracker.selection.row;
        let existing_effects = pattern
            .rows
            .binary_search_by_key(&row, |stored| stored.row.0)
            .ok()
            .map(|index| pattern.rows[index].effects.clone())
            .unwrap_or_default();
        ui.separator();
        ui.heading("Effects at selected pattern row");
        ui.label(format!(
            "Pattern #{} {} row {:04}",
            pattern.id.0, pattern.name, row
        ));
        if existing_effects.is_empty() {
            ui.small("No effects are stored at this row.");
        } else {
            for effect in &existing_effects {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Column {}: {}",
                            effect.column,
                            tracker::format_effect_event(Some(effect))
                        ))
                        .monospace(),
                    );
                    if ui
                        .small_button(format!("Edit effect column {}", effect.column))
                        .clicked()
                    {
                        controls.effect_column = effect.column;
                        controls.effect_token = tracker::format_effect_event(Some(effect));
                    }
                });
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Effect column:");
            for column in 0..=3 {
                if ui
                    .selectable_label(
                        controls.effect_column == column,
                        format!("Effect column {column}"),
                    )
                    .clicked()
                {
                    controls.effect_column = column;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let token_label = ui.label("Effect token");
            ui.add(
                egui::TextEdit::singleline(&mut controls.effect_token)
                    .hint_text("e.g. PSU02")
                    .desired_width(130.0),
            )
            .labelled_by(token_label.id);
            if ui.button("Set effect").clicked() {
                match tracker::parse_effect_token(&controls.effect_token) {
                    Ok(Some(mut event)) => {
                        event.column = controls.effect_column;
                        pending_commands.push(DomainCommand::SetEffect {
                            pattern: pattern.id,
                            row: RowIndex(row),
                            column: controls.effect_column,
                            effect: Some(event),
                        });
                    }
                    Ok(None) => {
                        ui_error = Some("Enter an effect token before setting.".to_owned());
                    }
                    Err(error) => {
                        ui_error = Some(format!("Invalid effect token: {error}"));
                    }
                }
            }
            if ui.button("Remove effect").clicked() {
                pending_commands.push(DomainCommand::SetEffect {
                    pattern: pattern.id,
                    row: RowIndex(row),
                    column: controls.effect_column,
                    effect: None,
                });
            }
        });
        ui.small(
            "Effect values are validated by the domain transaction layer; provisional registry mnemonics are shown below.",
        );
    }
    ui.separator();
    ui.heading("Effect mnemonics (provisional registry)");
    for spec in EffectRegistry::with_provisional_builtins().specs() {
        ui.small(format!(
            "{} — {} ({})",
            spec.mnemonic, spec.description, spec.id.0
        ));
    }

    if !pending_commands.is_empty() {
        apply_commands(editor, tracker, piano_roll, playback, pending_commands);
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
        playback,
        autosave,
        jobs,
        validation,
        ..
    } = panels;
    ui.heading("Validation & diagnostics");
    ui.small("Command-result/load warnings, background domain validation, and playback compile diagnostics. Domain rules only; no GUI hardware-rule duplication.");
    let diagnostics = editor.diagnostics().to_vec();
    let compile_error = playback.last_compile_error().map(str::to_owned);
    let compile_diagnostics = playback.compile_diagnostics().to_vec();
    let compile_error_diagnostics = playback.last_compile_error_diagnostics().to_vec();
    let validation_current = validation.is_current_for(editor);
    let validation_report = validation.last_report().cloned();
    if let Some(error) = &compile_error {
        ui.label(RichText::new(format!("Playback compile error: {error}")).monospace());
    }
    if let Some(error) = playback.last_error() {
        ui.label(RichText::new(format!("Playback/device error: {error}")).monospace());
    }
    if matches!(autosave.status(), AutosaveStatus::Failed(_))
        && let Some(error) = autosave.last_error()
    {
        ui.label(RichText::new(format!("Autosave error: {error}")).monospace());
    }
    if let Some(error) = jobs.last_error() {
        ui.label(RichText::new(format!("Project I/O error: {error}")).monospace());
    }
    for diagnostic in compile_diagnostics
        .iter()
        .chain(compile_error_diagnostics.iter())
    {
        ui.label(RichText::new(format_diagnostic(diagnostic)).monospace());
    }
    if compile_error.is_some()
        || !compile_diagnostics.is_empty()
        || !compile_error_diagnostics.is_empty()
    {
        ui.separator();
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Run validation").clicked() {
            match validation.request_validation(editor) {
                Ok(()) => editor.report_ui_info(format!(
                    "Validation started for revision {}...",
                    editor.revision().unwrap_or(0)
                )),
                Err(error) => {
                    editor.report_ui_error(format!("Validation failed to start: {error}"))
                }
            }
        }
        if validation.is_busy() && ui.button("Cancel validation").clicked() && validation.cancel() {
            editor.report_ui_info("Validation cancellation requested".to_owned());
        }
        let status = validation_status_text(validation, editor);
        if validation_is_error_state(validation) {
            ui.label(RichText::new(status).color(ui.visuals().error_fg_color));
        } else {
            ui.label(status);
        }
    });
    let validation_diagnostics = validation_report
        .as_ref()
        .filter(|_| validation_current)
        .map(|report| report.diagnostics.clone())
        .unwrap_or_default();
    let mut all_diagnostics = diagnostics;
    all_diagnostics.extend(validation_diagnostics);
    let mut pending_nav: Option<DiagnosticNavigation> = None;
    egui::ScrollArea::vertical()
        .id_salt("diagnostics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if all_diagnostics.is_empty() {
                ui.label("No diagnostics in the current result.");
            }
            for diagnostic in &all_diagnostics {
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
