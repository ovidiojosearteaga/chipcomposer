mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::tracker::{CellField, TrackerSelection, cell_widget_id};
use chipcomposer_gui::workspace::{PanelTab, WorkspaceLayout};
use common::fixture::{
    FixtureAssetSet, SOURCE_PATH, fixture_project, fixture_project_with_assets,
    large_fixture_project,
};
use common::{asset_hashes, write_package};
use eframe::egui::{self, Color32, Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use nes_domain::{
    DomainCommand, InstrumentChange, InstrumentId, InstrumentParameters, PatternId, RowIndex,
    SectionId, SongId,
};
use nes_hardware::Channel;

fn opened_state(path: &Path) -> AppState {
    let mut state = AppState::new();
    state.panels.editor.open_path(path).unwrap();
    if let Some(project) = state.panels.editor.project() {
        state.panels.tracker.sync_to_project(project);
    }
    state.panels.tracker.focus_requested = true;
    state
}

fn build_harness(state: AppState, width: f32, height: f32) -> Harness<'static, AppState> {
    // egui_dock 0.23 splitter widgets are exposed as Role::Splitter without
    // an accessible name. Our own controls/cells are checked explicitly in the
    // tests and in the dedicated tracker-panel accessibility test below.
    Harness::builder()
        .with_size(egui::vec2(width, height))
        .with_max_steps(20)
        .with_accessibility_check(false)
        .build_ui_state(render_app, state)
}

fn wait_until(harness: &mut Harness<'_, AppState>, mut condition: impl FnMut(&AppState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run();
        if condition(harness.state()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for UI condition; status: {}",
            harness.state().panels.editor.status().text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

#[test]
fn tracker_panel_controls_and_cells_have_accessible_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accessible-tracker.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let panels = opened_state(&path).panels;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 600.0))
        .with_accessibility_check(true)
        .build_ui_state(
            |ui, panels| {
                let chipcomposer_gui::PanelsState {
                    editor,
                    tracker,
                    settings,
                    ..
                } = panels;
                chipcomposer_gui::tracker::show_tracker(
                    ui,
                    editor,
                    tracker,
                    settings.high_contrast,
                );
            },
            panels,
        );
    harness.run();
    let unnamed = harness.unnamed_widgets();
    assert!(unnamed.is_empty(), "unnamed tracker widgets: {unnamed:?}");
    assert!(
        harness
            .query_all_by_label_contains("Tracker cell Pulse 1 row 0000 Note")
            .next()
            .is_some()
    );
}

#[test]
fn accessible_tracker_diagnostics_and_keyboard_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ui.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let state = opened_state(&path);
    let mut harness = build_harness(state, 1280.0, 820.0);
    harness.run();
    harness.run_steps(2);

    // All own interactive widgets are named; only egui_dock's unnamed splitters
    // are exempted and separately reported as a framework limitation.
    let unnamed_non_dock: Vec<String> = harness
        .unnamed_widgets()
        .into_iter()
        .filter(|entry| !entry.starts_with("Splitter"))
        .collect();
    assert!(
        unnamed_non_dock.is_empty(),
        "unnamed non-dock widgets: {unnamed_non_dock:?}"
    );

    // Non-color channel headers and cell/diagnostic semantics are exposed.
    assert!(
        harness
            .query_all_by_label_contains("P1 Pulse 1")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("P2 Pulse 2")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("TRI Triangle")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("NOI Noise")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("DMC DMC")
            .next()
            .is_some()
    );
    assert!(harness.query_all_by_role(Role::Status).next().is_some());

    let selected_cells = harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node.is_selected() == Some(true)
                && node
                    .label()
                    .is_some_and(|label| label.contains("row 0000 Note: C-4"))
        })
        .count();
    assert_eq!(selected_cells, 1);

    let cell_id = cell_widget_id(0, Channel::Pulse1, CellField::Note);
    assert_eq!(harness.ctx.memory(|memory| memory.focused()), Some(cell_id));

    // Keyboard-only edit: move, type token, commit.
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.row, 1);

    harness.event(Event::Text("C-4".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let project = harness.state().panels.editor.project().unwrap();
    assert_eq!(
        common::pattern_row(project, 10, 1)
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .value,
        nes_domain::NoteValue::Chromatic {
            midi: nes_domain::MidiNote(60)
        }
    );
    assert_eq!(harness.state().panels.tracker.selection.row, 2);

    // Logical undo/redo shortcuts.
    harness.key_combination_modifiers(command_modifiers(false), &[Key::Z]);
    harness.run();
    assert!(common::pattern_row(harness.state().panels.editor.project().unwrap(), 10, 1).is_none());
    harness.key_combination_modifiers(command_modifiers(true), &[Key::Z]);
    harness.run();
    assert!(common::pattern_row(harness.state().panels.editor.project().unwrap(), 10, 1).is_some());

    // Command-result diagnostics are textual and navigable.
    harness
        .state_mut()
        .panels
        .editor
        .apply(DomainCommand::SetInstrument {
            pattern: PatternId(10),
            row: RowIndex(2),
            instrument: Some(InstrumentId(999)),
        })
        .unwrap_err();
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("DOMAIN-PATTERN-INSTRUMENT-MISSING")
            .next()
            .is_some()
    );
    harness.get_by_label("Go to #10 row 0002").click();
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.row, 2);
    assert_eq!(
        harness.state().panels.tracker.selection.field,
        CellField::Instrument
    );
}

