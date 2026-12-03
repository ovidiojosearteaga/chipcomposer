# Source and Evidence Gaps — DMC DMA Research

## Local-source inventory checked

The six research reports exist at the paths specified in the audit request. The following relevant NESdev snapshots were inspected:

| NESdev page | Local snapshot | Revision | Audit assessment |
|---|---|---:|---|
| DMA | `assets/nesdev/dma/DMA - NESdev Wiki.html` | 23450 | Full readable article. This is the detailed DMA source; it is not the `APU DMA` page. |
| APU DMC | `assets/nesdev/channels/APU DMC - NESdev Wiki.html` | 24507 | Full readable article with output-unit, reader, register, and conflict sections. Duplicate capture exists under `assets/nesdev/dmc/`. |
| APU | `assets/nesdev/overview/APU - NESdev Wiki.html` | 24458 | Full readable destination; includes `$4015` behavior and register summary. |
| APU registers | `assets/nesdev/overview/APU registers - NESdev Wiki.html` | 24412 | Redirect, not an independent register article; destination material is present in the APU snapshot. |
| 2A03 | `assets/nesdev/cpu/2A03 - NESdev Wiki.html` | 24459 | Readable overview; not a full revision-by-revision DMA comparison. |
| CPU power up state | `assets/nesdev/cpu/CPU power up state - NESdev Wiki.html` | 22091 | Readable; limited test basis and reset/revision information, not a DMA timing source. |
| Cycle reference chart | `assets/nesdev/cpu/Cycle reference chart - NESdev Wiki.html` | 24433 | Readable; supports clock context and 513/514 OAM DMA summary, not detailed DMC timing. |
| Errata | `assets/nesdev/references/Errata - NESdev Wiki.html` | 24428 | Readable; useful summaries for controller/PPU side effects. |
| APU DMA | `assets/nesdev/components/APU DMA - NESdev Wiki.html` | 0 | Empty placeholder; not the detailed `DMA` article. |
| CPU variants | No local snapshot found | — | Missing; do not infer a complete CPU revision matrix. |

The research reports’ revision IDs match the local HTML metadata/oldid footers for the listed pages. Cache timestamps are present, but are not article publication or last-modified dates. No reliable article date was identified.

## Gap register

### 1. DMA test posts and independent test evidence

The detailed DMA article’s “References” section (HTML lines 422–433) names BreakingNESWiki circuit analysis and multiple forum/test references, including Disch’s OAM/DMC test results, Blargg’s DMA tests, Fiskbit’s manual DMA suite and explicit/implicit stop tests, and other register/joypad analyses.

The DMC research reports did **not** inspect those posts, obtain or inspect the corresponding ROMs, read test-result logs, execute a test suite, or independently reproduce a hardware result. They correctly disclose that limitation and do not claim a test passed. The source-text findings are therefore verified as statements made by the NESdev article, not independently replicated measurements.

**Evidence needed to close:** identify exact test source/ROM revisions and expected cases; inspect their methodology and results; execute an appropriate test harness with recorded CPU/APU phase and target variant, or record a controlled hardware result. State separately whether evidence is merely linked, source-inspected, behavior-understood, or independently run.

### 2. CPU variants and revision boundaries

The local `CPU variants` page is absent. The detailed DMA article names RP2A03H and late RP2A03G for the unexpected reload and says the RP2A03G change appeared sometime in 1990, but does not give a mask/date boundary. It does not provide a full revision table for the aborted-DMA case. The 2A03 overview confirms that revisions exist but does not fill those gaps.

**Evidence needed to close:** revision-pinned CPU-variants material and primary test evidence mapping exact masks/revisions to each behavior. Do not generalize a named revision or a single clone to all 2A03/2A07/clone hardware.

### 3. RP2A07 stop-bug susceptibility and bus mechanism

The detailed DMA page explicitly says it is not known whether RP2A07 has either stop-timing bug. Its register-conflict section reports the extra-read fix and observations but says the mechanism is not understood. The APU-DMC page’s “first instruction cycle/opcode fetch” explanation is a high-level description, not a complete bus model.

**Evidence needed to close:** direct, revision-identified PAL tests of the explicit and implicit stop windows and any proposed halt-cycle mechanism. Until then, keep stop-bug applicability and full bus behavior unknown; absence of a reported failure is not proof of identical behavior.

### 4. Audio equivalence of a simplified reader service

NESdev establishes that DMA fills the sample buffer and that the output unit consumes that buffer, but the inspected pages do not compare rendered digital traces from a bus-timed reader against an immediate/preloaded reader service for all relevant sample starts, buffer boundaries, stops, loops, rates, and exceptional cases.

The research acknowledges this in `04-evidence-and-open-questions.md` §3 item 7. It remains a limit on claims of cycle-identical audio equivalence, not evidence that a 6502 simulator is required for fixed-trace rendering.

**Evidence needed to close:** define the reader-service abstraction and accuracy claim; compare cycle-stamped sample-buffer/output-unit state against a pinned reference or test trace. Keep CPU-instruction execution and CPU-bus schedule claims separate from the audio-only comparison.

### 5. Proposed DMA-observer semantics

`docs/16-api-contracts.md` §4 defines `DmaObserver::dmc_dma(start_cycle, stalled_cpu_cycles)`, but the API sketch does not define the complete CPU read/write schedule that determines halt eligibility. `docs/09-audio-engine-specification.md` §5.2 sketches `CpuRead` and `OamDma`, but does not show general CPU write cycles; its `Write` variant is an APU register write.

The research correctly asks whether the observer means a byte-fetch event or CPU stall accounting. Before using it for strict timing claims, the contract must identify the event’s meaning and the source of CPU bus-cycle/OAM input.

### 6. Date/provenance limits

MediaWiki revision IDs and parser-cache timestamps are available in the snapshots. The cache timestamps are not reliable article publication dates; the research’s refusal to invent dates is correct. The detailed `DMA` page is revision 23450, with parser cache timestamp `20261203103303`.

## Earlier audit statements now superseded

`docs/review/nesdev-technical-audit/00-source-inventory.md` §“Missing or incomplete source coverage,” NTA-01 in `01-apu-technical-findings.md`, and `05-final-assessment.md` §“Source collection reliability” state that the detailed `DMA` page is absent. The `docs/review/skills-corrections/00-implementation-report.md` §6 repeats that source-gap status. Those statements describe the earlier source set and are outdated against the current tree: the detailed article is now present and readable at revision 23450.

This supersedes only the local-availability finding. It does not supersede the still-open CPU-variant, RP2A07, or test-evidence gaps. Earlier audit documents were not modified.

## Not performed

- No external web fetch or source download.
- No DMA ROM/test suite, linked forum evidence, emulator, or reference implementation was independently run.
- No physical NES, flash cart, bus trace, or audio capture was used.
- No Rust tests were run; this was a documentary audit, and the repository has no implementation evidence relevant to these claims.
