# Milestone 2 Criterion 2 — Independent Reference Validation

- **Date:** 2026-12-26
- **Scope:** Mandatory Milestone 2 Criterion 2 only (Independent Reference).
- **Status:** **PASS** (superseded by §10 below; historical NOT MET status and
  evidence remain preserved). Earlier status: **NOT MET** — DMC sub-scope
  comparator passed exactly; independent QA
  returned PASS for the DMC sub-scope and **NOT MET** for overall Criterion 2
  because the required versioned base-APU ROM/trace coverage and reproducible
  external capture evidence are incomplete.
- **Decision boundary:** This record does not accept M2, change M1, modify
  Criteria 1/3/4/5, resolve ADR-006, authorize export/driver work, or start M3/M4.
  Prior historical 115-record reports remain preserved; this record supersedes
  only the Criterion 2 adapter interpretation and status.

## 1. Original Criterion 2 acceptance contract

Verbatim roadmap criterion (`docs/13-development-roadmap.md` §4):

> “Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with
> unresolved tracker-critical discrepancy.”

Supporting contract requirements used for this validation:

- `docs/12-testing-strategy.md` §2.2: for the M2 APU-only observer, verify modeled
  DMC sample-reader fetch address/count/cycle events and partition invariance; do
  not infer CPU stall duration; normal 3/4-cycle DMA stalls and special DMA
  cases remain outside M2 observer scope.
- `docs/12-testing-strategy.md` §4.1–4.2: pin ROM/reference versions and
  provenance; record per-fixture region/revision, deterministic/physical reset
  model, CPU/APU alignment and initial state, ordered reads/writes with cycles,
  expected channel state/DAC/status, and reference configuration; compare exact
  integers/state transitions before filtering; resolve reference disagreements
  using NESdev/test-ROM/hardware evidence, not by blindly matching one emulator.
- `docs/01-hardware-research.md` §§7–9, 12: DMC output/reader/rate/status/IRQ,
  `$4015` status semantics, and explicit uncertainty of physical power-on/reset
  state and CPU/APU get-put alignment.
- `docs/17-architecture-decision-records.md` ADR-006 (provisional), ADR-012
  (integer deterministic digital core), ADR-016 (external verification tools).

Criterion 2 PASS required: reference identified/version-pinned/appropriate; all
required ROM/trace coverage present; all 115 known DMC discrepancies resolved or
having a technically justified disposition permitted by the original contract;
no unexplained mismatches; regression tests; reproducible documented commands;
and independent QA PASS.

## 2. Independent reference identity, provenance, and scope

### rsemu DMC reference

| Artifact | Pinned value |
|---|---|
| Reference crate | `rsemu-dev-nes 0.2.2` |
| crates.io checksum | `14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf` |
| Git commit (`.cargo_vcs_info.json`) | `f93443a9a9f0514a8023c0f27938120e2af23349` |
| Required core | `rsemu-core =0.2.3` |
| core checksum | `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c` |
| core commit metadata | `99e1469cc66d76f4ad72d25d65e1284f890a2248` |
| License | MIT (LICENSE carries Karpeles Lab Inc. and gones/Fogleman MIT notices); test-only use; not a legal conclusion |
| Tool isolation | Nested test-only workspace `verification/m2-rsemu-dmc/`, not a root workspace member or production dependency |
| Fixture | `verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json`, SHA-256 `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9` (unchanged) |
| Tool lockfile | SHA-256 `3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2` (unchanged) |

Independence: rsemu-dev-nes is a separately authored third-party emulator
lineage (Karpeles Lab Inc. / gones/Fogleman), independent of ChipComposer code.
Its APU derives from NESdev documentation and cites AccuracyCoin for its
CPU/DMA enable-latch/fetch-spacing constants; it is an independent emulator
model, not physical hardware truth. All sources cited by it are MIT. Its hardware
scope is RP2A03 NTSC and RP2A07 PAL (tool restricts to `ntsc`/`pal`); it excludes
early letterless RP2A03 variants, other Famiclones, the `$4011` write/timer
collision, and RC filters.

