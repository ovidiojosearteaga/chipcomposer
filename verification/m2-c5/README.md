# M2 Criterion 5 Independent rsemu Reference Tool and Comparator

**Status:** test-only verification implementation for Milestone 2 Criterion 5.
This standalone nested Cargo workspace (`verification/m2-c5/Cargo.toml`) is not a
root workspace member and is not an application/production dependency. It does
not select a production APU, resolve ADR-006, approve a driver, establish
hardware or analog-console truth, or accept Criterion 5 / Milestone 2. The root
comparator test `crates/nes-engine/tests/m2_criterion5_reference.rs` consumes
only checked-in artifacts and production public APIs and has no rsemu
dependency.

## 1. Purpose and scope

The tool consumes two checked-in register-operation corpus pairs:

- the preserved base compiled corpus `fixtures/c5_reference_input_v1.json` ->
  `expected/c5_reference_v1.output.json` (`generate` / `check`), containing the
  derived M3-strict compiled composition (NTSC RP2A03 and PAL RP2A07). It is
  preserved byte-for-byte because the owner composition-coverage test pins its
  input hash; and
- the extended **COMP-1** corpus `fixtures/c5_reference_input_v1_comp1.json` ->
  `expected/c5_reference_v1_comp1.output.json` (`generate-comp1` /
  `check-comp1`), containing those compiled cases plus the owner **COMP-1**
  unchanged `m2_representative_composition_v1` manual timeline (NTSC/PAL). The
  root reference comparator consumes this combined corpus.

The tool produces deterministic reference evidence for:

1. exact digital checkpoints/fetch completions/final/reset state, exact
   `$4015` read returns and status peeks for all five base-APU channels, frame
   counter and status under the C2-approved shared
   reset/phase/synchronous-DMC-service/event-order/loop policies;
2. a quantitative cross-formula mixer reference (C2-D4) over all 8,388,608 legal
   channel combinations;
3. a shared-schedule per-frame combined-mixer reference (production-matching
   rational sample schedule applied to rsemu's Q16 lookup-approximation output;
   quantitative bound only);
4. an independent **different-renderer** host-audio PCM/filter reference using
   rsemu's own public `NesAudio` -> `AudioStream` path (centering, analog poles,
   box decimator), compared through documented metrics and controlled
   tolerances; and
5. collision/pending-window fail-closed guards (`$4017` pending windows,
   `$4011`/DMC-clock collisions, DMC fetch memory/acceptance, dropped samples).

Each checked-in expected output is generated **only** by the corresponding
tool command (`generate` or `generate-comp1`); neither is hand-edited. `check`
and `check-comp1` regenerate in memory and require exact byte equality including
the trailing newline.

## 2. Exact provenance and dependency boundary

| Item | Pinned value |
|---|---|
| Reference crate | `rsemu-dev-nes` `0.2.2` |
| crates.io checksum | `14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf` |
| Git commit | `f93443a9a9f0514a8023c0f27938120e2af23349` |
| License | MIT |
| Required crate | `rsemu-core` `0.2.3` |
| crates.io checksum | `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c` |
| Git commit | `99e1469cc66d76f4ad72d25d65e1284f890a2248` |
| License | MIT |
| Tool-local lockfile `Cargo.lock` | sha256 `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d` |
| Tool manifest pins | `serde =1.0.230`, `serde_json =1.0.154`, `sha2 =0.11.3`, `hex =0.4.3`, `rsemu-dev-nes =0.2.2`, `rsemu-core =0.2.3` |

The nested workspace has `[workspace]`, own `Cargo.lock`, `#![forbid(unsafe_code)]`
and `[lints.rust] unsafe_code = "forbid"`. No root crate dependency exists. The
lockfile is byte-identical to `verification/m2-rsemu-base-apu/Cargo.lock`
except the root package name (`m2-c5`): same exact dependency graph and
transitive pins (`proc-macro2 1.0.107`, `quote 1.0.47`, `syn 3.0.10`, etc.).
`rsemu-cpu-mos6502` appears only as an optional lockfile entry; `cargo tree
--locked` confirms it is not enabled or built. No third-party crate source or
license files are vendored.

## 3. Checked-in artifact hashes and fixture derivation

| Artifact | SHA-256 / size |
|---|---|
| `fixtures/c5_reference_input_v1.json` (base compiled corpus, unchanged) | `95ab28cdc68cc7df42a87293a5dfcc3dfd66219664f3ffb80fb815ddec7e96ed` (95,380 bytes) |
| `fixtures/c5_reference_input_v1_comp1.json` (compiled + COMP-1 v1 corpus) | `18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9` (127,772 bytes) |
| `fixtures/c5_composition_ntsc.json` | `e4e68c2f099d765209ef985a76a67250a2ffe06251f93778908e8323503b292b` (15,293 bytes) |
| `fixtures/c5_composition_pal.json` | `6421d32509afbf6d8d18825ea281dc0601783585cce0a6d98858cfa70e3bea40` (15,293 bytes) |
| Original unchanged COMP-1 fixture `crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json` | `543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4` (49,171 bytes; never modified) |
| `assets/samples/60/source.wav` | `b3a8bdfcb922b1f7c24457761920f1da6a12079d719d2b740603fd9f8430914e` (17 bytes, `0x55`) |
| `assets/samples/60/ntsc.dmc` | `8bc2f9347debccbc6296d74931951820dd222e4409283905bbab256206d01a5e` (17 bytes, `0xAA`) |
| `assets/samples/60/pal.dmc` | `33d2db65b1fa78e26f4e4e50465a7331dfac9f41b3b45202a71b059d5ac70538` (33 bytes, `0xBB`) |
| `expected/c5_reference_v1.output.json` (base compiled corpus, unchanged) | `3860e9ab7c82d12c245c3a899d6580905d21d17f9fe2370a8d63ec2fb8df4438` (7,518,937 bytes) |
| `expected/c5_reference_v1_comp1.output.json` (compiled + COMP-1 v1 corpus) | `9ef5397e1abe26061750bc2d858e3522e3a0887f39c01bf07668166afbe285fa` (15,786,059 bytes) |
| `Cargo.lock` | `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d` |

`c5_reference_input_v1.json` (base compiled corpus) is the original
checked-in compiled register-operation fixture and is preserved unchanged.
`c5_reference_input_v1_comp1.json` is deterministically reproducible: the same
compiled cases from the two source composition fixtures through the production
compiler with the injected test-driver v1 profile,
`EffectExecutionRegistry::with_provisional_builtins()` and the checked-in
assets above, plus COMP-1 `v1_cases` derived directly (all 110 operations in
original array order, read status/open-bus, DMC image, render windows and
fixture observation metadata) from the byte-pinned unchanged original v1
fixture. The ignored root test helper `regenerate_c5_reference_input_fixture`
rewrites the combined input fixture (compiled + v1 cases) at the `*_comp1`
path, and a non-ignored helper test verifies serialization is byte-identical to
the checked-in combined file and pinned hash. Neither expected reference output
is regenerated from production or from the original v1 fixture's own local
goldens.

### Exact source-fixture derivation from the M3 strict fixture

