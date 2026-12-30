mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, PanelsState, render_app};
use chipcomposer_gui::autosave::{
    AutosaveManager, AutosaveStatus, FilesystemRecoveryStore, RECOVERY_FILE, RecoveryMetadata,
    RecoveryScan, RecoveryState, RecoveryStore, RecoveryWriteOutcome,
};
use chipcomposer_gui::editor::EditorState;
use eframe::egui::{self, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    Articulation, DomainCommand, MidiNote, NoteEvent, NoteValue, PatternId, Project, RowIndex,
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

fn wait_until(
    manager: &mut AutosaveManager,
    editor: &EditorState,
    mut condition: impl FnMut(&AutosaveManager) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(editor);
        if condition(manager) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for autosave condition; status {:?}, error {:?}",
            manager.status(),
            manager.last_error()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_idle(manager: &mut AutosaveManager, editor: &EditorState) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(editor);
        if !manager.needs_repaint() {
            return;
        }
        assert!(Instant::now() < deadline, "autosave worker did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn normalized_project(project: &Project) -> Project {
    let mut normalized = project.clone();
    normalized.metadata.revision = 0;
    normalized
}

struct BlockGate {
    armed: AtomicBool,
    entered_tx: Mutex<mpsc::Sender<()>>,
    release_rx: Mutex<mpsc::Receiver<()>>,
}

struct TestStore {
    inner: FilesystemRecoveryStore,
    write_calls: AtomicUsize,
    published: AtomicUsize,
    stale: AtomicUsize,
    fail_writes: AtomicBool,
    gate: Option<BlockGate>,
}

impl TestStore {
    fn new(gate: Option<BlockGate>) -> Arc<Self> {
        Arc::new(Self {
            inner: FilesystemRecoveryStore,
            write_calls: AtomicUsize::new(0),
            published: AtomicUsize::new(0),
            stale: AtomicUsize::new(0),
            fail_writes: AtomicBool::new(false),
            gate,
        })
    }
}

fn blocking_store() -> (Arc<TestStore>, mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let store = TestStore::new(Some(BlockGate {
        armed: AtomicBool::new(true),
        entered_tx: Mutex::new(entered_tx),
        release_rx: Mutex::new(release_rx),
    }));
    (store, entered_rx, release_tx)
}

impl RecoveryStore for TestStore {
    fn write(
        &self,
        dir: &Path,
        project: &Project,
        assets: &BTreeMap<String, Vec<u8>>,
        metadata: &RecoveryMetadata,
        latest_seq: &AtomicU64,
        seq: u64,
    ) -> Result<RecoveryWriteOutcome, String> {
        self.write_calls.fetch_add(1, Ordering::SeqCst);
        if let Some(gate) = &self.gate
            && gate.armed.swap(false, Ordering::SeqCst)
        {
            let _ = gate.entered_tx.lock().unwrap().send(());
            let _ = gate.release_rx.lock().unwrap().recv();
        }
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err("injected autosave write failure".to_owned());
        }
        let outcome = self
            .inner
            .write(dir, project, assets, metadata, latest_seq, seq)?;
        match &outcome {
            RecoveryWriteOutcome::Written(_) => {
                self.published.fetch_add(1, Ordering::SeqCst);
            }
            RecoveryWriteOutcome::Stale => {
                self.stale.fetch_add(1, Ordering::SeqCst);
            }
        }
        Ok(outcome)
    }

    fn clear(&self, dir: &Path) -> Result<(), String> {
        self.inner.clear(dir)
    }

    fn scan(&self, dir: &Path) -> RecoveryScan {
        self.inner.scan(dir)
    }
}

fn encode_artifact_raw(metadata_bytes: &[u8], package_bytes: &[u8]) -> Vec<u8> {
    let mut artifact = Vec::new();
    artifact.extend_from_slice(b"CCRECOV1");
    artifact.extend_from_slice(&(metadata_bytes.len() as u32).to_le_bytes());
    artifact.extend_from_slice(&(package_bytes.len() as u64).to_le_bytes());
    artifact.extend_from_slice(metadata_bytes);
    artifact.extend_from_slice(package_bytes);
    artifact
}

fn encode_artifact(metadata: &RecoveryMetadata, package_bytes: &[u8]) -> Vec<u8> {
    encode_artifact_raw(&serde_json::to_vec(metadata).unwrap(), package_bytes)
}

fn scan_state(dir: &Path, editor: &EditorState) -> RecoveryState {
    let mut manager = AutosaveManager::with_recovery_dir(dir);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        manager.poll(editor);
        let state = manager.recovery_state().clone();
        if !matches!(state, RecoveryState::Scanning) {
            return state;
        }
        assert!(Instant::now() < deadline, "recovery scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn request_apply_and_wait(
    manager: &mut AutosaveManager,
    editor: &mut EditorState,
    confirm_replace_dirty: bool,
) -> Result<chipcomposer_gui::editor::OpenOutcome, String> {
    manager.request_apply_recovery(editor, confirm_replace_dirty)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(result) = manager.poll_with_editor(editor) {
            return result;
        }
        assert!(
            Instant::now() < deadline,
            "recovery validation did not finish; state {:?}",
            manager.recovery_state()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn autosave_after_edits_publishes_valid_recovery_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);
    let revision = editor.revision().unwrap();

    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut manager, &editor);
    manager.observe_editor(&editor);
    wait_until(
        &mut manager,
        &editor,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == revision),
    );

    assert!(dir.path().join(RECOVERY_FILE).is_file());
    assert_eq!(
        manager.last_autosaved(),
        Some((editor.session_id(), revision))
    );

    let mut probe = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut probe, &editor);
    match probe.recovery_state().clone() {
        RecoveryState::Available(metadata) => {
            assert_eq!(metadata.revision, revision);
            assert_eq!(metadata.session_id, editor.session_id());
        }
        other => panic!("expected valid recovery, got {other:?}"),
    }
    assert_eq!(editor.project().unwrap().patterns, {
        let scan_store = FilesystemRecoveryStore;
        match scan_store.scan(dir.path()) {
            RecoveryScan::Valid(data) => data.loaded.project.patterns,
            other => panic!("unexpected scan {other:?}"),
        }
    });
}

