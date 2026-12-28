# M2 Criterion 5 — Independent QA Verification Report

> **Remediation addendum (2026-12-26):** §1–§9 below are the preserved
> historical **NOT MET** report for the initial derived-M3-only submission.
> Following owner-authorized remediation adding the unchanged COMP-1 v1 corpus
> and root-side exhaustive mixer recomputation, §10 and its sub-sections record
> the independent reassessment and **final verdict: Criterion 5 PASS** (subject
> to the explicit governance limits in §10.9).

- **Date:** 2026-12-26
- **Scope:** Independent QA for **M2 Criterion 5 only**
  (`Representative composition render matches established reference under
  documented digital/filter comparison`) plus the recorded owner requirements
  **COMP-1 / COMP-2 / COMP-3** (and the C2-D1–D8 policies reused by the tool),
  for HEAD
  `1482db1403c83cf330adfea7d4318e7aa56102f67aa74c8b9c6004bfab8a8b97` with the
  uncommitted/untracked C5 files:
  - `verification/m2-c5/` (standalone nested workspace, fixtures, assets,
    expected output, README, source/tests, ignored `target/`),
  - `crates/nes-engine/tests/m2_criterion5_composition_coverage.rs`,
  - `crates/nes-engine/tests/m2_criterion5_reference.rs`.
- **Independence:** I am the QA/verification session. I did not implement,
  modify, fix, or stage any implementation, test, fixture, expected output,
  README, manifest, lockfile, or pre-existing documentation. I only ran
  commands, inspected code/specifications, used temporary copies under
  `/tmp/opencode/` for mutation/regeneration checks, and wrote this report plus
  my own raw logs under `verification/m2-c5/qa_logs/`. The repository was left
  with no tracked changes (`git diff --stat` empty) and only the pre-existing
  C5 untracked files plus my logs/report. I did not author any C5 work.
- **Toolchain:** system `rustc 1.101.0 (4fe83d837 2026-12-22) (Arch Linux rust
  1:1.101.0-1)` / `cargo 1.101.0 (6b5fa4792 2026-12-16)`; `rustup` unavailable;
  repository pins `rust-toolchain.toml` channel `1.100.1`. **Pinned-toolchain
  behavior was not verified and is not claimed.**
- **Independent QA verdict (explicit):** **Criterion 5 NOT MET** — see §6–§9.
  All requested technical reproductions and analyses pass on the submitted
  **derived M3-strict fixture**, and the different-renderer PCM metric
  comparison satisfies COMP-3 under `docs/12` §4.3 category 3 with documented
  limits. However, the submitted evidence does **not** implement the recorded
  owner **COMP-1 Exact v1 input** decision (unchanged
  `m2_representative_composition_v1` composition fixture, 110 operations
  including the cycle-2,500,000 `$4015` read/open-bus operation) and no owner
  decision in the repository authorizes substituting the derived M3-strict
  fixture or the new C5 tool. That is an unresolved owner/contract scope
  blocker, not a technical failure of the submitted derived-fixture evidence.
  This report does not accept M2 overall, resolve ADR-006/Phase 0, or approve
  M3/M4; M2 closure remains a separate owner decision.

## 1. Source and specification documents reviewed

- `AGENTS.md`; `docs/README.md`; `docs/12-testing-strategy.md` §4.1–§4.3
  (especially §4.3 category 3 different-emulator comparison), §9–§10;
  `docs/13-development-roadmap.md` Phase 2/M2 acceptance and closure notes;
  `docs/01-hardware-research.md` §§11–12; `docs/09-audio-engine-specification.md`
  §6; `docs/04-non-functional-requirements.md` §3 determinism;
  `docs/17-architecture-decision-records.md` ADR-006/ADR-012/ADR-016.
- `docs/implementation/milestone-2-owner-decisions.md` (COMP-1/2/3, §3
  prohibitions/status, C2-D1–D8); `docs/review/m2-owner-decision-package.md`
  §3 Criterion 5 evidence inventory and required layers;
  `docs/implementation/milestone-2-independent-reference-feasibility.md`;
  `docs/implementation/milestone-2-criterion-2-implementation-and-evidence.md`;
  `docs/implementation/milestone-2-criterion-4-implementation-and-evidence.md`;
  `docs/implementation/milestone-2-criterion-4-independent-qa.md`.
- New C5 implementation and evidence: `verification/m2-c5/{Cargo.toml,Cargo.lock,.gitignore,README.md}`,
  `src/{lib.rs,main.rs,tests.rs}`, `fixtures/*`, `assets/samples/60/*`,
  `expected/c5_reference_v1.output.json`;
  `crates/nes-engine/tests/{m2_criterion5_composition_coverage.rs,m2_criterion5_reference.rs}`.

## 2. Working-tree, dependency, provenance, and artifact integrity

### 2.1 Working-tree and dependency boundary

- QA start/end `git status --short`:
  `?? crates/nes-engine/tests/m2_criterion5_composition_coverage.rs`,
  `?? crates/nes-engine/tests/m2_criterion5_reference.rs`,
  `?? verification/m2-c5/` (the directory includes my `qa_logs/` and this
  report). `git diff --stat` was empty; `git ls-files verification` shows no
  tracked C5 files. No tracked production/API/manifest/Cargo.lock/C1–C4 changes.
- Root `Cargo.lock` SHA-256
  `fe2d557bc1337e382b60c44be71fe624805467303c61af079a2d36b987f557dc`
  and `Cargo.toml`
  `9451b19c2509abb7ee26d10e76a348b2203f1e1f5878205f6319f244efe76c57`
  are unchanged from prior C4 evidence; root `Cargo.lock` contains no `rsemu`
  entry and `cargo tree --workspace --locked` has no `rsemu`; root comparator
  has no rsemu dependency (only text fields in its own schema structs).
- `verification/m2-c5/Cargo.toml` is a standalone nested `[workspace]` with
  pinned dependencies only: `hex =0.4.3`, `rsemu-core =0.2.3` (features
  `std`), `rsemu-dev-nes =0.2.2` (features `std`,`dev-nes`), `serde =1.0.230`,
  `serde_json =1.0.154`, `sha2 =0.11.3`; `[lints.rust] unsafe_code = "forbid"`
  and `#![forbid(unsafe_code)]` in `src/lib.rs`.
- `cargo tree --manifest-path verification/m2-c5/Cargo.toml --locked` shows
  only the pinned graph (`rsemu-dev-nes 0.2.2` → `rsemu-core 0.2.3`; serde/
  serde_json/sha2/hex and their transitive crates). `rsemu-cpu-mos6502 0.2.3`
  exists only as an optional lockfile entry and is not enabled or built.
- `verification/m2-c5/Cargo.lock` SHA-256
  `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d`,
  25 registry-only sources (no git source), byte-identical to
  `verification/m2-rsemu-base-apu/Cargo.lock` after substituting the root
  package name.
- No vendored third-party source/crate/license files under
  `verification/m2-c5`; no `unsafe` occurrence beyond `forbid`; no GPL
  package/source adoption found in the tool graph. `cargo metadata` reports:
  `rsemu-core 0.2.3` MIT, `rsemu-dev-nes 0.2.2` MIT,
  `rsemu-cpu-mos6502 0.2.3` MIT, all `registry+https://github.com/rust-lang/crates.io-index`.
- `verification/m2-c5/.gitignore` is `/target`; `git check-ignore -v
  verification/m2-c5/target` confirms `verification/m2-c5/.gitignore:1:/target`.
- `verification/m2-c5/target` is generated build output only; no source or
  evidence mutation occurred under the repository. Temporary mutation copies
  were under `/tmp/opencode/` and were not staged/committed.

### 2.2 Independently recomputed artifact hashes/sizes

| Artifact | QA SHA-256 | Size |
|---|---|---:|
| `verification/m2-c5/Cargo.lock` | `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d` | 5,770 |
| `fixtures/c5_reference_input_v1.json` | `95ab28cdc68cc7df42a87293a5dfcc3dfd66219664f3ffb80fb815ddec7e96ed` | 95,380 |
| `fixtures/c5_composition_ntsc.json` | `e4e68c2f099d765209ef985a76a67250a2ffe06251f93778908e8323503b292b` | 15,293 |
| `fixtures/c5_composition_pal.json` | `6421d32509afbf6d8d18825ea281dc0601783585cce0a6d98858cfa70e3bea40` | 15,293 |
| `assets/samples/60/source.wav` | `b3a8bdfcb922b1f7c24457761920f1da6a12079d719d2b740603fd9f8430914e` (`0x55`) | 17 |
| `assets/samples/60/ntsc.dmc` | `8bc2f9347debccbc6296d74931951820dd222e4409283905bbab256206d01a5e` (`0xAA`) | 17 |
| `assets/samples/60/pal.dmc` | `33d2db65b1fa78e26f4e4e50465a7331dfac9f41b3b45202a71b059d5ac70538` (`0xBB`) | 33 |
| `expected/c5_reference_v1.output.json` | `3860e9ab7c82d12c245c3a899d6580905d21d17f9fe2370a8d63ec2fb8df4438` | 7,518,937 |