The two C5 source fixtures are derived from
`crates/nes-engine/tests/fixtures/m3/strict_project.json` with only these
changes (verified by structural diff):

| Area | M3 strict fixture | C5 NTSC / PAL fixture |
|---|---|---|
| `metadata.title` | `All Entities` | `C5 Representative Composition` |
| `metadata.comments` | `golden fixture` | `C5 representative composition fixture derived from the M3 strict project fixture; only ticks_per_row, the triangle row-8 pitch, and region model differ; compiled through the production compiler for independent rsemu reference validation` |
| Song 2 timing `ticks_per_row` | `[6, 4, 5]` | `[3, 2]` |
| Pattern 6 (`Triangle A`), row 8 note `midi` | `53` | `54` (articulation `legato`, instrument/volume/effects unchanged) |
| `hardware.model` | `rp2a03` | NTSC: `rp2a03`; PAL: `rp2a07` (`accuracy: documented_digital`) |

All other songs, patterns, instruments, samples, loops, validation,
extensions, export driver (`test-driver` v1), metadata revision 7 and asset
references are identical.

### Compiled input summary

| Case | Region/hardware | Duration cycles | Loop range | Ops | DMC memory | Identity hash | Timeline content hash |
|---|---|---|---|---|---|---|---|
| `ntsc` | `ntsc` / `rp2a03` | 2,088,068 | `596590..1193181` | 360 writes | base `$C000`, 17×`0xAA`, sha `8bc2f934…` | `746e63211974d61aa19c4c3cd3b70b0683076ba3553ff83ee81dfe29bab97d85` | `6978ae679038b20275e002ded243e3d7b8071ea0c55edaf1100c081c68ceb723` |
| `pal` | `pal` / `rp2a07` | 2,327,649 | `665042..1330085` | 360 writes | base `$C040`, 33×`0xBB`, sha `33d2db65…` | `62378b46c686709830269292118606e87a9dec60cae71d0bb41231101959bdd8` | `57cc45107779f20866e9f1a08fa07f2a786a55e419ce90b92b9f25b4304c563a` |

Operation-array hashes: NTSC `29b1c2231e37f013f8ef2fa60b7b8e9b6905fc35fa7edd108d979f5c1143c5e2`,
PAL `c598428d8154d10daf63f42cf12ea7b103e391aa52bf3949ee61cad34a2247cb`.
Compiler diagnostics in both cases: one `COMPILER-VOLUME-DRIVER-OFFSET` warning
(`driver-level relative volume operation has no strict direct-engine mapping and
was ignored`), matching recompilation.

### COMP-1 unchanged `m2_representative_composition_v1` cases

To satisfy owner decision **COMP-1 — Exact v1 input**, the same reference
corpus additionally replays the unchanged original fixture
`crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`
(sha256
`543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4`, schema
`chipcomposer.m2-manual-composition.v1`, never modified). Its own local
golden checkpoints/PCM hashes are **not** used as expected reference evidence.

- **Cases:** `v1_ntsc` and `v1_pal`; declared end cycle 2,600,000; no loop
  range (one-shot); hardware `rp2a03`/`rp2a07`.
- **Operations:** all **110** events in exact original array order — 109
  writes + one `read_status` at cycle 2,500,000 with `open_bus=0x20` (input
  label `v1_status_read_2500000`). 15 distinct cycles; 14 tied-operation groups
  including 19 ordered cycle-0 writes. Same-cycle array order is preserved; no
  retiming, projection, sorting, insertion, or removal. Input operation-array
  SHA-256 `bc3980c2e2cb405473624366ba7f0e24e34c232b54c65e766773ad2a6e52dd49`.
- **DMC image:** 33 bytes at base `$C000`, bytes
  `aa55f00fcc330af5807f00ff9669a55a3cc312ed817e42bd24db18e7c03f55aa01`,
  sha256 `2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5`.
- **Render window:** 44,100 Hz, start cycle 0, `Trace`, `loop_enabled=false`;
  NTSC 64,064 frames, PAL 68,964 frames (the minimum whole-duration frame count
  reaching declared end 2,600,000; production rational targets equal
  2,600,000).
- **Fixture observation cycles:** original `cycle0_setup=0`,
  `phrase_a_end=799999`, `phrase_a_repeat_end=1599999`, `phrase_b_end=2399999`,
  `tail_end=2600000`. Because `$4017=0x40` at cycle 0 is effective at cycle 4,
  `cycle0_setup` lies inside the retained C2-D3 pending window `[0,4)` and is
  preserved as metadata only — it **cannot** be an exact cross-model full-state
  checkpoint. Its operation schedule is still replayed unchanged; exact
  full-state primary checkpoints start at cycle ≥4 and include all four later
  observations.
- **Frame-clock/channel-timer conservative audit:** 4 NTSC triangle-timer
  expiries coincide with four-step frame clock events at cycles
  `2341657, 2349115, 2356573, 2364031` (0 PAL). They are not retimed or
  excluded. Exact full-state primary checkpoints at all four cycles show no
  observable rsemu-vs-production divergence for this schedule (triangle
  length/linear are halted/constant there); they remain documented retained
  C2-D3 policy observations, not generalized ordering proof. Audit event counts
  are 348 frame-clock events NTSC and 312 PAL.
- **`$4011`/DMC-clock collision audit:** `$4011` writes `[0, 2450000]`; zero
  collisions. Modeled DMC output clocks 24,402 NTSC and 26,377 PAL.
- **Status read:** the single read at cycle 2,500,000 with open-bus bit 0x20
  returns **0x20** in both regions; the exact returned value is recorded and
  compared against production `read_register(2500000, 0x4015, 0x20)`.

## 4. Shared policies and fail-closed guards

The tool uses the same C2-approved shared comparison policies as
`verification/m2-rsemu-base-apu/`:

- **Reset/phase:** fresh rsemu `Apu::new` with region, explicit
  `sample-buffer` (0 for digital/mixer paths; nonzero capacity for host audio),
  `put-phase=1`; public `Device::save` runtime v4 payload (171 bytes,
  asserted layout/markers) patched only at DMC `timer` offset 101
  (`213` NTSC / `198` PAL), DMC `bits_remaining` offset 99 (`1`,
  `silence=true` unchanged), and noise `timer` offset 82 (`1` APU tick), then
  restored through public `Device::load`. This aligns rsemu's independent
  channels with ChipComposer's declared deterministic reset/noise phase/DMC
  timer policy (C2-D3); it is not universal physical reset truth.
- **DMC service/ordering:** for c = 0..=horizon, advance one CPU cycle for c>0,
  immediately observe/service any visible rsemu `DmaRequest` in that logical
  cycle from declared DMC memory via public `dma_complete`, then apply
  operations stamped c in listed order, servicing after each operation. Same
  cycle order is preserved. Completion is not gated on `not_before`; no CPU
  stall/bus/OAM timing is modeled. Any missing-memory fetch, unaccepted
  completion, or unserviced request at horizon fails closed.
