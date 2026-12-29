# Mandatory Milestone 4 Block 3 — Independent QA Verification

> **Current snapshot (Block 3 remediation, 2026-12-28): focused verdict
> PASS WITH FINDINGS — see §7.** Sections 1–6 retain the prior FAIL
> verification history.

- **Verification date:** 2026-12-28
- **Repository state verified:** `HEAD = da12e61f7ea0acd98224d276f3dcd6bd90911f7fac67916b64b0a138efe2ad07`,
  dirty working tree containing the uncommitted Block 3 slice. Unlike the
  earlier Block 2 verification (`bfef832…`), Blocks 1–2 are committed in this
  HEAD; the working tree changes are only the Block 3 files listed below.
- **Toolchain / environment:** host `cargo 1.101.0` / `rustc 1.101.0` (Arch)
  vs repository pin `1.100.1` in `rust-toolchain.toml`; all commands used
  `--locked`. This environment limitation is unchanged.
- **Scope and boundaries:** focused independent QA of M4 Block 3 (arrangement
  and complete musical editing) only. No production code, tests, fixtures,
  manifests, lockfile, accepted M1–M3 records/fixtures, Block 2 QA report,
  `milestone-4-independent-qa.md`, or existing implementation records were
  modified. No staging, commit, or push occurred. No broad M4 audit or M1–M3
  reopening was performed. Only this report was created.

## 1. Evidence snapshot (SHA-256 before/after validation)

Hashes were identical before and after all validation commands.

| File | SHA-256 |
|---|---|
| `crates/chipcomposer-gui/src/arrangement.rs` (new) | `09e377effd504f13e47a9a9446af0b84ce00d39140fde16b35ddc45752b47fff` |
| `crates/chipcomposer-gui/src/clipboard.rs` (new) | `44f56c0f1f8a360f72e65a1f5d99e01be4d533c4ad43ab85758f35296efd8ba2` |
| `crates/chipcomposer-gui/src/app.rs` | `20b14ab748d0cd4b06b17ad011ee77b0432d3a441a6e95d31ff80b8b73a62987` |
| `crates/chipcomposer-gui/src/tracker.rs` | `87e0bd973ddced604ebee85bf768c0c7f7e8ac60d977bfe18fdca75c1b5c5ad8` |
| `crates/chipcomposer-gui/src/piano_roll.rs` | `281b8c625b57553e2018fe205a2df0152cc0741acea80c07ada5393647ca4f3a` |
| `crates/chipcomposer-gui/src/lib.rs` | `547a48b912b7dd51c14fcd15f6455e0060917f943999a07346e3b05b9d106638` |
| `crates/chipcomposer-gui/tests/block3_editing.rs` (new, 12 tests) | `ed0cafb0358957c3a65d5ed8e3586fe7c81c4aadafcaa8cf775a9dd9cf06d4e6` |
| `docs/implementation/milestone-4-progress.md` | `97266f6f369b043ed00eb2dc22b0430fd9125b30adf4aa24fbbd09a57e78154b` |
| `docs/implementation/README.md` | `91b82da8f3c8524994a782077ed2263a97e0ec8b6c510540a915b76ec331aed5` |
| `docs/implementation/milestone-4-independent-qa.md` (untouched) | `aa56aa8d24eeb43340662ce61cdbddafe175f6a5143ffbb37180e8bead7db64e` |
| `docs/implementation/milestone-4-block-2-independent-qa.md` (untouched) | `a38ca12819407bf6735afa64d3f933f64eccb6299876f6428cdc1956be104d8d` |

Unchanged Block 1/2 source hashes confirmed: `background.rs`
`04a59049…`, `autosave.rs` `e680580a…`, `project_io.rs` `1d23491f…`,
`playback.rs` `67e756dc…`, `editor.rs` `c88ad056…`, `main.rs` `37b373f9…`,
`new_project.rs` `cae16621…`, `tests/autosave_recovery.rs` `ad062e32…`,
`tests/device_recovery.rs` `644c81d8…`, `tests/gui_kittest.rs` `a9e5c7bd…`,
`tests/playback_flow.rs` `ee12636e…`, `tests/new_project.rs` `0c444a5a…`.

