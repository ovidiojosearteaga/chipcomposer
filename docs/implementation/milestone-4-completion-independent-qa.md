# Mandatory Milestone 4 — Completion Slice Independent QA Review

**Date:** 2026-12-28
**Review scope:** Independent verification of the uncommitted working tree based on
`da12e61` for the claimed M4 completion slice, against the original
`docs/13-development-roadmap.md` Phase 4 tasks T1–T6 and acceptance A1–A3, plus
the relevant requirements in `docs/04-non-functional-requirements.md`,
`docs/05-ux-ui-specification.md`, `docs/12-testing-strategy.md`,
`docs/16-api-contracts.md`, `docs/17-architecture-decision-records.md`, and
`docs/15-risks-and-open-questions.md`.
**Nature:** Independent QA/evidence review, not implementation remediation.
No implementation, fixture, manifest, lockfile, or accepted milestone record was
modified by this review. This report file is the only addition.

> **Current snapshot (remediation re-review, 2026-12-28): advisory verdict
> PASS WITH FINDINGS — see §8.** Sections 1–7 below retain the initial
> pre-remediation review and its FAIL finding record; §8 records remediation
> verification and the final advisory verdict for the current working tree.

**Initial (pre-remediation) advisory verdict: FAIL (advisory) — required
validation commands and existing tests passed, and no M1–M3/`crates/nes-*`
regression was found, but must-fix findings F1 and F2 remained in the completion
slice's virtualization/evidence and command-palette keyboard behavior. Mandatory
Milestone 4 remains IN PROGRESS / NOT ACCEPTED; owner acceptance is a separate
decision.**

## 1. Reviewed snapshot and change boundary

- Repository: `/home/ovidio/Projects/chipcomposer`.
- Base commit: `da12e61` (`add implementation of Milestones 4, fix and improvement for M4 B1`).
- Working tree is uncommitted; nothing was staged, committed, or pushed by this review.
- Modified tracked files:
  - `crates/chipcomposer-gui/src/app.rs`
  - `crates/chipcomposer-gui/src/lib.rs`
  - `crates/chipcomposer-gui/src/piano_roll.rs`
  - `crates/chipcomposer-gui/src/playback.rs`
  - `crates/chipcomposer-gui/src/tracker.rs`
  - `crates/chipcomposer-gui/tests/common/mod.rs`
  - `docs/implementation/README.md`
  - `docs/implementation/milestone-4-progress.md`
- Untracked files present in the working tree:
  - `crates/chipcomposer-gui/src/arrangement.rs`, `clipboard.rs`, `mock_export.rs`,
    `shortcuts.rs`, `validation.rs`
  - `crates/chipcomposer-gui/tests/block3_editing.rs`, `tests/common/m4_fixtures.rs`,
    `tests/m4_completion.rs`, `tests/responsiveness.rs`
  - `docs/implementation/milestone-4-block-3-independent-qa.md` (pre-existing Block 3
    QA record)
- Boundary/boundary-diff checks:
  - No changes to `crates/nes-*`, M1–M3 acceptance records, golden fixtures, `Cargo.toml`,
    `Cargo.lock`, `.github`, `deny.toml`, or `rust-toolchain.toml`.
  - No changes to numbered specifications `docs/00-…` through `docs/18-…`.
  - No new third-party dependency, project-format change, or unsafe code found in the
    changed GUI sources; `#![forbid(unsafe_code)]` remains in `chipcomposer-gui`.
- Host/toolchain note: `rust-toolchain.toml` pins `1.100.1`, but `rustup` is not installed on
  this host and `/usr/bin/cargo` / `/usr/bin/rustc` report **1.101.0**. All commands below
  ran on system Rust/Cargo 1.101.0; the pinned 1.100.1 toolchain was not available for a
  pinned-toolchain run.

## 2. Commands and exact results

All commands were run in the repository root on the current uncommitted tree.

| Command | Exit | Result |
|---|---:|---|
| `cargo fmt --all -- --check` | 0 | **PASS** (no formatting diffs). |
| `cargo check --workspace --locked` | 0 | **PASS**. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 481 passed, 0 failed, 7 ignored.** The 7 ignored are the two `nes-audio-output` host-dependent `hardware` tests, the `nes-domain` golden regeneration helper, the three `nes-engine` regeneration helpers, and the `playback_flow` real-device test. |
| `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test block3_editing --test device_recovery --test editor_flow --test gui_kittest --test m4_completion --test new_project --test piano_roll --test playback_flow --test responsiveness -- --nocapture` | 0 | **PASS — 92 passed, 0 failed, 1 ignored** (the ignored real-device test). Per-target: autosave 12, block3 14, device_recovery 14, editor_flow 10, gui_kittest 7, m4_completion 9, new_project 6, piano_roll 6, playback_flow 12 pass + 1 ignored, responsiveness 2. |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS on this host's explicit PulseAudio device:** negotiated `48000 Hz, 2 channels, F32`; position advanced `38181 -> 782727`; playing seek target `500000` acknowledged and advanced to cycle `801818`; replacement snapshot advanced to cycle `19090`; `xruns Some(0)`, `callback errors Some(0)`, `queue overflows Some(0)`. Host-specific explicit-device evidence only; no physical/sound-card matrix is claimed. |

### Release responsiveness measurements reproduced

From the focused release run (and three additional release
`cargo test -p chipcomposer-gui --locked --release --test responsiveness -- --nocapture`
runs):

