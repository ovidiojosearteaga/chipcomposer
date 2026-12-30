# Mandatory Milestone 4 — T6 Independent QA Review

**Scope:** Independent verification of Milestone 4 task **T6** only:
`Accessible semantic cell/current-selection model and keyboard shortcut router`
(`docs/13-development-roadmap.md` §6; preserved wording in
`docs/implementation/milestone-4-progress.md` §15.1).

**Review dates:** 2026-12-29 (initial review; amended remediation re-review same
day)  
**Repository/HEAD:** `/home/ovidio/Projects/chipcomposer`,
`0dd72807c97636255418aa9d92d0b73bc1d6321a34b135967e27e530dbcb3725`
with uncommitted working-tree changes (prior A2/T5 work plus T6 and post-QA T6
remediation).  
**Independence:** Read-only review; no implementation, test, fixture, manifest,
lockfile, progress, verification-note, acceptance, or specification file was
modified. Only this QA report was written. No staging/commit/push was
performed.

## 1. Verdict and disposition

- **Final T6 verdict: PARTIAL.**
  - The original T6 semantic-selection model and shortcut-router implementation
    **PASS** deterministic AccessKit/kittest verification on this host, and no
    must-fix defect remains after the F1 remediation below.
  - **Native manual screen-reader verification (Orca/NVDA/VoiceOver) was NOT
    RUN** on this host because the screen-reader/speech stack is absent. It is
    not classified as PASS. This remains the open external verification item
    identified in `docs/12-testing-strategy.md` §8–§10 and the prior
    acceptance-preparation note.
  - The `egui_dock 0.23.0` unnamed splitter limitation remains an upstream
    framework limitation. It is accurately documented and asserted, is not
    claimed accessible, and has a named accessible layout-recovery alternative
    (`Save layout` / `Reset layout`; `Ctrl+Alt+S` / `Ctrl+Alt+R`).
- **Remaining must-fix findings: NONE.** Initial must-fix **F1** (stale IME
  event on focus return bypassing quarantine) is resolved and covered by a new
  deterministic test.
- **Initial non-blocking findings F2–F6 are resolved** (shortcut precedence
  narrowed, IME test isolated, recovery-modal unnamed-widget coverage added,
  mode-transition preview cleanup asserted / IME cleared, host note updated).
  One minor documentation bookkeeping issue remains non-blocking (§6, N1).
- **M4 remains IN PROGRESS / NOT ACCEPTED.** A1 and A2 remain **PARTIAL**, A3
  remains **PASS** for its documented scope, T5 remains **PASS** per its
  committed record, and M1–M3 records/verdicts were not modified. T6-only
  review does not reopen or recertify any other task.

## 2. Original T6 requirement and authoritative context

`docs/13-development-roadmap.md` §6:

> **T6 — Accessible semantic cell/current-selection model and keyboard shortcut router.**

The progress record §15.1 preserves this wording unchanged. T6 is one Phase 4
task within Mandatory Milestone 4; M4 acceptance is not granted by this review.

Applicable reference points inspected:

- `docs/04-non-functional-requirements.md` §5: NFR-UI-001 (edit-to-visible
  frame), NFR-UI-002 (visible-row virtualization), **NFR-UI-006** (keyboard
  operability, visible focus, no reliance on channel color).
- `docs/12-testing-strategy.md` §8: `egui_kittest` accessible names/roles/actions
  **plus NVDA/VoiceOver/Orca manual workflows**, color-independent diagnostics,
  scaling/high contrast. §9/§10 place native OS accessibility/platform tests in
  scheduled/pre-release and mandatory production gates.
- `docs/05-ux-ui-specification.md` §7/§8 (provisional UX): shortcut proposal
  (including Space Play/Pause and Ctrl+Space stop), full keyboard navigation,
  semantic names, AccessKit/platform support, high contrast, textual
  equivalents for color/graphs.
- `docs/16-api-contracts.md`: GUI consumes domain/session/engine APIs; domain
  data remains canonical; no GUI types in core/domain APIs.
- `docs/17-architecture-decision-records.md` ADR-004 (provisional
  egui/eframe/egui_dock with AccessKit; screen-reader exit criteria still
  provisional/open) and ADR-007 (immutable snapshots/bounded RT ownership;
  unchanged).

