# Mandatory Milestone 3 — Independent QA Verification

- **Verification date:** 2026-12-27
- **Repository state verified:** `HEAD = 7dab764610bd94b03c786802f7a1d481696b2e14fc1dd99697ef93fe8d3f5cff`
  ("milestone 2 closed"), clean working tree. M3 implementation commit under
  review: `90fbfa7` ("M3 completed", 2026-12-26); subsequent commits implement
  the M2 acceptance/remediation work recorded separately in
  [`milestone-2-acceptance.md`](milestone-2-acceptance.md).
- **Scope:** Focused, bounded independent QA verification of Mandatory Milestone
  3 acceptance criteria **A1–A4** (`docs/13-development-roadmap.md` §5), via
  inspection of existing implementation/evidence and independent reproduction of
  the M3 validation commands. This is not a new general audit, not an
  implementation task, and it does not reopen M1 or M2.
- **Boundaries kept:** No production code, tests, fixtures, reference artifacts,
  ADRs, or existing milestone status/acceptance documents were modified. Only
  this new report was created. Nothing was staged, committed, or pushed.
- **No physical-hardware or export-parity claim:** this report verifies
  deterministic in-repo software evidence only. It does not claim physical NES,
  analog/DAC, physical CPAL-device, or target-driver/export parity.

## 1. Evidence inspected

### 1.1 Acceptance contract and reports

- `docs/13-development-roadmap.md` §5 (lines 303–323): Phase 3 tasks,
  Mandatory Milestone 3 deliverable, authoritative acceptance criteria A1–A4.
- `docs/implementation/milestone-3-completion.md` (submitted 2026-12-26):
  implementation claims, A1–A4 self-assessment, commands, limitations.
- `docs/implementation/milestone-3-recovery-audit.md` (historical pre-M3
  implementation audit, PARTIALLY IMPLEMENTED baseline).
- `docs/implementation/phase-3-domain-engine-integration.md` (historical Phase 3
  prototype record with 2026-12-26 update).
- `docs/implementation/milestone-2-acceptance.md` (M2 formally ACCEPTED
  2026-12-27; status boundary reference only; not re-audited).
- `docs/implementation/README.md` (milestone status rows, recorded decisions,
  gates).
- `docs/16-api-contracts.md` §§5–8 and §11 (proposed public contracts and
  pre-freeze notes — reviewed for consistency, see §5).
- `AGENTS.md` (project verification/acceptance/limitation rules).

### 1.2 Implementation and tests inspected

- `crates/nes-engine/tests/public_consumer.rs` (A1)
- `crates/nes-engine/examples/play_song.rs` (headless public-API example)
- `crates/nes-engine/tests/compiler.rs`, `tests/common/mod.rs`,
  `tests/fixtures/m3/strict_project.json` (A2)
- `crates/nes-engine/tests/controller.rs`, `tests/engine.rs` (A3 / loop & seek
  semantics)
- `crates/nes-engine/tests/semantic_gap.rs`,
  `tests/fixtures/m3/semantic_gap_corpus.json` (A4)
- `crates/nes-engine/src/{compiler.rs, effect.rs, controller.rs, context.rs,
  timeline.rs, parity.rs, lib.rs}`
- `crates/nes-audio-output/src/{controller.rs, controller_c4_tests.rs,
  test_alloc.rs, test_workloads.rs, lib.rs}` and
  `crates/nes-audio-output/Cargo.toml`
- Domain fixture `crates/nes-domain/tests/fixtures/all_entities_v2.json`
  (compared to confirm the M3 strict fixture is derived without modifying the
  domain fixture; `git show --stat 90fbfa7` confirms the domain fixture was not
  touched in the M3 commit).

### 1.3 Provenance observation on A3 test harness

The M3 commit `90fbfa7` added `controller.rs` `m3_tests` including
`callback_replacement_and_retirement_allocate_nothing` (at that commit it
asserted only `allocation_counter` `count_total == 0`) and added the
`allocation-counter` dev-dependency usage. The deeper zero-allocation **and**
zero-deallocation replacement/retirement/command/queue-saturation suite in
`crates/nes-audio-output/src/controller_c4_tests.rs` plus the
`test_alloc.rs`/`test_workloads.rs` helpers was added by the subsequent M2
Criterion 4 commit `1482db1` ("M2 Crietrion 4 pass"). At the verified `HEAD`
both suites are present, compile, and pass (including release mode), and the
`controller.rs` allocation test now asserts allocations and deallocations
through `test_alloc::measure_clean`. No functional gap was found in the A3
coverage at `HEAD`; the provenance is recorded so the completion report's
general description of "nes-audio-output tests" is not misread as all tests
existing in the M3 commit itself.

