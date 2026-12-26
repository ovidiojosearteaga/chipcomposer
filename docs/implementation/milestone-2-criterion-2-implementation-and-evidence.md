# M2 Criterion 2 — Owner-Authorized Implementation and Verification Evidence

- **Date:** 2026-12-26
- **Scope:** Mandatory Milestone 2, Criterion 2 only (Independent Reference).
- **Owner authorization:** C2-D1 through C2-D8 recorded as approved in
  `docs/implementation/milestone-2-owner-decisions.md` §5.
- **Status:** **PASS** for M2 Criterion 2 on the owner-approved C2-D1–D8
  scope and documented exclusions (independent QA returned PASS after
  verifying the repaired fixture/evidence). This does not accept Milestone 2
  overall or change Criteria 1/3/4/5 acceptance decisions.

## 1. Production corrections implemented (C2-D2, C2-D3)

| Correction | Production files | Evidence / regression |
|---|---|---|
| Frame IRQ flag while inhibit set: flag raised at 4-step offsets 29828 and 29829 (PAL 33252/33253) regardless of inhibit, wrap 29830/33254 clears when inhibited or sets when uninhibited; inhibit gates IRQ line only | `crates/nes-hardware/src/frame.rs`, `crates/nes-apu/src/frame_counter.rs`, `crates/nes-apu/src/lib.rs` | AccuracyCoin commit `725a87f0` tests I–M (NTSC RP2A03G) + pinned rsemu/MesenCE agreement; `noise_frame_counter_trace.rs`, `region_matrix.rs`, `hardware_corrections.rs` |
| `$4015` frame-IRQ read-clear armed for next get cycle (get read +2, put read +1 on deterministic phase-0 even=get grid), set event wins on same cycle, same-cycle assertion read reports and leaves pending, chronological across jumped `advance_to` | `crates/nes-apu/src/frame_counter.rs`, `crates/nes-apu/src/lib.rs` | AccuracyCoin tests 6–7/E–H; `hardware_corrections.rs` get/put race, double-read, set-wins, partition/jump invariance |
| Triangle deterministic reset phase/step 0 and held DAC 15; timer divider free-runs while length/linear counters gate only sequencer step/output | `crates/nes-apu/src/triangle.rs`, `crates/nes-apu/src/lib.rs` | C2-D3 policy, NESdev Triangle/divider evidence and rsemu/MesenCE free-run agreement; `hardware_corrections.rs`, `pulse_triangle_reference.rs` |
| Noise `$400E` updates mode and period reload value only; current divider countdown preserved until next expiry | `crates/nes-apu/src/noise.rs` | NESdev APU glossary/divider rule + rsemu/MesenCE; `hardware_corrections.rs` mid-countdown/reload tests |
| Pulse sweep half-frame period update skipped when currently muted by `t<8` or target overflow `>0x7FF`; output mute unchanged | `crates/nes-apu/src/sweep.rs` | NESdev Pulse sweep muting + docs/01; `hardware_corrections.rs` low-timer/overflow tests |
| Retained C2-D3 uncertain policies: `$4017` mode/inhibit/flag-clear applied together at existing 3/4-cycle delayed effect; channel timers advance before same-cycle frame clocks | documented only, no behavior change | `docs/01-hardware-research.md`, `hardware_corrections.rs` retained-policy test; explicitly identified as unresolved in fixtures/documentation |

Additional contract/documentation fixes: `docs/01-hardware-research.md` updated
for all corrected hardware facts and noise/triangle reset-policy uncertainty;
`docs/16-api-contracts.md` §4 updated from the stale immediate read-clear rule to
the implemented next-get-cycle armed clear/set-wins contract; `docs/01` records
the noise divider reset-phase policy (full-period ChipComposer reset vs rsemu
comparison patch vs MesenCE diagnostic limitation).

## 2. Changed goldens and causal reasons (C2-D2)

All changed goldens were regenerated from production output only where the
approved corrections causally affect them; protected schedule/timeline/event/
DMC/frame/pulse fields were asserted unchanged.

