# Mandatory Milestone 4 — Independent QA Verification (First Vertical Slice)

- **Verification date:** 2026-12-27 (final follow-up verification after D1-R/D2 edge remediation)
- **Repository state verified:** `HEAD = bfef83298066b5c629176af11cd56fa93038804708eacc98f9b117941dd79e61`
  ("milestone 3 closed"), dirty working tree containing the uncommitted M4
  first vertical slice.
- **Revision history and scope of this final report:** The first QA pass
  reported must-fix CPAL integration defects (D1 Stop/Seek acknowledgment and
  repaint; D2 compile-while-stopped replacement/sync ordering). A second pass
  verified the normal-path D1/D2 remediation but reported residual must-fix
  D1-R (seek exact-equality acknowledgment; release/fault flag cleanup) and a
  deferred-install Play-submit failure edge. The implementation owner has now
  addressed those residuals and added the real-device playing-seek assertion
  and deterministic Play-submit failure test. This final report is based only
  on the stabilized snapshot below, re-ran all required commands, and
  supersedes earlier report text. No production/test code was modified by QA
  at any point.
  Final snapshot hashes verified before and after validation commands:
  - `crates/chipcomposer-gui/src/playback.rs` — `a07fe27bf5a84f2df3a52f57450d0b845916d02795d3ca21b35e758db0a741a8`
  - `crates/chipcomposer-gui/src/app.rs` — `62c8c0262d7db56f743b0e08b516e1d13215981cc30496d4bda0a151d89ea6ab`
  - `crates/chipcomposer-gui/src/editor.rs` — `d60af6863ca901afad8d81e88c5a27ee2e22879898d68ce4557a5212e3bded03`
  - `crates/chipcomposer-gui/src/new_project.rs` — `cae16621c73b06839ffdcfc5d2b7e150b4600d992d2ac05addf286f50fc18c17`
  - `crates/chipcomposer-gui/src/piano_roll.rs` — `07fa74c69c83df417c6c4ab45415481ef43762859d258b833728ec0b28aa2af6`
  - `crates/chipcomposer-gui/src/lib.rs` — `a5d6ef345fa03e1e8c812fe3f41b7583a6dd22b8c9563018516004ff56612bec`
  - `crates/chipcomposer-gui/tests/playback_flow.rs` — `ee12636ea4a328d7e88b90ab05b41bc0638dc052a1b4ff9a38431fb6c147d198`
  - `crates/chipcomposer-gui/tests/new_project.rs` — `0c444a5a6e2e8076e5d2f27cad3f6399fb3d42cf45976418f27e966a7b6a8184`
  - `docs/implementation/milestone-4-progress.md` — `38b9894732a5b9bbb2e10d5b29750d7aa293de3b0f527bcd1928a66354c46238`
  - `docs/implementation/README.md` — `f853c276858fc81fc8bd38f9602d1d223f68cc9488f233913b54707133bc2341`
- **Scope:** Independent, bounded QA verification of the M4 first vertical
  slice: new empty project with starter instruments → usable Piano Roll
  insert/edit/select/move/resize/delete, undo/redo, save/reopen → production
  `compile_song` with accepted M3 APIs → Play/Pause/Stop/Seek/Loop through the
  shared `PlaybackController` (mock and CPAL) → explicit errors and
  project/session preservation → architecture/RT boundary checks and regression
  runs. This is not a formal Milestone 4 acceptance audit and does not reopen
  M1/M2/M3.
- **Boundaries kept:** No production code, tests, fixtures, manifests,
  lockfile, ADRs, accepted milestone records, or implementation records were
  modified by QA. Only this report was created/updated. Nothing was staged or
  committed.
- **No physical-hardware/export/analog claim:** verification covers in-repo
  software evidence and CPAL output on two explicit host connection devices
  (PulseAudio Sound Server and JACK Audio Connection Kit). It does not claim
  physical NES, analog/DAC, target-driver/export parity, or cross-platform
  device-matrix validation. `BandLimitedBox4` remains provisional.
