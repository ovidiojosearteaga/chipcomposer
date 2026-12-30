# Mandatory Milestone 4 — Owner/Architect Decision Package and Minimum Acceptance Path

**Date:** 2026-12-29  
**Nature:** Documentation-only decision-preparation package. It records choices,
consequences, recommendations, and paths; it does **not** make owner/architect
decisions, accept scope, approve or freeze any contract/ADR, modify source,
tests, fixtures, acceptance verdicts, or prior QA records, or accept/close M4.

**Evidence basis:** `milestone-4-final-acceptance-readiness.md` (authoritative
latest readiness assessment), `milestone-4-progress.md` §1–§16, the A1/A2/T5/T6
independent QA reports, `NATIVE_A1_VERIFICATION.md`,
`T6_SCREEN_READER_VERIFICATION.md`, the original `docs/13` §6 contract, and
`docs/04`/`docs/12`/`docs/09`/`docs/15`/`docs/16`/`docs/17`. Current code/test
snapshot remains **564 workspace / 149 GUI release / 61 focused passed** (latest
T6 QA re-review); no source/tests changed since.

## 1. Executive summary

- All M4 implementation and deterministic verification work is complete for the
  documented prototype scope; **no implementation work is required** to reach
  an owner/architect acceptance decision. No must-fix implementation defect is
  recorded in any current QA report.
- Current verdicts remain **A3 PASS; T1–T4 PASS; T5 PASS** (documented scope,
  non-blocking F1–F5 + provisional-contract governance open); **T6 PARTIAL;
  A1 PARTIAL; A2 PARTIAL**. None is downgraded, upgraded, or reinterpreted here.
- The remaining items are: (a) explicit owner/architect **scope decisions**,
  (b) **external/manual/native/reference verification** (A1 five cases, A2
  reference/cold/DMC limits, T6 native screen-reader), and (c) **provisional
  API documentation/governance reconciliation** (docs/16/docs/09/ADR/change-log)
  or explicit prototype-scope acceptance.
- **Recommended path: Path A — Explicitly Accepted Prototype Scope.** It is the
  smallest auditable path: it preserves every existing PASS and PARTIAL verdict,
  records the limitations transparently, requires documentation/decision
  records (no code changes), keeps all Rust APIs provisional/unfrozen, and
  defers strict native/reference evidence to the later Phase 0/ADR-004/Phase 9
  gates where it remains mandatory. It must **not** be described as proof of
  complete native-platform compatibility.
- Path B (strict external verification) is documented in full for an owner who
  requires all outstanding native/manual/reference evidence before M4
  acceptance; it requires owner-provided reference rigs, package installs,
  physical input, reference multi-OS runs, and a driver/layout decision before
  a hardware-valid DMC fixture can exist.
- **M4 remains IN PROGRESS / NOT ACCEPTED.** Formal acceptance remains a
  separate owner action after the decisions/records in this package are made.

## 2. Current M4 verdicts (preserved)

| Criterion/task | Original requirement | Preserved verdict | Authoritative record |
|---|---|---|---|
| **A1** | Complete keyboard-only tracker workflow and native focus/stuck-note tests | **PARTIAL** (core executed native focus/stuck-note evidence + deterministic workflow PASS; no must-fix; five supporting `docs/12` §8 manual/native cases unexecuted) | `milestone-4-a1-independent-qa.md` §§1–7; progress §12 |
| **A2** | Standard/stress fixture UI responsiveness and virtualization targets pass | **PARTIAL** (host warm responsiveness/virtualization and 10-run protocol PASS; no must-fix; no approved reference baseline/cold I/O; structural DMC fixture) | `milestone-4-a2-independent-qa.md` §§1–13; progress §13 |
| **A3** | Project/device failures and mock-export failure injection preserve session; Phase 8 real exporter recovery; no GUI hardware-rule duplication | **PASS** (current M4 scope) | Completion QA final PASS WITH FINDINGS; progress §10 |
| **T1** | eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PASS** (deterministic scope) | Completion QA final; T6 modal/accessibility coverage; progress §10/§15 |
| **T2** | Domain session selection/undo wiring and project new/open/save/recovery | **PASS** (deterministic scope) | Block 2 QA final PASS WITH FINDINGS; progress §8 |
| **T3** | Section/order arrangement and independent channel pattern management | **PASS** (deterministic scope) | Block 3 QA final PASS WITH FINDINGS; progress §9 |
| **T4** | Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PASS** (deterministic scope) | Completion/Block 3 QA; progress §9/§10 |
| **T5** | Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PASS** (no must-fix; non-blocking F1–F5 and provisional-contract governance open) | `milestone-4-t5-independent-qa.md` §§1–9; progress §14 |
| **T6** | Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL** (deterministic AccessKit/kittest scope PASS; native manual screen-reader NOT RUN; `egui_dock` splitter limitation documented/mitigated) | `milestone-4-t6-independent-qa.md` §§1–8; progress §15 |

**Deliverable:** functional Rust desktop tracker controlling mock and real
engines through the same API is implemented/tested (mock + CPAL host evidence);
this is prototype-scope evidence only.

**Evidence inconsistencies found (reported, not "fixed" by altering evidence):**
1. `milestone-4-acceptance-preparation.md` is stale: it records the pre-A1/A2/
   T5/T6 481-test snapshot and older T5/T6 dispositions. It is preserved
   unchanged as a historical record; `milestone-4-progress.md` §12–§16 and the
   A1/A2/T5/T6 QA reports supersede it. No verdict in it should be read as
   current.
2. `docs/implementation/README.md` M4 table row still points primarily to the
   stale acceptance-preparation record and completion-slice state; a short
   2026-12-29 update note (not a rewrite of prior evidence) is added to reference
   this package and current §12–§16 records.
3. Different QA reports record different chronological test counts (e.g. 518,
   521, 557, 564 workspace) because each was executed at its own snapshot; the
   current verified snapshot is **564 passed / 0 failed / 8 ignored** and GUI
   release **149 passed / 0 failed / 2 ignored**. This is chronological
   snapshot evolution, not a contradictory current result.
4. No current source/QA inconsistency affects a preserved PASS/PARTIAL verdict;
   T6 N1 (test count in the verification note) was already corrected to 7.

## 3. Consolidated owner/architect decision register

**Classification of decisions:** scope acceptance decisions are OD-01, OD-02,
OD-03, OD-04, OD-05, OD-06, OD-07, OD-11, OD-12; provisional API governance is
OD-09; public API/contract freeze is OD-10; external verification requirements
are recorded in OD-02/OD-04/OD-05/OD-06/OD-07/OD-08/OD-12; known limitations
accepted without code are in §3.1. No decision below is made on the owner's or
architect's behalf.

### OD-01 — M4 acceptance scope and external project-gate boundary
1. **Requirement/criterion affected:** Entire M4 deliverable and A1–A3; `docs/13` §6; `docs/15` Q-04; Phase 0/ADR/license/driver/export gates.
2. **Why necessary:** The owner must choose prototype-scope acceptance (Path A) vs strict full external evidence (Path B) and confirm which external project gates do/do not condition M4 acceptance.
3. **Owner/architect:** **Project owner** (formal acceptance authority; architect advisory).
4. **Alternatives:** (a) Accept M4 on documented prototype scope (Path A) with PARTIAL verdicts retained; (b) require strict external verification (Path B); (c) condition M4 on Phase 0/ADR/license/driver/export gates (not recommended; those are separate milestones/gates).
5. **Consequences:** Path A is smallest and preserves transparency if limitations/decisions are recorded; Path B requires external rigs/native verification/time; option (c) expands M4 beyond its contract and blocks on unrelated gates.
6. **Recommended option:** **Path A** (prototype-scope acceptance) with explicit recorded limitations and later release gates retained; **do not** treat it as native-platform compatibility or production readiness.
7. **Documentation affected:** Owner acceptance/decision record; `milestone-4-progress.md` acceptance entry; README update; no numbered spec change unless authorized.
8. **Approval required before proceeding:** **Yes** — owner's formal acceptance decision and recorded scope.
9. **Changes formal acceptance scope:** This *is* the scope/boundary decision: Path A accepts prototype scope; Path B does not narrow it. Does not accept M4 by itself.

