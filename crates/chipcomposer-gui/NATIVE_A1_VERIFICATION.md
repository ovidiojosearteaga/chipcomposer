# Native A1 focus/keyboard/preview probe procedure and evidence

This file documents the **test-only** native eframe/egui verification harness
for the A1 focus-loss, physical-key, and direct-APU preview/stuck-note scope.
It lives inside the GUI crate because the GUI owns presentation focus/input
state, application audition routing, and probe orchestration; it does not change
headless domain, engine, audio-output, or export contracts.

**Current A1 status: PARTIAL — core implemented/testable A1 scope passes with
no must-fix implementation defect, but five supporting `docs/12` §8
native/manual cases remain unexecuted environment limitations (not completed
tests and not owner waivers). Mandatory Milestone 4 remains IN PROGRESS / NOT
ACCEPTED.** Authoritative evidence is in
`docs/implementation/milestone-4-progress.md` §12.9–§12.11 and
`docs/implementation/milestone-4-a1-independent-qa.md` §7.

## Production GUI behavior covered

- `render_app` observes `egui::InputState::focused`, `ViewportInfo::focused`
  and `Event::WindowFocused` events through `AppState::observe_window_focus`.
  It detects ordinary and same-frame transient loss/gain, clears held physical
  keys, partial tracker entry, piano-roll drag and active previews, and
  quarantines keyboard/text/IME input on transition frames.
- `BetaApp::logic` in `src/main.rs` observes unfocused hidden/minimized passes
  so cleanup still happens while eframe skips `ui`; it also polls pending
  preview-stop delivery and requests repaint while stops remain pending.
- Global shortcuts and tracker key handling are blocked while unfocused/in a
  focus-transition frame; existing modal blocking remains in place.
- Egui widget-focus loss (another dock panel/tab or text field) clears tracker
  entry/held keys/preview state and piano drag. A non-piano-roll drag (dock
  tab/separator) cancels stale piano drag.
- `PlaybackManager` owns the minimal preview orchestration through the existing
  `PlaybackController`:
  - `preview_note(editor, channel, instrument, note)` computes
    `nes_engine::preview_note_command` and submits
    `PlaybackCommand::PreviewNote`; on accepted submission it tracks one active
    stop command per channel and increments the successful note-submit counter.
    A successful newer preview note on the same channel supersedes an older
    pending stop for that channel and uses the newer note-off writes.
  - `preview_stop(channel)` submits `PlaybackCommand::PreviewStop` with the
    stored note-off writes. The channel is removed only when the bounded
    controller ring accepts the stop. On `SubmitError::Full` (or any submit
    failure), the channel remains tracked in the bounded per-channel
    `preview_pending_stops` pending map; repeated calls retry it and are
    idempotent when no active/pending stop remains.
  - `stop_all_previews()` attempts stops in deterministic channel order. Only
    accepted stops are removed; failed stops remain pending/unconfirmed so the
    GUI never reports them released before delivery is accepted or engine
    release is established.
  - `preview_active_channel_count()` / `preview_active_channels()` include both
    active and pending-stop/unconfirmed channels until the stop is accepted or
    the engine/controller is released. **Do not report a preview as stopped
    until stop delivery is guaranteed or the engine has independently released
    it.**
  - Pending stops are retried by `poll()` (and by hidden/minimized
    `BetaApp::logic`); `needs_repaint()` remains true while stops are pending so
    the UI keeps polling until bounded delivery succeeds.
  - Read-only helpers: `preview_active_channel_count`,
    `preview_active_channels`, `preview_pending_stop_count`,
    `preview_pending_stop_channels`, `has_pending_preview_stops`,
    `preview_error`, `preview_note_submit_count`, `preview_stop_submit_count`.
  - Delivered `Stop`/`PanicSilence` clear preview state because the engine
    context releases any active preview internally. Stop failure, configure,
    device fault, ready-handle install, controller release/teardown, and drop
    clear preview state in the same synchronous fail-safe path that removes the
    controller and schedules worker-thread teardown (stream failure/teardown
    independently guarantees release). Project edit/replacement under
    saturation retains pending stops and retries them. DMC preview returns the
    typed `PlaybackError::Preview(PreviewError::DmcPreviewUnsupported)` rather
    than a fallback.