- **Formal M4 status unchanged:** M4 remains **IN PROGRESS / NOT ACCEPTED**
  (`docs/implementation/milestone-4-progress.md`). No original M4 acceptance
  criterion is claimed met here.

## 1. Evidence inspected

### 1.1 Contract, boundaries, and records

- `docs/13-development-roadmap.md` §6 (Phase 4 tasks, Mandatory Milestone 4
  deliverable/acceptance), `docs/14-agent-work-breakdown.md`,
  `docs/06-system-architecture.md` §2 dependency direction (the diagram
  explicitly includes `nes-engine --> chipcomposer-gui` and
  `nes-audio-output --> chipcomposer-gui`), and `AGENTS.md`.
- `docs/implementation/README.md` (M4 IN PROGRESS row and M4 update note),
  `docs/implementation/milestone-4-progress.md` (final updated implementation
  report), and accepted records
  `docs/implementation/milestone-2-acceptance.md`,
  `docs/implementation/milestone-3-acceptance.md`,
  `docs/implementation/milestone-3-completion.md`,
  `docs/implementation/milestone-3-independent-qa.md`,
  `docs/implementation/milestone-3-owner-decisions.md`.
- `Cargo.toml`, `Cargo.lock`, `crates/chipcomposer-gui/Cargo.toml`.

### 1.2 Implementation and tests

- `crates/chipcomposer-gui/src/playback.rs` (new, 1091 lines)
- `crates/chipcomposer-gui/src/app.rs`
- `crates/chipcomposer-gui/src/editor.rs`
- `crates/chipcomposer-gui/src/new_project.rs`
- `crates/chipcomposer-gui/src/piano_roll.rs` (help text only)
- `crates/chipcomposer-gui/src/lib.rs`
- `crates/chipcomposer-gui/tests/playback_flow.rs` (new, 13 tests: 12 pass,
  1 ignored real-device test)
- `crates/chipcomposer-gui/tests/new_project.rs`, plus existing
  `tests/{editor_flow,gui_kittest,piano_roll,tracker_model,workspace_layout}.rs`
- Relevant unchanged engine/adapter sources inspected for integration
  semantics: `crates/nes-engine/src/context.rs`,
  `crates/nes-engine/src/controller.rs`, `crates/nes-engine/src/compiler.rs`,
  `crates/nes-audio-output/src/controller.rs`.

### 1.3 Follow-up changes independently reviewed on this snapshot