All values match `verification/m2-c5/README.md` §2–§3 and the root/tool test
constants (`INPUT_SHA256`, `EXPECTED_SHA256`, `SOURCE_*_SHA256`,
`ASSET_*_SHA256`, `TOOL_LOCK_SHA256`, tool `R_SEMU_*` pins,
`TOOL_LOCKFILE_SHA256`). rsemu provenance in owner/C2 docs, README, tool
source constants, tool metadata, and lockfile is consistent:
`rsemu-dev-nes 0.2.2` checksum
`14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf`,
commit `f93443a9a9f0514a8023c0f27938120e2af23349`; `rsemu-core 0.2.3`
checksum `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c`,
commit `99e1469cc66d76f4ad72d25d65e1284f890a2248`; both MIT. Commit identifiers
were cross-checked against repository records/metadata, not fetched from
upstream over the network.

### 2.3 Source fixture derivation and compiler reproduction

Independent structural diff of `crates/nes-engine/tests/fixtures/m3/strict_project.json`
against `verification/m2-c5/fixtures/c5_composition_ntsc.json` found **only**
the documented changes:

- `metadata.title`: `All Entities` → `C5 Representative Composition`;
- `metadata.comments`: `golden fixture` → the documented C5 comment text;
- `songs[0].timing.ticks_per_row` (song id 2): `[6, 4, 5]` → `[3, 2]`;
- `patterns[2].rows[2].note.value.midi` (pattern id 6, row 8, legato): `53` → `54`;
- diff C5 NTSC → C5 PAL: only `hardware.model` `rp2a03` → `rp2a07`.

No other differences. The compiled input fixture has 360 write operations per
case (no `$4015` read operations), duration 2,088,068 (NTSC) / 2,327,649 (PAL),
loop ranges `596590..1193181` / `665042..1330085`, DMC memory base `$C000`
17 bytes / `$C040` 33 bytes. The root test
`regeneration_helper_serialization_matches_checked_in_input_bytes` regenerates
this fixture from the two source projects through production `compile_song` +
`TestDriver` v1 profile + `EffectExecutionRegistry::with_provisional_builtins()`
+ checked-in assets and asserts byte equality + pinned hash; I ran it (passed).
The ignored writer `regenerate_c5_reference_input_fixture` was not executed to
avoid rewriting the checked-in input. Root `compile_and_verify_source_cases`
independently recompiles both sources and compares region/hardware/identity/
timeline hashes, diagnostics, every operation/cycle/value, and DMC bytes; it
passed.

**Scope note:** this is the derived M3-strict composition, **not** the owner
COMP-1 unchanged `m2_representative_composition_v1` fixture (see §5/§7).

## 3. Commands actually run (QA, distinct from implementation report)

Raw QA logs are under `verification/m2-c5/qa_logs/` (hashes in §8).

| Command (from repo root) | Result |
|---|---|
| `git status --short`; `git diff --stat`; `git diff --check`; `git ls-files verification` | Only the pre-existing C5 untracked files; no tracked diff; exit 0 |
| `cargo tree --manifest-path verification/m2-c5/Cargo.toml --locked` | PASS; pinned rsemu/hex/serde/serde_json/sha2 graph only; no `rsemu-cpu-mos6502` enabled |
| `cargo tree --workspace --locked` (filtered for rsemu) | No rsemu in root workspace graph |
| `sha256sum verification/m2-c5/Cargo.lock verification/m2-c5/fixtures/*.json verification/m2-c5/expected/c5_reference_v1.output.json verification/m2-c5/assets/samples/60/*` | All hashes match README/tests (table §2.2) |
| `cargo metadata --manifest-path verification/m2-c5/Cargo.toml --locked --format-version 1` (license/source check) | rsemu crates MIT (see §2.1) |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- generate verification/m2-c5/fixtures/c5_reference_input_v1.json /tmp/opencode/qa_c5_expected.json` | Exit 0; `fixture_sha256=95ab…`, `output_sha256=3860…`; `cmp` byte-identical to checked-in expected, 7,518,937 bytes. Repo expected not overwritten. |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- check verification/m2-c5/fixtures/c5_reference_input_v1.json verification/m2-c5/expected/c5_reference_v1.output.json` | Exit 0; `result=match`; input/output hashes as above |
| Negative checks in `/tmp/opencode` (see §3.1) | All rejected as expected (exit 1) |
| `cargo test --manifest-path verification/m2-c5/Cargo.toml --locked` | **8 passed, 0 failed, 0 ignored** (5.71 s) |
| `cargo fmt --manifest-path verification/m2-c5/Cargo.toml -- --check` | Exit 0 |
| `cargo clippy --manifest-path verification/m2-c5/Cargo.toml --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test -p nes-engine --locked --test m2_criterion5_composition_coverage -- --nocapture` | **6 passed, 0 failed** (0.22 s), exit 0 |
| `cargo test -p nes-engine --locked --test m2_criterion5_reference -- --nocapture` | **6 passed, 0 failed, 1 ignored** (`regenerate_c5_reference_input_fixture`, 6.35 s), exit 0 |
| `cargo fmt --all -- --check` | Exit 0 |
| `cargo check --workspace --locked` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | **413 passed, 0 failed, 6 ignored**, exit 0 (clean rebuild after removing temporary mutated artifacts) |
| `/tmp` mutation regression checks (§3.2) | Meaningful failures observed (exit 101) |
| Independent Python exhaustive mixer recomputation (§4.3) | All 11 stored metrics match exactly |
| Independent structural fixture diff / v1 fixture comparison (§2.3, §5) | Matches documented derivation; v1 not used by C5 |

Ignored workspace tests (6): 2 host-dependent `nes-audio-output` hardware
tests, 1 `nes-domain` golden-fixture regeneration helper, 1 C5 reference-input
regeneration helper, 2 composition-fixture regeneration helpers
(v1/v2). They were not run (regeneration/rewrite helpers and host-gated tests
excluded, consistent with prior QA).

### 3.1 Negative checks on tool `check` (all in `/tmp/opencode`, repo untouched)

| Negative input | Result |
|---|---|
| Copy expected, truncate final newline | Exit 1: `output mismatch: expected sha256 abff7587…, generated sha256 3860e9ab…` |
| Copy expected, flip byte at offset 200 | Exit 1: `output mismatch: expected sha256 6d428544…, generated sha256 3860e9ab…` |
| Copy input, increment first op cycle (order broken) | Exit 1: `case ntsc: operations are not in nondecreasing cycle order (op 1 cycle 0 after 7)` |
| Copy input, toggle first write value (`0x40`→`0x41`, order preserved) | Exit 1: `output mismatch: expected sha256 3860e9ab…, generated sha256 70c2c9d3…` |

### 3.2 Regression-sensitivity mutation checks (in `/tmp/opencode/qa_mut_repo`)

Temporary repository copy (`/tmp/opencode/qa_mut_repo`, repo untouched) was
mutated and targeted C5 tests run. A shared `CARGO_TARGET_DIR` was used
temporarily; stale artifacts were subsequently removed with `cargo clean -p
nes-engine -p nes-apu -p nes-hardware -p nes-domain` and the clean root/workspace
suites were re-run from unchanged repository sources (logs `06`, `08`).

| Mutation | Result |
|---|---|
| Production `crates/nes-apu/src/mixer.rs`: `PULSE_COEFFICIENT` `95_880_000` → `97_880_000` (+2%) | `m2_criterion5_reference`: **5 passed, 1 failed** (exit 101). `per_frame_combined_mixer_within_pinned_exhaustive_bound` failed: `case=ntsc loop=unlooped mode=trace rate=44100 max_abs_delta=579 mean_abs_delta=182.426084 rms_abs_delta=226.968535 count_over_bound=196 bound=456`, first diff `(338, 16250, 15767, 483)`. Coverage tests still passed (digital channel state unaffected). |
| Production `crates/nes-apu/src/triangle.rs`: reset held DAC `TRIANGLE_SEQUENCE[0]` (15) → `TRIANGLE_SEQUENCE[1]` (14) | `m2_criterion5_reference`: **5 passed, 1 failed** (exit 101). Digital comparator failed on reset: `case=ntsc unlooped: reset_outputs.triangle: expected=15 observed=14`. |
| Production `crates/nes-engine/src/compiler.rs`: groove index `(ordinal)` → `(ordinal + 1)` | `m2_criterion5_reference`: **1 passed, 5 failed, 1 ignored** (exit 101; regeneration hash, recompilation identity, per-frame, host metrics, collision audit failed). `m2_criterion5_composition_coverage`: **3 passed, 3 failed** (exit 101; expected-write, compile-to-reference, timing-exclusion tests failed). |

