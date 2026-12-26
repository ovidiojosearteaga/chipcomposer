# M2 rsemu Base-APU Reference Verifier

**Status:** test-only reference tool. This is a standalone nested Cargo workspace
(`verification/m2-rsemu-base-apu/Cargo.toml`) and is not a root workspace member
or application dependency. It does not select a production APU, resolve
ADR-006, approve a driver, or make a hardware-truth/analog-console claim. The
preserved DMC verifier in `verification/m2-rsemu-dmc/` is untouched.

This work implements the owner-approved Criterion 2 decisions recorded in
`docs/implementation/milestone-2-owner-decisions.md` and
`docs/implementation/milestone-2-criterion-2-owner-decision-request.md`:
**C2-D1** (pinned rsemu primary independent digital oracle and sibling workspace
layout), **C2-D4** (preserve ChipComposer primary mixer formula; exhaustive
quantitative/diagnostic comparison with computed/pinned bounds, not exact
equality), **C2-D5** (exact digital comparisons and bounded shared-algorithm
PCM, keeping `BandLimitedBox4` provisional and Criterion 5 separate), and
**C2-D7** (document shared reset/service/ordering/initialization policies and
independence limits; preserve DMC evidence).

## 1. Claim and scope

The tool produces deterministic digital reference traces for the original NTSC
RP2A03 and PAL RP2A07 base APU using the pinned isolated oracle:

- `rsemu-dev-nes` 0.2.2, and
- exact `rsemu-core` 0.2.3.

It covers the five base-APU channels (pulse 1, pulse 2, triangle, noise, DMC),
automatic frame counter and `$4015` status/reads/peeks, deeper DMC reader/output
behavior, a quantitative cross-formula mixer diagnostic, and a bounded
shared-algorithm canonical PCM comparison. It is an independent digital oracle,
**not absolute hardware truth**; exact digital matches validate rsemu's
independent implementation under the declared comparison policies below, not
ChipComposer's reset/service/ordering policy choices against hardware or another
model.

Scope exclusions: CPU/PPU/bus/OAM-DMA arbitration, DMA halt/dummy/alignment/
get choreography, CPU stalls, game-cycle timing, `$4011` collision, early 2A03
noise variants, Dendy/expansion audio, analog RC filter truth, and physical
reset-phase conformance. No emulator PCM is presented as hardware truth.

## 2. Provenance and dependency boundary

| Item | Pinned value |
|---|---|
| Reference crate | `rsemu-dev-nes` `0.2.2` |
| crates.io checksum | `14302a3f69d46e5cfd15c88a10f0403a19abd26862cf40a1bb36cd439e57cebf` |
| Git commit | `f93443a9a9f0514a8023c0f27938120e2af23349` |
| License | MIT |
| Required dependency | `rsemu-core` `=0.2.3` |
| crates.io checksum | `539a6bab7cc6d3f0a06deb3c6742b084f48b8c23258efa745a7224085b9a1f2c` |
| Git commit metadata | `99e1469cc66d76f4ad72d25d65e1284f890a2248` |
| License | MIT |
| Tool-local lockfile | `Cargo.lock` sha256 `2fbdfbe3f79aea9472afc6546ca3869c5611281d194021d5cefc4be9c2ce77f7` |

The tool uses the same exact registry pins as the preserved DMC tool:
`serde =1.0.230`, `serde_json =1.0.154`, `sha2 =0.11.3`, `hex =0.4.3`, plus
`rsemu-dev-nes =0.2.2`, `rsemu-core =0.2.3`. Upstream uses a caret requirement
for `rsemu-core`; this workspace adds a direct exact `rsemu-core = "=0.2.3"`
dependency and commits its own `Cargo.lock`. `cargo tree --locked` shows only
`rsemu-core 0.2.3`, `rsemu-dev-nes 0.2.2`, and the serialization/hash
dependencies; the optional upstream `rsemu-cpu-mos6502` is not an enabled
feature/build. No third-party crate source or license files are vendored or
copied. The tool-local manifest forbids unsafe code (`[lints.rust]
unsafe_code = "forbid"`) and `src/lib.rs` has `#![forbid(unsafe_code)]`.