- Tracker physical-key audition is explicit opt-in
  (`TrackerState::audition_physical_keys`, default `false`, accessible checkbox
  “Audition physical keys”). With physical piano mode + note field + audition
  enabled, physical key presses queue bounded `PhysicalAuditionEvent::NoteOn`
  using the selected channel/note and the last explicit canonical pattern
  instrument at or before the selected row. Releases stop only the relevant
  active key/channel; focus/widget loss and disabling audition stop active
  previews. Existing physical key note entry, navigation, range/clipboard, and
  effect-column behavior are preserved; preview never mutates the project.
  Audition requires an already-ready `PlaybackController` (no automatic
  device-open path was added for A1).

Deterministic regression coverage (not a substitute for unexecuted live native
manual cases below):

- `tests/native_focus.rs` (7) — focus events, transient loss/gain, hidden logic
  path, focus-return guard, stale repeats, widget/dock focus cleanup.
- `tests/keyboard_layout_ime.rs` (3) — US/Dvorak/AZERTY physical piano mapping,
  logical shortcuts, and IME/Text event behavior.
- `tests/preview_audition.rs` (16) — physical-key preview note-on/stop writes,
  opt-in checkbox/no-preview default, channel-scoped stopping, focus/widget
  cleanup, stale releases, project edit/stop/panic/device-fault/configure
  cleanup, DMC typed error, modal shortcut blocking, and five saturation tests:
  single/multi-channel pending-stop recovery via `poll`, focus-loss saturation
  without false release, Stop/Panic/project-edit safety, and newer-preview
  supersession of pending stops.
- Existing `m4_completion`, `gui_kittest`, `editor_flow`, `block3_editing`,
  `piano_roll`, and `nes-engine`/`nes-audio-output` preview tests remain
  passing.

## Probe binary and JSONL log

Example binary: `examples/native_a1_probe.rs` (test-only; not the production
binary).

Environment variables:

| Variable | Meaning |
|---|---|
| `CHIPCOMPOSER_A1_PROBE_LOG` | JSONL output path, `-`/unset = stdout. |
| `CHIPCOMPOSER_A1_PROBE_SEED` | Comma tokens: `transient` (physical piano + audition enabled + partial entry `C-` + synthetic piano drag), `physical` (physical piano + audition), `modal:job_center`, `modal:command_palette`, `modal:settings`, `modal:monitor`. Seed applies after the first active focused frame so startup focus-stealing prevention cannot erase it. |
| `CHIPCOMPOSER_A1_PROBE_DURATION_MS` | Optional auto-close request after this many ms. |
| `CHIPCOMPOSER_A1_PROBE_HEARTBEAT_MS` | Periodic frame snapshot interval (default 500, `0` disables). |
| `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE` | Optional real CPAL scenario. If set to empty/`default`, open the system default output; otherwise use the explicit CPAL device name (e.g. `PulseAudio Sound Server`). The probe uses the existing `PlaybackManager` configure/compile/play/stop path and stops transport so preview audio is isolated. Unset = no real audio device is opened. |

JSONL events:

- `start`: env, PID, probe config (including audio), initial state snapshot.
- `seed_applied`: test-only seed snapshot.
- `logic_focus`: hidden/minimized `App::logic` focus change with full `state`.
- `input`: one raw egui input event (`detail.kind` = `key`, `text`, `ime`, or
  `window_focused`) with `pre_state` and post-render `state`.
- `frame`: rendered frame snapshot on state/native-input change or heartbeat
  (`input_focused`, `viewport_focused`, `minimized`, `occluded`,
  `audio_ready`, `state`).