- Standard fixture: `load=639.887µs save=957.317µs p95_frame=1.345356ms tracker_cells=100/1280`
  (repeat runs: load 607–797µs, save 942µs–1.55ms, p95 1.296–1.411ms).
- Stress fixture: `p95_frame=13.899079ms tracker_cells=100/20480 order_rows=2/65536 note_widgets=20 a11y_nodes=4701`
  (repeat runs: p95 13.78–14.02ms; node counts identical).

The progress record's representative values (`load≈0.60 ms`, `save≈0.93 ms`,
`p95_frame≈1.3 ms`, stress `≈14.5 ms`, `a11y_nodes=4701`) are consistent with the
observed host variance and reproducible. The release thresholds are active only
in optimized builds (`!cfg!(debug_assertions)`) and are host measurement, not a
reference-hardware 10-run baseline.

No flakiness was observed in these runs. The 5-second worker deadlines and the
timing-based responsiveness assertions are host-load-sensitive, but no failures
occurred. No `cargo deny`/license/advisory run or native OS GUI test was possible
on this host; `cargo-deny` status/gates remain unchanged from prior records.

## 3. Criterion and task findings

Status legend: **PASS** = independently reproduced within stated scope; **PARTIAL**
= implemented/tested but limited or not fully matching original wording; **FAIL**
= must-fix defect affecting the claimed criterion/evidence.

### 3.1 Original acceptance criteria A1–A3

| Criterion | Independent status | Findings / evidence |
|---|---|---|
| **A1** — Complete keyboard-only tracker workflow and native focus/stuck-note tests | **PARTIAL — deterministic egui/eframe path PASS; native A1 claim NOT fully met** | `keyboard_only_tracker_workflow_and_focus_loss_guard` (`tests/m4_completion.rs:138`) exercises focused-cell navigation, text note/instrument/effect entry, effect-column selection, Ctrl+A range, copy/paste, undo/redo, and manual held-key/entry clearing. `render_app_window_focus_loss_clears_stuck_keys_entry_and_drag` (`:862`) feeds a held physical key through the egui event path and drives `harness.input_mut().focused = false`, verifying `PanelsState::handle_window_focus_loss` (`app.rs:202-209`) clears held keys, partial entry, piano-roll drag, and reports status; `TrackerState::handle_focus_lost` is `tracker.rs:494-501`. Existing `editor_flow.rs:292` preserves a logical/physical key regression (logical W/physical Z and undo logical Z/physical W). **Limits:** there is no native OS window-manager/window-deactivation/dock-drag focus-loss run, no native Dvorak/AZERTY/IME run, and no NVDA/VoiceOver/Orca manual screen-reader run; `docs/12` §8 lists these. There is no actual note-preview/sounding-note path, so held-key tracking is a state guard rather than an audible stuck-note test. These limits are disclosed in progress §10, but original A1's literal “native focus/stuck-note tests” is not satisfied. |
| **A2** — Standard/stress fixture UI responsiveness and virtualization targets pass | **FAIL (must-fix F1) / PARTIAL** | Release `responsiveness` tests actually assert and pass the documented thresholds on this host, and the fixtures structurally match the documented UI counts (5 songs, 32 orders/song, 64 rows/order, 5 channels, 32 instruments, 4×2,033-byte = 8,132-byte DMC samples, 16L+1 for 2,033; stress 65,536 orders, 4,096 patterns, 1,024 rows, 4 effect columns, 1,024 samples of 4,081 bytes). **But F1:** Arrangement's “Assign pattern to selected cell” list renders one widget for every channel-compatible project pattern (`app.rs:2543-2564`), not just visible rows; the stress fixture creates 4,092 Pulse-1 pattern controls, and the 4,701 accessibility-node count is dominated by them. The test only asserts total nodes `<6000` (`responsiveness.rs:194-198`), so it masks the unbounded widget creation; progress §10.1's “Tracker/order/pattern lists use virtualized `show_rows`” is incomplete/misleading. Also per-frame `order_timeline` (65,536-entry allocation), `pattern_use_counts` and `pattern_occurrences_limited` scans run in `show_arrangement_panel` (`arrangement.rs:85-109`, `192-238`), leaving stress p95 at ~14 ms against the 16.7 ms gate. **Fixture scope:** docs/04 §1's 10-minute rendered-audio workload is omitted (explicitly acknowledged in progress §10.3 as outside this UI test); the stress DMC records use overlapping addresses `0xC000 + (index % 64)*64` (`m4_fixtures.rs:454-467`) and dummy `"00"*32` hashes with no assets, so this is a UI-structural stress fixture, not a hardware-valid “largest permitted DMC bank layout” or validated package fixture. Measurements are single-host, not approved reference-hardware 10-run baselines. |
| **A3** — Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is Phase 8; no GUI hardware-rule duplication | **PASS for current scope, with non-blocking evidence gaps** | `mock_export.rs` is a no-artifact seam (`MockExportReceipt { artifacts_written: 0 }`, no file/network I/O); all three injected failure modes and success path are tested (`m4_completion.rs:518`), with project/revision/active-assets/diagnostics preservation. Stale result after edit is discarded by generation/session/revision checks and reported (`MockExportManager::poll`, `mock_export.rs:278-335`). `failure_injection_matrix_preserves_project_and_recovery_state` (`m4_completion.rs:662`) checks corrupt open, failed save destination, rejected domain command, compile failure, injected device failure, and background validation preserve project/revision/saved-revision/assets. `ValidationManager`/worker uses only domain `validate_project`, `validate_static_hardware`, and `EffectRegistry::with_provisional_builtins()` (`validation.rs:31-45`); no GUI timer/channel/hardware tables were found (only display constants such as arrangement beats-per-measure). Real exporter recovery is explicitly declared Phase 8 in source, UI text, and progress. **Evidence gaps:** the test named “recovery_state” does not exercise autosave/recovery state, only project/revision/saved_revision/assets/diagnostics; stale-session (`session_id`) replacement is not directly tested for validation/mock export (only edit revision), though code checks it; mock-export success cannot assert absence of filesystem writes beyond source review because the seam has no output path; synchronous `EditorState::open_path`/`save_path` are used in the matrix rather than background jobs (Block 2 covers those). |

