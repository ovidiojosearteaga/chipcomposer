# Mandatory Milestone 4 — Formal Acceptance Record

**Mandatory Milestone 4: ACCEPTED — BOUNDED PROTOTYPE SCOPE.**

**A1, A2, and T6 remain PARTIAL. Their outstanding requirements are not waived
for later release qualification.** This acceptance is administrative and
documentation-only; it is not a declaration that every original M4 criterion
achieved full technical compliance, platform qualification, or release
readiness.

## 1. Milestone identity and acceptance date

- **Milestone:** Mandatory Milestone 4 — Phase 4 GUI foundation and tracker
  (`docs/13-development-roadmap.md` §6).
- **Acceptance date:** 2026-12-29.
- **Acceptance type:** Formal milestone acceptance under an explicitly bounded
  prototype scope and a specific M4 owner-authorized governance exception.
- **Owner authorization source:** project owner instruction “ChipComposer —
  Formal M4 Prototype Acceptance: Governance Resolution and Owner
  Authorization”, selecting **Option A — Formal Acceptance of M4 Under an
  Explicitly Bounded Prototype Scope**.
- **Governance record:**
  [`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md)
  and the M4-only disposition note in `docs/13-development-roadmap.md` §6.
- **Decision/disposition record:**
  [`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md)
  (OD-01 resolved by this owner authorization; OD-02–OD-13 retained).
- **Preparation record (historical):**
  [`milestone-4-path-a-acceptance-preparation.md`](milestone-4-path-a-acceptance-preparation.md).
- **Evidence/progress record:**
  [`milestone-4-progress.md`](milestone-4-progress.md) §1–§18.

## 2. Explicit owner authorization and bounded prototype acceptance scope

The owner explicitly authorized **Option A** and resolved the OD-01 governance
conflict by establishing a narrow, explicit, **M4-only** exception: Mandatory
Milestone 4 may be formally accepted as a bounded prototype milestone even
though A1, A2, and T6 remain PARTIAL, provided that the original criteria and
wording, all technical verdicts, limitations/missing evidence, deferred gates,
and the distinction between prototype acceptance and full qualification are
preserved and documented. The exception does not establish a general rule for
future milestones and does not retroactively reinterpret earlier M1–M3
acceptance records.

**Accepted prototype scope:** the existing implemented and evidenced M4
prototype — functional Rust desktop tracker controlling mock and real engines
through the same `PlaybackController` API — with the documented deterministic,
host-native, and host-device evidence in the repository. The original Phase 4
tasks T1–T6 and acceptance criteria A1–A3 remain preserved verbatim in
`docs/13` §6; this acceptance neither weakens nor replaces them.

## 3. Governance exception and authority

- The original `docs/13` convention recorded formal milestone acceptance with
  technical criteria PASS on documented scopes; it contained no explicit rule
  for retaining PARTIAL criteria. The conflict was recorded in the owner
  decision and Path A preparation records; no rule was invented then and no
  PARTIAL was converted to PASS.
