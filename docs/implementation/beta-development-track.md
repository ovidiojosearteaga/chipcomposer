# Parallel Beta Development Track

> **Owner execution authorization addendum (2026-12-26):** The project owner
> explicitly authorized execution of BETA-01 together with the first mock-backed
> editor slice (supported Music Domain commands plus native Project JSON v2
> open/save), internal-only. The original planning status below remains as the
> historical 2026-12-24 record. This execution does not change formal milestone
> status, ADR status, Phase 0 exit, framework adoption, or M2/M3 gates, and is
> not milestone acceptance evidence. Results and limitations are recorded in
> [`beta-gui-framework-spike-report.md`](beta-gui-framework-spike-report.md).

**Status:** The track boundaries and first-slice scope are owner-approved
(2026-12-24). The specific GUI implementation task, crate/dependency creation,
and framework adoption are **not approved** by the original 2026-12-24 record;
execution was separately authorized on 2026-12-26 as an internal-only prototype
without framework adoption. See the separately authorized
[GUI spike task packet](beta-gui-spike-task.md). This document is a development
plan, not a product specification, ADR, milestone acceptance record, or
authorization to change shared contracts.

## 1. Purpose and formal-milestone boundary

ChipComposer may develop Beta work in parallel with formal milestones when the
work does not depend on unresolved M2 behavior. Beta work has its own backlog,
task IDs, acceptance evidence, and status. It is **not** evidence for formal
milestone acceptance and cannot change milestone criteria, status, or ADR
status.

Preserve these formal statuses:

- **M1:** accepted and closed within the criteria and limitations recorded in
  Record B. **Record A** separately freezes only its exact Project JSON Schema
  v2 inventory and listed supporting guarantees. The complete Rust API and
  complete mutation-command coverage are not frozen.
- **Phase 0:** **NOT EXITED**. Neither this Beta track nor its GUI spike exits
  Phase 0, selects a framework, or approves the proposed eight-crate workspace.
- **M2:** **BLOCKED** and not accepted. The exact DMC comparator still has all
  **115 mismatch records** visible; the owner classified those records as
  non-tracker-critical only within the approved APU-side scope. This is not a
  comparator pass. Criterion 5's independent all-channel/combined-mixer and
  reproducible PCM/filter evidence remains absent. The 115 records comprise 18
  service-policy, 90 reset/output-unit phase, and 7 fixture-horizon records;
  none is suppressed or normalized. Do not claim Criterion 5 passes. See
  `docs/implementation/milestone-2-owner-decisions.md` and the criterion table
  in `docs/review/milestone-2-remediation-report.md`.
- **ADR-006:** provisional; no production APU selection is implied.
- **M3:** not authorized. Do not start or extend Mandatory M3 before M2 owner
  acceptance. Existing Phase 3 code remains historical prototype work, not
  permission to continue it.

The controlling M2 status and owner dispositions are recorded in
`docs/implementation/milestone-2-owner-decisions.md`,
`docs/review/milestone-2-remediation-report.md`, and
`docs/13-development-roadmap.md:146–182`.

The Beta track does not alter these statuses or authorize a reference harness,
APU replacement, driver, exporter, dependency, crate boundary, or public API.
Continue formal M2 work separately; do not edit or normalize its 115 records or
fixtures as part of Beta work.

## 2. Owner decisions recorded 2026-12-24

- **Approved first-slice scope:** a mock-backed tracker editor using only
  currently supported domain commands and native `.chipcomposer` / Project JSON
  v2 open/save. No audible playback, MIDI, or musical export is included.
- **New Project:** deferred. The first slice does not promise a blank-project
  factory or invent a template/default policy.
- **Distribution:** internal-only. This is not approval for external
  distribution or third-party redistribution.
- **GUI task packet:** preparation of a bounded GUI crate/application-entry
  point/framework-spike packet is authorized. This authorizes the packet only,
  not its implementation, a workspace member, a dependency, framework
  selection/adoption, or Phase 0 exit.

The approved first-slice boundary does not freeze provisional Rust APIs or
expand Record A. The implementation packet and any future implementation still
require explicit review/approval at their stated gates.

## 3. Claim boundaries

Every Beta report and release note must separate these claims:

| Claim | What it can establish | What it does not establish |
|---|---|---|
| **Composition correctness** | Tested canonical project edits, transactions, validation, and persistence for the explicitly supported command subset. | Complete command coverage, correct sound, independent APU conformance, or driver compatibility. |
| **Deterministic software playback** | Repeatable local trace/PCM for fixed inputs, engine/APU version, and renderer configuration, if that path is separately authorized and tested. | Hardware accuracy, independent reference agreement, validated filter quality, or real-device performance. |
| **APU conformance** | Only the hardware/reference scope that passes its existing formal criteria. | M2 is not accepted; local goldens and the limited pulse-only reference result do not establish full conformance. |
| **Strict Target compatibility** | Only a pinned, approved target profile/ABI with verified direct-versus-driver semantics and provenance. | No production driver/profile or parity evidence is currently approved. |

