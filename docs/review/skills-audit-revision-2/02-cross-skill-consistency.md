# Cross-Skill Consistency Review

## Responsibility matrix

| Skill | Primary responsibility | Authoritative routes | Boundary and handoff |
|---|---|---|---|
| `chipcomposer-nes-apu-hardware` | Sourced base-APU behavior, region/revision scope, evidence classification, uncertainty | `docs/01-hardware-research.md`, `docs/09-audio-engine-specification.md`, `docs/10-hardware-validation-specification.md`, `docs/12-testing-strategy.md`, hardware source map | Establishes expected hardware behavior; does not own musical semantics, driver policy, renderer choices, or callback architecture. Verification owns how test evidence is selected/reported. |
| `chipcomposer-realtime-audio` | Callback safety, bounded work, resource ownership, device-format adaptation, recovery review | `AGENTS.md`, `docs/04-non-functional-requirements.md`, `docs/06-system-architecture.md`, `docs/09-audio-engine-specification.md`, `docs/16-api-contracts.md`, RT checklist | Defines safety/review questions, not APU behavior, product budgets, or proof that gates pass. Architecture handles shared-contract changes; Verification selects evidence. |
| `chipcomposer-rust-architecture` | Rust boundaries, status-aware decisions, dependency/unsafe/FFI review, change control | `AGENTS.md`, `docs/06-system-architecture.md`, `docs/13-development-roadmap.md`, `docs/14-agent-work-breakdown.md`, `docs/15-risks-and-open-questions.md`, `docs/16-api-contracts.md`, `docs/17-architecture-decision-records.md`, `docs/18-rust-technology-stack.md` | Owns process and boundaries, not domain or hardware truth and not approval authority. F-01 is the one wording exception requiring clarification for FamiStudio adoption. |
| `chipcomposer-music-domain` | Canonical musical intent, domain commands/invariants, validation provenance, persistence/migration | `docs/03-functional-requirements.md`, `docs/06-system-architecture.md`, `docs/07-domain-model.md`, `docs/08-project-format.md`, `docs/10-hardware-validation-specification.md`, `docs/16-api-contracts.md` | Owns stored domain semantics, not APU state/effect execution or GUI state. Architecture handles public contract/status questions; Hardware supplies hardware facts. |
| `chipcomposer-audio-verification` | Layered test selection, reproducible fixtures, comparison/reporting, evidence scope | `docs/01-hardware-research.md`, `docs/04-non-functional-requirements.md`, `docs/09-audio-engine-specification.md`, `docs/10-hardware-validation-specification.md`, `docs/11-export-specification.md`, `docs/12-testing-strategy.md`, verification template | Owns evidence/report method, not the hardware oracle, requirements, unapproved thresholds, or driver approval. Load Hardware/RT/Domain/Architecture only where their distinct inputs are needed. |

This allocation agrees with the proposed design documents' responsibility matrix. The proposed status of that design and the project architecture remains intact; Skill boundaries do not approve crate, agent, or contract ownership.

## Handoffs and overlap

### Complementary overlap

- **Hardware ↔ Verification:** Hardware routes agents to documented behavior and uncertainty; Verification selects fixtures, checks traces before PCM, and reports what the evidence demonstrates. The repeated “trace before PCM” reminder is useful cross-boundary reinforcement, not competing ownership.
- **Real-Time ↔ Verification:** Real-Time defines callback invariants and ownership review; Verification checks allocations, queue behavior, variable blocks, deadlines, and recovery. Neither treats offline throughput as the other's evidence.
- **Architecture ↔ Domain:** Architecture governs approval, compatibility, and cross-module process; Domain defines musical semantics and canonical data. Shared API work appropriately invokes both.
- **Hardware ↔ Domain:** Hardware determines APU facts; Domain determines how project values and diagnostics represent those facts. The Skills preserve hardware, driver, product, emulation, and integrity provenance.
- **Architecture ↔ Hardware/RT:** Architecture owns boundary changes; it does not override the specialist Skill on hardware semantics or callback safety.

No circular or contradictory reference chain was found. All local Markdown links and referenced project-document paths in the Skill files resolve.

### Missing responsibilities

No extra Skill is justified. Routine GUI-only work is intentionally not given a dedicated Skill; `AGENTS.md` directs agents to the UX/UI specification, while the Music Domain Skill is useful when an editor feature changes canonical state or projections. Likewise, export-specific workflows can use Rust Architecture, Domain, Hardware, and Verification according to the boundary crossed.

For FamiStudio evaluation, the Architecture Skill should link directly to the export specification and state the conjunctive human/license plus technical gates (F-01). This is a targeted reference/workflow gap, not a need for a new Skill.

## Composer Mode and Strict Target