## 2. Validation commands and exact results

| # | Command (exact) | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | 0 | **PASS**. |
| 2 | `cargo check --workspace --locked` | 0 | **PASS**. |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS**. |
| 4 | `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 468 passed, 0 failed, 7 ignored.** GUI targets 87 (`block3_editing` 12, `autosave_recovery` 12, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `piano_roll` 6, `playback_flow` 12 pass + 1 ignored real-device, `tracker_model` 4, `workspace_layout` 2, lib unit 2); `nes-apu` 104; `nes-audio-output` 53 + 2 ignored; `nes-domain` 144 + 1 ignored; `nes-engine` 64 + 3 ignored; `nes-hardware` 16. |
| 5 | `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| 6 | `cargo test -p chipcomposer-gui --locked --release --test block3_editing --test gui_kittest --test piano_roll --test playback_flow --test autosave_recovery --test new_project` | 0 | **PASS — 55 passed, 0 failed, 1 ignored** (`block3_editing` 12, `gui_kittest` 7, `piano_roll` 6, `playback_flow` 12 + 1 ignored, `autosave_recovery` 12, `new_project` 6). |

Counts match `milestone-4-progress.md` §9.4 exactly. Physical device tests were
not required for this slice and were not run.

## 3. Coverage mapping

### A) Arrangement editor using canonical project data

| Requirement | Implementation / evidence |
|---|---|
| Measures/beats/timeline display | `arrangement.rs:47-129` computes cumulative span/measures from canonical `Song.timing.rows_per_beat` and `OrderRow.row_count`; Arrangement UI label and order labels (`app.rs:1234-1299`); tested in `arrangement_timeline_pattern_reuse_empty_and_persistence` and UI test. |
| Multi-channel order matrix and pattern assignment/channel identification | Five-channel cells with `order_cell_label` (pattern id/name or `(missing pattern)`/`---`) and channel short codes (`app.rs:1309-1337`); UI test asserts all five channel labels. |
| Navigate positions/patterns; selection sync to Piano Roll/Tracker/Inspector | `SelectionRequest`/`apply_selection_request` (`app.rs:1108-1155`) and occurrence buttons (`app.rs:1361-1391`) update shared `TrackerState` selection; UI test asserts selected order/channel/pattern and pattern occurrence navigation. |
| Existing domain assignment operations | Uses `SetOrderPattern`, `CreateOrderRow`, `DeleteOrderRow`, `SetOrderRowCount`, `CreateSection`, `SetSectionName`, `DeleteSection`, `CreateSong` through `EditorState::apply` (`app.rs:1556-1667`, `1433-1450`). No parallel song model (`arrangement.rs` only projects canonical data). |
| Selected/current-playback visual feedback | Selected order/channel labels and selected pattern summary; transport/cycle/progress bar when compiled summary matches selected song (`app.rs:1247-1271, 1746-1763`). Exact order/row playhead highlight is not implemented and is documented as a limitation in progress §9.5. |
| Safe empty projects/missing patterns/invalid references | Missing pattern label handled; empty pattern/unused pattern display; no-song/no-section/no-order UI branches. **But see F1 for empty order list crash.** |

### B) Pattern management

| Requirement | Implementation / evidence |
|---|---|
| Browse by channel; create/rename/identify | Pattern browser filter by channel (`app.rs:1671-1717`), label with ID/name/channel/rows/note count/used cells/uses (`arrangement.rs:191-204`); create/rename/resize/duplicate actions via existing domain commands. |
| Assign to arrangement positions; reuse without duplicating content | `SetOrderPattern` only stores `PatternId`; `pattern_occurrences` counts cells; test asserts pattern count unchanged after second assignment and occurrence count 2 across save/reopen. |
| Occurrence navigation | Occurrence buttons select order/channel/song/section; test navigates occurrence. |
| Prevent accidental loss on assignment/delete | Referenced pattern delete rejected by domain; UI disables delete for used patterns and requires a confirmation modal for unused delete (`app.rs:1393-1399, 1765-1822`); UI test cancel/confirm/undo; test verifies referenced delete fails preserving snapshot/revision. |
| Unused/empty patterns; stable IDs | Empty/unused patterns displayed; IDs preserved through save/reopen; test verifies `(id, name, rows)` equal. |
| No new Project JSON v2 semantics/format | No `nes-domain` changes; uses existing commands/persistence; save/reopen tests compare canonical project. |

