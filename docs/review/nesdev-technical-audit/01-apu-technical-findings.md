# APU Technical Findings

## Findings summary

| ID | Severity | Finding |
|---|---|---|
| NTA-01 | Medium | Detailed DMC DMA claims cannot be independently checked from the downloaded NESdev collection because the local APU-DMA page is empty and the detailed `DMA` page is absent. This is an evidence gap, not proof that the project’s timing statements are wrong. |
| NTA-02 | Low | Pulse duty 3 wording should preserve the mathematical fact that six of eight states are high while explaining that NESdev also calls the same sequence “25% negated.” Current detailed research does this; one global sentence is less explicit. |

No material contradiction was found between the locally available detailed NESdev pages and the corresponding project hardware descriptions for pulse, triangle, noise, DMC output, frame counter, envelope, length counter, mixer, or registers. “No finding” means the documentation comparison is consistent with the available pages; it is not proof of implementation behavior.

## NTA-01 — DMC DMA timing evidence is missing locally

- **Severity:** Medium
- **Classification:** Source-coverage / verification limitation; underlying project timing claim unresolved against the required local primary material.
- **NESdev source:** `assets/nesdev/channels/APU DMC - NESdev Wiki.html`, “Memory reader” and “Conflict with controller and PPU read”; it says DMC DMA halts the CPU for “1-4 cycles” and directs readers to `DMA#DMC_DMA` for a thorough explanation. `assets/nesdev/components/APU DMA - NESdev Wiki.html` has no article text.
- **Project locations:** `docs/01-hardware-research.md` §8.1; `docs/09-audio-engine-specification.md` §4.4; `docs/10-hardware-validation-specification.md` §5.6; `docs/12-testing-strategy.md` §§2.2 and 4; `.opencode/skills/chipcomposer-nes-apu-hardware/references/hardware-source-map.md` DMC-DMA row.
- **Evidence:** The local APU-DMC body documents the reader sequence, 1–4-cycle summary, increment/wrap, final-byte IRQ, and selected read conflicts, but explicitly delegates full mechanics to the DMA article. The project describes normal 3/4 halted cycles, halt/dummy/optional-alignment/get phases, CPU-read-cycle gating, OAM-DMA interaction, and revision-sensitive cases. Those precise details are cited to the external `DMA` page, which is not present locally.
- **Technical explanation:** The broad “1-4 cycles” summary does not establish which cycle counts are ordinary versus special, how the CPU’s read/write sequence controls halt timing, or how DMC and OAM DMA interact. It does not contradict the project’s “normal 3/4 plus special cases” description; the local evidence is simply too shallow to validate that distinction.
- **Practical consequence:** Agents can use the project specification as a proposed contract, but this audit cannot certify its exact DMA cycle rules as NESdev-backed from the local source boundary. In particular, expected cycle counts, register-read corruption behavior and OAM-DMA tests should not be represented as independently source-verified by this snapshot.
- **Recommended correction:** In a later documentation/source-curation task, add the actual `DMA` article snapshot with its revision and section locators, then re-check the relevant statements in §§8.1 and 4.4 and the linked source map. Until then, label detailed DMA assertions as unverified against the available local snapshot. Do **not** change the 3/4-cycle statement merely because the overview says 1–4.
- **Mandatory before relying on Skills?** **Yes, narrowly** for detailed DMC DMA/arbitration implementation or claims. Not a blocker for other APU channel work or for callback/architecture guidance.

## NTA-02 — Duty 3 naming can obscure its 6/8-high sequence