- The owner has now explicitly resolved the conflict for M4 only by authorizing
  the seven-condition bounded prototype acceptance exception documented in
  [`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md)
  and cross-referenced from the M4-only note in `docs/13` §6.
- **Authority:** project owner (formal milestone acceptance authority).
  **Scope limit:** specifically Mandatory Milestone 4; not a general milestone
  acceptance policy; no M1–M3 reinterpretation; no ADR approval; no public API
  or contract freeze; no Project JSON v2 freeze expansion.

## 4. Preserved original criterion/task verdicts

These are the preserved technical verdicts from the existing independent QA
reports and progress record. **No verdict was upgraded, downgraded, or
reinterpreted for this acceptance.**

| Criterion/task | Original requirement (preserved wording summary) | Preserved verdict |
|---|---|---|
| **A1** | Complete keyboard-only tracker workflow and native focus/stuck-note tests | **PARTIAL** |
| **A2** | Standard/stress fixture UI responsiveness and virtualization targets pass | **PARTIAL** |
| **A3** | Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication | **PASS** |
| **T1** | eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center | **PASS** (deterministic scope) |
| **T2** | Domain session selection/undo wiring and project new/open/save/recovery | **PASS** (deterministic scope) |
| **T3** | Section/order arrangement and independent channel pattern management | **PASS** (deterministic scope) |
| **T4** | Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing | **PASS** (deterministic scope) |
| **T5** | Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation | **PASS — documented scope** (non-blocking F1–F5 accepted within prototype scope) |
| **T6** | Accessible semantic cell/current-selection model and keyboard shortcut router | **PARTIAL** |

**M4 is accepted under the bounded prototype exception with three retained
PARTIAL criteria: A1, A2, and T6.**

## 5. A1, A2, and T6 retained limitations

### A1 — PARTIAL
Accepted prototype evidence: deterministic keyboard-only workflow and
focus/stuck-note/preview tests (`m4_completion`, `editor_flow`, `gui_kittest`,
`piano_roll`, `preview_audition`, `native_focus`, `keyboard_layout_ime`), plus
executed native KWin minimize/restore, Alt+Tab WM-shortcut focus transition, Show
Desktop, native Wayland focus/deactivation, real CPAL preview, and PulseAudio
monitor capture showing audible preview while held and exact-zero trailing PCM
after native focus loss. The five manual/native cases below remain
**outstanding** and A1 remains **PARTIAL**:
- Live Dvorak/AZERTY layout verification.
- Real IME interaction.
- Native Wayland key-input verification.
- Hardware key-repeat verification.
- Physical dock-drag verification.

Accepted A1 preview limitations (OD-03): opt-in physical-key audition;
chromatic pulse/triangle only; Noise/DMC audition unsupported; DMC typed
`DmcPreviewUnsupported`; ready `PlaybackController` required; triangle stop
canonical `$4008=0x00`; concurrent triangle preview may retain held-DAC state.

### A2 — PARTIAL
Accepted prototype evidence: host/developer warm-cache standard/stress
responsiveness measurements, virtualization counts, edit-next-frame checks, and
optimized 10-run protocol; structural/synthetic stress fixture accepted only as
UI virtualization/responsiveness evidence. Outstanding and not representing
reference qualification:
- Approved reference desktop qualification (Windows/macOS/Linux per `docs/04`
  §1 / `docs/15` Q-04).
- Required ≥10-run approved reference baseline.
- Controlled cold-cache I/O measurements.
- Hardware-valid DMC bank under an approved driver/mapper layout (current
  structural/synthetic fixture is **not** a hardware-valid DMC bank and claims no
  production driver, mapper, memory-layout, or asset-placement compatibility).
- NFR-AUD-006 10-minute rendered-audio workload (remains separate
  audio/Phase 9/M2 C4 gate; A2 does not satisfy it).

### T6 — PARTIAL
Accepted prototype evidence: deterministic AccessKit/kittest semantic
cell/note identity, roles/labels/selected state, current-selection summaries,
focus/selection distinction, virtualization stale-node removal,
edit/undo/clipboard/project-replacement consistency, cross-panel sync, modal
accessibility, shortcut router modifiers/precedence/IME/focus/mode cleanup, and
the documented upstream splitter limitation/accessible layout-recovery
alternative. Outstanding and T6 remains **PARTIAL**:
- Native manual screen-reader verification with Orca, NVDA, and VoiceOver as
  applicable.
- Future review of the `egui_dock 0.23.0` splitter accessible-name limitation
  (named `Save layout`/`Reset layout` controls and `Ctrl+Alt+S`/`Ctrl+Alt+R`
  remain the current recovery alternative).

## 6. Deferred external-verification gates (not waived)

All deferred requirements remain visible and actionable; prototype acceptance
does not waive any later gate:

| Gate/limitation | Criterion/task | Deferred phase/owner |
|---|---|---|
| Five A1 native/manual cases above | A1 | Later release / Phase 9 / ADR-004 verification gates |
| Approved reference desktops + ≥10-run warm baseline; controlled cold-cache I/O | A2 | Phase 0 / Phase 9 (`docs/04` §1, Q-04) |
| Hardware-valid DMC bank/package fixture under approved driver/mapper layout | A2 | Phase 7–8 driver/layout decision and later fixture/validation work |
| NFR-AUD-006 10-minute rendered-audio workload | A2 boundary | Phase 9 / M2 C4 audio lane |
| Orca/NVDA/VoiceOver native manual screen-reader matrix | T6 | Phase 9 / ADR-004; no packages installed/settings changed |
| `egui_dock` splitter accessible-name/framework review | T6 | Phase 0 / ADR-004 / Phase 9 |
| T5 physical unplug and route-change verification | T5 | Later release / Phase 9 |
| Native Windows/macOS device verification | Device/platform gate | Later release / Phase 9 |
| Pinned Rust 1.100.1 CI verification before release | Verification baseline | Before release; temporary M4 prototype-evidence waiver for host 1.101.0 does not apply to release qualification |
| Relevant Phase 7–8 driver/export verification and all existing M2 audio/hardware verification obligations | Later phases | Phase 7–8 / M2 obligations preserved |
| Phase 0 exit, license/dependency, production driver/export/parity, physical NES/analog claims | External project gates | Unchanged / not implied by M4 acceptance |

## 7. Independent QA and evidence references

This acceptance is an administrative/documentation act reusing existing
evidence; no new implementation audit or full test rerun was performed. Current
verified snapshot remains **564 workspace passed / 0 failed / 8 ignored**, **149
GUI release passed / 0 failed / 2 ignored**, **61 focused T6/related passed**
from the T6 QA re-review; no source/tests changed since.

- **A1:** [`milestone-4-a1-independent-qa.md`](milestone-4-a1-independent-qa.md)
  §§1–7 (A1 PARTIAL, no must-fix; saturation correction and manual matrix
  re-review); [`NATIVE_A1_VERIFICATION.md`](../../crates/chipcomposer-gui/NATIVE_A1_VERIFICATION.md);
  progress §12.
- **A2:** [`milestone-4-a2-independent-qa.md`](milestone-4-a2-independent-qa.md)
  §§1–13 (A2 PARTIAL, no must-fix; M1 documentation correction resolved; host
  measurements, reference/cold/structural limits); progress §13.
- **A3 / T1–T4:** completion QA final PASS WITH FINDINGS (F1/F2 resolved),
  Block 2/Block 3 QA reports, and progress §8–§10; no must-fix defects retained.
- **T5:** [`milestone-4-t5-independent-qa.md`](milestone-4-t5-independent-qa.md)
  §§1–9 (T5 PASS documented scope; non-blocking F1–F5; host-only device
  evidence; provisional-contract governance); progress §14.
- **T6:** [`milestone-4-t6-independent-qa.md`](milestone-4-t6-independent-qa.md)
  §§1–8 (T6 PARTIAL; deterministic scope PASS; F1 must-fix and F2–F6 resolved;
  native manual screen-reader NOT RUN; splitter limitation);
  [`T6_SCREEN_READER_VERIFICATION.md`](../../crates/chipcomposer-gui/T6_SCREEN_READER_VERIFICATION.md);
  progress §15.
- **Readiness/decision record:** [`milestone-4-final-acceptance-readiness.md`](milestone-4-final-acceptance-readiness.md);
  [`milestone-4-owner-architect-decision-package.md`](milestone-4-owner-architect-decision-package.md);
  [`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md);
  [`milestone-4-progress.md`](milestone-4-progress.md) §16–§18.

