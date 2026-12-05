# Milestone 1 — Owner Decision Packet

**Date:** 2026-12-04
**Prepared for:** Project owner
**Purpose:** Phase 1 decision handoff only.
**Status:** Decisions open. No remediation authorized.

> This is a decision-handoff document, **not** an audit report, approval record, or
> remediation plan. It does not change the audit verdict. The audit reports
> `00`–`07` remain the independent evidence. No source, test, fixture, manifest,
> specification, ADR, or existing audit report was modified to produce this file.

---

## 1. Repository state verified

| Item | Result |
|---|---|
| HEAD | `4c53672` (`update permissions in agents`) — the same commit audited |
| Tracked tree | Clean |
| Only working-tree addition | `docs/review/milestone-1-final-audit/` (audit reports and this packet) |
| Workspace crates | `nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, `nes-audio-output` |
| Current project format | v2, still explicitly pre-freeze |
| Current preset format | v1, still explicitly pre-freeze |

Commands rerun during the handoff inspection:

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | PASS, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS, exit 0 |
| `cargo test --workspace --locked` | PASS — **210 passed, 0 failed, 1 ignored** |
| `cargo tree -p nes-domain -e normal` | PASS — no APU/engine/audio-output/CPAL/MIDI/GUI dependency |
| `cargo tree -p nes-domain -e dev` | `proptest` only |

Not rerun: `cargo build`, `cargo doc`, `cargo deny`, GitHub CI, fuzzing,
external ROM/emulator/hardware checks, and device/GUI/MIDI/export tests.
These are not reported as passed.

---

## 2. Finding reconciliation — M1-F01 through M1-F10

All findings still apply at the current HEAD. Two details needed correction or
additional evidence.

| Finding | Status | Current evidence |
|---|---|---|
| **M1-F01** — Public API and JSON schema are not frozen | **Still applies — high blocker** | `docs/07-domain-model.md:3`, `docs/08-project-format.md:3`, and `docs/16-api-contracts.md:1` remain proposed. Phase 1D/1E still say freeze not granted. `DriverProfile` has public fields and no `#[non_exhaustive]`. |
| **M1-F02** — Strict Target omits documented static hardware checks | **Still applies — confirmed behavior gap** | `session.rs` validates integrity, effects, and driver capabilities. `driver.rs::validate_against_driver` checks region/channels/limits/note range/effects, not timer representability. `validation.rs::validate_note` checks channel and MIDI range only. `timing.rs` reports out-of-range timers but is not wired into transactions. |
| **M1-F03** — Phase 0/Phase 1 governance unresolved | **Still applies** | Roadmap Phase 0 and M1 freeze requirements remain. Implementation README says pre-gate. ADR “Accepted” still means recommended only. |
| **M1-F04** — Phase 3 consumes provisional contracts | **Still applies** | Actual `CompilationRequest` is `{ song, options }`; docs16 proposes driver profile and effect execution registry. `CompilationIdentity` lacks profile/source/binary/effect-registry version fields. Initial effects are hardcoded in `compiler.rs`. |
| **M1-F05** — Historical v1 fixture missing | **Still applies; new compatibility detail found** | Only `all_entities_v2.json` is present. `tests/store.rs` synthesizes v1 by removing `preset_metadata` from v2. A genuine v1 fixture exists in git at `d610a9b` and was deleted in `d6f7171`. See D-15. |
| **M1-F06** — Package errors not fully typed | **Still applies** | `PresetError::Package(String)` and `ProjectSaveError::Package(String)` remain. |
| **M1-F07** — `EffectTiming` documentation/API inconsistency | **Still applies** | Docs06/07/16 now contain boundary notes saying structural metadata. But `effect.rs` still says “When an effect is applied by the target execution model,” defines `PerTick` as “each engine tick,” and calls `timing` a “Timing semantics descriptor.” No engine execution registry exists. |
| **M1-F08** — Stale status text | **Still applies; one audit detail is inaccurate** | Confirmed: `AGENTS.md:13` says five crates while `:64` says three; root `README.md:26–27` says macros/checkpoint seek unimplemented; implementation README lines 103–104 stale; `compiler.rs:5–7` and `migration.rs:3–4` stale; `persistence.rs:3` calls `ProjectStore` stable while docs16 says freeze pending. However, `docs/README.md` itself does **not** currently say “three-crate”; implementation README line 108 claims it does. |
| **M1-F09** — No direct `FilePresetStore` test | **Still applies** | `FilePresetStore` is implemented and exported, but no test references it. Preset tests use `MemoryPresetStore`. |
| **M1-F10** — No formal M1 acceptance record | **Still applies** | No prior acceptance artifact found. The only new files are the audit reports and this packet. |

---

## 3. Confirmed settled items — not reopened