### C) Musical navigation

| Requirement | Implementation / evidence |
|---|---|
| Coherent Arrangement/Piano Roll/Tracker/Inspector selection | Shared `TrackerSelection` and `selected_channel_pattern`; Arrangement selection updates tracker (`apply_selection_request`) and Piano Roll/Inspector read the same selected pattern/row. UI tests cover Arrangement → context and occurrence navigation. |
| Pattern/channel identity preserved | Selection requests carry song/section/order/channel; pattern identity resolved through canonical project. `PianoRollState::sync_to_project` clears note selection when active pattern changes/invalidates. |
| Playback position reflected | Arrangement transport/cycle/progress display; playback structural-change test verifies recompilation/invalidation. |
| Edits update all occurrences | Pattern edits target canonical pattern; occurrence list computes from live `Project`; reuse test keeps one pattern ID. |
| Selection valid after undo/redo/reload | Tracker/Piano Roll sync on panel render and after `apply_commands`; replacement/recovery reset clears clipboard/arrangement selection; tests cover undo/redo persistence and New Project reset. **Range anchor is not cleared by arrangement selection (see N1).** |
| Keyboard navigation for principal operations | Existing arrows/Tab/Enter/Delete undo/redo; Block 3 adds Shift+Arrow row range and Ctrl+C/X/V (`tracker.rs:504-525, 620-690`); tests exercise Ctrl+C/X/V and Delete/Enter; note native focus/IME matrix remains open per progress §9.5. |
| No unnecessary panel proliferation | Uses existing five panels; no new panel added. |

### D) Clipboard

| Requirement | Implementation / evidence |
|---|---|
| Copy/cut/paste through domain transactions | `clipboard.rs` plans `SetNote`/`SetInstrument`/`SetVolume`/`SetEffect` commands wrapped in one `Batch`; tracker/Piano Roll call `editor.apply`. |
| Preserve pitch/timing/duration/data | Row copy preserves note/instrument/volume/ordered effects; note-block copy sets trailing stop for explicit stop or derived next-note boundary; tests cover event preservation and note duration `0..8` → pasted block `16..24`. **Pattern-end note block duration is not preserved — see F2.** |
| Selection boundaries/destination offsets | Inclusive range validation, destination end check, offset paste tested (rows 8..10 → row 32); TODO stale range anchor observation N1. |
| Prevent cross-channel/incompatible transforms | `plan_paste` rejects channel mismatch with explicit error; test verifies no mutation/revision change. |
| Undo/redo atomic | Single `Batch`; tests undo/redo paste/cut and verify destination effects restore; domain Batch failure atomic test. |
| Safe instrument/pattern refs | Missing destination pattern error; missing instrument reference rejected before planning; test checks `InstrumentId(999)` rejection and success when removed. |
| No partial mutation / useful feedback | Errors reported through `editor.report_ui_error`; out-of-range/overflow/cross-channel tests assert project and revision unchanged; empty/unsupported errors explicit. |
| Clipboard persistence | App-level in-memory clipboard only; cleared on New/Open/recovery; not project data (documented §9.5). |

### E) Effect-column editing

