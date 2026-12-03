# Claim-by-Claim Verification — DMC DMA Research

## Evidence and finding conventions

Evidence classifications used below:

- **Verified:** directly supported by inspected primary-source text.
- **Partially verified:** generally supported, but a condition, interpretation, or independent check is missing.
- **Unverified:** the necessary source or test evidence was not inspected.
- **Contradicted:** conflicts with inspected source text.
- **Outdated:** accurate for an earlier source inventory but superseded by evidence now present.

Severity applies to audit findings, not to the evidence class.

## Findings

### DMC-AUD-01 — Do not imply that reader-fetch timing equivalence has been demonstrated

- **Severity:** Medium
- **Evidence class:** Partially verified
- **Affected research:** `docs/review/dmc-dma-research/03-chipcomposer-architectural-impact.md`, §§1–3 and §6; related caveat in `docs/review/dmc-dma-research/04-evidence-and-open-questions.md`, §3 item 7.
- **Primary sources:** `assets/nesdev/channels/APU DMC - NESdev Wiki.html`, “Output unit” and “Memory reader” (HTML lines 466–498); `assets/nesdev/dma/DMA - NESdev Wiki.html`, “DMC DMA” (lines 157–162).
- **Research claim:** A fixed, timestamped APU write trace and valid sample data need an accurate output unit and memory reader, but do not require CPU DMA stall timing to calculate the DMC audio signal.
- **What the source establishes:** The output unit clocks its own timer, consumes a byte from the sample buffer, and holds its level for eight timer clocks when no byte is available at a byte boundary. The reader requests a byte when the buffer is empty and bytes remain; DMC DMA obtains the byte and fills the buffer. The detailed DMA article specifies the ordinary bus schedule.
- **Assessment:** The conclusion that CPU instruction execution is not inherently needed for a *given fixed write trace* is a sound architectural inference: the trace already fixes register-write times, and no APU output-bit rule requires executing instructions. However, the source does not establish that a reader model that supplies data immediately, or at an unspecified time, is audio-equivalent to a DMA-serviced reader in all timing cases. The research itself notes the absence of a direct PCM comparison, but the main recommendation should carry that limitation wherever it is summarized.
- **Recommended clarification:** State that fixed-trace rendering need not execute a 6502, while it must still model the declared DMC reader/buffer/fetch-availability semantics. Do not claim exact audio equivalence for a simplified fetch service until a scoped digital trace or controlled comparison establishes it. This does not justify adding a CPU emulator.

### DMC-API-02 — The proposed DMA observer is not yet a complete stall-schedule contract

- **Severity:** Medium
- **Evidence class:** Partially verified
- **Affected research:** `docs/review/dmc-dma-research/03-chipcomposer-architectural-impact.md`, §1, §2 rows “Load versus reload scheduling” and “CPU halt and read/write retry,” and §3; `docs/review/dmc-dma-research/04-evidence-and-open-questions.md`, §3 item 6 and §6 item 6.
- **Project sources:** `docs/09-audio-engine-specification.md`, §5.2 (`ApuOperation`); `docs/16-api-contracts.md`, §4 (`DmaObserver` and `Apu`); `docs/06-system-architecture.md`, §§2 and 5.
- **Research claim:** Existing proposed architecture has a place for DMA notifications and optional CPU-read/OAM events; exact CPU stall claims require CPU read/write scheduling, while ordinary preview does not.
- **What the project documents establish:** `DmaObserver::dmc_dma(start_cycle, stalled_cpu_cycles)` reports a stall count. The engine-spec sketch has `CpuRead` and `OamDma` operations, and says these are optional for preview but needed for strict driver verification. A register `Write` is an APU-register write, not a general CPU bus-write event. The API sketch does not specify a complete CPU read/write-cycle stream or how a pending halt observes arbitrary CPU writes.
- **Assessment:** The research correctly identifies the semantic ambiguity and correctly says exact stall accounting needs a CPU bus schedule. Its statement that the architecture already has “a place for both concerns” is only partially true: it has a notification hook and an operation sketch, not a defined interface sufficient to derive all CPU stall timing. This affects future CPU/driver schedule validation, not the minimum fixed-trace audio boundary.
- **Recommended clarification:** Keep the fetch notification separate from “CPU halted cycles.” Before implementing schedule-level timing, define how the verifier supplies each relevant CPU read/write cycle and OAM state, or explicitly delegate that schedule to an external execution harness. Do not infer this interface or expand the APU API as part of this audit.