| Golden / fixture | Previous SHA-256 | New SHA-256 | Causal correction |
|---|---|---|---|
| `crates/nes-apu/tests/fixtures/representative_trace_v1.json` | `296717f93dc057c1b6532630baa3071a2b6bbbfe1b098c2e6af344a384c7982d` | `0c1a84853a7ee3c75f2e334fe832545abe6fc9a46a76f5ec4fe3c22ce13ee082` | PCM digest `95b3219d…` → `e5250147…`: triangle reset output15/timer free-run and noise `$400E` countdown preservation |
| `crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json` | `02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1` | `543e726489fde75752e8dd0a350d2a77c396d97b6cf7dd9363597c4a286735f4` | Trace/Box4 PCM hashes+metrics and checkpoint triangle output/timer, noise timer/LFSR/output updated from same causal corrections; timeline/event/DMC/frame/pulse fields unchanged |
| `crates/nes-engine/tests/fixtures/m2_representative_composition_v2/composition.json` | `eb4d60e75e59f8c8d8e1088ce057236c3d8a3bf6636762d65b1a7e8aef9a1063` | `0d43b04bf02defe8dc1fb8266bfb316ffa9dcd3a38459f742089dd1dcea4ca38` | Same causal fields/hashes; timeline/operation-sequence/DMC/frame/pulse fields unchanged |
| `crates/nes-engine/tests/controller.rs` expected baseline | zero-output assumption | nonzero deterministic triangle held-DAC baseline `mix_channels(0,0,TRIANGLE_SEQUENCE[0],0,0)` | C2-D3 triangle reset held DAC 15 |

Field-level old/new PCM hashes and checkpoint changes are recorded in the
`m2_representative_composition*.rs` revision notes and test regeneration
helpers; `engine_golden.rs` consumes the refreshed APU fixture unchanged.
Protected old/new hashes: v1 timelines `97d626b8…` / `6a1ceaed…`, v2 timelines
`cab76953…` / `0970870c…`, v2 operation sequence `224d423b…`, DMC image
`2d47fbd7…` all unchanged.

## 3. Independent reference corpus inventory

### 3.1 Preserved DMC corpus (`verification/m2-rsemu-dmc/`)

- Pins: `rsemu-dev-nes 0.2.2` (checksum `14302a3f…cebf`, commit `f93443a9…3349`),
  `rsemu-core =0.2.3` (checksum `539a6bab…a2f2c`, commit `99e1469c…2248`), MIT,
  nested test-only workspace.
- Fixture `641ce945…9ac9` unchanged; expected output `e0577be8…2aa0` unchanged;
  lockfile `3f8aa9ba…13a2` unchanged.
- Comparator 2 tests / 0 mismatches; tool tests 8 passed.

### 3.2 New base-APU corpus (`verification/m2-rsemu-base-apu/`)

- Same exact rsemu pins/license/commit, standalone nested workspace with own
  lockfile `2fbdfbe3…77f7`, `#![forbid(unsafe_code)]`, no root dependency.
- Fixture `base_apu_reference_v1.json` SHA-256
  `84d53a20f9efe117a518bcaa8902e12e4c0b41c44a855c97a85257d91f684179`;
  expected output `base_apu_reference_v1.output.json` SHA-256
  `fbdad731190fd17c993baff1ea1d7a5801d3f69980e9adf2aff9e80a6cd17f13`;
  generated only by tool `generate`, `check` result `match`.
- 30 scenarios × NTSC/PAL cover: pulse duties 0–3, timer boundaries t=0/7/8/2047,
  envelope/length/enable, sweep P1/P2 negate/S=0/overflow/negative clamp/
  low-timer update skip; triangle reset phase0/DAC15, timer free-run/gating/resume,
  32-step sequence, linear/length/held DAC; noise 32767/93/31 sequences, mode
  switch, NTSC/PAL periods, `$400E` countdown preservation, envelope/length/output;
  frame 4-step/5-step full NTSC and PAL event positions, delayed `$4017` 3-cycle
  odd and 4-cycle even writes, M=1 immediate clocks, inhibited transient flag,
  read-clear get/put races, open-bus bit5; deeper DMC 17-byte IRQ, 65-byte
  `$FFFF→$8000` wrap, length/status, disable/restart preservation, mid-countdown
  `$4010`, loop/IRQ; combined five channels.
- Adapter uses public `Apu` save/load snapshot seam (`nes.apu` v4, 171 bytes)
  with fail-closed pinned reset patch: noise timer=1 APU tick (full-period
  alignment), DMC bits_remaining=1, DMC timer=213 NTSC/198 PAL; public component
  `load` extraction for all channels/frame; synchronous APU-side DMC service
  policy. Shared reset/service/order policies documented as comparison inputs,
  not hardware truth.
