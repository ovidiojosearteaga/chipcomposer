# Mandatory Milestone 4 — A1 Closure Independent QA Review

**Date:** 2026-12-29
**Review scope:** Independent verification of the uncommitted working tree based on
`da12e61f7ea0acd98224d276f3dcd6bd90911f7fac67916b64b0a138efe2ad07` for the claimed
M4 **A1** closure only, against `docs/13-development-roadmap.md` §6 A1
(“Complete keyboard-only tracker workflow and native focus/stuck-note tests”),
`docs/12-testing-strategy.md` §8, `docs/05-ux-ui-specification.md`
(§2.3/§5.1/§6.1 keyboard focus and opt-in audition), and
`docs/implementation/milestone-4-progress.md` §12 (plus prior §10/M4 context).
**Nature:** Independent QA/evidence review, not implementation remediation. No
implementation, test, script, manifest, lockfile, fixture, or existing milestone
record was modified by this review. This report file is the only addition.

**Advisory A1 verdict: PARTIAL — core keyboard-only workflow and automated/native
focus, window-deactivation and real-audio stuck-note evidence PASS with no
must-fix implementation defect found, but the full `docs/12` §8 native/manual
matrix (live Dvorak/AZERTY/IME, real pointer dock drag, Alt+Tab/Show Desktop,
native Wayland, real hardware repeat) remains unexecuted/documented manual
procedure rather than independently verified. M4 remains IN PROGRESS / NOT
ACCEPTED; see §6.**

## 1. Reviewed snapshot and change boundary

- Repository: `/home/ovidio/Projects/chipcomposer`, base `da12e61`; working tree
  uncommitted. Nothing was staged, committed, or pushed by this review.
- The working tree is cumulative M4 work relative to `da12e61` (first slice,
  Block 2/3, completion slice, acceptance-preparation record, and the A1 closure
  changes). This review verified the A1 change set and boundary, and did not
  re-open M1–M3 or re-review A2/A3/T5/T6.
- A1 source/evidence claimed and inspected:
  - `crates/nes-engine/src/{command,controller,compiler,context,lib}.rs` and
    `crates/nes-engine/tests/preview.rs`: bounded `Copy` `PreviewWrites`/
    `PreviewNoteCommand`/`PreviewStopCommand`, `preview_note_command` reusing
    canonical compiler encoding helpers, preview APU context with
    release-on-Stop/PanicSilence and silent mix when not previewing, mock command
    recording.
  - `crates/nes-audio-output/src/controller.rs` and
    `controller_c4_tests.rs`: CPAL mapping to the bounded RT command ring and
    deterministic preview adapter/overflow tests.
  - `crates/chipcomposer-gui/src/{playback,tracker,app,main,piano_roll,lib}.rs`:
    preview orchestration/cleanup, opt-in physical-key audition, window/widget
    focus-loss quarantine/cleanup, hidden `App::logic` focus observation, and
    `note_block_id` visibility for drag-cancellation.
  - New GUI tests `tests/preview_audition.rs` (11), `tests/native_focus.rs` (7),
    `tests/keyboard_layout_ime.rs` (3); existing `m4_completion` (9),
    `editor_flow` (10), `gui_kittest` (7), `piano_roll` (6), `block3_editing`
    (14), and other prior suites remain green.
  - Native harness `examples/native_a1_probe.rs`,
    `scripts/native_a1_probe.sh`, `scripts/a1_xtest.c`,
    `scripts/a1_pcm_stats.rs`, `NATIVE_A1_VERIFICATION.md`.
- Boundary checks:
  - `git status`/`git diff`: no changes to `crates/nes-domain/**`,
    M1–M3 acceptance records/fixtures, numbered specifications `docs/00…18`,
    `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, or `.github`.
  - `#![forbid(unsafe_code)]` remains in `nes-engine`, `nes-audio-output`, and
    `chipcomposer-gui`; the C helper is an external test-only tool (`cc`/Xlib),
    not linked into ChipComposer. No Project JSON v2/domain command/format
    changes and no new third-party dependencies.
  - No unrelated A2/A3/T5/T6 feature work was found in the A1 delta; the only
    playback/GUI additions beyond preview/focus are the preview cleanup calls
    into existing transport/device paths and the drag-id visibility needed for
    focus/dock-drag cleanup. Existing prior-slice changes in the cumulative
    working tree were not re-certified here.
- Host/toolchain: Arch Linux KDE Wayland session (`XDG_SESSION_TYPE=wayland`,
  `WAYLAND_DISPLAY=wayland-1`, `DISPLAY=:1` XWayland/X11). Repository pins
  `rust-toolchain.toml` 1.100.1; host has system Rust/Cargo **1.101.0**
  (pinned 1.100.1 unavailable). Native probe script forces the X11 backend
  (`env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET DISPLAY=:1`).

## 2. Commands and exact reproduced results

All commands were run in the repository root on the current uncommitted tree.

