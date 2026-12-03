# ChipComposer Skills Audit — Revision 2

## Executive assessment

**Verdict: REVISION REQUIRED**

The five Skills form a coherent and practically useful set. Their technical, architectural, and domain boundaries mostly match the project baseline; they present ChipComposer as a Rust music-composition application whose software models the NES APU, not as a physical-hardware development project. They distinguish Composer behavior from **Strict Target** compatibility and do not require physical console testing to validate the software audio model.

One Medium documentation ambiguity remains in the Rust Architecture Skill's treatment of FamiStudio approval. The phrase “technical and/or human approval gates” does not unambiguously require *both* the technical/provenance gates and the human license/notice decision before adoption. The same Skill contains stronger safeguards elsewhere and `AGENTS.md` is explicit, so this is not an approval claim or an overall architectural defect. It is a blocker specifically for relying on that Skill alone when making an adoption, integration, or redistribution decision.

The previous F-02 concern about independent references was **not reproduced as a blocker**. Read together, the Hardware and Verification Skills route expected behavior to the project research and NESdev, require a bounded claim and trace-first evidence, and direct agents to preserve disagreements instead of matching an implementation. An explicit sentence identifying independent references as differential evidence would still improve clarity.

## Scope and method

Audited the five requested `SKILL.md` files, their three supporting references, `AGENTS.md`, the listed project specifications, and the five skills-design documents. Also reviewed directly relevant product, UX, project-format, export, roadmap, work-breakdown, and documentation-index material.

The review compared each Skill's claims and workflow against current repository text; checked the APU high-risk reminders against the project hardware research; assessed the ten requested implementation scenarios; and checked OpenCode's current Skills documentation. A local-reference check found no missing Markdown or project-document links. All requested audit inputs were present.

The earlier audit at `docs/review/skills-audit/` was treated as historical context, not as authority for the conclusions here. That untracked directory was left unchanged.

## Findings by severity

| Severity | Count | Summary |
|---|---:|---|
| Critical | 0 | — |
| High | 0 | — |
| Medium | 1 | F-01: FamiStudio gate wording does not explicitly state that technical and human license/notice gates are conjunctive. |
| Low | 0 | — |
| Informational | 0 | — |

F-02 is recorded in `01-detailed-findings.md` as **not reproduced as an actionable defect**; it is not counted as a current finding.

## Practical-use decision

The Skills are suitable for routine domain, APU, real-time, architecture, and verification work when used with `AGENTS.md` and the relevant specifications. Their scope separation is clear, and they generally tell an agent what to read, where implementation belongs, when to involve another Skill, and what evidence to report.

Before relying on the Rust Architecture Skill as guidance for adopting or distributing FamiStudio, clarify F-01 and point directly to the export/driver requirements. Until then, follow the stricter and explicit requirements in `AGENTS.md`, `docs/11-export-specification.md`, `docs/13-development-roadmap.md`, and `docs/17-architecture-decision-records.md`; no adoption is authorized by this audit.

## Remaining limitations

- Direct fetches of six NESdev Wiki pages (pulse, triangle, noise, DMC, DMA, and frame counter) returned HTTP 403. Therefore this audit checked the Skills against the project's cited research and specifications but does **not** claim a fresh, independent page-by-page NESdev verification.
- OpenCode's official Skills page was accessible. The five project Skills appear in the current session's available Skill catalog, and their paths/frontmatter match the documented form. Relevant-versus-irrelevant prompt routing and per-agent permission behavior were not exercised across other configurations.
- No application code was changed and no Rust build or test was run; those are outside this documentation-only audit.
