mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppMode, AppState, render_app};
use chipcomposer_gui::editor::{EditorState, beta_driver_profile};
use chipcomposer_gui::tracker::{CellField, cell_widget_id, format_note_event};
use common::m4_fixtures::{StandardFixture, standard_fixture, stress_fixture_project};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    DriverProfile, EffectRegistry, FileProjectStore, LoadedProject, Project, validate_project,
    validate_static_hardware,
};
use nes_hardware::Channel;

/// NFR-UI-001 main-thread frame p95 gate at 60 Hz.
fn frame_p95_budget() -> Duration {
    Duration::from_millis(16) + Duration::from_micros(700)
}

/// NFR-UI-004 provisional warm-load target.
fn load_budget() -> Duration {
    Duration::from_millis(500)
}

/// NFR-UI-004 provisional save target.
fn save_budget() -> Duration {
    Duration::from_millis(250)
}

fn build_harness(state: AppState) -> Harness<'static, AppState> {
    build_harness_sized(state, egui::vec2(1280.0, 900.0))
}

fn build_harness_sized(state: AppState, size: egui::Vec2) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(size)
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

fn percentile(sorted: &[Duration], fraction: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = ((sorted.len() as f64 * fraction).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    sorted[index]
}

fn percentile_p95(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    percentile(&samples, 0.95)
}

fn duration_summary(label: &str, samples: &[Duration]) {
    if samples.is_empty() {
        println!("M4 10-run summary {label}: no samples");
        return;
    }
    let mut sorted = samples.to_vec();
    sorted.sort();
    let min = sorted[0];
    let median = sorted[sorted.len() / 2];
    let p95 = percentile(&sorted, 0.95);
    let max = *sorted.last().expect("non-empty sorted durations");
    println!(
        "M4 10-run summary {label}: min={min:?} median={median:?} p95={p95:?} max={max:?} (runs={})",
        sorted.len()
    );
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

fn count_tracker_cells(harness: &Harness<'_, AppState>) -> usize {
    harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .count()
}

fn assert_standard_fixture_structure(fixture: &StandardFixture) {
    let project = &fixture.project;
    assert_eq!(project.songs.len(), 5);
    assert_eq!(project.instruments.len(), 32);
    assert_eq!(project.samples.len(), 4);

    let mut dmc_total_bytes = 0_u32;
    for sample in &project.samples {
        let variant = sample
            .variants
            .first()
            .expect("standard fixture sample has a variant");
        let len = variant.converted.byte_len;
        assert_eq!(len, 2033);
        assert_eq!(
            (len - 1) % 16,
            0,
            "standard fixture DMC length must satisfy 16L+1"
        );
        let bytes = fixture
            .assets
            .get(&variant.converted.path)
            .expect("standard fixture converted asset is packaged");
        assert_eq!(bytes.len(), len as usize);
        dmc_total_bytes += len;
    }
    assert_eq!(dmc_total_bytes, 8_132);

    for song in &project.songs {
        let section = song
            .sections
            .first()
            .expect("standard fixture song has a section");
        assert_eq!(section.orders.len(), 32);
        for order in &section.orders {
            assert_eq!(order.row_count, 64);
            assert!(
                order.cells.iter().all(Option::is_some),
                "standard fixture assigns all five channels"
            );
        }
    }
    assert!(
        project
            .patterns
            .iter()
            .all(|pattern| pattern.row_count == 64)
    );
}

fn assert_stress_fixture_structure(project: &Project) {
    assert_eq!(project.songs.len(), 1);
    assert_eq!(project.songs[0].sections.len(), 1);
    assert_eq!(project.patterns.len(), 4_096);
    assert_eq!(project.instruments.len(), 32);
    assert_eq!(project.samples.len(), 1_024);

    let orders = &project.songs[0].sections[0].orders;
    assert_eq!(orders.len(), 65_536);
    for order in orders {
        assert_eq!(order.row_count, 1_024);
        assert!(
            order.cells.iter().all(Option::is_some),
            "stress fixture assigns all five channels"
        );
    }
    assert!(
        project
            .patterns
            .iter()
            .any(|pattern| pattern.row_count == 1_024)
    );
    let max_effect_column = project
        .patterns
        .iter()
        .flat_map(|pattern| pattern.rows.iter())
        .flat_map(|row| row.effects.iter())
        .map(|effect| effect.column)
        .max()
        .unwrap_or(0);
    assert_eq!(
        max_effect_column + 1,
        4,
        "stress fixture exercises four practical effect columns"
    );

    for sample in &project.samples {
        let variant = sample
            .variants
            .first()
            .expect("stress fixture sample has a variant");
        assert_eq!(variant.converted.byte_len, 4_081);
        assert_eq!(
            (variant.converted.byte_len - 1) % 16,
            0,
            "stress fixture DMC length must satisfy 16L+1"
        );
        assert!(!variant.placements.is_empty());
        for placement in &variant.placements {
            assert!((0xC000..=0xFFC0).contains(&placement.cpu_address));
            assert_eq!((placement.cpu_address - 0xC000) % 64, 0);
        }
    }
}

fn assert_no_validation_errors(label: &str, project: &Project, driver: &DriverProfile) {
    let reports = [
        ("domain/driver", validate_project(project, driver)),
        ("static hardware", validate_static_hardware(project)),
        (
            "effect registry",
            EffectRegistry::with_provisional_builtins().validate(project),
        ),
    ];
    for (stage, report) in reports {
        let errors = report.errors().collect::<Vec<_>>();
        assert!(
            errors.is_empty(),
            "{label} fixture reported {stage} validation errors: {errors:?}"
        );
    }
}

#[derive(Debug, Clone)]
struct StandardMeasurement {
    first_open: Duration,
    warm_open: Duration,
    save: Duration,
    p95_frame: Duration,
    rendered_cells: usize,
    total_cells: usize,
}

fn measure_standard_fixture(fixture: &StandardFixture) -> StandardMeasurement {
    let dir = tempfile::tempdir().unwrap();
    let package_path = dir.path().join("standard.chipcomposer");
    let mut store = FileProjectStore::new();
    for (path, bytes) in &fixture.assets {
        store.insert_asset(path.clone(), bytes.clone()).unwrap();
    }
    store.save_file(&fixture.project, &package_path).unwrap();

    // First open after the package was just written; the host page cache is
    // warm. The repeat open records the separate fresh-editor/warm path.
    let first_open_start = Instant::now();
    let mut first_editor = EditorState::new();
    first_editor.open_path(&package_path).unwrap();
    let first_open = first_open_start.elapsed();

    let warm_open_start = Instant::now();
    let mut editor = EditorState::new();
    editor.open_path(&package_path).unwrap();
    let warm_open = warm_open_start.elapsed();

    let save_path = dir.path().join("standard-saved.chipcomposer");
    let save_start = Instant::now();
    editor.save_path(&save_path).unwrap();
    let save = save_start.elapsed();

    let state = sync_panels(editor);
    let mut harness = build_harness(state);
    harness.run();
    harness.run_steps(2);

    let rendered_cells = count_tracker_cells(&harness);
    let total_cells = 64 * 5 * 4;
    assert!(rendered_cells > 0);
    assert!(
        rendered_cells < total_cells,
        "tracker rendered {rendered_cells} of {total_cells} cells"
    );

    let p95_frame = measure_frames(&mut harness, 30);
    StandardMeasurement {
        first_open,
        warm_open,
        save,
        p95_frame,
        rendered_cells,
        total_cells,
    }
}

#[derive(Debug, Clone)]
struct StressMeasurement {
    p95_frame: Duration,
    rendered_cells: usize,
    total_cells: usize,
    order_rows: usize,
    note_widgets: usize,
    assignment_controls: usize,
    a11y_nodes: usize,
    samples_nodes: usize,
    instrument_controls: usize,
}

fn measure_stress_fixture(project: Project) -> StressMeasurement {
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
    let rendered_cells = count_tracker_cells(&harness);
    let total_cells = 1024 * 5 * 4;
    assert!(rendered_cells > 0);
    assert!(
        rendered_cells < total_cells / 8,
        "stress tracker rendered {rendered_cells} of {total_cells} cells"
    );

    let order_rows = harness
        .query_all_by(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Order ") && label.contains(" | "))
        })
        .count();
    assert!(
        order_rows > 0 && order_rows < 200,
        "arrangement rendered {order_rows} order rows of 65536"
    );

    let note_widgets = harness
        .query_all_by(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Piano roll note "))
        })
        .count();
    assert!(
        note_widgets > 0 && note_widgets < 200,
        "piano roll rendered {note_widgets} note widgets for dense 1024-row pattern"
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
    let a11y_nodes = harness.query_all_by(|_| true).count();
    assert!(
        a11y_nodes < 1500,
        "stress fixture created {a11y_nodes} accessibility nodes"
    );

    let p95_frame = measure_frames(&mut harness, 20);

    // Samples mode also stays virtualized for the maximum 1,024 DMC records.
    harness.state_mut().mode = AppMode::Samples;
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

    harness.state_mut().mode = AppMode::Instruments;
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

    StressMeasurement {
        p95_frame,
        rendered_cells,
        total_cells,
        order_rows,
        note_widgets,
        assignment_controls,
        a11y_nodes,
        samples_nodes,
        instrument_controls,
    }
}

#[test]
fn standard_fixture_load_save_virtualization_and_responsiveness_targets() {
    let fixture = standard_fixture();
    assert_standard_fixture_structure(&fixture);
    let measurement = measure_standard_fixture(&fixture);
    println!(
        "M4 standard fixture: load_first={:?} load_warm={:?} save={:?} p95_frame={:?} tracker_cells={}/{}",
        measurement.first_open,
        measurement.warm_open,
        measurement.save,
        measurement.p95_frame,
        measurement.rendered_cells,
        measurement.total_cells
    );
    if !cfg!(debug_assertions) {
        assert!(
            measurement.p95_frame <= frame_p95_budget(),
            "standard fixture p95 frame time {:?} exceeds 16.7 ms NFR-UI-001 gate",
            measurement.p95_frame
        );
        assert!(
            measurement.first_open <= load_budget() && measurement.warm_open <= load_budget(),
            "standard fixture load {:?}/{:?} exceeds provisional 500 ms target",
            measurement.first_open,
            measurement.warm_open
        );
        assert!(
            measurement.save <= save_budget(),
            "standard fixture save {:?} exceeds provisional 250 ms target",
            measurement.save
        );
    }
}

#[test]
fn stress_fixture_virtualization_and_responsiveness_targets() {
    let project = stress_fixture_project();
    assert_stress_fixture_structure(&project);
    let measurement = measure_stress_fixture(project);
    println!(
        "M4 stress fixture: p95_frame={:?} tracker_cells={}/{} order_rows={}/65536 note_widgets={} assignment_controls={} a11y_nodes={} samples_nodes={} instrument_controls={}",
        measurement.p95_frame,
        measurement.rendered_cells,
        measurement.total_cells,
        measurement.order_rows,
        measurement.note_widgets,
        measurement.assignment_controls,
        measurement.a11y_nodes,
        measurement.samples_nodes,
        measurement.instrument_controls
    );
    if !cfg!(debug_assertions) {
        assert!(
            measurement.p95_frame <= frame_p95_budget(),
            "stress fixture p95 frame time {:?} exceeds 16.7 ms NFR-UI-001 gate",
            measurement.p95_frame
        );
    }
}

#[test]
fn fixture_definitions_match_docs_04_contract_and_domain_validation() {
    // Standard fixture: docs/04 §1 structural fields (audio-only 10-minute
    // workload is an NFR-AUD-006 audio requirement, not a GUI fixture field).
    let fixture = standard_fixture();
    assert_standard_fixture_structure(&fixture);

    // Stress fixture: maximum domain orders/patterns/rows/effect columns and
    // maximum sample-record count/length. Its DMC placements/hashes are
    // explicitly synthetic/structural (see m4_fixtures.rs).
    let stress = stress_fixture_project();
    assert_stress_fixture_structure(&stress);

    let driver = beta_driver_profile();
    assert_no_validation_errors("standard", &fixture.project, &driver);
    assert_no_validation_errors("stress", &stress, &driver);
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn press_release(key: Key) -> Vec<Event> {
    vec![key_event(key, true), key_event(key, false)]
}

fn timed_frame(harness: &mut Harness<'_, AppState>, events: Vec<Event>, times: &mut Vec<Duration>) {
    harness.input_mut().events.extend(events);
    let start = Instant::now();
    harness.run_steps(1);
    times.push(start.elapsed());
}

#[test]
fn standard_fixture_keyboard_and_pointer_edits_update_visible_state_next_frame() {
    let fixture = standard_fixture();
    let dir = tempfile::tempdir().unwrap();
    let package_path = dir.path().join("standard-edit.chipcomposer");
    let mut store = FileProjectStore::new();
    for (path, bytes) in &fixture.assets {
        store.insert_asset(path.clone(), bytes.clone()).unwrap();
    }
    store.save_file(&fixture.project, &package_path).unwrap();
    let mut editor = EditorState::new();
    editor.open_path(&package_path).unwrap();

    let mut state = sync_panels(editor);
    state.panels.tracker.focus_requested = true;
    // Taller harness so the default dock's bottom Tracker panel cells are
    // within the physical pointer hit-test area for the pointer-edit check.
    let mut harness = build_harness_sized(state, egui::vec2(1280.0, 2000.0));
    harness.run();
    harness.run_steps(2);

    let mut frame_times = Vec::new();

    // Navigate from row 0 to the empty row 1 and settle keyboard focus.
    timed_frame(
        &mut harness,
        press_release(Key::ArrowDown),
        &mut frame_times,
    );
    timed_frame(&mut harness, Vec::new(), &mut frame_times);
    assert_eq!(harness.state().panels.tracker.selection.row, 1);
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(cell_widget_id(1, Channel::Pulse1, CellField::Note))
    );

    // Keyboard edits: start entry, type a note, commit. The commit frame must
    // render the updated cell/selection without waiting for a later frame.
    let tokens = ["C-4", "D-4", "E-4", "F-4", "G-4", "A-4", "B-4", "C-5"];
    for (offset, token) in tokens.iter().enumerate() {
        let row = 1 + offset as u32;
        timed_frame(&mut harness, press_release(Key::Enter), &mut frame_times);
        assert!(harness.state().panels.tracker.entry.is_some());
        timed_frame(
            &mut harness,
            vec![Event::Text((*token).to_owned())],
            &mut frame_times,
        );
        assert_eq!(
            harness.state().panels.tracker.entry.as_deref(),
            Some(*token)
        );
        timed_frame(&mut harness, press_release(Key::Enter), &mut frame_times);
        assert_eq!(harness.state().panels.tracker.selection.row, row + 1);
        {
            let project = harness.state().panels.editor.project().unwrap();
            let stored = common::pattern_row(project, 10, row)
                .expect("committed row is stored in canonical pattern");
            assert_eq!(
                format_note_event(stored.note.as_ref().unwrap()),
                *token,
                "committed note token should be stored canonically"
            );
        }
        let summary_label = format!("Selected cell: Pulse 1 row {:04} Note", row + 1);
        assert!(
            harness
                .query_all_by_label_contains(&summary_label)
                .next()
                .is_some(),
            "commit should render updated selected-cell state in the same/next frame: {summary_label}"
        );
    }

    // Return to row 0 and clear its existing base note with a non-advancing
    // keyboard edit, verifying the edited visible cell content updates in the
    // same/next rendered frame.
    timed_frame(&mut harness, press_release(Key::Home), &mut frame_times);
    timed_frame(&mut harness, press_release(Key::Delete), &mut frame_times);
    assert_eq!(harness.state().panels.tracker.selection.row, 0);
    assert!(
        harness
            .query_all_by_label_contains("Tracker cell Pulse 1 row 0000 Note: ---")
            .next()
            .is_some(),
        "keyboard clear should render updated visible cell content"
    );

    // A known visible Pulse 2 cell is clickable; apply a pointer click that
    // changes selection and verify the next rendered frame displays it.
    let pointer_label = "Tracker cell Pulse 2 row 0002 Note: ---";
    let pointer_center = harness.get_by_label(pointer_label).rect().center();
    timed_frame(
        &mut harness,
        vec![Event::PointerMoved(pointer_center)],
        &mut frame_times,
    );
    timed_frame(
        &mut harness,
        vec![Event::PointerButton {
            pos: pointer_center,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        &mut frame_times,
    );
    timed_frame(
        &mut harness,
        vec![Event::PointerButton {
            pos: pointer_center,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut frame_times,
    );
    assert_eq!(
        harness.state().panels.tracker.selection.channel,
        Channel::Pulse2
    );
    assert_eq!(harness.state().panels.tracker.selection.row, 2);
    assert_eq!(
        harness.state().panels.tracker.selection.field,
        CellField::Note
    );
    timed_frame(&mut harness, Vec::new(), &mut frame_times);
    assert!(
        harness
            .query_all_by_label_contains("Selected cell: Pulse 2 row 0002 Note = ---")
            .next()
            .is_some(),
        "pointer selection should be visible in the next rendered frame"
    );

    let p95 = percentile_p95(frame_times.clone());
    println!(
        "M4 standard edit responsiveness: frames={} p95_frame={p95:?}",
        frame_times.len()
    );
    if !cfg!(debug_assertions) {
        assert!(
            p95 <= frame_p95_budget(),
            "standard edit frame p95 {p95:?} exceeds 16.7 ms NFR-UI-001 gate"
        );
    }
}

#[test]
fn standard_and_stress_fixture_ten_run_release_benchmark() {
    // Timing assertions and a 10-run percentiles protocol require optimized
    // builds (docs/04 §1); debug workspace runs stay fast and informational.
    if cfg!(debug_assertions) {
        return;
    }

    let mut standard_runs = Vec::with_capacity(10);
    let mut stress_runs = Vec::with_capacity(10);
    for run in 0..10 {
        let fixture = standard_fixture();
        let standard = measure_standard_fixture(&fixture);
        println!(
            "M4 10-run standard[{run}]: load_first={:?} load_warm={:?} save={:?} p95_frame={:?} tracker_cells={}/{}",
            standard.first_open,
            standard.warm_open,
            standard.save,
            standard.p95_frame,
            standard.rendered_cells,
            standard.total_cells
        );
        standard_runs.push(standard);

        let stress = measure_stress_fixture(stress_fixture_project());
        println!(
            "M4 10-run stress[{run}]: p95_frame={:?} tracker_cells={}/{} order_rows={} note_widgets={} assignment_controls={} a11y_nodes={} samples_nodes={} instrument_controls={}",
            stress.p95_frame,
            stress.rendered_cells,
            stress.total_cells,
            stress.order_rows,
            stress.note_widgets,
            stress.assignment_controls,
            stress.a11y_nodes,
            stress.samples_nodes,
            stress.instrument_controls
        );
        stress_runs.push(stress);
    }

    let standard_p95: Vec<_> = standard_runs
        .iter()
        .map(|measurement| measurement.p95_frame)
        .collect();
    let standard_load_first: Vec<_> = standard_runs
        .iter()
        .map(|measurement| measurement.first_open)
        .collect();
    let standard_load_warm: Vec<_> = standard_runs
        .iter()
        .map(|measurement| measurement.warm_open)
        .collect();
    let standard_save: Vec<_> = standard_runs
        .iter()
        .map(|measurement| measurement.save)
        .collect();
    let stress_p95: Vec<_> = stress_runs
        .iter()
        .map(|measurement| measurement.p95_frame)
        .collect();
    duration_summary("standard p95_frame", &standard_p95);
    duration_summary("standard load_first", &standard_load_first);
    duration_summary("standard load_warm", &standard_load_warm);
    duration_summary("standard save", &standard_save);
    duration_summary("stress p95_frame", &stress_p95);

    for measurement in &standard_runs {
        assert!(
            measurement.p95_frame <= frame_p95_budget(),
            "standard fixture p95 frame time {:?} exceeds 16.7 ms NFR-UI-001 gate",
            measurement.p95_frame
        );
        assert!(
            measurement.first_open <= load_budget() && measurement.warm_open <= load_budget(),
            "standard fixture load {:?}/{:?} exceeds provisional 500 ms target",
            measurement.first_open,
            measurement.warm_open
        );
        assert!(
            measurement.save <= save_budget(),
            "standard fixture save {:?} exceeds provisional 250 ms target",
            measurement.save
        );
    }
    for measurement in &stress_runs {
        assert!(
            measurement.p95_frame <= frame_p95_budget(),
            "stress fixture p95 frame time {:?} exceeds 16.7 ms NFR-UI-001 gate",
            measurement.p95_frame
        );
    }

    let first_standard = &standard_runs[0];
    assert!(standard_runs.iter().all(|measurement| {
        measurement.rendered_cells == first_standard.rendered_cells
            && measurement.total_cells == first_standard.total_cells
    }));
    let first_stress = &stress_runs[0];
    assert!(stress_runs.iter().all(|measurement| {
        measurement.rendered_cells == first_stress.rendered_cells
            && measurement.total_cells == first_stress.total_cells
            && measurement.order_rows == first_stress.order_rows
            && measurement.note_widgets == first_stress.note_widgets
            && measurement.assignment_controls == first_stress.assignment_controls
            && measurement.a11y_nodes == first_stress.a11y_nodes
            && measurement.samples_nodes == first_stress.samples_nodes
            && measurement.instrument_controls == first_stress.instrument_controls
    }));
}
