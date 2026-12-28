# Mandatory Milestone 4 — Implementation Progress and Evidence

**Status:** **IN PROGRESS — first vertical slice implemented; Mandatory Milestone 4 is NOT accepted.**
**Date:** 2026-12-27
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
