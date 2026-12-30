# Mandatory Milestone 4 — Final Acceptance Preparation

**Date:** 2026-12-29
**Status:** **Historical record (superseded for current status; retained intact).**
This preparation record predates the A1/A2/T5/T6 closure QA reports, the
2026-12-29 Path A decision/preparation records, and the formal M4 prototype
acceptance. Current authoritative records are
[`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md),
[`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md),
[`milestone-4-progress.md`](milestone-4-progress.md) §12–§18, and
[`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md). Its
historical evidence is not rewritten or removed; its “NOT READY” recommendation
reflected the pre-decision evidence state, not current status.

## 1. Authority and scope

This preparation uses the existing repository evidence and the existing final
independent QA report; no new implementation, remediation, broad audit, or test
rerun was performed for this document.

Authoritative contract:

- `docs/13-development-roadmap.md` §6 (Phase 4 / Mandatory Milestone 4):
  - Tasks:
    1. eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center.
    2. Domain session selection/undo wiring and project new/open/save/recovery.
    3. Section/order arrangement and independent channel pattern management.
    4. Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing.
    5. Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation.
    6. Accessible semantic cell/current-selection model and keyboard shortcut router.
  - Deliverable: **Functional Rust desktop tracker controlling both mock and real engines through the same APIs.**
  - Acceptance:
    - **A1:** Complete keyboard-only tracker workflow and native focus/stuck-note tests.
    - **A2:** Standard/stress fixture UI responsiveness and virtualization targets pass.
    - **A3:** Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication.

Supporting requirements and evidence records:

- `docs/04-non-functional-requirements.md` §1, §5 (fixture baseline, NFR-UI-001–006).
- `docs/12-testing-strategy.md` (GUI/keyboard/focus/accessibility/performance expectations).
- `docs/05-ux-ui-specification.md`, `docs/16-api-contracts.md`,
  `docs/17-architecture-decision-records.md`, `docs/15-risks-and-open-questions.md`.
- `docs/implementation/milestone-4-progress.md` §5, §8–§10.
- Existing Block QA records:
  - `docs/implementation/milestone-4-independent-qa.md` (first vertical slice;
    final focused QA **PASS** for the verified snapshot after D1/D2/D1-R remediation).
  - `docs/implementation/milestone-4-block-2-independent-qa.md` (Block 2;
    final focused **PASS WITH FINDINGS**, F1/F2 resolved).
  - `docs/implementation/milestone-4-block-3-independent-qa.md` (Block 3;
    final focused **PASS WITH FINDINGS**, F1/F2 resolved).
  - `docs/implementation/milestone-4-completion-independent-qa.md` (completion
    slice; initial advisory **FAIL** for F1/F2, then final re-review **PASS WITH
    FINDINGS** with F1/F2 resolved and no remaining must-fix defect).

**Working-tree note:** QA verified the uncommitted working tree based on
`da12e61`; no staging, commit, or push was performed by QA or by this preparation.

## 2. Verification evidence actually collected

The final completion QA re-review independently reproduced the current snapshot:

| Check | Exact result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **481 passed, 0 failed, 7 ignored** |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| Focused release GUI targets (`autosave_recovery`, `block3_editing`, `device_recovery`, `editor_flow`, `gui_kittest`, `m4_completion`, `new_project`, `piano_roll`, `playback_flow`, `responsiveness`) | **92 passed, 0 failed, 1 ignored** (ignored real-device test) |
| Explicit PulseAudio host-device test | **PASS on host PulseAudio device** — `48000 Hz, 2 channels, F32`; position/seek/replacement progression; `xruns 0`, callback errors `0`, queue overflows `0`; host-specific only |

Per-target release results: `autosave_recovery` 12, `block3_editing` 14,
`device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `m4_completion` 9,
`new_project` 6, `piano_roll` 6, `playback_flow` 12 passed + 1 ignored,
`responsiveness` 2.

Release responsiveness on the remediated snapshot (`responsiveness` 2 passed):

- Standard fixture: load `615.652µs`, save `992.028µs`, frame p95
  `1.508995ms`, tracker cells `100/1280`.
- Stress fixture: frame p95 `2.04859ms`, tracker cells `100/20480`, order rows
  `2/65536`, note widgets `20`, assignment controls `8`, accessibility nodes
  `630`.
- Repeat release runs: standard p95 `1.468–3.383ms`; stress p95
  `2.071–3.411ms`; counts identical. Thresholds asserted only in optimized
  builds: standard p95 ≤16.7ms, load ≤500ms, save ≤250ms; stress p95 ≤16.7ms.

Host limitation preserved: repository pins Rust `1.100.1`; QA/host used system
Rust/Cargo `1.101.0` because the pinned toolchain was unavailable.

The 7 ignored workspace tests are the pre-existing host/regeneration gates:
2 `nes-audio-output` hardware tests, 1 `nes-domain` golden regeneration helper,
3 `nes-engine` regeneration helpers, and the GUI real-device `playback_flow`
test.

## 3. Acceptance criteria matrix

### A1 — Complete keyboard-only tracker workflow and native focus/stuck-note tests

| Field | Evidence and assessment |
|---|---|
| Implementation evidence | `crates/chipcomposer-gui/src/tracker.rs`: keyboard navigation/entry, `Ctrl+A` row range, `Shift+Arrow`, `Ctrl+C/X/V`, `Ctrl+E`/`Ctrl+Shift+E`, held physical-key tracking, `handle_focus_lost()`. `crates/chipcomposer-gui/src/app.rs`: focus-loss transition via egui `input.focused`, `PanelsState::handle_window_focus_loss`, piano-roll drag cleanup, tracker focus routing. `crates/chipcomposer-gui/src/shortcuts.rs`, `piano_roll.rs`, `clipboard.rs`: coherent keyboard shortcuts and commands. |
| Tests and results | `tests/m4_completion.rs::keyboard_only_tracker_workflow_and_focus_loss_guard` (keyboard entry/navigation/effect/range/clipboard/undo/held-key guard); `tests/m4_completion.rs::render_app_window_focus_loss_clears_stuck_keys_entry_and_drag` (egui `input.focused=false` clears held key/entry/drag); `tests/editor_flow.rs::physical_key_note_entry_and_logical_shortcuts_are_distinct`; existing keyboard tests in `gui_kittest.rs`, `piano_roll.rs`, `new_project.rs`. `m4_completion` 9/9 and `editor_flow` 10/10 passed in debug and release (workspace 481/0/7; focused release 92/0/1). |
| Independent QA | Initial completion QA marked A1 **PARTIAL**: deterministic egui/eframe path PASS, but no native OS window-manager/window-deactivation/dock-drag run, no native Dvorak/AZERTY/IME run, no manual screen-reader run, and no audible note-preview/stuck-note path; held-key tracking is a state guard. Final QA re-review preserved this residual limitation (`§8.4`) and recorded final advisory **PASS WITH FINDINGS** only for the completion slice; no must-fix F1/F2 was assigned to A1, but the literal native A1 wording remains unverified. |
| Remaining limitations | Native physical-key focus-loss/window-deactivation/dock-drag behavior not exercised on an OS rig; no sounding note-preview/note-off path exists for an audible stuck-note test; non-US layout/IME cases and manual screen-reader workflows not run. |
| Final assessment | **PARTIAL** — keyboard workflow and deterministic egui focus/state guard pass; original “native focus/stuck-note tests” is not satisfied by the recorded evidence. |

### A2 — Standard/stress fixture UI responsiveness and virtualization targets pass

| Field | Evidence and assessment |
|---|---|
| Implementation evidence | `crates/chipcomposer-gui/tests/common/m4_fixtures.rs`: structural standard fixture (5 songs, 32 orders/song, 64 rows/order, 5 channels, 32 instruments, 4 × 2,033-byte DMC records = 8,132 bytes, all `16L+1`) and stress fixture (65,536 orders/song, 4,096 patterns, 1,024 rows, 4 effect columns where applicable, 1,024 DMC records of 4,081 bytes). Virtualized UI: tracker `show_rows`, arrangement order matrix/pattern browser/pattern-assignment picker above six patterns, piano-roll assignment picker above six patterns, piano-roll note/key visibility, Samples mode `show_rows`. `arrangement.rs` caches use counts/limited occurrences by `(session_id, revision)` and computes visible order timeline rows without per-frame full 65,536-order allocation. |
| Tests and results | `tests/responsiveness.rs::standard_fixture_load_save_virtualization_and_responsiveness_targets` and `stress_fixture_virtualization_and_responsiveness_targets` passed in debug and release (release 2/2; exact values in §2). Stress assertions include assignment controls `<32` (observed 8), total accessibility nodes `<1500` (observed 630), Samples-mode nodes `<400`, Instruments controls `<=32`. Standard assertions include tracker cells bounded (`100/1280`), p95/load/save thresholds under optimized build. |
| Independent QA | Initial QA found **F1** (arrangement assignment picker created one widget per project pattern; stress a11y count 4,701 masked it; full summary scans per frame; stress p95 ~14ms). Remediation virtualized the picker/samples, cached summaries by session/revision, and removed full timeline allocation. Final QA §8.1 verified F1 **RESOLVED**, release stress p95 ~2.05ms and `assignment_controls=8 a11y_nodes=630`, no new must-fix; final advisory **PASS WITH FINDINGS**. QA also repeated the residual fixture/host scope limitations: no 10-minute rendered-audio workload in the GUI test; stress DMC records use overlapping addresses and synthetic hashes without assets and are not a hardware-valid largest-bank package fixture; Instruments mode exercises only 32 instruments; measurements are host-specific, not an approved reference-hardware 10-run baseline. |
| Remaining limitations | Host-only measurements; no approved reference desktop baseline/10-run measurement; 10-minute rendered-audio workload outside GUI test; stress DMC structural/synthetic; Instruments mode bounded to the fixture’s 32 instruments; 5-second worker deadlines/timing assertions are host-load-sensitive. |
| Final assessment | **PARTIAL** — UI responsiveness and virtualization target assertions pass on the host and F1 is resolved, but the full docs/04 §1 fixture/reference-system evidence scope is not complete. |

### A3 — Project/device failures and mock-export failure injection preserve session; Phase 8 exporter recovery; no GUI hardware-rule duplication

| Field | Evidence and assessment |
|---|---|
| Implementation evidence | `crates/chipcomposer-gui/src/mock_export.rs` (no-artifact failure-injection seam; bounded worker; session/revision stale-result checks); `src/validation.rs` (background domain validation worker using `validate_project`/static-hardware/provisional effect registry, stale-result discard); `src/autosave.rs`, `src/project_io.rs`, `src/background.rs`, `src/playback.rs`, `src/editor.rs` (Block 2 recovery/device lifecycle and failure preservation); `src/app.rs` diagnostics/status/retry UI. No GUI timer/channel/hardware-rule tables found; validation/deviations consume domain/engine APIs. |
| Tests and results | `tests/m4_completion.rs::failure_injection_matrix_preserves_project_and_recovery_state` (corrupt open, failed save, rejected command, compile failure, injected device failure, background validation preserve project/revision/saved revision/assets); `mock_export_failure_injection_preserves_session_and_discards_stale_results` (all injected modes, success receipt, stale-result discard, UI status, project/asset preservation); `validation_runs_off_thread_uses_domain_rules_and_discards_stale_results`; `tests/autosave_recovery.rs` 12 tests; `tests/device_recovery.rs` 14 tests; `tests/playback_flow.rs` 12 pass + 1 ignored; `tests/editor_flow.rs` failure cases; Block 2/Block 1 QA runs. Workspace 481/0/7; release focused 92/0/1. |
| Independent QA | Initial QA A3 **PASS for current scope** with non-blocking N5 observations: failure-matrix test name mentions recovery state but matrix itself checks project/revision/saved_revision/assets (autosave/recovery covered by Block 2 tests); stale-session (`session_id`) test gap beyond revision stale tests; synchronous `EditorState` API used in matrix while Block 2 covers background jobs; mock-export seam has no output path so absence of I/O is source-verified. Final QA re-review recorded no new must-fix and **PASS WITH FINDINGS**; real exporter failure recovery explicitly remains Phase 8. |
| Remaining limitations | Mock export is explicitly a no-artifact seam, not production export; real exporter failure recovery/export parity is deferred to Phase 8; evidence gaps above are non-blocking observations; no production driver/format/API change claimed. |
| Final assessment | **PASS** for the current M4 scope; Phase 8 export work remains an explicit future gate, not an M4 defect. |

## 4. Original Phase 4 tasks T1–T6

| Task | Implementation evidence | Tests / QA disposition | Remaining limitations | Final assessment |
|---|---|---|---|---|
| **T1** — eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | `app.rs` (`AppMode`, top bar, menus, settings, status, job center, command palette, monitor modal); `shortcuts.rs`; existing `workspace.rs` layout persistence. | `workspace_layout.rs` 2 tests; `m4_completion.rs` 9 tests (shortcut router, keyboard palette focus/Up-Down/Enter/click, modes, settings, job center, monitor, modal shortcut blocking); `gui_kittest.rs`; existing layout tests. Initial QA T1 PARTIAL due F2 and non-blocking modal-shortcut gap; F2 resolved and modal guard fixed/tested in §8.2. Final QA no must-fix; remaining notes: job center status-only, individual menu items source-reviewed/test-opened rather than each clicked, native desktop polish not claimed. | Native OS window-manager/desktop polish not run; job center is status-only; menu actions not individually exercised. | **PASS** for deterministic workspace/menu/settings/status/job-center scope. |
| **T2** — Domain session selection/undo wiring and project new/open/save/recovery | `editor.rs`, `new_project.rs`, `autosave.rs`, `project_io.rs`, `background.rs`, `app.rs`; domain `DomainCommand`/session APIs unchanged. | `new_project.rs` 6; `editor_flow.rs` 10; `gui_kittest.rs` 7; `autosave_recovery.rs` 12; Block 2 final QA PASS WITH FINDINGS (F1/F2 resolved, no must-fix); workspace/release runs above. | GUI background I/O and recovery use bounded single-slot workers; `EditorState` sync APIs remain test/consumer surfaces; recovery slot/state-directory policy and no time-based debounce are documented non-blocking prototype limits. | **PASS** for deterministic session/persistence/recovery scope. |
| **T3** — Section/order arrangement and independent channel pattern management | `arrangement.rs`, `app.rs` Arrangement panel, `clipboard.rs`, `piano_roll.rs`; uses existing `SetOrderPattern`, section/order/song/pattern `DomainCommand`s and Project JSON v2. | `block3_editing.rs` 14 tests (timeline/reuse/persistence, pattern delete/rename/duplicate/occurrence, section/order structure, clipboard/effects, empty-order safety); final Block 3 QA PASS WITH FINDINGS (F1/F2 resolved, no must-fix); focused release 14 pass. | Exact order-row playhead highlighting not implemented (compiled timeline exposes cycle/progress not row markers); clipboard is in-memory app-level, cleared on New/Open/recovery; effect UI practical columns 0–3; no new format/domain changes. | **PASS** for deterministic arrangement/pattern scope. |
| **T4** — Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | `tracker.rs` (virtualized `show_rows`, navigation/entry/range/clipboard/effect columns, held keys/focus loss), `clipboard.rs`, `piano_roll.rs`, `app.rs` Inspector effect editor. | `gui_kittest.rs::tracker_virtualizes_large_fixture_rows`; Block 3 clipboard/effect tests; `m4_completion.rs` keyboard/focus tests; responsiveness tracker counts `100/1280` standard and `100/20480` stress; completion QA final no must-fix. | Native OS/IME/focus and audible stuck-note verification remains under A1; no GUI-local note model; no production strict-export claim. | **PASS** for virtualized tracker/keyboard/edit scope; native platform limits tracked under A1. |
| **T5** — Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | `playback.rs` (`CompileSummary.activity_bins`, `output_activity_scope`, transport/device/recovery); `app.rs` Monitor modal, Diagnostics validation panel, channel headers, device selector; `validation.rs`; `device_recovery.rs`/`playback_flow.rs`. | `playback_flow.rs` 12 pass + 1 ignored real-device; `m4_completion.rs` monitor scope/channel activity assertions and validation background/stale tests; `device_recovery.rs` 14; host PulseAudio test pass. Initial QA T5 PARTIAL: monitor scopes/meters are bounded compiled-timeline/project-pattern projections explicitly not live audio levels; validation snapshot clones on GUI thread and has no cancellation control; device-selection Apply is mock-verified for release/project preservation, not real CPAL reopen/teardown race. Final QA §8.4 retains these as residual limitations; no must-fix assigned. | No live audio-meter/oscilloscope path; validation has GUI-thread snapshot clone, no progress cancellation; real CPAL device-selection reopen/race not exercised; real-device evidence is host-specific. | **PARTIAL** — transport/position/channel headers/projection monitor and validation foundation exist, but live audio-derived scopes/meters and full validation/device-selection verification are not complete. |
| **T6** — Accessible semantic cell/current-selection model and keyboard shortcut router | `app.rs` AccessKit `WidgetInfo`/roles/labels/selected state and named controls; `tracker.rs` selected-cell summary/roles; `shortcuts.rs` deterministic registry; `piano_roll.rs` accessible note/key names; `m4_completion.rs` shortcut/palette tests. | `gui_kittest.rs` accessible tracker/diagnostics tests; `piano_roll.rs::piano_roll_panel_has_accessible_named_controls`; `m4_completion.rs` shortcut router/dispatch and keyboard palette tests; completion QA F2 resolved, no must-fix. Initial QA T6 PARTIAL noted manual NVDA/VoiceOver/Orca workflows unrun and prior `egui_dock` unnamed splitter limitation; new modal unnamed-widget coverage not exhaustively audited. | Native manual screen-reader workflows not run; `egui_dock` splitter/shell unnamed semantics remain a framework limitation; no full manual accessibility matrix. | **PARTIAL** — semantic cell/selection and shortcut router are implemented/tested in deterministic AccessKit scope; native screen-reader verification remains open. |

## 5. Limitation-by-limitation acceptance significance

| Limitation | Exact original requirement affected | Does it prevent acceptance? | Assessment / evidence needed |
|---|---|---|---|
| Native OS window-manager focus-loss testing not performed | A1 “native focus … tests”; docs/12 §8 window deactivation/dock drag | **Yes, for literal A1** | Headless egui `input.focused=false`/state tests are not native OS focus evidence. Needed: native platform run on agreed desktop/rig with window focus/deactivation/dock drag proving held physical keys/notes release with no stuck state/repeats. |
| Non-US IME and manual screen-reader verification not performed | A1/docs/12 US/Dvorak/AZERTY/IME cases; T6 accessible semantic model/manual GUI accessibility | **Partially: non-US layout/IME contributes to A1 completeness; manual screen-reader is an external T6/platform verification gap** | Deterministic logical/physical key test covers one layout distinction; no real Dvorak/AZERTY/IME run. T6 AccessKit names/roles/selected state and shortcuts pass deterministic tests, but native screen-reader/unnamed dock splitter validation is unrecorded. Needed: native keyboard-layout/IME test matrix and NVDA/VoiceOver/Orca workflow (or explicit owner scope acceptance of deterministic accessibility evidence). |
| No audible note-preview/stuck-note playback path exists | A1 “stuck-note tests” | **Yes, for literal A1** | `held_physical_keys`/focus-loss tests are state guards; no sounding note-on/note-off path exists to test stuck notes. Needed: a note-preview/audition path (shared mock/real engine command contract) plus native focus-loss/note-off/stuck-note test, or an explicit owner scope decision that state cleanup satisfies A1 (not assumed here). |
| Performance results host-specific; no approved reference-hardware 10-run baseline | A2 “UI responsiveness … targets pass”; docs/04 NFR-UI-001/§1 | **Conditionally: host measurements pass but formal reference-system gate is unproven** | Release checks pass on host (standard/stress p95 well below 16.7ms). No approved reference desktops or ≥10-run baseline exists; Phase 0 reference baseline is still open. Needed for formal NFR gate: approved reference rigs + documented 10-run measurements; otherwise owner must explicitly scope-accept host evidence. |
| 10-minute rendered-audio workload outside GUI test | A2 standard fixture definition; docs/04 §1 / audio performance workloads | **No for UI virtualization; yes for full fixture-baseline claim if required** | UI layout/virtualization tests use the structural project shape and pass; rendered-audio duration is an audio/performance workload outside this GUI test. Needed for full docs/04 fixture claim: run the 10-minute rendered workload as a separate audio/CPU measurement. |
| Stress DMC fixture is structural/synthetic | A2 docs/04 §1 “largest permitted DMC bank layout” | **No for UI virtualization; fixture-compliance caveat** | Max order/pattern/row/effect/widget stress is real and bounded; DMC records use synthetic hashes/overlapping placements/no assets, so not a hardware-valid largest-bank package. Needed if fixture wording is read strictly: hardware-valid DMC/package stress fixture through codec/validation. |
| Instruments mode scoped to 32-instrument fixture | T1/T5/A2 scalability | **No** | Stress fixture exercises max orders/patterns/effects/DMC records; Instruments mode remains O(project instruments) with 32 exercised in fixture. A max-1,024-instrument stress check is additional scalability evidence, not an explicit M4 acceptance item. |
| Monitor scopes/meters are bounded projections, not live audio meters | T5 “scopes/…monitor meters” | **Yes for full T5 reading; foundation/projection scope is implemented** | `activity_bins` is compiled-timeline operation density; channel activity is canonical pattern nonempty-row percentage, explicitly labeled not live audio. Needed for full T5: bounded engine/device meter/scope tap (e.g. post-mix/pre-device-gain per docs/09) and GUI verification; otherwise owner must explicitly scope-accept projections. |
| Validation snapshot cloning on GUI thread; no cancellation control | T5 validation panel foundation; NFR-UI-003 off-UI-thread validation/progress/cancellation | **Conditionally: foundation passes, full NFR wording not evidenced** | Worker runs domain validation off-thread and discards stale results, but `editor.snapshot()` clones project/assets before worker; no cancel API/progress beyond pending label. Needed for full validation claim: background snapshot capture, cancellation/progress semantics, and test coverage; otherwise scope-accept the bounded foundation. |
| Rust host toolchain 1.101.0 versus repository pin 1.100.1 | NFR-PLAT-001 / reproducible baseline | **No direct A1–A3 feature violation; verification-environment gap** | All recorded commands used system 1.101.0 because pinned 1.100.1 was unavailable. Needed before declaring a reproducible release baseline: run CI on pinned toolchain (or record owner-approved environment waiver). |

## 6. Independent QA verdict and findings

- **Block 1 (first vertical slice):** final focused QA **PASS** on the verified
  snapshot after D1/D2/D1-R CPAL/transport/seek remediation; no must-fix defect;
  non-blocking gaps/gates recorded (`milestone-4-independent-qa.md`). Explicit
  host PulseAudio and JACK real-device tests passed; default ALSA host failure
  was recorded as an environment limitation.
- **Block 2 (stability/recovery):** final focused **PASS WITH FINDINGS** after
  F1 worker-thread device teardown and F2 atomic recovery-artifact remediation;
  no must-fix defect; prototype recovery/device limits recorded.
- **Block 3 (arrangement/editing):** final focused **PASS WITH FINDINGS** after
  F1 empty-order panic and F2 pattern-end clipboard-duration remediation; no
  must-fix defect; non-blocking limits recorded.
- **Completion slice / final snapshot:** initial **FAIL (advisory)** for F1
  (Arrangement pattern-assignment widget loop / masked A2 evidence) and F2
  (command palette Enter advertised but click-only, no query focus). Both were
  remediated (virtualized picker/samples, cached summaries, visible-row timeline,
  keyboard palette focus/selection/Enter, modal shortcut blocking) and
  independently re-verified. Final re-review **PASS WITH FINDINGS**, with
  F1/F2 **RESOLVED**, no new must-fix defect, and no M1–M3/`crates/nes-*`/
  manifest/format regression. The report explicitly states this advisory
  verdict does **not** accept, close, or change M4.

## 7. External project gates outside M4

These remain open and are not silently resolved by this preparation:

- Phase 0 **NOT EXITED**; reference desktop baseline, formal performance baseline,
  and broader startup/baseline authorization remain open.
- ADR-004 (egui/eframe/egui_dock) and ADR-006 (APU) remain provisional/open;
  framework adoption and APU selection are not approved here.
- Dependency/license/advisory gate (`cargo deny`/notices), project license
  decision, FamiStudio source/binary provenance, notices, and human licensing
  approval remain open/unverified.
- Production driver/ABI approval, strict target-driver parity, physical
  NES/analog validation, and production export/NSF/game/DMC/MIDI parity remain
  gated; Phase 8 owns real exporter failure recovery.
- M1, M2, M3 accepted records and statuses are unchanged; M4 acceptance is a
  separate owner decision.

## 8. Owner decision recommendation

**NOT READY FOR ACCEPTANCE (as currently evidenced).**

The completed portions have strong reproducible evidence: A3 is **PASS** for
current scope; T1, T2, T3, T4, and T6 have implemented deterministic evidence
and final QA found no must-fix defect after remediation; A2 UI responsiveness
and virtualization assertions pass on the host (after F1 resolution).

The exact original requirements not yet satisfied, and evidence needed to
resolve them, are:

1. **A1 — native focus/stuck-note tests:** no native OS window-manager/window
   deactivation/dock-drag test was run, non-US layout/IME cases were not run,
   and there is no audible note-preview/note-off path for a stuck-note test.
   Needed: native platform test(s) exercising physical-key note preview and
   release across focus loss/window deactivation/dock drag with no repeats or
   stuck notes, including US/Dvorak/AZERTY and IME cases; or an explicit owner
   scope decision if state-only cleanup is intended (not assumed by this
   record).
2. **A2 — formal fixture/reference-target evidence (PARTIAL):** host
   measurements pass and virtualization is verified, but docs/04 §1/NFR-UI-001
   reference hardware/10-run baseline and the full standard fixture’s 10-minute
   rendered-audio workload are not evidenced; the stress DMC fixture is
   structural/synthetic rather than a hardware-valid largest-bank package.
   Needed if the owner requires strict docs/04 evidence: approved reference
   rigs and ≥10 measured runs on the full fixtures, with a hardware-valid
   stress DMC/package fixture; otherwise an explicit owner scope acceptance of
   the host/structural UI evidence.
3. **T5 — full monitor/validation/device-selection scope (PARTIAL):** live
   audio-derived scopes/monitor meters are not wired (only bounded projections),
   validation snapshot cloning occurs on the GUI thread with no cancellation
   control/progress beyond pending status, and device-selection Apply is
   mock-verified rather than real CPAL reopen/teardown-race tested. Needed for
   full T5: bounded metering/scope tap and GUI verification, background
   snapshot/cancellation/progress, and real device-selection reopen/race
   coverage; otherwise an explicit owner scope acceptance of the projection/
   foundation interpretation.
4. **T6 — native accessibility verification (PARTIAL):** deterministic AccessKit
   semantic names/roles/current selection and shortcut router tests pass, but
   native manual screen-reader workflows (NVDA/VoiceOver/Orca) were not run and
   the prior `egui_dock` unnamed splitter limitation remains. Needed if native
   accessibility validation is required: documented manual screen-reader
   workflow evidence and resolution or explicit acceptance of the framework
   splitter limitation.

This acceptance-preparation record does **not** declare M4 accepted or closed.
The project owner retains the exclusive decision to accept, reject, or
explicitly scope-waive any unmet requirement.
