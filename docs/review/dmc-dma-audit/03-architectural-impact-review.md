# Architectural Impact Review — DMC DMA

## Scope boundary

ChipComposer is a music-composition and software audio-rendering application, not a physical NES hardware project, complete NES emulator, CPU emulator, or general-purpose game emulator. Its proposed architecture separates the headless NES Audio Core, NES Music Domain, and GUI. The DMC audit must preserve the difference between:

- **Audio-side DMC:** output timer/level, shift register, sample buffer, memory-reader state, fetch availability, loop/end/IRQ state, and contribution to rendered audio.
- **CPU/bus-side DMA:** RDY halts, read/write retries, get/put bus phases, OAM-DMA arbitration, repeated CPU reads, and software-visible side effects.

The local NESdev source supports this separation, but the byte-fetch operation itself is not optional to the hardware reader: DMA is how the hardware supplies a byte to the sample buffer.

## What is needed for audio from a fixed APU trace

For a fixed, timestamped APU register-write trace, the renderer does not need to discover why or when the CPU produced those writes. Its DMC audio model still needs:

1. The region-selected DMC rate/output timer and seven-bit DAC level, including `$4011` direct writes and the conditional ±2 bit rule.
2. Shift-register, bit-count/silence, and sample-buffer full/empty behavior.
3. Reader address/count/reload, `$4012/$4013` formulas, wrap, start/stop/restart, loop, and final-fetch IRQ/status semantics where register behavior is included.
4. A bounded source of the bytes at the reader’s requested addresses. ChipComposer’s proposed immutable/prevalidated sample storage is a product abstraction, not an emulated 6502 memory map.
5. A declared cycle model for when a fetched byte becomes available to the buffer. Do not conflate a reader request with the bus get, nor the bus get with an output-unit clock.

No primary source inspected establishes that an immediate or untimed memory-reader callback is cycle-identical to DMA-serviced hardware in all cases. The fixed-trace conclusion should therefore be phrased as “no CPU instruction simulator is inherently required,” not “all DMA timing can be discarded without affecting any audio-accuracy claim.” Tests or references can establish the necessary simplification for a named accuracy profile.

CPU stalls can affect a running driver indirectly by moving later CPU-issued writes in time. When the register-write trace already includes authoritative timestamps, that timing effect is already embodied in the input trace; the renderer need not re-execute the instructions that generated it.

## What requires a CPU/bus schedule

| Responsibility | Audio trace rendering | Schedule/driver/game validation |
|---|---|---|
| DMC output unit and DAC behavior | Required | Required for APU output |
| DMC reader, sample buffer, valid byte source | Required | Required |
| Reader fetch availability under declared audio timing model | Required at the level promised by the renderer | Required |
| DMC halt/dummy/alignment/get cycle accounting | Not inherently required to render a fixed trace if no CPU timing claim is made; retain only if the selected audio accuracy claim requires it | Required for CPU-stall claims |
| Retry on CPU write cycles | No, if the trace timestamps are fixed and CPU stalls are outside the claim | Requires CPU read/write cycle schedule |
| OAM DMA collision and alignment | No for composition audio without OAM activity in scope | Required if validating a workload with OAM/DMC overlap |
| Repeated side-effecting reads and register conflicts | No for audio generation from a fixed write trace | Requires bus/device models and relevant CPU read schedule |
| Actual driver/game update timing and cycle budget | Not established by an APU-only render | Requires the actual workload, CPU schedule or external executing harness |

The DMA article explicitly shows why isolated durations cannot simply be summed during OAM DMA: DMC gets take priority at collisions, no-op phases overlap, and documented end-position costs differ. A generic constant “four cycles per DMC byte” is not a sufficient game-timing model.

## CPU/region scope

For baseline composition audio, regional DMC rate tables and the selected APU region matter. The local sources do not justify treating all CPU variants as identical for DMA behavior. The DMA article qualifies the unexpected reload to RP2A03H and late RP2A03G, leaves RP2A07 stop-bug susceptibility unknown, and names UA6527P only as a clone example. The local CPU-variants page is absent.

Use the existing profile terminology and stated gates. Do not create a new mask-level CPU profile or claim a full PAL bus model based on the present sources. Strict Target means validation against the selected software hardware/driver profile; it does not mean physical-console testing.

## Current ChipComposer documents and Skills

### Consistent with the audited distinction

- `AGENTS.md` §§D–F puts APU-cycle-to-PCM rendering in the audio core, DMC memory reads in prepared immutable storage, and explicitly forbids inferring game CPU/DMC timing safety from an APU-only model.
- `docs/06-system-architecture.md` §§2 and 5 places a DMC memory trait and DMA notifications in `nes-apu` while keeping CPU/game runtime verification separate.
- `docs/09-audio-engine-specification.md` §§1 and 4.4 states DMA effects on sound-driver timing are claimed only when the corresponding CPU/driver schedule is modeled; §5.2 makes CPU-read/OAM events optional for direct preview.
- `docs/10-hardware-validation-specification.md` §2 separates static checks from measured runtime workload; §5.6 labels DMA budget/read-conflict analysis as schedule-dependent.
- `docs/12-testing-strategy.md` §§4.1–4.2 distinguishes digital APU tests from harnesses that require CPU/bus/PPU inputs.
- The five Skills, especially NES APU Hardware and Audio Verification, preserve source qualifications and distinguish APU-only evidence from driver/game timing. None says ordinary software audio-model validation requires physical hardware.

### Contract clarification warranted

`docs/16-api-contracts.md` §4’s `DmaObserver` callback reports `stalled_cpu_cycles` but does not define how those cycles are derived from CPU reads/writes. The `ApuOperation` sketch in `docs/09` includes `CpuRead` and `OamDma`, but it has no general CPU write event; `Write` is limited to APU register writes. The research identifies the ambiguous observer meaning in `04` §6, but the architectural summary should make clear that the current proposal is not yet a complete schedule-validation interface.

This is a proposed-contract gap, not evidence that the audio/CPU boundary is wrong. If a concrete target requires CPU timing, the project should define that bounded claim and its schedule source first. A verifier may use an external emulator/test harness; the research provides no basis for putting a production CPU emulator inside `nes-apu` or the GUI.

## Architectural conclusion

The research’s main recommendation is correct with the fetch-timing qualification above:

- Implement the audio-side DMC behavior needed to produce the declared APU signal.
- Do not require CPU instruction simulation merely because DMC sample bytes are obtained by hardware DMA.
- Add CPU bus-stall, OAM arbitration, register-conflict, or actual driver/game schedule modeling only when a specific compatibility or timing claim requires it and its input schedule/evidence is defined.
- Do not treat strict static sample layout checks, a fixed register trace, or software conformance tests as proof of physical-console behavior.

No architecture change is approved or proposed by this documentary audit.