### 3.2 Original Phase 4 tasks T1–T6

| Task | Independent status | Evidence and limits |
|---|---|---|
| **T1** — eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PARTIAL** | `AppMode` (Compose/Instruments/Samples/Arrange/Export), mode buttons, File/Edit/Transport/View menus, settings modal (appearance, audio device, shortcut display), status bar, job center modal, and command palette exist (`app.rs:32-44`, `1307-1711`, `1714-2028`); workspace layout save/reset is tested (`workspace_layout.rs`, `m4_completion.rs`). **Non-blocking gaps:** job center is status-only (no cancel/retry/progress actions); menu bar items and settings shortcut list are source-reviewed/test-opened but not individually exercised by `m4_completion`; command palette has must-fix F2 (advertised Enter behavior not implemented); global modal shortcut filtering is incomplete (N6). |
| **T2** — Domain session selection/undo wiring and project new/open/save/recovery | **PASS (existing/Block 2 scope preserved)** | Existing editor/new-project/gui tests and Block 2 autosave/recovery/background I/O tests pass in debug and release; no regression found. Sync `EditorState` APIs remain test/consumer paths; GUI uses bounded background jobs. |
| **T3** — Section/order arrangement and independent channel pattern management | **PASS for Block 3 deterministic scope, with F1 arrangement finding** | Block 3 tests (14) pass; arrangement timeline/multi-channel matrix, pattern browser/filter, create/rename/resize/duplicate/delete rules, occurrence navigation, structure commands, undo/redo, persistence, and empty-order safety are covered. F1's unbounded pattern-assignment widgets and per-frame full-summary computations limit the arrangement scalability claim; no new domain commands/format changes. |
| **T4** — Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PASS for deterministic/headless scope; native limits as A1** | Tracker uses `show_rows` (`tracker.rs:1578`), renders 100/1280 standard and 100/20480 stress cells; held-key tracking and `handle_focus_lost`; keyboard help updated; Ctrl+A/Shift+Arrow range, Ctrl+C/X/V, Ctrl+E/Shift+E effect columns, Inspector effect editor, domain `SetEffect` validation, and clipboard atomicity/duration tests pass. No GUI-local note model; uses existing `DomainCommand`s. Native OS/IME/focus tests and audible note-preview/stuck-note testing remain unrun as disclosed. |
| **T5** — Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PARTIAL** | Transport/compile/play/pause/stop/seek/loop/panic controls and status/position/channel headers exist; monitor modal and diagnostics panel exist; background validation tests cover domain rules/stale discard. **Limits:** “scopes/meters” are bounded *projections* only: 64-bin compiled-timeline operation density (`playback.rs:455-480`) and per-channel non-empty pattern-row percentages (`app.rs:1416-1455`), explicitly labeled “not audio waveform”/“not live audio levels”; no live audio-level/oscilloscope meter is wired. Validation has no cancellation control and no progress beyond pending/status; `editor.snapshot()` project/asset cloning occurs on the GUI thread before off-thread validation (`validation.rs:137`; `mock_export.rs:243`), so NFR-UI-003's progress/cancellation wording is only partially addressed. Device selection Apply is mock-tested for controller release/project preservation (`m4_completion.rs:825-849`); actual CPAL reopen with the new device and async teardown/open races are not exercised. |
| **T6** — Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL — deterministic AccessKit/shortcut scope, native matrix unrun** | Existing AccessKit cell/status/control names and selected-cell semantics pass; new `ShortcutRouter` is deterministic (`shortcuts.rs:91-306`, tests `m4_completion.rs:90`), and status/monitor labels have `WidgetInfo`/`Role` exposure. Native screen-reader manual workflows (NVDA/VoiceOver/Orca) are not run; egui_dock splitter unnamed limitation remains prior framework limit. F2 undermines keyboard-only operation of the new command palette; new modals are not covered by the unnamed-widget check. |

**Deliverable (“Functional Rust desktop tracker controlling both mock and real engines through the same APIs”):** PARTIAL/in progress. The shared `PlaybackController` path is real: production `compile_song` → mock/CPAL controllers; mock/CPAL transport, snapshot replacement, failure recovery, and an explicit host CPAL preview pass. This is not a complete M4 deliverable while F1/F2 and the retained native/reference/export gates remain.

## 4. Must-fix findings

### F1 (must-fix, A2/virtualization evidence) — Arrangement pattern-assignment list creates one widget per project pattern; stress test masks it

**Location:** `crates/chipcomposer-gui/src/app.rs:2543-2564` inside
`show_arrangement_panel`; default Compose dock renders this panel
(`app.rs:421-429`, `workspace.rs:100-110`). Also `show_samples_mode`
(`app.rs:1129-1170`) and `show_inspector_panel` (`app.rs:2954-3004`) iterate all
samples/instruments without virtualization in their modes.

**Evidence:**