These confirm the tests fail on real production-channel/mixer/compiler
regressions, not only on artifact-hash edits.

## 4. Technical assessment of the submitted evidence

### 4.1 Independent reference validity and provenance

- The C5 tool consumes only `fixtures/c5_reference_input_v1.json` (top-level
  keys `cases`, `description`, `fixture_id`, `provenance`, `reference_config`,
  `schema`, `schema_version`; each case has only compiled metadata, operations,
  DMC memory, source path/hash). It contains no production APU/PCM output or
  production-renderer self-golden. Its `generate`/`check` path constructs a
  fresh pinned rsemu `Apu`, replays those operations/DMC memory, and serializes
  rsemu-derived evidence.
- Root comparator has no rsemu crate/dependency and consumes checked-in
  artifacts via production public APIs only (`compile_song`, `Apu`,
  `TimelineContext`, `render_offline`). Production recompilation equality is
  checked separately and passed.
- **What the reference can validate:** independent rsemu channel/frame/DMC
  digital states, status peeks, fetch completions, quantitative mixer tables,
  per-frame rsemu Q16 combined mixer output, and rsemu's own host-audio
  renderer output under the declared shared reset/phase/synchronous-DMC-service/
  order/loop policies for the exact compiled operation schedule.
- **What it cannot validate:** production compiler/domain→compiled-operation
  semantics, effect interpretation, source-project semantics, production
  filter/pole correctness, ChipComposer reset policy against hardware,
  CPU/DMA get/put/stall/bus/OAM timing, game-cycle timing, expansion audio,
  early 2A03 noise variants, analog/hardware truth, or cross-platform
  floating-point identity. Root recompilation proves production emits the
  pinned compiled input, not that independent reference validates the compiler.
- Shared reset/phase/order policies match `verification/m2-rsemu-base-apu`:
  same v4 payload offsets (noise timer 82, DMC bits remaining 99, DMC timer
  101), `put-phase=1`, `sample-buffer` handling, DMC timer patches
  `213`/`198`, noise timer `1` APU tick, and synchronous `dma_complete`
  service. These are declared comparison inputs aligned with C2-D3, not
  physical reset proof.

### 4.2 Exact digital comparison

- Expected/actual reset: outputs `{pulse1:0, pulse2:0, triangle:15, noise:0,
  dmc:0}`, status peek 0, full reset `StateSnapshot`.
- Unlooped primary checkpoints: NTSC 325 / PAL 355, covering all operation
  cycles, configured stride 8192, minimum cycle 4, duration; full
  `StateSnapshot` includes pulse1/2 (enabled, output, period, envelope,
  length, sweep target clamped/overflow/hardware muting), triangle
  (output/linear/period/length), noise (output/shift/period/envelope/length),
  DMC (output/active/bytes/irq/rate), and frame (mode/inhibit/irq/cycle/reset
  pending), plus `status_peek`.
- Dense unlooped coverage: NTSC 4,149 / PAL 4,617 checkpoints, stride 512,
  measured max gap 512 cycles, including all operation cycles and duration;
  stores exact all-five-channel outputs and status peek over the full horizon.
  Every channel shows nonzero outputs and transitions across dense checkpoints
  (NTSC distinct/transitions: pulse1 3/537, pulse2 2/105, triangle 16/2796,
  noise 10/518, DMC 3/1206; PAL: 3/629, 2/125, 16/3108, 10/429, 32/1646).
- DMC fetch completions: NTSC 585 over `$C000..$C010` (17 distinct addresses),
  PAL 700 over `$C040..$C060` (33 distinct addresses); every fetch accepted,
  cycle/address/byte compared exactly, all bytes match declared memory.
- Final state at duration (2,088,068 / 2,327,649) compared exactly (NTSC final
  outputs `pulse1=0,pulse2=0,triangle=12,noise=8,dmc=64`, status 29; PAL
  `0,0,7,8,126`, status 29).
- Looped full-state checkpoints: 6 deterministic cycles per region
  (`[596590,1193181,1342328,1491476,1789772,2088068]` NTSC;
  `[665042,1330085,1496345,1662606,1995128,2327649]` PAL), compared via
  production `TimelineContext::with_rendering_mode(..., loop_enabled=true,
  Trace)` + `seek_with_policy(cycle, ReplayFromStart)`.
- Comparison uses exact equality of serialized states/outputs/status/fetch
  fields with no tolerance, cycle shift, or normalization. `$4017` pending
  window guard is enforced for reads/checkpoints/final/sample targets (single
  cycle-0 `$4017=0x40`, effective cycle 4; checkpoints start at 4). DMC
  `$4011` collision audit: NTSC unlooped 6,524 clocks, `$4011` writes
  `[0,1193181,1789772]`, collisions `[]`; NTSC looped 6,524 clocks, writes
  `[0]`, `[]`; PAL unlooped 7,810 clocks, writes `[0,1330085,1995128]`, `[]`;
  PAL looped 7,810 clocks, writes `[0]`, `[]`. Frame-clock/channel-timer audit:
  279 events per case/loop, 1,116 total, 0 collisions.
- **Gap/limitation (documented):** dense checkpoints store outputs/status, not
  full state each 512 cycles; full state is at primary/op/stride/final/reset/
  looped checkpoints. Looped full-state checks are only 6 per region; looped
  full-horizon coverage is the separate per-frame quantitative mixer arrays.
  Those limits are documented in README §10; they do not technically invalidate
  the submitted derived-fixture comparison but are bounds on what is proven.

### 4.3 Combined nonlinear mixer (C2-D4 quantitative/diagnostic)

- Exhaustive 8,388,608 legal channel combinations recomputed from the stored
  rsemu Q16 lookup tables and ChipComposer's integer micro primary formula
  (`95.88` / `159.79`, conversion `q16*32767/65536`), independently in Python
  (`qa_logs/15_independent_mixer_recompute.log`). All stored metrics match:
  `combinations=8,388,608`, `max_abs_delta=456`, `sum_abs_delta=1,176,534,334`,
  `mean_abs_delta_micros=140,253,822`, `sum_squared_delta=243,282,929,780`,
  `rms_delta_micros=170,298,517`, `max_relative_delta_ppm=45,151`,
  `mean_relative_delta_ppm=7,426`, `rms_relative_delta_ppm=9,194`,
  `exact_match_count=17,695`, `correlation_ppb=999,584,678`.
- Classification is correctly **quantitative/diagnostic**, not exact equality
  and not hardware truth; tool enforces `max_abs_delta == 456`; tool test
  `mixer_reference_bounds_are_recomputed_exact` recomputes and checks tables,
  metrics, and bounds; tool `check` byte-compares the checked-in expected.
- Per-frame shared-schedule arrays (NTSC/PAL × unlooped/looped × Trace/
  `BandLimitedBox4`, 44.1 kHz) are compared against production `render_offline`
  using the pinned 456 canonical-unit bound: 8 results, 452,760 total frames,
  global max absolute delta 455 ≤ 456, 0 over bound. Observed per-array maxima
  403/403/403/403 NTSC, 455/455/443/443 PAL, matching README §7 exactly.
- **Evidence-location discrepancy (secondary finding):** the task/report prose
  says/implies the exhaustive mixer metrics are recomputed in the **root**
  comparator, but this root test does not recompute them; it only pins the
  checked-in expected hash and asserts `max_abs_delta == 456` /
  `combinations == 8,388,608` / `bounds.max_abs_delta == 456` (README §6
  accurately says the tool recomputes and the root comparator pins stored
  metrics/bounds). The recomputation exists in the tool test and `check`
  (both run and passed), and my independent Python recomputation confirms all
  values. Recommend adding a root-side recompute from expected tables +
  production formula or correcting any claim that root performs it; not a
  correctness defect in the current artifacts.

### 4.4 PCM/filter comparison and COMP-3 assessment

- Configuration is recorded and verified from expected fields: rsemu source
  rate NTSC `9,843,750/11` Hz, PAL `53,203,425/64` Hz; mono S16 little-endian;
  output stage poles in order high-pass 90 Hz, high-pass 440 Hz, low-pass
  14,000 Hz at APU rate (f32 sections in rsemu); `NesAudio` centering/scaling;
  rational box decimator with `period=rate_num`, `step=out_rate*rate_den`,
  `phase_initial=0`, first emission 21/19 (NTSC 44.1/48k) and 19/18 (PAL
  44.1/48k), trailing partial window not emitted. Expected/verified host frames
  are `production_frames - 1` for all four results: 51,450→51,449,
  56,000→55,999, 61,740→61,739, 67,200→67,199. Nonzero sample-buffer capacity
  (1,044,050 NTSC / 1,163,840 PAL) and zero drops/queue checks are asserted;
  produced=pulled=buffer frames, queue limit 96,001.