| Requirement | Implementation / evidence |
|---|---|
| Display effects/values clearly | Tracker selected effect column display; Inspector lists every effect at selected row with column + formatted token (`app.rs:1885-1908`); UI test sets/edits/removes. |
| Insert/modify/remove through `SetEffect` | Tracker text/Del, Inspector Set/Remove all build `DomainCommand::SetEffect`; no direct mutation. |
| Ordering/semantics | Domain stores/sorts effects by column; tests verify columns `[0,2]` ordering, edit/remove, undo/redo and save/reopen equality. |
| Validation through domain; no duplicated rules | GUI parses tokens but channel support/operand shape validation is performed by `EditorState::apply`/domain registry; tests assert noise + `pitch.slide_up` and word operand rejection are atomic with project/revision unchanged. |
| Save/reopen/undo/redo | Effect persistence test saves/reopens and compares rows; UI/tracker edits undo tested. |
| Clear feedback/no Strict/export claims | Domain error surfaces as editor error status (`StatusKind::Error`) and producer diagnostics; app states Composer prototype and no Strict Target/production driver claim; progress §9.5 keeps Strict/export gates open. |

### Integration / Block 2 preservation

- Autosave/recovery preserves arrangement/pattern edits (`autosave_and_recovery_preserve_arrangement_and_pattern_edits`).
- Compile/playback after arrangement structural changes recompiles/replaces snapshot generation-safely (`compile_and_playback_remain_valid_after_arrangement_structure_changes`).
- New Project clears stale arrangement selection/clipboard/playback and resolves valid new selection (`new_project_replacement_clears_stale_arrangement_selection_clipboard_and_playback`).
- Existing `new_project`, `piano_roll`, `playback_flow`, `editor_flow`, `autosave_recovery`, `device_recovery`, `gui_kittest`, domain/engine/APU/audio-output tests all pass; Block 2 source hashes unchanged.

## 4. Findings

### 4.1 Must-fix defects

**F1 — Deleting the last order row in a section panics `TrackerState::sync_to_project`.**
- Location: `crates/chipcomposer-gui/src/tracker.rs:233-238`; exposed by
  Arrangement UI `Delete selected order row` (`app.rs:1631-1637`) through
  `apply_commands` (`app.rs:1165-1170`).
- Defect: `sync_to_project` computes `order_index` with
  `selection.order.filter(...).unwrap_or(0)` and then unconditionally indexes
  `&section.orders[order_index as usize]`. When a section has zero order rows
  after a successful `DeleteOrderRow` (domain validation only emits the
  warning `DOMAIN-SECTION-ORDERS-EMPTY`, not an error — `nes-domain/src/validation.rs:1196-1204`),
  the indexing panics. On the default new project (one 64-row order, no loops)
  clicking "Delete selected order row" succeeds in the domain and then panics
  during `apply_commands` → `tracker.sync_to_project`; undo/redo or any later
  sync with an empty order list has the same hazard. This violates Block 3
  requirement A (safe empty projects) and C (valid selection after edits).
- Required remediation: handle `section.orders.is_empty()` early in
  `sync_to_project` (clear order/row/range and choose a safe channel/field, or
  similarly preserve a valid section with no order) and add a deterministic
  test deleting the only order row and syncing/undo/redo without panic.

**F2 — Piano-roll note-block clipboard does not preserve duration for a note that runs to the source pattern end.**
- Location: `crates/chipcomposer-gui/src/clipboard.rs:249-257` (end-stop
  derivation) and `clipboard.rs:429-441` (paste end-stop insertion);
  `piano_roll.rs:891-895` sets a final note block's `end_row` to
  `pattern.row_count`.
- Defect: `copy_note_block` only sets `end_stop` when
  `block.end_row < pattern.row_count`; for a final note block ending at the
  pattern end it stores `end_stop = None`. `plan_paste` therefore emits no
  stop at `dest_start_row + span_rows`. Copying e.g. a note at row 16 that
  sounds to row 64 (`span_rows = 48`) and pasting at row 0 clears destination
  rows 0..47 and writes the note at row 0, but with no stop at row 48 the
  derived block continues to the next note event or pattern end (duration 64
  or other value instead of 48). The test
  `piano_roll_clipboard_preserves_note_duration_and_uses_undo_redo` covers a
  note ending at a following non-stop note (where `end_stop` becomes `Cut`),
  not the pattern-end case. This violates requirement D (preserve duration).