## 3. Working-tree inspection and T6 change boundary

`HEAD` was `0dd7280` (`Milestone 4 A 1 Pass`). No commits or staging were
created. `git status --porcelain=v1 -uall`, `git diff --stat`,
`git diff --numstat`, `git diff --name-status`, and `git diff --check` were
inspected; `git diff --check` returned exit 0.

**T6 initial-change files (reviewed):**

- `crates/chipcomposer-gui/src/app.rs` (T6 hunks: `AppState::ime_composing`,
  focus-loss clearing, `observe_ime_composition`, focused-widget/modifier
  precedence, Compose gating for tracker routing/focus, `set_app_mode` cleanup,
  Inspector/status-bar accessible labels; combined with prior T5 app.rs hunks
  in the working tree)
- `crates/chipcomposer-gui/src/tracker.rs` (selected-cell summary pattern/order/
  song context; stable cell IDs/roles/selected retained)
- `crates/chipcomposer-gui/src/piano_roll.rs` (selected-note summary
  channel/pattern context and explicit `Role::Status`)
- `crates/chipcomposer-gui/tests/t6_accessibility_shortcuts.rs` (new)
- `crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md` (new)
- `docs/implementation/milestone-4-progress.md` §15 T6 record (append only;
  whole uncommitted diff for this file is `689` insertions, `0` deletions)

**Post-QA T6 remediation changes (verified since initial review):**

- `crates/chipcomposer-gui/src/app.rs` — F1/F2/F5 fixes: focus/quarantine before
  IME observation (`render_app` lines 439–447), non-modifier-only bare-Space
  suppression (`app.rs:697-704`), `set_app_mode` clears `ime_composing`
  (`app.rs:711-715`). Source diff grew by 9 added lines with no unrelated hunks.
- `crates/chipcomposer-gui/tests/t6_accessibility_shortcuts.rs` — F1/F2/F3/F5
  tests added/updated (now 7 tests; new
  `stale_ime_event_on_focus_loss_and_return_is_quarantined`)
- `crates/chipcomposer-gui/tests/autosave_recovery.rs` — F4: 9-line unnamed
  non-splitter widget assertion in dirty recovery confirmation test
  (`autosave_recovery.rs:778-786`)
- `crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md` — F6 host-note
  update (`gi.repository.Atspi` importable while no screen reader/speech stack)
- `docs/implementation/milestone-4-progress.md` §15 records the remediation
  test/command counts (progress file content remains §15 append-only).

**Boundary checks:**

- T6 remediation touched only the four T6-related files above plus §15 record
  update; `tracker.rs` and `piano_roll.rs` were unchanged after the initial
  review. No unrelated source, test, fixture, manifest, lockfile, dependency,
  generated-asset, or specification change was found.
- Prior uncommitted A2/T5 source/test files remain in the same working-tree
  state (timestamps before T6/remediation); A2/T5/A1 QA files and
  `milestone-4-acceptance-preparation.md` are unchanged (A2 PARTIAL, T5 PASS,
  A1 PARTIAL per record, A3 PASS; M1–M3 untouched).
