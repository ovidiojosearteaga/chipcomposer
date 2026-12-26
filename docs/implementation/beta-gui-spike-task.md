# BETA-01 — GUI Crate and Framework Spike

**Status:** Task packet prepared under owner authorization dated 2026-12-24.
**Execution authorized by the project owner on 2026-12-26** for the internal-only
spike and the owner-authorized mock-backed editor/domain-persistence slice
(supported Music Domain commands and native Project JSON v2 open/save).
Execution results, provisional dependency pins, and remaining gates are in
[`beta-gui-framework-spike-report.md`](beta-gui-framework-spike-report.md).
Formal milestone status, ADR status, framework adoption, and Phase 0 exit are
unchanged.

## 1. Task contract

| Field | Contract |
|---|---|
| Objective | Prepare a small, internal-only desktop GUI spike to evaluate a framework and the feasibility of a five-channel tracker surface for the approved Beta editor scope. |
| Accountable owner | `chipcomposer-gui` specialist. |
| Reviewers | Rust Architect (crate/dependency boundary and ADR gate); QA & Verification (evidence and testability); project owner (scope, exact dependency/candidate authorization, and eventual framework decision). |
| Skills | `chipcomposer-rust-architecture` for crate/dependency/decision-status review. No GUI-specific Skill is available; the GUI specialist profile owns UI implementation. If scope expands to domain integration, stop and prepare a revised task requiring `chipcomposer-music-domain` review. |
| Authorization currently granted | Preparation of this task packet (2026-12-24) and, per explicit owner authorization dated 2026-12-26, internal-only execution of the bounded spike and the owner-authorized mock-backed editor/domain-persistence slice. See the report. |
| Authorization not granted | Framework adoption/selection, irreversible dependency adoption, Phase 0 exit, M3 work, external distribution, audible playback, MIDI, musical export, New Project, or production driver/APU claims. |
| Formal milestone status | M1 accepted/closed within its stated limits; M2 **BLOCKED**; ADR-006 provisional; Phase 0 **NOT EXITED**; no M3 start/extension. No spike result is milestone evidence. |

The approved Beta boundary is an internal mock-backed tracker editor using
currently supported domain commands and native Project JSON v2 open/save, with
no audible playback, MIDI, or musical export. “New Project” is deferred. This
spike evaluates GUI feasibility only; a later BETA-02 editor implementation
requires its own explicit task approval.

> **Execution addendum (2026-12-26):** The owner's execution authorization
> explicitly includes domain-command editing and native Project JSON v2
> open/save in the internal mock-backed first slice. Those results are recorded
> in the report as owner-authorized combined execution, not as BETA-01-only
> spike evidence or as a new formal task-packet approval. Execution added the
> GUI-local modules `src/editor.rs` and `src/workspace.rs` inside the new crate
> for the authorized persistence/domain and workspace-layout work, and used the
> available compatible 0.38.1/0.23.0 candidate tier because the 0.37/0.22
> research tier was unavailable; exact tier approval remains an owner gate.
> Deterministic fixture data is test-only in `tests/common/fixture.rs` (rather
> than the proposed `src/spike_fixture.rs`) and is not exported by the
> production library.

## 2. Scope for a future approved execution

The spike should be deliberately disposable/non-production and demonstrate:

1. A runnable single-window application entry point.
2. A five-channel tracker view using a local deterministic fixture, with
   visible-row virtualization rather than one widget per project event.
3. Keyboard navigation/edit interaction sufficient to evaluate cell/field
   focus, physical-key versus logical-key behavior, and non-US layouts.
4. Accessible semantics and an evidence path for AccessKit/platform
   automation and screen-reader announcements for tracker cells and
   diagnostics.
5. Visible focus, scalable text, high-contrast behavior, non-color channel
   identification, and textual alternatives/navigation for diagnostics.
6. If the selected candidate includes dockable workspace/layout support, bounded
   workspace-layout save/restore and reset behavior; otherwise, explicitly
   report layout persistence as outside scope and unrun.