Current code and documentation agree on these. They are not decision requests:

- canonical v2 JSON writes explicit `preset_metadata: null`;
- `PresetStore::load` returns `LoadedPreset`;
- preset import remaps embedded asset paths under `assets/samples/<new-id>/`;
- preset format v1 is the first preset schema with no historical migration.

---

## 4. New evidence affecting M1-F05

The genuine v1 fixture was recovered from `d610a9b` and loaded through the
current code in a temporary probe outside the repository.

Observed:

- the v1→v2 migration succeeds and reports `{ from_version: 1, to_version: 2 }`;
- structural integrity passes;
- current effect-registry validation rejects the historical v1 content:
  - `pitch.slide_down` stores a `Word` operand; the current registry requires `Byte`;
  - `volume.set` stores a `Pair` operand; the current registry requires `Byte`;
  - `pitch.slide_up` stores `None` in one row; the current registry requires `Byte`.

The historical v1 fixture also differs in other content from the current
all-entity v2 fixture. The v2 **schema** still appears compatible, but the old
fixture’s effect **content** predates later semantic/registry changes. This
affects what the historical before/after golden can prove. See D-15.

---

## 5. Decision packet

All OD-01 through OD-12 remain open. None is approved by the current tree.

### A. Mandatory Phase 0 / milestone gate decisions

| ID | Decision requiring your approval | Documented alternatives | Consequence / work blocked |
|---|---|---|---|
| **OD-01** | Has Phase 0 formally exited, and is the current workspace authorized as the project baseline? | Record an explicit Phase 0 exit/baseline; or explicitly defer Phase 0 and M1 acceptance; or authorize remediation only as pre-gate prototype work. | Blocks M1-F03/F10 and any baseline or milestone-acceptance claim. No code change itself. |
| **OD-02** | How should Phase 0 freezes (format v1/effect registry/driver ABI/mock) and the Phase 1 API/schema freeze be sequenced, given the code now writes v2? | Staged Phase 0 contract baseline followed by Phase 1 ratification; owner-approved roadmap change/deferment; or no freeze. | Blocks M1-F01/F03/F04 and determines whether current v2 can be ratified or needs a revised gate. |
| **OD-03** | What exact scope is frozen for M1: full public API plus full schema, or a formally scoped freeze? | Full freeze; scoped freeze of stable entity/persistence contracts with diagnostics, driver/effects, codecs and session details excluded (Phase 1D recommendation, not approval); or defer. | Blocks M1-F01/F04 and defines exactly what Phase 2 may mark frozen and what remains provisional. |
| **OD-10** | Are residual security/fuzz/crash-durability and dependency/license gates acceptable for the M1 baseline? | Accept with named limitations; require evidence now; or defer baseline. | Blocks Phase 0/M1 baseline and M1-F03/F10. The project license decision remains separate and unresolved. |

### B. Contract-surface decisions

| ID | Decision requiring your approval | Documented alternatives | Consequence / work blocked |
|---|---|---|---|
| **OD-04** | Are public entity fields a supported read/write API or read-only by convention, and should constructors/accessors enforce the policy? | Keep public fields as serialization/read surface with command-only mutation; declare public mutation supported; enforce private fields/accessors (source-breaking). | Blocks M1-F01 public API freeze and consumer expectations. |
| **OD-05** | Is the `ProjectSession` trait sufficient, or must history-state and preset-import operations be available through a trait? | Keep `DomainSession` concrete extras as non-stable; extend `ProjectSession`; introduce a separate extension trait. | Blocks M1-F01 and the GUI/mock/Phase 3 consumer surface. |
| **OD-06** | Should `ProjectCodec`/`PresetCodec` remain stable public APIs or be hidden behind `ProjectStore`/`PresetStore`? | Stable public codecs; hide/deprecate public codecs (breaking); leave public but explicitly provisional. | Blocks M1-F01 and public re-export/test structure. |
| **OD-07** | Is the partial `Diagnostic` an interim/versioned envelope, or must the full diagnostic schema exist before freeze? | Versioned minimal envelope with documented exclusions; implement full schema before freeze; keep provisional. | Blocks M1-F01/F04/F06 and diagnostic consumers, including Phase 3 compiler returns. |
| **OD-08** | What versioned `DriverProfile`/effect-registry content is frozen, and what belongs to domain versus export? | Full content freeze; type-shape-only freeze; keep provisional. Also choose domain capability projection versus export-owned ABI/provenance. | Blocks M1-F01/F04/F07 and Phase 3 compiler request/identity, effect execution, and strict-driver validation. |
| **OD-09** | Is driver-only `ExportConfiguration` the intended v2 contract with future version bumps, or must omitted NSF/game/render/MIDI groups be added before freeze? | Accept driver-only v2 plus explicit future version plan; add omitted groups before freeze; defer. | Blocks M1-F01 whole-project schema freeze and any migration/version plan for export settings. |
| **OD-11** | Are preset extension payloads part of the frozen `.chipinst` schema? | Include opaque preservation; exclude with a documented rejection/preservation policy; defer. | Conditional: blocks M1-F01 only if preset-schema freeze is in scope. |
| **OD-12** | Is domain `EffectTiming` structural/display metadata or execution scheduling semantics? | Structural metadata in domain with engine-owned execution descriptors (current docs06/16 text); execution semantics in domain with revised engine ownership; defer effect freeze. | Blocks M1-F01/F04/F07 and one consistent effect contract for Phase 3. |