### OD-02 — A1 remaining native/manual matrix disposition
1. **Requirement/criterion affected:** A1 “Complete keyboard-only tracker workflow and native focus/stuck-note tests”; `docs/12` §8 (physical-key release on focus loss/window deactivation/dock drag; no repeats/stuck notes; US/Dvorak/AZERTY and IME cases); §9–§10 native platform tests; `docs/17` ADR-004 exit criteria.
2. **Why necessary:** Executed native focus/stuck-note evidence and deterministic workflow PASS, but five supporting manual cases (live Dvorak/AZERTY, real IME, native Wayland key input, hardware repeat, physical dock drag) are unexecuted environment limitations.
3. **Owner/architect:** **Both** — owner decides acceptance-scope disposition; architect interprets `docs/12` §8/ADR-004 native test requirement.
4. **Alternatives:** (a) Run the five manual scenarios before M4 acceptance (Path B); (b) explicitly accept executed native core + deterministic logic coverage for M4 while retaining the five cases as pre-release/Phase 9 gates (Path A); (c) require only a subset (e.g., physical repeat/dock drag) if owner prioritizes.
5. **Consequences:** (a) strongest evidence but requires owner layouts/IME/physical input setup; (b) no implementation change, A1 stays PARTIAL, strict native matrix remains owed later; (c) partial evidence with explicit residual list.
6. **Recommended option:** Under Path A, **explicitly accept the documented A1 limitations for M4** and retain all five manual/native cases as mandatory release/Phase 9/ADR-004 gates; keep A1 PARTIAL. If owner elects strict A1, execute the procedures in §8/Path B.
7. **Documentation affected:** Owner decision/acceptance record; progress acceptance note; `NATIVE_A1_VERIFICATION.md` status cross-reference; no source/test change.
8. **Approval required before proceeding:** **Yes** — owner scope acceptance or authorization to execute manual tests/config.
9. **Changes formal acceptance scope:** Yes under Path A (prototype scope with A1 PARTIAL retained); no narrowing of `docs/12` gates, which remain future gates.

### OD-03 — A1 preview product limitations acceptance
1. **Requirement/criterion affected:** A1 keyboard/native focus/stuck-note scope; preview audition product surface.
2. **Why necessary:** `NATIVE_A1_VERIFICATION.md` §6 documents preview limits: opt-in physical-key audition; chromatic pulse/triangle only (Noise/DMC not auditioned); DMC preview returns typed `DmcPreviewUnsupported`; requires an already-ready `PlaybackController`; triangle stop uses canonical `$4008=0x00` and concurrent triangle preview can retain held-DAC state.
3. **Owner/architect:** **Project owner** (product-scope acceptance).
4. **Alternatives:** (a) Accept disclosed preview limits for M4 as prototype behavior; (b) require Noise/DMC audition, auto-open path, or exact triangle instant silence before M4 acceptance (would be new implementation/product scope, not an existing defect).
5. **Consequences:** (a) no code work, transparent limits; (b) adds implementation work/tests beyond current A1 scope and could conflict with hardware truth (triangle held-DAC).
6. **Recommended option:** **Accept the documented preview limits** for M4; they are consistent with existing hardware/API constraints and are not must-fix defects.
7. **Documentation affected:** Owner decision record; progress/A1 acceptance note.
8. **Approval required before proceeding:** **Yes** — owner acknowledgement if these limits are cited as part of M4 acceptance.
9. **Changes formal acceptance scope:** No new code/scope; records accepted prototype limitation.