If the UI exercises transport state, the only proposed seam is the existing
`nes-engine::MockPlaybackController`, after its provisional controller contract
is reviewed and its use/dependency is explicitly approved. Label it as mock
transport; do not present it as audible playback. The BETA-01 framework spike
does not need `nes-engine`. Any audible preview or real-time integration must
wait for M2 owner acceptance and separate authorization for the relevant work;
Beta status cannot waive either gate or make that work M2/M3 evidence.

## 4. Current capability inventory

> **Historical inventory note (updated 2026-12-26):** This section records the
> pre-execution state as of 2026-12-24. The owner-authorized 2026-12-26 slice
> added the internal GUI prototype described in
> [`beta-gui-framework-spike-report.md`](beta-gui-framework-spike-report.md);
> the table below is preserved as the historical baseline, not current status.

This is an inventory of bounded components, not a declaration that the desktop
application is Beta-ready.

| Area | Present state | Beta boundary / evidence |
|---|---|---|
| Native project persistence | `ProjectStore`, memory/file stores, Project JSON v2, v1→v2 migration, integrity checks, and atomic file saves exist in `nes-domain`. | Candidate for a narrow Beta workflow within Record A's exact format and store scope. Historical v1 effect semantics have a documented limitation; do not imply general Rust API stability or generic asset-transfer guarantees. Tests include `crates/nes-domain/tests/store.rs`, `migration_golden.rs`, and `public_api.rs`. |
| Domain editing | `DomainSession`, `DomainCommand`, batches, undo/redo, and a bounded set of song/section/order/pattern/note/instrument/sample operations exist. | Use only implemented commands and test the operations exposed by the UI. Reordering, broad metadata edits, create/delete instrument commands, full validation coverage, and complete transactional command coverage are absent or provisional. See `crates/nes-domain/src/command.rs`, `session.rs`, and `docs/implementation/README.md`. |
| Project creation | `Project` is a public data structure, but there is no `Project::new`/`CreateProject` path or approved new-project template policy. | Do not invent defaults in GUI code or mutate a public `Project` literal as a substitute for transactional editing. A Beta promise of “New Project” requires an owner-approved approach and, if needed, a reviewed domain contract change. |
| GUI | No GUI crate, executable, GUI tests, or selected framework exists. | A mock-backed UI prototype is architecturally possible, but creating a GUI workspace member/binary and selecting dependencies requires explicit authorization. ADR-004's egui/eframe choice remains provisional pending its Phase 0 spike. |
| Compiler and software audio | The engine compiler, timeline, offline renderer, mock controller, and CPAL adapter exist as pre-gate prototypes. | Do not start or extend M3. The compiler has a limited effect subset and no injected `DriverProfile`/execution registry; `BandLimitedBox4` is provisional; DMC/status and reference evidence remain limited. The owner-approved CPAL baseline is limited to two optimized 48 kHz runs on one Linux host with a silent timeline. Active-composition, cross-platform, device-recovery, and general performance/latency claims are not established. |
| MIDI | No `nes-midi` crate, backend, input event mock, recording, or MIDI tests exist. MIDI timestamp/onset/quantization and mapping policies remain unresolved. | Optional; omit from the first proposed slice. A later MIDI task needs explicit contract, crate/dependency, policy, and owner approvals. |
| Musical export | No WAV, MIDI, DMC, NSF, or game exporter exists. `ProjectStore` is native project persistence, not a musical export pipeline. | Exclude. Export/driver work requires separate crate, dependency, target, provenance, licensing, and verification decisions. |
| Recovery/autosave | Atomic project save is implemented; autosave and recoverable snapshots are not. | Do not advertise recovery unless separately implemented and tested. |

`docs/08-project-format.md:3–17` still says Record A is awaiting approval, which
conflicts with the later approved Record A and current M1 closure/roadmap
records. For the scope above, the controlling owner records are
`docs/implementation/milestone-1-remediation/12-project-json-v2-freeze-inventory.md`,
`docs/implementation/milestone-1-remediation/13-milestone-1-acceptance-preparation.md`,
and `docs/13-development-roadmap.md:94–109`. This Beta plan does not silently
edit or resolve the stale specification status.

## 5. Proposed dependency-aware sequence

