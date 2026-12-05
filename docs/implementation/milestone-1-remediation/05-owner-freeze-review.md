# Milestone 1 — Independent Owner Freeze Review

**Date:** 2026-12-04  
**Scope:** Decision preparation only; no implementation or contract changes  
**Milestone 1:** **NOT ACCEPTED**  
**Phase 0:** **NOT EXITED**  
**Contract freeze:** **NOT GRANTED**

> This review does not approve any contract, grant a freeze, declare Phase 0
> exited, or accept Milestone 1. The working tree was already intentionally
> modified. No implementation files, prior reports, or historical audit reports
> were changed as part of this review. No files were staged, committed, pushed,
> reset, or discarded.

## 1. Executive assessment

The remediation is a substantial and useful owner-review package. Its current
status statements are appropriately explicit: the inventory is proposed, the
remediation is complete only for owner review, and neither Phase 0 nor Milestone
1 has passed. The independent QA report records broad verification, including
243 passing workspace tests, dependency isolation, and historical fixture
authenticity. Those results are evidence of the current implementation; they do
not approve the proposed public contracts.

**Recommendation: do not approve the inventory as a freeze record in its current
form.** It is suitable for owner discussion, but its proposed-stable rows combine
several distinct boundaries—Rust source API, raw Serde representation, native
package behavior, validation semantics, and concrete storage implementation—
without always defining which one is frozen. The review found further issues
that materially affect proposed-stable domain invariants and persistence:

1. `Project` JSON shape and Rust mutation/API shape are not yet separated by an
   owner decision. The model and nested fields remain publicly mutable, and the
   command surface does not cover all documented edits.
2. The format specification promises rejection of unknown core fields, but
   several internally/adjacently tagged public enums do not declare
   `deny_unknown_fields`. Existing unknown-field coverage tests only the
   top-level `Project`; nested enum payload behavior is not established by that
   test.
3. The domain model requires at most one loop per `LoopScope`, while
   `validate_integrity` does not enforce that invariant. The engine selects the
   first matching loop, making duplicates order-dependent.
4. The intended stable `ProjectStore` and `PresetStore` traits do not expose
   generic asset insertion or retrieval. DMC project and preset workflows use
   assets, but current asset access is on concrete store/codec methods.
5. A project may pass project-format migration and structural validation but
   then be rejected by `DomainSession` in Composer mode because the current
   provisional effect registry classifies a historical operand mismatch as an
   integrity error. Schema migration success is not current semantic/session
   compatibility.
6. Diagnostic “schema version 1” is a Rust constant, not a serialized version
   field. Diagnostic Serde behavior and rule/suppression value stability need an
   explicit boundary.
7. Driver/effect contracts, the Phase 0 technical baseline, and required Phase 0
   spikes and human gates remain open.

These are not all QA defects: several are unresolved owner/API questions, some
are specification/implementation mismatches, and some are evidence limitations.
They must remain distinguished. This review recommends **deferring a scoped
freeze** until the decisions and blocking contract mismatches below are
addressed. A limited set of contract components is a credible candidate for
later ratification, but none is granted stable status here.

## 2. Review basis and evidence limits

### Materials reviewed

- All files in `docs/implementation/milestone-1-remediation/`:
  `00-owner-decisions.md`, `01-remediation-backlog.md`,
  `02-proposed-freeze-inventory.md`, `03-independent-qa-review.md`, and
  `04-final-remediation-report.md`.
- Architecture and contract documents: `docs/06-system-architecture.md`,
  `docs/07-domain-model.md`, `docs/08-project-format.md`,
  `docs/13-development-roadmap.md`, `docs/15-risks-and-open-questions.md`,
  `docs/16-api-contracts.md`, `docs/17-architecture-decision-records.md`, and
  `docs/review/10-specification-change-log.md`.
- Current public API and implementation under `crates/nes-domain/src/`,
  relevant `crates/nes-domain/tests/`, and the Phase 3 compiler and tests under
  `crates/nes-engine/`.

Read-only technical reviews were obtained from the Rust Architect, Music Domain,
and Hardware Research specialists. They are advisory reviews, not owner
approval. QA's independent report was treated as recorded verification
evidence; QA was not asked to re-review or certify its own implementation work.

### Verification boundary

This review did **not** rerun build, lint, or test commands. It inspected the
implementation, documentation, test sources, and the recorded QA evidence.
Accordingly:

- QA's reported `cargo fmt --all -- --check`, Clippy, workspace tests, build,
  documentation, and `cargo tree -p nes-domain -e normal` results remain QA's
  results, not tests run by this review.
- QA records `cargo deny check` as **not run** because `cargo-deny` was
  unavailable; CI was not executed.
- No external NES hardware, emulator, ROM, driver-parity, or real-device
  conformance is claimed.
- The repository hardware research is the cited basis for the hardware
  observations below; this review does not make an independent console
  conformance claim.

The initial read-only `git status --short --branch` showed the intentional dirty
working tree described by the owner. This review created only this report.

## 3. Proposed inventory assessment