- `docs/implementation/milestone-4-progress.md` remains append-only; no earlier
  milestone/task verdict was altered. `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, `deny.toml`, and numbered specs are unchanged.
- Note: `A1` record state was not reopened; its committed file is unchanged.

## 4. Requirement-by-requirement assessment (current amended tree)

| T6 requirement / concern | Classification | Independent justification |
|---|---|---|
| Original T6 wording preserved; scope not weakened/expanded | **PASS** | Roadmap §6 wording quoted unchanged in progress §15.1; implementation remains the T6 semantic-selection/shortcut scope, not a full screen-reader certification or dock replacement. |
| Semantic cell/current-selection identity and roles | **PASS** | `tracker.rs:1131` `cell_widget_id` uses stable `Id::unique(("...tracker-cell", row, channel, field))`; cells expose `Role::Cell` with label containing channel/row/field/value (`tracker.rs:1825-1844`) and AccessKit selected state set from canonical selection; `piano_roll.rs:1194` stable note block ID, `Role::Button`, pitch/row/duration/channel label and selected state (`piano_roll.rs:1865-1880`); arrangement selectable labels expose checked/selected state. |
| Current-selection summaries/context | **PASS** | Tracker summary (`tracker.rs:376-407`) retains channel/row/field/value and adds pattern plus `order NN, song #id name`; exposed as `Role::Status` (`tracker.rs:1695`). Piano-roll summary (`piano_roll.rs:338-360`) adds channel/pattern context and is explicitly `Role::Status` (`piano_roll.rs:1485-1492`). Inspector and status-bar summaries are explicitly named (`app.rs:3515-3523`, `2572-2579`). |
| Focus vs selection distinction; navigation across rows/channels/modes | **PASS** | Tracker selection/focus remain separate (`cell_widget_id` focus check, selection model); piano-roll note selection derives from canonical project and persists when focus returns to tracker (T6 test); T6 tests traverse row/field/cross-channel navigation and Compose/Arrange mode synchronization. Existing keyboard/navigation tests remain green. |
| Virtualized tracker recycling / stale semantic state | **PASS** | T6 test jumps selection to row 900 with scroll request and asserts exactly one selected `Role::Cell`, updated focus/label/status, and no stale row-1 semantic node. Existing virtualization/visible-only rendering unchanged; NFR-UI-002 not regressed. |
| Edit/undo/redo/clipboard/project-replacement selection consistency | **PASS** | T6 piano-roll test verifies selection moves on edit, undo/redo leaves no stale selected node, cut clears selection, undo restores note without stale selection, New Project clears selection/clipboard and removes old pattern `#10` summary/semantics. Existing domain transaction tests remain green. |
| No parallel domain state / no GUI hardware-rule duplication | **PASS** | T6 adds only view state (`AppState::ime_composing`) and readable summaries; tracker/piano-roll selection remain UI references into canonical project/domain data; no domain/model duplication or hardware tables were introduced. `app.rs` uses existing `EditorState`/domain commands and shortcuts. |
| Shortcut router mappings, exact modifiers, key release, single dispatch | **PASS** | `shortcuts.rs` deterministic registry unchanged (`action_for` matches key + ctrl/command + shift + alt; press only with `repeat: false` in `app.rs`); T6 tests extra-shift rejection, key-release non-execution, per-mode consistency, single Undo execution, and no duplicate Play/Pause. Existing `m4_completion`/`keyboard_layout_ime` tests green. |
| Text-entry, modal/confirmation, focused-widget, IME precedence | **PASS** | Text-edit focus, tracker partial entry, all modal/confirmation flags, popup, and tracked `ime_composing` suppress globals (`app.rs:646-669`); focused non-tracker widget bare Space does not double-fire Play/Pause and `Ctrl+Space` Stop still dispatches while a focused widget exists (`app.rs:697-704`; tested at `t6_accessibility_shortcuts.rs:441-451`). IME-only blocking is now tested with tracker (non-text-edit) focus (`t6_accessibility_shortcuts.rs:469-499`). |
| Focus-loss/quarantine behavior retained for IME state | **PASS (F1 resolved)** | `render_app` observes window focus first, quarantines input, and when `focus.input_blocked` clears `ime_composing` and skips IME observation (`app.rs:439-447`); normal frames observe IME (`app.rs:446`). New test `stale_ime_event_on_focus_loss_and_return_is_quarantined` (`t6_accessibility_shortcuts.rs:704-747`) covers stale Preedit on focus loss and focus return, then shortcut resumption. `set_app_mode` also clears `ime_composing` (`app.rs:714`). |
| Focus-loss/quarantine behavior retained for keyboard/drag/preview | **PASS** | Existing `native_focus`, `preview_audition`, `m4_completion` tests pass; T6 mode change calls `handle_widget_focus_lost` clearing held keys/partial entry/drag/previews; mode-transition test now seeds an active preview and asserts `preview_active_channel_count()` goes 1→0. |
| Mode-transition cleanup through shortcut/menu/palette/button | **PASS** | All mode assignments funnel through `set_app_mode` (`app.rs:711-726`, top-bar button; menu/palette dispatch through `execute_shortcut_action`), which clears IME and calls `handle_widget_focus_lost`; T6 test verifies held keys/entry/drag/preview clear and revision unchanged. |
| Compose-only tracker keyboard routing/focus recognition | **PASS** | `tracker_cell_focused` and `handle_tracker_keyboard` require `AppMode::Compose` (`app.rs:630-639`, `1082-1089`); T6 mode/arrangement tests and existing `editor_flow`/`m4_completion` workflows pass. |
| Modal/confirmation unnamed-widget coverage | **PASS (F4 resolved)** | T6 test asserts no unnamed non-splitter input widgets at base and across 7 scenarios (job center, settings, monitor, command palette, new/open/delete confirmations); dirty recovery confirmation now additionally asserts no unnamed non-splitter widgets in `autosave_recovery.rs:778-786`. |
| AccessKit deterministic tests (names/roles/selected/status) | **PASS** | New T6 test file now has **7 tests**, plus existing `gui_kittest` (7), `piano_roll` (6), `keyboard_layout_ime` (3), `native_focus` (7), `m4_completion` (9), `editor_flow` (10), `autosave_recovery` (12) all pass in debug; GUI release suite (149 passed) passes. |
| Dock splitter disposition and accessible layout alternative | **PASS for disposition** | Inspected `egui_dock-0.23.0/src/widgets/dock_area/show/separator.rs`: lines 226 and 344 use `WidgetInfo::new(Role::Splitter)` with no label; lines ~280-290 set orientation/numeric value/actions; arrow-key adjustment exists (~140-170). No accessible-name hook for internally allocated separator IDs; no fork/vendor introduced. Test asserts splitter labels `None` and named `Save layout`/`Reset layout` controls + `Ctrl+Alt+R` binding exist. Splitters are not claimed accessible; accessible layout recovery is provided. |
| High contrast / large text / color-independent semantics | **PASS** | Existing `gui_kittest` high-contrast/large-text test and channel code/text labels remain green; T6 adds labels/status text without relying solely on color. |
| Native screen-reader manual workflow (Orca/NVDA/VoiceOver) | **PARTIAL / NOT RUN** | Host still has no Orca/speech-dispatcher/espeak/accerciser/dogtail and `org.a11y.Status.IsEnabled=false`; native manual interaction was not executed and is not claimed PASS. Manual procedures are documented in `T6_SCREEN_READER_VERIFICATION.md` §3. |
| Full native OS accessibility/platform matrix | **NOT RUN** | No native Windows/macOS runs and no Linux screen-reader host available here; docs/12 §9/§10 external gate remains. |
| T6 responsiveness/performance scope | **NOT APPLICABLE (no new regression)** | T6 adds no unbounded work; A2 virtualization/responsiveness tests remain green (workspace + release runs). Not an A2 re-audit. |

