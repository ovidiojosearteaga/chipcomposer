# Development Roadmap — Audio Core First

**Status:** proposed sequencing and acceptance gates  
**Rule:** shared contracts are approved before parallel implementation. GUI prototyping may use mocks, but no graphical milestone substitutes for audio/domain correctness.

## 1. Dependency overview

```mermaid
flowchart TD
    P0[Phase 0: Research, contracts, spikes] --> P1[Phase 1: Music Domain]
    P0 --> P2[Phase 2: APU and Audio Core]
    P0 --> P4A[GUI prototype against mocks]
    P1 --> P3[Phase 3: Domain + Engine integration]
    P2 --> P3
    P1 --> P4[Phase 4: GUI foundation + tracker]
    P3 --> P4
    P4A --> P4
    P3 --> P5[Phase 5: Instruments + piano roll + MIDI]
    P4 --> P5
    P1 --> P6[Phase 6: Hardware validation]
    P3 --> P6
    P5 --> P6
    P1 --> P7[Phase 7: DMC workflow]
    P2 --> P7
    P5 --> P7
    P3 --> P8[Phase 8: Export + game integration]
    P6 --> P8
    P7 --> P8
    P8 --> P9[Phase 9: Production readiness]
```

Phase numbers denote integration order, not a prohibition on parallel research/prototypes. Export contract and driver mapping begin in Phase 0; full exporter implementation waits for stable domain/compiler semantics.

### Contract ratification sequence (owner decision 2026-12-04)

The Phase 0 technical-baseline tasks and the later scoped schema freeze are
staged requirements, not alternative readings:

1. **Phase 0 technical baseline.** Establish the technical baseline for the
   project format, effect registry, driver ABI, and required mock interfaces.
   A baseline is not a formal freeze, Phase 0 exit, or accepted project
   baseline.
2. **Consistency review.** Check that baseline against the implementation,
   fixtures, consumer needs, and the separate provisional-contract list.
3. **Phase 1 ratification.** Ratify the exact approved contract scope and
   compatibility rules. For this Milestone 1 closure, the owner-authorized scope
   is Project JSON Schema v2 only; the complete Rust public API is excluded.
4. **Freeze record.** Only after owner approval, Rust Architect review, and
   independent QA evidence may the approved contracts be marked frozen.
5. **Phase 0 exit.** Phase 0 exit and formal baseline acceptance remain separate
   owner decisions. No implementation report or passing test grants them.

The current workspace is a pre-gate prototype at project format v2. The owner
approved Record A on 2026-12-06, freezing only the Project JSON Schema v2 contract
and guarantees in its exact inventory. Record B separately accepts Milestone 1.
Phase 0 remains **NOT EXITED**; its exit criteria and pending owner decisions
remain separate. See
`docs/implementation/milestone-1-remediation/00-owner-decisions.md`.

## 2. Phase 0 — Research and architecture

### Tasks

- Approve this hardware/product/architecture blueprint and requirement IDs.
- Resolve initial OS/hardware reference systems, project license and exact FamiStudio engine source/binary notice compatibility. Human approval of distribution terms remains required.
- Pin compatible Rust dependency tier and workspace/API conventions.
- Prototype egui virtualized tracker/roll, physical keyboard/focus, docking persistence and AccessKit semantics.
- Prototype exact-pinned TetaNES APU behind `nes-apu` API; run initial ROM/trace/RT allocation/buffering evaluation.
- Prove CPAL variable callbacks/formats/device recovery and MIDI timestamp policy.
- Prove bounded `rtrb` commands and allocation-free snapshot replacement/reclamation.
- Map a minimal domain fixture to FamiStudio Sound Engine 4.5.4, commit `07b8c22c6c84e568ee405301737056fd53998ca5`; audit source/binary notices, ABI, assembler/build provenance, feature flags, the 17-song/64-instrument default limits, C0–B7 range, and unsupported hardware-sweep semantics.
- Define accuracy profile, reference ROM/emulator versions, standard/stress fixtures and performance baselines.
- Establish the Phase 0 technical baseline for the project format (currently v2 in the prototype), effect registry contract, driver profile/ABI contract, and mock interfaces. Formal freeze follows the staged ratification sequence above, not this baseline task alone.

### Deliverable / exit gate