## 2. Commands executed and exact results

All commands were run from the repository root
`/home/ovidio/Projects/chipcomposer` against `HEAD = 7dab764`.

Toolchain note (same environment limitation recorded by M2 acceptance):
`rust-toolchain.toml` pins channel `1.100.1`, which is unavailable on this host;
`rustc 1.101.0 (4fe83d837 2026-12-22) (Arch Linux rust 1:1.101.0-1)` and
`cargo 1.101.0 (6b5fa4792 2026-12-16)` were used. `--locked` was used
throughout.

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `cargo test -p nes-engine -p nes-audio-output --locked --no-fail-fast` | 0 | **117 passed, 0 failed, 5 ignored** (debug). Per target: `nes-audio-output` lib 35; `c4_seek` 7; `c4_workloads` 3; `hardware` 0 passed / 2 ignored (host-dependent hardware tests); `output` 8; `nes-engine` lib 8; `compiler` 13; `controller` 10; `engine` 13; `engine_golden` 1; `m2_criterion5_composition_coverage` 7; `m2_criterion5_reference` 8 passed / 1 ignored (regeneration helper); `m2_representative_composition` 1 passed / 1 ignored; `m2_representative_composition_v2` 1 passed / 1 ignored; `public_consumer` 1; `semantic_gap` 1; doc-tests 0. |
| 2 | `cargo test --release -p nes-engine -p nes-audio-output --locked --no-fail-fast` | 0 | **117 passed, 0 failed, 5 ignored** (release), identical target breakdown; all real-time/allocation, replacement/queue, parity, compiler, fixture, public-consumer, and semantic-gap tests passed. |
| 3 | `cargo run -p nes-engine --example play_song --locked` | 0 | Ran example and produced: `project: All Entities (validated, saved, reloaded)`; `compiled: song=2 region=ntsc duration_cycles=4205965 operations=633 loop=Some((1193181, 2416193))`; `identity: content_hash=02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80 driver_profile_version=1 effect_registry_version=1`; `controller: snapshot_installed=true generation=1`; `playback: frames=2048 nonzero_frames=2048 position_cycle=83116`; `controller: queued_commands=2 installed_events=1 transport=Paused`; `render: frames=2048 trace_hash=65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1 matches_playback=true`; `queue_saturation: second_submit=Err(Full)`. |
| 4 | `cargo fmt --all -- --check` | 0 | Passed (no formatting diffs). |
| 5 | `cargo check --workspace --locked` | 0 | Passed. |
| 6 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | Passed (no warnings/errors). |
| 7 | `cargo test --workspace --locked --no-fail-fast` (additional, to reconcile the M2 comparator note) | 0 | **416 passed, 0 failed, 6 ignored** at `HEAD`. |

### 2.1 Reconciliation of the M3 completion report's workspace result

`milestone-3-completion.md` §3 recorded at 2026-12-26: `350 passed, 1 failed,
1 ignored`, with the only failure being the pre-existing unrelated M2 exact
rsemu DMC comparator
(`nes-apu --test m2_rsemu_dmc_reference::chipcomposer_dmc_output_status_and_request_trace_matches_rsemu_reference`).
At the verified `HEAD` (after the M2 Criterion 2/4/5 and M2 closure commits),
the full workspace command above reports **416 passed, 0 failed, 6 ignored**,
matching `milestone-2-acceptance.md`. The historical failure is not present at
`HEAD` and was not an M3-scope failure; it was not modified or re-audited here.
The M3 completion report's statement that M2 remained BLOCKED/not accepted is
also historically superseded by M2 acceptance on 2026-12-27; this report treats
M2 status as accepted per `milestone-2-acceptance.md` and does not reopen it.

## 3. Criterion-by-criterion verdict (authoritative roadmap §5)

### A1 — Public external-consumer test uses no private types

**Verdict: PASS.**