The proposed inventory is careful to state **NOT FROZEN** and to list
provisional/out-of-scope areas (`02-proposed-freeze-inventory.md:4–12,
22–39, 152–162`). Its largest weakness is not the status vocabulary; it is
insufficient precision about the contract boundary behind each status.

| Inventory area | Assessment |
|---|---|
| **Identifiers and scalar values** (`02:43–48`) | Transparent scalar representations match `ids.rs` and `song.rs`. The public `.0` fields intentionally allow invalid values; validation, not construction, enforces ranges. Freeze the representation separately from validity rules and specify whether direct Rust construction and direct Serde are supported contracts. |
| **Project/entities/configuration** (`02:52–66`) | The current v2 payload and base-APU entity shape are plausible format candidates, but `Project` being “PS shape / PR mutation policy” is not a complete Rust API decision. The inventory makes field privatization a freeze prerequisite, yet the current fields remain public and the owner has not accepted the deferral. Nested public record fields and absent mutation commands must also be covered. |
| **Validation/diagnostics** (`02:68–78`) | It is appropriate to keep `Diagnostic`, `ValidationReport`, and `validate_static_hardware` provisional. However, persisted `WarningSuppression.rule_id` values are marked provisional without a defined stale/unknown-rule policy. The validation inventory also does not reconcile the documented duplicate-loop invariant with the current validator. |
| **Driver/effect types** (`02:80–88`) | Keeping driver/effect content and semantics provisional is correct. The proposed “PS growth shape” for `DriverProfile`, `DriverLimits`, and `EffectSpec` should not be read as an additive-compatibility guarantee: current constructors are positional, public fields remain mutable, and `#[non_exhaustive]` does not make a changed constructor signature source-compatible. |
| **Persistence and presets** (`02:90–100`) | Project v2/v1→v2 migration and preset v1 behavior are documented, but only package-level persistence preserves preset extensions; direct `PresetPackage` Serde drops them. The generic store traits also cannot exchange asset bytes. Project concrete stores are marked PS while preset concrete stores are PR, although OD-06 describes the traits—not their concrete methods—as the intended abstraction boundary. |
| **Commands/session/codecs** (`02:102–117`) | Keeping codecs and `DomainSession` extras provisional follows OD-05/OD-06. The core traits and `DomainCommand` still need a clearly bounded contract: command coverage is incomplete for documented edits, `ProjectSession` returns `&Project`, and its result types expose provisional diagnostics/errors. |
| **Out-of-scope Phase 3** (`02:119–125`) | Excluding compiler, APU, device, GUI, MIDI, and export implementation from a domain freeze is sensible. It must not be interpreted as declaring their required inputs stable. Current compiler code still hardcodes a four-effect subset and has no injected driver profile/effect execution registry. |

### Inventory completeness

The table names many types, but a freeze-ready inventory must state exact Rust
fields/variants/methods, constructor policy, Serde names/tags/defaults,
`#[non_exhaustive]` status, validation semantics, and compatibility consequences.
For example:

- `Project::hardware()` exists (`crates/nes-domain/src/project.rs:50–105`) but
  is omitted from the accessor list in `docs/16-api-contracts.md:17–30`.
- Public enums including `LoadSource`, `SaveTarget`, `Severity`, `RuleLayer`,
  and `AnalysisStage` are currently exhaustive; adding variants can break
  downstream exhaustive matches.
- Many public entity structs are constructible with literals and are not
  `#[non_exhaustive]`; adding a field is a source break independently of whether
  the JSON migration is compatible.
- The inventory does not say whether raw `Serialize`/`Deserialize` on public
  Rust values is part of the stable format contract, or whether only
  `ProjectStore`/package behavior is supported.
- `ProjectStore` concrete types are marked PS, but their inherent asset/cache
  methods are not distinguished from the trait boundary. OD-06 prefers
  `ProjectStore`/`PresetStore` as abstractions; it does not explicitly approve
  every convenience method on `FileProjectStore` or `MemoryProjectStore`.

## 4. Contracts that are credible freeze candidates

“Candidate” here means there is useful implementation evidence and a bounded
owner decision can be prepared. It does **not** mean the contract is currently
safe or approved to freeze.

