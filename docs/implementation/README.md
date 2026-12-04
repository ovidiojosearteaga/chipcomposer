# Implementation Status

This directory records implemented milestones and their verification status. It is
not a substitute for the numbered specifications or ADRs.

## Milestone status

| Milestone | Status | Report |
|---|---|---|
| Initial foundation: Domain Walking Skeleton + pulse/triangle APU trace skeleton | **Complete for the declared prototype scope** (pre-gate) | [phase-1-initial-foundation.md](phase-1-initial-foundation.md) |

The initial foundation is complete as a headless prototype: the workspace builds,
the domain round-trips a five-channel project through the native package, the
pulse/triangle trace is cycle-stamped and compared to a hand-authored reference,
and the full local verification suite passes. It does **not** approve Phase 0,
freeze the project format, resolve ADR-006, or establish external APU
conformance.

## Recorded decisions (2026-12-03)

These are implementation-direction decisions, not ADR approvals or Phase 0
exit approval.

| Decision | Recorded direction |
|---|---|
| Milestone status | The initial foundation is a **pre-gate prototype**, not an approved baseline. Phase 0 approval remains open. |
| APU strategy | The fresh Rust `nes-apu` remains a **trace/fallback skeleton**. ADR-006 and any production APU selection remain open. |
| Persistence boundary | Adopt the documented `ProjectStore` trait in Phase 1B; keep `ProjectCodec` internal/provisional and add memory/file stores. Not implemented yet. |
| Project-format freeze | Do **not** freeze v1 yet. Freeze after migrations, presets, and golden fixtures are proven. |
| Diagnostic schema | Keep the current `Diagnostic` subset provisional; expand it during Phase 1B Strict/Composer and driver validation. Do not freeze it for GUI/engine/export consumers. |
| Dependency/license posture | Accept the provisional dependency set for the prototype. Run `cargo deny`/license/advisory review before calling the workspace a baseline or releasing. |
| External APU conformance | The hand-authored reference trace is accepted for this skeleton. External ROM/emulator conformance remains future work; no hardware-conformance claim. |
| Stale status docs | Authorized and updated: `docs/README.md` and `AGENTS.md` now reflect the existing three-crate prototype. |

## Remaining approval gates

1. Phase 0 exit approval and formal baseline authorization.
2. ADR-006 production APU selection (TetaNES reuse, fresh Rust, or another path).
3. Project-format v1 freeze after migrations/presets.
4. Dependency/license/advisory acceptance before baseline or release.
5. External APU trace/ROM conformance before any hardware-accuracy claim.
6. Project-owner approval of shared ADRs/contracts where the documents still mark them proposed or provisional.

## Next milestone

**Phase 1B — Persistence boundary + transactional domain session.** It has not
been started. Scope: `ProjectStore` boundary, `ProjectSession` commands and
undo/redo, Strict/Composer transaction behavior, migrations/golden fixtures, and
a public consumer test. APU frame counter/noise work can proceed in parallel, but
the fresh APU path remains provisional until ADR-006 is resolved.