| Command | Exit | Result |
|---|---:|---|
| `cargo fmt --all -- --check` | 0 | **PASS** (no formatting diffs). |
| `cargo check --workspace --locked` | 0 | **PASS**. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 513 passed, 0 failed, 7 ignored.** The 7 ignored are the two `nes-audio-output` host-dependent hardware tests, one `nes-domain` golden regeneration helper, three `nes-engine` regeneration helpers, and the GUI `playback_flow` real-device test. |
| `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| `cargo test -p chipcomposer-gui --release --locked` | 0 | **PASS — 121 passed, 0 failed, 1 ignored** (ignored real-device `playback_flow`). Per-target: lib unit 2; `autosave_recovery` 12; `block3_editing` 14; `device_recovery` 14; `editor_flow` 10; `gui_kittest` 7; `keyboard_layout_ime` 3; `m4_completion` 9; `native_focus` 7; `new_project` 6; `piano_roll` 6; `playback_flow` 12 pass + 1 ignored; `preview_audition` 11; `responsiveness` 2; `tracker_model` 4; `workspace_layout` 2; main unit 0. |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS** on explicit host PulseAudio device: `48000 Hz, 2 channels, F32`; position advanced `19090 -> 782727`; playing seek target `500000` acknowledged and advanced to cycle `801818`; replacement snapshot advanced to cycle `19090`; `xruns Some(0)`, `callback errors Some(0)`, `queue overflows Some(0)`. |
| `bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | 0 | **PASS** — real KWin/XWayland focus-loss/return, held-key/entry/drag cleanup, stale/repeat key, shortcut transition, modal blocking; logs `/tmp/chipcomposer-a1-native/{focus,modal}.jsonl`. |
| `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | 0 | **PASS** — real CPAL preview active/stop plus PulseAudio default-sink monitor capture; `pcm_stats: PASS`; logs `/tmp/chipcomposer-a1-native/{audio.jsonl,audio_preview.raw,pcm_stats.txt}`. |

Workspace test counts include the new evidence targets exactly: `nes-engine
preview` 7; `nes-audio-output` unit 38; GUI `preview_audition` 11,
`native_focus` 7, `keyboard_layout_ime` 3; existing `m4_completion` 9,
`editor_flow` 10, `gui_kittest` 7, `piano_roll` 6, `block3_editing` 14. No
flakiness/failures were observed in these runs.

## 3. Native focus and stuck-note evidence reproduced

### 3.1 Basic native script (KDE KWin / XWayland, `DISPLAY=:1`)

- Seed/startup: after real focus/seed, log shows `physical_piano_mode=true`,
  `audition_physical_keys=true`, `tracker_entry="C-"`, `piano_drag=true`,
  `held_physical_keys=0`.
- Injected physical `Z` keydown through winit/egui: `key="Z"`, `pressed=true`,
  `repeat=false`, `held_physical_keys=1`.
- Real KWin minimization/deactivation: hidden `App::logic` observation logged
  `window_focused=false`, `held_physical_keys=0`, `tracker_entry=null`,
  `piano_drag=false`, status
  `Window focus lost: pending keyboard/drag/preview input cleared.`;
  subsequent hidden pass cleared the transition guard without duplicate loss.
- Restore: focus gain logged `window_focused=true`,
  `focus_transition_guard=true`; next frame cleared the guard.
- Post-return keys: stale `Z` release left `held_physical_keys=0` and revision
  unchanged (`1`); fresh `Z` press set `held_physical_keys=1` and revision `2`;
  duplicate press without release logged `repeat=true` with revision staying
  `2`; release cleared held state; `Ctrl+4` (`key="Num4"`, `ctrl=true`,
  `command=true`) changed mode to `Arrange`.
- Modal scenario (`modal:job_center`): `Ctrl+4` observed with
  `show_job_center=true`, mode stayed `Compose`; no `"mode":"Arrange"` line in
  `modal.jsonl`.

### 3.2 Real CPAL/audio capture run

- Native probe opened the existing `PlaybackManager` CPAL path on
  `PulseAudio Sound Server`, negotiated `48000 Hz / 2 channels / F32`, then
  stopped transport (`playback_transport="Stopped"`), `playback_controller_label
  ="CPAL"`, `playback_device_status="Ready"`.
- Physical `Z` input: `held_physical_keys=1`,
  `preview_active_channel_count=1`, `preview_active_channels=["Pulse1"]`,
  `preview_note_submit_count=1`, `preview_stop_submit_count=0`,
  `preview_error=null`.
- Real KWin minimize/focus loss: `window_focused=false`,
  `held_physical_keys=0`, `tracker_entry=null`, `piano_drag=false`,
  `preview_active_channel_count=0`, `preview_active_channels=[]`,
  `preview_stop_submit_count=1`, `preview_error=null`,
  `playback_xrun_count=0`, `playback_callback_error_count=0`, status
  `Window focus lost: pending keyboard/drag/preview input cleared.` The script
  did not send key-up until after PCM verification, so silence occurred while
  the physical key remained pressed.
- PulseAudio monitor capture (`parec` default sink `.monitor`, raw s16le 48 kHz
  mono; `/tmp/chipcomposer-a1-native/audio_preview.raw`):
  `samples=124416 duration_ms=2592.0`; leading 300 ms `RMS=0.0 peak=0
  nonzero=0`; middle `RMS=7102.6 peak=12114 nonzero=40960`; trailing 500 ms
  `RMS=0.0 peak=0 nonzero=0`; `pcm_stats: PASS`
  (`/tmp/chipcomposer-a1-native/pcm_stats.txt`). This reproduces real audible
  preview while held and exact-zero capture after native focus loss, not merely
  GUI flag clearing.
- Minor run-to-run capture-length variation only: progress §12.5 records an
  earlier `123,904`-sample/`2581.3 ms`/middle RMS `7123.8` run, while
  `NATIVE_A1_VERIFICATION.md` and this reproduction show
  `124,416`/`2592.0 ms`/RMS `7102.6` (peak `12114`, nonzero `40960` identical).
  All pass thresholds and the substantive claim (sound while held, zero after
  focus loss) are identical.

## 4. Requirement checklist and source assessment

| Requirement / check | Independent result | Evidence and notes |
|---|---|---|
| Complete keyboard-only tracker workflow (navigation, entry, effect columns, range selection, clipboard, undo/redo, incompatible-channel paste, resize) | **PASS (automated)** | `m4_completion::keyboard_only_tracker_workflow_and_focus_loss_guard` covers keyboard navigation/entry/effect/range copy/paste/undo/redo; `block3_editing` covers clipboard note duration/resize/reuse/cross-channel rejection/effects/undo; `piano_roll` covers note resize; `editor_flow` and `gui_kittest` remain green. Prior workaround in the m4_completion test clearing `entry` after unmodified `E` remains a test-granularity note, not a new A1 defect. |
| Physical-key note release on focus loss/window deactivation | **PASS (native + deterministic)** | Native KWin minimization/deactivation through real eframe/egui and hidden `App::logic` clears held keys/entry/drag/preview (`app.rs:203-222,348-406`; `main.rs:11-17`); `tests/native_focus.rs` covers same-frame loss, transient loss/gain, hidden logic, focus-return quarantine. |
| No repeats / no stuck notes | **PASS (automated + native audio)** | Ignored repeat events (`tracker.rs:629-706`), stale-release harmlessness, channel-scoped stop and older-key-release behavior; `nes-engine/tests/preview.rs` 7/7 verifies audibility, stop/Stop/Panic exact silence, mix safety, checkpoint and zero-allocation callback; native real CPAL/PulseAudio capture shows exact silence after focus loss. |
| Physical-key note release on **dock drag** | **PARTIAL (deterministic only; real pointer drag manual)** | `tests/native_focus.rs::widget_focus_change_clears_tracker_entry_held_keys_and_piano_drag` and `::dock_drag_cancels_stale_piano_note_drag`; `app.rs:577-594` clears piano drag when `dragged_id` differs from `note_block_id`. No real desktop dock separator/tab pointer drag was executed; it is documented manual procedure (#4 in `NATIVE_A1_VERIFICATION.md`). |
| US / Dvorak / AZERTY and IME cases | **PARTIAL (deterministic tests; live native sessions manual)** | `tests/keyboard_layout_ime.rs` 3/3 verifies physical-position piano mapping across US/Dvorak/AZERTY synthetic logical/physical keys, logical modifier shortcuts, no physical-only shortcut inference, IME Preedit/Commit ignored by the custom tracker cell while committed Text works. Live `setxkbmap dvorak`/`fr` switching and real IME daemon (none running) are documented manual procedures (#1–2). |
| Native platform test matrix | **PARTIAL (one XWayland/X11 host verified; native Wayland/Alt+Tab/real hardware repeat manual)** | Native probe forces X11 backend on KDE Wayland/XWayland; key injection uses `XSendEvent` because XTest fake events are reported inert, then real KWin minimize/focus. Native Wayland backend, Alt+Tab/Show Desktop, and real hardware key repeat are documented manual procedures (#3, #5). This is disclosed in progress §12.8 and `NATIVE_A1_VERIFICATION.md`. |
| UI navigation does not emit notes unless audition explicitly enabled | **PASS** | `TrackerState::audition_physical_keys` defaults `false` (`tracker.rs:203,236`); accessible checkbox “Audition physical keys” (`tracker.rs:1577-1585`); `physical_keys_without_opt_in_audition_still_edit_without_emitting_preview` proves editing occurs with zero preview commands; disabling checkbox releases active preview (`preview_audition.rs:662`). |
| Preview uses existing engine/`PlaybackController` contract; no GUI engine/APU duplication | **PASS** | `preview_note_command` lives in `nes-engine` (`compiler.rs:334-458`) reusing extracted compiler encoding helpers (`pulse_control_value`, `triangle_cut_value`, `noise_cut_value`, timer/sweep helpers); `PlaybackManager` only calls it and submits bounded `PlaybackCommand::PreviewNote/PreviewStop` (`playback.rs:1320-1435`); CPAL adapter maps both to `TransportCommand` through existing bounded ring (`controller.rs:736-753`); preview APU lives in `TimelineContext` (`context.rs:656-741`). No register tables/key words in GUI source; no audio callback allocation (allocation-free test passes). |
| Preview cleanup across focus, edit, Stop, Panic, device fault/configure/release, missing controller | **PASS (with non-blocking edge finding F1)** | `PlaybackManager` tracks active stop writes per channel and clears on `stop`, `panic_silence`, `on_project_edited`/replace, configure, device fault, ready-handle install, controller release, missing ready (`playback.rs:1320-1435,1446,1525,1540,1571,2461,2610,2623`); `PanelsState::handle_window_focus_loss` stops previews (`app.rs:203-215`). Deterministic tests cover focus/widget/edit/undo/Stop/Panic/fault/configure/submission failure/channel scoping. Edge F1 below notes failure-clear vs engine stop on full command ring. |
| Focus/native cleanup audit for panics/borrows | **PASS** | No new unsafe, no user-input unwrap/expect in changed paths, no borrow panic; event quarantine (`app.rs:557-574`), transition/same-frame detection (`app.rs:348-406`), widget focus fallback and dock-drag cancellation (`app.rs:577-594`), hidden logic observed in `main.rs`; `PlaybackManager` drop clears state and teardown remains worker-thread. |
| Project format/domain/M1–M3/dependency/unsafe/no unrelated scope | **PASS** | No `nes-domain`/Project JSON/Cargo/lock/spec/M1–M3 changes; new engine APIs additive on `#[non_exhaustive]` enums/types; preview harness/examples/scripts are test-only. Cumulative prior-slice work is present in the working tree but was not re-certified or expanded here. |

