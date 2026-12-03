# Detailed Findings

**Audit date:** 2026-12-03  
**Finding count:** 2 Medium; 0 Critical, High, Low, or Informational.

## F-01 — FamiStudio gate wording weakens conjunctive approval requirements

- **Severity:** Medium
- **Affected Skill:** `chipcomposer-rust-architecture`
- **Location:** `.opencode/skills/chipcomposer-rust-architecture/SKILL.md:28`, “Technical baseline”
- **Evidence:** The Skill says the FamiStudio 4.5.4 target is subject to “documented technical and/or human approval gates.” In contrast:
  - `docs/11-export-specification.md:125-138` calls it a source candidate, not an accepted production dependency; the candidate requires the Phase 0 semantic-conformance work and human licensing review. The strict profile is not production-ready until the minimal compiler fixture, independent execution/parity, and approved capability profile are established.
  - `docs/11-export-specification.md:153-161` says the candidate capabilities must be confirmed before a profile is marked approved.
  - `docs/13-development-roadmap.md:45-51` requires mapping/ABI/provenance work and a project-owner licensing/notice decision; the driver remains provisional until both technical and human gates pass.
  - `docs/15-risks-and-open-questions.md:55-61` similarly makes both the minimal compiler/parity gate and human license/notice review conditions of approval.
  - `AGENTS.md:145-147` retains strict-profile, parity, provenance, and human license/notice gates.
- **Why it matters:** “And/or” can be read to mean that either technical evidence or human approval alone may suffice. The Skill correctly calls the driver provisional in the same paragraph, and other Skills preserve both gates, which limits the risk; nevertheless, this is the Skill most likely to be consulted for architecture/driver decisions and should not weaken a conjunctive gate.
- **Recommended correction:** State explicitly that FamiStudio is a provisional candidate and that production/Strict Target approval requires **both** the documented technical gates (including mapping, ABI/configuration, provenance/binary identity, and parity) **and** the human source/binary license and notice decision. Point to `docs/11`, `docs/13`, `docs/15`, and `docs/17`. Keep the exact pinned version/commit sourced from those documents rather than adding an independent Skill policy.
- **Blocks implementation?:** **Yes, narrowly.** Do not approve or rely on the Skill as sufficient guidance for production driver selection, strict export, or distribution until clarified. Driver research and unrelated implementation under the approved/current contracts are not blocked.

## F-02 — Hardware-accuracy evidence wording may over-credit independent references

- **Severity:** Medium
- **Affected Skill:** `chipcomposer-audio-verification`
- **Location:** `.opencode/skills/chipcomposer-audio-verification/SKILL.md:27`, “Technical knowledge”
- **Evidence:** It says documented digital behavior is “supported by sourced traces, scoped test ROMs, and/or independent references.” The project specifications make the evidentiary role more specific:
  - `docs/06-system-architecture.md:285-293` separates digital APU conformance, renderer conformance, and composition/driver conformance, and rejects treating arbitrary emulator WAV samples as hardware truth.
  - `docs/12-testing-strategy.md:108-130` identifies NESdev as the primary behavior reference, uses test ROMs and pinned emulators for scoped conformance/differential checks, and says disagreement is resolved using NESdev/test-ROM/hardware evidence rather than blindly matching one emulator.
  - `docs/12-testing-strategy.md:132-140` distinguishes own goldens, equivalent algorithms, and differently filtered emulator/console recordings.
  - `chipcomposer-nes-apu-hardware/SKILL.md:31-44, 61-64` itself instructs agents to consult NESdev and the project research, preserve disagreement, and not resolve it by matching an implementation.
- **Why it matters:** The phrase “and/or independent references” can be read as allowing a reference emulator alone to establish a hardware-accuracy claim. A reference is valuable differential evidence but can share approximations or disagree with documented behavior; scope and source reconciliation matter.
- **Recommended correction:** Say that hardware-accuracy evidence is grounded in cited hardware behavior and scoped digital traces/test-ROM results; independent implementations are differential evidence, not by themselves an authority. Preserve the existing requirement to investigate disagreements using the source-led hardware workflow. Keep renderer/PCM evidence distinct.
- **Blocks implementation?:** **Yes, narrowly.** Do not use this sentence alone to justify a hardware-accuracy claim or settle a reference discrepancy. Test development can proceed; conclusions remain subject to the hardware Skill and `docs/01`, `docs/06`, and `docs/12`.

## Assessment notes (not additional findings)

### No false approval of the proposed workspace or ADR status found

`chipcomposer-rust-architecture/SKILL.md:26-28, 32-45, 49-54` says to check manifests, owner approval, ADR status, and gates. This matches `AGENTS.md:44-51, 64` and the preamble of `docs/17-architecture-decision-records.md:3`, which defines “Accepted” as recommended for approval within a proposed consolidation. The Skill does not state that the proposed eight-crate workspace has formal owner approval.

### No FamiStudio final-selection claim found

The Skills consistently call FamiStudio 4.5.4 provisional (`chipcomposer-rust-architecture/SKILL.md:28, 54`; `chipcomposer-audio-verification/SKILL.md:31, 62`). F-01 is about ambiguous wording of the complete gate, not a claim that the driver is already approved.

### Composer and Strict Target terminology is consistent with the corrected specifications

The Skills use **Strict Target** and distinguish hardware and driver constraints. This matches the disposition of M-06 in `docs/review/10-specification-change-log.md:30, 84`; the previous “Strict Hardware” term is not a defect in the Skills.

### No substantive APU or callback contradiction identified

The hardware Skill's highlighted edge cases agree with `docs/01-hardware-research.md` and `docs/09-audio-engine-specification.md`; the real-time Skill's callback ownership, bounded-work, frame-unit, and recovery guidance agrees with `AGENTS.md` §F, `docs/04`, `docs/06`, `docs/09`, and `docs/16`. Direct NESdev fetches were unavailable in this audit (403), as noted in the executive review.
