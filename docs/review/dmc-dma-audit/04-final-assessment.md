# Final Assessment — Independent DMC DMA Audit

## Verdict: APPROVED WITH MINOR CLARIFICATIONS

The six DMC DMA research reports are broadly accurate and provide a careful account of the local NESdev evidence. Most importantly, they independently identify and use the detailed `DMA` page snapshot at revision 23450 rather than repeating the earlier missing-source conclusion. Their normal DMC DMA timing claims match the article’s halt/dummy/alignment/get descriptions and cycle examples, and their treatment of OAM overlap, stop-timing bugs, and platform qualifications is appropriately scoped.

The research is reliable enough to proceed to controlled documentation-correction planning, subject to the clarifications below. This verdict does not approve any architectural decision, specify implementation behavior, or establish that a software engine or hardware test has passed.

## Findings

| Severity | Count |
|---|---:|
| Critical | 0 |
| High | 0 |
| Medium | 2 |
| Low | 1 |
| Informational | 1 |

### Main DMC DMA timing claims

**Independently verified against the local primary source.** The detailed DMA article directly supports:

- alternating get/put phases without universal CPU even/odd parity;
- read-only halt eligibility and retries on CPU writes;
- distinct load and reload scheduling targets;
- mandatory halt and dummy cycles, optional alignment, and DMA get;
- ordinary 3-cycle load and 4-cycle reload when the intended halt phase succeeds, with delayed-halt examples changing alignment and total duration;
- DMC get priority and the documented 1/2/3-cycle OAM-overlap costs;
- timing-specific aborted and unexpected reload cases with the article’s stated revision qualifications.

The broad APU-DMC “1–4 cycles” sentence is not a substitute for these detailed cases. One-cycle abort behavior is separately documented; the complete range is not mapped out by the inspected sources.

### CPU variants and RP2A07

**Questions remain open.** The CPU-variants snapshot is absent. The exact late-RP2A03G boundary is not given. RP2A07 susceptibility to the stop-timing bugs is explicitly unknown in the DMA article. The research correctly avoids claiming all CPU variants behave identically.

### DMA test evidence

**Not independently inspected or executed.** The detailed DMA article links named analysis and forum/test references, but the research did not inspect the underlying test posts, ROMs, expected results, or execution output. No test is claimed to have passed. Physical NES testing was not performed and is not required for this source-text audit.

### Audio versus CPU architecture

The core distinction is correct: accurate audio from a fixed APU write trace does not inherently require a 6502 instruction simulator, while DMC audio still requires the output unit, buffer/reader semantics, byte source, and a declared fetch-availability model. CPU stalls, read/write retries, OAM interactions, and CPU-visible side effects belong to a schedule-level validation claim. The reports should avoid implying that an untimed/immediate reader service has been proven cycle-identical to hardware.

The proposed DMA observer is also not yet a complete CPU schedule contract: its stall count has no fully defined read/write bus schedule input in the proposed APU API. That ambiguity should be made explicit before schedule-accurate validation is implemented.

## Next justified steps, in order

1. Preserve this distinction in any controlled research-summary/specification update: fixed-trace audio does not require CPU instruction emulation, but fetch availability must match the renderer’s declared accuracy claim.
2. Clarify the proposed `DmaObserver` semantics and CPU bus-schedule inputs only if a concrete stall/driver/game validation requirement is approved.
3. If making experimental accuracy claims, inspect the DMA article’s cited test evidence and record exact test/ROM provenance and results. Keep that evidence separate from NESdev page-text verification.
4. Obtain a revision-pinned CPU-variants source and direct PAL/revision evidence before making broader CPU-variant claims.
5. Do not expand ChipComposer into a general CPU emulator absent a specific, approved requirement.

## Validation and limitations

- Created exactly the five audit reports listed in the request.
- The six DMC research reports, source snapshots, `AGENTS.md`, Skills, specifications, ADRs, and previous audit reports were not modified.
- No Rust tests, DMA test ROMs, emulators, physical hardware, or audio comparisons were run.
- The local source set cannot establish a full CPU revision matrix, RP2A07 stop-bug behavior, or measured audio equivalence for simplified fetch-service models.
