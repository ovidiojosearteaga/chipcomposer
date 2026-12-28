# Mandatory Milestone 3 — Final Acceptance Record

- **Acceptance date:** 2026-12-27
- **Owner decision source:** explicit owner direction “ChipComposer —
  Milestone 3 Formal Acceptance and Closure” on 2026-12-27, recorded in
  [`milestone-3-owner-decisions.md`](milestone-3-owner-decisions.md) §1.
- **Status:** **ACCEPTED** on the documented criterion scopes, limitations,
  exclusions, and provisional/deferred items.
- **Technical criteria:** **4/4 PASS** (A1–A4).
- **Decision boundary:** this is formal acceptance of Mandatory Milestone 3 on
  the existing verified deterministic in-repo scope only. It does not imply
  physical NES/analog hardware validation, real physical-device playback or
  recovery validation, production APU or target-driver approval, export
  encoding or target-driver parity, ADR-006 resolution, Phase 0 exit,
  dependency/license baseline acceptance, or acceptance/authorization of
  Milestone 4 or other unrelated milestones. Subsequent milestone authorization
  and M4 acceptance remain separate; already authorized M4 work is unaffected.

This closure is administrative. No production code, tests, fixtures, reference
artifacts, ADRs, or prior milestone records were modified. The existing
implementation and independent QA evidence was reused. Because no independent
M3 QA report existed before this closure, one focused, bounded QA verification
was requested and produced
[`milestone-3-independent-qa.md`](milestone-3-independent-qa.md); it did not
reopen M1 or M2. This record consolidates the existing evidence and preserves
every documented limitation/exclusion.

## 1. Mandatory acceptance matrix (roadmap §5)

The original M3 acceptance criteria in `docs/13-development-roadmap.md` §5 are
the authority for this matrix.