- **Seek acknowledgment (D1-R #1):** `SeekAck { target, started_from,
  observed_change }` (`playback.rs:125-131`). `poll()` marks
  `observed_change` once position differs from `started_from`; acknowledges
  when `state.position_cycle == target` (paused/stopped exact target) or when
  Playing has `observed_change && state.position_cycle >= target`
  (`playback.rs:349-373`). Acknowledged position adopts the controller's
  reported position instead of pinning the display at `target`; repaint stays
  requested until acknowledgment.
- **Flag lifecycle (D1-R #2):** `release_controller()` now clears `stopping`
  and `seeking_to` in addition to installed identity/hash/replacement
  (`playback.rs:1023-1032`), covering device-fault, Stop-failure and
  compile-failure release paths. `on_project_edited`, `stop`, `seek_cycle`,
  `pause` (stopping), and `play` clear/replace flags as appropriate.
- **Deferred-install Play failure (D2 edge):** In `play()`, if a deferred
  snapshot was just installed (`needs_install`) and `submit(Play)` fails, the
  new code cancels any pending replacement, releases the controller
  fail-closed, resets transport/position, and clears flags
  (`playback.rs:544-567`). New deterministic test
  `play_submission_failure_after_deferred_install_releases_controller`
  (`tests/playback_flow.rs:222-238`) asserts submit error, no controller,
  stopped/zero transport, error recorded, and no repaint requested.
- **Real-device coverage:** The ignored test now performs a playing Seek to
  `500_000` and asserts the acknowledged display advances past the target
  (`tests/playback_flow.rs:630-654`), alongside open/format/position advance,
  Stop reset acknowledgment, replacement compile + Play on the open device,
  and Pause/Stop.
- **Previously verified retained items:** compile-while-stopped/paused defers
  snapshot installation until Play; XRUN/Underrun transient; failed loop
  command rollback; structured compile-error diagnostics; missing-asset
  omission via `active_asset_map`; Drop teardown via worker; stale pending-open
  generation/revision/song guards; `DeviceChanged`/`EngineError` fatal
  handling; no `nes-*` source/callback changes.
- **Progress report updated** with the above, the 428/0/7 workspace count, and
  the explicit GUI/control-thread compile/prepare/reclaim limitation. A
  documentation-only follow-up corrected the previously noted stale repaint
  sentence in `milestone-4-progress.md` §2.1; it now describes repaint as
  requested while playing, opening a device, stopping, or awaiting seek
  acknowledgment, matching `needs_repaint()` (no production/test code changed).

## 2. Commands executed and exact results

All commands were run from the repository root
`/home/ovidio/Projects/chipcomposer` against the final snapshot above.

Toolchain note (same environment limitation preserved from M2/M3): the
repository pins channel `1.100.1` in `rust-toolchain.toml`, which is unavailable
on this host; system `rustc 1.101.0 (4fe83d837 2026-12-22)` and
`cargo 1.101.0 (6b5fa4792 2026-12-16)` were used. `--locked` was used
throughout.

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | 0 | **PASS** (no formatting diffs). |
| 2 | `cargo check --workspace --locked` | 0 | **PASS**. |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| 4 | `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 428 passed, 0 failed, 7 ignored.** GUI targets: `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `piano_roll` 6, `playback_flow` 12 passed / 1 ignored, `tracker_model` 4, `workspace_layout` 2. Ignored (7): `nes-audio-output` `hardware` 2 host-dependent tests; `nes-domain` `golden_fixture` regeneration helper; `nes-engine` `m2_criterion5_reference` regeneration helper; `m2_representative_composition` regeneration helper; `m2_representative_composition_v2` regeneration helper; `chipcomposer-gui` real-device preview test. |
| 5 | `cargo doc --workspace --no-deps --locked` | 0 | **PASS** (additional verification of the progress report claim). |
| 6 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS.** `negotiated format: 48000 Hz, 2 channels, F32`; `real playback position advanced: 38181 -> 782727 (latency Some(63208333) ns, xruns Some(0), callback errors Some(0), queue overflows Some(0))`; `playing seek acknowledged and advanced past target 500000: cycle 801818`; `replacement snapshot advanced to cycle 19090 using negotiated format 48000 Hz / 2 ch`. |
| 7 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="JACK Audio Connection Kit" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS.** JACK ALSA plugin emitted non-fatal `snd_pcm_jack_open` client-name truncation warnings. `negotiated format: 48000 Hz, 2 channels, F32`; `real playback position advanced: 0 -> 2443636 (latency Some(682666667) ns, xruns Some(0), callback errors Some(0), queue overflows Some(0))`; `playing seek acknowledged and advanced past target 500000: cycle 1110909`; `replacement snapshot advanced to cycle 1221818 using negotiated format 48000 Hz / 2 ch`. |
| 8 | Default-device ignored test (no `CHIPCOMPOSER_TEST_AUDIO_DEVICE` set) | 101 | **FAILED as host-environment limitation, matching the implementation report.** ALSA reported `snd_pcm_dmix_open unable to open slave`; `audio device unavailable: audio device error: The requested device is temporarily busy. Another application or stream may be using it.` Explicit PulseAudio and JACK devices above passed. |

Reproduced reported results: `428 passed / 0 failed / 7 ignored`, 13
`playback_flow` tests (12 pass / 1 ignored), playing-seek acknowledgment past
`500000` on both explicit devices (PulseAudio `801818`, JACK `1110909`), and
replacement values PulseAudio `19090` / JACK `1221818` matched. Live
latency/position values vary run to run as expected; the specific values above
are from this QA run.

## 3. Coverage and evidence mapping

### 3.1 New empty project and starter instruments

- `new_project.rs` constructs a complete canonical Project JSON v2 in domain
  types: one song/section/order, five 64-row channel patterns, four starter
  instruments (IDs 9–12: Pulse 1/2, Triangle, Noise) with row-0 instrument
  activation and no note/volume/effects, and an empty DMC pattern because no
  DMC sample exists. `next_id = 13`.
- `tests/new_project.rs::new_project_creates_valid_empty_project_with_all_channel_patterns`
  asserts `validate_integrity` valid/empty diagnostics, exact instrument
  IDs/names/parameters/sequences, row-0 instrument assignments per non-DMC
  channel, DMC emptiness, revision 0, `next_id = 13`.
- This is canonical domain data; no GUI-only compiler/sequencer special case.
  The starter-instrument policy is a GUI-owned prototype new-project template
  policy, not an approved domain default (documented in the progress report).
- `tests/new_project.rs` verifies inserting a note over row 0 preserves the
  starter instrument, moving leaves the row-0 instrument assignment intact,
  resize adds the explicit Cut, undo/redo preserve the assignment, save/reopen
  round-trips the package, and the UI New Project button supports undo/redo.
- Evidence gap: end-to-end compile/render of starter instruments is exercised
  in `playback_flow` only for Pulse 1; Pulse 2/Triangle/Noise are
  parameter-asserted but not each compiled/rendered end to end; DMC-note compile
  error is not explicitly tested.

### 3.2 Piano Roll edit workflow, undo/redo, save/reopen

- Existing `tests/piano_roll.rs` (6 tests) covers note-block derivation,
  insert/select/move/resize/delete via domain commands with undo/redo,
  save/reopen preserving edited notes, accessible named controls, and mouse
  drag move/resize including explicit Cut stop events.
- `tests/new_project.rs` proves a newly created project opens in Piano Roll on
  Pulse 1 Pattern #4 with a usable first-note insert/edit/move/resize path,
  undo/redo, and native package save/reopen.
- `tests/playback_flow.rs::new_project_piano_roll_compile_mock_transport_save_and_reopen`
  saves/reopens in fresh `EditorState` and recompiles to identical
  `CompilationIdentity` and operation count; reopened Play installs identity
  matching the compiled timeline hash.

### 3.3 Production compilation via accepted M3 APIs

- `playback.rs::compile_inner` (`:751-848`) resolves the exact injected Beta
  driver through `EditorState::resolve_driver` (`editor.rs:455`), reads present
  package assets via `EditorState::active_asset_map` (`editor.rs:545`; missing
  assets omitted so typed compiler errors can surface), uses
  `EffectExecutionRegistry::with_provisional_builtins()`, and calls
  `nes_engine::compile_song(project, CompilationRequest::new(project, song_id,
  driver), &registry, &assets)`. It records identity, region, duration, loop
  range, operation count, and diagnostics.
- Compilation installs immediately only while Playing; while Stopped/Paused it
  is deferred and installed on `play()` before Play. Tests assert no mock
  identity/command on stopped compile, deferred replacement identity until
  Play, and no fresh-context sound during manual Compile.
- `new_project_piano_roll_compile_mock_transport_save_and_reopen` asserts
  installed snapshot identity equals `summary.identity.timeline_hash` after
  Play, renders non-zero PCM through `nes_engine::render_offline` with
  `BandLimitedBox4`, and confirms reopen recompile identity/operation-count
  equality.
- `recompilation_replaces_snapshot_generation_safely_and_play_autocompiles`
  confirms changed project → new identity/timeline hash; old snapshot remains
  installed during stopped deferred compile; Play installs the new one
  generation-safely; edit invalidation and Play auto-compile work.
- No duplicate compiler, APU, sequencer, register table, or mixer exists in the
  GUI: all compilation/render/timeline/controller behavior is delegated to
  `nes-engine`/`nes-audio-output`.

### 3.4 Transport through `PlaybackController` (mock and CPAL)

- `PlaybackManager` maps Play/Pause/Stop/Seek(`ResetVoices`)/SetLoop onto
  bounded `PlaybackCommand`s through the shared trait; tests assert exact mock
  command sequences including deferred compile and Play install.
- `tests/playback_flow.rs` (12 non-ignored tests) covers new-project→note→
  compile→mock transport→save/reopen; recompile/deferred install; compile
  while stopped/paused + asynchronous stop repaint-ack assertion; Play-submit
  failure after deferred install releases controller/clears flags; Underrun/
  loop rollback; compile failure stops prior playing snapshot; compile
  failure/invalid instrument preservation; edit invalidation; unavailable
  device; injected `DeviceChanged` release; UI end-to-end transport; UI
  compile-failure diagnostics/status; all pass.
- Stop acknowledgment keeps requested stopped/zero display and repaint until
  the callback confirms `Stopped && position 0`; Stop submission failure
  releases controller fail-closed. Seek acknowledgment now handles a Playing
  callback that renders past the target by using `SeekAck` observed-change/
  `>= target` logic and adopts the controller's reported advanced position;
  paused/stopped seeks acknowledge at exact target. Real-device test confirms
  playing seek past `500000` on PulseAudio and JACK.
- Real CPAL path: opening on worker thread; pending-open generation/revision/
  song checks; snapshot preparation off-RT; replacement generation-safe;
  `PlaybackManager::Drop` worker teardown; real ignored test covers open/
  negotiated format/position advance, playing seek acknowledgment, Stop reset
  acknowledgment, replacement compile + Play on open device, Pause/Stop. Both
  explicit devices passed; default ALSA failed busy as documented.
- Loop command/flag forwarding is tested; new projects declare no loop range
  (evidence gap §4.2).

### 3.5 Explicit errors and project/session preservation

| Case | Evidence | Result |
|---|---|---|
| Compile failure / missing instrument | `compile_failure_preserves_project_and_reports_explicit_error`, `compile_failure_stops_a_previous_playing_snapshot`, `ui_compile_failure_is_explicit_and_preserves_session` | Project/revision unchanged; explicit `Compile failed`/status; snapshot cleared; prior playback stopped or controller released on Stop failure; structured diagnostics retained. |
| Unavailable audio device | `unavailable_device_is_reported_asynchronously_and_preserves_session` | Async `audio device unavailable` error; no controller installed; compiled summary/project preserved. |
| Device/playback error | `injected_device_failure_releases_controller_and_preserves_project` (`DeviceChanged`); Underrun test | Fatal event releases controller, resets transport/flags, preserves project; Underrun transient. |
| Bounded command rejection | `underrun_event_does_not_release_controller_and_loop_failure_rolls_back`; `play_submission_failure_after_deferred_install_releases_controller`; Stop failure branch (`playback.rs:592-604`) | Submit failure reported; loop flag rolled back; deferred-install Play failure cancels/releases fail-closed; Stop submission failure releases controller fail-closed. |
| Edit/undo invalidation | `edit_invalidation_clears_snapshot_without_losing_project`, UI end-to-end undo test | Stop sent, snapshot cleared, project preserved, flags cleared. |
| New/Open/save failure preservation | Existing `editor_flow`/`gui_kittest` tests plus app wiring (`on_project_replaced`) | Existing preservation tests pass; playback invalidated on open/new. |

Coverage gaps for error paths are listed in §4.2.

### 3.6 Architecture, dependencies, and real-time boundary

- `git diff HEAD --name-only` shows no changes under `crates/nes-*`; no
  APU/engine/audio-output source, fixtures, or callback code changed. Real-time
  callback contract unchanged from accepted M3. No production core/APU/
  audio-output changes in any follow-up.
- `chipcomposer-gui` added only workspace path dependencies `nes-engine` and
  `nes-audio-output` (Cargo.toml/Cargo.lock); `docs/06` dependency direction
  explicitly includes `nes-engine --> chipcomposer-gui` and
  `nes-audio-output --> chipcomposer-gui`. No third-party dependency added.
- No GUI type enters domain/engine/audio-output APIs; GUI uses shared public
  types (`Timeline`, `CompilationIdentity`, `PlaybackController`,
  `CpalPlaybackController`, etc.).
- GUI compile/prepare/open/teardown work is external to the callback; no audio
  rendering on GUI thread. Compilation/preparation and control-side retired
  context reclamation remain on the GUI/control thread (documented prototype
  limitation; M4 responsiveness criteria remain open).
- `editor.rs` additions are reader helpers; `piano_roll.rs` change is help text
  only; `lib.rs` re-exports playback types.

### 3.7 Regression behavior

- Full workspace: 428 passed / 0 failed / 7 ignored; all pre-existing GUI
  targets (`editor_flow` 10, `gui_kittest` 7, `piano_roll` 6, `tracker_model`
  4, `workspace_layout` 2, `new_project` 6) pass, plus unchanged M1/M2/M3 and
  hardware/audio/domain/engine tests. No accepted milestone record modified.

## 4. Findings

### 4.1 Remediation confirmation — no must-fix defect found on this snapshot

- **Original D1 Stop/Seek acknowledgment:** Stop keeps requested
  stopped/zero display and repaints until callback confirms; Stop failure
  releases fail-closed. Playing seek acknowledgment no longer relies solely on
  exact position equality; `SeekAck` acknowledges when position changed and is
  `>= target` while Playing, adopting the advanced controller position, and
  exact target for paused/stopped. Real-device PulseAudio/JACK tests confirm
  `500000` seek acknowledges and advances past target.
- **Original D1-R flag lifecycle:** `release_controller()` clears `stopping`
  and `seeking_to`; device-fault, Stop-failure and compile-failure release
  paths no longer leave stale stop/seek flags; `on_project_edited`, `stop`,
  `seek_cycle`, `pause`, and `play` clear/replace flags as appropriate.
- **Original D2 normal path and failure edge:** compile while Stopped/Paused
  defers installation until Play; failed Play submission after deferred install
  cancels pending replacement, releases controller fail-closed, resets
  transport/position/flags; deterministic test added and passes.
- **Earlier findings retained and verified:** transient Underrun/XRUN, fatal
  DeviceChanged/EngineError, loop rollback, structured compile diagnostics,
  missing-asset omission, Drop teardown, stale pending-open guards, deferred
  replacement identity/cancellation, no `nes-*` changes.

### 4.2 Non-blocking observations, limitations, and missing evidence

1. **Seek acknowledgment sampling heuristic (minor).** `SeekAck.started_from`
   is the cached display position, while a Playing callback may have advanced
   the controller position since the last poll. A backward or near-current
   seek can therefore satisfy `observed_change && position >= target` on the
   first poll before the seek command is applied, briefly acknowledging and
   displaying the pre-seek position; subsequent polls during Playing
   self-correct to the seek result. The pinned-forever defect is fixed and the
   real test covers forward seek; paused/stopped seek exact-target and
   controller-event precision remain untested edge cases.
2. **CPAL real-device coverage remains bounded.** The ignored test now covers
   open/format/position advance, playing Seek past target, Stop reset
   acknowledgment, replacement compile + Play on the open device, Pause/Stop.
   It does not cover paused/stopped CPAL Seek, Loop behavior, compile-while-
   Paused on real device, command-queue failure, XRUN/device-loss injection, or
   GUI repaint scheduling. Both explicit host devices passed; default ALSA
   failure is a host limitation, not a device-matrix claim.
3. **Deterministic pending-open seam absent.** Error path
   (`unavailable_device_...`) is tested; pending-open success, generation/
   revision/song stale discard, and worker teardown paths are source-reviewed
   only (progress report acknowledges).
4. **Remaining error-path unit coverage gaps in `playback_flow`.** Not
   exercised: `NoProject`, `NoSong`, `DriverUnavailable`,
   `CompileError::InvalidProject` integrity failure (only missing instrument),
   `Prepare`, `Reserve(Busy)`, `Replace(Busy/QueueFull/Closed)`,
   `Submit(Full/Closed)` for Pause/Stop/Seek and for non-deferred Play,
   `EngineError` message combining, `QueueOverflow`, `SnapshotRejected`/
   `SnapshotCancelled` matching flag cleanup, missing referenced asset typed
   error via `active_asset_map`, Stop-failure release branch, and fault-during-
   stop/seek flag clearing.
5. **Starter-instrument audible coverage.** Canonical parameters for all four
   starters are asserted; end-to-end compile/offline-render/playback uses
   Pulse 1 only. Pulse 2/Triangle/Noise starter compile/audible paths and
   explicit DMC-without-sample compile error are not individually exercised in
   GUI tests; M3 compiler tests cover channel instrument compilation.
6. **Loop behavior in new-project slice.** New projects have no declared loop
   (`loops: Vec::new()`; compiler loop range `None`). Loop checkbox/`SetLoop`
   command/flag are tested, but no audible loop scope exists in a new project;
   loop editing UI not in this slice. Engine loop tests pass.
7. **Seek range validation.** Seek input rejects non-`u64` text explicitly but
   accepts any `u64` value; no compiled-duration/range validation. Large seek
   targets are bounded per callback by the engine and emit silence while
   seeking, but there is no UI range warning.
8. **Play with no song does not set `last_error`.** `play()` returns
   `PlaybackError::NoSong` and UI reports `Play failed: ...`, but unlike
   `NoProject` it leaves `last_error` unset, so status line lacks error text.
   Minor consistency.
9. **`PlaybackManager` Drop/teardown fallback.** Normal CPAL teardown uses a
   worker thread; if the teardown thread cannot spawn, the `ReadyController` is
   dropped on the caller thread (`spawn_ready_teardown`, `playback.rs:1057-1068`),
   which could block the GUI briefly. Rare path.
10. **Compile/prepare/reclaim on GUI/control thread.** Synchronous
    `compile_song`, `TimelineContextFactory::prepare`, and control-side retired
    context reclamation remain on GUI/control thread; documented limitation;
    M4 responsiveness criteria remain open.
11. **Progress-report documentation detail (resolved).** The earlier stale
    `milestone-4-progress.md` §2.1 repaint sentence was corrected in a
    documentation-only follow-up to match `needs_repaint()` (playing, opening,
    stopping, or awaiting seek acknowledgment); production/test code unchanged.
    The progress report's 428/0/7 and 13-test `playback_flow` counts, playing
    seek and replacement values were reproduced.
12. **Duplicated asset readers.** `editor.rs` retains
    `active_asset_snapshot` (existing tests) and adds `active_asset_map`
    (compiler input, missing assets omitted). Not a defect; minor duplication.

## 5. Preserved limitations, remaining M4 scope, and gates

| Item | Classification | Basis / effect |
|---|---|---|
| M4 original deliverable and acceptance criteria (keyboard-only tracker workflow/native focus/stuck-note tests; standard/stress responsiveness/virtualization targets; full failure-injection matrix/mock-export seam; completion of Phase 4 tasks/menus/job center/scopes/meters/validation) | **Remaining M4 scope / NOT MET** | `docs/13` §6; `milestone-4-progress.md` §§5–6. This slice is partial; M4 remains IN PROGRESS / NOT ACCEPTED. |
| CPAL real-device matrix: paused/stopped Seek, Loop, compile-while-Paused, physical device loss/XRUN/recovery stress, automatic `recover_device` UI wiring, device-selection UI, cross-platform devices, production latency claims | **Missing evidence / later device gate** | Progress report §6; real test limited to explicit PulseAudio/JACK host devices; no physical/analog claim. |
| Deterministic pending-open success/cancellation/teardown seam; remaining error-path matrix (§4.2 item 4) | **Missing test evidence** | Implementation mostly explicit; regression coverage incomplete. |
| Loop scope behavior/new project loop editing; CPAL Loop audible evidence | **Missing evidence / scope** | New project has no declared loop; only command/flag forwarding tested; engine loop tests unchanged. |
| Starter-instrument policy (IDs 9–12 fixed defaults, row-0 activation, no DMC starter) | **GUI-owned prototype policy, not approved domain default** | Progress report §6; no Project JSON/domain contract change; tests assert canonical data. |
| Compilation/preparation and retired-context reclamation on GUI/control thread; synchronous file open/save; no autosave/recovery | **Preserved prototype limitation / remaining M4** | Progress report §2.1/§6; responsiveness targets open; not RT callback. |
| Production driver/export parity, FamiStudio 4.5.4 provenance/license, `BandLimitedBox4` provisional, M3 API/docs/16 reconciliation | **External/unresolved gates (unchanged)** | `docs/11`, `docs/13`, `docs/16`, `docs/17`; M3 acceptance limitations preserved; M4 does not freeze provisional M3 APIs. |
| Phase 0 not exited; ADR-004/006 provisional; dependency/license gate (`cargo deny`) remains open; project license undecided | **External/unresolved gate (unchanged)** | `docs/17`, `docs/18`, M3 acceptance; not run/reopened here. |
| Pinned toolchain `1.100.1` unavailable; verified with system `1.101.0` | **Environment limitation** | Same as M2/M3 records; `--locked` used. |
| Default ALSA device failed busy on this host; explicit PulseAudio/JACK passed | **Environment limitation** | Reproduced command #8; not a release/device-matrix claim. |
| Release-mode M4 test run, `cargo deny`, real exporter tests, physical NES/analog tests | **Not run in this QA pass** | Out of assigned scope or unchanged/gated; not claimed passed. |

## 6. Confirmation of accepted milestone records

- `git diff HEAD -- docs/13-development-roadmap.md
  docs/implementation/milestone-2-acceptance.md
  docs/implementation/milestone-2-owner-decisions.md
  docs/implementation/milestone-3-acceptance.md
  docs/implementation/milestone-3-completion.md
  docs/implementation/milestone-3-independent-qa.md
  docs/implementation/milestone-3-owner-decisions.md` produced **no diff**.
- `docs/implementation/README.md` was changed only to add the M4 IN PROGRESS
  status sentence/row and M4 update paragraph; M2/M3 accepted statuses remain
  unchanged.
- No changes under `crates/nes-*`, no fixture/manifest/lock additions beyond
  the two workspace path dependency edges in `Cargo.toml`/`Cargo.lock`, and no
  modifications to accepted records or implementation source by QA; only this
  QA report was created/updated.

## 7. Overall focused QA verdict

**FOCUSED QA VERDICT: PASS on the implemented M4 first vertical slice for the
verified snapshot — no must-fix defect found; non-blocking gaps and gates
preserved; M4 remains IN PROGRESS / NOT ACCEPTED.**

- **Automated validation commands: PASS.** `cargo fmt --all -- --check`,
  `cargo check --workspace --locked`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings`, `cargo test --workspace --locked --no-fail-fast`
  (428 passed / 0 failed / 7 ignored; `playback_flow` 12 pass / 1 ignored), and
  `cargo doc --workspace --no-deps --locked` all exited 0 on the final verified
  snapshot.