- `audio_start`, `audio_ready`, `audio_error`: real CPAL setup lifecycle.
- `auto_close` / `exit`.

State snapshot fields include normal focus/tracker fields plus:
`audition_physical_keys`, `pulse1_notes`, `preview_active_channel_count`,
`preview_active_channels`, `preview_pending_stop_count`,
`preview_pending_stop_channels`, `preview_note_submit_count`,
`preview_stop_submit_count`, `preview_error`, `playback_has_controller`,
`playback_device_status`, `playback_controller_label` (`CPAL`/`Mock` when
ready), `playback_transport`, `playback_negotiated_format`,
`playback_last_error`, `playback_is_opening`, `playback_xrun_count`,
`playback_callback_error_count`, and `playback_callback_latency_ns`.

## Automated run (KDE Wayland / XWayland `DISPLAY=:1`)

Prerequisites present in the reference session: `bash`, `cargo`, `rustc`, `cc`,
X11 headers/libX11, `qdbus6` for KWin, `DISPLAY=:1`. Optional audio capture uses
already-installed `parec`/`pactl`. No packages are installed.

Basic focus/modal run:

```bash
bash crates/chipcomposer-gui/scripts/native_a1_probe.sh
```

Real CPAL preview/audio capture run on this host:

```bash
CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" \
  bash crates/chipcomposer-gui/scripts/native_a1_probe.sh
```

The script forces the eframe/winit X11 backend (`env -u WAYLAND_DISPLAY -u
WAYLAND_SOCKET DISPLAY=:1`), builds the example, helper `scripts/a1_xtest.c` and
PCM stats helper `scripts/a1_pcm_stats.rs`, and checks JSONL logs:

1. **Focus/deactivation/minimization scenario** (`SEED=transient`, no real
   audio device): confirms seeded partial entry/piano drag/physical piano +
   audition; synthesizes X11 key press and confirms held state; minimizes via
   KWin/XIconifyWindow and confirms hidden `logic_focus` clears held keys,
   entry, drag, and reports `Window focus lost...`; restores and confirms
   `focus_transition_guard=true`; confirms stale release harmless, fresh press
   accepted, duplicate press marked `repeat=true` ignored without revision
   change, release clears held state, and `Ctrl+4` changes mode to `Arrange`.
2. **Modal shortcut blocking scenario** (`SEED=modal:job_center`): confirms
   `Ctrl+4` is observed with `ctrl=true` but mode stays `Compose`.
3. **Real CPAL audio preview scenario** (only when
   `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE` is set): waits for real CPAL
   `audio_ready` (label `CPAL`, negotiated format, transport stopped), starts
   PulseAudio monitor capture on the default sink `.monitor` (`parec` raw s16le
   48 kHz mono) when available, ensures/retries probe focus, presses physical
   `Z` and confirms `preview_active_channel_count=1`,
   `preview_active_channels=["Pulse1"]`, `preview_pending_stop_count=0`,
   `preview_note_submit_count=1`, holds 0.8 s, minimizes the real window and
   confirms `window_focused=false`, `held_physical_keys=0`,
   `preview_active_channel_count=0`, `preview_pending_stop_count=0`,
   `preview_stop_submit_count=1`, status
   `Window focus lost: pending keyboard/drag/preview input cleared.` Then
   `a1_pcm_stats` verifies leading silence, strong non-zero middle preview PCM,
   and zero/near-zero trailing PCM after focus loss. Script cleanup also stops
   any background `parec`.

Logs/audio default to `/tmp/chipcomposer-a1-native/`: `focus.jsonl`,
`modal.jsonl`, `audio.jsonl`, `audio_preview.raw`, `pcm_stats.txt`.

### Environment note: XTest on this KWin/XWayland session