7. A concise report of framework/dependency fit, limitations, and unrun
   platform/accessibility checks.

This is a framework/interaction spike, not the completed Beta editor. The
fixture is UI test data, not evidence of canonical project editing, composition
correctness, playback, or APU behavior. Project persistence and domain command
integration belong to a separately approved BETA-02 task after the framework
decision.

### Explicit exclusions

- No `nes-engine`, `nes-apu`, or `nes-audio-output` dependency in BETA-01.
- No compiler, timeline, transport, real/mock playback-controller, offline
  render, CPAL, MIDI, exporter, driver, APU reference, or hardware code.
- No new domain command/API, diagnostics contract, Project JSON v2 change,
  schema migration, or direct public-field mutation.
- No autosave/recovery, blank-project factory, piano roll, instrument/sample
  authoring workflow, musical export, or Strict Target claim.
- No M2 fixture/report/115-record comparator/golden changes and no M3 work.
- No claim that the spike selects a framework, resolves ADR-004, exits Phase 0,
  or meets cross-platform accessibility/performance requirements.

If a later editor task proposes transport controls using
`nes_engine::MockPlaybackController`, stop and obtain the required review of
that provisional controller API. The roadmap requires mock APIs to be approved
(`docs/13-development-roadmap.md:341–343`); the Phase 3 report separately
records controller/compiler contract review
(`docs/implementation/phase-3-domain-engine-integration.md:133–134`). The later
task must state explicitly that it will not call compiler or audio paths;
otherwise omit transport controls and the `nes-engine` dependency. Even mock-only
use brings the `nes-engine` transitive dependency graph, including `nes-apu` and
`nes-domain`, into the build and needs explicit review/approval.

## 3. Candidate framework and dependency gate

ADR-004's egui/eframe plus `egui_dock` proposal is a **candidate under
consideration, not a selection**. No exact dependency versions have been
approved. AccessKit and `egui_kittest` are also candidates named by ADR-004,
not authorized dependencies.

Before any code execution, the owner must review and explicitly authorize:

1. The exact framework candidate(s) and pinned versions to evaluate.
2. Creation of `chipcomposer-gui` as a workspace member and the binary entry
   point.
3. Each dependency after maintenance, license, platform/native dependency, and
   accessibility/test-surface review.

Do not silently substitute another framework or add a dependency for
convenience. A failed or inconclusive spike returns findings to the owner; it
does not auto-select Iced, Slint, or another alternative. Any framework
adoption requires a later human decision and appropriate ADR disposition.

## 4. Proposed path ownership

These are the **proposed writable paths only after BETA-01 execution is
separately approved**:

- `Cargo.toml` — add the approved workspace member and only approved shared
  dependency/version entries.
- `Cargo.lock` — generated update from approved dependency resolution; never
  hand-edit.
- `crates/chipcomposer-gui/Cargo.toml`
- `crates/chipcomposer-gui/src/main.rs`
- `crates/chipcomposer-gui/src/lib.rs`
- `crates/chipcomposer-gui/src/app.rs`
- `crates/chipcomposer-gui/src/tracker.rs`
- `crates/chipcomposer-gui/src/spike_fixture.rs`
- `crates/chipcomposer-gui/tests/**`
- `docs/implementation/beta-gui-framework-spike-report.md`

### Forbidden paths and boundaries

- Do not edit `crates/nes-hardware/**`, `crates/nes-domain/**`,
  `crates/nes-engine/**`, `crates/nes-apu/**`, or
  `crates/nes-audio-output/**`.
- Do not edit `docs/16-api-contracts.md`, `docs/17-architecture-decision-records.md`,
  formal milestone criteria/status, M2 remediation records, or any verification
  fixtures as part of the spike.
- Do not add `nes-midi`, `nes-export`, `driver/`, an APU reference harness, or a
  second interpretation of domain/hardware behavior.
- If an existing API or contract blocks the spike, stop and request a scoped
  review; do not broaden paths or make a private copy of the contract.

