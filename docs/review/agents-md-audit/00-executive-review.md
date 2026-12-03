# ChipComposer `AGENTS.md` — Executive Review

## Assessment

`AGENTS.md` is well organized and covers the project’s most important agent guardrails: Rust-first development, Audio Core First, GUI isolation, NES hardware provenance, real-time safety, tests, scope control, and the provisional FamiStudio target. Its references resolve to existing documents, and its root location is valid for OpenCode.

One significant status error should be corrected before coding agents rely on it: the eight-crate Cargo workspace is called **approved** even though `docs/06-system-architecture.md` is marked proposed, and the ADR preamble says “Accepted” means recommended by the blueprint for approval. This contradicts AGENTS.md’s own warning not to treat proposals as approvals.

The file is also longer than necessary for persistent instructions, and its “specifications only” repository-state statement is stale/literal-inaccurate now that `AGENTS.md`, audit documents, and an asset are present. These are fixable without changing any sound architecture.

## Findings by severity

| Severity | Count |
|---|---:|
| Critical | 0 |
| High | 1 |
| Medium | 1 |
| Low | 1 |

### Most important findings

- **F-01 — High:** A proposed workspace layout is presented as approved. This could cause agents to create crates or treat a provisional architecture as authorized.
- **F-02 — Medium:** At 225 lines and 2,236 words, the document repeats many details already in the specifications and may consume more persistent context than needed.
- **F-03 — Low:** “The repository contains specifications only” no longer accurately describes the repository contents, though no application source or Cargo workspace is present.

## Readiness

**REVISION REQUIRED.** The document is otherwise useful, but F-01 should be clarified before implementation begins. The correction is a wording/status correction, not an architecture change.

No application source, specification, or `AGENTS.md` file was modified during this audit. Findings and recommendations are in [Detailed Findings](01-detailed-findings.md) and [Recommended Improvements](02-recommended-improvements.md).

