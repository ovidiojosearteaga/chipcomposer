use chipcomposer_gui::app::AppState;
use chipcomposer_gui::workspace::{LayoutError, PanelTab, WorkspaceLayout};

#[test]
fn layout_json_round_trip_save_restore_and_reset() {
    let default = WorkspaceLayout::default_layout();
    let default_json = default.to_json().unwrap();
    let restored = WorkspaceLayout::from_json(&default_json).unwrap();
    assert_eq!(restored.to_json().unwrap(), default_json);

    let mut modified = WorkspaceLayout::default_layout();
    let _window = modified.dock.add_window(vec![PanelTab::Diagnostics]);
    let modified_json = modified.to_json().unwrap();
    assert_ne!(modified_json, default_json);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("layout.json");
    modified.save_file(&path).unwrap();
    let loaded = WorkspaceLayout::load_file(&path).unwrap();
    assert_eq!(loaded.to_json().unwrap(), modified_json);

    let mut reset_candidate = loaded;
    reset_candidate.reset();
    assert_eq!(reset_candidate.to_json().unwrap(), default_json);

    assert!(matches!(
        WorkspaceLayout::from_json("not a dock layout"),
        Err(LayoutError::Json(_))
    ));
}

#[test]
fn app_state_loads_default_on_missing_or_invalid_layout() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist.json");
    let mut state = AppState::new();
    let default_json = WorkspaceLayout {
        dock: state.dock.clone(),
    }
    .to_json()
    .unwrap();
    state.load_or_default_layout(&missing);
    assert!(
        state
            .layout_path
            .as_ref()
            .is_some_and(|path| path == &missing)
    );
    assert_eq!(
        WorkspaceLayout {
            dock: state.dock.clone()
        }
        .to_json()
        .unwrap(),
        default_json
    );
    assert!(
        state
            .panels
            .controls
            .layout_notice
            .as_deref()
            .is_some_and(|notice| notice.contains("default"))
    );

    let corrupt = dir.path().join("corrupt.json");
    std::fs::write(&corrupt, b"{").unwrap();
    let mut state = AppState::new();
    state.load_or_default_layout(&corrupt);
    assert_eq!(
        WorkspaceLayout {
            dock: state.dock.clone()
        }
        .to_json()
        .unwrap(),
        default_json
    );

    let saved = dir.path().join("saved.json");
    state.save_layout(&saved).unwrap();
    assert!(saved.is_file());
    let mut loaded_state = AppState::new();
    loaded_state.load_or_default_layout(&saved);
    assert_eq!(
        WorkspaceLayout {
            dock: loaded_state.dock.clone()
        }
        .to_json()
        .unwrap(),
        default_json
    );
}