Approved ADRs and public contracts; GUI and APU spike reports; a pinned FamiStudio candidate profile and minimal independent parity fixture; project-owner licensing/notice decision; independently reproducible verification harness plan. The driver remains provisional and strict export blocked until both technical and human gates pass. If TetaNES or FamiStudio fails a gate, record an alternative ADR before dependent implementation scales.

## 3. Phase 1 — NES Music Domain

### Tasks

- Implement typed IDs/entities, songs/sections/orders, channel patterns/events/effects, instruments/samples and profiles.
- Implement transactional domain commands, undo/redo, references and structural invariants.
- Implement effect/driver capability registry schema and static validation rule engine.
- Implement versioned JSON+ZIP native project/preset packages, assets/hashes, migrations and atomic persistence.
- Build in-memory project store, canonical fixtures, mock project session and public consumer tests.
- Implement timer/note conversion using `nes-hardware`, with NTSC/PAL tests.

### Deliverable

`nes-domain` and `nes-hardware` fully testable without GUI/audio/MIDI. Complete multi-song composition round-trips with instruments/effects/source/converted sample references and no hardware-specific loss.

### Acceptance / Mandatory Milestone 1

- Golden all-entity project round-trip and migrations pass.
- Strict/Composer transaction behavior and undo/redo/property tests pass.
- No dependency on `nes-apu`, engine, CPAL, midir or GUI.
- Project JSON Schema v2 and its documented compatibility behavior are frozen
  for Phase 3 consumers within the exact owner-approved inventory.
  Complete Rust public API/source compatibility and complete mutation-command
  coverage are explicitly excluded and remain provisional; serialized schema
  changes still require format-version/migration review.

> **Current status (2026-12-06):** Record A is **APPROVED** for the exact
> Project JSON v2 inventory; the complete Rust API/source compatibility and
> complete mutation-command coverage remain provisional. Record B is **ACCEPTED**;
> Milestone 1 is accepted within its stated scope and limitations. Phase 0 is
> **NOT EXITED** and remains a separate owner decision.

## 4. Phase 2 — NES Audio Core

Work APU primitives and musical sequencing as separable increments.

### 2A — APU primitive

- Register map/status/frame counter and deterministic reset model.
- Pulse units/duty/timers/envelope/length/sweep.
- Triangle counters/timer/held DAC.
- Noise LFSR/tables/modes.
- DMC output/reader/loop/IRQ/rates, modeled reader-fetch observer, and memory trait.
- Nonlinear mixer, band-limit/resample/output integer conversion.
- ROM/trace conformance harness and reference differential tests.

### 2B — Headless sequencer/renderer

- Independent tick/register-log scheduler and fixture format.
- Transport/scopes/loops/seek policies.
- Instrument/effect runtime against manually constructed timelines (domain integration finalized in Phase 3).
- Immutable preallocated RT context, command/event queues and offline sink.
- CPAL adapter/device negotiation and manual-step equivalence tests.
- Representative composition corpus rendered without a GUI and compared to reference.

### Deliverable

Native Rust Audio Core independently executes register sequences and representative musical sequences, renders offline and through CPAL, and exposes transport/profile/instrument APIs. No GUI dependency.

### Acceptance / Mandatory Milestone 2

- All base channel/frame/mixer unit tests pass NTSC/PAL.
- Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with unresolved tracker-critical discrepancy.
- Offline and manually stepped RT output identical across block partitions.
- Steady-state callback allocation guard reports zero; initial latency/CPU/xrun baseline approved.
- Representative composition render matches established reference under documented digital/filter comparison.

