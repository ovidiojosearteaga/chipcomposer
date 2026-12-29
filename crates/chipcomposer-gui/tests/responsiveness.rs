mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::editor::EditorState;
use common::m4_fixtures::{standard_fixture, stress_fixture_project};
use eframe::egui::{self, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{FileProjectStore, LoadedProject};

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn sync_panels(editor: EditorState) -> AppState {
    let mut state = AppState::new();
    state.panels.editor = editor;
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
        state
            .panels
            .piano_roll
            .sync_to_project(&state.panels.tracker, project);
    }
    state.panels.tracker.focus_requested = false;
    state
}

fn percentile_p95(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    let index = ((samples.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(samples.len().saturating_sub(1));
    samples[index]
}

fn measure_frames(harness: &mut Harness<'_, AppState>, frames: usize) -> Duration {
    // Warm up one frame before measuring steady-state frame work.
    harness.run_steps(1);
    let mut times = Vec::with_capacity(frames);
    for _ in 0..frames {
        let start = Instant::now();
        harness.run_steps(1);
        times.push(start.elapsed());
    }
    percentile_p95(times)
}

#[test]
fn standard_fixture_load_save_virtualization_and_responsiveness_targets() {
    let fixture = standard_fixture();
    assert_eq!(fixture.project.songs.len(), 5);
    assert_eq!(fixture.project.instruments.len(), 32);
    assert_eq!(fixture.project.samples.len(), 4);
    assert!(fixture.project.samples.iter().all(|sample| {
        sample
            .variants
            .first()
            .is_some_and(|variant| variant.converted.byte_len == 2033)
    }));
    assert!(fixture.project.songs.iter().all(|song| {
        song.sections.first().is_some_and(|section| {
            section.orders.len() == 32 && section.orders.iter().all(|order| order.row_count == 64)
        })
    }));

    let dir = tempfile::tempdir().unwrap();
    let package_path = dir.path().join("standard.chipcomposer");
    let mut store = FileProjectStore::new();
    for (path, bytes) in &fixture.assets {
        store.insert_asset(path.clone(), bytes.clone()).unwrap();
    }
    store.save_file(&fixture.project, &package_path).unwrap();

    let load_start = Instant::now();
    let mut editor = EditorState::new();
    editor.open_path(&package_path).unwrap();
    let load_elapsed = load_start.elapsed();
    let save_path = dir.path().join("standard-saved.chipcomposer");
    let save_start = Instant::now();
    editor.save_path(&save_path).unwrap();
    let save_elapsed = save_start.elapsed();

    let state = sync_panels(editor);
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);

    // Tracker virtualization: rendered cells remain bounded for 32 orders /
    // selected 64-row occurrence while project has many orders.
    let rendered_cells = harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .count();
    let total_cells = 64 * 5 * 4;
    assert!(rendered_cells > 0);
    assert!(
        rendered_cells < total_cells,
        "tracker rendered {rendered_cells} of {total_cells} cells"
    );

    let p95 = measure_frames(&mut harness, 30);
    println!(
        "M4 standard fixture: load={load_elapsed:?} save={save_elapsed:?} p95_frame={p95:?} tracker_cells={rendered_cells}/{total_cells}"
    );
    if !cfg!(debug_assertions) {
        assert!(
            p95 <= Duration::from_millis(16) + Duration::from_micros(700),
            "standard fixture p95 frame time {p95:?} exceeds 16.7 ms NFR-UI-001 gate"
        );
        assert!(
            load_elapsed <= Duration::from_millis(500),
            "standard fixture load {load_elapsed:?} exceeds provisional 500 ms target"
        );
        assert!(
            save_elapsed <= Duration::from_millis(250),
            "standard fixture save {save_elapsed:?} exceeds provisional 250 ms target"
        );
    }
}

#[test]
fn stress_fixture_virtualization_and_responsiveness_targets() {
    let project = stress_fixture_project();
    assert_eq!(project.patterns.len(), 4096);
    assert_eq!(project.samples.len(), 1024);
    assert_eq!(project.songs[0].sections[0].orders.len(), 65_536);

    let mut editor = EditorState::new();
    editor
        .apply_loaded_candidate(
            FileProjectStore::new(),
            LoadedProject {
                project,
                migration: None,
                warnings: Vec::new(),
            },
            PathBuf::from("stress-fixture"),
        )
        .unwrap();
    let state = sync_panels(editor);
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);

    // Virtualized counters: only visible rows/cells/notes create widgets.
    let rendered_cells = harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .count();
    let total_cells = 1024 * 5 * 4;
    assert!(rendered_cells > 0);
    assert!(
        rendered_cells < total_cells / 8,
        "stress tracker rendered {rendered_cells} of {total_cells} cells"
    );

    let order_row_nodes = harness
        .query_all_by(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Order ") && label.contains(" | "))
        })
        .count();
    assert!(
        order_row_nodes > 0 && order_row_nodes < 200,
        "arrangement rendered {order_row_nodes} order rows of 65536"
    );

    let note_nodes = harness
        .query_all_by(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Piano roll note "))
        })
        .count();
    assert!(
        note_nodes > 0 && note_nodes < 200,
        "piano roll rendered {note_nodes} note widgets for dense 1024-row pattern"
    );
    // Arrangement's pattern-assignment picker must stay bounded for 4,092
    // compatible Pulse-1 patterns (and the pattern browser labels include '[').
    let assignment_controls = harness
        .query_all_by(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.starts_with('#') && !label.contains('['))
        })
        .count();
    assert!(
        assignment_controls > 0 && assignment_controls < 32,
        "arrangement rendered {assignment_controls} pattern-assignment controls for 4,092 compatible patterns"
    );
    let total_accessibility_nodes = harness.query_all_by(|_| true).count();
    assert!(
        total_accessibility_nodes < 1500,
        "stress fixture created {total_accessibility_nodes} accessibility nodes"
    );

    let p95 = measure_frames(&mut harness, 20);
    println!(
        "M4 stress fixture: p95_frame={p95:?} tracker_cells={rendered_cells}/{total_cells} order_rows={order_row_nodes}/65536 note_widgets={note_nodes} assignment_controls={assignment_controls} a11y_nodes={total_accessibility_nodes}"
    );
    if !cfg!(debug_assertions) {
        assert!(
            p95 <= Duration::from_millis(16) + Duration::from_micros(700),
            "stress fixture p95 frame time {p95:?} exceeds 16.7 ms NFR-UI-001 gate"
        );
    }

    // Samples mode also stays virtualized for the maximum 1,024 DMC records.
    harness.state_mut().mode = chipcomposer_gui::app::AppMode::Samples;
    harness.run_steps(3);
    assert!(
        harness
            .query_all_by_label_contains("DMC sample library")
            .next()
            .is_some()
    );
    let samples_nodes = harness.query_all_by(|_| true).count();
    assert!(
        samples_nodes > 0 && samples_nodes < 400,
        "samples mode created {samples_nodes} accessibility nodes for 1,024 samples"
    );
    harness.state_mut().mode = chipcomposer_gui::app::AppMode::Instruments;
    harness.run_steps(3);
    let instrument_controls = harness
        .query_all_by(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.starts_with('#') && label.contains('['))
        })
        .count();
    assert!(
        instrument_controls > 0 && instrument_controls <= 32,
        "instruments mode rendered {instrument_controls} instrument controls for the 32-instrument fixture"
    );
}