- **Loop semantics:** operations with cycle `< loop_start` are pre-loop and
  applied once; operations `loop_start <= cycle < loop_end` are repeated at
  `cycle + k*(loop_end-loop_start)` for k=0,1,… while effective cycle is within
  the horizon (exact checked integer arithmetic); operations `>= loop_end` are
  ignored while looping; same-cycle order preserves original list order. This
  matches production `TimelineContext` loop scheduling. COMP-1 v1 cases are
  one-shot timelines without loop_range and are replayed unlooped only.
  `looped_horizon: "declared_duration_cycles"` means the horizon is the
  compiled song duration; host audio is declared unlooped-full-timeline-only
  (`include_looped:false`), and looped per-frame arrays are a separate
  shared-schedule quantitative combined-mixer check, not independent looped
  filter/PCM validation.
- **`$4017` pending-window guard:** a write at cycle c has effective cycle
  `c+4` on even/get cycles or `c+3` on odd/put cycles (ChipComposer policy).
  Tool and root comparator reject any status read, checkpoint, final state or
  per-frame sample target inside `[write_cycle, effective_cycle)`. The checked-in
  fixture writes `$4017=0x40` at cycle 0 only (effective cycle 4); checkpoints
  start at cycle 4 and are outside the window. This is recomputed/validated,
  not assumed.
- **`$4011`/DMC-clock collision audit:** the tool simulates rsemu's patched
  DMC timer (get-cycle ticks, `$4010` rate updates without timer reset) and
  audits every `$4011` write in compiled unlooped/looped schedules and COMP-1
  v1 schedules; any same-cycle collision fails closed (outside approved C2-D8
  scope). Checked-in compiled result: NTSC unlooped 6,524 DMC clocks, `$4011`
  writes `[0,1193181,1789772]`, collisions `[]`; NTSC looped 6,524 clocks,
  writes `[0]`, collisions `[]`; PAL unlooped 7,810 clocks, writes
  `[0,1330085,1995128]`, collisions `[]`; PAL looped 7,810 clocks, writes
  `[0]`, collisions `[]`. Checked-in v1 result: NTSC 24,402 clocks, writes
  `[0,2450000]`, collisions `[]`; PAL 26,377 clocks, writes `[0,2450000]`,
  collisions `[]`.
- **Frame-clock/channel-timer collision audit (root test):** for compiled cases
  and unlooped/looped schedules, production public timer counters are inspected
  at every frame-clock event (quarter/half): 279 events per case/loop (1,116
  total), **0** coincident expiries. For COMP-1 v1, the same audit checks 348
  NTSC / 312 PAL frame-clock events: NTSC has the four conservative triangle
  timer coincidences at `2341657, 2349115, 2356573, 2364031` exactly covered by
  full-state primary checkpoints (exact states match rsemu; no observable
  divergence), PAL has zero coincidences; the root test fails if audited cycles
  differ from declared input/expected or if a coincidence lacks an exact
  checkpoint.

### Retained C2-D3/C2-D8 exclusions

- `$4017` pending-window immediate-vs-delayed application (fixtures avoid
  observables inside the window).
- Frame-clock versus channel-timer same-cycle ordering (audited collision-free
  for this fixture; retained policy remains documented).
- `$4011` same-cycle timer-clock collision (unmodeled; audited absent).
- CPU/PPU/bus/OAM-DMA arbitration, DMA halt/dummy/alignment/stall timing,
  aborted-DMA timing, early 2A03 noise variants, Dendy/expansion audio, analog
  filter/hardware truth, and physical reset-phase conformance.
- Pulse sweep negative-target public representation uses the documented
  nonnegative clamped target plus exact timer/output behavior.

## 5. Output schema and digital evidence

Top-level combined expected JSON fields (canonical pretty struct order +
trailing newline): `output_schema_version`, `tool` (name, scope, rsemu
provenance, lockfile hash, reset/phase/service/order/loop/checkpoint/per-frame/
host policies, comparison method, limitations, timing exclusions), `fixture`
(id/schema/description/input hash/config/provenance/source project pins plus
`v1_case_count`, `v1_source_fixture_path`, `v1_source_fixture_sha256`),
`mixer_reference`, `cases`, `v1_cases`, `per_frame_mixer`, `host_audio_pcm`,
and `results_sha256` (compact serialization digest of `cases`, `v1_cases`,
`per_frame_mixer` and `host_audio_pcm`). The preserved base compiled expected
output keeps the original field set (no `v1_*` fixture/result fields) and
original results digest; `generate`/`check` continue to reproduce it
byte-for-byte.

Per case digital fields: case/region/hardware/source/compiler/identity/timeline
hashes, DMC memory summary, operation count/hash, reset outputs/status peek/full
state, collision audit, and:

- `unlooped`: primary configured checkpoints (NTSC 325, PAL 355), full
  C2-compatible `StateSnapshot` (pulse1/2 enabled/output/period/envelope/loop/
  length/sweep target clamped/overflow muting/hardware muting; triangle
  output/linear/period/length; noise output/shift/period/envelope/length; DMC
  output/active/bytes/irq/rate; frame mode/inhibit/irq/cycle/reset pending) plus
  `status_peek`; dense coverage checkpoints (NTSC 4,149, PAL 4,617; stride 512,
  measured max gap 512 cycles including all operation cycles) storing exact
  all-five-channel output levels plus `status_peek` (not full snapshots),
  guarding the whole unlooped horizon against undetected channel divergence;
  exact fetch completions (NTSC 585, PAL 700; serial/kind/cycle/address/byte/
  accepted); final state at duration.
- `looped`: deterministic small checkpoint set (NTSC `[596590,1193181,1342328,
  1491476,1789772,2088068]`; PAL `[665042,1330085,1496345,1662606,1995128,
  2327649]`), compared via production `TimelineContext::with_rendering_mode(...,
  loop_enabled=true, Trace)` + `seek_with_policy(cycle, ReplayFromStart)`.

Root comparator recompiles both source fixtures via production `compile_song`
with the injected test-driver profile, provisional builtins registry and
checked-in assets, and asserts exact equality of region/hardware/compiler/
identity/timeline hashes/duration/loop/diagnostics/operations/DMC memory with
the input fixture. It then compares every reset/sparse/looped/final full state,
every dense checkpoint's exact five-channel output levels and status peek, and
DMC fetch cycle/address/byte **exactly** (no tolerance, cycle shift, or
normalization), and asserts each of the five channels has nonzero output values
and transitions across dense checkpoints. Full state is checked at primary
checkpoints (all operation cycles, configured stride, final/reset and looped
sets); dense ≤512-cycle coverage checks exact channel outputs/status.

COMP-1 `v1_cases` fields: source fixture path/hash/id, region/hardware,
declared end, render window, DMC memory, operation count/hash, sorted distinct
operation cycles (15), fixture observation metadata, frame-timer coincidence
cycles and policy, reset outputs/status peek/full state, exact status reads,
`$4011`/DMC-clock audit, and `unlooped` evidence:

- `v1_ntsc`: primary full-state checkpoints **340** (all operation cycles ≥4,
  observations 799999/1599999/2399999/2600000, the four coincidence cycles,
  stride multiples, declared end 2,600,000), dense channel-output/status
  checkpoints **5,100** (stride 512, max gap 512), exact fetch completions
  **2,828**, final state at 2,600,000 (outputs `pulse1=0, pulse2=0,
  triangle=11, noise=0, dmc=2`, status peek 0), reset outputs
  `{0,0,15,0,0}` status 0.
