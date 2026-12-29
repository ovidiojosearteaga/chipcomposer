mod common;

use chipcomposer_gui::app::{AppMode, AppState, render_app};
use chipcomposer_gui::piano_roll::{NoteDragKind, NoteDragState};
use chipcomposer_gui::tracker::CellField;
use eframe::egui::{self, Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::PatternId;

fn open_app_state() -> AppState {
    let mut state = AppState::new();
    state.panels.editor.new_project().unwrap();
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    state.panels.tracker.focus_requested = true;
    state
}

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

fn seed_transient_input(state: &mut AppState) {
    let panels = &mut state.panels;
    panels.tracker.physical_piano_mode = true;
    panels.tracker.selection.field = CellField::Note;
    panels.tracker.entry = Some("C-".to_owned());
    panels.piano_roll.drag = Some(NoteDragState {
        pattern: PatternId(4),
        source_row: 0,
        source_pitch: 60,
        end_row: 4,
        kind: NoteDragKind::Move,
        delta_x: 12.0,
        delta_y: 0.0,
    });
}

#[test]
fn focus_loss_event_clears_state_and_quarantines_same_frame_input() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    seed_transient_input(harness.state_mut());

    // Hold a physical key through the normal event path.
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    assert_eq!(
        harness.state().panels.tracker.held_physical_key_count(),
        1,
        "physical key should be tracked while the window is focused"
    );
    let revision_before = harness.state().panels.editor.revision();

    // Focus loss and stale keys/text arrive in the same frame.
    harness.input_mut().focused = false;
    harness.input_mut().events.extend([
        Event::WindowFocused(false),
        Event::Key {
            key: Key::Num4,
            physical_key: Some(Key::Num4),
            pressed: true,
            repeat: false,
            modifiers: command_modifiers(false),
        },
        Event::Key {
            key: Key::W,
            physical_key: Some(Key::W),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text("D-4".to_owned()),
    ]);
    harness.run_steps(1);

    let state = harness.state();
    assert!(!state.window_focused);
    assert!(state.focus_transition_guard);
    assert!(state.focus_loss_count >= 1);
    assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
    assert!(state.panels.tracker.entry.is_none());
    assert!(state.panels.piano_roll.drag.is_none());
    assert_eq!(state.mode, AppMode::Compose);
    assert_eq!(
        state.panels.editor.revision(),
        revision_before,
        "quarantined keys/text must not mutate the project on focus loss"
    );
    assert!(
        state
            .panels
            .editor
            .status()
            .text
            .contains("Window focus lost"),
        "focus-loss cleanup should be reported in status"
    );
}

#[test]
fn focus_return_frame_blocks_stale_shortcuts_and_text_then_resumes() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);

    harness.input_mut().focused = false;
    harness.input_mut().events.push(Event::WindowFocused(false));
    harness.run_steps(1);
    assert!(!harness.state().window_focused);
    let revision_after_loss = harness.state().panels.editor.revision();

    // Focus returns while stale shortcut/text events are still queued.
    harness.input_mut().focused = true;
    harness.input_mut().events.extend([
        Event::WindowFocused(true),
        Event::Key {
            key: Key::Num4,
            physical_key: Some(Key::Num4),
            pressed: true,
            repeat: false,
            modifiers: command_modifiers(false),
        },
        Event::Text("C-4".to_owned()),
    ]);
    harness.run_steps(1);
    let state = harness.state();
    assert!(state.window_focused);
    assert!(state.focus_transition_guard);
    assert_eq!(state.mode, AppMode::Compose);
    assert!(state.panels.tracker.entry.is_none());
    assert_eq!(state.panels.editor.revision(), revision_after_loss);

    // The next frame is active again: text entry resumes, then a shortcut works.
    harness
        .input_mut()
        .events
        .push(Event::Text("C-4".to_owned()));
    harness.run_steps(1);
    assert!(!harness.state().focus_transition_guard);
    assert_eq!(harness.state().panels.tracker.entry.as_deref(), Some("C-4"));
    harness.input_mut().events.push(Event::Key {
        key: Key::Escape,
        physical_key: Some(Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    harness.input_mut().events.push(Event::Key {
        key: Key::Num4,
        physical_key: Some(Key::Num4),
        pressed: true,
        repeat: false,
        modifiers: command_modifiers(false),
    });
    harness.run_steps(1);
    assert_eq!(harness.state().mode, AppMode::Arrange);
}

#[test]
fn transient_focus_loss_and_gain_in_one_frame_clears_and_quarantines() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    seed_transient_input(harness.state_mut());
    let revision_before = harness.state().panels.editor.revision();

    // The window loses and immediately regains focus within one input batch.
    harness.input_mut().events.extend([
        Event::WindowFocused(false),
        Event::WindowFocused(true),
        Event::Key {
            key: Key::Num4,
            physical_key: Some(Key::Num4),
            pressed: true,
            repeat: false,
            modifiers: command_modifiers(false),
        },
        Event::Text("C-".to_owned()),
    ]);
    harness.run_steps(1);

    let state = harness.state();
    assert!(state.window_focused);
    assert!(state.focus_transition_guard);
    assert!(state.focus_loss_count >= 1);
    assert!(state.focus_gain_count >= 1);
    assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
    assert!(state.panels.tracker.entry.is_none());
    assert!(state.panels.piano_roll.drag.is_none());
    assert_eq!(state.mode, AppMode::Compose);
    assert_eq!(state.panels.editor.revision(), revision_before);

    harness.run_steps(1);
    assert!(!harness.state().focus_transition_guard);
}

#[test]
fn native_hidden_focus_observation_clears_and_return_frame_is_quarantined() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    seed_transient_input(harness.state_mut());

    // Native `App::logic` hidden/minimized path.
    let observation = harness.state_mut().observe_native_window_focus(false);
    assert!(!observation.focused);
    assert!(observation.lost_focus);
    assert!(observation.input_blocked);
    let state = harness.state();
    assert!(!state.window_focused);
    assert_eq!(state.focus_loss_count, 1);
    assert!(state.panels.tracker.entry.is_none());
    assert!(state.panels.tracker.held_physical_key_count() == 0);
    assert!(state.panels.piano_roll.drag.is_none());

    // Repeated hidden unfocused passes do not duplicate the loss transition.
    let repeated = harness.state_mut().observe_native_window_focus(false);
    assert!(!repeated.lost_focus);
    assert_eq!(harness.state().focus_loss_count, 1);

    // Returning to a focused pass blocks stale shortcuts for one transition frame.
    harness.input_mut().focused = true;
    harness.input_mut().events.push(Event::Key {
        key: Key::Num4,
        physical_key: Some(Key::Num4),
        pressed: true,
        repeat: false,
        modifiers: command_modifiers(false),
    });
    harness.run_steps(1);
    let state = harness.state();
    assert!(state.window_focused);
    assert!(state.focus_transition_guard);
    assert_eq!(state.focus_gain_count, 1);
    assert_eq!(state.mode, AppMode::Compose);

    harness.run_steps(1);
    assert!(!harness.state().focus_transition_guard);
}

