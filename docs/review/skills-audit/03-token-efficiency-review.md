# Token-Efficiency Review

**Audit date:** 2026-12-03

## Context size observed

Word counts from the audited files:

| File | Words |
|---|---:|
| `chipcomposer-rust-architecture/SKILL.md` | 893 |
| `chipcomposer-nes-apu-hardware/SKILL.md` | 807 |
| `chipcomposer-music-domain/SKILL.md` | 926 |
| `chipcomposer-realtime-audio/SKILL.md` | 966 |
| `chipcomposer-audio-verification/SKILL.md` | 984 |
| **All five Skill bodies** | **4,576** |
| `hardware-source-map.md` | 317 |
| `rt-review-checklist.md` | 415 |
| `verification-evidence-template.md` | 347 |
| **All eight files** | **5,655** |

These are file word counts, not tokenizer token counts. OpenCode advertises a Skill's ID, name, and description; the body is loaded on demand, and referenced file contents are not automatically loaded. Thus the relevant routine cost is ordinarily one Skill body, not all five bodies plus all three references.

## Duplication analysis

### Duplication with `AGENTS.md`

- **Rust Architecture** repeats the mandatory Rust/headless constraints, status discipline, dependency review, and escalation behavior already expressed in `AGENTS.md` §§B-D, G, and J. Most repetition is useful as a concise reminder for architecture tasks, but some approval/status steps recur in both its mandatory rules and workflow.
- **NES APU Hardware** repeats high-risk examples summarized in `AGENTS.md §E` and expanded in `docs/01-hardware-research.md`. The shorter examples are task-relevant and help discovery; the source map avoids repeating full tables.
- **Music Domain** repeats headless/core-boundary principles from `AGENTS.md §D`, while adding domain-specific event, pattern, migration, and validation consequences.
- **Real-Time Audio** has the largest direct overlap with `AGENTS.md §F`: callback prohibitions, preallocation, off-callback reclamation, mono-frame units, and device-recovery policy appear in both. Its more detailed ownership lifecycle and review procedure add real value, but the universal prohibition list is the clearest trim opportunity.
- **Audio Verification** repeats test honesty from `AGENTS.md §H` and evidence categories from `docs/12-testing-strategy.md`. The template and separation of claims make this useful rather than a second full test plan.

### Duplication among Skills

- Hardware and Verification both say “traces before PCM” and caution against emulator PCM as hardware truth. This is appropriate cross-boundary reinforcement: Hardware establishes the expected behavior; Verification defines the evidence sequence. F-02 concerns one authority phrase, not the duplication itself.
- Real-Time Audio and Verification both mention allocation, bounded queues, variable callbacks, deadlines, and recovery. Their roles differ: RT describes the constraints; Verification describes the evidence to demonstrate them.
- Rust Architecture appears as a handoff from the other Skills. The repetitions are small routing cues, not copied architecture sections.
- The references are intentionally separate: topic navigation, review checklist, and evidence template. None copies a complete specification or adds an independent acceptance threshold.

## Efficiency assessment

**Good for on-demand use; moderate but justified if all five are loaded together.** Each body is approximately 800–1,000 words and task-oriented. The repository has no unconditional instruction to load the entire set. Each description is specific enough to avoid treating every Rust change as a reason to load all five, and the design emphasizes conditional handoffs.

The combined count does not itself indicate excessive context: specialized work such as an APU feature with real-time effects and parity testing may legitimately need multiple perspectives. Conversely, an ordinary UI color change or a local Rust edit should need none.

## Specific optimization recommendations

These are optional, not additional blocking findings:

1. **Trim repeated universal callback prohibitions** in `chipcomposer-realtime-audio/SKILL.md:31-38`. Keep the task-specific ownership, command-budget, frame-unit, reconfiguration, and escalation guidance; point to `AGENTS.md §F` for the global prohibition list. Do not remove lifecycle checks.
2. **Consolidate status-check repetition** in Rust Architecture (`32-45`) into a single concise “status and approval” procedure, while retaining the important check of the ADR preamble, owner approval evidence, roadmap, risks, and gates.
3. **Keep the hardware reminders short.** The current `hardware-source-map.md` already offers the right token-efficient pattern: exact topic-to-source navigation and uncertainty locations rather than copied hardware tables.
4. **Do not preload supporting references.** Continue loading the RT checklist, source map, and evidence template only when the corresponding task needs them.
5. **Do not reduce source-led safeguards to optimize tokens.** In particular, keep the exact scoping/uncertainty checks and trace-before-PCM rule even if wording is shortened.

No token-efficiency defect independently blocks use of the Skills. Apply optional trimming only in an authorized revision and verify that the authoritative documents remain the source of truth.
