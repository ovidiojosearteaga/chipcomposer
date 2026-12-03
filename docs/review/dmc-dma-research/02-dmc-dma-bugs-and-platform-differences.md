# DMC DMA Bugs, OAM DMA, and Platform Differences

## 1. Stop-timing bugs

The local NESdev DMA page describes two exceptional behaviors associated with stopping playback near the output-unit boundary that empties the sample buffer and would schedule a reload DMA. The descriptions are timing-specific; they must not be generalized into a rule that stopping any sample always creates an extra DMA.

### Explicit stop

An explicit stop is a write clearing `$4015` D4, which sets the bytes-remaining counter to zero. If the stop occurs in the documented APU-cycle window before a reload halt attempt, the DMA request can still start and then abort after one cycle. If the would-be halt is delayed by a CPU write cycle, NESdev says the aborted DMA does not occur. The page says the aborted-DMA scheduling applies whether the stop was explicit or implicit.

### Implicit stop

The documented implicit case is narrow: a **non-looping one-byte sample** is started while the sample buffer is empty shortly before a reload DMA would be scheduled. Its initial load/fetch exhausts the reader count at a timing point that can coincide with the pending reload path. The source explicitly says longer samples do not use this implicit-stop route; their final byte is fetched by the reload DMA normally.

### Aborted DMA timing

When playback stops during the APU cycle before a reload DMA would schedule—described as the second or third CPU cycle before the halt attempt—the DMA begins but is aborted after one cycle. A delayed halt due to a CPU write suppresses that aborted transfer. In the implicit one-byte case, the sample-start write is normally four APU cycles (eight or nine CPU cycles) before the reload halt attempt.

An aborted one-cycle DMA can change the CPU’s get/put phase alignment because it has an odd cycle count. NESdev specifically notes that synchronized code may need to prevent this case to avoid inverting cycle parity; the page provides carefully placed-write workarounds. The examples are not a general timing formula for all stop sequences.

### Unexpected extra reload

For an implicit stop on the same APU cycle that a reload DMA would schedule (the source calls this the first CPU cycle before the halt attempt), **RP2A03H and late RP2A03G** CPUs can perform an unexpected reload DMA from the same address. That extra byte fills the sample buffer and is played after the first byte as a normal fetch. The source says the bug appeared on RP2A03G sometime in 1990; earlier chips are unaffected.

### Revision and evidence limits

- The local DMA page explicitly revision-qualifies the **unexpected reload** behavior. It does not give a complete per-mask/revision applicability table for the **aborted DMA** description; do not infer one.
- Whether RP2A07/2A07 is affected by either stop-timing bug is explicitly **unknown** in the local DMA article.
- Some clone hardware is documented as affected but can have different DMC end timing. The page’s UA6527P example has both bugs and sample end one APU cycle later than official CPUs, shifting the implicit-stop trigger point.
- The article cites manual test posts, but those posts were not locally inspected or independently reproduced for this report.

**Evidence:** NESdev, *DMA*, “Bugs,” local `assets/nesdev/dma/DMA - NESdev Wiki.html`, lines 223–227, examples lines 233–275, revision 23450. The article’s references to the manual test posts are at lines 428–431.

## 2. Interaction with OAM DMA

OAM DMA copies a 256-byte CPU-memory page to PPU OAM and normally consumes 513 or 514 CPU cycles in isolation. DMC and OAM use separate DMA units. Their ordinary interaction is at a memory-access collision:

- DMC DMA has priority over an OAM DMA get.
- OAM DMA pauses on a collision and retries on a later cycle.
- Their no-operation phases can overlap with one another and with an access cycle. Thus, adding the isolated DMC duration to 513/514 is not a valid general calculation.
- The DMC delay may force OAM DMA to add an alignment cycle before resuming on a get.

| Documented position of DMC get relative to OAM DMA | Additional cost described by NESdev |
|---|---:|
| Common collision in the body of OAM DMA | 2 cycles: DMC get plus OAM re-alignment |
| DMC schedules on the second-to-last OAM put | 1 cycle; its get occurs immediately after OAM completes |
| DMC schedules on the last OAM put | 3 cycles beyond OAM completion |

The examples show the overlap; these 1/2/3-cycle results are not the isolated DMC DMA duration. NESdev also cautions that OAM DMA synchronization is not guaranteed to avoid every DMC conflict because a DMC DMA landing at the end can have odd cycle cost.

**Evidence:** *DMA*, “OAM DMA,” lines 120–125; “DMC DMA during OAM DMA,” lines 308–365. The independent OAM baseline is also summarized in *Cycle reference chart*, local `assets/nesdev/cpu/Cycle reference chart - NESdev Wiki.html`, “CPU cycle counts,” lines 418–421.

## 3. CPU read-cycle and register conflicts

### RP2A03 / NTSC

The DMA article documents that the 6502 core is halted using RDY. While RDY prevents progress, the core repeats the read cycle on which it was halted. On 2A03, these repeated reads are externally visible on DMA no-operation cycles. A read of a side-effecting register can therefore occur more than once.

Documented examples include:

- `$2002` PPUSTATUS, whose read can affect vblank/NMI observation;
- `$2007` PPUDATA, whose repeated reads can advance VRAM access and skip data;
- `$4015` APU status, where repeated status reads interact with its read side effects/open-bus bit;
- `$4016/$4017` controller reads, which may clock serial input more than once.