- `show_arrangement_panel` has:
  ```rust
  ui.horizontal_wrapped(|ui| {
      ui.label("Assign pattern to selected cell:");
      for pattern in project.patterns.iter()
          .filter(|pattern| pattern.channel == tracker.selection.channel)
      {
          ui.selectable_label(selected, format!("#{} {}", pattern.id.0, pattern.name))
  ```
  There is no `ScrollArea`/`show_rows`/limit around this list.
- `stress_fixture_project` (`tests/common/m4_fixtures.rs:416-524`) creates 4,096
  patterns; 4,091 extra patterns are `Channel::Pulse1` (`:444-452`), plus the
  base Pulse 1 pattern = **4,092 Pulse 1 controls**. The default selected channel
  after sync is Pulse 1.
- The release responsiveness run reports `order_rows=2/65536`,
  `tracker_cells=100/20480`, `note_widgets=20`, but **`a11y_nodes=4701`**,
  which is dominated by those ~4,092 pattern controls. The test only asserts
  `total_accessibility_nodes < 6000` (`tests/responsiveness.rs:194-198`), so it
  passes despite an O(project patterns) widget list in the default visible
  Arrangement panel.
- Progress §10.1 (`docs/implementation/milestone-4-progress.md:769-772`) says
  “Tracker/order/pattern lists use virtualized `show_rows`” and “asserts bounded
  widget creation … total accessibility nodes.” The Arrangement assignment list
  is not virtualized; the claim is incomplete/misleading for the stress fixture.
- Related per-frame costs: `show_arrangement_panel` calls
  `arrangement::order_timeline` (`app.rs:2336`; allocates a Vec with capacity
  `section.orders.len()` = 65,536 in `arrangement.rs:85-109`),
  `arrangement::pattern_use_counts` (`app.rs:2820`; scans all 65,536×5 cells),
  and `pattern_occurrences_limited` (`app.rs:2478`; up to 327,680 cell checks),
  even though only 2 order rows are visible. Repeated release runs produced
  stress p95 **13.78–14.02 ms** against the 16.7 ms NFR-UI-001 gate (only ~2.7 ms
  margin on this host; docs already call the margin modest).

**Reproduction/verification:**
`cargo test -p chipcomposer-gui --locked --release --test responsiveness -- --nocapture`
reproduces `a11y_nodes=4701`; source review confirms the 4,092-widget loop. The
stress fixture's 4,096-pattern count and default Compose layout make this a
default visible panel, not an unrendered mode.

**Required correction before claiming A2:** virtualize or bound/search the
Arrangement assignment picker (as was done for the Piano Roll picker at
`piano_roll.rs:1407-1439`), avoid recomputing full timeline/occurrence summaries
per frame, and tighten the stress assertion to a project-size-independent
control/node bound (and exercise Samples/Instruments with maximum-count fixtures
or explicitly scope them). The current §10.1 virtualization wording must be
updated to match whatever is actually fixed.

### F2 (must-fix, T1/T6 keyboard/command-palette behavior) — Command palette advertises Enter-to-run but implements click-only, with no initial focus/selection

**Location:** `crates/chipcomposer-gui/src/app.rs:1644-1711`, especially the
visible instruction at `:1670`:
`"Type to filter commands. Enter/click runs the selected command; Escape closes."`
`ShortcutAction::CommandPalette` (`:528-531`) only sets
`show_command_palette = true` and clears the query; it does not request focus on
the query field.

**Evidence:** The modal handles only Escape (`:1676`, `:1698`) and button
`.clicked()` (`:1690-1696`); there is no `Enter` handler, no selected-command
index, and no keyboard navigation among matching buttons. The test
`global_shortcuts_modes_palette_job_center_settings_and_monitor_work`
(`tests/m4_completion.rs:308-338`) sets `command_palette_query` directly in
state and clicks the filtered button; it does not test opening-by-keyboard,
typing into the query, or Enter execution. In actual use, opening the palette
with Ctrl+Shift+P leaves the query unfocused and Enter has no effect; only a
mouse click on a button runs a command.

**Reproduction:** Source inspection of the only palette rendering function is
definitive; no `Enter` path exists. The test suite passes because it exercises
click only.

**Required correction before claiming T1/T6 completion:** focus the query on
open, support keyboard selection/Enter (and define how multiple matches are
chosen), and add a keyboard-event test through the kittest input path. While
fixing modal input routing, also address global shortcuts firing behind the
monitor/confirmation modals (N6 below) if the palette work touches that path.

## 5. Non-blocking findings and limitations

1. **N1 — Fixture scope vs docs/04 §1:** The standard fixture has the documented
   structural counts and legal 2,033-byte / 16L+1 DMC lengths, and the stress
   fixture has the documented maximum order/pattern/row counts, but neither
   supplies the 10-minute rendered-audio workload; progress §10.3 explicitly
   scopes that out. The stress fixture's 1,024 DMC records at 4,081 bytes use
   overlapping placements (`0xC000 + (index % 64)*64`) and dummy hashes with no
   assets; it is a UI-structural fixture, not a valid DMC bank/packaged-project
   fixture, and is not run through the codec or full validation. Do not cite it
   as a hardware-valid “largest permitted DMC bank layout” without that caveat.
   The standard fixture's 2033 bytes satisfy 16L+1 (2033 = 16·127+1; 4×2033 =
   8,132).
