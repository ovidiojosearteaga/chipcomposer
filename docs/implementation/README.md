# Implementation Status

This directory records implemented milestones and their verification status. It is
not a substitute for the numbered specifications or ADRs.

## Milestone status

| Milestone | Status | Report |
|---|---|---|
| Initial foundation: Domain Walking Skeleton + pulse/triangle APU trace skeleton | **Complete for the declared prototype scope** (pre-gate) | [phase-1-initial-foundation.md](phase-1-initial-foundation.md) |
| Phase 1B: Persistence boundary + transactional domain session | **Complete for the declared prototype scope** (pre-gate) | [phase-1b-persistence-session.md](phase-1b-persistence-session.md) |

The initial foundation is complete as a headless prototype: the workspace builds,
the domain round-trips a five-channel project through the native package, the
pulse/triangle trace is cycle-stamped and compared to a hand-authored reference,
and the full local verification suite passes. It does **not** approve Phase 0,
freeze the project format, resolve ADR-006, or establish external APU
conformance.

Phase 1B adds the `ProjectStore` boundary with memory/file stores, the
transactional `DomainSession` with bounded undo/redo, Strict/Composer
driver-capability transactions, a sequential migration pipeline, an all-entity
golden fixture, and a public-consumer round-trip test. It still does not freeze
project format v1 or approve a production driver/APU.

## Recorded decisions (2026-12-03)

These are implementation-direction decisions, not ADR approvals or Phase 0
exit approval.

| Decision | Recorded direction |
|---|---|
| Milestone status | The initial foundation and Phase 1B are **pre-gate prototypes**, not an approved baseline. Phase 0 approval remains open. |
| APU strategy | The fresh Rust `nes-apu` remains a **trace/fallback skeleton**. ADR-006 and any production APU selection remain open. |
| Persistence boundary | `ProjectStore` is the consumer boundary, with memory and file stores implemented. `ProjectCodec` remains public but provisional. |
| Session history | Undo/redo uses a bounded snapshot stack (default 256 entries) as a provisional implementation. Sample bytes stay outside the project document. |
| Driver profile | `DriverProfile` is an injected, minimal, provisional capability description. No FamiStudio profile is approved. |
| Command surface | Only commands with clear documented semantics are implemented. Song/section/order add-remove, pattern duplication/import, samples, and volume commands remain deferred. |
| Migration chain | The built-in chain is empty because format v1 is the first implemented schema. The pipeline and failures are tested; real historical steps require golden before/after fixtures. |
| Project-format freeze | Do **not** freeze v1 yet. The all-entity fixture is a regression artifact, not schema approval. |
| Diagnostic schema | Keep the current `Diagnostic` subset provisional; expand it during later validation work. Do not freeze it for GUI/engine/export consumers. |
| Dependency/license posture | Accept the provisional dependency set for the prototype. Run `cargo deny`/license/advisory review before calling the workspace a baseline or releasing. |
| External APU conformance | The hand-authored reference trace is accepted for this skeleton. External ROM/emulator conformance remains future work; no hardware-conformance claim. |
| Stale status docs | `docs/README.md` and `AGENTS.md` continue to reflect the three-crate prototype. |

## Remaining approval gates

1. Phase 0 exit approval and formal baseline authorization.
2. ADR-006 production APU selection (TetaNES reuse, fresh Rust, or another path).
3. Project-format v1 freeze after migrations/presets and contract review.
4. Driver-profile/ABI approval and FamiStudio source/binary/license decisions.
5. Dependency/license/advisory acceptance before baseline or release.
6. External APU trace/ROM conformance before any hardware-accuracy claim.
7. Project-owner approval of shared ADRs/contracts where the documents still mark them proposed or provisional.

## Next milestone

**Phase 1C — close the remaining Phase 1 domain acceptance surface.** Proposed
scope: the `.chipinst` instrument preset package, timer/note conversion using
`nes-hardware` with NTSC/PAL tests, the effect/driver capability registry and
static-rule expansion, the remaining song/section/pattern/sample commands, and a
final contract/fixture review before any format freeze. The APU frame-counter
and noise increment may proceed in parallel, but Phase 2 cannot exit until
ADR-006 and the external conformance gates are resolved.
