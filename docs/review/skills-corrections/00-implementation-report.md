# ChipComposer Skills Corrections — Implementation Report

**Date:** 2026-12-03

**Scope:** Narrow documentation corrections to existing Skills and this report. No specifications, ADRs, Rust source, Skill architecture, or prior audit reports were changed.

## 1. Purpose and findings addressed

This correction implements the controlled changes identified by the Skills Audit Revision 2 and NESdev Technical Audit:

- **F-01 / SK-01 — FamiStudio adoption gates:** replace ambiguous “technical and/or human” wording with mandatory, cumulative technical/architectural, legal/licensing, and explicit human-approval gates.
- **NTA-02 — Pulse Duty 3 terminology:** clarify that NESdev's 75% label and the project's inverted/negated 25% label describe the same bit sequence under different polarity conventions.

The correction does not approve, select, integrate, or adopt FamiStudio and does not change the project's architecture status.

## 2. Files inspected

- `AGENTS.md`
- All five existing Skill files:
  - `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md`
  - `.opencode/skills/chipcomposer-realtime-audio/SKILL.md`
  - `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`
  - `.opencode/skills/chipcomposer-music-domain/SKILL.md`
  - `.opencode/skills/chipcomposer-audio-verification/SKILL.md`
- All files in `docs/review/skills-audit-revision-2/` (executive review, detailed findings, cross-skill consistency, token-efficiency review, and final assessment).
- All files in `docs/review/nesdev-technical-audit/` (source inventory, technical findings, Skills accuracy review, cross-document consistency, correction plan, and final assessment).
- All files in `docs/review/skills-design/` (architecture, responsibility matrix, content specifications, agent mapping, implementation plan, and implementation report).
- Relevant existing policy and technical sources:
  - `docs/01-hardware-research.md`, §3.2
  - `docs/11-export-specification.md`, §§5.1–5.3
  - `docs/13-development-roadmap.md`, §2
  - `docs/17-architecture-decision-records.md`, ADR-011
- The available `assets/nesdev/` paths were enumerated. The relevant local pulse snapshots were inspected:
  - `assets/nesdev/channels/APU Pulse - NESdev Wiki.html`
  - `assets/nesdev/overview/APU - NESdev Wiki.html`
  - `assets/nesdev/overview/APU basics - NESdev Wiki.html`

## 3. Files modified and created

**Modified**

- `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`
- `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md`

**Created**

- `docs/review/skills-corrections/00-implementation-report.md`

No previous audit report was modified.

## 4. Exact corrections made

### FamiStudio adoption gates

The Rust Architecture Skill now states that FamiStudio Sound Engine 4.5.4 remains a provisional investigation candidate and that adoption, production integration, or redistribution requires all three mandatory, cumulative gates:

1. Successful technical/architectural evaluation of architecture, musical-domain and export compatibility, performance/resource requirements, integration feasibility, and maintenance implications.
2. Completed legal/licensing review of the exact engine version and applicable license, redistribution permissions/restrictions, attribution, notices, and third-party obligations, distinguishing the engine license from the broader FamiStudio project license.
3. Explicit approval by a responsible human after review of both evaluations. The text states that technical feasibility is not approval and an agent cannot independently approve adoption.

The Skill's authoritative references now include `docs/11-export-specification.md`; existing roadmap and ADR references remain. No adoption or licensing determination was made.

### Pulse Duty 3 terminology

The Hardware Skill's short risk reminder now states the exact sequence, `10011111`, and that six of eight states are high. It explains that NESdev's 75% terminology and the project's inverted/negated 25% terminology refer to the same sequence under different polarity conventions. It explicitly identifies this as terminology rather than a technical disagreement and preserves the existing sequence and behavior.

## 5. Evidence supporting the corrections

- **FamiStudio:** F-01 is confirmed in `docs/review/skills-audit-revision-2/01-detailed-findings.md` and the audit's final assessment. The NESdev audit's `04-correction-plan.md` identifies the same Skill correction as SK-01. The project sources keep the target provisional and require semantic/conformance work plus human licensing/notice approval: `docs/11-export-specification.md` §5.1 and driver-profile requirements in §5.3; `docs/13-development-roadmap.md` §2; and `docs/17-architecture-decision-records.md` ADR-011. `AGENTS.md` §§B and K likewise retain provisional status and open human license/notice approval.
- **Pulse Duty 3:** The NESdev audit identifies the terminology issue in `docs/review/nesdev-technical-audit/01-apu-technical-findings.md` (NTA-02) and gives the correction in `04-correction-plan.md`. The local detailed Pulse page, “Duty Cycle Sequences,” lists `1 0 0 1 1 1 1 1` as “25% negated” (snapshot revision 24596, per the source inventory). The local APU overview labels duty setting 3 “75%” (revision 24458), and APU basics likewise labels register value `11` as 75% (revision 23439). `docs/01-hardware-research.md` §3.2 already records the same sequence, its complement relationship, and six high states. No distinct waveform or behavior is inferred.

## 6. Corrections intentionally not made

- **DMC DMA (NTA-01):** no DMC DMA wording or source references were changed. The audit reports that the detailed local `DMA` source is absent and the local APU-DMA page is an empty placeholder. The user explicitly excludes resolving this research gap; detailed DMA claims therefore remain unresolved against the available local source.
- No other proposed audit changes were applied. In particular, no Skill architecture, project specification, ADR, `AGENTS.md`, or prior audit report was changed. F-02 was not treated as an actionable correction, consistent with the Revision 2 assessment.

## 7. Validation results

Validation performed after editing:

- Confirmed the five Skill directories and their five `SKILL.md` paths and identifiers remain unchanged.
- Checked the five files' frontmatter delimiters and required `name`/`description` fields; neither edited Skill identifier nor frontmatter was changed. OpenCode loaded all five Skills by exact ID, including both edited Skills after correction.
- Checked that the FamiStudio requirements explicitly require all three gates and do not imply technical feasibility alone authorizes adoption.
- Checked that the Duty 3 wording preserves `10011111` and the six-of-eight-high count and matches the inspected local NESdev snapshots.
- Checked the added `docs/11-export-specification.md` reference and retained existing roadmap/ADR references.
- Reviewed the complete Git diff for both modified Skills and the new report; ran `git diff --check`.
- Compared the changed-file list with the initial Git status. Pre-existing untracked NESdev assets and audit directories were present before this task and were not modified.

No Rust tests or builds were applicable to this documentation-only correction. Cross-agent prompt routing/permissions, external NESdev fetching, and hardware testing were not performed.

## 8. Final status and remaining limitations

**Status: completed.** The FamiStudio wording is explicitly conjunctive and preserves its provisional status. Pulse Duty 3 terminology is clarified without changing its sequence or behavior. The five Skills and their identifiers remain unchanged as a set.

The DMC DMA source/evidence gap remains unresolved and outside this correction. No claim is made that FamiStudio has passed any gate, that the project has adopted it, or that hardware behavior was tested.