- Required remediation: represent the source block duration/end explicitly
  (e.g., emit an explicit `Cut` at destination end when `dest_start + span <
  dest_pattern.row_count`, including source blocks ending at pattern end) and
  add a regression test for pattern-end note copy/paste at an earlier offset.

### 4.2 Non-blocking observations, documentation/test gaps, limitations

1. **Stale range-selection anchor across Arrangement/diagnostic navigation.**
   `apply_selection_request` (`app.rs:1108-1155`) and
   `select_pattern_occurrence` (`tracker.rs:1690-1720`) set song/section/
   order/channel/row but do not reset `TrackerState::selection_anchor_row`.
   If a tracker Shift+Arrow row range was active and the user then clicks an
   Arrangement cell/occurrence (or diagnostic navigation), `selected_row_range`
   (`tracker.rs:352-359`) can still span from the old anchor to the new row,
   so clipboard copy/cut/paste acts on an unintended range. Not covered by
   tests; recommend clearing the anchor on all cross-panel selection changes.
2. **Progress §9.3 test-description overstatement.** It says the pattern test
   covers "rename/duplicate/undo/redo/stable references", but
   `block3_editing.rs` never invokes `DomainCommand::DuplicatePattern` (nor
   `ResizePattern`); GUI duplicate/resize buttons exist but have no Block 3
   regression test. `CreateSong`/`DeleteSection` UI paths also have no
   dedicated Block 3 test (only `CreateSection`/`SetSectionName`/
   `CreateOrderRow`/`SetOrderRowCount`/`DeleteOrderRow` are exercised). This is
   a documentation/test-coverage accuracy issue, not an acceptance claim.
3. **Progress §9.2 wording.** It lists `SetSongName (available domain)` among
   reused commands; the GUI never issues `SetSongName` (only `CreateSong`).
   Minor wording.
4. **Pattern browser label wording.** `pattern_browser_label` labels
   `pattern_nonempty_rows` as "used cells" and separately reports "uses"
   (assignment-cell count), which is confusing versus progress §9.1's
   "nonempty rows" and "assignment-cell count".
5. **Effect/tracker and clipboard practical scope (documented in §9.5):**
   effects UI exposes columns 0..=3 while domain accepts arbitrary `u8`;
   tracker effect-column switching is via buttons (no keyboard shortcut for
   changing effect column); clipboard is one in-memory slot cleared on
   New/Open/recovery and not persisted; exact timeline-to-order playhead
   highlighting is absent because compiled timelines expose no per-order
   markers; native focus/IME/stuck-note and M4 A1–A3 gates remain open.
6. **Playback progress heuristic.** Arrangement progress uses
   `position_cycle / summary.duration_cycles` only when compiled song matches
   selected song; this is cycle-fraction feedback, not canonical order/row
   mapping (acknowledged in §9.5). No false claim found in docs that it maps to
   order rows.
7. **Empty section after deleting last section.** `DeleteSection` can leave a
   song with zero sections (validation warning only); `sync_to_project` handles
   section absence safely (clears section/order) unlike the empty-orders case in
   F1; Arrangement/Inspector safely render no section. No crash found there.
8. **Existing Block 3 tests do not cover F1/F2/N1**; the 12 tests present all
   pass and cover the claimed functional paths other than the notes above.

## 5. Milestone status and boundaries

- `git status --porcelain` shows only the Block 3 files (`arrangement.rs`,
  `clipboard.rs`, `block3_editing.rs` new; `app.rs`, `lib.rs`, `piano_roll.rs`,
  `tracker.rs`, `docs/implementation/README.md`,
  `docs/implementation/milestone-4-progress.md` modified).
- `git diff HEAD --stat -- crates/nes-apu crates/nes-audio-output
  crates/nes-domain crates/nes-engine crates/nes-hardware
  docs/implementation/milestone-1-remediation docs/implementation/milestone-2-*
  docs/implementation/milestone-3-* docs/implementation/milestone-4-independent-qa.md
  docs/implementation/milestone-4-block-2-independent-qa.md` produced no diff;
  no fixture changes; Block 2 autosave/recovery/device tests still pass.