### OD-04 — A2 reference-desktop/≥10-run baseline requirement
1. **Requirement/criterion affected:** A2; `docs/04` §1 reference desktops (Windows/macOS/Linux CPU/RAM/OS/audio API/device/build profile, ≥10 measured runs); NFR-UI-001/004 reference systems/provisional targets; `docs/15` Q-04.
2. **Why necessary:** Host warm measurements pass comfortably, but no owner-approved reference desktop/baseline exists; Phase 0 has not exited.
3. **Owner/architect:** **Both** — owner approves rigs/reference scope; architect verifies workload/measurement protocol.
4. **Alternatives:** (a) Define/approve reference rigs and run the documented ≥10-run protocol on them (Path B); (b) explicitly scope-accept host/developer measurements for M4 A2, retaining reference-system gate for Phase 0/Phase 9; (c) approve only a Linux reference rig (narrower than docs/04's three-OS wording; requires explicit interpretation).
5. **Consequences:** (a) requires external Windows/macOS/Linux hardware and time; (b) no new verification, A2 stays PARTIAL, reference gate remains owed; (c) partial reference evidence with explicit scope reduction.
6. **Recommended option:** Under Path A, **accept host/structural evidence for M4 A2** and keep approved reference desktops/≥10-run baseline as a Phase 0/Phase 9 gate. If owner wants reference evidence, approve explicit rigs and use Path B commands.
7. **Documentation affected:** Owner/architect decision record; progress acceptance note; optional Phase 0/Q-04 future record.
8. **Approval required before proceeding:** **Yes** — owner rig/scope decision; no rig can be invented.
9. **Changes formal acceptance scope:** Yes under Path A (A2 PARTIAL retained; reference gate deferred, not waived).

### OD-05 — A2 cold-cache I/O requirement/protocol
1. **Requirement/criterion affected:** A2; `docs/04` §1 warm/cold I/O distinction; NFR-UI-004 provisional warm load/save thresholds.
2. **Why necessary:** Only warm page-cache load/save measurements exist; `load_first` and `load_warm` are both warm in the current benchmark.
3. **Owner/architect:** **Both** — architect defines controlled-cold protocol; owner accepts scope or provides reference rig execution.
4. **Alternatives:** (a) Run controlled cold I/O on approved reference rigs (fresh boot or explicit cache drop) with documented samples (Path B); (b) scope-accept warm host evidence for M4 and defer cold protocol to reference/Phase 9; (c) approve a host cold run (requires root cache drop/fresh boot; still non-reference).
5. **Consequences:** (a) formal evidence; (b) no new work, cold-I/O gap remains documented; (c) cheap local additional data but not a reference-system claim.
6. **Recommended option:** Under Path A, **accept warm host evidence for M4** and defer controlled cold protocol to reference rigs; if cold evidence is desired immediately, owner can authorize the controlled procedure in §8 on this host (noting non-reference status).
7. **Documentation affected:** Owner/architect decision record; benchmark script notes/progress (no script change required for deferral).
8. **Approval required before proceeding:** **Yes** if running cache-drop/root or changing benchmark scope.
9. **Changes formal acceptance scope:** Yes under Path A (cold gap retained as future gate).

### OD-06 — A2 structural stress DMC fixture vs hardware-valid bank layout
1. **Requirement/criterion affected:** A2; `docs/04` §1 stress fixture “largest permitted DMC bank layout”; `docs/10` driver/mapper-dependent DMC budget; `docs/01` 16 KiB `$C000…$FFFF` window; ADR-011 provisional driver.
2. **Why necessary:** Existing stress fixture is structural/synthetic (1,024 sample records of max 4,081-byte `16L+1`, synthetic hashes, overlapping placements, no assets); no production driver/layout is approved, so a hardware-valid “largest permitted bank” is undefined. 1,024 × 4,081 bytes cannot fit disjointly in 16 KiB.
3. **Owner/architect:** **Both** — architect/driver decision for a production mapper/layout; owner approval/licensing scope; owner acceptance of structural fixture for M4 UI.
4. **Alternatives:** (a) Explicitly accept structural/synthetic stress fixture for M4 A2 UI virtualization (recommended Path A); (b) approve a production driver/mapper layout and commission a hardware-valid DMC bank/package fixture with real assets/hashes/placements (future fixture/validation work; Path B/strict); (c) drop DMC sample count from stress scope (not consistent with docs/04 wording without explicit scope decision).
5. **Consequences:** (a) no work, honest UI-virtualization evidence but not a package/hardware-valid bank; (b) requires driver/ADR decision, real assets, fixture/validation changes and is beyond current task; (c) changes fixture wording.
6. **Recommended option:** **Accept structural/synthetic stress fixture for M4 A2** and retain hardware-valid DMC bank validation for the approved driver/Phase 7–8 gates; **do not** claim hardware-valid bank evidence.
7. **Documentation affected:** Owner/architect decision record; progress/A2 acceptance note; `m4_fixtures.rs` docs remain honest (no code change).
8. **Approval required before proceeding:** **Yes** — explicit scope acceptance or driver/layout decision; fixture work is prohibited in this task.
9. **Changes formal acceptance scope:** Yes under Path A (structural fixture accepted; A2 PARTIAL retained).

### OD-07 — A2 10-minute rendered-audio workload scope
1. **Requirement/criterion affected:** A2 vs `docs/04` §1 standard-fixture “10 minutes of rendered audio”; NFR-AUD-006.
2. **Why necessary:** QA classifies the 10-minute workload as an audio/real-time workload outside GUI responsiveness/virtualization; it is unmeasured under NFR-AUD-006.
3. **Owner/architect:** **Both** — architect confirms A2/NFR ownership boundary; owner accepts scope.
4. **Alternatives:** (a) Keep 10-minute rendered audio outside A2 as NFR-AUD-006/Phase 9/M2 C4 audio-lane evidence (recommended Path A); (b) require a 10-minute reference playback run as part of M4 acceptance (strict docs/04 fixture reading; Path B/audio lane).
5. **Consequences:** (a) no new M4 work, no NFR-AUD-006 claim; (b) requires reference-device playback/soak procedure and evidence, outside GUI responsiveness tests.
6. **Recommended option:** **Keep out of A2 scope**; record NFR-AUD-006 as separate audio/release gate. Do not cite A2 as evidence for NFR-AUD-006.
7. **Documentation affected:** Owner/architect decision record; progress/A2 note; future Phase 9 audio evidence record.
8. **Approval required before proceeding:** **Yes** if owner requires it for M4; otherwise architect boundary confirmation is enough.
9. **Changes formal acceptance scope:** Yes only if owner pulls it into M4; recommendation does not change A2 original wording beyond clarified boundary.

### OD-08 — Pinned Rust toolchain 1.100.1 / CI reproducibility
1. **Requirement/criterion affected:** Reproducible verification environment (`docs/04`/`docs/12`); repo `rust-toolchain.toml` pin 1.100.1; CI `.github/workflows/ci.yml` uses 1.100.1.
2. **Why necessary:** All current host runs used system Rust/Cargo 1.101.0 because pinned 1.100.1 is unavailable; `rustup` is absent. Uncommitted work has no recorded pinned CI run.
3. **Owner/architect:** **Project owner** (waiver/environment decision; CI/commit action).
4. **Alternatives:** (a) Record a temporary owner waiver accepting current host 1.101.0 evidence for M4 while retaining pinned CI as release baseline; (b) install Rust 1.100.1 locally (e.g. via rustup) and rerun required commands; (c) commit/push current snapshot to run CI pinned at 1.100.1 (requires owner git action; not authorized by this task).
5. **Consequences:** (a) quickest, transparent environment deviation; (b) local pinned evidence but requires install/network; (c) strongest reproducible evidence but requires commit/push and CI run.
6. **Recommended option:** **Record explicit waiver for M4 with pinned CI required before release**; if owner wants immediate pinned evidence, run CI after commit or install 1.100.1 and rerun verification.
7. **Documentation affected:** Owner decision/acceptance record; progress verification note.
8. **Approval required before proceeding:** **Yes** — owner waiver or commit/toolchain-install authorization.
9. **Changes formal acceptance scope:** No criterion scope change; records verification-environment caveat.

### OD-09 — T5 provisional contract reconciliation and API governance
1. **Requirement/criterion affected:** T5 PASS scope; `docs/16` proposed Rust contracts (“does not freeze complete Rust public API”; contract changes require updating doc + ADR); `docs/09`; `docs/04` NFR-QA-002; `docs/17` ADR records; `docs/review/10-specification-change-log.md`.
2. **Why necessary:** T5 added additive observation/validation APIs and A1 added preview APIs without reconciling docs/16/docs/09/ADR/change-log; T5 QA records open governance gate (not functional blocker). Exact API deltas and document matrix are in §7.
3. **Owner/architect:** **Both** — architect authors/approves contract documentation and ADR/change-log disposition; owner authorizes numbered-spec/ADR edits or explicitly scope-accepts prototype surface.
4. **Alternatives:** (a) Authorize documentation-only reconciliation of docs/16 + docs/09 + a provisional ADR/change-log entry (recommended); (b) explicitly scope-accept the unfrozen prototype APIs for M4 and defer docs edits; (c) freeze/approve the APIs/ADRs (not recommended; requires separate explicit decision and wider review).
5. **Consequences:** (a) transparent, auditable, no API behavior change or freeze; (b) faster but docs remain inconsistent with implementation; (c) freezes surface prematurely and is beyond M4 acceptance need.
6. **Recommended option:** **Authorize documentation-only reconciliation plus provisional ADR/change-log record, keeping all M4 APIs provisional/unfrozen**; no freeze/ADR approval implied. Alternative (b) only if owner explicitly chooses prototype scope acceptance without doc edits.
7. **Documentation affected:** `docs/16-api-contracts.md`; `docs/09-audio-engine-specification.md`; `docs/17-architecture-decision-records.md` and/or `docs/review/10-specification-change-log.md`; implementation note/progress if needed.
8. **Approval required before proceeding:** **Yes** — numbered-spec/ADR/change-log edits require explicit owner/architect authorization.
9. **Changes formal acceptance scope:** No API scope change; resolves governance prerequisite/records open gate.

### OD-10 — Public Rust API/contract freeze status during M4
1. **Requirement/criterion affected:** `docs/16` status (proposed contracts; Project JSON v2 separately frozen); `docs/16` OD-04 public-field classification/ODR-02 provisional policy; docs/17 ADR-004/006/011 provisional; T5/A1 additive APIs.
2. **Why necessary:** The owner/architect must confirm whether M4 acceptance is intended to freeze any Rust API/field/method or only reconcile/document extensions provisionally.
3. **Owner/architect:** **Both** — architect recommends contract-status treatment; owner holds any freeze decision.
4. **Alternatives:** (a) Keep all Rust APIs provisional/unfrozen; only Project JSON v2 existing scoped freeze remains (recommended); (b) freeze selected M4 APIs after review (requires an explicit freeze scope/inventory/ADR and is not requested by M4 wording); (c) freeze everything (not appropriate; broader than M4 and conflicts with prototype status).
5. **Consequences:** (a) preserves flexibility and matches current docs/M3/M4 status; (b) adds review/ADR work and constrains future changes; (c) conflicts with documented optional payload/field growth and provisional policy.
6. **Recommended option:** **(a) No new Rust API/contract freeze**; keep docs/16 proposed/unfrozen; confirm Project JSON v2 freeze scope unchanged; do not record ADR approval by this package.
7. **Documentation affected:** Decision record; docs/16 status note if reconciliation authorized; no ADR status changes without separate approval.
8. **Approval required before proceeding:** **Yes** for any freeze; **no** freeze is recommended, so only a recorded confirmation is needed.
9. **Changes formal acceptance scope:** No criterion change; clarifies that M4 acceptance is not an API freeze.

### OD-11 — T5 non-blocking findings and external device/platform limitations
1. **Requirement/criterion affected:** T5 PASS scope; T5 QA non-blocking F1–F5; T5 QA external physical unplug/route-change/native Windows/macOS gaps.
2. **Why necessary:** T5 has no must-fix findings but five non-blocking findings and unexecuted physical/native device matrix; owner must decide whether to accept them as non-blocking for M4 or request optional hardening/extra evidence.
3. **Owner/architect:** **Project owner** (non-blocking acceptance/scope; architect advisory on F1/F2/F3).
4. **Alternatives:** (a) Accept F1–F5 and host-only device evidence as non-blocking for M4 (recommended); (b) schedule optional hardening (validation error precedence, inactive zero-snapshot freshness, AudioStreamHandle test, UI meter help text, real CPAL counter assertions); (c) require physical unplug/route-change/native-OS device matrix before acceptance (strict platform scope).
5. **Consequences:** (a) no code, T5 PASS preserved; (b) adds non-M4 implementation/test work; (c) requires external hardware/platforms beyond host.
6. **Recommended option:** **Accept F1–F5 as documented non-blocking and host-only device evidence for M4**; retain physical/native device matrix as release/Phase 9 gate; optional hardening can be scheduled independently without reopening T5.
7. **Documentation affected:** Owner decision/acceptance record; progress T5 note; no change to T5 QA record.
8. **Approval required before proceeding:** **Yes** — owner acknowledgement of non-blocking limitations.
9. **Changes formal acceptance scope:** Yes under Path A (explicitly accepted non-blocking limits; T5 remains PASS).

### OD-12 — T6 native manual screen-reader requirement
1. **Requirement/criterion affected:** T6; `docs/12` §8 manual NVDA/VoiceOver/Orca workflows, §9–§10 native accessibility/platform gate; `docs/17` ADR-004 provisional exit criteria; `T6_SCREEN_READER_VERIFICATION.md`.
2. **Why necessary:** Deterministic AccessKit/accessibility semantics PASS, but native manual screen-reader was NOT RUN; host lacks Orca/speech stack while AT-SPI bus, KDE `kaccess`/`kcm_access`, and Arch packages are available. Owner must decide whether to run Orca now or scope-accept deterministic evidence for M4.
3. **Owner/architect:** **Both** — architect interprets docs/12/ADR-004 native requirement; owner accepts M4 scope/authorizes install/run.
4. **Alternatives:** (a) Owner installs/enables Orca on current host and runs documented checklist (Linux native manual evidence; Windows/macOS NVDA/VoiceOver remain later reference gates); (b) explicitly scope-accept deterministic AccessKit evidence for M4 T6 and retain manual screen-reader as Phase 9/ADR-004 gate; (c) require full Linux+Windows+macOS screen-reader matrix before M4 acceptance (Path B strict, external rigs required).
5. **Consequences:** (a) low-cost Linux evidence but package install/settings are owner actions; (b) no new work, T6 remains PARTIAL with transparent limitation; (c) highest evidence cost, requires other OS rigs.
6. **Recommended option:** **Recommended within Path A: owner runs Orca on this KDE host using §8 procedure** to add Linux native manual evidence; if owner declines package/settings changes, explicitly scope-accept deterministic evidence for M4 and retain full manual screen-reader matrix as Phase 9/ADR-004 gate. Do not claim unexecuted NVDA/VoiceOver/Orca PASS.
7. **Documentation affected:** Owner/architect decision record; `T6_SCREEN_READER_VERIFICATION.md` evidence update if run; progress T6 note; no source code.
8. **Approval required before proceeding:** **Yes** — owner authorization for package install/accessibility settings and/or scope acceptance.
9. **Changes formal acceptance scope:** No if Orca run resolves Linux manual evidence (T6 still has Windows/macOS/ADR-004 future scope); yes under Path A if deterministic evidence is explicitly accepted for M4.

### OD-13 — T6 `egui_dock` splitter accessible-name limitation
1. **Requirement/criterion affected:** T6 semantic accessibility/shortcut router; upstream `egui_dock 0.23.0`; ADR-004 provisional framework exit criteria (screen readers/layout persistence).
2. **Why necessary:** Upstream splitters expose `Role::Splitter` + orientation/numeric value/actions + keyboard arrows but no accessible-name hook (`WidgetInfo::new(Role::Splitter)`); naming requires fork/vendoring/replacement. Named `Save layout`/`Reset layout` controls and `Ctrl+Alt+S`/`Ctrl+Alt+R` give accessible layout recovery.
3. **Owner/architect:** **Both** — architect owns framework/ADR-004 disposition; owner accepts limit or authorizes framework change.
4. **Alternatives:** (a) Accept documented upstream limitation for M4 with named layout recovery alternative (recommended); (b) fork/vendor or replace egui_dock to add separator names (architecture/implementation work outside T6/M4 scope; requires ADR); (c) revisit framework at Phase 0/ADR-004 exit.
5. **Consequences:** (a) no code, transparent limitation, splitters not claimed accessible; (b) significant work/dependency/license/maintenance risk; (c) may be required later for full screen-reader certification.
6. **Recommended option:** **Accept documented limitation for M4**, retain ADR-004 provisional and re-evaluate framework at Phase 0/Phase 9 screen-reader gate; do not fork/replace now.
7. **Documentation affected:** Owner/architect decision record; progress T6 note; `T6_SCREEN_READER_VERIFICATION.md`/ADR-004 exit tracking.
8. **Approval required before proceeding:** **Yes** — owner/architect acceptance of framework limitation or authorization for framework change.
9. **Changes formal acceptance scope:** Yes only in recording accepted documented limitation; original T6 semantic-cell/selection/shortcut wording is not blocked.

### 3.1 Known limitations that may be accepted without further implementation
Acceptance of these does not upgrade any PARTIAL and does not waive later
release gates:

| Limitation | Criterion | Disposition required |
|---|---|---|
| Native desktop polish; job center status-only; menu items not individually clicked | T1 | Non-blocking documented limitation; no code required |
| Recovery slot/state-directory policy; no time-based debounce; sync `EditorState` test/consumer surfaces | T2 | Non-blocking documented limitation; no code required |
| Exact order-row playhead highlighting absent; in-memory app clipboard; effect UI columns 0–3 practical vs domain `u8` | T3 | Non-blocking documented limitation; no code required |
| Block 3 QA non-blocking observations; native OS/IME/focus under A1 | T4 | Tracked under A1; no T4-specific code required |
| T5 F1–F5 (validation error precedence edge, inactive zero monitor snapshot, AudioStreamHandle dedicated test, triangle reset meter baseline UI text, real CPAL counter assertions printed not asserted) | T5 | OD-11 acceptance; optional hardening not M4 blocker |
| T5 physical unplug/route-change/native Windows/macOS device matrix absent | T5 | OD-11 accept host-only evidence for M4; release/Phase 9 gate |
| A1 preview limits (opt-in chromatic pulse/triangle, DMC typed unsupported, ready-controller requirement, triangle held-DAC concurrent caveat) | A1 | OD-03 acceptance; no code required |
| A2 Instruments mode 32-instrument scope; effect columns 0–3 GUI practical range; timing host/concurrency sensitive; 10-minute audio outside A2 | A2 | OD-06/OD-07 scope acceptance; no code required |
| T6 splitter naming limitation | T6 | OD-13 acceptance; no code/fork required now |
| Host Rust 1.101.0 vs pin 1.100.1 | Verification env | OD-08 waiver/CI; no code change |

## 4. Recommended decisions with explicit approval boundaries

**Recommendation (not a decision):** Take **Path A — Explicitly Accepted
Prototype Scope** for M4 because all implementation work is complete with no
must-fix defects, deterministic and executed native-core evidence is strong,
and strict external verification requires owner-provided multi-OS reference
hardware/installs that are external prerequisites rather than M4 defects. Keep
all PARTIAL verdicts visible and keep strict gates for Phase 0/ADR-004/Phase 9.

**Explicit approval boundaries (no party may cross without owner/architect
authorization):**
- **Owner-only:** formal M4 acceptance/rejection; scope acceptance of A1/A2/T6/
  T5 limitations (OD-01–OD-07, OD-11, OD-13 where owner action involved);
  toolchain waiver (OD-08); authorization for package installation/desktop
  settings (OD-12/OD-02); commit/push/CI action; final acceptance record.
- **Architect-only/architect-led:** `docs/16`/`docs/09` contract reconciliation,
  ADR/change-log disposition (OD-09), ADR-004/006/011 status; no architect may
  approve/freeze public APIs without owner-authorized freeze decision (OD-10).
- **Both required:** acceptance-path boundary and reference baseline/rig scope
  (OD-01, OD-04, OD-05, OD-06, OD-07), native test-strategy interpretation/
  screen-reader/splitter disposition (OD-02, OD-12, OD-13), contract governance
  (OD-09/OD-10).
- **No implementation work is authorized by this package.** Any optional F1–F5
  hardening, DMC fixture creation, fork/vendoring, or API freeze requires a
  separate owner/architect instruction and scope.

## 5. Path A — Explicitly Accepted Prototype Scope

**Description:** Owner/architect explicitly accept the documented prototype
scope and record the limitations; no new implementation or external test run is
required to accept M4 on this scope, **provided** the required decisions and
documentation/acceptance records are made. This is **not** a claim of complete
native-platform compatibility, production readiness, reference-hardware
qualification, or NFR-AUD-006 completion.

### Valid PASS results that remain unchanged
- **A3 PASS** (failure injection/session preservation; Phase 8 exporter future).
- **T1 PASS**, **T2 PASS**, **T3 PASS**, **T4 PASS** (deterministic scope).
- **T5 PASS** (documented scope; non-blocking F1–F5; docs reconciliation still
  required under OD-09/OD-10).
- **T6 deterministic PASS** (semantic selection/shortcut router; native manual
  screen-reader remains outstanding).
- **A1 core executed native focus/stuck-note and keyboard workflow evidence.**
- **A2 standard/stress host warm measurements, 10-run protocol, virtualization.**
- Deliverable evidence: same API for mock and CPAL controllers on host; no GUI
  hardware-rule duplication.

### PARTIAL results preserved (not upgraded)
- **A1 PARTIAL:** five unexecuted supporting manual/native matrix cases remain
  documented limitations under OD-02.
- **A2 PARTIAL:** no approved reference desktop/baseline, no cold-I/O,
  structural/synthetic stress DMC, DMC-bank driver decision absent, pinned
  toolchain gap under OD-04–OD-08.
- **T6 PARTIAL:** native manual screen-reader not run; splitter limitation;
  ADR-004 exit remains future.

### Limitations explicitly accepted under Path A
OD-02 A1 five manual cases; OD-03 A1 preview limits; OD-04 A2 reference
host/rig gap; OD-05 A2 cold-cache gap; OD-06 structural DMC fixture; OD-07
10-minute audio/NFR-AUD-006 deferral; OD-08 host toolchain waiver; OD-09
provisional-contract documentation disposition (or explicit prototype scope
acceptance); OD-10 no API freeze; OD-11 T5 F1–F5 and host-only device evidence;
OD-12 deterministic accessibility evidence accepted if Orca is not run (Orca
run recommended); OD-13 splitter limitation; §3.1 non-blocking limitations.

### External tests that remain necessary even under Path A
None is required **for M4 prototype-scope acceptance** once the owner/architect
decisions and records are complete and the acceptance record explicitly limits
its claim to prototype scope. The following are **not waived** and remain
required before production/Phase 0/ADR-004/Phase 9 gates:
- A1 five-case native/manual matrix and physical input/layout/IME evidence.
- A2 approved reference desktops with ≥10-run warm/cold measurements; pinned
  Rust 1.100.1/CI run; hardware-valid DMC bank/package fixture under an approved
  driver/layout; NFR-AUD-006 10-minute stress-fixture playback.
- T6 Orca/NVDA/VoiceOver manual workflows and native platform accessibility
  gate; ADR-004 screen-reader/layout persistence exit criteria.
- T5 physical unplug/route-change/native-OS device matrix if required by the
  release platform scope.
- Exact format/commands for these future gates are in §8/Path B.

### Provisional contracts that must remain explicitly provisional
All M4 Rust APIs/extensions in §7 remain proposed/unfrozen: `ApuChannelOutputs`
and taps, `ChannelLevels`/`MonitorSnapshot`, defaulted `take_channel_levels`/
`latest_monitor`, preview command/write types, `AudioStreamHandle::latest_monitor`,
`DomainSession::project_arc`, `EditorState::shared_project`, validation manager/
stage APIs, and GUI monitor/device/preview surfaces. Existing Project JSON v2
freeze scope is unchanged; ADR-004/006/011 and docs/16 status remain unchanged
unless owner/architect separately acts.

### Documentation changes required under Path A
1. Owner decision/acceptance record listing the chosen OD dispositions and
   preserving all PASS/PARTIAL verdicts and limitation wording.
2. Authorized documentation-only reconciliation (OD-09/OD-10) if chosen:
   update `docs/16`/`docs/09` and record provisional ADR/change-log disposition;
   or record explicit prototype-surface scope acceptance if owner declines doc
   edits. No numbered spec change may be made by an agent without authorization.
3. Progress/readiness index link updates (this package; README M4 update note).
4. No source/test/fixture changes; no new implementation requirements.

### Evidence necessary for formal acceptance under Path A
- A current owner/architect decision record with explicit scope/limitation
  approvals (OD-01–OD-13 as applicable) and approval boundaries.
- Documentation disposition record for OD-09/OD-10 (reconciled docs or explicit
  scope acceptance).
- A separate owner formal acceptance record referencing the unchanged evidence
  snapshot and preserved verdicts; optionally independent QA review of the
  decision/acceptance record (documentation-only) if owner requires it.
- No claim beyond prototype scope; no claim of native-platform compatibility.

## 6. Path B — Strict External Verification

**Description:** Owner requires all outstanding native/manual/reference-system
evidence (and contract governance) before M4 acceptance. No implementation work
is expected for the tests themselves except fixture/driver work that may be
required only after an owner/architect driver/layout decision; all commands/
procedures below are owner/QA-executable on the appropriate rigs. None was
executed by this task.

### 6.1 A1 native/manual matrix
- **Dvorak/AZERTY live layouts:** add layouts in KDE Input Devices
  (`kcmshell6 kcm_keyboard`) or working X11 keymap; launch app/probe; enable
  physical piano + opt-in audition; verify physical `Z`/`X`/`Q` same notes and
  `Ctrl+C`/`Ctrl+Z` logical shortcuts; restore layout. Responsible: owner (or
  delegated QA operator) with physical input/desktop config; independent QA
  verifies logs/observations. Evidence: recorded manual observations and/or
  probe JSONL; no current logs claim execution.
- **Real IME:** owner installs/configure `fcitx5` (or `ibus`), starts daemon,
  sets IM env (`GTK_IM_MODULE`/`QT_IM_MODULE`/`XMODIFIERS` as applicable),
  launches app; verifies text fields accept preedit/commit, physical
  piano/audition unaffected; confirms documented tracker custom-cell IME
  limitation (ignores `Ime`, uses `Text`). Evidence: recorded observations/logs;
  no daemon currently installed.
- **Native Wayland key input:** launch `native_a1_probe`/production app with
  `env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland`; inject
  with `wtype` (owner installs package `wtype`) or physical keyboard; hold
  audition key, trigger focused/deactivated transitions, verify cleanup. Evidence:
  probe JSONL/manual record. Current host lacks `wtype`/Wayland injection tool;
  owner can install or use physical keyboard.
- **Real hardware key repeat:** physical keyboard; launch app/probe with
  physical piano + audition; hold key through OS repeat; verify no repeat
  mutation/retrigger, release stops preview, focus loss clears. Current
  automation cannot (`/dev/uinput` root-only, XTest inert); owner/physical input
  manual procedure. Evidence: manual record/log.
- **Real pointer dock tab/separator drag:** physical pointer; with active
  preview/partial entry, drag dock tab/separator; verify cleanup/no stuck note.
  Current automation cannot inject pointer; owner/physical pointer manual. Evidence:
  manual record/log.
- **Preview product limits:** under strict A1, owner decides if OD-03 accepted
  limitations must be expanded to Noise/DMC audition/auto-controller; that
  would be new implementation scope, not an existing defect (not required unless
  owner expands product scope). Existing `preview_audition` 16 + native CPAL
  capture are valid evidence to retain.

### 6.2 A2 reference desktops, warm/cold benchmark, DMC
- **Reference desktops:** owner approves/defines Phase 0/Q-04 Windows/macOS/
  Linux reference rigs (CPU/RAM/OS/audio API/device/build profile). On each rig
  install pinned Rust `1.100.1` (`rustup toolchain install 1.100.1 --profile
  minimal --component clippy,rustfmt`), run:
  ```bash
  bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh
  # or:
  cargo +1.100.1 test -p chipcomposer-gui --release --locked \
    --test responsiveness -- --nocapture --test-threads=1
  ```
  Controlled load; capture environment/CPU/RAM/OS/audio/device/build; ≥10
  measured runs per fixture; retain warm/cold logs. Responsible: owner provides
  rigs; QA/operator runs and records; architect validates protocol. Do not
  repeat already-valid host warm measurements except as a baseline reference.
- **Cold-cache I/O:** on each approved rig, fresh boot or owner-authorized
  cache drop before measurement:
  ```bash
  sync
  echo 3 | sudo tee /proc/sys/vm/drop_caches   # or fresh boot
  cargo +1.100.1 test -p chipcomposer-gui --release --locked \
    --test responsiveness -- --nocapture --test-threads=1
  ```
  Repeat cold samples across boots/cache drops as required by the approved
  protocol; record first-open values separately from warm runs. Note the
  existing 10-run test warms cache after the first iteration; per-iteration cold
  would require an authorized test-procedure change (not made here).
- **Stress DMC / driver-dependent bank:** owner/architect first decide OD-06:
  approve a production driver/mapper layout (ADR-011/Phase 7–8 gates) or accept
  structural fixture. Under strict option, after layout approval create a
  hardware-valid DMC sample/bank fixture with real assets/hashes, legal
  non-overlapping/address placements within the actual driver layout, package
  round-trip/validation evidence, and rerun A2 UI virtualization measurements;
  this is future fixture work, not current M4 code. Without layout approval, no
  hardware-valid largest-bank fixture can be defined; structural fixture remains
  the only evidence and must be labelled so.
- **10-minute rendered-audio workload:** if owner requires `docs/04` standard
  fixture full reading, run NFR-AUD-006 10-minute stress-fixture playback on
  approved reference devices with xrun/underrun records; it is an audio-lane
  procedure (Phase 9/M2 C4/audio), not a GUI responsiveness test. No single M4
  GUI command exists; owner/audio owner defines the reference playback harness.
- **Toolchain/CI:** commit/push to trigger `.github/workflows/ci.yml` pinned at
  1.100.1 (owner action; not authorized here) or local pinned toolchain rerun;
  record pass logs. Existing 564/149/61 evidence remains valid for host 1.101.0
  until superseded.

### 6.3 T6 native screen reader and splitter
- **Orca (Linux):** owner executes the procedure in §8 (install packages, enable
  accessibility via `kcmshell6 kcm_access`/gsettings/verify `org.a11y.Status.IsEnabled`,
  start `orca --replace`, run app, complete `T6_SCREEN_READER_VERIFICATION.md`
  §3 checklist). Record Orca/session/build versions, announcements, gaps.
- **NVDA (Windows) / VoiceOver (macOS):** require native Windows/macOS reference
  machines with those screen readers; use the same checklist; record OS/screen
  reader/build/observations. Not available on this Linux host; strict
  multi-OS/ADR-004 exit requires them.
- **Splitter:** no test proves naming; upstream `egui_dock` limitation verified.
  Strict resolution requires OD-13 owner/architect decision: accept framework
  limitation (documented accessible layout alternative) or authorize
  fork/vendoring/framework replacement (new ADR/implementation work; not
  required by original T6 wording).

### 6.4 Other external verification (if strict scope includes)
- T5 physical device unplug/route-change and native Windows/macOS device-loss
  runs per `docs/12` §9–§10 if owner requires full native platform matrix beyond
  T5 PASS scope.
- Phase 0/ADR-004/006/license/dependency/driver/export/physical gates remain
  separate; Path B does not automatically resolve or exit them.

## 7. T5 provisional-contract disposition matrix

**Definitions used below:** *Existing implemented behavior* = current code
behavior in this working tree; *Documented now* = current numbered-spec text
before any reconciliation; *Provisional behavior* = unfrozen prototype
status/behavior; *Proposed public API behavior* = what OD-09 documentation
reconciliation would add to docs/16 (`docs/09` policy sync noted separately);
*Explicitly approved/frozen now* = existing explicit decision (no new M4 Rust
API is approved/frozen).

| Contract/area | Existing implemented behavior | Documented now | Provisional behavior | Proposed public API behavior (OD-09) | Explicitly approved/frozen now | Required disposition |
|---|---|---|---|---|---|---|
| **APU observation** (`ApuChannelOutputs`, `Apu::current_channel_outputs`, `render_mono_frames_with_tap`, per-channel DAC inputs) | Added in `nes-apu`; fixed Copy outputs; tap callback; `render_mono_frames` delegates with no-op tap; PCM/state identity tests; T5 zero-allocation tests | `docs/16` §4 lists old APU API; `docs/09` line 224/231 mentions stems/taps/metering policy but not these types/methods; no preview/monitor API entry | Unfrozen prototype extension; fixed Copy outputs/tap; no API/ABI freeze | Add docs/16 entry for types/methods and semantic rule (raw mixer-input levels; post-mix/pre-device-gain metering; no exported PCM change); docs/09 note per-channel tap baseline (triangle reset) | **No new API freeze/approval**; existing APU/Project JSON statuses unchanged | OD-09 document as proposed/unfrozen; OD-10 confirm no freeze; no behavior change |
| **Engine monitor** (`ChannelLevels`, `MonitorSnapshot`, defaulted `EngineContext::take_channel_levels`, defaulted `PlaybackController::latest_monitor`, `MockPlaybackController::script_monitor`) | Implemented in `nes-engine`; fixed integer normalized levels/snapshot fields; timeline accumulators reset at callback/restore; mock scripting for tests; allocation/zero-alloc tests; T5 `monitor`/`controller` tests | `docs/16` §7/§8 traits do not list `latest_monitor`/`take_channel_levels`; `docs/09` only generic metering policy; no `MonitorSnapshot`/sequence/generation/epoch semantics | Unfrozen additive defaulted trait methods preserving custom implementers; mock `script_monitor` test seam | Add docs/16 entries for `ChannelLevels`/`MonitorSnapshot` fields/units/lifecycle/freshness/validity/generation/epoch and trait/mock methods; docs/09 callback-safe observation policy | **No new API freeze/approval**; additive defaulted methods do not break implementers; ADR-007 snapshot/RT ownership unchanged | OD-09 document; OD-10 keep unfrozen; no behavior change |
| **Audio-output monitor** (`AudioStreamHandle::latest_monitor`, monitor publication/invalidation/pause path; internal `MonitorState`) | Implemented `nes-audio-output`; data-less fixed atomics; once-per-callback publication; generation/epoch validation; XRUN/fatal/recovery/pause invalidation; `controller_c4_tests`/format/controller coverage; T5 real CPAL reopened monitor | `docs/16` §8 lists `AudioStreamHandle::negotiated_format` only; no `latest_monitor`/monitor invalidation policy; docs/09 meter policy only | Unfrozen public `AudioStreamHandle::latest_monitor` additive method; internal `MonitorState`/accumulator private; F3 dedicated handle test absent (non-blocking) | Add docs/16 entry for `latest_monitor` semantics, publication/invalidation/epoch/pause behavior; docs/09 meter policy reference | **No new API freeze/approval**; existing output adapter contract unchanged except additive method | OD-09 document as proposed; OD-11 accept F3 as non-blocking; no code change |
| **Domain snapshot** (`DomainSession::project_arc`, `Arc<Project>` COW) | Implemented `nes-domain/session.rs`; immutable `Arc<Project>` snapshot accessor; copy-on-write commits; Project JSON v2 wire unchanged; session tests | `docs/16` §3 persistence/session text does not describe `project_arc`/Arc COW; docs/07/08 format unchanged | Unfrozen additive Rust API `project_arc`/Arc COW snapshot; Project JSON v2 wire unchanged | Add docs/16 entry clarifying immutable snapshot/COW semantics; note Project JSON v2 freeze unchanged | **No new API freeze/approval**; Project JSON v2 existing owner-approved freeze scope unchanged | OD-09 document as provisional additive API; OD-10 no freeze; no format change |
| **Validation GUI APIs** (`EditorState::shared_project`, `ValidationStage`, `ValidationSnapshot`, `ValidationManager` lifecycle/cancel/stage APIs) | Implemented GUI validation worker: shared `Arc` project snapshot, bounded single-flight/newest queued, stages, cancellation, stale/session/revision guards, panic/spawn/Drop terminal handling; `t5_validation` 5 tests | `docs/16` is crate/API contracts; no `ValidationManager`/`ValidationStage` or `shared_project` entry; progress §14.7 records provisional extensions; docs/12/NFR-UI-003 generic validation expectations | Unfrozen GUI-local prototype surfaces; no domain/hardware rule duplication | Record in docs/16 if GUI crate is in scope, otherwise implementation-note cross-reference with lifecycle/ownership/snapshot/cancel semantics (architect scope decision) | **No new API freeze/approval**; GUI crate prototype surface; T5 PASS scope | OD-09 record documented disposition (docs/16 entry or implementation-note cross-reference per architect scope); OD-10 no freeze |
| **Preview APIs/behavior** (`MAX_PREVIEW_WRITES`, `PreviewRegisterWrite`, `PreviewWrites`, `PreviewNoteCommand`, `PreviewStopCommand`, `PreviewError`, `preview_note_command`, `TransportCommand::PreviewNote/PreviewStop`; `PlaybackCommand` variants already listed in docs/16 §7) | Implemented `nes-engine` direct-APU preview command/writes, typed errors incl. DMC unsupported; `PlaybackController`/`nes-audio-output` ring mapping; `nes-engine/tests/preview.rs` 7; GUI `preview_audition` 16; native CPAL/PulseAudio capture; cleanup on release/focus/Stop/Panic/edit/fault/teardown | `docs/16` §7 lists `PlaybackCommand::PreviewNote/PreviewStop` names but not `PreviewNote` type/new write/command/error types; docs/09 §Preview (lines 246–248) describes fixed-size channel/note/instrument commands + note-off policy, not exact `PreviewWrites`/ready-controller/chromatic-only/DMC-typed/triangle held-DAC implementation | Unfrozen additive preview write/command/error types and direct-APU behavior (fixed-size writes; ready-controller requirement; chromatic-only; DMC typed unsupported; triangle held-DAC caveat); no export/target-driver claim | Add docs/16 entries for types/limits/errors and `PreviewNote` definition; sync docs/09 §Preview with implemented limits or explicitly mark prototype deviations | **No new API freeze/approval**; A1 native focus/stuck-note scope evidence; product limits per OD-03 | OD-09 reconcile docs/16/09; OD-03 accept preview limits; OD-10 no freeze |
| **Audio policy docs (`docs/09`)** | Metering taps post-mix/pre-device-gain; UI monitor gain absent; preview direct-APU behavior implemented as above; no exported-PCM change | §224/231/246–248 have high-level policy; no concrete monitor API/slots/normalization/reset baseline or preview implementation caveats | Unfrozen prototype implementation details as above; no canonical PCM/audio architecture change | docs/09 policy notes reflecting implemented semantics and prototype limits | Existing audio architecture/ADR-007 unchanged; no new approval claimed | OD-09 document-only sync; do not change implementation |
| **ADR/change-log and API freeze** (`docs/17`, `docs/review/10-specification-change-log.md`, `docs/16` status) | Implementation exists and QA verified; no numbered spec/ADR edits for M4 additions were authorized/performed | docs/17 ADR-004 provisional until Phase 0 GUI spike, ADR-006 provisional, ADR-007 accepted, ADR-011 provisional; change-log last records specification audit only; docs/16 proposed/unfrozen | M4 additive APIs remain provisional/unfrozen | Add short provisional ADR/change-log entry (or explicit prototype scope acceptance) recording OD-09/OD-10 disposition; docs/16 status remains proposed/unfrozen | No M4 API/ADR approval/freeze; existing ADR statuses unchanged | OD-09/OD-10 owner/architect decision; documentation/decision record only |

**Minimum disposition:** OD-09 + OD-10 owner/architect authorization for a
documentation-only reconciliation of `docs/16` + `docs/09` plus a short
provisional ADR/change-log entry (preferred so `docs/16`'s “document and an ADR”
rule is met), **or** an explicit owner/architect record scope-accepting the
unfrozen prototype surface for M4 if numbered-spec edits are declined. No API
behavior changes, no freeze, no ADR approval, and no production driver/export
claim. T5 implementation must not be reopened.

## 8. A1/A2/T6 outstanding verification matrix

“Blocking” means required before formal M4 acceptance only under the stated
path; under Path A these remain future release gates unless owner explicitly
chooses to run them.

| Item | Criterion | Prerequisites/setup | Exact procedure/command | Expected evidence | Responsible party | Current host feasibility | Path A blocking? | Path B blocking? |
|---|---|---|---|---|---|---|---|---|
| Live Dvorak/AZERTY layouts | A1 (`docs/12` §8) | KDE Input Devices layouts US + Dvorak + AZERTY; physical keyboard | `kcmshell6 kcm_keyboard` add layouts; launch `cargo run -p chipcomposer-gui --release --locked` (or probe); enable physical piano + opt-in audition; press physical `Z`/`X`/`Q`; test `Ctrl+C`/`Ctrl+Z`; restore layout | Recorded layout/layout-switch observations; same notes for same physical keys; logical shortcuts work; no stuck keys/preview | Owner/QA operator; independent QA verifies logs | **Owner-only** (current session only English US; KWin/XWayland owns keymap; `setxkbmap` failed) | No (OD-02 accept/defer) | **Yes** |
| Real IME daemon | A1 (`docs/12` §8) | Owner installs `fcitx5`/`ibus` + input engine; starts daemon; sets IM env; runs app | e.g. `sudo pacman -S --needed fcitx5 fcitx5-configtool`; start `fcitx5 -d`; export `GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx`; launch app; test text fields + tracker | Preedit/commit works in text fields; physical piano/audition unaffected; documented tracker custom-cell IME limitation confirmed | Owner/QA operator | **Owner-only** (fcitx5/ibus absent; package available in extra) | No (OD-02) | **Yes** |
| Native Wayland key input | A1 native platform | `wtype` package or physical keyboard; native Wayland session | `env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_SESSION_TYPE=wayland` launch app/probe; `wtype` physical test or keyboard; trigger focus/deactivation with held audition | Native Wayland key events + focus cleanup; no stuck notes | Owner/QA operator | **Owner-only** (no wtype/ydotool/xdotool; `/dev/uinput` root-only; XSendEvent cannot target native Wayland) | No (OD-02) | **Yes** |
| Real hardware key repeat | A1 native focus/note-release | Physical keyboard (or working evdev injection) | Launch app/probe; physical piano + audition; hold physical key through OS repeat; release/focus-loss | Repeat ignored (`repeat=true` path remains no mutation); release stops preview; no stuck note | Owner/physical tester | **Owner/physical only** (XTest fake events inert; uinput root-only) | No (OD-02) | **Yes** |
| Real pointer dock tab/separator drag | A1 (`docs/12` §8 dock drag) | Physical pointer; active preview/partial entry | Launch app; activate preview/partial entry; physically drag dock separator/tab; observe cleanup | Focus/drag loss clears entry/drag/preview; no stuck note; deterministic `native_focus` already covers logic | Owner/physical tester | **Owner/physical only** (XTest pointer inert; no working injection) | No (OD-02) | **Yes** |
| T6 Orca manual screen reader | T6; `docs/12` §8; ADR-004 | Owner installs packages and enables a11y; AT-SPI bus already running; PulseAudio present | `sudo pacman -S --needed orca speech-dispatcher espeak-ng python-atspi accerciser`; `spd-say "test"`; `kcmshell6 kcm_access` or `gsettings set org.gnome.desktop.a11y.applications screen-reader-enabled true`; verify `gdbus ... org.a11y.Status IsEnabled`; `orca --replace &`; `cargo run -p chipcomposer-gui --release --locked`; complete `T6_SCREEN_READER_VERIFICATION.md` §3 checklist | Recorded Orca version/session/build, spoken/braille observations of modes, tracker cells/selection/status, piano roll, arrangement, modals, shortcut discoverability, layout reset alternative; no unexecuted claim | Owner/QA operator; independent QA reviews | **Owner-only installs/settings**; infrastructure/bus verified available; no packages installed/settings changed by us | Recommended before acceptance; not strictly required if OD-12 explicitly accepts deterministic evidence for M4 | **Yes** (Linux; plus NVDA/VoiceOver on Windows/macOS for full ADR-004) |
| T6 NVDA (Windows) / VoiceOver (macOS) | T6; `docs/12` §8; ADR-004 | Native Windows/macOS reference machines + respective screen readers | Launch native builds on those OSes; run same checklist; record screen-reader/OS/build versions and announcements | Multi-OS manual accessibility evidence | Owner/reference rig + QA | **No** (Linux host only) | No under Path A (deferred Phase 9/ADR-004); OD-12 scope decision | **Yes** if strict ADR-004/docs-12 full matrix required |
| T6 `egui_dock` splitter naming | T6; ADR-004 | Upstream source verified; no safe naming hook; fork/replacement requires ADR/implementation | No test command can add a name; inspect `separator.rs`/API; use named `Save layout`/`Reset layout` + `Ctrl+Alt+S`/`Ctrl+Alt+R` alternative; decide OD-13 | Documented upstream limitation + accessible alternative; or authorized framework change if strict | Architect/owner; QA verifies disposition | **No change now**; framework change not in host scope | No (OD-13 accept limitation) | **Yes as owner/architect disposition**; framework change only if required |
| A2 approved reference desktops + ≥10-run warm baseline | A2; `docs/04` §1; NFR-UI-001/004 | Owner approves Windows/macOS/Linux rigs (Q-04/Phase 0); pinned Rust 1.100.1; controlled load | On each rig: `rustup toolchain install 1.100.1 --profile minimal --component clippy,rustfmt`; `bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh` (or `cargo +1.100.1 test -p chipcomposer-gui --release --locked --test responsiveness -- --nocapture --test-threads=1`); ≥10 runs; capture environment | Per-rig logs: CPU/RAM/OS/audio/device/build, per-run min/median/p95/max, threshold assertions, count stability | Owner provides rigs; QA/operator runs; architect validates protocol | **No** multi-OS/reference rigs; host warm run already valid (not reference) | No under Path A (OD-04 scope acceptance; later gate) | **Yes** |
| A2 cold-cache I/O | A2; `docs/04` §1 warm/cold | Approved reference rig or owner-authorized host with root/fresh boot | `sync; echo 3 \| sudo tee /proc/sys/vm/drop_caches` or fresh boot; run release responsiveness command; repeat cold samples per protocol; record first-open vs warm separately | Cold first-open/warm/save measurements with environment/logs; note in-process 10-run loop warms after first iteration | Owner/QA on reference rig | **Partial** — host can run with owner root/fresh boot but still non-reference; no cold procedure currently automated per iteration | No under Path A (OD-05 defer/accept warm) | **Yes** |
| A2 hardware-valid DMC bank/package fixture | A2; `docs/04` §1; `docs/10`; ADR-011 | Owner/architect approves production driver/mapper layout and DMC budget; then real assets/hashes/placements/package validation | Decision first; after approval build valid package fixture within driver layout (non-overlapping/legal addresses, real assets/hashes), validate domain/driver and package round-trip, rerun UI stress; no such layout approved now; structural fixture retained otherwise | Approved layout/ADR record + valid fixture/validation evidence; structural fixture label if not approved | Architect/owner decision; implementer/QA only if authorized future work | **No** until driver/layout decision; current structural/synthetic fixture is not hardware-valid | No under Path A (OD-06 accept structural for M4) | **Yes** if strict docs/04 reading; otherwise documented OD-06 |
| A2 10-minute rendered-audio workload | `docs/04` §1; NFR-AUD-006 (not A2 GUI per QA) | Approved reference devices; 10-minute stress fixture playback procedure/audio harness | Use Phase 9/M2 C4/audio reference playback procedure (no single M4 GUI command); 10-minute playback, record app/device xruns; not executed by A2 tests | 10-minute playback log with zero app-caused underruns and device xrun report | Audio owner/QA on reference devices | **No** current M4 GUI test; requires reference/audio lane | No (OD-07 keep outside A2; future NFR-AUD-006 gate) | **Yes** only if owner pulls full docs/04 fixture into M4 |
| Pinned Rust 1.100.1 verification/CI | Verification baseline; NFR-PLAT/reproducibility | Pinned toolchain via rustup or committed CI snapshot; commit/push owner action | `rustup toolchain install 1.100.1 --profile minimal --component clippy,rustfmt`; run fmt/check/clippy/test/release; or push/PR to `.github/workflows/ci.yml` (pins 1.100.1); record logs | Pinned-toolchain verification logs or CI run URL/results; waiver otherwise | Owner/CI operator; QA verifies | **No** currently (`rustup` absent; pin unavailable; uncommitted working tree) | Owner waiver OD-08; or optional CI later | **Yes** for reproducible baseline unless explicit waiver |

## 9. Exact acceptance prerequisites

### Path A (prototype-scope acceptance) — minimal prerequisites
1. **Owner/architect decision record** with explicit choices for OD-01 (Path A),
   OD-02 (A1 five-case scope), OD-03 (A1 preview limits), OD-04/05/06/07 (A2
   reference/cold/DMC/10-minute scope), OD-08 (toolchain waiver or pinned run),
   OD-09/OD-10 (docs reconciliation or prototype-surface scope acceptance; no
   freeze), OD-11 (T5 F1–F5/host-device limits), OD-12 (T6 deterministic
   evidence acceptance or Orca run), OD-13 (splitter limitation). Record any
   owner-selected terms explicitly; do not alter existing PASS/PARTIAL verdicts.
2. **Documentation disposition:** if OD-09/OD-10 authorize, documentation-only
   edits to `docs/16`/`docs/09` + provisional ADR/change-log entry; otherwise
   explicit scope-acceptance record. No numbered-spec edit by an agent without
   owner/architect authorization; no API freeze/ADR approval implied.
3. **Progress/index records:** update `docs/implementation/README.md` reference
   and progress acceptance record to link decisions/evidence; keep stale
   historical acceptance-preparation noted as superseded; no prior QA record
   modification.
4. **Formal acceptance record:** separate owner acceptance statement following
   the project's existing milestone-acceptance convention, explicitly stating
   prototype scope and preserving A1/A2/T6 PARTIAL and all limitations; optional
   independent QA review of the decision/acceptance documentation.
5. **No implementation/test changes required**; no external test run strictly
   required for prototype acceptance beyond the owner/architect decisions.
   Recommended low-cost optional: owner runs Orca checklist (§8) before
   acceptance if wanting Linux native manual accessibility evidence; this
   does not make T6 fully native-multi-OS PASS.

### Path B (strict external verification) — prerequisites before acceptance
1. All Path A decision/documentation records except any scope waivers replaced
   with strict-evidence choices: OD-01 Path B; OD-02 execute five A1 cases;
   OD-03 decide preview expansion if required (not current defect); OD-04
   approve reference rigs and run ≥10-run warm/cold; OD-05 execute cold I/O;
   OD-06 approve driver/layout + hardware-valid DMC fixture if strict docs/04
   reading; OD-07 execute 10-minute audio if strict docs/04 fixture; OD-08
   pinned toolchain/CI; OD-09/OD-10 documentation reconciliation + explicit no
   API freeze or authorized freeze decision; OD-11 owner disposition on T5
   non-blocking/physical-device matrix; OD-12 Orca + NVDA/VoiceOver; OD-13
   splitter accept/authorize change.
2. Execute every applicable row in §8/Path B with recorded evidence and
   independent QA verification of new evidence; do not mark unexecuted cases
   PASS.
3. Ensure any newly created fixture/test work is separately authorized (not
   part of this documentation task); no implementation defect is implied by
   missing external evidence.
4. Owner formal acceptance record after all strict evidence is reviewed;
   clearly distinguish M4 acceptance from Phase 0/ADR-004/006/Phase 9/production
   gates unless owner explicitly includes them.

## 10. Recommended next steps in dependency order

1. **Owner/architect review this package and select OD-01 path** (Path A
   recommended; Path B if strict evidence required). Record decisions; no code.
2. **Resolve decision IDs in dependency order:** OD-04–OD-08 (A2 scope/toolchain)
   and OD-02/OD-03 (A1 scope) before drafting the acceptance record; OD-09/OD-10
   (contract governance/API freeze status) before any docs/ADR edit; OD-11
   (T5 non-blocking) and OD-12/OD-13 (T6 native/splitter) before acceptance
   wording is finalized.
3. **If Path A:** owner records scope decisions; authorize documentation-only
   `docs/16`/`docs/09`/ADR/change-log reconciliation or explicit prototype
   scope acceptance; optionally owner executes Orca checklist (§8) for Linux
   native manual evidence; update README/progress links; obtain independent QA
   of documentation/decision record if owner requires; issue separate owner
   acceptance record. Do not claim complete native-platform compatibility.
4. **If Path B:** owner authorizes external verification; execute A1/T6 manual
   cases on available host/rigs and A2 reference rigs/cold protocol in parallel
   where possible; resolve OD-06 driver/layout before DMC fixture work; run
   pinned toolchain/CI; collect evidence and independent QA; then owner formal
   acceptance record.
5. **Regardless of path:** preserve M1–M3 accepted records; preserve current
   PASS/PARTIAL verdicts; keep Project JSON v2 freeze scope unchanged; do not
   approve ADRs/freeze APIs/install packages/change system settings without
   explicit owner/architect instruction; no commit/push without owner direction.

## 11. Status statement

**Mandatory Milestone 4 remains IN PROGRESS / NOT ACCEPTED.** This document is
an owner/architect decision package and acceptance-path preparation only. It
does not accept, close, waive, or declare M4 ready for acceptance; it does not
modify source code, tests, fixtures, architecture, public contracts, ADRs,
acceptance verdicts, or prior QA records. A formal acceptance decision remains
the project owner's after the decisions and records above are made.
