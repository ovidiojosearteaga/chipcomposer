# DMC DMA Research Corrections — Implementation Report

**Date:** 2026-12-03

**Scope:** Controlled wording corrections to the six existing DMC DMA research reports. No implementation or new NESdev research was performed.

## 1. Audit verdict and findings reviewed

The independent audit verdict is **APPROVED WITH MINOR CLARIFICATIONS**. This means the core, qualified DMA timing claims are reliable against the inspected local source; it does not mean every platform behavior, schedule, or audio-equivalence claim has been experimentally validated.

| Finding | Severity | Original description | Disposition |
|---|---|---|---|
| **DMC-AUD-01** | Medium | Do not imply that reader-fetch timing equivalence has been demonstrated. A fixed APU write trace does not inherently require CPU instruction execution, but its audio model still needs declared reader/buffer/fetch-availability semantics. | Addressed in the architectural summary, evidence gaps, and final assessment. Immediate/untimed service is explicitly unverified; neither equivalence nor audible difference is claimed. |
| **DMC-API-02** | Medium | The proposed DMA observer is not yet a complete stall-schedule contract. Its sketch lacks a full CPU read/write bus-cycle input. | Addressed in the timing, architecture, open-questions, and final-assessment reports. The observer is not described as a CPU bus simulator or complete DMC/OAM/driver validator. |
| **DMC-SRC-03** | Low | Qualify the interpretation of the APU-DMC page’s broad “1–4 cycles” summary. | Addressed in the source inventory and timing report. The separately documented one-cycle abort is consistent with the overview range, but the inspected sources do not map every duration in that range to a condition. |
| **DMC-OLD-04** | Informational | Earlier claims that the detailed DMA page was absent are outdated against the current tree. | Reviewed; no correction was needed in the six research reports, which already identify the readable revision-23450 `DMA` snapshot and distinguish it from the empty `APU DMA` page. Earlier audit reports were left untouched as required. |

## 2. Files modified

Existing research reports modified:

- `docs/review/dmc-dma-research/00-source-inventory.md`
- `docs/review/dmc-dma-research/01-dmc-memory-reader-and-timing.md`
- `docs/review/dmc-dma-research/03-chipcomposer-architectural-impact.md`
- `docs/review/dmc-dma-research/04-evidence-and-open-questions.md`
- `docs/review/dmc-dma-research/05-final-research-assessment.md`

Created:

- `docs/review/dmc-dma-corrections/00-implementation-report.md`

`docs/review/dmc-dma-research/02-dmc-dma-bugs-and-platform-differences.md` was reviewed and left unchanged because it already preserves the required platform and evidence qualifications.

## 3. Sections modified

- **`00-source-inventory.md`:** §2, source coverage assessment.
- **`01-dmc-memory-reader-and-timing.md`:** §5, ordinary timing interpretation; §6, architecture boundary.
- **`03-chipcomposer-architectural-impact.md`:** §1, decision summary; §2, actual-fetch and load/reload rows; §3, minimum-model qualification and observer/schedule distinctions; §6, DMA timing summary.
- **`04-evidence-and-open-questions.md`:** §3 item 7, simplified-reader audio equivalence; §6 item 6, observer/schedule question.
- **`05-final-research-assessment.md`:** executive summary; architectural assessment.

## 4. Substantive before/after changes

- **Fetch timing and audio equivalence:** The previous summaries could be read as allowing CPU-independent byte service without qualifying its audio behavior. The revised wording separates hardware-timed fetching, simplified/immediate service, fetch requests, sample-buffer availability, and output-unit consumption. It states the documented empty-buffer output behavior and leaves the effect of immediate availability at the byte boundary unverified. Immediate service is retained only as an unverified simplification. Equivalence to hardware-timed fetching has not been demonstrated, and the evidence does not establish that it is necessarily audibly different.
- **DMA observer and schedule validation:** The previous description that the proposal had “a place for both concerns” could imply a complete timing-validation interface. The revised wording distinguishes event observation, validation of bounded DMC timing rules, DMC/OAM interaction under a defined schedule, and complete driver/game timing or CPU-visible effects. The proposed observer is explicitly not a CPU bus simulator; the current proposal does not define a complete CPU read/write bus schedule.
- **“1–4 cycles” overview:** The wording now identifies ordinary 3/4-cycle transfers from the detailed DMA source and the separately documented one-cycle abort. It no longer implies that every value in the overview range has a known explanation.
- **Fixed-trace architecture:** The reports continue to state that rendering from a fixed, timestamped APU register-write trace does not inherently require CPU instruction simulation or full bus arbitration. This is not treated as proof that an immediate fetch implementation is hardware-audio-equivalent.

