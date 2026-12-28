# M2 Criterion 5 — Representative Composition Reference Implementation and Verification Evidence

- **Date:** 2026-12-26
- **Scope:** Mandatory Milestone 2, Criterion 5 only: “Representative
  composition render matches established reference under documented
  digital/filter comparison”, with owner decisions **COMP-1 / COMP-2 / COMP-3**
  and the C2-D1–D8 shared comparison policies reused by the test-only reference
  tool.
- **Status:** **PASS on the documented scope below.** Independent QA first
  returned NOT MET because owner COMP-1's unchanged v1 composition input was not
  replayed; the combined corpus now includes the unchanged v1 fixture with
  exact operation/status-read/DMC/render metadata and independent QA returned
  **PASS** after independent reproduction
  (`milestone-2-criterion-5-independent-qa.md` §10). This does **not** accept
  Milestone 2 overall, resolve ADR-006 or Phase 0, approve `BandLimitedBox4`,
  or change Criteria 1–4.
- **Reference corpus:** [`verification/m2-c5/`](../../verification/m2-c5/README.md)
  (nested test-only rsemu tool, compiled + COMP-1 inputs, expected outputs,
  assets, reproduction commands, raw QA logs, hashes).
- **Independent QA:** [`milestone-2-criterion-5-independent-qa.md`](milestone-2-criterion-5-independent-qa.md)
  (prior NOT MET §1–§9 preserved; final remediation reassessment and PASS §10).

## 1. Files added and changed

No production code, public API, root `Cargo.toml`/`Cargo.lock`, C1–C4 fixture,
or existing C1–C4 evidence was modified. The tracked diff is empty; all C5
files are new:

| Path | Purpose |
|---|---|
| `verification/m2-c5/Cargo.toml`, `Cargo.lock`, `.gitignore` | Standalone nested test-only workspace; exact pinned rsemu/serde/sha2/hex dependencies; own lockfile; `unsafe_code = "forbid"`; `/target` ignored |
| `verification/m2-c5/src/lib.rs`, `main.rs`, `tests.rs` | Base compiled-corpus reference tool (`generate`/`check`), 8 tests |
| `verification/m2-c5/src/comp1.rs`, `src/comp1/tests.rs` | Combined compiled + owner COMP-1 unchanged-v1 reference tool (`generate-comp1`/`check-comp1`), 8 tests |
| `verification/m2-c5/fixtures/c5_composition_ntsc.json`, `c5_composition_pal.json` | Source representative domain composition fixtures derived from the M3 strict fixture with documented limited changes (`ticks_per_row` `[3,2]`, triangle row-8 MIDI `53→54`, metadata text, PAL `rp2a07`) |
| `verification/m2-c5/assets/samples/60/*` | Checked-in DMC source/converted assets matching the source fixture hashes |
| `verification/m2-c5/fixtures/c5_reference_input_v1.json`, `expected/c5_reference_v1.output.json` | Preserved base compiled-corpus reference input/expected output (byte-identical to the originally verified compiled corpus) |
| `verification/m2-c5/fixtures/c5_reference_input_v1_comp1.json`, `expected/c5_reference_v1_comp1.output.json` | Combined corpus: compiled composition cases + COMP-1 unchanged `m2_representative_composition_v1` NTSC/PAL manual timeline cases; root comparator consumes this pair |
| `verification/m2-c5/README.md` | Provenance, shared policies/exclusions, comparison metrics/tolerances, commands, artifact hashes, limitations |
| `verification/m2-c5/qa_logs/` | Independent QA raw logs (prior and follow-up), hashes in QA report |
| `crates/nes-engine/tests/m2_criterion5_composition_coverage.rs` | 7 production-path coverage/regression tests (compiled composition + COMP-1 v1 fixture/input/read reproduction, timing exclusion audits) |
| `crates/nes-engine/tests/m2_criterion5_reference.rs` | Root comparator (no rsemu dependency): strict artifacts/hashes, production recompilation, exact digital/loop/v1/status-read/fetch comparisons, per-frame mixer bound, host metrics/negative controls, root exhaustive mixer recomputation |
| `verification/m2-c5/SHA256SUMS.txt` | SHA-256 manifest for all C5 verification artifacts and QA logs (excluding ignored build output) |

