# Token-Efficiency Review

## Scope and measured size

The five Skill bodies contain approximately **4,576 words** in total. Their three supporting references add approximately **1,079 words**, for roughly **5,655 words** across the Skill set and references. Individual Skill bodies are approximately 807–984 words.

This is not persistent per-prompt context in the documented OpenCode model: discovery exposes ID/name/description, and an agent loads a relevant Skill body on demand. Supporting-file contents are not loaded automatically. The Skills repeatedly say to load only the specialties needed and direct agents to a reference file only for a task that benefits from it.

## Redundancy analysis

### Intentional and useful repetition

- Hardware facts are summarized in the Hardware Skill and detailed in `docs/01-hardware-research.md`. The short reminders for inverted pulse duty, triangle held DAC, pulse-specific sweep, conditional DMC deltas, and DMA timing are high-risk checks, not a replacement hardware manual.
- The Real-Time Skill, checklist, and `AGENTS.md` repeat callback prohibitions and off-RT ownership constraints. The checklist is a practical code-review aid; the Skill is loaded selectively, and `AGENTS.md` remains the global rule source.
- Verification repeats trace-before-PCM and reproducibility cautions already present in the test specification. These are central to an evidence report and reduce the chance of a misleading accuracy claim.
- Domain and Architecture both state that the core/domain are GUI-independent. They apply the same guardrail to separate task triggers: stored musical semantics versus cross-module boundaries.
- The verification template repeats some workflow fields, but provides a usable per-claim record for provenance, expected/observed behavior, result state, and outstanding evidence.

### Compressible repetition

- Within several Skill bodies, “Technical knowledge,” “Mandatory rules,” “Workflow,” “Common mistakes,” and “Validation criteria” restate the same constraints. The RT Skill is the clearest example: callback prohibitions and destruction ownership recur in the technical baseline, mandatory rules, workflow, and common mistakes.
- Some common-mistake bullets are direct inversions of mandatory rules. Removing exact duplicates or combining the reminder with the check it protects could shorten loaded bodies without weakening the contract.
- Several Skills repeat broad source-status language. A short common reminder to follow `AGENTS.md` plus targeted links to status/gate sections would be more efficient than repeating equivalent explanations.

These are optimization opportunities, not defects. Do not remove the callback hard stops, FamiStudio approval safeguards, evidence provenance requirements, or hardware uncertainty notes merely to reduce tokens.

## Context-loading efficiency

- **Good:** all five Skills have distinct discovery descriptions and task triggers.
- **Good:** the set avoids copying full hardware tables, public APIs, project schemas, or entire test matrices.
- **Good:** the three supporting references are justified, task-specific aids rather than automatic context.
- **Good:** no default instruction says to load all five; cross-skill loading is conditional.
- **Good:** no separate generic Rust, GUI, export, MIDI, or driver Skill is required for the demonstrated scenarios.
- **Minor gap:** FamiStudio evaluation should point directly to `docs/11-export-specification.md`; this improves task routing as well as the F-01 safeguard.

## Concrete, non-blocking optimization opportunities

1. Consolidate duplicate RT “must not” and “common mistakes” bullets while keeping the full callback contract in `AGENTS.md` and the review aid.
2. Keep the hardware Skill's short high-risk list, but avoid restating any additional table or behavior details already authoritative in `docs/01`.
3. Keep the evidence template as a reference and avoid loading it for routine tests that do not need a reusable evidence record.
4. Add targeted section links for cross-cutting tasks instead of asking agents to load several entire specifications where the relevant section is known.
5. Add the direct export-specification route required by F-01; do not duplicate its license language or attempt to interpret it inside the Skill.

## Conclusion

Token efficiency is **acceptable** for a task-loaded Skill set. There is modest internal repetition, but most repetition is safety- or evidence-oriented and appears only after an agent loads a relevant Skill. No change is recommended solely for brevity; preserve the constraints and improve only exact duplicates and navigation.
