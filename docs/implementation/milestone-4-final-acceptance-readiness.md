# Mandatory Milestone 4 — Final Acceptance Readiness Assessment

**Date:** 2026-12-29  
**Nature:** Acceptance-readiness assessment and evidence reconciliation only. No
implementation, test, fixture, acceptance-verdict, or prior-QA record was
modified. **Mandatory Milestone 4 remains IN PROGRESS / NOT ACCEPTED.** This
report does not accept, close, or waive M4 or any external gate.

**Evidence snapshot:** working tree on HEAD `0dd7280` (uncommitted A1/A2/T5/T6
work). Source/tests are unchanged since the T6 QA re-review independently
reproduced: workspace **564 passed / 0 failed / 8 ignored**; GUI release **149
passed / 0 failed / 2 ignored**; focused T6/related suites **61 passed**. Host
is KDE Plasma 6 Wayland/XWayland, Arch Linux, system Rust/Cargo **1.101.0**
(repository pin `1.100.1` unavailable). No packages were installed and no
desktop settings were changed by this assessment.

**Superseding note:** `milestone-4-acceptance-preparation.md` predates the A1,
A2, T5, and T6 closure records and their independent QA reports; it records an
older 481-test snapshot and older T5/T6 dispositions. The current authoritative
evidence is `milestone-4-progress.md` §12–§15 plus the A1/A2/T5/T6 QA reports.
Earlier verdicts are preserved here, not reopened.

## 1. Authoritative M4 contract

From `docs/13-development-roadmap.md` §6 (Phase 4), preserved verbatim:

**Tasks (T1–T6):**
1. eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center.
2. Domain session selection/undo wiring and project new/open/save/recovery.
3. Section/order arrangement and independent channel pattern management.
4. Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing.
5. Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation.
6. Accessible semantic cell/current-selection model and keyboard shortcut router.

**Deliverable:** “Functional Rust desktop tracker controlling both mock and real
engines through the same APIs.”

**Acceptance criteria (the only formal M4 acceptance bullets):**
- **A1:** Complete keyboard-only tracker workflow and native focus/stuck-note tests.
- **A2:** Standard/stress fixture UI responsiveness and virtualization targets pass.
- **A3:** Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication.

**Supporting requirements used without replacing the wording above:**
- `docs/04` §1 (reference desktops, standard/stress fixtures, optimized builds,
  warm/cold I/O, ≥10 runs), §5 (NFR-UI-001/002/003/004/005/006), §4 (audio
  NFR-AUD-006 10-minute workload).
- `docs/12` §7–§10: optimized-build timing, visibility virtualization,
  keyboard-only tracker workflow, physical-key release on focus loss/window
  deactivation/dock drag, no repeats/stuck notes, US/Dvorak/AZERTY and IME
  cases, `egui_kittest` names/roles/actions **plus NVDA/VoiceOver/Orca manual
  workflows**, native OS accessibility/device tests in scheduled/pre-release,
  and the production gate.
- `docs/09` (preview/monitor policy), `docs/16` (proposed Rust contracts; not
  frozen), `docs/17` ADR-004 (provisional egui/eframe/egui_dock; exit criteria
  include screen readers/layouts on reference OSes), ADR-007 (accepted snapshot
  ownership; unchanged).
- `docs/15` Q-04: release OS/reference hardware remains an open owner decision.

## 2. Criterion reconciliation matrix

Gap types use the requested categories: **ID** implementation defect; **TE**
test/evidence gap; **EV** environment-dependent verification; **EP** external
prerequisite; **OD** owner/architect decision; **NL** non-blocking documented
limitation.

