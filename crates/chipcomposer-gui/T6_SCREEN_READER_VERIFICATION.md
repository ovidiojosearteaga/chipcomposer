# T6 Accessibility and Screen-Reader Verification Notes

**Date:** 2026-12-29
**Scope:** Mandatory Milestone 4 Task T6 — accessible semantic cell/current-selection model and keyboard shortcut router. This file records native accessibility environment checks, the upstream `egui_dock` splitter limitation, deterministic AccessKit test coverage, and manual screen-reader procedures. It does not claim unexecuted native screen-reader verification.

## 1. Host checks performed

Host: Arch Linux Wayland session (`XDG_SESSION_TYPE=wayland`, `DISPLAY=:1`, `WAYLAND_DISPLAY=wayland-1`, `DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus`), system Rust/Cargo 1.101.0 (repository pin 1.100.1 unavailable).

Observed tool/package checks:

- `orca`: NOT FOUND
- `speech-dispatcher` / `speech-dispatcherd` / `spd-say`: NOT FOUND
- `espeak` / `espeak-ng`: NOT FOUND
- `accerciser`: NOT FOUND
- `dogtail-run-headless`: NOT FOUND
- Python modules: `pyatspi` unavailable, `dogtail` unavailable, `ATSPI` unavailable; `gi` is available and `gi.repository.Atspi` is importable, but no screen reader/speech client is installed/running
- `pacman -Q orca`, `speech-dispatcher`, `python-atspi`, `accerciser`: not installed
- `at-spi2-core 2.62.2-1` is installed; `/usr/lib/at-spi-bus-launcher` and `/usr/lib/at-spi2-registryd` are running
- `org.a11y.Bus.GetAddress` returns `unix:path=/run/user/1000/at-spi/bus_1`; `org.a11y.Status.IsEnabled` is `false` because no screen reader is operating

### Conclusion

No native screen reader or speech-output client is installed/running on this host (Orca unavailable; NVDA/VoiceOver are not Linux tools). Native spoken/braille screen-reader interaction was therefore **not executed** and is not classified as PASS. Deterministic AccessKit semantic-tree tests and the manual procedures below provide the executable evidence and reproducible follow-up.

## 2. Deterministic AccessKit evidence

`crates/chipcomposer-gui/tests/t6_accessibility_shortcuts.rs` (7 tests) covers:

- Tracker stable widget/semantic identity, `Role::Cell`, label channel/row/field/value, selected state, focus equality, selected-cell `Role::Status` summary with pattern/order/song context, keyboard row/field/cross-channel navigation, and virtualized recycling without stale row-1 nodes after far-jump scrolling.
- Piano-roll note label/selection state, selected-note `Role::Status` summary with channel/pattern context, distinct focus vs selection, edit/undo/redo selection consistency, clipboard cut/undo clearing, and project replacement without stale selected notes or clipboard.
- Arrangement order-cell accessible labels and checked/selected state, cross-panel selection synchronization, and panel-summary accessibility in Compose/Arrange modes.
- Shortcut router modifier matching, key-release non-execution, focused-widget bare-Space precedence (`Ctrl+Space` Stop remains global), text-entry/IME composition blocking, modal shortcut blocking and post-dismissal resumption, mode-transition stuck-key/entry/drag/preview cleanup, cross-mode consistency, and single-execution undo.
- Stale IME events on window focus loss and focus return are cleared/quarantined without leaving composition state or global shortcuts blocked.
- Modal/confirmation dialogs (job center, settings, monitor, command palette, new/open/delete confirmations) expose named headings/controls; no unnamed own widgets (dirty recovery confirmation additionally asserted in `autosave_recovery.rs`).
- Dock splitter limitation is explicitly asserted together with the named accessible layout-save/reset alternative and its shortcut label.

Existing tests `gui_kittest.rs`, `piano_roll.rs`, `keyboard_layout_ime.rs`, `native_focus.rs`, `m4_completion.rs`, `editor_flow.rs`, and `autosave_recovery.rs` remain green.

## 3. Manual screen-reader verification procedure

These procedures were not executed on this host because the screen reader/speech stack is unavailable. Run them on a platform with the named screen reader before making a native screen-reader acceptance claim.

### Orca (Linux)

1. Install/run `orca`, enable the AT-SPI accessibility bus (`org.a11y.Status.IsEnabled=true`), launch ChipComposer, and open a project fixture.
2. Enable Orca speech/braille and keyboard navigation; avoid relying on mouse.
3. Verify mode navigation (`Ctrl+1`..`Ctrl+5`) announces the new mode; verify tracker focus (`Ctrl+Shift+T`) announces the selected cell with channel, row, field, value, pattern, order, and song context.
4. Navigate tracker rows/fields/channels with arrows, PageUp/PageDown, Home/End, Tab/Shift+Tab, `Ctrl+E`; confirm each selection change announces the updated selected cell and only one cell reports selected state.
5. Open the piano roll, select notes (including via accessible controls), move/resize/delete/undo/redo; confirm selected-note summary announcements, pitch/row/duration/channel/pattern context, and no stale selection after cut/undo/project replacement.
6. Check arrangement order cells, inspector selected-cell summary, status bar summary, high-contrast/large-text settings, and modal dialogs (job center, settings, monitor, command palette, unsaved-change confirmations) announce headings/buttons/status.
7. Verify shortcut discoverability in Settings and the command palette.
8. Note the documented dock splitter limitation; verify the named `Reset layout`/`Save layout` buttons and `Ctrl+Alt+R`/`Ctrl+Alt+S` shortcuts remain discoverable and usable.

### NVDA (Windows) / VoiceOver (macOS)

Use the same checklist with the platform screen reader: launch on native Windows/macOS builds, enable browse/focus mode, verify mode switches, tracker cell/channel navigation and selected-state announcements, piano-roll note selection/edits, arrangement cells, inspector/status summaries, dialogs, shortcut discoverability, and layout-reset alternative. Record screen reader version, OS version, build hash, and any announcement gaps.

## 4. Dock splitter disposition

`egui_dock 0.23.0` (`src/widgets/dock_area/show/separator.rs`) exposes each splitter with:

- `Role::Splitter`
- orientation, numeric value (`0..=1`), min/max, step, and AccessKit `Increment`/`Decrement`/`SetValue` actions
- keyboard focus adjustment via Shift/Ctrl + arrow keys

It does **not** expose an accessible-name/label API for separators, and `egui_dock` has no supported hook for naming the internally allocated separator widget IDs. The app therefore cannot safely name splitters without forking/vendoring or replacing the docking system, which is outside T6 scope. The splitter nodes are recorded as an upstream framework limitation (not claimed accessible).

Accessible alternative interaction required for layout recovery is provided by named `Save layout` and `Reset layout` controls in the menu/top bar and the `Ctrl+Alt+S` / `Ctrl+Alt+R` shortcuts; `Reset layout` restores the default panel arrangement using the standard keyboard-accessible control path.

## 5. Native verification boundary

- No claim is made for Orca/NVDA/VoiceOver announcements without executed runs on a host with those tools.
- Native OS accessibility/device tests remain an external release-gate item (`docs/12-testing-strategy.md` §9/§10); this record documents deterministic AccessKit evidence and reproducible manual steps only.
- No physical-device, GUI redesign, or framework replacement is implied.
