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

## Open gates and decisions

These are explicitly not code-completion blockers for the prototype, but they
must be resolved before treating the result as an approved baseline:

1. Phase 0 approval/status (no approval record exists in the repository).
2. ADR-006 APU strategy: fresh Rust trace skeleton vs pinned TetaNES prototype
   vs production path.
3. Persistence contract: `ProjectCodec` as the public boundary, or a stable
   `ProjectStore` trait with memory/file stores.
4. Project-format freeze and migrations.
5. Shared diagnostic schema expansion.
6. Dependency/license/advisory review (`cargo deny` or approved equivalent).
7. External APU trace/ROM conformance corpus.

## Next milestone

**Phase 1B — Persistence boundary + transactional domain session.** It has not
been started. Scope: `ProjectStore` boundary, `ProjectSession` commands and
undo/redo, Strict/Composer transaction behavior, migrations/golden fixtures, and
a public consumer test. APU frame counter/noise work can proceed in parallel, but
the fresh APU path remains provisional until ADR-006 is resolved.

8. Repository-level status text in `docs/README.md` and `AGENTS.md` still
   describes the pre-workspace state; update those documents with explicit
   authorization before treating the workspace snapshot as authoritative.