`XTestFakeKeyEvent` / `XTestFakeMotionEvent` return success, but on this
KWin/Wayland/XWayland session they do not update `XQueryKeymap`, move the X
pointer, or reach the client. `scripts/a1_xtest.c` therefore uses `XSendEvent`
to the focused X11 window for key/pointer injection (and has a `keycode`
command for manual physical-key layout attempts); this drives winit/egui's real
X11 event loop, focus/modifier translation, and native focus cleanup via KWin
minimize/restore/Show Desktop/shortcut transitions. XWayland/XSendEvent
evidence is **not** native Wayland or real hardware-input coverage.

## Observed native results (2026-12-29, `DISPLAY=:1` verification host)

`bash crates/chipcomposer-gui/scripts/native_a1_probe.sh` and
`CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE="PulseAudio Sound Server" bash
crates/chipcomposer-gui/scripts/native_a1_probe.sh` both printed `PASS`; the
final saturation snapshot passed `518 workspace tests / 0 failed / 7 ignored`
and `126 release GUI tests / 0 failed / 1 ignored` (authoritative counts in
progress §12.10–§12.11 and QA §7).

- Seed/focus: window focused with `physical_piano_mode=true`,
  `audition_physical_keys=true`, `tracker_entry="C-"`, `piano_drag=true`.
- Native minimize/focus loss: hidden `logic_focus` logged
  `window_focused=false`, `held_physical_keys=0`, `tracker_entry=null`,
  `piano_drag=false`, status `Window focus lost: pending keyboard/drag/preview
  input cleared.`; restore logged focus-gain guard next frame, then cleared.
- Native key sequence after return: stale release harmless; fresh `Z` press
  `held_physical_keys=1`, revision 2; duplicate `Z` press `repeat=true` ignored
  with revision still 2 (synthetic duplicate press, not real hardware repeat);
  release `held_physical_keys=0`; `Ctrl+4` event `key=Num4`, `ctrl=true`,
  `command=true` changed mode to `Arrange`.
- Modal run: `Ctrl+4` observed with `show_job_center=true`; mode stayed
  `Compose`; no `Arrange` line in modal log.
- Real CPAL audio run:
  - `audio_ready`: `playback_has_controller=true`,
    `playback_device_status="Ready"`, `playback_controller_label="CPAL"`,
    negotiated **`48000 Hz / 2 channels / F32`**, `playback_transport="Stopped"`.
  - Physical `Z` input: `held_physical_keys=1`,
    `preview_active_channel_count=1`, `preview_active_channels=["Pulse1"]`,
    `preview_pending_stop_count=0`, `preview_note_submit_count=1`,
    `preview_stop_submit_count=0`, `preview_error=null`.
  - Native minimize focus loss: `window_focused=false`,
    `held_physical_keys=0`, `tracker_entry=null`, `piano_drag=false`,
    `preview_active_channel_count=0`, `preview_active_channels=[]`,
    `preview_pending_stop_count=0`, `preview_note_submit_count=1`,
    `preview_stop_submit_count=1`, `preview_error=null`, CPAL `xrun_count=0`,
    `callback_error_count=0`, status cleanup message above.
  - PulseAudio monitor capture (`parec` default sink `.monitor`, raw s16le
    48 kHz mono): `audio_preview.raw` **146432 samples (3050.7 ms)**; leading
    300 ms **RMS 0.0 / peak 0 / nonzero 0**; middle **RMS 6337.7 / peak 12114 /
    nonzero 40960**; trailing 500 ms after native focus loss while the key
    remained held **RMS 0.0 / peak 0 / nonzero 0**; **`pcm_stats: PASS`**
    recorded in `pcm_stats.txt` and reproduced by independent QA (§7.3).
  - Explicit PulseAudio `playback_flow` real-device regression test also
    passed (`48000 Hz/2 ch/F32`, seek/replacement, 0 xruns/errors/overflows).

## Executed native/manual verification matrix (2026-12-29)

