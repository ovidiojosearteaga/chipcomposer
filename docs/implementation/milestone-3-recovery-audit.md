# Milestone 3 Development Recovery Audit

**Date:** 2026-12-26
**Scope:** Recover the actual repository state of Mandatory Milestone 3 (roadmap
Phase 3 — Audio Core and Domain integration) using implementation and test
evidence, without modifying source, tests, configuration, roadmap, ADR status,
or prior milestone records.

## 1. Executive verdict

**PARTIALLY IMPLEMENTED**

A substantial pre-existing Phase 3 prototype implementation exists in
`nes-engine` and `nes-audio-output`: a DOMAIN→timeline compiler, immutable
compiled snapshots and content hashes, checkpoint/replay seek, a mockable
`PlaybackController` with mock and CPAL-backed implementations, a parity
comparison scaffold, and a headless public-API consumer test. The code predates
the systematic multi-agent audit workflow and remains explicitly provisional.

Milestone 3 is **not complete**: target-driver encoding/parity and the
direct-vs-exported fixture corpus are absent, the effect-execution registry and
injected `DriverProfile` contract are not implemented, real-device recovery is
unverified, snapshot replacement/retirement lacks the required
allocation/queue-saturation evidence, and there is no headless example target.
The recently added `chipcomposer-gui` Beta crate does not overlap with M3
implementation (it does not depend on `nes-engine`, `nes-apu`, or
`nes-audio-output`).

Milestone 2 remains BLOCKED/not accepted in the roadmap and status records, and
those records say not to start or extend M3 before M2 owner acceptance. This
audit does not change that gate.

## 2. M3 requirements matrix

Roadmap source: `docs/13-development-roadmap.md` §5. Acceptance contract detail
for reference: `docs/16-api-contracts.md` §§5–8, 14; `docs/12-testing-strategy.md`
§5; `docs/09-audio-engine-specification.md` §§10–11.

### 2.1 Phase 3 tasks

