# Mandatory Milestone 2 — Final Acceptance Record

- **Acceptance date:** 2026-12-27
- **Owner decision source:** explicit owner direction “Formal M2 Acceptance and
  Closure” on 2026-12-27, recorded in
  [`milestone-2-owner-decisions.md`](milestone-2-owner-decisions.md) §7.
- **Status:** **ACCEPTED** on the documented criterion scopes, limitations,
  exclusions, and provisional/deferred items.
- **Technical criteria:** **5/5 PASS** (C1–C5).
- **Decision boundary:** this is formal acceptance of Mandatory Milestone 2 on
  the existing verified scopes only. It does not imply physical NES/analog
  validation, production APU or driver approval, export target-driver parity,
  ADR-006 resolution, Phase 0 exit, dependency/license baseline acceptance, or
  completion/authorization of unrelated milestones. Subsequent milestone
  authorization remains a separate decision.

No new general audit of C1–C5 was run for this administrative closure; no
production code, tests, fixtures, reference artifacts, or accepted evidence
were modified. This record consolidates the existing criterion records and
preserves every documented limitation/exclusion.

## Criterion status and evidence references

| Criterion (roadmap §4) | Status | Implementation / evidence record | Independent QA / verification |
|---|---|---|---|
| **C1** — “All base channel/frame/mixer unit tests pass NTSC/PAL.” | **PASS** on existing documented test-evidence scope | `docs/review/milestone-2-remediation-report.md` §3 (explicit test-evidence PASS; base channel/frame/mixer and `region_matrix` tests); causal golden/test updates in `milestone-2-criterion-2-implementation-and-evidence.md` §1–§2 | Independent QA confirmed in remediation report §3; latest workspace run `cargo test --workspace --locked --no-fail-fast` = 416 passed, 0 failed, 6 ignored (documented in C5 evidence/QA; not a new C1 audit) |
| **C2** — “Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with unresolved tracker-critical discrepancy.” | **PASS** on owner-approved C2-D1–D8 scope | `docs/implementation/milestone-2-criterion-2-implementation-and-evidence.md`; `docs/implementation/milestone-2-criterion-2-independent-reference.md` §10; owner approval `milestone-2-owner-decisions.md` §5; corpora `verification/m2-rsemu-base-apu/`, `verification/m2-rsemu-dmc/`, `verification/m2-mesence-probe/` | Independent QA PASS reproduced all commands/hashes (370 workspace tests at closure; fmt/check/clippy clean on system 1.101.0) |
| **C3** — “Offline and manually stepped RT output identical across block partitions.” | **PASS** on tested fixture/timeline scope | `docs/review/milestone-2-remediation-report.md` §3 (explicit test-evidence PASS and evidence references; named `nes-engine` integration test `offline_and_manual_stepping_are_block_partition_invariant` plus related renderer tests in `crates/nes-engine/tests/engine.rs`); causal golden/test updates in C2 evidence §2 | Independent QA confirmed in remediation report §3; latest workspace suite (416/0/6) re-exercises the tests (not a new C3 audit) |
| **C4** — “Steady-state callback allocation guard reports zero; initial latency/CPU/xrun baseline approved.” | **PASS** on owner-approved measured baseline/scope | `docs/implementation/milestone-2-criterion-4-implementation-and-evidence.md`; owner approval `milestone-2-owner-decisions.md` §6; raw measurements `verification/m2-c4/` | Independent QA PASS in `docs/implementation/milestone-2-criterion-4-independent-qa.md` (workspace 401/0/5 and release audio/engine 102/0/4 at closure; JACK 40/40 clean primary, PulseAudio secondary warm-up failures preserved) |
| **C5** — “Representative composition render matches established reference under documented digital/filter comparison.” | **PASS** on documented independent-reference/composition scope after remediation | `docs/implementation/milestone-2-criterion-5-implementation-and-evidence.md`; corpus `verification/m2-c5/`; owner COMP-1/2/3 (`milestone-2-owner-decisions.md` §2) and C2-D1–D8 shared policies | Independent QA initially NOT MET for missing COMP-1 v1 input; remediated combined corpus independently reproduced and final QA verdict **PASS** in `docs/implementation/milestone-2-criterion-5-independent-qa.md` §10 (tool 16/16, coverage 7/7, root reference 8/8 + 1 ignored helper, workspace 416/0/6; fmt/check/clippy clean) |

