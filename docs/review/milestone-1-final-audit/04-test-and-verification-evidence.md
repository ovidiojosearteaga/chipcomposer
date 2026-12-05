# Test and Verification Evidence

## Commands executed during this audit

All commands ran from the repository root at `main` / `4c53672`. Cargo outputs were observed during this audit, not copied from an implementation report.

| Exact command | Observed result | Evidence notes |
|---|---|---|
| `cargo fmt --all -- --check` | **PASS, exit 0** | No output; no formatting changes made. |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS, exit 0** | Finished dev profile with no warnings. |
| `cargo test --workspace --locked` | **PASS, exit 0** | **210 passed, 0 failed, 1 ignored.** The ignored test is the explicit golden-fixture regeneration helper. Domain tests: 99 passed and 1 ignored. |
| `cargo tree -p nes-domain -e normal` | **PASS, exit 0** | Normal graph includes `nes-hardware`, serialization, package/hash and temp-file support; no forbidden layer. |
| `cargo tree -p nes-domain -e dev` | **PASS, exit 0** | Direct dev graph shows `proptest v1.12.0`. |

The v1 migration test, v2 golden fixture tests, session tests, preset tests, generated project round-trip and workspace tests all ran as part of the observed `cargo test` command. The ignored fixture-regeneration test was not run; running it would write a fixture and is unnecessary for acceptance.

## Independent QA execution and historical evidence

`chipcomposer-qa-verification` independently inspected the source/docs and ran its own dependency-tree and fixture-presence checks. It did **not** execute Cargo tests, citing the no-file-creation boundary. The Orchestrator’s test execution above is current observed evidence; it is not represented as a QA-run result.

Phase 1E’s report records an earlier `cargo test --workspace --locked` result of 131 passing / 0 failing / 1 ignored and local `cargo deny check` success (`docs/implementation/phase-1e-freeze-remediation.md:141–153`). That historical evidence is not substituted for this audit’s test run. The current workspace has additional Phase 2/3 tests, and this audit did not rerun `cargo deny`.

## Not run during this audit

- `cargo deny check`, `cargo build --workspace --locked`, and `cargo doc --workspace --no-deps --locked`;
- GitHub CI execution, fuzzing/corpus testing, external NES ROM/emulator comparisons, console/hardware checks, or any device/GUI/MIDI/export test.

These are not reported as passed. The project’s own Phase 1E report records prior dependency/license and CI work, but current owner approval of the project license/dependency baseline remains open.

## Evidence limitations and reproducibility

- The current v1→v2 migration test passed, but its source is synthesized from v2 rather than read from a checked-in historical v1 file. It does not satisfy the golden migration fixture evidence described in `docs/08-project-format.md:159,266–270`.
- Preset memory persistence/import tests passed, but no test invokes `FilePresetStore`.
- Current automated checks passing does not prove public API/schema approval, full Strict Target behavior, or the Phase 0 gate.
- Initial `git status --short --branch` was clean on `main` at `4c53672`. Verification commands did not alter tracked project files. Cargo uses ignored build output under `target/`; the final status is recorded after adding only the requested report files.