The controller case has additional hardware detail: controller output-enable lines can stay asserted across contiguous reads, and address decoding can combine 6502-core and 2A03 bus address bits. The resulting read counts and bus conflicts depend on the cycle/address case and console wiring. The article’s examples include different numbers of repeated controller accesses; they are examples, not one universal extra-read count.

The **Errata** page summarizes the effect on NTSC PPUDATA as skipped bytes and on controllers as skipped input bits. These are CPU/console bus effects, not changes to DMC output-bit decoding.

### RP2A07 / PAL

The APU-DMC page says the extra-read problem is fixed on 2A07 by forcing DMA to halt on the first cycle of an instruction, normally an opcode fetch rather than a side-effecting data-register read. The detailed DMA page is more cautious about the mechanism: it says a different address may be on the bus during 2A07 no-operation cycles, marks that as suspected, and states the mechanism is not understood. It also documents experimental observations about the halt cycle and joypad decoding.

The DMA page’s specific PAL observations are that the CPU still performs a read on the halting cycle; an OAM DMA from page `$40` uses the opcode following the `$4014` write as its open-bus value; and a DMC/OAM DMA does not trigger 2A07 registers unless the 6502 core is itself reading `$4000–$401F`. Unlike the NTSC case, a DMA address matching the other joypad register in its low five bits does not clock that other joypad. These are documented observations, not a complete explanation of the PAL bus circuitry.

For `$4015`, the APU overview documents that a read clears frame IRQ but not DMC IRQ and that bit 5 is open bus. Thus, register-read conflicts can affect CPU-visible status/open-bus behavior as well as controller/PPU devices; they are not DMC DAC events.

These descriptions support a documented NTSC/PAL behavioral difference, but not a fully understood transistor/bus implementation for 2A07. Do not promote the APU-DMC summary phrase into a complete PAL bus model.

**Evidence:** *DMA*, “Behavior,” lines 91–95 and “Register conflicts,” lines 368–374; *APU DMC*, “Conflict with controller and PPU read,” lines 501–504; *APU*, “Master Control / Status ($4015),” local `assets/nesdev/overview/APU - NESdev Wiki.html`, lines 321–349; *Errata*, “Video” and “Input,” local `assets/nesdev/references/Errata - NESdev Wiki.html`, lines 184–192 and 368–374.

## 4. RP2A03, RP2A07, and variants

| Target / variant | What the local sources document | Qualification |
|---|---|---|
| **RP2A03, NTSC** | DMC transfers can repeat CPU reads during no-operation DMA cycles, causing side-effecting-read conflicts. | Applies to the documented 2A03 behavior; exact system/controller wiring affects particular symptoms. |
| **RP2A03H** | Listed as susceptible to the unexpected extra reload in the documented implicit one-byte stop case. | No full revision history/table is provided. |
| **RP2A03G** | Late revisions are listed as susceptible to the unexpected extra reload; the change appeared sometime in 1990. Earlier G chips are explicitly unaffected by that bug. | “Late” is not mapped to an exact chip mask/date. |
| **RP2A07, PAL** | DMC/controller/PPU extra-read issue is described as fixed; its DMA bus mechanism is not fully understood. | Susceptibility to the stop-timing bugs is explicitly unknown. |
| **UA6527P example clone** | DMA page says this clone exhibits both described stop bugs and ends a sample one APU cycle later, shifting implicit trigger timing. | Not a Ricoh CPU and not evidence that all clones behave alike. |
| **Other 2A03/2A07 revisions** | The local 2A03 overview notes multiple revisions, but the separate CPU-variants page is absent. | A complete revision matrix cannot be produced from this snapshot set. |

There is a separate **regional audio-rate** distinction: the DMC period table differs between NTSC and PAL; NESdev notes PAL `$4010` indices `$4` and `$C` appear mistuned relative to the intended A-440 scheme. Those table values remain hardware behavior and are not DMA-bug evidence.

**Evidence:** *2A03*, introductory paragraph, local `assets/nesdev/cpu/2A03 - NESdev Wiki.html`, lines 50–54, revision 24459; *APU DMC*, “Pitch table,” lines 105–411 and conflict section lines 501–504; *DMA*, “Bugs,” lines 224–227. *CPU power up state* is based on tests using a 1988 RP2A03G on NES-CPU-07 (lines 55–56) and marks DMC internal LFSR state revision-dependent (lines 166–188); it does not resolve DMA revision coverage.

## 5. Verified versus uncertain

**Directly documented in the local article text:** ordinary load/reload schedule distinctions; get/put phases; halt only on CPU reads; dummy and optional alignment cycles; normal 3/4 halted-cycle cases; OAM priority and examples; 2A03 repeated-read effects; 2A07 conflict fix with stated mechanism uncertainty; stop-timing bug scenarios and stated CPU qualifications.

**Still uncertain or underspecified:** exact aborted-DMA revision applicability; exact RP2A03G mask/date boundary; RP2A07 stop-bug susceptibility; precise 2A07 no-operation bus behavior; behavior of unlisted clones; and whether every detailed case has independent reproduction in the local evidence set.

## 6. Architectural relevance boundary

These bus-level cases can matter to code executing on a console because stalls change when later CPU operations occur and repeated reads can alter software-visible I/O. They do not mean the DMC output unit needs CPU instruction execution to produce audio from a fixed APU register/write trace. APU-only rendering, driver CPU scheduling, and whole-console emulation are separate evidence and implementation scopes.
