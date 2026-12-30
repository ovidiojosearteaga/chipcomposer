# Implementation Status

This directory records implemented milestones and their verification status. It is
not a substitute for the numbered specifications or ADRs.

The separate [Beta development track plan](beta-development-track.md) records
the parallel-track boundaries, approved first-slice scope, and proposed
follow-on work; it does not change formal milestone status or authorize
implementation.
The [BETA-01 GUI spike task packet](beta-gui-spike-task.md) was executed under
explicit owner authorization dated 2026-12-26 as an internal-only mock-backed
tracker editor prototype using supported Music Domain commands and native
Project JSON v2 open/save. Framework evaluation, tests, license findings, and
remaining gates are in
[beta-gui-framework-spike-report.md](beta-gui-framework-spike-report.md).
Framework adoption, Phase 0 exit, ADR statuses, and M2/M3 status remain
unchanged.

## Milestone status

Rows below record status at their dates; the current formal status is
**Mandatory Milestone 2 ACCEPTED on 2026-12-27 for the documented C1–C5 scopes
(5/5 technical criteria PASS)** — see the final acceptance row and
[`milestone-2-acceptance.md`](milestone-2-acceptance.md) — and **Mandatory
Milestone 3 ACCEPTED on 2026-12-27 for the documented A1–A4 scope (4/4 technical
criteria PASS)** — see the final acceptance row,
[`milestone-3-acceptance.md`](milestone-3-acceptance.md), and
[`milestone-3-owner-decisions.md`](milestone-3-owner-decisions.md).
**Mandatory Milestone 4 is ACCEPTED — BOUNDED PROTOTYPE SCOPE (2026-12-29)** under explicit owner Option A authorization; A1, A2, and T6 remain **PARTIAL**, and their outstanding requirements are not waived for later release qualification. See [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md), [`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md), and [`milestone-4-progress.md`](milestone-4-progress.md) §18. Accepted M1–M3 statuses and all external gates remain separate/unchanged.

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
| Milestone 2 remediation (2026-12-22) | *Historical (superseded by final acceptance 2026-12-27):* **BLOCKED; 115 exact DMC mismatches remain visible and are owner-classified non-tracker-critical within the approved APU-side scope (comparator still fails); direct APU replay of unchanged v1 approved; source-only reference feasibility and bounded QA/Hardware Research reviews complete (TetaNES and RustyNES remain unvalidated options; no candidate selected); no existing Criterion 5 path; M2 not accepted; no M3** (callback baseline remains limited) | [owner decisions](milestone-2-owner-decisions.md); [reference feasibility study](milestone-2-independent-reference-feasibility.md); [remediation report](../review/milestone-2-remediation-report.md) |
| Milestone 2 Criterion 2 independent-reference validation (2026-12-26) | **PASS on owner-approved C2-D1–D8 scope — approved APU hardware corrections + causal goldens, new reproducible rsemu base-APU/deeper-DMC exact corpus (30 scenarios × NTSC/PAL), preserved DMC corpus, reproducible external MesenCE CPU probe, quantitative mixer bounds, shared-algorithm PCM; independent QA PASS; M2 overall and Criteria 1/3/4/5 remain separate** | [Criterion 2 record](milestone-2-criterion-2-independent-reference.md); [implementation/evidence](milestone-2-criterion-2-implementation-and-evidence.md); [owner decision request](milestone-2-criterion-2-owner-decision-request.md) |
| Milestone 2 Criterion 4 real-time performance/reliability (2026-12-26) | **PASS on owner-approved measured baseline/scope — zero steady-state callback allocations/deallocations, bounded RT seek, queue saturation/replacement/retirement/recovery lifecycle tests, representative five-channel strict + derived stress workloads, JACK 40/40 clean hardware protocol, uninstrumented confirmation, CPAL xrun-observability limits and preserved PulseAudio secondary warm-up failures; independent QA PASS; M2 overall and Criterion 5 remain separate** | [implementation/evidence](milestone-2-criterion-4-implementation-and-evidence.md); [independent QA](milestone-2-criterion-4-independent-qa.md); [owner approval §6](milestone-2-owner-decisions.md); [raw measurements](../../verification/m2-c4/README.md) |
| Milestone 2 Criterion 1 base channel/frame/mixer NTSC/PAL | **PASS on documented test-evidence scope** (base channel/frame/mixer and `region_matrix` tests; C2 causal golden/test refresh) | [remediation report §3](../review/milestone-2-remediation-report.md); [Criterion 2 evidence](milestone-2-criterion-2-implementation-and-evidence.md) |
| Milestone 2 Criterion 5 representative composition/reference validation (2026-12-26) | **PASS on documented scope — derived M3-strict production-compiled composition plus owner COMP-1 unchanged v1 exact replay (all 110 ops/read open-bus/DMC/order preserved); pinned rsemu 0.2.2/0.2.3 standalone test-only reference; exact all-five-channel/dense/loop/fetch/status-read digital comparisons, exhaustive + root-recomputed mixer bounds and 718,816 per-frame ≤456 checks, independent different-renderer host PCM metrics/tolerances/negative controls; QA first NOT MET on missing COMP-1 input then independently reproduced remediation and returned PASS; `BandLimitedBox4` provisional; M2 overall remains separate owner decision** | [implementation/evidence](milestone-2-criterion-5-implementation-and-evidence.md); [independent QA](milestone-2-criterion-5-independent-qa.md); [verification corpus](../../verification/m2-c5/README.md) |
| Milestone 2 Criterion 3 offline/manual stepped block-partition equivalence | **PASS on tested fixture/timeline scope** (`offline_and_manual_stepping_are_block_partition_invariant` and related renderer tests; C2 causal golden/test refresh; not device-output equivalence) | [remediation report §3](../review/milestone-2-remediation-report.md); `crates/nes-engine/tests/engine.rs` |
| **Mandatory Milestone 2 final acceptance (2026-12-27)** | **ACCEPTED on documented scope — technical criteria C1–C5 = 5/5 PASS; owner direction recorded; all limitations/exclusions/provisional items unchanged; no physical NES/analog validation, production driver approval, ADR-006/Phase 0 resolution, or unrelated milestone authorization implied; subsequent milestone authorization separate** | [final acceptance record](milestone-2-acceptance.md); [owner decision §7](milestone-2-owner-decisions.md) |
| **Mandatory Milestone 3 final acceptance (2026-12-27)** | **ACCEPTED on documented scope — technical criteria A1–A4 = 4/4 PASS; owner direction recorded; focused independent QA PASS; all limitations/exclusions/provisional items and gates unchanged; no physical NES/analog, production driver, export/target-driver parity, ADR-006/Phase 0 resolution, M1/M2 reopening, or M4 acceptance implied; authorized M4 work unaffected** | [final acceptance record](milestone-3-acceptance.md); [owner decision §1](milestone-3-owner-decisions.md); [independent QA](milestone-3-independent-qa.md); [implementation report](milestone-3-completion.md) |
| Phase 3: Domain→engine compiler, macros, loops, checkpoint, mock/CPAL controllers, consumer workflow | **M3 implementation completed 2026-12-26 under explicit owner exception (at that time M2 was not yet accepted); acceptance criteria A1–A4 met with deterministic evidence and formally ACCEPTED 2026-12-27; strict target/export parity and physical-device validation remain gated** | [milestone-3-completion.md](milestone-3-completion.md); [acceptance](milestone-3-acceptance.md); [independent QA](milestone-3-independent-qa.md); historical [phase-3-domain-engine-integration.md](phase-3-domain-engine-integration.md) |
| Beta GUI prototype (BETA-01 + authorized first editor slice) | **Internal-only prototype executed 2026-12-26; framework not adopted, Phase 0 NOT EXITED, M1 closed; at that time M2 was not accepted (see final M2 acceptance row); `cargo deny` license/advisory gate failed** | [beta-gui-framework-spike-report.md](beta-gui-framework-spike-report.md) |
| Mandatory Milestone 4 implementation (first vertical slice, 2026-12-27; Block 2 stability/recovery slice 2026-12-28; Block 3 arrangement/editing slice 2026-12-28; completion slice 2026-12-28) | **Historical implementation progress — superseded by the 2026-12-29 formal acceptance row below.** New empty project with starter instruments, Piano Roll edit/undo/save-reopen, production `compile_song` integration, GUI transport through the shared `PlaybackController` (mock + CPAL), explicit compile/device failure preservation, real-device evidence on explicit host devices. Block 2 adds background autosave/explicit recovery, explicit device-failure recovery/retry, bounded background package I/O/compile/prepare/device lifecycle, and dedicated deterministic tests. Block 3 adds canonical arrangement timeline/multi-channel matrix, pattern browser/reuse/occurrence navigation, section/order structure editing, tracker/piano-roll clipboard (copy/cut/paste/range/note-duration), and effect-column editing/validation. Completion slice adds mode/menu/settings/job-center/command-palette UI, shortcut router, tracker keyboard/focus-loss/stuck-key coverage, standard/stress GUI fixtures with release virtualization/responsiveness evidence, background domain validation, mock-export failure injection (no-artifact Phase 8 seam), monitor scopes/meters projections, and device-selection UX; QA remediation virtualizes the Arrangement pattern picker and samples mode, caches arrangement summaries per session/revision, adds keyboard focus/selection/Enter to the command palette, and blocks shortcuts behind modal dialogs. M4 tasks/A1–A3 evidence recorded as MET for deterministic/measured scope with retained platform/reference-hardware/Phase 8 gates; completion QA final advisory verdict PASS WITH FINDINGS (F1/F2 resolved); acceptance-preparation record recommends **NOT READY FOR ACCEPTANCE** pending native A1 focus/stuck-note and strict A2/T5/T6 evidence/scope decisions; M4 acceptance remains a separate owner decision; M2/M3 accepted records unchanged. | [milestone-4-progress.md](milestone-4-progress.md); [acceptance preparation](milestone-4-acceptance-preparation.md); [first-slice independent QA](milestone-4-independent-qa.md); [Block 2 QA](milestone-4-block-2-independent-qa.md); [Block 3 QA](milestone-4-block-3-independent-qa.md); [completion QA](milestone-4-completion-independent-qa.md) |
| **Mandatory Milestone 4 final acceptance (2026-12-29)** | **ACCEPTED — BOUNDED PROTOTYPE SCOPE.** Owner Option A authorization resolved the OD-01 convention conflict via an M4-only bounded prototype acceptance exception; original Phase 4 requirements/criteria remain verbatim; preserved verdicts A3 PASS, T1–T4 PASS, T5 PASS (documented scope), **A1 PARTIAL, A2 PARTIAL, T6 PARTIAL** (no verdict upgraded); all deferred gates remain outstanding and are not waived for release qualification; no public API/ADR approval or freeze; Project JSON v2 freeze scope unchanged | [formal acceptance record](milestone-4-formal-acceptance.md); [governance exception](milestone-4-prototype-acceptance-governance.md); [owner decisions](milestone-4-owner-decisions.md); [Path A preparation (historical)](milestone-4-path-a-acceptance-preparation.md); [progress](milestone-4-progress.md) §18 |
| Phase 1F: Owner-decision remediation (Strict Target static hardware, historical v1 golden, typed package errors, preset extensions, API/status reconciliation) | **Prior remediation record; later Milestone 1 closure and scoped Record A approval are recorded below** | [phase-1f-owner-decision-remediation.md](phase-1f-owner-decision-remediation.md) |
| Milestone 1 closure: Project JSON v2 scope, exact inventory, package/store boundaries | **Record A APPROVED; Record B/Milestone 1 ACCEPTED within stated scope; Phase 0 NOT EXITED** | [closure packet](milestone-1-remediation/13-milestone-1-acceptance-preparation.md) |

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
memory/fetch-observer hooks, the versioned nonlinear mixer, integer mono PCM
rendering, and a self-golden register/PCM fixture. The 2026-12-22 remediation
corrects DMC byte/bit sequencing, IRQ clear behavior, disable/re-enable behavior,
and the same-cycle frame IRQ read case; it adds NTSC/PAL edge coverage. The APU
remains a trace/fallback prototype and does not resolve ADR-006. See the M2
remediation report for independent-evidence and acceptance blockers.

Phase 2B adds the `nes-engine` manual-timeline scheduler, transport commands,
looping, seek, offline rendering/sink, prepared real-time context, and the
isolated `nes-audio-output` CPAL adapter with bounded callback conversion and a
fixed command queue. It also adds Trace/BandLimitedBox4 rendering modes and
allocation-counter guards for steady-state engine/device conversion. A
test-only real-CPAL callback probe now has an owner-approved two-run initial
48 kHz baseline for the measured workload/environment; it remains limited to a
silent timeline and one Linux host. Domain song compilation, full device recovery, external APU
conformance, a representative independent render comparison, and a verified
sinc/band-limited renderer remain open.

Phase 3's headless compiler slice adds a canonical project→timeline compiler for
notes, hardware instrument parameters, DMC samples, grooves, initial strict
effects, instrument volume/duty/arpeggio/pitch macros, and order/section/song
loop ranges; compilation identity/content hashes; a parity comparator scaffold;
a thread-safe mock playback controller with generation-safe replacement; and a
public headless consumer test. Replay-from-start seek, full context
checkpoint/restore, trace-parity scaffolding, and a CPAL-backed controller are
present. Target-driver parity and real-device recovery/latency evidence remain
gated later work; Mandatory Milestone 3 is formally **ACCEPTED on 2026-12-27**
for the documented A1–A4 deterministic in-repo scope (see
[`milestone-3-acceptance.md`](milestone-3-acceptance.md)), not as a production
strict-export or physical-device baseline.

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
| Project-format freeze | Record A approved the Project JSON Schema v2-only inventory; complete Rust API/source compatibility remains provisional. The all-entity fixture was regression evidence, not itself owner approval. |
| Phase 1D verdict | Full API/format freeze is **NOT READY**. A scoped freeze is conditional on the owner decisions listed in the Phase 1D report. |
| Phase 1E remediation | Canonical `preset_metadata: null`, non-exhaustive growth policy, effect-registry transaction validation, preset asset-path remapping, JSON/entity limits, expanded tests, CI, and `cargo deny` were implemented. At that stage, the freeze was **NOT granted**; Record A subsequently approved the narrower Project JSON v2 inventory. |
| CI/dependency gate | `.github/workflows/ci.yml` and a provisional `deny.toml` exist. A prior local `cargo deny check` passed, but `cargo-deny` is not installed in the current remediation environment, so the current tree has not been rechecked; the project license itself remains undecided. |
| APU noise/frame counter | Noise LFSR/modes/tables and the automatic `$4017` frame counter are implemented as a pre-gate trace/fallback path. Initial LFSR=1 and the 3/4-cycle write delay are labeled deterministic skeleton policies. |
| Engine/audio output | `nes-engine` provides a manual immutable timeline, bounded transport commands, offline/RT contexts, and block-invariant rendering. `nes-audio-output` is the isolated CPAL 0.18.2 adapter. Domain song compilation and checkpoints are present; real-device recovery and latency evidence remain future work. |
| Domain→engine compiler | Initial compiler covers notes, hardware instrument parameters, DMC samples, grooves, initial strict effects, instrument macros, and loop scopes; the engine context provides checkpoint/replay seek. **2026-12-26 update:** the injected versioned `EffectExecutionRegistry` (four provisional execution descriptors) and driver-profile provenance fields are implemented; additional effect-registry entries and target-driver encoding/parity remain not implemented; unknown effects fail closed. |
| Diagnostic schema | The current six-field `Diagnostic` core is the schema-version-1 envelope per the 2026-12-04 owner decision; future fields and compiler-facing completeness remain provisional. Do not claim a full diagnostic schema freeze. |
| Dependency/license posture | Accept the provisional dependency set for the prototype. Run `cargo deny`/license/advisory review before calling the workspace a baseline or releasing. |
| External APU conformance | The hand-authored reference trace is accepted for this skeleton. External ROM/emulator conformance remains future work; no hardware-conformance claim. |
| Stale status docs | Current status text is synchronized with the five-crate pre-gate prototype where inspected; historical reports are preserved and are not rewritten as current status. |

## Owner decisions (2026-12-04)

These are owner-approved remediation directions, not a freeze, Phase 0 exit, or
Milestone 1 acceptance. The full record is
`docs/implementation/milestone-1-remediation/00-owner-decisions.md`.

| Decision | Recorded direction |
|---|---|
| Contract sequencing | Staged Phase 0 technical baseline → consistency review → Phase 1 scoped ratification → owner-approved freeze. Phase 0 exit remains open. |
| Scoped freeze | Core entities, domain invariants/operations, project persistence/serialization/versioning/migrations, and core preset persistence are the intended stable scope. Diagnostics, driver content, effect semantics, codecs, session extras, export ABI/provenance, and engine execution remain provisional. |
| Public fields | Prefer encapsulation for invariant-bearing types; classify each type; public fields remain a provisional serialization/read surface. `NoteRange` now uses private fields and a fallible constructor. |
| Session surface | Core `ProjectSession` stays small; `ProjectSessionHistory` and `PresetImportSession` are optional provisional extension traits. |
| Codecs | `ProjectCodec`/`PresetCodec` remain public but provisional; stores are the intended boundary. No visibility break. |
| Diagnostic schema | Minimal versioned envelope: stable core six fields; `DIAGNOSTIC_SCHEMA_VERSION = 1`; future fields remain provisional. |
| Driver/effects | `DriverProfile`/`DriverLimits`/`EffectSpec` are non-exhaustive with constructors; content/semantics remain provisional. `EffectTiming` is structural/display metadata only; `PerTick` renamed `Sustained`. |
| Export configuration | Driver-only v2 accepted; future export groups require a new format version. |
| Prototype limitations | Fuzzing, crash durability, security hardening, and external dependency review are explicitly accepted as prototype limitations; license/distribution gates remain open. |
| Preset extensions | Opaque extensions preserved in optional `extensions.json`; import does not auto-merge into instruments. |
| Package errors | `PackageFailure`/`PackageFailureKind` provide typed package errors; direct third-party wrapper variants remain provisional. |
| Strict Target static hardware | Timer representability, pulse low-timer warning, DMC active-region variant, and DMC wrap checks implemented; ambiguous rules deferred. |
| Historical v1 evidence | Genuine v1 fixture recovered from `d610a9b`; canonical v2 golden verified; historical effect semantics not normalized. |

## Owner closure decisions (2026-12-06)

The current scope is recorded in the addendum to
`milestone-1-remediation/00-owner-decisions.md`. The previous owner directions
and follow-up reports remain historical records; the closure addendum controls
where their provisional broad-freeze language conflicts.

| Boundary | Current direction |
|---|---|
| Project format | Project JSON Schema v2 plus documented compatibility only; Record A approved the exact symbol inventory at `milestone-1-remediation/12-project-json-v2-freeze-inventory.md`. |
| Rust domain API | Public fields may remain; API/source compatibility and complete command coverage remain provisional. Document actual supported operations only. |
| Diagnostics | Six-field in-process core only; Serde/wire form, RuleId values, suppression behavior/persistence, and compiler completeness remain provisional. |
| Stores/assets | Preserve verified package/store behavior; no generic asset-byte insertion/retrieval guarantee. The missing exchange boundary is deferred. |
| Preset extensions | Package/store round-trip only; direct `PresetPackage` Serde is not lossless. Import does not merge extensions and now reports when it does not carry them into the project. |
| Historical v1 | Structural migration preserves original data and can still fail current effect/session semantics with `EFFECT-OPERAND`; no normalization or full execution-compatibility claim. |
| Governance | Phase 0 exit and Milestone 1 acceptance are separate owner decisions. Record B accepted Milestone 1; Phase 0 remains **NOT EXITED**. |
| Independent verification | Focused QA passed with one ODR-06 documentation correction rechecked; see `milestone-1-remediation/15-independent-qa-closure-review.md`. Owner approval/acceptance are recorded in Records A and B. |

## Remaining approval gates

1. Phase 0 exit approval and formal baseline authorization.
2. ADR-006 production APU selection (TetaNES reuse, fresh Rust, or another path).
3. Driver-profile/ABI approval and FamiStudio source/binary/license decisions.
4. Dependency/license/advisory acceptance before baseline or release.
5. External APU trace/ROM conformance before any hardware-accuracy claim.
6. Project-owner approval of shared ADRs/contracts where the documents still mark them proposed or provisional.
7. Preset/effect registry schema freeze and final effect-ID/driver-mapping review.
Milestone 2 final acceptance was recorded on 2026-12-27
(`milestone-2-acceptance.md`; `milestone-2-owner-decisions.md` §7) and
Mandatory Milestone 3 final acceptance was recorded on 2026-12-27
(`milestone-3-acceptance.md`; `milestone-3-owner-decisions.md` §1); neither is
a pending approval gate. The other listed gates remain open/provisional and are
not implied by either acceptance.

## Next milestone

**Mandatory Milestone 2 is formally ACCEPTED on the documented C1–C5 scopes
(owner decision 2026-12-27). Mandatory Milestone 3 is formally ACCEPTED on the
documented A1–A4 scope (owner decision 2026-12-27; 4/4 technical criteria
PASS; focused independent QA PASS).** All limitations, exclusions, provisional
items, and unresolved owner/API-contract items are preserved unchanged; neither
acceptance implies physical NES/analog validation, production driver approval,
export/target-driver parity, ADR-006/Phase 0 resolution, M1/M2 reopening, or
subsequent milestone acceptance. Subsequent milestone decisions remain
separate. The completed M3 implementation and A1–A4 evidence are recorded in
`milestone-3-completion.md` and `milestone-3-independent-qa.md`; remaining M3
gated work is target-driver encoding/parity, approved driver provenance, and
physical-device recovery/latency validation. Milestone 4 may consume the
mock-backed public engine/controller surface under its separate authorization;
already authorized M4 work is unaffected, and M3 acceptance does not imply M4
acceptance or treat M3 as a production strict-export or physical-device
baseline.

**M4 update (2026-12-27):** The owner authorized Mandatory Milestone 4
implementation kickoff. The first usable-composition vertical slice is recorded
in [`milestone-4-progress.md`](milestone-4-progress.md) with independent QA in
[`milestone-4-independent-qa.md`](milestone-4-independent-qa.md); **M4 remains
IN PROGRESS and NOT accepted**, and the current work does not interpret the
kickoff as freezing provisional APIs, approving a production driver, or
authorizing unrelated scope.

**M4 update (2026-12-28):** Blocks 2–3 (autosave/recovery/device recovery,
arrangement/pattern/clipboard/effects) and the M4 completion slice (modes,
menus/settings/job center, shortcut router, keyboard/focus-loss coverage,
standard/stress responsiveness/virtualization evidence, background validation,
mock-export failure injection, monitor scope projections, device selection)
are recorded in [`milestone-4-progress.md`](milestone-4-progress.md) §8–§10.
The completion slice records evidence for original tasks T1–T6 and criteria
A1–A3 for deterministic/measured scope, and includes initial independent QA
remediation for virtualized/bounded arrangement and samples pickers, cached
arrangement summaries, keyboard command-palette focus/selection/Enter, and
modal shortcut blocking (final QA advisory verdict PASS WITH FINDINGS, see
[`milestone-4-completion-independent-qa.md`](milestone-4-completion-independent-qa.md)); explicit limitations remain (the 2026-12-29
[acceptance-preparation record](milestone-4-acceptance-preparation.md) recommends
NOT READY for acceptance pending unmet/scope-qualified original requirements):
host-only rather than approved-reference-hardware performance evidence,
headless/egui rather than physical OS native focus/screen-reader/IME matrix,
no-artifact mock export with real exporter recovery deferred to Phase 8, and
unchanged Phase 0/ADR/license/driver/production-parity gates. **M4 remains IN
PROGRESS and NOT accepted; owner acceptance is separate and not implied.**

**M4 update (2026-12-29):** A1/A2/T5/T6 closure evidence and independent QA
reports are recorded in [`milestone-4-progress.md`](milestone-4-progress.md)
§12–§17 and `milestone-4-a1/a2/t5/t6-independent-qa.md`; the A1/A2/T6 criteria
remain **PARTIAL** (T5 **PASS** for documented scope), and A3/T1–T4 remain
**PASS** for documented scope. The earlier acceptance-preparation/completion
records above are historical snapshots and are superseded by `§12–§17`, the
[final acceptance-readiness assessment](milestone-4-final-acceptance-readiness.md),
the [owner/architect decision package](milestone-4-owner-architect-decision-package.md),
the [owner/architect decision record](milestone-4-owner-decisions.md), and the
[Path A prototype-scope acceptance preparation](milestone-4-path-a-acceptance-preparation.md)
(historical `milestone-4-acceptance-preparation.md` is marked as such). The
owner/architect decisions are documentation/preparation dispositions only; the
`docs/13` acceptance-convention conflict (no explicit rule for formal
acceptance with retained PARTIAL criteria) is recorded and requires separate
owner resolution. **M4 remains IN PROGRESS / NOT ACCEPTED**; no API freeze, ADR
approval, PARTIAL-to-PASS conversion, or formal scope acceptance is made by
these records.

**M4 update (2026-12-29) — formal prototype acceptance:** Owner instruction
“ChipComposer — Formal M4 Prototype Acceptance: Governance Resolution and Owner
Authorization” selected **Option A** and resolved OD-01. Mandatory Milestone 4
is **ACCEPTED — BOUNDED PROTOTYPE SCOPE** per the
[formal acceptance record](milestone-4-formal-acceptance.md) and the
[M4-only governance exception](milestone-4-prototype-acceptance-governance.md)
(cross-referenced from the M4-only disposition note in `docs/13` §6). Preserved
verdicts remain **A3 PASS; T1–T4 PASS; T5 PASS (documented scope); A1 PARTIAL;
A2 PARTIAL; T6 PARTIAL** — no technical verdict was upgraded. Accepted
prototype limitations and OD-02–OD-13 dispositions remain as recorded in the
[owner decisions record](milestone-4-owner-decisions.md) (OD-01 now resolved);
the [Path A preparation record](milestone-4-path-a-acceptance-preparation.md)
is marked superseded while its historical content remains intact. All deferred
verification gates (A1 native/manual; A2 reference/cold/DMC/NFR-AUD-006; T6
native screen-reader/splitter review; T5 physical device matrix; pinned Rust
1.100.1 CI; Phase 7–8 driver/export; M2 audio/hardware obligations) remain
outstanding and are not waived for later release qualification. **ADR-018
remains Provisional — not approved; no API freeze occurred; Project JSON v2
freeze scope unchanged.**

The Project JSON v2 freeze is approved within Record A's exact scope; external
APU conformance and other listed gates remain open.
Phase 2 is a declared prototype scope, not a production accuracy claim.
