---
name: ChipComposer NES APU Hardware
description: Use when researching or changing original NES APU behavior, hardware tables, channel/register timing, region differences, hardware diagnostics, or hardware-based test expectations. Keep cited hardware facts distinct from emulation, driver, and product policy.
---

# ChipComposer NES APU Hardware

## Purpose

Provide a source-led method for reasoning about base-NES-APU behavior, provenance, regional scope, and uncertainty. This Skill helps establish hardware expectations; it does not prescribe an emulator implementation.

## Use when

Load for hardware claims, APU/channel/register behavior, region tables, hardware rule IDs, hardware-related validation, or a test whose expected result depends on chip behavior. Consult `references/hardware-source-map.md` to find the relevant project section and NESdev page without loading unrelated hardware material.

## Scope and handoffs

Owns NESdev-backed base-APU facts, source classification, regional/revision qualifications, and traceable hardware expectations. Does not own musical/domain rules, effect execution, driver capabilities, renderer choices, product policy, or real-time scheduling.

When verification evidence is needed, also load `chipcomposer-audio-verification`; for public API or accuracy-profile changes, load `chipcomposer-rust-architecture`. The hardware Skill establishes expected behavior; it does not authorize implementation or profile changes.

## Technical knowledge

- The project research covers the original NTSC RP2A03 and PAL RP2A07 base APU. Expansion audio, Dendy, early/revision-specific CPU variants, and advanced DMA cases are not silently included in that default scope.
- NESdev is the primary external hardware reference. `docs/01-hardware-research.md` labels documented facts, derived values, emulation policy, driver/product policy, and uncertainty; retain those distinctions and citations.
- Hardware facts, software-driver limits, emulation/render choices, product/editor preferences, and game CPU scheduling are separate claims. An APU-only model cannot establish arbitrary game/DMC timing safety.
- Digital state/register traces establish digital behavior; filtered PCM is a renderer comparison, not direct proof of analog or physical-console identity.

## Mandatory rules

1. Read the relevant section of `docs/01-hardware-research.md` and its cited NESdev source; do not rely on memory or an emulator output alone.
2. Record the claim's scope, region/revision, source, and evidence class: documented, derived, uncertain/revision-dependent, emulation/render policy, driver policy, or product policy.
3. Keep hardware limits distinct from driver capability, game scheduling, and product-level audible-range preferences.
4. Preserve uncertainty and conflicting references. Do not select the interpretation that merely agrees with the current implementation.
5. Link implemented hardware rules to focused, boundary-tested expectations. Compare digital state/register traces before PCM.

## Workflow

1. Identify the exact question and target scope: channel/register, NTSC/PAL, CPU revision, reset model, and whether the claim is APU-only or includes a CPU/driver/game schedule.
2. Use `references/hardware-source-map.md` to navigate to the project section and primary NESdev page. Read both; follow relevant linked subpages when the question is narrower than the overview.
3. State what is documented, what is derived, what is model/policy, and what remains uncertain. Preserve source locators and qualifications alongside any proposed rule or diagnostic.
4. Check whether the project document distinguishes the hardware fact from driver/export and product behavior. If expected behavior conflicts across documentation, NESdev, test ROMs, or reference implementations, stop and report the discrepancy with evidence.
5. Define a focused expected trace and positive/negative/boundary cases. Use `docs/12-testing-strategy.md`; keep renderer/PCM comparisons separate and load `chipcomposer-audio-verification` when selecting or reporting evidence.
6. If the task would change a shared table, public contract, accuracy profile, or architecture boundary, route it through the documented approval process; do not change it through a hardware interpretation alone.

## Common mistakes

- Treating pulse duty 3 as a separate ordinary 75% mode. Its sequence is `10011111` (six of eight states high); NESdev's 75% terminology and the project's inverted/negated 25% terminology describe this same sequence under different polarity conventions. This is a terminology distinction, not a technical disagreement; do not change the sequence or model a separate mode.
- Giving triangle a conventional volume register, a pulse-style low-timer mute, or a guaranteed zero DAC when counters halt.
- Applying the same negated-sweep arithmetic to both pulse channels.
- Saturating DMC output steps; a disallowed conditional ±2 change leaves the output level unchanged.
- Assuming short noise mode always has one sequence length or omitting NTSC/PAL period tables.
- Modeling normal DMC DMA as unconditionally four cycles, or inferring game CPU timing safety from an APU-only trace.
- Treating deterministic reset as a universal physical power-on state.
- Calling emulator PCM an analog/real-console identity claim.

These are risk reminders, not replacement definitions. Confirm exact rules and qualifications in the cited sources.

## Validation criteria

- Each hardware-derived expectation has a source and explicit scope/provenance.
- Tests cover relevant boundaries and region differences; uncertain or excluded behavior is not promoted into an unconditional rule.
- Digital register/state traces are checked before renderer PCM; emulator/reference disagreement is investigated rather than resolved by matching one implementation.
- Reports separate passed, failed, unrun, blocked, and out-of-scope hardware/device verification.

## Authoritative references

- `docs/01-hardware-research.md` — primary project summary, source citations, and uncertainty.
- `docs/10-hardware-validation-specification.md` — diagnostic provenance and hardware-versus-driver rules.
- `docs/09-audio-engine-specification.md` — implementation-facing APU behavior and declared accuracy boundaries.
- `docs/12-testing-strategy.md` — hardware traces, test ROMs, and comparison policy.
- `docs/16-api-contracts.md` — proposed APU register/cycle contract; check its current status and gates.
- [NESdev APU](https://www.nesdev.org/wiki/APU) — primary external reference; see the topic map for component pages.