### DMC-SRC-03 — Qualify the interpretation of the broad “1–4 cycles” summary

- **Severity:** Low
- **Evidence class:** Partially verified
- **Affected research:** `docs/review/dmc-dma-research/01-dmc-memory-reader-and-timing.md`, §5 (especially the final sentence of §5); also `docs/review/dmc-dma-research/00-source-inventory.md`, §1 table row for APU DMC.
- **Primary sources:** `assets/nesdev/channels/APU DMC - NESdev Wiki.html`, “Memory reader” (HTML line 494); `assets/nesdev/dma/DMA - NESdev Wiki.html`, “DMC DMA” (lines 159–162) and “Bugs” (lines 223–227).
- **Research claim:** The APU-DMC page’s broad “1–4 cycles” statement includes exceptional/aborted behavior and is not the detailed normal-case rule.
- **What the source establishes:** The APU-DMC page says the CPU is halted for 1–4 cycles but does not explain that range. The detailed DMA article says ordinary transfers take 3 or 4 cycles and documents a stop-timing DMA that aborts after one cycle. This supports a one-cycle exception consistent with the overview.
- **Assessment:** The research is right not to use “1–4” as the normal-case rule. Saying the broad overview “includes exceptional/aborted behavior” is a reasonable inference for the one-cycle case, but the pages do not map the complete range or identify every possible case represented by the overview.
- **Recommended clarification:** Say that the detailed source establishes normal 3/4-cycle transfers and separately documents a one-cycle abort; the overview’s range is broad and is not a complete taxonomy. Do not imply that every number in that range has been independently explained.

### DMC-OLD-04 — Earlier “detailed DMA source absent” finding is outdated

- **Severity:** Informational
- **Evidence class:** Outdated
- **Affected prior reports:** `docs/review/nesdev-technical-audit/00-source-inventory.md`, §“Missing or incomplete source coverage”; `docs/review/nesdev-technical-audit/01-apu-technical-findings.md`, NTA-01; `docs/review/nesdev-technical-audit/05-final-assessment.md`, §“Source collection reliability”; `docs/review/skills-corrections/00-implementation-report.md`, §6.
- **Current primary source:** `assets/nesdev/dma/DMA - NESdev Wiki.html`, revision 23450; readable article body and revision footer.
- **Prior claim:** The detailed NESdev `DMA` article was not present locally, and the empty `APU DMA` page was the only local APU-DMA page.
- **Current evidence:** The `DMA` article is present as a separate file and contains the “Cadence,” “Behavior,” “DMC DMA,” “Bugs,” “DMC DMA during OAM DMA,” and “Register conflicts” sections. The `APU DMA` page remains empty and is a distinct page.
- **Assessment:** The earlier inventory conclusion is stale relative to the repository inspected for this audit. Its historical finding that detailed DMA claims could not then be checked was a source-coverage limitation, not evidence that the hardware statements were false. The DMC DMA research correctly notes the discrepancy; no prior report was changed.
- **Recommended correction:** In any separately authorized update, mark the old missing-page finding superseded by the local revision-23450 snapshot. Preserve the still-open test-evidence, CPU-variant, and RP2A07 questions.

## Verified technical claims

### Memory reader, sample buffer, output unit, and registers

**Evidence class: Verified** for the source-text claims.

The DMC page explicitly describes two parallel units. The output unit consumes the sample-buffer byte into an eight-bit shift register; bit 0 is consumed first; each bit conditionally changes the seven-bit level by two; an invalid step leaves the level unchanged. If the buffer is empty when a byte cycle ends, no level updates occur for the next eight timer clocks. The memory reader has an address counter, bytes-remaining counter, and eight-bit sample buffer, and fetches when the buffer is empty and count is nonzero. These are separate events; a DMA halt/no-op cycle is not a DMC output-bit clock.
**Source:** `APU DMC`, “Output unit” and “Memory reader,” HTML lines 466–498.

The research’s address/length/control summary is supported: `$4012` reloads `$C000 + 64A`; `$4013` reloads `16L + 1`; address increments after a fetch and wraps from `$FFFF` to `$8000`; loop reload occurs when the count reaches zero; non-loop IRQ is raised on the final fetch; `$4015` D=0 clears bytes remaining, D=1 starts/restarts only when the count is zero, and status D represents bytes remaining. `$4015` writes clear DMC IRQ; reading status clears frame IRQ, not DMC IRQ.
**Sources:** `APU DMC`, “Sample address,” “Sample length,” “Sample playback control, status,” and “Memory reader,” HTML lines 424–500; `APU`, “Master Control / Status ($4015),” HTML lines 321–349.

