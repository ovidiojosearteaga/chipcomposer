# Implementation Status

This directory records implemented milestones and their verification status. It is
not a substitute for the numbered specifications or ADRs.

## Milestone status

| Milestone | Status | Report |
|---|---|---|
| Initial foundation: Domain Walking Skeleton + pulse/triangle APU trace skeleton | **Complete for the declared prototype scope** (pre-gate) | [phase-1-initial-foundation.md](phase-1-initial-foundation.md) |
| Phase 1B: Persistence boundary + transactional domain session | **Complete for the declared prototype scope** (pre-gate) | [phase-1b-persistence-session.md](phase-1b-persistence-session.md) |
| Phase 1C: Presets, effect registry, note/timer conversion, format v2 migration, remaining commands | **Complete for the declared prototype scope** (pre-gate) | [phase-1c-domain-completion.md](phase-1c-domain-completion.md) |
| Phase 1D: API/format freeze review | **Review complete; freeze NOT granted** | [phase-1d-api-format-freeze-review.md](phase-1d-api-format-freeze-review.md) |
| Phase 1E: Freeze remediation | **Remediation complete; freeze NOT granted** | [phase-1e-freeze-remediation.md](phase-1e-freeze-remediation.md) |
| Phase 2A: Noise channel + automatic frame counter | **Complete for the declared prototype APU scope** (pre-gate) | [phase-2a-noise-frame-counter.md](phase-2a-noise-frame-counter.md) |
| Phase 2A: DMC, nonlinear mixer, and integer PCM | **Complete for the declared prototype APU scope** (pre-gate) | [phase-2a-dmc-mixer-pcm.md](phase-2a-dmc-mixer-pcm.md) |
| Phase 2B: Headless engine and CPAL adapter | **Complete for the declared prototype scope** (pre-gate) | [phase-2b-headless-engine-audio-output.md](phase-2b-headless-engine-audio-output.md) |
| Phase 3: Domain→engine compiler, macros, loops, checkpoint, mock/CPAL controllers, consumer workflow | **Prototype integration complete; Mandatory Milestone 3 not fully met** | [phase-3-domain-engine-integration.md](phase-3-domain-engine-integration.md) |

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

Phase 1C adds `.chipinst` preset packages and import, note/timer conversion,
the effect registry and driver effect-support rules, the remaining core
song/section/pattern/sample commands, and a real project format v1→v2 migration
for imported preset metadata. The native format is now v2 in the prototype but
remains pre-freeze.

Phase 1D reviewed the public API and formats. The review verdict is **NOT READY
for a full Phase 1 freeze**. A scoped freeze may be considered after the owner
decisions in the Phase 1D report. The main blockers are the governance/Phase 0
sequencing conflict, the partial diagnostic schema, incomplete driver/effect
contracts (including effect-timing ownership), undefined command growth policy,
preset store/import contract details, incomplete export configuration, stale
contract names, and missing security/fuzz/license gates.

Phase 1E implemented the actionable remediation: canonical v2
`preset_metadata: null`, non-exhaustive growth policy, effect-registry
transaction integration, preset asset-path remapping, JSON/entity resource
limits, duplicate/symlink/interrupted-save tests, a generated-project property
round-trip, CI, and `cargo deny`. The freeze remains **NOT granted**; owner
governance, diagnostic/driver/export decisions, and license approval are still
open.

Phase 2A adds the noise channel (LFSR/modes/periods/envelope/length/output
gating), the automatic `$4017` frame counter (region/mode event tables, IRQ,
inhibit, delayed writes, M=1 immediate clocks), DMC output/reader/loop/IRQ with
memory/DMA hooks, the versioned nonlinear mixer, integer mono PCM rendering, and
a self-golden register/PCM fixture. It remains a trace/fallback APU and does not
resolve ADR-006.

Phase 2B adds the `nes-engine` manual-timeline scheduler, transport commands,
looping, seek, offline rendering/sink, prepared real-time context, and the
isolated `nes-audio-output` CPAL adapter with bounded callback conversion and a
fixed command queue. It also adds Trace/BandLimitedBox4 rendering modes and
allocation-counter guards for steady-state engine/device conversion. Domain song
compilation, full device recovery, external conformance, and a verified
sinc/band-limited renderer remain future work.

Phase 3's headless compiler slice adds a canonical project→timeline compiler for
notes, hardware instrument parameters, DMC samples, grooves, initial strict
effects, instrument volume/duty/arpeggio/pitch macros, and order/section/song
loop ranges; compilation identity/content hashes; a parity comparator scaffold;
a thread-safe mock playback controller with generation-safe replacement; and a
public headless consumer test. Replay-from-start seek, full context
checkpoint/restore, trace-parity scaffolding, and a CPAL-backed controller are
present. Target-driver parity and real-device recovery/latency evidence remain
open, so Mandatory Milestone 3 is not fully met.