- `crates/nes-engine/tests/public_consumer.rs` is an integration-test crate
  compiled as an external consumer of `nes_engine`/`nes_domain`/`nes_hardware`,
  so it cannot name private items. It imports only root public re-exports
  (`public_consumer.rs:11-21`); it does not import the test helper `common`
  module and uses no `nes_engine::<private-module>` paths.
- The test exercises the full consumer workflow (`public_consumer.rs:64-186`):
  - deserialize and `validate_integrity` of the M3 strict fixture, with DMC
    asset bytes (`:65-67`, `:25-31`);
  - project store save / package / reload round-trip (`:69-73`);
  - `compile_song` with injected `DriverProfile` and
    `EffectExecutionRegistry` (`:75-87`);
  - `MockPlaybackController` public contract: replacement reservation (including
    `ReserveError::Busy` on second reservation), `replace_context`, coalesced
    `latest_state().identity`, `Play/Pause/Seek/Stop` commands, and
    `SnapshotInstalled` event drain (`:89-125`);
  - `render_offline` PCM length/non-zero and `trace_hash ==
    timeline.content_hash()` (`:127-141`);
  - manual stepping through `TimelineContextFactory` +
    `CommandQueue::push(Pause)` + `process_mono_frames` (`:143-160`);
  - save/reload and deterministic recompilation equality of `identity()` and
    timeline `content_hash()` (`:162-185`).
- `crates/nes-engine/examples/play_song.rs` is a runnable public-API example
  using only root public imports (`play_song.rs:11-23`) and exercises build,
  validate, save/reload, compile, mock controller install/commands, frame
  stepping, deterministic offline render matching playback, and explicit
  `Err(Full)` queue saturation. Command #3 succeeded with the expected output.
- No private type or private field appears in the test assertions; the fixture
  string is a local test resource, not a private type.

### A2 — Reused patterns/instruments/DMC and all initial strict effects compile correctly

**Verdict: PASS.**

The strict fixture (`crates/nes-engine/tests/fixtures/m3/strict_project.json`)
contains reused patterns 4–8 across Main order0 (16 rows), Main order1 (8 rows)
and Tail (4 rows); instruments 40–44 (pulse with macros, triangle, noise, DMC,
pulse sequence); DMC sample 60 with NTSC/PAL variants and placements; groove
`[6,4,5]`; song/section/order loops; the four strict effects
(`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`); and a Tail
section after the order-loop boundary. The domain fixture was not modified.

Verified register/cycle-level assertions:

- **Reused patterns / arrangement:** `compiler.rs:74-135`
  (`compiles_strict_fixture_with_dmc_reused_patterns_and_tail`) asserts exact
  pulse-1 sweep trigger cycles at row ordinals 0, 8, 16, 24 across all reuse
  sites, deterministic identity/metadata/content hash, DMC memory presence, and
  the explicit `COMPILER-VOLUME-DRIVER-OFFSET` diagnostic.
  `semantic_gap.rs:552-602` additionally asserts pattern-4 row0 triggers at
  ordinals `[0,16,24]`, row8 present in order0, excluded from the 8-row order1,
  and order1 `row_count == 8`.
- **Instruments and macros/release:** `compiler.rs:257-337`
  (`macros_compile_volume_duty_arpeggio_pitch_and_release`) asserts tick-by-tick
  pulse-2 control values `[0xBF,0x7F,0xB8,0x78,0xB0,0x70]` and target note
  timers `[64,68,71,70,70,70]` for volume/duty/arpeggio/pitch sequences,
  preservation of instrument length bits (`value & 0xF8 == 0x18` on every
  `0x4007` write), and release-point application (arpeggio release step 1 → +4;
  volume release step 2 → `0xB0`). `semantic_gap.rs:456-529` re-executes the
  macro/release expectations.
- **Groove:** `compiler.rs:339-364` asserts absolute row-ordinal timing for
  pulse-2 triggers at ordinals `[0,24]` and the `[6,4,5]` indexing across the
  order/section boundary (row 16 → ticks 4, row17−row16 = 4);
  `semantic_gap.rs:531-550` re-derives the same expected cycles.
- **DMC sample/memory/register writes:** `compiler.rs:461-483` asserts immutable
  memory base `0xC000`, 17 bytes all `0xAA`, exact writes at row0:
  `0x4010=0x43` (looped + rate 3), `0x4011=0x40` (initial output 64),
  `0x4012=0x00` (address register), `0x4013=0x01` (length register),
  `0x4015=[0x0F,0x0F,0x1F]`, and DMC `cut` at row8 clearing `$4015` to `0x0F`.
  `semantic_gap.rs:698-728` re-executes DMC memory/register expectations.