**Qualification:** CPU memory mapping and bus-visible register interactions are not defined by the DMC channel model alone. The fixed/prevalidated memory source proposed by ChipComposer is a product/architecture abstraction, not a claim that arbitrary CPU memory is emulated.

### Normal DMA cadence and 3/4-cycle cases

**Evidence class: Verified** for the research’s qualified ordinary timing statements.

- Get/put phases map to the first/second half of the APU cycle; get/put are not universal CPU even/odd parity because the initial CPU/APU phase can differ. DMA reads on get and writes on put.
- A halt succeeds only on a CPU read cycle. A CPU write causes a retry on the next CPU cycle; read-modify-write and interrupt sequences can defer the halt. The halt cycle itself counts as a halted cycle.
- A DMC transfer has a halt, mandatory DMC dummy cycle, optional alignment cycle, and get. The DMC get is on a get cycle.
- Load DMA is scheduled after `$4015` D4 is set with an empty buffer and targets a get-cycle halt in the second following APU cycle. Reload DMA is scheduled when the output unit empties the buffer and targets a put-cycle halt.
- If the intended halt phase succeeds, load is 3 cycles and reload is 4. A delayed successful halt can change the phase and whether an alignment cycle is required. The research’s cycle tables match the source’s delayed load/reload examples.

**Sources:** `DMA`, “Cadence” and “Behavior,” HTML lines 76–95; “DMC DMA” and examples, lines 157–220. The term “halted cycles” in the research table is appropriate: failed attempts on CPU writes happen before the successful halt and are not part of the halt-through-get duration.

### Stop-timing bugs and CPU qualifications

**Evidence class: Verified** for the cases and qualifications the article explicitly states.

- Explicit stop means clearing `$4015` D4. A narrowly timed stop near the output-unit boundary that would schedule a reload can cause a DMA that aborts after one cycle. A write-delayed halt suppresses that aborted DMA.
- The implicit-stop example is specifically a non-looping one-byte sample started while the buffer is empty shortly before a reload schedule. The DMA page says longer samples use the ordinary final reload fetch instead.
- The unexpected extra reload is explicitly qualified to RP2A03H and late RP2A03G; the page says earlier RP2A03G chips are unaffected and dates introduction only approximately (“sometime in 1990”).
- Whether RP2A07 is affected by either bug is explicitly unknown.
- UA6527P is one clone example, not a general clone rule; its sample-end timing shifts the implicit trigger.

**Source:** `DMA`, “Bugs,” HTML lines 223–227 and examples following.

### OAM DMA interaction and CPU-visible conflicts

**Evidence class: Verified** for the article’s documented model/examples.

DMC and OAM are separate DMA units. DMC gets priority when their memory accesses collide; OAM retries and may need re-alignment. No-operation cycles can overlap, so the isolated DMC duration must not simply be added to the isolated OAM 513/514-cycle duration. The article gives two cycles in the common overlap, one cycle when the DMC get follows the second-to-last OAM put, and three cycles beyond OAM completion when it lands on the last put. The research preserves these as position-specific extra costs.

For 2A03, the article documents repeated halted reads on no-operation cycles and side-effecting read consequences. It also distinguishes address-combining and joypad-wire behavior by console. For 2A07 it says the extra-read problem is fixed, while the mechanism is not understood; the research keeps the high-level APU-DMC explanation separate from that bus-level uncertainty.

**Sources:** `DMA`, “DMC DMA during OAM DMA,” HTML lines 308–365; “Register conflicts,” lines 368–374; `Errata`, “Video” and “Input” sections (HTML lines 64–66 and 143–148).

## CPU variants and regional generalization

The reports correctly avoid a complete revision matrix. The local 2A03 overview identifies 2A07 as a PAL counterpart with clock, sample-rate, and DMA-fix differences but does not establish identical DMA behavior. The DMA article provides only the named stop-bug qualifications above and explicitly marks 2A07 stop-bug applicability unknown. The separate `CPU variants` page is not present locally.

**Sources:** `assets/nesdev/cpu/2A03 - NESdev Wiki.html`, opening paragraph (HTML line 50); `DMA`, “Bugs,” HTML lines 226–227. CPU power-up-state evidence is not a substitute for a DMA variant matrix.
