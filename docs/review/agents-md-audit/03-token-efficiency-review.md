# ChipComposer `AGENTS.md` — Token Efficiency Review

## Current size

Measured with `wc`:

- **225 lines**
- **2,236 words**
- **17,299 bytes**
- **Estimated 3,500–4,300 model tokens** (rough character/word-based estimate; no model tokenizer was run)

The size is not excessive for a project-wide policy file, but it is at the high end for instructions injected into routine coding sessions. It can be reduced without losing project-specific safeguards.

## Redundancy and persistence cost

`AGENTS.md` already does the important work of pointing to the controlling documents. The following material then repeats details those references cover:

- **APU details (§E):** precise channel-by-channel facts and limitations belong primarily in `docs/01-hardware-research.md`; keep only the agent-facing “do not invent hardware behavior; preserve provenance and uncertainty” rules and a few error-prone examples.
- **Callback rules (§F):** the long prohibition list overlaps `docs/04-non-functional-requirements.md` and `docs/06-system-architecture.md`. Keep a short hard-stop list and reference the full callback contract.
- **Test matrix (§H):** test categories overlap `docs/12-testing-strategy.md`. Keep the expectation to run relevant tests and report exact outcomes; link the detailed matrix.
- **Completion rules (§M) and workflow (§J):** these partly restate each other. They can be combined or shortened.
- **Driver details (§K):** retain the provisional status, exact pin, and “do not claim compatibility” gate. Keep detailed capabilities/ABI/licensing in `docs/11-export-specification.md`, `docs/15-risks-and-open-questions.md`, and `docs/17-architecture-decision-records.md`.

## Content that should remain in AGENTS.md

These are high-value, frequently applicable constraints and should not be moved entirely to optional Skills:

- Rust is mandatory for desktop/application code.
- Audio Core and Music Domain do not depend on GUI.
- No APU emulation or domain rules in GUI.
- No blocking, allocation, I/O, logging, GUI work, or unbounded processing in the audio callback.
- Do not promote proposed/provisional decisions to approved status.
- Do not change specifications or contracts without authorization.
- Report tests actually run and outstanding verification honestly.
- FamiStudio is provisional; strict export and compatibility claims are gated.

## Skills vs specifications

- Keep stable project-wide policy in `AGENTS.md`.
- Keep authoritative hardware behavior, APIs, architecture, and test requirements in the numbered specifications.
- Put repeatable specialized procedures (for example, running a future APU ROM corpus or preparing an NSF verification matrix) in a project Skill only if such a Skill is actually created and maintained. No project Skills currently exist, so do not make current tasks depend on one.
- Avoid copying entire test commands or long hardware tables into the instruction file.

## Recommended target

Retain the requested section coverage but aim for **150–175 lines**, around **1,500–1,800 words**, or approximately **2,400–3,200 tokens**. A 20–30% reduction should improve routine context efficiency while preserving all critical guardrails. These are editorial targets, not acceptance thresholds.