#[test]
fn no_op_autosave_for_unchanged_project() {
    let dir = tempfile::tempdir().unwrap();
    let store = TestStore::new(None);
    let mut editor = new_project_editor();
    add_note(&mut editor, 0, 60);

    let mut manager = AutosaveManager::with_store(dir.path(), store.clone());
    wait_idle(&mut manager, &editor);
    manager.observe_editor(&editor);
    wait_until(&mut manager, &editor, |manager| {
        matches!(manager.status(), AutosaveStatus::Saved { .. })
    });
    assert_eq!(store.write_calls.load(Ordering::SeqCst), 1);
    assert_eq!(store.published.load(Ordering::SeqCst), 1);

    for _ in 0..8 {
        manager.poll(&editor);
        manager.observe_editor(&editor);
        wait_idle(&mut manager, &editor);
    }
    assert_eq!(
        store.write_calls.load(Ordering::SeqCst),
        1,
        "unchanged project must not trigger another autosave write"
    );
}

#[test]
fn rapid_edits_prevent_stale_background_write_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let (store, entered_rx, release_tx) = blocking_store();
    let mut editor = new_project_editor();

    let mut manager = AutosaveManager::with_store(dir.path(), store.clone());
    wait_idle(&mut manager, &editor);
    let _ = entered_rx.try_recv();

    add_note(&mut editor, 0, 60);
    manager.observe_editor(&editor);
    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("first autosave write entered");

    add_note(&mut editor, 4, 64);
    let latest_revision = editor.revision().unwrap();
    manager.observe_editor(&editor);
    release_tx.send(()).unwrap();

    wait_until(&mut manager, &editor, |manager| {
        !manager.needs_repaint()
            && manager.last_autosaved() == Some((editor.session_id(), latest_revision))
    });
    assert!(
        store.stale.load(Ordering::SeqCst) >= 1,
        "stale in-flight write must be skipped once a newer revision arrives"
    );
    assert_eq!(store.published.load(Ordering::SeqCst), 1);

    let metadata = match FilesystemRecoveryStore.scan(dir.path()) {
        RecoveryScan::Valid(data) => data.metadata,
        other => panic!("expected valid recovery, got {other:?}"),
    };
    assert_eq!(
        metadata.revision, latest_revision,
        "published recovery must contain the newest revision"
    );
}