## 5. Evidence supporting the corrections

- The local NESdev **DMA** snapshot is revision **23450**. Its “DMC DMA” section documents load/reload targets, normal 3/4-cycle cases, and phase changes after delayed halts; its “Bugs” section separately describes a one-cycle aborted DMA and states that RP2A07 applicability is unknown.
- The local **APU DMC** snapshot is revision **24507**. Its output-unit and memory-reader sections distinguish buffer filling from output-unit consumption and state the broad “1–4 cycles” summary.
- The audit’s findings **DMC-AUD-01**, **DMC-API-02**, and **DMC-SRC-03** directly support the qualifications above. The audit also records that no suitable immediate-versus-hardware-timed audio comparison was performed.
- The proposed `DmaObserver` and `ApuOperation` sketches were inspected in `docs/16-api-contracts.md` and `docs/09-audio-engine-specification.md`. The observer sketch reports `stalled_cpu_cycles`; the operation sketch includes `CpuRead` and `OamDma` but no general CPU write-cycle schedule.

No hardware behavior, timing algorithm, or architecture decision was added.

## 6. Unresolved questions intentionally preserved

- CPU-variant coverage remains incomplete; the local CPU-variants snapshot is absent.
- RP2A07 susceptibility to the stop-timing bugs remains unknown.
- The DMA article’s linked tests, posts, ROMs, and results were not independently inspected or executed. No DMA test is claimed to have passed.
- Immediate DMC fetch service has not been demonstrated to be audio-equivalent to hardware-timed fetching.
- The proposed DMA observer does not define a complete CPU bus schedule.
- No complete CPU/DMC/OAM schedule-validation or arbitrary driver/game execution capability is established.

Accordingly, the research remains **approved with minor clarifications**, not fully validated in every area.

## 7. Statements intentionally left unchanged

- The qualified detailed timing claims: get/put phase distinctions; read-only halt eligibility and write-cycle retries; load/reload scheduling; halt, dummy, optional alignment, and get roles; ordinary conditional 3/4-cycle durations; documented delayed examples; and documented OAM overlap costs.
- The stop-bug scenarios and their stated CPU qualifications, including the unknown RP2A07 stop-bug behavior.
- The distinction between audio-side DMC state and CPU-side bus arbitration, stalls, OAM interactions, and CPU-visible effects.
- The conclusion that fixed-trace rendering does not inherently require CPU instruction simulation; this remains distinct from Strict Target or future schedule-level validation.
- The existing Composer Mode / Strict Target distinction. Strict Target is not redefined as a complete NES CPU emulator, and no claim that compatibility validation universally requires physical hardware was introduced.

## 8. Scope and validation

- Only the five listed existing research reports and this one implementation report were modified or created. The sixth research report was reviewed but unchanged.
- The five independent audit reports remain unchanged.
- No Skills, specifications, ADRs, `AGENTS.md`, NESdev source snapshots, Rust code, configuration, or manifests were modified.
- The complete documentation diff was reviewed for scope, source support, and consistency across all six research reports.
- `git diff --check`: **passed**.
- `git status --short` / changed-path review: **only the five permitted research reports and this permitted implementation report** were changed or created.
- Audit-report diff check: **unchanged**. Protected source/Skill/AGENTS/specification paths inspected during this correction: **unchanged**.
- No Rust tests, ROM tests, emulator tests, audio comparisons, or hardware tests were run, as required by the task.
