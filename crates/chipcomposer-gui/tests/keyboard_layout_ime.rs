mod common;

use chipcomposer_gui::shortcuts::{ShortcutAction, ShortcutRouter};
use chipcomposer_gui::tracker::{CellField, TrackerSelection};
use chipcomposer_gui::{EditorState, TrackerState};
use common::fixture::{FixtureAssetSet, fixture_project};
use common::{key_event, pattern_row, text_event, write_package};
use eframe::egui::{Event, ImeEvent, Key, Modifiers};
use nes_domain::{MidiNote, NoteValue};

fn open_fixture(dir: &tempfile::TempDir) -> (EditorState, TrackerState) {
    let path = dir.path().join("layout.chipcomposer");
    write_package(
        &path,
        &fixture_project(),
        &FixtureAssetSet::default_fixture(),
    );
    let mut editor = EditorState::new();
    editor.open_path(&path).unwrap();
    let mut tracker = TrackerState::new();
    tracker.sync_to_project(editor.project().unwrap());
    (editor, tracker)
}

fn command_modifiers(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        shift,
        ..Modifiers::NONE
    }
}

fn note_at(editor: &EditorState, row: u32) -> NoteValue {
    pattern_row(editor.project().unwrap(), 10, row)
        .unwrap()
        .note
        .as_ref()
        .unwrap()
        .value
        .clone()
}