### MesenCE pulse reference (supplementary, bounded)

Pinned trace hashes (`crates/nes-apu/tests/fixtures/m2_mesen_pulse_reference_v1/`):
NTSC `02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67`,
PAL `d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921`; source
commit `20ba206cef5ba207c21203176d02cb9f43dda9fb` (MesenCE 2.2.1, GPL-3.0
external executable, not linked). It compares only two pulse DAC outputs at five
checkpoints in both regions. **Reproducibility gap:** generator source, probe
ROM, Lua adapters, MesenCE binary/source, and raw capture directory are not in
the repository and the recorded temporary `/tmp/opencode` evidence path is absent;
only the hashed JSONL traces are checked in. Independent regeneration from the
pinned artifacts cannot currently be verified from the repository.

## 3. Initial 115-mismatch breakdown

Command originally reproduced:

```text
cargo test -p nes-apu --locked --test m2_rsemu_dmc_reference -- --nocapture
```

Initial result: 1 artifact/hash test passed; exact comparator failed with
`mismatch_count=115` (no normalization, tolerance, or cycle shift).

| Scenario | NTSC | PAL | Total |
|---|---:|---:|---:|
| `direct_load_levels` | 0 | 0 | 0 |
| `single_byte_lsb_first_irq_status` | 14 | 12 | 26 |
| `irq_clear_via_4010_control` | 1 | 1 | 2 |
| `loop_reload_no_irq` | 34 | 31 | 65 |
| `rate_index_0_single_byte` | 9 | 9 | 18 |
| `delta_boundary_low_level1_byte00` | 1 | 1 | 2 |
| `delta_boundary_high_level126_byteff` | 1 | 1 | 2 |
| **Total** | **60** | **55** | **115** |

Group breakdown: **18 service-policy** records (12 initial fetch-completion
cycle-0 vs cycle-3 + 6 cycle-0 `$4015`/derived-bit records), **90 reset/output-unit
phase** records (81 output-level events + 2 observations + 7 loop-reload fetch
cycles), and **7 NTSC fixture-horizon** records.

## 4. Root cause by mismatch group (hardware-derived)

Hardware Research and APU Output traced every record. The two ChipComposer DMC
rules already corrected earlier (APU-grid timer input and `$4010` countdown
preservation) showed no residual defect. The residual differences were in the
**reference adapter's declared comparison policy**, not in ChipComposer.

### 4.1 Service policy (18)

- ChipComposer services its declared `DmcMemory` callback synchronously at the
  APU-side reader request condition (`crates/nes-apu/src/dmc.rs:226-281`,
  `lib.rs:464-478`): for a one-byte sample enabled at cycle 0 it consumes the
  byte immediately (`DmcFetch(0,$C000)`), sets final-fetch IRQ, and reports
  `$4015=0x80` on a same-cycle read.