- **All four strict effects with Immediate vs Sustained timing:**
  - `pitch.slide_up`, `pitch.slide_down`, `pitch.bend` are `Sustained`
    (`effect.rs:74-108`). `compiler.rs:137-255`
    (`strict_effects_compile_to_expected_register_writes`) asserts pulse-1
    tick-0 writes for base+1, base, and base−4 (proving each of the three
    effects wrote a timer), triangle sustained `+1` timer step per tick over
    6 ticks, and an isolated pulse-1 run reaching `base − 4*(tick+1)` for
    6 ticks while row8 `volume.set(9)` writes control `0x59`.
    `semantic_gap.rs:387-427` re-executes the sustained pitch checks.
  - `volume.set` is `Immediate` (`effect.rs:109-119`). `compiler.rs:147-183`
    asserts pulse-2 row4 control `0x53` occurs exactly once on the row-4 trigger
    cycle and does not repeat on row-4 ticks 1–3; noise row4 control `0x36`
    occurs once. `semantic_gap.rs:429-454` asserts the same and that neither
    `0x4004` nor `0x400C` is written on row-4 tick 1.
  - Implementation is descriptor-driven in `apply_effects`
    (`compiler.rs:935-1034`); `Immediate`/`OneShot` skip non-first ticks while
    `Sustained` executes per tick (`:964-967`). Unknown effects, operand/shape
    mismatch, channel mismatch, missing effect instrument, and driver
    validation/capability errors fail closed with typed errors
    (`compiler.rs:520-645`).
- **Timer high / length-bit preservation and triangle register fix:**
  `compiler.rs:485-517` asserts every pulse-1 `0x4003` write keeps
  `& 0xF8 == 0x18`, every triangle `0x400B` write keeps `& 0xF8 == 0x08`, and no
  write targets `0x400D` (the earlier incorrect noise-register target).
- **Loop scopes and preserved tail:** `compiler.rs:366-459`
  (`loop_scopes_compile_correctly_and_preserve_sections_beyond_boundary`)
  asserts Order scope precedence `[row8,row16)` on the combined fixture,
  full `duration_cycles()` through row28, preserved operations after the loop
  boundary and in the Tail section, distinct looped vs unlooped renders, plus
  individually compiled Section (`[row4,row24)`) and Song (`[0,full_end)`)
  scopes. `select_loop` implements `Order > Section > Song` precedence
  (`compiler.rs:1403-1446`); the builder no longer truncates the timeline
  (`timeline.rs:199-238`), and `context.rs` restricts loop playback to
  `[start,end)` while keeping the tail reachable when looping is disabled.
  `engine.rs:361-414` independently proves a timeline with a preserved tail
  renders identically to a truncated timeline while looping and differs when
  looping is disabled. `semantic_gap.rs:604-696` re-executes order/section/song
  scope checks and precedence.
- **Deterministic domain revision → compiled snapshot → register trace:**
  identity includes revision/compiler/effect-registry version+hash/driver
  profile version+hash/optional driver source+binary hashes (`None`)/timeline
  hash (`compiler.rs:459-493, 1292-1368`); `compiler.rs:647-720` asserts
  driver-profile hash/version changes alter identity content hash without
  altering the timeline hash, registry version/hash changes alter identity, and
  driver source/binary hashes are `None` (not fabricated).

Minor evidence-depth observations (do not negate A2; see §4.4): the DMC
alignment/overlap/length negative validation paths (`DmcEncoding`,
`DmcOverlap`, `DmcPlacementMissing`, `DmcVariantMissing`) are implemented in
`compiler.rs:1165-1250` but have no dedicated M3 test; no built-in effect uses
`EffectTiming::OneShot`, so the OneShot branch is not separately fixture-tested;
noise note-period/length register values (`0x400E`/`0x400F`) are not directly
asserted in the M3 tests (noise control `0x400C` is).

### A3 — Snapshot replacement/retirement passes allocation/queue-saturation tests

**Verdict: PASS.**

At `HEAD`, allocation/deallocation and queue-saturation coverage is present in
both `nes-engine` integration tests and the actual
`ControllerShared`/callback path and passes in debug and release:

