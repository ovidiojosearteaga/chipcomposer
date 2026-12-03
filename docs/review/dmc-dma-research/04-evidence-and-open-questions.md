# Evidence and Open Questions

## 1. Claims directly supported by the local NESdev documentation

The following are directly stated in the inspected local article text:

- The DMC memory reader has an address counter, bytes-remaining counter, and 8-bit sample buffer; it requests bytes when the buffer is empty and the count is nonzero. (`APU DMC`, “Memory reader,” local `assets/nesdev/channels/APU DMC - NESdev Wiki.html`, lines 479–500.)
- The output unit consumes buffered data independently, clocks its own rate, and does not change output level for eight timer clocks when the shifter has no byte. (`APU DMC`, “Output unit,” lines 466–478.)
- Load DMA and reload DMA have different scheduling targets; CPU halt succeeds on reads, not writes; the DMC DMA has halt, dummy, optional alignment, and get roles. (`DMA`, “Cadence,” “Behavior,” “DMC DMA,” local `assets/nesdev/dma/DMA - NESdev Wiki.html`, lines 76–95 and 157–221.)
- Normal isolated timing is 3 or 4 halted cycles, with load/reload phase differences and parity changes when halt attempts are delayed. The source’s cycle-by-cycle examples distinguish these cases.
- DMC get has priority over OAM get; no-op cycles can overlap, with 1/2/3 additional-cycle examples depending on its position relative to OAM completion. (`DMA`, “DMC DMA during OAM DMA,” lines 308–365.)
- On 2A03, repeated halted reads can affect side-effecting register reads; the source documents controller, PPUDATA, PPUSTATUS, and `$4015` contexts. On 2A07 the extra-read problem is fixed, while the detailed mechanism remains uncertain. (`DMA`, “Register conflicts,” lines 368–374; `APU DMC`, lines 501–504.)
- Explicit/implicit stop timing can produce aborted or unexpected DMA in the documented cases, with stated 2A03 revision qualifications and unknown 2A07 susceptibility. (`DMA`, “Bugs,” lines 223–227.)
- APU address, length, byte count, wrap, loop, IRQ, and `$4015` behavior are documented separately from CPU transfer timing. (`APU DMC`, lines 424–500.)

These are source-text conclusions, not independent measurements performed during this research.

## 2. Claims supported by project documents or cross-source interpretation

- ChipComposer is a composition/audio application, not a general NES emulator. The architectural split and headless APU boundary are documented in `docs/06-system-architecture.md` §§1–3.
- The proposed APU uses a DMC memory trait and may report DMA timing; its callback may read one byte from prepared immutable memory. (`docs/06` §§2/5; `docs/09-audio-engine-specification.md` §4.4.)
- The project explicitly says an APU-only engine cannot infer arbitrary CPU/driver instruction delays and that DMA effects on sound-driver timing are only claimed when the CPU/driver schedule is modeled. (`docs/09` §§1, 4.4, 5.2.)
- The interpretation that CPU stalls affect audio **indirectly**, by changing the timing of CPU-issued register writes, is the architectural consequence of combining the DMA and project timing descriptions. It is not a claim that the DMA has no effect on a running game.
- The recommendation to keep a DMC buffer/reader model but not implement CPU instructions is a scope recommendation based on the product documents and source split; it is not itself a NESdev hardware fact.

## 3. Ambiguous, incomplete, or revision-limited evidence