- **Severity:** Low
- **Classification:** Terminology clarification; not a waveform-value defect in the detailed research.
- **NESdev sources:** `assets/nesdev/overview/APU - NESdev Wiki.html`, “Pulse ($4000–$4007)” labels setting 3 “75%”; `assets/nesdev/overview/APU basics - NESdev Wiki.html`, “Pulse wave channels” also says `11=75%`; `assets/nesdev/channels/APU Pulse - NESdev Wiki.html`, “Duty Cycle Sequences” gives `1 0 0 1 1 1 1 1 (25% negated)` and “Implementation details” explains the sequencer lookup order.
- **Project locations:** `AGENTS.md` §E; `docs/01-hardware-research.md` §3.2; `docs/03-functional-requirements.md` §5.2; `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md` “Common mistakes.”
- **Evidence:** Duty 1 is `0 1 1 0 0 0 0 0`; duty 3 is `1 0 0 1 1 1 1 1`, its bitwise complement. Duty 3 therefore has six of eight high states (75% high), while “inverted/negated 25%” describes its relation to the 25% sequence and its polarity. The overview and channel article apply different names to the same register-selected sequence.
- **Technical explanation:** “75%” and “inverted 25%” are not two different hardware sequences here. The ratio alone is incomplete; the exact ordering/polarity matters. It is accurate to call the channel setting “inverted 25%” to emphasize the complement, and also accurate to describe the listed binary sequence as six-of-eight high. It would be misleading to imply that the two labels identify separate pulse shapes.
- **Practical consequence:** Keep the register mapping and exact sequence table canonical. Do not create a fifth mode or replace the sequence with a separate conventional oscillator shape. UI wording should explain the complement if both labels are shown.
- **Recommended correction:** Where a short reminder says “not conventional 75%,” phrase it as “the same `10011111` sequence (six high states), commonly called inverted/negated 25%; do not model a separate ordinary 75% sequence.” `docs/01-hardware-research.md` already provides the necessary nuance at §3.2; `AGENTS.md` §E is the less explicit occurrence.
- **Mandatory before relying on Skills?** No. The hardware Skill correctly warns against treating duty 3 as a separate ordinary mode and routes agents to the exact sequence table.

## Pulse

**Result: detailed project description matches the local channel page.**

- **Duty sequences:** NESdev `APU Pulse`, “Duty Cycle Sequences,” gives `01000000`, `01100000`, `01111000`, and `10011111`. The last is duty 1’s complement. `docs/01` §3.2 records the same bits and explains the 6/8-high nuance; `docs/03` §5.2 and the hardware Skill retain the inverted-25% label. No sequence discrepancy.
- **Timer and sequencer:** “Sequencer operation” says timer period is `t+1` APU cycles, eight steps per wave, giving `16(t+1)` CPU cycles. Values `t<8` silence the channel. Project §3.1 uses the same formula and distinguishes writable-but-muted values from invalid values.
- **Sweep:** `APU Pulse`, “Sweep unit operation,” states P1’s negative addend is `-c-1` and P2’s is `-c`; the target is clamped at zero when negative and silences when above `$7FF`, even when sweep is disabled. The project’s §3.4 matches these distinctions, including disabled-sweep overflow muting and the `$08` mitigation.
- **Half-frame update/reload:** The page documents the sweep clock counter, enable/shift/update conditions and reload flag. Project §3.4 identifies these conditions and correctly associates them with half-frame clocks.
- **Length/envelope/output:** Pulse `$4003/$4007` writes restart envelope and phase; the length-counter page limits loading to enabled channels. The pulse page gates mixer output on sequencer bit, length, low timer and sweep overflow. Project §§3.3–4.2 agree.
- **Pulse 1/Pulse 2:** They are independent channels, and only the negated sweep arithmetic differs in the documented base behavior. The Skill explicitly preserves this.

## Triangle

**Result: project description matches the detailed channel page and avoids a conventional volume model.**

- **Waveform:** `APU Triangle`, “Sequencer operation,” gives the 32 values descending 15→0 then ascending 0→15. Project §5.1 records the same sequence.
- **Timer:** The channel page says the timer is clocked at CPU rate and gives `fCPU / (32 × (t+1))`; it permits ultrasonic periods and has no pulse-style low-timer mute. Project §5.1 agrees.
- **Counters and control:** “Linear counter control” specifies quarter-frame order: load on reload flag, otherwise decrement, then clear the flag only if control is clear. The control flag also halts the length counter. A `$400B` write sets the reload flag. Project §5.2 matches.
- **Sequencing/output:** The sequencer advances only if both counters are nonzero. The channel page says stopping it holds its last output rather than outputting zero; no software phase reset exists. Project §5.2 and the Skill’s reminder match.
- **Volume:** NESdev’s overview and triangle page say the triangle has no volume control. The TND mixer means DMC level can affect perceived triangle gain, but that is not a triangle volume register. Project §5.2 and `docs/03` §5.3 preserve the distinction.