## 5. Findings

### Must-fix findings

**None found.** No implementation defect was found that blocks the implemented
A1 scope or invalidates the independently reproduced automated/native evidence.
All required validation commands, release GUI tests, native focus/deactivation
scenario, real CPAL preview scenario, and audio-capture PCM proof reproduced as
claimed (with the capture-length run variance noted above).

### Non-blocking findings and limitations

1. **F1 (non-blocking robustness) — preview stop state is cleared before a
   failed submission, so command-ring saturation can drop the only stop.**
   `PlaybackManager::preview_stop` removes the active channel before submit
   (`playback.rs:1366-1385`), and `stop_all_previews` copies and clears
   `preview_active` before submitting (`playback.rs:1394-1422`). The existing
   `configure_and_submission_failure_clear_preview_state_and_channel_stop_is_scoped`
   test asserts GUI state clears on `SubmitError::Full`; on a real controller an
   already-applied preview can keep sounding until `Stop`/`PanicSilence` (which
   release preview in `TimelineContext`) or controller teardown. `docs/16`
   permits `SubmitError::Full` and requires transport failures surfaced, so this
   is not a demonstrated normal-flow defect; however, a future hardening pass
   could retry/fail-closed stop on saturation or submit Stop/Panic after a stop
   submission failure. The native scenarios had `xrun_count=0` and no queue
   overflow.
