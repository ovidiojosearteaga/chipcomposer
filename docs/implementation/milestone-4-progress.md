# Mandatory Milestone 4 — Implementation Progress and Evidence

**Status:** **ACCEPTED — BOUNDED PROTOTYPE SCOPE (2026-12-29)** per the formal acceptance record [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md) and M4-only governance exception; A1, A2, and T6 remain **PARTIAL**, and their outstanding requirements are not waived for later release qualification. *(§1–§17 are historical chronological implementation/evidence records whose earlier “IN PROGRESS / NOT ACCEPTED” statements describe the pre-acceptance state; §18 records the formal acceptance.)*
**Date:** 2026-12-28
**Authorization:** Project-owner instruction "ChipComposer — Milestone 4 Implementation Kickoff" (2026-12-27) authorizes beginning Mandatory Milestone 4 implementation and the first usable composition workflow vertical slice. It does not accept M4, freeze provisional M3 APIs, approve a production driver, or authorize unrelated scope.

## 1. Contract and dependency check

### 1.1 Original M4 contract and boundaries

Extracted from `docs/13-development-roadmap.md` §6 (Phase 4), without adding or
replacing acceptance criteria:

**Phase 4 tasks**

1. eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center.
2. Domain session selection/undo wiring and project new/open/save/recovery.
3. Section/order arrangement and independent channel pattern management.
4. Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing.
5. Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation.
6. Accessible semantic cell/current-selection model and keyboard shortcut router.

**Deliverable**

> Functional Rust desktop tracker controlling both mock and real engines through the same APIs.

**Acceptance**

1. Complete keyboard-only tracker workflow and native focus/stuck-note tests.
2. Standard/stress fixture UI responsiveness and virtualization targets pass.
3. Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication.

### 1.2 M3 dependency status (verified, not reopened)

`docs/implementation/README.md` and `docs/implementation/milestone-3-acceptance.md`
record **Mandatory Milestone 3 as formally ACCEPTED on 2026-12-27** for the
documented A1–A4 scope. The kickoff's statement that M3 formal acceptance is a
separate status was checked against the current records; the current records
show acceptance already recorded administratively. This work did not modify M3
records, reopen M2/M3, or change any accepted milestone status. M2 remains
ACCEPTED on its documented C1–C5 scopes from 2026-12-27.

M4 consumes the accepted/provisional M3 public compilation and playback
contracts (`compile_song`, `CompilationRequest`, `EffectExecutionRegistry`,
`PlaybackController`, `MockPlaybackController`, `CpalPlaybackController`,
`TimelineContextFactory`) unchanged. No public M3 API was edited or frozen by
this slice. `docs/16-api-contracts.md` remains a proposed/reconciliation surface
where it differs from the accepted provisional M3 API; no claim of a frozen
complete Rust public API is made.

Unchanged gates: **Phase 0 has NOT EXITED**; ADR-004/006 remain provisional;
there is no approved production driver, no strict target/export driver parity,
no physical NES/analog claim, and the dependency/license gate remains open.

## 2. First vertical slice: implemented workflow

The slice implements the requested empty-project-to-audible-playback workflow
using existing domain/engine/audio-output infrastructure, not a GUI-local
compiler, sequencer, APU, or audio engine.

| Workflow step | Implementation | Evidence |
|---|---|---|
| Launch application | Native `chipcomposer-gui` eframe executable retained; top bar now exposes real compile/transport controls | Existing smoke entry point + `tests/playback_flow.rs` kittest |
| Create new empty project without a project file | `EditorState::new_project` creates the canonical template; `new_project.rs` now includes deterministic starter instruments for Pulse 1/2, Triangle and Noise with row-0 instrument activation, while the DMC pattern remains empty because no DMC sample exists | `tests/new_project.rs` (6 tests) |
| Open usable Piano Roll immediately | Default dock layout already places Piano Roll as primary panel; new project selects Song 1/Section Main/Order 0/Pulse 1 | Existing `tests/new_project.rs`, `tests/piano_roll.rs` |
| Select channel/pattern | Existing Arrangement/Piano Roll selectors and `SetOrderPattern` path preserved | Existing `tests/piano_roll.rs`, `tests/gui_kittest.rs` |
| Insert/select/move/resize/delete notes | Existing `PianoRollState` plans `SetNote`/`Batch` domain commands; no parallel event model | Existing `tests/piano_roll.rs`, `tests/new_project.rs` |
| Undo/redo edits | Existing `EditorState` domain-session history; app invalidates playback on revision changes | Existing `tests/editor_flow.rs`, `tests/piano_roll.rs`; playback invalidation tests |
| Save and reopen project | Existing native Project JSON v2 package store/path flow; round-trip identity checked with compiled identity | Existing `tests/new_project.rs`, `tests/playback_flow.rs` |
| Compile through production compiler | New `playback::PlaybackManager` resolves the exact injected Beta driver profile, reads active package assets, and calls production `nes_engine::compile_song` with `EffectExecutionRegistry::with_provisional_builtins()` | `tests/playback_flow.rs`: mock/CPAL tests, timeline/identity checks, offline non-zero PCM render |
| Start/pause/resume/stop/seek | New GUI transport controls submit bounded `Play`/`Pause`/`Stop`/`Seek(ResetVoices)`/`SetLoop` commands through `PlaybackController`; compilations install via reserve/replace generation-safe snapshot handoff | `tests/playback_flow.rs`: command/mock state, generation-safe recompilation, UI controls |
| Hear composition through CPAL | `PlaybackManager` opens `CpalPlaybackController` on a background worker thread, prepares the timeline at the negotiated sample rate, and polls controller state/events; native CPAL path tested on an explicit working device | Real-device ignored test run on `PulseAudio Sound Server` and `JACK Audio Connection Kit` (see §4) |

### 2.1 Key implementation details

- `crates/chipcomposer-gui/src/playback.rs` (new):
  - `PlaybackManager` owns only GUI/control state: compiled summary/timeline
    cache, controller, pending background open, transport position, loop flag,
    bounded event buffer, current error/notice.
  - `compile` calls production `compile_song` with exact driver profile,
    project revision, active present asset bytes (missing referenced assets are
    omitted so the compiler reports a typed missing-asset error), and the
    provisional effect execution registry. It records `CompilationIdentity`,
    duration, loop range, operation count, and non-fatal diagnostics;
    structured report diagnostics from `InvalidProject`/`DriverValidation`
    failures are also retained for the diagnostics panel.
  - Snapshot installation uses `TimelineContextFactory::prepare`,
    `reserve_replacement`, and `replace_context`; recompiles on a ready
    controller replace the snapshot generation-safely. A queued replacement
    identity is retained and cancelled on edit/project invalidation or when a
    newer compile supersedes it.
  - Compilation while transport is Stopped or Paused defers snapshot
    installation until `play()`, which installs the latest compiled snapshot
    immediately before submitting `Play`; running compilations replace while
    Playing. A fresh prepared (unpaused) context therefore cannot begin
    sounding during a manual Compile while the UI reports stopped/paused, and
    an existing installed snapshot remains until replaced.
  - `play` auto-compiles missing/stale snapshots, opens CPAL on a worker thread
    when no controller exists, and otherwise submits `Play`; `pause`, `stop`,
    `seek_cycle`, and `set_loop` map to bounded `PlaybackCommand`s. Failed loop
    command submission rolls back the local loop flag. CPAL Stop and Seek are
    acknowledged asynchronously: the UI keeps its requested stopped/zero or
    seek-destination display and requests repaint until the controller callback
    confirms the position/state (mock controllers acknowledge on the next poll).
    Playing seek acknowledgment accounts for a callback completing the seek and
    rendering beyond target (`target + delta`), and controller release clears
    stopping/seek acknowledgment flags. If Play submission fails after a just-
    installed deferred snapshot, the snapshot is cancelled/released fail-closed.
  - Project edits/undo/redo clear the compiled cache, cancel/stop old transport,
    and cancel pending opens/replacements; if stopping fails, the controller is
    released fail-closed. Project new/open replacements do the same while
    keeping the already-open controller available for later generation-safe
    replacement.
  - Background device-open results are generation- and revision/song-checked;
    stale results are discarded and dropped on the worker thread. Selected
    song/revision changes during an open cancel/replace the pending worker
    rather than installing a stale timeline. Transient XRUN (`Underrun`) is
    reported without tearing down the stream; fatal device errors release the
    controller on a teardown worker thread. The project/session is never
    modified by playback failure.
  - `PlaybackManager` tears down any active CPAL controller on drop through the
    same worker-thread path used for fault/invalidation release.
  - No audio rendering occurs on the GUI thread and no `nes-audio-output`
    callback code was modified. Compilation/preparation and control-side
    retired-context reclamation still run on the GUI/control thread; device
    negotiation, stream open, and normal teardown run on worker threads.
- `crates/chipcomposer-gui/src/app.rs`:
  - Added `PanelsState::playback`; polled once per frame with repaint requested
    while playing, opening a device, stopping, or awaiting seek acknowledgment.
  - Added transport/compile row (Compile, Play, Pause, Stop, Loop, Seek cycle)
    and accessible status line (`Role::Status`).
  - Wired edit/undo/redo/new/open invalidation; displays compile/transport/
    device errors; diagnostics panel shows playback compile errors/diagnostics.
- `crates/chipcomposer-gui/src/editor.rs`:
  - Added `EditorState::resolve_driver` so compiler injection uses the same
    exact injected provider/profile as the domain session; no capability
    inference from project data.
- `crates/chipcomposer-gui/src/new_project.rs`:
  - Starter instruments IDs 9–12 and row-0 instrument activations for Pulse
    1/Pulse 2/Triangle/Noise; DMC intentionally absent (no sample). This makes
    notes inserted through the Piano Roll/tracker compilable without hidden
    GUI semantics or extra domain commands.
- `crates/chipcomposer-gui/src/lib.rs`, `src/piano_roll.rs` (description text),
  manifests: exported `PlaybackManager` types; added workspace-local
  `nes-engine`/`nes-audio-output` dependencies to the GUI crate and
  `nes-audio-output` workspace dependency entry. No new third-party dependency
  was added; `Cargo.lock` only records the path-dependency edges.

## 3. Error and lifecycle handling evidence

| Case | Behavior | Test evidence |
|---|---|---|
| Compilation failure / invalid project or missing instrument | `CompileError` surfaced as typed `PlaybackError`; stale compiled cache cleared; project/revision/session unchanged; no controller command/replacement on failure; GUI reports "Compile failed" | `compile_failure_preserves_project_and_reports_explicit_error`, `ui_compile_failure_is_explicit_and_preserves_session` |
| Unavailable audio device | Device open runs on worker thread; error surfaced asynchronously; compiled snapshot/project preserved; controller not installed | `unavailable_device_is_reported_asynchronously_and_preserves_session` |
| Device/playback error event | Error recorded; controller released via teardown worker; project/session preserved; transport stopped | `injected_device_failure_releases_controller_and_preserves_project` |
| Undo/edit invalidation | Snapshot cache cleared, transport stopped, project preserved | `edit_invalidation_clears_snapshot_without_losing_project`, `ui_new_project_compile_and_mock_transport_controls_work_end_to_end` |
| Stale/old snapshot replacement | Recompile prepares/installs replacement with new identity; generation-safe contract; waiting replacement cancelled on invalidation/superseding compile | `recompilation_replaces_snapshot_generation_safely_and_play_autocompiles`, `compile_while_stopped_or_paused_does_not_start_playback` |
| Compile after Stop/Pause | Snapshot installation is deferred until Play; no controller command or audible fresh-context window occurs during manual Compile while stopped/paused | `compile_while_stopped_or_paused_does_not_start_playback` |
| Stop/Seek acknowledgment display | Local requested position/state is retained and repaint requested until controller callback confirms; Stale CPAL position does not overwrite stop/seek request | Unit test in `compile_while_stopped_or_paused_does_not_start_playback` + real-device Stop/reset/replacement sequence |
| Transient underrun/XRUN vs fatal device error | `Underrun`/Xrun is reported without releasing controller; fatal injected `DeviceChanged` releases controller and preserves project; failed loop command rolls back flag | `underrun_event_does_not_release_controller_and_loop_failure_rolls_back`, `injected_device_failure_releases_controller_and_preserves_project` |
| Compile failure while old snapshot playing | Compile error stops old playback (or releases controller if Stop submission fails) and preserves project/session | `compile_failure_stops_a_previous_playing_snapshot` |
| Deferred install + failed Play submission | Newly installed snapshot cancellation/release fail-closed; controller removed; UI stopped/zero; repaint flags cleared | `play_submission_failure_after_deferred_install_releases_controller` |
| Project new/open | Existing failure paths preserve active project/assets; successful replacement stops/clears playback without closing the device manager | Existing `tests/editor_flow.rs`, `tests/gui_kittest.rs`, `tests/new_project.rs`; source review |

## 4. Verification and real-device evidence

### 4.1 Commands and results

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS** — **428 passed, 0 failed, 7 ignored** (ignored: two M2 composition regeneration helpers, domain golden regeneration helper, C5 reference-input regeneration helper, two host-dependent hardware tests, and the new ignored real-device preview test) |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS** — negotiated `48000 Hz, 2 channels, F32`; initial position advanced `57272 -> 782727`; playing Seek target `500000` acknowledged and continued to cycle `801818`; replacement snapshot advanced (`19090`) on the open device after Stop/recompile at the negotiated format; `xruns 0`, `callback errors 0`, `queue overflows 0` |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="JACK Audio Connection Kit" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS** — negotiated `48000 Hz, 2 channels, F32`; position advanced `0 -> 2443636`; playing Seek target `500000` acknowledged and continued to cycle `1110909`; replacement snapshot advanced (`1221818`); `xruns 0`, `callback errors 0`, `queue overflows 0` (non-fatal JACK ALSA client-name truncation warning only) |
| Default-device ignored test run without `CHIPCOMPOSER_TEST_AUDIO_DEVICE` on this host | **FAILED as expected/recorded host limitation** — ALSA default device reported busy (`The requested device is temporarily busy...`); explicit working devices above passed. This is not a release/device-matrix claim. |

The ignored real-device test is deliberately gated and records actual
negotiated format/position/error observations. PulseAudio/JACK results are
host-specific evidence for this environment, not a physical DAC/analog or
cross-platform claim.

### 4.2 Toolchain/environment

Host: Arch Linux with the available system `cargo`/`rustc` toolchain; the
repository pins `1.100.1` in `rust-toolchain.toml` and the current host reports
`1.101.0`, so the pinned-toolchain limitation from prior records remains.
Tests were run on the available system toolchain.

## 5. M4 progress matrix (original roadmap contract)

Legend: **MET** = implemented and verified for the slice; **PARTIAL** =
incremental implementation/evidence exists but the original criterion/task is
not complete; **NOT MET** = not yet implemented/verified; **DEFERRED** =
explicitly outside this first vertical slice/gated later.

### 5.1 Phase 4 tasks

| # | Original roadmap task | Current status | Implementation / evidence | Remaining work |
|---|---|---|---|---|
| T1 | eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PARTIAL** | Existing eframe dock workspace, layout JSON save/restore/reset, settings controls, status bar; no mode navigation/menu/job center. | Mode navigation, menus/command palette/settings contract, job center/background jobs; native UI matrix. |
| T2 | Domain session selection/undo wiring and project new/open/save/recovery | **PARTIAL** | Existing selection/undo/redo, new/open/save; M4 adds new-project template, save/reopen compilation identity evidence, edit invalidation. | Autosave/recovery, background file jobs (synchronous I/O deviation remains), broader validation/recovery policy; native tests. |
| T3 | Section/order arrangement and independent channel pattern management | **PARTIAL** | Existing arrangement matrix, pattern create/duplicate/resize/rename/assign/clear; piano-roll active pattern assignment; new-project channel patterns/starter instruments. | Complete arrangement editing (sections/orders reorder/delete where supported), broader pattern management UI, native tests. |
| T4 | Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PARTIAL** | Existing virtualized tracker, keyboard navigation/entry, selection/edit/undo, effect column 0; virtualization test. | Clipboard, complete effect-column editing, full keyboard-only tracker workflow/native focus/stuck-note tests. |
| T5 | Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PARTIAL** | M4 adds Compile/Play/Pause/Stop/Seek/Loop, cycle position, backend status, playback diagnostics; existing channel headers; production compile/CPAL integration. | Playback scopes UI, monitor meters, complete validation panel foundation, device recovery/retry UX. |
| T6 | Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL** | Existing AccessKit cell/status/selection semantics, shortcut router, focus tests; new transport controls/status are named. | Native screen-reader/keyboard platform verification; resolve egui_dock unnamed splitter limitation if framework adopted; complete shortcut registry/settings. |

### 5.2 Original M4 acceptance criteria