| Criterion / original requirement | Current verdict | Implementation evidence | Independent QA evidence | Remaining gap | Gap type | Exact action required | Current Arch Linux host? |
|---|---|---|---|---|---|---|---|
| **A1** — Complete keyboard-only tracker workflow and native focus/stuck-note tests | **PARTIAL** (no must-fix implementation defect) | Keyboard workflow: `m4_completion` 9, `editor_flow` 10, `gui_kittest` 7, `piano_roll` 6, `preview_audition` 16; native probe (`native_a1_probe.sh` PASS) with KWin minimize/restore, Alt+Tab WM shortcut, Show Desktop, native Wayland focus/deactivation; real CPAL preview + PulseAudio capture proving audible output while held and exact zero after focus loss; deterministic `native_focus` 7, `keyboard_layout_ime` 3; `NATIVE_A1_VERIFICATION.md` | `milestone-4-a1-independent-qa.md` §§1–7: **PARTIAL**; core keyboard/native focus/stuck-note evidence PASS, no must-fix; five supporting `docs/12` §8 manual/native cases unexecuted | Five supporting manual/native matrix cases: live Dvorak/AZERTY, real IME daemon, native Wayland key input, real hardware repeat, real pointer dock drag | **EV** + **OD** (strict `docs/12` §8 scope) | Run the five manual cases on a host with the needed input/setup, or owner records an explicit scope decision accepting executed native focus/stuck-note evidence + deterministic logic coverage for M4, retaining native platform matrix as release/Phase 9 gate. Procedures §3. | **Partial** — executed native core cases already PASS here; remaining cases need owner installs/layout config/physical input/manual steps (not our automation). |
| **A2** — Standard/stress fixture UI responsiveness and virtualization targets pass | **PARTIAL** (no must-fix; F1 resolved) | Structural standard/stress fixtures (`m4_fixtures.rs`), virtualized tracker/arrangement/picker/Samples/piano roll, cached summaries, visible-row timeline; `responsiveness` 5 tests; release benchmark script; host results: standard p95 1.09–1.61 ms, stress p95 1.84–1.96 ms, 10-run aggregates, counts 100/1280, 100/20480, 2/65536, 20 notes, 8 assignment controls, 627 a11y nodes | `milestone-4-a2-independent-qa.md` §§1–13: **PARTIAL**, no must-fix; M1 doc fix resolved; independently reproduced commands/measurements and warm/cold, reference-rig, structural-DMC gaps | No approved reference desktops/≥10-run reference baseline (Phase 0/Q-04 open); only warm page-cache I/O; stress DMC structural/synthetic with no approved driver/layout; host toolchain 1.101.0 vs pin 1.100.1 | **EP** + **EV** + **OD** + **NL** | For strict A2: define reference desktops/baseline, run script/test ≥10 runs warm/cold on them, resolve pinned toolchain/CI, resolve driver/layout or explicitly scope-accept structural stress DMC. Or owner scope-accepts host/structural UI evidence for M4. Procedures §4. | **Partial** — warm host run yes; cold only with owner root/fresh-boot (still non-reference); Windows/macOS reference rigs no; hardware-valid DMC bank needs decision. |
| **A3** — Project/device failures and mock-export failure injection preserve session; Phase 8 real exporter recovery; no GUI hardware-rule duplication | **PASS** (current M4 scope) | `m4_completion` failure matrix + mock-export seam/stale guards; `autosave_recovery` 12; `device_recovery` 14; `playback_flow` 12 pass + 1 ignored; `validation.rs` uses domain rules; no GUI hardware tables | Completion QA final **PASS WITH FINDINGS** (F1/F2 resolved, no must-fix); prior Block 1/2/3 QA evidence; T6/T5 QA did not reopen A3 | Real exporter failure recovery is explicitly Phase 8; mock-export seam is no-artifact; some non-blocking observations (session-id stale test, sync matrix coverage) | **NL** (Phase 8 future scope) | None for M4; keep Phase 8 exporter recovery as future gate. | **Yes** (no action needed). |
| **T1** — eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PASS** (deterministic scope) | `app.rs` modes/top bar/menus/settings/status/job center/command palette/monitor; `workspace.rs`/layout persistence; `workspace_layout` 2; `m4_completion` 9; T6 modal/accessibility coverage | Completion QA final **PASS WITH FINDINGS** (F2 resolved); T6 QA deterministic AccessKit/modal tests pass; prior records unchanged | Native desktop polish/job center status-only/menu-item individual click coverage not claimed | **NL** | None required for M4; owner may accept as documented limits. | **Yes** (documentation/decision only). |
| **T2** — Domain session selection/undo wiring and project new/open/save/recovery | **PASS** (deterministic scope) | `editor.rs`, `new_project.rs`, `autosave.rs`, `project_io.rs`, `background.rs`, `app.rs`; domain serialization unchanged; `new_project` 6, `editor_flow` 10, `gui_kittest` 7, `autosave_recovery` 12 | Block 2 QA final **PASS WITH FINDINGS** (F1/F2 resolved); completion QA no must-fix | Recovery slot/state-directory policy and no time-based debounce documented prototype limits; sync `EditorState` APIs test/consumer surfaces | **NL** | None required for M4. | **Yes** (documentation/decision only). |
| **T3** — Section/order arrangement and independent channel pattern management | **PASS** (deterministic scope) | `arrangement.rs`, Arrangement panel, `clipboard.rs`, `piano_roll.rs`; `SetOrderPattern`/section/order/pattern domain commands; Project JSON v2 unchanged; `block3_editing` 14 | Block 3 QA final **PASS WITH FINDINGS** (F1/F2 resolved); completion/T5/T6 QA did not find regression | Exact order-row playhead highlight not implemented; in-memory app clipboard; effect UI columns 0–3 practical; documented limits | **NL** | None required for M4. | **Yes** (documentation/decision only). |
| **T4** — Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PASS** (deterministic scope) | `tracker.rs` virtualized `show_rows`, keyboard entry/navigation/range/clipboard/effect columns, held keys/focus loss; `clipboard.rs`; `gui_kittest`; Block 3/m4 completion tests; A1 tracking state guards; stress counts | Completion/Block 3 QA no must-fix; A1 QA verified keyboard/held-key/preview scope; T6 semantic tracker tests pass | Native OS/IME/focus and audible stuck-note limits are tracked under A1; no GUI-local note model | **NL** (native A1 tracked separately) | Resolve/track under A1; no T4 implementation change required. | **Yes** (no T4-specific action). |
| **T5** — Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PASS** (no must-fix findings) | `playback.rs` live monitor scope/transport; `nes-apu` channel taps; `nes-engine` monitor; `nes-audio-output` monitor/format/controller; validation shared Arc snapshot/cancel/stages; device selection/reopen; `t5_runtime_monitor` 5+1 ignored; `t5_validation` 5; real PulseAudio→JACK reopen PASS; workspace 564/release 149 current | `milestone-4-t5-independent-qa.md` §§1–9: **PASS**, no must-fix; non-blocking F1–F5; open contract/governance gate §7 | New public observation/validation APIs not reconciled in `docs/16`/`docs/09`/ADR/change-log; non-blocking F1–F5; physical unplug/route-change and native Windows/macOS not available | **OD** + **NL** | Owner/architect records disposition for provisional API additions (§6) or explicitly scope-accepts prototype extension; owner accepts F1–F5 as non-blocking (or optional hardening, not M4 blocker). Do not reopen T5 implementation. | **Yes** (docs/owner decision); physical unplug/native-OS evidence no. |
| **T6** — Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL** (deterministic implementation scope **PASS**) | `app.rs`/`tracker.rs`/`piano_roll.rs` stable semantic cell/note IDs, roles/labels/selected state/status summaries/context; shortcut router IME/focus/modal/bare-Space/Ctrl+Space/mode cleanup; `t6_accessibility_shortcuts` 7; modal unnamed-widget coverage; settings shortcut discoverability | `milestone-4-t6-independent-qa.md` §§1–8: **PARTIAL**; deterministic scope PASS; initial F1 must-fix + F2–F6 resolved; N1 doc count corrected; no remaining must-fix | Native manual Orca/NVDA/VoiceOver not run (host lacks screen-reader stack; `org.a11y.Status.IsEnabled=false`); `egui_dock 0.23.0` splitters have no accessible-name hook (documented, named layout reset/save alternative) | **EV** + **OD** + **NL** | Either run native Orca on this host after owner package/settings setup (§5) and record evidence, or owner/architect explicitly accepts deterministic AccessKit evidence for M4 while retaining manual screen-reader as Phase 9/ADR-004 gate; record splitter limitation/ADR-004 disposition. | **Yes for Orca after owner installs packages/enables a11y** (we did not install/change settings); splitter fork/replacement not in host scope. |

