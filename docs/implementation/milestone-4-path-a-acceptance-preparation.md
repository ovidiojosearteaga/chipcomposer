# Mandatory Milestone 4 — Path A Prototype-Scope Acceptance Preparation

- **Date:** 2026-12-29
- **Nature:** Acceptance-preparation record only; **NOT a formal acceptance
  record**. Mandatory Milestone 4 remains **IN PROGRESS / NOT ACCEPTED**.
- **Source:** owner instruction “ChipComposer — Execute the M4 Owner/Architect
  Decision Package” selecting Path A for documentation/preparation, recorded in
  [`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md).
- **Evidence basis:** [`milestone-4-progress.md`](milestone-4-progress.md)
  §1–§17; [`milestone-4-final-acceptance-readiness.md`](milestone-4-final-acceptance-readiness.md);
  [`milestone-4-owner-architect-decision-package.md`](milestone-4-owner-architect-decision-package.md);
  A1/A2/T5/T6 independent QA reports; `NATIVE_A1_VERIFICATION.md`;
  `T6_SCREEN_READER_VERIFICATION.md`; original contract unchanged in
  `docs/13-development-roadmap.md` §6.
- **Evidence snapshot:** 564 workspace / 149 GUI release / 61 focused passed
  from latest T6 QA re-review; no source/tests/fixtures/dependencies changed
  by this preparation. No new audit or test suite was run for this record.
- **Superseded record note (2026-12-29):** this Path A preparation record is
  **superseded for current status by the formal acceptance record**
  [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md) and the
  owner-authorized exception in
  [`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md).
  Its earlier wording that it was “NOT a formal acceptance record” and that M4
  remained IN PROGRESS / NOT ACCEPTED describes the status at preparation time
  and is retained as historical preparation content; it is not current status.
  The original criteria, preserved PARTIAL verdicts, limitations, and future
  gates recorded below remain valid.

## 1. Original M4 contract (preserved verbatim)

From `docs/13-development-roadmap.md` §6 (Phase 4) — unchanged:

**Tasks:**
1. eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center.
2. Domain session selection/undo wiring and project new/open/save/recovery.
3. Section/order arrangement and independent channel pattern management.
4. Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing.
5. Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation.
6. Accessible semantic cell/current-selection model and keyboard shortcut router.

**Deliverable:** “Functional Rust desktop tracker controlling both mock and real
engines through the same APIs.”

**Acceptance:**
- **A1:** Complete keyboard-only tracker workflow and native focus/stuck-note tests.
- **A2:** Standard/stress fixture UI responsiveness and virtualization targets pass.
- **A3:** Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication.

## 2. Acceptance-convention conflict (OD-01)

`docs/13` states “proposed sequencing and acceptance gates” and lists milestone
acceptance criteria; it contains no explicit procedure permitting formal
milestone acceptance while an acceptance criterion is retained as **PARTIAL**.
Prior formal acceptance records accepted milestones only with technical criteria
recorded **PASS** on their documented/approved scopes while retaining
limitations/exclusions/provisional items (M2: C1–C5 = PASS; M3: A1–A4 = 4/4
PASS; M1 accepted within stated scope/limitations).

**Result:** the existing convention does not visibly permit formal acceptance
with PARTIAL criteria retained. In accordance with the owner instruction, no
alternative acceptance rule was invented, no PARTIAL was converted to PASS, and
no formal acceptance record was prepared or claimed. Before separate formal M4
acceptance, the owner must explicitly resolve this conflict by either (a)
establishing a bounded prototype-scope acceptance rule that explicitly allows
named PARTIAL criteria (without reinterpreting them as PASS), or (b) requiring
strict evidence to bring the criteria to PASS on documented scope. `docs/13` was
not modified.

## 3. Preserved M4 verdicts (not upgraded or downgraded)