## 8. Confirmation: original requirements, verdicts, and historical evidence preserved

- The original M4 tasks, deliverable, and acceptance criteria in
  `docs/13-development-roadmap.md` §6 remain **verbatim and unchanged**; only a
  clearly separated M4-only owner-authorized disposition note points to the
  governance exception and this record.
- All prior QA reports, implementation evidence, test results, historical
  acceptance-preparation records, and prior milestone records were preserved;
  none were rewritten to make acceptance easier.
- No technical verdict was upgraded: A1/A2/T6 remain PARTIAL and A3/T1–T4 PASS;
  T5 remains PASS for documented scope. Prototype acceptance does not mean full
  technical compliance.
- The pre-existing uncommitted source/test working-tree changes were untouched.

## 9. Confirmation: no public API or ADR approval/freeze, no release qualification

- **No public Rust API or contract freeze** was established; `docs/16` remains
  proposed/unfrozen; Project JSON v2 approved freeze scope is unchanged.
- **ADR-018 remains Provisional — not approved**; ADR-004, ADR-006, ADR-011, and
  all other ADR statuses remain unchanged. No ADR was approved by this
  acceptance; OD-09 documentation-only reconciliation is retained as
  documentation, not architecture/API approval.
- T5 non-blocking F1–F5 and host-only device evidence accepted (OD-11), A1/A2/T6
  limitations and OD-02–OD-13 decisions retained as documented; no optional
  hardening/implementation work was performed.
- **Prototype acceptance does not establish release qualification.** Native
  platform/accessibility compatibility, reference-desktop qualification,
  hardware-valid DMC bank compatibility, physical device reliability, NFR-AUD-006,
  pinned-toolchain CI, production driver/export/parity, physical NES/analog
  validation, Phase 0 exit, and license/dependency gates remain outstanding and
  are not waived.

## 10. Status statement

**Mandatory Milestone 4: ACCEPTED — BOUNDED PROTOTYPE SCOPE.**

**A1, A2, and T6 remain PARTIAL. Their outstanding requirements are not waived
for later release qualification.** This acceptance is limited to the documented
prototype scope and does not declare full technical compliance, full platform
compatibility, or release readiness.