2. **N2 — Monitor “meters/scopes” are projections, not audio meters:** The
   compiled-timeline 64-bin activity density (`playback.rs:455-480`) and
   per-channel non-empty row percentage (`app.rs:1416-1455`) are clearly labeled
   in the UI as not live audio waveforms/levels. T5’s “monitor meters” should be
   read as a foundation/projection, not live output monitoring; no audio callback
   change or live-meter verification is claimed or present.
3. **N3 — Validation worker evidence and NFR-UI-003 wording:** Domain validation
   and stale-result discard are real and tested (`validation.rs:31-45`,
   `174-216`; `m4_completion.rs:435-515`), and no GUI hardware-rule tables were
   found. However, `editor.snapshot()` clones the project/assets on the GUI thread
   before submitting the worker (`validation.rs:137`; same pattern in
   `mock_export.rs:243`), there is no cancellation control/API (in-flight work
   finishes and is discarded if stale), and progress is limited to pending/status
   labels. NFR-UI-003’s progress/cancellation language is not fully evidenced.
   `ValidationJobResult.outcome: Result<…, String>` has an unreachable `Err` arm
   because `run_validation_job` always returns `Ok`.
4. **N4 — Native/IME/screen-reader and audible stuck-note limits:** No native OS
   window-manager focus-loss/window-deactivation/dock-drag test, no native
   Dvorak/AZERTY/IME run, and no manual screen-reader workflow was executed here.
   The focus-loss tests are headless kittest/egui event-path tests. There is no
   note-preview/sounding-note path, so `held_physical_keys`/`handle_focus_lost`
   clear state but do not prove absence of audible stuck notes. These are
   disclosed in progress §10 and remain open external/platform verification.
5. **N5 — A3 test naming/coverage gaps:** `failure_injection_matrix_preserves_project_and_recovery_state`
   does not inspect autosave/recovery state despite its name; it verifies
   project/revision/saved_revision/assets/diagnostics. Mock-export/validation
   stale-session (`session_id`) replacement is not directly tested (edit revision
   stale paths are); background open/save failure paths are covered by Block 2
   tests rather than this matrix. Source review confirms mock export performs no
   file I/O and explicitly leaves production export/recovery to Phase 8.
6. **N6 — Modal/global input routing and smaller UI gaps:** `handle_global_shortcuts`
   (`app.rs:461-500`) returns early for command palette/settings/job center but
   not for `show_monitor` or the new-project/open/recovery/delete-pattern
   confirmation modals; global shortcuts can therefore alter application state
   behind those modals. The toolbar Undo/Redo path (`app.rs:1890-1910`) manually
   syncs tracker/piano roll but not `arrangement` (the next Arrangement render
   calls `sync_to_project`, so this is currently benign). `PanicSilence`
   shortcut/menu path is untested in the GUI (engine command tests exist).
   Settings device Apply only replaces the opener and releases the mock
   controller in test; real CPAL device reopen, asynchronous old-stream teardown
   racing a new open, and device-selection behavior are not verified. The
   job-center modal is status-only (no cancel/retry/progress action).
7. **N7 — Test coverage/artifacts observations:** `m4_completion` does not click
   the File/Edit/Transport/View menu items, assert settings shortcut list
   contents, or assert job-center per-job status rows; the palette test bypasses
   keyboard input (see F2). In the tracker workflow test, unmodified `E` is
   followed by a manual `tracker.entry = None` (`m4_completion.rs:194-199`) to
   clear a text-entry side effect before testing Ctrl+E; this is a test
   workaround, not a demonstrated bug, but the keyboard test is not fully pure
   keyboard-only in that one step. No debug prints/artifacts were found in
   production source (`println!` is only in the responsiveness test; tests contain
   normal `unwrap`s). The guarded `expect(...)` calls in playback are internal
   invariants, not user-input paths.
8. **N8 — Toolchain and gates:** Repository pins Rust 1.100.1 but host ran
   1.101.0 without `rustup`; pinned-toolchain reproducibility is unverified.
   Dependency/license/advisory gates (`cargo deny`, project license) were not run
   or changed; no new dependency was added. `docs/16-api-contracts.md` remains
   proposed/provisional; new GUI-local public types (`AppMode`, `ShortcutRouter`,
   `ValidationManager`, `MockExportManager`, etc.) are prototype surfaces and do
   not freeze a shared contract.
9. **N9 — Documentation wording:** Progress §10.2/§10.3 and README’s M4 update mark
   T1–T6/A1–A3 “MET for implemented deterministic/measured scope.” The
   qualifiers are appropriate in places, but they should not be read as meeting
   the original native/reference-hardware/driver/export wording. In particular:
   A1 native focus/IME/screen-reader tests remain unexecuted; A2 reference
   hardware/gate baseline and full docs/04 fixture workload remain unexecuted;
   T5 monitor meters are projections; §10.1’s pattern-list virtualization statement
   is inaccurate until F1 is removed.

## 6. Architectural/boundary inspection

- **No GUI hardware-rule duplication found:** `validation.rs` consumes domain
  validation/static-hardware/effect-registry APIs; `mock_export.rs` uses
  `nes_domain::validate_integrity`; GUI code contains no timer/period/channel
  rule tables. New `CompileSummary.activity_bins`/`output_activity_scope` derive
  from compiled `Timeline` operations, not APU tables. All mutations continue
  through `EditorState`/`DomainCommand`; clipboard and assignment paths use
  `DomainCommand` (`Batch`/`Set*`), not a GUI-local musical model.
- **No `crates/nes-*` or M1–M3 change:** verified by `git status`/`git diff`;
  no accepted record/fixture was modified.