- **M4 remains IN PROGRESS / NOT ACCEPTED.** README M4 row and progress §9
  state this; §5.1 T1–T6 remain PARTIAL and §5.2 A1/A2 remain NOT MET / PARTIAL
  evidence, A3 PARTIAL — no status upgraded. No accepted M1–M3 record was
  modified.

## 6. Overall focused QA verdict

**FOCUSED QA VERDICT: FAIL for M4 Block 3 as verified — validation commands and
existing tests pass, but must-fix defects F1 (empty-order-row panic) and F2
(pattern-end note-block clipboard duration loss) must be remediated before
Block 3 can be verified.** Non-blocking observations/documentation gaps are in
§4.2; M4 remains IN PROGRESS / NOT ACCEPTED with A1–A3 unchanged.

## 7. Block 3 remediation re-verification (2026-12-28)

**Focused verdict on current snapshot: PASS WITH FINDINGS.** F1 and F2 are
resolved in code and by deterministic regression tests; no new must-fix defect
found. Narrow Block 3 re-verification only; no M1–M3 reopening or broad M4
audit.

- **Repository state:** `HEAD = da12e61f7ea0acd98224d276f3dcd6bd90911f7fac67916b64b0a138efe2ad07`
  ("uncommitted Block 3 slice" baseline unchanged); dirty working tree contains
  only the Block 3 files. Files changed since the prior Block 3 FAIL snapshot:
  `crates/chipcomposer-gui/src/app.rs`, `arrangement.rs`, `clipboard.rs`,
  `tracker.rs`, `tests/block3_editing.rs`,
  `docs/implementation/milestone-4-progress.md` (§9.2/§9.3/§9.4/§9.7).
  `piano_roll.rs`, `lib.rs`, `README.md`, all Block 1/2 sources/tests, Block 1
  QA, and Block 2 QA hashes are unchanged; no `crates/nes-*`, accepted M1–M3
  record/fixture, manifest, lockfile, or fixture change.
- **Boundaries:** Verification only; only this QA report was updated. Nothing
  staged/committed/pushed.
- **Environment:** host `cargo`/`rustc` 1.101.0 vs pinned `1.100.1`; all
  commands used `--locked`.

### 7.1 Current snapshot hashes (SHA-256, identical before/after validation)

| File | SHA-256 |
|---|---|
| `crates/chipcomposer-gui/src/arrangement.rs` | `3d09c9d96cf67385ca20f2eecdd751cc731e7d0d1ea49739d011413b620040d8` |
| `crates/chipcomposer-gui/src/clipboard.rs` | `71691871d35851319e4cc6c92d21931ef2f9616ba2e37f6003216170133b0b35` |
| `crates/chipcomposer-gui/src/app.rs` | `7b32600a7e0d63c8df7a9702bb061ba5ee6a0de5bfc3aaecbaa1bb1cc964f622` |
| `crates/chipcomposer-gui/src/tracker.rs` | `39a652a95cdfb9d4900f0a7d4c00b558d6d35133f2db812120f9598e974c2157` |
| `crates/chipcomposer-gui/tests/block3_editing.rs` (14 tests) | `9ac919abafb6df01e63d8995e83a775c0e52c102789db856844657258162b1e2` |
| `docs/implementation/milestone-4-progress.md` (including doc-only §9.7 final-bullet follow-up) | `02c5c1efa2c16b4e08f9769f8383c4573cd3f2f8c518104b3774026b7e15f756` (prior verified hash: `e75398f1434da97203fedf240fe84cf66ec3a64f72884f4f9924ea7cbe6e6b4f`) |
| `crates/chipcomposer-gui/src/piano_roll.rs` | `281b8c625b57553e2018fe205a2df0152cc0741acea80c07ada5393647ca4f3a` |
| `crates/chipcomposer-gui/src/lib.rs` | `547a48b912b7dd51c14fcd15f6455e0060917f943999a07346e3b05b9d106638` |
| `docs/implementation/README.md` | `91b82da8f3c8524994a782077ed2263a97e0ec8b6c510540a915b76ec331aed5` |
| `docs/implementation/milestone-4-independent-qa.md` | `aa56aa8d24eeb43340662ce61cdbddafe175f6a5143ffbb37180e8bead7db64e` |
| `docs/implementation/milestone-4-block-2-independent-qa.md` | `a38ca12819407bf6735afa64d3f933f64eccb6299876f6428cdc1956be104d8d` |