- **Allocation-counter coverage of the replacement/retirement path:**
  - `crates/nes-audio-output/src/controller.rs:1531-1599`
    (`callback_replacement_and_retirement_allocate_nothing`, M3 commit): using
    `test_alloc::measure_clean` over 32 callback iterations after queueing a
    replacement with a pre-saturated retirement queue, asserts zero heap
    allocations **and** zero deallocations, `drops == 0` inside callbacks,
    `deferred_retirement.is_some()`, then control-thread reclamation followed by
    deferred drain with `drops == 1`.
  - `controller_c4_tests.rs:396-466`
    (`repeated_replacement_deferred_retirement_zero_alloc_and_dealloc`): six
    generations with retirement capacity 1; each install and deferred flush is
    measured zero-alloc/zero-dealloc; drops never occur in callbacks and equal
    the generation count only after control-thread `retirements.pop()`/drop.
  - `controller_c4_tests.rs:468-519`
    (`retirement_queue_saturation_zero_alloc_and_dealloc_no_callback_drop`):
    pre-saturated single-slot retirement queue; install and blocked flush
    measured zero-alloc/zero-dealloc with no callback drop; unblocked flush
    measured; old active context dropped only off-callback.
  - `controller_c4_tests.rs:521-561` (cancelled replacement zero-alloc/dealloc
    deferral); `:563-621` (replacement queue saturation zero-alloc/dealloc and
    ownership-return/retry); `:623-712` (cancelled-generation watermark blocks
    older cancelled installs; measured callbacks); `:714-770` (callback event
    ring saturation bounded/alloc-free with dropped count/QueueOverflow);
    `:179-257`, `:259-331`, `:333-394` (representative/stress workloads,
    command drain including queue saturation/overflow/recovery, No-DMC
    stop/seek measured zero-alloc/dealloc).
  - `test_alloc.rs:21-74` derives deallocations from
    `count_total - count_current` and asserts `count_total == 0`,
    `count_current == 0`, and zero bytes, so pure deallocation/dropping in the
    callback is caught.
- **Replacement queue saturation/full/recovery:**
  - `crates/nes-audio-output/src/controller.rs:1491-1529`
    (`replacement_queue_saturation_reports_full_and_recovers`, M3 commit):
    full replacement queue returns `ReplaceErrorKind::QueueFull` with the
    context and permit returned to the caller; callback drains the queued
    dummy; retrying the returned context/permit succeeds and updates identity
    and generation.
  - `controller_c4_tests.rs:564-621` repeats this with measured callbacks.
- **Command queue saturation/full/recovery:**
  - `controller.rs:1466-1489`
    (`command_queue_saturation_reports_full_and_recovers`): bounded command
    queue returns `SubmitError::Full`, increments `queue_overflow_count`, emits
    `QueueOverflow{dropped:1}` after drain, and recovers once the callback
    drains commands.
  - `controller_c4_tests.rs:259-331`: same plus measured zero-alloc/dealloc for
    drain and recovery.
  - `crates/nes-engine/tests/controller.rs:28-54, 179-201`: mock controller
    bounded command queue, overflow count/event, recovery, injected-full, and
    closed behavior.
- **Repeated generation-safe replacement and stale/cancel behavior:**
  - `nes-engine/tests/controller.rs:139-177`: mock repeated replacements
    advance generations 1..=5 with reservation cleared; stale permit after a
    newer reservation is rejected with `ReplaceErrorKind::StalePermit` and
    returns ownership; cancellation clears pending reservation; cancel after
    install reports `AlreadyInstalled` (`:223-233`).
  - `nes-audio-output/src/controller.rs:1240-1272` (eight repeated
    generation-safe swaps), `:1157-1180` (cancelled replacement retired without
    swapping), `:1274-1289` (control pending generation state), and
    `controller_c4_tests.rs:623-712` (cancelled-generation watermark).
- **Callback destruction avoidance:** `controller.rs:1182-1238`
  (`retirement_overflow_defers_drop_until_control_reclaims`) and the measured
  tests above assert `drops == 0` during install/flush callbacks and increments
  only on control-thread reclamation; `ControllerShared::process` holds
  deferred/pending contexts without dropping them when the retirement queue is
  full (`controller.rs:52-107`).

