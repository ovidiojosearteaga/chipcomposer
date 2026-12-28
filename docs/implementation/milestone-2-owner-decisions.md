# Milestone 2 Owner Decisions — DMC Scope and Composition Reference

- **Decision date:** 2026-12-22
- **Decision source:** explicit owner direction following review of
  `docs/review/m2-owner-decision-package.md`
- **Status:** DMC dispositions recorded; bounded independent-reference
  feasibility study and independent QA/Hardware Research follow-up reviews
  completed; no candidate selected or validated by execution; historical
  2026-12-22 status **M2 BLOCKED**. **Final update (2026-12-27): Milestone 2
  formally ACCEPTED under §7; the earlier status statements below remain
  historical record.**

This record captures owner decisions for M2 criteria 2 and 5. It does not change
the five criteria, make the exact rsemu comparator pass, establish hardware
truth, approve a reference implementation, or authorize M2 acceptance or M3.

## 1. DMC dispositions

| Decision | Owner disposition | Preserved boundary |
|---|---|---|
| **DMC-1 — 18 service-policy records** | Accepted as documented limitations within the approved APU-side DMC observer scope. Keep ChipComposer's synchronous APU-side fetch policy; do not change it to match rsemu's cycle-3 harness completion. | No claim of hardware DMA timing equivalence. The exact fetch/status mismatches remain visible. |
| **DMC-2 — 90 reset/output-unit phase records** | Accepted as a deterministic initialization-policy difference. Preserve ChipComposer's existing reset policy; do not adopt rsemu's initial phase merely to remove mismatches. | No claim of universal physical reset-phase conformance. The exact phase differences remain visible. |
| **DMC-3 — 7 fixture-horizon records** | Accepted as insufficient evidence about the final loop event, not as a separate behavior defect. | Preserve the current fixture and all records. Do not extend, retime, or replace the fixture in this decision step. |

Together, these 115 records are classified as **non-tracker-critical within the
explicitly approved APU-side scope**. This disposition neither suppresses the
records nor changes the comparator: the exact comparison still fails with 115
mismatches. No record is normalized, shifted, excluded, or reclassified as a
hardware pass.

## 2. Composition decisions

| Decision | Owner direction | Scope and limitation |
|---|---|---|
| **COMP-1 — Exact v1 input** | Approved direct APU-level replay of the unchanged v1 composition fixture. | Test deterministic APU rendering under the exact abstract event schedule. CPU-emittability and production-driver scheduling are not requirements for this M2 comparison. Preserve every write and read, cycle, value/open-bus input, and same-cycle array order; no retiming, projection, or schedule change. |
| **COMP-2 — Feasibility study** | Authorized a bounded independent-reference feasibility study. | Research an independently implemented, version-pinned APU reference/harness for the unchanged v1 input. This authorizes research and technical evaluation only, not integration. |
| **COMP-3 — Evidence required** | Criterion 5 evidence must include both (a) independent digital comparison of all five channels and the combined nonlinear mixer, and (b) reproducible PCM/filter comparison. | Record sample rate, phase, format, scaling, and filter configuration. Any fixture-specific tolerance must be justified by controlled evidence; no numeric tolerance is set here. Separate channel matches alone are insufficient. `BandLimitedBox4` remains provisional pending independent validation. |

### COMP-2 candidate capability checklist

A candidate/harness is suitable for the next owner decision only if its
feasibility evidence addresses:

1. every unchanged v1 operation at its exact cycle, including tied writes in
   stable array order and the `$4015` status read at cycle 2,500,000 with
   `open_bus=0x20` and its read semantics;
2. NTSC and PAL execution with explicit reset state and cycle origin;
3. digital output/state for Pulse 1, Pulse 2, Triangle, Noise, and DMC;
4. an explicit DMC memory image/address mapping and byte-service policy;
5. reproducible synchronized checkpoints after all due operations;
6. combined nonlinear mixer output; and
7. reproducible PCM/filter output and configuration. If the candidate cannot
   provide a comparable PCM result, record that it cannot satisfy COMP-3; do
   not add a separate renderer/reference without further owner authorization.

The evaluation must identify exact version/source provenance, license and
redistribution considerations, API/CLI, reproducibility steps, and limitations.
It must distinguish reference capability from observed validation and must not
claim physical hardware truth.

## 3. Prohibited work and status gates

- Do not alter the five original M2 acceptance criteria.
- Do not change the DMC comparator, its fixture, the v1 composition schedule, or
  either local golden to obtain a pass.
- Do not add a production dependency, new public API or crate boundary, replace
  the current APU, or begin integration under this feasibility authorization.
- Do not treat feasibility, reference self-goldens, or separate channel tests
  as independent composition evidence.
- M1 remains accepted and closed.
- The initial callback baseline remains approved only for its documented
  workload and environment.
- ADR-006 remains provisional.
- Do not start or extend M3.