- Host PCM hashes match README §8. Root preprocessing/metrics are implemented
  and reproduced: 1,024-frame warm-up, 32,768-frame analysis window with
  1,024-frame FFT edge margin, identical zero-phase FFT brick-wall band-pass
  400–2500 Hz, lag search ±32 requiring `|best_lag| <= 8` (baselines 2–3),
  DC removal, normalized waveform Pearson correlation, 256-frame RMS-envelope
  correlation, Hann-windowed FFT band fractions over 400/600/850/1150/1500/
  1900/2500 Hz (cosine + max fraction delta), RMS/peak relative errors in
  canonical i16 units.
- All eight baseline `(case, rate, production_mode)` metric rows reproduced
  exactly matching README §8 (e.g., NTSC 44100 Trace: lag 2, corr 0.853674,
  env 0.993983, spectral 0.975229, band delta 0.116863, RMS err 0.393322,
  peak err 0.416191; PAL 48000 `BandLimitedBox4`: lag 3, corr 0.868383,
  env 0.993764, spectral 0.975372, band delta 0.133133, RMS err 0.395544,
  peak err 0.414543). Thresholds are fixture-specific and have narrow baseline
  margins: `|lag|<=8`, corr `>=0.80` (baseline min 0.853674), envelope
  `>=0.97` (min 0.993328), spectral cosine `>=0.95` (min 0.971715), max band
  delta `<=0.16` (baseline max 0.133133), RMS err `<=0.45` (max 0.395776),
  peak err `<=0.50` (max 0.430543). All five negative controls per row fail
  overall: silence (0/0/0/1/1), time shift 256 (max corr 0.162769, env
  0.862465; spectral may stay high but other metrics fail), amplitude half
  (RMS err min 0.696416, peak err min 0.700875), cross-region (corr/env fail),
  reversed render (corr/env/spectral fail). Negative-control values match
  README §8 exactly.
- **COMP-3 assessment:** Under `docs/12` §4.3 category 3
  ("different emulator/console recording" with frequency/event timing/envelope/
  spectral/peak/RMS/alignment metrics and empirically justified fixture-specific
  tolerances), this is a **reproducible different-renderer PCM metric/tolerance
  comparison** with controlled baseline + negative controls and recorded
  sample rate/phase/format/scaling/filter configuration. It correctly does
  **not** claim bit-identical PCM, filter/pole validation of ChipComposer,
  analog/hardware truth, or approved `BandLimitedBox4`; host audio is unlooped
  full-timeline only, the metric window is finite/band-passed, and looped
  full-horizon PCM evidence is only the separate per-frame quantitative mixed
  output within 456. These limits are documented, and I judge this portion
  satisfies COMP-3's reproducible PCM/filter comparison requirement as written,
  subject to the COMP-1 input-scope blocker. The baseline thresholds are
  somewhat loose in absolute terms (e.g., corr ≥ 0.80, RMS err ≤ 0.45) because
  the renderers differ structurally, but the margins against measured baseline
  and negative controls are documented and narrow; no arbitrary universal
  percentage is used.

### 4.5 Composition coverage

- Production compiler path is exercised for both regions through public
  `nes_domain`/`nes_engine`/`nes_apu`/`nes_hardware` APIs: all five channels and
  four instrument families, chromatic/noise/DMC notes, rests with effects, cuts,
  releases, legato, empty omitted rows, explicit volume set and driver-offset
  warning (`COMPILER-VOLUME-DRIVER-OFFSET` exactly once per case), strict
  effects `pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`,
  instrument macros volume/duty/arpeggio/pitch with loop/release points,
  pattern reuse counts (patterns 4/5/6/7/8), order transitions, 3 loop scopes
  (`Song`, `Section(3)`, `Order(Section(3),0)`), domain duration and tail
  operations beyond the loop boundary, DMC source/converted assets
  (`source.wav` → NTSC/PAL `.dmc`), base/address/length registers, DMC loop
  playback/fetch wraps covering every sample byte, and nonzero/transitioning
  digital output for all channels. Loop-enabled vs unlooped offline renders,
  direct `TimelineContext` process, and replay-from-start seeks at loop
  boundary match expected behavior. These tests passed.

### 4.6 Regression sensitivity, scope protection, and claims/docs

- Tests cover expected schema/strict parsing/digests/hashes, `check` mutation
  and trailing newline, production recompilation equality, thresholds plus
  five negative controls, collision audits, ignored/regeneration boundaries.
  Mutations in §3.2 show meaningful production mixer/channel/compiler
  regressions fail the reference and/or coverage tests.
- README and tool metadata consistently label `BandLimitedBox4` provisional, do
  not claim bit-identical PCM, hardware/analog truth, reset-policy truth, or
  filter validation; limitations cover compiled-op independence, zero `$4015`
  reads in the C5 composition, sparse looped full-state checkpoints, finite
  metric window, float/platform scope (Linux/x86-64, system 1.101.0; pinned
  1.100.1 unavailable), baseline metrics not pinned as separate fields,
  optional lock-only `rsemu-cpu-mos6502`, and derived fixture/assets. These
  match the submitted evidence and are honest.
- **Missing scope protection / owner record:** README §10.15 notes the C5
  source is a derived M3 strict fixture, but neither README nor any new doc
  records why the owner-approved COMP-1 unchanged v1 composition fixture was
  replaced or obtains authorization for the new C5 workspace/fixture. No owner
  decision for this substitution exists in the repository. This is not merely
  a documentation omission: it changes the input contract (below).

## 5. Findings and gaps

### 5.1 Blocking contract/owner-decision finding — COMP-1 exact v1 input not used

Recorded owner decision `docs/implementation/milestone-2-owner-decisions.md:33`
(COMP-1) says:

> **COMP-1 — Exact v1 input** | Approved direct APU-level replay of the
> unchanged v1 composition fixture. | Test deterministic APU rendering under
> the exact abstract event schedule. CPU-emittability and production-driver
> scheduling are not requirements for this M2 comparison. Preserve every write
> and read, cycle, value/open-bus input, and same-cycle array order; no
> retiming, projection, or schedule change.

COMP-2 (`:34`, `:39–52`) likewise references "the unchanged v1 input" and the
candidate checklist requires "every unchanged v1 operation at its exact cycle,
including tied writes in stable array order and the `$4015` status read at
cycle 2,500,000 with `open_bus=0x20` and its read semantics". The owner-approved
v1 fixture is
`crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`,
currently SHA-256
`543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4`
(110 events: 109 writes + 1 `read_status`; cycles 0..2,500,000 including the
read/open-bus). It is untouched and its own local golden test still passes, but
**it is not replayed or compared by the C5 tool or root comparator**. The
submitted C5 evidence instead uses two newly derived fixtures from the M3
`strict_project.json` (360 writes, zero reads, different cycles/duration/loop)
and a new `verification/m2-c5/` workspace/tool. No owner decision in the
repository authorizes this substitution, and the recorded COMP-2 authorization
was for a bounded **feasibility study only**, "not integration". C2-D1 adopts
`rsemu-dev-nes 0.2.2`/`rsemu-core 0.2.3` as the primary independent digital
oracle and authorized `verification/m2-rsemu-base-apu/`, but does not
explicitly authorize replacing the COMP-1 unchanged-v1 composition input with
an M3-derived fixture or creating the C5 workspace; Orchestrator/owner should
confirm whether that adoption covers this test-only use.

Consequences:
- COMP-1's exact unchanged-v1 replay requirement is **not met** by the
  submitted evidence; its `$4015` read/open-bus/same-cycle-order requirements
  are not exercised in the composition path (the README limitation #9
  acknowledges the C5 composition has zero `$4015` reads; the C2 base-APU
  corpus covers `$4015` read semantics but is separate evidence, and owner
  package §3 warns separate corpora cannot be combined into composition
  evidence).
- A product-owner decision is required: either (a) approve the derived
  M3-strict representative composition (and new C5 tool) as satisfying
  Criterion 5, or (b) require the unchanged v1 fixture to be independently
  replayed/compared with all required operations/semantics. QA must not infer
  that approval. Until then Criterion 5 cannot be marked PASS on the original
  COMP-1 scope even though the submitted derived-fixture evidence is
  technically green.
- This finding is not a hidden requirement invented by QA; it is literally the
  recorded COMP-1/COMP-2 owner direction and the task contract's "plus owner
  COMP-1/2/3 requirements".

### 5.2 Secondary (non-blocking) evidence/report discrepancy

The root comparator does not recompute the exhaustive mixer metrics; only the
tool test/`check` recompute them, while root pins the expected file hash and
asserts 456/combinations/bounds. I independently recomputed all 11 metrics in
Python and confirmed exact agreement, so the checked-in evidence is correct;
but the task/report statement that the exhaustive mixed comparison is
"recomputed in root test" is not true as implemented. Recommend fixing the
description or adding a root-side recomputation from checked-in tables +
production formula.

### 5.3 Documented limitations (not defects)