| # | Requirement | Status | Implementation evidence | Tests / results | Remaining work / gaps |
|---|---|---|---|---|---|
| T1 | Compile project songs into immutable tick/effect/instrument/sample timelines. | **IMPLEMENTED** (prototype scope) | `crates/nes-engine/src/compiler.rs`: `compile_song`, `Compiler::run`, `CompiledSong`, `CompilationRequest`, `CompileOptions`, `COMPILER_VERSION`; immutable `Timeline` in `crates/nes-engine/src/timeline.rs` (`ApuOperation`, `DmcMemoryImage`). | Executed: `cargo test -p nes-engine --locked` — `compiles_all_entity_song_with_dmc_and_reused_patterns`, `custom_refresh_song_compiles_with_requested_rate`, `missing_dmc_asset_is_a_typed_compile_error` passed. | `CompilationRequest`/`CompilationIdentity` diverge from the proposed docs/16 contract (no injected `DriverProfile`, `EffectExecutionRegistry`, `CompiledMetadata`, or driver provenance fields); effect timeline is a hardcoded four-effect subset. The compiler itself is provisional, not the frozen consumer contract. |
| T2 | Connect note/instrument/volume/effect semantics, grooves, loops and seek checkpoints. | **PARTIAL** | Notes, pulse/triangle/noise/DMC parameters, volume, grooves (`ticks_per_row`), instrument volume/duty/arpeggio/pitch macros, order/section/song loop scopes: `compiler.rs` (`compile_row`, `compile_note`, `compile_volume`, `apply_macros`, `apply_pitch_macro`, `select_loop`). Seek/checkpoint: `crates/nes-engine/src/context.rs` (`TimelineContext::seek_with_policy`, `SeekPolicy::{ResetVoices, ReplayFromStart}`, `TimelineContext::checkpoint`, `restore_checkpoint`, `TimelineCheckpoint`). | Executed: `replay_seek_reconstructs_play_through_state`, `checkpoint_restore_resumes_exactly`, `pause_play_stop_and_seek_update_transport_state`, `loops_repeat_operations_while_apu_state_continues`, `macro_value_clamps_loops_and_uses_release_point` passed. | Effects are hardcoded (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set` in `Compiler::apply_effects`), not an engine `EffectExecutionRegistry`; unknown effects fail closed. Groove phase is derived in-row only via a continuous ordinal, with no explicit tempo-change support. Pattern-local loop scopes are not compiled; unreachable later sections are truncated after the selected loop end. Checkpoint is an in-memory clone, not a documented serialized/externally inspectable contract. |
| T3 | Implement snapshot identity/content hashes and generation-safe replacement. | **IMPLEMENTED** (provisional identity scope) | `CompilationIdentity` and `identity_hash` in `compiler.rs`; `Timeline::content_hash` in `timeline.rs`; `TimelineIdentity`, `PreparedRealtimeContext`, `EngineContextFactory`/`TimelineContextFactory` in `context.rs`; `ReplacementPermit`, `ReplaceError`, `replace_context`/`reserve_replacement`/`cancel_replacement` in `crates/nes-engine/src/controller.rs` and `crates/nes-audio-output/src/controller.rs`. | Executed: `replacement_reservation_is_generation_safe` (mock), `replacement_swaps_context_and_returns_old_to_reclamation`, `cancelled_replacement_is_retired_without_swapping`, `retirement_overflow_defers_drop_until_control_reclaims` (CPAL shared-callback unit tests) passed; compiler/public-consumer tests confirm repeatable identity/timeline hash. | `CompilationIdentity` stores `driver: DriverRef` but hashes only revision, song, region, refresh, and timeline hash — not driver-profile content, effect-registry version, or provenance; docs/16 and the M1 review explicitly warn it is not a target/parity/export cache key. No serialized/checkpoint content hash exists beyond timeline hash. |
| T4 | Implement playback commands/events and real/mock `PlaybackController` parity. | **PARTIAL** | Trait and types: `controller.rs` (`PlaybackController`, `PlaybackCommand`, `EngineEvent`, `PlaybackUiState`, `SubmitError`, `ReserveError`, `CancelOutcome`, `TransportState`, `MockPlaybackController`). CPAL adapter: `nes-audio-output/src/controller.rs` (`CpalPlaybackController`, bounded `rtrb` queues, replacement/retirement queues, `ControllerShared::process`, `flush_retirement`). | Executed: mock tests `commands_are_bounded_recorded_and_reported`, `replacement_reservation_is_generation_safe`, `cancellation_clears_the_pending_reservation`, `injected_events_are_drained`, `prepared_context_can_be_stepped_through_the_mock_boundary`; output test `cpal_controller_fails_closed_for_unknown_device` passed. | No test compares mock and CPAL controller behaviour for parity; no real CPAL device playback, device-loss/xrun recovery, or latency evidence; replacement/retirement queue-saturation behaviour beyond deferred retirement is untested; `PlaybackCommand` lacks proposed preview/monitor commands; `MockPlaybackController` lacks the docs/16 deterministic manual `advance_row()`; deferred retirement keeps the old context callback-owned until space exists (documented residual RT risk). |
| T5 | Establish strict direct-engine vs target-driver fixture format and initial comparison. | **PARTIAL** (scaffold only) | `crates/nes-engine/src/parity.rs`: `compare_traces`, `TraceParity`, `ParityStatus::{MissingTarget, Match, Diverged}`. | Executed: `missing_target_never_claims_parity`, `matching_and_diverging_targets_are_explicit` passed. | No target-driver encoding, no strict target-trace fixture format/corpus, no exported-driver trace, and no `DriverProfile`/ABI mapping. `compare_traces` is only called from its unit tests; callers pass no target trace today. No parity claim is made. |
| T6 | Add headless public-API example that builds, validates, plays/renders, saves and reloads a song. | **PARTIAL** | `crates/nes-engine/tests/public_consumer.rs`: integration test using only `nes_domain`/`nes_engine` public APIs; builds/validates, saves/reloads via `ProjectStore`, compiles with `compile_song`, renders with `render_offline`. | Executed: `consumer_builds_validates_renders_saves_and_reloads_a_song` passed. | No `examples/` target or runnable example exists under `crates/`; the test renders offline but does not exercise a `PlaybackController` "play" path; it filters out custom effects from the fixture before compiling. |

### 2.2 Mandatory Milestone 3 acceptance criteria

| # | Acceptance criterion | Status | Evidence | Gaps |
|---|---|---|---|---|
| A1 | Public external-consumer test uses no private types. | **IMPLEMENTED** | `crates/nes-engine/tests/public_consumer.rs` imports only public items (`nes_domain::{LoadSource, MemoryProjectStore, Project, ProjectStore, SaveTarget, SongId, validate_integrity}`, `nes_engine::{CompilationRequest, CompileOptions, RenderRequest, RenderingMode, compile_song, render_offline}`). Because it is an integration test crate, it cannot access private items. | It is an in-repo integration test, not an independent third-party crate; it does not use the playback controller. Verified passing. |
| A2 | Reused patterns/instruments/DMC and all initial strict effects compile correctly. | **PARTIAL** | Fixture `crates/nes-domain/tests/fixtures/all_entities_v2.json` reuses patterns 4/6/8 across orders, uses instruments, DMC sample 60 with NTSC/PAL variants and placements, loops, and effects `pitch.slide_up`, `pitch.slide_down`, `pitch.bend` (plus custom effects filtered by the test). `compiler.rs` handles those three plus `volume.set`. Test `compiles_all_entity_song_with_dmc_and_reused_patterns` compiles twice, checks identity/hash equality, non-empty operations, DMC memory presence, duration, region/song, and renders non-zero PCM. | The fixture test filters custom effects out and does not assert register semantics for individual effects, macros, groove timing, DMC address/length writes, or loop range. `volume.set` is not present in the fixture and has no integration test. "Correctly" is only partially evidenced (compile succeeds/deterministic), not instrumented against expected operations. |
| A3 | Snapshot replacement/retirement passes allocation/queue-saturation tests. | **PARTIAL** | `steady_state_stepping_reports_zero_allocations` measures only steady-state timeline stepping (`nes-engine/tests/engine.rs`); `steady_state_device_conversion_allocates_nothing` covers format conversion only. Queue saturation is tested for mock commands (`commands_are_bounded_recorded_and_reported`); retirement overflow deferral is tested at shared-callback unit level (`retirement_overflow_defers_drop_until_control_reclaims`). | No allocation-counter test covers `replace_context`/retirement handoff, and no queue-saturation test covers the CPAL replacement queue or the mock replacement path under repeated replacements. The existing retirement-overflow test proves deferral, not bounded allocation or permanent non-RT reclamation under saturation. |
| A4 | Direct/exported semantic gaps have explicit fixtures and owners; no hidden parity claim. | **PARTIAL** | No hidden parity claim: `compare_traces` returns `MissingTarget`; `phase-3-domain-engine-integration.md` §1.4 and §3 list semantic gaps; `docs/16-api-contracts.md` carries explicit limitation notes; README says target-driver work remains open. | No fixture files exist for direct/exported semantic gaps and no named owners are recorded for them. Only prose limitations exist; the required explicit gap fixtures/owner assignments are missing. |

### 2.3 Deliverable

| Deliverable item | Status | Evidence | Gaps |
|---|---|---|---|
| Working composition engine accessible only through documented Rust APIs. | **PARTIAL** | `nes-engine` exports compiler/context/controller/parity/render APIs (`src/lib.rs`); headless; no GUI dependency; `public_consumer.rs` passes using public API. | The exported compiler contract does not match the documented proposed docs/16 API (`CompilationRequest`/`CompilationIdentity`/`CompiledSong` omissions); it is provisional; no example; real-device path unproven. |
| GUI can use real or mock controller interchangeably. | **PARTIAL** | Both `MockPlaybackController` (`nes-engine`) and `CpalPlaybackController` (`nes-audio-output`) implement `PlaybackController`; the trait is GUI-free and `Send + Sync`. | No parity test between the two implementations and no GUI binding. `crates/chipcomposer-gui` has dependencies only on `nes-domain`/`nes-hardware` and contains no `PlaybackController`/engine references; GUI integration is planned for Phase 4. |
| Domain revision → compiled snapshot → register trace is deterministic. | **IMPLEMENTED** (within prototype scope) | `CompilationIdentity` includes `project_revision`; `Timeline::content_hash`; `render_offline` returns `trace_hash = timeline.content_hash()`; tests compare identity/hash across repeated compiles and after save/reload (`compiler.rs`, `public_consumer.rs`); engine golden test reproduces the APU fixture PCM. | Deterministic only for local own-goldens and current compiler; no external/reference determinism or target-driver comparison. |

## 3. Previously implemented work

### 3.1 Already implemented and reusable by M3

- **Phase 2B engine foundations** (commit `5ab9cb0`, 2026-12-03):
  `crates/nes-engine/src/timeline.rs` (`Timeline`, `TimelineBuilder`,
  `ApuOperation`, `DmcMemoryImage`), `context.rs` (`TimelineContext`,
  `EngineContext`, block-invariant stepping, loop handling), `command.rs`
  (bounded `CommandQueue`, `TransportCommand`), `render.rs` (`render_offline`,
  `render_to_sink`), and the CPAL adapter/format converter in
  `crates/nes-audio-output/`. M3 builds directly on these.
- **Phase 3 prototype slices** (commits `d189f5a`, `bd7d3dc`, `66fdce3`,
  `2ecff58`, `523830c`, all 2026-12-03):
  - `nes-engine/src/compiler.rs` — domain→timeline compiler, macros, DMC
    memory image, loop selection, `CompilationIdentity`.
  - `nes-engine/src/controller.rs` — mock playback controller contract and
    generation-safe replacement bookkeeping.
  - `nes-engine/src/parity.rs` — trace parity comparison scaffold.
  - `nes-engine/src/context.rs` — replay seek and full `TimelineCheckpoint`.
  - `nes-audio-output/src/controller.rs` — CPAL-backed controller with bounded
    `rtrb` queues and deferred retirement.
- **Phase 3 tests**: `nes-engine/tests/{compiler,controller,engine,engine_golden,public_consumer}.rs`
  and unit tests in `compiler.rs`, `parity.rs`, `timeline.rs`,
  `nes-audio-output/src/controller.rs`, `format.rs`.
- **Supporting Phase 1 domain work** (already accepted M1): all-entity v2
  fixture, `ProjectStore`, `validate_integrity`, `EffectRegistry`
  (`with_provisional_builtins` four effects), driver profile types, macros and
  loop data model.

### 3.2 Implementation versus planning

- Counted as implementation: source modules above and their passing tests.
- Not counted as implementation: `docs/implementation/phase-3-domain-engine-integration.md`,
  `docs/16-api-contracts.md` proposed API blocks, `docs/13-development-roadmap.md`
  tasks, and README status prose. The phase-3 report accurately describes the
  code and its limitations but does not itself satisfy acceptance.
- `nes-engine/tests/m2_representative_composition*.rs` and the M2 fixtures are
  prior M2 regression evidence exercised by `cargo test -p nes-engine`; they are
  not M3 completion evidence.

### 3.3 Timing relative to specialized-agent adoption

- The Phase 3 implementation commits (`d189f5a` … `523830c`) are dated
  2026-12-03, immediately after commit `e72d527` ("agents and subagents
  created", 2026-12-03). All commits share the same human author identity; no
  commit or report records which agent (if any) executed them.
- The operational multi-agent audit workflow followed later: agent permission
  changes 2026-12-04 (`1caa03d`, `4c53672`), Milestone 1 audit commits
  2026-12-04/06 (`b4c81f3`, `2dc68be`, `52e27df`), M2 remediation 2026-12-22
  (`e33c6fc`), and Beta GUI 2026-12-26 (`d7a2bcb`, `eba63dd`).
- The first documented review of the Phase 3 code is the 2026-12-04 M1 freeze
  review (`docs/implementation/milestone-1-remediation/05-owner-freeze-review.md`
  F-09), which classified its divergence as provisional and outside the M1
  inventory. The only later code edit to M3 files was in `b4c81f3`
  (2026-12-04), and it changed only comments in `compiler.rs`. The M2 work
  (`e33c6fc`) did not modify `nes-engine` or `nes-audio-output`.
- Therefore the implementation evidence supports classifying the M3 prototype as
  **pre-audit-workflow work**, not as work produced or independently verified by
  the later specialized-agent process. This is an inference from commit order
  and file diffs, not from agent-session records.

### 3.4 Beta GUI overlap assessment

- `crates/chipcomposer-gui/Cargo.toml` depends only on `nes-domain`,
  `nes-hardware`, `eframe`, `egui_dock`, `serde`, and `serde_json` (dev:
  `egui_kittest`, `tempfile`, `zip`, `sha2`, `hex`).
- Repository grep over `crates/chipcomposer-gui` finds no references to
  `nes_engine`, `compile_song`, `CompiledSong`, `PlaybackController`,
  `PlaybackCommand`, or playback state.
- `crates/chipcomposer-gui/src/lib.rs` states that the GUI does not compile,
  render, or play audio. `beta-gui-framework-spike-report.md` §1 similarly
  records M3 as "not started or extended".
- Overlap with M3 is limited to consuming the already-accepted domain session
  and persistence APIs. The Beta work satisfies **no** M3 task or acceptance
  criterion.

## 4. Missing or incomplete work

Actual gaps against the original Phase 3 roadmap scope:

1. **Driver/effect contract integration (T1/T2, docs/16 divergence):**
   `compile_song` does not accept an injected `DriverProfile` or
   `EffectExecutionRegistry`; `CompilationIdentity` lacks effect-registry
   version and driver provenance fields; effect execution is a hardcoded
   four-effect subset rather than registry-driven. Effect semantics remain
   provisional; unknown effects fail closed. (Cannot be settled by this audit;
   owner/Architect decisions remain open.)
2. **Target-driver parity and fixtures (T5/A4):** No target-driver encoding, no
   strict direct-vs-exported fixture format or corpus, no exported trace, and no
   named owners/per-fixture records for semantic gaps. Only the in-memory
   `compare_traces` scaffold exists.
3. **Real/mock controller parity and recovery (T4):** No mock-vs-CPAL
   behavioural parity test; no executed real-device playback, device-loss/xrun
   recovery, or latency evidence; no replacement-queue saturation coverage.
4. **Snapshot replacement/retirement verification (A3):** No allocation-counter
   or queue-saturation test covering the replacement/retirement path; deferred
   retirement retains callback ownership until control-thread reclamation, a
   documented residual RT risk.
5. **Headless public-API example (T6):** No runnable `examples/` target; the
   public consumer test does not exercise playback commands or controller
   usage, and filters custom effects before compiling.
6. **Compiler correctness assertions (A2):** `volume.set` has no integration
   test; effect/macro/groove/loop/DMC register-write outcomes are not asserted;
   pattern reuse is present in the fixture but not specifically asserted.
7. **Loop scope limitation (T2):** Pattern-local loop scopes are not compiled;
   sections after a selected loop end are truncated.

Explicitly **not** gaps invented by this audit: Phase 4 GUI wiring, MIDI, piano
roll, export, DMC sample-management UI, and production APU selection are later
phases or separate gates.

## 5. Verification

Checks actually executed during this audit (2026-12-26, from repository root):

| Command | Result |
|---|---|
| `git status --porcelain=v1 -uall` | Clean working tree; no staged, unstaged, or untracked non-ignored files at audit start (only ignored `target/` and `verification/m2-rsemu-dmc/target/`). |
| `git branch -a`, `git tag`, `git log --oneline -30`, `git log --reverse --format='%h %ad %s' --date=short` | Single branch `main` plus `origin/main`; no tags; Phase 3 commits present 2026-12-03 as listed in §3. |
| `git log --format='%h %ad %s' --date=short -- crates/nes-engine crates/nes-audio-output` | Confirms M3 crate history (`5ab9cb0` … `523830c`) and only comment-only later edit `b4c81f3`. |
| `cargo test -p nes-engine --locked --no-fail-fast` | **29 passed, 0 failed.** (6 unit, 3 compiler, 5 controller, 11 engine, 1 engine_golden, 1 m2 v1, 1 m2 v2, 1 public_consumer.) |
| `cargo test -p nes-audio-output --locked --no-fail-fast` | **13 passed, 0 failed.** (6 unit incl. controller replacement/retirement tests, 7 output integration tests.) |
| Repository/file inspection (`Cargo.toml`, crate manifests, source and test files, fixture inspection, grep for controller/compiler/parity references) | Confirmed fixtures, dependency boundaries, absent `examples/` targets, no GUI engine references, and test assertions documented above. |

Checks **not** executed (and therefore not reported as passed):

- Full `cargo test --workspace` (known pre-existing M2 exact rsemu DMC comparator
  failure recorded in the M2 remediation; not rerun here).
- `cargo fmt`, `cargo clippy`, `cargo doc`, `cargo deny`, and any real CPAL
  device test (no device/audio path exercised).
- No tests were added or modified, and no runtime behaviour was altered.

Existing tests merely found in the repository but not re-executed here include
the M1 `nes-domain` suite and the Beta GUI `chipcomposer-gui` suite; their
statuses are taken only from their existing records, not re-certified by this
audit.

## 6. Recommended continuation point

Governance first: per `docs/13-development-roadmap.md` §4 and
`docs/implementation/README.md`, do not start or extend M3 until Milestone 2
owner acceptance is recorded.

After that gate and authorization, the smallest meaningful next step that
advances M3 without redoing the existing compiler/controller work is:

1. **Close acceptance criterion A3 with focused evidence only:** add
   allocation-counter and replacement/retirement queue-saturation tests around
   the existing `MockPlaybackController` and `ControllerShared`/CPAL replacement
   path (no public contract change, no driver decision required).
2. Immediately alongside it, add the missing compiler evidence for A2:
   explicit strict-effect register assertions for all four provisional builtin
   effects including `volume.set`, plus loop-range/macro/DMC assertions against
   the existing all-entity fixture.

Do not begin `DriverProfile`/`EffectExecutionRegistry` contract changes,
target-driver encoding, or parity fixtures until the owner/Architect
dispositions for the provisional driver/effect contract are recorded; those
items remain the largest open M3 implementation gaps after the above.