**Deliverable note:** “Functional Rust desktop tracker controlling both mock and
real engines through the same APIs” is implemented and evidenced through the
same `PlaybackController` API with mock and CPAL controllers (real PulseAudio/
JACK host runs, failure-preservation tests, no GUI-local engine/APU). This is
prototype-scope evidence only; production driver/export/cross-platform claims
remain gated.

## 3. A1 — native keyboard/focus verification

### Executed evidence already available
- Deterministic: keyboard-only workflow (`m4_completion`, `editor_flow`,
  `gui_kittest`, `piano_roll`, `preview_audition` 16, `native_focus` 7,
  `keyboard_layout_ime` 3).
- Native executed on this host (`NATIVE_A1_VERIFICATION.md`; logs under
  `/tmp/chipcomposer-a1-native/` and `/tmp/chipcomposer-a1-manual/`): real KWin
  minimize/restore, Alt+Tab WM-shortcut focus transition, Show Desktop, native
  Wayland focus/deactivation (KWin showDesktop), real CPAL preview with
  PulseAudio monitor capture (audible middle, exact zero trailing after focus
  loss while key held), synthetic repeat handling.

### Unexecuted supporting scenarios (`NATIVE_A1_VERIFICATION.md` remaining
manual coverage; `docs/12` §8 matrix)

