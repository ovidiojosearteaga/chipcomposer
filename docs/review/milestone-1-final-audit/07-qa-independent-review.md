# Independent QA Review

## Assignment and independence

`chipcomposer-qa-verification` received a bounded, read-only task to inspect the M1 public API/persistence freeze, dependency isolation, migration fixture, test/verification evidence, and acceptance-matrix accuracy. The QA specialist was instructed not to edit or implement fixes. No project changes by QA were reported or observed.

QA independence is procedural, not an operating-system isolation guarantee. The latest permissions closure explicitly records that limitation (`docs/review/agents-permissions-closure/00-final-remediation-report.md:39–63,183–198`). This report does not claim technically isolated execution.

## QA findings and reconciliation

| Topic | QA result | Orchestrator evidence / reconciliation |
|---|---|---|
| Formal API/schema freeze | QA concluded the criterion is not met: docs remain proposed, Phase1D/1E say freeze not granted, and source comments do not constitute owner approval. | **Agrees.** Current primary docs and implementation reports confirm this; M1-F01. |
| Phase 0 / Phase 1 governance | QA found the conflict and missing Phase 0 approval unresolved and did not invent an interpretation. | **Agrees.** M1-F03; the owner decision register preserves alternatives without choosing one. |
| V1 fixture/migration | QA independently found only `all_entities_v2.json` and a test that removes `preset_metadata` from a v2-built package. | **Agrees.** Orchestrator also confirmed path absence, dynamic construction at `tests/store.rs:201–230`, and historical fixture deletion in commit `d6f7171`; M1-F05. |
| Dependency isolation | QA’s `cargo tree -p nes-domain -e normal --locked` contained allowed domain/package dependencies and no forbidden layer; the dev graph showed `proptest`. | **Agrees.** Orchestrator ran `cargo tree -p nes-domain -e normal` and `-e dev`; same boundary result. |
| Test execution | QA did not run Cargo tests, citing the no-file-creation restriction; prior implementation counts were treated as historical. | Orchestrator independently ran `cargo test --workspace --locked` during this audit and observed 210 passed, 0 failed, 1 ignored. This is Orchestrator command evidence, not QA execution. |
| Strict Target completeness | QA verified that tests cover the implemented Strict/Composer subset but did not report a separate full static-hardware-rule audit. | Orchestrator found that transaction validation invokes integrity/effect and driver checks but not the documented Phase 1 static hardware timer rules (`session.rs:258–285`, `validation.rs:590–623`, `docs/10-hardware-validation-specification.md:16–23`, `docs/13-development-roadmap.md:177–182`). QA did not contradict this; M1-F02 is an additional Orchestrator finding. |
| Acceptance matrix | QA agrees on current-v2 round-trip evidence, migration-fixture limitation, dependency MET, and API/schema NOT MET. | **No material disagreement.** The Orchestrator splits round-trip and migration into distinct criteria and marks Strict Target PARTIALLY MET because the documented hardware rule set is incomplete. |

## QA conclusion

QA’s review supports the **NOT ACCEPTED** verdict. It did not certify test execution or authorize remediation. The independent evidence review and the Orchestrator’s observed command results are kept separate in this report set.

## QA scope limitations

QA’s bounded review did not claim full hardware-rule coverage, preset file-store testing, every public field/constructor detail, or an external project-owner approval search outside the repository. Those limits are not treated as passes. The Orchestrator’s findings are separately identified and evidenced above.

## Rust Architect technical review (separate from QA)

The Rust Architect completed an independent read-only review of the API and architecture boundary. It made no project changes and ran no tests. Its findings converge with this audit on the unresolved freeze/governance gate and identify additional contract-level concerns:

- `DriverProfile` is a public, non-`#[non_exhaustive]` struct with public fields but omits ABI/provenance data required by the proposed contract (`driver.rs:51–74`; `docs/16-api-contracts.md:613–630`).
- Public fields allow callers to mutate owned `Project`/`LoadedProject.project` values directly, despite the intended command-only edit convention (`project.rs:23–48`; `persistence.rs:53–62`; `docs/07-domain-model.md:13–21`).
- Public codecs remain available while stores are named as intended consumer boundaries; `ProjectStore` is called “stable” in module docs while docs16 says the freeze is pending (`persistence.rs:1–6`; `docs/16-api-contracts.md:87–115`).
- The proposed compiler contract expects injected `DriverProfile` and effect execution registry, but the Phase 3 compiler omits them, hardcodes the initial effect subset, and has a reduced compilation identity (`docs/16-api-contracts.md:210–245`; `nes-engine/src/compiler.rs:33–57,194–200,728–790`).
- `EffectTiming` ownership is not completely resolved: docs06/docs16 say structural metadata, but docs07:259 and source `EffectSpec`/`EffectTiming` text describe timing semantics (`docs/07-domain-model.md:259–264`; `nes-domain/src/effect.rs:48–75`). The engine currently has no dedicated execution descriptor/registry for it.

These are consistent with M1-F01, M1-F04, M1-F07 and owner decisions OD-04–OD-09, OD-12. The Architect’s observations do not replace the human approval gate and were not treated as QA evidence or a milestone verdict.