These are candidates for an owner decision, not approved implementation tasks.
Tasks that use only the domain and native persistence can proceed independently
of M2 after their own task/contract gates. Any task using compiler/APU playback
is held until M2 owner acceptance and separate authorization for the relevant
work; it is not authorized as M3 by this plan.

### BETA-01 — GUI crate, application entry point, and framework spike packet

The task packet is authorized for preparation and is recorded at
[`beta-gui-spike-task.md`](beta-gui-spike-task.md). It proposes a narrow,
internal-only, non-production GUI spike to inform a later framework decision.
The packet is not implementation approval. Execution still requires explicit
owner approval of the packet, crate/workspace change, and exact candidate
dependency set. Neither the spike nor its evidence exits Phase 0 or changes
ADR-004.

### BETA-02 — Mock-backed edit-and-persist vertical slice, if separately authorized

Candidate user flow:

1. Open a valid native `.chipcomposer` package containing Project JSON v2,
   required assets, and checksums through the existing `ProjectStore`
   (`LoadSource::Bytes` or file). This is not a raw `project.json` load path or
   a promise of generic asset transfer.
2. Edit only fields covered by current `DomainCommand` operations in a
   five-channel tracker view; apply changes through `ProjectSession`, and
   display command-result diagnostics. `DomainSession::new` requires an
   explicit `DriverProvider`; never infer a capability profile from the
    project's `DriverRef`. The task must state which provider/profile set and
    supported composition mode it supplies. No production driver profile is
    approved; any Strict Target workflow or claim needs a separate owner
    decision. A Composer-mode path is only a candidate, not an already-settled
    application policy.
3. Provide undo/redo for those transactions.
4. Save, close/reopen, and confirm the canonical edit state using the same
   concrete store instance that owns the active project's asset set. On process
   restart, construct a new store and load the complete saved package.
5. If scripted transport is included, use `nes_engine::MockPlaybackController`
   in-memory only, after the roadmap's mock-API approval and the
   controller/compiler contract review noted in the Phase 3 report. It exposes a
   provisional `nes-engine` dependency and only the current `Play`, `Pause`,
   `Stop`, `Seek`, `SetLoop`, and `PanicSilence` commands; it has no note-preview,
   monitoring, meter, gain, or voice-activity command/event. Since `nes-engine`
   transitively brings `nes-apu` and `nes-domain` into the build graph, reviewers
   must explicitly approve that dependency even though this slice must not call
   compiler or APU behavior. They must also determine whether the
   controller/compiler review applies when the compiler is not called; this plan
   does not waive it.

Open a candidate project with a separate candidate store and candidate session.
Swap both into active state only after package load and session initialization
succeed; otherwise discard both candidates. This avoids pairing the old session
with assets from a newly decoded package after a later session-init failure.
The regression case must explicitly cover package decode succeeding and
installing the candidate asset set, followed by `DomainSession` initialization
failing.
For any failed load, migration/session initialization, or save, the UI-level
acceptance test must assert that the active project, revision/history, asset
store, and any mock transport state remain unchanged; the old project must
remain saveable with its correct assets. Use an asset-bearing fixture with
distinct old/candidate asset bytes. After the failed candidate open, save the
old project to a temporary package, load it into a fresh concrete store, and
assert canonical project state plus the exact referenced asset bytes/hashes.
The same concrete store instance owns the active package assets during one
open/edit/save flow; the generic `ProjectStore` trait does not provide generic
asset transfer.

A structurally loadable historical v1 project can still fail current session
initialization with `EFFECT-OPERAND`; do not normalize it or imply it is
editable. The handling policy is still a task gate: the proposed minimum is to
reject entry into the edit session, preserve the current session and its store,
and show the initialization error. This is not an owner-approved read-only
fallback or broader v1 editing promise.

`DomainSession::new` does not return the successful initial validation report.
If the UI requires initial aggregate diagnostics, the task must specify how
existing integrity/effect, static-hardware, and provider-backed validation
passes are composed without duplicating rules or adding an API. If that path is
not approved, limit the initial slice to command-result diagnostics and make no
claim that the UI shows a complete initial validation report.

Keep selection, keyboard routing, and UI state private to the GUI. Do not add
shared APIs, change Project JSON v2, alter effect execution, call `compile_song`,
offline/realtime rendering, `TimelineContext`, the APU, or CPAL. If mock
transport is used, the GUI may depend on `nes-engine` only for the existing
mock/controller surface; do not call the engine compiler or audio paths. If the
mock API gate is not approved, omit transport controls and the `nes-engine`
dependency entirely.

### BETA-03 — Usability and persistence hardening, if separately authorized