#[test]
fn interrupted_or_failed_write_preserves_previous_recovery_and_project() {
    let dir = tempfile::tempdir().unwrap();
    let store = TestStore::new(None);
    store.fail_writes.store(false, Ordering::SeqCst);
    let mut editor = new_project_editor();

    let mut manager = AutosaveManager::with_store(dir.path(), store.clone());
    wait_idle(&mut manager, &editor);
    add_note(&mut editor, 0, 60);
    manager.observe_editor(&editor);
    let first_revision = editor.revision().unwrap();
    wait_until(
        &mut manager,
        &editor,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == first_revision),
    );

    store.fail_writes.store(true, Ordering::SeqCst);
    add_note(&mut editor, 4, 64);
    let failed_revision = editor.revision().unwrap();
    manager.observe_editor(&editor);
    wait_until(
        &mut manager,
        &editor,
        |manager| matches!(manager.status(), AutosaveStatus::Failed(message) if message.contains("injected")),
    );
    assert_eq!(editor.revision(), Some(failed_revision));
    assert_eq!(
        editor.project().unwrap().metadata.revision,
        failed_revision,
        "failed autosave must not mutate the in-memory project"
    );
    let metadata = match FilesystemRecoveryStore.scan(dir.path()) {
        RecoveryScan::Valid(data) => data.metadata,
        other => panic!("previous valid recovery must survive failed write: {other:?}"),
    };
    assert_eq!(metadata.revision, first_revision);

    store.fail_writes.store(false, Ordering::SeqCst);
    add_note(&mut editor, 8, 67);
    let recovered_revision = editor.revision().unwrap();
    manager.observe_editor(&editor);
    wait_until(
        &mut manager,
        &editor,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == recovered_revision),
    );
    let metadata = match FilesystemRecoveryStore.scan(dir.path()) {
        RecoveryScan::Valid(data) => data.metadata,
        other => panic!("retry should publish valid recovery, got {other:?}"),
    };
    assert_eq!(metadata.revision, recovered_revision);
}