> **Milestone 2 remediation status (2026-12-22): BLOCKED.** The local APU
> corrections and NTSC/PAL regression coverage are recorded in the remediation
> report. The pinned MesenCE pulse-only differential matches local pulse DAC
> outputs at five exact checkpoints in both regions; it does not establish full
> APU/composition parity. The isolated test-only rsemu DMC oracle remains
> reproducible, while the exact comparator still fails with 115 output/status/
> fetch records. The owner has accepted the 18 service-policy, 90 reset/output-
> unit phase, and 7 fixture-horizon records as non-tracker-critical limitations/
> insufficient evidence within the approved APU-side scope. All records remain
> visible; this is not a comparator pass or hardware-conformance claim.
>
> The owner approved direct APU-level replay of the unchanged v1 composition
> schedule; CPU-emittability is not required for this comparison. The owner
> also authorized a bounded independent-reference feasibility study, but not
> integration. v1 and v2 local own-goldens remain regression evidence only.
> v2 remains local-only; its schedule includes distinct-address writes
> `$4017=0x40` at cycle 13 and `$4011=0x40` at cycle 14, which cannot be emitted
> on adjacent cycles by a 6502 instruction stream
> (`crates/nes-engine/tests/fixtures/m2_representative_composition_v2/composition.json:84–94`).
> Criterion 5 requires an
> independent comparison of all five channels and the combined nonlinear
> mixer, plus reproducible PCM/filter comparison with justified fixture-specific
> tolerances. A bounded source-only study identified TetaNES and RustyNES as
> unvalidated harness options; neither is selected or demonstrated to meet
> COMP-3. Reviewers reported conflicting Git commit identifiers for both, which
> must be reconciled before further evaluation. No PCM tolerance is established.
> `BandLimitedBox4` remains provisional. See
> `implementation/milestone-2-independent-reference-feasibility.md`; its
> bounded QA and Hardware Research reviews are complete; no existing reference
> path satisfies Criterion 5.
>
> The final no-fail-fast workspace run reported 286 passed, 1 failed, and
> 1 ignored; the only failure was the exact rsemu comparator. The limited
> two-run optimized 48 kHz actual-CPAL baseline remains approved only for its
> documented workload/environment. See `review/milestone-2-remediation-report.md`
> and `implementation/milestone-2-owner-decisions.md`. Milestone 1 remains
> accepted and closed; ADR-006 remains provisional. M2 is not accepted. Do not
> start or extend Mandatory Milestone 3 until M2 owner acceptance is recorded.
>
> **Criterion 2 update (2026-12-26):** the isolated rsemu DMC reference adapter
> was corrected to declare a common deterministic reset model and the APU-only
> synchronous reader-service abstraction; the exact comparator now passes with
> 0 mismatches and the fixture is unchanged. Independent QA returned PASS for
> that DMC sub-scope but **NOT MET** for overall Criterion 2 because the required
> versioned base-APU ROM/trace coverage, reproducible external capture, and
> owner acceptance of the shared-policy scope remain outstanding. Follow-up
> reference-coverage investigation confirmed rsemu capability and identifiable
> ChipComposer hardware-accuracy discrepancies, but requires explicit owner
> decisions before production/test/golden corrections or mixer/PCM tolerance
> policies can be applied. See
> `implementation/milestone-2-criterion-2-independent-reference.md` and
> `implementation/milestone-2-criterion-2-owner-decision-request.md`.
>
> **Final Criterion 2 closure (2026-12-26): PASS on owner-approved C2-D1–D8
> scope.** The owner approved C2-D1–D8 in
> `implementation/milestone-2-owner-decisions.md` §5. Approved production
> corrections (frame IRQ inhibit/read-clear, triangle reset/timer, noise `$400E`,
> pulse sweep low-timer muting), causal Criteria 1/3/5 golden refreshes, a new
> reproducible rsemu base-APU/deeper-DMC corpus, preserved DMC corpus, a
> reproducible external MesenCE CPU-emitted probe, quantitative mixer bounds,
> and shared-algorithm PCM were implemented and verified. Independent QA
> returned PASS after reproducing all commands, hashes, and fixed corpus
> fixtures (370 workspace tests passed, 0 failed, 3 ignored; fmt/check/clippy
> clean on system toolchain 1.101.0; pinned 1.100.1 unavailable). Documented
> scope exclusions and shared comparison-policy limitations remain. See
> `implementation/milestone-2-criterion-2-implementation-and-evidence.md` and
> `implementation/milestone-2-criterion-2-independent-reference.md` §10.
> M2 overall remains not accepted; this closure does not change or accept
> Criteria 1, 3, 4, or 5.
>
> **Criterion 4 closure (2026-12-26): PASS on the owner-approved measured
> baseline and scope.** The owner approved the baseline recorded in
> `implementation/milestone-2-owner-decisions.md` §6 after independent QA
> returned PASS. Evidence includes: zero steady-state callback allocations and
> deallocations (including pure-deallocation detection) across automated
> controller/engine/format paths and the real callback path; bounded RT seek,
> deferred retirement, cancellation watermark, event-drop diagnostics, and
> serialized recovery/fail-closed lifecycle tests; representative five-channel
> strict and derived stress workloads compiled through the production compiler
> with pinned fixture/timeline/compilation hashes; primary JACK 48 kHz/512
> protocol 40/40 repetitions on the Scarlett path with 0 allocations/
> deallocations, 0 CPAL errors/XRUNs, 0 queue overflow, callback-thread CPU
> 2.65–3.35% of one core, p99 ≤3.46% and max ≤8.41% of the 10.667 ms callback
> period, and CPAL callback→playback 10.667 ms; uninstrumented 12/12
> confirmation; JACK/PulseAudio lifecycle/recovery/invalid-config checks; and
> workspace tests 401 passed / 0 failed / 5 ignored plus release audio/engine
> 102 passed / 0 failed / 4 ignored on system toolchain 1.101.0 (pinned 1.100.1
> unavailable). PulseAudio secondary evidence retains 2/40 warm-up CPAL
> `BackendError` failures and is not approved as a clean baseline. Host/
> workload/build/backend scope, CPAL ALSA-plugin-only xrun observability, no
> physical unplug/analog/DAC claim, and the non-NFR-full fixture/10 s scope
> remain explicit. See
> `implementation/milestone-2-criterion-4-implementation-and-evidence.md`,
> `implementation/milestone-2-criterion-4-independent-qa.md`,
> `implementation/milestone-2-owner-decisions.md` §6, and `verification/m2-c4/`.
> M2 overall remains not accepted; this closure does not change or accept
> Criterion 5 (or alter Criteria 1/2/3), ADR-006, or M3.

