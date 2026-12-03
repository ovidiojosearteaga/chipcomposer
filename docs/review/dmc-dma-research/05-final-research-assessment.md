# Final Research Assessment — DMC DMA

## Executive summary

The detailed local NESdev **DMA** article is present and readable at revision 23450, contrary to earlier audit reports that said it was absent. It documents the main DMC DMA mechanics: distinct load and reload requests, get/put alignment, read-cycle-only CPU halts, dummy and optional alignment cycles, normal 3/4 halted-cycle cases, DMC-over-OAM get priority, and timing-specific stop bugs.

The most important architectural distinction is between:

- **DMC audio behavior:** output timer, shift register, sample buffer, memory-reader counters, loop/end behavior, and DAC level; and
- **CPU/bus behavior:** DMA halt/retry cycles, OAM arbitration, repeated side-effecting reads, and instruction timing.

ChipComposer needs the audio-side DMC state for rendering a fixed APU write trace; CPU/bus simulation is needed only for scoped CPU/driver/game compatibility claims. This does not show that immediate or untimed byte service is audio-equivalent to hardware-timed fetching: that equivalence has not been demonstrated, and the evidence does not establish the opposite either. No source establishes a need for a production CPU emulator in the current composition architecture.

## Main technical conclusions

- A DMC fetch request requires playback enabled, an empty sample buffer, and bytes remaining. The output unit consumes buffered bytes into its shift register; if no byte is available at a byte boundary, it holds the output level unchanged for eight DMC timer clocks.
- The reader owns address/count state. Sample start is `$C000 + 64A`; programmed length is `16L + 1`; address wraps `$FFFF` to `$8000`. Loop restart and final-byte IRQ occur on reader fetch/count events, not when the final bit is heard.
- A load DMA begins from `$4015` enable when the buffer is empty and targets a get-cycle halt in the second following APU cycle. Reload DMA is triggered when the output unit empties the buffer and targets a put-cycle halt.
- DMA can halt only on a CPU read. Its halt cycle, mandatory dummy cycle, optional alignment cycle, and actual get are distinct. Ordinary isolated transfers are 3 or 4 CPU cycles, with load/reload phase and odd write-delay parity determining which. Do not use one unconditional four-cycle rule.
- DMC get wins over OAM get. The no-op phases can overlap, so OAM interaction commonly adds two cycles and has documented one-/three-cycle edge cases; it is not isolated DMC timing added to the 513/514-cycle OAM baseline.
- 2A03 read-cycle repetition can corrupt or consume side-effecting controller, PPU, or status reads. 2A07 fixes the documented extra-read problem, but the bus mechanism is not fully understood. Stop-bug susceptibility is revision-specific or unknown; the PAL case remains unverified in the source.

## Architectural assessment

The minimum justified Audio Core model is a DMC output unit plus sample-buffer and memory-reader state, backed by prevalidated immutable bytes and region-specific DMC timing, with declared fetch-availability semantics. Immediate/untimed byte service may be considered only as an unverified simplification. APU register start/stop/restart, loop, status, and IRQ semantics should remain distinct from CPU IRQ execution.

The Audio Core does **not** inherently need to emulate 6502 instructions, RDY, controller or PPU buses, OAM DMA, or repeated register reads to produce audio from a fixed register-operation trace. A DMA observer can record events only under defined semantics; it is not itself a CPU bus simulator. The proposed interface does not define a complete CPU read/write schedule and therefore cannot claim complete DMC/OAM arbitration or arbitrary driver/game timing validation. Those future schedule-level claims need a defined schedule and, for CPU-visible effects, the relevant bus/device behavior. Existing `docs/09-audio-engine-specification.md` sketches CPU/OAM timing operations, but does not make them a complete schedule-validation contract.

Strict Target can validate DMC rate/region, sample encoding/address/length, available bytes, loop/IRQ semantics, and driver-specific memory layout without claiming physical testing. Runtime cycle budgets and register-read hazards require an actual driver/game workload and belong to measured or external verification, not static song validation.

## Evidence gaps and limits

- The dedicated CPU-variants page is absent. The local DMA article does not give a complete revision matrix for aborted DMA, and its “late RP2A03G” date boundary is approximate.
- Whether 2A07 is affected by the stop-timing bugs is explicitly unknown; its bus-level no-op behavior is not fully understood.
- The DMA article cites manual test posts, but they were not inspected or independently reproduced.
- No CPU/driver emulator, test ROM, physical NES, flash cart, audio capture, Rust test, or implementation was exercised. This research does not claim implementation accuracy or hardware validation.
- The prior NESdev audit’s “DMA snapshot absent” statement is stale relative to the current tree. The snapshot now present is revision 23450; the older audit files were not edited.

## Research-gap status

**Partially closed.** The earlier gap in local primary-source coverage for detailed DMA timing is closed: the DMA page is now available and supports the core documented timing and arbitration conclusions. The broader DMC-DMA research gap remains partial because CPU-revision coverage and PAL stop-bug behavior are incomplete, cited test evidence was not independently inspected, and no physical/harness verification was performed.

## Recommended next action

No implementation action is authorized or recommended as part of this research-only task. If revision-specific compatibility or runtime timing claims become a concrete requirement, first obtain the CPU-variants source and inspect the DMA page’s cited test evidence, then define the exact target revision and CPU/OAM schedule. Do not expand ChipComposer into a CPU emulator without a separately approved, concrete requirement.

## Validation record

- Created only the six requested reports in `docs/review/dmc-dma-research/`.
- Existing specifications, ADRs, Skills, source snapshots, and prior audit reports were not modified.
- The working tree already contained untracked source directories `assets/nesdev/cpu/`, `assets/nesdev/dma/`, and `assets/nesdev/dmc/` before report creation; they were inspected but left untouched.
- No Rust tests or physical-hardware tests were run. No such result is claimed.