Add only owner-prioritized work that remains independent of unresolved M2
behavior, such as keyboard/focus and failure-path handling or tests for commands
already implemented. Do not add `DomainCommand` variants or change domain
semantics without the normal contract-owner review and human approval. An
approved new-project workflow would be a separate task; it is deferred here.
Autosave/recovery is independent of M2 in principle but is not implemented; it
needs its own behavior decision, domain/application ownership, and
recovery/failure tests before it can be claimed.

### Deferred / separately gated

- **Audible preview, playback integration, active CPAL use, or renderer changes:**
  do not include in the first slice. The existing path can produce local
  deterministic traces/PCM through offline rendering or manual stepping for
  tested fixtures under their documented assumptions. Active real-device
  playback, device recovery, and general latency are not established.
  Integrating or extending the path must wait for M2 owner acceptance and any
  separate authorization required for M3 work. A Beta-only label cannot bypass
  those gates or be used as evidence for formal M2/M3 acceptance.
- **Piano roll, MIDI, DMC conversion, musical exports, NSF, game integration,
  and Strict Target compatibility:** separate scope and approvals; none is
  required to unblock the proposed first tracker slice.

## 6. Beta task admission and evidence

Every proposed Beta task needs, before work begins:

- a unique `BETA-*` ID, one accountable owner, and exact writable/forbidden
  paths;
- a statement of whether it depends on an unresolved M2 behavior, M3 work,
  provisional API (including the `nes-engine` mock controller if used), new
  crate/dependency, or product policy;
- its user-visible outcome, current contract status, affected consumers, and
  reviewers;
- specific acceptance tests/evidence and commands, plus a list of claims it
  explicitly does **not** establish;
- required owner decisions or licensing/distribution gates.

If a task encounters an unresolved shared contract or depends on M2 behavior,
pause only that dependent task, present the decision needed, and keep unrelated
Beta work moving. Beta test results remain labeled Beta evidence and are not
retroactively submitted as milestone acceptance evidence.

For a mock-backed editor slice, minimum future evidence should cover a concrete
note/instrument edit through a domain command, canonical state after edit,
undo, redo, and save/reload; a GUI-level failure injection proving the active
project, revision/history, associated asset-store state, and mock state remain
unchanged after failed open/session initialization/save; and a subsequent
save/reload of the original asset-bearing project into a fresh store, checking
canonical project state and asset bytes/hashes; and:

- a keyboard-only tracker workflow with unambiguous focus routing between
  cells/fields and other controls;
- physical/logical key behavior on a non-US layout, visible focus, and scalable
  text;
- AccessKit/platform automation and screen-reader announcements for cells and
  diagnostics;
- high-contrast behavior and non-color channel identification;
- textual alternatives and navigation for diagnostics; and
- visible-row virtualization rather than one widget per project event.

The actual OS/screen-reader matrix remains unresolved; test on the available
approved environment and report gaps without implying cross-platform
accessibility. Tests must use no audio device.

The Beta UI must not imply that every structurally loadable project opens as an
editable session. The historical v1 effect-limited fixture may migrate and
then fail session initialization. Before implementation, the owner must decide
whether the UI rejects such a project while preserving the current session (the
proposed minimum) or supports a read-only diagnostic view. Do not normalize
historical data or claim broader v1 editability without an approved
product/domain decision. Do not claim autosave/recovery unless separately
implemented and tested.

## 7. Remaining gates before implementation

1. Review and explicitly approve execution of BETA-01, including the proposed
   workspace-member/application-entry-point changes and exact framework
   candidate/dependency set. Packet preparation is authorized; implementation
   and dependency adoption are not.
2. Before BETA-02, specify the injected `DriverProvider` and supported project
   mode; do not infer a driver profile from project data. Decide whether the UI
   needs initial aggregate diagnostics. If so, review a valid composition of
   existing validation passes; otherwise defer the initial diagnostics panel.
3. Before BETA-02 uses the existing engine mock, complete the roadmap's mock-API
   approval and the controller/compiler contract review noted in the Phase 3
   report; decide whether the GUI may depend on that provisional API and its
   transitive crate graph. Also resolve whether that review gate applies when
   no compiler API is called. Otherwise omit transport controls and the
   `nes-engine` dependency.
4. Before BETA-02, decide the historical v1 session-initialization failure
   behavior. The proposed minimum is to keep the current session and asset
   store and report the failure; read-only viewing is a separate product
   choice.
5. Keep the Beta internal-only. Any move toward external distribution requires
   separate project/dependency-license and distribution decisions.

The first-slice scope is approved, but no GUI implementation task is authorized
by that approval or by the BETA-01 packet-preparation authorization. Continue
to preserve all formal milestone and ADR gates.
