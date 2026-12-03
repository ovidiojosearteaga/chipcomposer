# Skills, Permissions, and Parallelism

## Skill mapping

The five project Skills are knowledge guides, not autonomous owners, authority sources, or automatic context bundles. Their current descriptions and scopes align with the proposal. Each Skill was read and its exact ID loaded in the current session.

| Existing Skill | Appropriate users | Audit assessment |
|---|---|---|
| `chipcomposer-rust-architecture` | Orchestrator for status/change-control routing; Rust Architect for technical boundary review; specialists when an API/dependency/architecture gate applies. | Do not treat the Skill as a substitute for a Rust Architect or human approval. |
| `chipcomposer-nes-apu-hardware` | Hardware Research and Tables; Audio Core when changing APU behavior; QA when interpreting hardware expectations. | Correctly keeps hardware facts separate from emulation, product, driver, and CPU-schedule claims. Preserve uncertainty and source provenance. |
| `chipcomposer-realtime-audio` | Audio Core/Output for callback, queue, snapshot, and device recovery work; Engine and MIDI for actual RT boundaries. | Correctly focuses on callback and ownership constraints, not APU semantics or proof of compliance. |
| `chipcomposer-music-domain` | Domain owner; conditionally Engine, GUI, MIDI, or Export when they change or interpret canonical musical semantics. | Correctly protects headless canonical project truth from GUI, APU, and adapter state. |
| `chipcomposer-audio-verification` | QA for relevant audio/APU/RT/export claims; implementers for evidence requirements on their own task. | Correctly requires trace-before-PCM, provenance, and pass/fail/not-run/blocked reporting; it does not set thresholds or define expected hardware behavior. |

The mappings in `01-agent-responsibility-matrix.md` and `05-opencode-implementation-blueprint.md` are broadly appropriate. Improvements:

- Say explicitly that “required Skill” means the child must be instructed to load it; OpenCode has no native Skills preload field or mandatory task packet schema.
- Keep the Skill `skill` permission allowlist separate from actual Skill loading. A permission allows the Skill; it does not prove that the agent used it.
- Include only exact relevant Skill IDs and source sections in the child prompt. Do not paste whole Skill bodies, hardware tables, API specs, or test matrices into every role prompt.
- Keep supporting references opt-in when the Skill directs or the task needs them; their contents are not automatically loaded.
- Do not let agent prompts paraphrase the Skills into a rival source of authority. `AGENTS.md`, applicable current specifications/ADRs, and correction dispositions remain governing.

The design correctly preserves the three cumulative FamiStudio gates. The current Rust Architecture Skill also explicitly requires technical/architectural evaluation, legal/licensing review, **and** explicit human approval. Older audit reports record earlier wording concerns, but the current Skill and correction history should be used rather than repeating the superseded claim.

## Least privilege: policy intention vs enforceable behavior

The permission matrix has good intent: named write areas, no default commits/pushes/destructive Git actions/package installs, shell approval, explicit Skill IDs, and no recursive child delegation. However, it is not enough to describe path ownership in prompts. OpenCode’s shell tool runs with the host user’s privileges; `edit` restrictions do not block shell side effects. An approved broad shell command can also modify files. The current V2 default base policy allows actions unless rules restrict them; project rules are not active in this repository.

Before implementation:

- Add explicit effective `shell` rules for every profile, typically ask by default with only narrow, reviewed command allowances; do not rely on defaults or the parent profile.
- Add explicit `external_directory` ask/deny policy where external paths are outside the approved task scope.
- Reconcile the Orchestrator’s “no source writes” statement with shell rules. An `edit: deny` rule alone does not enforce read-only behavior.
- Treat saved “allow always” approvals as durable scope changes; inspect them during setup and acceptance.
- Test file edits through edit/write/patch and safe, disposable shell cases. Do not run destructive tests against real repository data.
- Document that grep permissions are expression-scoped, not path-scoped; choose intentionally between broad repository search and denial/alternative workflows.
- Remember that `question` and permission approval experience depends on the client. Use a stop-and-report fallback.

The design’s caveat that these rules are not a complete sandbox is correct. Do not market the scheme as hard filesystem isolation.

## Safe concurrency

**Good candidates for concurrent read-only work:** independent hardware-source checks, review of separate specifications, QA inspection of a stable interface, and distinct evidence research—each with a separate prompt/output and no shared edits.

**Conditional parallel writes:** only when approved contracts and fixtures are frozen, exact paths are disjoint, the owners can independently accept their outputs, permissions are narrow, and either a separate worktree/session location is confirmed before writing or no shared-file race is possible. GUI mocks against a frozen interface can proceed while headless implementation runs elsewhere.

**Serialize by default:** shared APIs, public types, manifests/lockfiles, ADRs/specs/Skills, common fixtures and golden traces, canonical compiler/effect semantics, driver profiles, architecture conflicts, and any work where a requirement is unsettled. Keep Engine/Export strict parity and Domain/GUI semantics under explicit handoff.

Native subagent invocation does not create per-agent worktrees. OpenCode has separate worktree/session-move capabilities, but the move-and-confirm workflow is not automatic and was not validated for a running child. Until a no-write gate and directory check are established, one writer at a time is the correct default.

## Independence and Git

QA should be read-only for production behavior and expected hardware results. It may make narrowly assigned test-harness changes only if it does not solely verify those changes. It may not establish acceptance thresholds, change a golden merely to remove a failure, approve licensing, or grant release approval. No role should stage, commit, push, reset, clean, or discard work by default. Inspect and preserve user/agent changes before reassignment or recovery; the protocol’s “never last writer wins” rule is sound.

“Independent QA agent” does not guarantee independent evidence. A separate profile or model can reduce shared assumptions but is not a test oracle. Use source provenance, actual command output, fixtures, and independent artifact parsers/emulators as required by `docs/12-testing-strategy.md`.