| Candidate scope | Evidence | Conditions before ratification |
|---|---|---|
| **Headless ownership/dependency direction** | `crates/nes-domain/src/lib.rs:1–8`; `docs/06-system-architecture.md:52–56, 80–120`; QA reports `nes-domain` has no APU/engine/audio-output/CPAL/MIDI/export/GUI dependencies (`03-independent-qa-review.md:19–26`). | Treat current five-crate workspace as a prototype. ADR-002's eight-crate layout remains proposed/recommended, not a newly approved boundary (`docs/17:19–25`; `AGENTS.md:61–69`). |
| **Core scalar ID and value representation** | Transparent newtypes in `crates/nes-domain/src/ids.rs`; `SectionColor` in `song.rs`; tests and all-entity round-trip evidence. | Freeze representation separately from range validity. State that `.0` is source-public and ranges are checked by validation, or choose validated constructors/accessors. Include exact JSON representation and future field/variant rules. |
| **Structural transaction semantics** | `ProjectSession` methods in `session.rs:84–104`; `commit` validates before replacing state and updating history (`session.rs:259–290`); QA reports Strict rollback and Composer diagnostics tests (`03:54–61`). | Ratify only exact implemented passes and modes. Keep the validation catalog provisional; resolve missing invariants and the initial Composer diagnostics limitation (`docs/16:112–135`). |
| **Project schema v2 and v1→v2 migration** | v2's `preset_metadata` writer and v1 migration in `instrument.rs:19–24` and `migration.rs:83–97`; golden tests in `tests/migration_golden.rs:80–160`; QA authenticates the historical JSON fixture (`03:31–35`). | Decide exact input permissiveness, unknown nested enum fields, raw Serde versus package scope, and semantic limits. The historical fixture is a genuine JSON document; the test reconstructs its ZIP wrapper and uses the test asset fixture. Do not equate schema migration success with current effect-registry/session validity. |
| **Driver-only `ExportConfiguration` v2 scope** | `project.rs:167–187`; `docs/07-domain-model.md:423–455`; the inventory explicitly excludes NSF/game/render/MIDI groups (`02:52–57, 127–141`). | Freeze as a format scope only after the project format decision. Any new core export group requires a project-format version/migration review; it is not driver ABI approval. |
| **`EffectTiming` ownership boundary** | `effect.rs:49–64`; `docs/06-system-architecture.md:254–264`; owner OD-12. | The structural/display-versus-execution boundary can be stated independently. Do not freeze effect IDs, registry entries, execution, persistence/cancellation, or driver mapping. `PerTick`→`Sustained` is already a source-breaking rename. |
| **Historical migration evidence and package round-trip behavior** | `tests/migration_golden.rs:80–160`; `tests/store.rs:77–153, 186–253`; preset package-extension tests in `tests/preset.rs:335–519`. | Reconcile the stale QA D-1 finding with the later report's claimed recheck. Define package guarantees separately from direct Serde and from effect semantic acceptance. |

No candidate in this table is presently granted stable status. In particular,
the project schema and generic store traits still have blocking boundary
questions described below.

## 5. Contracts that should remain provisional

1. **`Project` Rust mutation surface and aggregate field policy.** Keep
   field-privacy, direct mutation, and construction provisional until the owner
   chooses whether to accept the public-field deferral or require encapsulation.
   The project's JSON payload can only be considered separately if its Serde
   rules and versioning are made precise.
2. **Diagnostic schema, values, and compiler-facing completeness.** Keep the
   full `Diagnostic`/`ValidationReport` surface provisional. If the owner
   ratifies a six-field Rust API core, separately state whether `message` text
   is stable, whether RuleId strings are stable, and whether version 1 is only
   an in-process API marker. Diagnostics are not project/preset package data
   (`validation.rs:147–174`; `docs/16-api-contracts.md:137–154`).
3. **Rule catalog values and suppression behavior.** `RuleId` is persisted in
   `WarningSuppression` (`project.rs:189–219`), but inventory §3.4 leaves rule
   values and suppression semantics provisional. Keep those provisional until
   unknown/removed rules and stale suppressions have defined behavior.
4. **`DriverProfile`, `DriverLimits`, providers, and target capability data.**
   Keep both content and shape provisional pending the Phase 0 target/profile
   baseline. The current profile is minimal; the architecture specification
   also describes memory/ROM, banking/layout, and ABI capability content not
   represented by the present struct (`driver.rs:66–150`;
   `docs/06-system-architecture.md:258–264`).
5. **Effect registry contents and semantics.** Keep EffectSpec values, known
   operand/channel constraints, unknown-effect behavior, and runtime execution
   provisional until the Phase 0 registry baseline and Phase 3 compiler
   alignment are complete. Preserve stored unknown effect IDs without
   normalization.
6. **Codec implementation details and direct codec methods.** OD-06 explicitly
   keeps public `ProjectCodec`/`PresetCodec` APIs provisional. Do not remove
   their public visibility as part of this review.
7. **Concrete store methods and asset/cache details.** The trait-level contract
   cannot be treated as a complete stable persistence boundary until asset
   transfer is specified. Keep concrete `insert_asset`, `asset`,
   `package_bytes`, and codec-cache behavior provisional.
8. **`PresetPackage` direct Serde behavior and import extension behavior.**
   Only the current package store/codec path preserves opaque extensions.
   Direct Serde is lossy (`preset.rs:24–49`) and import does not merge
   extensions into project instrument data (`preset.rs:409–431`). Keep those
   separate; do not describe them as general preset-object round-trip guarantees.
9. **`DomainSession` constructors, default effect registry, history policy,
   concrete convenience methods, and extension traits.** Keep these provisional
   under OD-05. The small `ProjectSession` trait is a candidate only after
   `Project`, `ChangeSet`, `DomainError`, diagnostics, and initial-state behavior
   are specified.
