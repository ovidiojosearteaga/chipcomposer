# ChipComposer — Agent Skills Architecture

**Status:** design proposal only. No Skills, agents, OpenCode project configuration, source code, specifications, or ADRs are created or changed by this proposal.

## 1. Recommendation

Create **five narrowly scoped project Skills** under `.opencode/skills/`. Keep permanent project-wide constraints in the root `AGENTS.md`; keep hardware facts, contracts, architecture, and release gates in their existing authoritative documents. Skills should provide task-specific reading and review procedures, not become a second copy of the specifications.

Use the `chipcomposer-` prefix in all IDs. This is slightly longer than the initial candidate names, but makes the Skills easier to identify and less likely to collide with unrelated global or third-party Skills. IDs are derived from directory paths, not from the frontmatter `name`.

| Proposed ID | Display name | Primary responsibility |
|---|---|---|
| `chipcomposer-nes-apu-hardware` | ChipComposer NES APU Hardware | Research-backed interpretation of base-APU facts, provenance, region differences, and uncertainty. |
| `chipcomposer-realtime-audio` | ChipComposer Real-Time Audio | Callback safety, bounded work, ownership handoff, device adaptation, and RT review. |
| `chipcomposer-rust-architecture` | ChipComposer Rust Architecture | Rust boundaries, status-aware decision handling, contract changes, and dependency review. |
| `chipcomposer-music-domain` | ChipComposer Music Domain | Canonical musical data, commands, invariants, validation layers, persistence, and domain tests. |
| `chipcomposer-audio-verification` | ChipComposer Audio Verification | Deterministic evidence and layered tests for hardware traces, rendering, engine behavior, RT, and target parity. |

The candidate names are therefore retained or refined, not expanded with a separate generic Rust-coding, driver, GUI, MIDI, or export Skill. Those concerns either belong to an existing specialist or are covered by the focused procedures above when they cross these boundaries.

## 2. Source and decision-status findings

Inspection covered the current root `AGENTS.md`; the docs index; relevant product, hardware, functional, NFR, UX, architecture, domain, format, audio, validation, export, testing, roadmap, work-breakdown, risk, API, technology, and ADR documents; the specification change log; historical architecture reviews; the controlled `AGENTS.md` audit and its disposition; and OpenCode configuration/Skill locations.

Important status interpretation:

- `AGENTS.md` is the current project-wide agent instruction and explicitly says the numbered documents are a written baseline, **not blanket approval**.
- The architecture specification labels itself **proposed**. The ADR preamble says **Accepted** means recommended by the blueprint for approval. The revision audit records that owner approval of the workspace is not recorded in the repository. Treating every “Accepted” ADR as formally approved would contradict those statements.
- Requirements, contracts, roadmaps, and specifications carry proposed or gated statuses. Their normative language informs design, but does not erase their stated approval gates.
- `docs/review/00`–`09` are historical pre-correction reviews. Use `docs/review/10-specification-change-log.md` for dispositions; do not turn rejected or un-applied suggestions into Skill rules.
- The driver decision is particularly constrained: FamiStudio Sound Engine 4.5.4 at the pinned commit is a **provisional candidate**, not an approved production driver. Compiler mapping, parity, provenance, profile, and human license/notice gates remain open.

Accordingly, these Skills may enforce the explicit permanent rules in `AGENTS.md`—including Rust as the desktop implementation language and GUI independence of core/domain—but must tell agents to read status labels, gates, `docs/17-architecture-decision-records.md`, and `docs/15-risks-and-open-questions.md` before treating a proposed detail as binding. A Skill cannot approve a crate layout, dependency, accuracy profile, target driver, license, or platform choice.

## 3. Separation of policy, specialized procedure, and reference

| Layer | Contents | Persistence/loading |
|---|---|---|
| Root `AGENTS.md` | Rules that apply to nearly every task: Rust-first, headless architecture, RT hard stops, status-aware decision making, contract discipline, scope control, and honest test reporting. | Always available as project instructions; do not move these guardrails into optional Skills. |
| Skill `SKILL.md` | Short discovery description, task triggers, a repeatable workflow, escalation points, common mistakes, and authoritative document links. | OpenCode advertises the Skill's ID/name/description; the model loads the body on demand when relevant. |
| Skill `references/` | Small navigation aids, review checklists, or reusable evidence templates that are too detailed for the Skill body. | Not loaded automatically; the Skill directs the agent to read the relevant file only when needed. |
| `docs/` specifications and ADRs | Authoritative project facts, requirements, data/API contracts, alternatives, status, and acceptance gates. | Read the applicable source document for the current task; a Skill summary never supersedes it. |

Skills do not implement a dependency graph. Cross-Skill relationships in this design are conceptual: the Skill body may recommend loading another Skill for a distinct concern, but agents should load only the needed Skills rather than chaining all five by default.

## 4. Proposed project-local directory structure

```text
.opencode/
└── skills/
    ├── chipcomposer-nes-apu-hardware/
    │   ├── SKILL.md
    │   └── references/
    │       └── hardware-source-map.md
    ├── chipcomposer-realtime-audio/
    │   ├── SKILL.md
    │   └── references/
    │       └── rt-review-checklist.md
    ├── chipcomposer-rust-architecture/
    │   └── SKILL.md
    ├── chipcomposer-music-domain/
    │   └── SKILL.md
    └── chipcomposer-audio-verification/
        ├── SKILL.md
        └── references/
            └── verification-evidence-template.md
```