#[test]
fn focus_routing_between_text_field_and_tracker_is_unambiguous() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("focus.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let state = opened_state(&path);
    let mut harness = build_harness(state, 1280.0, 820.0);
    harness.run();
    harness.run_steps(2);

    harness
        .get_by_role_and_label(Role::TextInput, "Project package path")
        .click();
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.row, 0);

    harness.get_by_label("Focus tracker").click();
    harness.run();
    harness.run_steps(2);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().panels.tracker.selection.row, 1);
}

#[test]
fn tracker_virtualizes_large_fixture_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.chipcomposer");
    write_package(
        &path,
        &large_fixture_project(1024),
        &FixtureAssetSet::default_fixture(),
    );
    let state = opened_state(&path);
    let mut harness = build_harness(state, 900.0, 640.0);
    harness.run();
    harness.run_steps(2);

    let rendered_cells = harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .count();
    let total_cells = 1024 * 5 * 4;
    assert!(rendered_cells > 0, "no tracker cells rendered");
    assert!(
        rendered_cells < total_cells / 4,
        "expected virtualization, rendered {rendered_cells} of {total_cells} cells"
    );
    assert!(
        harness
            .query_all_by_label_contains("row 0900")
            .next()
            .is_none()
    );

    // Selecting a far row scrolls and renders that window instead.
    {
        let tracker = &mut harness.state_mut().panels.tracker;
        tracker.selection.row = 900;
        tracker.pending_scroll_to_row = Some(900);
        tracker.focus_requested = true;
    }
    harness.run_steps(3);
    assert!(
        harness
            .query_all_by_label_contains("row 0900")
            .next()
            .is_some()
    );
    let rendered_after = harness
        .query_all_by(|node| {
            node.role() == Role::Cell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Tracker cell "))
        })
        .count();
    assert!(
        rendered_after > 0 && rendered_after < total_cells / 4,
        "scroll rendered {rendered_after} of {total_cells} cells"
    );
}

#[test]
fn high_contrast_and_large_text_settings_apply() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let state = opened_state(&path);
    let mut harness = build_harness(state, 1280.0, 820.0);
    harness.run();

    assert!((harness.ctx.zoom_factor() - 1.0).abs() < f32::EPSILON);
    harness.get_by_label("Large text").click();
    harness.run();
    assert!(harness.state().panels.settings.large_text);
    assert!((harness.ctx.zoom_factor() - 1.25).abs() < f32::EPSILON);

    harness.get_by_label("High contrast").click();
    harness.run();
    assert!(harness.state().panels.settings.high_contrast);
    assert_eq!(
        harness.ctx.global_style().visuals.override_text_color,
        Some(Color32::WHITE)
    );
    assert_eq!(
        harness.ctx.global_style().visuals.panel_fill,
        Color32::BLACK
    );
    // Channel identification remains textual under high contrast.
    assert!(
        harness
            .query_all_by_label_contains("P1 Pulse 1")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label_contains("NOI Noise")
            .next()
            .is_some()
    );
}