The GUI remains a leaf. It owns view state, selection, input routing, and
application orchestration. No GUI types or state enter domain, engine, APU, or
device-output APIs.

## 5. Inputs, interfaces, and dependencies

### Inputs

- Owner-approved first-slice boundary in
  `docs/implementation/beta-development-track.md`.
- Proposed GUI requirements in `docs/05-ux-ui-specification.md` and framework
  candidates/gates in ADR-004 and `docs/18-rust-technology-stack.md`.
- Current workspace membership in root `Cargo.toml` (five crates only).
- No product/backend behavior beyond the listed spike scope.

### Interface status

| Interface | Status and permitted use |
|---|---|
| `Project` / `ProjectSession` / `DomainCommand` | Existing domain interfaces; Rust API and command completeness remain provisional. Not needed for the fixture-only spike. A later editor task must use commands for document edits and must not mutate through GUI-local duplicate semantics. |
| `ProjectStore` | Existing persistence boundary. Record A's exact Project JSON v2 scope is approved; this spike does not integrate or expand it. |
| `PlaybackController` / `MockPlaybackController` | Provisional `nes-engine` surface; excluded from BETA-01. Use in a later task only after the required controller/API review and explicit dependency decision. |
| GUI framework | Unselected. ADR-004 is provisional pending a spike and human decision. |
| Workspace crate boundary | Proposed, not approved for implementation. This task packet does not add a crate. |

### Dependencies

- Owner approval of the packet for execution.
- Owner approval of the exact candidate framework/dependency versions and new
  workspace member.
- Dependency/license/maintenance/platform review before addition.
- Rust Architect review of the leaf boundary and requested workspace/dependency
  changes.
- QA review of the spike evidence plan.
- If any domain or engine integration is added, stop and prepare a revised task
  packet with the appropriate subject-owner review; it is not in this scope.

## 6. Acceptance evidence and commands

If execution is later approved, the spike report must include:

- exact Rust/framework/dependency versions and license/native dependency
  findings;
- build/run result on the actual available host, without implying a supported
  OS matrix;
- tests or recorded manual evidence for the criteria in §2;
- keyboard-only workflow evidence, explicit focus paths, and physical/logical
  key behavior; report non-US-layout checks as unrun if the environment is
  unavailable;
- accessibility evidence for semantic cells/diagnostics and screen-reader
  output; do not treat a custom canvas alone as accessible;
- if a dockable-layout candidate is used, workspace-layout save/restore and
  reset evidence; otherwise explicitly mark these checks out of scope/unrun;
- virtualization evidence on a declared fixture size, with no new performance
  budget invented by this task;
- failures, limitations, and unavailable checks;
- a clear statement that the spike is not production framework adoption,
  Phase 0 exit, milestone acceptance evidence, or an audio/APU claim.

Expected code-check commands after an approved crate exists:

```text
cargo fmt --all -- --check
cargo check -p chipcomposer-gui --locked
cargo test -p chipcomposer-gui --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo build --workspace --locked
cargo doc --workspace --no-deps --locked
cargo deny check
```

`cargo test --workspace --locked --no-fail-fast` must report all failures
accurately. The latest existing M2 workspace report is **286 passed, 1 failed,
1 ignored**; the sole failure is the exact DMC comparator with 115 visible
mismatches. It is not a Beta pass and is not changed by this task. The current
implementation status says `cargo-deny` was unavailable in the last remediation
environment; if still unavailable, record that check as unrun/blocked rather
than passed. No tests have been run for this packet.

## 7. Review and approval sequence

1. The project owner reviews this exact packet and decides whether to authorize
   execution, the crate boundary, and candidate dependency set.
2. The GUI specialist implements only the approved paths/scope.
3. Rust Architect reviews the dependency direction and framework boundary;
   QA independently reviews spike evidence; the GUI owner reviews UX criteria.
4. The spike report returns to the project owner. Only the owner may decide
   framework adoption or a later editor implementation task.

Do not use `--auto` for any approval-gated dependency or crate operation.
