# Architecture and Ownership Acceptance

## 1. Ten-profile count and authority

The seven corrected design reports consistently specify **exactly ten profiles**: one primary and nine subagents. The names and mode split agree across the executive table (`00`), numbered responsibility matrix (`01`), orchestration protocol (`02`), permission table (`03`), model rationale (`04`), profile blueprint (`05`), and acceptance plan (`06`).

| # | Profile | Mode | Principal boundary |
|---:|---|---|---|
| 1 | ChipComposer Orchestrator | `primary` | Workflow, task decomposition, delegation, ownership/status, integration coordination, escalation, and requesting human decisions |
| 2 | Rust Architect | `subagent` | Rust architecture and cross-component contract analysis/review |
| 3 | Hardware Research Specialist | `subagent` | Hardware facts, source evidence, scope, uncertainty, expected behavior |
| 4 | NES APU/Output Specialist | `subagent` | Proposed hardware-table implementation, `nes-apu`, and `nes-audio-output` |
| 5 | Sequencing Specialist | `subagent` | `nes-engine`, canonical compilation, musical timing/execution, engine-side playback contract |
| 6 | Music Domain Developer | `subagent` | `nes-domain`, canonical project truth, validation, persistence, canonical event conversion |
| 7 | GUI Developer | `subagent` | `chipcomposer-gui`, views, application routing/configuration, presentation |
| 8 | MIDI Specialist | `subagent` | `nes-midi`, device/protocol integration and normalized timestamped input |
| 9 | Export/Driver Specialist | `subagent` | `nes-export`, artifact encoding, target mapping/provenance, gated driver work |
| 10 | QA & Verification Specialist | `subagent` | Independent evidence/test review and discrepancies; not product acceptance |

The Orchestrator and Rust Architect are distinct: the former manages workflow and asks the human; the latter supplies technical analysis and alternatives, and does not coordinate task graphs or approve contracts. The reports repeatedly leave architecture, contract, policy, licensing, and ADR authority with the human. This division is coherent **inside the proposal**.

## 2. Three ownership corrections

### Hardware evidence, table implementation, and Domain consumption

- Hardware Research owns the technical interpretation, citations, revision/region scope, uncertainties, and expected traces.
- NES APU/Output is the sole **proposed** implementation owner for compatibility tables in `nes-hardware`, implementing only approved and source-backed values.
- `nes-domain` consumes the single canonical `nes-hardware` interface for validation; it does not copy tables.
- Semantic, consumer-fit, Rust/API, and independent-evidence reviews are assigned to Hardware Research, Domain, Rust Architect, and QA respectively.
- The discrepancy is explicit: `docs/14-agent-work-breakdown.md` §1–3 assigns `nes-hardware` to the NES Hardware Specialist. `00`, `01`, `02`, `05`, `06`, and the correction report say the new split is a proposal, requires human approval and controlled alignment, and blocks code work until reconciled.

**Assessment:** Correctly bounded and candidly unapproved. It remains a source conflict, not a resolved ownership decision.

### Engine/Output

- Sequencing owns the proposed engine-side context/controller contract and implementation in `nes-engine`.
- NES APU/Output owns APU behavior and the `nes-audio-output` adapter side.
- The reports assign both sides explicit compatibility review; Rust Architect reviews shared architecture/API, Hardware Research reviews hardware claims, and QA verifies evidence.
- Shared API changes require affected-owner review and human approval. `docs/16-api-contracts.md` is preserved as proposed, not implemented or approved.

**Assessment:** Handoff is sufficiently distinct in the proposal. Exact API semantics remain a human-approved project contract dependency.

### MIDI

- MIDI owns operating-system protocol/device integration and conversion to normalized timestamped events, including bounded capture/enqueue.
- GUI owns application-level source/channel/instrument routing, preview-versus-recording choice, and settings/presentation.
- Music Domain owns conversion/validation into canonical commands/events.
- Sequencing owns the engine clock/playback-position boundary. Timestamp calibration and quantization remain unresolved and cannot be selected by an agent.

**Assessment:** The layer split is clear internally, but not reconciled against the extant ownership proposal: `docs/14-agent-work-breakdown.md` §1 assigns `nes-midi` **and the app routing adapter** to MIDI; §3 assigns MIDI event/timestamp mapping to MIDI, with GUI and Engine as reviewers/consumers. The corrected design does not identify this as a `docs/14` conflict or set a controlled alignment gate. This is a material hidden overlap, not evidence that either allocation is already approved.

## 3. Other source-authority mismatch

`docs/14-agent-work-breakdown.md` §1–2 assigns the Software Architect ownership of workspace, `docs/06`, `docs/16`, ADRs, and integration; §8 says only the Architect merges contract-breaking changes. The new design instead gives workflow/integration coordination to the Orchestrator, makes Rust Architect a technical reviewer with no integration or approval authority, and assigns contract drafting to the relevant owner by default (`00` §§2–3; `01` §§94–107).

That is a plausible proposed separation, but the proposal does not explicitly state how it relates to the existing `docs/14` role or merge rule. It must not be silently treated as an approved replacement. Human decision and controlled source-document alignment are required.

## 4. Architecture authority and research limits

The proposal consistently says the matrix does not authorize crates, APIs, dependency choices, ADRs, implementation, or driver adoption. This matches `AGENTS.md`, the proposed status of `docs/06` and `docs/16`, and the convention in `docs/17-architecture-decision-records.md` that “Accepted” means recommended for approval. Human approval remains final.

The reports preserve uncertainty rather than claiming hardware questions solved. `docs/01-hardware-research.md`, `docs/15-risks-and-open-questions.md`, and the current DMC research reports continue to bound base-APU scope and identify unresolved revision/DMA questions, including missing CPU-variants coverage and unknown RP2A07 susceptibility to the noted stop-timing bugs (`docs/review/dmc-dma-research/00-source-inventory.md`, `02-dmc-dma-bugs-and-platform-differences.md`, and `05-final-research-assessment.md`). These limitations remain research inputs; the role proposal does not turn them into settled rules.

## Acceptance result

- **Profile count and internal boundaries: PASS.**
- **Source ownership alignment: FAIL pending explicit human resolution** of the Architect/integration and MIDI-routing discrepancies; the hardware-table discrepancy is already explicitly disclosed but also remains gated.
- **Approval authority: PASS.**