No A3 defect was found. The implementation bounds replacement/retirement to one
pending install plus one deferred retirement context and reclaims on the
control thread as tested; that residual capacity/latency policy is documented
and preserved in §5.

### A4 — Direct/exported semantic gaps have explicit fixtures and owners; no hidden parity claim

**Verdict: PASS.**

- Explicit fixture corpus:
  `crates/nes-engine/tests/fixtures/m3/semantic_gap_corpus.json`
  (`schema = chipcomposer.m3-semantic-gap-corpus.v1`) contains 12 explicit
  entries covering strict effects (sustained pitch + `volume.set`), instrument
  macros/release, groove timing, pattern reuse/truncation, order loop with
  preserved tail, section/song loop scopes/precedence, DMC memory/registers,
  hardware sweep, unknown/custom effect fail-closed rejection, nested loop-scope
  driver gap, and short-pattern truncation/active-channel continuation.
- Explicit provenance and assumptions: the corpus labels direct expectations as
  self-generated own deterministic goldens, "not independent validation", and
  states "No external target-driver trace, independent emulator result, or
  physical-device recording is available. None is fabricated or claimed"
  (`semantic_gap_corpus.json:3-9`); records hardware assumptions (`rp2a03`,
  `ntsc`, base APU only, reset model, clock, no-analog/console-revision
  uncertainty) (`:10-17`) and driver assumptions (injected provisional
  `test-driver` v1, FamiStudio 4.5.4 provisional/unapproved candidate, target
  encoder not implemented, `driver_source_hash`/`driver_binary_hash` `null`
  because provenance gate is open) (`:18-31`).
- Owners and dispositions: every entry has non-empty `semantic_difference.owner`
  (sequencing/export-driver/music-domain/hardware-research owners),
  `disposition`, `disposition_status` (one of
  `owner_recorded_provisional_direction`,
  `owner_authorized_m3_direct_implementation`, `pending_driver_gate`),
  `approval_basis`, and `intentional: true`; the test enforces all of these
  (`semantic_gap.rs:312-331`).
- Every exported target is explicitly missing/blocked and no parity is claimed:
  `semantic_gap.rs:273-311` asserts for every fixture
  `target_trace_status == "missing"`, `expected_compare_status ==
  "MissingTarget"`, `external_reference.is_none()`, and explicit
  missing/blocked/unverified/unapproved language; `:333-338` asserts
  `compare_traces(timeline, None)` returns `ParityStatus::MissingTarget` with
  `target_hash == None` and `first_difference == None`; the parity unit tests
  `crates/nes-engine/src/parity.rs:71-102` assert missing target never claims
  parity and matching/diverging targets are explicit.
- Fixtures are executable, not prose-only: `semantic_gap.rs:340-385` dispatches
  all 12 `direct_check` kinds to concrete direct register/timing/loop/DMC/
  error assertions and asserts every corpus fixture id was handled (no silently
  unexecuted entries).
- The strict fixture re-execution includes unknown/custom effect fail-closed
  rejection (`:743-799`) and notes that registering an engine descriptor is
  extensibility, "not a driver mapping claim".

No hidden parity claim or fabricated external reference was found.

## 4. Additional focused findings (non-blocking unless stated)

1. **No mandatory A1–A4 blocker found.** All four criteria are evidenced by
   current code and reproduced passing tests.