- Explicit C2-D3 exclusions documented in fixture/tool metadata/README: `$4017`
  pending-window immediate-vs-delayed behavior (observations only at/after
  effective cycle), frame-clock vs channel-timer same-cycle ordering (safe periods/
  checkpoints; unresolved policy identified), plus C2-D8 exclusions.
- Mixer quantitative comparison (C2-D4): production primary formula preserved;
  rsemu lookup tables stored in expected; exhaustive 8,388,608 combinations:
  max absolute delta 456 i16 units; mean abs 140,253,822 µs; RMS 170,298,517 µs;
  max relative 45,151 ppm; mean relative 7,426 ppm; RMS relative 9,194 ppm;
  exact matches 17,695; correlation 999,584,678 ppb. Labeled quantitative/
  diagnostic, not exact equality.
- Shared-algorithm PCM (C2-D5): bounded fixture all five channels incl. DMC,
  NTSC/PAL at 44.1/48 kHz, Trace and provisional BandLimitedBox4, 96 frames;
  reference expected computed by tool from rsemu digital states using documented
  primary mixer + rational phase/oversample algorithm; full values/hashes compared
  exactly. Not independent filter validation; Criterion 5 remains separate.
- Tool tests 10 passed; comparator 4 passed (hash/schema, digital exact, mixer
  exhaustive bounds, shared-algorithm PCM exact).

### 3.3 Reproducible MesenCE CPU-emitted probe corpus (`verification/m2-mesence-probe/` + new comparator)

- MesenCE 2.2.1 external GPL-3.0, source commit `20ba206c…`, source archive SHA
  `10ee4c0e…`, Linux release zip `c88ff4d2…`, extracted binary
  `64bc63dc…`, verified/run headlessly with portable `settings.json`; no GPL
  binary/source vendored or linked.
- Project-owned Rust-only generator `gen_probe_rom.rs` (SHA
  `82a577fd…81a4`), deterministic NROM `.nes` `cb11894d…054e` (rerun byte-identical),
  Lua adapter `e5fd4b91…8956`, settings `44136fa3…ff8a`.
- Expected traces from actual pinned MesenCE runs, deterministic reruns:
  NTSC `aedbd0df…f638`, PAL `7c1b84cd…5cef1`. Historical pre-existing MesenCE
  pulse traces/test remain untouched and labeled non-regenerable historical
  evidence.
- Comparator verifies all hashes/metadata/schedules and exact aligned surfaces:
  writes/read schedule, `$4015` status/bit5 passthrough, `$4018/$4019` test-mode
  reads, pulse1/2, post-activation triangle, direct DMC markers, settled
  frame/status (2 tests, 0 included mismatches). Explicitly labeled non-failing
  diagnostics: noise reset phase (MesenCE timer0 early shift vs ChipComposer
  full-period timer4; rsemu base corpus primary exact noise oracle), triangle
  reset held DAC (15 vs 0 policy), strict DMC DMA/service timing, `$4017`
  pending-window/ordering, raw non-equivalent internals. AccuracyCoin remains
  external MITNC-1.0 cited evidence only.

## 4. Reproducibility and verification results

Toolchain: system `cargo/rustc 1.101.0`; repository pins `1.100.1` (not
installed, no rustup) — reported as environment limitation, not pinned-toolchain
verification.