- `v1_pal`: primary **336**, dense **5,096** (stride 512, max gap 512), fetch
  completions **3,058**, final outputs `{0,0,12,0,8}` status 0, reset same.
- Both v1 cases record status read `{cycle:2500000,
  label:"v1_status_read_2500000", address:0x4015, open_bus:0x20, value:0x20}`;
  both status reads are compared exactly against production
  `read_register(2500000, 0x4015, 0x20)`. `cycle0_setup` is not a full-state
  checkpoint; every later fixture observation is.
- Root comparator builds a production `Timeline` from all 110 v1 operations
  via public `Timeline::builder` + DMC image preserving original order, and
  compares reset/final/primary full states, dense outputs/status, all fetch
  cycles/addresses/bytes, exact status reads, all 110 operations/order, and
  channel output transitions exactly. It also independently recomputes the
  DMC audit and frame-timer coincidence audit.

Per-frame mixer and host-audio PCM arrays are stored compactly as lowercase
hex-encoded little-endian `i16` byte strings (`pcm_le_hex`) with SHA-256 and
frame counts; the root comparator decodes canonical hex and enforces exact byte
length, hash and per-array comparison. The expected file remains canonical
pretty JSON + trailing newline and `check` still requires byte equality.

## 6. Quantitative mixer reference (C2-D4)

rsemu lookup approximation tables (`PULSE_TABLE` 31, `TND_TABLE` 203, Q16) are
stored with the exhaustive computation over all 8,388,608 combinations against
ChipComposer's primary NESdev integer micro formula. Classification is
**quantitative/diagnostic, not exact equality and not hardware truth**.

| Metric | Pinned value / bound |
|---|---|
| combinations | 8,388,608 |
| max absolute delta (canonical i16) | **456** |
| sum absolute delta | 1,176,534,334 |
| mean absolute delta (micro units) | 140,253,822 |
| sum squared delta | 243,282,929,780 |
| RMS delta (micro units) | 170,298,517 |
| max relative delta (ppm) | 45,151 |
| mean relative delta (ppm) | 7,426 |
| RMS relative delta (ppm) | 9,194 |
| exact matches | 17,695 |
| correlation (ppb) | 999,584,678 |

The tool recomputes these metrics, enforces `max_abs_delta == 456`, and the
root comparator now also independently recomputes all 11 metrics and all
bounds from the stored expected rsemu tables using production
`nes_apu::mix_channels` over all 8,388,608 combinations, requiring exact
equality (~0.6–0.7 s debug run).

## 7. Per-frame combined-mixer reference (shared schedule)

For compiled M3 cases, `sample_rate_hz=44100`, modes `trace` and
`band_limited_box4`, unlooped and looped; for COMP-1 v1 cases, 44,100 Hz,
Trace and BandLimitedBox4, unlooped only (v1 render window frames 64,064 NTSC
and 68,964 PAL, equal to the minimum rational frame count to declared end
2,600,000). For each case, frames = smallest `n>=1` with
`floor(n*cpu_num/(cpu_den*rate)) >= declared_duration_cycles` (here exactly
2,088,068 NTSC frames 51,450 and 2,327,649 PAL frames 61,740; final target
equals duration). The tool replays rsemu with the same rational phase
accumulator/subframe target schedule, samples `Apu::output()` Q16, converts
`trunc(q16*32767/65536)`, and averages 4 subframes with truncating i32 division
for Box4. The root comparator renders production `render_offline` with matching
sample rate/mode/loop mode and asserts every frame `abs(delta) <= 456` canonical
units, reporting max/mean/RMS/count over bound and first-diff diagnostics
(none over bound). This is a **shared-schedule quantitative combined-mixer
check**, not exact equality and not independent filter validation.

| Case | Loop | Mode | Frames | PCM SHA-256 | Max Δ | Mean abs Δ | RMS Δ | Over 456 |
|---|---|---|---|---|---|---|---|---|
| ntsc | unlooped | trace | 51,450 | `853209e4de772632e9f0930a24a9c66a3381c225f43fb393863f7eee63fbaf27` | 403 | 166.233547 | 210.829107 | 0 |
| ntsc | unlooped | band_limited_box4 | 51,450 | `afc9fc234122937bb760e7d8601bb994be42ff58bc7fc00ef3be32be0114e538` | 403 | 165.979728 | 210.521404 | 0 |
| ntsc | looped | trace | 51,450 | `2a4e106bf70c4c3601d16a6348ea2a6718341c0f38e9f6498938cdc3cf6ceffb` | 403 | 153.341749 | 190.069601 | 0 |
| ntsc | looped | band_limited_box4 | 51,450 | `e0b291a0c2a986f1af9da46674a16e368bb3a2a6142c8bde39e715770cc5cbda` | 403 | 153.183732 | 189.845052 | 0 |
| pal | unlooped | trace | 61,740 | `3ad251a9b3da77cdd9613ecf16725cb4d4b074afb52a0a0f656ce420e91830f7` | 455 | 233.889229 | 253.740086 | 0 |
| pal | unlooped | band_limited_box4 | 61,740 | `c52f631a9f1c4542af8aa39542f0f4600927e0dee1b0b67971c55181ce8957d9` | 455 | 233.810706 | 253.405895 | 0 |
| pal | looped | trace | 61,740 | `258ec2cd611c662724735a3396fda7c47d11994a0f011471873e3a2c5f1dbd5d` | 443 | 245.834678 | 264.650741 | 0 |
| pal | looped | band_limited_box4 | 61,740 | `9a4ccb67d5048fa469e77659073bb6e1cc6d6a1ea2521225499c79cf9ed3e042` | 443 | 245.797052 | 264.460156 | 0 |

Additional COMP-1 v1 unlooped 44.1 kHz rows:

| Case | Loop | Mode | Frames | PCM SHA-256 | Max Δ | Mean abs Δ | RMS Δ | Over 456 |
|---|---|---|---|---|---|---|---|---|
| v1_ntsc | unlooped | trace | 64,064 | `77d2f65c52be79d0645a5aa85de1179608c299a4fee6fd45c4b842352cde42c5` | 387 | 142.282124 | 166.061366 | 0 |
| v1_ntsc | unlooped | band_limited_box4 | 64,064 | `860add10e40206f2ce78caebc31ecdbc7ac2cab801186430f794cc0c9aa2f8ed` | 387 | 140.865291 | 164.592320 | 0 |
| v1_pal | unlooped | trace | 68,964 | `2e9d80df0b45882e504e589f7157e28521546b06fcc923ab8c7e02c7ee9f60d4` | 387 | 140.234934 | 163.496303 | 0 |
| v1_pal | unlooped | band_limited_box4 | 68,964 | `e04671d1830f5e29a7dd6d001d5971f7dd64a3726680aafb91f8004fa5b9a77d` | 387 | 138.908126 | 162.125487 | 0 |