2. **Documentation/API-contract inconsistency (reported, not fixed):**
   `docs/16-api-contracts.md` carries a "Current implementation warning"
   (`:429-433`) and a "Pre-freeze implementation note (2026-12-04)"
   (`:437-448`) that are stale relative to `HEAD`:
   - the note says the compiler "does not yet accept the injected
     `DriverProfile`/`EffectExecutionRegistry`" and "still hardcodes the initial
     effect subset"; at `HEAD` `compile_song` accepts both
     (`compiler.rs:330-335`), dispatches through the registry
     (`compiler.rs:941-1034`), and includes `effect_registry_version`,
     `effect_registry_hash`, `driver_profile_version`, `driver_profile_hash`,
     `timeline_hash`, and optional driver source/binary hashes in
     `CompilationIdentity` (`compiler.rs:91-116`). The warning's remaining point
     (export provenance hashes are not populated) is still true and the fields
     are explicitly `None`.
   - Proposed snippets in `docs/16-api-contracts.md` §§5–7 diverge from the
     implemented prototype APIs: `compile_song` takes four arguments including
     `assets` (`compiler.rs:330-335`) vs three in docs; `CompiledSong` exposes
     accessors over private fields (`compiler.rs:143-193`) vs documented
     `pub identity`/`pub metadata`; `CompilationIdentity` field set/types differ
     (extra hashes and `Option<[u8; 32]>` source/binary hashes vs non-optional);
     `RenderRequest`/`render_offline` (`render.rs`) use `start_cycle`/`frames`/
     `loop_enabled`/`rendering_mode` and `&Timeline` vs docs `SongPosition`/
     `RenderDuration`/`loop_count`/`channels` and `&CompiledSong`;
     `PreparedRealtimeContext.identity` is `TimelineIdentity`
     (`context.rs:79-94`) vs documented `CompilationIdentity`;
     `PlaybackCommand::Seek` carries `cycle: u64` (not `SongPosition`),
     `Play` has no `scope`, and preview/monitor command variants are absent
     (`controller.rs:38-62`); `SeekPolicy` is `{ResetVoices, ReplayFromStart}`
     vs documented `ReconstructFromCheckpoint` (`context.rs:24-29`);
     `EngineEvent`/`cancel_replacement` use `TimelineIdentity` vs documented
     `CompilationIdentity`; `MockPlaybackController` has `advance_position`, not
     documented `advance_row`. `docs/16` is explicitly proposed/pre-freeze and
     A1–A4 do not require an API freeze, but these contract notes require owner
     reconciliation before any public API freeze or export work.
3. **README older summary row partially stale (reported, not fixed):**
   `docs/implementation/README.md:138` ("Domain→engine compiler") still says
   "the full effect-execution registry are not implemented" without
   distinguishing that the injected versioned registry with four provisional
   executions is now implemented; the M3 status row (`:43`) and exception note
   were updated, but this older row was not. The broader point (only four
   provisional effect executions; broader registry entries and target-driver
   mappings remain open) is correct.
4. **Minor M3 test-depth gaps (not A2 blockers):** no dedicated M3 tests for the
   DMC negative validation errors (`DmcEncoding`/`DmcOverlap`/
   `DmcPlacementMissing`/`DmcVariantMissing`), no built-in `OneShot` effect
   fixture, and no direct M3 assertion of noise `0x400E`/`0x400F` values.
   Implementation code exists for these paths; adding tests would strengthen
   future regression coverage.
5. **Toolchain/environment limitation:** verification used system
   rustc/cargo `1.101.0`; the repository-pinned `1.100.1` is unavailable here
   and was not verified. This matches the limitation preserved in
   `milestone-2-acceptance.md`.
6. **No physical device or external reference:** no physical CPAL device was
   available; only deterministic software callback/recovery-failure/parity
   paths were exercised. No external emulator/hardware/target-driver trace was
   used or fabricated.

## 5. Preserved limitations and classifications