10. **Timer conversion and static hardware rule outcomes.** Hardware timer-width
    and pulse low-timer facts are documented, but the domain's MIDI-note-to-timer
    conversion policy remains provisional (`timing.rs:7–10`; inventory
    §3.8). Because `validate_static_hardware` consumes that conversion, its
    musical note boundary outcomes and Strict/Composer policy remain provisional.
11. **Compiler, driver ABI/provenance, audio engine, target parity, and
    scheduling.** These remain outside the M1 domain freeze and remain
    provisional under ADR-011/ADR-017 and the Phase 3 report.

## 6. Material mismatches and unresolved evidence

### F-01 — Project schema and Rust mutation policy are conflated

`Project` and all of its fields are public (`crates/nes-domain/src/project.rs:23–48`).
The added accessors are shared-reference readers (`project.rs:50–105`); they do
not prevent callers from constructing or mutating an owned `Project`. The
external-consumer test itself reads public fields (`tests/public_api.rs:89–105`).
`DomainCommand` is explicitly described as provisional (`command.rs:1–6`) and
does not cover all documented edits—for example general project metadata,
hardware, extensions, section/order reordering, and section duplication are not
currently command variants (`command.rs:22–224`; compare
`docs/03-functional-requirements.md:21–30` and `docs/07-domain-model.md:172`).

**Assessment:** The inventory must distinguish a frozen JSON payload from a
frozen Rust source API and from a complete validated-mutation contract.
Privatization would preserve derived Serde if attributes/field names remain
unchanged, but it would break external field access and struct-literal
construction. Conversely, accepting the deferral without narrowing scope would
leave the supposedly supported mutation contract unenforceable.

### F-02 — Unknown nested enum payload fields are not covered by the format guarantee

`docs/08-project-format.md:123–130` says unknown core fields produce a load
error. `Project` and many record structs use `#[serde(deny_unknown_fields)]`,
and `tests/walking_skeleton.rs:455–460` verifies a top-level unknown field is
rejected. However, public tagged enums such as `InstrumentParameters`,
`PulseVolumeMode`, `NoiseVolumeMode`, `NoteValue`, `VolumeOperation`,
`LoopScope`, `RefreshProfile`, and `EffectOperand` do not themselves declare
`deny_unknown_fields` (`instrument.rs:45–69, 123–139, 223–239`;
`pattern.rs:50–73, 85–99, 118–137`; `song.rs:67–78, 102–120`).

**Assessment:** The repository does not currently have a test establishing the
specified behavior for unknown fields inside these tagged variants. Under
Serde's default behavior, such payload fields may be ignored; that would be
silent data loss on load/resave and conflict with the format guarantee. Treat
this as a freeze blocker until the owner-approved contract and targeted tests
settle the behavior. No code change is made here.

### F-03 — A documented loop invariant is not enforced

`docs/07-domain-model.md:166–173` requires at most one loop per `LoopScope`.
`validate_integrity` validates each target but does not detect duplicate scopes
(`validation.rs:1160–1234`). `SetSongLoops` reaches that validation path
(`session.rs:793–821`); the engine's `select_loop` returns the first matching
loop in stored order (`crates/nes-engine/src/compiler.rs:1099–1141`).

**Assessment:** Duplicate same-scope loops can be accepted by the current
transaction path despite the written invariant, and the resulting compiler
behavior depends on vector order. This is an implementation/specification
mismatch, not merely missing evidence. Do not freeze the full documented loop
invariant until it is resolved and tested.

### F-04 — Generic store contracts cannot exchange project/preset assets

`ProjectStore::load` returns `LoadedProject { project, migration, warnings }`
without asset bytes; `save` accepts only `&Project`
(`persistence.rs:54–89`). The project asset methods
(`insert_asset`, `asset`) exist only on concrete `MemoryProjectStore` and
`FileProjectStore` (`store.rs:20–48, 81–109`). `PresetStore` similarly takes and
returns `PresetPackage` without an asset interface (`preset.rs:99–119`); concrete
preset asset methods live on `MemoryPresetStore`/`FilePresetStore`
(`preset_codec.rs:322–461`). `PresetImportResult` provides path mappings, not
asset bytes (`preset.rs:86–97`), and `import_preset_into` only mutates project
metadata/references (`preset.rs:338–439`).

**Assessment:** A generic implementation of the proposed stable store traits
cannot, using only the trait, supply or retrieve DMC source/converted bytes or
transfer embedded preset assets into project storage. The current concrete
stores can do more than the traits expose. Decide whether the stable boundary
includes a separate asset-store interface, asset-bearing operations, or a
deliberately narrower guarantee. Until then, do not mark the traits a complete
stable persistence boundary.

### F-05 — Migration success does not imply a `DomainSession` can open the project

`ProjectCodec::decode` migrates and runs `validate_integrity` but does not run
the effect registry (`codec.rs:187–195, 245–255`). The genuine historical v1
fixture is loaded and structurally validated by
`tests/migration_golden.rs:80–140`; that test separately documents an old effect
operand mismatch under the current provisional registry (`:142–159`).
`DomainSession::new` uses `EffectRegistry::with_provisional_builtins()`
(`session.rs:141–207`); `validate_in_mode` adds registry diagnostics before the
integrity validity check and rejects any error in both Composer and Strict
(`session.rs:393–438`). `EffectRegistry::validate` labels known
operand/channel mismatches as `Integrity` errors (`effect.rs:221–269`).