| Scenario | Setup needed | Current host executable? | Equivalent deterministic evidence? | Original M4 requirement? | Exact owner procedure |
|---|---|---|---|---|---|
| Live Dvorak/AZERTY layouts | Add layouts in KDE Input Devices (KCM `kcm_keyboard` exists) or working X11 keymap; switch layouts; physical keys | **Owner only**: current session has only `English (US)`; `setxkbmap` failed and KWin/XWayland owns keymap; changing desktop layout config not done by us | `keyboard_layout_ime` 3 covers US/Dvorak/AZERTY physical-vs-logical mapping and logical shortcuts; does not cover OS layout session | A1 says native focus/stuck-note tests; `docs/12` §8 lists US/Dvorak/AZERTY/IME cases; ADR-004 exit lists non-US layouts | In KDE Input Devices add US, Dvorak, AZERTY; for each layout launch app/probe, enable physical piano + opt-in audition, press physical `Z`/`X`/`Q`, verify same notes, press `Ctrl+C`/`Ctrl+Z`; restore layout. |
| Real IME daemon input | Install/configure `fcitx5` (+ input engine) or `ibus`; set IM env (e.g. `GTK_IM_MODULE=fcitx`, `QT_IM_MODULE=fcitx`, `XMODIFIERS=@im=fcitx`), start daemon, run app | **Owner only**: `fcitx5`/`ibus-daemon` absent; repo has no IME daemon; host has `fcitx5` package available (extra) | `keyboard_layout_ime` covers IME Preedit/Commit events; tracker custom cell intentionally consumes `Event::Text` and ignores `Ime` (pinned by test; documented limitation) | `docs/12` §8 IME cases; A1 portability/native matrix; not explicit in one-line A1 wording | Install/start IME, launch app; verify text fields accept preedit/commit; verify tracker physical piano/audition unaffected by non-Latin logical keys; verify documented tracker IME limitation; restore settings. |
| Native Wayland key input | `wtype` (package `wtype` available in extra) or physical keyboard on native Wayland session | **Owner only**: `wtype`/`ydotool`/`xdotool` absent; no writable `/dev/uinput`; XSendEvent cannot target native Wayland surface | `native_focus` covers focus-deactivation; native Wayland focus/deactivation executed with KWin; key-injection path not covered | `docs/12` §8 native platform tests; A1 native focus/stuck-note scope | Launch probe with `env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland` (or production app); use `wtype` if virtual-keyboard works or physical keyboard; hold audition key, trigger focus transitions, verify cleanup/logs. |
| Real hardware key repeat | Physical keyboard with hardware auto-repeat (or a working evdev/uinput injection path) | **Owner/physical only**: XTest fake events inert; `/dev/uinput` is `crw------- root root`; no `xdotool`/`ydotool`/`wtype`; synthetic duplicate pass already exists | Synthetic duplicate press through winit/egui logs `repeat=true` and is ignored; deterministic `native_focus`/`m4_completion` cover repeat guard | `docs/12` §8 “no repeats”; A1 native focus/stuck-note tests | In production app or probe with physical piano + audition, hold a physical key, verify hardware repeat does not mutate revision/re-trigger; release stops preview. |
| Real pointer dock tab/separator drag | Physical pointer or working pointer injection (`ydotool` + uinput permissions; KDE Wayland pointer injection) | **Owner/physical only**: XTest pointer inert, `/dev/uinput` root-only; synthetic drag no observable effect | `native_focus` 7 covers widget-focus and dock-drag cancellation deterministically; `preview_audition` covers cleanup | `docs/12` §8 “dock drag”; native GUI test strategy | With active preview/partial entry, physically drag a dock tab/separator; verify focus/drag cleanup clears entry/preview and no stuck note; repeat with modal/global shortcut. |

**Assessment:** The literal A1 native focus/stuck-note core is evidenced by
executed native focus/deactivation plus real CPAL preview/PulseAudio
silence-after-focus-loss tests (no must-fix implementation defect). The five
unexecuted supporting cases are environment-dependent/manual verification, not
implementation defects; deterministic tests cover their logic. They can be
performed by the owner on this host only with package installation, desktop
layout configuration, or physical input; automatic execution is not available
without changing the machine. Strict `docs/12` §8 + ADR-004 completion still
requires them or an explicit owner scope decision.

## 4. A2 — reference performance qualification

### Existing host measurements (developer host, not approved reference)
- Host: Linux `7.3.11-rt2-arch1-2-rt` x86_64, AMD Ryzen 7 5700U (16 logical
  CPUs), 21 GiB RAM; system Rust/Cargo 1.101.0 (repo pin 1.100.1 unavailable;
  `rustup` absent).
- Reproduced release `responsiveness` (5 tests):
  - Standard: first load `569.628 µs`, warm `483.094 µs`, save `856.817 µs`,
    frame p95 `1.195828 ms`, tracker cells `100/1280`.
  - Stress: frame p95 `1.897806 ms`, tracker cells `100/20480`, order rows
    `2/65536`, note widgets `20`, assignment controls `8`, a11y nodes `627`,
    Samples nodes `168`, Instruments controls `32`.
  - Standard edit-frames p95 `2.095178 ms` (32 frames); next-frame
    keyboard/pointer visible updates verified.
  - 10-run aggregates: standard p95 min/median/p95/max
    `1.085618/1.135135/1.609779/1.609779 ms`; first open p95 `630.53 µs`; warm
    open p95 `546.231 µs`; save p95 `867.712 µs`; stress p95
    `1.835716/1.878739/1.956333/1.956333 ms`; counts identical across runs.
