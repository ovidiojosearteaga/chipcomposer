# M2 Criterion 2 — Owner Decision Request: Remaining Independent Reference Coverage

- **Date:** 2026-12-26
- **Scope:** Mandatory Milestone 2, Criterion 2 only.
- **Status:** **NOT MET — awaiting explicit owner decisions.** No owner approval is
  assumed. No production APU behavior, public API, Criterion 1/3/4/5 fixture,
  golden, M1, M3/M4, GUI, or playback code has been changed by this follow-up.
- **Preserved baseline:** the DMC sub-scope comparator and adapter remain
  passing exactly under the previously recorded declared reset/service policy
  (`docs/implementation/milestone-2-criterion-2-independent-reference.md`).
  The only code follow-up since the prior QA pass was a behavior-preserving
  helper refactor in `verification/m2-rsemu-dmc/src/lib.rs` to clear the nested
  tool’s `too_many_arguments` lint; fixture, expected output, comparator logic,
  and reference behavior are unchanged.

This record resolves the remaining Criterion 2 reference questions only so far
as evidence and a proposed corpus allow. Closing Criterion 2 now requires owner
authorization for production hardware-accuracy corrections and for comparison
policies/tolerances that this task is not authorized to assume. It is not
another general audit; it records the exact decisions needed to finish Criterion
2.

## 1. Preserved DMC evidence

Unchanged and still passing:

- Reference pins: `rsemu-dev-nes 0.2.2` / `rsemu-core =0.2.3`.
- Adapter: `verification/m2-rsemu-dmc/` (8 tests passing).
- Comparator: `crates/nes-apu/tests/m2_rsemu_dmc_reference.rs` (2 tests passing,
  0 mismatches).
- Fixture hash unchanged:
  `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9`.
- Expected output hash:
  `e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0`.

## 2. Reference inventory and verified capabilities

| Reference | Pinned identity / license | Verified capability | Known limitations |
|---|---|---|---|
| `rsemu-dev-nes 0.2.2` + `rsemu-core 0.2.3` | crates.io checksums `14302a3f…cebf` / `539a6bab…a2f2c`; commits `f93443a9…3349` / `99e1469c…2248`; MIT; test-only nested workspace | Public `Apu` register/advance/status/audio APIs; public `Pulse`, `Triangle`, `Noise`, `FrameCounter`, `Dmc`, `mixer` modules; full `nes.apu` v4 snapshot through public `Device::save/load` (171-byte payload; components decode via public `load` methods); NTSC/PAL (Dendy excluded by tool) | No direct `Apu` channel accessors; snapshot layout is pinned/version-coupled; no post-DAC filter applied in APU crate; mixer uses NESdev lookup approximation `95.52`/`163.67`; excludes `$4011` collision, early 2A03 noise variant, DMA stop bugs; explicit CPU/DMA timing remains out of M2 observer scope |
| MesenCE 2.2.1 | source commit `20ba206c…`; source archive SHA `10ee4c0e…`; Linux release zip SHA `c88ff4d2…`; extracted binary SHA `64bc63dc…`; GPL-3.0 external tool | Archives downloaded and all hashes re-verified; binary runs headless on this host with portable `settings.json`; CPU-emitted ROMs + Lua callbacks + `getState()` channel/frame maps + CPU test-mode `$4018-$401A` normal reads verified | Original `m2_pulse_spike` generator/ROM/Lua/raw capture artifacts are not recoverable from repository; no arbitrary cycle injection, cycle-0/tied multiwrite, exact v1 replay, or headless PCM capture; GPL source/binary must stay external, not vendored/linked |
| AccuracyCoin | commit `725a87f04f9162a46c665d032056f3b1858281cb`; repo archive SHA `5fe9253e…`; `AccuracyCoin.asm` SHA `ce8a3d9d…`; `AccuracyCoin.nes` SHA `f85ef400…` | External hardware-test evidence for frame IRQ inhibit/read races and `$4017` delays on NTSC RP2A03G | **Not plain MIT:** `MIT + NO CLAUDE License (MITNC-1.0)` with excluded-party terms. Do not check in source/ROM/derivatives without legal review. No triangle, noise, sweep, envelope, or linear-counter tests. |

## 3. Proposed reproducible Criterion 2 corpus (pending decisions)

A new sibling nested test-only workspace (for example
`verification/m2-rsemu-base-apu/`) with its own exact pins/lockfile, fixture,
generated expected output, README, and tests can preserve the DMC tool
byte-for-byte while covering:

- **Pulse:** duties 0–3 incl. inverted duty 3; timer boundaries `t=0/7/8/2047`;
  `$4003` phase/envelope restart; length/enable/halt; envelope start/decay/
  loop/constant; sweep P1/P2 negate, `S=0`, negative clamp, target overflow
  muting, divider/reload, low-timer muting; frame-clock ordering.
