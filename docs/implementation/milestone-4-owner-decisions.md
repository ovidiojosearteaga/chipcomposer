# Mandatory Milestone 4 — Owner/Architect Decision Record (Path A Preparation)

- **Decision date:** 2026-12-29
- **Decision source:** owner instruction “ChipComposer — Execute the M4
  Owner/Architect Decision Package”, selecting **Path A — Explicitly Accepted
  Prototype Scope** for documentation and acceptance-preparation purposes;
  subsequently resolved by owner instruction “ChipComposer — Formal M4 Prototype
  Acceptance: Governance Resolution and Owner Authorization” selecting
  **Option A** (formal acceptance under bounded prototype scope).
- **Status:** Owner/architect decision dispositions and documentation-only
  reconciliation recorded. **OD-01 is resolved by the owner’s explicit Option A
  authorization; Mandatory Milestone 4 is formally ACCEPTED — BOUNDED PROTOTYPE
  SCOPE** per
  [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md).
  **A1, A2, and T6 remain PARTIAL; their outstanding requirements are not waived
  for later release qualification.** This is not full technical/platform/release
  qualification.
- **Evidence snapshot:** unchanged; current verified code/test evidence is
  **564 workspace / 149 GUI release / 61 focused passed** from the T6 QA
  re-review. No source, test, fixture, dependency, system setting, package, or
  runtime behavior was changed by this record.

## 1. Formal acceptance convention finding (OD-01 prerequisite — resolved)

Before recording Path A, the formal acceptance convention in
`docs/13-development-roadmap.md` was inspected against the prior milestone
acceptance records.

- `docs/13` states that it contains “proposed sequencing and acceptance gates”
  and lists the acceptance criteria for each milestone. It defines no explicit
  status vocabulary or procedure permitting formal milestone acceptance while
  an acceptance criterion is explicitly retained as **PARTIAL**.
- Prior formal acceptance records follow the practice of accepting only with
  technical criteria recorded as **PASS** on their documented/approved scopes,
  while limitations, exclusions, and provisional items remain visible:
  - M1: accepted within its stated scope and limitations (Project JSON v2
    freeze only; complete Rust API excluded/provisional).
  - M2: accepted on documented scopes with **C1–C5 = PASS**; limitations and
    unresolved items preserved.
  - M3: accepted on documented scope with **A1–A4 = 4/4 PASS**; limitations,
    exclusions, provisional items, and `MissingTarget` gaps preserved.
- `docs/13` contains no explicit rule authorizing formal M4 acceptance with A1,
  A2, or T6 explicitly remaining **PARTIAL**. The existing convention therefore
  does **not visibly permit** that approach.

**Consequence at the time of Path A preparation:** this record did **not**
invent an alternative acceptance rule and did **not** prepare a formal
acceptance record claiming eligibility. Path A was recorded as the
owner-selected **documentation and acceptance-preparation direction** with
prototype scope and exceptions documented; A1, A2, and T6 remain **PARTIAL**.
The owner needed to explicitly resolve this convention conflict, either by:

1. issuing an explicit owner governance decision defining how a bounded
   prototype-scope milestone may be accepted with named criteria retained as
   PARTIAL (without reinterpreting them as PASS), or
2. requiring the strict-evidence path that brings the criteria to PASS on
   documented scope before acceptance.

