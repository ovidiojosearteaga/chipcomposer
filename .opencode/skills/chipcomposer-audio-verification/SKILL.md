---
name: ChipComposer Audio Verification
description: Use when adding or reviewing deterministic APU, engine, renderer, real-time audio, reference, or target-driver tests, or when making an accuracy, parity, or performance claim. Record reproducible inputs and compare digital traces before filtered PCM.
---

# ChipComposer Audio Verification

## Purpose

Make audio correctness, hardware accuracy, real-time safety, determinism, and target-parity claims reproducible and no broader than the evidence.

## Use when

Load for APU/engine/render tests, golden or reference fixtures, block-size equivalence, real-time allocation/deadline evidence, export/driver parity, verification corpus changes, or any accuracy, determinism, or performance claim. Use `references/verification-evidence-template.md` when recording a reusable result; its fields are a report aid, not acceptance thresholds.

## Scope and handoffs

Owns selection, reproducibility, and reporting of evidence for audio/APU/engine and cross-boundary RT/target behavior. It does not define hardware expectations, set unapproved thresholds, change implementation contracts, approve a driver, or own unrelated GUI/domain QA.

Load `chipcomposer-nes-apu-hardware` to establish a hardware oracle, `chipcomposer-realtime-audio` for callback invariants, `chipcomposer-music-domain` for canonical song fixtures, and `chipcomposer-rust-architecture` when contract/status gates are involved. Load only the specialties needed for the task.

## Technical knowledge

Keep these evidence classes separate:

- **Functional correctness:** the implementation follows a specified rule or contract at the tested layer.
- **Hardware accuracy:** documented digital APU state/register behavior is supported by sourced traces, scoped test ROMs, and/or independent references.
- **Renderer/audio behavior:** deterministic PCM or a controlled comparison demonstrates a named renderer's output; a different filter or emulator is not automatically bit-identical.
- **Real-time performance/safety:** callback allocation, bounded work, deadlines, queues, and device recovery are measured or exercised on a stated platform/workload.
- **Reproducibility:** inputs, fixture/tool versions, configuration, environment, hashes, and steps are sufficient to rerun the check.
- **Target-driver parity:** direct-engine and 6502 behavior match only within an explicitly approved and fixture-bounded policy. The FamiStudio 4.5.4 candidate remains provisional until technical and human gates pass.

Digital traces precede PCM comparison. Own integer goldens, same-algorithm comparisons, and differently filtered emulator/console recordings require different comparison methods. Criterion throughput alone does not demonstrate callback deadline safety.

## Mandatory rules

1. Identify the exact claim and the layer/oracle before selecting a fixture. Do not use one WAV comparison to stand in for hardware, musical semantics, renderer behavior, RT safety, and target parity.
2. Record fixture provenance and scope: region/revision, reset model, input bytes/hash, cycle/order/timing, implementation/renderer/tool versions and flags, environment, and reproduction steps as applicable.
3. Compare register/state traces before filtered PCM. Distinguish own exact integer goldens, equivalent-algorithm comparisons, and different-renderer/recording comparisons.
4. Derive tolerances only from controlled evidence and approved project policy. Never invent universal percentages or compare outputs with different filters/gain/alignment as if they were identical renderers.
5. Use hand-checked boundaries and versioned ROM/reference fixtures where applicable. Property/random tests supplement; they do not replace exact timing cases.
6. For RT claims, use callback-specific allocation/deallocation, bounded-queue, variable-size, deadline, and recovery evidence as applicable; do not substitute offline throughput.
7. Keep APU-only evidence distinct from driver/game CPU/DMC timing. Direct-engine/target comparison must preserve operation order and semantics; if the driver gate is open, report the claim as blocked or unverified.
8. Report pass, fail, not run, blocked, and out-of-scope checks separately. Preserve discrepancies for investigation; do not alter expected behavior merely to make the implementation pass.

## Workflow

1. Read the relevant sections of `docs/12-testing-strategy.md` and the subject specification. Check status and identify the bounded claim (for example, digital register behavior, musical timeline, PCM renderer, callback behavior, or export parity).
2. Choose the appropriate oracle and fixture. Record provenance, region/revision/reset state, all relevant inputs and hashes, tool/configuration versions, and any known limitations before execution.
3. Validate event/register order and state first. Then compare PCM only under a named renderer and justified alignment/filter/gain/comparison policy.
4. Cover hand-calculated edges and relevant properties. For callback work, measure relevant allocation/deallocation and bounded execution paths under the declared workload. For target work, compare direct and target operations/order and confirm the exact driver/configuration provenance.
5. Run the stated command/environment and record raw result, comparison method, tolerances and their source, deviations, and outstanding tests. Use the evidence template when useful.
6. Classify each check as pass/fail/not run/blocked/out of scope. Identify unresolved discrepancies and approval gates; do not claim physical-hardware, production-driver, or platform-wide behavior beyond evidence.

## Common mistakes

- Calling another emulator's filtered WAV “hardware truth” or requiring bit identity from different renderers.
- Comparing PCM before verifying event/register order and digital state.
- Omitting source/tool/fixture revisions, configuration, or hashes from a golden result.
- Calling an unrun ROM, hardware, device, export, soak, or cross-platform test “passed.”
- Treating a benchmark as an RT safety proof or an APU-only test as driver/game cycle proof.
- Treating a passing local FamiStudio sample as driver approval or strict-export parity.
- Changing expected output without preserving the discrepancy and the evidence/rationale for any approved fixture revision.

## Validation criteria

A useful verification report makes it possible to determine:

- what claim was tested, at what layer, and against which requirement/rule;
- which fixture and exact inputs/toolchain/environment were used;
- what was expected and observed, and how they were compared;
- what passed, failed, was not run, was blocked, or was out of scope;
- what evidence is still needed before the claimed accuracy, performance, parity, or reproducibility level is justified.

Use the project release gates in `docs/12-testing-strategy.md`; do not turn provisional budgets into acceptance thresholds.

## Authoritative references

- `AGENTS.md` — test/report honesty and applicable project constraints.
- `docs/01-hardware-research.md` — sourced behavior and hardware uncertainty; consult the hardware Skill for expected behavior.
- `docs/04-non-functional-requirements.md` — proposed determinism and performance targets, including provisional budgets.
- `docs/09-audio-engine-specification.md` — proposed rendering, block equivalence, and callback tests.
- `docs/10-hardware-validation-specification.md` — hardware/driver/export provenance and rule classes.
- `docs/11-export-specification.md` — independent artifact checks and driver provenance.
- `docs/12-testing-strategy.md` — test taxonomy, fixture requirements, and release gates.
- `docs/13-development-roadmap.md` — phase gates, including the still-open driver gate.
- `docs/16-api-contracts.md` — proposed trace, render, real-time, and export contracts.
- `docs/17-architecture-decision-records.md` — decision-status convention and driver approval gates.