| Criterion | Implementation evidence | Test evidence | Independent QA evidence | Known limitations | Final status |
|---|---|---|---|---|---|
| **A1 — Public external-consumer test uses no private types.** | `crates/nes-engine/tests/public_consumer.rs` is an external integration-test crate importing only public `nes-domain`/`nes-engine`/`nes-hardware` root re-exports; `crates/nes-engine/examples/play_song.rs` is a runnable public-API example. The consumer workflow covers validate → save/load → compile with injected `DriverProfile`/`EffectExecutionRegistry` → mock controller replacement/commands/events → offline render/manual stepping → deterministic recompile. | `cargo test -p nes-engine -p nes-audio-output --locked --no-fail-fast` (debug) and release equivalent: `public_consumer` 1 passed; `play_song` example exit 0 with expected output. Re-run by QA in [`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) §2–§3. | **PASS** — QA confirmed only public root items are imported, no private types/fields appear, and the full workflow is exercised. | In-repo integration test, not a third-party crate; controller path is mock-backed; no physical device. | **PASS** |
| **A2 — Reused patterns/instruments/DMC and all initial strict effects compile correctly.** | `crates/nes-engine/tests/fixtures/m3/strict_project.json` (derived from the untouched domain fixture) contains reused patterns 4–8 across Main order 0/order 1/Tail, instruments 40–44, DMC sample 60 variants/placements, groove `[6,4,5]`, loop scopes, all four strict effects (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`), and a tail section. `compiler.rs`/`effect.rs` implement registry-driven dispatch, macro/release handling, loop precedence, and DMC memory/register compilation. | `crates/nes-engine/tests/compiler.rs` — 13 tests with register/cycle-level assertions: reused-pattern trigger cycles at ordinals 0/8/16/24, macro volume/duty/arpeggio/pitch and release points, length-bit preservation, groove absolute ordinal timing, DMC memory/address/length/status writes and cut, Immediate `volume.set` row-trigger-only writes, Sustained pitch effect timer writes, Order > Section > Song loop precedence with preserved tail, timer-high/length-bit preservation, and fail-closed driver/registry errors. `semantic_gap.rs` re-executes the supported cases. QA reproduced 117 passed / 0 failed / 5 ignored in debug and release. | **PASS** — QA verified the register/cycle assertions and reproduced the tests in both profiles ([`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) §3). | Strict effects limited to the four provisional built-ins; no built-in `OneShot` fixture; DMC negative validation paths lack dedicated M3 tests; noise `0x400E`/`0x400F` values not directly asserted; relative driver volume ignored with explicit diagnostic; pattern-local loop scope remains a transport concern; direct expectations self-generated. | **PASS** |
| **A3 — Snapshot replacement/retirement passes allocation/queue-saturation tests.** | `crates/nes-audio-output/src/controller.rs` (`ControllerShared::process`, bounded replacement/command/retirement/event queues, deferred retirement, generation-safe replacement, `ResetVoices` recovery API) and `crates/nes-engine/src/controller.rs` (`MockPlaybackController`). | Actual callback-path and mock tests: `callback_replacement_and_retirement_allocate_nothing` (zero allocations **and** deallocations, zero callback drops, control-thread reclamation), `retirement_overflow_defers_drop_until_control_reclaims`, `repeated_replacements_are_bounded_and_generation_safe`, `replacement_queue_saturation_reports_full_and_recovers`, `command_queue_saturation_reports_full_and_recovers`, plus `controller_c4_tests.rs` repeated-replacement/deferred-retirement/saturation/cancellation/event-ring zero-alloc-and-dealloc coverage, and mock repeated/stale/cancel tests. QA reproduced debug and release results. | **PASS** — QA reviewed and reproduced the allocation-counter and queue-saturation coverage at `HEAD` ([`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) §3). | Deferred retirement context remains callback-owned until control-thread reclamation; real physical-device playback/device-loss/XRUN/latency validation not executed; `ResetVoices` recovery deterministic but not bit-exact; `last_callback_latency_ns` is a host callback estimate only. | **PASS** |
| **A4 — Direct/exported semantic gaps have explicit fixtures and owners; no hidden parity claim.** | `crates/nes-engine/tests/fixtures/m3/semantic_gap_corpus.json` (`chipcomposer.m3-semantic-gap-corpus.v1`, 12 entries) records hardware/driver assumptions, direct checks, missing target-trace status, owners, dispositions, approval basis, and explicit self-generated provenance. `crates/nes-engine/src/parity.rs` implements fail-closed comparison. | `crates/nes-engine/tests/semantic_gap.rs` executes every corpus fixture, verifies owners/dispositions, asserts every exported entry is `missing`/`MissingTarget` with no external reference, and asserts `compare_traces(direct, None) == MissingTarget`; parity unit tests assert missing/matching/diverging behavior. QA reproduced the test. | **PASS** — QA confirmed all 12 entries have owners/dispositions, no fabricated external reference, and no hidden parity claim ([`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) §3). | No approved target-driver encoding or exported trace; FamiStudio 4.5.4 remains provisional/unapproved; high-level assumptions are documented but direct expectations are not independent validation; no external emulator/hardware comparison. | **PASS** |

## 2. Original Phase 3 task and deliverable verification

The original `docs/13-development-roadmap.md` §5 tasks were checked individually
rather than inferred from A1–A4 alone.

| Phase 3 task / deliverable | Status on documented M3 scope | Evidence |
|---|---|---|
| Compile project songs into immutable tick/effect/instrument/sample timelines. | **Implemented (prototype scope).** | `crates/nes-engine/src/compiler.rs`, `timeline.rs`; `compiler.rs` tests; completion report §1.1. |
| Connect note/instrument/volume/effect semantics, grooves, loops and seek checkpoints. | **Implemented within the provisional strict subset.** | Notes/instruments/DMC/macros/effects/groove/loop tests in `compiler.rs`; seek/checkpoint tests in `engine.rs`; relative driver volume is explicitly diagnosed; pattern-local loop scope is a transport concern. |
| Implement snapshot identity/content hashes and generation-safe replacement. | **Implemented.** | `CompilationIdentity` includes project revision, compiler/effect-registry version+hash, hardware model, driver profile version+hash, optional driver source/binary hashes (`None`), timeline hash, content hash; replacement tests in A3. |
| Implement playback commands/events and real/mock `PlaybackController` parity. | **Implemented for deterministic software paths.** | `nes-engine/src/controller.rs` mock and `nes-audio-output/src/controller.rs` CPAL-backed headless callback path; mock-vs-CPAL parity and direct-vs-CPAL callback PCM trace parity tests. Real physical-device playback/recovery remains an unexecuted later gate. |
| Establish strict direct-engine vs target-driver fixture format and initial comparison. | **Fixture corpus + fail-closed comparison scaffold implemented; target-driver encoding/parity excluded and gated.** | A4 corpus and `parity.rs`; every exported target is `MissingTarget` with no fabricated trace; no approved target driver exists. |
| Add headless public-API example that builds, validates, plays/renders, saves and reloads a song. | **Implemented.** | `crates/nes-engine/examples/play_song.rs` (QA command #3 exit 0) and `public_consumer.rs`. |
| Deliverable: working composition engine accessible only through documented Rust APIs; GUI can use real or mock controller interchangeably; deterministic domain revision→compiled snapshot→register trace. | **Met on the documented M3 scope** (public-API-only consumer/example; mock and headless CPAL controller contract parity; deterministic identity/timeline/trace hashes across recompilation and save/reload). | `public_consumer.rs`, `examples/play_song.rs`, controller parity tests, compiler determinism tests; no GUI wiring (M4) and no production strict-export/physical-device claim. |

## 3. Independent QA verification

[`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) records the
focused independent QA verification performed for this closure at
`HEAD = 7dab764` (clean tree before the report):

- **Overall verdict:** FOCUSED QA **PASS** — A1–A4 MET on the verified
  deterministic in-repo scope.
- **Per-criterion:** A1 PASS, A2 PASS, A3 PASS, A4 PASS.
- **Commands reproduced:** scoped debug and release `nes-engine` +
  `nes-audio-output` tests (117 passed / 0 failed / 5 ignored each), `play_song`
  example (exit 0), `cargo fmt --all -- --check`, `cargo check --workspace
  --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`
  (all pass), and full `cargo test --workspace --locked --no-fail-fast`
  (**416 passed, 0 failed, 6 ignored** at `HEAD`; the historical M2 comparator
  failure noted in the 2026-12-26 completion report is not present after M2
  remediation and was not reopened).
- **Environment limitation:** system `rustc/cargo 1.101.0` was used because the
  pinned `1.100.1` is unavailable on this host; `--locked` was used throughout.
- **No mandatory M3 blocker was found.**

## 4. Commands executed (evidence summary)

| Command | Result |
|---|---|
| `cargo test -p nes-engine -p nes-audio-output --locked --no-fail-fast` | **117 passed, 0 failed, 5 ignored** (debug) |
| `cargo test --release -p nes-engine -p nes-audio-output --locked --no-fail-fast` | **117 passed, 0 failed, 5 ignored** (release) |
| `cargo run -p nes-engine --example play_song --locked` | **Passed**; compiled/installed/played/rendered 2048 frames with `matches_playback=true` and explicit `Second submit=Err(Full)` queue saturation |
| `cargo fmt --all -- --check` | **Passed** |
| `cargo check --workspace --locked` | **Passed** |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **Passed** |
| `cargo test --workspace --locked --no-fail-fast` | **416 passed, 0 failed, 6 ignored** |

Implementation-report commands from `milestone-3-completion.md` §3 remain the
2026-12-26 record; the M3 completion report's historical workspace result
(350 passed / 1 pre-existing M2 failure / 1 ignored) is superseded at `HEAD` by
the M2 remediation and closure and is preserved as historical evidence only.

## 5. Preserved limitations, exclusions, provisional items, and gates

Each item is classified per the acceptance procedure: (1) mandatory M3 blocker,
(2) explicitly excluded and retained as a later milestone/separate gate,
(3) provisional behavior accepted only within a documented limited scope, or
(4) unresolved owner decision. **No item is classified as a mandatory M3
acceptance blocker.**

| Limitation / item | Classification | Basis / effect on acceptance |
|---|---|---|
| Provisional driver/effect semantics and four-effect strict subset (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`; registry version 1 provisional). | **3 — Provisional-accepted limited scope** | Owner decisions 2026-12-04; completion report §4; A2 requires only the initial strict effects, which pass with register-level assertions. |
| No approved production target driver or export encoding; FamiStudio Sound Engine 4.5.4 remains provisional/unapproved; no exported trace; driver source/binary hashes recorded as `None`, never fabricated. | **2 — Excluded / later gate** | Phase 0 driver/profile/provenance/license gates (docs/11, docs/13, docs/17); completion report §4; A4 only requires explicit gap fixtures/owners and no hidden parity claim. |
| Target-driver parity and direct-vs-exported comparison scope: `compare_traces` reports `MissingTarget`; corpus has no target traces; direct expectations are self-generated own goldens, not independent validation. | **2 / 3 — Excluded later gate + provisional-accepted limited scope** | Completion report §4; corpus provenance explicitly disclaims independence; no `Match` or parity claim is made. |
| Real physical-device playback, device-loss/reconfiguration, hardware-specific latency, host XRUN, and recovery validation (`recover_device` host behavior; host callback latency estimate excludes DAC/device latency). | **2 — Excluded / later gate (environment-limited)** | No physical device available; completion report §4; only deterministic software controller/callback/error-observation and fail-closed recovery paths are tested; A3 allocation/queue-saturation evidence passes. |
| FamiStudio technical and licensing review, source/binary provenance approval, and notices. | **2 — Excluded / later gate** | Unchanged, unapproved candidate; completion report §4; not resolved or implied by M3. |
| Loop-scope/compiler limits: full tail preserved and loop wrapping fixed/verified (`Order > Section > Song`); pattern-local playback scopes remain a transport concern; target-driver nested-loop encoding unverified. | **3 / 2 — Provisional limited scope + later gate** | Completion report §1.1/§4; direct scopes and tail preservation are tested; nested-loop mapping is an explicit corpus gap pending driver gate. |
| Relative driver-level volume (`VolumeOperation::DriverOffset`) ignored with explicit `COMPILER-VOLUME-DRIVER-OFFSET` diagnostic; DMC placement uses first active-region placement; `ResetVoices` seek/recovery is deterministic but not bit-exact play-through continuation. | **3 — Provisional-accepted limited scope** | Documented and tested; no silent approximation claimed. |
| `BandLimitedBox4` remains provisional; no physical NES/analog/consolevariant/DAC identity claim. | **3 — Provisional-accepted limited scope** | Carried forward unchanged from M2 scope; M3 tests use Trace/BandLimitedBox4 deterministically only. |
| `docs/16-api-contracts.md` proposed contract/pre-freeze notes and snippets lag implemented prototype APIs (compiler injection, identity fields/types, render/controller signatures). | **4 — Unresolved owner/API-contract reconciliation** | Not a mandatory M3 acceptance blocker (docs/16 is proposed and not frozen; A1–A4 do not require an API freeze), but must be reconciled before any public API freeze or export contract work. Reported in the QA record, not modified by this closure. |
| Minor M3 test-depth observations (DMC negative validation error cases, a built-in `OneShot` fixture, direct noise `0x400E`/`0x400F` assertions). | **Not a blocker; follow-up coverage opportunity** | Implementation paths exist and QA found no functional gap; future regression coverage may strengthen them. |
| Historical M2 exact rsemu DMC comparator failure and "M2 BLOCKED" wording in the 2026-12-26 M3 completion report. | **Historical / superseded, not M3 scope** | M2 is formally ACCEPTED on 2026-12-27; at `HEAD` workspace tests are 416 passed / 0 failed / 6 ignored. M1 and M2 were not reopened. |
| Pinned toolchain `1.100.1` unavailable; verified with system `1.101.0`. | **Environment limitation preserved** | Same limitation recorded by M2 acceptance; `--locked` used. |

## 6. Explicit acceptance boundary

**Mandatory Milestone 3 is formally ACCEPTED for technical criteria A1–A4
(4/4 PASS) on the existing documented deterministic in-repo scopes and with the
preserved limitations, exclusions, and provisional items above.**

This closure is administrative: it does not reflect a new general audit, does
not modify production code/tests/fixtures/reference artifacts, does not reopen
M1 or M2, does not alter ADR-006 or approve a production driver, does not claim
physical NES/analog or target-driver/export parity, and does not accept M4.
M4 implementation and its separate acceptance status remain unaffected, and
already authorized M4 work is neither undone, suspended, nor restarted.