- Thresholds asserted in release: standard/stress frame p95 ≤16.7 ms; warm load
  ≤500 ms, save ≤250 ms (provisional); virtualization/a11y bounds.
- Reproducible warm procedure (already run on host; no source changes):
  ```bash
  bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh
  # equivalents:
  cargo test -p chipcomposer-gui --release --locked --test responsiveness -- \
    --nocapture --test-threads=1
  ```

### Approved reference-system requirements (missing external prerequisite)
`docs/04` §1 requires Phase 0 to define reference desktops for Windows, macOS,
and Linux (CPU/RAM/OS/audio API/device/build profile), warm/cold I/O distinction,
and ≥10 measured runs. Repository search/QA confirm no approved reference
desktop/baseline exists; Phase 0 has NOT EXITED; `docs/15` Q-04 (release OS and
reference hardware) remains open. Host measurements are developer-host evidence
only and cannot satisfy the reference-system gate.

### Gap separation
- **Warm-cache I/O:** measured on host; passes provisional thresholds.
- **Cold-cache I/O:** **not measured**. `load_first` vs `load_warm` both run with
  warm OS page cache (package written/read in same boot). True cold requires a
  controlled reference procedure. Practical owner procedure (root/owned rig;
  this changes OS cache, not app settings):
  ```bash
  sync
  echo 3 | sudo tee /proc/sys/vm/drop_caches   # or fresh boot for a true cold sample
  cargo test -p chipcomposer-gui --release --locked --test responsiveness -- \
    --nocapture --test-threads=1
  ```
  For ≥10 cold samples, repeat after each fresh boot/cache drop; the existing
  in-test 10-run loop is warm after the first iteration. A per-iteration cold
  harness would be a test-procedure change if strict per-run cold is required.
- **Stress fixture structural limits:** covers maximum orders/patterns/rows,
  4 GUI-supported effect columns (0–3 practical; domain allows arbitrary `u8`),
  1,024 sample records of max legal 4,081-byte `16L+1` lengths, 32 instruments
  (docs/04 standard count; domain max 1,024 not stress-tested), synthetic
  `"00"` hashes, no package assets, overlapping placements.
- **Hardware-valid DMC bank/layout:** `docs/10` states total DMC budget is
  driver/mapper-dependent, not a universal APU constant; no production
  driver/layout is approved. 1,024 × 4,081 bytes cannot fit disjointly in the
  16 KiB `$C000…$FFFF` CPU window. A hardware-valid “largest permitted DMC bank
  layout” fixture cannot be defined until owner/architect approves a
  driver/mapper layout (or explicitly scope-accepts the structural UI fixture).
- **10-minute rendered-audio workload:** audio/NFR-AUD-006 workload (Phase 9/
  M2 C4 audio lane), not a GUI responsiveness/virtualization operation; not
  executed by A2. If the owner reads the docs/04 standard fixture strictly, it
  requires a separate 10-minute reference-system playback run.
- **Pinned toolchain:** repo pins 1.100.1; `.github/workflows/ci.yml` uses
  1.100.1, but current uncommitted work has no recorded pinned run. CI would
  require commit/push (not performed); local pinned install requires installing
  Rust 1.100.1 (`rustup` absent). Owner action: run CI on committed snapshot or
  install pinned toolchain and rerun, or record waiver.
- **Reference-rig exact procedure:** on each owner-approved reference desktop
  (Windows/macOS/Linux, pinned Rust 1.100.1):
  ```bash
  rustup toolchain install 1.100.1 --profile minimal --component clippy,rustfmt
  cargo +1.100.1 test -p chipcomposer-gui --release --locked --test responsiveness -- \
    --nocapture --test-threads=1
  ```
  On Unix use the `m4_responsiveness_benchmark.sh` wrapper to capture
  environment; on Windows run the cargo command and record CPU/RAM/OS/audio
  device/build profile separately. Repeat warm and controlled-cold protocols on
  each rig and retain logs.

**Conclusion:** Approved reference desktop definition, driver/layout decision
for a hardware-valid DMC bank, and cold-I/O protocol are necessary for strict
A2 evidence. None is an implementation defect; all are external/owner
prerequisites or owner scope decisions. Warm host measurements and structural
virtualization evidence pass comfortably.

## 5. T6 — native accessibility verification

### Current evidence
- Deterministic AccessKit/kittest: `t6_accessibility_shortcuts` **7 passed**;
  semantic cell/note IDs, roles/labels/selected/status, focus-vs-selection,
  virtualization stale-node removal, edit/undo/cut/redo/project-replacement
  consistency, cross-panel Arrangement sync, modal unnamed-widget audit (with
  dirty recovery confirmation in `autosave_recovery`), no unnamed own widgets,
  splitter limitation + named layout alternative; shortcut router modifiers,
  key-release, bare-Space/focused-widget precedence (`Ctrl+Space` global), IME
  blocking/stale focus-return quarantine, modal blocking/resumption, mode
  transition cleanup; existing `gui_kittest` 7, `piano_roll` 6,
  `keyboard_layout_ime` 3, `native_focus` 7 pass.