#[test]
fn recovery_applies_explicitly_without_overwriting_original_and_preserves_undo_consistency() {
    let dir = tempfile::tempdir().unwrap();
    let recovery_dir = dir.path().join("recovery");
    let original_path = dir.path().join("original.chipcomposer");

    let mut original_editor = new_project_editor();
    original_editor.save_path(&original_path).unwrap();
    let original_bytes = std::fs::read(&original_path).unwrap();

    add_note(&mut original_editor, 0, 60);
    let edited_project = original_editor.project().unwrap().clone();
    let edited_revision = original_editor.revision().unwrap();
    let mut manager = AutosaveManager::with_recovery_dir(&recovery_dir);
    wait_idle(&mut manager, &original_editor);
    manager.observe_editor(&original_editor);
    wait_until(
        &mut manager,
        &original_editor,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == edited_revision),
    );

    // Simulated restart: fresh editor and manager, original package untouched.
    let mut restarted = EditorState::new();
    restarted.open_path(&original_path).unwrap();
    let baseline_project = restarted.project().unwrap().clone();
    let baseline_revision = restarted.revision();
    let mut restarted_manager = AutosaveManager::with_recovery_dir(&recovery_dir);
    wait_idle(&mut restarted_manager, &restarted);
    assert!(matches!(
        restarted_manager.recovery_state(),
        RecoveryState::Available(_)
    ));

    let outcome = request_apply_and_wait(&mut restarted_manager, &mut restarted, false).unwrap();
    assert_eq!(outcome.revision, edited_revision);
    assert!(restarted.was_recovered());
    assert_eq!(restarted.source_path(), None);
    assert_eq!(restarted.project().unwrap(), &edited_project);
    assert_eq!(restarted.revision(), Some(edited_revision));
    assert!(restarted.is_dirty());
    assert_eq!(
        std::fs::read(&original_path).unwrap(),
        original_bytes,
        "recovery must not modify the original project file"
    );
    assert_eq!(
        baseline_project.metadata.revision,
        baseline_revision.unwrap(),
        "baseline open remains untouched"
    );

    // Undo/redo after recovery stays consistent with the recovered project.
    let recovered_project = restarted.project().unwrap().clone();
    add_note(&mut restarted, 8, 67);
    let edited_after_recovery = restarted.project().unwrap().clone();
    assert_ne!(
        normalized_project(&edited_after_recovery),
        normalized_project(&recovered_project)
    );
    restarted.undo().unwrap();
    assert_eq!(
        normalized_project(restarted.project().unwrap()),
        normalized_project(&recovered_project)
    );
    restarted.redo().unwrap();
    assert_eq!(
        normalized_project(restarted.project().unwrap()),
        normalized_project(&edited_after_recovery)
    );

    // Explicit save to a new path works and still leaves the original intact.
    let recovered_path = dir.path().join("recovered.chipcomposer");
    restarted.save_path(&recovered_path).unwrap();
    assert_eq!(
        std::fs::read(&original_path).unwrap(),
        original_bytes,
        "original file remains untouched after saving recovered project elsewhere"
    );
    let mut check = EditorState::new();
    check.open_path(&recovered_path).unwrap();
    assert_eq!(check.project().unwrap().songs, edited_project.songs);
}