**Assessment:** A historical project can successfully migrate/load through
`ProjectStore` yet fail to initialize a `DomainSession` in Composer mode. This
does not invalidate the D-15 schema migration evidence, but it is a meaningful
semantic/editability limitation. The owner should explicitly accept it or
require a separately specified semantic compatibility path. Do not normalize
historical effects; D-15 forbids silent normalization.

### F-06 — Diagnostic versioning and persisted rule values are underspecified

`Diagnostic` has six public fields and derives Serde
(`validation.rs:147–199`); `DIAGNOSTIC_SCHEMA_VERSION` and
`Diagnostic::SCHEMA_VERSION` are constants, not fields in the serialized
object. `Diagnostic` also uses `#[serde(deny_unknown_fields)]`, so a consumer
deserializing an external diagnostic object will reject unknown future fields.
Diagnostics are not stored in project/preset packages (`validation.rs:147–160`),
but public Serde remains available. Meanwhile, `RuleId` is serialized as a
transparent string and is persisted in `WarningSuppression`
(`validation.rs:21–31`; `project.rs:189–219`). `validate_suppression` currently
only checks for a nonempty reason (`validation.rs:1236–1252`).

**Assessment:** “Version 1” must be defined as either an in-process Rust API
marker or a wire-format guarantee; the current object is not self-describing.
Also define whether `message` text is contractually stable and how unknown,
removed, or renamed persisted rule identifiers behave. Keep diagnostic
serialization, values, and suppression semantics provisional.

### F-07 — Sequence and other documented invariants exceed current validation

The domain model states that only applicable instrument sequences are accepted
and that hardware envelope/software volume interaction is driver-dependent
(`docs/07-domain-model.md:342–360`). The implementation validates sequence
speed and loop/release indices only (`validation.rs:849–893`); it does not
validate sequence applicability, basic volume/duty macro value ranges, or the
interaction matrix. The compiler masks duty/volume writes (`compiler.rs:638–655`),
so out-of-range stored values may be lowered instead of rejected. The broader
sequence-applicability matrix is explicitly deferred in
`docs/10-hardware-validation-specification.md:62–73`.

`TrimRange` declares inclusive/exclusive endpoints but has no corresponding
ordering check in `validate_sample` (`sample.rs:123–131`;
`validation.rs:903–1015`). These examples require an explicit boundary between
structural project validity and driver/runtime semantics before those invariants
are frozen.

### F-08 — Static hardware summary needs product-policy qualification

The static pass and its scope are correctly provisional in the inventory. The
repository sources support 11-bit pulse/triangle timer limits, pulse low-timer
silence, and DMC `$FFFF` wrap (`docs/01-hardware-research.md:62–78,
174–178, 245–252`). But:

- note boundaries depend on the provisional conversion policy
  (`timing.rs:7–10`);
- requiring an active-region **converted sample variant** is a project/asset
  policy motivated by NTSC/PAL DMC rate-table differences, not by itself a
  universal APU requirement (`hardware_validation.rs:93–125`;
  `docs/01-hardware-research.md:254–261`);
- the implementation checks wrap placements for all variants of referenced
  samples, including non-active-region variants (`hardware_validation.rs:93–145`);
- it warns about wrap and does not enforce driver memory-map behavior;
- deferred rules include ultrasonic triangle values, sweep warnings,
  counter-zero semantics, driver memory/cycle limits, and sequence applicability
  (`docs/10-hardware-validation-specification.md:62–73`;
  `04-final-remediation-report.md:73–79`).

**Assessment:** Keeping the pass provisional is correct. Its inventory description
should separate hardware fact, region-specific asset policy, conversion policy,
and driver layout. Do not generalize its current subset to the complete hardware
validation contract.

### F-09 — Phase 3 compiler is outside the inventory but not aligned to the future contract

The architecture assigns effect execution to `nes-engine` and driver content/
ABI to the export/driver boundary (`docs/06-system-architecture.md:254–264`).
Current `compile_song` accepts only project/request/assets and the implementation
hardcodes four effects; it has no injected `DriverProfile` or
`EffectExecutionRegistry` (`crates/nes-engine/src/compiler.rs:1–8, 203–208`;
`docs/implementation/phase-3-domain-engine-integration.md:11–18, 85–97`).
This divergence is explicitly provisional, so excluding the compiler from the
M1 domain inventory is appropriate.

There is a separate documentation/source mismatch: `docs/16-api-contracts.md:358–362`
says the current compilation identity hash includes a driver reference, but
`identity_hash` hashes revision, song, region, refresh, and timeline only
(`compiler.rs:310–324, 1049–1064`). The identity is correctly excluded from the
domain freeze, but that statement should not be cited as current implementation
evidence.