>
> **Criterion 5 closure (2026-12-26): PASS on the documented independent
> reference and composition-render scope.** Evidence was added under
> `verification/m2-c5/` using the pinned C2-D1 independent oracle
> (`rsemu-dev-nes 0.2.2` / `rsemu-core 0.2.3`, MIT) in a standalone test-only
> workspace with no production/root dependency, covering: (a) the derived
> M3-strict representative domain composition compiled through the production
> compiler (all five channels, notes/rests/cuts/releases, instruments/macros,
> pattern reuse, order transitions, loops, all four strict effects, DMC data and
> playback) and rendered via production APIs; and (b) owner COMP-1's unchanged
> `m2_representative_composition_v1` fixture replayed exactly (all 110
> operations per region in original order, including the cycle-2,500,000
> `$4015` read with `open_bus=0x20` returning `0x20`, exact DMC image and
> render windows; its local own goldens are not used as expected). Exact digital
> comparisons cover reset/final/primary/dense ≤512-cycle channel outputs and
> status/DMC fetch/status-read/loop checkpoints with fail-closed `$4017`
> pending-window and `$4011`/DMC-clock guards; combined nonlinear-mixer
> comparisons include the exhaustive C2-D4 quantitative bounds (max absolute
> delta 456; root recomputation over 8,388,608 combinations matches exactly) and
> 718,816 shared-schedule per-frame checks with global max delta 455 ≤ 456; and
> the reproducible PCM/filter comparison uses rsemu's own host-audio
> `NesAudio`/`AudioStream` path with documented rates, phase, format, scaling,
> analog poles, box decimator, preprocessing, fixture-specific thresholds, and
> failing controlled negative controls, while keeping `BandLimitedBox4`
> provisional and making no hardware/analog-truth or bit-identical-PCM claim.
> Independent QA first returned NOT MET for missing COMP-1 input, then
> independently reproduced the remediated combined corpus and returned **PASS**
> on the documented scope (tool 16/16, C5 coverage 7/7, C5 reference 8/8 + 1
> ignored helper, workspace 416 passed / 0 failed / 6 ignored; fmt/check/clippy
> clean on system 1.101.0; pinned 1.100.1 unavailable/unverified). Documented
> limitations include shared C2 reset/service/order/loop boundaries, v1
> metadata-only cycle-0 checkpoint and four exact-checkpointed non-divergent
> NTSC frame/timer coincidences, sparse looped full states/unlooped host PCM,
> finite band-passed host metric window, compiled-operation vs compiler-semantics
> boundary, float/platform reproducibility scope, and preserved base/combined
> corpus duplication. M2 overall remains **not accepted** pending a separate
> owner decision; this closure does not alter Criteria 1/2/3/4, ADR-006,
> Phase 0, M1, or M3/M4. See
> `implementation/milestone-2-criterion-5-implementation-and-evidence.md`,
> `implementation/milestone-2-criterion-5-independent-qa.md`, and
> `verification/m2-c5/`.
>
> **Milestone 2 final acceptance (2026-12-27): ACCEPTED on the documented
> scopes.** The owner explicitly directed formal administrative closure based
> on verified technical criteria **C1–C5 = PASS** and recorded the decision in
> `implementation/milestone-2-owner-decisions.md` §7 and
> `implementation/milestone-2-acceptance.md`. C1/C3 retain their documented
> test-evidence scopes (remediation report §3 + causal C2 golden/test updates),
> C2 its owner-approved C2-D1–D8 scope, C4 its owner-approved measured
> baseline/scope, and C5 its documented independent-reference/composition
> scope after final QA PASS. All limitations, exclusions, provisional/
> unresolved items (including `BandLimitedBox4`, ADR-006, Phase 0, production
> driver/export gates and unresolved hardware behavior) remain visible and
> unchanged; no new audit was run. This acceptance does **not** imply physical
> NES/analog validation, production APU/driver approval, export target-driver
> parity, Phase 0 exit, or authorization/completion of unrelated milestones;
> subsequent milestone authorization remains a separate decision (M3's recorded
> exception/status and M4 authorization unchanged).