#[test]
fn physical_piano_map_uses_physical_position_for_us_dvorak_and_azerty() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker) = open_fixture(&dir);
    tracker.physical_piano_mode = true;
    tracker.piano_octave = 4;
    tracker.selection = TrackerSelection {
        song: Some(nes_domain::SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 1,
        channel: nes_hardware::Channel::Pulse1,
        field: CellField::Note,
    };

    // US: logical Z at physical Z -> C4 (middle C, MIDI 60).
    assert!(tracker.handle_events(
        &[
            key_event(Key::Z, Modifiers::NONE, Some(Key::Z)),
            Event::Text("z".to_owned()),
            key_event_release(Key::Z, Some(Key::Z)),
        ],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 1),
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert_eq!(tracker.held_physical_key_count(), 0);

    // Dvorak: physical X is logical Q; physical position X still maps to D4
    // (MIDI 62) and the logical 'q' text is suppressed in physical piano mode.
    assert!(tracker.handle_events(
        &[
            key_event(Key::Q, Modifiers::NONE, Some(Key::X)),
            Event::Text("q".to_owned()),
            key_event_release(Key::X, Some(Key::X)),
        ],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 2),
        NoteValue::Chromatic { midi: MidiNote(62) }
    );

    // AZERTY: physical Q is logical A; physical Q maps to upper-row C5 (MIDI 72).
    assert!(tracker.handle_events(
        &[
            key_event(Key::A, Modifiers::NONE, Some(Key::Q)),
            Event::Text("a".to_owned()),
            key_event_release(Key::Q, Some(Key::Q)),
        ],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 3),
        NoteValue::Chromatic { midi: MidiNote(72) }
    );

    // AZERTY physical Z is logical W; it still maps to lower-row C4 (MIDI 60).
    assert!(tracker.handle_events(
        &[
            key_event(Key::W, Modifiers::NONE, Some(Key::Z)),
            Event::Text("w".to_owned()),
            key_event_release(Key::Z, Some(Key::Z)),
        ],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 4),
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
}

fn key_event_release(key: Key, physical: Option<Key>) -> Event {
    Event::Key {
        key,
        physical_key: physical,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn shortcuts_follow_logical_layout_not_physical_position() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker) = open_fixture(&dir);
    let router = ShortcutRouter::new();
    assert_eq!(
        router.action_for(Key::C, command_modifiers(false)),
        Some(ShortcutAction::Copy)
    );
    assert_eq!(
        router.action_for(Key::Z, command_modifiers(false)),
        Some(ShortcutAction::Undo)
    );

    // US Ctrl+C at physical C copies the selected row.
    assert!(tracker.handle_events(
        &[key_event(Key::C, command_modifiers(false), Some(Key::C))],
        &mut editor
    ));
    assert!(tracker.clipboard.is_some());
    tracker.clipboard = None;

    // Dvorak: physical I produces logical C, so Ctrl+C still copies.
    assert!(tracker.handle_events(
        &[key_event(Key::C, command_modifiers(false), Some(Key::I))],
        &mut editor
    ));
    assert!(
        tracker.clipboard.is_some(),
        "logical Ctrl+C must work on Dvorak even when physical key is I"
    );
    tracker.clipboard = None;

    // AZERTY: physical W produces logical Z, so Ctrl+Z still undoes.
    tracker.selection.row = 5;
    assert!(tracker.handle_events(&[text_event("C-4")], &mut editor));
    assert!(tracker.handle_events(
        &[key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 5),
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
    assert!(tracker.handle_events(
        &[key_event(Key::Z, command_modifiers(false), Some(Key::W))],
        &mut editor
    ));
    assert!(
        pattern_row(editor.project().unwrap(), 10, 5)
            .and_then(|row| row.note.as_ref())
            .is_none(),
        "logical Ctrl+Z must work on AZERTY even when physical key is W"
    );

    // A shortcut is never inferred from the physical key alone.
    assert_eq!(
        router.action_for(Key::I, command_modifiers(false)),
        None,
        "physical C position (Dvorak logical I) must not trigger Copy"
    );
    assert_eq!(
        router.action_for(Key::W, command_modifiers(false)),
        None,
        "physical Z position (AZERTY logical W) must not trigger Undo"
    );
}

#[test]
fn ime_events_are_not_tracker_text_and_committed_text_events_work() {
    let dir = tempfile::tempdir().unwrap();
    let (mut editor, mut tracker) = open_fixture(&dir);
    tracker.selection = TrackerSelection {
        song: Some(nes_domain::SongId(2)),
        section: Some(nes_domain::SectionId(3)),
        order: Some(0),
        row: 6,
        channel: nes_hardware::Channel::Pulse1,
        field: CellField::Note,
    };

    // The custom tracker cell consumes `Event::Text`, not egui TextEdit IME
    // preedit/commit events; IME events must not corrupt entry or the project.
    let revision_before = editor.revision();
    assert!(!tracker.handle_events(
        &[
            Event::Ime(ImeEvent::Preedit {
                text: "C".to_owned(),
                active_range_chars: Some(0..1),
            }),
            Event::Ime(ImeEvent::Commit("C-4".to_owned())),
        ],
        &mut editor
    ));
    assert!(tracker.entry.is_none());
    assert_eq!(editor.revision(), revision_before);

    // Text committed as an egui Text event follows the existing text-entry path.
    assert!(tracker.handle_events(&[Event::Text("C-4".to_owned())], &mut editor));
    assert_eq!(tracker.entry.as_deref(), Some("C-4"));
    assert!(tracker.handle_events(
        &[key_event(Key::Enter, Modifiers::NONE, Some(Key::Enter))],
        &mut editor
    ));
    assert_eq!(
        note_at(&editor, 6),
        NoteValue::Chromatic { midi: MidiNote(60) }
    );

    // Physical piano mode uses the physical key and suppresses IME/layout text.
    tracker.physical_piano_mode = true;
    tracker.selection.row = 7;
    assert!(tracker.handle_events(
        &[
            Event::Text("中".to_owned()),
            key_event(Key::Z, Modifiers::NONE, Some(Key::Z)),
            key_event_release(Key::Z, Some(Key::Z)),
        ],
        &mut editor
    ));
    assert!(tracker.entry.is_none());
    assert_eq!(
        note_at(&editor, 7),
        NoteValue::Chromatic { midi: MidiNote(60) }
    );
}