The root comparator test
`crates/nes-apu/tests/m2_rsemu_base_apu_reference.rs` consumes only the
checked-in fixture and expected output and has no rsemu build dependency.

## 3. Fixture format and corpus

Fixture: `fixtures/base_apu_reference_v1.json` (schema version 1, sha256
`84d53a20f9efe117a518bcaa8902e12e4c0b41c44a855c97a85257d91f684179`).
Expected output: `expected/base_apu_reference_v1.output.json` (sha256
`fbdad731190fd17c993baff1ea1d7a5801d3f69980e9adf2aff9e80a6cd17f13`).

The fixture is versioned cycle-stamped JSON with `deny_unknown_fields` schema:

- `schema_version`: must be `1`.
- `fixture_id`, `description`, and `timing_policy_exclusions[]`: explicit
  fixture metadata documenting retained C2-D3 policy exclusions.
- `scenarios[]`: each has `id`, `description`, sparse `dmc_memory` segments
  (`base`, non-empty `bytes`; sorted, disjoint, non-crossing `$FFFF`),
  `end_cycle` (inclusive), optional `include_output_events` (default true), and
  cycle-ordered `ops[]`.
- `ops[]` kinds:
  - `write`: `{cycle, address, value}` allowed only for `$4000-$4008`,
    `$400A-$4013`, `$4015`, `$4017`.
  - `read`: `{cycle, address: 16405 ($4015), open_bus, label}` records exact
    `Apu::read(0x15, open_bus)` with open-bus bit 5 participation.
  - `observe`: `{cycle, label}` records `$4015` peek (no side effects) and all
    five channel output levels.
  - `checkpoint`: `{cycle, label}` records exact public-getter state snapshots
    for pulse 1, pulse 2, triangle, noise, DMC, frame counter, plus status peek.
- `pcm_fixture`: bounded shared-algorithm PCM schedule (`dmc_memory`, cycle-0
  `writes[]`, `frames`, `sample_rates[]`, `modes[]`).

Every scenario runs for both regions in order (`ntsc`, then `pal`). Same-cycle
operations preserve listed order. Cycle-0 multiple writes and same-cycle
`$4015` operations are abstract APU-level inputs, not CPU-emittable/hardware
timing evidence.

### Corpus scenarios (30 scenarios × 2 regions)

