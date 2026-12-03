# ChipComposer — Executive Architecture Review

**Review status:** independent specification audit  
**Repository state reviewed:** planning documents only; no application source or Cargo workspace was present. Existing `docs/` and `assets/` were untracked at review start and were left unchanged.  
**Scope:** all 19 numbered planning specifications, `docs/README.md`, and the root README.  
**Decision:** **READY WITH CONDITIONS**

## Overall assessment

The blueprint is unusually comprehensive and, in its core decisions, technically credible. Its strongest choices are the Rust-first modular monolith, GUI-independent domain and audio libraries, channel-aware single-source music model, real-time callback isolation, explicit hardware/driver/emulation provenance, and a hard distinction between NSF and game integration. The APU research is detailed and generally tracks NESdev’s documented behavior accurately, including several commonly mishandled edge cases.

The specifications are not yet a fully closed implementation contract. Two high-severity issues should be resolved before implementing the affected boundaries: the initial 6502 driver/export target is still provisional and lacks a finalized capability/ABI/conformance profile; and the public audio-processing contract does not define whether its PCM slices contain mono frames or device-interleaved samples. Several medium findings require clarification before the associated modules are frozen.

This is **not** a recommendation to stop all development. Contract, domain, and hardware/APU research spikes can proceed. Driver-dependent export and the real CPAL adapter should not be treated as implementation-ready until their gates below are closed.

## Findings by severity

| Severity | Count |
|---|---:|
| Critical | 0 |
| High | 2 |
| Medium | 8 |
| Low | 1 |
| **Total** | **11** |

Finding IDs are stable across the review set. Detailed findings are in [Critical Findings](01-critical-findings.md); the complete prioritized correction list is in [Recommended Corrections](08-recommended-corrections.md).

## Highest-priority findings

1. **H-01 — Driver/export contract remains provisional.** FamiStudio Sound Engine is a plausible target, not yet a closed target: exact revision, license/provenance approval, driver capability profile, data encoding, supported feature subset, and direct-engine parity fixtures still need approval. Resolve before strict NSF/game exporter implementation.
2. **H-02 — Audio frame/buffer semantics are underspecified.** `EngineContext::process(&mut [i16], ...)` and APU render APIs do not say whether slice elements are mono frames or interleaved device samples. The CPAL adapter must support channel count, sample format, variable callback lengths, and mono-to-device mapping without allocating in the callback. Resolve before the real-time output adapter is implemented.

## Hardware accuracy

No confirmed APU behavior error was found in the hardware research reviewed. The treatment of pulse duty 3 as inverted 25%, triangle held-DAC behavior/no ordinary volume register, noise LFSR modes, DMC delta bounds and DMA caveats, frame sequencing, nonlinear mixing, and NSF/game distinctions is strong. The research appropriately labels uncertain or revision-specific behavior rather than asserting it as universal.

One cross-document omission remains: the hardware note says `$4015` open-bus bit 5 needs CPU bus context, while the public APU `read_register` API cannot receive or otherwise define that context (M-03). This is a profile/API boundary to settle, not a reason to reject the broader APU model.

## Architecture and implementation readiness

- **Architecture soundness:** yes, subject to the findings. The workspace has meaningful boundaries and no GUI dependency path into core crates.
- **Rust workspace:** appropriate for the proposed product; eight crates are defensible boundaries, not gratuitous one-type crates.
- **Audio Core First:** correctly expressed in the roadmap and acceptance gates. Mock-based GUI prototyping may happen earlier without making GUI work a substitute for core readiness.
- **Real-time audio:** the ownership/retirement and bounded-queue strategy is viable in principle; detailed implementation remains gated by H-02 and device lifecycle semantics (M-08).
- **Music domain:** substantially independent of GUI and supports a shared tracker/piano-roll representation. Timing/loop behavior needs the clarifications in M-05.
- **Compatibility/export:** NSF is correctly treated as executable driver code plus data, and game integration as a separate driver/mapper/build contract. Actual strict target feasibility remains open under H-01.
- **Testing:** broad, layered and appropriately separates digital conformance, renderer output, driver parity and real-hardware evidence. Targets that are provisional should remain provisional until measured.
- **Roadmap:** executable as a staged plan, provided Phase 0 gates are real stop/go decisions rather than paperwork.

## Recommended immediate actions

1. Close **H-01** with a pinned driver revision, license/provenance decision, machine-readable capability profile, minimal data compiler, and independently executed parity fixture.
2. Close **H-02** by defining canonical engine output as mono `i16` frames (recommended), with preallocated adapter conversion/duplication to CPAL device format and explicit frame/channel units throughout the APIs.
3. Resolve **M-02 through M-08** in the relevant contracts before freezing their APIs: exact rational clocks, status-read bus context, single renderer owner, timing/loop phase, strict-mode naming, invalid-cycle error semantics, and device reconfiguration behavior.
4. Choose and consistently use **ChipComposer** as the product name (M-01), unless the owner explicitly approves a rename.
5. Keep non-RT, domain, and APU trace work moving in parallel; defer production NSF/game export and real device callback integration until their respective gates pass.

## Final recommendation

**READY WITH CONDITIONS.** The current blueprint is a sound basis for beginning bounded implementation work, but not for implementing every subsystem against frozen contracts. The two High findings are localized, explicitly anticipated to some extent by the existing Phase 0 gates, and do not invalidate the central architecture. Implementation may begin after the affected contracts are resolved; the rest of the review documents identify medium and low-priority refinements and the conditions for eventual release claims.