2. **Native/manual cases not executed:** live Dvorak/AZERTY `setxkbmap`
   sessions, real IME daemon, Alt+Tab/Show Desktop, native Wayland backend,
   real pointer dock tab/separator drag, and real hardware key repeat remain
   documented manual procedures in `NATIVE_A1_VERIFICATION.md`; the automated
   native run uses `XSendEvent` under XWayland rather than XTest/real hardware.
   Deterministic tests cover the state-machine behavior for layouts, IME events,
   widget focus, and drag cancellation. These cases are **not** claimed as
   independently verified here.
3. **Preview product limitations (disclosed):** physical-key audition is opt-in
   and chromatic pulse/triangle only (Noise/DMC not part of physical piano map;
   DMC preview returns typed `PreviewError::DmcPreviewUnsupported`);
   direct preview is not an export/target-driver claim; preview requires an
   already-ready `PlaybackController` (no automatic device open on audition);
   triangle stop uses canonical `$4008=0x00` encoding and exact silence is gated
   only when no preview channel remains active, so concurrent triangle preview
   can retain held-DAC state. These match progress §12.8 and
   `NATIVE_A1_VERIFICATION.md`.
4. **Test clarity:** `tests/native_focus.rs::stale_repeat_events_are_ignored_after_focus_return`
   comments that egui marks the second press `repeat=true` at
   lines ~303–315, but that event is constructed with `repeat:false`; actual
   `repeat:true` handling is covered directly at ~334–348 and in the native
   probe log (`repeat=true`). Coverage exists; comment/event clarity only.
5. **Documentation consistency:** progress §12.5's PCM numbers differ slightly
   from this reproduction and `NATIVE_A1_VERIFICATION.md` (capture timing), and
   the progress header/README status index still summarizes through the
   completion slice without naming the A1 closure (M4 status remains correctly
   IN PROGRESS / NOT ACCEPTED). `docs/16` remains proposed/provisional; the
   implemented `PreviewNote`/`PreviewStop` shape refines it with bounded
   precompiled writes (documented in `controller.rs:58-74`) and remains part of
   the open API-contract reconciliation.
6. **Environment/gates:** pinned Rust 1.100.1 was unavailable; all commands ran
   on system Rust/Cargo 1.101.0. `cargo deny`/license/advisory checks, pinned
   toolchain reproducibility, and physical-driver/analog validation were not run
   and remain external gates, not A1 closure evidence.

## 6. Verdict and status statement

**A1 verdict: PARTIAL.**

