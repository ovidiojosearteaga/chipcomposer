mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::editor::EditorState;
use chipcomposer_gui::validation::{ValidationManager, ValidationStage};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
};

fn new_project_editor() -> EditorState {
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    editor
}

fn add_note(editor: &mut EditorState, row: u32, midi: u8) {
    editor
        .apply(DomainCommand::SetNote {
            pattern: PatternId(4),
            row: RowIndex(row),
            note: Some(NoteEvent {
                value: NoteValue::Chromatic {
                    midi: MidiNote(midi),
                },
                articulation: Articulation::Normal,
            }),
        })
        .unwrap();
}

fn wait_until_idle(manager: &mut ValidationManager, editor: &EditorState) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(editor);
        if !manager.is_busy() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "validation worker did not finish; pending={:?}, stage={:?}",
            manager.pending_revision(),
            manager.current_stage()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_until_stage(manager: &mut ValidationManager, editor: &EditorState, stage: ValidationStage) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(editor);
        if manager.current_stage() == Some(stage) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "validation stage {stage:?} not observed; current={:?}",
            manager.current_stage()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn validation_uses_shared_immutable_project_snapshot() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let first = editor.shared_project().expect("active shared project");
    let second = editor.shared_project().expect("active shared project");
    assert!(
        Arc::ptr_eq(&first, &second),
        "repeated shared_project calls should be a cheap Arc clone"
    );
    assert_eq!(first.metadata.revision, editor.revision().unwrap());

    add_note(&mut editor, 1, 64);
    let edited = editor.shared_project().expect("active shared project");
    assert!(!Arc::ptr_eq(&first, &edited));
    assert_eq!(first.metadata.revision + 1, edited.metadata.revision);
    assert_ne!(first.patterns, edited.patterns);

    // Validation runs against the current shared snapshot and applies only to
    // the matching session/revision.
    let mut manager = ValidationManager::new();
    manager.request_validation(&editor).unwrap();
    wait_until_idle(&mut manager, &editor);
    let report = manager.last_report().expect("current report");
    assert_eq!(report.revision, edited.metadata.revision);
    assert_eq!(report.session_id, editor.session_id());
    assert_eq!(report.error_count(), 0);
    assert_eq!(manager.last_error(), None);
    assert_eq!(manager.current_stage(), None);
}

#[test]
fn validation_cancel_stops_work_and_never_publishes_obsolete_report() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let before_project = editor.project().unwrap().clone();
    let mut manager = ValidationManager::with_delay(Duration::from_millis(80));
    manager.request_validation(&editor).unwrap();
    assert!(manager.is_busy());
    assert!(manager.is_running());
    assert_eq!(manager.pending_revision(), editor.revision());
    wait_until_stage(&mut manager, &editor, ValidationStage::DomainDriver);
    assert!(!manager.is_cancelling());

    assert!(manager.cancel());
    assert!(manager.is_cancelling());
    assert_eq!(manager.last_cancelled_revision(), editor.revision());
    wait_until_idle(&mut manager, &editor);
    assert!(
        manager.last_report().is_none(),
        "cancelled work must not publish a report"
    );
    assert_eq!(manager.last_cancelled_revision(), editor.revision());
    assert_eq!(editor.project().unwrap(), &before_project);

    // A subsequent fresh request completes normally.
    manager.request_validation(&editor).unwrap();
    wait_until_idle(&mut manager, &editor);
    assert_eq!(
        manager.last_report().unwrap().revision,
        editor.revision().unwrap()
    );
    assert!(manager.is_current_for(&editor));
}