- **Triangle:** 32-step sequence, CPU-rate timer, linear counter control/reload/
  order, length, held DAC, pause/resume timer phase, reset phase/DAC policy.
- **Noise:** normal 32767 / short 93 and 31 sequences, mode switch preserving
  LFSR, NTSC/PAL period tables, envelope/length/output gate, `$400E` mid-countdown
  divider behavior.
- **Frame/status:** NTSC/PAL 4-step and 5-step event tables; delayed `$4017` 3/4
  cycles; M=1 immediate clocks; IRQ inhibit behavior; `$4015` read/write/open-bus
  bit 5; same-cycle assertion reads; get/put clear races.
- **Deeper DMC:** multi-byte buffering; length 1/17/4081; address increment and
  `$FFFF→$8000` wrap; disable/restart/buffered preservation; mid-countdown
  `$4010`; loop/IRQ/status. (Scratch comparisons verified these align under the
  existing declared reset/service policy; abort-DMA window remains outside M2
  APU-only scope.)
- **Combined mixer:** exact per-channel digital levels first; cross-formula
  comparison only under an owner-approved metric/tolerance policy (see §5).
- **PCM/filtering:** separate documented renderer/metric policy only (see §6).

Fixture/output design: cycle-ordered NTSC/PAL scenarios, immutable DMC memory
segments, exact integer/sequence comparison for digital surfaces with no
tolerance/cycle shift/normalization, fail-closed schema/hash/layout/round-trip
tests, and explicit separation of reference metadata.

## 4. Reference-exposed behavior discrepancies requiring decision

Hardware Research adjudicated these against archived NESdev, pinned rsemu,
pinned MesenCE source, and pinned AccuracyCoin test-ROM evidence. No production
fix has been applied.

| # | Behavior | ChipComposer current | rsemu / MesenCE | Evidence | Verdict / confidence | Impact if ChipComposer is fixed |
|---|---|---|---|---|---|---|
| 1 | Frame IRQ flag while inhibit set | Suppresses `frame_irq` entirely when inhibit set (`frame_counter.rs:112-117`) | rsemu sets flag at last 3 positions and only gates IRQ line; MesenCE sets flag, clears at step 5 if inhibited | AccuracyCoin I–M (`AccuracyCoin.asm:10796-10882`) explicitly expects `$4015.6=1` at 29828/29829, cleared 29830, line not asserted; archived NESdev table says set only if I clear (outdated/incomplete) | **Confirmed ChipComposer defect, high confidence (NTSC RP2A03G)** | `frame_counter.rs`, `nes-hardware/src/frame.rs`, `lib.rs` read path; update `noise_frame_counter_trace.rs`, `region_matrix.rs`, `docs/01`; status goldens |
| 2 | Frame IRQ clear on `$4015` read / get-put race | Clears immediately unless same cycle as assertion (`frame_counter.rs:124-132`) | rsemu arms clear for next get cycle with set-wins; MesenCE arms next APU boundary | AccuracyCoin tests 6–7/E–H (`10591-10639`, `10729-10795`) | **Confirmed ChipComposer defect, high confidence** | Same frame files; double-read/race tests; likely status fixtures only |
| 3 | Triangle timer while length/linear gated | Timer freezes (`triangle.rs:94-119`) | rsemu and MesenCE timer runs unconditionally; only sequencer step/output gated | NESdev APU glossary/Triangle + docs/01; no AccuracyCoin triangle test | **Confirmed ChipComposer defect, medium-high confidence** | `triangle.rs`; add resume-phase test; own-goldens/PCM likely affected (`representative_trace_v1`, engine golden, M2 composition v1/v2) |
| 4 | Triangle reset DAC/phase | `sequence_step=0` but held `output=0`; first active step 14 (skips table step 15) | rsemu reset step0/output15; MesenCE reset output0 (same as ChipComposer) | NESdev reset row says phase 0/output 15; power-on phase unspecified; hence reset policy choice | **Uncertain/reset-policy decision, medium confidence** | Changing to output15 changes default mixer DC baseline and many PCM/checkpoint goldens (`pulse_triangle_*`, representative trace, engine golden, M2 v1/v2) |
| 5 | Noise `$400E` write vs divider countdown | Resets `timer_counter = period` (`noise.rs:101-110`) | rsemu/MesenCE preserve current countdown; apply new period on reload | NESdev APU glossary: changing divider reload value does not affect counter; docs/01; no AccuracyCoin noise test | **Confirmed ChipComposer defect, high confidence** | `noise.rs`; add mid-countdown test; strongly affects own-goldens (`representative_trace_v1`, engine golden, M2 v1/v2) |
| 6 | Pulse sweep half-frame update at `t<8` | Update check omits current `t<8` muting (`sweep.rs:44-56`; output mutes separately) | rsemu/MesenCE include `t<8` in update muting check | NESdev Pulse sweep update requires not muting; docs/01 lists both muting conditions; no AccuracyCoin sweep test | **Confirmed ChipComposer defect, high confidence** | `sweep.rs`; add boundary test; existing sweep-shift-0 fixtures likely unchanged, verify |
| 7 | `$4017` inhibit/mode timing within 3/4-cycle window | Mode and inhibit/flag clear apply only at delayed effective cycle (`frame_counter.rs:64-95`) | rsemu sets inhibit+clears IRQ immediately, mode immediate; MesenCE inhibit/clear immediate, mode delayed; all delay sequence reset/M=1 clocks 3/4 cycles | NESdev says 3/4-cycle effects; AccuracyCoin only tests reads outside the ambiguous +1/+2 window; no direct evidence | **Uncertain; hardware timing test required** | Would change `frame_counter.rs`/`lib.rs` frame-write semantics and potentially goldens if changed |
| 8 | Frame quarter/half clock vs channel-timer ordering on same cycle | Advances channel timers first, then applies frame clocks (`lib.rs:193-236`) | rsemu/MesenCE apply frame clocks before channel timers | NESdev not explicit; AccuracyCoin has no same-cycle ordering test | **Uncertain; hardware audio-phase test required** | Would change `lib.rs` ordering; affects triangle/pulse/noise output phase and goldens |

