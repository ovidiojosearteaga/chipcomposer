# DMC Memory Reader and DMA Timing

## 1. Keep the two DMC paths separate

NESdev describes the automatic DMC playback unit as two parallel units:

1. **Memory reader:** tracks a CPU-space sample address, bytes remaining, and an 8-bit sample buffer. It requests a byte when the buffer is empty and bytes remain.
2. **Output unit:** clocks its own rate timer, loads bytes from the sample buffer into an 8-bit shift register, and updates the 7-bit output level bit by bit.

The memory reader’s DMA transfer supplies a byte. The output-unit timer consumes bits and changes the DAC level. A DMA halt/dummy/alignment cycle is not itself a DMC output bit or an audio-level step.

**Evidence:** NESdev, *APU DMC*, “Sample playback unit operation,” “Output unit,” and “Memory reader,” local `assets/nesdev/channels/APU DMC - NESdev Wiki.html`, lines 462–500, revision 24507. The detailed bus mechanics are in NESdev, *DMA*, “DMC DMA,” local `assets/nesdev/dma/DMA - NESdev Wiki.html`, lines 157–221, revision 23450.

## 2. Buffer emptying and reader requests

### Output-unit side

- The output unit is clocked independently of whether a sample is currently being fetched.
- The shift register is consumed least-significant bit first. At each DMC timer clock, bit 0 requests a conditional output-level change: a zero decrements by 2 only when the current level is greater than 1; a one increments by 2 only when the level is below 126. A disallowed step leaves the level unchanged.
- After eight shift bits have been spent, the output unit checks the sample buffer:
  - If it contains a byte, the output unit copies that byte to the shift register and marks the sample buffer empty.
  - If it is empty, the output unit makes no output-level change for the next eight timer clocks; the empty-buffer check repeats.
- Therefore, there are two distinct buffer transitions in the pipeline: the reader/DMA fills an empty buffer, and later the output unit consumes that buffered byte into the shift register, making the buffer empty again. It is the latter transition that creates the normal refill request while bytes remain.

**Evidence:** *APU DMC*, “Output unit,” lines 466–478 and “Memory reader,” lines 479–494. This is output-unit timing, not a CPU bus-cycle description.

### Reader/request side

A fetch is pending when all of the following hold:

1. DMC playback is enabled;
2. the sample buffer is empty; and
3. the reader’s bytes-remaining counter is nonzero.

NESdev enumerates the ordinary request occasions as: playback started while the buffer is empty; playback restarted by looping; or the output unit emptied the buffer to load the next shift-register byte while sample bytes remain. Enabling playback with an empty buffer starts the first **load DMA**. Later sample-buffer consumption requests **reload DMA**.

If playback is disabled by clearing `$4015` D4, the reader’s bytes-remaining counter is set to zero, preventing another sample byte from being fetched. This does not reset the DMC output level. The output unit is distinct and can finish bits already in its shift register; the APU overview explicitly says remaining shift-register bits finish before another fetch is needed.

If DMC is enabled when the buffer is empty and the reader count is zero, the `$4015` write restarts the reader by reloading its address and byte count from `$4012/$4013`; the resulting empty-buffer request is a load. If a reader is already active (nonzero count), setting D4 does not restart its address/count. A nonempty sample buffer is not equivalent to an empty one and does not trigger an immediate fetch.

**Evidence:** *APU DMC*, “Sample playback control, status” and “Memory reader,” lines 442–500; *APU*, “Master Control / Status ($4015),” local `assets/nesdev/overview/APU - NESdev Wiki.html`, lines 321–349.

## 3. Address, count, looping, and IRQ

| Item | Documented behavior |
|---|---|
| Start address | `$4012` reload value is `$C000 + 64 × A`, where `A` is the register byte. |
| Length | `$4013` reload value is `16 × L + 1` bytes; legal programmed lengths run from 1 to 4081 bytes. |
| Per-fetch updates | After a byte is fetched, the address increments; after `$FFFF` it wraps to `$8000`. The bytes-remaining counter decrements. |
| Looping | When the fetched byte takes the count to zero and loop is set, the address and count reload from `$4012/$4013`. Looping inhibits sample-end IRQ. The final byte still occupies the sample buffer until the output unit consumes it; the next fetch follows the normal empty-buffer condition. |
| Non-looping IRQ | If IRQ enable is set, the DMC IRQ pending flag is asserted when the final byte is **fetched**, not when its eighth bit has played. The CPU IRQ line remains asserted until cleared. |
| IRQ clearing | Any `$4015` write clears the DMC IRQ pending flag; clearing DMC IRQ enable in `$4010` also clears it. Reading `$4015` does not clear DMC IRQ (it clears frame IRQ, subject to the documented same-cycle race). |
| Status D | `$4015` D status indicates bytes remaining is nonzero. It does not mean that the output shifter is still producing bits. |

**Evidence:** *APU DMC*, “Sample address,” “Sample length,” “Sample playback control, status,” and “Memory reader,” lines 424–500; *APU*, “Master Control / Status ($4015),” lines 321–349. These are APU memory-reader and register semantics; they do not specify CPU instruction execution.

## 4. Load DMA versus reload DMA