Total compared frames across compiled + COMP-1 v1: 718,816 (452,760 compiled
+ 266,056 v1); global max absolute delta 455 <= 456, zero frames over bound.

## 8. Independent host-audio PCM / filter reference

### Configuration and exact rendering path

For each compiled and COMP-1 v1 case and output rate `44100`/`48000` (unlooped
full timeline only), the tool constructs a comparison `Apu` with explicit
nonzero `sample-buffer` capacity (compiled NTSC 1,044,050 for 1,044,034
expected get-cycle samples through 2,088,068 cycles; compiled PAL 1,163,840 for
1,163,824 samples through 2,327,649 cycles; v1 NTSC 1,300,016 / 1,300,024 and
v1 PAL 1,300,016 / 1,300,018 for 1,300,000 / 1,300,008 / 1,300,000 / 1,300,002
expected get-cycle samples through the per-rate production frame targets),
drives it through the unlooped timeline with the same event order and
synchronous DMC service to the last production frame target cycle, asserts
`apu.samples_dropped()==0`, wraps it in
`rsemu_dev_nes::apu::audio::NesAudio` as `rsemu_core::host::audio::AudioSource`,
and builds `AudioStream::new(Box::new(NesAudio::new(Arc<Apu>)), out_rate,
SampleFormat::S16)` with raised queue limit (`production_frames + 4096`, min
96,001). One `stream.pull()` drains all buffered APU samples after the drive;
raw `AudioBuffer::bytes()` (mono S16 little-endian) is used for extraction and
hashing (cross-checked against `sample(frame,0)` for every frame); asserts zero
stream/APU drops and `produced == pulled == buffer.frames`.

- Source rate: exactly CPU clock/2 = `9843750/11` Hz NTSC, `53203425/64` Hz PAL
  (rational, reduced from the board master crystal; monotonic 1 sample per APU
  get cycle).
- Declared source info: mono, preferred format `s16`, output stage poles in
  order `[high-pass 90 Hz, high-pass 440 Hz, low-pass 14000 Hz]`, implemented
  by rsemu as first-order backward-difference f32 sections at the APU rate.
- `NesAudio` centering: `(q16 - 32768) as i16` (silence is `-32768` before the
  90 Hz high-pass transient; large standing offset removed by HP). This is a
  ~2x signed range/scale versus ChipComposer canonical `0..32767` silence 0.
- Box decimator: exact integer accumulator with `period = source rate_num`,
  `step = out_rate * rate_den`, `phase_initial = 0`; first emission after
  `ceil(period/step)` APU input samples (NTSC 44.1 kHz: 21, 48 kHz: 19; PAL
  44.1 kHz: 19, 48 kHz: 18); variable-width integer box averages of complete
  input samples (no fractional weighting), holds last value if an output window
  has no input, and **does not flush the trailing partial window**. For the
  four pinned compiled results host PCM frames are `production_frames - 1`
  (51,449/55,999/61,739/67,199); v1 fills zero or one trailing window as
  listed above. Counts are recorded explicitly per result; production
  comparison uses that prefix.

| Case | Rate | Production frames | Host frames | Expected get samples | Capacity | Host PCM SHA-256 |
|---|---|---|---|---|---|---|
| ntsc | 44100 | 51,450 | 51,449 | 1,044,034 | 1,044,050 | `c3ecb15ca9b09a4ac889b4a58fec998a1dad17574f108f43990a8527bb8c0625` |
| ntsc | 48000 | 56,000 | 55,999 | 1,044,034 | 1,044,050 | `dc2190d4e4d51372cd3f616cf34a3b116f8765cc6f0ebdab13bb5d9a17e49b00` |
| pal | 44100 | 61,740 | 61,739 | 1,163,824 | 1,163,840 | `385f1a8f59c4b64e2c0556ead3cf2e5fad5aadaef42959ff0f42085e54ce66f5` |
| pal | 48000 | 67,200 | 67,199 | 1,163,824 | 1,163,840 | `cb90dc27dec44c7931b78a821ee8590818ab55c8603269950194319520048758` |

COMP-1 v1 host references:

| Case | Rate | Production frames | Host frames | Expected get samples | Capacity | Host PCM SHA-256 |
|---|---|---|---|---|---|---|
| v1_ntsc | 44100 | 64,064 | 64,064 | 1,300,000 | 1,300,016 | `8728e462f69a105285265ef497677cba7df725d4da4b8062216696b07177adc4` |
| v1_ntsc | 48000 | 69,730 | 69,729 | 1,300,008 | 1,300,024 | `5a554a11617bea2a633b29db0edfc9a6e27b7da47155ee690a12393df04429ea` |
| v1_pal | 44100 | 68,964 | 68,963 | 1,300,000 | 1,300,016 | `83bbbcae9d7eab54b4c798d0562a2ca6f08884c2070c97d0045e1c8821f68ad1` |
| v1_pal | 48000 | 75,063 | 75,062 | 1,300,002 | 1,300,018 | `e307a42ed2bc5f099646a137af16ae6828765d2694e82e4731811c0108b66fdd` |

### Comparison preprocessing and metrics (root comparator)

Both production (`render_offline` Trace and provisional `BandLimitedBox4` over
the production frames covering duration) and rsemu host PCM are compared over
the equal prefix (production frames 0..host_frames). Documented deterministic
analysis preprocessing:

1. Skip initial filter/DC transient warm-up: first 1,024 output frames
   (~23.2 ms at 44.1 kHz, ~21.3 ms at 48 kHz; exceeds the 90 Hz pole settling
   time). Analysis window is the next 32,768 frames; segment for FFT includes
   1,024 frames of margin on both sides (zero-phase FFT brick wall band-pass
   400–2500 Hz applied identically to both signals, FFT size 65,536) so the
   analysis focuses on a common mid-band where both renderers preserve the
   same musical signal. Raw/high-frequency filter differences remain part of
   the documented different-renderer limitation.
2. Search alignment lag in ±32 frames by normalized Pearson correlation over
   the 32,768-frame analysis window; require `|best_lag| <= 8` (baseline 2–3).
3. At best lag, remove per-signal mean DC over the aligned overlap (32,764–32,766
   frames) and compute:
   - normalized waveform correlation;
   - RMS-envelope correlation over consecutive 256-frame windows;
   - coarse spectral-band energy cosine and max absolute band-fraction delta
     using a Hann-windowed FFT (first power-of-two <= overlap, 16,384 samples)
     with bands `[400,600,850,1150,1500,1900,2500]` Hz;
   - RMS relative error and peak relative error in canonical i16 units after
     DC removal (expected amplitude denominator).

### Controlled baseline and negative-control evidence

Compiled-composition thresholds below are fixture-specific, derived from the
controlled baseline and negative controls (not arbitrary and not bit-identical
PCM):