- The prior adapter gated `Apu::dma_complete` on rsemu `DmaRequest.not_before`
  (`ENABLE_LATCH_CYCLES=3`, from rsemu's CPU-facing AccuracyCoin scheduling), so
  it completed at cycle 3 and reported `$4015=0x10` (active, no IRQ) at cycle 0.
- NESdev DMA/DMC (`assets/nesdev/dma/DMA - NESdev Wiki.html:77,87-88,157-195`;
  `APU DMC:479-500`) states a load DMA takes multiple CPU cycles and a CPU cannot
  write and read `$4015` in the same cycle; rsemu's harness completion is its
  test-harness stub, not a hardware get cycle, and rsemu's own CPU/DMA arbiter is
  not used by the adapter.
- Disposition: the original M2 contract explicitly scopes the comparison to
  APU-side modeled reader-fetch events, not CPU/DMA timing. The adapter was
  corrected to declare the same synchronous APU-side byte-service abstraction:
  service a visible request immediately after the tick/operation that creates it,
  in operation order, while preserving rsemu `not_before` as reference metadata.
  This is an APU-only abstraction, not hardware DMA timing evidence. The fixture's
  cycle-0 multiple writes and same-cycle `$4015` write/read remain an abstract
  non-CPU-emittable sequence.

### 4.2 Reset/output-unit phase (90)

- ChipComposer's declared deterministic reset: `apu_phase=0` first APU tick at
  CPU cycle 2; DMC timer starts at rate-0 period (`428`/`398` CPU cycles;
  divider reload `213`/`198`); output unit at an empty-shifter boundary.
- Prior adapter used rsemu cold construction: `put-phase=0` first get cycle 1;
  DMC `timer=0`; `bits_remaining=8`, `silence=true` (eight silent clocks). This
  produced constant phase offsets: NTSC +49 cycles (rate 15), PAL +47 cycles;
  rate 0 first update NTSC 856 local vs 3425 reference; all later periods,
  levels, LSB sequences, and reload addresses matched.
- NESdev (`assets/nesdev/overview/APU - NESdev Wiki.html:533-537`; `DMA:77,87-88`;
  `CPU power up state:166-188,205-245`; `APU DMC:466-478,508`) leaves CPU/APU
  power-on get-put alignment random (two phases) and DMC reset/internal phase
  uncertain or revision-dependent; neither model is demonstrably hardware-wrong.
- Disposition: `docs/12` §4.2 requires a declared deterministic reset model and
  CPU/APU alignment. The adapter now initializes pinned rsemu through public
  `Device::save`/`Device::load` from a runtime-generated pinned `nes.apu` v4
  payload with `put-phase=1`, `ticks=0`, `timer=213/198`, `bits_remaining=1`,
  `silence=true`, and otherwise cold state. Only those two DMC fields are
  patched; layout, length, round-trip, and observable phase behavior are pinned
  by tests. This is a declared comparison policy aligned to ChipComposer, not
  hardware truth and not independent validation of ChipComposer's reset policy.

### 4.3 NTSC fixture horizon (7)

All seven records are in `loop_reload_no_irq` NTSC at unchanged `end_cycle=1700`:
sequence-length counts, missing event/fetch at 1675, conceptual request count,
and final level 16 vs 18. With the local +49-cycle phase, the next local event/
fetch is at cycle 1724, outside the fixed horizon. They are downstream of the
reset-phase policy difference, not a separate DMC defect; the fixture remained
byte-for-byte unchanged.

## 5. Implementation changes (five files)

| Path | Change |
|---|---|
| `verification/m2-rsemu-dmc/src/lib.rs` | Declared deterministic comparison reset initialization via public rsemu save/load; synchronous APU-side DMC byte-service abstraction; updated metadata/limitations; explicit `APU_CLASS.version == 4` guard; refactored helper to resolve nested clippy warning. |
| `verification/m2-rsemu-dmc/src/tests.rs` | Updated golden/status expectations; added reset phase/boundary, snapshot layout/round-trip, synchronous service/status, same-cycle ordering, and loop reload regression tests (8 tests total). |
| `verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json` | Regenerated by the tool's `generate` command; new SHA-256 `e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0`. Never hand-edited. |
| `verification/m2-rsemu-dmc/README.md` | Updated pinned reset/phase/service policy, provenance/history, limitations, independence caveats, hashes, and reproduction notes. |
| `crates/nes-apu/tests/m2_rsemu_dmc_reference.rs` | Updated `EXPECTED_OUTPUT_SHA256` and scope/policy comments only; exact comparison logic/fields unchanged (no tolerance/cycle shift/exclusion). |

Unchanged: DMC fixture SHA-256 `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9`;
tool `Cargo.toml`/`Cargo.lock`; root manifests/lockfile; all ChipComposer
production code (`crates/nes-apu/src/**`, other crates); Criterion 1/3/4/5
fixtures and tests; M1 artifacts; GUI; docs other than this record and status
index entry.

Limitations of the correction: exact agreement validates rsemu's independent
DMC delta/8-bit shifter/empty-buffer cadence/loop/IRQ/reader/status logic under
shared declared reset/service boundaries; it does not independently validate
ChipComposer's reset-phase or synchronous-reader policy, rsemu's
`not_before`/enable-latch/fetch-spacing behavior is deliberately not exercised,
and no hardware DMA/CPU-stall timing is modeled. Snapshot layout offsets are
pinned to rsemu-dev-nes 0.2.2 / rsemu-core 0.2.3 and fail closed via runtime
assertions/tests; any pin change requires revalidating layout and regenerating
expected output.

## 6. Final comparator and regression results

| Command | Observed result |
|---|---|
| `cargo test -p nes-apu --locked --test m2_rsemu_dmc_reference -- --nocapture` | Exit 0 — 2 passed; exact comparison matched on declared scope; **0 mismatches**; 7 scenarios / 14 results; fixture hash `641ce945…`; expected hash `e0577be8…` |
| `cargo test --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked` | Exit 0 — 8 passed, 0 failed |
| `cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- check verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json` | Exit 0 — `result=match`; fixture `641ce945…`; output `e0577be8…` |
| `cargo test -p nes-apu --locked` | Exit 0 — 85 passed, 0 failed |
| `cargo test -p nes-apu --locked --test m2_mesen_pulse_reference` | Exit 0 — 1 passed |
| `cargo test --workspace --locked --no-fail-fast` | Exit 0 — 351 passed, 0 failed, 1 ignored (`regenerate_golden_fixture`) |
| `cargo fmt --all -- --check` | Exit 0 |
| `cargo check --workspace --locked` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo fmt --manifest-path verification/m2-rsemu-dmc/Cargo.toml -- --check` | Exit 0 |
| `cargo clippy --manifest-path verification/m2-rsemu-dmc/Cargo.toml --all-targets --locked -- -D warnings` | Exit 0 after helper refactor |

Regression tests added in the verification tool cover: declared reset timer
phase and empty-boundary load for NTSC/PAL at rates 15 and 0; pinned v4 payload
length/layout/round-trip and only-two-field mutation; synchronous same-cycle
service and status (`0x80` non-loop IRQ, `0x10` loop active); loop reload
request/completion cycles; and output-clock request service before same-cycle
fixture observations/reads (including a 17-byte final reload).

Toolchain note: verification ran on system `cargo/rustc 1.101.0`; the repository
`rust-toolchain.toml` pins `1.100.1`, which is not installed in this environment
and no `rustup` is available. This is an environment limitation, not a pass.

## 7. Independent QA verdict

`chipcomposer-qa-verification` performed a read-only independent review and
reproduction of all commands above, verified the five changed paths, artifact
hashes, exact comparator diff, no fixture/pin/production changes, no comparison
weakening, and honest documentation of shared reset/service boundaries.

**QA verdict:**

- **DMC sub-scope comparator (bounded independent DMC differential under declared
  shared reset/service boundaries): PASS.**
- **Overall M2 Criterion 2 (Independent Reference): NOT MET.**

QA’s unmet-requirement reasons:

1. No chosen, complete versioned base-APU ROM/trace scope is present. Available
   independent evidence is only the DMC-only rsemu differential and a highly
   bounded MesenCE pulse differential (two pulses, constant volume, one duty/timer
   setup, nine writes/five checkpoints per region).
2. Missing independent coverage for tracker-critical base-APU behavior: pulse
   sweep/envelope/length/frame/status races; triangle; noise (LFSR modes/periods);
   frame counter events/delayed `$4017`; deeper DMC cases (multi-byte buffering,
   address increment/`$FFFF→$8000` wrap, lengths 17/4081, disable/restart/buffered
   preservation); combined nonlinear mixer; and PCM/filter comparison (Criterion 5
   remains separate and blocked).
3. MesenCE trace generator/ROM/Lua adapters/binary/source are not checked in or
   independently rebuildable; only static hashed traces are present.
4. The rsemu adapter now shares ChipComposer's declared reset/service boundaries;
   exact agreement does not independently validate those policy choices.
5. Historical in-tree status/decision records still describe the prior 115-record
   failing comparator; this record and the implementation status index are the
   Criterion 2 status updates. An explicit owner acceptance decision remains
   required for the changed adapter policy and any narrowed Criterion 2 scope.

## 8. Exact Criterion 2 status

**M2 Criterion 2 is NOT MET.** The DMC sub-scope comparator blocker is resolved
and independently verified as PASS, with reproducible exact evidence and
regression tests, but the required complete independent base-APU trace coverage,
reproducible external capture, and owner acceptance for the shared-policy scope
remain outstanding.

**M2 Criterion 2 is accepted only if independent QA returns PASS.** Independent QA
returned NOT MET for the overall criterion; therefore Criterion 2 is not accepted.
Milestone 2 is not complete or accepted; Criteria 1, 3, 4, and 5 were not modified
by this work, ADR-006 remains provisional, and M3/M4 are not started or extended.

## 9. Follow-up after remaining-coverage investigation (2026-12-26)

The subsequent bounded reference-coverage investigation confirmed that pinned
`rsemu-dev-nes 0.2.2` / `rsemu-core 0.2.3` exposes enough public snapshot/channel
surface for a full base-APU/deeper-DMC digital corpus, and re-verified MesenCE
2.2.1 source/release/binary hashes with headless execution. It also established
that the same corpus exposes confirmed ChipComposer hardware-behavior defects
(frame IRQ inhibit/read-clear timing, triangle timer free-run while gated, noise
`$400E` divider preservation, pulse sweep low-timer update muting), genuine
uncertainties (triangle reset DAC policy, `$4017` inhibit/mode timing within the
3/4-cycle window, frame-clock vs channel-timer ordering), physically different
mixer formulas (primary NESdev formula vs lookup approximation), and
non-comparable PCM/filter chains. Correcting these requires production APU
changes plus coordinated updates to existing Criteria 1/5 fixtures/goldens,
which are outside this task's authorization; mixer/PCM acceptance also requires
owner-approved comparison/tolerance policy. MesenCE's original probe artifacts
remain unrecoverable, though a new reproducible probe corpus is feasible.

The exact decision items, evidence, consequences, and proposed corpus are
recorded in
[`milestone-2-criterion-2-owner-decision-request.md`](milestone-2-criterion-2-owner-decision-request.md).
No owner approval is assumed; **Criterion 2 remains NOT MET** pending those
decisions.

## 10. Final closure addendum (2026-12-26) — PASS

The owner approved all C2-D1–D8 decisions in
`docs/implementation/milestone-2-owner-decisions.md` §5. The approved production
hardware corrections (frame IRQ inhibit/read-clear, triangle reset/timer,
noise `$400E`, pulse sweep low-timer muting), causal Criterion 1/3/5 golden
refreshes, new reproducible rsemu base-APU corpus (30 scenarios × NTSC/PAL,
quantitative mixer bounds, shared-algorithm PCM), preserved DMC corpus, and
reproducible external-MesenCE CPU probe corpus were implemented and verified in
`docs/implementation/milestone-2-criterion-2-implementation-and-evidence.md`.

Final independent QA initially returned NOT MET for two base-corpus fixture
defects (combined/PCM scenarios enabled channels after length loads; noise
shift #30/#31 checkpoints at wrong cycles). Both were corrected, regenerated,
pinned, and re-verified; independent QA then returned **PASS** for M2 Criterion
2 on the owner-approved scope and documented exclusions. QA reproduced all
reference comparators/tool checks and workspace tests (370 passed, 0 failed,
3 ignored; fmt/check/clippy clean; system toolchain 1.101.0 with pin 1.100.1
unavailable).

**Exact final status: M2 Criterion 2 = PASS.** This does not accept M2 overall
or alter Criteria 1, 3, 4, or 5; ADR-006 remains provisional, M1 remains
closed, and M3/M4 are unchanged.