Prior-snapshot hashes replaced by the above for changed files:
`arrangement.rs` `09e377ef…`, `clipboard.rs` `44f56c0f…`, `app.rs` `20b14ab7…`,
`tracker.rs` `87e0bd97…`, `block3_editing.rs` `ed0cafb0…`,
`milestone-4-progress.md` `97266f6f…` (then `e75398f1…` at the Block 3
remediation snapshot). A final documentation-only follow-up changed only
`docs/implementation/milestone-4-progress.md` §9.7's last bullet (now
`02c5c1ef…`) to record the QA PASS WITH FINDINGS verdict instead of requesting
re-verification; all other previously recorded hashes and `git status` file
list are unchanged. The updated wording is accurate (both F1/F2 remediated, no
new must-fix, QA non-blocking observations referenced, counts 470/0/7 and
57/0/1, M4 still IN PROGRESS / NOT ACCEPTED, A1–A3 unchanged); no validation
commands were re-run for this doc-only change.

### 7.2 Commands and exact results

| # | Command (exact) | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | 0 | **PASS**. |
| 2 | `cargo check --workspace --locked` | 0 | **PASS**. |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS**. |
| 4 | `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 470 passed, 0 failed, 7 ignored.** GUI targets 89 (`block3_editing` 14, `autosave_recovery` 12, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `piano_roll` 6, `playback_flow` 12 pass + 1 ignored real-device, `tracker_model` 4, `workspace_layout` 2, lib unit 2); `nes-apu` 104; `nes-audio-output` 53 + 2 ignored; `nes-domain` 144 + 1 ignored; `nes-engine` 64 + 3 ignored; `nes-hardware` 16. |
| 5 | `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| 6 | `cargo test -p chipcomposer-gui --locked --release --test block3_editing --test gui_kittest --test piano_roll --test playback_flow --test autosave_recovery --test new_project` | 0 | **PASS — 57 passed, 0 failed, 1 ignored** (`block3_editing` 14, `gui_kittest` 7, `piano_roll` 6, `playback_flow` 12 + 1 ignored, `autosave_recovery` 12, `new_project` 6). |

Observed counts match `milestone-4-progress.md` §9.4 and §9.7 exactly
(470/0/7 workspace, 57/0/1 focused release, `block3_editing` 14).

### 7.3 F1 / F2 and non-blocking update verification

- **F1 resolved:** `TrackerState::sync_to_project` (`tracker.rs:231-240`) now
  checks `section.orders.is_empty()` before computing/indexing `order_index`
  and clears order/row/anchor while preserving song/section. New regression
  test `deleting_last_order_row_keeps_tracker_and_arrangement_safe`
  (`tests/block3_editing.rs:1668-1745`) deletes the only order row via domain,
  syncs a configured tracker, verifies `order == None`, no selected
  order/pattern, safe keyboard navigation and clipboard copy refusal, renders
  the full app/Arrangement with the empty-order section without panic, then
  adds a row and verifies selection order `Some(0)` is restored. Test passes in
  workspace and release runs.
- **F2 resolved:** `copy_note_block` (`clipboard.rs:231-265`) now always writes
  `end_stop = Some(...)`, using the explicit trailing stop/`Cut` when the
  source block ends before `pattern.row_count` and synthetic `Cut` when it
  reaches the pattern boundary. `plan_paste` still writes the stop only when
  `dest_start_row + span_rows < destination.row_count`
  (`clipboard.rs:429-441`), preserving duration when pasted earlier and at the
  destination boundary. New regression test
  `note_block_at_pattern_end_preserves_duration_when_pasted_earlier`
  (`tests/block3_editing.rs:1748-1811`) copies a 4-row note ending at the
  64-row pattern boundary, pastes at row 10, verifies derived block `10..14`
  with `Cut` at 14, original block still ends at 64, and undo/redo. Passes in
  workspace and release runs.
