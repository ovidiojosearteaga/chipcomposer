# Milestone 2 Owner Decision Package — DMC and Composition Evidence

**Status:** reviewed pre-decision evidence package; its pending decision prompts
were superseded by the owner record in
[`docs/implementation/milestone-2-owner-decisions.md`](../implementation/milestone-2-owner-decisions.md).
The evidence, review findings, and recommendations below remain the technical
basis for that record. QA verified mismatch accounting, hashes, and cited
MesenCE source claims and completed a read-only package review. M2 remains
blocked; this document does not modify the five criteria or authorize M3.

## 1. Decision boundary

The approved M2 target is deterministic digital behavior for the documented
NTSC/PAL base APU profiles, without analog or physical-console identity claims.
The owner explicitly limited the DMC observer to modeled APU-side sample-reader
fetches; CPU bus arbitration, OAM-DMA interaction, and game-cycle scheduling
remain deferred. M1 remains accepted/closed, ADR-006 remains provisional, the
callback baseline remains approved only for its documented workload, and M3
must not start or extend before M2 owner acceptance.

This package separates:

1. evidence about the exact 115-record comparator failure;
2. hardware facts from reference-model policy and fixture limitations; and
3. independent composition evidence from local deterministic own-goldens.

No cycle shift, tolerance, exclusion, input schedule change, or golden
replacement is proposed as a way to make a comparator pass.

| Roadmap criterion | Package section | Status when this package was prepared |
|---|---|---|
| 2. Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with an unresolved tracker-critical discrepancy. | §2, DMC reference records. | The exact comparator fails; Hardware Research has classified all three groups and made recommendations. Their owner significance/disposition was unresolved when this package was prepared; see the subsequent owner decision record. |
| 5. Representative composition render matches an established reference under a documented digital/filter comparison. | §3, composition reference feasibility. | No exact-input independent five-channel/mixer/PCM reference route is verified; owner scope decision and, if authorized, further independent-reference capability are required. |

## 2. Pinned DMC comparator evidence

### 2.1 Provenance and reproducibility

| Artifact | Provenance / SHA-256 |
|---|---|
| Reference implementation | `rsemu-dev-nes 0.2.2`, commit `f93443a9a9f0514a8023c0f27938120e2af23349`, crates.io SHA-256 `14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf` |
| Required core | `rsemu-core =0.2.3`, commit metadata `99e1469cc66d76f4ad72d25d65e1284f890a2248`, crates.io SHA-256 `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c` |
| Fixture | `verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json`; SHA-256 `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9` |
| Checked-in rsemu expected output | `verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json`; SHA-256 `8c240737aeda2973302f64240a22d8fd56a1fc96701ca653a28395147c73ddef` |
| Tool lockfile | `verification/m2-rsemu-dmc/Cargo.lock`; SHA-256 `3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2` |
| Post-correction ChipComposer comparison log | `/tmp/opencode/chipcomposer-m2-evidence/qa-final/post-dmc-reference.log`; SHA-256 `89a9d59b8dbd3d52bc81579bd79780caa963ccb0709b11a5182ebf2ef1439e60`; 115 `MISMATCH` records |

The standalone verifier is test-only, outside the root workspace and
application dependency graph. Its self-golden check demonstrates reproducible
output from the pinned rsemu execution only. It is not hardware truth.

Reproduction from the repository root:

```sh
cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- \
  check verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json \
  verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json

cargo test -p nes-apu --locked --test m2_rsemu_dmc_reference \
  chipcomposer_dmc_output_status_and_request_trace_matches_rsemu_reference \
  -- --exact --nocapture
```

Recorded post-correction/post-own-golden validation (not rerun for this
decision-package edit; see `docs/review/milestone-2-remediation-report.md:840–860`):