## 5. Verification commands executed (post-remediation re-review)

All commands were re-run fresh in `/home/ovidio/Projects/chipcomposer` on
2026-12-29 using system Rust/Cargo 1.101.0 (`rustc 1.101.0`, `cargo 1.101.0`;
`rustup` not installed; repo pins 1.100.1 in `rust-toolchain.toml`). Results are
new runs, not copied from the implementation record.

| Command | Result (new run) |
|---|---|
| `cargo fmt --all -- --check` | **PASS** — exit 0, no formatting diff |
| `cargo check --workspace --locked` | **PASS** — exit 0 (`Finished dev profile ... in 0.17s`) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** — exit 0 (`Finished dev profile ... in 0.24s`) |
| `cargo test --workspace --locked --no-fail-fast` | **PASS** — exit 0; **564 passed, 0 failed, 8 ignored** (no FAILED/panicked tokens; log `/tmp/opencode/t6-workspace-test-recheck.log`) |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS** — exit 0; **149 passed, 0 failed, 2 ignored** (log `/tmp/opencode/t6-gui-release-recheck.log`) |
| `cargo test -p chipcomposer-gui --locked --test t6_accessibility_shortcuts` | **PASS** — exit 0; **7 passed**, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test gui_kittest` | **PASS** — exit 0; 7 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test piano_roll` | **PASS** — exit 0; 6 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test keyboard_layout_ime` | **PASS** — exit 0; 3 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test native_focus` | **PASS** — exit 0; 7 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test m4_completion` | **PASS** — exit 0; 9 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test editor_flow` | **PASS** — exit 0; 10 passed, 0 failed |
| `cargo test -p chipcomposer-gui --locked --test autosave_recovery` | **PASS** — exit 0; 12 passed, 0 failed |

