# Original NES APU Hardware Research

**Research date:** 2026-12-01  
**Primary authority:** [NESdev Wiki — APU](https://www.nesdev.org/wiki/APU) and its linked component pages.  
**Scope:** original NTSC RP2A03 and PAL RP2A07 base APU. Cartridge expansion audio and clone-specific behavior are outside the initial profile.

## 1. Evidence and terminology

Statements labeled **Documented** summarize the cited NESdev material. **Derived** values follow arithmetically from documented clocks/tables. **Emulation policy** and **driver/product policy** are explicitly identified. NESdev documents some revision-dependent and uncertain behavior; those cases must not be turned into unconditional validation rules.

Useful distinctions:

- One APU cycle is two CPU cycles.
- Pulse/noise/DMC timers are clocked at APU rate; their tables/formulas commonly express CPU-cycle periods.
- Triangle's timer clocks each CPU cycle.
- APU frame-counter timing is not inherently synchronized to PPU frames.
- A music driver's `PLAY` tick is software scheduling, not automatically an APU frame-counter tick.

### 1.1 Clocks and sequence periods

Sources: [Cycle reference chart — Clock rates](https://www.nesdev.org/wiki/Cycle_reference_chart#Clock_rates), [APU — Glossary](https://www.nesdev.org/wiki/APU#Glossary), [APU Frame Counter](https://www.nesdev.org/wiki/APU_Frame_Counter).

| Property | NTSC RP2A03 | PAL RP2A07 |
|---|---:|---:|
| Master clock | 21.477272 MHz ±40 Hz; 236.25 MHz / 11 by definition | 26.6017125 MHz by definition |
| CPU divider | 12 | 16 |
| CPU clock | 1.789772727… MHz | 1.66260703125 MHz |
| APU clock | CPU / 2 | CPU / 2 |
| 4-step frame sequence | 29,830 CPU cycles | 33,254 CPU cycles |
| 5-step frame sequence | 37,282 CPU cycles | 41,566 CPU cycles |
| Approx. 4-step quarter/half/sequence rates | 240/120/60 Hz | 200/100/50 Hz |

These clocks are **Derived/Documented nominal ratios**, not an assumption that every clone has identical timing. The nominal NTSC CPU rate is `19,687,500 / 11` Hz; the nominal PAL CPU rate is `53,203,425 / 32` Hz. Implementations should retain these rational rates for CPU-cycle-to-output-frame conversion rather than rounding each region to an integer. Measured oscillator variation and clone differences are separate tolerances, not changes to the nominal ratio. Dendy and other variants require a separate future profile.

## 2. Register map and global control

Source: [APU — Registers](https://www.nesdev.org/wiki/APU#Registers).

| Address | Bit layout | Purpose |
|---|---|---|
| `$4000`, `$4004` | `DDLC VVVV` | Pulse duty, length halt/envelope loop, constant-volume select, volume/envelope divider |
| `$4001`, `$4005` | `EPPP NSSS` | Pulse sweep enable, period, negate, shift |
| `$4002/$4003`, `$4006/$4007` | timer low; `LLLL LTTT` | Pulse timer and length index; high write restarts envelope/resets phase |
| `$4008` | `CRRR RRRR` | Triangle control/length halt and linear-counter reload |
| `$400A/$400B` | timer low; `LLLL LTTT` | Triangle timer and length index; high write sets linear reload flag |
| `$400C` | `--LC VVVV` | Noise length halt/envelope loop, constant-volume select, volume/envelope divider |
| `$400E` | `M--- PPPP` | Noise mode and period index |
| `$400F` | `LLLL L---` | Noise length index; restarts envelope |
| `$4010` | `IL-- RRRR` | DMC IRQ enable, loop, rate index |
| `$4011` | `-DDD DDDD` | DMC direct 7-bit output |
| `$4012` | `AAAA AAAA` | DMC sample-address reload |
| `$4013` | `LLLL LLLL` | DMC sample-length reload |
| `$4015` | write `---D NT21`; read `IF-D NT21` | Channel enables/status |
| `$4017` | `MI-- ----` | Frame mode and IRQ inhibit |

APU registers are write-only except `$4015`. Reading `$4017` accesses controller behavior, not frame-counter status.

## 3. Pulse channels

Sources: [APU Pulse — Sequencer operation](https://www.nesdev.org/wiki/APU_Pulse#Sequencer_operation), [Duty Cycle Sequences](https://www.nesdev.org/wiki/APU_Pulse#Duty_Cycle_Sequences), [Sweep unit operation](https://www.nesdev.org/wiki/APU_Pulse#Sweep_unit_operation).

### 3.1 Timer and audible range

The timer reload `t` is an unsigned 11-bit value (`0…2047`). An 8-step waveform takes `16(t+1)` CPU cycles:

```text
f_pulse = f_CPU / (16 × (t + 1))
t       = f_CPU / (16 × f_pulse) - 1
```

**Documented:** values `0…7` are writable but silence the channel. They must not be described as invalid register values. For non-muted periods `8…2047`:

| Region | At `t=8` | At `t=2047` |
|---|---:|---:|
| NTSC | ~12,428.98 Hz | ~54.6195 Hz |
| PAL | ~11,545.88 Hz | ~50.7387 Hz |

Frequency rounding/clamping is **product policy**. Changing the reload value does not itself restart the current timer countdown.

### 3.2 Exact duty sequences

| `D` | Digital sequence after phase reset | Name in ChipComposer |
|---|---|---|
| 0 | `0 1 0 0 0 0 0 0` | 12.5% |
| 1 | `0 1 1 0 0 0 0 0` | 25% |
| 2 | `0 1 1 1 1 0 0 0` | 50% |
| 3 | `1 0 0 1 1 1 1 1` | **Inverted 25%** |

Duty 3 is the complement/inversion of duty 1. It must not be represented as a conventional independent 75% duty mode, even though six digital states are high. The hardware sequencer's internal direction explains the displayed lookup order; tests use the documented sequence.

### 3.3 Output gating and register writes

A pulse contributes its envelope/constant volume only when the sequencer output is 1, length counter is nonzero, current timer period `t` is at least 8, and sweep overflow is not muting it. The transient timer countdown is not the value compared with 8.

Writing `$4003/$4007`:

- loads length if the channel is enabled;
- restarts the envelope;
- resets pulse phase;
- updates timer high bits.

Avoiding repeated high writes for vibrato is a **driver technique** to avoid phase-reset clicks; phase reset is hardware behavior.

### 3.4 Sweep arithmetic and silence

For current period `t`, shift `S`, and change `c = t >> S`:

```text
non-negated target = t + c       (longer period, lower pitch)
pulse 1 negated    = t - c - 1   (ones' complement)
pulse 2 negated    = t - c       (two's complement)
```

Negative results clamp to zero. `S=0` means `c=t`, not zero change. Use wider/signed arithmetic in software; do not wrap the target into 11 bits.

Two independent conditions mute:

1. Current `t < 8`.
2. Calculated target > `$7FF`.

The target-overflow condition applies even when sweep enable is clear and does not require a sweep update. NESdev documents writing `$08` to the sweep register (disabled, negate set, shift zero) to prevent overflow muting when fully disabling sweep behavior.

On half-frame clocks, a current-period update requires divider zero, enabled sweep, nonzero shift, and no current muting. “No current muting” includes **both** conditions above: the update is skipped when `t < 8` even if the calculated target itself would fit in `$7FF` (for example current `t=4`, shift 1, target 6), as well as when the target overflows `$7FF`. The target-overflow mute applies even when the sweep is disabled and does not require an update clock. Divider reload/update details and the reload flag set by sweep-register writes must be modeled; nominal interval is `P+1` half frames subject to those conditions. This update-muting rule is documented by NESdev APU Pulse—Sweep unit operation and agreed by pinned rsemu 0.2.2 / MesenCE; no AccuracyCoin sweep test exists.

## 4. Envelope and length counter

Sources: [APU Envelope](https://www.nesdev.org/wiki/APU_Envelope), [APU Length Counter](https://www.nesdev.org/wiki/APU_Length_Counter).

### 4.1 Envelope

Pulse 1, pulse 2, and noise envelopes clock on quarter frames.

- Divider reload `V` gives period `V+1` quarter frames.
- `$4003/$4007/$400F` sets the start flag.
- If start is set at a quarter frame, it clears, decay loads 15, divider reloads, and ordinary decay does not also occur on that tick.
- Otherwise the divider clocks. At divider zero it reloads and decay decrements if nonzero; at decay zero it reloads to 15 only when looped.
- Constant-volume mode selects `V` directly, but the envelope's internal divider/decay still run.
- Pulse/noise bit 5 is shared between length halt and envelope loop.

### 4.2 Length counter

Pulse 1/2, triangle, and noise have length counters clocked on half frames. DMC uses a separate bytes-remaining counter.

- Nonzero/unhalted counters decrement; zero gates normal waveform-channel operation. For pulse/noise this forces mixer contribution to zero; for triangle it halts the sequencer but the last DAC step is still held, so “zero length” does not guarantee analog zero.
- Length loads occur only if the corresponding `$4015` enable is set.
- Clearing enable forces length to zero; re-enabling does not restore it.

Exact public table values, in half-frame units:

```text
Index  00  01  02  03  04  05  06  07  08  09  0A  0B  0C  0D  0E  0F
Value  10 254  20   2  40   4  80   6 160   8  60  10  14  12  26  14

Index  10  11  12  13  14  15  16  17  18  19  1A  1B  1C  1D  1E  1F
Value  12  16  24  18  48  20  96  22 192  24  72  26  16  28  32  30
```

NESdev explains the public table abstraction versus physical internal zero-clock behavior. Implement one documented abstraction and test boundary values rather than applying an extra ad hoc off-by-one correction.

## 5. Triangle channel

Source: [APU Triangle](https://www.nesdev.org/wiki/APU_Triangle), especially [Linear counter control](https://www.nesdev.org/wiki/APU_Triangle#Linear_counter_control_%28%244008%2C_write%29) and [Halting triangle](https://www.nesdev.org/wiki/APU_Triangle#Halting_triangle).

### 5.1 Waveform and timer

Exact 32-step, 4-bit sequence:

```text
15 14 13 12 11 10 9 8 7 6 5 4 3 2 1 0
 0  1  2  3  4  5 6 7 8 9 10 11 12 13 14 15
```

```text
f_triangle = f_CPU / (32 × (t + 1))
t          = f_CPU / (32 × f_triangle) - 1
```

Timer `t=0…2047`; waveform period `32(t+1)` CPU cycles. There is no pulse-style `t<8` mute. At `t=0`, NTSC output is ~55.93 kHz; minimum at `t=2047` is ~27.31 Hz NTSC/~25.37 Hz PAL. External filtering can turn ultrasonic output into an audible DC/pop phenomenon; that is rendering/console behavior, not an extra mute bit.

### 5.2 Linear counter and halt

At each quarter frame, in order:

1. If reload flag is set, load counter with `R`; otherwise decrement if nonzero.
2. If control `C` is clear, clear reload flag.

`$400B` sets the reload flag. `C` is also length-counter halt. While `C=1`, reload flag is not cleared, so a pending reload can occur every quarter frame.

The sequencer advances only while both linear and length counters are nonzero. The **timer divider itself continues clocking on every CPU cycle** regardless of those counters; the counters gate only the sequencer step/output update. If a timer expiry occurs while gated, the timer reloads and continues its phase without advancing the step. When either counter is zero:

- phase stops without reset (the held sequence step is retained);
- output **holds the current 4-bit DAC value**, not necessarily zero;
- the timer divider continues running, so after resuming the next timer expiry advances from the held step at the timer's preserved phase;
- `$4015` triangle status reports only length-counter nonzero, not linear-counter state.

NESdev “APU Triangle”/“APU Glossary” document the CPU-rate timer and the sequencer gating condition; the explicit free-running-divider interpretation while gated is the C2-D2 correction supported by pinned rsemu 0.2.2 and MesenCE agreement (medium-high confidence; no AccuracyCoin triangle test exists).

Triangle has no conventional volume register and no pulse-like high-write phase reset. Driver tricks using DMC level affect its perceived/mixed gain through the nonlinear TND mixer, but do not add a triangle volume register.

## 6. Noise channel

Sources: [APU Noise — Operation](https://www.nesdev.org/wiki/APU_Noise#Operation), [Mode and period](https://www.nesdev.org/wiki/APU_Noise#Noise_mode_and_period_%28400E%2C_write%29), [CPU variants](https://www.nesdev.org/wiki/CPU_variants).

### 6.1 LFSR and modes

A 15-bit LFSR shifts right on every timer clock:

```text
normal M=0 feedback = bit 0 XOR bit 1
short  M=1 feedback = bit 0 XOR bit 6
new bit 14 = feedback
```

Changing mode does not reset the LFSR. Normal sequence length is 32,767 steps. Short mode is **31 or 93 steps depending on LFSR state when entered**, not always 93. Mixer receives envelope/constant volume only when LFSR bit 0 is zero and length is nonzero.

### 6.2 Period table

Values are direct CPU cycles between LFSR clocks, with no `+1` reload adjustment:

| Index | `$0` | `$1` | `$2` | `$3` | `$4` | `$5` | `$6` | `$7` | `$8` | `$9` | `$A` | `$B` | `$C` | `$D` | `$E` | `$F` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| NTSC | 4 | 8 | 16 | 32 | 64 | 96 | 128 | 160 | 202 | 254 | 380 | 508 | 762 | 1016 | 2034 | 4068 |
| PAL | 4 | 8 | 14 | 30 | 60 | 88 | 118 | 148 | 188 | 236 | 354 | 472 | 708 | 944 | 1890 | 3778 |

```text
f_shift = f_CPU / table_period
```

**Reload value versus current countdown (corrected hardware fact):** Changing a divider's period reload value does not affect its current counter (NESdev “APU Glossary” — Divider). Writing `$400E` updates only the LFSR mode and the period reload value; the noise timer's current countdown is preserved, and the new period is used when the counter next expires and reloads. This C2-D2 behavior is documented by NESdev “APU Noise”/“APU Glossary” and agreed by pinned rsemu 0.2.2 / MesenCE; no AccuracyCoin noise test exists.

Normal/short sequence repetition is approximately shift rate divided by 32767 or 31/93. This is not a guaranteed sinusoidal fundamental. Piano-roll pitch mappings are therefore approximate product/driver mappings.

**Variant exception:** earliest letterless RP2A03 revisions lack periodic-noise mode and use 2046 rather than 4068 for rate `$F`. This is excluded from the default later-NTSC profile and must be a separate explicitly cited variant if supported.

## 7. DMC channel

Source: [APU DMC](https://www.nesdev.org/wiki/APU_DMC), including output unit, memory reader, and pitch table sections.

### 7.1 Delta output

- Unsigned 7-bit level `0…127`, continuously supplied to mixer even without automatic sample playback.
- `$4011` writes the level directly.
- Sample bits are consumed least-significant bit first.
- Delta 0 subtracts 2 only when level ≥2; delta 1 adds 2 only when level ≤125. Otherwise the level is **left unchanged**, not arithmetically saturated: level 1 with delta 0 remains 1, and level 126 with delta 1 remains 126. The level never wraps.
- After applying delta, the shift register shifts right.
- NESdev documents a same-cycle `$4011`/automatic-update collision anomaly; it is not a simple portable deterministic rule for every collision.

The memory reader and output unit are independent. If no buffered byte is available after eight bits, eight timer clocks occur with no output updates. Starting a sample therefore need not produce immediate delta changes.

### 7.2 Address, length, and wrap

```text
$4012 = A: start  = $C000 + 64 × A       ($C000…$FFC0, 64-byte aligned)
$4013 = L: length = 16 × L + 1 bytes     (1, 17, 33, …, 4081)
```

The address increments after each fetch and wraps from `$FFFF` to **`$8000`**, not `$C000`. Restart reloads address and bytes remaining. A legal individual sample length does not imply an entire 16 KiB region is available for samples in a game; driver/code/vectors/layout consume memory.

### 7.3 Rates

| Index | `$0` | `$1` | `$2` | `$3` | `$4` | `$5` | `$6` | `$7` | `$8` | `$9` | `$A` | `$B` | `$C` | `$D` | `$E` | `$F` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| NTSC | 428 | 380 | 340 | 320 | 286 | 254 | 226 | 214 | 190 | 160 | 142 | 128 | 106 | 84 | 72 | 54 |
| PAL | 398 | 354 | 316 | 298 | 276 | 236 | 210 | 198 | 176 | 148 | 132 | 118 | 98 | 78 | 66 | 50 |

`f_delta = f_CPU / period`; a nominal streamed byte takes eight output clocks. PAL entries `$4` and `$C` are documented as tuning anomalies but remain the values to emulate.

### 7.4 Loop, IRQ, and `$4015`

- Loop reloads address/length after the final fetch and inhibits setting the sample-end IRQ pending flag.
- Non-looping with IRQ enabled sets DMC IRQ when the **last byte is fetched**, not when its final bit finishes.
- DMC IRQ clears on any `$4015` write or by clearing IRQ enable in `$4010`.
- `$4015` D=0 sets bytes remaining to zero but leaves output level/sample buffer/shift register; buffered bits can finish and level persists.
- `$4015` D=1 restarts only when bytes remaining is zero; it does not restart an active sample.
- Status bit D means bytes remaining nonzero, not “shifter active.”

## 8. DMC DMA and interactions

Source: [DMA](https://www.nesdev.org/wiki/DMA), especially [DMC DMA](https://www.nesdev.org/wiki/DMA#DMC_DMA), [Behavior](https://www.nesdev.org/wiki/DMA#Behavior), and [Register conflicts](https://www.nesdev.org/wiki/DMA#Register_conflicts).

### 8.1 Normal and exceptional stalls

A normal DMC DMA has halt, dummy, optional alignment, and get cycles: **3 or 4 halted CPU cycles**, not an unconditional four. DMA halts on CPU read cycles; writes/RMW/interrupt sequences can delay it. Initial load and streaming reload have different typical timing. Power-on get/put alignment has two phases.

DMC DMA get has priority over OAM DMA get. Interaction commonly adds fewer cycles than an isolated fetch, with documented 1/2/3-cycle cases near OAM DMA timing. OAM DMA itself normally takes 513/514 cycles.

On NTSC RP2A03, repeated halted reads can corrupt side-effecting reads of `$4016/$4017`, `$2002`, `$2007`, and `$4015`. DPCM-safe controller routines and DMA synchronization are software workarounds. PAL RP2A07 fixes the extra-read problem through different DMA behavior; NESdev says the full mechanism is not understood.

Stop-timing aborted-DMA and extra-reload bugs are revision/timing-sensitive. PAL susceptibility to two documented bugs is unverified. These belong to an advanced accuracy profile/tests, not the ordinary stall rule.

### 8.2 What “DMC–triangle interaction” means

- **Mixer, documented:** DMC level changes nonlinear TND gain and therefore triangle/noise loudness.
- **Timing, documented:** DMC DMA stalls CPU and can delay a game/music driver's writes.
- **Not a hardware rule:** DMC does not arbitrarily change triangle's digital timer/counters or provide a normal volume register.
- **Driver/product analysis:** whether a particular composition causes an audible timing glitch requires the actual driver instruction stream/CPU schedule or a documented conservative estimate.

## 9. `$4015` status

Source: [APU — Status](https://www.nesdev.org/wiki/APU#Status).

Read `IF-D NT21`:

- bits 0–3: waveform channel length counter nonzero;
- bit 4: DMC bytes remaining nonzero;
- bit 5: open bus;
- bit 6: frame IRQ pending;
- bit 7: DMC IRQ pending.

A read arms the frame-IRQ clear (not the DMC IRQ) as described below; the NESdev summary's simpler wording is refined by the get/put evidence. If frame IRQ is set at the same moment as the read, it returns 1 and remains set. Any `$4015` write clears DMC IRQ but does not provide frame-IRQ-clear behavior. `$4015` is disconnected from the external cartridge bus; open-bus handling needs a defined CPU bus context for full emulation.

**Frame-IRQ read-clear get/put nuance (corrected hardware fact):** A non-debug (non-peek) `$4015` read reports the current frame-IRQ flag and arms a clear rather than clearing immediately at the read cycle. The armed clear lands on the next **get** cycle: with an even=get / odd=put APU grid, a get-cycle read arms the clear two CPU cycles later, while a put-cycle read arms it on the immediately following get cycle. A frame-counter IRQ set event on that same get cycle wins over the armed clear, leaving the flag set; therefore a read on the same cycle as a flag-set event returns 1 and leaves it pending. Two reads straddling the boundary can both observe the flag (get read followed by put read), while a put read followed by the next get read sees the armed clear applied first when no set event intervenes. Evidence: AccuracyCoin commit `725a87f0`, frame-counter tests 6–7/E–H on NTSC RP2A03G, with pinned rsemu 0.2.2 / MesenCE agreement; the NESdev “APU” summary states the simpler “read clears” rule and the same-moment exception, but not this get/put timing. CPU/APU power-on get-put alignment is physically random with two phases (NESdev DMA); ChipComposer's deterministic reset phase 0 maps even CPU cycles to get and odd cycles to put, and its `$4017` delay policy (4 cycles on get/even, 3 on put/odd) shares that grid. That phase choice is an emulation policy, not hardware phase proof. ChipComposer has no debug/peek read API, so every `read_register($4015)` is a side-effecting non-peek read; the armed clear is applied chronologically during cycle advancement even when a caller jumps over intermediate cycles.

The public APU contract therefore accepts the CPU's pre-read open-bus byte for `$4015`; bit 5 is returned from that bus value. An APU-only profile that does not supply CPU bus context must explicitly mark bit 5 as approximate rather than claiming complete status-read bus behavior.

## 10. Frame counter

Source: [APU Frame Counter](https://www.nesdev.org/wiki/APU_Frame_Counter).

Current NESdev terminology calls M=0 **freerun** (traditional 4-step) and M=1 **external synchronization** (traditional 5-step). Quarter clocks drive envelopes/linear counter; half clocks drive lengths/sweeps.

`$4017` writes reset the counter with a 3- or 4-CPU-cycle delayed effect depending on APU phase (ChipComposer's deterministic policy: 4 cycles on get/even cycles, 3 cycles on put/odd cycles). M=1 also generates immediate quarter+half clocks when the delayed write takes effect. IRQ inhibit clears a pending frame IRQ; M=1 does not generate frame IRQ, and writing M=1 without inhibit does not clear an existing flag (AccuracyCoin test 8).

**Frame-IRQ flag while inhibited (corrected hardware fact):** In four-step mode the frame-IRQ status flag (readable via `$4015` bit 6) is raised at offsets 29828 and 29829 regardless of the `$4017` inhibit bit; inhibit gates the IRQ line, not those two flag writes. At offset 29830 the flag is cleared when inhibit is set and set when inhibit is clear. PAL uses the analogous 33252/33253/33254 positions. Evidence: AccuracyCoin commit `725a87f0` frame-counter tests I–M on NTSC RP2A03G explicitly expect `$4015.6=1` at 29828/29829 and `0` at 29830 while inhibited, with no IRQ line assertion; pinned rsemu 0.2.2 and MesenCE agree. The archived NESdev frame-counter table's “set if inhibit clear” wording on the 29828/29829 rows is outdated/incomplete relative to that hardware-test evidence. Direct test-ROM evidence is NTSC; the PAL mapping follows the documented PAL offsets and pinned reference agreement. Five-step mode never sets the frame-IRQ flag. ChipComposer has no IRQ-line API; its `frame_irq` flag/status surface implements these set/clear positions, while the line-gating distinction is documented only.

**Unresolved timing/ordering policies (C2-D3, retained):** The exact split of which `$4017` effects apply immediately at the write versus at the delayed reset cycle is not settled by NESdev/AccuracyCoin; rsemu applies inhibit/mode immediately while MesenCE delays mode but clears inhibit/flag immediately. ChipComposer retains applying mode, inhibit, flag clear, sequence reset, and M=1 immediate clocks together at the delayed effective cycle. Likewise, same-cycle ordering between frame quarter/half clocks and channel timers is not explicit in NESdev: ChipComposer advances channel timers to the cycle before applying frame clocks, whereas rsemu/MesenCE apply frame clocks first. These remain declared comparison policies/uncertainties pending direct hardware timing/audio-phase evidence.

Exact event positions relative to reset, including documented signal delay:

| Event | NTSC M=0 | PAL M=0 | NTSC M=1 | PAL M=1 |
|---|---:|---:|---:|---:|
| Quarter 1 | 7457 | 8313 | 7457 | 8313 |
| Quarter 2 + half 2 | 14913 | 16627 | 14913 | 16627 |
| Quarter 3 | 22371 | 24939 | 22371 | 24939 |
| Fourth position, no Q/H in M=1 | — | — | 29829 | 33253 |
| Frame-IRQ flag position | 29828 | 33252 | never | never |
| Quarter 4 + half 4 + flag position | 29829 | 33253 | — | — |
| Quarter 5 + half 5 | — | — | 37281 | 41565 |
| Final IRQ/wrap flag position (cleared if inhibited) | 29830 | 33254 | never | never |
| Counter wraps | 29830 | 33254 | 37282 | 41566 |

## 11. Nonlinear mixer and analog output

Source: [APU Mixer](https://www.nesdev.org/wiki/APU_Mixer).

Documented normalized approximation:

```text
output = pulse_out + tnd_out

pulse_out = 95.88 / (8128 / (pulse1 + pulse2) + 100)

tnd_out = 159.79 /
          (1 / (triangle/8227 + noise/12241 + dmc/22638) + 100)
```

Inputs: pulse/triangle/noise `0…15`, DMC `0…127`. A group whose inputs are all zero outputs exactly zero, avoiding division by zero.

- Pulses are summed before their nonlinear conversion.
- Triangle/noise/DMC share the TND network.
- Raising DMC level reduces effective triangle/noise gain even while increasing DMC output.
- `$4011` can therefore affect triangle/noise loudness without sample playback.
- NESdev's lookup/linear implementations are emulator approximations; adjusted lookup constants must not be confused with the primary formulas.

NESdev describes approximately 90 Hz high-pass and 14 kHz low-pass first-order filtering for an NES RCA path, plus higher-frequency filtering; Famicom/RF paths differ. These are external analog paths, not APU registers. ChipComposer must version and label its selected digital band-limit/filter model and must not call one emulator's PCM the sole analog hardware truth.

## 12. Power/reset and unresolved behavior

Sources: [CPU power-up state — APU](https://www.nesdev.org/wiki/CPU_power_up_state#APU), [APU Noise — Operation](https://www.nesdev.org/wiki/APU_Noise#Operation).

- Power-on/reset clears `$4015` enables; power-on `$4017` is zero. Reset behavior is not identical for every internal unit.
- Many registers are zero at tested power-on, but several reset/internal states are uncertain or unchanged.
- Triangle has no software phase reset; power-on phase is not portable. ChipComposer's selected deterministic reset sets triangle sequence phase/step 0 and held DAC output 15 (`TRIANGLE_SEQUENCE[0]`), matching NESdev's documented reset-phase row but explicitly a selected deterministic model, not universal physical power-on proof (C2-D3).
- NESdev establishes the noise timer period (index 0 = 4 CPU cycles), the `P+1` divider rule, clocking every second CPU cycle, and `$400E` countdown preservation, but does not specify the noise divider counter value at power-on/reset. ChipComposer selects a deterministic reset with the divider countdown at the full period (NTSC/PAL index 0 first shift at CPU cycle 4 under its declared APU phase 0), consistent with initializing the divider counter to P. The rsemu comparison reset is patched to `timer = period_cpu_cycles/2 - 1` (1 APU tick for index 0) as a declared shared comparison input. MesenCE 2.2.1 resets its noise timer at 0 and shifts earlier with a different phase; MesenCE noise output is diagnostic only, while the rsemu corpus covers exact noise traces under the declared reset policy. Physical noise divider reset phase remains unproven.
- DMA get/put alignment has two power-on phases.
- **Documentation conflict:** `APU Noise` says LFSR is loaded with 1 at power-up and unaffected by reset; `CPU power-up state` lists power-up LFSR as 0 and reset uncertain/unchanged. Deterministic ChipComposer tests must explicitly establish the model state and label it, not claim a universal physical initial noise phase.
- Early frame-counter behavior and DMC internal states can be revision-dependent.

The product's deterministic reset is an **emulation/product policy** used for repeatable rendering. NSF/game drivers must still initialize APU state robustly on hardware.

## 13. Validation-rule mapping

The following stable rule families are mandatory; detailed severities and modes are in [Hardware Validation](10-hardware-validation-specification.md).

| Rule family | Hardware basis | Required test |
|---|---|---|
| `HW-PULSE-TIMER` | 11-bit; `<8` silent, not unwritable | Values 0, 7, 8, 2047 and NTSC/PAL frequencies |
| `HW-PULSE-DUTY` | Four exact sequences | All sequences; duty 3 complement of duty 1 |
| `HW-PULSE-SWEEP` | Channel-specific negate; both `t<8` and target overflow mute the channel and skip the half-frame period update (muting applies even when sweep update is disabled by its enable bit) | P1/P2 difference, S=0, low-timer update skip, overflow, negative clamp |
| `HW-ENVELOPE` | `V+1` quarters; start semantics; shared loop/halt | Start, decay 0, loop, constant mode |
| `HW-LENGTH` | 32-entry table; enable/halt/half-frame | Index 1/3, disabled load, re-enable |
| `HW-TRI-TIMER` | `32(t+1)`, no low-timer mute | t=0/2047 and region conversion |
| `HW-TRI-COUNTERS` | Both counters gate sequencer only; timer free-runs; holds DAC; reset model step 0/DAC 15 | Reset, linear/length zero during timer run, resume phase, held DAC |
| `HW-NOISE` | 15-bit taps; 31/93/32767; direct region tables; `$400E` preserves countdown | Known-state sequences, all table indices, mid-countdown period change |
| `HW-DMC-ENC` | LSB-first, conditional ±2 with unchanged out-of-range attempts, 7-bit | `$00`, `$FF`, levels 1 and 126, direct level |
| `HW-DMC-LAYOUT` | `C000+64A`, `16L+1`, wrap to `$8000` | Min/max/alignment/wrap |
| `HW-DMC-IRQ` | Final-byte fetch IRQ; loop/$4015 semantics | Last fetch vs last bit, loop, restart active |
| `HW-DMC-DMA` | Normal 3/4 cycles plus documented special cases | Get/put phases, write delay, OAM cases as scoped |
| `HW-STATUS` | `$4015` read/write side effects/races; get/put read-clear | Frame vs DMC IRQ clearing, get/put double-read and set-wins races |
| `HW-FRAME` | Exact NTSC/PAL event table, delayed `$4017`, inhibit transient flag | Every event, inhibited 29828–29830 / 33252–33254 flag, immediate M=1 Q/H |
| `HW-MIXER` | Nonlinear pulse/TND equations and zero groups | Zero, max, DMC gain interaction |

## 14. Explicit non-hardware concerns

The following must never be presented as APU facts:

- BPM, tracker speed, groove, pattern length, order count, instrument macro format.
- Arbitrary MIDI pitch-to-noise mappings or WAV-to-DPCM resampling quality.
- Note quantization/rounding and “safe musical range” defaults.
- Number of effect columns, polyphonic chord-assist behavior, undo semantics.
- Output sample rate, anti-alias/band-limit implementation, WAV bit depth, dither.
- A particular sound driver's RAM/ROM/cycle budget or supported effects.
- Expansion-audio combinations, NSF bank policy, or game mapper layout.