Both transfer one byte into the DMC sample buffer, but their scheduling targets differ.

| Transfer | Trigger | Intended halt attempt | Ordinary phase consequence |
|---|---|---|---|
| **Load DMA** | `$4015` D4 is set when the sample buffer is empty; the reader has been started/restarted. | A get cycle in the **second following APU cycle** after the `$4015` write: the third or fourth CPU cycle after the write, depending on phase. | If the halt succeeds on the intended get, the sequence is halt → dummy → DMA get: 3 halted cycles. |
| **Reload DMA** | Output unit consumes the buffered byte, making the sample buffer empty while bytes remain. | A put cycle. | The sequence is halt → dummy → alignment → DMA get: 4 halted cycles. |

The trigger (load versus reload) is not interchangeable with the actual cycle on which the CPU is halted. A scheduled halt attempt fails on CPU write cycles; the DMA retries on subsequent cycles until it reaches a CPU read cycle. That delay can change the get/put phase at which the halt succeeds.

**Evidence:** *DMA*, “DMC DMA,” lines 159–162 and timing examples lines 168–220.

## 5. Cycle vocabulary and ordinary isolated-transfer timing

### Cadence

- CPU cycles alternate between **get** and **put**: get is aligned to the first half of the APU clock, put to its second half.
- Calling these “even” and “odd” CPU cycles is inaccurate as a universal rule. At power-on, CPU/APU relative phase can be either of two alignments, so which CPU parity is get varies.
- DMA may read on get cycles and write on put cycles. If an operation is not permitted on the current cycle, it waits.

### Halt, dummy, alignment, and actual get

1. **Halt cycle:** the DMA asserts the CPU’s RDY input. A halt succeeds only on a CPU read cycle. This cycle is part of the halt; it performs no useful CPU instruction work.
2. **Dummy cycle:** every DMC DMA has a DMC-only no-operation cycle after halt.
3. **Optional alignment cycle:** if the next cycle is not a get, another no-operation cycle is used to align the transfer.
4. **DMA get/read:** the DMC reads the target byte on a get cycle and fills the sample buffer.
5. The CPU resumes its interrupted read after the DMA finishes.

The halt cycle, dummy cycle, and optional alignment cycle are different named roles even though each can be a no-operation cycle from the DMA’s point of view.

### Ordinary cycle counts

Counts below are **cycles the CPU is halted**, from successful halt through the DMC get. CPU write cycles before a successful halt are elapsed request/retry time, not halted cycles.

| Case | Halt/dummy/alignment/get | Halted cycles |
|---|---|---:|
| Load, intended get halt succeeds | get / put / — / get | 3 |
| Reload, intended put halt succeeds | put / get / put / get | 4 |
| Load after one failed halt attempt on a write | put / get / put / get | 4 |
| Reload after one failed halt attempt on a write | get / put / — / get | 3 |
| Reload after two failed write-cycle attempts | put / get / put / get | 4 |
| Reload after three failed write-cycle attempts | get / put / — / get | 3 |

Thus, normal load is 3 cycles and normal reload is 4 cycles **when the intended halt phase is reached**; an odd number of failed halt attempts reverses the phase and the alignment requirement. It is incorrect to describe every ordinary DMC DMA as four cycles. The APU-DMC overview’s broader “1–4 cycles” statement is not a complete timing model: the detailed DMA article establishes the ordinary 3/4-cycle cases and separately documents a one-cycle aborted DMA. That one-cycle case is consistent with the overview’s range, but the inspected sources do not map every duration in the range to a condition.

**Evidence:** *DMA*, “Cadence” and “Behavior,” lines 86–95, and “DMC DMA” examples, lines 168–220. The APU-DMC overview says “1–4 cycles” at lines 487–500.

### CPU writes and retries

On a CPU write cycle, the CPU ignores the halt request and the DMA retries on the next CPU cycle. The DMA page notes delays up to three cycles in the discussed cases, including consecutive writes in read-modify-write instructions and interrupt sequences. Do not count those write cycles as CPU-halted cycles. Once the halt succeeds, the ordinary 3/4-cycle phase rules still apply, with the successful halt’s phase affected by the delay.

This distinction requires knowing whether each CPU cycle is a read or a write. An APU register-write trace alone does not provide the full instruction bus schedule.

**Evidence:** *DMA*, “Behavior,” lines 91–95; “DMC DMA” delayed examples, lines 178–220.

## 6. What remains separate from audio output

The actual CPU-visible cost is the halt plus any DMC no-operation/get cycles; its consequences for later software writes depend on the CPU instruction schedule. The DMC output unit continues to be its own timer/shift/DAC process. A byte fetch and a CPU stall therefore must not be collapsed into “one audio clock” or an output-level transition.

ChipComposer’s proposed APU contract sketches a memory reader and DMA observer/timing hook, while `docs/09-audio-engine-specification.md` §5.2 mentions optional CPU-read and OAM-DMA operations. The proposed inputs do not define a complete CPU read/write bus schedule, so the observer is not itself a CPU bus simulator and cannot establish all DMA arbitration or CPU-visible interactions. These remain proposed architecture concepts, not evidence that a full CPU emulator is required or that complete schedule validation is already supported.
