# ChipComposer — Independent Audit of Project Skills

**Audit date:** 2026-12-03  
**Final assessment:** **REVISION REQUIRED**  
**Scope:** Exactly the five requested Skills, their three supporting references, the Skills design records, `AGENTS.md`, and the listed original project specifications and ADRs.

## Overall assessment

The five Skills are structurally sound, discoverable in this OpenCode session, technically careful in most areas, and notably better bounded than a collection of generic coding prompts. Their responsibilities complement one another: architecture owns boundaries and approval process; hardware owns sourced chip expectations; domain owns canonical stored musical intent; real-time audio owns callback and resource-lifecycle constraints; verification owns evidence selection and reporting.

The Skills consistently retain Rust as the first-party implementation language, the headless Audio Core/Music Domain split, the source documents' proposed/provisional status, and the provisional status of FamiStudio Sound Engine 4.5.4. The terminology is correctly **Strict Target**, not “Strict Hardware Mode”; that target combines the selected hardware profile and selected driver.

Two medium-severity ambiguities should be corrected before treating the Skills as final guidance for driver approval or hardware-accuracy claims:

1. Rust Architecture says FamiStudio has “technical and/or human” approval gates, while the source documents require both technical/conformance/provenance work and human license/notice approval.
2. Audio Verification's wording could allow an independent emulator/reference alone to support a hardware-accuracy claim. The specifications use independent implementations as differential evidence and require disagreements to be resolved against sourced hardware evidence, test ROMs, and appropriate hardware scope.

These are targeted wording corrections, not evidence that the five-Skill architecture needs redesign. No Critical or High findings were identified.

## Readiness

**Not ready to be relied on without qualification for strict-driver approval or strong hardware-accuracy claims.** Those tasks should continue to consult the authoritative specifications, but the Skills should be revised first so their summaries cannot weaken the source gates.

For other implementation work, the Skills are useful task aids when agents also follow `AGENTS.md` and the relevant specifications. Their current content does not authorize implementation of any provisional choice.

## Structural, discovery, and behavioral assessment

- **Structural correctness — verified:** all five expected directories contain one `SKILL.md`; IDs match the lowercase kebab-case directory names; all frontmatter has a `name` and nonempty `description`; all three referenced supporting files exist at the expected relative paths.
- **OpenCode discovery/loading — independently verified in this session:** the Skill tool loaded all five by exact ID and reported each local `.opencode/skills/<id>` base directory. The current official Skills page was fetched and agrees with the directory, ID, metadata, discovery, and on-demand reference conventions. The exact OpenCode binary version was not independently checked.
- **Behavioral effectiveness — not established:** no controlled relevant-versus-unrelated prompt routing, alternative-agent permission, or implementation task was run. Structural validity and successful explicit loading do not prove that future agents will select or follow the guidance correctly.

The implementation report's OpenCode v2.4.3 result is treated as a prior reported result; the current exact-ID loading is separate evidence.

## Findings summary

| Severity | Count |
|---|---:|
| Critical | 0 |
| High | 0 |
| Medium | 2 |
| Low | 0 |
| Informational | 0 |

See `01-detailed-findings.md` for evidence, impact, recommended corrections, and implementation-blocking scope.

## Main conclusions

- The Skill boundaries are clear and mostly non-conflicting. The five-specialty set is justified by distinct evidence and lifecycle concerns; it does not need to be expanded merely to mirror every crate or proposed agent role.
- Hardware reminders match the project hardware research for pulse duty 3, triangle held-DAC/no-volume behavior, channel-specific sweep, noise modes/region tables, DMC conditional deltas and DMA qualifications, and uncertainty around reset state. The Skills appropriately route exact expectations to the specifications and NESdev rather than copying the full hardware manual.
- The real-time Skill emphasizes bounded callback work, ownership/destruction paths, off-callback preparation and reclamation, actual host-frame sizes, and the documented device recovery policy. It correctly distinguishes safety invariants from provisional performance budgets.
- The domain Skill preserves the distinction between stored musical intent, engine execution, hardware/driver validation provenance, and persistence. It directs validation and format work to the governing contracts.
- The verification Skill requires reproducible inputs, trace-before-PCM comparisons, scoped tolerances, and separate pass/fail/not-run/blocked reporting. Finding F-02 narrows one phrase so this overall sound method cannot be read as authorizing a weaker hardware oracle.
- The Skills do not silently approve the proposed workspace, APU implementation, GUI framework, performance budgets, or target driver. `AGENTS.md` and the ADR preamble both describe the approval-status caveat.
- The three auxiliary references are compact and purposeful; they are navigation/review/evidence aids, not copied specifications.

## Audit limitations

- Direct fetch attempts to the cited NESdev wiki pages returned HTTP 403. Hardware-claim comparisons therefore used `docs/01-hardware-research.md` and the related original project specifications, which cite and qualify those sources. No claim is made that every external NESdev page was independently re-read in this audit.
- No Rust tests, builds, runtime audio checks, or representative agent-task execution were run. This was an instructional-material audit, not a verification of application behavior.
- `git status --short` was clean before report creation. The only intended new files are the five reports in `docs/review/skills-audit/`.