Criterion 2's exact comparator remains failed, but the owner has classified the
115 residual records as non-tracker-critical within the approved scope.
Criterion 5 remains blocked until the authorized independent composition
evidence exists and is reviewed. Overall M2 remains **BLOCKED** and is not
READY FOR OWNER ACCEPTANCE.

## 4. Feasibility-study result

**Status:** bounded source-only feasibility review complete. Candidate findings,
source/provenance and license considerations, capabilities, and limitations are recorded in
[`milestone-2-independent-reference-feasibility.md`](milestone-2-independent-reference-feasibility.md).

The study found two plausible Rust APU options for a separately authorized
test-harness evaluation—TetaNES `tetanes-core` 1.0.0 and RustyNES
`rustynes-apu` v3.8.0—but neither has a ready exact-v1 adapter or execution
evidence. The source-only review did not establish that either meets all of
COMP-3. Reviewers also reported conflicting Git commit identifiers for both
Rust candidates; exact provenance must be reconciled before further evaluation.
TetaNES overlaps ADR-006's provisional production candidate, and RustyNES has
GPL and source-lineage review requirements. MesenCE has no suitable route
through its existing unmodified interfaces. No candidate is selected. A new
harness, dependency, candidate build, license review, or integration is outside
the completed authorization and requires a separate owner decision.

## 5. Criterion 2 remaining-coverage decisions (owner approval, 2026-12-26)

The owner explicitly approved all eight decisions and conditions in
[`milestone-2-criterion-2-owner-decision-request.md`](milestone-2-criterion-2-owner-decision-request.md)
(C2-D1 through C2-D8) as the implementation authorization for closing M2
Criterion 2:

- **C2-D1 — Approved.** Adopt `rsemu-dev-nes 0.2.2` / `rsemu-core 0.2.3` as the
  primary independent digital oracle; create `verification/m2-rsemu-base-apu/`
  as a sibling test-only workspace with its own manifest, lockfile, fixtures,
  expected outputs, README, and tests; preserve the existing DMC verification
  workspace and passing evidence; document rsemu as an independent digital
  oracle, not absolute hardware truth.
- **C2-D2 — Approved.** Implement all five confirmed hardware corrections:
  frame IRQ flag while inhibit is set; `$4015` frame-IRQ read-clear get/put
  timing; triangle timer progression while length/linear gated; noise `$400E`
  preserving the current divider countdown; pulse sweep `t < 8` update muting.
  Update production code, hardware documentation, regression tests, and
  impacted Criteria 1, 3, and 5 fixtures/goldens only where causally required,
  with an explanation for every changed golden.
- **C2-D3 — Approved.** Triangle deterministic reset uses sequence phase 0 and
  held DAC output 15 (documented as a selected deterministic model, not
  universal physical power-on proof). Retain the existing declared `$4017`
  inhibit/mode timing policy and existing frame-clock versus channel-timer
  ordering policy unless new independent hardware evidence justifies a change;
  keep unresolved timing behavior explicit in fixtures/documentation.
- **C2-D4 — Approved.** Preserve ChipComposer’s primary NESdev mixer formula
  (`95.88` / `159.79`). Do not adopt rsemu’s lookup approximation. Implement a
  reproducible exhaustive or contract-sufficient quantitative comparison,
  derive/pin absolute and relative error bounds from computed results, add
  tests enforcing them, compare channel digital levels exactly, and label the
  cross-formula mixer comparison quantitative/diagnostic rather than exact
  equality. No arbitrary tolerance.
- **C2-D5 — Approved.** Keep exact digital/channel comparisons in Criterion 2.
  Permit PCM comparison only under a documented shared rendering algorithm and
  compatible sample rate, phase, scaling, and format. Do not claim bit-identical
  PCM across structurally different renderers/filters; keep complete
  filter/rendering and representative-composition validation in Criterion 5;
  keep `BandLimitedBox4` provisional; do not present emulator PCM as hardware
  truth.
- **C2-D6 — Approved (option B).** Create a new project-owned reproducible
  MesenCE CPU-emitted probe corpus (Rust generator, NROM image/generation
  instructions, Lua adapter, portable settings, expected traces/checksums,
  exact external MesenCE version/source commit/binary hash/commands, README
  provenance/license/limitations). Keep GPL-3.0 MesenCE source and binaries
  external (no vendoring, linking, or redistribution). Keep historical traces
  immutable and labeled non-regenerable historical evidence. Keep AccuracyCoin
  external cited evidence only under its MITNC-1.0 license caveat.
- **C2-D7 — Approved.** Document shared reset/service/ordering/initialization
  comparison policies, distinguish reference-model agreement from hardware
  validation, and formally record owner acceptance of the existing DMC adapter
  correction and its limitations. Preserve DMC fixture/expected hashes/pins and
  passing comparator unless a separately documented defect requires correction.