These counts match the updated progress §15.9 record (564/149/61 focused).
Tests not run: native screen-reader interaction (not available); native
Windows/macOS/OS rig tests (not available); ignored real-device tests remain
ignored by their existing annotations. No physical-device or native
screen-reader result is represented as passed. Initial review commands were
also executed on the pre-remediation tree and recorded in earlier revision
history (workspace 563/148/6 T6 tests); they are superseded by these fresh
post-remediation results.

## 6. Findings and remediation verification

### Initial findings — remediation status

**F1 (initial must-fix) — IME state could be set from a stale/quarantined IME
event on the focus-return frame. — RESOLVED.**
Verified in `app.rs:439-447`: `observe_window_focus` and
`quarantine_keyboard_input` now run before `observe_ime_composition`; when
`focus.input_blocked` is true, `state.ime_composing = false` and IME
observation is skipped for that frame. On normal frames IME observation runs.
New regression test `stale_ime_event_on_focus_loss_and_return_is_quarantined`
(`tests/t6_accessibility_shortcuts.rs:704-747`) verifies focus-loss stale
Preedit clears state, focus-return stale Preedit is quarantined without setting
composition, and shortcuts resume on the next normal frame. `set_app_mode` also
clears `ime_composing` (`app.rs:714`). Source and test evidence agree.

**F2 (initial non-blocking) — Space precedence also suppressed Ctrl+Space
Stop. — RESOLVED.**
`app.rs:697-704` now computes `bare_space` as Space with no ctrl/command/
mac_cmd/alt/shift modifiers and suppresses only that when another widget is
focused. `Ctrl+Space` Stop remains global; added assertion in
`shortcut_router_modifiers_release_focus_and_ime_precedence`
(`t6_accessibility_shortcuts.rs:441-451`) confirms the focused-checkbox case
still queues one Stop command. Test passes.

**F3 (initial non-blocking) — IME precedence test overlapped TextEdit focus. —
RESOLVED.**
The test now moves focus back to the tracker (non-text-edit) before injecting
Preedit (`t6_accessibility_shortcuts.rs:469-499`), asserts
`!text_edit_focused()` while `ime_composing` is true, verifies global shortcut
blocking in that isolated state, then verifies Commit clears composition and
shortcut resumption. Test passes.

**F4 (initial non-blocking) — Recovery confirmation omitted from
unnamed-widget loop. — RESOLVED.**
`autosave_recovery.rs:778-786` now asserts no unnamed non-splitter widgets in
the dirty recovery confirmation test. Test passes; `progress §15.5` updated to
mention dirty-recovery confirmations.

**F5 (initial non-blocking) — Mode-transition preview cleanup not directly
asserted. — RESOLVED.**
The mode-transition test now starts an active preview via `preview_note` and
asserts `preview_active_channel_count()` is 1 before the mode action and 0
after (`t6_accessibility_shortcuts.rs:566-599`); `set_app_mode` clears
`ime_composing` as part of mode transition. Test passes.

**F6 (initial non-blocking) — Host note did not mention GI Atspi availability.
— RESOLVED.**
`T6_SCREEN_READER_VERIFICATION.md:17` now records that `pyatspi`/`dogtail`/
`ATSPI` are unavailable, `gi` is available and `gi.repository.Atspi` is
importable, while no screen reader/speech client is installed/running. Fresh
host check confirms this (see §7).

### Remaining findings

**No remaining must-fix findings** within the deterministic T6 implementation/
verification scope.

**N1 — Non-blocking documentation count stale in verification note.**
`crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md` §2 line 28 still
says `t6_accessibility_shortcuts.rs` has **6 tests** and its coverage bullets
do not mention the added stale-IME focus-loss/return quarantine test (the test
file and progress §15 now have **7 tests**). The note's F6 host line was
updated, and the conclusion/native boundary remain accurate. Recommend updating
the count/coverage bullet for traceability (not a code or verification defect).