- Dense checkpoints compare exact channel outputs/status every ≤512 cycles;
  full `StateSnapshot` is checked at primary op/stride/final/reset/looped
  checkpoints, not every dense cycle. Looped full-state set is 6 per region;
  looped full-horizon evidence is the separate per-frame quantitative mixer
  check, not independent looped filter/PCM validation.
- Host PCM metrics use a finite warm-up + band-passed 32,768-frame window;
  unlooped only; full PCM bytes are pinned/verified, tail beyond metric window
  is covered by full-frame quantitative mixer/digital checks, not filter
  metrics. No claim of bit-identical PCM, filter/pole validation, cross-platform
  floating-point identity, or analog/hardware truth.
- Shared reset/phase/service/order policies are declared inputs; exact
  agreement validates rsemu under those boundaries, not ChipComposer's
  policies against hardware. C2-D3/D8 exclusions remain explicit ($4017
  pending window, frame-vs-timer ordering, $4011/DMC-clock collision audited
  absent, CPU/DMA stalls/bus/OAM, early-noise variants, etc.).
- Pinned toolchain 1.100.1 unavailable/no rustup; pinned behavior not verified.
  Basic `cargo fmt`, clippy, workspace tests passed on system 1.101.0.
- rsemu commit identifiers consistent across repo docs/metadata/lock but not
  independently fetched/verified upstream; no network provenance check done.

## 6. Requirement-by-requirement assessment

| Requirement | Independent QA evidence/result | Status |
|---|---|---|
| Original roadmap Criterion 5: representative composition render matches established reference under documented digital/filter comparison | Derived M3-strict C5 composition: exact digital channels/status/DMC fetches/reset/final/loop checkpoints pass; combined mixer exhaustive quantitative bounds + 452,760-frame ≤456 pass; host PCM different-renderer metrics/thresholds/negative controls pass. But input is a new derived fixture, not owner COMP-1 fixture (see below). | **Technical evidence MET for submitted derived fixture; overall C5 NOT MET on COMP-1 scope** |
| COMP-1 — exact unchanged v1 composition fixture, every write/read/cycle/open-bus/same-cycle order preserved | Submitted C5 evidence uses M3-derived fixture: 360 writes, 0 `$4015` reads, different cycles; unchanged v1 fixture is untouched but not replayed/compared in C5; no owner decision authorizes substitution. | **NOT MET** |
| COMP-2 — bounded independent-reference feasibility / provenance constraints | rsemu pins/checksums/MIT/provenance consistent; test-only nested workspace; no production dependency/root rsemu; no unsafe/vendored/GPL; rsemu-cpu optional not built. But COMP-2 recorded feasibility-only authorization, not integration; C2-D1 broad adoption doesn't explicitly name C5 workspace/fixture. | **Partially met; owner authorization scope needs confirmation** |
| COMP-3(a) — independent digital comparison all five channels + combined nonlinear mixer | Exact all-five-channel output/state/status/fetch comparison; exhaustive 8,388,608-combination quantitative cross-formula metrics independently recomputed; per-frame 452,760 frames max 455 ≤ 456; labeled quantitative/diagnostic, not exact equality/hardware truth. | **MET (within submitted derived fixture)** |
| COMP-3(b) — reproducible PCM/filter comparison with recorded config/tolerances | rsemu host `NesAudio`/`AudioStream` path; rational source rate, centering/scaling, HP90/HP440/LP14k poles, box decimator/trailing rule, zero drops, frames=production-1 verified; preprocessing/metrics/thresholds controlled baseline + 5 negative controls per row; documented different-renderer category-3 limits; `BandLimitedBox4` provisional. | **MET (subject to COMP-1 input-scope blocker; documented limits)** |
| Digital comparison exactness/coverage | Reset/final/primary 325/355 full states; dense 4,149/4,617 ≤512-cycle exact outputs/status; 585/700 exact DMC fetch cycles/addresses/bytes; looped 6 checkpoints via production `TimelineContext`; all channels nonzero/transitions; pending-window and collision audits 0 collisions (6,524/7,810 DMC clocks; 1,116 frame-clock events). | **MET (documented sparse/full-state bounds)** |
| Composition coverage | Production compiler path; all channels/instruments/notes/rests/cuts/releases/legato/strict 4 effects/macros/pattern reuse/order transitions/3 loop scopes/domain duration/tail/DMC assets/playback/fetch loops; nonzero outputs. | **MET** |
| Regression sensitivity / tests | Negative `check` mutations/trailing newline/order/value rejected; /tmp production mixer/channel/compiler mutations cause expected failures; workspace 413 passed/0 failed/6 ignored; tool 8 passed; coverage 6 passed; reference 6 passed/1 ignored (helper); fmt/clippy/check clean on system 1.101.0. | **MET** |
| Scope protection / claims / docs | README/tool metadata materially honest on limitations, no hardware/analog/filter/bit-identical overclaim; `BandLimitedBox4` provisional; derived-fixture and zero-read limitation stated; root exhaustive-recompute description discrepancy (§5.2); missing owner record for composite input substitution (§5.1). | **Mostly MET; discrepancies noted** |

## 7. QA raw log files and hashes

All are new QA-owned files under `verification/m2-c5/qa_logs/`; no
implementation-owner file was modified.

| QA file | SHA-256 |
|---|---|
| `01_state_hashes_tree_toolchain.log` | `9d06d027c12f4116ff29acbccb384100c4e77bf2852e7f0f88dfaffcd4132a6e` |
| `02_generate.log` | `1ed9e5ac0be0c5b2b60a9ebefab206a650523602f8cf2e6c14fba5701a11d81a` |
| `03_check.log` | `f21ca35dd95d58bf6ec1e0b50e7ca9fc48c2ed24d914030b33a74ba2b7e74562` |
| `04_tool_tests_fmt_clippy.log` | `be09187b72c8e9a8d270f4d15560fa091671bd4c071cf43e181b76441f51ef06` |
| `05_negative_checks.log` | `06453196644dd1053378380d2ee1aadfbf668d3674b7b4b503d217376806954e` |
| `06_c5_root_tests.log` | `a6930a97b50ed41a609e44f966247ca2b8fb8612e012913cab23dadc6944e76e` |
| `07_workspace_fmt_check_clippy.log` | `c85027fac47a86b0ca5edc86cdab3fc88eda035c6af8048dc0f2a3c5028bcd03` |
| `08_workspace_tests.log` | `a3e674fbe78695fe5f4dfd8579cd3ab9f555bb4b300697e280929f8148b07790` |
| `09_workspace_test_summary.log` | `059a8d4363e9e3663a394373ac1abe22370408c9516eef95b1e703d802c07885` |
| `10_scope_extra.log` | `26ab0801431b637ee49a9627a18ed1c13391ffa1fb1cbbd9dcb66953eb6be50b` |
| `11_mutation_mixer.log` | `9ddfe2987a85a8a5da8c1cdb1bf440eb806ec8c11b0c71e1a20ffaf6aa1a420d` |
| `12_mutation_triangle_reset.log` | `40344497dae8c6709b20f76e20ed5825f875a09cc21c0689766b8b58c86ffe3f` |
| `13_mutation_compiler_groove.log` | `0890c412eb0053ca61e12cb91fe893086cc71d6680ea0b50ac282f33d2db62fb` |
| `14_lock_and_dependency_checks.log` | `6f4c807da756186f5ec087e21d6d0df9c9271a349f510b0ffb47124a96b7778f` |
| `15_independent_mixer_recompute.log` | `9287d84d6f59aac41d2c0fdc858b32e5e72a2843ea9db2cf801f8d50b8752ffb` |
| `16_fixture_diff_metadata_v1_compare.log` | `0ee7afaf1b63a568ef0253049778e8852c632804430ca40aadb340eef6840ad6` |

## 8. Limitations and outstanding items

1. **COMP-1 input-scope blocker:** owner-approved unchanged v1 composition
   fixture is not the C5 input; no recorded owner authorization for the derived
   M3-strict fixture/new C5 tool. Needs owner/Orchestrator decision before
   Criterion 5 can close.
2. **Root mixer recomputation:** root test pins expected hash/456/combinations
   but does not recompute exhaustive metrics (tool test/`check` do; independent
   Python recomputation verified); recommend fix description or add root
   recomputation.
3. **Toolchain:** system rustc/cargo 1.101.0 vs repository pin 1.100.1; rustup
   unavailable; pinned-toolchain behavior not verified.
4. **Scope/exclusions:** no CPU/DMA stalls/bus/OAM/cycle timing, no hardware/
   analog truth, no filter/pole validation of ChipComposer, no cross-platform
   float bit identity, no network upstream provenance verification; host PCM
   unlooped finite/band-passed metrics only; `BandLimitedBox4` provisional;
   `$4015` read semantics not in the C5 composition (covered separately by C2
   base-APU corpus, not as composition evidence); looped full-state sparse.