| Check | Observed result |
|---|---|
| `cargo fmt --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0. |
| `cargo test -p nes-engine --locked` | Exit 0; 29 passed, including both M2 composition fixtures (local own-golden tests). |
| Standalone rsemu verifier test and self-golden commands above | Exit 0; 4 tests passed and pinned rsemu self-golden returned `result=match`. |
| `cargo test --workspace --locked --no-fail-fast` | Exit 101; 286 passed, 1 failed, 1 ignored. The sole failed target was the exact `m2_rsemu_dmc_reference` comparator, with 115 mismatches. |

The current consumer compares the shared output/status/fetch projections as
exact sequences and integers, without normalization or tolerance. The fixture
covers seven DMC-only scenarios in both regions. The comparator does not compare
rsemu-only IRQ-line edges, request withdrawal, DMA scheduling internals, frame
IRQ, mixer, or PCM. `DmcFetch` has no separate pre-service request record and
does not represent a hardware DMA get cycle.

Independent QA verified that the raw log contains 115 contiguous `MISMATCH`
records (lines 12–126) and that these scenario/region counts sum to 115:

| Scenario | NTSC | PAL |
|---|---:|---:|
| `direct_load_levels` | 0 | 0 |
| `single_byte_lsb_first_irq_status` | 14 | 12 |
| `irq_clear_via_4010_control` | 1 | 1 |
| `loop_reload_no_irq` | 34 | 31 |
| `rate_index_0_single_byte` | 9 | 9 |
| `delta_boundary_low_level1_byte00` | 1 | 1 |
| `delta_boundary_high_level126_byteff` | 1 | 1 |

### 2.2 Exhaustive classification and recommendation

Hardware Research independently audited the full raw log. Its classification
accounts for every record; categories are comparator-result groupings, not a
claim that each emitted record is an independent hardware defect.

| Category | Records | Existing description |
|---|---:|---|
| Service-policy / declared synchronous-fetch difference | 18 | 12 initial fetch-cycle records (local APU-side service at cycle 0 vs rsemu harness completion at cycle 3) and 6 cycle-0 `$4015` value/derived-status records downstream of the synchronous final-byte fetch. |
| Reset/output-unit phase | 90 | 81 shifted output events, 2 fixed-cycle observations, and 7 later loop-reload fetch-cycle records. This combines reset timer-countdown and output-unit initial-boundary policies; it is not one single causal rule. Covered levels, later periods, and fetch addresses match where present, but timestamps differ. |
| NTSC fixture-horizon interaction | 7 | Fixed `loop_reload_no_irq` end cycle 1700 truncates the phase-shifted event/fetch and changes compared sequence lengths and final state. |
| **Total** | **115** | Counts are emitted comparator records, not independent root causes. |

Concrete expected-versus-observed examples from the pinned comparison:

| Scenario / region / field | Expected | Observed | Note |
|---|---|---|---|
| `single_byte_lsb_first_irq_status`, NTSC, first compared output transition | cycle 433, level 66 | cycle 482, level 66 | Same level sequence, different phase/timestamp. |
| `single_byte_lsb_first_irq_status`, PAL, first compared output transition | cycle 401, level 66 | cycle 448, level 66 | Same level sequence, different phase/timestamp. |
| `single_byte_lsb_first_irq_status`, NTSC, `$4015` read at cycle 0 after enable | `0x10`, DMC active, no DMC IRQ | `0x80`, inactive, DMC IRQ set | Local synchronous final-byte fetch has already completed; rsemu harness service is scheduled at cycle 3. |
| `single_byte_lsb_first_irq_status`, either region, first `DmcFetch` / fetch completion | cycle 0 / cycle 3, address `$C000` | cycle 0, address `$C000` | Same address; “completion” vs local APU reader event is not the same service semantic. |
| `rate_index_0_single_byte`, NTSC, first compared output transition | cycle 3425, level 66 | cycle 856, level 66 | Large first-output phase difference; do not infer which reset policy is hardware-correct from this comparison alone. |
| `loop_reload_no_irq`, NTSC, end at cycle 1700 | 25 output events; fifth fetch at 1675; final level 16 | 24 output events; fifth event/fetch absent; final level 18 | The finite horizon observes phase divergence as sequence-length/final-state records. |
| `loop_reload_no_irq`, PAL, first reload fetch completion | cycle 351 | cycle 398 | Same `$C000` address; later loop events remain in the declared window. |

Raw per-record expected/observed data and scenario/region/field indices are
preserved in the referenced log. The input fixture and its end cycles are
unchanged.

#### Exhaustive record ledger (compact, no omitted records)

The following ranges identify every emitted mismatch record by scenario,
region, field, and index. In the formulas below `k` is zero-based unless a
field-index range is stated.

**Service-policy category — 18 records**

- **12 `fetch_completions(cycle,address)` records (subcause S1):** first fetch,
  index 0, expected `(3,$C000)`, observed `(0,$C000)` in both regions for
  `single_byte_lsb_first_irq_status`, `irq_clear_via_4010_control`,
  `loop_reload_no_irq`, `rate_index_0_single_byte`,
  `delta_boundary_low_level1_byte00`, and
  `delta_boundary_high_level126_byteff`. Raw log lines: `25,37; 38,39; 66,100;
  113,122; 123,124; 125,126`, respectively.
- **6 cycle-0 `$4015` records (subcause S2):** only
  `single_byte_lsb_first_irq_status`, NTSC and PAL. For status-read index 1
  (`after_enable_active`), expected value `0x10` vs observed `0x80`; derived
  `dmc_active` expected `true` vs `false`; derived `dmc_irq` expected `false`
  vs `true`. Raw log lines `20–22` (NTSC), `34–36` (PAL).

**Reset/output-unit phase category — 90 records**

- **81 `output_level_events(cycle,level)` records (subcause P1):**
  - `single_byte_lsb_first_irq_status`, NTSC, indices 1–8: expected
    `433+54k`, observed `482+54k`, levels
    `[66,64,66,64,62,64,62,64]`, for `k=0..7`.
    Raw log lines 12–19. PAL, indices 1–8: expected `401+50k`, observed
    `448+50k`, same eight-level sequence, for `k=0..7` (lines 26–33).
  - `loop_reload_no_irq`, NTSC, indices 1–23: expected `433+54k`,
    observed `482+54k`, levels `62-2k` (62 down to 18), for `k=0..22`
    (lines 41–63).
    PAL, indices 1–26: expected `401+50k`, observed `448+50k`, levels `62-2k`
    (62 down to 12), for `k=0..25` (lines 74–99).
  - `rate_index_0_single_byte`, NTSC, indices 1–8: expected
    `3425+428k`, observed `856+428k`, levels
    `[66,64,66,64,62,64,62,64]`, for `k=0..7` (lines 105–112).
    PAL, indices 1–8: expected `3185+398k`, observed `796+398k`, same
    eight-level sequence, for `k=0..7` (lines 114–121).
- **2 `observations(cycle,output_level,status_value)` records (subcause P2):**
  `single_byte_lsb_first_irq_status`, NTSC, at cycles 500 and 850.
  At cycle 500, expected output level 64 vs observed 66; at cycle 850,
  expected 64 vs observed 62 (lines 23–24). These are sample points inside the
  shifted output sequence, not two additional underlying clock rules.
- **7 later loop `fetch_completions(cycle,address)` records (subcause P3):**
  `loop_reload_no_irq`, NTSC expected cycles `[379,811,1243]`, observed
  `[428,860,1292]`; PAL expected `[351,751,1151,1551]`, observed
  `[398,798,1198,1598]`. All addresses are `$C000`. Raw log lines `67–69`
  (NTSC), `101–104` (PAL).

**NTSC fixture-horizon category — 7 records**

All seven are from `loop_reload_no_irq`, NTSC, whose fixture ends at cycle 1700
(subcause H1):

1. `output_level_events` sequence length: expected 25, observed 24.
2. Output event index 24: expected `(1675, level 16)`, observed missing.
3. `fetch_completions` sequence length: expected 5, observed 4.
4. Fetch completion index 4: expected cycle 1675 at `$C000`, observed missing.
5. Conceptual fetch-request count: expected 5, observed 4 local `DmcFetch` events.
6. Conceptual request index 4: expected `$C000`, `requested_cycle=1675`,
   `not_before_cycle=1247`, `first_observed_cycle=1675`; observed missing.
7. Final output level at cycle 1700: expected 16, observed 18 (raw lines
   `40,64–65,70–73` cover these seven records).

This ledger accounts for `18 + 90 + 7 = 115` records exactly once. Horizon
records are downstream consequences of the earlier phase difference at the
fixed comparison boundary; they are not independent proof of a separate timer
or fetch defect.

### 2.3 Source facts and unresolved interpretation

The project hardware summary cites NESdev “APU DMC” for the output-unit,
reader, and rate behavior; NESdev “APU” and “APU Divider” for timer input and
divider semantics; and “DMA/DMC DMA” for CPU-side DMA behavior. It documents:

- DMC rate periods in CPU-cycle units, with DMC timer input on the APU-rate
  grid; changing a divider reload value does not restart its current count.
- LSB-first, eight-bit output, conditional ±2 changes, DMC IRQ/status, and
  one-byte buffered reading semantics.
- Deterministic reset as emulation policy; internal reset phase and some DMC
  state are uncertain/revision-dependent. The project does not claim a universal
  physical power-on state.
- Real hardware DMC memory service involves CPU/DMA behavior beyond the
  comparator's synchronous `DmcMemory` callback and rsemu's test-harness
  `dma_request`/`dma_complete` schedule. Neither schedule is, by itself, a
  hardware DMA get-cycle oracle.

The trace-level causal reading is supported by these implementation and source
locators:

- ChipComposer synchronously calls `fetch_if_needed` when enabling DMC and
  emits `DmcFetch` at that cycle: `crates/nes-apu/src/lib.rs:464–478`,
  `crates/nes-apu/src/dmc.rs:226–280`. Its deterministic reset initializes
  the rate-0 countdown and empty-shifter boundary at
  `dmc.rs:178–211,341–394`; the APU timer grid is in
  `crates/nes-apu/src/lib.rs:251–272`.
- The isolated rsemu harness's declared `put-phase`, timer-0 state, and
  eight-clock initial output interval are documented in
  `verification/m2-rsemu-dmc/README.md:86–113`; its service eligibility and
  completion stub is in `verification/m2-rsemu-dmc/src/lib.rs:32–35,494–527`.
- NESdev “APU DMC” (archived rev. 24507) documents output-unit timing and the
  maximum eight timer clocks before playback is ready, plus memory-reader
  requests and DMA service: `assets/nesdev/channels/APU DMC - NESdev Wiki.html`,
  lines 466–508, 523. The APU divider reload rule is in archived “APU” rev.
  24458, lines 533–537. Archived CPU power-up/reset state marks DMC LFSR/reset
  details uncertain or revision-dependent:
  `assets/nesdev/cpu/CPU power up state - NESdev Wiki.html`, rev. 22091,
  lines 166–188. Project synthesis and uncertainty are recorded in
  `docs/01-hardware-research.md:230–270,356–367`.

The owner-authorized correction already applied fixes the local timer to advance
on the every-second-CPU-cycle APU grid and preserves the current countdown on
`$4010`. Focused tests pass. The prior Hardware Research review reported no
residual record demonstrating a defect in those two corrected rules; that
source-led interpretation is not hardware conformance or M2 acceptance.

Hardware Research identifies the record-group causes and recommends one
disposition per category:

| Category / subcause | Cause in the compared models | Hardware and M2 relevance | Recommended disposition (owner decision remains open) |
|---|---|---|---|
| 18 service-policy records: S1, 12 initial fetch completions | ChipComposer's declared synchronous `DmcMemory` callback services at enable cycle 0; the isolated rsemu harness makes the request eligible at 0 but records completion at its `not_before=3` service cycle. The address is `$C000` in all 12. | NESdev describes a CPU/DMA reader transfer and 1–4-cycle CPU halt, but does not establish that the buffer is available on the enable write's cycle. The rsemu schedule is a test-harness policy, not hardware DMA get-cycle evidence. Owner scope defers bus arbitration/stalls and limits observation to modeled APU-side reader fetches. | **Accept as a documented limitation for the current APU-side observer; do not make ChipComposer match rsemu's cycle 3 solely to clear the diff.** Keep all 12 mismatches visible. If M2 instead requires CPU/DMA service timing or exact rsemu parity, criterion 2 remains blocked pending an approved target and suitable CPU-feasible evidence. |
| 18 service-policy records: S2, six cycle-0 `$4015`/derived-state values | The single-byte synchronous fetch consumes the last byte immediately, so local status at the same-cycle read is inactive with DMC IRQ set; rsemu's byte has not completed until cycle 3, so its status remains active without IRQ. These six records are downstream of S1, not six independent rules. | The fixture orders enable and read at cycle 0 and is not CPU-emittable as written. NESdev's IRQ/status descriptions do not establish this same-cycle availability. | **Accept as a documented fixture/service-policy limitation, not a `$4015` hardware defect.** Preserve the status mismatches and same-cycle schedule. Do not shift the read or service event. |
| 90 reset/output-unit phase records: P1/P2/P3 | Two model choices combine: ChipComposer initializes its deterministic reset timer countdown to the rate-0 period and starts at an empty-shifter boundary; rsemu starts timer 0 and uses an eight-clock empty-output-unit interval. Here `R0` is the regional rate-0 period (428 NTSC / 398 PAL) and `S` is the selected rate period. Local first change is `R0 + S` (NTSC 856 at rate 0; 482 at rate 15), while rsemu first change is `1 + 8S` (3425 and 433 respectively). Rate-15 phase differs by +49 NTSC/+47 PAL; rate-0 by −2569 NTSC/−2389 PAL. After the first change, event periods, output levels, LSB-first sequences, and covered reload addresses match. The two fixed-time samples and seven reload-fetch records are consequences of this shifted timeline. | NESdev documents steady-state output-unit behavior and the maximum eight timer clocks before playback is ready, but exact DMC timer/reset phase and initial shifter state are not established as universal; archived reset data marks relevant state uncertain/revision-dependent. The rsemu values are its deterministic construction policy, not proof of hardware reset phase. The mismatch matters to exact reference-cycle alignment, not to the corrected every-second-cycle grid or `$4010` countdown rule. | **Accept as a documented deterministic reset/start policy difference, without claiming physical reset-phase conformance.** Retain exact timing mismatches; do not shift events or adopt rsemu's reset merely to pass this comparator. If the owner requires exact chosen-reference phase parity, criterion 2 remains blocked until that target is approved and evidence supports it. |
| 7 NTSC fixture-horizon records: H1 | With the local +49-cycle NTSC phase offset, the reference's cycle-1675 loop event/fetch would occur locally at 1724, outside the unchanged `end_cycle=1700`. The missing event/request, sequence lengths, and final level are finite-window effects of P1/P3. | These seven records are not additional DMC timer/fetch behavior evidence. The test's horizon is not a hardware rule. | **Classify as insufficient evidence about the final loop event, not as a separate behavior defect.** Preserve and report all seven records. Do not extend/replace the fixture in this task. If the M2 claim relies on the final loop event or equal whole-window sequence lengths, criterion 2 remains blocked until an owner-authorized evidence plan addresses the horizon. |

These are recommendations, not accepted dispositions. In particular, accepting
a policy distinction does not make the exact comparator pass, establish
hardware truth, or automatically close Criterion 2. The owner must say whether
the residual categories are tracker-critical under the unchanged M2 scope. No
fixture, comparator, policy, or golden change is proposed.

## 3. Criterion 5 evidence inventory

### 3.1 Existing evidence and limits

MesenCE pulse-probe provenance recorded in the remediation report:

| Artifact | Provenance / SHA-256 |
|---|---|
| MesenCE | Release 2.2.1, source commit `20ba206cef5ba207c21203176d02cb9f43dda9fb`; source archive SHA-256 `10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395`; Linux archive SHA-256 `c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f`; extracted binary SHA-256 `64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334`. |
| NTSC pulse trace | `crates/nes-apu/tests/fixtures/m2_mesen_pulse_reference_v1/ntsc_trace.jsonl`; SHA-256 `02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67`. |
| PAL pulse trace | `crates/nes-apu/tests/fixtures/m2_mesen_pulse_reference_v1/pal_trace.jsonl`; SHA-256 `d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921`. |
| Local pulse differential test | `crates/nes-apu/tests/m2_mesen_pulse_reference.rs`; SHA-256 `6c3cc6656d5bd5851b3e2e094cec812410121192c64f20614ba28b745ceeff75`. |
| v1 synthetic composition fixture | `crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`; SHA-256 `02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1`. |
| v1 local composition test | `crates/nes-engine/tests/m2_representative_composition.rs`; SHA-256 `46cc7295473a0828227ddf7954fe27eb84fadd11de7742bd8e3e17795698cea6`. |
| v1 local Trace PCM own-goldens | NTSC `e7d847fc97681c778b255a17d2139fa9689cbcc8f3a54ebc2d98707c10b46389`; PAL `ab432fd8a073b8c3174c3ec1a5fa187a50fd7c8db9a3ce9171dd1d275050ea8e`. |
| v2 local-only timing projection | `crates/nes-engine/tests/fixtures/m2_representative_composition_v2/composition.json`; SHA-256 `eb4d60e75e59f8c8d8e1088ce057236c3d8a3bf6636762d65b1a7e8aef9a1063`. |
| v2 local composition test | `crates/nes-engine/tests/m2_representative_composition_v2.rs`; SHA-256 `0646b95075195b667e2063033388acdde698cb730f607f02c6429a54dd6b47cd`. |
| v2 local Trace PCM own-goldens | NTSC `c17dee05870ac35bf80409716f60eb6d151f96791a08f0bd2e0cbc3772cc3b10`; PAL `e75a6711ea9a6da9206fe72a31f38e0e96c8f891c155192e2a8d61bf9e75a064`. |
| Fixed composition DMC image | 33 bytes at `$C000`; SHA-256 `2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5`. |
| MesenCE feasibility report | `/tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/REPORT.md`; SHA-256 `f71996231e5c043fa29f0f8312758e8c3fe0e1d7dcca861f77fbc53bebec6fa1`. |
| MesenCE fixture schedule analysis | `/tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/logs/fixture_schedule_analysis.log`; SHA-256 `e7944d420f75c7d1ee76c3b777a92afd3daab42137dd11da3132754ba65cf6e9`; JSON SHA-256 `be73e575ba6b1faa2c431ee460859b5c69f603530dbd9861e08da8aa9bdd9f5c`. |

| Evidence | What it establishes | What it does not establish |
|---|---|---|
| MesenCE pulse-only NROM trace, NTSC/PAL | Nine ordered register writes at six-cycle spacing and pulse DAC outputs at five checkpoints; 20 region/checkpoint/channel values match exactly. Raw trace hashes and the local differential test are recorded in the remediation report. | DMC, triangle/noise outputs, the complete five-channel composition, combined mixer, PCM/filter, or physical hardware truth. |
| Pinned rsemu DMC comparator | DMC-only output level, `$4015` status/IRQ, and a declared reader request/completion schedule for the fixture. The exact comparator currently fails with the 115 records above. | Pulse/triangle/noise, combined mixer, overall composition, PCM/filter, CPU/DMA stalls, or hardware truth. |
| v1 and v2 composition tests | Deterministic local register-event replay, checkpoints, and exact local Trace/Box4 own-goldens; v1 same-cycle event ordering and v2 projected order are exercised. | Independent APU/composition reference or PCM tolerance. Own-golden agreement is regression evidence, not independent validation. |
| `BandLimitedBox4` | A separately labeled provisional local renderer output. | Approved filter behavior or comparison tolerance. |

The v1 fixture contains 110 operations (109 writes and one `$4015` read) over
15 distinct cycles. Fourteen cycle groups contain multiple operations; cycle 0
contains 19 ordered writes. A 6502 cannot perform multiple bus writes in one
cycle or emit these initial writes at cycle 0 after reset. The v2 projection
preserves event order and values but uses 110 unique increasing cycles; it has
95 adjacent one-cycle gaps. Those gaps alone do not prove every interval
unemittable: a 6502 read-modify-write instruction can produce consecutive writes
to the same address. However, the v2 schedule as a whole is not CPU-emittable as
listed: it requires different-address writes `$4017=0x40` at cycle 13 and
`$4011=0x40` at cycle 14 (`composition_v2.json:84–94`), which cannot be issued
on adjacent cycles by a 6502 instruction stream. Sequencing's analysis and the
roadmap therefore keep v2 explicitly local-only/non-driver/non-CPU-schedule
under the owner's direction. Neither schedule is an exact Mesen
composition-ROM workload. No retiming or further projection is recommended.

The retained MesenCE feasibility report's schedule analysis was run before the
authorized exact local own-golden refresh and records the earlier v1 fixture
hash `ca5497993169676255d83f9704125864ce0307f29cea1d8575c0e915a6941811`.
The current unchanged-schedule fixture hash is listed above. The authorized
refresh changed local golden data only; independent QA verified that the
current fixture still has the same 110 operations and payload/order. The older
report is therefore cited for its schedule-feasibility conclusion, not as the
hash of the current fixture or as a composition comparison.

### 3.2 Required evidence layers

Criterion 5 needs evidence that does not collapse distinct claims:

1. **Register schedule:** an independent harness must consume the exact event
   addresses, values, cycles, and same-cycle order (or a real target ROM must
   emit exactly that schedule; current v1/v2 schedules do not satisfy this).
2. **Channel digital behavior:** an independent reference must expose the
   relevant outputs/states for all five channels at synchronized cycles in
   both regions, with documented reset and DMC memory/service semantics.
3. **Timing/checkpoint synchronization:** the harness must define a reproducible
   CPU/APU cycle origin and sample after all operations due at each checkpoint.
   The existing Mesen probe validates only its pulse-only probe's mapping.
4. **Combined composition behavior:** a reference must execute the full event
   set with interactions active. Separate channel traces do not establish the
   nonlinear pulse/TND mixer sum or DMC's effect on TND gain.
5. **PCM/filter, if required under the owner's reading of Criterion 5:** compare
   against reference PCM using a documented, controlled renderer and justified
   fixture-specific policy. A different emulator filter is not bit-identical by
   default; `BandLimitedBox4` remains provisional. Whether the criterion can be
   supported by a combined digital/mixer comparison without a PCM comparison is
   an owner decision; this package does not choose that interpretation.

**Current feasibility:** no valid exact-input composition route is demonstrated.
Sequencing's source review, independently checked by QA, finds that MesenCE's
CPU-emitted ROM route cannot execute v1 as listed, while `emu.write` does not
provide an arbitrary-cycle CPU scheduler and the headless Lua interface does
not expose captured PCM. v2 is also not CPU-emittable and is owner-designated
local-only. No combined mixer or PCM parity is claimed here.

Specific MesenCE route findings from Sequencing and independent QA review:

- Lua `emu.write` routes through `DebugWrite`, not the normal CPU write
  operation; with `nesMemory` it can call a mapped APU handler and cause a
  register side effect, but it does not advance CPU cycles or enter the normal
  CPU write-callback/bus path. With `nesDebug`, APU handlers are not called.
  Thus debug writes are not a cycle-indexed replay mechanism and cannot alone
  establish the fixture's bus schedule.
- Lua exposes no CPU-cycle callback or run-to-cycle injection API. Reset
  executes eight CPU cycles before the ROM/Lua probe can write, so fixture
  cycle-0 operations cannot be reproduced by the normal CPU write path.
  `emu.write` has no requested-cycle parameter and does not advance the CPU.
  Lua debug reads of `$4015` are peeks: they do not reproduce the fixture's
  side-effecting `$4015` read, open-bus input, or frame-IRQ semantics.
- Map-format `getState()` does not itself advance the APU to a requested cycle
  and omits the APU's top-level `_currentCycle`/`_previousCycle` fields and
  mixer state. The **frame counter's** `_previousCycle` is serialized. The
  verified pulse probe needed a debug `$4015` peek to force catch-up; it did
  not validate full composition state.
- Lua has no PCM/sample-buffer capture API. The headless test runner creates
  no audio device and exposes no captured PCM. The UI/Interop WAV path records
  resampled, stereo, post-mixer samples rather than canonical mono Trace PCM.

Sequencing's source locators, all in the pinned
`/tmp/opencode/chipcomposer-m2-evidence/mesence-source/` tree:

- Debug-write routing: `Core/Debugger/MemoryDumper.cpp:246–283,345–348`;
  `Core/Debugger/LuaApi.cpp:268–281`;
  `Core/NES/NesMemoryManager.cpp:133–149`; normal CPU-write path in
  `Core/NES/NesCpu.cpp:245–255,321–327`; APU mapped write handling in
  `Core/NES/APU/NesApu.cpp:130–151`.
- Lua event/cycle support and reset: `Core/Debugger/LuaApi.cpp:89–163`,
  `Core/Shared/EventType.h:3–16`,
  `UI/Debugger/Documentation/LuaDocumentation.json:555–569`,
  `Core/NES/NesCpu.cpp:141–168,245–255,321–327`, and
  `UI/Utilities/TestRunner.cs:36–51`.
- `$4015` debug-read and serialized state behavior:
  `Core/Debugger/MemoryDumper.cpp:372–383`,
  `Core/NES/NesMemoryManager.cpp:111–117`,
  `Core/NES/APU/NesApu.cpp:121–128,209–260`,
  `Core/NES/APU/ApuFrameCounter.h:73–87`,
  `Core/Debugger/LuaApi.cpp:1078–1102`, and
  `Core/NES/NesConsole.cpp:100–110`.
- Mixer and PCM path: `Core/NES/NesSoundMixer.cpp:69–105,159–215`,
  `Core/Shared/Audio/SoundMixer.cpp:68–140,186–193`,
  `Core/Shared/Audio/WaveRecorder.cpp:24–64`,
  `InteropDLL/RecordApiWrapper.cpp:26–38`,
  `InteropDLL/EmuApiWrapper.cpp:88–117`,
  `UI/Interop/RecordApi.cs:19–21`,
  `UI/ViewModels/MainMenuViewModel.cs:833–852`,
  `Core/Shared/Emulator.cpp:58`, and
  `UI/Utilities/TestRunner.cs:21–51`.
- Retained pulse/composition probes:
  `/tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/lua/m2_pulse_trace.lua`,
  `/tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/REPORT.md:107–147`.

QA independently checked these source claims. It also cautions that the
headless runner may generate internal mixer samples; the finding is that the
Lua/test-runner interface does not expose a PCM capture artifact.

The closest future candidate is a separately approved independent direct-APU
reference replay of unchanged v1. It must prove exact tied-cycle input/order,
reset/cycle synchronization, all five channel outputs including DMC under
explicit memory/service semantics, combined nonlinear mixer behavior, and
reproducible PCM/filter output if the reference exposes it. Direct injection
would test the APU under the abstract fixture schedule, **not** prove that a
6502 or production driver can emit those events. If exact v1 replay is not
accepted as a valid composition workload, the current owner direction forbids
repairing the schedule by retiming/projection, so criterion 5 has no demonstrated
path. A timer/event validator can confirm input identity/order but cannot
substitute for an independent APU result.

Separate pulse-only MesenCE and DMC-only rsemu results cannot be combined into
full-composition evidence: they do not share the exact composition schedule,
MesenCE's verified trace exposes only pulse outputs, rsemu is DMC-only, and
neither supplies the five-channel nonlinear mixer/PCM result. Removing or
splitting DMC from the composition would change the event stream and would not
test combined DMC/TND interactions. In the pinned MesenCE source,
`Core/NES/NesSoundMixer.cpp:159–182` combines both square outputs and computes
the TND input as
`DMC + 2.7516713261*Triangle + 1.8493587125*Noise` before nonlinear transfer.
Separate channel matches cannot prove cross-channel timing, that nonlinear
sum, or its rounding.

**Minimum additional reference capability:** a pinned, independently implemented
APU reference/harness that accepts the unchanged fixture's exact ordered
cycle-stamped writes and `$4015` read/open-bus operations (including cycle-0
and same-cycle operations); declares reset, cycle origin, DMC memory/service
semantics; exposes synchronized digital output/state for all five channels at
the fixture checkpoints in NTSC/PAL; and exposes the combined mixer output.
For PCM comparison it must additionally expose a reproducible renderer and
record sample rate, phase, channel format, scaling, and filter settings. Any
different-filter comparison needs controlled evidence and a fixture-specific
approved policy. `BandLimitedBox4` remains provisional. No such reference is
currently available in the verified evidence.

If authorized, the minimum project change is a test-only verification adapter
around or alongside an independent reference, isolated from production
dependencies, with a Rust-owned reproducible harness and pinned provenance. A
production `nes-apu` API expansion, new crate boundary, reference dependency, or
non-Rust first-party implementation is not implicitly approved; it would need
the applicable contract/ADR, licensing, provenance, and owner gates. No such
change is proposed for this cycle.

Architecture status note: ADR-016 is marked **Accepted** in the consolidated
ADR document, whose preamble defines that label as “recommended for approval,”
not formal owner approval. It favors versioned external verification tools,
rejects a linked C++ APU production dependency, and says digital trace
comparison precedes filtered PCM comparison (`docs/17-architecture-decision-records.md:1–3,151–156`).
This guidance does not itself approve a new reference/tool or alter Criterion 5.

## 4. Owner decision table (status when this package was prepared)

| ID | Owner decision required | Evidence and consequence |
|---|---|---|
| DMC-1 | Choose whether the 18 service-policy records are acceptable documented limitations for the authorized APU-side DMC observer, or whether the M2 target must include a different service/completion policy supported by CPU-feasible evidence. | Recommendation: document the synchronous fetch policy and retain the exact diff; do not copy rsemu's cycle-3 harness completion as hardware truth. Accepting this distinction does not make the comparator pass. |
| DMC-2 | Choose whether to accept the local deterministic reset/output-unit start policy as a non-physical emulation policy, or require exact reset/start phase parity with an approved reference. | Recommendation: document the policy difference and retain all timing mismatches; neither NESdev evidence nor rsemu self-golden establishes universal hardware reset phase. |
| DMC-3 | Choose whether the seven horizon records are non-blocking insufficient evidence about the final loop event, or whether Criterion 2's selected scope requires inclusive final-loop evidence. | Recommendation: classify these only as finite-window evidence limitations and preserve them. Any horizon change/replacement requires separate authorization; no golden or fixture edits are proposed. |
| COMP-1 | Decide whether criterion 5 may be tested by direct APU-level injection of exact v1 events—including cycle-0 and tied-cycle operations—or whether it requires a physically CPU-emitted schedule. | Direct injection preserves the fixture but is not a CPU/driver schedule. If CPU-emitted operations are required, v1 cannot be emitted as listed; v2 is also not emittable and must remain local-only. No schedule modification is authorized. |
| COMP-2 | If direct replay is acceptable, authorize or decline a bounded feasibility study of a new, independent exact-input APU reference/harness; if authorized, identify constraints on candidate/tool/provenance/licensing review. | No currently verified tool provides the required exact schedule plus all-channel/mixer evidence. MesenCE Lua/debug and CPU-ROM routes are blocked for this fixture; rsemu is DMC-only. Authorization would be for feasibility research only, not implementation, dependency, API, or crate approval. |
| COMP-3 | Decide the minimum evidence required by Criterion 5 as currently worded: combined digital/mixer comparison, and whether a reproducible PCM/filter comparison is also mandatory. | Separate channel traces cannot establish nonlinear combined output. No PCM tolerance or comparison weakening is proposed; `BandLimitedBox4` remains provisional. Any policy change needs separate owner approval. |

## 5. Decision status and protected scope

No decision in this package itself accepts the 115 mismatches or closes either
criterion. The subsequent owner dispositions and the narrow COMP-2 feasibility
authorization are recorded in
[`docs/implementation/milestone-2-owner-decisions.md`](../implementation/milestone-2-owner-decisions.md).
They do not change the evidence, make the exact comparator pass, or close
Criterion 5. M1 acceptance, ADR-006 provisional status, the limited CPAL
approval, and the M3 restriction remain unchanged.

The decisions listed in §4 have since been answered as recorded in the owner
decision record. The bounded feasibility research there does not authorize
reference integration or substantial implementation; Criterion 5 and overall
M2 remain blocked, and M3 remains prohibited pending M2 acceptance.

