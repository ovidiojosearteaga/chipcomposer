# ChipComposer — Model Selection and Token Efficiency

**Status:** model policy proposal. Model IDs, availability, pricing, context limits, and provider capabilities are intentionally not fixed here.

## 1. OpenCode capability constraints

OpenCode v2.4.3 and the current V2 docs support a `model` reference on an agent definition, including a catalog-supported variant such as `provider/model#variant`. If a subagent has no configured model, it inherits its parent session model. The native `subagent` invocation accepts an agent ID, description, and prompt; it has no documented per-call model override.

Consequences:

- Agent-level model assignment is static until configuration changes. There is no native task-aware model router in the agent profile.
- A model omitted from a subagent inherits the primary's model, which is simple but may use an unnecessarily strong model for routine work.
- Use only IDs and variants shown by the current `/models` selector or `opencode models` for the target project. The installed model list is a point-in-time inventory, not a policy.
- Current V2 agent configuration does **not** support per-agent `temperature`. The current agent docs warn that `request.body`/headers overlays are preserved but not sent by the session runner. Do not depend on either to set temperature.
- Model variants/reasoning effort may be available only for some model/provider combinations. Verify the selected model's current catalog metadata; never guess a `#high`, `#low`, or reasoning option.

The machine inspected on 2026-12-03 reports OpenCode v2.4.3 and multiple currently enabled catalog entries under `opencode-go` and `opencode`. No prices, comparative quality guarantees, or permanent availability are inferred.

## 2. Workload tiers

| Workload | Capability needed | High-reasoning model justified? | Cost-efficient default |
|---|---|---:|---|
| Architecture/orchestration, contract graph, approval analysis | Long-context synthesis, status reasoning, conservative uncertainty handling, strong tool use | **Yes** for cross-layer changes, conflicts, and approval packets | Use the primary's stronger available model for analysis; keep prompts limited to relevant docs |
| NES APU research, DMC timing, hardware claims | Technical source comparison, exact scoping, evidence/citation discipline | **Yes** for ambiguous/revision-sensitive claims; routine table lookups can use a capable lower tier plus source verification | Hardware specialist uses a strong reasoning tier when reconciling sources; tests/reference evidence decide claims |
| Audio Core/RT implementation | Reliable Rust/tool use, ownership/concurrency reasoning, bounded-work reasoning | Medium/high for callback/resource lifetime or APU behavior; not necessarily for local mechanical changes | Standard capable coding model for scoped tasks; escalate if RT ownership or behavior is unclear |
| Sequencer/compiler implementation | Strong cross-boundary semantics, timing, deterministic behavior, API discipline | **Often** for effects, timing, seek, and driver parity | Use a coding-capable model with enough context for the relevant domain/API; avoid loading all specs |
| Music Domain implementation | Invariant/API reasoning, migration safety, Rust tests | Medium; high for format migration or transactional invariants | Lower-cost capable coding model for bounded entity/command changes |
| GUI implementation | Rust GUI/tool competence, interaction interpretation, accessibility awareness | Usually not for routine layout; medium for keyboard/accessibility and view-model boundaries | Lower-cost coding model; validate with UI tests and manual native accessibility checks |
| MIDI adapter | Queue/callback/cardinality, timestamp and lifecycle reasoning | Medium/high for clock mapping, queue ownership, disconnect/recovery | Lower-cost coding model for a stable interface; escalate timing policy decisions |
| Export/driver mapping | ABI/format reasoning, provenance and loss policy, target parity | **Yes** for target runtime, manifests, strict compatibility, licensing gate analysis | Strong reasoning for mapping/evidence; low-cost model may implement a fully approved local encoder |
| Routine refactor/docs | Local context, precise edits, following existing style | No | Lower-cost model or primary model if no separately configured profile |
| Test execution / deterministic verification | Accurate command selection, raw evidence capture, correct status reporting | Model choice is secondary | Use tool execution and independent checks; model must never fabricate evidence |
| Independent code review | Strong bug finding and contract reading; distinct from implementation authority | Medium/high for cross-boundary or safety-critical review | Use a different capable model/profile where convenient, but independence of evidence matters more than model identity |

## 3. Role-level selection policy

The policy is capability-based, not an ID assignment:

- **Orchestrator:** strongest available reasoning/coding profile appropriate to task complexity. Do not use the highest tier to reproduce routine status summaries.
- **NES APU Specialist:** source-grounded reasoning and enough context to compare hardware research and audit dispositions. Escalate when references conflict or CPU revision scope is in question.
- **Audio Core Developer:** Rust/tool competence by default; stronger reasoning profile for callback ownership, cycle-level APU semantics, DMC reader timing, or candidate-library evaluation.
- **Sequencer/Engine Developer:** coding-capable default; stronger reasoning for canonical semantics, deterministic timing, effect descriptors, seek, or direct/export parity.
- **Music Domain Developer:** coding-capable default; stronger reasoning for schema/transaction/migration changes.
- **GUI Developer:** economical coding profile for local views; stronger reasoning where keyboard layout, accessibility, virtualized canvases, or a provisional GUI architecture choice is involved.
- **MIDI Integration Developer:** coding profile for bounded adapter work; stronger reasoning for cross-clock timestamps, queue cardinality, hot-plug and recovery.
- **Export/Driver Developer:** stronger reasoning for ABI, target data mapping, strict loss semantics, provenance, and FamiStudio gates; normal coding profile only after required approvals and stable interfaces.
- **QA & Verification:** capable review model, preferably distinct from implementation where affordable; actual test output, primary references, and independent artifact parsers/emulators are the evidence.

Do not configure an exact model for each role until the owner checks the current project catalog and provider access. A role without an explicit model inherits the selected primary model, so a deliberate implementation-time choice is needed if cost separation matters.

## 4. Escalation and de-escalation

Escalate to a stronger reasoning profile or human review when:

- the task crosses crate/API boundaries or changes shared semantics;
- a hardware source, implementation, test ROM, and independent emulator disagree;
- a claim concerns DMC fetch availability, DMA arbitration, CPU-visible behavior, or a specific revision;
- the audio callback's allocation, destruction, queue capacity, or boundedness is unclear;
- a serialized format/migration could lose unknown data;
- Strict Target / driver/export parity or a licensing/provenance claim is at stake;
- a subagent returns unsupported assumptions, missing evidence, or an unexplained broad change.

De-escalate when the work is deterministic and local (formatting, mechanical refactor, simple documentation edit, test command execution) and acceptance is machine-checkable. If a specialist cannot resolve a question, do not solve it by “thinking harder” alone; request the relevant human decision or objective evidence.

Native limitations and compatible alternative:

- Per-call model escalation of an already launched subagent is not exposed by the documented subagent call. The Orchestrator can stop/close that work, ask the user to select a stronger profile/session, or use a separately configured profile if one is later approved. Do not create parallel “cheap/deep” duplicate agents by default.
- For consistent independent review, use a QA profile configured to a model available at implementation time, or have the user choose a different model for a separate review session. A different model is not a substitute for test evidence.

## 5. Token and context policy

1. **Keep `AGENTS.md` global and authoritative.** Avoid pasting it into every child prompt; include the governing file path and summarize the constraints that directly matter to the assignment.
2. **Read by task scope.** Use `docs/README.md` to route; include exact specs and sections, not all nineteen numbered documents by default.
3. **Load Skills on demand.** Send exact Skill IDs to the child task. Full bodies are loaded via OpenCode's Skill tool; references are read only when the Skill directs or the task needs them.
4. **Don't duplicate reference knowledge.** Hardware tables remain in `docs/01`; canonical types/API contracts in `docs/07`, `docs/08`, `docs/16`; callback details in `docs/04`, `docs/06`, `docs/09`; test gates in `docs/12`; driver license/profile facts in `docs/11`, `docs/13`, `docs/17`, and `docs/15`.
5. **Provide a concise handoff packet.** Include relevant source paths, current status/gates, permitted files, acceptance checks, and non-goals. Do not rely on implicit parent context.
6. **Return structured evidence.** Prefer changed paths and commands/results over a long prose transcript. Preserve exact discrepancies and approval questions.
7. **Use deterministic tools for deterministic questions.** `cargo fmt`, tests, diff checks, fixture hashes, independent parsers, and fixed ROM/reference invocations reduce model deliberation and establish reproducibility. Models cannot certify unrun tests.
8. **Avoid redundant agents.** One specialist owns implementation; QA reviews independently. Parallelize read-only research when it reduces latency; do not ask several models to implement the same patch as a substitute for file ownership.
9. **Bound follow-ups.** Ask for a missing requirement, source locator, test result, or path—not a full rewrite of prior work.

These policies align with the existing Skills' on-demand model and the Skills token audit, which found that descriptions are discovered without loading every body and supporting references are not automatic.

## 6. Model policy maintenance

When agent definitions are eventually implemented:

1. Inspect `opencode models` in the project environment and confirm tool support, context, reasoning variants, availability, and provider constraints.
2. Select either static per-role models or inheritance intentionally; record the reason, not a price claim.
3. Use a provider/model/variant only when the current catalog exposes it. Avoid provider-specific `request` settings until verified in actual requests.
4. Recheck availability periodically and before moving/committing configuration. Update model selection independently of agent responsibility text.
5. Do not commit credentials, provider secrets, global configuration, or pricing assumptions.