## Noise

**Result: project description matches the local channel article, including region and variant qualifications.**

- **LFSR:** `APU Noise`, “Operation,” specifies a 15-bit shift register shifted right; feedback uses bit 0 XOR bit 1 in normal mode or bit 0 XOR bit 6 in periodic mode, inserted at bit 14. The documented statement that the short sequence depends on where the shift register was when mode was set implies that the current state carries into that mode; project §6.1 describes this as no reset. The particular short sequence is 31 or 93 steps; normal is 32,767.
- **Output:** The mixer receives envelope/constant volume only when LFSR bit 0 is clear and length is nonzero. Project §6.1 matches.
- **Periods:** `APU Noise`, “Noise mode and period,” contains the full NTSC/PAL period table in CPU cycles. Project §6.2 reproduces all 16 values and identifies noise pitch as discrete/approximate.
- **Variants and initialization:** NESdev identifies the earliest RP2A03 `$F` period as 2046 and says periodic mode did not exist on those revisions. It also says the LFSR loads with 1 on power-up and is unaffected by reset. Project §6 preserves the early variant and explicitly notes that its power-up statement conflicts with a separately cited CPU power-up page, which is not in this local collection. This is appropriate uncertainty handling, not a contradiction established by the available sources.

## DMC

**Result: DMC output/reader documentation matches the detailed local DMC page; DMA precision is separately unresolved by NTA-01.**

- **Output level and deltas:** `APU DMC`, “Output unit,” says bit 0 decrements by 2 only if the current level is greater than 1; bit 1 increments by 2 only if the current level is below 126. Otherwise it does not change. Thus level 1 with a decrement stays 1; level 126 with an increment stays 126. The project’s conditional rule in `docs/01` §7.1, `docs/09` §4.4, and `docs/10` §5.5 is exact. This is **not** arithmetic saturation to 0 or 127.
- **Overview wording:** The overview’s “clamp rather than overflow” is a broad description of range protection. Read alone, it could be interpreted as saturating arithmetic; the DMC page provides the precise no-update conditions. ChipComposer uses the precise form and the Hardware Skill warns against saturation, so there is no project error.
- **Output and memory reader:** NESdev describes a parallel memory reader and output unit, LSB-first consumption, a sample buffer and shift register. If the buffer is empty after eight bit slots, the output level is not updated during the next eight timer clocks. Project §§7.1–7.2 match.
- **Address/length/wrap:** `$4012` loads `$C000 + 64*A`; `$4013` loads `16*L+1`; address increments and wraps from `$FFFF` to `$8000`. Project §7.2 matches.
- **Control/status/IRQ:** DMC status bit D is bytes remaining, not shifter activity. Clearing D sets bytes remaining to zero but does not erase current output level; setting D restarts only when the counter is zero. Non-looping IRQ is set when the last byte is fetched; loop inhibits that sample-end IRQ. `$4015` clears DMC IRQ; clearing IRQ enable in `$4010` also clears it. Project §§7.3–7.4 and §9 agree.
- **Collision uncertainty:** The DMC page notes occasional same-cycle `$4011` collision behavior. Project §7.1 records it as anomalous/not a universal deterministic rule, appropriately preserving uncertainty.
- **DMA and bus effects:** The DMC page’s “Memory reader” and “Conflict with controller and PPU read” are summary evidence only. NTA-01 limits conclusions about precise stall arbitration and register-conflict coverage.

## Frame counter, timing and regional differences

**Result: project’s regional model and event semantics match the local frame-counter tables.**