### F-10 — QA evidence reports differ on the migration golden correction

`03-independent-qa-review.md:70–75` records D-1 as an outstanding newline
mismatch and says the golden was 13,602 bytes. `04-final-remediation-report.md:218–225`
and `phase-1f-owner-decision-remediation.md:232–236` say it was fixed and QA
rechecked. The current test has an explicit canonical pretty-JSON byte-string
comparison (`tests/migration_golden.rs:94–100`).

**Assessment:** The implementation/test now contain the asserted check, and the
final report states that QA rechecked it. The original QA report remains
unchanged and still presents the earlier finding as open; no separate QA
addendum is linked from the remediation directory. This is an evidence/status
synchronization issue, not a reason to repeat QA here. The owner should rely on
the current test source and final-report statement only with this chronology
understood; the old report must not be misquoted as evidence of the recheck.

## 7. Source-breaking consequences of the proposed choices

These are compatibility consequences for downstream consumers; no such API
changes were made in this review.

| Proposed choice | Source/API consequence | Serialization consequence |
|---|---|---|
| **Accept `Project` field-privatization deferral** | No immediate source break, but downstream code can still construct/mutate `Project` directly; this must be explicitly outside the validated mutation guarantee. | No immediate JSON change. |
| **Privatize `Project` fields later** | Breaks downstream field reads/writes and every `Project { ... }` literal. Existing accessors are read-only; a complete constructor and mutation path is not yet provided. | Derived Serde can preserve names/types if deliberately retained; that must be tested separately. |
| **Freeze v2 project entity/enum shapes** | Adding fields to currently ordinary public structs, or variants to currently exhaustive enums, can break downstream literals and exhaustive matches. | `docs/08-project-format.md:127–149` requires a format version/migration for new core fields. Current nested enum unknown-field behavior is unresolved (F-02). |
| **Freeze v1→v2 migration guarantees** | `MigrationReport`/error matching becomes consumer-visible; changing migration report/error categories can be a source break. | Historical v1 schema migration is tested; effect semantic validity and session construction are not implied. |
| **Freeze `ProjectStore`/`PresetStore` traits** | Adding required trait methods breaks downstream implementors. `LoadSource`/`SaveTarget` are currently exhaustive enums; new variants can break exhaustive consumers. | Package and asset behavior can be stable only when the trait asset boundary and error/diagnostic contracts are explicit. |
| **Make codec visibility non-public or remove methods later** | Breaks direct users of public `ProjectCodec`, `PresetCodec`, `EncodedProject`, `EncodedPreset`, and helper methods. OD-06 explicitly authorizes no such visibility break now. | Could leave package bytes unchanged, but API compatibility would still break. |
| **Freeze diagnostic envelope/Serde** | `Diagnostic` is already `#[non_exhaustive]`, so external struct literals are unavailable; changing types, method signatures, or enum variants can still break. `Severity`, `RuleLayer`, and `AnalysisStage` are currently exhaustive. | No serialized version field exists; `deny_unknown_fields` makes added fields incompatible with old deserializers. Diagnostics are not native project/preset data. |
| **Freeze driver/profile shape** | `#[non_exhaustive]` already prevents external struct literals, but changing positional `new(...)` signatures is breaking; public fields remain readable/mutable. | Profiles are not currently project-serialized; `DriverRef` is. |
| **Freeze effect registry semantics** | `EffectTiming::PerTick`→`Sustained` already breaks source users. Changing public constructors, matching behavior, or effect-validation semantics can break consumers and make historical projects fail session construction. | `EffectEvent` ID/operand data is persisted; meaning and current driver support are not encoded as a project schema version. |
| **Freeze preset extension guarantees** | Adding `PresetPackage.extensions` was a pre-freeze source break; the type is not `#[non_exhaustive]`. | Package codecs preserve the separate `extensions.json` entry, but direct Serde round-tripping is lossy and import does not merge the extension map. |
| **Freeze `DomainSession` convenience API** | Constructor signatures, inherent methods (`undo_len`, `redo_len`, `import_preset`), history policy, and default registry become source/behavior commitments. `ProjectSession` implementors are separately broken by new required trait methods. | No project format effect unless persisted command semantics change. |

## 8. Risks of freezing too early

- The Rust API could be frozen while public fields still bypass transaction,
  revision, history, and validation rules.
- A JSON schema freeze could promise rejection of unknown fields that nested
  enum parsing does not currently establish.
- Persisted effect IDs/rule suppressions could be mistaken for stable semantic
  behavior even though registry/rule values and migrations remain provisional.
- A stable store trait could lock in an asset-incomplete abstraction and force a
  second, breaking DMC asset API.
- A stable `PresetPackage` could be mistaken as Serde-lossless although
  extensions survive only through package codecs.
- A migrated historical project could be advertised as editable even though
  Composer `DomainSession` currently rejects a known registry mismatch.
- A minimal current `DriverProfile` shape could be frozen before the architecture
  requires ABI, memory-map, provenance, resource, and effect-mapping content.