Host: KDE Plasma Wayland session with KWin/XWayland (`DISPLAY=:1`,
`WAYLAND_DISPLAY=wayland-1`), system Rust/Cargo 1.101.0; test-only probe at
`target/debug/examples/native_a1_probe`. Logs from ad-hoc manual scenarios are
under `/tmp/chipcomposer-a1-manual/`.

| Scenario | Environment / procedure | Observed result | Status / evidence |
|---|---|---|---|
| Alt+Tab focus transition | KWin `Walk Through Windows` shortcut invoked via `qdbus6 org.kde.kglobalaccel /component/kwin invokeShortcut "Walk Through Windows"` twice on X11 probe (`transient` seed; held physical `Z` via `XSendEvent`) | Before: `window_focused=true`, `held_physical_keys=1`, `tracker_entry="C-"`, `piano_drag=true`. First shortcut: real KWin switched away; `logic_focus window_focused=false`, held/entry/drag cleared, cleanup status. Second shortcut restored focus with gain guard then cleared. | **PASS** — KWin WM shortcut action, **not physical Alt+Tab hardware key**; `/tmp/chipcomposer-a1-manual/alttab.jsonl` |
| Show Desktop focus transition | KWin `Show Desktop` invoked via `qdbus6 org.kde.kglobalaccel /component/kwin invokeShortcut "Show Desktop"` on X11 probe (`transient` seed + held `Z`, entry `C-`, piano drag) | Loss: `logic_focus window_focused=false`, `held_physical_keys=0`, `tracker_entry=null`, `piano_drag=false`, status cleanup. Restore: focused with gain guard then cleared. | **PASS** — `/tmp/chipcomposer-a1-manual/showdesktop_seed_held.jsonl` |
| Native Wayland focus/deactivation | Probe launched with `env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland`; KWin `showDesktop true`/`false` | Seed cleared on native Wayland focus loss (`window_focused=false`, entry/drag null/false, cleanup status); restore focused with transition guard/gain. | **PASS** for focus/deactivation — `/tmp/chipcomposer-a1-manual/native_wayland_focus.jsonl` |
| Native Wayland key input | No Wayland key injection path available (no `wtype`/`ydotool`, `/dev/uinput` root-only, X11 `XSendEvent` cannot target native Wayland surface) | Not executed; focus/deactivation evidence above; manual procedure remains. | **NOT RUN** (environment limitation) |
| Live Dvorak/AZERTY layouts | Attempted `setxkbmap -display :1 -layout us -variant dvorak`, `setxkbmap -display :1 -layout fr`; `xkbcomp`; queried `qdbus6 --literal org.kde.keyboard /Layouts getLayoutsList` | `setxkbmap` failed `Error loading new keyboard description`; `xkbcomp` rejected `XkbSetMap ... BadAccess`; KDE layouts list only `English (US)`; layout remained US. Deterministic `keyboard_layout_ime` 3/3 passes mapping/shortcut logic. | **NOT RUN** (native layout switch unavailable without altering KWin/user desktop configuration); deterministic mapping PASS |
| Real IME daemon | Checked `fcitx5`, `ibus-daemon`, `fcitx`, `ibus`; no binaries/daemon running | Real IME input not executed; deterministic IME Preedit/Commit event behavior is covered by `keyboard_layout_ime` 3/3. | **NOT RUN** (no IME daemon available); deterministic IME events PASS |
| Real hardware key repeat | Checked XTest (inert in this session), `/dev/uinput` (`crw------- root root`, uid 1000 cannot write), `xdotool`/`ydotool`/`wtype` absent | Hardware repeat not executed. Synthetic duplicate press through winit/egui logs `repeat=true` and is ignored, but is not represented as hardware repeat. | **NOT RUN** (environment limitation); synthetic repeat path PASS |
| Real pointer dock tab/separator drag | Attempted `a1_xtest drag` at dock separator coordinates on X11 probe; no working physical pointer injection (`XTestFakeMotionEvent` inert, `/dev/uinput` not writable) | Probe log retained seeded `tracker_entry="C-"`, `piano_drag=true`; synthetic pointer drag produced no observable dock drag/focus change. Deterministic widget-focus/dock-drag cancellation test (`native_focus` 7/7) passes. | **NOT RUN** (no working real pointer injection); synthetic attempt no observable effect; deterministic drag cleanup PASS |