#[test]
fn ui_failure_injection_preserves_active_state_and_assets() {
    let dir = tempfile::tempdir().unwrap();
    let old_path = dir.path().join("old.chipcomposer");
    write_package(
        &old_path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut state = opened_state(&old_path);
    // Establish history and an edited active project.
    state
        .panels
        .editor
        .apply(DomainCommand::SetNote {
            pattern: PatternId(10),
            row: RowIndex(1),
            note: Some(nes_domain::NoteEvent {
                value: nes_domain::NoteValue::Chromatic {
                    midi: nes_domain::MidiNote(62),
                },
                articulation: nes_domain::Articulation::Normal,
            }),
        })
        .unwrap();
    state.panels.tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(SectionId(3)),
        order: Some(0),
        row: 1,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    state.panels.tracker.focus_requested = true;

    let alternate = FixtureAssetSet::alternate();
    let candidate_path = dir.path().join("candidate-fail.chipcomposer");
    let candidate_project = fixture_project_with_assets(&alternate, 16, true);
    write_package(&candidate_path, &candidate_project, &alternate);
    state.panels.controls.open_path = candidate_path.to_string_lossy().into_owned();

    let failing_save = dir.path().join("missing-save-dir").join("out.chipcomposer");
    state.panels.controls.save_path = failing_save.to_string_lossy().into_owned();

    let before_project = state.panels.editor.project().unwrap().clone();
    let before_revision = state.panels.editor.revision();
    let before_saved_revision = state.panels.editor.saved_revision();
    let before_diagnostics = state.panels.editor.diagnostics().to_vec();
    let before_assets = state.panels.editor.active_asset_snapshot();
    let before_hashes = asset_hashes(&state.panels.editor);
    assert!(state.panels.editor.can_undo());
    assert!(!state.panels.editor.can_redo());

    let mut harness = build_harness(state, 1280.0, 820.0);
    harness.run();

    // Failed candidate package open through the UI requires explicit dirty
    // confirmation and completes on a background job.
    harness.get_by_label("Open").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Discard and open project")
        .click();
    wait_until(&mut harness, |state| {
        !state.panels.jobs.is_busy() && state.panels.editor.status().text.contains("EFFECT-OPERAND")
    });
    {
        let editor = &harness.state().panels.editor;
        assert_eq!(editor.project().unwrap(), &before_project);
        assert_eq!(editor.revision(), before_revision);
        assert_eq!(editor.saved_revision(), before_saved_revision);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());
        assert_eq!(editor.active_asset_snapshot(), before_assets);
        assert_eq!(asset_hashes(editor), before_hashes);
        assert_eq!(
            editor.store_asset(SOURCE_PATH),
            Some(FixtureAssetSet::default_fixture().source.as_slice())
        );
        assert_eq!(editor.diagnostics(), before_diagnostics.as_slice());
        assert!(editor.status().text.contains("EFFECT-OPERAND"));
    }

    // Failed save through the UI.
    harness.get_by_label("Save").click();
    wait_until(&mut harness, |state| {
        !state.panels.jobs.is_busy() && state.panels.editor.status().text.contains("Save failed")
    });
    {
        let editor = &harness.state().panels.editor;
        assert_eq!(editor.project().unwrap(), &before_project);
        assert_eq!(editor.revision(), before_revision);
        assert_eq!(editor.saved_revision(), before_saved_revision);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());
        assert_eq!(editor.active_asset_snapshot(), before_assets);
        assert!(!failing_save.exists());
    }

    // Old project still saves and reloads correctly through a fresh store.
    let recovery_path = dir.path().join("recovered.chipcomposer");
    harness.state_mut().panels.controls.save_path = recovery_path.to_string_lossy().into_owned();
    harness.run();
    harness.get_by_label("Save").click();
    wait_until(&mut harness, |state| {
        !state.panels.jobs.is_busy() && state.panels.editor.status().text.contains("Saved")
    });
    assert!(recovery_path.is_file());
    let mut fresh_store = nes_domain::FileProjectStore::new();
    let loaded = fresh_store.load_file(&recovery_path).unwrap();
    assert_eq!(loaded.project, before_project);
    let expected_bytes = FixtureAssetSet::default_fixture();
    assert_eq!(
        fresh_store.asset(SOURCE_PATH).unwrap(),
        expected_bytes.source.as_slice()
    );
}

