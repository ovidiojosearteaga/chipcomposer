# Mandatory Milestone 3 Owner Decisions and Acceptance Direction

- **Decision date:** 2026-12-27
- **Decision source:** explicit owner direction “ChipComposer — Milestone 3
  Formal Acceptance and Closure” issued on 2026-12-27 following review of the
  M3 completion evidence and focused independent QA.
- **Status:** Mandatory Milestone 3 formally **ACCEPTED** under §1. Earlier
  M3 implementation authorization context is preserved in §2 as historical
  record.

This record captures the owner’s acceptance direction for Mandatory Milestone 3
(roadmap Phase 3 — Audio Core and Domain integration). It accepts M3 on the
existing verified deterministic in-repo scope only. It does not change ADR-006,
approve a production APU or target driver, approve FamiStudio licensing/provenance,
resolve Phase 0, imply export/driver parity or physical-hardware validation,
reopen M1 or M2, or accept/authorize/unsettle Milestone 4.

## 1. Milestone 3 formal acceptance (owner direction, 2026-12-27)

The owner explicitly directed formal administrative closure of Mandatory
Milestone 3 based on the existing verified evidence for all four mandatory
acceptance criteria in `docs/13-development-roadmap.md` §5:

- **A1 — PASS** on the verified deterministic scope: the public external-consumer
  integration test (`crates/nes-engine/tests/public_consumer.rs`) imports only
  public root APIs and exercises validation, save/reload, compilation with
  injected `DriverProfile`/`EffectExecutionRegistry`, mock controller
  replacement/commands/events, offline rendering/manual stepping, and
  deterministic recompile; the runnable public-API example
  `crates/nes-engine/examples/play_song.rs` succeeds.
- **A2 — PASS** on the verified deterministic scope: reused patterns 4–8,
  instruments 40–44, DMC sample 60 memory/register writes, groove `[6,4,5]`,
  macros with loop/release points, loop scopes with preserved tail, and all four
  initial strict effects (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`,
  `volume.set`) with Immediate/Sustained timing compile with register/cycle-level
  assertions (`crates/nes-engine/tests/compiler.rs`, `semantic_gap.rs`,
  fixtures under `crates/nes-engine/tests/fixtures/m3/`).
- **A3 — PASS** on the verified deterministic scope: actual callback-path and
  mock controller tests cover zero callback allocations/deallocations, deferred
  retirement with no callback destruction and control-thread reclamation,
  repeated generation-safe replacement, stale/cancel behavior, and
  replacement/command/retirement/event queue saturation and recovery
  (`crates/nes-audio-output/src/controller.rs`,
  `controller_c4_tests.rs`, `crates/nes-engine/tests/controller.rs`).
- **A4 — PASS** on the verified deterministic scope: the explicit 12-entry
  direct-vs-exported semantic-gap fixture corpus
  (`crates/nes-engine/tests/fixtures/m3/semantic_gap_corpus.json`) and
  `crates/nes-engine/tests/semantic_gap.rs` record hardware/driver assumptions,
  owners, dispositions, and approval bases; every exported target is explicitly
  missing/blocked (`compare_traces` reports `MissingTarget`), no external
  reference is fabricated, and no hidden parity claim is made.

Evidence references for this direction:

- Acceptance matrix, phase-task verification, limitations, and acceptance
  boundary: [`milestone-3-acceptance.md`](milestone-3-acceptance.md).
- Existing M3 implementation self-report (2026-12-26):
  [`milestone-3-completion.md`](milestone-3-completion.md).
- Focused independent QA verification (2026-12-27):
  [`milestone-3-independent-qa.md`](milestone-3-independent-qa.md) — overall
  **PASS**, A1–A4 PASS, scoped debug and release tests 117 passed / 0 failed /
  5 ignored each, `play_song` example exit 0, fmt/check/clippy clean, full
  workspace 416 passed / 0 failed / 6 ignored at `HEAD = 7dab764`.
- Historical pre-implementation audit (preserved unchanged):
  [`milestone-3-recovery-audit.md`](milestone-3-recovery-audit.md) and
  [`phase-3-domain-engine-integration.md`](phase-3-domain-engine-integration.md).

No new general audit was run for this administrative closure; the focused
independent QA verification was requested because no prior independent M3 QA
report existed. No production code, tests, fixtures, reference artifacts, ADRs,
or prior milestone records were modified. Nothing was staged, committed, or
pushed.

All documented M3 limitations, exclusions, provisional items, and gates remain
visible and unchanged; the classification table is recorded in
`milestone-3-acceptance.md` §5. In particular, the following remain open or
excluded and are not implied by this acceptance: production target driver/export
encoding and FamiStudio licensing/provenance gates; target-driver parity and
direct-vs-exported external validation; real physical-device playback,
device-loss/reconfiguration, host XRUN/latency, and `recover_device` host
behavior; `docs/16-api-contracts.md` proposed-contract reconciliation; and
unresolved owner/ADR decisions (including ADR-006 and Phase 0).

## 2. Historical M3 implementation authorization context (2026-12-26)

On 2026-12-26 the owner explicitly authorized continuing M3 implementation
under an exception while Mandatory Milestone 2 was not yet accepted, recorded
in [`milestone-3-completion.md`](milestone-3-completion.md) §“Authorization
exception”. That authorization did not accept M2, approve a driver, or waive any
M2/M3 criterion. Milestone 2 was separately formally accepted on 2026-12-27
([`milestone-2-acceptance.md`](milestone-2-acceptance.md)); this M3 acceptance
does not reopen or alter M2 or M1. M3’s earlier exception/status wording is
historical and superseded only with respect to M3’s now-recorded formal
acceptance.

This acceptance also does not undo, suspend, restart, or imply acceptance of
already authorized Milestone 4 work; M4 implementation and its separate
acceptance status remain separate.