- A frozen diagnostic envelope could expose text and rule values as stable
  identifiers without resolving serialization/version semantics or suppression
  migration.
- Passing local tests could be treated as Phase 0 evidence despite unrun
  `cargo deny`, unexecuted CI, missing GUI/APU/driver spikes, and absent external
  conformance.
- Milestone 1 acceptance could be inferred from remediation completion despite
  unresolved owner deferrals, no freeze record, and the explicit NOT ACCEPTED
  status.

## 9. Missing prerequisites

### Needed before any scoped contract freeze

1. Owner decision on `Project` public-field deferral and a precise separation of
   JSON schema from Rust mutation/source API.
2. Exact inventory of every included public type, field, variant, method,
   constructor, Serde tag/name/default, validation rule, and compatibility
   guarantee. Include transitive `nes-hardware::Channel`/`Region` serialized
   names/order and obtain the hardware-contract owner's review.
3. Resolve the nested enum unknown-field behavior against
   `docs/08-project-format.md:123–130`, with targeted test evidence or an
   explicitly revised owner-approved guarantee.
4. Resolve the documented loop uniqueness invariant and decide which sequence,
   trim, and other data constraints belong to structural validity versus
   driver/runtime policy.
5. Decide the `ProjectStore`/`PresetStore` asset boundary, including transfer of
   embedded preset assets during DMC preset import.
6. Define diagnostic API versus serialized/wire scope, message stability,
   RuleId value stability, and persisted suppression behavior.
7. Establish the Phase 0 technical baseline for project/preset format, effect
   registry semantics, driver profile/ABI, and required mocks, then compare it
   against actual implementation/consumer tests.
8. Keep package error wrappers/dead mappings (`PackageFailureKind::Io`,
   `ProjectSaveError::Zip`, `PresetError::Zip`) explicitly excluded or resolve
   their stable contract (`02:96–100`).
9. Synchronize QA evidence chronology for D-1 before citing the earlier QA
   report as a post-fix recheck.
10. Obtain Rust Architect review of the final exact inventory, subject-owner
    review of domain/hardware meanings, independent QA verification of any
    future remediation, and a dated owner freeze record. None of those reviews
    substitutes for owner approval.

### Additional Phase 0 exit prerequisites

`docs/13-development-roadmap.md:57–74` still requires approved ADRs/public
contracts, GUI and APU spike reports, a pinned FamiStudio candidate profile and
minimal independent parity fixture, a project-owner licensing/notice decision,
and an independently reproducible verification-harness plan. Its Phase 0 tasks
also include:

- selected OS/reference systems, project licensing and exact driver notice
  compatibility (`docs/13:61–63`);
- GUI tracker/roll, keyboard/focus, docking and accessibility spike (`docs/13:64`);
- exact-pinned APU candidate/ROM/trace/RT evaluation (`docs/13:65`);
- CPAL callback/device recovery, MIDI timestamp, and bounded queue/snapshot
  evaluation (`docs/13:66–67`);
- minimal FamiStudio mapping, ABI/build/provenance/limits and semantic coverage
  (`docs/13:68`);
- accuracy profile, reference corpus, standard/stress fixtures, and performance
  baselines (`docs/13:69`).

These are not evidenced as complete by the current domain remediation. The
implementation status still identifies GUI, target-driver parity, MIDI, export,
real-device recovery/latency, dependency/licensing review, and external APU
conformance as absent or open (`docs/implementation/README.md:18–20, 133–153`;
`docs/15-risks-and-open-questions.md:142–160`). `cargo deny check` was not run
in the current QA environment (`03-independent-qa-review.md:27–29`).

The owner-approved sequence allows contract freeze and Phase 0 exit to be
separate decisions (`docs/13-development-roadmap.md:34–55`; owner record
`00-owner-decisions.md:37–48`). This review therefore recommends neither
conflating the two nor declaring either complete.

## 10. Dependency-aware next-step sequence

1. **Owner resolves the decision packet below.** In particular, decide whether
   any freeze covers only JSON/package shape or also the current Rust API and
   mutation surface.
2. **Resolve contract blockers before editing an inventory.** Settle unknown
   nested fields; loop/sequence invariant boundaries; diagnostic/warning
   guarantees; and asset transfer. Preserve the existing D-15 rule against
   silent historical effect normalization.
3. **Establish the Phase 0 technical baseline.** Specify the project/preset
   format, effect metadata versus engine execution, driver profile versus ABI/
   provenance, and required mocks; document accepted limitations and the
   remaining technical/human gates.
4. **Reconcile docs and implementation evidence.** Update the symbol-level
   inventory and compatibility matrix only after owner decisions. Do not change
   APIs or formats without authorization. Keep codec, compiler, driver, and
   engine implementation details provisional unless separately approved.
5. **Obtain specialist review of the exact final surface.** Rust Architect
   reviews architecture/API; domain/hardware owners review their semantics.
6. **Run authorized verification and independent QA.** QA must independently
   verify any subsequent remediation; this review's read-only specialist
   assessments are not QA certification.
7. **Present a dated scoped-freeze record to the owner.** Only an explicit owner
   approval can grant the freeze.