Confirmed items 1, 2, 3, 5, and 6 are tracker-critical hardware-behavior
differences, not merely reference-adapter policy differences. Item 4 materially
changes the mixer DC baseline. Items 7–8 make some narrow frame/status/order
coverage unresolved until evidence exists or the owner sets a declared
comparison policy. The existing Criterion 2 comparator does not cover these
areas, so its PASS remains valid only for its bounded DMC scope.

## 5. Combined nonlinear mixer policy (owner decision required)

- ChipComposer implements the primary NESdev formula (`95.88`/`159.79`, fixed
  point micro units, canonical i16; `crates/nes-apu/src/mixer.rs`).
- rsemu implements NESdev’s documented **lookup approximation**
  (`95.52`/`163.67`, Q16; `src/apu/mixer.rs`). NESdev labels it an approximation
  within about 4%; docs/01 explicitly forbids confusing lookup constants with
  the primary formula.
- Exact equality across these different documented formulas is impossible
  without changing one implementation. Exhaustive enumeration of all
  8,388,608 legal channel-level combinations in scratch found material,
  reproducible differences (order of hundreds of i16 units at extremes and
  low-level relative differences); the exact bound must be recomputed and
  pinned by the final verification tool rather than chosen informally.
- Production mixer constants must not be changed to match an emulator.
- Options: (a) exact per-channel digital levels plus deterministic cross-formula
  diagnostic/bound only (no mixer PASS claim), (b) owner-approved fixture-specific
  normalized tolerance derived from the exhaustive table and documented under
  `docs/12` §4.3, or (c) acquire a same-formula independent mixer reference.

## 6. PCM/filtering policy (owner decision required)

- rsemu exposes raw mixed Q16 at one sample per APU get cycle, unfiltered by the
  APU crate; its host audio adapter declares a 90/440 Hz HP + 14 kHz LP chain
  and resampler. ChipComposer renders canonical i16 at host rates with exact
  rational phase (`Trace` point sample or provisional `BandLimitedBox4` 4x box
  average) and no RC analog filter. MesenCE headless runner exposes no PCM.
- Bit-identical PCM is therefore not technically valid across implementations.
  `docs/12` §4.3 permits same-algorithm comparison or different-renderer metric
  comparison with documented sample rate, phase, format, scaling, filter
  config, alignment, and fixture-specific empirically justified tolerances.
- Options: (a) raw/unfiltered normalized mixer + same-algorithm Trace/Box4
  renderer check under a shared documented algorithm, (b) `docs/12` §4.3
  category-3 metric comparison with owner-approved methods/tolerances, (c) defer
  filtered PCM evidence to Criterion 5, or (d) separately authorize a filter
  reference. `BandLimitedBox4` remains provisional; no emulator PCM is hardware
  truth.

## 7. MesenCE reproducibility decision

Restored/verified from network: pinned source archive, release archive, and
extracted binary match all recorded hashes; binary runs headless with portable
`settings.json` and reproduces CPU-emitted register callbacks/state/test-mode
reads. Recoverable from repository: only the static hashed JSONL traces. The
original probe generator/ROM/Lua/raw capture bytes are gone and their exact
hashes cannot be reconstructed from traces.

