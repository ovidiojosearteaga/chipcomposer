# Cross-Document Consistency

## Executive result

The project’s detailed APU research and proposed engine requirements are substantially consistent with the available NESdev article snapshots. No supported evidence shows that the project models Triangle as a volume-controlled channel, treats DMC boundary updates as saturating arithmetic, merges Pulse 1/2 sweep arithmetic, assumes a universal NTSC/PAL timing table, or treats nonlinear mixing as a linear hardware law.

One material evidence limitation prevents a full audit of detailed DMC DMA statements: the expected local `APU DMA` HTML is an empty placeholder, and the separate NESdev `DMA` article cited by the project is not present. One pre-existing FamiStudio approval wording issue remains in the Rust Architecture Skill, outside NESdev’s technical scope.

## NESdev-to-project comparison

| Topic | Local NESdev evidence | Project documentation | Assessment |
|---|---|---|---|
| Pulse duty 3 | APU overview/basic primer label register setting 3 “75%”; detailed Pulse page gives `1 0 0 1 1 1 1 1` as “25% negated.” | `docs/01` §3.2 records the exact sequence, says it is the complement of duty 1 and notes six high states. `AGENTS.md` §E and the Hardware Skill say not to call it an ordinary independent 75% mode. | **Same sequence, alternate naming emphasis; not a behavior contradiction.** Project’s detailed section is precise. Clarify the shorter wording to avoid suggesting it has fewer than 6/8 high states. |
| Pulse timer/sweep | Detailed Pulse page supports `16(t+1)` CPU cycles, `t<8` silence, P1 `-c-1`, P2 `-c`, and target-overflow muting even when sweep is disabled. | `docs/01` §§3.1–3.4; `docs/09` §4.1; Hardware Skill common mistakes. | **Consistent.** |
| Triangle | Detailed page gives 32-step sequence, CPU-rate timer, two-counter gate, halt/held output and no volume control. | `docs/01` §5; `docs/03` §§5.3/6; `docs/09` §4.2; `docs/10` §5.3. | **Consistent.** DMC/TND interaction is kept separate from a triangle register. |
| Noise | Detailed page gives LFSR taps and state-dependent 31/93 sequence, NTSC/PAL table and early RP2A03 exception. | `docs/01` §6; `docs/09` §4.3; Hardware Skill. | **Consistent.** Reset-state disagreement with `CPU_power_up_state` is explicitly declared unresolved; that separate page is not local. |
| DMC delta output | Overview says “clamp rather than overflow”; DMC-specific page states decrement only above 1 and increment only below 126, otherwise no change. | `docs/01` §7.1; `docs/09` §4.4; `docs/10` §5.5; Hardware Skill says do not saturate. | **Detailed project rule is correct.** Overview wording is broad and must not be interpreted as arithmetic saturation. |
| DMC reader/IRQ/layout | DMC page supports separate reader/output units, buffer, LSB-first, `$C000+64A`, `16L+1`, wrap to `$8000`, bytes-remaining status and final-fetch IRQ. | `docs/01` §§7.1–7.4/9; `docs/09` §4.4; `docs/10` §5.5. | **Consistent.** |
| DMC DMA/arbitration | DMC article gives only a “1-4 cycles” summary and directs readers to detailed `DMA`; local `APU DMA` is blank; actual `DMA` article absent. | `docs/01` §8.1; `docs/09` §4.4; `docs/10` §5.6; `docs/12` §§2.2/4. | **Unresolved source coverage, not demonstrated contradiction.** The project’s normal 3/4-cycle distinction and OAM/side-effect detail need the missing source before being called locally verified. |
| Frame counter | Local frame-counter tables distinguish APU cycles, CPU signal delay, GET/PUT, four/five-step modes and NTSC/PAL positions. | `docs/01` §§1.1/10; `docs/09` §4.5; `docs/12` §2.3. | **Consistent**, provided CPU cycles are not confused with APU cycles and regional profile is explicit. |
| Envelope/length | Separate component pages support V+1 envelope timing, background decay in constant mode, start-flag behavior, table values, enable/disable, halt and the public table abstraction. | `docs/01` §4; `docs/09` §§4.1/4.5; `docs/12` §§2.2–2.3. | **Consistent.** |
| Mixer | Mixer page provides nonlinear pulse/TND formulas, range, zero-group caveat, approximate lookup tables and distinct external filters. | `docs/01` §11; `docs/09` §6; `docs/12` §2.3. | **Consistent.** The engine spec explicitly versions fixed-point/lookup and filtering approximations. |
| Registers/status | APU overview includes register/channel assignment, `$4015` read/write behavior, `$4017` frame control and open-bus note. | `docs/01` §§2/9/10; `docs/09` §4.5; `docs/16` §4. | **Consistent.** Project intentionally represents CPU open-bus input where needed instead of claiming complete CPU bus emulation in the APU. |

