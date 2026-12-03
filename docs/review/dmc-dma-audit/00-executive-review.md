# Independent Audit — DMC DMA Research

**Audit date:** 2026-12-03
**Scope:** Documentary review of the six DMC DMA research reports, local NESdev HTML snapshots, relevant ChipComposer specifications/Skills, and earlier NESdev audit material. No source or project documentation was changed.

## Verdict

**APPROVED WITH MINOR CLARIFICATIONS**

The research is reliable for its central hardware conclusions and is suitable to inform a controlled documentation-correction proposal. The detailed NESdev `DMA` snapshot is present at revision **23450** and directly supports the reported normal DMC DMA timing, load/reload phase distinction, write-cycle retries, OAM arbitration, stop-timing exceptions, and read-conflict descriptions. The reports correctly identify the earlier “detailed DMA page unavailable” conclusion as stale.

The architectural distinction is also sound: audio rendering from a fixed, timestamped APU trace needs the DMC output unit and reader/buffer behavior, but does not inherently require executing 6502 instructions. This is not equivalent to saying that DMA fetch events may be omitted or assigned arbitrary timing while still claiming complete hardware-level audio equivalence. CPU-cycle stall accounting, CPU-visible conflicts, and OAM arbitration require additional schedule/bus context when those claims are in scope.

## Findings by severity

| Severity | Count | Summary |
|---|---:|---|
| Critical | 0 | No critical error found. |
| High | 0 | No high-severity error found. |
| Medium | 2 | Audio-side fetch-timing equivalence is not directly demonstrated; proposed DMA-observer contract is not a complete CPU-bus schedule interface. |
| Low | 1 | The explanation of the APU-DMC page’s broad “1–4 cycles” summary should distinguish direct evidence from inference. |
| Informational | 1 | Prior audit statements that the detailed DMA page was absent are outdated in the current repository. |

Finding IDs and classifications are expanded in `01-claim-by-claim-verification.md`.

## Main strengths

- Correctly distinguishes the detailed `DMA` page from the empty `APU DMA` page.
- Correctly records revision IDs and parser-cache timestamps without presenting cache timestamps as article publication or modification dates.
- Correctly separates the DMC output unit, sample buffer, memory reader, and byte-fetch operation from CPU bus arbitration and CPU-visible effects.
- Does not claim that linked DMA tests were run or that physical hardware was exercised.
- Preserves the unknown status of RP2A07 susceptibility to the stop-timing bugs and the incomplete CPU-revision coverage.
- Keeps Composer/Strict Target validation separate from physical-console testing and avoids expanding ChipComposer into a general NES emulator.

## Principal qualifications

1. NESdev’s source text establishes a DMA-fed reader and an independently clocked output unit; it does not itself demonstrate that an instantaneous/preloaded reader-service abstraction produces cycle-identical audio in every start/stop/loop case. The research acknowledges this gap, but its executive architectural wording should retain the qualification.
2. The proposed `DmaObserver` reports a stall count, but `docs/16-api-contracts.md` does not provide a complete CPU read/write bus-cycle input. `docs/09-audio-engine-specification.md` sketches `CpuRead` and OAM events, but not a general CPU write schedule. This is a contract-definition gap for future exact stall claims, not a reason to require CPU simulation for fixed-trace audio.
3. The APU-DMC page’s “1–4 cycles” summary is not a complete timing model. A one-cycle aborted DMA is independently described in the detailed DMA article; the sources do not map every duration in the broad range to a condition.

## Readiness and limits

The core DMC DMA timing claims were independently checked against the local primary-source text and are generally accurate with the stated phase and exceptional-case qualifications. CPU-variant coverage remains incomplete; the local `CPU variants` article is absent, and the DMA article explicitly leaves RP2A07 stop-bug susceptibility unknown. DMA test material is linked by the DMA article but its underlying posts, ROMs, results, and execution were not independently inspected.

No Rust tests, test ROMs, emulator runs, physical NES tests, or PCM comparisons were performed for this documentary audit. These are not required to verify what the local source text says, but they prevent claims of independent experimental reproduction or measured audio equivalence.

**Conclusion:** Proceed with narrowly scoped documentation clarifications. Do not treat this audit as approval of a new architecture, a completed implementation, a CPU-compatibility claim, or a hardware test result.
