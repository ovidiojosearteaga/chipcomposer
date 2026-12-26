# ChipComposer — Milestone 2 Independent Audit

- **Audit date:** 2026-12-22
- **Verdict:** **NOT MET**
- **Scope:** Mandatory Milestone 2 / Phase 2A and 2B in `docs/13-development-roadmap.md` §4.

## Executive verdict

The published M2 acceptance criteria are not satisfied. Current code and tests demonstrate a useful headless prototype, and offline rendering matches manually stepped output for the tested timeline and block partitions. However, the DMC output unit replaces its active shift-register byte on each timer clock, so DMC sample playback does not emit the required eight bits per fetched byte. Further DMC IRQ and stop-playback discrepancies remain against the project's NESdev-backed hardware reference. No selected, independently verified ROM/trace corpus is evidenced; the required callback/performance baseline was neither measured nor approved; and there is no representative composition/reference render comparison.

The workspace test suite passes, but passing tests do not establish hardware accuracy when a test asserts behavior contrary to the reference. In particular, `dmc_irq_status_is_reported_and_cleared_by_status_read` passes by checking an incorrect DMC IRQ rule.

The roadmap labels its sequencing and acceptance gates **proposed** (`docs/13-development-roadmap.md:3`). ADR-006 remains provisional (`docs/17-architecture-decision-records.md:60-67`), and the implementation index describes Phase 2A/2B as complete only for declared pre-gate prototype scope (`docs/implementation/README.md:15-17, 57-70`). No M2 owner acceptance/closure record was found. This report evaluates the five published M2 criteria; it does not grant formal milestone acceptance or resolve any owner decision.

## Exact M2 acceptance criteria and status

| # | Roadmap acceptance criterion (verbatim) | Status | Evidence |
|---|---|---|---|
| 1 | “All base channel/frame/mixer unit tests pass NTSC/PAL.” | **NOT MET** | `cargo test --workspace --locked` passes, but the DMC output implementation and IRQ test expectations contradict documented behavior, and required DMC/region/race cases are missing. See C-01, H-01, H-02, M-01 and M-03. |
| 2 | “Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with unresolved tracker-critical discrepancy.” | **NOT MET** | The only checked-in APU trace fixture is explicitly a self-golden/documentation-derived fixture, not an independently validated ROM/reference corpus. The DMC output-unit defect and IRQ/stop discrepancies remain unresolved. See C-01, H-01, H-02 and H-03. |
| 3 | “Offline and manually stepped RT output identical across block partitions.” | **PASS — tested fixture scope only** | `crates/nes-engine/tests/engine.rs:48-64` asserts exact PCM equality for offline and manual stepping across fixed/irregular partitions; `crates/nes-engine/tests/engine.rs:245-284` checks `BandLimitedBox4` partition invariance. The manual helper constructs `TimelineContext` directly rather than comparing against a factory-prepared context; the factory test (`engine.rs:175-195`) checks nonzero output, not PCM equality. The tested timeline is NTSC and schedules its operations at cycle 0; this is not device-output or broad scheduling evidence. |
| 4 | “Steady-state callback allocation guard reports zero; initial latency/CPU/xrun baseline approved.” | **NOT MET** | Zero-allocation tests exercise engine stepping and format conversion separately, not the actual CPAL callback end-to-end. The Phase 2B report explicitly states that no real-callback allocation/deadline baseline or device/xrun test was run (`docs/implementation/phase-2b-headless-engine-audio-output.md:124-128`). No approved measurements/baseline are recorded. See H-04. |
| 5 | “Representative composition render matches established reference under documented digital/filter comparison.” | **NOT MET** | No representative composition/reference comparison or documented tolerance/result was found. The available PCM hash is a self-golden register trace; `BandLimitedBox4` is explicitly an unverified prototype approximation. See H-05. |

## Findings

The Critical finding below blocks the M2 DMC channel acceptance scope. High findings directly block one or more M2 acceptance criteria; Medium findings are material M2 implementation or evidence gaps.

### Critical

#### C-01 — DMC output unit overwrites bytes before consuming their bits