- Native manual screen-reader: **NOT RUN** and not claimed PASS.

### Can Orca be enabled on the current Linux installation?
**Yes, after owner package installation and enabling accessibility; nothing in
the application needs changing.** Verified read-only on 2026-12-29:
- Desktop: KDE Plasma 6 (`XDG_CURRENT_DESKTOP=KDE`, `XDG_SESSION_TYPE=wayland`,
  `WAYLAND_DISPLAY=wayland-1`, `DISPLAY=:1`), PulseAudio running.
- AT-SPI: `at-spi2-core 2.62.2-1` installed; `at-spi-bus-launcher` and
  `at-spi2-registryd` running; `org.a11y.Bus` present (`GetAddress` returns
  `unix:path=/run/user/1000/at-spi/bus_1`); `org.a11y.Status.IsEnabled` is a
  `readwrite` boolean property, currently `false`.
- KDE accessibility: `kaccess` binary, `plasma-kaccess.service`, and KCM
  `kcm_access` present (`kcmshell6 kcm_access`).
- Arch `extra` packages available (not installed): `orca 51.2-1`,
  `speech-dispatcher 0.12.1-3`, `espeak-ng 1.52.0-1`, `python-atspi 2.58.2-1`,
  `accerciser 3.50.0-1`.
- Native bridge compiled: workspace `eframe = 0.38.1` with `accesskit` feature;
  `accesskit`/`accesskit_unix` in `Cargo.lock`.
- Missing: `orca`, `speech-dispatcher`, `espeak-ng`, `python-atspi`,
  `accerciser`; no screen-reader process; `org.a11y.Status.IsEnabled=false`.

**Practical owner procedure (not executed here; no installs/settings changed):**
```bash
# 1. Install screen reader + speech output + optional scripting/AT-SPI tools
sudo pacman -S --needed orca speech-dispatcher espeak-ng python-atspi accerciser
# Ensure speech-dispatcher is available/running if not D-Bus-activated:
systemctl --user status speech-dispatcher 2>/dev/null || true
spd-say "speech output test"   # verify audio; start speech-dispatcher if needed

# 2. Enable accessibility/screen reader in KDE System Settings:
kcmshell6 kcm_access            # Accessibility -> Screen Reader
# or session setting used by AT-SPI:
gsettings set org.gnome.desktop.a11y.applications screen-reader-enabled true
# Verify; if still false, the property is readwrite:
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Get org.a11y.Status IsEnabled
# optional direct set if desktop toggle did not propagate:
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'

# 3. Start Orca and the application
orca --version
orca --replace &
cargo run -p chipcomposer-gui --release --locked
```
Follow the scenario checklist in `crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md`
§3 (mode switches, tracker cell/channel navigation and selected-cell
announcements, piano-roll note selection/edit/undo/cut/project replacement,
arrangement order cells, Inspector/status summaries, modal dialogs, settings
shortcut discoverability, named layout reset/save alternative). Record Orca
version, OS/session, build hash, and announcement gaps. Optional tree checks:
`accerciser` or a `python-atspi` script enumerating the app's accessible
objects; deterministic `t6_accessibility_shortcuts` remains the executable
AccessKit evidence. Current desktop session supports the AT-SPI accessibility
bus; only the screen-reader package and enabled status are missing.

### Is manual screen-reader evidence explicitly required by the contract?
- Original **M4 T6 wording** (“Accessible semantic cell/current-selection model
  and keyboard shortcut router”) does **not** name a screen reader, and the
  formal M4 acceptance bullets A1–A3 do not either.
- `docs/12` §8 explicitly includes “`egui_kittest` accessible names/roles/
  actions plus **NVDA/VoiceOver/Orca manual workflows**”; §9 schedules native OS
  GUI accessibility tests; §10 production gate requires native
  keyboard/accessibility workflows; `docs/17` ADR-004 (provisional) exit
  criteria include screen readers on reference OSes.
- Therefore manual screen-reader evidence is part of the documented testing
  strategy/ADR-004 exit criteria, but is not literally in the one-line T6 task.
  Disposition: run Orca (practical above) **or** owner/architect explicitly
  accepts deterministic AccessKit evidence for M4 T6 while retaining manual
  screen-reader/native-platform verification as a Phase 9/ADR-004 gate. Do not
  weaken the requirement silently or claim unexecuted runs PASS.

