# Milestone 1 — Hardware-Derived Schema Label Review

**Date:** 2026-12-06  
**Review mode:** Bounded, read-only review of hardware-derived serialized labels in
`12-project-json-v2-freeze-inventory.md` §§2.2–2.3.  
**Status:** No concrete mismatch found between those inventory claims, the cited
hardware research, and the inspected domain/hardware adapters. This review is not
QA certification, Record A approval, a freeze, Phase 0 exit, or Milestone 1
acceptance.

## 1. Question and controlling status

ODR-01 authorizes Project JSON Schema v2 only. Record A remains unfrozen until the
project owner approves it; this review does not reopen that decision, extend the
schema scope, or inspect unrelated APU implementation.

The exact claims reviewed are:

- `HardwareProfile` serializes `model: BaseApuModel` and no separate `region`
  property.
- `BaseApuModel::Rp2a03` serializes as `"rp2a03"` and denotes NTSC.
- `BaseApuModel::Rp2a07` serializes as `"rp2a07"` and denotes PAL.
- Region is derived from the model rather than serialized alongside it.
- `Channel` serializes as `"pulse1"`, `"pulse2"`, `"triangle"`, `"noise"`, or
  `"dmc"`; numeric discriminants and other strings are rejected.
- `Region` serializes as `"ntsc"` or `"pal"` wherever the domain adapter is
  applied in Project JSON.

Explicitly out of scope: APU tables, timer/register behavior, mixer/output,
conformance or audio verification, validation semantics, unrelated schema rows,
driver/export behavior, and the policy merits of the freeze. No audio or runtime
claim changed, so no APU output review was performed.

## 2. Sources and method

Read-only inspection only. No source files, fixtures, or tests were modified; no
tests were added or run; nothing was staged, committed, or reset.

| Source | Used for |
|---|---|
| `docs/01-hardware-research.md` lines 5, 23–33, 39–54, 58–60, 160–162, 197–199, 230–232 | Region/model scope, channel identity, NTSC/PAL mapping |
| `crates/nes-domain/src/project.rs` lines 125–154 | `HardwareProfile`, `BaseApuModel`, serialized names, `region()` derivation |
| `crates/nes-domain/src/serde_helpers.rs` lines 6–46 | Channel and region Serde adapters |
| `crates/nes-hardware/src/channel.rs` lines 5–146 | `Region`/`Channel` names, parsers, canonical five-channel list, unit tests |
| `crates/nes-domain/src/pattern.rs` lines 8–22 | `Pattern.channel` uses the channel adapter |
| `crates/nes-domain/src/sample.rs` lines 70–94 | `DpcmConversionSettings.region` uses the region adapter |
| `crates/nes-domain/src/validation.rs` lines 100–128, 335–369 | Project JSON channel occurrences use the same adapter |
| `crates/nes-domain/tests/walking_skeleton.rs` lines 1249–1255; `tests/fixtures/all_entities_v2.json` lines 12, 140, 595, 624 | Existing serialization evidence for model/region/channel spelling |

## 3. Claim-by-claim comparison