No unexecuted procedure is marked PASS; XWayland/XSendEvent coverage is not
represented as native Wayland or real hardware-input coverage.

## Remaining manual coverage and limitations

1. **Real Dvorak/AZERTY keymap session (NOT RUN above):** live KWin/XWayland
   layouts could not be switched (`setxkbmap` failed; KDE layout list only
   English (US)); changing user desktop layout configuration was not performed.
   Reproducible manual procedure when layouts can be configured: enable US,
   Dvorak, and French (AZERTY) layouts in the desktop keyboard settings; launch
   the probe/production app on each layout, enable physical piano + audition,
   press physical `Z`/`X`/`Q` and verify same notes, then press `Ctrl+C`/`Ctrl+Z`
   logical shortcuts; restore user layout. Deterministic coverage:
   `tests/keyboard_layout_ime.rs`.
2. **Real IME input (NOT RUN above):** no fcitx5/ibus daemon is installed or
   running here. With an IME active manually: verify text fields accept
   composition/preedit/commit; verify physical piano/audition is unaffected by
   non-Latin logical keys/IME text. The custom tracker cell currently consumes
   `Event::Text` and ignores `Event::Ime` preedit/commit (pinned by test);
   confirm expected limitation before extending tracker IME.
3. **Native Wayland key input (NOT RUN above):** focus/deactivation is verified
   on native Wayland via KWin Show Desktop; no Wayland key injection tool is
   available. Manual: launch probe with `WAYLAND_DISPLAY=wayland-1`/no `DISPLAY`,
   hold physical keys with audition, use native focus transitions, and verify
   cleanup/logs.
4. **Real hardware repeat and real pointer dock drag (NOT RUN above):**
   environment lacks working XTest/uinput/wayland input injection. Manual with a
   physical keyboard/pointer: hold a key to exercise hardware repeat and drag a
   dock tab/separator while a preview note/entry is active; verify repeat is
   ignored and focus/drag cleanup stops previews. Deterministic coverage:
   `native_focus` 7/7 and `preview_audition` 16/16.
5. **Other audio devices:** pass `CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE` an
   explicit name (e.g. JACK) and configure PulseAudio monitor or an external
   loopback rig if the default sink monitor is not appropriate; otherwise use a
   manual listen test. Host-specific audio evidence is not a universal
   hardware/device-matrix claim.
6. **Preview product limits (unchanged):** audition is opt-in and chromatic
   pulse/triangle only (matching physical piano mode); DMC preview returns typed
   `PreviewError::DmcPreviewUnsupported`; preview requires an already-ready
   `PlaybackController`; triangle stop uses canonical `$4008=0x00` encoding and
   exact silence is gated only when no preview channel remains active, so
   concurrent triangle preview can retain held-DAC state. Preview is audition
   only, not export/target-driver parity.

**Status statement:** A1 remains **PARTIAL** because the five supporting
`docs/12` §8 live native/manual cases above (live Dvorak/AZERTY, real IME,
native Wayland key input, real hardware repeat, real pointer dock drag) are
unexecuted environment limitations rather than completed tests or owner
waivers. No must-fix implementation defect remains in the verified A1 scope;
deterministic tests cover the corresponding logic, while executed native
evidence covers KWin minimize/restore, Alt+Tab WM-shortcut focus loss, Show
Desktop, native Wayland focus/deactivation, and real CPAL/PulseAudio preview
note release. **Mandatory Milestone 4 remains IN PROGRESS / NOT ACCEPTED; M4
acceptance and any decision to accept documented environment limitations are
separate owner decisions.**