| Threshold | Value | Baseline margin | Nearest negative control evidence |
|---|---|---|---|
| `|best_lag|` | ≤ 8 frames | baseline lags 2–3 | bounded search ±32; delayed shifts fail |
| waveform correlation | ≥ 0.80 | baseline min 0.853674 (margin 0.0537) | time-shift max 0.162769; cross-region max 0.150945; reversed max 0.087487 |
| RMS-envelope correlation | ≥ 0.97 | baseline min 0.993328 (margin 0.0233) | time-shift max 0.862465; cross-region max 0.132244; reversed max 0.093082 |
| spectral-band cosine | ≥ 0.95 | baseline min 0.971715 (margin 0.0217) | reversed max 0.817672; cross-region max 0.940638; time-shift max 0.980520 (not sole discriminator; detected by waveform/envelope) |
| max band-fraction delta | ≤ 0.16 | baseline max 0.133133 (margin 0.0269) | baseline margin; used with cosine |
| RMS relative error | ≤ 0.45 | baseline max 0.395776 (margin 0.0542) | amplitude-half min 0.696416 |
| peak relative error | ≤ 0.50 | baseline max 0.430543 (margin 0.0695) | amplitude-half min 0.700875 |

**COMP-1 v1 fixture-specific envelope threshold (documented deviation):** the
compiled-composition thresholds above are unchanged. Applying the same
documented metrics/preprocessing to the unchanged v1 fixture yields baseline
RMS-envelope correlations 0.947382–0.969254 (minimum `v1_pal 48000 trace`), so
the compiled 0.97 envelope threshold cannot be met by v1; rather than weaken
the compiled threshold or alter preprocessing, the root comparator applies a
separately justified v1 threshold **≥ 0.92** for RMS-envelope correlation
only. This keeps a comparable margin (0.027 above baseline minimum) and every
v1 negative control is far below it: nearest max envelope correlation 0.668682
(`v1_pal 48000 trace time_shift_256`), cross-region ≤0.498361, reversed
≤-0.152309, silence 0. All other v1 thresholds remain the same compiled values
(and all pass: min waveform correlation 0.828803, min spectral cosine
0.980523, max band delta 0.058901, max RMS error 0.409932, max peak error
0.493124). All five negative controls run for both Trace and BandLimitedBox4
for each v1 case/rate and all fail.

The baseline's inherent ~0.39 RMS / ~0.42 peak relative differences arise from
the documented different renderer gain/centering/analog-pole/box behavior; the
thresholds sit above worst baseline with narrow margins (tighter than the
first-pass values) and below the half-gain negative control, so a regression
moving baseline correlation from 0.85 toward 0.72 or RMS error toward 0.54
fails. RMS-envelope and correlation thresholds reject silence, cross-region,
reversed and beyond-bound time-shift controls.

#### Baseline measured values (production mode vs rsemu host reference)

| Case | Rate | Production mode | Lag | Corr | Env corr | Spectral cos | Max band Δ | RMS err | Peak err |
|---|---|---|---|---|---|---|---|---|---|
| ntsc | 44100 | trace | 2 | 0.853674 | 0.993983 | 0.975229 | 0.116863 | 0.393322 | 0.416191 |
| ntsc | 44100 | band_limited_box4 | 3 | 0.854994 | 0.994084 | 0.972036 | 0.124181 | 0.394001 | 0.397504 |
| ntsc | 48000 | trace | 3 | 0.853910 | 0.993469 | 0.972215 | 0.125049 | 0.393930 | 0.430543 |
| ntsc | 48000 | band_limited_box4 | 3 | 0.857352 | 0.993328 | 0.971715 | 0.127875 | 0.395776 | 0.406305 |
| pal | 44100 | trace | 3 | 0.863121 | 0.994120 | 0.977204 | 0.128550 | 0.393344 | 0.417469 |
| pal | 44100 | band_limited_box4 | 3 | 0.866031 | 0.994348 | 0.976758 | 0.130196 | 0.394150 | 0.415135 |
| pal | 48000 | trace | 3 | 0.866967 | 0.993922 | 0.976479 | 0.130098 | 0.392828 | 0.401751 |
| pal | 48000 | band_limited_box4 | 3 | 0.868383 | 0.993764 | 0.975372 | 0.133133 | 0.395544 | 0.414543 |

#### Negative-control measured values (all fail thresholds overall)

| Case | Rate | Control | Corr | Env corr | Spectral cos | RMS err | Peak err |
|---|---|---|---|---|---|---|---|
| ntsc | 44100 | silence | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| ntsc | 44100 | time_shift_256 | 0.094300 | 0.862465 | 0.975374 | 0.387611 | 0.415985 |
| ntsc | 44100 | amplitude_half | 0.853674 | 0.993985 | 0.975228 | 0.696670 | 0.708094 |
| ntsc | 44100 | cross_region_pal | 0.136692 | 0.122451 | 0.994029 | 0.396777 | 0.382791 |
| ntsc | 44100 | reversed_render | 0.087487 | 0.093082 | 0.803176 | 0.432152 | 0.529533 |
| ntsc | 48000 | silence | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| ntsc | 48000 | time_shift_256 | 0.157616 | 0.830610 | 0.973213 | 0.388317 | 0.430426 |
| ntsc | 48000 | amplitude_half | 0.853911 | 0.993470 | 0.972214 | 0.696974 | 0.715270 |
| ntsc | 48000 | cross_region_pal | 0.150945 | 0.079184 | 0.990073 | 0.396403 | 0.401796 |
| ntsc | 48000 | reversed_render | 0.083576 | 0.076783 | 0.764644 | 0.450917 | 0.532346 |
| pal | 44100 | silence | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| pal | 44100 | time_shift_256 | 0.162769 | 0.844805 | 0.978949 | 0.386045 | 0.418318 |
| pal | 44100 | amplitude_half | 0.863115 | 0.994116 | 0.977205 | 0.696673 | 0.708731 |
| pal | 44100 | cross_region_ntsc | 0.134086 | 0.132244 | 0.940638 | 0.389791 | 0.448985 |
| pal | 44100 | reversed_render | 0.017075 | 0.073178 | 0.804979 | 0.448246 | 0.478459 |
| pal | 48000 | silence | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| pal | 48000 | time_shift_256 | 0.151673 | 0.845891 | 0.980520 | 0.389752 | 0.401717 |
| pal | 48000 | amplitude_half | 0.866960 | 0.993919 | 0.976482 | 0.696416 | 0.700875 |
| pal | 48000 | cross_region_ntsc | 0.145285 | 0.099829 | 0.949742 | 0.390323 | 0.430497 |
| pal | 48000 | reversed_render | 0.013360 | -0.001748 | 0.817672 | 0.462897 | 0.472451 |

#### COMP-1 v1 baseline measured values

| Case | Rate | Production mode | Lag | Corr | Env corr | Spectral cos | Max band Δ | RMS err | Peak err |
|---|---|---|---|---|---|---|---|---|---|
| v1_ntsc | 44100 | trace | 1 | 0.849216 | 0.952061 | 0.984876 | 0.054855 | 0.406246 | 0.472980 |
| v1_ntsc | 44100 | band_limited_box4 | 2 | 0.857063 | 0.959443 | 0.982372 | 0.057308 | 0.409932 | 0.492030 |
| v1_ntsc | 48000 | trace | 2 | 0.844869 | 0.964248 | 0.983807 | 0.054335 | 0.401851 | 0.477424 |
| v1_ntsc | 48000 | band_limited_box4 | 2 | 0.852884 | 0.969254 | 0.980523 | 0.058901 | 0.406497 | 0.493124 |
| v1_pal | 44100 | trace | 1 | 0.828803 | 0.948439 | 0.984659 | 0.056484 | 0.393211 | 0.458373 |
| v1_pal | 44100 | band_limited_box4 | 2 | 0.839164 | 0.955831 | 0.984790 | 0.055084 | 0.399073 | 0.464619 |
| v1_pal | 48000 | trace | 2 | 0.830146 | 0.947382 | 0.985004 | 0.056856 | 0.391960 | 0.477928 |
| v1_pal | 48000 | band_limited_box4 | 2 | 0.835441 | 0.952799 | 0.984129 | 0.056087 | 0.396950 | 0.458583 |