| Inventory claim | Implementation evidence | Hardware-research basis | Result |
|---|---|---|---|
| `BaseApuModel` has exactly `Rp2a03` → `"rp2a03"` and `Rp2a07` → `"rp2a07"`. | `project.rs:136-144` declares only those two variants, each with an explicit `#[serde(rename = ...)]`; default Serde enum behavior rejects other string values. | `docs/01-hardware-research.md:5` scopes the project to the original NTSC RP2A03 and PAL RP2A07 base APU; `:23-33` maps RP2A03 to NTSC clocks and RP2A07 to PAL clocks. | **Match.** |
| Region is derived from the model, not serialized as a second value. | `project.rs:146-154` implements `BaseApuModel::region()` as `Rp2a03 → Region::Ntsc`, `Rp2a07 → Region::Pal`. `HardwareProfile` at `project.rs:125-133` has only `model` and `accuracy`, with `deny_unknown_fields`. | Same RP2A03/NTSC and RP2A07/PAL mapping. | **Match.** The focused test `hardware_region_is_derived_and_not_serialized` (`walking_skeleton.rs:1249-1255`) also asserts that `hardware.region` is absent and `hardware.model == "rp2a03"`. |
| `Channel` emits `"pulse1"`, `"pulse2"`, `"triangle"`, `"noise"`, `"dmc"`. | `nes-hardware/src/channel.rs:90-98` returns exactly those strings from `Channel::as_str`; `:100-110` parses exactly those strings. The domain adapter (`serde_helpers.rs:10-24`) calls `as_str`/`from_name`. | `docs/01-hardware-research.md:41-52` enumerates the two pulse register groups, triangle, noise, and DMC; `§§3, 5, 6, 7` describe those five base channels. `:5` excludes expansion audio, matching a five-variant enum. | **Match.** |
| Numeric discriminants and other strings are rejected for `Channel`. | `serde_helpers.rs:21-23` deserializes a JSON string and rejects any name not returned by `Channel::from_name`. A JSON number cannot deserialize into `String`; `channel.rs:128-137` tests rejection of `"pulse3"` through `from_name`. | The five names above are the complete base-APU set. | **Match** by source inspection. No document-level negative test for an invalid channel value was found; this is an evidence-coverage observation, not a mismatch. |
| `Region` emits `"ntsc"` or `"pal"` through the domain adapter. | `channel.rs:15-31` returns/parses exactly `"ntsc"` and `"pal"`; `serde_helpers.rs:27-45` delegates to those functions. `sample.rs:77-78` applies the adapter to the sole Project JSON `Region` field (`DpcmConversionSettings.region`); the fixture shows `"region": "ntsc"`/`"pal"` (`all_entities_v2.json:595,624`). | `docs/01-hardware-research.md:5,23-33` recognizes exactly the NTSC and PAL base-APU regions and treats Dendy/clones as a separate future profile. | **Match.** `channel.rs:139-145` tests `"dendy"` rejection. |
| `Channel`/`Region` labels are the Project JSON occurrences implemented by `serde_helpers::{channel,region}`. | The adapters perform the Serde conversion but delegate the actual spelling to `nes_hardware::{Channel,Region}` (`channel.rs:17-31,90-110`). | Not a hardware claim beyond the names. | **Match in behavior.** The wording is slightly indirect: `nes-hardware` owns the strings and `serde_helpers` adapts them; the same inventory paragraph already says the types belong to `nes-hardware`. No mismatch. |

## 4. Findings

1. **No concrete mismatch.** The inventory's `rp2a03`/`rp2a07` names, NTSC/PAL
   derivation, five channel labels, and `"ntsc"`/`"pal"` labels agree with the
   inspected code and with the NTSC RP2A03 / PAL RP2A07 scope and channel
   descriptions in `docs/01-hardware-research.md`.

2. **No conflicting hardware evidence found for these labels.** Expansion audio
   is excluded by the research scope (`docs/01-hardware-research.md:5`), matching
   the five-variant `Channel`. Dendy and clone behavior are excluded from the
   default profile (`:33`), matching the two-value `Region`.

3. **Model labels do not encode chip revision.** `docs/01-hardware-research.md:228`
   records that earliest letterless RP2A03 revisions lack periodic-noise mode and
   are excluded from the default later-NTSC profile. The serialized label
   `"rp2a03"` therefore denotes the project's default NTSC profile, not every
   physical RP2A03 revision. Inventory §§2.2–2.3 do not claim revision encoding,
   so this is a scope limitation to preserve, not a mismatch. Adding
   revision-specific model values would be a future schema change requiring its
   own approval.

4. **Coverage observation, not a mismatch.** The golden fixtures and the focused
   `hardware_region_is_derived_and_not_serialized` test exercise `"rp2a03"` and
   both region strings, but the repository tests inspected do not exercise the
   `"rp2a07"` serialized spelling, and no document-level negative test for an
   invalid `Channel` or `Region` string was found. The `rp2a07` name is directly
   declared in `project.rs:141-143`; the rejection behavior is directly visible in
   the adapters and in `channel.rs` unit tests. If stronger wire-format evidence
   is wanted later, a focused round-trip/negative test would close that gap; this
   review did not add one.

## 5. Verification status and limits

- **Performed:** read-only source, test, fixture, and research-document inspection
  for the claims listed in §1.
- **Not performed:** test execution, APU output/runtime comparison, QA review,
  Record A approval, freeze approval, Phase 0 exit assessment, or Milestone 1
  acceptance.
- **Residual uncertainty:** revision-specific RP2A03 identification is not
  encoded in the serialized model label, and PAL model-name serialization lacks
  an existing focused test. Neither changes the accuracy of the inventory wording
  as written.