Options:

- **A:** preserve old traces as immutable historical evidence and document that
  they are not independently regenerable; rely on rsemu for reproducible
  Criterion 2 coverage.
- **B:** add a new project-owned, separately versioned reproducible MesenCE
  CPU-emitted probe corpus (Rust generator, NROM `.nes`, Lua adapter,
  `settings.json`, expected traces, hashes, README provenance/license note) and
  run it with the hash-verified external pinned binary; do not vendor GPL
  binary/source or AccuracyCoin ROM/source.
- Either way, MesenCE cannot supply exact v1 composition replay, arbitrary
  cycle-0/tied writes, or headless canonical PCM.

## 8. Exact owner decisions requested

| ID | Decision | Consequences |
|---|---|---|
| **C2-D1** | Adopt rsemu 0.2.2/0.2.3 as primary Criterion 2 independent digital oracle for the full base-APU/deeper-DMC corpus, or require another reference/route; approve corpus file layout (new sibling nested workspace + comparator test). | Enables reproducible full digital corpus; shared reset/service policies and independence limits must be documented; preserved DMC tool stays untouched. |
| **C2-D2** | Authorize production APU corrections for confirmed defects 1, 2, 3, 5, 6, and authorize updating affected Criteria 1/3/5 tests/fixtures/goldens and docs/01 where hardware evidence requires it (or explicitly accept/document them as non-hardware limitations if contract permits). | Production changes alter `nes-apu`/`nes-hardware` behavior and several own-goldens including Criterion 5 v1/v2 local PCM. Without approval these remain unresolved tracker-critical discrepancies and Criterion 2 cannot pass. |
| **C2-D3** | Decide triangle reset DAC/phase policy (hardware reset output15 requiring broad golden updates, or declared deterministic non-physical output0 policy), and decide how to resolve uncertain items 7–8 (`$4017` inhibit/mode timing; frame-clock vs channel-timer ordering) — hardware timing measurement/test or declared comparison scope exclusion/policy. | Determines whether mixer/PCM baseline aligns and whether frame/status/ordering fixtures can pass; no silent assumption of emulator majority. |
| **C2-D4** | Approve combined mixer comparison policy: diagnostic/bound only, or documented fixture-specific normalized tolerance derived from exhaustive formula delta; confirm production formula unchanged. | Required for combined mixer coverage claim; avoids prohibited formula change and unapproved tolerance. |
| **C2-D5** | Approve Criterion 2 PCM/filter comparison scope/policy and tolerances (shared-algorithm check, category-3 metrics, defer to Criterion 5, or new filter reference). | Required for PCM/filter claim; keeps PCM distinct from hardware truth and `BandLimitedBox4` provisional. |
| **C2-D6** | Decide MesenCE route A (historical non-regenerable + rsemu primary) or B (new reproducible probe corpus); confirm external GPL tool boundary and any use of AccuracyCoin as external cited evidence only under its actual MITNC-1.0 license. | Resolves reproducibility gap and provenance/license boundary. |
| **C2-D7** | Approve extended shared reset/service/order comparison policies and documented independence limitations for the new corpus; confirm owner acceptance record for the already-implemented DMC adapter correction. | Records that shared boundaries validate rsemu logic under declared conditions, not ChipComposer reset/service policy or hardware truth. |
| **C2-D8** | Confirm whether, after approved fixes/evidence, the chosen Criterion 2 scope is sufficient for PASS (with any explicit exclusions such as `$4011` collision, CPU/DMA stall timing, early noise variant, analog filter truth, MesenCE static trace). | Avoids silently narrowing the acceptance contract; required before QA acceptance. |

## 9. Current exact status

**M2 Criterion 2 remains NOT MET.** The DMC sub-scope is preserved PASS. The
remaining blockers are:

1. Owner authorization for production hardware-accuracy corrections
   (confirmed frame/triangle/noise/sweep discrepancies) and resulting updates to
   affected Criteria 1/3/5 fixtures/goldens — currently outside this task's
   preservation boundaries.
2. Owner decisions on uncertain hardware timing/rules (triangle reset policy,
   `$4017` inhibit/mode window, frame-vs-timer ordering), mixer tolerance, and
   PCM/filter comparison policy.
3. Owner decision on MesenCE reproducibility route and recording of the shared
   reset/service comparison policy.
4. Implementation of the approved new reproducible base-APU reference corpus
   and independent QA PASS afterward.

No production code, public API, DMC evidence, or other criteria were modified.
No owner approval is assumed.