| Criterion | Status | Evidence | Remaining work / limitation |
|---|---|---|---|
| **A1** — Complete keyboard-only tracker workflow and native focus/stuck-note tests | **NOT MET / PARTIAL evidence** | Existing `tests/editor_flow.rs`, `tests/gui_kittest.rs` cover keyboard edits, focus routing, physical vs logical keys, undo/redo; M4 UI keeps tracker keyboard routing and adds named transport controls. | Complete keyboard-only workflow coverage across all tracker/clipboard/effect operations; native OS focus-loss/window-deactivation stuck-note tests; non-US/IME native runs. No stuck-note/note-preview path was added in this slice. |
| **A2** — Standard/stress fixture UI responsiveness and virtualization targets pass | **NOT MET / PARTIAL evidence** | Existing `tracker_virtualizes_large_fixture_rows` (1024-row fixture) and Piano Roll virtualization/accessibility tests; prior Beta report recorded declared-fixture virtualization evidence. | No approved responsiveness/performance targets or standard/stress benchmark evidence for M4; no new M4 target/measurement was invented by this slice. |
| **A3** — Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication | **PARTIAL** | Existing GUI failure-injection tests preserve project/revision/assets on failed open/session-init/save; M4 adds compile-error and unavailable/injected-device-error preservation tests; architecture/source inspection shows GUI consumes compiler/controller rules rather than duplicating hardware rules. | Mock-export failure injection seam not implemented (no exporter in this slice; Phase 8 real exporter recovery remains gated); complete failure-injection matrix over all UI paths/native devices remains. |

**Deliverable status:** **PARTIAL** — the first vertical slice demonstrates a
real new-project → Piano Roll edit → save/reopen → production compile →
mock/CPAL transport path, with mock and real controllers using the same
`PlaybackController` API. It is not a complete M4 deliverable; remaining tasks
and acceptance criteria above are open.

## 6. Remaining M4 work and external gates

- Complete keyboard-only tracker/clipboard/effect workflow and native
  focus/stuck-note tests; define and execute standard/stress UI responsiveness
  targets (without inventing budgets).
- Implement/verify mock-export failure injection preserving session state, and
  retain Phase 8 responsibility for real exporter failure recovery.
- Complete workspace navigation/menus/settings/job center, scopes/monitor
  meters/validation panel foundation, autosave/recovery, and native
  accessibility/platform matrix.
- Resolve existing framework/license gates: ADR-004 candidate tier remains
  provisional, `cargo deny` license findings remain open, project license
  undecided; Phase 0 not exited; ADR-006/production APU/driver gates remain.
- Device lifecycle: CPAL controller opening/teardown is worker-threaded and
  tested on explicit host devices, but automatic `recover_device` UI wiring is
  not implemented (a released faulted controller reopens from the timeline
  start on the next Play, not via ResetVoices at the last acknowledged cycle),
  there is no device-selection UI, the host default ALSA device failed busy on
  this test host while explicit PulseAudio/JACK devices passed, and physical
  device-loss/xrun stress, cross-platform device matrix, and production
  latency claims remain unverified. Loop state is submitted immediately on the
  open worker after CPAL start, leaving a narrow initial-window limitation
  because the existing CPAL start API always prepares loop-enabled. The ignored
  real-device test covers open success/format/position/playing-seek ack/
  replacement; deterministic pending-open success/cancellation paths and
  CPAL Loop/compile-while-Paused behavior do not yet have dedicated test seams.
- The starter-instrument set (IDs 9–12, fixed pulse/triangle/noise defaults,
  row-0 instrument activation, no DMC starter) is an explicitly GUI-owned
  prototype new-project policy for this slice, not an approved domain default
  or project-creation API; no Project JSON v2/domain contract changed.
- `PlaybackManager`/`CompileSummary` are new GUI-local prototype surfaces built
  on the accepted provisional M3 API. They do not freeze that API;
  `docs/16-api-contracts.md` reconciliation remains open.
- M4 remains **not accepted**; acceptance requires independent evidence for
  every original criterion and separate owner direction.

## 7. Changed files in this slice

- `Cargo.toml`, `Cargo.lock`
- `crates/chipcomposer-gui/Cargo.toml`
- `crates/chipcomposer-gui/src/{app,editor,lib,new_project,piano_roll,playback}.rs`
- `crates/chipcomposer-gui/tests/{new_project,playback_flow}.rs`
- `docs/implementation/README.md`
- `docs/implementation/milestone-4-progress.md` (this record)
- `docs/implementation/milestone-4-independent-qa.md` (QA report)

No accepted M1/M2/M3 acceptance record, M2/M3 fixture, APU/engine/audio-output
source, or M4 acceptance status was modified.

## 8. Block 2 — Application stability and recovery (2026-12-28)

**Status:** Block 2 implementation/remediation slice recorded under the ongoing
Mandatory Milestone 4 kickoff. **Mandatory Milestone 4 remains IN PROGRESS /
NOT ACCEPTED**; original §5.1 tasks and §5.2 criteria A1–A3 are unchanged and
not upgraded by this record.

### 8.1 Implemented behavior

- **Autosave and explicit recovery** (`crates/chipcomposer-gui/src/autosave.rs`):
  - Uses the existing native Project JSON v2 package codec
    (`nes_domain::ProjectCodec`) for the project payload. The canonical package
    bytes and recovery metadata header are committed together in one
    atomically replaced recovery artifact (`recovery.chipcomposer`), so a
    failed or interrupted commit leaves the previous valid recovery intact. No
    second project serialization format was added.
  - `EditorState` gained a monotonic `session_id`, `snapshot()` for owned
    save/autosave input, `apply_save_success`/`apply_save_failure`/
    `apply_open_failure` session-checked result application, and
    `restore_recovered` which restores without a source path so the original
    project is never overwritten automatically.
  - Autosave runs on a single-flight bounded background slot. Unchanged
    revisions are a no-op; successive edits coalesce to the newest queued
    request; a monotonic sequence guard skips stale in-flight writes before
    publication (and is rechecked immediately before the artifact rename).
    Failed, interrupted, or stale commits never replace the previous valid
    recovery artifact and never mutate the in-memory project.
  - Recovery scan/load also runs on the bounded background slot. Missing,
    partial, malformed, revision/package-mismatched, metadata-invalid,
    checksum-corrupted, and incompatible recovery data produce explicit
    `Unavailable`/`Invalid` status without crashing or changing the active
    session. Recovery is only applied through an explicit UI/API action; the
    original package bytes stay untouched, the recovered session is marked
    dirty/recovered and uses no source path, and history starts fresh from the
    recovered state so later undo/redo remains consistent. Reconfigure bumps
    the sequence so a stale in-flight result is ignored; an available recovery
    prompt is not silently cleared by New/Open.
  - `AppState::configure_default_autosave`/`configure_autosave` enable it;
    `main` enables the host state directory while test constructors remain
    disabled unless configured. Save completion on a clean editor clears stale
    recovery data off-thread. Normal synchronous `EditorState` Save/Save As/Open
    behavior is preserved.
- **Audio-device failure recovery** (`crates/chipcomposer-gui/src/playback.rs`):
  - Added injectable `DeviceOpener`/`DeviceHandle`/`DeviceRecovery` seams while
    retaining the existing `PlaybackController` contract and CPAL
    implementation (`CpalRecovery::recover` delegates to the existing
    `CpalPlaybackController::recover_device` off the GUI thread).
  - Fatal device failure (`DeviceChanged`, fatal CPAL error codes, engine error
    events) captures the controller's last acknowledged cycle, preserves it in
    fault status, and retains a recoverable handle off the active-controller
    slot. Transient `Xrun`/`Underrun` remains non-destructive and does not tear
    down the stream.
  - `request_recover_device` starts explicit recovery on a bounded worker; the
    result is accepted only if the recovery generation revision/song still
    matches, the backend actually returned success, and the manager then
    applies loop state and resumes Play only when safe. Failed recovery keeps
    the preserved position and backend for retry and reports an actionable
    failure. Recovery command/resume failure is reported without claiming
    playback resumed. Recovery is never claimed before the backend confirms it.
  - Stop, edit/project replacement, and manager shutdown invalidate pending
    opens/recovery/compile jobs; stale recovered/open handles are torn down
    without installing them or starting obsolete playback. A new open (for
    example Play after a fault or Play during recovery) cancels pending
    recovery and releases the faulted recoverable handle through the
    worker-thread teardown path; recovery cancels a pending open before
    starting. Installing a ready handle never overwrites/drops an existing
    handle synchronously; generic handles drop without a worker.
  - `DeviceStatus` and `PlaybackNotification` expose idle/opening/ready/
    recovering/faulted state and actionable async results to the GUI.
- **Blocking work moved off the GUI thread** (`background.rs`, `project_io.rs`,
  `autosave.rs`, `playback.rs`):
  - Added a single-flight/single-queued-request bounded background slot with
    owned requests/results; no unbounded queue or unbounded thread creation.
  - UI Save/Open now run package encode/decode and file I/O on bounded workers
    (`EditorJobs`), with session/revision/generation checks before applying
    results; stale open/save results never replace newer project state.
  - UI Compile/Play use `request_compile`/`request_play`, moving production
    `compile_song` and `TimelineContextFactory::prepare` to bounded workers;
    results are revision/session checked and installed through the existing
    generation-safe replacement contract. Synchronous `compile`/`play` remain
    deterministic test/control APIs.
  - Device open/close/recovery and recoverable faulted-handle teardown run on
    workers; generic handles drop directly. Audio callback code was not
    modified; no `nes-*` crate source changed.
  - `AppState`/status UI shows saved/modified/saving/autosave-failed/recovered
    and opening/saving-package states, plus device recovering/faulted state,
    recover button, and playback/autosave errors in diagnostics. New/Open dirty
    replacement still requires explicit confirmation; Open now gets the same
    confirmation path. Save/autosave/compile/recovery failures preserve the
    in-memory project.

### 8.2 Tests added

- `crates/chipcomposer-gui/tests/autosave_recovery.rs` (12 tests): autosave
  after edits, no-op unchanged autosave, rapid edits with stale-write
  prevention via injected blocking store, interrupted/failed write preserving
  previous recovery and project, explicit recovery without overwriting the
  original plus post-recovery undo/redo consistency, missing/malformed/
  incomplete/incompatible/checksum-corrupted recovery handling, explicit GUI
  recovery prompt, dirty-session confirmation/cancel/confirm UI flow, API
  confirmation refusal, replaced-artifact candidate refresh, New/Open+autosave
  stale-candidate invalidation, and recovery-validation failure preserving
  active project/original package. `autosave.rs` unit tests also cover
  interrupted and stale atomic artifact commits preserving the previous valid
  file.
- `crates/chipcomposer-gui/tests/device_recovery.rs` (14 tests): device fault
  preserving last acknowledged position and explicit recovery, failed recovery
  and retry, resume command failure reporting and later Play recovery, stale
  open completion discarded while newer open installs, cancelled open on
  shutdown, Stop/project-replacement cancellation of pending recovery with no
  obsolete playback, Play-after-fault worker-thread teardown, concurrent
  recovery+Play stale teardown, async compile/play background results, stale
  async compile discarded after newer edit, async Play command failure
  preserving project, explicit unavailable-recovery errors, and GUI fault
  status/recover control.
- Existing `gui_kittest` dirty Open/Save flows updated for explicit
  confirmation and background job completion. Existing playback, new-project,
  editor, piano-roll, tracker, workspace, domain, engine, APU, and audio-output
  tests remain passing.