## 5. Phase 3 — Audio Core and Domain integration

### Tasks

- Compile project songs into immutable tick/effect/instrument/sample timelines.
- Connect note/instrument/volume/effect semantics, grooves, loops and seek checkpoints.
- Implement snapshot identity/content hashes and generation-safe replacement.
- Implement playback commands/events and real/mock `PlaybackController` parity.
- Establish strict direct-engine vs target-driver fixture format and initial comparison.
- Add headless public-API example that builds, validates, plays/renders, saves and reloads a song.

### Deliverable / Mandatory Milestone 3

Working composition engine accessible only through documented Rust APIs; GUI can use real or mock controller interchangeably. Domain revision→compiled snapshot→register trace is deterministic.

### Acceptance

- Public external-consumer test uses no private types.
- Reused patterns/instruments/DMC and all initial strict effects compile correctly.
- Snapshot replacement/retirement passes allocation/queue-saturation tests.
- Direct/exported semantic gaps have explicit fixtures and owners; no hidden parity claim.

> **Mandatory Milestone 3 final acceptance (2026-12-27): ACCEPTED on the
> documented scope.** The owner explicitly directed formal administrative
> closure based on verified technical criteria **A1–A4 = 4/4 PASS** and recorded
> the decision in `implementation/milestone-3-owner-decisions.md` §1 and
> `implementation/milestone-3-acceptance.md`. Evidence: the 2026-12-26
> implementation report (`implementation/milestone-3-completion.md`), the
> 2026-12-27 focused independent QA verification
> (`implementation/milestone-3-independent-qa.md` — overall PASS; scoped debug
> and release `nes-engine`/`nes-audio-output` tests 117 passed / 0 failed /
> 5 ignored each; `play_song` example exit 0; fmt/check/clippy clean; full
> workspace 416 passed / 0 failed / 6 ignored at `HEAD = 7dab764`), and the
> original Phase 3 tasks/deliverable verified in the acceptance record. The
> existing historical pre-implementation audit (`implementation/milestone-3-recovery-audit.md`)
> is preserved unchanged. All documented limitations, exclusions, provisional
> items, and unresolved owner/API-contract items remain visible and unchanged
> (provisional four-effect driver/effect semantics; no approved production
> target driver or export encoding; FamiStudio technical/licensing/provenance
> gates; target-driver parity and direct-vs-exported comparison scope with
> `MissingTarget` and no fabricated trace; real physical-device
> playback/device-loss/XRUN/latency and `recover_device` host behavior;
> loop-scope/pattern-local limits; `BandLimitedBox4` and ADR-006/Phase 0
> provisional/unresolved; `docs/16-api-contracts.md` proposed-contract
> reconciliation). This acceptance does **not** imply physical NES/analog
> validation, production APU/driver approval, export/target-driver parity,
> ADR-006 resolution, Phase 0 exit, M1/M2 reopening, or Milestone 4 acceptance;
> already authorized M4 work is unaffected.

## 6. Phase 4 — GUI foundation and tracker

May start as a Phase 0 prototype using mocks; real integration occurs after Phase 3.

### Tasks