| Area | Scenario id(s) | Coverage |
|---|---|---|
| Pulse duties/low timer | `pulse_duties_and_low_timer`, `pulse_timer_2047_boundary` | Duties 0–3 including inverted duty 3, t=8 audible, t=7/t=0 mute, output transitions/observations/checkpoints; 11-bit timer boundary t=2047 with non-muting sweep setup and large-period duty transitions at cycles 2/4098/8194/12290/16386. |
| Pulse envelope | `pulse_envelope_decay_loop_start_constant` | Nonconstant decay, loop wrap 15→0→15, `$4003` start restart, pulse 2 constant volume. |
| Pulse length/halt | `pulse_length_halt_enable_status` | Half-frame decrement, halt stays, `$4015` disable clear, load discard while disabled, re-enable/load, status/open-bus bit 5. |
| Pulse sweep | `pulse_sweep_negate_and_s0`, `pulse_sweep_overflow_disabled_and_low_timer_skip`, `pulse_sweep_divider_reload_m1`, `pulse_sweep_negative_target_s0` | P1 ones-complement vs P2 twos-complement negate; S=0 targets; overflow muting with disabled sweep; low-timer t<8 update skip; negative clamp target; P=2 divider/reload via immediate M=1 half clocks; no timer-expiry coincidence at effective cycles. |
| Triangle | `triangle_reset_gating_resume_linear_control`, `triangle_32_step_sequence`, `triangle_length_holding_dac_status` | Reset step0/output15; gated timer free-run and resume phase; linear reload/decrement/control flags; 32-step sequence; length hold/held DAC/resume; status bit 2; timer expiries chosen away from frame effective cycles. |
| Noise | `noise_normal_full_cycle_32767`, `noise_short_93`, `noise_normal_seed_then_short_31`, `noise_period_region_mid_countdown_and_mode_switch`, `noise_output_gate_envelope_length_status` | Normal full 32,767 cycle (digest/checkpoints), short 93, normal seed→short 31 (short shift #30 at 59076 non-seed `0x0E6F`, #31 at 59080 seed `0x0737`), mode switch preserves LFSR, NTSC/PAL period indices 2/15, `$400E` mid-countdown preservation and new-period reload, envelope decay/length/output gate/status. |
| Frame/status NTSC/reset | `frame_four_step_inhibit_transient_and_open_bus`, `frame_five_step_events_and_m1`, `frame_uninhibited_read_clear_races_and_same_cycle_assertion`, `frame_inhibit_write_clears_set_flag` | 4-step/5-step positions, delayed `$4017` writes + immediate M=1 clocks observed after effective cycle, inhibit transient flag at 29828–29830, wrap clear, same-cycle assertion read, get/put read-clear races, open-bus bit 5. |
| Frame/status PAL | `frame_pal_five_step_events_and_m1`, `frame_pal_four_step_events_and_transient`, `frame_pal_uninhibited_read_clear_races` | PAL base+4 five-step checkpoints at 8317/16631/24943/33257/41569/41570 (fifth quarter+half and wrap); PAL base+4 four-step channel transitions at 8317/16631/24943 and transient flag at 33256–33258 with wrap clear; PAL uninhibited race reads/checkpoints at 33252–33258 covering same-cycle assertion, wrap set-wins, get +2 / put +1 armed clear, double read, and clear at next get. |
| Frame `$4017` delay paths | `frame_4017_delay_odd3_and_even4` | Odd-cycle write at 21 effective after 3 cycles at 24 (mode/inhibit/reset plus M=1 immediate pulse quarter/half clocks); even-cycle write at 60 effective after 4 cycles at 64 (mode/inhibit/reset), observing only at/after effective cycles. |
| DMC | `dmc_multibyte_17_irq_status`, `dmc_address_wrap_65_bytes`, `dmc_length1_disable_restart_buffered`, `dmc_length4081_mid_countdown_4010`, `dmc_loop_irq_status` | 17-byte sample/fetches/IRQ/status; 65-byte `$FFFF→$8000` wrap with disjoint sparse memory; length 1/4081 status; disable/restart/buffered preservation outside abort window; mid-countdown `$4010`; loop/IRQ/status. |
| Combined | `combined_channels_safe` | DMC configured before `$4015=0x1F` enable, waveform length loads after enable, triangle linear counter loaded by the M=1 quarter clock; all five channels produce nonzero output transitions (pulse1/2, triangle, noise, DMC) with safe periods, transitions/observations/checkpoints/status/fetches. |
| PCM | `pcm_fixture` | All five channels dynamically active incl. 17-byte DMC and triangle linear counter, enabled before length loads, NTSC/PAL, 44.1/48 kHz, Trace/BandLimitedBox4, 96 varied frames. |

### Reset, phase, service, and ordering policies

- **Declared deterministic reset model:** construct a fresh `Apu::new` with
  `region`, `sample-buffer=0`, `put-phase=1`; save through public
  `Device::save` to a runtime-generated `nes.apu` v4 payload (171 bytes,
  assertions/tests pin layout and cold markers); patch **only** the intended
  fields: DMC `timer` at payload offset 101 (u16; 213 NTSC / 198 PAL),
  DMC `bits_remaining` at offset 99 (=1, `silence=true` unchanged), and noise
  `timer` at offset 82 (=1 APU tick). Assert class name/version=4, length 171,
  exact patch offsets, no other byte changes, public load round-trip, and
  fail-closed malformed payload/loader checks; baseline markers also validate
  the remaining DMC cold-state IRQ byte (offset+17), DMA kind (offset+18), and
  DMA serial bytes (offset+19..27). Load into a fresh APU and assert
  `ticks()==0`.
- **Why noise timer=1:** ChipComposer's deterministic noise model starts its
  CPU-cycle countdown at 4 with first shift at CPU cycle 4. rsemu clocks the
  noise timer on APU get cycles (CPU cycles 2, 4, ...); a reset timer value of
  1 APU tick produces no shift at get cycle 2, then reloads/shifts at get cycle
  4, aligning first shift and subsequent period spacing without comparing
  private timer-counter internals.
- **Triangle reset:** phase 0 and held DAC output 15, matching approved C2-D3
  deterministic reset policy (`TRIANGLE_SEQUENCE[0]`); documented as a selected
  deterministic model, not universal physical power-on proof.
- **DMC service and phase:** the same declared synchronous APU-side byte-service
  policy as the preserved DMC verifier. After each cycle tick and after each
  fixture operation, any visible `DmaRequest` is serviced in that logical cycle
  by reading fixture memory at `request.addr` and calling
  `Apu::dma_complete(serial, byte)`. Completion is not gated on
  `request.not_before`; enable-latch/fetch-spacing metadata is not exercised as
  a comparison input. No CPU halt/dummy/alignment/stall/DMA timing is modeled.
- **Event order:** for `c=0..=end_cycle`: advance one CPU cycle for `c>0`;
  service any DMC request created by that tick; apply fixture ops at `c` in
  listed order, servicing requests created by each op immediately; sample all
  channel outputs and record transitions from the reset baseline.
- **Component extraction:** checkpoints/final/state and per-cycle outputs use
  public `Device::save` → `StateReader::load_raw` → public component `load`
  methods (`FrameCounter::load`, `Pulse::load` ×2, `Triangle::load`,
  `Noise::load`, `Dmc::load`) with `ChunkReader`/`SliceSource`, asserting
  version/length and remaining==0. Compared surfaces are public getters/states
  only: pulse output/period/envelope/length/sweep target/muting; triangle
  output/linear/length/period; noise output/shift/period_cpu_cycles/envelope/
  length; DMC output/active/bytes/irq/rate; frame mode/inhibit/irq/cycle/
  reset_pending; status reads/peek exact. Private internals are not compared.

### Retained C2-D3 timing-policy exclusions (explicit, not silent)

These unresolved policies are recorded in fixture `timing_policy_exclusions[]`
and output `tool.timing_policy_exclusions[]`:

1. **`$4017` pending window:** rsemu applies mode/inhibit immediately on write
   while ChipComposer applies them at the delayed effective cycle (4 cycles at
   even/get phase, 3 at odd/put phase; both reset sequence and M=1 immediate
   clocks at the effective cycle). Fixtures place no read/observe/checkpoint in
   the pending window; observations are at/after the effective cycle.
2. **Frame-clock vs channel-timer same-cycle ordering:** ChipComposer advances
   channel timers before applying frame clocks on a cycle; rsemu applies frame
   clocks before channel timers. Fixtures choose timer periods and checkpoint
   cycles so no observable frame-event/gating/sweep-period update coincides
   with a channel timer expiry that could expose this policy (for example,
   triangle expiries are scheduled on non-effective cycles, and pulse M=1
   effective cycles avoid timer expiries).
3. Independent simultaneous clocks whose public updates commute (e.g., a noise
   LFSR shift on the same cycle as envelope/length updates) are retained
   because no ordering-dependent public state difference exists.
4. **Pulse sweep negative target representation:** rsemu's public
   `Sweep::target` getter returns nonnegative clamped target (0 for pulse-1
   negative -1), while ChipComposer's debug snapshot exposes the signed wide
   target -1. Comparison uses the documented nonnegative clamped target plus
   exact muting/timer/output behavior; this is a public-API representation
   fact, not a tolerance or behavior normalization.

## 4. Output schema and comparison method

Checked-in expected output is canonical pretty JSON + trailing newline. It
contains `output_schema_version`, `tool` provenance/policies/limitations,
`fixture` metadata including `timing_policy_exclusions`, `mixer_comparison`,
`pcm_comparison`, `results_sha256`, and `results[]` one per scenario per region
in fixture-scenario order and region order `ntsc`, `pal`.

Each result records exact scenario/region metadata, sparse memory segment
summaries and combined sha256, reset outputs, output transition events (or count
+ digest with empty arrays when `include_output_events` is false for long noise
32767/seed scenarios), status reads, observations, checkpoints, DMC fetch
completions (serial/kind/cycle/address/byte/accepted; kind/serial are reference
metadata; comparator compares exact cycle/address/byte and fixture memory),
final state, and SHA-256 digests over every recorded array plus `results_sha256`.

**Golden comparison (this tool):** exact UTF-8 byte equality; `check` prints
fixture/output hashes and `result=match`, exits nonzero on any byte change.
`generate` is the only generator of expected output; no hand editing.

**Root comparator:** `crates/nes-apu/tests/m2_rsemu_base_apu_reference.rs`
pins fixture and expected hashes, validates schema/order/counts/metadata/
digests, drives `nes_apu::Apu` with the same schedule via public APIs, and
compares all digital surfaces exactly with expected-versus-observed diagnostics.
No tolerance, cycle shift, or normalization is applied to digital surfaces.

## 5. Quantitative cross-formula mixer comparison (C2-D4)

ChipComposer preserves its primary NESdev mixer formula (`95.88`/`159.79`
integer micro units). rsemu uses NESdev's lookup approximation
(`PULSE_TABLE[31]` from 95.52, `TND_TABLE[203]` from 163.67, Q16). This is
**quantitative/diagnostic only, not exact equality and not hardware truth**;
channel digital levels remain exact in Section 4.

The expected output stores rsemu's full PULSE_TABLE and TND_TABLE from the
pinned crates. The tool replicates ChipComposer's documented integer micro
formula, converts rsemu Q16 to canonical scale by
`trunc(q16 * 32767 / 65536)`, and enumerates all **8,388,608** legal channel
combinations (pulse1 0..=15, pulse2 0..=15, triangle 0..=15, noise 0..=15, DMC
0..=127). Absolute deltas are canonical signed-16 units. Relative deltas are
per-combination truncated ppm ratios `delta * 1_000_000 / max(chip, rsemu)`
(zero denominator treated as zero relative error). Computed/pinned bounds:

| Metric | Pinned value / bound |
|---|---|
| combinations | `8388608` |
| max absolute delta | `456` |
| sum absolute delta | `1176534334` |
| mean absolute delta micros | `140253822` |
| sum squared delta | `243282929780` |
| RMS delta micros | `170298517` |
| max relative delta ppm | `45151` |
| mean relative delta ppm | `7426` |
| RMS relative delta ppm | `9194` |
| exact match count | `17695` |
| correlation ppb | `999584678` |

The root comparator recomputes these metrics over all combinations using
production `nes_apu::mix_channels`, requires exact metric equality and enforces
every pinned max/mean/RMS upper bound and exact-match/correlation lower bound.
These bounds are computed from the exhaustive comparison, not arbitrary chosen
tolerance, and do not change production constants.

## 6. Shared-algorithm PCM comparison (C2-D5)

The bounded `pcm_fixture` schedule activates all five channels (including a
17-byte DMC sample) at cycle 0 with M=1 effective at cycle 4 and safe timer
periods, then renders 96 output frames for both regions, 44.1 kHz and 48 kHz,
in `Trace` and `BandLimitedBox4` modes. Reference PCM is generated by the tool
from rsemu channel digital output states using the same documented primary
NESdev mixer integer micro formula as ChipComposer and the same documented
renderer schedule: exact integer rational phase accumulator from
`render_phase=0`, `start_cycle=0`, region CPU clock (NTSC 19687500/11 Hz, PAL
53203425/32 Hz), one point sample per frame in Trace, four point samples
averaged in BandLimitedBox4, mono signed-16 little-endian output scaled
0..32767, no analog/RC filter or resampler window. Expected output stores frames
and full PCM values plus SHA-256 of little-endian i16 bytes.

This is a **shared documented rendering algorithm comparison applied to rsemu
channel digital states**, not independent filter validation, not rsemu host
audio output (which has a different 90/440 Hz HP + 14 kHz LP chain and
resampler), not bit-identical PCM across structurally different renderers, and
not analog/hardware truth. `BandLimitedBox4` remains provisional; complete
filter/rendering and representative composition validation remain in Criterion
5.

PCM hashes (96 frames each):

- NTSC 44100 trace: `3711a224cdb19d908a2ba361340cc221d065fe03713d2bfeec124befcf6112fa`
- NTSC 44100 band_limited_box4: `0c1dde6a855f784a46cf7bd99bdb6fb7e4749e534365a7cbbc1e2cd9949e6592`
- NTSC 48000 trace: `3d6e41c304cc8c06e02f6298751301a6cb19f2c296efc621d1128a7523e6e3a7`
- NTSC 48000 band_limited_box4: `fc380dc29af9ade317db54c8057044ef52529c6dac8362f85072655b08104e97`
- PAL 44100 trace: `01b22fb98d448dabea8cc68c8785ee7f03e28eb1f1854d02648ce5000ef7e0a6`
- PAL 44100 band_limited_box4: `fa0888f995a2464dc02a8359912cf833bb19f91faa7348f9656dfdf8a005ebef`
- PAL 48000 trace: `53f8da7e7bd4b2ae57460d04587d4f3545dab42fe6980c0cb229f2473c5d2462`
- PAL 48000 band_limited_box4: `b368c67a56cf5f92f80f3abe558974cf75d893d7ca695600984b8a2a247ec090`

## 7. Limitations and preserved evidence

1. Digital oracle scope only: base APU NTSC/PAL; no CPU/DMA stalls, bus/OAM
   arbitration, game timing, expansion audio, Dendy, early noise variants,
   `$4011` collision, or analog truth.
2. Shared reset/service/phase boundaries are comparison inputs aligned with
   ChipComposer's declared APU-only policies; exact agreement validates rsemu's
   independent channel/frame/DMC logic under those boundaries, not
   ChipComposer's policy choices against hardware.
3. Retained C2-D3 exclusions in Section 3 (`$4017` pending window,
   frame-vs-timer ordering, sweep negative-target public representation).
4. Mixer cross-formula comparison is quantitative/diagnostic only.
5. PCM is shared-algorithm only; Criterion 5 and independent filter validation
   remain separate; `BandLimitedBox4` remains provisional.
6. The runtime-generated `nes.apu` v4 baseline payload is not checked in; any
   rsemu pin change requires revalidating payload length/offsets/markers and
   regenerating expected output.
7. Preserved DMC evidence (not modified or regenerated):
   `verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json` sha256
   `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9`,
   expected output sha256
   `e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0`,
   lockfile sha256
   `3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2`.
   Existing MesenCE historical traces/test are untouched.

## 8. Reproduction commands

Run from repository root with pinned toolchain (`rust-toolchain.toml` /
`1.100.1`):

```sh
cargo fmt --manifest-path verification/m2-rsemu-base-apu/Cargo.toml -- --check
cargo clippy --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --locked

cargo run --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --locked -- \
  generate \
  verification/m2-rsemu-base-apu/fixtures/base_apu_reference_v1.json \
  verification/m2-rsemu-base-apu/expected/base_apu_reference_v1.output.json

cargo run --manifest-path verification/m2-rsemu-base-apu/Cargo.toml --locked -- \
  check \
  verification/m2-rsemu-base-apu/fixtures/base_apu_reference_v1.json \
  verification/m2-rsemu-base-apu/expected/base_apu_reference_v1.output.json

sha256sum \
  verification/m2-rsemu-base-apu/Cargo.lock \
  verification/m2-rsemu-base-apu/fixtures/base_apu_reference_v1.json \
  verification/m2-rsemu-base-apu/expected/base_apu_reference_v1.output.json

cargo test -p nes-apu --locked --test m2_rsemu_base_apu_reference -- --nocapture
cargo test -p nes-apu --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Expected `generate`/`check` hashes:

- fixture: `84d53a20f9efe117a518bcaa8902e12e4c0b41c44a855c97a85257d91f684179`
- output: `fbdad731190fd17c993baff1ea1d7a5801d3f69980e9adf2aff9e80a6cd17f13`
- lock: `2fbdfbe3f79aea9472afc6546ca3869c5611281d194021d5cefc4be9c2ce77f7`

Tool tests cover repeat generation/golden equality, schema rejection,
v4 layout patch/round-trip/only-intended offsets, component extraction public
getters, reset first noise shift patch, DMC sync/service ordering, mixer bound
recomputation, PCM extraction/hash/frame determinism, combined/PCM all-five
active/non-varied-output regression checks, and check mutation detection. The
root comparator tests cover artifact/schema/hash validation, exact digital
comparison, exhaustive mixer bound enforcement with production `mix_channels`,
and exact shared-algorithm PCM comparison.

Reviewers: Hardware Research for hardware trace semantics and policy exclusions,
Rust Architect for standalone dependency/tool boundary, independent QA for final
evidence. This tool does not accept Milestone 2 or authorize M3/M4/GUI/MIDI or
production changes.