1. **2A07 halt mechanism:** `APU DMC` summarizes the fix as halting on an instruction’s first/opcode cycle; `DMA` says a different address may appear during 2A07 no-op cycles and calls that suspected, with the mechanism not understood. These statements can coexist as a high-level software-facing description and an unresolved bus-level explanation, but the exact PAL mechanism is not established.
2. **Aborted-DMA revision scope:** The `DMA` article gives explicit revision names for the unexpected reload bug, but does not provide an equivalent complete revision table for the aborted-DMA case. Do not fill the gap by assuming “all 2A03,” “all official CPUs,” or “only named revisions.”
3. **Late RP2A03G boundary:** “Late” and “sometime in 1990” do not identify an exact mask, lot, or production boundary.
4. **PAL stop-bug susceptibility:** The source explicitly says it is unknown whether 2A07 is affected.
5. **Clone behavior:** UA6527P is a cited example, not a universal model for clones. The CPU variants page that could give broader revision context is not present locally.
6. **Underlying test evidence:** The `DMA` article cites manual test suites/forum posts for its bug claims. Their text, fixtures, and results were not locally inspected or independently reproduced here.
7. **Audio equivalence of a simplified reader service:** NESdev documents DMA filling the sample buffer and the output unit consuming it, but the inspected sources do not compare a hardware-timed fetch service with immediate/untimed or preloaded byte service using suitable digital traces or audio results. Equivalence is unverified; the evidence also does not establish that simplified service is necessarily audibly different. A fixed timestamped APU write trace removes the inherent need to execute the CPU instructions that produced it, but the renderer still needs declared reader, buffer-availability, and output-consumption semantics. Immediate service remains an unverified simplification, not an approved architecture decision.
8. **Current project accuracy policy:** `docs/15` Q-03 leaves the target accuracy level and acceptable revision-specific exceptions unresolved. The reports do not select a profile.

## 4. Existing-document discrepancy resolved by current tree

Prior files in `docs/review/nesdev-technical-audit/` say the detailed `DMA` snapshot is missing. In the repository tree inspected for this report, `assets/nesdev/dma/DMA - NESdev Wiki.html` is present and readable as revision 23450. This resolves the local-source-availability question for the DMA article’s documented timing topics, but does not resolve CPU-revision or hardware-reproduction questions. The older reports were left unchanged.

## 5. Missing or insufficient source evidence

- **CPU variants:** `https://www.nesdev.org/wiki/CPU_variants` is linked from local articles but no corresponding local snapshot is present. The 2A03 overview and specific DMA-page revision notes do not replace a complete variants reference.
- **APU DMA placeholder:** `assets/nesdev/components/APU DMA - NESdev Wiki.html` contains no article text. It is not the detailed DMA page and contributes no timing evidence.
- **Revision dates:** The snapshots identify MediaWiki revision IDs and parser-cache timestamps but not reliable last-modified dates.
- **Independent verification:** No ROM/test suite, emulator, forum test post, console, flash cart, or audio capture was run or inspected in this task.
- **Implementation evidence:** No Rust APU/engine implementation exists in the inspected baseline; no implementation correctness or test result can be concluded.

## 6. Research questions that remain open

1. Which exact RP2A03 revisions implement the aborted one-cycle DMA, and what evidence supports each revision boundary?
2. What is the exact current CPU-variants evidence for RP2A03 letterless/G/H, RP2A07, and clones, including the clone one-APU-cycle sample-end difference?
3. Is the 2A07 opcode-first halt summary the complete rule for all DMC load/reload cases, or only the user-visible explanation of the read-conflict fix?
4. Can a pinned test ROM/manual trace independently reproduce the documented stop cases and OAM edge costs for each claimed CPU revision?
5. Does any future Strict Target requirement include actual CPU-visible cycle budgets or register-read conflicts, and if so, which exact driver/game instruction schedule and machine profile are in scope?
6. What does the proposed `nes-apu` DMA observer report, and what schedule supplies any requested stall validation? The current `DmaObserver` sketch reports a stall count, but the proposed interface does not define a complete CPU read/write bus schedule; the `CpuRead`/OAM-event sketch is not a full schedule. An observer is not automatically a CPU bus simulator and cannot by itself validate complete DMC/OAM arbitration, arbitrary driver/game execution timing, or CPU-visible side effects. Keep these as separate future capabilities; define their inputs only if an approved schedule-level requirement needs them.

## 7. Recommended next research steps (not implementation)

1. Add or locate a revision-pinned local `CPU variants` source snapshot in a separately authorized source-curation task.
2. Inspect the DMA article’s cited manual-test/forum evidence and record exact test-ROM/source revisions before making broader hardware-reproduction claims.
3. If a future product requirement needs CPU timing, define the bounded claim first: selected CPU/revision, NTSC/PAL, reset/get-put phase, CPU read/write trace, OAM schedule, and bus devices included. Use an external emulator/test harness or measured evidence as appropriate; do not infer the result from a DMC audio-only render.
4. Reconcile any future API interpretation of “DMA observer” with the proposed contracts through the project’s normal approval process. No specification change is authorized by this report.