### `egui_dock` splitter limitation
Verified upstream `egui_dock 0.23.0` (`separator.rs` lines 226/344) emits
`WidgetInfo::new(Role::Splitter)` with no accessible-name/label API and no
supported hook for internally allocated separator widget IDs; orientation,
numeric value, `Increment`/`Decrement`/`SetValue`, and keyboard arrow
adjustment exist. Naming them requires fork/vendoring or replacing the docking
framework — outside T6/M4 implementation scope. The app provides named
accessible `Save layout`/`Reset layout` controls and `Ctrl+Alt+S`/`Ctrl+Alt+R`
shortcuts as layout-recovery alternative; splitters are not claimed accessible
merely because mouse/keyboard adjustment exists. **Assessment:** this does not
block the original T6 semantic-cell/current-selection/shortcut-router wording;
it remains a documented upstream limitation and an ADR-004/framework decision
(accept limitation or change framework). No fork/replacement is recommended
without owner/architect decision.

## 6. T5 provisional API contract reconciliation

**T5 implementation status: PASS (no must-fix).** Do not reopen T5 code. The
T5 QA non-blocking findings remain as recorded (`milestone-4-t5-independent-qa.md`
F1 validation terminal-error precedence edge; F2 transient zero live-monitor
snapshot after inactive interval; F3 no dedicated `AudioStreamHandle`
monitor/pause test; F4 triangle reset DAC baseline meter reading; F5 real CPAL
tests print rather than assert zero counters). None is an M4 acceptance blocker;
owner may accept as non-blocking or request optional hardening later.

**Documentation/governance reconciliation vs API freeze/ADR approval:** These
are separate. Reconciling documentation does **not** freeze Rust APIs, approve
production drivers, or resolve ADR-004/006/Phase 0. The current `docs/16` status
is “proposed Rust contracts” and says contract changes require updating the
document and an ADR; `docs/09` is the audio engine specification. T5 added
additive public APIs without editing those documents, and T5 QA recorded this
as an open governance gate, not a functional blocker. A1 preview additions have
the same documentation gap.

| Document/record | Minimum required disposition | API/architecture freeze or approval? |
|---|---|---|
| `docs/16-api-contracts.md` | Add/update **proposed, unfrozen** contract entries for M4 additions: `nes-apu` `ApuChannelOutputs`, `Apu::current_channel_outputs`, `render_mono_frames_with_tap`; `nes-engine` `ChannelLevels`, `MonitorSnapshot`, defaulted `EngineContext::take_channel_levels`/`PlaybackController::latest_monitor`, `MockPlaybackController::script_monitor`, preview `MAX_PREVIEW_WRITES`/`PreviewRegisterWrite`/`PreviewWrites`/`PreviewNoteCommand`/`PreviewStopCommand`/`PreviewError`/`preview_note_command`, `TransportCommand::PreviewNote/PreviewStop` (and define `PreviewNote`/limits for the already-listed `PlaybackCommand` variants); `nes-audio-output` public `AudioStreamHandle::latest_monitor`/monitor invalidation semantics; `nes-domain` `DomainSession::project_arc` (COW `Arc<Project>`, Project JSON v2 unchanged); GUI surfaces `EditorState::shared_project`, `ValidationStage`/`ValidationSnapshot`/`ValidationManager`, and monitor/device/preview manager methods if in scope. State additive defaulted trait methods preserve custom implementers; keep status unfrozen/provisional. | No freeze; documentation reconciliation only. |
| `docs/09-audio-engine-specification.md` | Sync §Preview (implemented direct-APU fixed-size register-write preview; requires ready `PlaybackController`; chromatic pulse/triangle only; DMC typed `DmcPreviewUnsupported`; note-off on release/focus loss/device/Stop/Panic; triangle held-DAC caveat) and §metering/monitor observation policy (post-mix/pre-device-gain canonical mono `i16` peak/RMS; per-channel DAC taps normalized with deterministic triangle reset baseline note; bounded callback publication/invalidation/epoch; no UI monitor gain added; taps do not alter exported PCM). | No freeze; policy/documentation reconciliation only. |
| `docs/17-architecture-decision-records.md` and/or `docs/review/10-specification-change-log.md` | Record owner/architect disposition of these additive M4 prototype APIs: either add a short provisional ADR/change-log entry (preferred to satisfy `docs/16` “document and an ADR”), or an explicit owner/architect scope-acceptance record that M4 prototype extensions remain unfrozen/unapproved and docs/16/09 updates are deferred. Note no ADR-004/006 or production-driver resolution is implied. | Owner/architect decision; no automatic approval/freeze. |

**Minimum disposition:** owner/architect either (A) authorize a documentation-only
reconciliation of `docs/16` + `docs/09` plus an ADR/change-log entry keeping the
extensions provisional/unfrozen, or (B) explicitly scope-accept the M4 prototype
against the currently unfrozen proposed contracts and record that acceptance.
If the project treats `docs/16` as binding for M4 acceptance, (A)/(B) becomes a
governance prerequisite. No API changes, no freeze, and no ADR resolution should
be performed by the implementer without that owner/architect direction.

## 7. Final acceptance decision matrix