The Skills follow the project's current vocabulary, **Composer** and **Strict Target**, rather than reviving the superseded `strict_hardware` name noted in `docs/08-project-format.md`.

- Composer permits structurally valid but target-incompatible musical values with diagnostics and does not falsely mark the project compatible.
- Strict Target evaluates against the selected hardware profile **and** driver; applicable errors reject a domain transaction before commit.
- Structural/integrity errors remain invalid in both modes.
- Hardware limitations, driver limitations, emulation/render choices, product policy, and export/layout constraints retain distinct diagnostic provenance.
- “Strict” does not mean physical-hardware testing, guaranteed aesthetic safety, or a claim that a real console has been tested. It is software validation against a selected target profile.

The Music Domain Skill states the transaction and provenance rules directly. Hardware and Verification remain responsible for their portions of rule expectations and evidence. This distinction is adequate, though a task implementing validation should also read `docs/10-hardware-validation-specification.md`.

## Practical implementation scenarios

| Scenario | Skill(s) and documentation route | Assessment |
|---|---|---|
| 1. Implement a Pulse channel in the software audio engine | Hardware + Verification; `docs/01`, `docs/09`, `docs/12`, `docs/16`. Architecture if changing shared APIs. Keep code in the approved Audio Core layer. | **Adequate.** Exact duty/sweep/timer hazards are called out and the verification path begins at digital traces. Proposed crate approval still must be checked. |
| 2. Implement Triangle and Noise behavior | Hardware + Verification; `docs/01`, `docs/09`, `docs/12`. | **Adequate.** Held triangle DAC/no-volume and state-dependent noise sequence/region caveats are covered without requiring the Skill to duplicate tables. |
| 3. Investigate DMC playback behavior | Hardware + Verification; add RT for callback/memory ownership and Architecture for contract changes; `docs/01`, `docs/09`, `docs/12`, `docs/16`. | **Adequate.** Delta boundary, DMA uncertainty, and APU-versus-game scheduling are separated. |
| 4. Implement a real-time audio callback | Real-Time + Verification; Architecture for queue/API changes; `AGENTS.md`, `docs/04`, `docs/06`, `docs/09`, `docs/12`, `docs/16`. | **Adequate.** Callback prohibitions, ownership, frame units, variable sizes, device recovery, and relevant proof are actionable. |
| 5. Add a musical instrument to the domain model | Music Domain; Architecture for shared type/format changes; Hardware only for a chip-derived rule; `docs/03`, `docs/07`, `docs/08`, `docs/10`, `docs/16`. | **Adequate.** Domain data and engine execution are kept separate; persistence, provenance, and headless tests are addressed. |
| 6. Implement a pattern editor feature | Music Domain for canonical edits and pattern/event semantics; Architecture if changing public boundaries; read `docs/05` for UI interaction and `docs/07` for model behavior. | **Adequate with a document handoff.** The Skill does not prescribe widgets, appropriately; it tells agents not to duplicate project truth. `AGENTS.md` routes UI-specific work to the UX specification. |
| 7. Validate Strict Target compliance | Music Domain + Hardware; Verification for rule tests; Architecture if shared contracts change; `docs/10`, `docs/12`, `docs/16`. | **Adequate.** Composer retention vs Strict Target transactional rejection is not conflated with physical console testing. |
| 8. Investigate an audio discrepancy against documented behavior | Hardware + Verification; add RT, Domain, or Architecture only if the discrepancy crosses those layers. | **Adequate.** The workflow identifies a claim/oracle, checks traces before PCM, preserves conflicts, and requires reproducible evidence. Direct NESdev fetch was unavailable in this audit, as recorded in the executive report. |
| 9. Evaluate a potential third-party audio engine | Architecture + Verification; Hardware for APU accuracy; consult `docs/09`, `docs/12`, `docs/15`, `docs/17`, and `docs/18`. | **Adequate for investigation, conditional for FamiStudio adoption.** The dependency review is broad and status-aware. F-01 prevents treating Skill wording as sufficient adoption authorization. |
| 10. Modify architecture or introduce a Rust dependency | Rust Architecture; load RT/Domain/Hardware/Verification for affected concerns; `AGENTS.md`, `docs/06`, `docs/13`, `docs/16`, `docs/17`, `docs/18`. | **Adequate.** It checks approval status, impacts, licensing, maintenance, platform/native surface, unsafe internals, and RT effects without selecting a dependency. |

## Overall consistency result

The five responsibilities are distinct and usable together without loading all Skills by default. Composer/Strict Target guidance is consistent with the project specifications. The only actionable cross-skill issue is F-01's FamiStudio gate wording; the independent-reference concern F-02 is not reproduced as a blocker under the complete Hardware + Verification workflow.
