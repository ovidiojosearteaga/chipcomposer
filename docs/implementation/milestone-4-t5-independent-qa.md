# Mandatory Milestone 4 — T5 Independent QA Review

**Scope:** Independent verification of Milestone 4 task **T5** only:
`Transport controls, scopes, position, channel headers, monitor meters, and validation panel foundation`
(`docs/13-development-roadmap.md` §6; preserved wording in
`docs/implementation/milestone-4-progress.md` §14.1).

**Review date:** 2026-12-29  
**Repository/HEAD:** `/home/ovidio/Projects/chipcomposer`,
`0dd72807c97636255418aa9d92d0b73bc1d6321a34b135967e27e530dbcb3725`
with uncommitted working-tree changes (A2 test/procedure/doc work plus T5
implementation).  
**Independence:** Read-only review; no implementation, test, fixture, manifest,
lockfile, progress, acceptance, or other record was modified. Only this report
was created.

## 1. Verdict and disposition

- **Final T5 verdict: PASS** for the original T5 implementation/verification
  scope, with **no must-fix findings** and the non-blocking findings/open gates
  below.
- **No must-fix defect** was identified in the T5 audio path, real-time safety,
  validation lifecycle, device-selection/recovery behavior, or tests.
- **Non-blocking findings:** validation error-status precedence in edge cases
  (F1), transient live-monitor freshness edge after an inactive callback (F2),
  shared `AudioStreamHandle` monitor/pause evidence gap (F3), and minor
  presentation/test-assertion clarifications (F4–F5). Details in §4.
- **Contract-documentation gate:** new APIs are additive/extended prototypes
  against proposed, unfrozen Rust contracts; `docs/16-api-contracts.md` and
  `docs/09-audio-engine-specification.md` were not edited (§7). This is an open
  owner/architect reconciliation/ADR disposition, **not a T5 functional blocker
  under the current unfrozen status**, but it must not be treated as approved or
  frozen and must be dispositioned before any API freeze/M4 acceptance that
  treats `docs/16` as binding.
- **Host/reference limits:** real CPAL reopening/live monitoring passed on the
  host PulseAudio and JACK device names; physical unplug/route change,
  Windows/macOS native runs, and an approved reference baseline were not
  available and are not claimed (§6.3).
- **M4 remains IN PROGRESS / NOT ACCEPTED.** A1 and A2 remain **PARTIAL**, A3
  remains **PASS** for its documented scope, and T6/M1–M3 records are
  unchanged. This report does not accept M4 or reopen any other task.

## 2. Baseline, original requirement, and change boundary

### 2.1 Original T5 wording (not weakened or expanded)

`docs/13-development-roadmap.md` §6:

> Transport controls/scopes/position/channel headers/monitor meters and
> validation panel foundation.

`docs/implementation/milestone-4-progress.md` §14.1 preserves this as:

> **T5 — Transport controls, scopes, position, channel headers, monitor meters, and validation panel foundation.**

The review used the roadmap/requirements as authoritative and did not treat prior
T5 acceptance-preparation **PARTIAL** language or implementation claims as
approval.

### 2.2 Working-tree inspection and T5 boundary

`HEAD` was `0dd7280` (`Milestone 4 A 1 Pass`); no commits/staging were created.
`git status`, `git diff --stat`, `git diff --name-status`, and `git diff --check`
were inspected.

**T5 source/test/progress changes (verified scope):**

- `crates/nes-apu/src/lib.rs`; new
  `crates/nes-apu/tests/channel_outputs_monitor.rs`
- `crates/nes-engine/src/{lib.rs,context.rs,controller.rs}`; new
  `crates/nes-engine/src/monitor.rs`; `crates/nes-engine/tests/{controller.rs,monitor.rs}`
- `crates/nes-audio-output/src/{lib.rs,format.rs,controller.rs,controller_c4_tests.rs}`;
  new `crates/nes-audio-output/src/monitor.rs`