### 8.3 Commands and exact results

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 456 passed, 0 failed, 7 ignored** (`autosave_recovery` 12 + 2 `autosave` unit tests for atomic commit interruption/stale discard, `device_recovery` 14, `playback_flow` 12 pass / 1 ignored real-device) |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test device_recovery --test playback_flow --test gui_kittest --test new_project --test editor_flow` | **PASS** — 61 passed, 0 failed, 1 ignored real-device across those targets in release |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS** on explicit host PulseAudio device — 48000 Hz / 2 ch / F32, position advanced, playing seek `500000` acknowledged to `801818`, replacement advanced to `19090`, 0 xruns/callback errors/overflows |

### 8.4 Block 2 limitations / remaining work

- Default recovery directory is host state-directory based and has no
  cross-platform settings UI; recovery uses one fixed atomic recovery artifact
  in the recovery directory (one recovery slot, explicit scan at configure
  time).
- Autosave snapshot capture (`project.clone` + asset map copy) and periodic
  revision observation occur on the GUI/control thread; encoding, atomic
  recovery-artifact write, clearing, and recovery load/scan run on the worker.
  There is no time-based debounce timer: coalescing is revision-driven with at
  most one in-flight plus one newest queued request. No separate metadata
  write exists after the single-artifact commit.
- Recovered projects intentionally do not restore undo history (not part of the
  Project JSON v2 package); undo/redo consistency is verified from the
  recovered state onward.
- `EditorState` synchronous `open_path`/`save_path` APIs remain callable on the
  caller thread for tests/external callers; the GUI uses background jobs.
- Device recovery for CPAL delegates to the existing `recover_device`, which
  captures the controller's final acknowledged cycle after stopping the old
  stream. The manager preserves and displays the last acknowledged cycle it
  observed; explicit recovery position/backend confirmation and CPAL host
  behavior on physical device loss remain bounded to deterministic seams and
  the explicit host-device test above.
- No device-selection UI, no production driver/export parity, no physical
  NES/analog claim, no change to Phase 0/ADR/license gates, and no reopening of
  M1–M3. Original M4 tasks T1–T6 and criteria A1–A3 are unchanged.
- Focused independent QA review of Block 2 is recorded in
  `docs/implementation/milestone-4-block-2-independent-qa.md`; final focused
  QA verdict on the remediated snapshot is **PASS WITH FINDINGS** (F1/F2
  resolved; non-blocking observations in QA report §6, including recovery-prompt
  persistence with a dirty active project and retained prototype limitations).
  Block 2/M4 status remains IN PROGRESS / NOT ACCEPTED pending separate owner
  direction and remaining M4 scope.

### 8.5 Changed files in Block 2

- `crates/chipcomposer-gui/Cargo.toml` (unchanged dependencies; no new crate)
- `crates/chipcomposer-gui/src/{background,autosave,project_io}.rs` (new)
- `crates/chipcomposer-gui/src/{app,editor,lib,main,playback}.rs`
- `crates/chipcomposer-gui/tests/{autosave_recovery,device_recovery}.rs` (new)
- `crates/chipcomposer-gui/tests/{gui_kittest}.rs`
- `docs/implementation/milestone-4-progress.md`
- `docs/implementation/README.md`
- `docs/implementation/milestone-4-block-2-independent-qa.md` (QA report)

No accepted M1/M2/M3 record or fixture was modified.

### 8.6 Independent QA remediation (2026-12-28)

Initial focused QA review found two must-fix defects (F1 worker-thread teardown
of a faulted recoverable handle on Play-after-fault / concurrent recovery+Play;
F2 non-atomic package+metadata pair commit). Both were remediated before the
final QA re-review:

- **F1 fix:** `begin_open` now cancels pending recovery and releases/tears down
  the faulted handle through `spawn_ready_teardown` before opening a new device;
  `request_recover_device` cancels a pending open; a shared
  `install_ready_handle` path tears down any previous ready/faulted handle
  through the worker-thread teardown path instead of synchronously replacing or
  dropping it. Regression tests:
  `play_after_fault_tears_down_recoverable_handle_on_worker_thread`,
  `concurrent_recovery_and_play_discards_stale_recovery_and_tears_down_off_thread`.
- **F2 fix:** the recovery package payload and metadata header are committed
  together as one atomically replaced recovery artifact
  (`recovery.chipcomposer`), with an injected pre-rename failure/stale unit test
  proving the previous valid artifact remains intact and temporary files are
  removed. Integration coverage now also includes corrupted package checksum
  rejection. No separate metadata write window remains.
- Also tightened: sequence bump on reconfigure; available recovery prompt not
  silently cleared by New/Open; `Modified (autosaved)` status feedback;
  project I/O errors surfaced in diagnostics; `editor.rs` module note updated.
- Focused QA re-review updated
  `docs/implementation/milestone-4-block-2-independent-qa.md` to **PASS WITH
  FINDINGS** on the remediated snapshot; no must-fix defect remains, and
  non-blocking observations/retained limitations are recorded in the QA report.
  M4 remains IN PROGRESS / NOT ACCEPTED and original A1–A3 statuses remain
  unchanged.

### 8.7 Recovery-integrity remediation (2026-12-28)

Resolves the two remaining recovery-integrity UX findings from the final Block 2
independent QA report §6:

- **Dirty-session confirmation before recovery:** `Recover autosave` on a dirty
  active session opens an explicit `Replace unsaved project with recovered
  autosave?` modal with Cancel/Discard actions. Cancel preserves both the active
  project/revision and the still-available candidate. The API
  `request_apply_recovery(editor, confirm_replace_dirty)` also refuses a dirty
  replacement without explicit confirmation. Recovery application is now an
  asynchronous validate-then-apply flow (`apply_slot`); it verifies the editor
  session/revision, artifact epoch, candidate metadata, and exact artifact
  identity again before applying, and reports failures without modifying the
  active session or original package.
- **Stable candidate identity / stale-prompt prevention:** each recovered
  artifact scan computes a stable `artifact_id` from the exact committed
  artifact bytes (`RecoveryData::artifact_id`). Successful autosave writes,
  clears, reconfiguration, project replacement, and recovery invalidation bump
  the artifact epoch / sequence and cancel or discard stale apply/autosave
  work. A changed artifact refreshes the displayed candidate instead of
  silently applying different data; New/Open followed by autosave invalidates
  the obsolete prompt (no stale `Available` candidate remains). Applying
  recovery also invalidates pre-recovery queued/in-flight autosave snapshots so
  they cannot overwrite the recovered artifact.
- **Regression tests added in `tests/autosave_recovery.rs` (now 12 tests):**
  dirty-session confirmation required + Cancel preservation, UI dirty
  confirmation/Cancel/Confirm flow, candidate replaced after scan refreshes
  without silently applying, New/Open + autosave invalidates stale candidate,
  and recovery validation failure preserves active project and original
  package bytes.

Commands on this snapshot: `cargo fmt --all -- --check` PASS; `cargo check
--workspace --locked` PASS; `cargo clippy --workspace --all-targets --locked --
-D warnings` PASS; `cargo test --workspace --locked --no-fail-fast` PASS — 456
passed / 0 failed / 7 ignored; focused release GUI targets PASS — 61 passed / 0
failed / 1 ignored. Focused independent QA re-verification of this remediation
is recorded in `docs/implementation/milestone-4-block-2-independent-qa.md` §8:
**PASS WITH FINDINGS** — both recovery-integrity findings verified resolved
with no must-fix defect; non-blocking observations documented there. M4 remains
IN PROGRESS / NOT ACCEPTED and original A1–A3 statuses remain unchanged.

## 9. Block 3 — Arrangement and complete musical editing (2026-12-28)

**Status:** Block 3 implementation/remediation slice recorded under the ongoing
Mandatory Milestone 4 kickoff. **Mandatory Milestone 4 remains IN PROGRESS /
NOT ACCEPTED**; original §5.1 tasks and §5.2 criteria A1–A3 are unchanged and
not upgraded by this record. Accepted M1–M3 records, fixtures, `crates/nes-*`,
and the Block 2 autosave/recovery/device behavior remain intact.

### 9.1 Implemented capabilities

- **Arrangement workspace** (`crates/chipcomposer-gui/src/arrangement.rs`,
  `app.rs` Arrangement panel):
  - Displays canonical song/section timeline with cumulative rows and
    measures derived from `SongTiming.rows_per_beat` and order row counts.
  - Shows the five-channel order matrix with pattern IDs/names or explicit
    `(missing pattern)`/`---` markers for empty cells; multi-channel assignments
    are visible and selectable.
  - Displays playback transport/cycle and a named progress bar when the
    compiled summary matches the selected song; selection/playback status is
    visible and updates while transport repaints.
  - Clicking an order cell/channel or occurrence updates the shared
    `TrackerState` selection, channel, row, and thus Piano Roll/Tracker/
    Inspector context; selecting a pattern lists canonical arrangement
    occurrences and navigates back to them.
  - Added practical section/order/song structure commands through existing
    domain operations: create song, create/rename/delete section, create/
    delete order row, set order row count, with domain validation errors
    surfaced through editor status. Empty projects/missing patterns are safe.
- **Pattern management** (Arrangement panel + `arrangement.rs`):
  - Browse patterns by channel filter; display pattern ID, name, channel, row
    count, note count, nonempty rows, assignment-cell count, and use count.
  - Create patterns, rename, resize, duplicate, assign to order cells, clear
    cells, and reuse one canonical `PatternId` at multiple positions without
    duplicating content.
  - Occurrence navigation from selected pattern to arrangement cells and back;
    unused/empty patterns shown explicitly. Referenced patterns cannot be
    deleted (domain rule; GUI also disables delete for used patterns). Unused
    pattern deletion uses an explicit confirmation modal and remains undoable.
  - Stable IDs/references follow existing domain allocation/commands; Project
    JSON v2 persistence unchanged.
- **Musical navigation**:
  - Arrangement/Tracker/Piano Roll/Inspector share canonical selection and
    pattern identity; editing a pattern updates all arrangement occurrences
    because occurrences reference the same pattern.
  - Selection is re-synchronized after undo/redo/reload and cleared/reset on
    New/Open/recovery; pattern browser selection is validated against the
    current project and cleared when missing.
  - Tracker keyboard now supports role-independent Shift+Arrow row-range
    selection and Ctrl+C/X/V clipboard operations in addition to existing
    navigation/entry/undo shortcuts; Arrangement/Inspector/Piano Roll controls
    remain accessible named widgets with existing panel layout.
- **Clipboard** (`crates/chipcomposer-gui/src/clipboard.rs`, Tracker/Piano Roll):
  - Canonical row-range copy/cut/paste and derived note-block copy/cut/paste
    preserving note value/articulation, timing offset, duration (explicit end
    stop), instrument, volume, and ordered effects.
  - Selection boundaries and destination offsets validated; cross-channel paste
    rejected explicitly; destination overflow rejected before mutation;
    missing instrument references rejected; commands planned as one `Batch`
    transaction for atomic apply and undo/redo.
  - Tracker UI buttons + keyboard shortcuts and Piano Roll toolbar buttons use
    the shared clipboard; copy/cut update clipboard only after successful
    command application; errors/cancellations surfaced through editor status.
- **Effect-column editing** (Tracker, Inspector, `tracker.rs`):
  - Tracker displays/edits selectable effect columns 0..=3 (display shows the
    selected column; existing column-0 behavior preserved by default).
  - Inspector displays all effects stored at the selected pattern row, supports
    column selection/edit token/Set effect/Remove effect.
  - Effect events use existing `SetEffect`; domain effect registry validation
    (operand shape/channel support) remains authoritative and rejects invalid
    edits atomically. Ordering remains sorted by column through domain commands.
- **Integration**: autosave/recovery tests include arrangement/pattern edits;
  compile/playback recompiles after structural changes with generation-safe
  snapshot replacement; New Project replacement clears compiled playback,
  clipboard, stale arrangement selection and invalid order selections while
  resolving a valid new-selection state. Existing New Project → Piano Roll →
  Save/Open → Compile → Play workflow tests continue passing.

### 9.2 Domain commands and APIs reused

No new domain command variants, project fields, Project JSON v2 changes, or
domain validation duplication were added. Block 3 uses existing
`DomainCommand`s: `SetNote`, `SetInstrument`, `SetVolume`, `SetEffect`,
`Batch`, `SetOrderPattern`, `SetOrderRowCount`, `CreateOrderRow`,
`DeleteOrderRow`, `CreateSection`, `SetSectionName`, `DeleteSection`,
`CreateSong`, `CreatePattern`,
`DeletePattern`, `DuplicatePattern`, `SetPatternName`, `ResizePattern`; plus
existing `EditorState`, `TrackerState`, `PianoRollState`, and
`PlaybackManager::on_project_edited`/compile/play APIs. `EffectRegistry` and
domain session validation remain the single source of effect validation.

### 9.3 Tests added

`crates/chipcomposer-gui/tests/block3_editing.rs` — 14 tests:
- arrangement timeline, multi-channel reuse, empty/unused patterns, persistence;
- pattern delete rules, rename/duplicate/undo/redo/stable references, occurrence
  count across save/reopen;
- Arrangement UI timeline/channel display, cell selection updates context,
  pattern occurrence navigation, channel filter/unused pattern listing;
- tracker clipboard copy/paste/cut/offsets/overwrite/effects/range selection/
  keyboard shortcuts/cross-channel rejection/out-of-range atomic failure/
  missing-instrument rejection/domain Batch atomic failure/undo-redo;
- piano-roll note-block copy/cut/paste duration preservation and undo/redo;
- effect column insert/edit/remove/order persistence, domain channel/operand
  validation atomic failure, tracker non-zero effect column edit/delete/undo;
- UI Inspector effect editor insert/edit/remove/validation error feedback;
- autosave + recovery preserving arrangement and pattern edits;
- compile/play after arrangement structural change and generation-safe snapshot;
- New Project replacement clearing stale arrangement/clipboard/playback and
  resolving valid new selection;
- section/order structure edits, undo/redo, and save/reopen persistence;
- unused pattern delete confirmation/cancel/confirm/undo UI;
- deleting the last order row leaves Tracker/Arrangement safe with no panic and
  restores a valid selection target when an order row is added again;
- note block ending at the pattern boundary preserves its duration when pasted
  earlier in the pattern (synthetic end Cut, undo/redo).

### 9.4 Commands and results

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 470 passed, 0 failed, 7 ignored** (`block3_editing` 14; all existing Block 1/2 tests pass) |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| `cargo test -p chipcomposer-gui --locked --release --test block3_editing --test gui_kittest --test piano_roll --test playback_flow --test autosave_recovery --test new_project` | **PASS — 57 passed, 0 failed, 1 ignored** |

### 9.5 Block 3 limitations / remaining M4 work

- Original M4 task T1 mode navigation/menus/command palette/job center and
  broader layout/settings contract remain incomplete.
- Original M4 T4 full keyboard-only tracker workflow and complete effect/clipboard
  native focus/stuck-note matrix remain partial; Block 3 adds range keyboard
  selection and clipboard shortcuts but does not claim native OS focus/IME
  matrix or stuck-note tests.
- Original M4 T5 scopes, monitor meters, complete validation panel foundation,
  device-selection UI and device recovery UX beyond Block 2 remain open.
- Acceptance criteria A1 (complete keyboard-only workflow + native
  focus/stuck-note tests), A2 (approved standard/stress responsiveness targets
  and benchmarks), and A3 (full failure-injection matrix + mock-export failure
  injection; Phase 8 real exporter recovery) remain NOT MET/PARTIAL as recorded
  in §5.2. No M4 acceptance is claimed.
- Arrangement playback position is shown as canonical cycle/progress fraction;
  exact timeline-to-order-row playhead highlighting is not implemented because
  the compiled timeline does not expose per-order row markers.
- Clipboard is one app-level pattern clipboard; it is cleared on project
  replacement and does not persist across application restarts (not project
  data).
- Effect editor exposes columns 0..=3 in UI/tracker; domain `SetEffect` accepts
  arbitrary `u8` columns, but practical UI scope is four columns. Strict
  Target/production-driver/export parity is not claimed.
- Focused independent QA review of Block 3 is requested; M4 remains IN
  PROGRESS / NOT ACCEPTED and original §5.1/§5.2 statuses remain unchanged.

### 9.6 Changed files in Block 3

- `crates/chipcomposer-gui/src/arrangement.rs` (new)
- `crates/chipcomposer-gui/src/clipboard.rs` (new)
- `crates/chipcomposer-gui/src/app.rs`
- `crates/chipcomposer-gui/src/tracker.rs`
- `crates/chipcomposer-gui/src/piano_roll.rs`
- `crates/chipcomposer-gui/src/lib.rs`
- `crates/chipcomposer-gui/tests/block3_editing.rs` (new)
- `docs/implementation/milestone-4-progress.md`
- `docs/implementation/README.md`
- `docs/implementation/milestone-4-block-3-independent-qa.md` (QA report)

No accepted M1/M2/M3 record or fixture, `crates/nes-*` source, or Block 2
autosave/recovery/device behavior was modified.

### 9.7 Block 3 QA remediation (2026-12-28)

Initial focused QA review found two must-fix defects and non-blocking accuracy
items. Both must-fix defects were remediated before QA re-verification:

- **F1 — deleting the last order row panic:** `TrackerState::sync_to_project`
  now handles an empty `section.orders` list explicitly (clears order selection,
  row, and row range anchor; keeps song/section) instead of indexing order 0.
  Added `deleting_last_order_row_keeps_tracker_and_arrangement_safe` covering
  domain delete, tracker sync/navigation/clipboard safety, full App render of
  an empty-order section, and restoring a valid target after adding a row.
- **F2 — pattern-end note clipboard duration:** `copy_note_block` now always
  records a synthetic end stop (`Cut` when no explicit stop exists) even when
  the source note reaches the pattern boundary; `plan_paste` omits the stop when
  pasting at the destination boundary and writes it when pasting earlier,
  preserving duration. Added
  `note_block_at_pattern_end_preserves_duration_when_pasted_earlier` with
  undo/redo checks.
- Non-blocking accuracy updates: arrangement/diagnostic navigation now clears
  stale row-range anchors; pattern-browser label says `nonempty rows` rather
  than `used cells`; `SetSongName` removed from the GUI-issued command claim
  (still exercised by section structure test); `DuplicatePattern` and
  section/order/song structure coverage explicitly tested.
- Focused independent QA re-verification of this remediation is recorded in
  `docs/implementation/milestone-4-block-3-independent-qa.md`: **PASS WITH
  FINDINGS** — both must-fix defects verified resolved with deterministic
  regression tests and no new must-fix defect; non-blocking observations are
  listed in the QA report. Current validation on this remediated snapshot:
  workspace 470 passed / 0 failed / 7 ignored; focused release GUI targets 57
  passed / 0 failed / 1 ignored; fmt/check/clippy/doc pass. M4 remains IN
  PROGRESS / NOT ACCEPTED and original A1–A3 statuses remain unchanged.

## 10. M4 completion slice — remaining tasks/criteria evidence (2026-12-28)

**Status:** Implementation/completion slice recorded under the ongoing
Mandatory Milestone 4 kickoff. **Mandatory Milestone 4 remains IN PROGRESS /
NOT ACCEPTED**; this section supplies evidence for the previously open M4
tasks/criteria but does not record owner acceptance, freeze any API, or
authorize another milestone. Accepted M1–M3 records, fixtures, `crates/nes-*`
sources, Block 2 autosave/recovery/device behavior, Block 3 arrangement/editing
behavior, and the audio callback architecture remain unchanged.

### 10.1 Implemented completion capabilities

- **Shortcut router, modes, menus/status/job center (T1/T6):**
  `crates/chipcomposer-gui/src/shortcuts.rs` adds a deterministic
  `ShortcutRouter`/`ShortcutAction` registry for mode switches, project
  actions, undo/redo, clipboard, compile/transport/panic/loop, tracker focus,
  command palette, monitor, job center, settings, and layout save/reset; the
  settings dialog displays the bound labels. `app.rs` adds `AppMode` (Compose,
  Instruments, Samples, Arrange, Export), mode navigation in the top bar,
  File/Edit/Transport/View menus, a command palette, job center modal, settings
  modal, monitor modal, explicit status/job/validation/mock-export surfaces,
  and focusable Open-path control. The command palette requests query focus on
  open and supports Up/Down selection plus Enter execution as well as clicking;
  global shortcuts are blocked while palette/settings/job/monitor/confirmation
  modals are open. Mode views are explicit foundations: Samples
  (virtualized for the 1,024-record fixture), Instruments (32-instrument
  fixture scope), and Export are inspection/review surfaces, not production
  import/export workflows.
- **Tracker keyboard workflow and focus/stuck-note safety (A1/T4):**
  `tracker.rs` adds held-physical-key tracking, `handle_focus_lost()`,
  `Ctrl+A` row-range selection, `Ctrl+E`/`Ctrl+Shift+E` effect-column cycling,
  updated keyboard help, and coherent `Shift+Arrow` range/copy/cut/paste/undo
  routing with existing domain commands. `PanelsState::handle_window_focus_loss`
  clears held keys, partial entry, and piano-roll drag state; `render_app`
  detects the egui `input.focused` true→false transition and `TrackerState`
  rendering now zeroes row item spacing before `show_rows` viewport math so
  far-jump focus/scroll targets render correctly.
- **Standard/stress fixtures, virtualization, responsiveness (A2):**
  `tests/common/m4_fixtures.rs` builds the docs/04 §1 structural standard
  fixture (5 songs, 32 orders/song, 64 rows/order, 5 channels, 32 instruments,
  4 DMC samples of 2,033 bytes / 8,132 bytes total, all `16L+1`) and a bounded
  stress fixture (maximum 65,536 orders/song, 4,096 patterns, 1,024 rows,
  4 effect columns where applicable, 1,024 DMC samples at maximum 4,081-byte
  length). `tests/responsiveness.rs` measures release fixture load/save/frame
  p95 against existing docs/04 thresholds where applicable, and asserts
  bounded widget creation for tracker cells, arrangement order rows, piano-roll
  note widgets, bounded arrangement pattern-assignment controls, Samples-mode
  records, Instruments-mode fixture controls, and tight total accessibility
  nodes. Tracker/order lists, the piano-roll "Assign pattern" list, the
  Arrangement "Assign pattern to selected cell" picker (virtualized above six
  patterns), and Samples mode use virtualized `show_rows`; the Arrangement
  summary caches pattern use counts/limited occurrences per session/revision
  and computes only visible order timeline rows instead of allocating a full
  65,536-order timeline each frame. No new performance target was invented: the
  release assertions use NFR-UI-001's existing 16.7 ms p95 gate and NFR-UI-004's
  provisional 500 ms load / 250 ms save targets as environment evidence, not an
  owner-approved reference-hardware baseline. The fixture is a UI-structural
  workload: the stress DMC records use synthetic hashes/overlapping placements
  without package assets and are not a hardware-valid largest DMC-bank/package
  fixture; the 10-minute rendered-audio workload remains outside this GUI test;
  Instruments mode is scoped to the fixture's 32-instrument catalog.
- **Background validation (T5):** `crates/chipcomposer-gui/src/validation.rs`
  adds a bounded single-flight background validation worker that calls domain
  `validate_project` / static-hardware / provisional effect-registry rules,
  checks session and revision before applying results, discards stale results,
  and exposes current/stale/pending/error state to the Diagnostics panel.
  Hardware/driver rules remain in domain/hardware crates; the GUI duplicates no
  timer/channel/hardware tables.
- **Mock-export failure injection and failure matrix (A3):**
  `crates/chipcomposer-gui/src/mock_export.rs` is an explicit no-artifact
  failure-injection seam (InjectedValidation/InjectedWrite/InjectedVerification,
  stale-result discard) using the existing domain integrity validation path.
  It never writes export artifacts or claims production export; real exporter
  failure recovery remains Phase 8. Tests cover project/session/asset/revision
  preservation across malformed open, failed save, rejected command, compile
  failure, injected device failure, mock-export failures, and background
  validation.
- **Monitor/scopes and device-selection UX (T5):**
  `playback.rs` exposes bounded `CompileSummary::activity_bins` (64-bin
  operation density) and `output_activity_scope()`, panic silence, and
  `configure_cpal_output(AudioOutputConfig)`. The Monitor modal displays the
  compiled timeline activity scope and per-channel project-pattern activity
  meters (explicitly labeled as bounded GUI projections, not live audio
  waveforms/levels), position/transport/device status. Settings exposes an
  output-device name field and Apply action that releases active playback
  safely off-thread via the existing CPAL/device lifecycle; Block 2 explicit
  recovery UI/status remains intact. No audio callback code was modified.

### 10.2 Original roadmap task status after completion slice

| # | Original task | Status after evidence | Evidence / remaining limitation |
|---|---|---|---|
| T1 | eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **MET for implemented deterministic scope** | Existing workspace layout tests + `m4_completion` mode/menu/keyboard-palette/job center/settings/monitor tests + modal shortcut blocking; job center remains status-only; native OS window-manager/desktop polish not claimed. |
| T2 | Domain session selection/undo wiring and project new/open/save/recovery | **MET for implemented deterministic scope** | Existing editor/new-project/gui tests, Block 2 autosave/recovery tests, background I/O jobs; sync `EditorState` test APIs retained. |
| T3 | Section/order arrangement and independent channel pattern management | **MET for implemented deterministic scope** | Block 3 14 tests + existing arrangement/pattern tests + virtualized assignment picker/cached summaries; no new domain commands/format changes. |
| T4 | Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **MET for implemented deterministic scope** | `keyboard_only_tracker_workflow_and_focus_loss_guard`, `render_app_window_focus_loss_clears_stuck_keys_entry_and_drag`, Block 3 clipboard/effect tests, tracker virtualization; non-US IME/native screen-reader verification not run. |
| T5 | Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **MET for implemented deterministic scope** | Existing transport/playback tests + monitor scope/activity assertions + background validation stale/current tests + virtualized Samples mode/device selection; scope/meters are projections, not live audio meters; validation worker is bounded single-flight (snapshot cloning on GUI thread, no cancellation control). |
| T6 | Accessible semantic cell/current-selection model and keyboard shortcut router | **MET for implemented deterministic scope** | AccessKit cell/status/labels tests + shortcut registry/default dispatch/mode/palette/settings display tests; native platform screen-reader matrix remains external verification. |

### 10.3 Original M4 acceptance criteria evidence

| Criterion | Status after evidence | Evidence | Retained limits / owner gates |
|---|---|---|---|
| **A1** — Complete keyboard-only tracker workflow and native focus/stuck-note tests | **MET for deterministic egui/eframe focus path** | `keyboard_only_tracker_workflow_and_focus_loss_guard` covers focused-cell keyboard navigation, note/instrument/effect entry, `Ctrl+A` range, `Ctrl+C/V`, undo/redo, held physical key/partial entry clearing; `render_app_window_focus_loss_clears_stuck_keys_entry_and_drag` covers the `render_app` `input.focused` loss transition clearing held key, entry, piano-roll drag and reporting status. Existing physical/logical key tests preserved. | Headless kittest/egui input-path evidence; no physical OS window-manager/non-US IME or native screen-reader test was executed. No stuck-note/note-preview audio path is added. |
| **A2** — Standard/stress fixture UI responsiveness and virtualization targets pass | **MET for measured host/developer release evidence** | Release `responsiveness` run asserts bounded virtualized cells/order rows/note widgets/assignment controls/Samples-mode nodes and tight total accessibility nodes, passing docs/04 UI thresholds on this host (post-remediation latest release p95 standard ≈2.0 ms, stress ≈2.5 ms; standard load/save sub-millisecond warm; observed assignment controls=8, a11y nodes=630; §10.4). Tests assert in optimized builds: standard p95 ≤16.7 ms, load ≤500 ms, save ≤250 ms; stress p95 ≤16.7 ms. | Host measurement is not an approved reference-hardware 10-run baseline; structural UI fixture omits 10-minute audio workload and stress DMC records are not hardware-valid package/DMC-bank data; Instruments mode scoped to 32-instrument fixture; physical device matrix outside this UI test. |
| **A3** — Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery verified in Phase 8; no GUI hardware-rule duplication | **MET for current scope** | `failure_injection_matrix_preserves_project_and_recovery_state` covers corrupt package open, failed save destination, rejected domain transaction, compile failure, injected device failure, background validation; `mock_export_failure_injection_preserves_session_and_discards_stale_results` covers all injected failure modes, success receipt, stale-result discard, UI status, and project/revision/asset/status preservation. Validation/default conflict uses domain validation/static-hardware/effect-registry APIs; no GUI hardware rule tables. | Mock export is explicitly a no-artifact seam; real exporter failure recovery/production export parity remains Phase 8/gated. No production driver/license/Phase 0 exit claim. |

### 10.4 Verification commands on the completion snapshot

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 481 passed, 0 failed, 7 ignored** (includes `m4_completion` 9, `responsiveness` 2, Block 3 14, all Block 1/2 and core crate suites) |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| Focused release command: `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test block3_editing --test device_recovery --test editor_flow --test gui_kittest --test m4_completion --test new_project --test piano_roll --test playback_flow --test responsiveness -- --nocapture` | **PASS — 92 passed, 0 failed, 1 ignored** (real-device test) |
| Release responsiveness representative output | `M4 standard fixture: load≈0.65 ms save≈1.06 ms p95_frame≈2.05 ms tracker_cells=100/1280`; `M4 stress fixture: p95_frame≈2.52 ms tracker_cells=100/20480 order_rows=2/65536 note_widgets=20 assignment_controls=8 a11y_nodes=630` (post-remediation host/toolchain-dependent evidence, not reference-hardware baseline) |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS** — 48000 Hz / 2 ch / F32; position advanced `19090 -> 782727`; playing seek `500000` acknowledged and advanced to `801818`; replacement snapshot advanced to `19090`; `xruns 0`, `callback errors 0`, `queue overflows 0`. Host-specific explicit-device evidence only. |

Host/toolchain limitation unchanged: repository pins `rust-toolchain.toml`
1.100.1 while host reported 1.101.0; tests used available system toolchain.
No physical NES/analog, production driver/export parity, Phase 0 exit,
ADR-004/006 approval, or project license/FamiStudio provenance approval is
claimed.

### 10.5 Completion slice changed files

- `crates/chipcomposer-gui/src/{app,arrangement,lib,playback,piano_roll,tracker}.rs`
- `crates/chipcomposer-gui/src/{shortcuts,validation,mock_export}.rs` (new)
- `crates/chipcomposer-gui/tests/common/{mod,m4_fixtures}.rs`
- `crates/chipcomposer-gui/tests/{m4_completion,responsiveness}.rs` (new)
- `docs/implementation/milestone-4-progress.md`
- `docs/implementation/README.md`

No accepted M1/M2/M3 record, fixture, or `crates/nes-*` source was modified.
Focused independent QA of this completion slice is recorded in
`docs/implementation/milestone-4-completion-independent-qa.md`; M4 acceptance
remains a separate owner decision.

### 10.6 Completion-slice QA remediation (2026-12-28)

Independent QA initially returned an advisory FAIL citing two must-fix defects
(plus non-blocking limits); remediation was implemented and re-verified:

- **F1 — unbounded Arrangement pattern-assignment widgets / A2 masking:**
  `show_arrangement_panel` now uses a bounded virtualized `show_rows` picker
  for channel-compatible patterns when more than six exist (small catalogs keep
  the existing inline row). Arrangement pattern use counts and limited
  occurrence summaries are cached in `ArrangementState` by
  `(session_id, revision)` (invalidated on project replacement/revision), and
  visible order-matrix rows compute `order_timeline_row` plus combined section
  totals without allocating the full 65,536-order timeline vector per frame.
  `show_samples_mode` now virtualizes the 1,024-record stress sample list.
  `tests/responsiveness.rs` asserts `assignment_controls < 32`, total
  accessibility nodes `< 1500`, Samples-mode nodes `< 400`, and Instruments
  mode stays within the 32-instrument fixture; observed stress output is
  `assignment_controls=8 a11y_nodes=630` and release stress p95 ≈2.5 ms. The
  stress fixture remains explicitly a structural UI fixture (synthetic DMC
  hashes/overlapping placements/no assets; no 10-minute audio workload).
- **F2 — command palette advertised keyboard Enter but was click-only:**
  opening via shortcut/menu now requests query-field focus, the palette supports
  Up/Down selection among matching commands and Enter execution (while keeping
  click execution), and the modal text states the selection behavior.
  `tests/m4_completion.rs` now drives open shortcut → focused query → text
  filter → Enter, ArrowDown+Enter selection, and click execution through the
  kittest input path. Global shortcuts are also blocked while monitor or
  confirmation modals are open (and the test verifies shortcuts do not change
  state behind the monitor modal).
- **Re-verification on the remediated snapshot:** workspace tests pass (481
  passed/0 failed/7 ignored), focused release GUI targets pass (92 passed/0
  failed/1 ignored), fmt/check/clippy/doc pass; independent QA re-review is
  recorded in `docs/implementation/milestone-4-completion-independent-qa.md`
  with final advisory verdict **PASS WITH FINDINGS** (F1/F2 resolved; no new
  must-fix defect; non-blocking native/reference-hardware/export/gate
  limitations disclosed). M4 remains IN PROGRESS / NOT ACCEPTED; no gate/owner
  decision is implied.

## 11. Acceptance-preparation record (2026-12-29)

The final owner-acceptance preparation package is recorded in
[`milestone-4-acceptance-preparation.md`](milestone-4-acceptance-preparation.md).
It reviews the original Phase 4 contract against existing Block 1–3 and
completion evidence/final QA, records criterion/task dispositions, resolves
each residual limitation against the exact acceptance wording, and recommends
**NOT READY FOR ACCEPTANCE** because original A1 native focus/stuck-note tests
(and strict A2/T5/T6 evidence scope) are not fully satisfied. It does not
accept or close M4, modify implementation/tests/QA evidence, or imply any
owner/gate decision. **M4 remains IN PROGRESS / NOT ACCEPTED.**

## 12. A1 closure — native keyboard, focus and stuck-note verification (2026-12-29)

**Status:** Focused A1 implementation, PreviewStop saturation correction, and
native-core/manual evidence recorded; final independent QA re-review verdict
**A1: PARTIAL (no must-fix implementation defect; five supporting `docs/12` §8
manual/native cases remain unexecuted environment limitations)**. **M4 remains
IN PROGRESS / NOT ACCEPTED**; this section does not accept M4, modify M1–M3
records, or reopen other M4 criteria. Independent QA is recorded in
`docs/implementation/milestone-4-a1-independent-qa.md` (initial §§1–6 plus
final re-review §7).

### 12.1 Original A1 requirement

From `docs/13-development-roadmap.md` §6:

> **Complete keyboard-only tracker workflow and native focus/stuck-note tests.**

Supporting `docs/12-testing-strategy.md` §8 requires tracker keyboard-only
selection/paste/resize/undo, physical-key note release on focus loss/window
deactivation/dock drag with no repeats/stuck notes across US/Dvorak/AZERTY and
IME cases, and native platform/keyboard verification.

### 12.2 Implementation changes and affected files

- **Engine direct-APU preview command path** (`crates/nes-engine/src/command.rs`,
  `controller.rs`, `compiler.rs`, `context.rs`, `lib.rs`; new
  `crates/nes-engine/tests/preview.rs`):
  - Added bounded/allocation-free `PreviewRegisterWrite`, `PreviewWrites`
    (max 8), `PreviewNoteCommand`, and `PreviewStopCommand`; added
    `TransportCommand::PreviewNote/PreviewStop` and
    `PlaybackCommand::PreviewNote/PreviewStop`.
  - Added `preview_note_command(project, channel, instrument, note)` reusing
    canonical compiler note/instrument/register encoding; typed `PreviewError`
    covers missing/incompatible instruments, out-of-range/unsupported notes,
    capacity, and explicit `DmcPreviewUnsupported` for A1.
  - `TimelineContext` owns a bounded preview APU using the existing
    `nes_apu::Apu` and `render_mono_frames`; PreviewNote/PreviewStop apply
    compiled writes, output preview while transport is stopped/paused, mix
    safely while playing, and release preview on Stop/PanicSilence; no new
    engine/APU/sequencer architecture or callback allocations were added.
  - `MockPlaybackController` records preview commands without changing
    transport; `CpalPlaybackController::submit` maps both commands through the
    existing bounded RT command ring (`crates/nes-audio-output/src/controller.rs`,
    with deterministic tests in `controller_c4_tests.rs`).
- **GUI audition and focus-loss cleanup** (`crates/chipcomposer-gui/src/playback.rs`,
  `tracker.rs`, `app.rs`, `lib.rs`):
  - `PlaybackManager` exposes `preview_note`, `preview_stop`, and
    `stop_all_previews`, tracking active stop writes per channel and clearing
    state on OS/widget focus loss, Stop, PanicSilence, project edit/replacement,
    device configuration/fault/teardown, or missing controller. It reuses the
    existing `PlaybackController`/engine contract and never mutates the project.
  - `TrackerState` adds explicit opt-in `audition_physical_keys` (default off,
    accessible “Audition physical keys” checkbox) and bounded
    `PhysicalAuditionEvent` emission on physical-key press/release, resolving
    channel/note/instrument from canonical pattern data; disabling audition or
    losing focus clears pending audition state.
  - `app.rs` flushes audition events through PlaybackManager and stops all
    previews during window/widget focus-loss cleanup; status reports
    `Window focus lost: pending keyboard/drag/preview input cleared.`
- **Native focus-state hardening and keyboard-layout coverage**
  (`crates/chipcomposer-gui/src/app.rs`, `main.rs`, `piano_roll.rs`;
  new `tests/native_focus.rs`, `tests/keyboard_layout_ime.rs`):
  - Observes `InputState::focused`, `ViewportInfo::focused`, `Event::WindowFocused`,
    and hidden/minimized eframe `App::logic`; detects same-frame transient
    loss/gain, quarantines stale keyboard/text/IME/paste/copy/cut events on
    transition/unfocused frames, clears held keys/partial entry/piano drag,
    stops previews, blocks stale repeats and global shortcuts during
    transition/modal frames, and clears on widget focus/dock-drag changes.
  - Preserves physical-key music mapping vs logical shortcut mapping and adds
    deterministic tests for US/Dvorak/AZERTY and IME event behavior.
- **Native verification harness/procedure** (`crates/chipcomposer-gui/examples/native_a1_probe.rs`,
  `scripts/native_a1_probe.sh`, `scripts/a1_xtest.c`,
  `scripts/a1_pcm_stats.rs`, `NATIVE_A1_VERIFICATION.md`):
  - Launches the real eframe/egui `render_app` path under native KWin/XWayland
    (`DISPLAY=:1`), emits JSONL focus/input/preview/CPAL state, injects X11 key
    events into the focused client, performs real KWin window
    minimization/restore, and optionally records/verifies PCM through a real
    PulseAudio monitor capture.

### 12.3 Keyboard-only workflow verification

Existing tests remain green: `tests/m4_completion.rs` 9/9 (keyboard
navigation/entry/effect/range/clipboard/undo plus focus-loss regression),
`tests/editor_flow.rs` 10/10 (including physical-vs-logical key regression),
`tests/gui_kittest.rs` 7/7, `tests/piano_roll.rs` 6/6, and new
`tests/preview_audition.rs` 11/11. Audition is opt-in; disabling it preserves
existing physical-key note entry with no preview commands
(`physical_keys_without_opt_in_audition_still_edit_without_emitting_preview`).

### 12.4 Native focus/window-deactivation verification

Native script `bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` PASS
on this host (KDE Plasma Wayland/XWayland, `DISPLAY=:1`):

- Seed state visible after real focus: `physical_piano_mode=true`,
  `audition_physical_keys=true`, partial entry `tracker_entry="C-"`, synthetic
  piano drag `piano_drag=true`.
- Real X11 physical `Z` press through winit/egui produced
  `held_physical_keys=1` (and preview state in audio run).
- Real KWin minimization/deactivation logged hidden `App::logic` focus loss:
  `window_focused=false`, `held_physical_keys=0`, `tracker_entry=null`,
  `piano_drag=false`, status `Window focus lost: pending keyboard/drag/preview
  input cleared.`
- Restore logged focus gain and `focus_transition_guard=true`; next frame
  cleared the guard. Stale key release after return left `held_physical_keys=0`
  and revision unchanged. Fresh `Z` press produced `revision=2`; duplicate
  press without release logged `repeat=true` and left revision at `2`; release
  cleared held state. `Ctrl+4` after transition changed mode to `Arrange`.
- Modal scenario: `Ctrl+4` while job-center modal was open left mode `Compose`;
  no `Arrange` state appeared.
- Logs: `/tmp/chipcomposer-a1-native/focus.jsonl` and `modal.jsonl`.
- Additional deterministic native/window tests: `tests/native_focus.rs` 7/7
  covers focus event same-frame quarantine, transient loss/gain, hidden logic
  path, focus-return guard, stale repeats, widget focus loss, and dock-drag
  cancellation.

### 12.5 Stuck-note/note-release verification

- Deterministic engine tests (`nes-engine` `tests/preview.rs` 7/7) verify
  pulse/pulse2/triangle/noise preview write encoding, typed invalid/DMC
  rejection, nonzero PCM while held, exact silence after PreviewStop/Stop/
  PanicSilence, playing-timeline compatibility, checkpoint/restore, and
  zero-allocation preview callback measurements.
- Deterministic GUI/controller tests (`tests/preview_audition.rs` 11/11;
  `nes-audio-output` preview adapter tests) verify physical key press emits
  `PreviewNote` with matching compiler writes/channel/note/instrument, release
  emits matching `PreviewStop`, widget/focus loss stops all active channels,
  stale release is harmless, project edit/undo/Stop/Panic/device-fault/
  configure/release cleanup clears state, same-channel older release does not
  stop a newer preview, and modal shortcuts stay blocked.
- Real CPAL/PulseAudio native audio scenario:
  `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash crates/chipcomposer-gui/scripts/native_a1_probe.sh`
  PASS. CPAL ready at `48000 Hz / 2 channels / F32`, transport `Stopped`.
  Physical `Z` produced `preview_active_channel_count=1`,
  `preview_active_channels=["Pulse1"]`, `preview_note_submit_count=1`,
  `preview_error=null`; native minimize produced `window_focused=false`,
  `preview_active_channel_count=0`, `preview_stop_submit_count=1`,
  `held_physical_keys=0`, `xrun_count=0`, `callback_error_count=0`.
  PulseAudio monitor capture (`parec` default sink `.monitor`, raw s16le 48 kHz
  mono; `/tmp/chipcomposer-a1-native/audio_preview.raw`):
  123,904 samples (2581.3 ms); leading 300 ms RMS `0.0`, peak `0`, nonzero `0`;
  middle RMS `7123.8`, peak `12114`, nonzero `40,960` samples; trailing 500 ms
  after native focus loss RMS `0.0`, peak `0`, nonzero `0`; `pcm_stats: PASS`
  (`/tmp/chipcomposer-a1-native/pcm_stats.txt`). Independent QA reproduced the
  same claim with minor capture-length variance (`124,416` samples / `2592.0`
  ms, middle RMS `7102.6`, peak `12114`, nonzero `40,960`; leading/trailing
  exact zero). This proves real sounding preview output while held and silence
  after focus loss while the physical key remains held, not merely GUI flag
  clearing.
- Real CPAL regression check:
  `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p
  chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture
  --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format`
  PASS (48000 Hz/2ch/F32, seek/replacement evidence, 0 xruns/errors/overflows).

### 12.6 Keyboard layout and IME verification

- `tests/keyboard_layout_ime.rs` 3/3 covers physical piano positions under
  US/Dvorak/AZERTY logical-key differences, logical shortcut matching
  (Ctrl+C/Ctrl+Z on non-US layouts), no physical-only shortcut inference, and
  IME Preedit/Commit events not corrupting tracker text/entry.
- Environment limitations are recorded in `NATIVE_A1_VERIFICATION.md` with
  reproducible manual procedures: live `setxkbmap dvorak`/`fr` layout switching
  (deterministic test uses distinct logical/physical events; `setxkbmap` live
  session changing not automated), real IME daemon (none running; tracker
  intentionally consumes Event::Text and ignores Ime events, pinned by test),
  real hardware repeat/Alt+Tab/dock-separator drag/native-Wayland
  (XTest fake injection is inert on KWin/XWayland, so XSendEvent + real KWin
  minimize is used; X11-native wayland input injection remains manual).

### 12.7 Exact automated and manual test results

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 518 passed, 0 failed, 7 ignored** (final saturation snapshot; includes `nes-engine` preview 7, `nes-audio-output` unit 38 with preview adapter coverage, GUI `preview_audition` 16 including saturation tests, `native_focus` 7, `keyboard_layout_ime` 3) |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS — 126 passed, 0 failed, 1 ignored** (final saturation snapshot; ignored real-device playback test; includes `preview_audition` 16, `native_focus` 7, `keyboard_layout_ime` 3, `m4_completion` 9, `responsiveness` 2) |
| Explicit PulseAudio playback_flow real-device test | **PASS** — 48000 Hz/2 ch/F32, seek/replacement evidence, 0 xruns/errors/overflows |
| `bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | **PASS** — real KWin minimize/restore, focus cleanup, stale/repeat key, shortcut transition, modal blocking; logs `/tmp/chipcomposer-a1-native/{focus,modal}.jsonl` |
| `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | **PASS** — real CPAL preview active/stop plus PulseAudio monitor capture stats above; `pcm_stats: PASS` |

Host/toolchain limitation unchanged: repository pins `rust-toolchain.toml`
1.100.1 while host reports 1.101.0; no pinned-toolchain run was available.
Physical NES/analog validation, production driver/export parity, and Phase 0/
ADR/license gates remain outside this A1 evidence.

### 12.8 Remaining limitations

- Native verification uses the current Linux KDE Wayland/XWayland host
  (`DISPLAY=:1`); X11 key injection uses `XSendEvent` because XTest fake events
  are inert in this session. Live Dvorak/AZERTY layout switching, real IME
  daemon input, Alt+Tab/Show Desktop, native Wayland key injection, real
  hardware repeat, real pointer dock-separator drag, and screen-reader/manual
  platforms remain documented manual procedures rather than automated runs.
- Physical-key audition is opt-in and covers chromatic pulse/triangle (matching
  existing physical piano mode); Noise/DMC physical-key audition is not
  implemented, and DMC preview returns typed `DmcPreviewUnsupported` rather
  than a fallback. Preview requires an already-ready PlaybackController (the
  native audio scenario opens one through the existing Play/Pause/Stop
  lifecycle); no automatic device-open path was added for A1.
- Triangle stop uses the canonical cut encoding; when no preview channel
  remains active the context gates output to exact silence. If another preview
  channel remains concurrently, triangle held-DAC behavior from FR-INS-022
  remains possible rather than an immediate zero DAC step.
- QA non-blocking robustness note F1: `PlaybackManager` clears tracked preview
  state before a failed `PreviewStop` submission (`SubmitError::Full`), so
  command-ring saturation could leave an already-applied preview sounding until
  Stop/PanicSilence/teardown; the verified/native scenarios had no queue
  overflow. A future hardening pass can retain/retry stops or issue fail-closed
  Stop/Panic on saturation; this is not a must-fix on the verified A1 scope.
- Preview uses the existing direct-APU engine path for audition only; it is not
  an export/target-driver feature, and no M4 acceptance or unrelated A2/T5/T6
  closure is claimed.

### 12.9 Independent QA and owner-decision status (2026-12-29)

Independent QA report: `docs/implementation/milestone-4-a1-independent-qa.md`.

- **QA verdict: A1 PARTIAL; zero must-fix implementation defects.**
- QA independently reproduced `cargo fmt --all -- --check`, `cargo check
  --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D
  warnings`, `cargo test --workspace --locked --no-fail-fast` (**513 passed, 0
  failed, 7 ignored**), `cargo doc --workspace --no-deps --locked` PASS,
  `cargo test -p chipcomposer-gui --release --locked` (**121 passed, 0 failed,
  1 ignored**), explicit PulseAudio `playback_flow` PASS, native basic probe
  PASS, and native real-CPAL/PulseAudio capture PASS (`pcm_stats: PASS`).
- **Verified rows:** keyboard-only tracker workflow; opt-in audition default
  off; existing engine/`PlaybackController` reuse with no GUI APU duplication;
  allocation-free preview callback; focus/widget/edit/Stop/Panic/device-fault/
  configure/release preview cleanup; native KWin minimize/deactivation focus
  cleanup and hidden `App::logic`; no-repeat/stale-release behavior; real CPAL
  preview plus real PulseAudio capture proving audible output while held and
  exact zero after native focus loss while the key remains held.
- **PARTIAL reason (not waived):** live Dvorak/AZERTY `setxkbmap` sessions, a real
  IME daemon, Alt+Tab/Show Desktop, native Wayland (non-XWayland) input, real
  hardware repeat, and real pointer dock tab/separator drag remain documented
  reproducible manual procedures (`NATIVE_A1_VERIFICATION.md`); the automated
  native probe forces X11/XWayland and uses `XSendEvent` because XTest fake
  events are inert in this session. Deterministic tests cover corresponding
  layout/IME/widget/drag state logic, but those manual native cases are not
  claimed as executed or waived.
- **Non-blocking QA findings:** F1 command-ring saturation stop edge above;
  disclosed chromatic-only opt-in preview/DMC typed unsupported/ready-controller
  requirement/triangle held-DAC caveat; minor test-comment clarity; minor PCM
  capture-length variance; README/status index not yet naming A1 closure;
  `docs/16` proposed preview shape reconciliation; host Rust 1.101.0 vs pin
  1.100.1 and unrun external gates.
- **Owner action needed:** decide whether the documented manual-procedure
  coverage is acceptable for A1 or require the remaining native/manual matrix
  runs before treating A1 as PASS. This record does **not** mark A1 PASS, M4
  accepted, or M4 closed.

### 12.10 PreviewStop saturation correction and remaining native/manual matrix (2026-12-29)

#### PreviewStop saturation correction

QA non-blocking F1 was addressed as a focused robustness correction without a
second command architecture or unbounded queue:

- `PlaybackManager` now keeps unconfirmed preview stops in a bounded
  per-channel `preview_pending_stops` map instead of clearing active state before
  a failed submit. `preview_active_channel_count`/`preview_active_channels`
  include both active and pending-stop channels until delivery is accepted.
- `preview_stop`/`stop_all_previews` remove a channel only on accepted
  `PreviewStop`; `SubmitError::Full` moves/retains it as pending and sets
  `preview_error`. `poll()` retries pending stops; `needs_repaint()` remains true
  while pending so the UI keeps polling. `BetaApp::logic` also polls/requests
  repaint for pending stops while minimized/hidden.
- Stop, PanicSilence, project edit/replacement, device fault/teardown, and
  configure retain fail-safe semantics: delivered `Stop`/`PanicSilence` clear
  preview state because the engine context releases preview internally;
  controller release/teardown/config/fault paths clear preview state in the
  same synchronous fail-safe path that removes the controller and schedules
  worker-thread teardown; `preview_note` supersedes an older pending stop
  on the same channel once the new note submission succeeds.
- New deterministic tests in `tests/preview_audition.rs` (16 total; 5 added)
  prove: single-channel and multi-channel `PreviewStop` saturation retains
  active/unconfirmed GUI state and recovers on `poll` in channel order; focus
  loss with saturated stop does not report released and recovers after the ring
  accepts commands; Stop failure releases the controller and clears state;
  Panic/project-edit saturation retains pending then retries; a newer note on
  the same channel supersedes an older pending stop and uses the newer stop
  writes. Existing Stop/Panic/project-edit/device-fault/config tests remain
  green.
- Test/probe additions are test-only: native probe logs pending-stop fields;
  `a1_xtest` gained a `keycode` command used by manual layout attempts; the
  native script audio scenario refocuses once before key input and cleans up
  `parec` on exit.

#### Remaining native/manual A1 verification attempted on this host

Host: KDE Plasma Wayland session with KWin/XWayland (`DISPLAY=:1`,
`WAYLAND_DISPLAY=wayland-1`), system Rust/Cargo 1.101.0; test-only probe binary
`target/debug/examples/native_a1_probe` (X11 backend for input-injected runs).

| Procedure | Environment / method | Observed result | Status / evidence |
|---|---|---|---|
| Alt+Tab focus transition | KDE KWin `Walk Through Windows` shortcut invoked via `qdbus6 org.kde.kglobalaccel /component/kwin invokeShortcut "Walk Through Windows"` on X11 probe with `transient` seed and held physical `Z` (`XSendEvent` key injection) | Before: `window_focused=true`, `held_physical_keys=1`, `tracker_entry="C-"`, `piano_drag=true`. First shortcut: real KWin switched away; `logic_focus window_focused=false`, held keys/entry/drag cleared, status `Window focus lost: pending keyboard/drag/preview input cleared.` Second shortcut restored focus (`focus_transition_guard=true` then false). | **PASS** (WM shortcut action; not physical Alt+Tab hardware key) — `/tmp/chipcomposer-a1-manual/alttab.jsonl` |
| Show Desktop focus transition | KWin `Show Desktop` invoked via `org.kde.kglobalaccel` with `transient` seed + held `Z`, entry `C-`, piano drag | Loss: `logic_focus window_focused=false`, `held_physical_keys=0`, `tracker_entry=null`, `piano_drag=false`, status cleanup. Restore: focused with gain transition guard then cleared. | **PASS** — `/tmp/chipcomposer-a1-manual/showdesktop_seed_held.jsonl` |
| Native Wayland focus/deactivation | Probe launched with `env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland`; KWin `showDesktop true`/`false` | Seed cleared on native Wayland focus loss (`window_focused=false`, entry/drag null/false, cleanup status); restore focused with transition guard/gain. | **PASS** for focus/deactivation — `/tmp/chipcomposer-a1-manual/native_wayland_focus.jsonl` |
| Native Wayland key input | No Wayland input injection available (no `wtype`/`ydotool`, no writable `/dev/uinput`; X11 `XSendEvent` cannot target native Wayland surface) | Not executed; focus-only native Wayland evidence above; manual procedure remains. | **NOT RUN** (environment limitation) |
| Dvorak actual layout change | `setxkbmap -display :1 -layout us -variant dvorak` / `xkbcomp` against XWayland; `qdbus6 org.kde.keyboard /Layouts getLayoutsList` reports only `English (US)` | `setxkbmap` failed `Error loading new keyboard description`; `xkbcomp` rejected `XkbSetMap ... BadAccess`; layout remained US. KDE/XWayland keymap is KWin-managed; changing desktop layout config was not performed. Deterministic US/Dvorak/AZERTY events tests (`keyboard_layout_ime` 3/3) pass. | **NOT RUN** (native layout switch unavailable without altering KWin/user layout configuration); exact command evidence in shell/probe logs; deterministic mapping PASS |
| AZERTY actual layout change | `setxkbmap -display :1 -layout fr`; same KWin/XWayland ownership limitation | Same failure (`Error loading new keyboard description`), layout remained US. Deterministic AZERTY physical/logical tests pass. | **NOT RUN** (environment limitation); deterministic mapping PASS |
| IME input with real daemon | Checked `fcitx5`, `ibus-daemon`, `fcitx`, `ibus`; none installed/running in this environment | No daemon or input method session available; IME Preedit/Commit event behavior is covered deterministically (`keyboard_layout_ime` IME test) but real IME input is unexecuted. | **NOT RUN** (no IME daemon) |
| Real hardware key repeat | XTest fake events are inert under this KWin/XWayland session; `/dev/uinput` is root-only (`crw------- root root`, current uid 1000); no `xdotool`/`ydotool`/`wtype`; synthetic X11 duplicate press in native probe produced `repeat=true` with no revision mutation | Hardware-level repeat not executed. Synthetic repeat event handling is verified as a separate deterministic/native-probe result, not represented as real hardware repeat. | **NOT RUN** (environment limitation); synthetic repeat path PASS |
| Real pointer dock tab/separator drag | Attempted X11 `a1_xtest drag` at dock separator coordinates on probe; no observable layout/drag state change; no physical pointer injection path (`XTestFakeMotionEvent` inert, `/dev/uinput` not writable) | Probe log retained seeded `tracker_entry="C-"`, `piano_drag=true`; synthetic pointer drag did not produce an observable dock drag. Deterministic widget-focus/dock-drag cancellation test (`native_focus` 7/7) passes. | **NOT RUN** (no working real pointer injection); synthetic pointer attempt no observable effect; deterministic drag cleanup PASS |

#### Final verification results for the saturation snapshot

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 518 passed, 0 failed, 7 ignored** |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS — 126 passed, 0 failed, 1 ignored** |
| `bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | **PASS** — basic focused probe/modal scenarios |
| `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | **PASS** — CPAL `48000 Hz/2 ch/F32`, preview active/stop, native focus-loss silence; PCM capture `samples=146432 duration_ms=3050.7 leading_rms=0.0 leading_peak=0 leading_nonzero=0 middle_rms=6337.7 middle_peak=12114 middle_nonzero=40960 trailing_rms=0.0 trailing_peak=0 trailing_nonzero=0`, `pcm_stats: PASS` |
| Explicit `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server"` `playback_flow` ignored test | **PASS** — 48000 Hz/2 ch/F32, position/seek/replacement, 0 xruns/errors/overflows |