## Final verification status

The latest verification run recorded by the C5 closure/QA evidence is:

- `cargo fmt --all -- --check` — pass
- `cargo check --workspace --locked` — pass
- `cargo clippy --workspace --all-targets --locked -- -D warnings` — pass
- `cargo test --workspace --locked --no-fail-fast` — **416 passed, 0 failed,
  6 ignored** (ignored: two composition-fixture regeneration helpers, one
  domain golden regeneration helper, the C5 combined reference-input
  regeneration helper, two host-dependent hardware tests)
- C5 nested tool: 16 tests passed; `check` and `check-comp1` result=match;
  `sha256sum -c verification/m2-c5/SHA256SUMS.txt` all OK
- Environment/toolchain limitation: verification used system rustc/cargo
  `1.101.0`; repository pins `1.100.1`, which is unavailable here and was not
  verified. This limitation is preserved in the criterion records.

## Preserved limitations, exclusions, and provisional/deferred items

All limitations recorded in the individual criterion records remain visible and
unchanged, including:

- **No physical hardware claim:** no physical NES/console, analog/RC filter,
  DAC, or real-hardware validation is implied. C2 shared reset/phase/service
  policies and C5 different-renderer host PCM metrics validate independent-model
  behavior under documented comparison boundaries, not hardware truth.
- **C2 scope/exclusions:** rsemu/MesenCE external test-only evidence with
  documented shared reset/DMC-service/ordering policies, unresolved `$4017`
  pending-window/frame-clocking policies, CPU/DMA stall/bus/OAM arbitration and
  early-noise-variant exclusions, and preserved C2-D8 limitations.
- **C4 baseline scope:** C4 approval is limited to its documented host,
  workload, build, and device path; PA secondary instability is preserved; no
  general latency/CPU/xrun or cross-platform guarantee is claimed.
- **C5 scope/exclusions:** derived M3-strict compiled composition and unchanged
  COMP-1 v1 exact replay; exact digital comparisons under shared C2 policies;
  quantitative/diagnostic mixer bounds (456 max absolute delta); different-
  renderer PCM metric/tolerance comparison with finite band-passed window,
  fixture-specific thresholds, negative controls, float/platform reproducibility
  scope, sparse looped full-state checkpoints/unlooped host PCM, compiled-op vs
  compiler-semantics boundary, documented v1 non-divergent frame/timer
  coincidences, and metadata-only pending-window cycle-0 observation.
- **Provisional components and gates unchanged:** `BandLimitedBox4` remains
  provisional; ADR-006 and production APU selection remain unresolved; Phase 0
  remains **NOT EXITED**; driver/ABI, FamiStudio source/binary/provenance and
  licensing gates, dependency/license/advisory acceptance, export target-driver
  parity, and physical-device validation remain open/provisional.
- **Separate milestone decisions:** M1 remains accepted/closed on its recorded
  scope; M3 retains its recorded 2026-12-26 implementation exception/status and
  gated target-driver/physical-device items; M3/M4/GUI/MIDI/export work is not
  authorized or completed by this M2 acceptance.

## Explicit acceptance boundary

**Mandatory Milestone 2 is formally ACCEPTED for technical criteria 1–5 on the
existing documented scopes and with the preserved limitations above.** This
closure is administrative: it does not reflect a new audit, does not reopen or
reinterpret accepted criteria, and does not imply physical NES validation,
production driver approval, or completion/authorization of unrelated
milestones.