- **PASS/native-verified for the core A1 closure on this host:** complete
  keyboard-only tracker workflow tests; deterministic focus/widget/preview/IME/
  layout behavior; real native KWin/XWayland focus loss/window deactivation and
  hidden `App::logic` cleanup; no-repeat/stale-release behavior; real CPAL
  `PreviewNote`/`PreviewStop` over the existing bounded engine/controller
  contract; real PulseAudio capture proving audible preview while held and
  exact-zero PCM after focus loss while the physical key remains held. All
  required repository commands passed (**513 workspace tests / 0 failed / 7
  ignored**; **121 release GUI tests / 0 failed / 1 ignored**; native scripts
  PASS; real-device `playback_flow` PASS).
- **PARTIAL because** the supporting `docs/12` §8 matrix is not fully executed
  natively: real pointer dock drag, live Dvorak/AZERTY/IME sessions,
  Alt+Tab/Show Desktop, native Wayland backend, and real hardware repeat remain
  documented manual procedures, while the native probe forces XWayland/X11 and
  uses `XSendEvent`. Deterministic tests cover the corresponding logic, but
  these manual/native-platform cases are not claimed verified and are not
  waived. Preview is opt-in chromatic-only with a ready-controller requirement
  and the disclosed triangle held-DAC caveat; DMC preview is typed unsupported.
- **No must-fix implementation defect remains** in the verified A1 scope; F1–F6
  above are non-blocking robustness/verification/documentation limitations.

**This review does not accept, close, or change Milestone 4. Mandatory Milestone
4 remains IN PROGRESS / NOT ACCEPTED.** Owner acceptance is a separate decision
and is not implied by this advisory review or by any passing test. Original M4
criteria A2/A3, task T5/T6 scope, M1–M3 accepted statuses, Phase 0, ADR-004/006,
dependency/license gates, FamiStudio/provenance/licensing, production
driver/ABI approval, strict target-driver parity, physical NES/analog
validation, and Phase 8 production-export/exporter failure recovery all remain
separate, open, or unchanged as recorded elsewhere.

---

## 7. Final focused re-review addendum (2026-12-29)

**Scope of this addendum:** Independent QA re-review of the M4 **A1** closure
only: (1) the `PreviewStop` saturation correction and its regression tests,
(2) the newly executed native/manual A1 evidence and its claimed outcomes, and
(3) the existing A1 implementation/evidence necessary to check for regressions.
Sections 1–6 above are retained unchanged as the prior QA record; this addendum
supersedes §6 only for the current A1 status. No implementation, test, script,
manifest, lockfile, progress record, or `NATIVE_A1_VERIFICATION.md` file was
modified by this re-review; this addendum is the sole change.

**Current A1 verdict: PARTIAL (unchanged strict verdict).** The previously
recorded non-blocking robustness finding **F1** is resolved by a bounded,
deterministic correction verified below, and the native focus/stuck-note core
is PASS. The full `docs/12` §8 manual/native matrix is still not fully
executed: live Dvorak/AZERTY layout sessions, a real IME daemon, real pointer
dock drag, native Wayland key input, and real hardware key repeat remain
**NOT RUN** with reproduced environment limitations. These are documented
environment limitations, not observed failures, and deterministic tests cover
the corresponding state logic; they are **not waived**, so A1 is not marked
PASS. No must-fix implementation defect was found. **M4 remains IN PROGRESS /
NOT ACCEPTED.**

### 7.1 Reviewed snapshot and change boundary

- Repository `/home/ovidio/Projects/chipcomposer`, base `da12e61`, uncommitted
  working tree; nothing staged, committed, or pushed. Git status/boundary is
  unchanged from §1: no `nes-domain`, `Cargo.toml`/`Cargo.lock`, toolchain,
  `deny.toml`, `.github`, or numbered specification changes.
- Saturation correction inspected in current source:
  - `crates/chipcomposer-gui/src/playback.rs`: `preview_pending_stops` map
    (`618-622`), union helpers `preview_active_channel_count/channels` and
    `preview_pending_stop_count/channels`/`has_pending_preview_stops`
    (`815-848`), `needs_repaint` pending term (`901-911`), `poll` retry
    (`914-988`), `retry_pending_preview_stops` (`1403-1441`), `preview_stop`
    (`1445-1479`), `stop_all_previews` (`1481-1526`), delivered
    `Stop`/`PanicSilence`/project-edit cleanup (`1546-1719`), device-fault /
    ready-install / release / drop cleanup (`634-658`, `2576-2622`,
    `2728-2757`).
  - `crates/chipcomposer-gui/src/main.rs` (`11-25`): hidden/minimized
    `BetaApp::logic` polls pending stops and requests repaint while pending.
  - `crates/chipcomposer-gui/tests/preview_audition.rs` (now 16 tests):
    5 new saturation/safety tests at `749-1073`; existing submission-failure
    expectation corrected at `498-583`; other existing tests unchanged in
    intent.
  - `crates/chipcomposer-gui/examples/native_a1_probe.rs`
    (`232-333`), `scripts/a1_xtest.c`, `scripts/native_a1_probe.sh`:
    test-only probe/helper updates (pending-stop logging, `pulse1_notes`,
    `keycode` command, audio focus refocus/retry, `parec` cleanup).