- `APU Frame Counter` says one APU cycle is two CPU cycles, with a further one-CPU-cycle delay for quarter/half-frame signals; it labels events PUT/GET and distinguishes four-step freerun from five-step external synchronization.
- It specifies `$4017` effect after three CPU cycles when the write occurs during an APU cycle, or four when between APU cycles. Setting mode 1 produces quarter- and half-frame clocks when the delayed write takes effect.
- Four-step NTSC/PAL event positions and five-step NTSC/PAL positions differ. Mode 1 does not set frame IRQ. Freerun is not locked to PPU VSync. `docs/01` §10 and `docs/09` §§4.5/5.1 preserve the cycle distinction and region-specific profiles.
- The project’s CPU-cycle event table is consistent with the source’s APU-cycle table plus the documented signal delay. Tests should preserve APU-cycle versus CPU-cycle units and event phase; a single universal sequence would be incorrect.

## Envelope and length counter

**Result: project behavior matches the separate component pages.**

- `APU Envelope`, “Side effects,” says a start flag causes decay level 15 and divider reload on the next quarter clock, without also taking the ordinary decay action. Divider reload value V produces a V+1-quarter period. Constant-volume mode selects V while the internal envelope continues to run. Project §4.1 agrees.
- The envelope/length halt bit is shared for pulse/noise; triangle shares its control bit between linear-counter reload preservation and length halt. Project §§4.1, 4.2 and 5.2 distinguish those roles.
- `APU Length Counter`, “Clocking” and “Length table,” documents enable clearing to zero, no immediate restoration on re-enable, half-frame decrement unless halted, the 32-entry lookup table, and the public table abstraction’s relationship to actual zero-clock behavior. Project §4.2 records these details and does not apply an extra off-by-one.
- The DMC does not use this waveform-channel length counter; it has bytes remaining. Project §4.2 states this.

## Mixer and output filtering

**Result: nonlinear mixer equations and approximation boundary are accurately described.**

- `APU Mixer`, “Emulation,” gives `output = pulse_out + tnd_out`, with pulse constants `95.88`/`8128`/`100` and TND constants `159.79`, `8227`, `12241`, `22638`, and says pulse/triangle/noise inputs are 0–15 and DMC is 0–127. All-zero groups return zero rather than divide by zero. Project §11 and `docs/09` §6.1 match.
- The same page identifies faster lookup-table and linear methods as approximations and describes an approximate TND table. Project §11 correctly separates the documented formulas from implementation approximations.
- The page describes a 90 Hz first-order high-pass, 14 kHz first-order low-pass, a second-order low-pass above the audible range, and a different Famicom/RF path (37 Hz high-pass plus unknown varying RF response). Project §11 labels external filters as rendering choices rather than APU registers and does not claim one emulator PCM is analog truth.

## Registers and DMA abstraction

**Result: register responsibilities and intentional abstraction agree with the available APU overview; DMA detail remains under NTA-01.**

- The local APU page’s “Registers” table assigns channel blocks `$4000–$4013`, `$4015` channel enable/status and `$4017` frame counter. Detailed sections describe pulse, triangle, noise, DMC, status and frame counter effects. Project `docs/01` §§2/9/10 and `docs/09` §4.5 match the key behaviors.
- `$4015` read clears frame IRQ but not DMC IRQ; a same-moment frame IRQ read returns asserted and remains set; bit 5 is open bus. The project exposes a caller-provided CPU open-bus value rather than pretending an APU-only model knows full CPU bus state (`docs/01` §9; `docs/16` §4).
- `$4017` is a write-side APU frame-control register. The `APU basics` initialization example writes it; controller input on `$4017` is a CPU-bus/controller behavior, not a frame-counter status read. The project states this distinction in `docs/01` §2.
- The architecture proposes register/cycle emulation for the digital APU, while game-driver CPU scheduling and side-effecting read timing are included only when their CPU/OAM schedules are modeled. `docs/09` §§1/4.4 and `docs/10` §§2/5.6 make that boundary explicit. That is a deliberate software abstraction, not a requirement to build a full NES CPU emulator for ordinary composition preview.
- DMC DMA precise arbitration is not independently source-verified from this collection; see NTA-01.