**Type:** Core implementation defect; tracker-critical; blocks criteria 1 and 2.

- In `Dmc::clock_output` (`crates/nes-apu/src/dmc.rs:218-245`), whenever `buffer` is empty a byte is fetched and placed in the buffer, then `buffer.take()` immediately loads it into `shift_register` and sets `bits_remaining` to 8. On the next DMC timer clock, the buffer is empty again, so another byte is fetched and overwrites the still-active shift register before its remaining seven bits have been emitted.
- As a result, `bytes_remaining`, address advancement, and sample-end/loop processing advance at the output-bit clock rate rather than once per eight output clocks. The shifter emits at most one bit from each fetched byte; after the final byte, the `bytes_remaining == 0` path (`dmc.rs:218-222`) returns before remaining shift bits can play.
- NESdev's local APU DMC snapshot describes the output unit loading the sample buffer only after all eight shift-register bits are spent, and remaining inactive for eight timer clocks if the buffer is empty (`assets/nesdev/channels/APU DMC - NESdev Wiki.html:466-478`). Its memory-reader section describes fetching when the buffer is empty and bytes remain (`assets/nesdev/channels/APU DMC - NESdev Wiki.html:479-500`).
- Existing DMC unit/integration tests inspect first-fetch/address/IRQ or single-step outcomes but do not assert LSB-first consumption of a complete byte, eight output clocks per byte, or correct empty-buffer intervals (`crates/nes-apu/src/dmc.rs` tests; `crates/nes-apu/tests/dmc_mixer_pcm.rs`). The versioned PCM fixture is generated by this implementation and cannot expose the defect by self-comparison.
- The independent QA reviewer confirmed this finding in a targeted follow-up: the current path loads a new byte and resets the bit count on each `clock_output` call, whereas the NESdev snapshot requires all eight bits to be spent before loading the next byte. No tests were run for that follow-up.

**Impact:** DMC playback does not reproduce the encoded sample stream or timing, making the DMC channel materially nonfunctional for its M2 purpose. DMC-containing PCM and IRQ timing derived from this path are not hardware-conformance evidence.

### High

#### H-01 — DMC IRQ status side effects contradict hardware

**Type:** Implementation defect and contradictory test/API evidence; blocks criteria 1 and 2.

- `crates/nes-apu/src/lib.rs:391-401` reports the DMC IRQ in `$4015` status and then clears it on a read.
- The DMC IRQ clear paths required by hardware are missing: `write_status` (`crates/nes-apu/src/lib.rs:438-443`) only toggles channel enable bits, and `Dmc::write_control` (`crates/nes-apu/src/dmc.rs:123-129`) does not clear a pending IRQ when `$4010.7` is cleared.
- `crates/nes-apu/tests/dmc_mixer_pcm.rs:63-76`, `dmc_irq_status_is_reported_and_cleared_by_status_read`, asserts the incorrect read-clears behavior. Thus the passing suite encodes rather than detects the discrepancy.
- The project's hardware summary says `$4015` read clears frame IRQ, not DMC IRQ, and DMC IRQ clears on `$4015` write or clearing `$4010.7` (`docs/01-hardware-research.md:263-270, 293-307`). The official NESdev APU/APU DMC references state the same: [APU — Status](https://www.nesdev.org/wiki/APU#Status), [APU DMC — sample playback/status](https://www.nesdev.org/wiki/APU_DMC#Sample_playback_control,_status_(4015,_read/write)).
- The proposed, non-frozen API text at `docs/16-api-contracts.md:358-371` also says the read clears DMC IRQ; this conflicts with the hardware summary and must not be treated as an approved hardware rule.

**Impact:** DMC IRQ state can be lost on a status read and can remain pending after the hardware-defined clear operations. The corresponding unit test is not valid evidence of NES behavior.

#### H-02 — Disabling DMC truncates buffered output

**Type:** Implementation defect; blocks criteria 1 and 2.

