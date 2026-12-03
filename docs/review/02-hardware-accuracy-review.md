# ChipComposer — NES Hardware Accuracy Review

## Scope and evidence standard

Reviewed `docs/01-hardware-research.md` in full, then checked its main claims against NESdev’s APU, channel, DMA, mixer, and NSF documentation. NESdev pages were reachable in search results but direct fetches returned HTTP 403 in this environment; links below identify the authoritative pages and relevant sections. This review therefore treats NESdev as the cited primary reference and does not claim independent physical measurement.

Status language:

- **Supported/documented:** consistent with the cited NESdev description.
- **Model choice:** a deterministic emulator/render policy, not a universal console property.
- **Variant/uncertain:** revisions or evidence are not sufficiently uniform for an unconditional rule.

## APU research assessment

The hardware document is technically strong and more careful than a typical product-level APU summary. It correctly distinguishes CPU cycles from APU cycles and software music-driver ticks, and separates APU facts from emulation, driver, and editor policies.

| Topic | Assessment |
|---|---|
| Architecture and register map | Supported. The five base channels and global frame/status controls are correctly separated. `$4015` is correctly treated as the readable status exception; `$4017` read is not frame-counter status. |
| Pulse channels | Supported. The two channels have independent state. Frequency formula and `<8` mute condition are stated correctly; writable low timer values are not misreported as invalid. |
| Duty sequences | Supported. All four sequences are represented, and sequence 3 is correctly identified as inverted 25%, not a conventional independent 75% pulse. |
| Sweep | Supported. Pulse 1 and pulse 2 negate arithmetic differ; shift zero and target overflow while disabled are called out. This is an important and easy-to-miss detail. |
| Envelope and length | Supported. Quarter-/half-frame clocks, shared envelope loop/length-halt bit, load-on-enable, and disable clearing are described. The table is explicitly tied to a public abstraction rather than an invented off-by-one rule. |
| Triangle | Supported. The waveform, CPU-rate timer formula, linear and length counters, held DAC when gated, length-only status, no pulse-style low-timer mute, and lack of a normal volume register are all represented. |
| Noise | Supported. The 15-bit LFSR taps and modes, non-resetting mode switch, region tables, and state-dependent 31/93-step short sequence are appropriately qualified. |
| DMC | Supported. The separate output and reader units, LSB-first deltas, conditional ±2 behavior (out-of-range attempts leave level unchanged), address/length encoding, `$8000` wrap, IRQ-on-final-fetch, and `$4015` semantics are covered. |
| DMC DMA | Supported with appropriate scope. Ordinary DMA is 3 or 4 halted cycles, not always four; OAM interaction and read side effects are not simplified into a universal cost. |
| Frame counter | Supported. The separate 4-/5-step sequences, NTSC/PAL event tables, delayed `$4017` write, and immediate mode-1 quarter/half clocks are in the specified model. |
| Mixing | Supported. The nonlinear pulse and TND equations, shared TND path, and DMC-level effect on triangle/noise contribution are correctly explained. Analog output filtering is kept distinct from APU registers. |
| NSF and game runtime | Correct architectural distinction. NSF is a 6502 program plus data and header; it is not editable music data and is not a patched NES game ROM. |

NESdev references: [APU](https://www.nesdev.org/wiki/APU), [APU Pulse](https://www.nesdev.org/wiki/APU_Pulse), [APU Triangle](https://www.nesdev.org/wiki/APU_Triangle), [APU Noise](https://www.nesdev.org/wiki/APU_Noise), [APU DMC](https://www.nesdev.org/wiki/APU_DMC), [APU Envelope](https://www.nesdev.org/wiki/APU_Envelope), [APU Length Counter](https://www.nesdev.org/wiki/APU_Length_Counter), [APU Frame Counter](https://www.nesdev.org/wiki/APU_Frame_Counter), [APU Mixer](https://www.nesdev.org/wiki/APU_Mixer), [DMA](https://www.nesdev.org/wiki/DMA), [NSF](https://www.nesdev.org/wiki/NSF).

## Confirmed technical errors

**None found** in the reviewed APU hardware research. That finding is not equivalent to a claim that every edge case is settled or that the proposed emulator implementation has passed conformance tests.

## Hardware gaps and qualifications

### M-02 — Clock API cannot represent the cited fractional nominal clocks

`docs/01-hardware-research.md` gives nominal clocks as fractional derived values, while `docs/16-api-contracts.md` sketches `CpuClockHz(pub u32)`. The rounded integer may be a deliberate emulator policy, but the contract currently does not say so. Use an exact rational/divider representation or explicitly document the rounded rate and its drift envelope. This finding is detailed in [Recommended Corrections](08-recommended-corrections.md).

### M-03 — `$4015` open-bus bit has no public bus-context contract

`docs/01-hardware-research.md` §9 correctly notes that status bit 5 is open bus and requires CPU bus context for full bus emulation. `docs/16-api-contracts.md` §4 offers `read_register(cycle, address) -> u8` with no open-bus input, bus model, or explicit approximation policy. The API therefore cannot implement every behavior the research describes. Decide whether the APU API accepts a bus value/callback, or whether the selected APU accuracy profile deliberately leaves bit 5 unspecified. Since a music player may not use this bit, this is a bounded gap, not an invalidation of base audio playback.

### Profile boundary for DMA and physical hardware

The documentation correctly states that APU-only playback cannot predict arbitrary CPU instruction delays or all game-level DMC/OAM interactions. The product should preserve this boundary in marketing and diagnostics: software validation can establish register encoding and known static constraints; exact timing safety in a particular game requires its CPU schedule, mapper behavior, and workload, and the strongest compatibility claims require hardware-assisted testing.

## Decisions that are acceptable

- Treating deterministic noise/reset state as an emulation policy is correct given the documented initialization uncertainty.
- Supporting NTSC and PAL as explicit profiles while leaving Dendy and early revisions out of v1 is a reasonable scope decision.
- Using an integer/fixed-point renderer for repeatability is acceptable if the renderer is versioned and is not presented as the one true analog output.
- Warning on hardware-valid silence, ultrasonic content, and potentially click-prone transitions is appropriate; strict hardware validity should not silently become aesthetic policy.
- Keeping the CPU/DMA model outside the basic APU crate is acceptable for the stated APU-focused preview, provided game-timing claims remain conditional on a driver/game execution model.