The pre-existing limitations remain: XWayland/X11 input injection uses
`XSendEvent` because XTest is inert; native layout/IME/hardware-repeat/real
pointer dock-drag remain documented manual cases; preview is opt-in
chromatic-only with ready-controller requirement and disclosed triangle
held-DAC caveat; external gates (Phase 0, ADR-004/006, license/driver/export,
physical NES/analog) remain outside A1.

### 12.11 Independent QA addendum — saturation fix and manual-matrix re-review (2026-12-29)

Independent QA appended §7 to `docs/implementation/milestone-4-a1-independent-qa.md`
(preserving §§1–6) after independently reviewing the PreviewStop saturation
correction, regression tests, newly executed manual/native evidence, and
existing A1 implementation regression boundary.

- **Saturation correction: PASS.** QA verified bounded pending-stop tracking,
  no false release before accepted delivery/engine release, retry via `poll()`
  and hidden `BetaApp::logic`, deterministic multi-channel/order recovery,
  Stop/PanicSilence/project-edit/device-fault/teardown safety, newer-preview
  superseding stale pending stop, no new architecture/queue/GUI APU, and
  **no must-fix implementation finding**. Prior F1 is resolved.
- **QA reproduced commands:** `cargo fmt --all -- --check` PASS, `cargo check
  --workspace --locked` PASS, `cargo clippy --workspace --all-targets --locked
  -- -D warnings` PASS, `cargo test --workspace --locked --no-fail-fast`
  **518 passed, 0 failed, 7 ignored**, `cargo test -p chipcomposer-gui
  --release --locked` **126 passed, 0 failed, 1 ignored**,
  `preview_audition` **16/16 passed**, basic native probe PASS, real
  CPAL/PulseAudio audio probe PASS (`pcm_stats: PASS`, exact §12.10 capture
  values reproduced), explicit PulseAudio `playback_flow` ignored test PASS.