## 2. Independent reference and provenance

- **Reference:** `rsemu-dev-nes 0.2.2` (checksum
  `14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf`, commit
  `f93443a9a9f0514a8023c0f27938120e2af23349`, MIT) and exact `rsemu-core 0.2.3`
  (checksum `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c`,
  commit `99e1469cc66d76f4ad72d25d65e1284f890a2248`, MIT), the C2-D1 approved
  independent digital oracle. `rsemu-cpu-mos6502` is a lock-only optional entry
  and is not enabled or built.
- **Isolation:** standalone nested workspace with its own lockfile
  (`4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d`), no root
  crate/rsemu dependency in production or root tests, no vendored third-party
  source, `#![forbid(unsafe_code)]`; no GPL adoption.
- **Independence:** the tool consumes only checked-in register-operation/DMC
  memory inputs (production-compiled for the derived composition; unchanged v1
  fixture operations for COMP-1). Expected outputs are generated only by the
  tool; neither production renderer output nor the v1 fixture's local own
  goldens are used as independent expected evidence. The root comparator
  consumes checked-in artifacts and production public APIs with no rsemu
  dependency.
- **Shared comparison policies (explicit, not hardware truth):** reused
  C2-approved deterministic reset/phase (`put-phase=1`, noise timer=1 APU tick,
  DMC timer 213/198, DMC bits_remaining=1, triangle phase 0/output 15),
  synchronous APU-side DMC byte-service, event/operation ordering, and
  documented loop-enabled schedule; C2-D3 `$4017` pending-window and
  frame-clock/channel-timer ordering policies remain retained exclusions, with
  fail-closed guards/audits (see §4).
- **What the reference validates and does not validate:** independent rsemu
  channel/frame/DMC digital behavior, quantitative combined mixer, per-frame
  combined output under the shared schedule, and rsemu's own host-audio
  different-renderer PCM metrics under the exact input schedules. It does not
  validate domain→compiled-operation compiler semantics, effect interpretation,
  CPU/DMA/stall/bus/OAM timing, physical reset-phase conformance, analog
  hardware truth, ChipComposer's filter/pole transfer function, or
  cross-platform floating-point identity.

## 3. Representative composition path and COMP-1 exact v1 input

### 3.1 Derived M3-strict compiled composition (actual composition-to-audio path)

- Source fixtures differ from `m3/strict_project.json` only in metadata text,
  song 2 `ticks_per_row` `[6,4,5]→[3,2]`, triangle pattern 6 row 8 MIDI
  `53→54`, and PAL `hardware.model` `rp2a03→rp2a07`.
- Compiled through the production `nes_engine::compile_song` (compiler v2) with
  the injected test-driver v1 profile, provisional builtin effect registry, and
  checked-in assets; root test recompiles and asserts exact equality of
  region/hardware/compiler/identity/timeline hashes, duration, loop range,
  diagnostics, every operation, and DMC bytes with the input fixture.
- Feature coverage verified by 7 production-path tests: all five channels
  (Pulse 1/2, Triangle, Noise, DMC), notes, empty/effect-only rest rows, cuts,
  releases, legato, instruments and macros, all four strict effects
  (`pitch.slide_up`, `pitch.slide_down`, `pitch.bend`, `volume.set`), pattern
  reuse across Main order 0/1 and Tail, section/order transitions, all three
  loop scopes (song/section/order with selected range), preserved tail
  operations, DMC assets/register writes/looped fetches across every byte, and
  nonzero/transitioning output for all channels. Renderer/output path is
  production `render_offline`/`TimelineContext`/`Apu`.

### 3.2 COMP-1 unchanged `m2_representative_composition_v1`

- The original fixture
  `crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`
  remains unchanged at SHA-256
  `543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4`.
