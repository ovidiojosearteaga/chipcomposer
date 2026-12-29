//! Test-only native eframe/egui A1 probe.
//!
//! This example is deliberately not part of the production `chipcomposer-gui`
//! binary. It launches the real `render_app` path in an eframe native window
//! and emits machine-readable JSON Lines describing native window focus,
//! input events, held physical-key state, partial tracker entry, piano-roll
//! drag state, modal state, shortcut effects, bounded preview state/submission
//! counters, and playback controller/device state.
//!
//! Environment variables:
//! - `CHIPCOMPOSER_A1_PROBE_LOG`: output JSONL path (default/stdout: `-`).
//! - `CHIPCOMPOSER_A1_PROBE_SEED`: comma-separated test-only seed tokens:
//!   `transient` (physical piano mode + audition + partial entry + synthetic
//!   piano drag), `physical` (physical piano mode + audition),
//!   `modal:job_center`,
//!   `modal:command_palette`, `modal:settings`, `modal:monitor`.
//! - `CHIPCOMPOSER_A1_PROBE_DURATION_MS`: auto-close after this many ms.
//! - `CHIPCOMPOSER_A1_PROBE_HEARTBEAT_MS`: periodic state frame interval
//!   (default 500 ms, `0` disables).
//! - `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE`: optional real CPAL audio scenario;
//!   set to `default`/empty for the system default output or an explicit CPAL
//!   device name (for example `PulseAudio Sound Server`). When set, the probe
//!   opens the existing PlaybackManager CPAL path and stops transport so
//!   physical-key preview audio is isolated from timeline playback.
//!
//! The probe intentionally does not configure autosave or load/save workspace
//! layout caches so it cannot mutate user project/layout state.

use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chipcomposer_gui::app::{AppState, execute_shortcut_action, render_app};
use chipcomposer_gui::piano_roll::{NoteDragKind, NoteDragState};
use chipcomposer_gui::playback::DeviceStatus;
use chipcomposer_gui::shortcuts::ShortcutAction;
use chipcomposer_gui::tracker::{CellField, format_note_value};
use eframe::egui::{self, Event};
use nes_audio_output::AudioOutputConfig;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
};
use serde_json::{Value, json};

const WINDOW_TITLE: &str = "ChipComposer A1 Probe";

#[derive(Debug, Clone)]
struct ProbeConfig {
    log_path: Option<String>,
    seed_transient: bool,
    seed_physical: bool,
    modal: Option<String>,
    duration_ms: Option<u64>,
    heartbeat_ms: u64,
    audio_enabled: bool,
    audio_device: Option<String>,
}