**External/upstream limitations (unchanged, not must-fix code defects):**

- **Native manual screen-reader verification NOT RUN** — host lacks
  Orca/speech-dispatcher/espeak/accerciser/dogtail; `org.a11y.Status.IsEnabled`
  is `false`; NVDA/VoiceOver require Windows/macOS. Deterministic AccessKit
  tests and native feature wiring (`eframe` `accesskit`, `accesskit_unix`
  in `Cargo.lock`) are evidence only; they are not a spoken/braille screen
  reader run. Manual procedures remain documented but unexecuted.
- **`egui_dock 0.23.0` unnamed splitters** — verified upstream source
  `separator.rs:226,344` uses `WidgetInfo::new(Role::Splitter)` with no label;
  orientation/numeric value/actions and Shift/Ctrl+arrow keyboard adjustment
  exist, but no supported accessible-name hook exists for the internally
  allocated separator IDs. Disposition is correct: splitters are not claimed
  accessible; named `Save layout`/`Reset layout` and `Ctrl+Alt+S`/`Ctrl+Alt+R`
  provide accessible layout recovery.

## 7. Native screen-reader verification boundary (independently rechecked)

Host observed on 2026-12-29 (rechecked after remediation):

- Session: `XDG_SESSION_TYPE=wayland`, `DISPLAY=:1`,
  `WAYLAND_DISPLAY=wayland-1`,
  `DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus`; Arch Linux;
  `rustc 1.101.0` / `cargo 1.101.0`; `rustup` not found.
- Tool/package checks: `orca`, `speech-dispatcher`, `speech-dispatcherd`,
  `spd-say`, `espeak`, `espeak-ng`, `accerciser`, `dogtail-run-headless` all
  **NOT FOUND**; `pacman -Q orca`, `speech-dispatcher`, `python-atspi`,
  `accerciser`, `espeak-ng` not installed; `at-spi2-core 2.62.2-1` installed.
- Running processes: `/usr/lib/at-spi-bus-launcher`,
  `/usr/bin/dbus-broker-launch --config-file=/usr/share/defaults/at-spi2/accessibility.conf --scope user`,
  `/usr/lib/at-spi2-registryd --use-gnome-session`.
- AT-SPI bus: `org.a11y.Bus.GetAddress` returned
  `('unix:path=/run/user/1000/at-spi/bus_1',)`;
  `org.a11y.Status.IsEnabled` returned `(<false>,)`; `ScreenReaderEnabled` is
  not a property on this interface.
- Python: `pyatspi` and `dogtail` unavailable; `gi` available;
  `gi.repository.Atspi` available (desktop object accessible, but no screen
  reader operating).
- Native app wiring: workspace `eframe` enables the `accesskit` feature and
  `Cargo.lock` includes `accesskit_unix`/`accesskit_atspi_common`, so the native
  bridge is compiled; this is source/feature inspection, not a native
  screen-reader run.

**Classification:** deterministic AccessKit semantic-tree tests are **PASS**;
source/API and native-bridge inspection are **PASS for configuration**; native
spoken/braille screen-reader interaction is **NOT RUN / PARTIAL evidence** and
is **not** claimed PASS. Manual Orca, NVDA, and VoiceOver procedures in
`T6_SCREEN_READER_VERIFICATION.md` §3 remain unexecuted. Native platform
accessibility testing remains an external release-gate item per
`docs/12-testing-strategy.md` §8–§10.

## 8. Final disposition

- **Original T6 semantic selection model and keyboard shortcut router: PASS for
  implemented deterministic scope**, with initial F1–F6 findings resolved and
  no remaining must-fix defect.
- **Native manual screen-reader verification: NOT RUN; cannot be scored PASS.**
- **Upstream dock splitter accessible naming: OPEN FRAMEWORK LIMITATION**,
  documented/asserted, with named accessible layout recovery.
- **Final T6 verdict: PARTIAL** (implementation/deterministic evidence passes;
  native manual verification remains unexecuted and upstream splitter naming
  remains a documented framework limitation; N1 is non-blocking documentation
  bookkeeping).
- **M4 remains IN PROGRESS / NOT ACCEPTED.** No other milestone/task record or
  verdict was modified.