| Command | Result |
|---|---|
| `cargo test -p nes-apu --locked --test m2_rsemu_base_apu_reference -- --nocapture` | 4 passed, 0 failed |
| `cargo test -p nes-apu --locked --test m2_rsemu_dmc_reference -- --nocapture` | 2 passed, 0 mismatches |
| `cargo test -p nes-apu --locked --test m2_mesence_probe_reference -- --nocapture` | 2 passed, 0 included mismatches |
| `cargo test -p nes-apu --locked --test m2_mesen_pulse_reference` | 1 passed |
| `cargo test -p nes-apu --locked --test hardware_corrections` | 11 passed |
| `cargo test --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --locked` | 10 passed |
| `cargo run --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --locked -- check ...` | `result=match`; fixture/base output hashes above |
| `cargo test --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked` | 8 passed |
| `cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- check ...` | `result=match`; hashes above |
| `sha256sum -c verification/m2-mesence-probe/SHA256SUMS.txt` | all OK |
| `cargo test -p nes-apu --locked` | all passed (includes 97 + new tests) |
| `cargo test -p nes-hardware --locked` | 16 passed |
| `cargo test -p nes-engine --locked` | 49 passed, 2 ignored regeneration helpers |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo check --workspace --locked` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | 370 passed, 0 failed, 3 ignored regeneration helpers |

Nested tool format/clippy also passed for both rsemu workspaces.

## 5. Scope and exclusions (C2-D8)

Criterion 2 covers reproducible independent digital base-APU and deeper-DMC
comparison, per-channel/frame/status/DMC exact traces, quantitative mixer bounds,
and shared-algorithm PCM. Explicit limitations/exclusions are documented in each
tool README and fixture metadata:

- CPU/DMC DMA halt/dummy/alignment/stall timing and physical bus arbitration
  remain outside the M2 APU-only observer scope; APU-side modeled reader fetch
  and synchronous service are declared shared comparison policies.
- `$4011` same-cycle timer-clock collision remains unmodeled per NESdev
  uncertainty and docs/01 §7.1.
- Early letterless 2A03 noise variants remain outside the default NTSC/PAL
  profile.
- Analog/RC filter and physical-console output truth are not claimed; PCM
  comparison is explicitly shared-algorithm only and Criterion 5 remains separate.
- Unresolved hardware timing (`$4017` pending-window inhibit/mode split, frame-
  clock vs channel-timer ordering, physical reset/divider phases) is documented
  as declared policy/uncertainty and excluded from exact pass/fail coincidences,
  not silently normalized.
- MesenCE probe is a supplementary reproducible CPU-emitted corpus; rsemu is the
  primary exact noise/base-APU oracle under declared shared reset policies.

These exclusions do not redefine the original acceptance contract; they match
the owner-approved C2-D1–D8 conditions and the APU-only M2 scope.

## 5.1 Final fixture repair evidence (post-QA finding)

Independent QA found two base-corpus fixture defects that were corrected before
final acceptance: combined/PCM scenarios now enable `$4015=0x1F` before length
loads so all five channels are dynamically active (NTSC event counts pulse1 12,
pulse2 10, triangle 140, noise 4, DMC 9; PAL DMC 11; varied PCM values across
all region/rate/mode cases), and `noise_normal_seed_then_short_31` checkpoints
were moved to true shift #30 (cycle 59076, LFSR `0x0E6F`) and #31 (cycle 59080,
LFSR seed `0x0737`). Fail-closed tool/comparator assertions now require nonzero
transitions on all five channels in the combined scenario and dynamic PCM
variation. Regenerated fixture SHA-256
`84d53a20f9efe117a518bcaa8902e12e4c0b41c44a855c97a85257d91f684179`,
expected-output SHA-256
`fbdad731190fd17c993baff1ea1d7a5801d3f69980e9adf2aff9e80a6cd17f13`;
lockfile unchanged. Tool tests 10 passed; comparator 4 passed.

## 6. Independent QA

Final independent QA (fresh read-only verification) returned **PASS** for
**M2 Criterion 2 (Independent Reference)** on the owner-approved C2-D1–D8 scope
and documented exclusions. QA independently reproduced: base-APU tool 10 tests
and `check result=match` / byte-identical `generate`; comparator 4 tests; DMC
tool/check and preserved hashes; MesenCE probe `SHA256SUMS` all OK and pinned
trace hashes; `cargo fmt --all -- --check`; `cargo check --workspace --locked`;
`cargo clippy --workspace --all-targets --locked -- -D warnings`; and
`cargo test --workspace --locked --no-fail-fast` = **370 passed, 0 failed,
3 ignored**. QA verified the post-finding repairs: combined/PCM scenarios truly
exercise all five channels dynamically, noise shift #30/#31 checkpoints are at
cycles 59076/59080 with LFSR 0x0E6F/0x0737, and fail-closed tests enforce those
properties. QA found no remaining blocking fixture/evidence defect or
contradiction.

Toolchain note: QA ran on system rustc/cargo `1.101.0`; repository pins
`1.100.1` which is unavailable here (no rustup). This is an environment
limitation recorded consistently, not a pinned-toolchain claim. QA's PASS does
not change or accept Criteria 1, 3, 4, or 5, and does not accept M2 overall.