#[test]
fn missing_invalid_incomplete_and_incompatible_recovery_data_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = EditorState::new();
    editor.new_project().unwrap();
    add_note(&mut editor, 0, 60);
    let before_project = editor.project().unwrap().clone();
    let before_revision = editor.revision();

    // Missing.
    let empty_dir = dir.path().join("missing");
    std::fs::create_dir_all(&empty_dir).unwrap();
    assert_eq!(scan_state(&empty_dir, &editor), RecoveryState::Unavailable);

    // Create a valid package for corruption/incompatibility cases.
    let package_path = dir.path().join("valid.chipcomposer");
    let mut package_editor = EditorState::new();
    package_editor.new_project().unwrap();
    package_editor.save_path(&package_path).unwrap();
    let valid_package = std::fs::read(&package_path).unwrap();
    let metadata = RecoveryMetadata {
        format_version: 1,
        session_id: 1,
        revision: 0,
        saved_revision: 0,
        source_path: Some(package_path.clone()),
    };

    // Truncated header.
    let truncated_header = dir.path().join("truncated_header");
    std::fs::create_dir_all(&truncated_header).unwrap();
    std::fs::write(truncated_header.join(RECOVERY_FILE), b"CCRECOV1").unwrap();
    match scan_state(&truncated_header, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("incomplete")),
        other => panic!("expected truncated header error, got {other:?}"),
    }

    // Length mismatch / incomplete artifact body.
    let incomplete_body = dir.path().join("incomplete_body");
    std::fs::create_dir_all(&incomplete_body).unwrap();
    let valid_artifact = encode_artifact(&metadata, &valid_package);
    std::fs::write(
        incomplete_body.join(RECOVERY_FILE),
        &valid_artifact[..valid_artifact.len() - 25],
    )
    .unwrap();
    match scan_state(&incomplete_body, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("incomplete")),
        other => panic!("expected incomplete artifact error, got {other:?}"),
    }

    // Malformed metadata inside an otherwise complete artifact.
    let malformed_meta = dir.path().join("malformed_meta");
    std::fs::create_dir_all(&malformed_meta).unwrap();
    std::fs::write(
        malformed_meta.join(RECOVERY_FILE),
        encode_artifact_raw(b"{not json", &valid_package),
    )
    .unwrap();
    match scan_state(&malformed_meta, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("malformed")),
        other => panic!("expected malformed metadata error, got {other:?}"),
    }

    // Truncated/malformed package payload.
    let bad_package = dir.path().join("bad_package");
    std::fs::create_dir_all(&bad_package).unwrap();
    std::fs::write(
        bad_package.join(RECOVERY_FILE),
        encode_artifact(&metadata, &valid_package[..20]),
    )
    .unwrap();
    match scan_state(&bad_package, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("invalid")),
        other => panic!("expected invalid package error, got {other:?}"),
    }

    // Checksum-corrupted package payload (valid ZIP shape, rejected by codec).
    let corrupted_package = dir.path().join("corrupted_package");
    std::fs::create_dir_all(&corrupted_package).unwrap();
    let mut corrupt = valid_package.clone();
    let last = corrupt.len() - 1;
    corrupt[last] ^= 0xFF;
    std::fs::write(
        corrupted_package.join(RECOVERY_FILE),
        encode_artifact(&metadata, &corrupt),
    )
    .unwrap();
    match scan_state(&corrupted_package, &editor) {
        RecoveryState::Invalid(message) => assert!(
            message.contains("invalid")
                || message.contains("checksum")
                || message.contains("archive")
                || message.contains("ZIP")
                || message.contains("zip")
        ),
        other => panic!("expected corrupted package error, got {other:?}"),
    }

    // Incompatible metadata version.
    let incompatible = dir.path().join("incompatible");
    std::fs::create_dir_all(&incompatible).unwrap();
    let mut future_metadata = metadata.clone();
    future_metadata.format_version = 99;
    std::fs::write(
        incompatible.join(RECOVERY_FILE),
        encode_artifact(&future_metadata, &valid_package),
    )
    .unwrap();
    match scan_state(&incompatible, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("incompatible")),
        other => panic!("expected incompatible metadata error, got {other:?}"),
    }

    // Metadata revision does not match package.
    let mismatched = dir.path().join("mismatched");
    std::fs::create_dir_all(&mismatched).unwrap();
    let mut mismatch_metadata = metadata.clone();
    mismatch_metadata.revision = 7;
    std::fs::write(
        mismatched.join(RECOVERY_FILE),
        encode_artifact(&mismatch_metadata, &valid_package),
    )
    .unwrap();
    match scan_state(&mismatched, &editor) {
        RecoveryState::Invalid(message) => assert!(message.contains("inconsistent")),
        other => panic!("expected inconsistent recovery error, got {other:?}"),
    }

    // None of these scans or failed applies disturbed the current session.
    let mut manager = AutosaveManager::with_recovery_dir(&bad_package);
    wait_idle(&mut manager, &editor);
    assert!(manager.request_apply_recovery(&editor, true).is_err());
    assert_eq!(editor.project().unwrap(), &before_project);
    assert_eq!(editor.revision(), before_revision);
}

#[test]
fn ui_recovery_prompt_is_explicit_and_preserves_current_project_until_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let mut original = new_project_editor();
    add_note(&mut original, 0, 60);
    let recovered_project = original.project().unwrap().clone();
    let revision = original.revision().unwrap();
    let mut autosave = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut autosave, &original);
    autosave.observe_editor(&original);
    wait_until(
        &mut autosave,
        &original,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == revision),
    );
    drop(autosave);

    let mut state = AppState::new();
    state.configure_autosave(dir.path());
    let mut harness: Harness<'static, AppState> = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run();
        if matches!(
            harness.state().panels.autosave.recovery_state(),
            RecoveryState::Available(_)
        ) {
            break;
        }
        assert!(Instant::now() < deadline, "recovery prompt did not appear");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(harness.state().panels.editor.project().is_none());
    harness
        .get_by_role_and_label(Role::Button, "Recover autosave")
        .click();
    let apply_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if matches!(
            harness.state().panels.autosave.recovery_state(),
            RecoveryState::Applied { .. }
        ) {
            break;
        }
        assert!(
            Instant::now() < apply_deadline,
            "recovery apply did not complete; state {:?}, status {}",
            harness.state().panels.autosave.recovery_state(),
            harness.state().panels.editor.status().text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &recovered_project
    );
    assert!(harness.state().panels.editor.was_recovered());
}