- No GUI APU/engine duplicate, no unbounded queue, and no new dependency or
  architecture were introduced by the saturation correction. Pending storage
  is a per-channel bounded `BTreeMap` (at most one entry per NES channel);
  retries and helpers allocate only on the GUI thread and are bounded. The
  real-time engine/controller contracts and `#![forbid(unsafe_code)]` remain
  unchanged.

### 7.2 Saturation correction assessment

- **No false release on saturation (PASS).** `preview_stop` and
  `stop_all_previews` now remove a channel only on accepted controller
  submission; `SubmitError::Full` moves/retains it in `preview_pending_stops`
  and sets `preview_error` (`playback.rs:1445-1526`). Both
  `preview_active_channel_count` and `preview_active_channels` include pending
  stops (`817-832`), so the observable/API GUI state stays active/unconfirmed
  until delivery or an engine release path. Retry (`1406-1441`) clears only on
  `Ok` and is deterministic in channel order; `preview_stop_submit_count`
  increments only on accepted delivery. `retry_pending_preview_stops` is
  invoked from `poll()` (`987`) and `needs_repaint()` stays true while pending
  (`910`); `main.rs:19-24` keeps polling/repainting when `ui` is skipped.
- **Recovery (PASS).** Once the bounded ring accepts commands, `poll()` delivers
  the retained stops and clears pending/active; repeated polls are idempotent;
  a failed retry retains state. Tests cover single channel, two channels with
  deterministic channel order, focus loss while saturated, and focus-gain
  recovery (`preview_audition.rs:749-937`).
- **Stop/PanicSilence/project-edit/teardown safety (PASS).**
  - Delivered `Stop` clears preview state (`playback.rs:1560-1570`) because
    `TimelineContext::apply_command(Stop)` calls `release_preview()`
    (`nes-engine/src/context.rs:719-724`); delivered `PanicSilence` does the
    same (`1627-1641`; engine `738-742`). `on_project_edited` submits `Stop`
    when a compiled/active transport requires it, and on Stop submission
    failure fails closed through `release_controller()` (`1676-1705`).
  - Teardown/config/device-fault/ready-install paths clear preview state when
    engine ownership is removed or the failed stream ends
    (`configure_cpal_output` -> `release_controller`; `handle_device_fault`
    `2576-2580`; `install_ready_handle` `2728-2741`; `Drop` `634-658`); Stop
    submission failure under saturation releases the controller and clears
    state, as asserted at `preview_audition.rs:953-968`.
  - Project edit while stopped and saturated retains the pending stop and
    retries instead of reporting released (`preview_audition.rs:995-1016`).
  - A successful newer `preview_note` removes a stale pending stop for the same
    channel and tracks the newer note's stop writes; a retry cannot stop the
    newer preview (`preview_audition.rs:1019-1073`; `playback.rs:1382-1389`).
  - A `preview_note` failure leaves existing active/pending state intact; a
    missing controller clears engine-less preview state (`1372-1377`,
    `1454-1459`); DMC typed rejection remains non-mutating.
- **Test adequacy (PASS).** The five added tests use the mock controller's
  real `SubmitError::Full` injection and verify counts, channels, pending
  fields, submitted commands/order, `preview_error`, `needs_repaint`, and
  recovery. They prove no indefinite active preview is reported stopped by a
  failed submission in these paths; existing Stop/Panic/edit/device-fault/
  configure tests remain green.
- **Minor descriptive nuance (non-blocking):** progress §12.10 says controller
  release/config/teardown clears "after teardown ownership is removed";
  `release_controller`/`handle_device_fault` call `clear_preview_state`
  immediately before `ready.take()`/teardown scheduling in the same synchronous
  call, not textually after it. No GUI pass can observe cleared active state
  without that same call scheduling/retaining teardown, so the safety property
  holds; only the prose ordering is approximate.

### 7.3 Commands independently reproduced

Host commands ran on the current uncommitted tree from the repository root:
system `rustc 1.101.0` / `cargo 1.101.0` (pinned `rust-toolchain.toml`
1.100.1 still unavailable). Exact results:

| Command | Exit | Result |
|---|---:|---|
| `cargo fmt --all -- --check` | 0 | **PASS** (no diffs). |
| `cargo check --workspace --locked` | 0 | **PASS**. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 518 passed, 0 failed, 7 ignored** (prior 513 + 5 new preview tests). Ignored: 2 `nes-audio-output` hardware, 1 `nes-domain` golden regeneration, 3 `nes-engine` regeneration helpers, 1 GUI `playback_flow` real-device. |
| `cargo test -p chipcomposer-gui --release --locked` | 0 | **PASS — 126 passed, 0 failed, 1 ignored** (ignored real-device `playback_flow`). Per target: lib 2; `autosave_recovery` 12; `block3_editing` 14; `device_recovery` 14; `editor_flow` 10; `gui_kittest` 7; `keyboard_layout_ime` 3; `m4_completion` 9; `native_focus` 7; `new_project` 6; `piano_roll` 6; `playback_flow` 12 (+1 ignored); `preview_audition` 16; `responsiveness` 2; `tracker_model` 4; `workspace_layout` 2; main 0. |
| `cargo test -p chipcomposer-gui --test preview_audition --locked` | 0 | **PASS — 16 passed, 0 failed**. |
| `bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | 0 | **PASS** — focus/modal scenarios; logs regenerated at `/tmp/chipcomposer-a1-native/{focus,modal}.jsonl`. |
| `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` | 0 | **PASS** — real CPAL preview/stop plus PulseAudio capture; stats below. No focus-stealing flake occurred on this run. |
| `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS** — `48000 Hz, 2 channels, F32`; position `19090 -> 782727`; seek `500000` acknowledged/advanced to `801818`; replacement advanced to `19090`; `xruns Some(0)`, callback errors `Some(0)`, queue overflows `Some(0)`. |