- `crates/nes-domain/src/session.rs`; `crates/nes-domain/tests/session.rs`
- `crates/chipcomposer-gui/src/{app.rs,background.rs,editor.rs,lib.rs,playback.rs,validation.rs}`
- `crates/chipcomposer-gui/tests/{t5_runtime_monitor.rs,t5_validation.rs}` (new)
- `docs/implementation/milestone-4-progress.md` §14 append (and A2 §13 append
  from prior A2 work, retained)

**Previously completed A2 work retained and not certified by this T5 review:**

- `crates/chipcomposer-gui/tests/common/m4_fixtures.rs` (scope documentation
  comments), `crates/chipcomposer-gui/tests/responsiveness.rs` (A2 tests),
  `crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh` (new),
  `docs/implementation/milestone-4-a2-independent-qa.md` (new), and
  `docs/implementation/milestone-4-progress.md` §13. A2 records/verdicts were
  not altered by T5 review or this report.

**Boundary checks:**

- `docs/implementation/milestone-4-progress.md` diff is append-only after prior
  content (A2 §13 and T5 §14); A1/A3/T6 and M1–M3 records were not modified.
- `docs/implementation/milestone-4-acceptance-preparation.md`, all numbered
  specifications (`docs/00`–`docs/18`), `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, and `deny.toml` are unchanged.
- No manifest, lockfile, dependency, generated-asset, or unrelated source change
  was found. `git diff --check` returned exit 0.
- A2-only files remain in the same uncommitted state; no A2 file was changed as
  part of T5 verification.

## 3. Requirement-by-requirement assessment

| T5 requirement / concern | Classification | Independent justification |
|---|---|---|
| Original T5 wording retained; scope not weakened/expanded | **PASS** | Roadmap §6 wording is quoted unchanged in progress §14.1; implementation remains a prototype GUI/validation foundation, not a full Phase 6 validation/export claim. |
| Transport controls, position, channel headers retained | **PASS** | Existing compile/play/pause/stop/seek/loop/panic and position/channel-header UI remain; workspace and GUI release suites pass (`playback_flow`, `m4_completion`, `device_recovery`, etc.). Not a re-audit of T1–T4. |
| Scopes | **PASS** | Compiled-timeline operation-density scope and project-pattern projection remain, explicitly labeled projections. New live bounded 64-bin post-mix peak history is sourced from the audio callback; it is a peak-envelope history, not a claimed waveform oscilloscope. |
| Monitor meters from the running audio path | **PASS** | `ApuChannelOutputs`/`current_channel_outputs()` reads existing mixer inputs; `render_mono_frames_with_tap()` observes the existing render loop without a second renderer; `DeviceFormatConverter` measures canonical `i16` scratch before format conversion; `ControllerShared::process`/`AudioStreamHandle` publish one coherent snapshot per callback. Semantics unchanged (golden/engine/APU tests pass). |
| Validation panel foundation | **PASS** | `DomainSession` stores `Arc<Project>` CoW snapshots and `EditorState::shared_project()` returns an `Arc` clone; no project/assets clone on the GUI request path. Worker uses only existing domain validators, bounded single-flight + one queued request, stage atomics, cooperative cancellation, session/revision/generation guards, prior-session report clearing, panic/spawn/Drop terminal handling. UI exposes stages/cancel/status and current-only diagnostics. F1 is a non-blocking edge in error-status precedence. |
| Real-time safety of monitor additions | **PASS** | Fixed-size `Copy` values and preallocated atomics only; no allocation/deallocation, locks, blocking, I/O, logging, or unbounded loops in callback additions. Existing zero-allocation callback/stepping tests exercise the monitored path and observe zero allocations/deallocations. Bounded reader retries (4). |
| Deterministic/stale/epoch/generation behavior | **PASS** | Engine tests cover channel isolation/reset baseline, silence paths, preview, pending seek, checkpoint exclusion, block invariance, and zero allocation. Audio-output tests cover coherent seqlock reading, silence, preview/seek, replacement generation, detach/fail-closed epoch bump, transient XRUN preservation, and zero-allocation monitored workload. GUI tests cover live/inactive/unsupported, generation mismatch, invalid/stale snapshots, pause/seek/stop/fault, bounded history, and seek acknowledgment freshness. |
| Device selection/reopen/recovery | **PASS (host-limited evidence)** | Deterministic tests cover configured-not-active before open, `Opening` with no live monitor, stale in-flight open discard/teardown/no commands, ready device live, reconfigure teardown/live clear, project preservation, and existing recovery/cancellation/stale-worker tests remain green. Real CPAL reopen/live monitor and existing real CPAL playback flow passed on host PulseAudio/JACK (see §6). Physical unplug/route change was not triggerable on this host. |
| GUI live-vs-projection labeling/no physical DAC claim | **PASS** | Monitor modal separates `Runtime monitor: LIVE` from `compiled projection, not live audio` and `project projection, not live audio levels`; states post-mix/pre-device-gain/software DAC taps and explicitly "not a physical DAC/analog measurement". `Inactive`/`Unsupported` labels distinguish no live reading and unsupported mock/custom backend. |
| Responsiveness/off-thread validation progress/cancellation (NFR-UI-003, T5 foundation) | **PASS** | Validation request avoids project/assets clone; worker runs off the UI thread; stage progress and Cancel controls are in Export/Diagnostics; Job Center shows status; poll-driven UI remains non-blocking and tests pass. This does not claim the other NFR-UI-003 lanes (load/save, DMC conversion, NSF export, offline render) outside T5. |
| No GUI hardware/domain rule duplication | **PASS** | Validation worker calls `validate_project`, `validate_static_hardware`, and provisional `EffectRegistry`; no timer/channel/hardware tables added in GUI. |
| Contract documentation/ADR reconciliation | **PARTIAL — documented open gate, non-blocking for T5 under unfrozen contracts** | New public APIs/default trait methods were added while `docs/16`/`docs/09` and ADR records were left unchanged. Progress §14.7 records the open owner/architect disposition. No frozen JSON/ABI/existing required method was changed. This is a governance/API-freeze gate, not a demonstrated T5 functional defect; see §7. |
| Project/session preservation on failures | **PASS** | Domain CoW failed-transaction test preserves Arc/revision; validation tests preserve project and previous reports cannot publish stale; device-selection tests assert project unchanged; GUI real/deterministic fault tests pass. |
| Full physical-device/native platform matrix | **NOT RUN / external prerequisite** | Host-only real device evidence; no physical unplug/route change, native Windows/macOS, or approved reference-hardware run. Not represented as passed. |

## 4. Findings

### 4.1 Must-fix

**None.**

### 4.2 Non-blocking findings

1. **F1 — Validation terminal-error text can be masked by stale/report status
   precedence (edge combinations).**  
   `validation_status_text()` checks `last_report`, `last_cancelled_revision`,
   and `last_discarded_revision` before `last_error`
   (`crates/chipcomposer-gui/src/app.rs:1314-1372`), and
   `validation_is_error_state()` requires those fields to be absent
   (`app.rs:1374-1381`). The queued-worker spawn-failure path sets both
   `last_error` and `last_discarded_revision`
   (`crates/chipcomposer-gui/src/validation.rs:476-490`), so the UI can show
   "Validation superseded…" instead of the terminal error and not use the error
   color. Likewise, a later worker panic or driver-resolution error can leave a
   prior `last_report` in place and be masked by current/stale report text.
   Worker lifecycle state is correct and `last_error()` retains the error; the
   existing spawn-failure unit test (`validation.rs:610-631`) does not cover UI
   text. Recommend preferring terminal error status when no active/cancel state
   applies, not recording a discarded result for a spawn failure, and adding a UI
   regression test. This is non-blocking for the T5 foundation because it does
   not lose work, wedge busy state, mutate the project, or suppress the error
   from the manager/caller path in normal flows.

2. **F2 — Live monitor can transiently accept a zero snapshot published during
   an inactive interval.**  
   `mark_monitor_inactive()` sets `require_fresh` but leaves
   `monitor_last_sequence` (`crates/chipcomposer-gui/src/playback.rs:1757-1769`).
   In a real CPAL Stop/seek callback, the callback can publish a zero snapshot
   with a newer sequence while inactive. If Play is submitted before the next
   app poll, `refresh_live_monitor()` can accept that newer zero sequence as
   fresh once transport is Playing (`playback.rs:1771-1844`), showing `Live`
   with zeros until the next callback. It does not display stale pre-Play nonzero
   audio and is a short transient, but it is slightly looser than "fresh after
   inactive" could be read. Deterministic mock tests cover the equal-sequence
   pre-pause/pre-seek case and pass. Optional hardening: track an
   inactive-epoch/sequence floor or require a post-Play callback acknowledgement.

3. **F3 — `AudioStreamHandle` monitor/pause path is source-verified but lacks a
   dedicated test.**  
   `AudioStreamHandle::latest_monitor()` and pause invalidation
   (`crates/nes-audio-output/src/lib.rs:305-345`) share `MonitorState` and the
   monitored converter with the tested controller path, and real CPAL tests
   exercise `CpalPlaybackController`. There is no focused `AudioStreamHandle`
   test asserting a live snapshot then `pause()` invalidation or resumed
   freshness. No implementation defect was found in source review; add one test
   if this public handle path is to be claimed as independently exercised.

4. **F4 — Per-channel DAC meter includes the deterministic triangle reset
   baseline.**  
   Because the APU reset baseline holds triangle DAC step 15, a fresh timeline
   with only Pulse 1 configured reports `TRI:65535` in live channel levels
   (observed both in tests and real CPAL output). This is accurate to the
   existing mixer input and is documented in code/tests, but UI text says only
   "engine channel DAC taps". A short help note that triangle/others may show a
   held reset DAC level would avoid reading it as musical activity. Accuracy is
   not wrong; no physical/analog claim is made.

5. **F5 — Real CPAL tests print but do not assert zero error counters.**  
   The real T5 test prints `xruns`, `callback_errors`, and `queue_overflows` and
   asserts live/reopen behavior, while the observed host run showed all zero
   (`Some(0)`). Deterministic tests cover counters and transient XRUN behavior;
   consider asserting the real-device counters when zero is expected so a future
   host run cannot pass while silently reporting errors. No host failure was
   observed.

### 4.3 External/host/existing gates (not T5 implementation defects)

- Physical unplug/route-change and native Windows/macOS device-loss testing were
  not available on this Arch Linux host; deterministic fault/recovery/race tests
  and real CPAL reopen/pause/resume were used instead.
- Host is not an approved reference system; system `rustc/cargo 1.101.0` was used
  because repository-pinned `1.100.1` is unavailable. This remains a
  reproducibility/environment gate, not a T5 code defect.
- `docs/16`/`docs/09` contract edits and owner/architect ADR disposition remain
  open; see §7.
- `docs/implementation/milestone-4-acceptance-preparation.md` still records the
  prior T5 PARTIAL state and was not edited by this T5 review. Updating acceptance
  records/status is an owner/separate-work decision.

## 5. Runtime monitor verification

### 5.1 Audio-path origin and semantics

Verified source path:

- `crates/nes-apu/src/lib.rs:82-100` defines Copy raw `ApuChannelOutputs`
  (`0..=15` pulse/triangle/noise, `0..=127` DMC).
- `current_channel_outputs()` (`lib.rs:387-395`) reads the same channel outputs
  used by `mix_sample()` (`lib.rs:397-405`); the getter is pure and does not
  advance time.
- `render_mono_frames()` delegates to `render_mono_frames_with_tap(... |_| {})`
  (`lib.rs:335-383`); the tap observes each subframe immediately before the
  existing `mix_channels()` call and before Box4 averaging. No second renderer
  exists and PCM/state emission is unchanged.
- `crates/nes-engine/src/monitor.rs` normalizes raw DAC inputs to fixed
  `0..=u16::MAX` and defines `MonitorSnapshot`; `TimelineContext` observes the
  main APU at `context.rs:514-520`, observes preview through the APU tap at
  `context.rs:725-732`, resets per callback at `context.rs:783`, excludes the
  accumulator from checkpoints, clears it on restore (`context.rs:354`), and
  drains/resets in `take_channel_levels()` (`context.rs:776-779`).
- `crates/nes-audio-output/src/format.rs:119-214` measures canonical `i16`
  scratch after engine processing and before interleaving/sample conversion.
  Peak/RMS use saturating fixed integer arithmetic and a bounded 32-iteration
  integer square root; channel levels are merged after each bounded converter
  chunk. No GUI APU/sequencer logic is present.
- `ControllerShared::process` (`controller.rs:56-107`) publishes once per
  callback with the installed generation; `AudioStreamHandle`'s stream closure
  (`lib.rs:443-475`) uses the same monitored converter and publication path.
- `MonitorState` (`monitor.rs:51-151`) uses single-writer seqlock-style
  publication, preallocated atomics, a fixed 4-retry reader, and
  invalidate/epoch-bump only after stream stop/drop paths
  (`controller.rs:490-496`, `562-566`, `599-619`; `lib.rs:339-345`).
  `CpalPlaybackController::latest_monitor` rejects generation mismatch
  (`controller.rs:944-948`).

### 5.2 Realtime-safety assessment

- No allocation/deallocation, locking, blocking, I/O, logging, formatting,
  unbounded loop, or ownership drop was added to the callback paths. Added work
  is fixed-size arithmetic/atomics and bounded per-chunk observation.
- `steady_state_stepping_with_channel_level_drains_allocation_free` passes.
  Existing callback zero-allocation/deallocation tests now run through the
  monitored `ControllerShared::process` path and assert monitor publication with
  zero allocations/deallocations; workspace/release runs pass.
- Golden APU/engine/reference tests pass, demonstrating unchanged canonical PCM
  and state behavior for non-tapped and tapped paths (`render_mono_frames`
  delegates with a no-op tap; tap tests assert PCM/state identity including
  Box4).
- No claim of physical DAC/analog measurement or analog identity is made in
  code/UI/tests; channel levels are software mixer-input DAC observations and
  post-mix values are pre-device-gain canonical PCM statistics.

### 5.3 GUI behavior and presentation

- `LiveMonitorState` (`playback.rs:231-252`) has explicit `Live`, `Inactive`,
  and `Unsupported` states. Live requires ready device, Playing transport, not
  stopping/seeking/faulted/recovering/opening, valid coherent snapshot,
  generation match, monotonic stream epoch, and a fresh accepted sequence after
  inactive (`playback.rs:1771-1844`).
- Bounded `LIVE_MONITOR_SCOPE_BINS = 64` fixed array history
  (`playback.rs:254-315`); push resets on stream epoch/generation/backwards
  sequence and caps at 64. Mock live/stale/generation/invalid/XRUN/pause/stop/
  fault, seek acknowledgment, unsupported backend, and modal labeling tests pass
  in debug and release.
- Monitor modal (`app.rs:1659-1904`) separates live software measurements from
  compiled/project projections and explicitly states not physical DAC/analog;
  settings modal (`app.rs:1948`) shows "Configured for next Play" separately
  from active device status/negotiated format. Mock/custom controllers without
  monitors show `Unsupported`, not live.

## 6. Validation and device-selection verification

### 6.1 Validation foundation

- **No GUI-thread project/assets clone:** `DomainSession` stores `Arc<Project>`
  and CoW replaces on commit (`crates/nes-domain/src/session.rs:133-138`,
  `268-290`, `303-318`); `project_arc()` returns an Arc clone (`session.rs:215-219`);
  `EditorState::shared_project()` returns it (`editor.rs:593-597`).
  `ValidationManager::request_validation()` calls only `shared_project()` and
  `resolve_driver()`, then hands the Arc to the worker (`validation.rs:350-408`).
  Domain snapshot immutability/failed-transaction tests pass; Project JSON
  serialization and round-trip tests remain unchanged/green.
- **Off-thread bounded execution:** `BackgroundSlot` (`background.rs:29-145`)
  runs one worker and one newest queued request; worker stages and cooperative
  cancellation checks are in `validation.rs:108-157`; stage atomics are
  `Queued/DomainDriver/StaticHardware/EffectRegistry/Complete`
  (`validation.rs:23-69`). Request path does not block or clone project/assets.
- **Cancellation/supersession/stale guards:** `cancel()` (`validation.rs:324-343`)
  sets cooperative flags, removes pending queued work, invalidates generation;
  `cancel_stale_work()` (`425-442`) reacts to revision/session changes;
  `poll()` (`445-539`) discards mismatched results, clears previous-session
  reports, promotes queued work, and never publishes stale results. Tests cover
  cancellation, supersession, bounded repeated requests, session replacement,
  stale discards, and UI stage/cancel/completion.
- **Terminal handling:** worker panic (`validation.rs:459-493`, unit test
  `582-607`), queued spawn failure (`610-631`), and Drop cancellation
  (`634-642`) clear busy state and preserve an error/cancel signal. F1 notes the
  UI text precedence issue in some error combinations.
- **No rule duplication:** worker directly invokes `validate_project`,
  `validate_static_hardware`, and provisional `EffectRegistry`
  (`validation.rs:126-147`); no GUI hardware/rule tables. Tests use domain
  functions/snapshots; project and assets are not mutated on failure or stale
  publication.
- **UI:** Export/Diagnostics/Job Center use `validation_status_text`; Export and
  Diagnostics provide Cancel validation; Diagnostics filters validation
  diagnostics to current session/revision (`app.rs:1499-1510`, `1617-1621`,
  `3680-3706`). F1 records the edge-case precedence gap; normal stage,
  cancelling, current, stale, cancelled, superseded, and error flows are covered
  by tests/source.

### 6.2 Device selection, reopen, and recovery

- Deterministic test `device_selection_configuration_is_not_active_until_opened_and_stale_open_is_discarded`
  (`t5_runtime_monitor.rs:476-594`) covers: configured device label separate
  from active status, not-ready before open, `Opening` with no controller/format/
  live monitor, stale in-flight B open result discarded without commands or
  installation after selecting C, ready C live monitor, reconfigure of active C
  clears controller/live/scope and preserves project.
- Existing recovery/cancellation/stale-open/worker tests (`device_recovery.rs`
  14 tests) and playback tests remain green. `recover_device`/detach/fail-closed/
  poisoned-control paths invalidate monitor state after stopping/dropping the
  old stream; transient XRUN leaves monitor intact; replacement publishes the
  new generation in the callback and stale generation is rejected.
- Pause invalidates monitor after `AudioStreamHandle`/CPAL pause; seek/stop/panic
  paths mark inactive and require freshness; existing preview/seek/loop/panic
  contracts remain passing.

### 6.3 Real CPAL host evidence independently reproduced

Host: Arch Linux `7.3.11-rt2-arch1-2-rt` x86_64, AMD Ryzen 7 5700U (16 logical
CPUs), 21 GiB RAM; system `rustc 1.101.0` / `cargo 1.101.0` (pinned `1.100.1`
unavailable); host PulseAudio 17.0 default sink `jack_out`; JACK ALSA plugin
listed. Host is **not** an approved reference system.

Commands and observed results are listed in §6.4. All real-device commands
returned exit 0. Notable observations from this session (independently
reproduced, not copied from progress §14.5):

- **PulseAudio → JACK reopen T5 test:** negotiated `48000 Hz, 2ch, F32`; first
  live monitor `peak=24227 rms=20279 channels=P1:52428 P2:0 TRI:65535 NOI:0
  DMC:0 seq=8 gen=0 epoch=0 scope_len=1`; after Apply to JACK, `Opening`/no
  controller/no format/no live before ready; reopened
  `48000 Hz, 2ch, F32`, `peak=24227 seq=4 gen=0 epoch=0`; diagnostics reported
  `xruns Some(0)`, `callback_errors Some(0)`, `queue_overflows Some(0)`. ALSA
  emitted non-fatal JACK client-name truncation warnings. Test passed.
- **Single-device variants:** PulseAudio-only and JACK-only T5 runs both passed;
  live peaks `24227` and reopened live readings were fresh; xruns/error/overflow
  counts were 0 in output; JACK warnings were non-fatal.
- **Existing playback_flow real CPAL test (PulseAudio):** negotiated
  `48000 Hz, 2 channels, F32`; position `38181 -> 763636`; seek acknowledged and
  advanced to `782727`; replacement advanced to `19090`; xruns/callback
  errors/queue overflows 0 in printed diagnostics; passed.
- **Existing playback_flow real CPAL test (JACK):** negotiated
  `48000 Hz, 2 channels, F32`; position `0 -> 2443636`; seek `1110909`;
  replacement `1221818`; error counters 0 in printed diagnostics; passed.
- **Limit:** physical device unplug/route change could not be triggered on this
  host. Deterministic fault/recovery/race/cancellation tests and explicit host
  reopen cover the available evidence; no cross-platform or physical DAC/analog
  claim is made.

## 7. Provisional contract extensions assessment

`docs/16-api-contracts.md` states it is **proposed Rust contracts** and "does
not freeze the complete Rust public API"; its front matter also says contract
changes require updating the document and an ADR, and
`docs/04` NFR-QA-002 asks shared interface changes to go through
architect-reviewed ADR/contract edits. T5 added public observation/validation
APIs (`ApuChannelOutputs`, tap/getter; `ChannelLevels`/`MonitorSnapshot`;
defaulted `EngineContext::take_channel_levels` and
`PlaybackController::latest_monitor`; `DomainSession::project_arc` /
`EditorState::shared_project`; validation manager/stage APIs; GUI monitor/device
seams), but did not edit `docs/16` or `docs/09`.

**Assessment:** under the current documented status (unfrozen/proposed Rust
contracts, M4 in progress, no Project JSON/ABI freeze, additive defaulted trait
methods preserving existing implementers), this is a **documented open
limitation/governance gate and not a T5 functional blocker**. It is also not an
approval: before any API freeze or M4 acceptance that treats `docs/16` as
binding, the owner/architect must reconcile `docs/16`/`docs/09` and record the
ADR/change-log disposition (or explicitly scope-accept the prototype extension).
The docs/09 meter-tap policy ("post-mix/pre-device-gain defined consistently; UI
monitor gain does not alter exported PCM") is implemented; no UI monitor gain
control was added. If the project treats `docs/16` as already binding for this
change, this becomes a governance blocker rather than an implementation defect.

## 8. Exact verification commands and results

Run in this review session on the stated working tree; cached compilation is
reported as observed (commands were executed, not assumed).

| # | Command | Result |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | **PASS** (exit 0) |
| 2 | `cargo check --workspace --locked` | **PASS** (exit 0; `Finished dev profile ... in 0.16s`) |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** (exit 0; `Finished dev profile ... in 0.22s`) |
| 4 | `cargo test --workspace --locked --no-fail-fast` | **PASS — 557 passed, 0 failed, 8 ignored** (67 test binaries/doc-test groups; exit 0; T5/new monitor/validation tests included) |
| 5 | `cargo test -p chipcomposer-gui --release --locked` | **PASS — 142 passed, 0 failed, 2 ignored** (exit 0; ignored = real `playback_flow` and `t5_runtime_monitor` device tests) |
| 6 | `cargo test -p chipcomposer-gui --locked --test t5_validation --test t5_runtime_monitor` | **PASS — 10 passed, 0 failed, 1 ignored** (t5_validation 5/5; t5_runtime_monitor 5/5 + 1 ignored) |
| 7 | `cargo test -p chipcomposer-gui --release --locked --test t5_validation --test t5_runtime_monitor` | **PASS — 10 passed, 0 failed, 1 ignored** (same split) |
| 8 | `cargo test -p nes-apu --locked --test channel_outputs_monitor` | **PASS — 2 passed, 0 failed** |
| 9 | `cargo test -p nes-engine --locked --test monitor --test controller` | **PASS — 6 + 11 passed, 0 failed** |
| 10 | `cargo test -p nes-audio-output --locked --lib` | **PASS — 48 passed, 0 failed, 0 ignored** (includes monitor/format/controller monitor tests and zero-allocation workloads) |
| 11 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" CHIPCOMPOSER_TEST_AUDIO_DEVICE_ALT="JACK Audio Connection Kit" cargo test -p chipcomposer-gui --release --locked --test t5_runtime_monitor -- --ignored --nocapture --test-threads=1 real_cpal_device_selection_reopen_and_live_monitor` | **PASS — 1 passed, 0 failed, 5 filtered**; negotiated 48000/2/F32; first peak 24227, reopened peak 24227; seq 8→4 (callback timing); gen 0/epoch 0; xruns/callback errors/queue overflows 0; non-fatal JACK name warnings |
| 12 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --release --locked --test t5_runtime_monitor -- --ignored --nocapture --test-threads=1 real_cpal_device_selection_reopen_and_live_monitor` | **PASS — 1 passed, 0 failed**; 48000/2/F32; peak 24227 first/reopened; seq 8→8; counters 0 |
| 13 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="JACK Audio Connection Kit" cargo test -p chipcomposer-gui --release --locked --test t5_runtime_monitor -- --ignored --nocapture --test-threads=1 real_cpal_device_selection_reopen_and_live_monitor` | **PASS — 1 passed, 0 failed**; 48000/2/F32; first peak 24227/rms 20593, reopened peak 24227; seq 2→4; counters 0; non-fatal JACK name warnings |
| 14 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS — 1 passed, 0 failed, 12 filtered**; 48000/2/F32; position 38181→763636; seek 782727; replacement 19090; counters 0 |
| 15 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="JACK Audio Connection Kit" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | **PASS — 1 passed, 0 failed, 12 filtered**; 48000/2/F32; position 0→2443636; seek 1110909; replacement 1221818; counters 0; JACK name warnings |
| 16 | `git diff --check` | **PASS** (exit 0) |