- **Non-blocking accuracy updates verified:**
  - `apply_selection_request` clears `selection_anchor_row` for Song/Section/
    OrderCell (`app.rs:1108-1158`); `select_pattern_occurrence` clears it too
    (`tracker.rs:1734`). Arrangement UI test now seeds a stale anchor before
    selecting a cell (`tests/block3_editing.rs:426`), though see N1: it does
    not explicitly assert the anchor is `None` afterwards, and diagnostic
    occurrence navigation is not separately tested for anchor clearing
    (source-inspected).
  - Pattern browser label in `arrangement.rs:195` now says `nonempty rows`;
    UI test asserts `0 nonempty rows` (`tests/block3_editing.rs:492`).
  - `DuplicatePattern` is explicitly tested in
    `pattern_management_reuse_delete_rules_undo_redo_and_stable_ids`
    (`tests/block3_editing.rs:320-340`) asserting count + content/channel/rows
    and no occurrences for the new ID.
  - Section structure test now covers `CreateSong`, `SetSongName`,
    `DeleteSection`, and undo (`tests/block3_editing.rs:1606-1655`).
  - Progress §9.2 removed `SetSongName` from the GUI-issued command list
    (still listed as domain available/tested); §9.3 lists 14 tests including
    both new regressions; §9.7 records remediation; no false count/claim found.
  - F1/F2 test runs add 2 tests (`block3_editing` 12 → 14; workspace 468 → 470;
    focused release 55 → 57) matching the observed totals.

### 7.4 Non-blocking observations / retained limitations

1. **Anchor-clear test assertion missing.** Though the code clears
   `selection_anchor_row` and the UI test seeds a stale anchor before clicking
   an Arrangement cell, the test does not assert `selection_anchor_row` is
   `None`; the diagnostic `select_pattern_occurrence` anchor-clear path is also
   untested. Minor coverage gap.
2. **Pattern resize coverage.** `ResizePattern` UI/command still has no
   dedicated Block 3 test (duplicate/rename/delete now covered; existing tests
   may cover pre-existing behavior, but no block3 assertion).
3. **Retained documented scope/limitations (§9.5):** exact order-row playhead
   mapping; in-memory clipboard cleared on replacement/not persisted; effects UI
   practical columns 0..=3 vs domain arbitrary `u8`; tracker effect column
   switching via buttons; native focus/IME/stuck-note and M4 T1–T6/A1–A3 gates
   remain open. No Strict Target/production-driver/export claim is made.
4. **Existing Block 2 behavior intact:** all autosave/recovery/device tests
   still pass (12/14 tests plus Block 2 QA hashes unchanged).

### 7.5 Milestone/boundary confirmation and final verdict

- M4 remains **IN PROGRESS / NOT ACCEPTED**; §5.1 T1–T6 remain PARTIAL and
  §5.2 A1/A2 remain NOT MET/PARTIAL, A3 PARTIAL — no status upgraded.
- `git diff HEAD --stat -- crates/nes-apu crates/nes-audio-output
  crates/nes-domain crates/nes-engine crates/nes-hardware
  docs/implementation/milestone-1-remediation docs/implementation/milestone-2-*
  docs/implementation/milestone-3-* docs/implementation/milestone-4-independent-qa.md
  docs/implementation/milestone-4-block-2-independent-qa.md` produced no diff;
  no fixture changes. Only Block 3 files and QA report are affected.
- **Focused verdict: PASS WITH FINDINGS** — F1/F2 remediated and verified by
  meaningful deterministic tests; no new must-fix defect; remaining
  observations are non-blocking coverage/documentation items and retained
  limitations. **M4 remains IN PROGRESS / NOT ACCEPTED.**