| Criterion/task | Original requirement (summary) | Verdict preserved | Current evidence / QA |
|---|---|---|---|
| **A1** | Complete keyboard-only tracker workflow and native focus/stuck-note tests | **PARTIAL** | Core keyboard/native focus/stuck-note evidence + deterministic workflow PASS; no must-fix; 5 manual/native cases unexecuted (`milestone-4-a1-independent-qa.md`; progress §12) |
| **A2** | Standard/stress fixture UI responsiveness and virtualization targets pass | **PARTIAL** | Host warm responsiveness/virtualization + 10-run protocol PASS; no must-fix; reference/cold/DMC gaps (`milestone-4-a2-independent-qa.md`; progress §13) |
| **A3** | Project/device failures and mock-export failure injection preserve session; Phase 8 exporter recovery; no GUI hardware-rule duplication | **PASS** | Failure matrix/mock seam/domain validation; Phase 8 exporter future; completion/Block QA (progress §10) |
| **T1** | eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PASS** (deterministic scope) | Completion QA final PASS WITH FINDINGS; T6 modal/accessibility; progress §10/§15 |
| **T2** | Domain session selection/undo wiring and project new/open/save/recovery | **PASS** (deterministic scope) | Block 2 QA final PASS WITH FINDINGS; progress §8 |
| **T3** | Section/order arrangement and independent channel pattern management | **PASS** (deterministic scope) | Block 3 QA final PASS WITH FINDINGS; progress §9 |
| **T4** | Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PASS** (deterministic scope) | Completion/Block 3 QA; progress §9/§10 |
| **T5** | Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PASS** (documented scope; non-blocking F1–F5) | `milestone-4-t5-independent-qa.md` §§1–9; progress §14; OD-11 accepted non-blocking/host-only limits |
| **T6** | Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL** (deterministic scope PASS) | `milestone-4-t6-independent-qa.md` §§1–8; progress §15; native manual screen reader NOT RUN; splitter limitation documented |

**Deliverable:** functional Rust desktop tracker controlling mock and real
engines through the same API is implemented/tested (mock + CPAL host evidence)
for prototype scope only; no production driver/export/cross-platform claim.

## 4. Path A bounded prototype scope and explicit accepted limitations

Recorded per `milestone-4-owner-decisions.md`; all items below remain
**limitations of prototype-scope evidence**, not proof of complete native
platform compatibility or production readiness:

- **A1 (OD-02):** existing deterministic and executed native core evidence
  accepted for bounded prototype scope; A1 remains **PARTIAL**. Explicitly
  outstanding manual/native cases: live Dvorak/AZERTY layout verification, real
  IME interaction, native Wayland key-input verification, hardware key-repeat,
  and physical dock-drag verification.
- **A1 preview (OD-03):** opt-in physical-key audition; chromatic
  pulse/triangle only; Noise/DMC audition unsupported; DMC returns typed
  `DmcPreviewUnsupported`; ready `PlaybackController` required; triangle stop
  canonical `$4008=0x00`; concurrent triangle preview may retain held-DAC
  state. No preview functionality expanded.
- **A2 reference measurements (OD-04):** host/developer measurements accepted as
  prototype evidence only, **not** reference-desktop qualification; A2 remains
  **PARTIAL**.
- **A2 cold I/O (OD-05):** existing warm-cache evidence accepted within
  prototype scope; no cache clearing/reboot/permission changes; controlled cold
  I/O remains future reference-rig gate.
- **A2 DMC fixture (OD-06):** structural/synthetic fixture accepted **only** as
  UI virtualization/responsiveness evidence; explicitly **not** a hardware-valid
  DMC bank; makes no production driver, mapper, memory-layout, or asset-placement
  compatibility claim.
- **A2 NFR-AUD-006 (OD-07):** 10-minute rendered-audio workload remains outside
  GUI responsiveness criterion A2; A2 does not satisfy NFR-AUD-006.
- **Toolchain (OD-08):** host verification used system Rust/Cargo **1.101.0**
  because repository-pinned **1.100.1** and **`rustup`** were unavailable.
  Narrowly scoped temporary M4 prototype-evidence waiver recorded for this
  discrepancy; **not valid for release qualification**; pinned-toolchain CI
  verification remains required before release.
- **Contracts (OD-09/OD-10):** documentation-only provisional reconciliation
  completed across `docs/16`, `docs/09`, `docs/17` (ADR-018 marked provisional,
  not approved), and `docs/review/10-specification-change-log.md`; **no public
  Rust API/contract freeze**, docs/16 remains proposed/unfrozen, Project JSON v2
  approved freeze scope unchanged, no ADR approved.