- Combined input `v1_ntsc`/`v1_pal` cases reproduce all **110** operations in
  exact original array order: 109 writes plus the `read_status` at cycle
  2,500,000 with `open_bus=0x20`; 15 distinct cycles including 14 tied groups
  and 19 ordered cycle-0 writes; no retiming, projection, sorting, insertion,
  or removal; 33-byte DMC image base `$C000` sha
  `2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5`; declared
  end 2,600,000; render windows 44,100 Hz, NTSC 64,064 / PAL 68,964 frames;
  original observation metadata preserved.
- The single `$4015` read at cycle 2,500,000 with open-bus `0x20` returns
  **0x20** in both rsemu and production and is compared exactly. `cycle0_setup`
  full state is metadata-only under the documented C2-D3 `$4017` pending window
  `[0,4)` (cycle-0 operations are still replayed unchanged); exact full-state
  checkpoints start at cycle ≥4 and include observations
  799999/1599999/2399999/2600000 and all operation cycles ≥4.
- The unchanged v1 schedule has four conservative NTSC triangle-timer/frame-clock
  coincidences (`2341657, 2349115, 2356573, 2364031`; 0 PAL). They are not
  retimed or excluded: all four have exact full-state checkpoints and show no
  observable rsemu-vs-production divergence; documented as retained C2-D3
  policy observations, not general proof. `$4011`/DMC-clock audits report writes
  `[0, 2450000]` and 0 collisions (NTSC 24,402 / PAL 26,377 clocks).

## 4. Comparison layers, metrics, and results

### 4.1 Exact digital comparison (no tolerance/cycle shift/normalization)

- **Compiled composition:** reset/final, 325/355 primary full-state checkpoints
  (all operation cycles ≥4, stride, final), dense exact five-channel
  output/status coverage every ≤512 cycles (NTSC 4,149 / PAL 4,617 checkpoints,
  max gap 512), 585/700 exact DMC fetch completions, six looped full-state
  checkpoints per region via production loop-enabled `TimelineContext` +
  replay seek. All five channels show nonzero values/transitions.
- **COMP-1 v1:** reset/final, 340/336 primary full-state checkpoints (all
  operation cycles ≥4, fixture observations, four NTSC coincidence cycles,
  stride, declared end), dense outputs/status (NTSC 5,100 / PAL 5,096, max gap
  512), 2,828/3,058 exact DMC fetch completions, exact status read `0x20`.
- **Timing guards/audits:** `$4017` pending window fails closed for
  observations/reads/sample targets; compiled unlooped+looped frame-clock/timer
  audit 1,116 events with 0 collisions; `$4011`/DMC-clock audits zero
  collisions both regions/schedules.
- **Interpretation:** exact agreement validates rsemu under shared C2
  boundaries, not physical hardware or ChipComposer reset/service policy.

### 4.2 Combined nonlinear mixer (quantitative/diagnostic)

- Exhaustive C2-D4 comparison over all 8,388,608 legal channel combinations
  using stored rsemu Q16 lookup tables and ChipComposer's primary NESdev integer
  micro formula: `max_abs_delta=456`, mean abs 140,253,822 µs, RMS 170,298,517
  µs, max relative 45,151 ppm, mean 7,426 ppm, RMS 9,194 ppm, exact matches
  17,695, correlation 999,584,678 ppb.
- Root comparator now independently recomputes all 11 metrics/bounds over
  8,388,608 combinations with production `nes_apu::mix_channels` and requires
  exact equality; classification remains quantitative/diagnostic, not exact
  equality/hardware truth.
- Shared-schedule per-frame combined-mixer arrays: 12 results across
  NTSC/PAL, Trace/BandLimitedBox4, unlooped/looped compiled + unlooped v1;
  718,816 total frames, global max absolute delta **455 ≤ 456** (0 over bound).

### 4.3 PCM/filter comparison (independent different-renderer metrics/tolerances)