5. **Not run:** ignored regeneration helpers (to avoid rewriting checked-in
   fixtures/goldens), host-gated hardware tests, pinned 1.100.1 toolchain,
   ignored C5 v1 helper; no M3/M4/GUI/MIDI/exports.

## 9. Final independent QA verdict

**Criterion 5 NOT MET.**

Reasoning: Every requested technical reproduction of the submitted **derived
M3-strict** C5 evidence passed independently — exact tool `generate`/`check`
reproduction and byte equality, tool tests 8/8, root coverage 6/6, root
reference 6/6 + 1 ignored helper, workspace 413 passed/0 failed/6 ignored,
fmt/check/clippy clean, all artifact hashes/provenance consistent, exact
digital/all-channel/DMC/loop comparisons, independent exhaustive mixer
recomputation, per-frame 452,760 frames max 455 ≤ 456, and the documented
different-renderer PCM metric/tolerance comparison with failing negative
controls. The PCM/filter portion satisfies COMP-3 under `docs/12` §4.3
category 3 with its documented limits.

Nevertheless, the submitted evidence does **not** satisfy the recorded owner
**COMP-1 Exact v1 input** requirement: it replaces the unchanged
`m2_representative_composition_v1` fixture (110 operations including the
cycle-2,500,000 `$4015` read with open_bus `0x20`, exact tied-cycle order) with
a newly derived M3-strict compiled composition (360 writes, zero reads,
different schedule), and no owner decision authorizes that substitution or the
new C5 tool/fixture integration (COMP-2 was feasibility-only; C2-D1 is a
separate C2 oracle/workspace approval whose scope should be confirmed). Per the
QA role and the task contract, I must not infer approval of an unresolved
owner decision or classify a blocked input-contract requirement as passed.
Accordingly Criterion 5 is **NOT MET** on the original COMP-1 scope, even
though no technical defect was found in the submitted derived-fixture evidence.
An owner decision approving the derived M3 fixture (or a v1-replay comparison)
and correction of the root mixer-recompute description are required; M2 overall
remains a separate owner decision, ADR-006/Phase 0 remain unresolved, and no
M3/M4 closure is implied or accepted.

---

## 10. Remediation reassessment addendum — 2026-12-26

- **Scope:** Independent QA reassessment of M2 Criterion 5 after remediation of
  the prior NOT MET finding, covering the owner-authorized task requirement to
  build a reproducible representative composition-to-audio path under
  `verification/` using the approved pinned rsemu reference while preserving
  all original Criterion 5 requirements, plus COMP-1/2/3.
- **Independence:** Same independent QA session; I did not implement or modify
  any implementation/test/fixture/expected/README/manifest/lockfile/roadmap or
  pre-existing doc. I only ran commands, inspected code/specs, used
  `/tmp/opencode/` for temporary mutation/regeneration copies, and updated this
  report plus added raw logs `verification/m2-c5/qa_logs/17_*`–`28_*`. The
  prior report §1–§9 and prior logs `01`–`16` are preserved unchanged as the
  historical NOT MET record. Repository state remains HEAD
  `1482db1403c83cf330adfea7d4318e7aa56102f67aa74c8b9c6004bfab8a8b97` with no
  tracked diff; only the pre-existing untracked C5 files plus QA logs/report.
- **Toolchain:** system `rustc 1.101.0` / `cargo 1.101.0`; `rustup` unavailable;
  repository pin `1.100.1` unavailable. Pinned-toolchain behavior not verified.

### 10.1 Artifact hashes/sizes and preservation of prior corpora

Independently recomputed with `sha256sum`/`stat`:

| Artifact | SHA-256 | Size |
|---|---|---:|
| `fixtures/c5_reference_input_v1.json` (base compiled, unchanged) | `95ab28cdc68cc7df42a87293a5dfcc3dfd66219664f3ffb80fb815ddec7e96ed` | 95,380 |
| `expected/c5_reference_v1.output.json` (base compiled, unchanged) | `3860e9ab7c82d12c245c3a899d6580905d21d17f9fe2370a8d63ec2fb8df4438` | 7,518,937 |
| `fixtures/c5_reference_input_v1_comp1.json` (combined compiled + COMP-1) | `18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9` | 127,772 |
| `expected/c5_reference_v1_comp1.output.json` (combined) | `9ef5397e1abe26061750bc2d858e3522e3a0887f39c01bf07668166afbe285fa` | 15,786,059 |
| Original COMP-1 fixture `crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json` | `543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4` | 49,171 |
| Source NTSC/PAL fixtures | `e4e68c2f…`, `6421d325…` | 15,293 each |
| `assets/samples/60/source.wav` / `ntsc.dmc` / `pal.dmc` | `b3a8bdfc…`, `8bc2f934…`, `33d2db65…` | 17 / 17 / 33 |
| Tool `Cargo.lock` | `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d` | 5,770 |

Root `Cargo.lock` `fe2d557b…` and `Cargo.toml` `9451b19c…` are unchanged; no
root `rsemu` dependency/tree entry; tool dependency graph/clippy/fmt unchanged
and still pinned rsemu + registry-only crates. `verification/m2-c5/src/comp1.rs`
has `#![forbid(unsafe_code)]`; no unsafe/vendored/GPL source found. Base
expected data fields are unchanged except the combined corpus's expanded
`unlooped.policy` prose (phase policy text now documents both corpora);
compiled case state/output/checkpoint/fetch values and `mixer_reference` are
identical, as are compiled per-frame and host-audio result rows. The combined
input's `cases`, `reference_config`, schema/provenance/description equal the
base input exactly.

### 10.2 Commands actually run (follow-up)

Raw logs are under `verification/m2-c5/qa_logs/17_*`–`28_*` (hashes in §15).