- **C2-D8 — Approved.** Intended Criterion 2 scope is the reproducible digital
  base-APU and deeper-DMC corpus. Explicitly document limitations/exclusions
  (CPU/DMA stalls/physical bus arbitration, `$4011` collision, early 2A03 noise
  variants, analog filter truth, unresolved hardware behavior); exclusions do
  not weaken the original acceptance contract. QA must verify compatibility
  with the original roadmap/testing-strategy requirements and report NOT MET if
  an exclusion removes a mandatory requirement.

These approvals do not accept Milestone 2 as a whole, change M1, alter
Criteria 1/3/4/5 acceptance decisions, resolve ADR-006, or authorize M3/M4,
GUI, MIDI, or unrelated product changes.

## 6. Criterion 4 baseline approval (owner approval, 2026-12-26)

The owner explicitly approved the measured M2 Criterion 4 baseline and
representative workload scope recorded in
[`milestone-2-criterion-4-implementation-and-evidence.md`](milestone-2-criterion-4-implementation-and-evidence.md)
§10, following the technical evidence and independent QA PASS in
[`milestone-2-criterion-4-independent-qa.md`](milestone-2-criterion-4-independent-qa.md):

- **Reference environment:** documented Arch Linux host + JACK ALSA plugin
  (`JACK Audio Connection Kit`) + Focusrite Scarlett Solo 4th Gen path,
  optimized release build with system rustc/cargo 1.101.0 (pinned 1.100.1
  unavailable/not claimed), explicit 48 kHz / 512-frame request negotiating
  48 kHz stereo F32 and 512-frame callbacks.
- **Reference workloads:** pinned M3 strict fixture (unchanged) and the
  deterministic derived C4 stress fixture, with their recorded SHA-256,
  timeline, and compilation-identity hashes; these are approved as C4
  representative workloads, not as the full NFR §1 standard/stress fixtures.
- **Protocol and thresholds:** 2 s / ≥100-callback warm-up, 10 repetitions ×
  10 s per workload/path; zero steady-state callback allocations and
  deallocations; callback-thread CPU <5% of one logical core for strict and
  <25% for stress; callback execution p99 <25% and max <50% of the actual
  callback period; zero warm-up/armed CPAL errors, XRUNs, device-error deltas,
  and queue overflow for the primary JACK configuration; latency reported as
  theoretical callback-buffer and CPAL callback→playback estimates only.
- **PulseAudio limitation:** the secondary PulseAudio run is retained as
  unstable/exploratory evidence because 2 of 40 stress repetitions observed
  warm-up CPAL `BackendError` callbacks (armed window zero); it is not approved
  as a clean baseline. The previously approved limited two-run silent baseline
  remains historical evidence only.

This approval is limited to Criterion 4's documented host/workload/build
environment and scope. It does not accept M2 overall, change M1, accept
Criterion 5, alter ADR-006, or authorize M3/M4/GUI/MIDI/unrelated changes.

## 7. Milestone 2 final acceptance (owner direction, 2026-12-27)

The owner explicitly directed formal administrative closure of Mandatory
Milestone 2 based on the existing verified evidence for all five criteria:

- **C1 — PASS** on its documented test-evidence scope (base channel/frame/mixer
  NTSC/PAL coverage; see `docs/review/milestone-2-remediation-report.md` §3 and
  the C2 causal golden/test updates).
- **C2 — PASS** on owner-approved C2-D1–D8 scope
  (`milestone-2-owner-decisions.md` §5;
  `milestone-2-criterion-2-implementation-and-evidence.md`;
  `milestone-2-criterion-2-independent-reference.md` §10).
- **C3 — PASS** on the documented tested offline/manual block-partition
  invariance scope (`docs/review/milestone-2-remediation-report.md` §3).
- **C4 — PASS** on the owner-approved measured baseline/scope
  (`milestone-2-owner-decisions.md` §6;
  `milestone-2-criterion-4-implementation-and-evidence.md`;
  `milestone-2-criterion-4-independent-qa.md`).
- **C5 — PASS** on the documented independent-reference and composition-render
  scope after remediation and final independent QA PASS
  (`milestone-2-criterion-5-implementation-and-evidence.md`;
  `milestone-2-criterion-5-independent-qa.md` §10;
  `verification/m2-c5/`).

This records **formal acceptance of Milestone 2 on the documented scopes,
limitations, exclusions, and provisional/deferred items preserved in the
individual criterion records** (`milestone-2-acceptance.md`). It does not imply
physical NES or analog hardware validation, production APU/driver selection or
approval, export target-driver parity, ADR-006 resolution, Phase 0 exit,
dependency/license baseline acceptance, or completion/authorization of unrelated
milestones. Subsequent milestone authorization remains a separate decision;
M3's recorded implementation exception, M3 status, and M4 authorization are
unchanged by this acceptance. Existing limitations, exclusions, provisional
components (including `BandLimitedBox4`), and unresolved hardware uncertainties
remain visible and unchanged.