- **Manual matrix verification:** QA inspected `/tmp/chipcomposer-a1-manual/*.jsonl`
  and rechecked environment blockers. Executed PASS cases: Alt+Tab KWin
  WM-shortcut focus loss (qualified not physical Alt+Tab key), Show Desktop
  focus loss/restore, native Wayland focus/deactivation, and synthetic repeat
  handling. Confirmed NOT RUN environment-blocked cases: live Dvorak/AZERTY
  (`setxkbmap` error, KDE layouts only English US), real IME (no daemon),
  real hardware repeat (`/dev/uinput` root-only, no injection tools), real
  pointer dock drag (no observable synthetic pointer effect / no working
  injection), native Wayland key input (no injection path). No unexecuted
  case is marked PASS; XWayland/XSendEvent is not represented as native
  Wayland or real hardware.
- **Remaining non-blocking QA findings:** `crates/chipcomposer-gui/NATIVE_A1_VERIFICATION.md`
  still contains stale pre-correction `stop_all_previews` wording and older
  observed PCM values (progress §12.10 carries corrected behavior/results);
  manual JSONL logs evidence focus/cleanup rather than the KWin D-Bus/pointer
  command itself; some progress ordering prose was approximate (corrected in
  §12.10); five unexecuted `docs/12` §8 cases remain environment limitations
  rather than owner waivers; prior preview limitations and host toolchain/gates
  remain.