| Command (from repo root) | Result |
|---|---|
| `git status --short`; `git diff --stat`; `git diff --check` | Only pre-existing C5 untracked files + QA report/logs; no tracked diff; exit 0 |
| `sha256sum` all base/combined/source/asset/lock/original-v1 artifacts (table §10.1) | All match README/tests |
| `cargo tree --manifest-path verification/m2-c5/Cargo.toml --locked`; root lock/tree rsemu grep | Pinned rsemu graph only; no root rsemu dependency |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- generate-comp1 verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json /tmp/opencode/qa_c5_comp1_expected.json` | Exit 0; `fixture_sha256=18d…`, `output_sha256=9ef5…`; `cmp` byte-identical to checked-in combined expected (15,786,059 bytes). Repo expected not overwritten. |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- check verification/m2-c5/fixtures/c5_reference_input_v1.json verification/m2-c5/expected/c5_reference_v1.output.json` | Exit 0; `result=match`; base hashes `95ab…`/`3860…` |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- check-comp1 verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json verification/m2-c5/expected/c5_reference_v1_comp1.output.json` | Exit 0; `result=match`; hashes `18d…`/`9ef5…` |
| Negative `check-comp1` mutations in `/tmp/opencode` (see §10.3) | All rejected (exit 1) |
| `cargo test --manifest-path verification/m2-c5/Cargo.toml --locked` | **16 passed, 0 failed, 0 ignored** (7.10 s) |
| `cargo fmt --manifest-path verification/m2-c5/Cargo.toml -- --check` | Exit 0 |
| `cargo clippy --manifest-path verification/m2-c5/Cargo.toml --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test -p nes-engine --locked --test m2_criterion5_composition_coverage -- --nocapture` | **7 passed, 0 failed** (0.23 s), exit 0 |
| `cargo test -p nes-engine --locked --test m2_criterion5_reference -- --nocapture` | **8 passed, 0 failed, 1 ignored** (`regenerate_c5_reference_input_fixture`, 16.64 s), exit 0 |
| `cargo fmt --all -- --check` | Exit 0 |
| `cargo check --workspace --locked` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | **416 passed, 0 failed, 6 ignored**, exit 0 |
| Independent Python cross-checks: v1 exact preservation, combined/base preservation, exhaustive mixer metrics | All match (logs `25`, `27`) |

Ignored workspace tests remain the same six (2 host-dependent hardware tests, 1
domain golden regeneration helper, 1 C5 combined input regeneration helper, 2
v1/v2 composition fixture regeneration helpers). They were not run to avoid
rewriting fixtures/goldens or requiring hardware.

### 10.3 Negative mutation checks for the combined COMP-1 corpus

All in `/tmp/opencode`, repo untouched:

| Mutation | Result |
|---|---|
| Combined expected trailing newline removed | Exit 1 output mismatch (`expected fc37952e…`, `generated 9ef5397e…`) |
| Combined expected byte at offset 1000 mutated | Exit 1 output mismatch (`expected f21ad3be…`, `generated 9ef5397e…`) |
| Combined input `v1_ntsc` first operation moved out of cycle order | Exit 1: `v1 case v1_ntsc: operations are not in original nondecreasing cycle order` |
| Combined input `v1_ntsc` first write value toggled | Exit 1 output mismatch (`generated 995308f6…`) |
| Combined input `v1_ntsc` read `open_bus` 0x20→0x00 | Exit 1 output mismatch (`generated 20603b0c…`) |
| Combined input `v1_ntsc` read cycle 2,500,000→2,499,999 | Exit 1 output mismatch (`generated 06a27151…`) |

The tool schema/validation tests additionally reject missing/extra v1
operations, wrong read address/label/open_bus/absent read, non-monotonic
operation order, cycle-0 full-state observation inside pending window, unsorted
coincidence cycles, bad DMC hash, loop-enabled/zero-frame render windows, etc.

### 10.4 COMP-1 unchanged v1 replay verification (prior blocker resolution)

- Both `v1_ntsc` and `v1_pal` cases in the combined input contain exactly **110**
  operations each (109 writes + 1 read) that match the unchanged original
  fixture event-by-event in **exact array order, cycle, address, value, and
  open-bus** (independent Python check + coverage test + root
  `validate_original_v1_matches_input` + production timeline replay). No
  sorting/retiming/projection/insertion/removal. 15 distinct cycles, 19 ordered
  cycle-0 writes; read at cycle 2,500,000 open_bus `0x20` with label
  `v1_status_read_2500000`.
- DMC image exactly 33 bytes at base 49,152 (`$C000`), bytes/sha
  `2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5`; declared
  end 2,600,000; render window 44,100 Hz, start 0, Trace, unlooped, frames
  64,064 NTSC / 68,964 PAL; observations preserved
  (`cycle0_setup@0`, `phrase_a_end@799999`, `phrase_a_repeat_end@1599999`,
  `phrase_b_end@2399999`, `tail_end@2600000`).
- Cycle-0 operations are replayed unchanged in both production and rsemu.
  `cycle0_setup` is preserved as metadata only with
  `cross_model_full_state_checkpoint=false`; exact full-state primary
  checkpoints start at cycle ≥4 (`checkpoint_min_cycle=4`), covering every
  operation cycle ≥4, the four later observations, all declared frame-timer
  coincidence cycles, stride multiples, and declared end; dense coverage starts
  at 4 with stride 512 / max gap 512 (NTSC 5,100 checkpoints; PAL 5,096).
  Guard rejects status reads/checkpoints/final/per-frame sample targets inside
  the retained C2-D3 `$4017` pending window `[0,4)`.
- Exact status read: both regions record `{cycle:2500000,
  label:"v1_status_read_2500000", address:0x4015, open_bus:0x20, value:0x20}`;
  root compares full `StatusReadEvent` against production
  `read_register(2_500_000, 0x4015, 0x20)` and observed `value=0x20` in both
  rsemu and production. Exact reset/final/primary full states, dense
  outputs/status, 2,828 NTSC / 3,058 PAL DMC fetch cycles/addresses/bytes,
  production timeline hash equality to the original v1 fixture region hashes,
  and all-channel nonzero transitions are asserted and pass.
- `$4011`/DMC-clock audit for v1: NTSC 24,402 clocks, writes `[0, 2450000]`,
  collisions `[]`; PAL 26,377 clocks, same writes, `[]`.
- Frame-clock/timer audit for v1: NTSC 348 frame-clock events with **4**
  conservative triangle-timer coincidences `[2341657,2349115,2356573,2364031]`;
  PAL 312 events, 0 coincidences. All four NTSC coincidence cycles have exact
  full-state primary checkpoints compared and show no observable production vs
  rsemu divergence; they are not retimed, removed, or excluded and are
  documented as retained C2-D3 policy observations rather than generalized
  ordering proof.
- **Assessment:** The prior COMP-1 blocker is resolved. The unchanged v1
  fixture is untouched, fully replayed in both regions, and exactly compared
  under documented pending-window/collision treatment. The present owner task
  authorizes building the representative composition-to-audio path under
  `verification/` with the pinned rsemu reference while preserving original
  C5 requirements; the combined corpus preserves the derived compiled
  composition evidence and adds unchanged v1, so I do not retain the prior
  blocker.

### 10.5 Combined composition-to-audio, mixer, and PCM assessment

- **Compiled composition path preserved:** base compiled input/expected hashes
  are unchanged; combined compiled `cases` equal base `cases`; compiled
  per-frame/host rows and `mixer_reference` are identical to base. Production
  compiler path/source derivation (M3 strict fixture → C5 NTSC/PAL, only
  documented metadata/ticks/row-8 MIDI/region changes), all five
  channels/notes/rests/cuts/releases/instruments/macros/strict 4
  effects/pattern reuse/order transitions/3 loop scopes/domain duration/tail/
  DMC sample data/playback/fetch loops remain covered by the 7 passing
  coverage tests. Combined input is byte-reproducible via the non-ignored
  serialization helper test (ignored writer not run).
- **Digital evidence:** compiled cases retain prior exact reset/final/primary
  states (325/355), dense 4,149/4,617 ≤512-cycle coverage, 585/700 exact DMC
  fetches, looped 6 checkpoints; v1 adds exact preserved schedule/full states/
  dense/fetch/status-read evidence above. All exact, no tolerance/cycle
  shift/normalization.
- **Root-side exhaustive mixer recomputation (prior secondary discrepancy
  resolved):** root comparator now recomputes all 11 metrics and bounds over
  8,388,608 combinations from stored rsemu tables using production
  `nes_apu::mix_channels`; test passed (`EXHAUSTIVE_MIXER_RECOMPUTE
  combinations=8388608 max_abs_delta=456 mean_abs_micros=140253822
  rms_micros=170298517 max_rel_ppm=45151 mean_rel_ppm=7426 rms_rel_ppm=9194
  exact_matches=17695 correlation_ppb=999584678 elapsed_ms=670`). Independent
  Python recomputation from combined expected tables also matches all 11
  metrics exactly (`ALL_MATCH True`). Classification remains
  quantitative/diagnostic, not exact equality/hardware truth.
- **Per-frame combined mixer:** compiled 8 rows (452,760 frames, max 455 ≤456)
  unchanged; v1 4 rows at 44.1 kHz unlooped Trace/Box4: NTSC 64,064 frames and
  PAL 68,964 frames each, max delta 387, mean/RMS values matching README; total
  `PER_FRAME_SUMMARY results=12 frames=718816 max_abs_delta=455 bound=456`, 0
  frames over bound.
- **Host PCM/filter:** compiled rows/metrics/negative controls unchanged; v1
  adds 8 result rows (v1_ntsc/v1_pal × 44.1/48k) with pinned PCM hashes and
  counts: NTSC 44.1k 64,064→64,064; NTSC 48k 69,730→69,729; PAL 44.1k
  68,964→68,963; PAL 48k 75,063→75,062; all zero drops, nonzero capacity,
  source rate/poles/resampler metadata verified. Root preprocessing/metrics
  reproduce README v1 baseline rows exactly (e.g., v1_ntsc 44.1k Trace lag 1,
  corr 0.849216, env 0.952061, spectral 0.984876, band delta 0.054855, rms
  err 0.406246, peak err 0.472980; v1_pal 48k Trace lag 2, corr 0.830146,
  env 0.947382, spectral 0.985004, band delta 0.056856, rms 0.391960, peak
  0.477928).
- **Threshold deviation justification (v1 envelope):** compiled thresholds
  remain unchanged (corr ≥0.80, env ≥0.97, spectral ≥0.95, band delta ≤0.16,
  RMS ≤0.45, peak ≤0.50). Only COMP-1 v1 RMS-envelope threshold is lowered to
  **≥0.92**: v1 baseline envelope correlations are 0.947382–0.969254 (min
  v1_pal 48k Trace), so the compiled 0.97 cannot be met; margin above min is
  0.027, and nearest v1 negative control is 0.668682 (v1_pal 48k Trace
  time-shift), cross-region ≤0.498361, reversed ≤-0.152309, silence 0; all 40
  v1 negative-control rows (2 cases × 2 rates × 2 modes × 5 controls) fail
  overall (amplitude-half fails RMS/peak; time-shift fails correlation/env;
  etc.). All other v1 thresholds use compiled values and pass (min corr
  0.828803, min spectral 0.980523, max band delta 0.058901, max RMS error
  0.409932, max peak 0.493124). This is a documented fixture-specific
  deviation justified by controlled baseline/negative-control evidence, not an
  arbitrary or universal weakening. `BandLimitedBox4` remains provisional; no
  bit-identical/filter-truth/hardware-truth claim.
- **Honesty/claims:** README/tool metadata accurately document both corpora,
  pending-window/cycle0 metadata-only handling, four non-excluded NTSC
  coincidences checked exactly, collision audits, limited host metric window,
  unlooped-only host PCM vs looped per-frame quantitative check, unpinned exact
  baseline metrics, derived fixture scope, and no M2/C5 acceptance claim.
- **Minor non-blocking documentation nit:** `HOST_AUDIO_TRAILING_NOTE`
  (tool metadata/README §8 note) says as an example "COMP-1 v1 at 44.1 kHz
  emits production_frames", while the README table and actual results show
  v1_ntsc 44.1k=64,064 and **v1_pal 44.1k=68,963 (production−1)**; the
  per-result counts and limitation #14 ("either production_frames or
  production_frames − 1") are accurate. Recommend tightening the example
  wording; does not affect evidence or verdict.

### 10.6 Findings/gaps

1. **Prior COMP-1 blocker — resolved.** Combined corpus adds unchanged v1
   NTSC/PAL exact replay/comparison while preserving the compiled composition
   corpus; owner task authorization covers the verification path under
   `verification/` with pinned rsemu. No residual blocker.
2. **Prior root exhaustive mixer recompute discrepancy — resolved.** Root test
   recomputes all 11 metrics/bounds using production `mix_channels`; my
   independent Python recomputation agrees; tools/README labels remain
   quantitative/diagnostic.
3. **Pending-window/collision handling — honest, no silent weakening found.**
   Cycle-0 operations replay unchanged; `cycle0_setup` full state is metadata
   only under documented `[0,4)` pending policy; full-state comparisons start
   ≥4; four NTSC frame/timer coincidences are not excluded/retimed and are
   exact-checkpointed with no divergence; `$4011`/DMC collisions zero audited.
4. **Minor wording nit:** trailing-resampler example overgeneralizes v1
   PAL 44.1 kHz frame count; non-blocking documentation cleanup only.
5. No implementation defect, missing evidence, or unresolved contract blocker
   remains within Criterion 5's technical scope on this evidence. Pinned
   tolerance/float cross-platform identity, hardware/analog truth, CPU/DMA
   timing, `BandLimitedBox4` validation, and M2 overall acceptance remain
   explicitly out of scope/unclaimed.

### 10.7 Updated requirement assessment

| Requirement | Evidence/result | Status |
|---|---|---|
| Original C5: representative composition render matches established reference under documented digital/filter comparison | Combined corpus: derived M3-strict compiled composition (all channels/features/path) + owner COMP-1 unchanged v1; exact digital/all-channel/DMC/reset/final/loop/read comparisons; exhaustive quantitative mixer + root recomputation; per-frame 718,816 frames max 455 ≤456; host PCM different-renderer metrics/negative controls. | **MET** |
| COMP-1 — exact unchanged v1 fixture, every write/read/cycle/open-bus/same-cycle order preserved | 110 ops/region exact original order/cycles/addresses/values/open_bus; 109 writes + read at 2,500,000 open_bus 0x20 returning 0x20; DMC base/bytes/sha exact; render windows/observations/end exact; original fixture untouched; production timeline hash equality; cycle-0 ops replayed unchanged (metadata-only full state documented). | **MET** |
| COMP-2 — pinned independent reference/provenance; task-authorized verification path | rsemu-dev-nes 0.2.2 / rsemu-core 0.2.3 exact checksums/commits/MIT consistent across docs/metadata/lock; standalone nested workspace no root dependency; no unsafe/vendored/GPL; task explicitly authorized representative composition-to-audio path under `verification/` with approved pinned rsemu. | **MET** |
| COMP-3(a) — independent digital all five channels + combined nonlinear mixer | Exact channel outputs/state/status/fetch/read comparisons; exhaustive 8,388,608-combination quantitative cross-formula metrics/bounds independently recomputed in root with production `mix_channels` and by QA Python; per-frame 718,816 frames ≤456; labeled quantitative/diagnostic. | **MET** |
| COMP-3(b) — reproducible PCM/filter comparison, recorded config + justified tolerances | rsemu host audio config (rational rates, centering/scaling, HP90/HP440/LP14k, box decimator/trailing rule, zero drops, counts) verified; documented preprocessing/metrics; compiled thresholds unchanged; v1 envelope ≥0.92 justified with baseline/negative-control separation; all 40 v1 negative controls fail; limits documented; `BandLimitedBox4` provisional. | **MET** |
| Composition-to-audio coverage (all five channels/notes/rests/cuts/releases/instruments/pattern reuse/orders/loops/strict effects/DMC) | Production compiler path/public APIs; 7 coverage tests pass; base compiled corpus preserved; combined input reproducible; all required constructs/features/loops/DMC fetch loops/nonzero transitions verified. | **MET** |
| Existing tests/regression/workspace quality | Tool 16/16; coverage 7/7; root reference 8/8 (+1 ignored helper); workspace 416 passed/0 failed/6 ignored; fmt/check/clippy exit 0; negative mutations rejected; previous mutation sensitivity evidence retained. | **MET** |
| Honesty/scope protection | README/tool metadata state limitations, no hardware/analog/filter-truth/bit-identical/M2-acceptance overclaim; pending-window/coincidence/audit limitations documented; minor trailing-note wording nit only. | **MET (minor wording nit)** |

### 10.8 Follow-up QA raw logs and hashes

All are new QA-owned files under `verification/m2-c5/qa_logs/`; prior logs
`01`–`16` and all implementation-owner files were not modified.

| QA file | SHA-256 |
|---|---|
| `17_followup_state_hashes_toolchain.log` | `cee19727b48ac8122937f3629a92c29d6e5aa9b9946043d552a76757624e36ab` |
| `18_generate_comp1.log` | `c86d85adb49f9a3bf86eaf85b0d7b1bbb15781acd1690ef7fe3e98487b600c83` |
| `19_check_both.log` | `f48d4f5ad70306fc1fbe369e31ca552d33ad05303af2c2f3944fe22467f9aed0` |
| `20_tool_tests_fmt_clippy.log` | `4b8d6d05a1366de30f0dfdf9050bef8e54a62b6e8427a89b867718e9beb07ec0` |
| `21_c5_root_tests.log` | `49e2c5183f295b7d9a2522c37ebf0659e30141287012c832b0fbccaa9a239752` |
| `22_workspace_fmt_check_clippy.log` | `ccde6840a6364a673592c90f4d0115a363b1b5ce0ac9ea369443f05271a6bfef` |
| `23_comp1_negative_checks.log` | `a26e65f0a929e506cf375fe77da7aa16686d4463ea83fd8d2a5aa6b7ecfaba93` |
| `24_workspace_tests.log` | `3280e7296e75ba35b8df1cd4366691d1ed35f08e1d5e1a84d5201d4637d5cd7e` |
| `25_combined_preservation_checks.log` | `1cf86d7e3a9c11e4e42d248905e797a11c4cd9b222f273a08fb421e64baa7714` |
| `26_followup_scope_checks.log` | `2d47daed624e354f800f11fe429af879c1dbde26baa98b223f82bf21d8bb3c09` |
| `27_followup_independent_mixer_recompute.log` | `9e2d75ff39a21f3af62c4c16e5db88b3c9b96789228e4af16171c2e15b86d660` |
| `28_followup_summary_hashes.log` | `fc374f1bdc025c3c9c9e13f72cc43150ac1ba4fd6c5fefc2d642ad99ef9c5d8d` |

### 10.9 Final independent QA verdict (remediation reassessment)

**Criterion 5 PASS** on the remediated combined evidence.

Reasoning: The prior NOT MET finding was solely that owner COMP-1's unchanged
v1 composition fixture was not replayed/compared and the task authorization
did not authorize substituting the derived M3-strict fixture. That blocker is
now resolved: the owner-authorized remediation preserves the original base
compiled corpus byte-for-byte and adds the unchanged
`m2_representative_composition_v1` fixture as `v1_ntsc`/`v1_pal` cases with all
110 operations/order/cycles/addresses/values/open-bus inputs preserved exactly,
exact DMC/render-window/observations metadata, exact production-vs-rsemu status
read 0x20 at cycle 2,500,000, exact reset/final/primary/dense/fetch
comparisons, and honest documented pending-window/coincidence handling. All
independent reproductions passed: combined expected regenerates byte-identically
(`9ef5397e…`), base expected remains unchanged (`3860e9ab…`), `check` and
`check-comp1` return match, all negative mutations reject, tool 16/16, coverage
7/7, root reference 8/8 + 1 ignored helper, workspace 416 passed/0 failed/6
ignored, fmt/check/clippy clean. The root exhaustive mixer recompute
discrepancy is fixed, the v1 envelope threshold 0.92 is properly
fixture-specific and controlled, the derived compiled composition-to-audio
path continues to satisfy all required channel/construct/effect/loop/DMC
coverage, and no overclaim was found. Only a minor non-blocking trailing
resampler example wording nit remains.

This verdict is limited to M2 Criterion 5's technical/contract scope on this
evidence. It does **not** accept M2 overall, resolve ADR-006/Phase 0, approve
`BandLimitedBox4`, claim hardware/analog/filter truth, or authorize M3/M4.
M2 acceptance remains a separate owner decision. Pinned toolchain 1.100.1 is
still unavailable/unverified; host PCM expectations/metrics remain scoped to
the documented Linux/x86-64 system 1.101.0 environment.