- **No public format/dependency change:** `Cargo.toml`/`Cargo.lock` unchanged;
  no new third-party dependency; Project JSON v2 untouched.
- **No unsafe code / no debug artifacts:** new sources retain the crate’s
  `#![forbid(unsafe_code)]`; no `dbg!`/`todo!`/`unimplemented!`/production
  `println!` found. Guarded invariants in `playback.rs` are not user-controlled
  panics.
- **Thread ownership/staleness:** `BackgroundSlot` remains bounded single-flight
  plus one queued newest request; validation/mock export use session/revision
  checks and drop stale results; mock export performs no I/O. New device
  configuration changes reset state and release asynchronously, but real
  teardown/open race behavior is unverified (N6). No unbounded queue or thread
  creation found; `MockExportManager::with_delay`'s sleep is test-only.

## 7. Verdict and status statement

**Advisory verdict: FAIL (advisory) for the completion slice as verified.**
The required fmt/check/clippy/workspace-test/doc/release/real-device commands
all pass, test counts reproduce exactly (481/0/7 workspace; 92/0/1 focused
release; 1/0 real-device PulseAudio), and no accepted M1–M3 or `nes-*` source
regression was found. However, must-fix F1 (Arrangement per-pattern widget
creation/test masking and the associated virtualization evidence overstatement)
and F2 (command palette advertised keyboard behavior not implemented) should be
remediated before the completion slice is offered for owner acceptance.
Non-blocking N1–N9 record fixture/evidence scope, native-platform gaps,
projection/validation limits, and toolchain/gate limitations.

**This review does not accept, close, or otherwise change Milestone 4.**
Mandatory Milestone 4 remains **IN PROGRESS / NOT ACCEPTED**; owner acceptance is
a separate decision and is not implied by any passing test or by this advisory
review. Phase 0 remains **NOT EXITED**; ADR-004 (egui/eframe/egui_dock),
ADR-006 (APU), the dependency/license/advisory gate, FamiStudio/provenance and
human license decisions, production driver/ABI approval, strict target-driver
parity, physical NES/analog validation, and real exporter recovery/production
export (Phase 8) all remain open/unverified. No physical/sound-card device
matrix claim is made; the PulseAudio run is explicit host-specific evidence only.

## 8. Remediation re-review (2026-12-28)

**Current snapshot review scope:** Re-verification of the orchestrator's
remediation for F1 and F2 on the same uncommitted working tree based on
`da12e61`. No implementation, fixture, manifest, lockfile, or accepted milestone
record was modified by this re-review; this QA report is the only file changed.
The remediation touched `crates/chipcomposer-gui/src/app.rs` and
`crates/chipcomposer-gui/src/arrangement.rs`, the new/modified GUI tests
(`tests/m4_completion.rs`, `tests/responsiveness.rs`), and documentation
(`docs/implementation/milestone-4-progress.md` §10.1/§10.3/§10.4/§10.6 and
`docs/implementation/README.md`). Protected paths remain unchanged: no
`crates/nes-*`, M1–M3 record/fixture, `Cargo.toml`, `Cargo.lock`, CI, `deny.toml`,
`rust-toolchain.toml`, or numbered specification edits. Host/toolchain is
unchanged: system Rust/Cargo **1.101.0**, while `rust-toolchain.toml` still pins
**1.100.1** and `rustup` is unavailable.

### 8.1 F1 re-verification — RESOLVED

**Remediation inspected:**

- **Virtualized Arrangement assignment picker:** `show_arrangement_panel`
  (`app.rs:2648-2734`) builds `compatible_patterns` for the selected channel;
  `<= 6` patterns keeps the inline picker, while `> 6` renders a bounded
  `egui::ScrollArea::vertical().max_height(140.0).show_rows(..., row_height=20.0,
  compatible_patterns.len(), ...)`. Each visible row allocates one row height
  and creates one `selectable_label`; non-visible patterns are not instantiated.
  A separate bounded `Clear cell` button is retained below the picker.
- **Cached Arrangement summaries:** `ArrangementState` now owns private
  `use_counts_key: Option<ArrangementCacheKey>` / `use_counts: Arc<BTreeMap<...>>`
  and `occurrences_key` / `occurrences: Arc<(usize, Vec<PatternOccurrence>)>`
  (`arrangement.rs:16-34`). `ArrangementCacheKey` is
  `(session_id, revision)`; occurrence key additionally includes `PatternId` and
  `limit`. `pattern_use_counts_snapshot` (`arrangement.rs:69-84`) and
  `pattern_occurrences_snapshot` (`:87-108`) recompute only when the key
  changes; `reset_for_open` (`:54-62`) clears both. `show_arrangement_panel`
  reads `editor.session_id()` and `editor.revision()` once per frame
  (`app.rs:2387-2388`) and passes them to both cache calls
  (`app.rs:2576-2582`, `2980-2981`). Cache invalidation is sound: every
  DomainSession apply/undo/redo assigns `revision = before + 1`
  (`crates/nes-domain/src/session.rs:274`, `295-297`, `352-366`), and
  New/Open/Recovery increment `session_id` (or explicitly reset the arrangement
  state), so a changed project cannot reuse counts/occurrences from an older
  project state. Cache entries are bounded to one map and one occurrence list.