#[test]
fn validation_requests_supersede_and_stay_bounded() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mut manager = ValidationManager::with_delay(Duration::from_millis(20));
    manager.request_validation(&editor).unwrap();
    let first_revision = editor.revision().unwrap();

    // Repeated requests while a worker is in flight replace the queued latest
    // request and never accumulate unbounded workers.
    for step in 0..6_u32 {
        add_note(&mut editor, 1 + step, 62 + step as u8);
        manager.request_validation(&editor).unwrap();
        assert_eq!(manager.pending_revision(), editor.revision());
    }
    let latest_revision = editor.revision().unwrap();
    wait_until_idle(&mut manager, &editor);
    let report = manager.last_report().expect("latest report applied");
    assert_eq!(report.revision, latest_revision);
    assert_ne!(report.revision, first_revision);
    assert!(manager.is_current_for(&editor));
    assert!(manager.last_discarded_revision().is_some());

    // A stale in-flight result after an edit is cancelled/discarded and does
    // not overwrite the project or publish an old report.
    let before_edit = editor.project().unwrap().clone();
    manager.request_validation(&editor).unwrap();
    add_note(&mut editor, 20, 70);
    manager.poll(&editor);
    wait_until_idle(&mut manager, &editor);
    assert_ne!(
        manager.last_report().unwrap().revision,
        editor.revision().unwrap()
    );
    assert!(editor.project().unwrap() != &before_edit);

    // A new validation request for the edited revision succeeds.
    manager.request_validation(&editor).unwrap();
    wait_until_idle(&mut manager, &editor);
    assert_eq!(
        manager.last_report().unwrap().revision,
        editor.revision().unwrap()
    );
}

#[test]
fn validation_session_replacement_invalidates_old_results_and_pending_work() {
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let mut manager = ValidationManager::with_delay(Duration::from_millis(30));
    manager.request_validation(&editor).unwrap();
    wait_until_stage(&mut manager, &editor, ValidationStage::DomainDriver);
    let old_session = editor.session_id();
    let old_revision = editor.revision().unwrap();

    // Replace session while validation is running.
    editor.new_project().unwrap();
    assert_ne!(editor.session_id(), old_session);
    assert!(manager.last_report().is_none());
    manager.poll(&editor);
    wait_until_idle(&mut manager, &editor);
    assert!(
        manager.last_report().is_none(),
        "previous-session result must not publish after replacement"
    );
    assert!(
        manager.last_cancelled_revision().is_some() || manager.last_discarded_revision().is_some()
    );
    assert!(manager.last_report().map(|r| r.revision) != Some(old_revision));

    // Fresh session validation works cleanly.
    manager.request_validation(&editor).unwrap();
    wait_until_idle(&mut manager, &editor);
    let report = manager.last_report().expect("new session report");
    assert_eq!(report.session_id, editor.session_id());
    assert!(manager.is_current_for(&editor));

    // A completed report is cleared when the session is later replaced.
    editor.new_project().unwrap();
    manager.poll(&editor);
    assert!(manager.last_report().is_none());
}

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 920.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn wait_harness(harness: &mut Harness<'_, AppState>, mut condition: impl FnMut(&AppState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if condition(harness.state()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for UI validation state; status={}",
            harness.state().panels.editor.status().text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn validation_ui_shows_stage_progress_and_cancellation() {
    let mut state = AppState::new();
    state.panels.editor = new_project_editor();
    add_note(&mut state.panels.editor, 0, 60);
    state.panels.validation = ValidationManager::with_delay(Duration::from_millis(200));
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);

    harness.get_by_label("Run validation").click();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if harness
            .query_all_by_label_contains("Validation running: domain/driver checks for revision")
            .next()
            .is_some()
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "validation UI should show running stage progress"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.get_by_label("Cancel validation").click();
    wait_harness(&mut harness, |state| !state.panels.validation.is_busy());
    assert!(
        harness
            .query_all_by_label_contains("Validation cancelled for revision")
            .next()
            .is_some(),
        "validation UI should show cancellation completion"
    );
    assert!(harness.state().panels.validation.last_report().is_none());

    // A fresh run shows completion status.
    harness.get_by_label("Run validation").click();
    wait_harness(&mut harness, |state| {
        !state.panels.validation.is_busy()
            && state.panels.validation.is_current_for(&state.panels.editor)
    });
    assert!(
        harness
            .query_all_by_label_contains("Validation current for revision")
            .next()
            .is_some()
    );
}