- **T5 (OD-11):** non-blocking F1–F5 and host-only device evidence accepted as
  non-blocking for prototype scope; physical unplug/route-change/native
  Windows/macOS device matrix remains future gate.
- **T6 (OD-12):** deterministic AccessKit/accessibility/shortcut-router evidence
  accepted for bounded prototype scope; **T6 remains PARTIAL**; native manual
  screen-reader matrix (Orca/NVDA/VoiceOver) deferred to Phase 9/ADR-004.
- **T6 splitter (OD-13):** upstream `egui_dock 0.23.0` splitter accessible-name
  limitation accepted for bounded prototype scope; named `Save layout`/`Reset
  layout` controls and `Ctrl+Alt+S`/`Ctrl+Alt+R` remain recovery alternative; no
  fork/vendor/replace/patch.

## 5. Future verification gates retained (not completed, not waived)

| Gate/limitation | Criterion | Assigned future phase |
|---|---|---|
| Five A1 manual/native cases (live Dvorak/AZERTY, real IME, native Wayland key input, hardware repeat, physical dock drag) | A1 (PARTIAL) | Release / Phase 9 / ADR-004 |
| Approved Windows/macOS/Linux reference desktops + ≥10-run warm baseline | A2 (PARTIAL) | Phase 0 / Phase 9 (`docs/04` §1, Q-04) |
| Controlled cold-cache I/O measurement on approved reference rigs | A2 (PARTIAL) | Phase 0 / Phase 9 |
| Hardware-valid DMC bank/package fixture under approved production driver/mapper layout | A2 (PARTIAL) | Phase 7–8 (driver/layout decision; docs/10, ADR-011 provisional) |
| 10-minute rendered-audio workload / NFR-AUD-006 | A2 boundary | Phase 9 / M2 C4 audio |
| Native manual screen-reader matrix (Orca/NVDA/VoiceOver) + accessibility native platform gate | T6 (PARTIAL) | Phase 9 / ADR-004 |
| `egui_dock` splitter accessible-name limitation / framework review | T6 (PARTIAL) | Phase 0 / ADR-004 / Phase 9 |
| Physical unplug/route-change/native Windows/macOS device matrix | T5 (documented PASS scope) | Release / Phase 9 |
| Pinned Rust 1.100.1 CI/pinned-toolchain verification | Verification baseline | Before release (CI workflow already pins 1.100.1) |
| T5 non-blocking F1–F5 optional hardening | T5 (PASS) | Optional follow-up; not M4 prototype blocker |
| Docs/16/09 provisional contract reconciliation completion status | Governance | Done documentation-only under OD-09; APIs remain unfrozen, no freeze/ADR approval |

## 6. Acceptance prerequisites and current readiness

**Completed/recorded for Path A preparation:**
- Owner/architect decision record with OD-01–OD-13 dispositions
  (`milestone-4-owner-decisions.md`).
- Documentation-only provisional contract reconciliation (`docs/16` §15 and
  inline notes; `docs/09` §6.3/§7 notes; `docs/17` ADR-018 provisional/not
  approved; change-log entry). No API/ADR freeze; no runtime change.
- Historical `milestone-4-acceptance-preparation.md` marked historical/superseded
  and linked; progress/README updated to point to current records while
  preserving prior evidence and QA reports unchanged.
- No source/test/fixture/dependency changes; existing 564/149/61 evidence
  snapshot remains valid.

**Still required before any formal M4 acceptance decision:**
1. **Owner resolution of the §2 acceptance-convention conflict** — explicit
   governance decision allowing/denying bounded prototype acceptance with named
   PARTIAL criteria (or strict evidence achieving PASS). Until then, formal
   acceptance with retained PARTIAL is not established by existing `docs/13`
   convention.
2. Separate owner formal acceptance/rejection record referencing the preserved
   evidence and limitations; M4 is **not** accepted by this preparation.
3. Optional independent QA review of the decision/preparation documentation if
   the owner requires it; no new implementation audit is required.

## 7. Status statement

**Mandatory Milestone 4 remains IN PROGRESS / NOT ACCEPTED.** This Path A
preparation record preserves all original requirements, current verdicts, QA
evidence, limitations, and future verification gates. It does not accept,
close, waive, or declare M4 ready for formal acceptance; formal acceptance
remains the project owner's separate decision after resolving the documented
acceptance-convention conflict.