- **Visible order timeline computation:** `show_arrangement_panel` uses
  `arrangement::section_totals(song, section)` for the section header
  (`app.rs:2435`) and `arrangement::order_timeline_row(song, section,
  order_index)` inside the virtualized order-matrix closure (`app.rs:2478-2486`);
  `arrangement.rs:177-209` computes only one handled row, and `:212-222` computes
  rows/measures in one traversal. No full 65,536-entry `order_timeline` Vec is
  allocated per frame by the panel. The public `order_timeline` helper remains
  for consumers/tests.
- **Samples mode:** `show_samples_mode` (`app.rs:1146-1214`) now renders the
  sample list through `ScrollArea::vertical().max_height(...).show_rows(ui,
  row_height, project.samples.len(), ...)`; only visible records create their
  label/variant widgets. Multi-variant samples show the first variant plus a
  “plus N more variant(s)” suffix (small display summary, not a data loss:
  variants remain in `project.samples`).
- **Tests strengthened:** `tests/responsiveness.rs:194-212` counts
  arrangement assignment controls (`Role::Button`, label starting `#` and not
  containing `[`) and asserts `> 0 && < 32` for 4,092 compatible patterns,
  plus total accessibility nodes `< 1500`; `:225-238` switches to Samples mode
  and asserts `0 < nodes < 400`; `:239-252` switches to Instruments mode and
  asserts `0 < controls <= 32` for the fixture. Stress printed output now shows
  `assignment_controls=8`, `a11y_nodes=630`.
- **No hidden panic/borrow defect found in the remediation:** cache Arc clones
  are read-only; mutable `arrangement.selected_pattern` updates occur after the
  cache values are cloned/owned; `order_timeline_row` returns `None` for
  `order_index >= section.orders.len()` before iteration; `show_rows` ranges are
  bounded by the provided lengths; no new `unwrap`/`expect` on user data or
  project state was introduced. No new debug prints or unsafe code.

**Independent release measurement on the remediated snapshot** (exact command in
§8.3; a repeat run also passed while another cargo test held a build lock):

- Standard fixture: `load=615.652µs save=992.028µs p95_frame=1.508995ms tracker_cells=100/1280`.
- Stress fixture: `p95_frame=2.04859ms tracker_cells=100/20480 order_rows=2/65536 note_widgets=20 assignment_controls=8 a11y_nodes=630`.
- Three additional standalone release runs: standard p95 1.468–3.383 ms (load
  0.649–0.818 ms, save 0.924–1.290 ms), stress p95 2.071–3.411 ms; node/control
  counts identical (8 assignment controls, 630 a11y nodes). Wall-clock variation
  is host/load dependent; all values remain well below the 16.7 ms gate.

**Residual non-blocking notes for F1:** `order_timeline_row` and
`section_totals` still perform bounded linear scans over the order list per
visible row/frame (no 65,536-element allocation), `compatible_patterns` and
`filtered_patterns` still allocate filtered reference Vecs per frame, and the
one-time cache fill for a new revision scans all orders/cells on the GUI thread.
Instruments mode remains a 32-instrument-fixture scope (it still creates one
control per project instrument; a max-1,024-instrument fixture is not exercised);
`docs/implementation/milestone-4-progress.md` §10.1/§10.3 now explicitly disclose
the 32-instrument scope and structural-fixture limits. The diagnostics list
remains a non-virtualized `ScrollArea` (not exercised as a dense stress path),
which can be reviewed separately if large diagnostic sets become a target. None
of these is a per-event/per-pattern widget loop in the tested stress fixture and
none is a must-fix for the documented scope.

### 8.2 F2 re-verification — RESOLVED

**Remediation inspected:**

- **Keyboard focus on open:** `ShortcutAction::CommandPalette`
  (`app.rs:543-548`) now sets `command_palette_focus_requested = true`,
  `command_palette_selection = 0`, and clears the query. The palette renders the
  query field with stable `Id` `command_palette_query_id()` and calls
  `query_response.request_focus()` while the flag is set; the flag is cleared
  after the modal frame (`app.rs:1687-1792`).
- **Filtering and keyboard selection:** `query_response.changed()` resets the
  selected index to `0`; matches are deterministically ordered from the shortcut
  bindings plus two palette commands, capped at 14; while the query field has
  focus, ArrowDown increments the clamped selection and ArrowUp decrements it
  (`app.rs:1730-1765`); Enter executes `matches[selection]` when the query has
  focus or just lost focus (`:1775-1779`); `selection` is clamped to
  `max_index` before indexing (`:1750-1751`), and the empty-matches branch never
  indexes (`:1746-1748`). Clicking any match still runs it, and palette help
  text now states “Up/Down selects a match; Enter runs it; click also runs;
  Escape closes.” (`:1721-1723`).
- **State lifecycle/closure:** closing via modal close/Escape resets
  `show_command_palette` and selection; clicking/Enter executes the selected
  command after closing; `command_palette_selection` and
  `command_palette_query` are reset on the next open. No panic or stale index
  found.
- **Modal shortcut blocking:** `handle_global_shortcuts` (`app.rs:467-478`)
  returns while command palette, settings, job center, monitor, or any of the
  four confirmation modal flags are active
  (`pending_new_project_confirmation`, `pending_open_confirmation`,
  `pending_recovery_confirmation`, `pending_delete_pattern`). The new test
  verifies Ctrl+Num1 and Ctrl+J while the monitor modal is open do not alter
  mode or open job center (`tests/m4_completion.rs:401-409`, within the
  keyboard-palette/monitor test `:308-420`).
- **Tests:** `tests/m4_completion.rs:324-352` now drives
  shortcut → focused query → Text event → Enter, shortcut → focused query →
  ArrowDown → Enter (selecting a different mode), plus the existing mouse-click
  path; the new monitor-behind-shortcuts assertions are in the same test. The
  test passed in both debug and release.

