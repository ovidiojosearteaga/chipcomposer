# NES APU Hardware Source Map

Navigation aid only. `docs/01-hardware-research.md` and its cited NESdev pages are authoritative; this file adds no tables, hardware rules, or new interpretation.

| Topic | ChipComposer source | NESdev source |
|---|---|---|
| Clock ratios and frame-sequence periods | [`docs/01-hardware-research.md` §1.1](../../../../docs/01-hardware-research.md#11-clocks-and-sequence-periods) | [Cycle reference chart — Clock rates](https://www.nesdev.org/wiki/Cycle_reference_chart#Clock_rates); [APU Frame Counter](https://www.nesdev.org/wiki/APU_Frame_Counter) |
| Register map and global control | [`docs/01-hardware-research.md` §2](../../../../docs/01-hardware-research.md#2-register-map-and-global-control) | [APU — Registers](https://www.nesdev.org/wiki/APU#Registers) |
| Pulse timer, duty sequences, output gating, and sweep | [`docs/01-hardware-research.md` §3](../../../../docs/01-hardware-research.md#3-pulse-channels) | [APU Pulse — Sequencer operation](https://www.nesdev.org/wiki/APU_Pulse#Sequencer_operation); [Duty Cycle Sequences](https://www.nesdev.org/wiki/APU_Pulse#Duty_Cycle_Sequences); [Sweep unit operation](https://www.nesdev.org/wiki/APU_Pulse#Sweep_unit_operation) |
| Envelope and length counters | [`docs/01-hardware-research.md` §4](../../../../docs/01-hardware-research.md#4-envelope-and-length-counter) | [APU Envelope](https://www.nesdev.org/wiki/APU_Envelope); [APU Length Counter](https://www.nesdev.org/wiki/APU_Length_Counter) |
| Triangle waveform, counters, halt, and held DAC | [`docs/01-hardware-research.md` §5](../../../../docs/01-hardware-research.md#5-triangle-channel) | [APU Triangle](https://www.nesdev.org/wiki/APU_Triangle); [Linear counter control](https://www.nesdev.org/wiki/APU_Triangle#Linear_counter_control_%28%244008%2C_write%29); [Halting triangle](https://www.nesdev.org/wiki/APU_Triangle#Halting_triangle) |
| Noise LFSR, modes, and region periods | [`docs/01-hardware-research.md` §6](../../../../docs/01-hardware-research.md#6-noise-channel) | [APU Noise — Operation](https://www.nesdev.org/wiki/APU_Noise#Operation); [Mode and period](https://www.nesdev.org/wiki/APU_Noise#Noise_mode_and_period_%28400E%2C_write%29); [CPU variants](https://www.nesdev.org/wiki/CPU_variants) |
| DMC output unit, memory reader, rates, loop, and IRQ | [`docs/01-hardware-research.md` §7](../../../../docs/01-hardware-research.md#7-dmc-channel) | [APU DMC](https://www.nesdev.org/wiki/APU_DMC) |
| DMC DMA stalls and CPU interactions | [`docs/01-hardware-research.md` §8](../../../../docs/01-hardware-research.md#8-dmc-dma-and-interactions) | [DMA](https://www.nesdev.org/wiki/DMA); [DMC DMA](https://www.nesdev.org/wiki/DMA#DMC_DMA); [Register conflicts](https://www.nesdev.org/wiki/DMA#Register_conflicts) |
| `$4015` status and side effects | [`docs/01-hardware-research.md` §9](../../../../docs/01-hardware-research.md#9-4015-status) | [APU — Status](https://www.nesdev.org/wiki/APU#Status) |
| Frame counter sequence and `$4017` timing | [`docs/01-hardware-research.md` §10](../../../../docs/01-hardware-research.md#10-frame-counter) | [APU Frame Counter](https://www.nesdev.org/wiki/APU_Frame_Counter) |
| Nonlinear mixer and external analog paths | [`docs/01-hardware-research.md` §11](../../../../docs/01-hardware-research.md#11-nonlinear-mixer-and-analog-output) | [APU Mixer](https://www.nesdev.org/wiki/APU_Mixer) |
| Reset and uncertain initial state | [`docs/01-hardware-research.md` §12](../../../../docs/01-hardware-research.md#12-powerreset-and-unresolved-behavior) | [CPU power-up state — APU](https://www.nesdev.org/wiki/CPU_power_up_state#APU); [APU Noise — Operation](https://www.nesdev.org/wiki/APU_Noise#Operation) |

## Known qualifications to revisit

- `docs/01-hardware-research.md` §6.2 records the early RP2A03 noise-mode/rate exception.
- §8.1 scopes revision/timing-sensitive DMA behavior and unverified PAL susceptibility.
- §9 explains that complete `$4015` bit-5 behavior needs CPU open-bus context; compare `docs/16-api-contracts.md` §4.
- §12 records conflicting noise power-up references and other uncertain reset state; deterministic test reset is a model choice.
- §11 separates digital mixing from external analog output/filter paths.