The two Skills without `references/` should link directly to the existing domain/API/architecture documents. Do not create empty reference directories, scripts, templates unrelated to the scoped procedures, or copied versions of full specifications.

## 5. OpenCode compatibility

The current official [OpenCode Skills documentation](https://opencode.ai/docs/skills/) was checked on **2026-12-03**. It supports the proposed `.opencode/skills/<skill-id>/SKILL.md` project-local directory form and recommends the directory form when a Skill has supporting files.

Implementation must follow these behavior details:

- Each folder containing `SKILL.md` is one Skill. The path-derived ID is exact and case-sensitive; the directory name determines it. Use lowercase kebab case and keep IDs aligned with directory names.
- Use YAML frontmatter with a human-readable `name` and a concise, task-oriented `description`. The fields are optional to the runtime, but a description is required for model discovery. Keep descriptions specific enough to distinguish neighboring Skills.
- Do not set `metadata.opencode/autoinvoke: false` or `disable-model-invocation: true`: these Skills should be available for discovery. This does **not** mean their full bodies are always loaded.
- OpenCode advertises the ID, name, and description; the Skill body is added only when the agent loads it through the Skill tool (or a user invokes it, e.g. `@chipcomposer-nes-apu-hardware`).
- Supporting reference file contents are not loaded automatically. Use relative paths from the Skill directory and direct agents to inspect only the relevant reference.
- A selected agent's Skill permission can prevent discovery/loading. Verify existing permissions during implementation; do not solve this by adding broad permissions without review.
- OpenCode resolves duplicate IDs by source precedence and later definitions can override earlier ones. The project prefix reduces collisions but does not replace checking discovered global, compatibility, ancestor, and configured sources.
- No project-local `opencode.json`/`opencode.jsonc`, Skills, or agent definitions were found. The user's `~/.config/opencode/opencode.jsonc` contains only the schema declaration and has no configured Skill sources; user-level `.claude/skills`, `.agents/skills`, and OpenCode Skills/agent directories were absent at inspection. No configuration change is needed for the proposed default project-local source.

## 6. Unresolved decisions that constrain the design

The Skill set itself does not depend on resolving the following. Skill content must preserve their unresolved status and avoid prescribing one answer:

1. Formal owner approval of the proposed workspace/crate boundaries and broader specifications/ADRs.
2. APU implementation choice and accuracy profile; TetaNES remains a candidate behind an application-owned contract.
3. GUI framework and its Phase 0 spike; egui/eframe remains provisional.
4. FamiStudio 4.5.4 driver profile, compiler/parity results, binary provenance, and human license/notice approval.
5. ChipComposer's own license and any third-party redistribution decisions.
6. Reference platforms/devices, accuracy exceptions, performance/latency budgets, MIDI timing policy, custom timing scope, hardware access, release distribution, and non-strict executable export policy.

For unresolved or contradictory source requirements, Skills must point to the exact documents and request a decision; they must not invent a local policy to make work appear unblocked.

## 7. Expected efficiency

- The full specification set is not injected into every task. A concise description advertises each Skill, and only the relevant body is loaded.
- Large technical tables stay in their approved specification; the hardware source map is navigation, not a second hardware manual.
- RT details are presented as a task checklist, while precise contracts remain in `docs/04`, `docs/06`, `docs/09`, and `docs/16`.
- The domain Skill adds no duplicate schema reference; it routes agents to the canonical domain, project-format, and API documents.
- The verification template standardizes evidence without pasting the whole test matrix into routine prompts.
- GUI, MIDI, export, and general Rust tasks do not pay the token cost of irrelevant APU or RT detail.

## 8. Final assessment

1. **Recommended number:** five Skills.
2. **Final IDs:** `chipcomposer-nes-apu-hardware`, `chipcomposer-realtime-audio`, `chipcomposer-rust-architecture`, `chipcomposer-music-domain`, and `chipcomposer-audio-verification`.
3. **Candidate disposition:** retain the hardware, real-time, Rust-architecture, and music-domain candidates with clearer boundaries and project-prefixed IDs; rename/refocus `audio-testing` as `audio-verification` to emphasize reproducible evidence, not generic QA or ownership of all tests. Do not add a generic Skill for every crate or agent role.
4. **Overlap control:** Hardware owns claims about the chip; domain owns canonical musical semantics; RT owns callback/resource constraints; Rust architecture owns boundaries and decision process; verification owns how evidence is generated and reported. Explicit handoffs are specified in `01-skill-responsibility-matrix.md`.
5. **Unresolved decisions:** use the list in §6 and preserve all current provisional/gated status, especially the target 6502 driver.
6. **Context benefits:** task-triggered bodies, selective references, and no copied specifications reduce irrelevant persistent context while retaining global hard rules in `AGENTS.md`.
7. **Recommended order:** implement and validate architecture/status guidance first, then hardware and domain guidance, then RT guidance, and verification last after its test/evidence interface is aligned with all four. The detailed implementation plan is in `04-implementation-plan.md`.