**Resolution update (2026-12-29):** the owner explicitly selected **Option A**
and authorized the M4-specific bounded prototype acceptance exception in
[`milestone-4-prototype-acceptance-governance.md`](milestone-4-prototype-acceptance-governance.md)
and the M4-only disposition note in `docs/13` §6. The original requirements are
unchanged; no PARTIAL was converted to PASS; this exception applies only to M4
and is not a general future-milestone policy. The formal acceptance record is
[`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md). All
other original `docs/13` wording remains unchanged; the Path A conflict finding
above is retained as historical context.

## 2. Decision dispositions (OD-01 through OD-13)

Each disposition below records the documented prototype-scope decision or
architect authorization applied by this task. Owner decisions and architect
decisions are distinguished; none approves/freezes an ADR or public Rust API or
accepts M4.

| ID | Classification / authority | Disposition | Explicitly retained limitation / future gate |
|---|---|---|---|
| **OD-01** | Owner (acceptance authority); architect advisory | **Resolved by owner Option A authorization:** M4-specific bounded prototype acceptance exception established (governance addendum + `docs/13` §6 M4-only disposition); formal acceptance recorded in `milestone-4-formal-acceptance.md`. Original criteria/wording and all verdicts preserved; **M4 ACCEPTED — BOUNDED PROTOTYPE SCOPE; A1/A2/T6 remain PARTIAL.** | Exception applies only to M4, not future milestones; A1/A2/T6 outstanding requirements and all deferred gates not waived for later release qualification. |
| **OD-02** | Owner + architect | Accept existing deterministic keyboard/focus/stuck-note evidence and executed native core evidence (KWin minimize/restore, Alt+Tab WM shortcut, Show Desktop, native Wayland focus/deactivation, real CPAL preview + PulseAudio silence-after-focus-loss) for bounded prototype scope. **A1 remains PARTIAL.** Five cases remain outstanding: (1) live Dvorak/AZERTY layouts, (2) real IME interaction, (3) native Wayland key-input verification, (4) hardware key-repeat verification, (5) physical dock-drag verification. | Retain as release/Phase 9/ADR-004 verification gates; deterministic `keyboard_layout_ime`/`native_focus`/`preview_audition` and executed native logs remain the evidence, not a claim the five cases ran. |
| **OD-03** | Owner (product scope) | Accept existing prototype preview limitations: opt-in physical-key audition; chromatic pulse/triangle only; Noise/DMC audition unsupported; DMC returns `DmcPreviewUnsupported`; requires ready `PlaybackController`; triangle stop uses canonical `$4008=0x00`; concurrent triangle preview may retain held-DAC state. No preview functionality expanded. | Documented limitation; no implementation work required for M4 prototype scope; later product scope decision if expanded audition desired. |
| **OD-04** | Owner + architect | Accept existing host/developer A2 measurements as prototype evidence only; do **not** describe as reference-desktop qualification. **A2 remains PARTIAL.** | Approved reference desktops (Windows/macOS/Linux per docs/04 §1/Q-04) and ≥10-run warm baseline remain Phase 0/Phase 9 gates. |
| **OD-05** | Owner + architect | Accept existing warm-page-cache load/save evidence within bounded prototype scope; no cache clearing, reboot, or privileged operations performed. | Controlled cold-cache I/O measurement on approved reference rigs remains Phase 0/Phase 9 gate. |
| **OD-06** | Owner + architect | Accept existing structural/synthetic stress DMC fixture **only as UI virtualization/responsiveness evidence**; explicitly **not** a hardware-valid DMC bank and no production driver, mapper, memory-layout, or asset-placement compatibility claimed. No fixture changed/fabricated. | Hardware-valid DMC bank/package fixture requires approved production driver/mapper layout (docs/10, ADR-011 provisional) and later fixture/validation work (Phase 7–8). |
| **OD-07** | Owner + architect | Keep 10-minute rendered-audio workload outside GUI responsiveness criterion A2; do not claim A2 satisfies NFR-AUD-006. A2 remains PARTIAL. | Retain as separate audio/Phase 9/M2 C4 NFR-AUD-006 verification requirement. |
| **OD-08** | Owner | Record accurate environment: host verification used system Rust/Cargo **1.101.0**; repository-pinned **1.100.1** unavailable; **`rustup` unavailable**. Apply a narrowly scoped **temporary M4 prototype-evidence waiver** for this toolchain discrepancy only, based on the existing convention of recording the environment limitation and the prior acceptance-preparation allowance for an owner-approved waiver. | **Does not apply to release qualification**; pinned Rust 1.100.1 CI verification (`ci.yml`) remains required before release. Repo `rust-toolchain.toml` pin unchanged; no Rust/rustup installed. |
| **OD-09** | Architect-led, owner-authorized | Documentation-only provisional contract reconciliation performed: `docs/16` inline notes + §15; `docs/09` §6.3/§7 prototype notes; `docs/17` ADR-018 marked **Provisional — not approved**; `docs/review/10-specification-change-log.md` M4 reconciliation entry. All APIs remain provisional/unfrozen; no runtime behavior change. | Does not approve ADR-004/006/011/018 or any ADR, does not freeze APIs, does not expand Project JSON v2 freeze; T5/A1 implementation not reopened. |
| **OD-10** | Owner + architect | **No new public Rust API or contract freeze established.** `docs/16` remains proposed/unfrozen; Project JSON v2 existing approved freeze scope unchanged; no ADR approved; no freeze inventory expanded. | Any future freeze requires separate explicit owner/architect authorization, inventory/review, and ADR disposition. |
| **OD-11** | Owner | Accept T5 non-blocking findings **F1–F5** and existing host-only device evidence as non-blocking for bounded M4 prototype scope. T5 remains PASS for documented scope. | Physical unplug/route-change/native Windows/macOS device matrix remains later release/Phase 9 gate; optional hardening not performed and not required for M4 prototype scope. |
| **OD-12** | Owner + architect | Accept existing deterministic AccessKit/accessibility/shortcut-router evidence for bounded prototype scope; **T6 remains PARTIAL**. Native manual screen-reader matrix (Orca/NVDA/VoiceOver) deferred to Phase 9/ADR-004 verification. No Orca/accessibility package installed, no accessibility settings changed. | Linux Orca, Windows NVDA, macOS VoiceOver manual workflows remain future verification gates; no unexecuted run claimed PASS. |
| **OD-13** | Owner + architect | Accept documented upstream `egui_dock 0.23.0` splitter accessible-name limitation for bounded prototype scope. Named `Save layout`/`Reset layout` controls and `Ctrl+Alt+S`/`Ctrl+Alt+R` keyboard shortcuts remain the documented recovery alternative. | Keep visible for Phase 0/ADR-004/Phase 9 framework review; no fork/vendor/replace/patch of `egui_dock`. |

## 3. Authority and approval boundaries recorded

- **Owner:** formal M4 acceptance/rejection (not granted/claimed here); scope
  dispositions OD-01, OD-03, OD-08, OD-11 and the owner half of OD-02/04/05/06/
  07/12/13; authorization for any package/system changes (none performed);
  resolution of the §1 acceptance-convention conflict before formal acceptance.
- **Architect:** provisional contract/documentation reconciliation OD-09;
  confirming no API freeze under OD-10; shared technical interpretation for
  OD-02/04/05/06/07/12/13. No ADR is approved and no API is frozen by this
  record.
- **Not performed / prohibited:** source/test/fixture/dependency changes,
  installing packages/tools, OS/desktop/accessibility/audio/device setting
  changes, destructive operations/cache clearing, modifying prior QA reports
  or rewriting historical evidence, changing `docs/13` requirements,
  converting PARTIAL to PASS, accepting/closing M4, staging/committing/pushing.
- **Historical record handling:** `docs/implementation/milestone-4-acceptance-preparation.md`
  is retained intact and marked historical/superseded by the current Path A
  preparation record and this decision record; its earlier evidence was not
  rewritten. `docs/implementation/milestone-4-final-acceptance-readiness.md`,
  `milestone-4-owner-architect-decision-package.md`, and all QA reports remain
  intact as evidence references.

## 4. Status statement

**Mandatory Milestone 4: ACCEPTED — BOUNDED PROTOTYPE SCOPE** per
[`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md) and the
owner-authorized M4-specific exception. **A1, A2, and T6 remain PARTIAL; their
outstanding requirements are not waived for later release qualification.** This
record remains a documentation/decision record only; it does not approve/freeze
any ADR or public API, convert PARTIAL to PASS, or claim full technical/platform/
release qualification.