**No new must-fix defect was found in F2 or the shortcut-blocking change.**

### 8.3 Re-run commands and exact results on the remediated snapshot

| Command | Exit | Result |
|---|---:|---|
| `cargo fmt --all -- --check` | 0 | **PASS**. |
| `cargo check --workspace --locked` | 0 | **PASS**. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 481 passed, 0 failed, 7 ignored** (same test-count total as pre-remediation; new assertions are inside existing tests; same seven ignored host/regeneration targets). |
| `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| Focused release command: `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test block3_editing --test device_recovery --test editor_flow --test gui_kittest --test m4_completion --test new_project --test piano_roll --test playback_flow --test responsiveness -- --nocapture` | 0 | **PASS — 92 passed, 0 failed, 1 ignored** (real-device test). |
| `cargo test -p chipcomposer-gui --locked --release --test responsiveness -- --nocapture` (three repeat runs) | 0 | **PASS** — stress p95 2.071/2.215/3.411 ms, standard p95 1.468/1.476/3.383 ms; repeated `assignment_controls=8`, `a11y_nodes=630`. |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS on explicit host PulseAudio device (remediated tree):** 48000 Hz / 2 ch / F32; position advanced `95454 -> 801818`; playing seek target `500000` acknowledged and advanced to `820909`; replacement snapshot advanced to `19090`; `xruns Some(0)`, `callback errors Some(0)`, `queue overflows Some(0)`. Host-specific evidence only; not a physical/sound-card matrix. |

Documentation checks: `docs/implementation/milestone-4-progress.md` §10.1/§10.3/
§10.4/§10.6 and `docs/implementation/README.md` now reflect the virtualized
picker, Samples virtualization, cached summaries, palette keyboard flow, modal
shortcut blocking, and measured host values. The previously overstated claims
are corrected: §10.1 now explicitly calls the stress fixture a UI-structural
workload with synthetic DMC hashes/overlapping placements and no package assets,
states the 10-minute audio workload is outside this GUI test, and scopes
Instruments mode to the 32-instrument fixture; §10.3 A2 carries the same limits
and does not claim an approved reference-hardware baseline.

### 8.4 Residual non-blocking limitations (accurately disclosed)

- **Native platform testing remains open:** no native OS window-manager
  focus-loss/window-deactivation/dock-drag test, no native Dvorak/AZERTY/IME
  case, and no NVDA/VoiceOver/Orca manual screen-reader workflow was executed.
  There is still no sounding note-preview path; held-key/entry clearing is a
  deterministic state guard. These are disclosed in progress §10.1/§10.3.
- **Performance evidence remains host-only:** no approved reference-hardware
  10-run baseline; 10-minute rendered-audio workload is outside the UI fixture
  test; Instruments mode is only exercised with 32 instruments; `cargo deny`/
  license gate and pinned 1.100.1 toolchain were not run here. Docs now disclose
  the fixture/scope limits rather than overstating them.
- **Monitor/validation scope:** monitor scopes/meters remain compiled-timeline
  and project-pattern activity projections, explicitly not live audio meters;
  validation snapshots are cloned on the GUI thread before the bounded worker
  and there is no cancellation control (now explicitly noted in T5 limitations);
  device-selection Apply is mock-verified for controller release, not real CPAL
  re-open/teardown race behavior.
- **A3/export and gates:** the mock-export seam writes no artifacts and still
  leaves real exporter failure recovery to Phase 8; failure-matrix/recovery
  naming and stale-session evidence gaps from the initial review remain
  non-blocking observations. M4 tasks/criteria evidence remains “MET for
  deterministic/measured scope,” not a claim of native/reference-hardware/
  production-driver/export parity.
- **Carry-forward design observations:** diagnostics remain a non-virtualized
  list; `Instruments` mode is O(project instruments) (current fixture scope 32);
  residual per-frame order-list scans remain allocation-free but linear; virtualized
  Arrangement/Samples click behavior is not specifically clicked in the stress
  test (widget counts and existing UI flows pass). None is a must-fix on the
  documented scope.

### 8.5 Final advisory verdict for the current snapshot

**PASS WITH FINDINGS (advisory).** F1 and F2 are resolved in source and
independently reproduced by release tests: the Arrangement pattern picker and
Samples mode are bounded, arrangement summaries are session/revision-cached with
sound invalidation, visible order rows avoid the full 65,536-row allocation, and
the command palette supports focus, Up/Down selection, Enter, click, and modal
shortcut blocking. Commands reproduce exactly (`481 passed / 0 failed / 7
ignored` workspace; `92 passed / 0 failed / 1 ignored` focused release;
`1 passed` explicit-host PulseAudio; fmt/check/clippy/doc pass), with no new
must-fix defect and no M1–M3/`crates/nes-*`/format/dependency regression.

**This re-review does not accept, close, or otherwise change Milestone 4.**
Mandatory Milestone 4 remains **IN PROGRESS / NOT ACCEPTED**; owner acceptance is
a separate decision and is not implied by any passing test or by this advisory
verdict. Phase 0 remains **NOT EXITED**; ADR-004 (egui/eframe/egui_dock),
ADR-006 (APU), the dependency/license/advisory gate, FamiStudio/provenance and
human license decisions, production driver/ABI approval, strict target-driver
parity, physical NES/analog validation, and real exporter recovery/production
export (Phase 8) all remain open/unverified.
