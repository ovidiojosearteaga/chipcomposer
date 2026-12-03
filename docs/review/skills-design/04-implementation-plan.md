# ChipComposer — Skills Implementation Plan

**Status:** future implementation plan. This design phase creates only the five documents in this directory; it does not create Skills or agents.

## 1. Preconditions

Before creating project Skills:

1. Obtain the project owner's approval to implement this Skill design. The docs are proposals and review findings, not approval on their own.
2. Recheck `AGENTS.md`, the latest status of relevant specifications and ADRs, and repository contents. In particular, verify whether architecture/contract approval has changed; do not use old findings as current truth without checking.
3. Re-read the current official [OpenCode Skills documentation](https://opencode.ai/docs/skills/) for directory discovery, metadata, permissions, reference handling, and duplicate-ID precedence.
4. Inspect the active repository's project/ancestor OpenCode configuration and discovered Skill sources. At this review, project-local OpenCode configuration and Skills were absent; the user's global config only declared the schema and no global Skill source directories were found. This is a point-in-time observation, not a guarantee about future environments.
5. Confirm the five final IDs and role mapping. Check for duplicate IDs in all active sources because project-level precedence can intentionally or accidentally override another Skill.

No new dependency, tooling, skill catalog, remote source, agent, script, or OpenCode configuration is required for these local Skills.

## 2. Recommended creation order

Implement one Skill at a time, in this order:

1. **`chipcomposer-rust-architecture`** — establishes status, contract-change, and boundary guardrails needed by the other Skills. Include the current uncertainty around formal approval; do not convert the architecture proposal into a rule.
2. **`chipcomposer-nes-apu-hardware`** — add its source map after verifying every section and source link against current `docs/01-hardware-research.md`.
3. **`chipcomposer-music-domain`** — write directly against current `docs/07`, `docs/08`, `docs/10`, and `docs/16`; no copied schema reference.
4. **`chipcomposer-realtime-audio`** — add its review checklist after checking current NFR, architecture, engine, and API contracts.
5. **`chipcomposer-audio-verification`** — align its evidence template to current gates, test corpus, target status, and measurement policy after the other scopes are stable.

This order is organizational only. It does not imply dependencies in OpenCode or authorization to implement the corresponding product architecture.

## 3. Per-Skill implementation steps

For each ID:

1. Create `.opencode/skills/<id>/SKILL.md`; use a path-derived ID that exactly matches the proposed lowercase kebab-case folder.
2. Use YAML frontmatter with `name` and a one- or two-sentence `description` that identifies triggers and distinguishes the Skill from adjacent Skills. Do not set `opencode/autoinvoke: false` or `disable-model-invocation: true`.
3. Keep the body task-oriented: scope, non-scope, sequence, pitfalls, validation/reporting, escalation, and direct links. Maintain root `AGENTS.md` as global guidance; avoid restating its hard rules except as short reminders necessary to prevent an unsafe misunderstanding.
4. Add only the supporting file specified in `02-skill-content-specifications.md`, if it provides real repeated-task value. Keep referenced documents authoritative and cross-check links.
5. Do not add scripts. These are reasoning/reference Skills, not executable workflows.
6. Review the content with the corresponding owner role from `docs/14-agent-work-breakdown.md`; seek architect review for boundaries/status and QA/hardware review for factual or test claims.

If an authoritative document is changed later, update the Skill's links/checklist only as needed and preserve status and traceability. Do not treat Skills as an independent source that can silently diverge.

## 4. Validation gates

### Structural and metadata validation

- Exactly one `SKILL.md` exists in each proposed skill directory; expected directory and file names are correct.
- YAML frontmatter parses and includes `name` and `description`; description is nonempty and discovery-oriented.
- IDs are exact, lowercase kebab case, path-aligned, unique in all currently active OpenCode Skill sources, and within official recommended bounds.
- Supporting file references resolve relative to the Skill directory. No empty references, dead links, copied spec tables, or unrelated files.
- The project remains free of specialized agent definitions, third-party instructions, unrelated OpenCode configuration, and application source changes.

### Content/consistency validation

- Compare the root AGENTS rules and every referenced spec/ADR status; preserve mandatory Rust, headless component boundaries, hardware provenance, RT safety, deterministic verification, specification-first work, and explicit gate checking.
- Verify that the FamiStudio target is still described as provisional, with technical parity/provenance and human licensing gates intact.
- Confirm each Skill has one clear owner, non-scope, discovery trigger, useful procedure, pitfalls, and validation/reporting guidance.
- Confirm references direct agents to authoritative docs rather than restating them.
- Confirm the agent mapping matches the current approved/proposed ownership record and does not imply agent creation.
- Check whether any skill permissions are restrictive for the intended agents; adjust only with explicit scope review.

### Runtime discovery/loading validation

- In OpenCode, verify each exact ID is discoverable in the project and can be loaded explicitly by its ID.
- Confirm the selected agent's Skill permissions permit its intended Skill.
- Exercise representative prompts for each description: relevant prompts should expose the right Skill, while unrelated routine tasks should not load every Skill.
- Confirm references are not auto-loaded and can be read from the advertised Skill base directory when explicitly requested.
- Check for source-precedence collisions using the active OpenCode environment; ensure the project definition loaded is the intended one.

Do not invent an OpenCode CLI validation command if the installed version does not document one; use the current runtime's supported Skill discovery and loading path.

## 5. Documentation and maintenance

- Keep the five design documents as review records. Do not copy their complete prose into the future Skills.
- Keep each Skill short enough to work as a task aid. A supporting file should earn its extra context by serving a repeatable procedure, not by mirroring a specification.
- Revisit Skills when `AGENTS.md`, referenced contracts, ADR status, hardware research, or testing gates change. Record consequential changes in the relevant review/design process rather than silently making a Skill a policy source.
- Remove or revise a Skill only after checking in-repository usage and active ID collisions; do not leave duplicate IDs or stale overlays.

## 6. Completion criteria for a future implementation task

The Skills implementation can be reported complete only when all five approved Skills and justified supporting references exist, pass structural/status/scope review, load by exact ID in OpenCode with appropriate permissions, have representative relevant and irrelevant discovery checks, and contain no unsupported decisions. Report the exact files, validation performed, issues not tested, and any remaining project decisions. No Rust build/test command is relevant to Skills-only work.