| Limitation / item | Classification | Basis / effect on M3 acceptance |
|---|---|---|
| Provisional driver/effect semantics and four-effect strict subset (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`; registry version 1 provisional) | **Provisional-accepted limited scope** | Owner decisions 2026-12-04 (driver content/effect semantics provisional) and 2026-12-26 M3 exception; completion report §4. A2 requires only the initial strict effects, which pass. Not a mandatory M3 blocker. |
| No approved production target driver or export encoding; FamiStudio Sound Engine 4.5.4 remains provisional/unapproved; no exported trace; `driver_source_hash`/`driver_binary_hash` recorded as `None` | **Explicitly excluded / later gate** | Phase 0 driver/profile/provenance/license gates (docs/11, docs/13, docs/17); completion report §4; A4 only requires explicit gap fixtures/owners and no hidden parity claim, which pass. No blocker to A1–A4. |
| Target-driver parity and direct-vs-exported comparison scope: `compare_traces` reports `MissingTarget`; corpus has no target traces; direct expectations are self-generated own goldens, not independent validation | **Explicitly excluded / later gate + provisional-accepted limited scope** | Completion report §4; `semantic_gap_corpus.json:3-31`; no `Match` or parity claim is made. Not a mandatory M3 blocker. |
| Real physical-device playback, device-loss/reconfiguration, host XRUN/recovery, and physical latency validation; `recover_device` host behavior; `last_callback_latency_ns` is a host callback estimate only (excludes DAC/device latency) | **Explicitly excluded / later gate (environment-limited)** | No physical device in environment; completion report §4; only deterministic software controller/callback/error-observation and fail-closed recovery paths are tested. A3 requires allocation/queue-saturation evidence, which passes; physical recovery is a later gate. |
| FamiStudio technical/licensing gates and source/binary provenance approval | **Explicitly excluded / later gate** | Unchanged, unapproved candidate; completion report §4; not resolved or implied by M3. |
| Loop-scope/compiler scope: full tail preserved and loop wrapping fixed/verified (`Order > Section > Song`); pattern-local playback scopes remain a transport concern; target driver nested-loop encoding unverified | **Provisional-accepted limited scope / later gate** | Completion report §1.1/§4; `semantic_gap_corpus.json` nested-loop driver gap; direct order/section/song scopes and tail preservation are tested. |
| Driver-level relative volume (`VolumeOperation::DriverOffset`) has no strict direct mapping and is ignored with explicit `COMPILER-VOLUME-DRIVER-OFFSET` diagnostic; DMC placement selection uses first region placement; `ResetVoices` recovery is deterministic but not bit-exact play-through continuation | **Provisional-accepted limited scope** | Documented in completion report §4 and code (`compiler.rs:742-753`, `:1200-1203`, `context.rs:24-29`); tested diagnostic; no silent approximation/truncation. |
| `BandLimitedBox4` remains provisional; no physical NES/analog identity claim | **Provisional-accepted limited scope** | Carried forward unchanged from M2 scope; M3 tests use both `Trace` and `BandLimitedBox4` deterministically only. |
| `docs/16-api-contracts.md` proposed-contract/pre-freeze notes and `docs/implementation/README.md:138` lag the implemented prototype APIs (fields/signatures/type identities listed in §4.2–§4.3) | **Unresolved owner/API-contract reconciliation item** | Not a mandatory M3 acceptance blocker (docs/16 is proposed and not frozen; A1–A4 do not require an API freeze), but must be reconciled before any public API freeze or export contract work. Reported only; not modified. |
| Historical M2 exact rsemu DMC comparator failure in the M3 completion report; M3 completion report's "M2 BLOCKED" wording | **Historical/superseded, not M3 scope** | At `HEAD`, full workspace tests are 416 passed / 0 failed / 6 ignored matching M2 acceptance (2026-12-27). M2 was not reopened or re-audited here. |
| Pinned toolchain `1.100.1` unavailable; verified with system `1.101.0` | **Preserved environment limitation** | Same as `milestone-2-acceptance.md`; `--locked` used. |

## 6. Overall focused QA verdict

**FOCUSED QA VERDICT: PASS — Mandatory Milestone 3 acceptance criteria A1–A4
are MET on the verified deterministic in-repo implementation/evidence scope.**

- **A1: PASS** — public external-consumer test uses no private types and
  exercises compile/controller/render/save/reload/determinism.
- **A2: PASS** — reused patterns/instruments/DMC and all four initial strict
  effects compile with register/cycle-level assertions, Immediate vs Sustained
  timing, macros/release, groove, DMC memory/registers, and loop scopes/tail
  preservation.
- **A3: PASS** — snapshot replacement/retirement passes allocation-counter
  (zero allocations and zero deallocations on callback), deferred-retirement
  non-callback destruction, repeated generation-safe replacement, stale/cancel,
  and replacement/command/retirement/event queue-saturation and recovery tests.
- **A4: PASS** — explicit 12-entry semantic-gap fixture corpus with hardware/
  driver assumptions, owners, dispositions, and approval basis; every exported
  target is explicitly missing/blocked; `compare_traces` reports
  `MissingTarget`; no fabricated external reference or hidden parity claim.

All required commands passed at `HEAD` (debug and release M3 scoped tests:
117 passed / 0 failed / 5 ignored each; `play_song` example exit 0; fmt, check,
and clippy clean; full workspace 416 passed / 0 failed / 6 ignored). No
mandatory M3 blocker was found. The preserved limitations and gates in §5 must
remain visible in any acceptance record. This verdict is limited to the
deterministic software scope above and does not imply physical NES/analog
validation, production APU/driver approval, target-driver/export parity, or
Phase 0 exit.
