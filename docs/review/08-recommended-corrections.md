# ChipComposer — Recommended Corrections

This document proposes targeted changes to the original specifications. It does **not** edit those specifications. Apply corrections through the existing contract/ADR change process.

## Mandatory before affected implementation

### H-01 — Freeze the initial driver/export target

- **Affected documents:** `docs/11-export-specification.md` §5–6; `docs/16-api-contracts.md` §10–11; `docs/17-architecture-decision-records.md` ADR-011; `docs/15-risks-and-open-questions.md` Q-01/Q-02.
- **Severity/classification:** High — unresolved technical question, missing requirement, architectural weakness.
- **Correction:** Add an accepted driver ADR and a version-controlled profile for the initial target. At minimum include pinned source revision/hash, license/notices and binary provenance, build process, ABI, memory map, regions, feature flags, supported timing/effects/instruments, data encoding, song/instrument/sample limits, and DMC-bank lifetime. Specify the initial strict conformance corpus and run one minimal song end-to-end through the Rust compiler, assembled/packaged driver, and independent player.
- **Suggested replacement decision:** “The first strict export target is driver `<id>@<revision>`, with capability profile `<version/hash>`. Only features represented by this profile are Strict-compatible. This target is approved only after the minimal compiler fixture passes independent execution and the project’s license/provenance review is recorded.”
- **Dependencies/consequences:** Strict NSF/game export remains blocked until accepted. Domain/APU development may continue.

### H-02 — Define canonical PCM frames and device adaptation

