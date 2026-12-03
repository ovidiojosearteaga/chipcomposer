# Detailed Findings

## Finding summary

| ID | Severity | Classification | Blocker scope |
|---|---|---|---|
| F-01 | Medium | Confirmed wording ambiguity / approval-gate risk | Yes, for relying on the Skill alone for FamiStudio adoption, integration, or redistribution decisions. Not a blocker for unrelated tasks. |

No Critical, High, or Low findings were identified. F-02 was re-evaluated and is not reproduced as an actionable defect; see below.

---

## F-01 — FamiStudio's required approval gates are phrased ambiguously

- **Severity:** Medium
- **Classification:** Documentation ambiguity with a real approval-gate risk; not a claim that FamiStudio is already approved.
- **Exact location:** `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`, “Technical baseline,” line 28; related safeguards at lines 35, 44, and 54.
- **Blocker for using the Skills?** **Yes, narrowly.** Do not rely on this Skill alone to conclude that FamiStudio may be adopted, integrated into production, or redistributed. Other tasks may use the Skill when `AGENTS.md` and the relevant specifications remain in force.

### Description

The Skill says the FamiStudio target is subject to “documented technical and/or human approval gates.” “And/or” can mean that technical gates or human gates may be sufficient separately. For production adoption, the project requires both successful technical/conformance/provenance work and an explicit human review/approval of the exact source/binary license and notice plan.

The Skill does state that FamiStudio remains provisional, says it is not an approved production driver, and warns against claiming strict export before technical and human license/notice gates pass. Those safeguards substantially reduce the risk, but they do not make the earlier “and/or” instruction unambiguous. The Skill's reference list also does not directly link to `docs/11-export-specification.md`, which contains the exact candidate licensing, notice, architecture-fit, and driver-profile requirements.

### Why it matters

FamiStudio is a separate 6502 target artifact, not a desktop audio-engine dependency. Technical feasibility, semantic/ABI compatibility, and passing a prototype do not grant permission to adopt, copy, integrate, or redistribute it. A permissive source notice still has exact conditions and requires human review under the project's open licensing decision. A coding agent must not infer that completing one class of gate compensates for another.

### Evidence

- `.opencode/skills/chipcomposer-rust-architecture/SKILL.md:28` uses “technical and/or human approval gates”; line 54 separately names compiler, parity, provenance, profile, and human license/notice gates.
- `.opencode/skills/chipcomposer-rust-architecture/SKILL.md:35,44` requires licensing review for dependency proposals and disclaims authority to select a dependency, but does not state the exact conjunctive FamiStudio adoption gate.
- `AGENTS.md:57,145-148` explicitly identifies FamiStudio as provisional and says human license/notice approval remains open; strict compatibility claims require technical, provenance, parity, and human licensing gates.
- `docs/11-export-specification.md:123-138` calls FamiStudio a source candidate, not an accepted production dependency; details the distinct source notice and requires human review of source/binary packaging; and blocks production strict export pending the mapping/parity gate and an approved profile.
- `docs/11-export-specification.md:153-161` requires candidate capability, ABI, feature-flag, license/notice, and provenance fields to be confirmed before a profile is approved.
- `docs/13-development-roadmap.md:39-51` requires a project-owner licensing/notice decision as well as a minimal independent parity fixture, and says both technical and human gates must pass.
- `docs/17-architecture-decision-records.md:84-93` marks the target provisional and requires both Phase 0 semantic mapping/conformance and human license/notice approval.

### Recommended correction

Replace the “technical and/or human” wording with an explicit conjunctive rule: FamiStudio remains an investigation candidate; adoption or production integration requires (1) documented technical compatibility and conformance, including source/configuration/binary provenance and parity, **and** (2) completed human legal/license review and explicit owner approval of the source/binary distribution and notice plan. Clarify that successful prototypes authorize investigation only, not adoption. Link directly to `docs/11-export-specification.md`, `docs/13-development-roadmap.md`, and `docs/17-architecture-decision-records.md`.

This recommendation does not determine the legal meaning of the upstream notice or approve a driver.

---

## F-02 — Independent-reference authority wording

**Re-evaluation: NOT REPRODUCED as an actionable defect or blocker.**

The previous concern focused on the Audio Verification Skill's wording that hardware accuracy may be “supported by sourced traces, scoped test ROMs, and/or independent references.” Read in isolation, “and/or” could suggest that an independent implementation alone suffices. The surrounding Skill procedures and the Hardware Skill provide a source-led constraint that materially addresses that interpretation:

- `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md:25` names NESdev as the primary external hardware reference and points to `docs/01-hardware-research.md` for documented facts, policy, and uncertainty.
- `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md:31-35,40-43` requires reading the relevant project research and cited NESdev source, preserving conflicting evidence, stopping on disagreement, and checking digital traces before PCM.
- `.opencode/skills/chipcomposer-audio-verification/SKILL.md:18-20,37-44,48-53` says the Skill does not define hardware expectations, directs agents to load Hardware for the oracle, requires a bounded claim and subject specification, and requires preserving discrepancies rather than changing expectations to match the implementation.
- `references/verification-evidence-template.md:7-22,33-43` records the claim, requirement/rule, source/provenance, hardware scope, reset model, expected/observed traces, comparison method, tolerances, and known limitations.
- `docs/12-testing-strategy.md:108-130` describes references as differential comparisons and says disagreements must be resolved using NESdev/test-ROM/hardware evidence rather than by blindly matching one emulator.

Thus, the Skills establish a workable hierarchy and require reproducible evidence; they do not direct agents to treat an independent emulator as definitive hardware authority or sufficient proof by itself. Independent references are not substitutes for primary project documentation, traceable expected behavior, or correctly scoped tests.

**Non-blocking clarity opportunity:** one sentence in the Verification Skill could state directly that independent implementations are differential evidence, not primary authority or proof on their own. This would remove the isolated “and/or” ambiguity but is not necessary to resolve the current blocker.

This conclusion does **not** require physical NES testing. The project treats documented behavior, test ROMs, own traces, and independent references as software-verification evidence with declared scope. Physical comparisons may support specially scoped external claims, but they are not required to validate the software model.

---

## Technical and architectural review notes

These are positive audit observations, not additional findings.

### NES APU knowledge

The Hardware Skill keeps implementation guidance short and points agents to the detailed hardware research rather than copying register tables. Its explicit high-risk reminders match the project baseline:

- Pulse duty 3 is the inverted 25% sequence, not a conventional independent 75% mode.
- Triangle has no conventional volume register; when counters halt, its phase stops and its DAC value is held rather than guaranteed to become zero.
- Pulse 1 and Pulse 2 use different negated-sweep arithmetic.
- A DMC ±2 step that would exceed the 0–127 output range leaves the level unchanged; it is not saturating arithmetic.
- Noise short-mode length depends on LFSR state; region and revision qualifications are retained.
- DMC DMA is not reduced to an unconditional four-cycle rule, and an APU-only model is not used to infer arbitrary game CPU timing safety.

The source map reaches the relevant research sections and NESdev topic pages. Its caveats preserve the project's open-bus, reset-state, and revision uncertainties. The Skills need not reproduce all hardware facts; `docs/01-hardware-research.md` and the engine specification remain the detailed sources.

### Real-time audio

The RT Skill and checklist accurately preserve the project's callback constraints: bounded work, no allocation/deallocation or blocking, prepared state, explicit final-drop ownership, actual host-slice sizing, device adaptation outside APU semantics, and documented reset-voice recovery. They distinguish safety invariants from provisional measured budgets and do not treat `Arc`, “lock-free,” or Criterion throughput as proof.

### Music domain

The Domain Skill keeps musical intent separate from APU state and engine execution; directs agents to canonical domain/API/format/validation docs; and covers event semantics, pattern reuse, headless testing, mode-dependent validation, and migration safety. The distinction between document integrity and target compatibility is preserved.

### Rust architecture and OpenCode conventions

The Architecture Skill preserves Rust-first desktop implementation, GUI-independent core/domain boundaries, proposed/gated status, contract change control, and dependency/unsafe/FFI review. It does not treat the “Accepted” ADR label as owner approval.

The Skills use the documented project-local `.opencode/skills/<id>/SKILL.md` form, with descriptions in frontmatter and path-derived, lowercase kebab-case IDs. Their reference files are linked relative to their Skill directories. OpenCode's official documentation confirms that the bodies and supporting references are loaded on demand, not automatically with every prompt. The project Skill catalog in this session exposes all five IDs; permissions and discovery under other agent configurations were not tested.

## External-source and execution limitations

Direct fetches of the six NESdev Wiki pages linked for the hardware spot-check returned HTTP 403. No claim is made that those external pages were independently verified during this audit. Findings about technical consistency are based on the project's cited hardware research, engine/validation/testing specifications, and the wording of the Skills.

No application tests or Rust commands were run. This was a read-only documentation audit; no existing Skill, specification, ADR, or prior audit file was modified.