- eframe workspace/mode navigation, docking/layout persistence, menus/settings/status/job center.
- Domain session selection/undo wiring and project new/open/save/recovery.
- Section/order arrangement and independent channel pattern management.
- Virtualized five-channel tracker, keyboard entry/navigation/selection/clipboard/effect editing.
- Transport controls/scopes/position/channel headers/monitor meters and validation panel foundation.
- Accessible semantic cell/current-selection model and keyboard shortcut router.

### Deliverable / Mandatory Milestone 4

Functional Rust desktop tracker controlling both mock and real engines through the same APIs.

### Acceptance

- Complete keyboard-only tracker workflow and native focus/stuck-note tests.
- Standard/stress fixture UI responsiveness and virtualization targets pass.
- Project/device failures and mock-export failure injection preserve the session; real exporter failure recovery is verified in Phase 8. No GUI hardware-rule duplication.

> **M4-only owner-authorized prototype acceptance disposition (2026-12-29):**
> The Phase 4 tasks, deliverable, and acceptance criteria above remain verbatim
> and unchanged. Under explicit owner authorization (Option A), Mandatory
> Milestone 4 has been formally accepted as a **bounded prototype milestone**
> even though A1, A2, and T6 remain **PARTIAL**, subject to the seven conditions
> in
> [`milestone-4-prototype-acceptance-governance.md`](implementation/milestone-4-prototype-acceptance-governance.md)
> and recorded in
> [`milestone-4-formal-acceptance.md`](implementation/milestone-4-formal-acceptance.md).
> This exception applies **only to M4** and does not establish a general rule
> for other milestones or retroactively reinterpret M1–M3. No technical verdict
> is upgraded; no outstanding requirement is waived; prototype acceptance is
> not full technical/platform/release qualification. See the formal acceptance
> record for preserved verdicts, accepted limitations, and deferred gates.

## 7. Phase 5 — Instrument Editor, piano roll, and MIDI

### Tasks

- Channel-specific instrument editors/presets, sequence graphs and audition.
- Pulse duty/envelope/sweep/length visualization; triangle counter/no-volume UI; noise tables; basic DMC instrument controls.
- Piano-roll projection, derived durations/cuts, range overlays, selection/move/resize/quantize/transpose.
- Explicit mono overlap resolution and chord-assignment preview.
- `midir` discovery/connection/monitoring, bounded event mapping, live preview, recording/quantization and recovery.

### Deliverable

Complete primary composition workflow across tracker and piano roll with MIDI input.

### Acceptance

- Equivalent tracker/roll edits produce identical canonical events/traces.
- No hidden polyphony/triangle volume/arbitrary noise pitch claims.
- MIDI callback performs bounded timestamp/enqueue only; disconnect/focus paths produce no stuck notes.

## 8. Phase 6 — Hardware validation

Pure static rules begin alongside Phase 1; compiled/export rules integrate here.

### Tasks

- Complete the stable rule catalog/citations and hardware/driver/policy layers beyond the initial static rules and transaction mechanism delivered in Phase 1.
- Extend the existing Strict transaction mechanism to the complete compiled/driver rule set, and complete Composer diagnostics/suppressions.
- Incremental invalidation, navigation/remediation and analysis panel.
- Compiled same-tick/seek/timing diagnostics and NTSC/PAL profiles.
- DMC mixer/DMA informational analysis with measured-vs-estimated labels.

### Deliverable / Mandatory Milestone 5

Hardware-aware composition environment rejects unrepresentable strict edits and explains hardware-valid warnings without false claims.

### Acceptance

- Every rule has boundary/mode/citation tests.
- Region/driver changes and reused-pattern edits invalidate correct caches.
- Strict errors cannot be suppressed; policy elevation is clearly optional.

## 9. Phase 7 — DMC sample management

Domain asset support and APU DMC are prerequisites; UI workflow can prototype earlier.

### Tasks

- WAV/raw import, source preservation and deterministic conversion settings/versioning.
- Resampling/downmix/trim/padding/initial delta and before/after preview.
- DMC instrument mapping/rate/loop and sample library.
- Fixed/banked memory map, address/length/wrap/vector/driver layout validation.
- Raw DMC+metadata export and independent decode verification.

### Deliverable

Complete DMC composition and memory-management workflow.

### Acceptance

- Fixed inputs/settings/encoder version produce identical bytes.
- Hardware 1/17/4081/alignment/wrap cases and driver layout limits pass.
- Sample bank lifetime is represented correctly; preview does not claim game cycle safety.

## 10. Phase 8 — Export and game integration