- Reference path: rsemu's own `NesAudio` → `AudioStream` (`SampleFormat::S16`)
  with nonzero sample-buffer capacity and zero-drop assertions; source rates
  `9843750/11` NTSC / `53203425/64` PAL, centering `(q16-32768) as i16`, f32
  first-order poles `[HP 90 Hz, HP 440 Hz, LP 14 kHz]` at APU rate, rational box
  decimator phase 0, variable complete-input windows, trailing partial window
  not flushed (host frames production or production−1, recorded per result).
- Root comparison: equal prefix; fail-closed required 34,848-frame minimum;
  1,024-frame warm-up; identical 400–2500 Hz zero-phase FFT brick-wall band-pass
  (zero-padded 2^16); central 32,768-frame analysis window; ±32 lag search with
  `|lag| ≤ 8`; DC removal; waveform Pearson correlation, 256-frame RMS-envelope
  correlation, Hann-windowed spectral-band cosine/max delta over
  `[400,600,850,1150,1500,1900,2500]` Hz, RMS/peak relative error.
- Compiled thresholds: lag ≤8, correlation ≥0.80, envelope ≥0.97, spectral
  cosine ≥0.95, max band delta ≤0.16, RMS error ≤0.45, peak error ≤0.50
  (baselines and 5 negative controls per row documented in README §8; all
  negative controls fail). COMP-1 v1 uses the same thresholds except a
  documented fixture-specific envelope ≥0.92 (baseline min 0.947382, nearest v1
  negative control 0.668682); all 40 v1 negative-control rows fail. Baseline
  values match README §8 and QA reproduction.
- Classification: different-renderer filtered PCM metric comparison only; not
  bit-identical PCM, not ChipComposer filter validation, not analog/hardware
  truth; `BandLimitedBox4` remains provisional.

## 5. Exact artifact hashes

| Artifact | SHA-256 |
|---|---|
| Base reference input `c5_reference_input_v1.json` (95,380 B) | `95ab28cdc68cc7df42a87293a5dfcc3dfd66219664f3ffb80fb815ddec7e96ed` |
| Base expected output `c5_reference_v1.output.json` (7,518,937 B) | `3860e9ab7c82d12c245c3a899d6580905d21d17f9fe2370a8d63ec2fb8df4438` |
| Combined input `c5_reference_input_v1_comp1.json` (127,772 B) | `18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9` |
| Combined expected output `c5_reference_v1_comp1.output.json` (15,786,059 B) | `9ef5397e1abe26061750bc2d858e3522e3a0887f39c01bf07668166afbe285fa` |
| Source NTSC composition | `e4e68c2f099d765209ef985a76a67250a2ffe06251f93778908e8323503b292b` |
| Source PAL composition | `6421d32509afbf6d8d18825ea281dc0601783585cce0a6d98858cfa70e3bea40` |
| Unchanged original v1 fixture | `543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4` |
| `source.wav` / `ntsc.dmc` / `pal.dmc` | `b3a8bdfc…0914e` / `8bc2f934…1a5e` / `33d2db65…0538` |
| Tool lockfile `Cargo.lock` | `4f3c20876629f1807280e09a796136a5122ed8115644e2bf1000ca5aebcbbe2d` |

Compiled identities: NTSC timeline
`6978ae679038b20275e002ded243e3d7b8071ea0c55edaf1100c081c68ceb723`, identity
`746e63211974d61aa19c4c3cd3b70b0683076ba3553ff83ee81dfe29bab97d85`; PAL
timeline `57cc45107779f20866e9f1a08fa07f2a786a55e419ce90b92b9f25b4304c563a`,
identity `62378b46c686709830269292118606e87a9dec60cae71d0bb41231101959bdd8`.

## 6. Commands executed and observed results