### Status by category
- **Criteria/tasks already complete for deterministic/current scope:** A3
  **PASS**; T1 **PASS**; T2 **PASS**; T3 **PASS**; T4 **PASS**; T5 **PASS**
  (no must-fix; docs reconciliation open); T6 deterministic **PASS** (QA final
  verdict **PARTIAL** for native manual screen-reader); A1 core
  keyboard/native-focus/stuck-note evidence **PASS** (QA **PARTIAL** for five
  supporting manual cases); A2 deterministic host responsive/virtualization
  evidence **PASS** (QA **PARTIAL** for reference/cold/structural gaps).
- **Criteria with only external evidence outstanding:** A1 five manual/native
  matrix cases; A2 approved reference desktops/10-run warm+cold baseline and
  optional full audio workload; T6 native manual screen-reader run; T5 physical
  unplug/route-change/native-OS device matrix (non-blocking; T5 already PASS);
  pinned toolchain/CI reproducibility.
- **Criteria requiring owner/architect decisions:** A1 scope acceptance vs
  manual matrix; A2 reference baseline definition (Q-04)/cold-I/O scope/
  hardware-valid DMC bank or structural-fixture acceptance/toolchain waiver;
  T5 docs/16/09/ADR reconciliation or prototype scope acceptance + acceptance
  of F1–F5; T6 manual screen-reader requirement for M4 vs Phase 9/ADR-004 +
  splitter limitation/framework disposition. Phase 0/license/driver/export
  gates remain external project gates outside M4 unless the owner chooses to
  condition M4 acceptance on them.
- **Criteria requiring implementation changes:** **None identified** across
  T1–T6/A1–A3. T5 non-blocking F1–F5 are optional hardening, not M4 blockers.
  A1 preview product limits (opt-in chromatic pulse/triangle, DMC typed
  unsupported, ready-controller requirement, triangle held-DAC caveat) are
  disclosed prototype limits, not a must-fix defect. No new code is required
  merely to reach an owner scope-acceptance decision.

### Explicit M4 readiness statement
**M4 is NOT READY — EXTERNAL VERIFICATION REQUIRED AND OWNER/ARCHITECT
DECISIONS REQUIRED.** No implementation work is required. The current evidence
does not satisfy a strict reading of A1, A2, and T6 without additional manual/
reference verification or explicit owner/architect scope dispositions; T5’s
contract-documentation governance gate and the proposed-contract reconciliation
also need an owner/architect record. Do not declare M4 accepted.

### Smallest practical path to acceptance (without unnecessary work)
1. **Owner/architect decision package (no code; can be done immediately):**
   - Record explicit M4 scope dispositions for A1 five manual cases, A2
     host/structural/reference baseline, T5 provisional API docs/ADR, T6 native
     manual screen-reader and splitter limitation, and pinned-toolchain waiver
     (or require the strict evidence path below).
   - Accept or assign the T5 non-blocking F1–F5 findings.
   - Authorize/publish the documentation-only reconciliation in §6 (or record
     explicit scope acceptance of the unfrozen prototype surface).
2. **Strict-evidence path (only if the owner does not scope-accept):**
   - A1: owner executes the five manual scenarios on this host using §3
     procedures (requires layout config, IME install, physical input/pointer);
     record logs/evidence and independent QA review.
   - T6: owner installs/enables Orca and runs the manual checklist in §5
     (packages/commands above); record evidence. If Windows/macOS reference
     screen-reader evidence is required, run NVDA/VoiceOver on those rigs.
   - A2: owner defines/approves reference Windows/macOS/Linux desktops
     (Q-04/Phase 0), installs pinned Rust 1.100.1 (or accepts CI run on pinned
     toolchain after commit), runs `m4_responsiveness_benchmark.sh`/cargo
     command ≥10 runs warm and controlled-cold per rig, and records logs; owner
     approves a driver/mapper layout for a hardware-valid DMC fixture or
     explicitly accepts the structural fixture. A 10-minute rendered-audio run
     is separate NFR-AUD-006 evidence if strict docs/04 fixture scope is
     required.
   - T5: physical unplug/route-change/native OS device-loss runs are external
     platform evidence if the owner requires the full device matrix beyond the
     PASS scope; otherwise retain as documented limitation.
3. **Completion step:** record owner/architect decisions and any newly executed
   evidence, obtain focused independent QA of the final acceptance package, and
   issue a separate owner acceptance record. This report does not do that and
   does not modify any existing verdict, QA report, source, test, fixture, or
   acceptance record.

**Final disposition:** **NOT READY — EXTERNAL VERIFICATION REQUIRED / OWNER-
ARCHITECT DECISIONS REQUIRED; NO IMPLEMENTATION WORK REQUIRED.** M1–M3 remain
accepted per their records; M4 remains **IN PROGRESS / NOT ACCEPTED**.