**Not run / limitations:** physical device unplug or route change (host cannot
trigger); native Windows/macOS/platform-reference runs; `cargo doc` (not in the
assigned T5 command set; check/clippy cover build/API syntax); A1/A2/A3/T6/T1–T4/
M1–M3 independent re-audit (out of scope; existing statuses/records unchanged).
The workspace run's 8 ignored tests were reported as ignored, not passed; the two
relevant GUI real-device tests were run separately via commands 11–15. Host
toolchain is system 1.101.0, not the repository pin 1.100.1.

## 9. Final independent T5 conclusion

The T5 implementation satisfies the original T5 requirement in the verified
prototype scope: existing transport/position/channel-header functionality is
retained; scopes and monitor meters now include bounded audio-callback-derived
post-mix peak/RMS and engine channel DAC taps with clear live/projection
separation; validation uses immutable shared project snapshots, bounded
single-flight background work, coarse stage progress, cancellation, stale/
session/revision guards, and terminal handling using only domain validators; and
device configuration/reopen/stale-open/recovery behavior is deterministically
tested with real CPAL host evidence where available.

**Final T5 verdict: PASS** (no must-fix findings; non-blocking F1–F5 and the open
contract-documentation/host/physical-device gates remain visible). **Mandatory
Milestone 4 remains IN PROGRESS / NOT ACCEPTED**; this review does not accept M4,
modify A1/A2/A3/T6/M1–M3 records, or claim physical/analog/reference-hardware
validation.