Native basic log re-verification: seed `physical_piano_mode=true`,
`audition_physical_keys=true`, `tracker_entry="C-"`, `piano_drag=true`,
`held_physical_keys=0`; physical `Z` -> held `1`; KWin minimize hidden
`logic_focus` -> `window_focused=false`, held `0`, entry null, drag false,
status cleanup; restore gain guard true then cleared; stale release harmless;
fresh `Z` revision 2; duplicate press `repeat=true` revision stays 2; release
clears; `Ctrl+4` `Num4` `ctrl=true` -> `Arrange`; modal `Ctrl+4` left
`show_job_center=true`, mode `Compose`, zero `"mode":"Arrange"` lines in
`modal.jsonl`.

Native audio log re-verification: `audio_ready` `CPAL`, `48000 Hz / 2 ch /
F32`, transport `Stopped`, controller ready; `Z` press -> held `1`,
`preview_active_channel_count=1`, `preview_active_channels=["Pulse1"]`,
`preview_pending_stop_count=0`, note submit `1`, stop submit `0`,
`preview_error=null`; KWin minimize hidden `logic_focus` -> `window_focused=
false`, held `0`, entry null, drag false, `preview_active_channel_count=0`,
pending `0`, stop submit `1`, `preview_error=null`, xrun `0`, callback errors
`0`, status cleanup. PulseAudio monitor PCM (`a1_pcm_stats`):
`samples=146432 duration_ms=3050.7`, leading 300 ms RMS `0.0`/peak `0`/nonzero
`0`, middle RMS `6337.7`/peak `12114`/nonzero `40960`, trailing 500 ms RMS
`0.0`/peak `0`/nonzero `0`, `pcm_stats: PASS` — exact match to progress
§12.10. Probe logs now include `preview_pending_stop_count/channels` (0 in the
unsaturation native runs) and `pulse1_notes`.

### 7.4 Newly executed manual/native matrix verification

I inspected `/tmp/chipcomposer-a1-manual/*.jsonl` (not rerun by this review) and
independently rechecked the claimed environment blockers:

| Procedure | Recorded status | Independent verification |
|---|---|---|
| Alt+Tab focus transition (`alttab.jsonl`) | **PASS (WM shortcut action; not physical Alt+Tab hardware key)** | Log start `display=:1`, `session_type=x11`; seed `C-`/drag; physical `Z` held `1`; real focus-away `logic_focus window_focused=false` with `minimized=false`/`occluded=false`, clears held/entry/drag and status cleanup; second transition gain guard true then cleared. Log shows observed KWin focus transition; the D-Bus shortcut invocation itself is not logged, so PASS is scoped to the observed focus transition and correctly qualified as not physical Alt+Tab. |
| Show Desktop focus transition (`showdesktop_seed_held.jsonl`) | **PASS** | Seed + held `Z` then real focus loss (`logic_focus`, held/entry/drag cleared, status cleanup) and restore with gain transition guard then cleared. Consistent with claim. |
| Native Wayland focus/deactivation (`native_wayland_focus.jsonl`) | **PASS for focus/deactivation** | Log start `display=null`, `wayland_display=wayland-1`, `session_type=wayland`; seed `C-`/drag cleared on real focus loss and restored with guard/gain. Key input explicitly **NOT RUN**; not represented as verified native Wayland key injection. |
| Native Wayland key input | **NOT RUN** | Confirmed no `wtype`/`ydotool`/`xdotool`; `/dev/uinput` is `crw------- root root`; X11 `XSendEvent` cannot target native Wayland. Environment limitation accurately recorded. |
| Dvorak/AZERTY live layout change | **NOT RUN** (deterministic mapping tests PASS) | Independently ran `setxkbmap -display :1 -layout us -variant dvorak` and `-layout us`: both exit 5 `Error loading new keyboard description`; `qdbus6 --literal org.kde.keyboard /Layouts getLayoutsList` reports only `English (US)`. Did not alter KWin/user layout configuration. |
| Real IME daemon | **NOT RUN** | Confirmed `fcitx5`/`ibus-daemon`/`fcitx`/`ibus` not installed and no IME daemon process; deterministic `keyboard_layout_ime` 3/3 PASS (Preedit/Commit ignored by custom cell, Text works). |
| Real hardware key repeat | **NOT RUN** (synthetic repeat path PASS) | Confirmed `/dev/uinput` root-only and no `xdotool`/`ydotool`/`wtype`; native probe synthetic duplicate press logged `repeat=true` with revision unchanged. Not represented as real hardware repeat. |
| Real pointer dock tab/separator drag | **NOT RUN** (synthetic attempt no observable effect; deterministic drag cleanup PASS) | `dockdrag.jsonl` has no pointer input event and retains seeded `tracker_entry="C-"`/`piano_drag=true`; no observable dock drag. No working pointer injection path; deterministic widget-focus/dock-drag cancellation test (`native_focus` 7/7) passes. |