- **Final QA verdict: A1 PARTIAL; no must-fix implementation defect.** The
  keyboard-only tracker workflow and native focus/stuck-note scope are strongly
  verified (including native KWin minimize/Alt+Tab/Show Desktop, native Wayland
  focus, real CPAL preview and PulseAudio capture showing audible output while
  held and exact-zero PCM after native focus loss while key remains held), and
  deterministic tests cover layout/IME/drag logic; however five `docs/12` §8
  supporting cases remain unexecuted environment limitations, so A1 cannot be
  marked PASS without weakening acceptance. It is not NOT MET because the
  implemented/testable scope passes with no must-fix defect. **M4 remains IN
  PROGRESS / NOT ACCEPTED; owner decision on whether documented environment
  limitations plus deterministic coverage suffice is separate.**

## 13. A2 closure — standard/stress fixture responsiveness and virtualization (2026-12-29)

**Status:** Focused A2 implementation/test/documentation work recorded;
independent A2-only QA complete — **final independent A2 verdict: PARTIAL**
(no remaining must-fix; reference-hardware/cold-I/O/stress-DMC structural
limitations remain). See
[`milestone-4-a2-independent-qa.md`](milestone-4-a2-independent-qa.md).
**M4 remains IN PROGRESS / NOT ACCEPTED**; this section does not accept M4,
modify A1/A3/T5/T6 records, or claim approved reference-hardware evidence.
A1 and A3 are not reopened.

### 13.1 Original A2 contract and applicable requirements

Original wording (`docs/13-development-roadmap.md` §6):

> **A2 — Standard/stress fixture UI responsiveness and virtualization targets pass.**

Applicable supporting requirements:

- `docs/04-non-functional-requirements.md` §1 (measurement baseline: reference
  desktops, standard/stress fixture definitions, optimized builds, warm/cold
  I/O distinction, ≥10 measured runs for latency/CPU percentiles).
- `docs/04-non-functional-requirements.md` §5:
  - NFR-UI-001 (Gate): pointer/keyboard edits update visible state in the next
    rendered frame under the standard fixture; p95 main-thread work < 16.7 ms at
    60 Hz on reference systems.
  - NFR-UI-002 (Gate): tracker/arrangement render only visible rows/cells; the
    stress fixture does not create one GUI widget per project event.
  - NFR-UI-004 (Provisional): warm standard fixture load ≤500 ms, save ≤250 ms
    on reference SSD systems.
- `docs/12-testing-strategy.md` §7/§8: optimized-build timing, visibility
  virtualization, GUI test ownership.

### 13.2 Gap analysis before implementation

Already demonstrated by existing tests/measurements:

- Five-channel tracker virtualization (`show_rows`), visible-only order timeline
  rows, bounded Arrangement pattern picker/pattern browser, virtualized Piano
  Roll note/key visibility, virtualized Samples mode, cached arrangement
  summaries keyed by `(session_id, revision)`, and bounded accessibility node
  counts (F1 from completion QA already remediated).
- Release host measurements well under NFR-UI-001/004 thresholds with
  standard/stress fixtures structurally matching docs/04 §1 counts.

Genuine gaps closed in this slice:

1. **NFR-UI-001 edit-to-visible-frame evidence:** existing tests measured only
   idle steady-state frames. No test drove keyboard/pointer edits under the
   standard fixture and verified the edited/selected visible state rendered in
   the same/next frame with edit-frame p95.
2. **docs/04 §1 measurement protocol:** existing responsiveness tests did one
   batch run. No reproducible ≥10-run protocol, warm/repeat open distinction, or
   environment-capturing benchmark procedure existed.
3. **Fixture validity assertions/honest scope:** fixture structural/validation
   properties were only partially asserted in tests, and the stress fixture's
   synthetic/overlapping DMC structural scope was documented only in prose.
4. **Reference hardware:** no approved reference desktop/baseline exists in the
   repository (Phase 0 open, docs/15 Q-04). Not inventable; procedure and
   missing external prerequisite are recorded in §13.5.

Requirements belonging outside A2 (not made blockers):

- **10-minute rendered-audio workload** — `docs/04` §1 lists it as part of the
  standard fixture, but it is an audio/real-time workload assigned by
  NFR-AUD-006 to audio-engine/reference playback verification (M2 C4/Phase 9),
  not a GUI responsiveness/virtualization operation. It is not executed in the
  GUI responsiveness test and is not required to demonstrate A2.
- **Hardware-valid "largest permitted DMC bank layout"** — docs/10 explicitly
  states the total DMC sample budget is driver/mapper-dependent, not a universal
  APU constant, and no production driver/layout is approved. The stress fixture
  is therefore a structural UI fixture (max domain sample count and max legal
  per-sample length); a valid largest-bank package/layout belongs to the
  driver/export/DMC layout gates (Phase 7/8), not A2 UI virtualization.
- **1,024-instrument stress** — the docs/04 standard fixture fixes 32
  instruments, and the stress fixture definition names maximum
  orders/patterns/effects plus the DMC bank layout, not instrument count. The
  existing 32-instrument scope was evaluated and not arbitrarily expanded.
- **NFR-UI-003** off-UI-thread progress/cancellation and other T5/A1/A3 scope
  were left unchanged.

### 13.3 Implementation/test changes

No production/source defect was found in the existing virtualization, cached
summaries, or hot rendering paths; existing behavior already met the measured
targets, so no speculative optimization or second rendering architecture was
introduced. Changes are test/documentation/procedure only:

- `crates/chipcomposer-gui/tests/responsiveness.rs`:
  - Added `fixture_definitions_match_docs_04_contract_and_domain_validation`:
    asserts standard fixture structural contract (5 songs, 32 orders/song,
    64 rows/order, 5 channels, 32 instruments, 4 × 2,033-byte DMC samples =
    8,132 bytes, all `16L+1`, packaged assets present) and stress structural
    contract (65,536 orders/song, 4,096 patterns, 1,024 rows, 4 effect columns,
    1,024 samples of 4,081 legal `16L+1` bytes with aligned in-range legal
    placements, 32 instruments), plus zero domain/driver, static-hardware, and
    provisional-effect-registry validation errors for both fixtures.
  - Added `standard_fixture_keyboard_and_pointer_edits_update_visible_state_next_frame`:
    standard fixture; keyboard note edits verify canonical storage and visible
    selected-cell update in the same/next frame; a non-advancing keyboard clear
    verifies visible cell content update; a pointer click verifies next-frame
    visible selection update; measures p95 across all edit/navigation frames
    (32 frames; release p95 2.095 ms).
  - Added `standard_and_stress_fixture_ten_run_release_benchmark`: optimized
    builds only; runs the standard and stress fixture measurements 10 times each
    and prints per-run + min/median/p95/max aggregates for standard frame p95,
    first/warm open, save, and stress frame p95; asserts all release thresholds
    and count stability.
  - Existing standard/stress responsiveness tests now share measurement helpers
    and print the same virtualization counts plus first/warm open, Samples-mode
    node count, and Instruments-mode control count.
- `crates/chipcomposer-gui/tests/common/m4_fixtures.rs`: added explicit scope
  documentation identifying the structural-only stress DMC data (synthetic
  hashes, overlapping placements, no package assets), the docs/10
  driver-dependent DMC-bank limitation, exclusion of the audio-only 10-minute
  workload, and the non-expansion of the 32-instrument fixture.
- `crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh`: reproducible
  benchmark procedure that captures host environment (kernel/CPU/memory,
  Rust/Cargo versions, pinned toolchain, git HEAD/worktree state, profile) and
  runs the release 10-run responsiveness test with logging.

No changes were made to `docs/13`/`docs/04`, Project JSON v2, domain
serialization, public APIs, `crates/nes-*`, M4 production GUI source, or
A1/A3/T5/T6 acceptance records.

### 13.4 Fixture definitions and current host measurements

**Standard fixture** (docs/04 §1 structural fields): 5 songs × 32 orders/song ×
64 rows/order, 5 channels assigned, 32 instruments, 4 DMC samples of 2,033 bytes
(16L+1; total 8,132 bytes) with packaged source/converted assets. The
"10 minutes of rendered audio" field is not part of this UI fixture (§13.2).

**Stress fixture** (structural UI fixture): 1 song × 65,536 orders × 1,024
rows/order, 4,096 patterns, 4 practical effect columns on applicable channels,
32 instruments, 1,024 DMC sample records of 4,081 bytes (max legal 16L+1) with
legal aligned/in-range per-sample addresses. DMC hashes are synthetic and
placements overlap without assets; it is not a hardware-valid largest-bank
package fixture (§13.2).

**Benchmark environment (host/developer evidence only; not an approved
reference system):**

- Host: Linux `ovidiomusic` 7.3.11-rt2-arch1-2-rt PREEMPT_RT, x86_64
- CPU: AMD Ryzen 7 5700U with Radeon Graphics, 16 logical CPUs
- Memory: 21 GiB
- Toolchain: system `rustc 1.101.0` / `cargo 1.101.0`; repository
  `rust-toolchain.toml` pins `1.100.1`, which remains unavailable on this host.
- Build profile: release (optimized); timing thresholds active only in optimized
  builds.
- Snapshot: HEAD `0dd7280` plus this uncommitted A2 test/script/doc working tree.

Latest `bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh`
run (log `/tmp/chipcomposer-a2-benchmark/responsiveness.log`, 2026-12-29):

| Measurement | Result |
|---|---|
| Standard single run | load first `569.628µs`, warm `483.094µs`, save `856.817µs`, frame p95 `1.195828ms`, tracker cells `100/1280` |
| Stress single run | frame p95 `1.897806ms`, tracker cells `100/20480`, order rows `2/65536`, note widgets `20`, assignment controls `8`, a11y nodes `627`, Samples-mode nodes `168`, Instruments controls `32` |
| Standard edit responsiveness | 32 edit/navigation frames, p95 `2.095178ms`; keyboard/pointer visible updates verified next frame |
| Standard 10-run frame p95 | min `1.085618ms`, median `1.135135ms`, p95 `1.609779ms`, max `1.609779ms` |
| Standard 10-run first open | min `589.113µs`, median `611.394µs`, p95 `630.53µs` |
| Standard 10-run warm open | min `482.326µs`, median `507.888µs`, p95 `546.231µs` |
| Standard 10-run save | min `785.16µs`, median `812.118µs`, p95 `867.712µs` |
| Stress 10-run frame p95 | min `1.835716ms`, median `1.878739ms`, p95 `1.956333ms`, max `1.956333ms` |

All counts were identical across the 10 runs. Thresholds asserted in release:
standard/stress frame p95 ≤16.7 ms (NFR-UI-001); standard load ≤500 ms and save
≤250 ms (NFR-UI-004 provisional); tracker/arrangement/note/picker/Samples/
accessibility-node bounds. Earlier same-snapshot host runs showed normal
host-load variance (standard p95 up to ~2.4 ms, stress up to ~2.2 ms), still far
below the 16.7 ms gate.

### 13.5 Benchmark reproducibility and reference-hardware status

Reproducible host procedure:

```bash
bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh
# or directly:
cargo test -p chipcomposer-gui --release --locked --test responsiveness -- \
  --nocapture --test-threads=1
```

The script captures environment/toolchain/git state and logs the full 10-run
output. The 10 runs use warm OS page cache (package files are written/read in
the same boot); a true cold-I/O measurement requires a controlled reference
procedure (fresh boot or explicit cache drop). No `cargo` target was modified.

**Reference-hardware status: UNAVAILABLE / OPEN.** Repository inspection found
no approved reference desktop definition or performance-baseline procedure;
`docs/04` §1/§15 Q-04 still require owner selection of 64-bit Windows/macOS/
Linux reference rigs (CPU/RAM/OS/audio API/device/build profile), and Phase 0
has not exited. The current host is a developer machine and is **not** claimed
as an approved reference system. To complete approved reference-hardware
acceptance, the owner must provide/approve reference rigs and run the documented
procedure there with controlled load, ≥10 measured runs per fixture, true
warm/cold I/O distinction, and a pinned/available toolchain (`1.100.1`) or an
explicit recorded waiver. Host measurements above are separated from any
reference-hardware acceptance claim.

### 13.6 Remaining limitations relevant to A2

- No owner-approved reference-hardware baseline; host measurements only.
- Warm page-cache I/O only; true cold-cache load/save not measured on this host.
- Host toolchain `1.101.0` vs repository pin `1.100.1`.
- Stress fixture is structural for DMC (synthetic hashes/overlapping
  placements/no assets) and stays at 32 instruments by contract evaluation.
- 10-minute rendered-audio workload is an audio/NFR-AUD-006 workload, not A2.
- Timing assertions are host-load-sensitive; a heavily loaded machine can
  exceed thresholds without a code regression.

### 13.7 Verification commands executed (2026-12-29)

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 521 passed, 0 failed, 7 ignored** |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS — 129 passed, 0 failed, 1 ignored** (ignored real-device playback test) |
| `cargo test -p chipcomposer-gui --release --locked --test responsiveness -- --nocapture` | **PASS — 5 passed, 0 failed** |

### 13.8 Independent QA

Independent QA review limited to A2 is recorded in
[`milestone-4-a2-independent-qa.md`](milestone-4-a2-independent-qa.md).

- **Final independent A2 verdict: PARTIAL.** No behavioral or test-code defect
  was found; no must-fix remains. M4 remains IN PROGRESS / NOT ACCEPTED.
- **QA must-fix M1 (documentation-only) — resolved:** the fixture comment
  incorrectly called the `$C000` window 64 KiB; it now states the correct
  16 KiB `$C000…$FFFF` CPU address window (driver/mapper-dependent banking),
  matching docs/01/docs/10. QA confirmed only that comment changed and verified
  M1 resolved in its report addendum; verdict remains PARTIAL.