## Recorded decisions (2026-12-03)

These are implementation-direction decisions, not ADR approvals or Phase 0
exit approval.

| Decision | Recorded direction |
|---|---|
| Milestone status | All recorded milestones remain **pre-gate prototypes**, not an approved baseline. Phase 0 approval remains open. |
| APU strategy | The fresh Rust `nes-apu` remains a **trace/fallback skeleton**. ADR-006 and any production APU selection remain open. |
| Persistence boundary | `ProjectStore` is the consumer boundary, with memory and file stores implemented. `ProjectCodec` remains public but provisional. |
| Preset boundary | `PresetStore`/`PresetCodec` implement `.chipinst` memory/file packages. Preset import is a concrete `DomainSession` transaction that allocates IDs and remaps samples. |
| Project format | The prototype writes format v2. v1→v2 adds optional instrument `preset_metadata`; the migration and golden fixture are tested. The format remains pre-freeze. |
| Effect registry | `EffectRegistry` defines effect metadata; driver profiles list supported effect IDs. Built-in entries cover only specification examples and remain provisional. |
| Note/timer conversion | Equal-tempered MIDI-note conversion uses the exact region clock and a documented provisional rounding policy. |
| Session history | Undo/redo uses a bounded snapshot stack (default 256 entries) as a provisional implementation. Sample bytes stay outside the project document. |
| Driver profile | `DriverProfile` is an injected, minimal, provisional capability description. No FamiStudio profile is approved. |
| Command surface | Core song/section/order/pattern/sample commands and preset import are implemented. Section/order reordering, advanced selection/paste operations, and broader metadata editing remain deferred. |
| Migration chain | Format v1→v2 is implemented and fixture-tested. Preset format v1 is the first preset schema and has no historical migration yet. |
| Project-format freeze | Do **not** freeze v2 yet. The all-entity fixture is a regression artifact, not schema approval. Phase 1D reviewed the surface and did not grant a freeze. |
| Phase 1D verdict | Full API/format freeze is **NOT READY**. A scoped freeze is conditional on the owner decisions listed in the Phase 1D report. |
| Phase 1E remediation | Canonical `preset_metadata: null`, non-exhaustive growth policy, effect-registry transaction validation, preset asset-path remapping, JSON/entity limits, expanded tests, CI, and `cargo deny` are implemented. The freeze remains **NOT granted**. |
| CI/dependency gate | `.github/workflows/ci.yml` and a provisional `deny.toml` exist; local `cargo deny check` passes. The project license itself remains undecided. |
| APU noise/frame counter | Noise LFSR/modes/tables and the automatic `$4017` frame counter are implemented as a pre-gate trace/fallback path. Initial LFSR=1 and the 3/4-cycle write delay are labeled deterministic skeleton policies. |
| Engine/audio output | `nes-engine` provides a manual immutable timeline, bounded transport commands, offline/RT contexts, and block-invariant rendering. `nes-audio-output` is the isolated CPAL 0.18.2 adapter. Domain song compilation, checkpoint seek, and device recovery remain future work. |
| Domain→engine compiler | Initial compiler covers notes, hardware instrument parameters, DMC samples, grooves, initial strict effects, and a whole-song loop. Instrument macros and target-driver encoding are not implemented; unknown effects fail closed. |
| Diagnostic schema | Keep the current `Diagnostic` subset provisional; expand it during later validation work. Do not freeze it for GUI/engine/export consumers. |
| Dependency/license posture | Accept the provisional dependency set for the prototype. Run `cargo deny`/license/advisory review before calling the workspace a baseline or releasing. |
| External APU conformance | The hand-authored reference trace is accepted for this skeleton. External ROM/emulator conformance remains future work; no hardware-conformance claim. |
| Stale status docs | `docs/README.md` and `AGENTS.md` continue to reflect the three-crate prototype. |

## Remaining approval gates

1. Phase 0 exit approval and formal baseline authorization.
2. ADR-006 production APU selection (TetaNES reuse, fresh Rust, or another path).
3. Project-format v2 freeze after contract review; v1→v2 migration and the golden fixture are implemented but do not authorize the freeze.
4. Driver-profile/ABI approval and FamiStudio source/binary/license decisions.
5. Dependency/license/advisory acceptance before baseline or release.
6. External APU trace/ROM conformance before any hardware-accuracy claim.
7. Project-owner approval of shared ADRs/contracts where the documents still mark them proposed or provisional.
8. Preset/effect registry schema freeze and final effect-ID/driver-mapping review.

## Next milestone

**Continue Phase 3 — remaining integration.** Complete effect-registry
execution, checkpoint/reconstruction seek, a CPAL-backed playback controller,
and a real direct-vs-target-driver fixture corpus before Mandatory Milestone 3
can be claimed.

The Phase 1 freeze decisions and external APU conformance gates remain open.
Phase 2 is a declared prototype scope, not a production accuracy claim.