### C. Additional decisions surfaced by current evidence

| ID | Decision requiring your approval | Documented alternatives | Consequence / work blocked |
|---|---|---|---|
| **D-13** (M1-F06) | Should package failures stay matchable as typed variants, or is an opaque stable `Package(String)` explicitly accepted? | Add typed package error variants; explicitly accept opaque `Package(String)` with documented limits; leave provisional. | Blocks M1-F06 and the typed-error/freeze boundary in M1-F01. |
| **D-14** (M1-F02) | Approve implementing the documented Phase 1 Strict Target static hardware rules in transaction validation, or explicitly approve a scope deferral. | Implement the documented rules now; approve a documented M1 limitation/deferral; or narrow the approved scope with an explicit contract change. | Blocks M1-F02/M1-06. Implementation would change Strict behavior: currently committable out-of-range note/timer combinations would be rejected with hardware diagnostics. |
| **D-15** (M1-F05) | What must the historical v1→v2 golden prove, given the old fixture’s effect content no longer passes the current provisional registry? | (a) Treat it as schema/migration evidence: migration report, ID/asset/extension preservation, deterministic resave, without requiring current effect-registry validity; (b) add explicit legacy effect-content normalization with defined mappings; (c) use a different genuine historical v1 revision if one exists. | Blocks M1-F05 golden design and any claim that migrated historical v1 projects are fully valid under the current effect contract. Option (b) is a schema/semantic change and needs its own review/ADR. |

---

## 6. Blocked work map

Without answers, the following will not start:

- any public API/schema freeze or stability marking — **OD-02/03/04/05/06/07/08/09/11**;
- Phase 3 compiler request/identity/effect alignment — **OD-08/12**;
- `EffectTiming` source/documentation reconciliation — **OD-12**;
- typed package-error remediation — **D-13**;
- Strict Target timer-representability work — **D-14**;
- final historical v1 golden acceptance — **D-15**;
- any M1 acceptance or baseline claim — **OD-01/02/03/10**.

Documentation synchronization for stale status text (M1-F08) and direct
`FilePresetStore` tests (M1-F09) require no new product decision, but no edits
will be made until the remediation scope is approved.

---

## 7. Suggested order for answering

1. **Gate:** OD-01, OD-02, OD-03, OD-10.
2. **Contract scope:** OD-04 through OD-09, OD-11, OD-12.
3. **New issues:** D-13, D-14, D-15.
4. **Phase 2 scope:** list which findings and workstreams are authorized.

If a full freeze is not intended, state explicitly which contracts remain
provisional. If a scoped freeze is intended, name the included and excluded
symbols or categories.

---

## 8. Response template

Copy and complete the relevant lines.

```text
OD-01 (Phase 0 exit / baseline):
OD-02 (Phase 0 ↔ Phase 1 freeze sequence):
OD-03 (freeze scope: full / scoped / defer; inclusions/exclusions):
OD-04 (public fields):
OD-05 (ProjectSession surface):
OD-06 (codec visibility):
OD-07 (Diagnostic schema):
OD-08 (DriverProfile/effect registry; domain/export split):
OD-09 (ExportConfiguration):
OD-10 (security/fuzz/license gates):
OD-11 (preset extensions):
OD-12 (EffectTiming semantics):
D-13 (package error typing):
D-14 (Strict Target static hardware rules):
D-15 (historical v1 golden evidence policy):

Approved Phase 2 scope:
Explicitly deferred items:
Additional constraints:
```

---

## 9. Acceptance boundary

Milestone 1 is **not accepted** and remains **NOT ACCEPTED** under the audit
verdict until:

- all mandatory criteria have executed evidence;
- the required contract and milestone decisions above are approved by the
  project owner;
- an independent QA review covers the changed evidence;
- Rust Architect review covers API/architecture changes;
- a dated owner acceptance record identifies the accepted contract versions,
  evidence, and accepted limitations.

No statement in this packet should be read as approval of an API, schema,
format, skill, ADR, dependency, license, or milestone status.
