# Mandatory Milestone 4 — Implementation Progress and Evidence

**Status:** **IN PROGRESS — first vertical slice, Block 2/3, and M4 completion slice implemented with evidence; Mandatory Milestone 4 is NOT accepted (separate owner decision pending).**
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