#### COMP-1 v1 negative-control measured ranges (all fail thresholds)

| Production mode | Control | n | Corr range | Max env corr | Min spectral cos | Min RMS err | Peak err range |
|---|---|---|---|---|---|---|---|
| trace | silence | 4 | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| trace | time_shift_256 | 4 | 0.230502–0.274771 | 0.668682 | 0.979832 | 0.390004 | 0.458686–0.476928 |
| trace | amplitude_half | 4 | 0.828803–0.849216 | 0.964249 | 0.983808 | 0.695982 | 0.729199–0.738975 |
| trace | cross_region_pal | 2 | 0.051877–0.057912 | 0.430849 | 0.897207 | 0.391034 | 0.463878–0.472302 |
| trace | cross_region_ntsc | 2 | 0.026642–0.028567 | 0.498361 | 0.877906 | 0.402853 | 0.467470–0.482929 |
| trace | reversed_render | 4 | 0.026217–0.052104 | -0.152309 | 0.708162 | 0.324114 | 0.369020–0.375413 |
| band_limited_box4 | silence | 4 | 0.000000 | 0.000000 | 0.000000 | 1.000000 | 1.000000 |
| band_limited_box4 | time_shift_256 | 4 | 0.230614–0.275419 | 0.663212 | 0.976130 | 0.395013 | 0.457549–0.492724 |
| band_limited_box4 | amplitude_half | 4 | 0.835441–0.857064 | 0.969253 | 0.980525 | 0.698476 | 0.729302–0.746556 |
| band_limited_box4 | cross_region_pal | 2 | 0.053192–0.056799 | 0.436580 | 0.896678 | 0.395741 | 0.483249–0.488155 |
| band_limited_box4 | cross_region_ntsc | 2 | 0.026167–0.030856 | 0.483317 | 0.876703 | 0.407754 | 0.463773–0.473613 |
| band_limited_box4 | reversed_render | 4 | 0.026417–0.054203 | -0.152655 | 0.706704 | 0.325768 | 0.370185–0.377104 |

**Classification:** different-renderer filtered PCM metric/tolerance
comparison only; not bit-identical PCM, not independent validation of
ChipComposer's filter, not validation of ChipComposer's reset policy and not
analog/hardware truth. `BandLimitedBox4` remains provisional; its measured
baseline is reported honestly and passes the same waveform/spectral/band/RMS/
peak thresholds, with the separately documented COMP-1 v1 envelope threshold
(0.92 vs compiled 0.97).

## 9. Reproduction commands and verification evidence

Run from repository root (system rustc/cargo 1.101.0 was used; pinned 1.100.1
is unavailable in this environment, so this is not a pinned-toolchain claim):

```sh
cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- \
  generate verification/m2-c5/fixtures/c5_reference_input_v1.json \
  verification/m2-c5/expected/c5_reference_v1.output.json

cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- \
  check verification/m2-c5/fixtures/c5_reference_input_v1.json \
  verification/m2-c5/expected/c5_reference_v1.output.json

cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- \
  generate-comp1 verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json \
  verification/m2-c5/expected/c5_reference_v1_comp1.output.json

cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- \
  check-comp1 verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json \
  verification/m2-c5/expected/c5_reference_v1_comp1.output.json

cargo test --manifest-path verification/m2-c5/Cargo.toml --locked

cargo fmt --manifest-path verification/m2-c5/Cargo.toml -- --check
cargo clippy --manifest-path verification/m2-c5/Cargo.toml --all-targets --locked -- -D warnings

cargo test -p nes-engine --locked --test m2_criterion5_composition_coverage -- --nocapture
cargo test -p nes-engine --locked --test m2_criterion5_reference -- --nocapture
cargo fmt --all -- --check
cargo clippy -p nes-engine --all-targets --locked -- -D warnings

sha256sum verification/m2-c5/Cargo.lock \
  verification/m2-c5/fixtures/c5_reference_input_v1.json \
  verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json \
  verification/m2-c5/fixtures/c5_composition_ntsc.json \
  verification/m2-c5/fixtures/c5_composition_pal.json \
  verification/m2-c5/expected/c5_reference_v1.output.json \
  verification/m2-c5/expected/c5_reference_v1_comp1.output.json \
  verification/m2-c5/assets/samples/60/source.wav \
  verification/m2-c5/assets/samples/60/ntsc.dmc \
  verification/m2-c5/assets/samples/60/pal.dmc
```

Measured in this implementation session:

- Release `generate`/`check` reproduce the preserved base compiled corpus
  (`fixture_sha256=95ab…`, `output_sha256=3860…`, `result=match`), and
  `generate-comp1`/`check-comp1` reproduce the combined compiled + COMP-1
  corpus (`fixture_sha256=18d1…`, `output_sha256=9ef5…`, `result=match`); the
  regenerated combined expected is byte-identical (`cmp`) to the checked-in
  file.
- Tool tests: **16 passed, 0 failed** (the original eight base-corpus tests
  unchanged plus eight COMP-1 tests covering the extended schema/order/hash/
  loop/DMC/pending-window rejections, manual v1 replay/status-read/open-bus/
  checkpoint determinism, mixed compiled+v1 per-frame/host generation,
  exhaustive mixer bound recomputation, and the checked-in combined expected
  pin/metadata validation).
- Composition coverage: **7 passed, 0 failed** (compiled fixture/reference
  reproduction, all-channel/construct/effect/DMC/pattern-reuse/loop coverage,
  unlooped+looped timing-policy exclusion audits, and COMP-1 unchanged-v1
  fixture/reference-input/production-read reproducibility).
- Root comparator: **8 passed, 0 failed, 1 ignored**
  (`regenerate_c5_reference_input_fixture`; the non-ignored serialization test
  verifies the regenerated combined input fixture bytes equal the checked-in
  `*_comp1` input and pinned hash; the ignored helper was not run to avoid
  rewriting the checked-in fixture). Tests cover strict artifact/schema/metadata/hash
  validation and unchanged original-v1 fixture matching, source recompilation
  equality, compiled exact digital/loop reset/fetch/dense comparisons, COMP-1
  unchanged-v1 exact digital/status-read/fetch/order/collision comparisons,
  per-frame ≤456 bound for compiled + v1, host metrics and per-mode v1 negative
  controls, frame/timer collision audits, root exhaustive C2-D4 mixer metric
  recomputation, and regeneration helper serialization.