- **QA independently reproduced** `cargo fmt --all -- --check` PASS,
  `cargo check --workspace --locked` PASS,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` PASS,
  `cargo test --workspace --locked --no-fail-fast` **521 passed, 0 failed, 7
  ignored**, `cargo test -p chipcomposer-gui --release --locked` **129 passed,
  0 failed, 1 ignored**, responsiveness **5 passed, 0 failed**, and the benchmark
  script exit 0 with environment capture.
- **QA reproduced host measurements** (host/developer evidence, not reference
  hardware): standard p95 `0.98–1.68 ms`, 10-run p95 max `2.18 ms`; stress p95
  `1.80–2.17 ms`; edit-frame p95 `1.99–3.67 ms` (32 frames); identical counts
  `100/1280`, `100/20480`, order rows `2/65536`, notes `20`, assignment `8`,
  a11y `627`, Samples `168`, Instruments `32`.
- **QA classification summary:** standard fixture structural contract PASS;
  NFR-UI-001 edit-next-frame PASS; NFR-UI-002 virtualization PASS; optimized
  ≥10-run protocol PASS. PARTIAL: NFR-UI-001 reference-system gate,
  NFR-UI-004 provisional reference-SSD target, warm/cold I/O distinction (only
  warm page cache measured), and stress fixture "largest permitted DMC bank
  layout" (honest structural/synthetic limitation; no approved driver/layout).
  NOT MET (external prerequisite): approved reference desktops/baseline
  (Phase 0/Q-04 open). NOT APPLICABLE: 10-minute rendered-audio workload
  (NFR-AUD-006 audio lane).
- **QA non-blocking findings:** cold-cache I/O not measured; stress DMC
  fixture is structural/synthetic with validation errors-only and no package
  round-trip; Instruments mode scoped to 32 instruments; effect columns are GUI
  0..=3 practical range; release test timing is host/concurrency sensitive
  (script pins `--test-threads=1`); debug 10-run benchmark returns early;
  arrangement per-visible-row timeline computation is O(order count) without
  allocation/per-event widgets and passes comfortably.
- **Unresolved external prerequisites (not implementation defects):**
  owner-approved Windows/macOS/Linux reference desktops and controlled-load
  ≥10-run baseline, warm/cold I/O protocol on those rigs, resolution of pinned
  toolchain `1.100.1` availability (host ran `1.101.0`), and/or owner scope
  acceptance of structural stress DMC / host evidence. These remain owner
  decisions; this record does not weaken A2 to obtain PASS.

## 14. T5 closure — transport monitor/scopes, validation foundation, device selection (2026-12-29)

**Status:** T5 implementation/test work and independent T5-only QA complete —
**final independent T5 verdict: PASS** (no must-fix findings; non-blocking
findings and open contract/owner gates documented in
[`milestone-4-t5-independent-qa.md`](milestone-4-t5-independent-qa.md)).
**M4 remains IN PROGRESS / NOT ACCEPTED**; this section does not accept M4 or
modify A1/A2/A3, T6, or M1–M3 verdicts/records. T5 scope is limited to the
original task wording.

### 14.1 Original T5 requirement and retained functionality

Original wording (`docs/13-development-roadmap.md` §6):

> **T5 — Transport controls, scopes, position, channel headers, monitor meters, and validation panel foundation.**

Already-present functionality retained unchanged in intent:

- Compile/Play/Pause/Stop/Seek/Loop/Panic transport controls, cycle position,
  device status/recovery, and channel headers.
- Compiled-timeline operation-density scope and per-channel project-pattern
  activity projections (now explicitly labeled as projections, never live
  audio).
- Background domain validation worker using existing `nes-domain` rules and
  stale-result guards; no GUI hardware/domain rule duplication.
- Device selection Apply path that releases active output safely and opens the
  selected device on the next Play; deterministic recovery/cancellation tests.

### 14.2 Implementation changes and architecture

#### Runtime audio monitoring (actual running audio path)

- `crates/nes-apu/src/lib.rs`: added Copy `ApuChannelOutputs`
  (`pulse1/pulse2/triangle/noise/dmc` raw DAC levels),
  `Apu::current_channel_outputs()`, and allocation-free
  `render_mono_frames_with_tap`; `render_mono_frames` delegates with a no-op tap
  and `mix_sample` uses the same getter so PCM/state semantics are unchanged.
- `crates/nes-engine/src/monitor.rs` (new), `context.rs`, `controller.rs`:
  - `ChannelLevels` normalized fixed integer `0..=u16::MAX` (4-bit raw
    `raw*65535/15`; DMC 7-bit `raw*65535/127`) with `ZERO`, `get(Channel)`,
    `merge_max`.
  - `MonitorSnapshot { post_mix_peak, post_mix_rms, channel_levels, sequence,
    generation, stream_epoch, valid }`.
  - Defaulted `EngineContext::take_channel_levels() -> Option<ChannelLevels>`
    and `PlaybackController::latest_monitor() -> Option<MonitorSnapshot>`
    preserving existing custom/mock implementers.
  - `TimelineContext` maintains a fixed accumulator reset at callback entry and
    after restore, observing the main APU per subframe and preview APU through
    the tap; excluded from TimelineCheckpoint; `take_channel_levels` drains and
    resets.
  - `MockPlaybackController::script_monitor(...)` supports deterministic GUI
    live/stale/invalid/generation tests through the same trait method.
- `crates/nes-audio-output/src/monitor.rs` (new), `format.rs`, `controller.rs`,
  `lib.rs`:
  - `MonitorState`: preallocated atomics with single audio-callback writer,
    once-per-callback coherent publication and bounded retry reader (4
    attempts); `invalidate_and_clear` bumps `stream_epoch` only after the old
    stream is stopped/dropped (detach/recovery/fail-closed/poisoned control).
  - `RenderMonitorAccumulator`: fixed Copy post-mix peak and RMS (saturating
    sum-of-squares/frame count, fixed 32-iteration integer sqrt) measured from
    canonical mono `i16` scratch before device format conversion, plus merged
    engine channel peaks drained after every bounded chunk.
  - `DeviceFormatConverter::render_into_with_commands_monitored`; existing
    converter APIs share the private core and preserve behavior.
  - `ControllerShared::process` publishes one snapshot per callback with
    installed generation; replacement publishes the new generation in that
    callback; `CpalPlaybackController::latest_monitor` rejects generation
    mismatch; transient XRUNs leave monitor intact; fatal/recovery paths
    invalidate/epoch-bump. `AudioStreamHandle` has the same monitored path and
    invalidates on successful pause.
- GUI (`crates/chipcomposer-gui/src/playback.rs`, `app.rs`, `lib.rs`):
  - `LiveMonitorState::{Live, Inactive{reason}, Unsupported{reason}}` plus
    bounded `LIVE_MONITOR_SCOPE_BINS = 64` post-mix peak history.
  - Live display requires ready device, `Playing`, not stopping/seeking/faulted/
    recovering/opening, valid coherent snapshot, current installed generation,
    monotonic stream epoch, and a fresh sequence after inactive transitions;
    stale/pre-pause/pre-seek/generation-mismatched snapshots are rejected.
    Mock/custom controllers without monitoring show `Unsupported`, not live.
  - Monitor modal shows the live runtime section (post-mix peak/RMS, per-channel
    DAC-tap bars, bounded scope history, sample/generation/epoch) separately
    from clearly labeled compiled-timeline and project-pattern projections; it
    states measurements are software post-mix/pre-device-gain taps, not
    physical DAC/analog measurements.
  - Device configuration is tracked as "Configured for next Play" separately
    from active `DeviceStatus`/negotiated format; `configure_output_with_opener`
    provides the same bounded release/reset seam for deterministic tests.

#### Validation panel foundation

- `crates/nes-domain/src/session.rs`: `DomainSession` stores project snapshots
  as `Arc<Project>` with copy-on-write commits (Project JSON v2/serialization
  unchanged); added `project_arc()` immutable snapshot accessor.
- `crates/chipcomposer-gui/src/editor.rs`: added `shared_project()` cheap
  immutable `Arc<Project>` snapshot; validation no longer clones the project or
  asset store on the GUI thread.
- `crates/chipcomposer-gui/src/validation.rs`:
  - Bounded single-flight plus one newest-queued request via existing
    `BackgroundSlot`; generation/session/revision guards.
  - Stage progress (`ValidationStage::Queued/DomainDriver/StaticHardware/
    EffectRegistry/Complete`); cooperative cancellation checked between bounded
    validator stages; cancellable delay test seam.
  - Explicit `cancel()`, auto cancellation/discard when editor revision/session
    changes, `last_cancelled_revision`/`last_discarded_revision`, previous-
    session report clearing, terminal handling for worker panic/spawn failure
    (no stuck pending state), and Drop cancellation without blocking.
  - Workers still consume only domain `validate_project`,
    `validate_static_hardware`, and provisional `EffectRegistry`; no duplicated
    hardware/domain rules.
- `app.rs`: Export/Diagnostics/Job-center status shows queued/running stage,
  cancelling, current/stale report, cancelled/superseded/discarded and error
  states; Cancel validation button shown while busy; diagnostics only display
  current-revision validation diagnostics.

### 14.3 Realtime-safety analysis

- Callback additions are fixed-size `Copy` state and preallocated atomics only:
  no heap allocation/deallocation, locks, blocking, I/O, logging, formatting,
  unbounded loops, or new ownership drops in the callback. Publication occurs
  once per callback after rendering; per-chunk work is bounded by
  `MAX_CALLBACK_FRAMES = 8192`.
- Channel observation is pure getter/tap reads at the existing subframe/output
  points; no APU/sequencer state mutation and no second renderer/pipeline.
- Post-mix measurement observes canonical `i16` scratch before interleaving/format
  conversion; monitor taps do not alter exported/canonical PCM. Existing
  callback zero-allocation tests now exercise the monitored path and assert
  active monitor publication.
- `MonitorState` publisher is single-writer during a stream lifetime; control
  invalidation occurs only after the old stream is stopped/dropped. Bounded
  reader retries prevent GUI spinning; no locks on the monitor read path.

### 14.4 Validation lifecycle and concurrency behavior

- Request path performs only shared `Arc` clone + small driver/profile clone;
  worker owns immutable snapshot and returns plain diagnostics/status.
- Project edit/session replacement invalidates/cancels obsolete queued/in-flight
  work; completed stale results are discarded and cannot publish; prior-session
  reports are cleared on poll; UI only shows diagnostics for current
  session/revision.
- Repeated requests replace the single queued slot, bounding thread/job
  accumulation; worker panic and queued spawn failure clear pending state and
  surface terminal errors; Drop signals cooperative cancellation for detached
  workers without blocking the GUI.
- Failure/supersession never mutates project, assets, or history.

### 14.5 Device selection/reopen/recovery evidence

- Deterministic tests cover: Apply releases active output, configured device not
  reported active/negotiated before open; `Opening` state with no live monitor;
  selecting another device while an open is in flight discards/tears down the
  stale handle without submitting commands; ready device C then reports live
  monitor; reconfigure clears monitor/project preserved; existing device
  recovery/cancellation/stale-worker tests remain green.
- Real host device evidence (Linux Arch host, CPAL ALSA/PulseAudio/JACK):
  - `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server"
    CHIPCOMPOSER_TEST_AUDIO_DEVICE_ALT="JACK Audio Connection Kit" cargo test
    -p chipcomposer-gui --release --locked --test t5_runtime_monitor -- --ignored
    --nocapture --test-threads=1 real_cpal_device_selection_reopen_and_live_monitor`
    **PASS**: negotiated `48000 Hz, 2 channels, F32`; live monitor
    `peak=24227 rms=20279 channels=P1:52428 P2:0 TRI:65535 NOI:0 DMC:0
    seq=8 gen=0 epoch=0 scope_len=1`; after device selection Apply to JACK
    `not ready → Opening → Ready`, reopened live monitor `peak=24227 seq=2
    gen=0 epoch=0`, xruns `0`, callback errors `0`, queue overflows `0`, no
    stale live reading before ready.
  - Existing real CPAL regression
    `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test
    -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture
    --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format`
    **PASS**: `48000 Hz/2ch/F32`, position `38181 -> 782727`, seek `500000 ->
    801818`, replacement advanced `19090`, xruns `0`, callback errors `0`,
    queue overflows `0`.
  - Host limitation: physical device unplug/route change cannot be triggered on
    this host; deterministic device-fault/recovery/race/cancellation tests and
    explicit host-device reopen provide the available evidence. No universal
    device/cross-platform or physical DAC/analog claim is made.

### 14.6 Tests added/updated

- `crates/nes-apu/tests/channel_outputs_monitor.rs`: channel getter/tap purity
  and PCM/state identity including Box4.
- `crates/nes-engine/tests/monitor.rs`: channel isolation/preview/silence/seek/
  block-size/checkpoint/zero-allocation monitoring; `tests/controller.rs` mock
  monitor scripting.
- `crates/nes-audio-output/src/monitor.rs` unit tests, `format.rs` accumulator
  tests, `controller_c4_tests.rs` callback publication/silence/seek/preview/
  replacement/recovery/fail-closed/XRun/zero-allocation monitoring coverage.
- `crates/nes-domain/tests/session.rs`: Arc snapshot immutability and failed
  transaction preservation.
- `crates/chipcomposer-gui/tests/t5_runtime_monitor.rs`: mock live/stale/
  generation/invalid/XRUN/pause/stop/fault behavior, bounded scope, seek
  acknowledgment freshness, monitor modal live vs projection labels, device
  selection apply/open/cancel/stale-open teardown, real CPAL reopen/monitor
  (ignored device-gated).
- `crates/chipcomposer-gui/tests/t5_validation.rs`: shared snapshot,
  cancellation, supersession/bounded requests, session replacement/stale
  discard, UI stage/cancel/completion presentation.
- Validation unit tests for worker panic, queued spawn failure, and Drop
  cancellation.

### 14.7 Provisional contract extensions / open decision

New observation APIs (`ApuChannelOutputs`/tap, `ChannelLevels`/`MonitorSnapshot`,
defaulted `EngineContext::take_channel_levels`/`PlaybackController::latest_monitor`,
`DomainSession::project_arc`, `EditorState::shared_project`, new
`ValidationManager` methods/types) are prototype extensions to unfrozen
Rust/API contracts. `docs/16-api-contracts.md`/`docs/09-audio-engine-specification.md`
were not edited in this task (numbered-specification authorization boundary);
owner/architect reconciliation and ADR/change-log disposition remain open and are
not claimed as frozen or approved.

### 14.8 Verification commands executed (2026-12-29)

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 557 passed, 0 failed, 8 ignored** |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS — 142 passed, 0 failed, 2 ignored** (real-device playback/T5 tests) |
| New T5 GUI tests (debug + release) | `t5_validation` 5/5, `t5_runtime_monitor` 5/5 + 1 ignored |
| Real CPAL T5 test + existing real CPAL playback flow | **PASS** on PulseAudio and PulseAudio→JACK switch (details §14.5) |

### 14.9 Independent QA

Independent T5-only QA review is recorded in
[`milestone-4-t5-independent-qa.md`](milestone-4-t5-independent-qa.md).

- **Final independent T5 verdict: PASS** — no must-fix findings. M4 remains IN
  PROGRESS / NOT ACCEPTED; A1/A2 remain PARTIAL, A3 PASS, T6 and M1–M3 records
  unchanged.
- **QA independently reproduced:** `cargo fmt --all -- --check` PASS,
  `cargo check --workspace --locked` PASS,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` PASS,
  `cargo test --workspace --locked --no-fail-fast` **557 passed, 0 failed, 8
  ignored**, `cargo test -p chipcomposer-gui --release --locked` **142 passed,
  0 failed, 2 ignored**, focused `t5_validation` + `t5_runtime_monitor` **10
  passed / 0 failed / 1 ignored** in debug and release, focused `nes-apu`
  channel-output test 2 passed, `nes-engine` monitor/controller 6 + 11 passed,
  `nes-audio-output` lib 48 passed, `git diff --check` PASS.
- **QA verified** actual audio-path origin (APU subframe taps + canonical mono
  post-mix scratch pre-format conversion), callback realtime safety/bounded
  atomics and zero-allocation coverage, lifecycle freshness/staleness/epoch/
  generation gating, bounded GUI scope, validation off-GUI-thread Arc snapshot/
  cancellation/supersession/panic/spawn-failure/Drop behavior, device Apply/
  reopen/stale-open teardown, and change boundary.
- **Real CPAL QA evidence:** PulseAudio→JACK device-selection/reopen/live-monitor
  test PASS (`48000 Hz/2ch/F32`, live peak `24227`, RMS `20279`, channel `P1:
  52428`, `TRI: 65535`, others 0, reopen peak `24227`, counters 0); single-device
  PulseAudio and JACK variants PASS; existing real playback_flow test PASS on
  both PulseAudio and JACK (position/seek/replacement, counters 0).