- `Dmc::set_enabled(false)` (`crates/nes-apu/src/dmc.rs:143-155`) clears the sample buffer, sets `bits_remaining` to zero, and sets silence immediately. `clock_output` also returns without processing output when `enabled` is false (`dmc.rs:209-217`).
- The hardware summary states that clearing DMC enable sets bytes remaining to zero but leaves the output level, sample buffer, and shift register; already-buffered bits can finish (`docs/01-hardware-research.md:263-270`). NESdev describes `$4015` disable as preventing the next fetch, not discarding the active output byte ([APU — Master Control/Status](https://www.nesdev.org/wiki/APU#Status)).
- No test covers disabling with bits remaining in the shift register; `docs/12-testing-strategy.md:57-63` calls for DMC stop/restart/status coverage.

**Impact:** A DMC cut/disable can end a byte earlier than the documented hardware behavior, changing the audible trace and subsequent sample behavior.

#### H-03 — No selected independent ROM/trace conformance scope or resolution record

**Type:** Missing acceptance evidence; blocks criterion 2.

- `crates/nes-apu/tests/pulse_triangle_reference.rs:1-14` labels its reference as hand-authored/documentation-derived, not an emulator or ROM conformance oracle.
- `crates/nes-apu/tests/golden_trace.rs:1-4, 62-89` labels the versioned PCM fixture a self-golden. `docs/implementation/phase-2a-dmc-mixer-pcm.md:45-52, 80-90` and `phase-2b-headless-engine-audio-output.md:132-133` explicitly say no external ROM/emulator conformance was run.
- Independent QA's read-only artifact search found no checked-in `.nes`, `.rom`, `.wav`, `.pcm`, or standalone `.trace` file outside `target/`; no exact ROM/reference version, config, hash, or comparison result was evidenced.
- The accuracy target and acceptable exceptions remain an open question (`docs/15-risks-and-open-questions.md:63-70`); the roadmap requires a chosen versioned scope, and ADR-006's accuracy/RT selection gate remains open (`docs/17-architecture-decision-records.md:60-67`).

**Impact:** There is no independent evidence that the APU passes a chosen hardware trace scope or that tracker-relevant discrepancies have been resolved. The DMC byte/bit sequencing defect and IRQ/stop discrepancies in C-01/H-01/H-02 remain unclassified by an approved accuracy profile.

#### H-04 — Required real-time performance baseline was not measured or approved

**Type:** Missing acceptance evidence and owner approval; blocks criterion 4.

- `crates/nes-engine/tests/engine.rs:228-242` measures allocations during `TimelineContext::process_mono_frames`; `crates/nes-audio-output/tests/output.rs:73-96` measures `DeviceFormatConverter` with a test `Ramp` engine. These are useful component checks but do not guard the actual CPAL callback path (`crates/nes-audio-output/src/lib.rs:245-269`; controller callback at `crates/nes-audio-output/src/controller.rs:418-433`).
- The Phase 2B report says no real callback allocation/deadline baseline, physical-device test, or xrun test was run (`docs/implementation/phase-2b-headless-engine-audio-output.md:124-128`).
- No latency, callback CPU, or xrun measurements or approved baseline were found. Reference systems/workloads are not established (`docs/04-non-functional-requirements.md:6-16`); CPU targets remain provisional (`docs/04-non-functional-requirements.md:43-49`); OS/device and budget decisions remain open (`docs/15-risks-and-open-questions.md:72-88`).

**Impact:** Component-level zero-allocation checks cannot satisfy the explicit callback and approved-baseline gate. The project has no evidence to support a latency/CPU/xrun performance claim.

#### H-05 — No representative composition/reference comparison

**Type:** Missing acceptance evidence; blocks criterion 5.

- The only checked-in APU PCM fixture is a cycle-stamped register trace with a stored digest (`crates/nes-apu/tests/fixtures/representative_trace_v1.json:1-30`), not a representative composition compared with an established reference. The engine golden reuses this same fixture (`crates/nes-engine/tests/engine_golden.rs:37-65`), and the fixture's DMC output is also affected by C-01.
- The phase reports identify the digest as a self-golden, not external conformance (`docs/implementation/phase-2a-dmc-mixer-pcm.md:45-52`; `phase-2b-headless-engine-audio-output.md:132-133`).
- `BandLimitedBox4` is a four-point box-average prototype, not a verified sinc/band-limited renderer (`docs/09-audio-engine-specification.md:214-220`; `docs/implementation/phase-2b-headless-engine-audio-output.md:121-123`). No digital trace comparison, named reference renderer/filter configuration, tolerance, or comparison result for a representative composition was found.

**Impact:** A hash proves regression stability against this implementation's own stored output; it does not establish agreement with a reference composition or renderer.

### Medium

#### M-01 — Same-cycle frame IRQ read race is not modeled as documented

**Type:** Implementation/verification discrepancy; affects criterion 1.

- `FRAME_SEQUENCE_NTSC_FOUR_STEP` asserts the first frame IRQ at cycle 29,828 (`crates/nes-hardware/src/frame.rs:34-42`). `Apu::read_register` clears frame IRQ after reporting it (`crates/nes-apu/src/lib.rs:391-394`).
- `crates/nes-apu/tests/noise_frame_counter_trace.rs:101-110` advances to cycle 29,828, reads `$4015` at that same timestamp, then expects the IRQ to be cleared.
- The hardware summary and NESdev say that when frame IRQ is set at the same moment as a `$4015` read, the read returns it set and it remains pending (`docs/01-hardware-research.md:293-307`; [NESdev APU — Status](https://www.nesdev.org/wiki/APU#Status)). The current CPU-cycle-only test path does not establish the required read/event race behavior.

**Impact:** The test's same-timestamp expectation conflicts with the documented race and cannot serve as evidence for status-read timing.

#### M-02 — DMC DMA observer is not a timing-conformance model

**Type:** Incomplete M2 feature/evidence; affects criterion 2.

- `Dmc::clock_output` always reports `observer.dmc_dma(start_cycle, 4)` (`crates/nes-apu/src/dmc.rs:209-239`); batched `advance_cpu_cycles` passes the same `start_cycle` into each output clock (`dmc.rs:179-206`).
- The implementation report explicitly calls this a fixed four-cycle observer and says CPU/DMA stalls, OAM interaction, and game-cycle proof are absent (`docs/implementation/phase-2a-dmc-mixer-pcm.md:82-85`).
- The hardware summary documents ordinary 3- or 4-cycle stalls and timing-dependent CPU/OAM interactions (`docs/01-hardware-research.md:272-284`); the test plan requires the declared 3/4-cycle cases (`docs/12-testing-strategy.md:57-63`).

**Impact:** The hook does not validate normal stall timing or fetch-cycle placement and cannot support an external DMC/DMA conformance claim. This remains an explicitly disclosed prototype limitation, but is unresolved for the M2 trace gate.

#### M-03 — Channel/region and boundary coverage is selective

**Type:** Test coverage gap; affects criterion 1.

- Pulse/triangle trace tests construct NTSC APUs (`crates/nes-apu/tests/pulse_triangle_trace.rs`); DMC output tests likewise use NTSC (`crates/nes-apu/tests/dmc_mixer_pcm.rs`). PAL table and selected frame/noise cases exist, but the APU suite is not a complete per-channel NTSC/PAL integration matrix.
- The noise short-mode test covers only the 93-step reset-state cycle (`crates/nes-apu/src/noise.rs:213-219`; `crates/nes-apu/tests/noise_frame_counter_trace.rs:39-50`); the phase report acknowledges that only this case is directly traced (`docs/implementation/phase-2a-noise-frame-counter.md:66-79, 97-109`). The documented hardware allows 31- or 93-step short sequences depending on entry state (`docs/01-hardware-research.md:201-212`).
- The DMC conditional-delta unit test checks level 1 with delta 0 (`crates/nes-apu/src/dmc.rs:335-356`) but not level 126 with delta 1, which `docs/12-testing-strategy.md:57-60` explicitly lists.

**Impact:** Some individual hardware tables and region-dependent cases pass, but the full channel and edge-case test scope described by the project is not demonstrated for both regions.

## Hardware accuracy and evidence gaps

- **Verified against source summaries:** pulse duty sequences, triangle waveform/counter model, noise and DMC rate-table values, rational regional clock constants, nonlinear mixer formula, and frame event tables have implementation/unit-test evidence. This is local implementation evidence, not external conformance.
- **Hardware discrepancies:** DMC byte/bit sequencing (C-01), DMC IRQ clear behavior and DMC stop behavior (H-01/H-02), and same-cycle frame IRQ status-read race (M-01).
- **Timing limits:** DMC reader/output scheduling is synchronous, DMA notification is fixed at four cycles, and CPU read/write/OAM-DMA interactions are not modeled (M-02). No game-cycle safety claim is made.
- **Coverage limits:** selected PAL cases exist, but many channel-level traces are NTSC-only; the 31-step noise case, DMC level-126 boundary, and same-cycle IRQ race are not correctly covered (M-01/M-03).
- **Independent verification:** NESdev is the authoritative external source identified by `docs/01-hardware-research.md`. Direct web fetches of the NESdev wiki returned HTTP 403 in this audit; checked-in NESdev page snapshots (including the DMC output-unit text at `assets/nesdev/channels/APU DMC - NESdev Wiki.html:466-500`) and official indexed extracts for APU status, DMC, frame counter, noise, mixer, pulse, and triangle pages were cross-checked against the project summary. No ROM/emulator, console, audio-device, or performance benchmark run is claimed.

## Explicit limitations and deferred work

- This audit does not resolve ADR-006 or select a production APU implementation/accuracy profile. ADR-006 remains provisional; the current APU is explicitly a trace/fallback prototype.
- No versioned external ROM/trace corpus result, representative reference composition, controlled audio comparison, real-device callback measurement, or approved reference rig/baseline is evidenced.
- Full CPU/DMC DMA scheduling, OAM interaction, and game-driver timing remain outside the demonstrated APU-only model. Do not infer game timing safety from this prototype.
- `BandLimitedBox4` is a prototype rendering policy, not validated analog/console behavior. No analog or physical-console identity claim is supported.
- Domain compilation, export-driver parity, and GUI acceptance are outside M2 and are not evaluated here.

## Minimal remediation recommendations (prioritized; not authorized by this audit)

1. **Correct DMC output first:** repair the buffer/shifter/reader sequencing and add full-byte, eight-clock, and empty-buffer tests against independently sourced expectations. Then correct DMC IRQ clearing and disable/output behavior, reconcile the proposed API wording with the NESdev-backed hardware reference, replace incorrect tests, and add the documented frame-IRQ collision case.
2. **Close the hardware acceptance gate:** select/pin the M2 ROM/trace scope and reference versions/configuration, add the missing boundary/region cases, run the corpus, and record digital traces and unresolved discrepancies with provenance.
3. **Close the RT acceptance gate:** run an actual callback allocation/deallocation guard and controlled latency/CPU/xrun measurements on an identified workload/device, then obtain explicit owner approval of the baseline.
4. **Close the composition-reference gate:** render a representative composition and record its input, renderer/filter configuration, digital trace comparison, PCM comparison method, reference provenance, and approved tolerances.

These are recommendations only. No remediation was performed or authorized.

## Independent QA conclusion

`chipcomposer-qa-verification` independently concluded **NOT MET**. It ran:

| Command | Result |
|---|---|
| `cargo test --workspace --locked` | Exit 0 — 255 passed, 0 failed, 1 ignored. QA reports 71 passing tests across the `nes-apu` and `nes-hardware` suites. |
| `cargo fmt --all -- --check` | Exit 0 — no output. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Exit 0. |
| `find . -type f \( -iname '*.nes' -o -iname '*.rom' -o -iname '*.wav' -o -iname '*.pcm' -o -iname '*.trace' \) -not -path './target/*' -print` | Exit 0 — no matching checked-in artifacts. |

QA reported `git status --short` empty before and after verification and made no repository changes. In a targeted read-only follow-up, QA also confirmed C-01 against the DMC source and checked-in NESdev snapshot; it ran no additional tests. These passing commands establish local build/test/lint status only; they do not discharge the external conformance, callback-baseline, reference-render, or hardware-correctness findings above.