- Full workspace verification on the implementation tree:
  `cargo fmt --all -- --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo test --workspace --locked --no-fail-fast` → **416 passed, 0 failed,
  6 ignored** (the ignored tests are the two composition-regeneration helpers,
  one domain golden-regeneration helper, the C5 combined reference-input
  regeneration helper, and two host-dependent hardware tests).
- Artifact sizes: the preserved base expected output is 7,518,937 bytes
  (~7.17 MiB); the combined expected output is 15,786,059 bytes (~15.06 MiB)
  including compact hex-encoded per-frame and host-audio PCM, dense
  channel-output/status checkpoints, full primary checkpoints, COMP-1 v1 cases
  and exhaustive mixer tables/metrics (still far below the earlier 34.5 MB
  snapshot).
- Root exhaustive mixer recomputation: all 8,388,608 combinations recomputed
  with production `nes_apu::mix_channels` + stored rsemu tables; all 11 stored
  metrics and bounds match exactly (`max_abs_delta=456`, correlation
  999,584,678 ppb; ~0.6–0.7 s debug).

Tool and root tests are test-only evidence; `cargo fmt --check`, clippy and
workspace verification results are reported in the implementation response and
must be reproduced for final review. No M2/C5 PASS or acceptance claim is made.

## 10. Explicit limitations

1. Independent digital oracle scope only: base APU NTSC/PAL, DMC APU-side
   reader/output behavior, frame/status, quantitative mixer, shared-schedule
   per-frame combined mixer and different-renderer host PCM metrics. No CPU/DMA
   stalls, bus/OAM arbitration, game-cycle timing, expansion audio, Dendy,
   early 2A03 noise variants, or physical reset conformance.
2. Shared reset/service/order/loop policies are declared comparison inputs
   aligned with C2-D3; exact agreement validates rsemu under those boundaries,
   not ChipComposer's policies against hardware.
3. Mixed/dense digital checkpoints are not a per-cycle trace of every
   intermediate cycle; dense coverage bounds maximum gap to 512 cycles and
   includes all operation cycles, v1 observations/coincidence cycles and
   duration, storing exact channel outputs/status while full `StateSnapshot` is
   checked at primary checkpoints (compiled: operation cycles, configured
   stride, reset/final, looped set; v1: operation cycles ≥4, post-pending-window
   observations, all four NTSC coincidence cycles, stride, declared end). The
   checked-in counts and max gap (512) are recorded; all five channels show
   nonzero transitions across checkpoints.
4. `$4017` pending-window timing and frame-clock/timer ordering remain retained
   hardware-policy exclusions. Both corpora are guarded/audited collision-free
   for `$4011`/DMC clocks; the unchanged COMP-1 v1 fixture has four conservative
   NTSC frame/triangle-timer coincidences that are exact-checkpointed and shown
   non-divergent for this schedule, which does not prove general hardware
   timing. v1 `cycle0_setup` at cycle 0 cannot be an exact cross-model
   full-state checkpoint under the retained `$4017` pending-window policy and is
   metadata only; its operations are still replayed unchanged.
5. Mixer cross-formula bounds are quantitative/diagnostic (max 456 canonical
   units), not exact equality; per-frame combined arrays share the 456 bound.
6. Host PCM is a different-renderer metric comparison with documented
   preprocessing/warmup/band-pass and fixture-specific tolerances. It is not
   bit-identical PCM, not analog/filter truth, and does not validate
   ChipComposer's filter; `BandLimitedBox4` remains provisional. The host
   reference withholds zero or one trailing partial resampler window depending
   on exact rational fill; each result's frame count/difference is recorded and
   the compiled 0.97 envelope threshold is unchanged while COMP-1 v1 uses a
   separately justified 0.92 envelope threshold (baseline min 0.947382, v1
   negative max 0.668682).
7. The runtime-generated `nes.apu` v4 payload is not checked in; any rsemu pin
   change requires revalidating layout offsets/markers and regenerating expected
   output with the tool.
8. The independent reference consumes operations compiled by the production
   compiler from the source composition fixture; it validates independent rsemu
   channel/frame/DMC/mixer/host-renderer behavior under that exact compiled
   schedule, not domain→compiled-op compiler semantics, effect interpretation,
   or source mutation behavior. Root recompilation equality proves production
   reproduces the pinned compiled input, not that the compiler semantics were
   independently validated.
9. The derived M3-strict compiled C5 cases contain 360 register writes and zero
   `$4015` read operations (status is observed via peeks). The COMP-1 unchanged
   v1 cases explicitly include and exactly compare the cycle-2,500,000 `$4015`
   read with `open_bus=0x20` (returned value 0x20 in both regions), preserving
   every operation/order. Full `$4015` read-clear side-effect/race coverage
   still extends beyond this corpus via the C2 base-APU reference corpus; the
   v1 read is an exact read-return/open-bus comparison, not a dedicated race
   suite.
10. Looped digital full-state checkpoints are a small deterministic set (6 per
    region); the full-horizon looped combined-mixer evidence is the separate
    per-frame quantitative ≤456 comparison, and independent host-audio PCM
    filter metrics are unlooped-full-timeline only. Looped behavior is not
    claimed as independent looped PCM/filter validation.
11. Host-audio metrics use a finite band-passed analysis window (central 32,768
    frames after a 1,024-frame warm-up inside the required 34,848-frame prefix),
    not the entire production/rendered stream; full PCM bytes are explicitly
    pinned/checked separately, and the tail beyond the metric window is covered
    by full-frame quantitative mixer and digital checkpoints rather than filter
    metrics.
12. Expected host-audio bytes depend on rsemu's `f32` host filter/resampler
    output, and the root comparison metrics use `f64` FFT/sqrt arithmetic;
    byte/metric reproducibility is demonstrated on this Linux/x86-64 system
    toolchain (`rustc/cargo 1.101.0`, repository pin `1.100.1` unavailable, no
    `rustup`) only. Cross-platform/cross-compiler floating-point bit identity
    is not claimed.
13. Baseline host metric values are printed by the comparator and recorded in
    the README; thresholds are pinned with narrow margins against those
    baselines and negative controls, but the exact baseline metric values are
    not stored as separate expected fields and cross-platform floating-point
    variation is not claimed.
14. `rsemu-cpu-mos6502` is an optional lockfile entry that is not enabled or
    built; no CPU model or CPU timing validation is performed.
15. The preserved base C5 corpus (`c5_reference_input_v1.json` /
    `c5_reference_v1.output.json`) remains byte-identical to its original
    compiled-only evidence because the owner composition-coverage test pins
    its input hash. The combined C5 corpus
    (`c5_reference_input_v1_comp1.json` /
    `c5_reference_v1_comp1.output.json`) contains both the derived M3-strict
    composition (with the documented limited changes: metadata text,
    `ticks_per_row` `[3,2]`, triangle row-8 MIDI `53→54`, PAL/NTSC hardware
    model and small synthetic DMC assets) and the owner-approved COMP-1
    unchanged original `m2_representative_composition_v1` fixture with its 110
    operations/read/DMC image. Neither the derived fixture nor unchanged v1
    fixture is retimed or projected; v1's own local goldens are not used as
    expected.