impl ProbeConfig {
    fn from_env() -> Self {
        let seed = std::env::var("CHIPCOMPOSER_A1_PROBE_SEED").unwrap_or_default();
        let tokens: Vec<&str> = seed
            .split(',')
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .collect();
        let modal = tokens
            .iter()
            .find_map(|token| token.strip_prefix("modal:").map(str::to_owned));
        let heartbeat_ms = std::env::var("CHIPCOMPOSER_A1_PROBE_HEARTBEAT_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(500);
        let duration_ms = std::env::var("CHIPCOMPOSER_A1_PROBE_DURATION_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0);
        let audio_env = std::env::var("CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE").ok();
        let audio_enabled = audio_env.is_some();
        let audio_device = audio_env.and_then(|value| {
            let value = value.trim();
            if value.is_empty() || value.eq_ignore_ascii_case("default") {
                None
            } else {
                Some(value.to_owned())
            }
        });
        Self {
            log_path: std::env::var("CHIPCOMPOSER_A1_PROBE_LOG").ok(),
            seed_transient: tokens.contains(&"transient"),
            seed_physical: tokens.contains(&"physical"),
            modal,
            duration_ms,
            heartbeat_ms,
            audio_enabled,
            audio_device,
        }
    }
}

struct ProbeLogger {
    output: Box<dyn Write>,
    start: Instant,
}

impl ProbeLogger {
    fn new(path: Option<&str>) -> Self {
        let output: Box<dyn Write> = match path {
            Some(path) if path != "-" => {
                let path = Path::new(path);
                if let Some(parent) = path
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    && let Err(error) = std::fs::create_dir_all(parent)
                {
                    eprintln!("native_a1_probe: cannot create log dir: {error}");
                }
                match OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(path)
                {
                    Ok(file) => Box::new(BufWriter::new(file)),
                    Err(error) => {
                        eprintln!("native_a1_probe: cannot open log {path:?}: {error}");
                        Box::new(std::io::stdout())
                    }
                }
            }
            _ => Box::new(std::io::stdout()),
        };
        Self {
            output,
            start: Instant::now(),
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn emit(&mut self, value: Value) {
        let _ = serde_json::to_writer(&mut self.output, &value);
        let _ = self.output.write_all(b"\n");
        let _ = self.output.flush();
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn new_probe_state(logger: &mut ProbeLogger) -> AppState {
    let mut state = AppState::new();
    if let Err(error) = state.panels.editor.new_project() {
        logger.emit(json!({
            "event": "seed_error",
            "error": format!("{error:?}"),
        }));
    }
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    state.panels.tracker.focus_requested = true;
    if let Err(error) = state.panels.editor.apply(DomainCommand::SetNote {
        pattern: PatternId(4),
        row: RowIndex(0),
        note: Some(NoteEvent {
            value: NoteValue::Chromatic { midi: MidiNote(60) },
            articulation: Articulation::Normal,
        }),
    }) {
        logger.emit(json!({
            "event": "seed_error",
            "error": format!("seed note failed: {error:?}"),
        }));
    }
    state
}

/// Apply test-only seed state only after the native window has actually gained
/// focus and its transition frame has passed, so startup focus-stealing
/// prevention cannot clear the seed before the scripted scenario begins.
fn apply_probe_seed(state: &mut AppState, config: &ProbeConfig, logger: &mut ProbeLogger) -> bool {
    let has_seed = config.seed_physical || config.seed_transient || config.modal.is_some();
    if !has_seed {
        return false;
    }
    if config.seed_physical || config.seed_transient {
        state.panels.tracker.physical_piano_mode = true;
        state.panels.tracker.audition_physical_keys = true;
    }
    if config.seed_transient {
        state.panels.tracker.selection.field = CellField::Note;
        state.panels.tracker.entry = Some("C-".to_owned());
        state.panels.piano_roll.drag = Some(NoteDragState {
            pattern: PatternId(4),
            source_row: 0,
            source_pitch: 60,
            end_row: 4,
            kind: NoteDragKind::Move,
            delta_x: 12.0,
            delta_y: 0.0,
        });
    }
    if let Some(modal) = config.modal.as_deref() {
        match modal {
            "command_palette" => {
                execute_shortcut_action(state, ShortcutAction::CommandPalette);
            }
            "job_center" => state.show_job_center = true,
            "settings" => state.show_settings = true,
            "monitor" => state.show_monitor = true,
            other => logger.emit(json!({
                "event": "seed_warning",
                "warning": format!("unknown modal seed {other:?}"),
            })),
        }
    }
    true
}

fn pulse1_notes(state: &AppState) -> Vec<Value> {
    let Some(project) = state.panels.editor.project() else {
        return Vec::new();
    };
    let Some(order) = state.panels.tracker.selected_order(project) else {
        return Vec::new();
    };
    let Some(pattern_id) = order.order.cells[0] else {
        return Vec::new();
    };
    let Some(pattern) = project
        .patterns
        .iter()
        .find(|pattern| pattern.id == pattern_id)
    else {
        return Vec::new();
    };
    pattern
        .rows
        .iter()
        .map(|row| {
            json!({
                "row": row.row.0,
                "note": row.note.as_ref().map(|note| format_note_value(&note.value)),
                "instrument": row.instrument.map(|instrument| instrument.0),
            })
        })
        .collect()
}

fn state_snapshot(state: &AppState) -> Value {
    let playback = &state.panels.playback;
    let pulse1_notes = pulse1_notes(state);
    let device_status = match playback.device_status() {
        DeviceStatus::Idle => "Idle".to_owned(),
        DeviceStatus::Opening => "Opening".to_owned(),
        DeviceStatus::Ready { .. } => "Ready".to_owned(),
        DeviceStatus::Recovering { .. } => "Recovering".to_owned(),
        DeviceStatus::Faulted { .. } => "Faulted".to_owned(),
    };
    let controller_label = match playback.device_status() {
        DeviceStatus::Ready { label } => Some(label),
        _ => None,
    };
    let negotiated_format = playback.negotiated_format().map(|format| {
        json!({
            "sample_rate": format.sample_rate,
            "channels": format.channels,
            "sample_format": format!("{:?}", format.sample_format),
        })
    });
    let preview_channels: Vec<String> = playback
        .preview_active_channels()
        .into_iter()
        .map(|channel| format!("{channel:?}"))
        .collect();
    let preview_pending_channels: Vec<String> = playback
        .preview_pending_stop_channels()
        .into_iter()
        .map(|channel| format!("{channel:?}"))
        .collect();
    json!({
        "window_focused": state.window_focused,
        "focus_transition_guard": state.focus_transition_guard,
        "focus_loss_count": state.focus_loss_count,
        "focus_gain_count": state.focus_gain_count,
        "tracker_widget_focused": state.tracker_widget_focused,
        "physical_piano_mode": state.panels.tracker.physical_piano_mode,
        "audition_physical_keys": state.panels.tracker.audition_physical_keys,
        "tracker_entry": state.panels.tracker.entry,
        "tracker_selection": {
            "row": state.panels.tracker.selection.row,
            "field": format!("{:?}", state.panels.tracker.selection.field),
        },
        "held_physical_keys": state.panels.tracker.held_physical_key_count(),
        "piano_drag": state.panels.piano_roll.drag.is_some(),
        "mode": format!("{:?}", state.mode),
        "show_command_palette": state.show_command_palette,
        "show_job_center": state.show_job_center,
        "show_settings": state.show_settings,
        "show_monitor": state.show_monitor,
        "revision": state.panels.editor.revision(),
        "status": state.panels.editor.status().text,
        "pulse1_notes": pulse1_notes,
        "preview_active_channel_count": playback.preview_active_channel_count(),
        "preview_active_channels": preview_channels,
        "preview_pending_stop_count": playback.preview_pending_stop_count(),
        "preview_pending_stop_channels": preview_pending_channels,
        "preview_note_submit_count": playback.preview_note_submit_count(),
        "preview_stop_submit_count": playback.preview_stop_submit_count(),
        "preview_error": playback.preview_error(),
        "playback_has_controller": playback.has_controller(),
        "playback_device_status": device_status,
        "playback_controller_label": controller_label,
        "playback_transport": format!("{:?}", playback.transport()),
        "playback_negotiated_format": negotiated_format,
        "playback_last_error": playback.last_error(),
        "playback_is_opening": playback.is_opening_device(),
        "playback_xrun_count": playback.xrun_count(),
        "playback_callback_error_count": playback.callback_error_count(),
        "playback_callback_latency_ns": playback.callback_latency_ns(),
    })
}

#[derive(Debug, Clone)]
struct RawInputObservation {
    input_focused: bool,
    viewport_focused: Option<bool>,
    minimized: Option<bool>,
    occluded: Option<bool>,
    inputs: Vec<Value>,
}

impl RawInputObservation {
    fn capture(ctx: &egui::Context) -> Self {
        ctx.input(|input| {
            let mut inputs = Vec::new();
            for event in &input.events {
                match event {
                    Event::Key {
                        key,
                        physical_key,
                        pressed,
                        repeat,
                        modifiers,
                    } => inputs.push(json!({
                        "kind": "key",
                        "key": format!("{key:?}"),
                        "physical_key": physical_key.map(|key| format!("{key:?}")),
                        "pressed": pressed,
                        "repeat": repeat,
                        "ctrl": modifiers.ctrl,
                        "command": modifiers.command,
                        "shift": modifiers.shift,
                        "alt": modifiers.alt,
                    })),
                    Event::Text(text) => inputs.push(json!({
                        "kind": "text",
                        "text": text,
                    })),
                    Event::Ime(ime) => inputs.push(json!({
                        "kind": "ime",
                        "ime": format!("{ime:?}"),
                    })),
                    Event::WindowFocused(focused) => inputs.push(json!({
                        "kind": "window_focused",
                        "focused": focused,
                    })),
                    _ => {}
                }
            }
            RawInputObservation {
                input_focused: input.focused,
                viewport_focused: input.viewport().focused,
                minimized: input.viewport().minimized,
                occluded: input.viewport().occluded,
                inputs,
            }
        })
    }

    fn same_native(&self, other: &Self) -> bool {
        self.input_focused == other.input_focused
            && self.viewport_focused == other.viewport_focused
            && self.minimized == other.minimized
            && self.occluded == other.occluded
    }
}

struct ProbeApp {
    state: AppState,
    config: ProbeConfig,
    logger: ProbeLogger,
    frame: u64,
    seeded: bool,
    audio_setup_started: bool,
    audio_ready: bool,
    audio_stopped_transport: bool,
    audio_error_logged: Option<String>,
    last_state: Option<Value>,
    last_raw: Option<RawInputObservation>,
    last_frame_log: Instant,
    close_sent: bool,
    started: Instant,
}

impl ProbeApp {
    fn new(state: AppState, config: ProbeConfig, mut logger: ProbeLogger) -> Self {
        logger.emit(json!({
            "event": "start",
            "pid": std::process::id(),
            "window_title": WINDOW_TITLE,
            "unix_ms": unix_ms(),
            "display": std::env::var("DISPLAY").ok(),
            "wayland_display": std::env::var("WAYLAND_DISPLAY").ok(),
            "session_type": std::env::var("XDG_SESSION_TYPE").ok(),
            "seed_transient": config.seed_transient,
            "seed_physical": config.seed_physical,
            "modal": config.modal,
            "duration_ms": config.duration_ms,
            "heartbeat_ms": config.heartbeat_ms,
            "audio_enabled": config.audio_enabled,
            "audio_device": config.audio_device,
            "state": state_snapshot(&state),
        }));
        let started = logger.start;
        let last_state = Some(state_snapshot(&state));
        let seeded = !(config.seed_physical || config.seed_transient || config.modal.is_some());
        Self {
            state,
            config,
            logger,
            frame: 0,
            seeded,
            audio_setup_started: false,
            audio_ready: false,
            audio_stopped_transport: false,
            audio_error_logged: None,
            last_state,
            last_raw: None,
            last_frame_log: started,
            close_sent: false,
            started,
        }
    }

    fn maybe_setup_audio(&mut self) {
        if !self.seeded || !self.config.audio_enabled || self.audio_setup_started {
            return;
        }
        self.audio_setup_started = true;
        self.state
            .panels
            .playback
            .configure_cpal_output(AudioOutputConfig {
                device: self.config.audio_device.clone(),
                requested_sample_rate: None,
                requested_buffer_frames: None,
            });
        let setup = self
            .state
            .panels
            .playback
            .compile(&self.state.panels.editor, None)
            .and_then(|_| {
                self.state
                    .panels
                    .playback
                    .play(&self.state.panels.editor, None)
            });
        if let Err(error) = setup {
            let message = error.to_string();
            self.audio_error_logged = Some(message.clone());
            self.logger.emit(json!({
                "event": "audio_error",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "error": message,
                "state": state_snapshot(&self.state),
            }));
        } else {
            self.logger.emit(json!({
                "event": "audio_start",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "audio_device": self.config.audio_device,
                "state": state_snapshot(&self.state),
            }));
        }
    }

    fn maybe_finalize_audio(&mut self) {
        if !self.audio_setup_started || self.audio_ready {
            return;
        }
        if self.state.panels.playback.has_controller() {
            if !self.audio_stopped_transport {
                let _ = self.state.panels.playback.stop();
                self.audio_stopped_transport = true;
            }
            self.audio_ready = true;
            self.logger.emit(json!({
                "event": "audio_ready",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "state": state_snapshot(&self.state),
            }));
        } else if !self.state.panels.playback.is_opening_device()
            && let Some(error) = self.state.panels.playback.last_error().map(str::to_owned)
            && self.audio_error_logged.as_deref() != Some(error.as_str())
        {
            self.audio_error_logged = Some(error.clone());
            self.logger.emit(json!({
                "event": "audio_error",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "error": error,
                "state": state_snapshot(&self.state),
            }));
        }
    }

    fn maybe_auto_close(&mut self, ctx: &egui::Context) {
        let Some(duration_ms) = self.config.duration_ms else {
            return;
        };
        if !self.close_sent && self.started.elapsed() >= Duration::from_millis(duration_ms) {
            self.close_sent = true;
            self.logger.emit(json!({
                "event": "auto_close",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
            }));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn emit_frame_log_if_needed(&mut self, raw: &RawInputObservation, state: &Value, reason: &str) {
        let state_changed = self.last_state.as_ref() != Some(state);
        let raw_changed = self
            .last_raw
            .as_ref()
            .is_none_or(|previous| !previous.same_native(raw));
        let heartbeat = self.config.heartbeat_ms > 0
            && self.last_frame_log.elapsed() >= Duration::from_millis(self.config.heartbeat_ms);
        if state_changed || raw_changed || heartbeat {
            self.logger.emit(json!({
                "event": "frame",
                "reason": reason,
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "input_focused": raw.input_focused,
                "viewport_focused": raw.viewport_focused,
                "minimized": raw.minimized,
                "occluded": raw.occluded,
                "audio_ready": self.audio_ready,
                "state": state,
            }));
            self.last_frame_log = Instant::now();
        }
        self.last_state = Some(state.clone());
        self.last_raw = Some(raw.clone());
    }
}

impl eframe::App for ProbeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keep production parity: observe unfocused/minimized hidden passes.
        let viewport_focused = ctx.input(|input| input.viewport().focused);
        if viewport_focused == Some(false) {
            self.state.observe_native_window_focus(false);
            let state = state_snapshot(&self.state);
            if self.last_state.as_ref() != Some(&state) {
                self.logger.emit(json!({
                    "event": "logic_focus",
                    "frame": self.frame,
                    "time_ms": self.logger.elapsed_ms(),
                    "unix_ms": unix_ms(),
                    "viewport_focused": viewport_focused,
                    "audio_ready": self.audio_ready,
                    "state": state,
                }));
                self.last_frame_log = Instant::now();
                self.last_state = Some(state);
            }
        }
        self.maybe_finalize_audio();
        self.maybe_auto_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame = self.frame.saturating_add(1);
        let ctx = ui.ctx().clone();
        let raw = RawInputObservation::capture(&ctx);
        let pre_state = state_snapshot(&self.state);
        render_app(ui, &mut self.state);
        if !self.seeded && self.state.window_focused && !self.state.focus_transition_guard {
            self.seeded = true;
            apply_probe_seed(&mut self.state, &self.config, &mut self.logger);
            self.logger.emit(json!({
                "event": "seed_applied",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "state": state_snapshot(&self.state),
            }));
        }
        self.maybe_setup_audio();
        self.maybe_finalize_audio();
        let post_state = state_snapshot(&self.state);

        for input in &raw.inputs {
            let mut event = json!({
                "event": "input",
                "frame": self.frame,
                "time_ms": self.logger.elapsed_ms(),
                "unix_ms": unix_ms(),
                "input_focused": raw.input_focused,
                "viewport_focused": raw.viewport_focused,
                "pre_state": pre_state,
                "state": post_state,
                "detail": input,
            });
            if let Some(marker) = input.get("kind") {
                event["kind"] = marker.clone();
            }
            self.logger.emit(event);
            self.last_frame_log = Instant::now();
        }

        self.emit_frame_log_if_needed(&raw, &post_state, "ui");
        self.maybe_auto_close(&ctx);
    }
}

impl Drop for ProbeApp {
    fn drop(&mut self) {
        self.logger.emit(json!({
            "event": "exit",
            "frame": self.frame,
            "time_ms": self.logger.elapsed_ms(),
            "unix_ms": unix_ms(),
        }));
    }
}

fn main() -> eframe::Result {
    let config = ProbeConfig::from_env();
    let mut logger = ProbeLogger::new(config.log_path.as_deref());
    let state = new_probe_state(&mut logger);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |_creation_context| {
            Ok(Box::new(ProbeApp::new(state, config, logger)) as Box<dyn eframe::App>)
        }),
    )
}