#[test]
fn stale_repeat_events_are_ignored_after_focus_return() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    {
        let panels = &mut harness.state_mut().panels;
        panels.tracker.physical_piano_mode = true;
        panels.tracker.selection.field = CellField::Note;
    }

    // Focus loss then return; the return frame itself is quarantined.
    harness.input_mut().focused = false;
    harness.input_mut().events.push(Event::WindowFocused(false));
    harness.run_steps(1);
    harness.input_mut().focused = true;
    harness.input_mut().events.push(Event::WindowFocused(true));
    harness.run_steps(1);

    // First real key press after return is accepted.
    harness.input_mut().events.extend([
        Event::Key {
            key: Key::Z,
            physical_key: Some(Key::Z),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text("z".to_owned()),
    ]);
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);
    let revision_after_first = harness.state().panels.editor.revision();

    // egui marks the physically repeated press as repeat=true; tracker and
    // shortcuts must ignore it without re-entering or mutating anything.
    harness.input_mut().events.extend([
        Event::Key {
            key: Key::Z,
            physical_key: Some(Key::Z),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text("z".to_owned()),
    ]);
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);
    assert_eq!(
        harness.state().panels.editor.revision(),
        revision_after_first,
        "repeat presses must not enter additional notes"
    );

    // Releasing the physical key clears held state.
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 0);

    // A direct repeat=true event at the tracker boundary is also ignored.
    let revision_after_release = harness.state().panels.editor.revision();
    let panels = &mut harness.state_mut().panels;
    let changed = panels.tracker.handle_events(
        &[Event::Key {
            key: Key::X,
            physical_key: Some(Key::X),
            pressed: true,
            repeat: true,
            modifiers: Modifiers::NONE,
        }],
        &mut panels.editor,
    );
    assert!(!changed);
    assert_eq!(panels.editor.revision(), revision_after_release);
}

#[test]
fn widget_focus_change_clears_tracker_entry_held_keys_and_piano_drag() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    assert!(harness.state().tracker_widget_focused);
    seed_transient_input(harness.state_mut());
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    assert_eq!(harness.state().panels.tracker.held_physical_key_count(), 1);

    harness
        .get_by_role_and_label(Role::TextInput, "Project package path")
        .click();
    harness.run();

    let state = harness.state();
    assert!(harness.ctx.text_edit_focused());
    assert!(state.panels.tracker.entry.is_none());
    assert_eq!(state.panels.tracker.held_physical_key_count(), 0);
    assert!(state.panels.piano_roll.drag.is_none());
    assert!(!state.tracker_widget_focused);
}

#[test]
fn dock_drag_cancels_stale_piano_note_drag() {
    let mut harness = build_harness(open_app_state());
    harness.run();
    harness.run_steps(2);
    seed_transient_input(harness.state_mut());
    assert!(harness.state().panels.piano_roll.drag.is_some());

    harness
        .ctx
        .set_dragged_id(egui::Id::unique("chipcomposer_test_dock_drag"));
    harness.run_steps(1);
    assert!(
        harness.state().panels.piano_roll.drag.is_none(),
        "a non-piano-roll drag (dock tab/separator) must clear stale drag state"
    );
}
