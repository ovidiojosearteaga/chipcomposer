# ChipComposer `AGENTS.md` — Recommended Improvements

No changes to `AGENTS.md` are made by this audit. Apply changes only with the project owner’s authorization.

## Mandatory correction

### Clarify approval status of the workspace

Replace the §C sentence:

> Use the approved Cargo workspace structure from `docs/06-system-architecture.md` …

with wording such as:

> The proposed workspace layout is documented in `docs/06-system-architecture.md`. No Cargo workspace currently exists. Inspect the repository and follow the layout only after its approval; do not create or freeze crates merely because they appear in this proposal.

Replace §B rule 1 with:

> The numbered specifications are the current written baseline. Their status labels, ADR status definitions, explicit approval, and stated gates determine which decisions are binding. Proposals, provisional choices, and open questions are not approved by being documented.

This keeps the architecture intact while making its approval state unambiguous. ADR-002 can remain as written; its preamble already explains what “Accepted” means in this planning set.

## Recommended improvement

### Correct the repository-state note

Replace §A’s current-state bullet with:

> **Implementation state at last inspection:** no Cargo workspace, Rust source, or CI configuration was present. The repository includes project specifications, audit documents, a README, `AGENTS.md`, and a visual asset. Re-check the tree before relying on this snapshot.

This records the useful fact without claiming that the repository contains nothing but specifications.

## Optional token reduction

Keep all required sections and permanent rules, but shorten material that repeats detailed specifications:

- In §E, retain the “hardware truth / uncertainty / source-layer” rules and the critical gotchas (inverted pulse duty 3, no triangle volume); link the full APU test matrix to `docs/01-hardware-research.md` and `docs/12-testing-strategy.md`.
- In §F, retain callback prohibitions, bounded queues, preallocation, off-RT reclamation, canonical mono frames, and device recovery. Avoid restating every operational detail in `docs/06-system-architecture.md` and `docs/09-audio-engine-specification.md`.
- In §H, retain test categories and the requirement to report executed, failed, and skipped tests; link specific test cases to `docs/12-testing-strategy.md`.
- In §G, keep only project-specific Rust constraints. Generic advice can be condensed if it does not affect a recurring project risk.
- Keep §B’s source-of-truth index; it is useful navigation rather than wasted duplication.

Do not remove the Rust requirement, GUI isolation, real-time safety rules, rejected/provisional-decision guardrails, specification-change authorization, or explicit test reporting merely to reduce size.