- **Affected documents:** `docs/16-api-contracts.md` §4 and §8; `docs/09-audio-engine-specification.md` §6–9; `docs/06-system-architecture.md` §5–6.
- **Severity/classification:** High — missing requirement and cross-document inconsistency.
- **Correction:** Define the engine/APU output unit. Recommended contract: one `i16` value per mono frame; frame count is `slice.len()`. CPAL adapter owns negotiated channel count/sample format and maps each mono frame to all device channels or applies a documented channel matrix. All conversion scratch storage is prepared off-RT; callback work is bounded by the actual CPAL output slice.
- **Suggested replacement requirement:** “The engine’s canonical real-time and offline output is mono signed-16-bit PCM, one element per frame. The audio adapter converts/duplicates these frames into the negotiated interleaved device format using preallocated bounded storage. Host callback frame count may vary and is taken from the callback slice and channel count; no fixed requested buffer size is assumed.”
- **Dependencies/consequences:** Must precede real `nes-audio-output` implementation and canonical PCM API freeze.
- **Reference:** [CPAL output callbacks](https://docs.rs/cpal/latest/cpal/trait.DeviceTrait.html), [CPAL buffer-size behavior](https://docs.rs/cpal/latest/cpal/enum.BufferSize.html).

## Recommended before freezing related contracts

### M-01 — Align product identity with ChipComposer

- **Affected documents:** `docs/README.md`, `docs/00-product-vision.md`, all headings/diagrams/examples naming the product, `docs/15-risks-and-open-questions.md` Q-09.
- **Severity/classification:** Medium — cross-document inconsistency.
- **Problem:** The repository and user-specified project name are ChipComposer, but the planning set repeatedly names the product “NES Studio” and leaves renaming as an open question.
- **Correction:** Use **ChipComposer** as the product name throughout unless the project owner expressly approves a rename. Keep crate names (`nes-*`) if useful; do not make crate naming imply a product rename.
- **Consequence:** Avoids inconsistent UI branding, docs, package names, export metadata and future public API language.

### M-02 — Make nominal CPU/APU clocks exact or explicitly approximate

- **Affected documents:** `docs/01-hardware-research.md` §1.1; `docs/16-api-contracts.md` §2; `docs/09-audio-engine-specification.md` §5; `docs/12-testing-strategy.md` §2.1.
- **Severity/classification:** Medium — cross-document inconsistency; missing requirement.
- **Problem:** The research gives nominal NTSC/PAL clocks with fractional values, while the API sketches `CpuClockHz(pub u32)`. A single rounded integer cannot represent those nominal values exactly.
- **Correction:** Prefer rational clock ratios (or integer master-clock/divider representation) for conversion from CPU cycles to output frames and timing. If a rounded integer is chosen for the emulator, name it as a renderer policy and define error/drift bounds. Centralize conversions in `nes-hardware`; do not let crates independently round.
- **Suggested replacement:** “Hardware profile exposes a rational nominal CPU clock and divider. Any integer approximation is explicit, versioned, and covered by maximum frequency/timing drift tests.”
- **Consequence:** Avoids cumulative schedule drift and inconsistent note-frequency math.
- **Reference:** [NESdev cycle reference chart](https://www.nesdev.org/wiki/Cycle_reference_chart#Clock_rates).

### M-03 — Define `$4015` open-bus semantics at the APU boundary

- **Affected documents:** `docs/01-hardware-research.md` §9; `docs/16-api-contracts.md` §4.
- **Severity/classification:** Medium — cross-document inconsistency; missing requirement.
- **Problem:** Hardware research says bit 5 of `$4015` is open bus and requires CPU bus context for complete bus behavior. `read_register(cycle, address) -> u8` provides no bus value or declared approximation.
- **Correction:** Choose one API policy: pass the open-bus value/CPU bus context into status reads; implement a surrounding bus model that supplies it; or state that the APU-only profile returns a defined approximation and does not claim bit-5 bus accuracy. Document same-cycle read/race semantics separately.
- **Consequence:** Prevents a full-hardware claim from exceeding the public API; routine audio playback can remain unaffected.
- **Reference:** [NESdev APU status](https://www.nesdev.org/wiki/APU#Status).

### M-04 — Separate APU output resampling from DPCM source resampling

- **Affected documents:** `docs/06-system-architecture.md` §2; `docs/09-audio-engine-specification.md` §3/§6/§8; `docs/11-export-specification.md` §3/§7; `docs/14-agent-work-breakdown.md` §1.
- **Severity/classification:** Medium — duplicated responsibility / architectural weakness.
- **Problem:** `nes-apu` owns output band-limiting/resampling, while `nes-export` is also described as owning WAV/resampling. DPCM conversion necessarily has a distinct source-audio resampling stage, but that distinction is not consistently named.
- **Correction:** Define two independent DSP stages: (1) APU-cycle/digital-state to canonical PCM output, owned by APU/rendering; (2) source WAV to DPCM bitstream at a selected playback rate, owned by DPCM conversion. Define whether WAV file writing belongs to export while the renderer remains in engine/APU. Avoid separate “canonical” renderers.
- **Consequence:** Clear crate ownership, reproducibility/versioning and test ownership; prevents different preview/export audio paths.

### M-05 — Define groove phase, loop precedence, and copy semantics

- **Affected documents:** `docs/07-domain-model.md` §5; `docs/03-functional-requirements.md` §2 and §4; `docs/09-audio-engine-specification.md` §5; `docs/16-api-contracts.md` §12.
- **Severity/classification:** Medium — missing requirement; cross-document ambiguity.
- **Problem:** Groove is said to repeat deterministically, but phase continuation/reset at section/order boundaries, seek, loop-back, and timing effects is not complete. Overlapping loop scopes have no precedence rule. Separately, `FR-SONG-004` says “copy-on-edit by explicit user choice” while saying ordinary edits to a reused reference update every use.
- **Correction:** Specify one canonical sequence: groove origin, progression across rows/orders/sections, behavior on each loop/seek policy, and exact tick-to-CPU-cycle conversion. Define whether nested scopes are disallowed or which loop wins. State that ordinary edits mutate shared pattern content; duplication is explicit, and optional “duplicate before edit” is a UI command, never silent copy-on-write.
- **Suggested acceptance test:** Given a project with a multi-value groove and nested loop candidates, assert exact event tick/cycle trace through play, loop, and seek; assert the same pattern edit affects every reference unless a duplicate command precedes it.
- **Consequence:** Essential for matching tracker, piano roll, direct playback, and driver export.

### M-06 — Distinguish hardware validity from selected-target validity in Strict mode

- **Affected documents:** `docs/00-product-vision.md` §2/§5; `docs/03-functional-requirements.md` FR-VAL-003; `docs/07-domain-model.md` §10–11; `docs/10-hardware-validation-specification.md` §1; UX and API mode labels.
- **Severity/classification:** Medium — cross-document inconsistency / terminology risk.
- **Problem:** “Strict Hardware” rejects both hardware-invalid and driver-unrepresentable settings, although the specifications correctly insist those are distinct layers.
- **Correction:** Preserve the existing label as a user-facing mode only if every error shows its Hardware/Driver/Export layer. Prefer “Strict Target Compatibility” in API/docs to describe hardware + selected driver. Say explicitly that a driver rejection is not an APU law.
- **Consequence:** Reduces false user conclusions and improves diagnostic provenance without changing behavior.

### M-07 — Define release behavior for out-of-order APU operations

- **Affected documents:** `docs/16-api-contracts.md` §4; `docs/09-audio-engine-specification.md` §5; `docs/04-non-functional-requirements.md` §6.
- **Severity/classification:** Medium — missing requirement.
- **Problem:** Timestamped `write_register`/`read_register` APIs return no error; the contract calls out-of-order calls programmer errors in debug/test but does not define release handling or validation of external traces.
- **Correction:** Define a checked trace-ingest/build API for external/user-provided operations, with typed error on nonmonotonic timestamps. Internal hot-path methods may use debug assertions only after validated, sorted input. State that no wraparound or silent reordering occurs.
- **Consequence:** Keeps malformed data from causing panic or undefined semantic ordering while preserving a bounded inner render path.

### M-08 — Define playback behavior when the audio device is reconfigured

- **Affected documents:** `docs/04-non-functional-requirements.md` §2/§6; `docs/09-audio-engine-specification.md` §9; `docs/16-api-contracts.md` §8.
- **Severity/classification:** Medium — missing requirement.
- **Problem:** Device loss/recreation and actual sample-rate negotiation are covered, but no continuity policy defines what happens to resampler phase, active engine context, transport position, or output ramp when rate/channel count changes.
- **Correction:** Require the adapter to negotiate and prepare a new device-specific converter off-RT, preserve engine cycle/transport state where possible, and define the transition policy (pause/resume, short crossfade, or documented discontinuity). If changing rate requires replacing APU/output state, specify the snapshot protocol and deterministic rebase.
- **Suggested tests:** Change device/rate/channel configuration while playing and paused; assert no project mutation, no RT allocation, bounded callback work, and defined position/output behavior.
- **Reference:** CPAL documents variable callback sizes and negotiated configuration; see [BufferSize](https://docs.rs/cpal/latest/cpal/enum.BufferSize.html).

## Optional editorial correction

### L-01 — Remove duplicate manifest-sidecar sentence

- **Affected document:** `docs/11-export-specification.md` §1.1, manifest paragraph.
- **Severity/classification:** Low — optimization/editorial opportunity.
- **Problem:** The sentence stating that WAV/MIDI/raw-DMC exports need a manifest sidecar is duplicated verbatim.
- **Correction:** Remove one duplicate during the next planned specification edit. No architecture decision depends on it.