## Skills and specification alignment

- **Hardware Skill:** Its high-risk reminders follow `docs/01` and the local detailed channel pages. The DMA source-map row points to the right external topic but cannot be followed from the local collection as currently downloaded.
- **Real-Time Skill:** Its callback rules agree with `AGENTS.md` §F, `docs/04`, `docs/06`, `docs/09` and `docs/16`. It makes no conflicting APU claim.
- **Rust Architecture Skill:** Its proposed boundaries and status warnings are consistent with `AGENTS.md`, `docs/06` and `docs/17`. Its FamiStudio “technical and/or human” wording is less precise than the conjunctive gates in `AGENTS.md` §K, `docs/11` §5.1, `docs/13` §2 and ADR-011.
- **Music Domain Skill:** Its separation of musical intent from APU/effect execution matches `docs/03`, `docs/07`, `docs/10` and `docs/16`. No technical conflict.
- **Audio Verification Skill:** Its layered evidence method matches `docs/12`. The independent-reference wording is potentially ambiguous in isolation but is bounded by the hardware-oracle handoff and discrepancy procedure; prior F-02 is not reproduced as a blocker.
- **`AGENTS.md`:** It accurately presents ChipComposer as Rust composition software with a software APU model. The only noted wording refinement is the brief duty-3 phrase under §E. It already cautions not to infer game timing or analog identity from APU-only software evidence.
- **Proposed status:** `docs/09`, `docs/10`, `docs/16`, and the architecture/technology documents are marked proposed or provisional. The audit evaluates their written technical consistency and does not treat them as owner-approved architecture or implemented behavior. `AGENTS.md` §§B/C and `docs/17`’s preamble require this distinction.

## Composer Mode and Strict Target terminology

The current intended concepts are **Composer Mode** and **Strict Target Mode** (also “Strict Target” in prose). They are not described as two names for two separate strictness features.

- `docs/10` §1 defines Composer Mode as allowing structurally valid but target-incompatible values with diagnostics, and Strict Target Mode as validating against selected hardware **and** driver.
- `docs/07` §10 uses `CompositionMode { Composer, StrictTarget }`; §11 describes the transaction/export behavior.
- `docs/03` §§7 and 9, `docs/16` §3, and `docs/README.md` §4 use the same split.
- `docs/08` §1 explicitly says `strict_hardware` was a never-implemented historical draft value; the current value is `strict_target`.
- The Skills do not use “Strict Hardware Mode” as a current feature name. Where Composition/validation modes are discussed (notably in the Music Domain Skill), current Composer/Strict Target terminology is used. No Skill calls Strict Target physical hardware testing.

**Conclusion:** current terminology is consistent. “Strict Hardware Mode” is superseded historical/draft phrasing, not a second current feature. Strict Target is a software compatibility analysis against a selected hardware profile plus driver, not evidence that a physical NES was tested.

## Source authority and evidence quality

The source-led workflow is adequate in principle: NESdev and the cited project hardware research establish expected digital behavior; scoped test ROMs and independent implementations can corroborate/differentiate; ChipComposer implementation traces/tests are evidence about the implementation, not independent hardware authority. `docs/12` §4.2 explicitly resolves disagreements using NESdev/test-ROM/hardware evidence rather than blindly matching one emulator.

The source collection is not complete enough to verify detailed DMA timing or some cited CPU/reset qualifications. A downloaded page is evidence of that particular revision’s text, not proof that an implementation conforms. This audit did not consult external pages, independent emulators, ROMs, source code or physical hardware.

## Unresolved questions

1. What exact DMA/OAM-DMA timing rules are intended for the selected accuracy profile, and what is their correct revision/region scope? Acquire and inspect the missing `DMA` source before treating detailed claims as locally verified.
2. What is the correct source/revision disposition for the documented noise power-up conflict? The Hardware Research document already records it; local `CPU_power_up_state` evidence is absent.
3. Which accuracy profile includes earliest RP2A03, Dendy, CPU bus interactions and revision-specific DMA bugs? Product/spec documents leave profile scope open; no profile is approved by this audit.
4. The Hardware Skill source map and `docs/01` cite live URLs/sections but do not inventory exact snapshot revisions in the documentation. The audit report records available page revision IDs; a future controlled source manifest could improve reproducibility.
5. Does the project owner want “Strict Target” as the permanent user-facing term? Current docs consistently use it and explicitly retire `strict_hardware`; this audit finds no present inconsistency.