#[test]
fn ui_arrangement_inspector_commands_and_layout_controls() {
    let dir = tempfile::tempdir().unwrap();
    let project_path = dir.path().join("actions.chipcomposer");
    write_package(
        &project_path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut state = opened_state(&project_path);
    state.panels.tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(SectionId(3)),
        order: Some(1),
        row: 0,
        channel: Channel::Pulse2,
        field: CellField::Note,
    };
    state.panels.tracker.focus_requested = false;
    let mut harness = build_harness(state, 1280.0, 900.0);
    harness.run();
    harness.run_steps(2);

    // Assign pattern to the selected empty order cell, then clear it.
    harness.get_by_label("#11 Pulse 2 A").click();
    harness.run();
    assert_eq!(
        harness.state().panels.editor.project().unwrap().songs[0].sections[0].orders[1].cells[1],
        Some(PatternId(11))
    );
    harness.get_by_label("Clear cell").click();
    harness.run();
    assert_eq!(
        harness.state().panels.editor.project().unwrap().songs[0].sections[0].orders[1].cells[1],
        None
    );

    // Create pattern through the form.
    harness.state_mut().panels.controls.create_pattern_name = "New Noise".to_owned();
    harness.state_mut().panels.controls.create_pattern_rows = "32".to_owned();
    harness.state_mut().panels.controls.create_pattern_channel = Channel::Noise;
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Create pattern")
        .click();
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| {
                pattern.name == "New Noise"
                    && pattern.channel == Channel::Noise
                    && pattern.row_count == 32
            })
    );

    // Select order 0 Pulse 1 and exercise resize, rename, and duplicate.
    harness.state_mut().panels.tracker.selection = TrackerSelection {
        song: Some(SongId(2)),
        section: Some(SectionId(3)),
        order: Some(0),
        row: 0,
        channel: Channel::Pulse1,
        field: CellField::Note,
    };
    harness.state_mut().panels.controls.resize_pattern_rows = "8".to_owned();
    harness.state_mut().panels.controls.rename_pattern = "Lead".to_owned();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Resize pattern")
        .click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .find(|pattern| pattern.id == PatternId(10))
            .unwrap()
            .row_count,
        8
    );
    harness
        .get_by_role_and_label(Role::Button, "Rename pattern")
        .click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .find(|pattern| pattern.id == PatternId(10))
            .unwrap()
            .name,
        "Lead"
    );
    let pattern_count = harness
        .state()
        .panels
        .editor
        .project()
        .unwrap()
        .patterns
        .len();
    harness
        .get_by_role_and_label(Role::Button, "Duplicate pattern")
        .click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .len(),
        pattern_count + 1
    );
    assert!(
        harness
            .state()
            .panels
            .editor
            .project()
            .unwrap()
            .patterns
            .iter()
            .any(|pattern| pattern.name == "Lead copy")
    );

    // Inspector sets the selected row's instrument.
    harness.get_by_label("#044 Pulse Sequence [Pulse]").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Set selected row instrument")
        .click();
    harness.run();
    assert_eq!(
        common::pattern_row(harness.state().panels.editor.project().unwrap(), 10, 0)
            .unwrap()
            .instrument,
        Some(InstrumentId(44))
    );

    // Instrument-location diagnostic navigation selects the instrument.
    let parameters = harness
        .state()
        .panels
        .editor
        .project()
        .unwrap()
        .instruments
        .iter()
        .find(|instrument| instrument.id == InstrumentId(40))
        .unwrap()
        .parameters
        .clone();
    let bad_parameters = match parameters {
        InstrumentParameters::Pulse { mut instrument } => {
            instrument.duty = nes_domain::DutyIndex(9);
            InstrumentParameters::Pulse { instrument }
        }
        other => other,
    };
    harness
        .state_mut()
        .panels
        .editor
        .apply(DomainCommand::UpdateInstrument {
            instrument: InstrumentId(40),
            change: InstrumentChange::Parameters(bad_parameters),
        })
        .unwrap_err();
    harness.state_mut().panels.controls.selected_instrument = None;
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Select instrument #040")
        .click();
    harness.run();
    assert_eq!(
        harness.state().panels.controls.selected_instrument,
        Some(InstrumentId(40))
    );

    // Successful UI Open clears stale tracker entry and instrument selection.
    harness.state_mut().panels.tracker.entry = Some("STALE".to_owned());
    harness.state_mut().panels.controls.selected_instrument = Some(InstrumentId(44));
    harness.state_mut().panels.controls.open_path = project_path.to_string_lossy().into_owned();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Open").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Discard and open project")
        .click();
    wait_until(&mut harness, |state| {
        !state.panels.jobs.is_busy() && state.panels.tracker.entry.is_none()
    });
    assert_eq!(harness.state().panels.controls.selected_instrument, None);

    // Layout save and reset controls wire to the bounded layout cache.
    let default_json = WorkspaceLayout {
        dock: harness.state().dock.clone(),
    }
    .to_json()
    .unwrap();
    let layout_path = dir.path().join("ui-layout.json");
    harness.state_mut().layout_path = Some(layout_path.clone());
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Save layout")
        .click();
    harness.run();
    assert!(layout_path.is_file());
    let saved = WorkspaceLayout::load_file(&layout_path).unwrap();
    assert_eq!(saved.to_json().unwrap(), default_json);

    let mut modified_dock = harness.state().dock.clone();
    let _window = modified_dock.add_window(vec![PanelTab::Diagnostics]);
    harness.state_mut().dock = modified_dock;
    harness.run();
    assert_ne!(
        WorkspaceLayout {
            dock: harness.state().dock.clone()
        }
        .to_json()
        .unwrap(),
        default_json
    );
    harness
        .get_by_role_and_label(Role::Button, "Reset layout")
        .click_accesskit();
    harness.run();
    assert_eq!(
        WorkspaceLayout {
            dock: harness.state().dock.clone()
        }
        .to_json()
        .unwrap(),
        WorkspaceLayout::default_layout().to_json().unwrap()
    );
    assert!(
        harness
            .state()
            .panels
            .controls
            .layout_notice
            .as_deref()
            .is_some_and(|notice| notice.contains("reset"))
    );
}