No unexecuted procedure is marked PASS in the progress table or
`NATIVE_A1_VERIFICATION.md`; XWayland/XSendEvent evidence is qualified as such
and not represented as native Wayland or real hardware. The manual logs only
demonstrate focus/held-state cleanup without an audio controller
(`preview_error="no active audio controller"`); audible preview/stuck-note
silence evidence remains the separate real-CPAL native run in §3.2/§7.3.

### 7.5 Findings

**Must-fix implementation findings: none.** No defect was found in the
saturation correction, the bounded retry/clearing paths, the existing A1
keyboard/focus/preview implementation, or the native evidence claims.

**Non-blocking findings / required follow-ups:**

1. **`crates/chipcomposer-gui/NATIVE_A1_VERIFICATION.md` is stale relative to
   the correction and manual evidence.** Lines 29–37 still state that
   `stop_all_previews()` clears state before submission so failures cannot
   leave active state (now false: failed stops remain pending/unconfirmed), and
   do not list the new pending-stop helpers/snapshot fields. Its “Manual cases
   not automated here” section (197–223) and observed-results PCM values
   (190–195: 124416 samples/7102.6 RMS) were not refreshed for the newly
   attempted manual outcomes and the current 146432-sample/6337.7-RMS run.
   Progress §12.10 carries the corrected behavior/results, so this is
   documentation drift, not an implementation defect; it should be refreshed
   before milestone acceptance so the procedure/evidence doc does not
   contradict the code.
2. **Manual evidence granularity:** the manual JSONL logs show the focus
   transitions and cleanup, not the KWin D-Bus shortcut invocation or pointer
   injection command itself; `dockdrag.jsonl` contains no pointer event. The
   progress table’s qualifiers (`WM shortcut action; not physical Alt+Tab`,
   `NOT RUN` for dock drag) keep this honest; no overclaim found.
3. **Progress prose ordering nuance:** §12.10’s “clears state only after
   teardown ownership is removed” is approximate for
   `release_controller`/`handle_device_fault` (clear and ownership
   take/teardown happen in one synchronous call); behavior is fail-safe as
   verified.
4. **Remaining unexecuted `docs/12` §8 cases** (live Dvorak/AZERTY, real IME,
   real pointer dock drag, native Wayland key input, real hardware repeat) are
   documented environment limitations with deterministic coverage and are not
   owner-waived. They are the reason the strict A1 verdict is not PASS.
5. **Unchanged prior limitations/gates:** opt-in chromatic-only preview, DMC
   typed unsupported, ready-controller requirement, triangle held-DAC caveat;
   pinned Rust 1.100.1 unavailable (system 1.101.0 used); `docs/16` proposed
   preview-shape reconciliation; external Phase 0/ADR/license/driver/export/
   physical-hardware gates remain open/unchanged.

### 7.6 Final A1 verdict and status

- **Saturation correction: PASS.** It satisfies “do not report preview stopped
  until delivery guaranteed or engine release,” retains bounded retries and
  deterministic recovery under `SubmitError::Full`, preserves
  Stop/PanicSilence/project-edit/device-teardown safety, and is proven by 16
  deterministic GUI tests plus unchanged engine/controller tests. Finding F1 is
  resolved; no regression detected (518 workspace / 0 failed / 7 ignored; 126
  release GUI / 0 failed / 1 ignored; native basic/audio scripts and ignored
  real-device `playback_flow` PASS).
- **Native/manual evidence: PASS for executed cases; NOT RUN for the five
  environment-blocked cases above**, accurately labelled; PASS is not claimed
  for unexecuted procedures.
- **Strict A1 verdict remains PARTIAL.** The original roadmap wording’s
  keyboard-only tracker workflow and native focus/stuck-note tests are now
  strongly evidenced (native KWin minimize, Alt+Tab WM-shortcut focus loss,
  Show Desktop focus loss, native Wayland focus/deactivation, synthetic repeat
  filtering, real CPAL preview, and real PulseAudio capture proving audible
  output while held and exact-zero PCM after focus loss while the key remains
  held), and deterministic tests cover the remaining layout/IME/drag logic.
  However, against the supporting `docs/12` §8 matrix, live Dvorak/AZERTY
  sessions, real IME, real pointer dock drag, native Wayland key input, and
  real hardware repeat are unexecuted environment limitations rather than
  verified results or owner waivers; A1 therefore cannot be marked PASS
  without weakening acceptance. It is not NOT MET because the implemented and
  testable A1 scope passes with no must-fix defect.
- **Milestone status unchanged: Mandatory Milestone 4 remains IN PROGRESS /
  NOT ACCEPTED.** Owner acceptance of A1 (including whether documented
  environment limitations plus deterministic coverage suffice) is a separate
  decision not implied by this review. Original A2/A3, T5/T6, M1–M3 statuses,
  Phase 0, ADR-004/006, dependency/license gates, FamiStudio provenance/license,
  production driver/ABI, strict target-driver parity, physical NES/analog
  validation, and production export gates remain separate, open, or unchanged.