- **Non-blocking QA findings (not T5 blockers):**
  1. Validation terminal error can be masked by "superseded" status precedence
     in a queued spawn-failure edge case while `last_error()` retains the error.
  2. A zero snapshot published during an inactive interval can satisfy the next
     Play's freshness check before the first new playback callback (no stale
     pre-Play nonzero audio shown).
  3. `AudioStreamHandle` monitor/pause path is source-reviewed and shares tested
     monitor/converter/controller code, but lacks a dedicated handle-specific
     test.
  4. Triangle reset held-DAC baseline shows full-scale TRI level when triangle is
     not musically enabled (accurate APU mixer-input tap; UI help could clarify).
  5. Real CPAL tests record rather than assert zero xrun/error/overflow counters
     (observed zero).
- **Open contract/owner gate:** new observation/validation APIs are provisional
  extensions to unfrozen contracts; `docs/16`/`docs/09` reconciliation and ADR/
  change-log disposition remain open for owner/architect decision and are not
  claimed approved/frozen. Host limitations: no physical unplug/route-change
  scenario, no native Windows/macOS, no approved reference rig; system Rust
  1.101.0 vs unavailable pin 1.100.1. No physical DAC/analog claim.

## 15. T6 closure — accessible semantic selection and keyboard shortcut router (2026-12-29)

**Status:** T6 implementation/test work recorded; independent T6-only QA
recorded as **PARTIAL** (deterministic implementation scope PASS; native manual
screen-reader verification NOT RUN; upstream splitter naming limitation
documented/mitigated) — see
[`milestone-4-t6-independent-qa.md`](milestone-4-t6-independent-qa.md).
**M4 remains IN PROGRESS / NOT ACCEPTED**; this section does not accept M4 or
modify A1/A2/A3, T1–T5, T6-adjacent acceptance gates, or M1–M3 verdicts/records.

### 15.1 Original T6 requirement and prior gaps

Original wording (`docs/13-development-roadmap.md` §6):

> **T6 — Accessible semantic cell/current-selection model and keyboard shortcut router.**

Prior T6 assessment: semantic cell/selection AccessKit and shortcut-router
baseline existed and passed deterministic tests, but manual native screen-reader
verification was unexecuted, `egui_dock` splitter naming remained an upstream
limitation, and modal unnamed-widget coverage was not exhaustive. Focused gap
analysis also identified:

- global shortcut precedence vs focused non-text widgets (Space could double-fire
  with focused button/checkbox), IME composition blocking, and mode-transition
  cleanup of held keys/partial entry/drag/preview state;
- stronger explicit selection-status semantics for piano roll/Inspector/status
  bar and richer channel/pattern/order/song context;
- missing deterministic tests for virtualization recycling, edit/undo/clipboard/
  project-replacement stale selection, focus-vs-selection consistency, cross-panel
  selection sync, modal unnamed widgets, modifier/release/key-release behavior,
  and the splitter limitation/accessible layout alternative.

### 15.2 Existing implementation retained

The existing tracker `Role::Cell`/`cell_widget_id`/selected state, selected-cell
`Role::Status` summary, piano-roll note `Role::Button`/selected state, stable
`note_block_id`, arrangement selectable order cells, tracker keyboard routing,
`ShortcutRouter` registry, focus-loss/physical-key held-state mechanisms, and
AccessKit high-contrast/text/status semantics were retained rather than replaced.
No parallel selection model or domain-state duplication was introduced.

### 15.3 Semantic cell and current-selection changes

- `tracker.rs`: selected-cell summary now includes pattern plus order/song
  context (`order NN, song #id name`) while retaining channel/row/field/value
  and the existing `Role::Status` accessible label.
- `piano_roll.rs`: selected-note summary now includes channel/pattern context
  (`Pulse 1 pattern #N name`) and is exposed explicitly as `Role::Status`;
  note blocks retain stable IDs, `Role::Button`, pitch/row/duration/channel
  labels, and AccessKit selected state.
- `app.rs`: Inspector selected-cell summary and status-bar selected-cell summary
  are explicitly named accessible labels (`Inspector selection: ...` / `Status
  bar: ...`); selection changes remain synchronized from canonical
  `TrackerState`/`PianoRollState`/domain project state.

### 15.4 Keyboard shortcut router changes

- `app.rs`:
  - Tracks IME `Preedit`/`Commit` composition state (`AppState::ime_composing`,
    cleared on focus loss and mode changes) and suppresses global shortcuts
    while composing. Window focus observation/quarantine runs before IME
    observation; a focus-return transition ignores stale IME events and clears
    composition state so shortcuts are not left blocked.
  - Focused non-tracker widgets keep bare-Space precedence (e.g.,
    checkbox/button activation) so global Play/Pause cannot double-fire on the
    same keypress; modified shortcuts such as `Ctrl+Space` Stop and other
    modifier shortcuts remain global.
  - Tracker keyboard routing and tracker-cell focus recognition require
    `AppMode::Compose`; changing modes through shortcuts/menu/palette/buttons
    calls `handle_widget_focus_lost()`, clearing held physical keys, partial
    entry, piano-roll drag, and previews (no stuck-note/stuck-key state).
  - Existing text-edit/modal/confirmation shortcut blocking, logical-vs-physical
    key routing, key-press-only dispatch (`repeat: false`), and focus-loss
    quarantine behavior are preserved.
- No change to `ShortcutRouter` bindings was needed; deterministic tests verify
  modifier matching, key-release non-execution, single dispatch, per-mode
  behavior, modal dismissal, and IME/focused-widget precedence.

### 15.5 AccessKit verification

Deterministic AccessKit/kittest tests (not native screen-reader claims):

- Stable cell/note identity, accessible labels and roles, selected state, focus
  equality/distinction, and status summaries on navigation, editing, undo/redo,
  cut/undo, clipboard clear, and project replacement.
- Virtualized tracker recycling leaves exactly one selected cell and removes
  stale far/old-row semantic nodes.
- Cross-panel selection sync between Arrangement order cells, Tracker, Piano
  Roll, Inspector summary, and status bar across mode changes.
- Modal/confirmation dialogs (job center, settings, monitor, command palette,
  new/open/delete and dirty-recovery confirmations) expose named
  content/controls; no unnamed own widgets (only documented upstream splitters
  are exempt).
- Settings exposes shortcut binding labels for discoverability.

### 15.6 Native screen-reader evidence and limitations

Host checks are recorded in
[`crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md`](../../crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md):

- Host is Arch Linux Wayland/XWayland (`XDG_SESSION_TYPE=wayland`, `DISPLAY=:1`,
  `WAYLAND_DISPLAY=wayland-1`), Rust/Cargo 1.101.0.
- `orca`, `speech-dispatcher`/`spd-say`, `espeak`/`espeak-ng`, `accerciser`, and
  `dogtail-run-headless` are not installed; Python `pyatspi`/`dogtail`/`ATSPI`
  modules are unavailable (`gi` present); `pacman -Q` confirms Orca/
  speech-dispatcher/python-atspi/accerciser absent.
- `at-spi2-core 2.62.2-1` bus/registry are running; `org.a11y.Bus.GetAddress`
  returns `unix:path=/run/user/1000/at-spi/bus_1`, but
  `org.a11y.Status.IsEnabled` is `false` (no screen reader operating).
- **Native screen-reader interaction (Orca/NVDA/VoiceOver) was not executed**
  and is not claimed PASS. The verification note records exact env commands,
  deterministic AccessKit evidence, and manual procedures for Orca, NVDA, and
  VoiceOver.

### 15.7 Dock splitter disposition

`egui_dock 0.23.0` exposes splitters with `Role::Splitter`, orientation, numeric
value/min/max/step, AccessKit Increment/Decrement/SetValue, and keyboard focus
arrow adjustment, but provides no accessible-name API or safe hook for the
internally allocated separator widget IDs. Naming them would require forking/
vendoring or replacing the docking system, which is outside T6 scope. The
limitation is documented and asserted in tests; accessible layout recovery is
provided by named `Save layout`/`Reset layout` controls and `Ctrl+Alt+S`/
`Ctrl+Alt+R` shortcuts. Splitters are not claimed accessible merely because they
can be operated by mouse.

### 15.8 Tests added

- `crates/chipcomposer-gui/tests/t6_accessibility_shortcuts.rs` (7 tests):
  tracker semantic navigation/focus/virtualization; piano-roll selection/edit/
  undo/redo/clipboard/project-replacement semantics; shortcut modifiers/release/
  focused-widget (`Ctrl+Space` global, bare Space local)/IME/modal/mode-
  transition (preview cleanup) behavior; stale IME focus-loss/focus-return
  quarantine; arrangement cross-panel sync; modal/unnamed-widget and
  splitter-limitation disposition; cross-mode shortcut consistency and
  single-execution undo.
- `crates/chipcomposer-gui/tests/autosave_recovery.rs`: dirty recovery
  confirmation test additionally asserts no unnamed non-splitter widgets.
- Existing focused suites re-run: `gui_kittest`, `piano_roll`,
  `keyboard_layout_ime`, `native_focus`, `m4_completion`, `editor_flow`,
  `autosave_recovery`.

### 15.9 Verification commands executed (2026-12-29)

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** |
| `cargo check --workspace --locked` | **PASS** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **PASS — 564 passed, 0 failed, 8 ignored** |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS — 149 passed, 0 failed, 2 ignored** |
| Focused T6 + related suites (debug): `t6_accessibility_shortcuts`, `gui_kittest`, `piano_roll`, `keyboard_layout_ime`, `native_focus`, `m4_completion`, `editor_flow`, `autosave_recovery` | **PASS — 7 + 7 + 6 + 3 + 7 + 9 + 10 + 12 = 61 passed, 0 failed** |
| Native screen-reader tool check | Tool stack absent; recorded in `T6_SCREEN_READER_VERIFICATION.md`; native screen-reader test **NOT RUN** |

Host/toolchain limitation unchanged: repository pins Rust 1.100.1; host used
system Rust/Cargo 1.101.0. No native Windows/macOS/screen-reader runs were
possible on this host.

### 15.10 Independent QA

Independent T6-only QA review is recorded in
[`milestone-4-t6-independent-qa.md`](milestone-4-t6-independent-qa.md)
(reviewed 2026-12-29, including re-review after remediation).

- **Final T6 QA verdict: PARTIAL.** The original T6 semantic-selection model
  and keyboard shortcut router **PASS** deterministic AccessKit/kittest
  verification on this host; **native manual screen-reader verification
  (Orca/NVDA/VoiceOver) was NOT RUN** (host lacks the screen-reader/speech
  stack; `org.a11y.Status.IsEnabled=false`) and is not claimed PASS. The
  upstream `egui_dock 0.23.0` splitter naming limitation remains documented/
  mitigated; splitters are not claimed accessible.
- **Remediation before final QA disposition:** QA's initial review raised one
  must-fix (F1: stale IME event on focus return bypassing quarantine) and
  non-blocking F2–F6. F1 was fixed by observing/quarantining window focus before
  IME observation and clearing `ime_composing` on blocked frames; F2–F6 were
  addressed (bare-Space-only suppression so `Ctrl+Space` remains global; IME
  blocking test isolated from TextEdit focus; dirty recovery confirmation added
  to unnamed-widget assertions; mode-transition preview cleanup directly
  asserted and IME cleared; host note updated for `gi.repository.Atspi`). A new
  deterministic test covers stale IME on focus loss and focus return.
- **Remaining findings:** no remaining must-fix defect in the deterministic T6
  scope. Non-blocking N1 (verification-note test count/coverage stale at 6) was
  corrected to 7 in `T6_SCREEN_READER_VERIFICATION.md` §2 after re-review.
  Native manual screen-reader verification remains **NOT RUN** and the dock
  splitter naming limitation remains upstream/external.
- **M4 remains IN PROGRESS / NOT ACCEPTED.** A1/A2 remain PARTIAL, A3 PASS, T5
  PASS per its record; no earlier task/milestone verdict was modified.
  QA's re-review independently re-executed all required commands with matching
  counts (564 workspace / 149 GUI release / 61 focused across the eight
  focused suites).

## 16. Final acceptance readiness assessment (2026-12-29)

The evidence-reconciliation assessment is recorded in
[`milestone-4-final-acceptance-readiness.md`](milestone-4-final-acceptance-readiness.md).
It reconciles A1–A3 and T1–T6 against the original M4 contract and the current
A1/A2/T5/T6 QA records, identifies environment-dependent verification vs
external prerequisites vs owner/architect decisions, and records
**NOT READY — EXTERNAL VERIFICATION REQUIRED / OWNER-ARCHITECT DECISIONS
REQUIRED; NO IMPLEMENTATION WORK REQUIRED**. It does not accept or close M4,
modify verdicts/QA records/tests/source, or replace the stale
`milestone-4-acceptance-preparation.md` snapshot (preserved unchanged;
§12–§15 and the per-task QA reports supersede it). M4 remains **IN PROGRESS /
NOT ACCEPTED**.

## 17. Owner/architect decision execution — Path A preparation (2026-12-29)

The owner instruction “ChipComposer — Execute the M4 Owner/Architect Decision
Package” selected Path A documentation/preparation dispositions OD-01–OD-13.
Records:

- [`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md) — OD-01–OD-13
  dispositions, authority boundaries, retained limitations, and acceptance
  convention finding.
- [`milestone-4-path-a-acceptance-preparation.md`](milestone-4-path-a-acceptance-preparation.md)
  — bounded prototype-scope acceptance-preparation record; not a formal
  acceptance record.
- Documentation-only provisional contract reconciliation: `docs/16` inline notes
  + §15, `docs/09` §6.3/§7 prototype notes, `docs/17` ADR-018 (Provisional — not
  approved), `docs/review/10-specification-change-log.md` entry. No API/ADR
  freeze; `docs/16` remains proposed/unfrozen; Project JSON v2 freeze unchanged.
- `milestone-4-acceptance-preparation.md` is marked historical/superseded while
  its prior evidence remains intact; A1/A2/T5/T6 QA reports and all prior
  verdicts are unchanged.

**Preserved verdicts:** A3 PASS; T1–T4 PASS; T5 PASS (documented scope,
non-blocking F1–F5 accepted); T6 PARTIAL (native screen-reader deferred to
Phase 9/ADR-004; splitter limitation accepted); A1 PARTIAL (five manual/native
cases retained as release/Phase 9/ADR-004 gates); A2 PARTIAL (host warm
measurements/prototype evidence only; reference desktops/cold I/O/hardware-valid
DMC and NFR-AUD-006 remain future gates). OD-08 records a narrowly scoped
temporary prototype-evidence waiver for host Rust/Cargo 1.101.0 vs unavailable
pin 1.100.1, not valid for release qualification; pinned CI required before
release.

**Acceptance-convention conflict recorded (OD-01):** `docs/13` has no explicit
rule permitting formal milestone acceptance while criteria remain explicitly
PARTIAL; prior formal acceptance records accepted only with technical criteria
PASS on documented scope. No alternative acceptance rule was invented and no
PARTIAL was converted to PASS. Formal M4 acceptance therefore remains pending
explicit owner resolution of this conflict (bounded prototype-scope acceptance
rule or strict evidence achieving PASS). **M4 remains IN PROGRESS / NOT
ACCEPTED.** No source/tests/fixtures/dependencies/system settings changed; no
commit or push performed.

## 18. Formal M4 prototype acceptance (2026-12-29)

Owner instruction “ChipComposer — Formal M4 Prototype Acceptance: Governance
Resolution and Owner Authorization” selected **Option A — Formal Acceptance of
M4 Under an Explicitly Bounded Prototype Scope** and resolved the OD-01
acceptance-convention conflict through a specific, dated, M4-only governance
exception:

- [`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md)
  — owner-authorized M4-only acceptance exception (seven conditions; no general
  future-milestone policy; no M1–M3 reinterpretation; no ADR/API approval or
  freeze).
- [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md) —
  authoritative formal acceptance record.
- `docs/13-development-roadmap.md` §6 — original tasks/deliverable/acceptance
  criteria preserved verbatim; clearly separated M4-only disposition note added.

**Mandatory Milestone 4: ACCEPTED — BOUNDED PROTOTYPE SCOPE.** Preserved
verdicts: **A3 PASS; T1–T4 PASS; T5 PASS (documented scope); A1 PARTIAL; A2
PARTIAL; T6 PARTIAL.** No technical verdict was upgraded, downgraded, or
reinterpreted. Accepted limitations and OD-02–OD-13 dispositions remain as
recorded in §17 and
[`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md) (OD-01 now
resolved by Option A).

**Deferred external-verification gates remain outstanding and are not waived:**
A1 five native/manual cases; A2 approved reference desktops/≥10-run baseline,
controlled cold-cache I/O, hardware-valid DMC bank under approved driver/mapper
layout, and NFR-AUD-006 10-minute rendered audio; T6 Orca/NVDA/VoiceOver manual
screen-reader matrix and `egui_dock` splitter limitation review; T5 physical
unplug/route-change and native Windows/macOS device verification; pinned Rust
1.100.1 CI verification before release (OD-08 waiver is M4-prototype-only);
Phase 7–8 driver/export verification and all existing M2 audio/hardware
obligations. Prototype acceptance does not establish full technical compliance,
native-platform compatibility, reference qualification, or release readiness.
ADR-018 remains Provisional — not approved; no API freeze occurred; Project JSON
v2 freeze scope unchanged. No source/tests/fixtures/dependencies/system settings
changed; no commit or push performed. The Path A preparation record is marked
superseded by the formal acceptance record while its historical content remains
intact.
