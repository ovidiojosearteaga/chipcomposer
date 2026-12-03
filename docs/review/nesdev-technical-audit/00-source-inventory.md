# NESdev Source Inventory

## Scope and method

Recursively inspected `assets/` for HTML. There are **15 NESdev page snapshots** in `assets/nesdev/`; one additional `saved_resource.html` is a Cloudflare challenge-frame sidecar, not an NESdev article. Page identity was checked from the HTML `<title>`, MediaWiki page metadata, article body, and revision footer—not inferred from filenames alone.

All five requested Skill files, the specified project documents, and the five prior `skills-audit-revision-2` reports were present. The missing/incomplete material is in the NESdev source collection, not among those requested project files.

Article text and tables are present as static HTML. The reviewed article bodies contain no images; no technical table or figure required an unavailable image asset. The APU-basics page has a one-pixel challenge iframe whose sidecar contains no article content, but its actual article is readable. MediaWiki `wgCurRevisionId` and/or the “Retrieved from … oldid” footer provide revision IDs. **No inspected page provides a reliable last-modified date.**

“Full” below means that a readable article body for the named topic is present. Redirects are useful only because their destination content is also in this collection. A page may be readable without being sufficient for every implementation claim.

## Discovered pages

| Local HTML file | HTML page title / identity | Original page URL | Revision | Completeness and evidence usability |
|---|---|---|---:|---|
| `assets/nesdev/overview/APU - NESdev Wiki.html` | APU (metadata says redirected from `NES_APU`) | [nesdev.org/wiki/APU](https://www.nesdev.org/wiki/APU) | 24458 | **Full, readable.** Overview, registers, status, frame counter, channel summaries, mixer equations and tables are embedded. The article explicitly points readers to channel pages for detailed emulation behavior. |
| `assets/nesdev/overview/APU basics - NESdev Wiki.html` | APU basics | [nesdev.org/wiki/APU_basics](https://www.nesdev.org/wiki/APU_basics) | 23439 | **Full, readable, intentionally limited.** Primer says it covers four waveform channels on NTSC and does not cover DMC or advanced use. Useful for basic register initialization and terminology, not a detailed or regional hardware oracle. |
| `assets/nesdev/overview/APU registers - NESdev Wiki.html` | APU registers | [nesdev.org/w/index.php?title=APU_registers&redirect=no](https://www.nesdev.org/w/index.php?title=APU_registers&redirect=no) | 24412 | **Redirect snapshot.** Body redirects to `APU#Registers`; the destination’s register table and register sections are present in the local APU overview page. |
| `assets/nesdev/channels/APU Pulse - NESdev Wiki.html` | APU Pulse | [nesdev.org/wiki/APU_Pulse](https://www.nesdev.org/wiki/APU_Pulse) | 24596 | **Full, readable.** Contains timer formula and mute threshold, all four sequences, sweep arithmetic and channel asymmetry, write side effects, and mixer gating. |
| `assets/nesdev/channels/APU Triangle - NESdev Wiki.html` | APU Triangle | [nesdev.org/wiki/APU_Triangle](https://www.nesdev.org/wiki/APU_Triangle) | 24457 | **Full, readable.** Contains the 32 values, CPU-rate timer formula, linear-counter ordering, halt behavior, and held output. |
| `assets/nesdev/channels/APU Noise - NESdev Wiki.html` | APU Noise | [nesdev.org/wiki/APU_Noise](https://www.nesdev.org/wiki/APU_Noise) | 24597 | **Full, readable.** Contains the 15-bit LFSR taps/shift, sequence lengths, NTSC/PAL period tables, and earliest-RP2A03 qualification. |
| `assets/nesdev/channels/APU DMC - NESdev Wiki.html` | APU DMC | [nesdev.org/wiki/APU_DMC](https://www.nesdev.org/wiki/APU_DMC) | 24507 | **Full, readable.** Contains output-unit boundary conditions, reader/buffer behavior, address/length/wrap, rate tables, IRQ timing, and a summary of DMA/read conflicts. It points to the separate DMA page for full DMA mechanics. |
| `assets/nesdev/components/APU DMA - NESdev Wiki.html` | APU DMA | [nesdev.org/wiki/APU_DMA](https://www.nesdev.org/wiki/APU_DMA) | 0 | **Unusable/incomplete.** The body says, “There is currently no text in this page,” and that the viewer lacks permission to create it. This is not the detailed `DMA` page cited by the project. |
| `assets/nesdev/components/APU Envelope - NESdev Wiki.html` | APU Envelope | [nesdev.org/wiki/APU_Envelope](https://www.nesdev.org/wiki/APU_Envelope) | 23446 | **Full, readable.** Article has no semantic heading tags but contains readable text and register table: start flag, divider, decay, loop and constant-volume selection. |
| `assets/nesdev/components/APU Frame Counter - NESdev Wiki.html` | APU Frame Counter | [nesdev.org/wiki/APU_Frame_Counter](https://www.nesdev.org/wiki/APU_Frame_Counter) | 24379 | **Full, readable.** Contains 4-step/5-step NTSC/PAL event tables, phase labels, `$4017` delay, immediate mode-1 clocks and IRQ behavior. Table values are presented in APU cycles and must not be mistaken for CPU-cycle values. |
| `assets/nesdev/components/APU Length Counter - NESdev Wiki.html` | APU Length Counter | [nesdev.org/wiki/APU_Length_Counter](https://www.nesdev.org/wiki/APU_Length_Counter) | 24331 | **Full, readable.** Contains the 32-entry table, enable/halt semantics and the distinction between the public table abstraction and physical zero-clock behavior. |
| `assets/nesdev/components/APU Mixer - NESdev Wiki.html` | APU Mixer | [nesdev.org/wiki/APU_Mixer](https://www.nesdev.org/wiki/APU_Mixer) | 24528 | **Full, readable.** Contains nonlinear equations, input ranges, zero-group caveat, approximate lookup/linear alternatives and external filter notes. |
| `assets/nesdev/components/APU Sweep - NESdev Wiki.html` | APU Sweep | [nesdev.org/w/index.php?title=APU_Sweep&redirect=no](https://www.nesdev.org/w/index.php?title=APU_Sweep&redirect=no) | 24424 | **Redirect snapshot.** Body redirects to the sweep section of `APU Pulse`; that detailed destination is present locally. |
| `assets/nesdev/components/APU period table - NESdev Wiki.html` | APU period table | [nesdev.org/wiki/APU_period_table](https://www.nesdev.org/wiki/APU_period_table) | 23440 | **Full, readable.** Contains note-to-period generator and NTSC example; the article explains that PAL uses a different CPU clock and can use the provided generator. It is not the noise/DMC period table. |
| `assets/nesdev/references/Errata - NESdev Wiki.html` | Errata | [nesdev.org/wiki/Errata](https://www.nesdev.org/wiki/Errata) | 24428 | **Full, readable.** Large mixed hardware article; Audio subsections document pulse sweep/phase quirks, triangle behavior and DMC read conflicts. Most content concerns non-APU hardware and is outside this audit. |

### Counts

- **15 page snapshots found**, matching all expected filenames/topics.
- **12** contain substantive article text directly.
- **2** are redirects (`APU registers`, `APU Sweep`) whose target text is included elsewhere in the collection; usable when resolved.
- **1** (`APU DMA`) is an empty placeholder and not usable for detailed DMA evidence.
- Thus **14/15 page entries are useful for some content**, but only 12 are full articles in their own body. This count does not mean every claim within those pages is sufficiently detailed or independently corroborated.

## Additional local HTML

`assets/nesdev/overview/APU basics - NESdev Wiki_files/saved_resource.html` is an `about:blank` challenge iframe sidecar. It contains Cloudflare challenge script material, no NESdev article text, and no technical evidence. It is excluded from the 15-page count.

The saved HTML includes standard MediaWiki tables and page text. Inspected article bodies contain no images, so there is no evidence that an APU-specific figure/table was omitted because an image failed to download. The empty APU-DMA page is a content gap, not an image-rendering gap.

## Missing or incomplete source coverage

1. **Detailed DMA page:** The project cites `https://www.nesdev.org/wiki/DMA` and its DMC/OAM-DMA sections, but no `DMA - NESdev Wiki.html` is present. The local `APU DMA` page is an empty placeholder. The APU-DMC page only summarizes “DMC DMA halts the CPU for 1-4 cycles” and points readers to the missing DMA article. This is insufficient to independently audit all halt/dummy/alignment/get phases, CPU read/write eligibility, OAM-DMA arbitration, and revision-sensitive cases.
2. **CPU power-up state:** `docs/01-hardware-research.md` cites `CPU_power_up_state#APU` for reset uncertainty and the conflicting noise LFSR power-up statements, but that page is not local.
3. **CPU variants:** The same hardware research cites `CPU_variants` for the earliest RP2A03 noise exception; no separate CPU-variants page is local. `APU Noise` itself does preserve the `$F`/2046-cycle and mode-bit variant note.
4. **Cycle-reference chart:** The research cites `Cycle_reference_chart#Clock_rates`; no chart snapshot is present. The local APU pages support region-specific timing but do not alone preserve every clock-source derivation.

These are coverage limitations. No missing page was silently replaced by external lookup or by an assumption.

## Recommended source follow-up

For a later, separately scoped research task, obtain and revision-pin local copies of the detailed NESdev `DMA`, `CPU power-up state`, `CPU variants`, and `Cycle reference chart` pages. Keep the primary NESdev source distinct from test-ROM/reference-emulator differential evidence and ChipComposer implementation results. The present audit did not fetch or search the web.