Driver mapping/ABI begins Phase 0; full implementation requires stable Phases 3/6/7.

### Tasks

- Common staged asynchronous export pipeline, lossless-persistence/Strict/acknowledged-non-strict policies, loss plans, manifests/hashes/receipts/cancellation.
- WAV master/stems and MIDI loss-report export.
- FamiStudio 4.5.4 driver-data compiler, feature flags and exact pinned binary/source provenance, after Phase 0 target gates pass.
- NSF1 wrapper/header/banking/metadata/region and independent NSFPlay+second-player verification.
- Game data/source/linker/symbol/ABI/INTEGRATION manifest and clean example build.
- No arbitrary ROM patcher. A demo ROM is post-v1 and requires a separate ADR/`DemoRom` export contract rather than being silently included in game integration.
- Direct engine vs target driver conformance gate and exported artifact regression matrix.

### Deliverable / Mandatory Milestone 6

Independently verified export pipeline with explicit NSF/game distinctions.

### Acceptance

- Every NSF song/region/bank plays in independent tools; strict driver parity passes.
- Game example clean-assembles/links/runs with emitted flags/layout and DMC lifetime.
- MIDI loss report, DMC metadata, WAV hashes and manifests are complete.
- Strict errors never publish a success artifact.

## 11. Phase 9 — Production readiness

### Tasks

- Optimize against benchmarks without changing golden traces.
- Complete native OS/device/accessibility/IME/localization-layout tests.
- 10-minute stress xrun and 60-minute memory/device soak gates.
- Full ROM/reference/hardware/audio comparisons and documented accuracy exceptions.
- Cross-platform installers/signing/update decisions and third-party notices.
- User manual, hardware/driver appendix, shortcut reference, integration SDK docs and troubleshooting.
- Recovery/fuzz/security/export verification and release-candidate regression.

### Deliverable

Production-ready application meeting all mandatory gates in [Testing Strategy](12-testing-strategy.md).

## 12. Parallel workstreams

| Workstream | Can start after | Can overlap | Shared contract that must not be independently changed |
|---|---|---|---|
| Hardware facts/tests | Immediately | All phases | Hardware profile/types, trace fixture schema |
| Domain/model/codec | Phase 0 schema approval | APU, GUI mock, validation | Domain entities/commands/project format |
| APU primitive | Phase 0 candidate selection | Domain/GUI | APU register/cycle/DMC API |
| Sequencer/compiler | Domain+APU API stubs approved | GUI/mock/export research | CompiledSong/effect/timing contracts |
| GUI foundation | Mock APIs approved | Phases 1–3 | ProjectSession/PlaybackController |
| Piano roll/instruments | Domain/mock editors approved | Phases 2–4 | Domain command/instrument/effect registry |
| MIDI adapter | MIDI event contract approved | Phases 1–5 | TimestampedMidi/routing policy |
| Static validation | Domain/hardware rule IDs approved | Phases 1–5 | Diagnostic/rule registry |
| DMC converter | Asset/conversion schema approved | Phases 2–6 | DmcSample/conversion/hash contract |
| Export research/driver mapping | Phase 0 | Phases 1–7 | DriverRef/ABI/effect mapping |
| Exporter implementation | Phase 3+target validation stable | Phases 6–7 | ExportRequest/manifest/driver profile |
| QA/reference harness | Immediately | All phases | Versioned fixtures/comparison policy |

## 13. Integration cadence and change control

1. Architect publishes versioned contract/fixture change and affected owners review it.
2. Mocks and golden fixtures update in the same integration commit as the contract.
3. Owners implement behind their crate boundary with no edits to another owner's public API.
4. Headless integration tests run before GUI integration.
5. Contract-breaking changes require an ADR, migration plan and explicit revalidation of dependent phases.
6. Audio/export correctness fixes take priority over GUI feature work when a discrepancy is found.

## 14. First development milestone

After Phase 0 approval, the first implementation milestone is **Domain Walking Skeleton + APU Trace Skeleton in parallel**:

- Domain creates/saves/reloads one song with five channel patterns and one instrument/channel.
- APU renders a hand-written cycle-stamped pulse+triangle register trace headlessly and compares it to a reference.
- Mock `PlaybackController` lets the GUI spike display/play the same fixture without real audio coupling.

The first **integrated mandatory milestone** remains Milestone 1 (complete domain round-trip), followed by Milestone 2 (validated headless Audio Core), not a GUI demo.