8. **Decide Phase 0 exit separately** against every roadmap prerequisite.
   Milestone 1 acceptance remains a further explicit decision and is not
   granted by this report.

## 11. Owner Decision Packet

For each row, the owner may **approve**, **reject**, or **defer** the
recommendation. “Approve” below means approve the stated boundary for future
work/review—not grant a freeze, exit Phase 0, or accept Milestone 1.

| ID | Owner decision requested | Recommendation | If rejected or deferred |
|---|---|---|---|
| **ODR-01 — `Project` fields** | Accept deferral of full `Project` field privatization? | **Defer the Rust mutation/API freeze.** If the owner accepts the deferral, explicitly exclude direct field mutation and incomplete command coverage from the stable guarantee. Consider JSON/package schema separately after F-02 is resolved. | Requiring encapsulation means a later source break for field users/literals and requires a complete construction, access, and validated-edit plan. |
| **ODR-02 — Diagnostic boundary** | What does “schema version 1” guarantee? | **Approve only a narrowly defined in-process six-field API core**, with `message` text not used as a programmatic key; keep diagnostics Serde/wire form, compiler additions, RuleId values, and suppression semantics provisional. | If serialized diagnostics are intended as a stable wire format, defer until an explicit versioned wrapper and unknown-field compatibility policy are defined. |
| **ODR-03 — DriverProfile/DriverLimits** | Freeze current type shape, or wait for driver technical baseline? | **Defer both shape and content** until Phase 0 establishes profile capabilities, limits, target identity, ABI, and constructor evolution. Retain `#[non_exhaustive]` prototype APIs without promising source compatibility. | Freezing shape now accepts a minimal profile that is smaller than the architecture's described driver contract. |
| **ODR-04 — EffectSpec/effect registry** | What is domain registry versus engine execution contract? | **Approve only the ownership boundary:** domain stores IDs/operand/channel/display metadata; engine owns scheduling/execution. Keep registry contents, known-effect semantics, unknown behavior, and historical semantic compatibility provisional. | Full registry freeze must wait for Phase 0 baseline and Phase 3 injection/parity alignment. |
| **ODR-05 — ProjectCodec/PresetCodec and stores** | Which persistence API is intended stable? | **Keep codecs public but provisional; do not change visibility.** Defer store-trait freeze until generic asset exchange and error/warning contracts are explicit. Treat concrete cache/convenience methods as provisional. | If traits are frozen now, owner must explicitly accept that they cannot generically supply/retrieve DMC assets and specify how preset assets enter project storage. |
| **ODR-06 — Preset extensions** | Is preservation promised for direct Serde, package round-trip, or import? | **Approve package-store round-trip only** (`extensions.json`); explicitly exclude direct Serde preservation and automatic import merge. Keep those exclusions visible in the freeze record. | Broader preservation requires a schema/API and import-namespace policy, plus source and migration review. |
| **ODR-07 — DomainSession** | Which session surface is stable? | **Defer constructors, defaults, history counts, concrete convenience methods, and extension traits.** Consider only the small `ProjectSession` trait after Project, diagnostics, store assets, errors, and initial Composer diagnostics are settled. | Freezing `DomainSession` now commits the provisional built-in registry/history strategy and constructor behavior. |
| **ODR-08 — Domain invariants/commands** | Freeze current validation and command set as complete? | **Do not freeze the full documented invariant set yet.** Resolve duplicate loop scopes, sequence applicability/ranges, and command coverage; specify which constraints are structural versus driver/runtime checks. | Owner may approve a narrower exact subset and keep unimplemented rules/commands explicitly provisional. |
| **ODR-09 — v2 schema behavior** | Is v2's omitted `preset_metadata` accepted on read, and how are nested unknown variant fields handled? | **Defer format freeze until both are explicit and tested.** Preserve canonical v2 writer output and the documented v1→v2 migration. | If permissive input is accepted, document it as a compatibility rule; if not, ensure deserialization rejects it. |
| **ODR-10 — Phase 0 exit** | Declare Phase 0 exited? | **Defer; do not exit Phase 0.** Complete roadmap gates and obtain owner approval. | No test count, remediation report, or scoped domain decision substitutes for the Phase 0 deliverables. |
| **ODR-11 — Milestone 1 / freeze** | Grant a scoped freeze or accept Milestone 1? | **Defer both.** Resolve blockers, obtain reviews, and issue a separate dated owner decision. Maintain **NOT ACCEPTED / NOT EXITED / NOT GRANTED**. | Any approval must identify exact symbols, schema, guarantees, exclusions, accepted limitations, migration/source-break plan, and evidence. |

### Review disposition

The remediation is ready for **owner decision discussion**, not for a freeze
grant. The inventory provides a strong starting point but requires boundary
clarification and resolution of F-02 through F-05 before its proposed-stable
scope is freeze-ready. All provisional statuses remain provisional;
Milestone 1 remains **NOT ACCEPTED**, Phase 0 remains **NOT EXITED**, and
**no contract freeze is granted**.