- **Explicit-device CPAL path: PASS for exercised flows.** PulseAudio Sound
  Server and JACK Audio Connection Kit both passed the ignored real-device test
  (negotiated 48 kHz / 2 ch / F32; position advanced; playing Seek `500000`
  acknowledged and advanced to `801818`/`1110909`; replacement snapshot
  advanced on the open device; 0 xruns/callback errors/overflow); default ALSA
  failed busy as documented.
- **Vertical slice workflow evidenced:** new-project starter instruments,
  Piano Roll edits/undo/redo/save-reopen, production `compile_song` integration,
  deferred compile/Play install, mock/CPAL transport including Stop/Seek
  acknowledgment and failure preservation, error diagnostics, architecture
  boundaries, unchanged RT callback, and regression suite all pass.
- **Remediation verified:** original D1 Stop display acknowledgment, D1-R Seek
  acknowledgment/flag lifecycle, original D2 deferred compile/install race, and
  deferred-install Play-submit failure fail-closed handling are fixed on this
  snapshot with deterministic and/or explicit-device evidence.
- **M4 remains IN PROGRESS / NOT ACCEPTED.** No original M4 acceptance
  criterion is claimed met; remaining M4 scope, missing evidence, and external
  gates remain as listed in §5. No accepted M2/M3 or milestone record was
  modified.