Toolchain: system `rustc/cargo 1.101.0`; repository pins `1.100.1` which is
unavailable here (no `rustup`). This is an environment limitation, not a
pinned-toolchain verification.

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo check --workspace --locked` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | **416 passed, 0 failed, 6 ignored** |
| `cargo test --manifest-path verification/m2-c5/Cargo.toml --locked` | **16 passed, 0 failed** |
| `cargo fmt --manifest-path verification/m2-c5/Cargo.toml -- --check` | exit 0 |
| `cargo clippy --manifest-path verification/m2-c5/Cargo.toml --all-targets --locked -- -D warnings` | exit 0 |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- check ...` | `result=match`; base hashes above |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- generate-comp1 ... /tmp/...` + `cmp` | byte-identical to checked-in combined expected |
| `cargo run --release --manifest-path verification/m2-c5/Cargo.toml --locked -- check-comp1 ...` | `result=match`; combined hashes above |
| `cargo test -p nes-engine --locked --test m2_criterion5_composition_coverage -- --nocapture` | **7 passed, 0 failed** |
| `cargo test -p nes-engine --locked --test m2_criterion5_reference -- --nocapture` | **8 passed, 0 failed, 1 ignored** (`regenerate_c5_reference_input_fixture` helper) |
| `sha256sum -c verification/m2-c5/SHA256SUMS.txt` | all OK (after manifest generation) |

Ignored workspace tests (6): two composition-fixture regeneration helpers, one
domain golden regeneration helper, the C5 combined reference-input regeneration
helper, and two host-dependent hardware tests.

## 7. Independent QA

Independent QA (`docs/implementation/milestone-2-criterion-5-independent-qa.md`)
first returned **NOT MET** because COMP-1 unchanged v1 input was absent, while
reproducing all technical derived-fixture evidence. After remediation, QA
independently reproduced the base/combined artifacts, negative mutations,
recompilation/unchanged-v1 equality, digital/read/collision evidence,
root/server exhaustive mixer recompute, per-frame bound, host metrics and
negative controls, tool/coverage/root/workspace tests, and fmt/check/clippy.
QA's final verdict is **Criterion 5 PASS** on the documented combined evidence
(§10); raw QA logs are under `verification/m2-c5/qa_logs/` with hashes in the
QA report. QA noted one non-blocking documentation nit: the
`HOST_AUDIO_TRAILING_NOTE` example overgeneralizes v1 44.1 kHz frame counts
(per-result tables and limitations are accurate).

## 8. Limitations and exclusions

- No CPU/PPU/bus/OAM-DMA/stall/game-cycle timing; no expansion/Dendy/early
  noise variants; no physical reset-phase or analog hardware truth.
- Shared reset/phase/service/order/loop policies are comparison inputs aligned
  with C2-D3; `$4017` pending-window and frame-clock/timer ordering exclusions
  remain explicit; v1 cycle-0 setup is metadata-only; four v1 NTSC
  coincidences are exact-checkpointed non-divergent, not generalized proof;
  `$4011` collisions remain outside scope and are audited absent.
- Independent reference consumes compiled operations, not compiler semantics;
  root recompilation only proves production reproduces the pinned input.
- Compiled derived composition has zero `$4015` reads; COMP-1 v1 exercises one
  exact read/open-bus at 2.5M, not a full `$4015` race suite (C2 covers those).
- Looped full-state checkpoints are sparse (6/region); full-horizon looped
  evidence is per-frame quantitative ≤456; host PCM filter metrics are
  unlooped-only and finite-window/band-passed.
- Host expected bytes/metrics depend on rsemu f32 host audio and f64 FFT/sqrt
  on the documented Linux/x86-64 system 1.101.0 environment; cross-platform
  bit identity is not claimed. Pinned toolchain 1.100.1 is unverified.
- `BandLimitedBox4` remains provisional; no bit-identical PCM, filter-truth,
  or analog-console claim is made.
- The preserved base corpus and combined COMP-1 corpus duplicate compiled-case
  evidence; both are pinned and independently checked. `rsemu-cpu-mos6502` is
  lock-only/not built.
- Criterion 5 PASS is on this documented scope only. Overall Milestone 2
  acceptance remains a separate owner decision; ADR-006, Phase 0, M1, M3/M4,
  GUI/export/driver gates are unchanged.
