# DMC DMA Research — Source Inventory

**Research scope:** local NESdev documentation and ChipComposer’s current written architecture/specification.  
**Method:** read-only; no external pages or duplicate source files were fetched.  
**Source-date note:** MediaWiki revision IDs and parser-cache timestamps are reported exactly as present in the local HTML. A parser-cache timestamp is not a last-modified date. No reliable article last-modified date was available in the inspected snapshots.

## 1. Primary local NESdev sources

| Page title | Original URL | Local snapshot | Revision / available date metadata | Coverage and use |
|---|---|---|---|---|
| **DMA** | [https://www.nesdev.org/wiki/DMA](https://www.nesdev.org/wiki/DMA); captured permalink [oldid=23450](https://www.nesdev.org/w/index.php?title=DMA&oldid=23450) | `assets/nesdev/dma/DMA - NESdev Wiki.html` | Revision **23450**; parser-cache timestamp `20261203103303` | Full readable page. Used for **Cadence**, **Behavior**, **OAM DMA**, **DMC DMA**, **Bugs**, **DMC DMA during OAM DMA**, and **Register conflicts**. The page itself cites DMA test material; those underlying forum posts were not locally inspected. |
| **APU DMC** | [https://www.nesdev.org/wiki/APU_DMC](https://www.nesdev.org/wiki/APU_DMC); captured permalink [oldid=24507](https://www.nesdev.org/w/index.php?title=APU_DMC&oldid=24507) | `assets/nesdev/channels/APU DMC - NESdev Wiki.html` | Revision **24507**; parser-cache timestamp `20261202220321` | Full readable page. Used for register meanings, output unit, memory reader, buffer requests, address/count updates, looping/IRQ, region rates, and the 2A07 conflict summary. A second capture exists at `assets/nesdev/dmc/APU DMC - NESdev Wiki.html`; it was identified, but the channel-path copy is the cited reading copy. |
| **APU** | [https://www.nesdev.org/wiki/APU](https://www.nesdev.org/wiki/APU); captured permalink [oldid=24458](https://www.nesdev.org/w/index.php?title=APU&oldid=24458) | `assets/nesdev/overview/APU - NESdev Wiki.html` | Revision **24458**; parser-cache timestamp `20261203032925` | Full readable destination page. Used for `$4015` enable/status behavior, DMC output being mixed, and cross-checking the APU-register redirect. |
| **APU registers** | [https://www.nesdev.org/w/index.php?title=APU_registers&redirect=no](https://www.nesdev.org/w/index.php?title=APU_registers&redirect=no) | `assets/nesdev/overview/APU registers - NESdev Wiki.html` | Revision **24412**; parser-cache timestamp `20261203111641` | **Redirect**, not a register article body. It redirects to `APU#Registers`; that target is locally readable in the APU snapshot above. |
| **2A03** | [https://www.nesdev.org/wiki/2A03](https://www.nesdev.org/wiki/2A03); captured permalink [oldid=24459](https://www.nesdev.org/w/index.php?title=2A03&oldid=24459) | `assets/nesdev/cpu/2A03 - NESdev Wiki.html` | Revision **24459**; parser-cache timestamp `20261202233959` | Full readable overview/register-map page. Establishes that the RP2A03 combines a 6502 core, APU, controller I/O, and DMA; identifies RP2A07 as a PAL counterpart with DMA fixes. It does not provide a complete CPU-revision comparison. |
| **CPU power up state** | [https://www.nesdev.org/wiki/CPU_power_up_state](https://www.nesdev.org/wiki/CPU_power_up_state); captured permalink [oldid=22091](https://www.nesdev.org/w/index.php?title=CPU_power_up_state&oldid=22091) | `assets/nesdev/cpu/CPU power up state - NESdev Wiki.html` | Revision **22091**; parser-cache timestamp `20261202232732` | Full readable page. Used for the stated RP2A03G/NES-CPU-07 test basis, DMC register/reset uncertainty, and the page’s explicit revision-dependent entries. Not a DMA timing source. |
| **Cycle reference chart** | [https://www.nesdev.org/wiki/Cycle_reference_chart](https://www.nesdev.org/wiki/Cycle_reference_chart); captured permalink [oldid=24433](https://www.nesdev.org/w/index.php?title=Cycle_reference_chart&oldid=24433) | `assets/nesdev/cpu/Cycle reference chart - NESdev Wiki.html` | Revision **24433**; parser-cache timestamp `20261203064905` | Full readable page. Used for NTSC/PAL CPU-rate context and the standalone OAM DMA 513-cycle plus optional-one-cycle summary. It is not a substitute for the detailed DMA timing page. |
| **Errata** | [https://www.nesdev.org/wiki/Errata](https://www.nesdev.org/wiki/Errata); captured permalink [oldid=24428](https://www.nesdev.org/w/index.php?title=Errata&oldid=24428) | `assets/nesdev/references/Errata - NESdev Wiki.html` | Revision **24428**; parser-cache timestamp `20261203201439` | Full readable page. Used for DMC/controller and PPUDATA conflict summaries and software-workaround context. |

### Required pages not locally available or incomplete

| Requested source | Result |
|---|---|
| **CPU variants** — [https://www.nesdev.org/wiki/CPU_variants](https://www.nesdev.org/wiki/CPU_variants) | No CPU-variants snapshot exists under `assets/nesdev/`. Local articles link to this page, including the APU Noise early-RP2A03 exception and APU Pulse clone note. The detailed variants article was not substituted from another page. |
| **APU DMA** — [https://www.nesdev.org/wiki/APU_DMA](https://www.nesdev.org/wiki/APU_DMA) | `assets/nesdev/components/APU DMA - NESdev Wiki.html` is an empty page (“There is currently no text in this page”), with revision ID 0. This is a separate, unhelpful page and **not** the detailed `DMA` article, which is present locally as listed above. |

## 2. Source coverage assessment

- The local **DMA** article now supplies direct NESdev documentation for ordinary load/reload scheduling, get/put alignment, CPU halt eligibility, OAM arbitration, stop-timing bugs, and read conflicts. It closes the earlier local-source gap for these documented mechanics.
- The DMC page separately establishes the audio unit and memory-reader behavior. Its broad “1–4 cycles” summary is not a complete timing model: the detailed DMA article documents ordinary 3/4-cycle transfers and separately documents a one-cycle aborted DMA. That one-cycle case is consistent with the overview’s range, but the inspected sources do not map every duration in the range to a condition.
- The local **CPU power-up state**, **2A03**, **Errata**, and **Cycle reference chart** pages are present and readable. The requested **CPU variants** page remains absent; consequently, revision coverage is incomplete.
- The APU-register snapshot is a redirect. The redirect target’s relevant `$4015` material was read in the local APU overview.
- The DMA page’s reference list cites NESdev forum test posts, including manual DMA and explicit/implicit stop testing (`DMA` HTML, “References,” lines 422–431). Those posts, test ROMs, emulator implementations, and physical hardware were not independently inspected or run. The reports therefore describe what the local NESdev article documents, not an independent replication of the measurements.

## 3. Existing ChipComposer documents inspected

- `AGENTS.md`
- `docs/01-hardware-research.md`
- `docs/06-system-architecture.md`
- `docs/07-domain-model.md`
- `docs/09-audio-engine-specification.md`
- `docs/10-hardware-validation-specification.md`
- `docs/12-testing-strategy.md`
- `docs/15-risks-and-open-questions.md`
- `docs/17-architecture-decision-records.md`
- `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md`
- `.opencode/skills/chipcomposer-nes-apu-hardware/references/hardware-source-map.md`
- `.opencode/skills/chipcomposer-realtime-audio/SKILL.md`
- `.opencode/skills/chipcomposer-music-domain/SKILL.md`
- `.opencode/skills/chipcomposer-audio-verification/SKILL.md`
- `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`

The six files under `docs/review/nesdev-technical-audit/` were also inspected: `00-source-inventory.md`, `01-apu-technical-findings.md`, `02-skills-accuracy-review.md`, `03-cross-document-consistency.md`, `04-correction-plan.md`, and `05-final-assessment.md`.

## 4. Prior-audit discrepancy

The existing NESdev audit reports state that the detailed `DMA` page is absent (for example, `docs/review/nesdev-technical-audit/00-source-inventory.md` §“Missing or incomplete source coverage” and `05-final-assessment.md` §“Source collection reliability”). That statement does not match the repository tree inspected for this report: `assets/nesdev/dma/DMA - NESdev Wiki.html` exists, has a readable article body, and identifies itself as revision 23450. The older reports were not modified. The current report uses the present local snapshot and records the discrepancy rather than silently relying on the older inventory.

## 5. Limits

No article last-modified dates were available in the inspected HTML. Parser-cache timestamps above identify the cache values encoded in those snapshots only. No source was fetched from the network, no physical console was tested, and no implementation or test result is asserted.