fn seed_recovery_artifact(dir: &Path) -> (EditorState, Project, u64, RecoveryMetadata) {
    let mut original = new_project_editor();
    add_note(&mut original, 0, 60);
    let project = original.project().unwrap().clone();
    let revision = original.revision().unwrap();
    let mut manager = AutosaveManager::with_recovery_dir(dir);
    wait_idle(&mut manager, &original);
    manager.observe_editor(&original);
    wait_until(
        &mut manager,
        &original,
        |manager| matches!(manager.status(), AutosaveStatus::Saved { revision: r } if *r == revision),
    );
    let metadata = match FilesystemRecoveryStore.scan(dir) {
        RecoveryScan::Valid(data) => data.metadata.clone(),
        other => panic!("expected valid seeded recovery, got {other:?}"),
    };
    (original, project, revision, metadata)
}

#[test]
fn dirty_recovery_requires_confirmation_and_cancel_preserves_session() {
    let dir = tempfile::tempdir().unwrap();
    let (_seeded, expected_project, _revision, metadata) = seed_recovery_artifact(dir.path());

    let mut active = new_project_editor();
    add_note(&mut active, 4, 64);
    let active_project = active.project().unwrap().clone();
    let active_revision = active.revision();
    assert!(active.is_dirty());

    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut manager, &active);
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(metadata.clone())
    );

    let error = manager
        .request_apply_recovery(&active, false)
        .expect_err("dirty session must require confirmation");
    assert!(error.contains("confirmation"));
    assert_eq!(active.project().unwrap(), &active_project);
    assert_eq!(active.revision(), active_revision);
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(metadata.clone()),
        "candidate must remain available after rejecting unconfirmed apply"
    );

    // Explicit confirmation applies the intended candidate.
    let outcome = request_apply_and_wait(&mut manager, &mut active, true).unwrap();
    assert_eq!(outcome.revision, active.revision().unwrap());
    assert_eq!(active.project().unwrap(), &expected_project);
    assert!(active.was_recovered());
}

