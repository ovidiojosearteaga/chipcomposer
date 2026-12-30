# Mandatory Milestone 4 — Owner-Authorized Prototype Acceptance Governance Exception

- **Date:** 2026-12-29
- **Authority:** Project owner instruction “ChipComposer — Formal M4 Prototype
  Acceptance: Governance Resolution and Owner Authorization” selecting **Option
  A — Formal Acceptance of M4 Under an Explicitly Bounded Prototype Scope**.
- **Scope:** This is a **specific governance exception for Mandatory Milestone
  4 only**. It does not establish a general policy permitting future milestones
  to be accepted with PARTIAL criteria, does not retroactively reinterpret
  M1–M3 acceptance records, and does not approve or freeze any ADR or public
  API.
- **Status:** Exception established; formal acceptance recorded separately in
  [`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md).
  **A1, A2, and T6 remain PARTIAL; their outstanding requirements are not
  waived for later release qualification.**

## 1. Original acceptance-convention conflict

`docs/13-development-roadmap.md` states “proposed sequencing and acceptance
gates” and lists milestone acceptance criteria, but does not explicitly describe
formal acceptance while an acceptance criterion remains **PARTIAL**. Prior
formal acceptance records (M1–M3) recorded acceptance with technical criteria
**PASS** on documented/approved scopes while preserving limitations, exclusions,
and provisional items. The conflict was recorded in
[`milestone-4-owner-decisions.md`](milestone-4-owner-decisions.md) §1 and
[`milestone-4-path-a-acceptance-preparation.md`](milestone-4-path-a-acceptance-preparation.md) §2.
No alternative acceptance rule was invented at that time and no technical
verdict was changed.

## 2. Owner resolution and M4-specific acceptance rule

The project owner has explicitly selected **Option A** and authorizes the
following narrowly scoped rule for M4:

> Mandatory Milestone 4 may be formally accepted as a bounded prototype
> milestone even when specific criteria remain **PARTIAL**, provided that:
> 1. The owner explicitly authorizes the bounded prototype scope.
> 2. Every original criterion and its original wording remain preserved.
> 3. Every original technical verdict remains unchanged.
> 4. Each PARTIAL criterion has its limitations and missing evidence explicitly
>    documented.
> 5. Deferred verification is assigned to an appropriate later phase or release
>    gate.
> 6. The acceptance record distinguishes prototype acceptance from full
>    platform, accessibility, performance, audio, and release qualification.
> 7. No outstanding requirement is represented as completed merely because the
>    milestone has been accepted under the exception.

This rule is **specific to M4**. It is not a general milestone acceptance
policy, and it must not be cited to accept any other milestone with PARTIAL
criteria. It does not alter original `docs/13` tasks, deliverable, or
acceptance criteria; a clearly separated M4-only disposition note in
`docs/13` §6 points to this exception and the formal acceptance record.

## 3. Authorized bounded prototype scope

Under the owner authorization and the documented Path A decisions (OD-02–OD-13):

- **A3 PASS; T1–T4 PASS; T5 PASS (documented scope)** remain valid.
- **A1 PARTIAL; A2 PARTIAL; T6 PARTIAL** remain PARTIAL and are not converted to
  PASS.
- Accepted prototype-scope limitations:
  - A1 existing deterministic keyboard/focus/stuck-note evidence and executed
    native core evidence are accepted for prototype scope; five manual/native
    cases remain outstanding (live Dvorak/AZERTY layouts, real IME interaction,
    native Wayland key-input verification, hardware key-repeat verification,
    physical dock-drag verification).
  - A1 preview limits accepted (OD-03): opt-in physical-key audition; chromatic
    pulse/triangle only; Noise/DMC audition unsupported; DMC typed
    `DmcPreviewUnsupported`; ready `PlaybackController` required; triangle stop
    `$4008=0x00`; concurrent triangle preview held-DAC caveat.
  - A2 host/developer measurements accepted only as prototype evidence, not
    reference-desktop qualification (OD-04); warm-cache evidence accepted within
    prototype scope with controlled cold-cache verification deferred (OD-05);
    structural/synthetic DMC fixture accepted only as UI virtualization/
    responsiveness evidence, not a hardware-valid bank/driver/mapper/layout
    claim (OD-06); NFR-AUD-006 10-minute rendered audio remains outside A2
    (OD-07).
  - Toolchain waiver (OD-08): host Rust/Cargo 1.101.0 evidence with pinned
    1.100.1 and `rustup` unavailable; narrowly scoped temporary M4
    prototype-evidence waiver only; pinned 1.100.1 CI verification remains
    required before release.
  - T5 non-blocking F1–F5 and host-only device evidence accepted within
    prototype scope (OD-11); T5 remains PASS for documented scope.
  - T6 deterministic AccessKit/accessibility/shortcut-router evidence accepted
    for prototype scope; native manual screen-reader matrix deferred and T6
    remains PARTIAL (OD-12); upstream `egui_dock 0.23.0` splitter accessible-name
    limitation accepted with named Save/Reset layout controls and
    `Ctrl+Alt+S`/`Ctrl+Alt+R` alternative (OD-13).
  - OD-09 documentation-only provisional reconciliation retained; ADR-018
    remains **Provisional — not approved**; OD-10 confirms no new public Rust
    API or contract freeze; Project JSON v2 approved freeze scope unchanged.

## 4. Outstanding evidence and deferred gates (not waived)

- **A1:** five native/manual cases above → later release / Phase 9 / ADR-004
  verification gates.
- **A2:** approved reference desktop qualification and required ≥10-run
  reference baseline; controlled cold-cache I/O measurements; hardware-valid
  DMC bank under an approved driver/mapper layout; NFR-AUD-006 10-minute
  rendered-audio workload (separate audio / Phase 9 / M2 C4 gate) →
  Phase 0 / Phase 7–8 / Phase 9 gates.
- **T6:** native manual screen-reader verification with Orca, NVDA, and
  VoiceOver as applicable; future review of the `egui_dock` splitter
  accessible-name limitation → Phase 9 / ADR-004 / Phase 0 gates.
- **Other release gates preserved:** T5 physical unplug/route-change and native
  Windows/macOS device verification; pinned Rust 1.100.1 CI verification before
  release; relevant Phase 7–8 driver/export verification; all existing M2 audio
  and hardware verification obligations; physical NES/analog claims; Phase 0
  exit, license/dependency, driver/export and production-parity gates.

**No deferred requirement is represented as completed or waived by this
exception or by prototype acceptance.**

## 5. Distinction between prototype acceptance and full compliance

Formal acceptance under this exception means Mandatory Milestone 4 is
administratively accepted as a **bounded prototype milestone** for the scope
documented in the M4 implementation evidence. It does **not** mean:

- every original M4 criterion achieved full technical compliance;
- A1, A2, or T6 became PASS;
- native-platform/accessibility compatibility, reference-desktop performance
  qualification, hardware-valid DMC bank compatibility, NFR-AUD-006, physical
  device reliability, or production/release qualification were established;
- any public Rust API or ADR was approved or frozen;
- Project JSON v2 freeze scope was expanded; or
- any limitation or deferred gate was waived.

The authoritative acceptance record is
[`milestone-4-formal-acceptance.md`](milestone-4-formal-acceptance.md).