#[test]
fn ui_dirty_recovery_confirmation_cancel_and_confirm() {
    let dir = tempfile::tempdir().unwrap();
    let (_seeded, expected_project, _revision, _metadata) = seed_recovery_artifact(dir.path());

    let (store, _entered_rx, release_tx) = blocking_store();
    let mut state = AppState::new();
    state.panels.autosave = AutosaveManager::with_store(dir.path(), store);
    state.panels.editor.new_project().unwrap();
    add_note(&mut state.panels.editor, 4, 64);
    {
        let PanelsState {
            editor,
            tracker,
            piano_roll,
            ..
        } = &mut state.panels;
        if let Some(project) = editor.project() {
            tracker.sync_to_project(project);
            piano_roll.sync_to_project(tracker, project);
        }
    }
    let active_project = state.panels.editor.project().unwrap().clone();
    let active_revision = state.panels.editor.revision();

    let mut harness: Harness<'static, AppState> = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if matches!(
            harness.state().panels.autosave.recovery_state(),
            RecoveryState::Available(_)
        ) {
            break;
        }
        assert!(Instant::now() < deadline, "recovery prompt did not appear");
        std::thread::sleep(Duration::from_millis(5));
    }

    harness
        .get_by_role_and_label(Role::Button, "Recover autosave")
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .state()
            .panels
            .controls
            .pending_recovery_confirmation
    );
    assert!(
        harness
            .query_all_by_label_contains("Replace unsaved project with recovered autosave")
            .next()
            .is_some()
    );
    let unnamed_non_dock: Vec<String> = harness
        .unnamed_widgets()
        .into_iter()
        .filter(|entry| !entry.starts_with("Splitter"))
        .collect();
    assert!(
        unnamed_non_dock.is_empty(),
        "recovery confirmation has unnamed widgets: {unnamed_non_dock:?}"
    );
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &active_project
    );
    assert_eq!(harness.state().panels.editor.revision(), active_revision);
    assert!(matches!(
        harness.state().panels.autosave.recovery_state(),
        RecoveryState::Available(_)
    ));

    harness
        .get_by_role_and_label(Role::Button, "Cancel recovery")
        .click();
    harness.run_steps(2);
    assert!(
        !harness
            .state()
            .panels
            .controls
            .pending_recovery_confirmation
    );
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &active_project
    );
    assert_eq!(harness.state().panels.editor.revision(), active_revision);
    assert!(matches!(
        harness.state().panels.autosave.recovery_state(),
        RecoveryState::Available(_)
    ));

    harness
        .get_by_role_and_label(Role::Button, "Recover autosave")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::Button, "Discard and recover autosave")
        .click();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if matches!(
            harness.state().panels.autosave.recovery_state(),
            RecoveryState::Applied { .. }
        ) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "confirmed recovery did not complete; status {}",
            harness.state().panels.editor.status().text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        harness.state().panels.editor.project().unwrap(),
        &expected_project
    );
    assert!(harness.state().panels.editor.was_recovered());

    // Release the pre-recovery blocked write; sequence invalidation must keep
    // it from overwriting the recovered artifact.
    release_tx.send(()).unwrap();
    let stale_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run_steps(1);
        if !harness.state().panels.autosave.needs_repaint() {
            break;
        }
        assert!(
            Instant::now() < stale_deadline,
            "blocked stale autosave worker did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let artifact = match FilesystemRecoveryStore.scan(dir.path()) {
        RecoveryScan::Valid(data) => data,
        other => panic!("recovered artifact must remain valid, got {other:?}"),
    };
    assert_eq!(
        artifact.loaded.project.patterns, expected_project.patterns,
        "pre-recovery stale autosave write must not replace recovered artifact"
    );
}

#[test]
fn candidate_replaced_after_scan_is_refreshed_and_not_silently_applied() {
    let dir = tempfile::tempdir().unwrap();
    let (_seeded, _first_project, _first_revision, first_metadata) =
        seed_recovery_artifact(dir.path());

    let mut active = new_project_editor();
    add_note(&mut active, 0, 67);
    let active_project = active.project().unwrap().clone();
    let active_revision = active.revision();

    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut manager, &active);
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(first_metadata.clone())
    );

    // Replace the recovery artifact on disk after the candidate was scanned.
    let mut replacement = new_project_editor();
    add_note(&mut replacement, 0, 72);
    add_note(&mut replacement, 4, 76);
    let replacement_project = replacement.project().unwrap().clone();
    let snapshot = replacement.snapshot().unwrap();
    let replacement_metadata = RecoveryMetadata {
        format_version: 1,
        session_id: snapshot.session_id,
        revision: snapshot.revision,
        saved_revision: snapshot.saved_revision,
        source_path: snapshot.source_path.clone(),
    };
    let latest_seq = AtomicU64::new(0);
    let outcome = FilesystemRecoveryStore
        .write(
            dir.path(),
            &snapshot.project,
            &snapshot.assets,
            &replacement_metadata,
            &latest_seq,
            0,
        )
        .unwrap();
    assert!(matches!(outcome, RecoveryWriteOutcome::Written(_)));
    assert_ne!(replacement_metadata, first_metadata);

    let error = request_apply_and_wait(&mut manager, &mut active, true)
        .expect_err("stale candidate must not apply data different from the accepted scan");
    assert!(
        error.contains("changed") || error.contains("refreshed"),
        "unexpected stale candidate error: {error}"
    );
    assert_eq!(active.project().unwrap(), &active_project);
    assert_eq!(active.revision(), active_revision);
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(replacement_metadata.clone())
    );

    // Confirming the refreshed candidate restores exactly that new artifact.
    let outcome = request_apply_and_wait(&mut manager, &mut active, true).unwrap();
    assert_eq!(outcome.revision, snapshot.revision);
    assert_eq!(active.project().unwrap(), &replacement_project);
}

#[test]
fn new_or_open_then_autosave_invalidates_stale_recovery_candidate() {
    let dir = tempfile::tempdir().unwrap();
    let (_seeded, _project, _revision, old_metadata) = seed_recovery_artifact(dir.path());

    let mut active = new_project_editor();
    let mut manager = AutosaveManager::with_recovery_dir(dir.path());
    wait_idle(&mut manager, &active);
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(old_metadata.clone())
    );

    // Simulate New/Open project replacement while the old prompt is available.
    manager.on_project_replaced();
    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Available(old_metadata)
    );

    // Autosave from the replacement session changes the underlying artifact.
    add_note(&mut active, 0, 72);
    let active_revision = active.revision().unwrap();
    manager.observe_editor(&active);
    wait_until(&mut manager, &active, |manager| {
        !manager.needs_repaint()
            && manager.last_autosaved() == Some((active.session_id(), active_revision))
    });

    assert_eq!(
        manager.recovery_state(),
        &RecoveryState::Unavailable,
        "obsolete candidate must not remain displayed after the artifact changes"
    );
    assert!(
        manager.request_apply_recovery(&active, true).is_err(),
        "no stale candidate may be applied"
    );
    assert_eq!(active.revision(), Some(active_revision));

    // The artifact on disk is the current session's autosave, matching the new state.
    let current_metadata = match FilesystemRecoveryStore.scan(dir.path()) {
        RecoveryScan::Valid(data) => data.metadata,
        other => panic!("expected current valid recovery, got {other:?}"),
    };
    assert_eq!(current_metadata.revision, active_revision);
    assert_eq!(current_metadata.session_id, active.session_id());
}

#[test]
fn recovery_validation_failure_preserves_active_project_and_original_package() {
    let dir = tempfile::tempdir().unwrap();
    let original_path = dir.path().join("original.chipcomposer");
    let mut original = new_project_editor();
    add_note(&mut original, 0, 60);
    original.save_path(&original_path).unwrap();
    let original_bytes = std::fs::read(&original_path).unwrap();

    let recovery_dir = dir.path().join("recovery");
    let (_seeded, _recovered_project, _revision, _metadata) = seed_recovery_artifact(&recovery_dir);

    let mut active = EditorState::new();
    active.open_path(&original_path).unwrap();
    add_note(&mut active, 4, 64);
    let active_project = active.project().unwrap().clone();
    let active_revision = active.revision();
    let mut manager = AutosaveManager::with_recovery_dir(&recovery_dir);
    wait_idle(&mut manager, &active);
    assert!(matches!(
        manager.recovery_state(),
        RecoveryState::Available(_)
    ));

    // Corrupt the artifact after scan; applying must fail closed and preserve
    // both the active edit and the original package file.
    std::fs::write(recovery_dir.join(RECOVERY_FILE), b"corrupted recovery").unwrap();
    let error = request_apply_and_wait(&mut manager, &mut active, true)
        .expect_err("corrupted artifact must fail validation");
    assert!(
        error.contains("validation") || error.contains("invalid") || error.contains("malformed"),
        "unexpected validation error: {error}"
    );
    assert_eq!(active.project().unwrap(), &active_project);
    assert_eq!(active.revision(), active_revision);
    assert_eq!(std::fs::read(&original_path).unwrap(), original_bytes);
    assert!(matches!(
        manager.recovery_state(),
        RecoveryState::Invalid(_)
    ));
}
