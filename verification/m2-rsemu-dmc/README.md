# M2 rsemu DMC Reference Verifier

**Status:** test-only reference tool. This is a standalone nested Cargo workspace
(`verification/m2-rsemu-dmc/Cargo.toml`) and is not a root workspace member or
application dependency. It does not select a production APU, change ADR-006, or
make a hardware-truth/analog-console claim.

## 1. Claim and scope

This tool produces deterministic digital **DMC output/status/request** reference
traces for the original NTSC RP2A03 and PAL RP2A07 base APU using the
project-owner-authorized isolated oracle:

- `rsemu-dev-nes` 0.2.2, and
- exact `rsemu-core` 0.2.3.

It records only what the reference exposes for the DMC scope:

- 7-bit DMC output level (`Apu::dmc_output`),
- `$4015` status read/peek values and derived DMC active/IRQ bits,
- `irq_level` sampling (with rsemu's one-CPU-cycle output delay),
- APU-side `dma_request`/`dma_complete` request/service schedule and fetched
  bytes from the fixture DMC memory.

It does **not** model or claim CPU stalls, CPU/PPU/cartridge bus behavior, OAM
DMA arbitration, DMA halt/dummy/alignment/get choreography, game-cycle timing,
physical reset, per-channel pulse/triangle/noise DAC state, overall mixer
parity, filtered PCM, or analog/console identity. MesenCE remains the selected
channel/checkpoint route; this tool does not replace it. No ChipComposer
behavior helper is shared with the reference implementation.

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

Upstream `rsemu-dev-nes` uses a caret requirement for `rsemu-core`; this tool
adds a direct exact `rsemu-core = "=0.2.3"` dependency and commits a tool-local
`Cargo.lock` (sha256
`3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2`). The
optional upstream `rsemu-cpu-mos6502` dependency is recorded in the lockfile
resolution but is not an enabled feature, is not built, and does not appear in
`cargo tree --locked`; `cargo tree --locked` shows only `rsemu-core 0.2.3`,
`rsemu-dev-nes 0.2.2`, and this tool's serialization/hash dependencies.

The tool uses exact registry dependencies for serialization/hash output:
`serde =1.0.230`, `serde_json =1.0.154`, `sha2 =0.11.3`, `hex =0.4.3`. No
third-party crate source or license files are vendored or copied into the
deliverable; only `Cargo.toml`, `Cargo.lock`, this tool's source, fixture, and
checked-in reference output are present. Root `Cargo.toml`/`Cargo.lock` and all
production `crates/**` source, specifications, and existing reports are
untouched; the comparator test
`crates/nes-apu/tests/m2_rsemu_dmc_reference.rs` is updated only to pin the
regenerated expected-output hash and describe the corrected adapter policy.

## 3. Fixture format and schedule

Fixture: `fixtures/dmc_reference_v1.json` (schema version 1, sha256
`641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9`).

The fixture is a versioned, cycle-stamped JSON document:

- `schema_version`: must be `1`.
- `fixture_id`, `description`: fixture identity/documentation.
- `scenarios[]`: each has `id`, `description`, `dmc_memory` (`base` u16 and
  non-empty raw `bytes`; reads outside the declared range are errors),
  `end_cycle` (inclusive), and cycle-ordered `ops[]`.
- `ops[]` kinds:
  - `write`: `{cycle, address, value}` for `$4010`, `$4011`, `$4012`, `$4013`,
    `$4015`, or `$4017` only.
  - `read`: `{cycle, address: 16405 ($4015), open_bus, label}`; records the raw
    `Apu::read(0x15, open_bus)` value.
  - `observe`: `{cycle, label}`; records `Apu::dmc_output()` and
    `Apu::peek(0x15, 0)` (no status side effects).

Every scenario is run for both regions (`ntsc`, then `pal`). All scenarios write
`$4017 = $80` (five-step/no-frame-IRQ mode) at cycle 0 only to keep unrelated
frame IRQ status out of DMC status reads; frame-counter timing is not compared
or claimed.

### Reset, phase, and DMA-service model

- **Reset model (declared deterministic comparison state):** a fresh
  `Apu::new` is constructed with `region`, `sample-buffer=0`, and
  `put-phase=1`, saved through the public `Device::save`/`StateWriter` seam to a
  **runtime-generated baseline** `nes.apu` v4 chunk payload (not a checked-in
  artifact; its pinned v4 layout and reset field values are validated by
  assertions/tests), and restored through `Device::load` into a fresh APU after
  patching **only** two DMC fields in that pinned layout: `timer` (u16) to the
  region's rate-index-0 divider reload count (`213` NTSC / `198` PAL) and
  `bits_remaining` (u8) to `1` (with `silence=true` unchanged). All other
  fields are cold construction state: `ticks=0`, DMC `output=0`, `buffer=None`,
  `shift=0`, `bytes_remaining=0`, `irq=false`, no DMA request, and
  frame/pulse/triangle/noise at cold construction. The payload length, layout
  offsets, v4 class version, and round-trip are validation-tested. Any rsemu
  version/pin change requires revalidating payload length/offsets and
  regenerating the expected output. This deterministic comparison model is
  **behaviorally equivalent** to ChipComposer's declared deterministic reset
  policy at the first timer clock (the empty-shifter boundary: first timer
  clock performs the buffer check and loads a fetched byte without applying a
  delta; later clocks apply bits and use the selected rate reload period); it is
  not a claim that rsemu's internal output-unit state literally matches
  ChipComposer's internal representation. It is an emulation/comparison policy,
  **not** a universal physical power-on/reset claim: NESdev leaves CPU/APU
  power-on get-put alignment random (two phases) and DMC internal
  reset/output-unit phase undocumented/revision-dependent.
- **Phase model:** with `put-phase=1`, CPU cycle 1 is a put cycle and CPU cycle
  2 is the first APU get cycle (odd cycles put, even cycles get). The loaded
  DMC timer starts at `P0` (`213` NTSC / `198` PAL APU ticks) and rsemu's timer
  input ticks on get cycles, so the first DMC **output/divider-expiry** clock is
  at CPU cycle `428` NTSC / `398` PAL (the rate-index-0 CPU-cycle period; this is
  the divider-expiry/output clock, not the first timer input tick). At that
  first clock the one-clock empty-shifter boundary loads the buffered byte
  without a delta; subsequent clocks occur at the selected `$4010` rate period
  (first level update at `482`/`448` for rate 15 and `856`/`796` for rate 0).
  rsemu's `$4010` write does not reset the timer.
- **DMA-service policy (declared M2 APU-only synchronous abstraction):** the
  M2 contract scopes this comparison to modeled APU-side DMC reader-fetch
  events, not CPU/DMA halt/get/stall timing. After a cycle tick, and after each
  fixture operation in listed order, the adapter immediately observes any
  visible `DmaRequest`, records its metadata once per serial, reads the fixture
  byte at `request.addr`, and calls `Apu::dma_complete(serial, byte)` in the
  same logical cycle at that point in operation order. A request created by a
  fixture operation at cycle `c` is serviced immediately after that operation
  and before later same-cycle operations; a request created by an output clock
  during `advance(1)` is serviced at that same cycle before fixture operations;
  loop reload requests are serviced at the same logical cycle as the output
  buffer-empty clock. Completion is **not** gated on `request.not_before`:
  rsemu's `ENABLE_LATCH_CYCLES`/`FETCH_SPACING_CYCLES` `not_before` values remain
  recorded in `fetch_requests` as CPU-facing reference metadata, not this
  adapter's service timing, and rsemu's not_before/enable-latch/fetch-spacing
  behavior is deliberately not exercised as a comparison input. No
  halt/dummy/alignment/get timing or stall count is represented.
- **Event order:** for `c = 0..=end_cycle`: if `c > 0`, call `Apu::advance(1)`
  once; service any DMC request created by that tick at cycle `c` (recording
  request metadata before completion); apply fixture operations stamped `c` in
  listed order, servicing any request created by each operation immediately
  after that operation and before later same-cycle operations; then sample DMC
  output level and IRQ line and record transitions. Output-level events are
  changes from the reset baseline `0`, sampled after that cycle's operations.
  Same-cycle operations preserve fixture order. The fixture's cycle-0 multiple
  register writes and same-cycle `$4015` write/read are an abstract CPU-level
  input sequence, not CPU-emittable/hardware timing evidence; cycle-0 status is
  not hardware timing evidence.

### Scenarios

| Scenario id | Purpose |
|---|---|
| `direct_load_levels` | Direct `$4011` 7-bit loads 64, 1, 126, 127, 0 with playback disabled; `$4015` shows inactive/no IRQ. |
| `single_byte_lsb_first_irq_status` | One-byte `0xA5` sample at rate 15, IRQ on, loop off: all eight LSB-first bit updates, final-fetch IRQ, `$4015` read does not clear DMC IRQ, `$4015` write clears it, status bit 4 clears at fetch completion before the shifter finishes. |
| `irq_clear_via_4010_control` | Clearing `$4010` bit 7 clears the pending DMC IRQ; re-enabling bit 7 does not reassert it. |
| `loop_reload_no_irq` | One-byte `0x00` sample with loop+IRQ enabled at rate 15: repeated fetch requests/completions at `$C000`, loop inhibits DMC IRQ, status remains active, multiple byte cycles play. |
| `rate_index_0_single_byte` | Rate-index lower boundary 0 with one-byte `0xA5`, IRQ off; region-specific first/second... bit cycles (NTSC/PAL) and same end cycle. Rate-index upper boundary 15 is exercised by `single_byte_lsb_first_irq_status`. |
| `delta_boundary_low_level1_byte00` | Conditional-delta lower boundary: level 1 with byte `0x00` remains 1 across eight delta-0 attempts. |
| `delta_boundary_high_level126_byteff` | Conditional-delta upper boundary: level 126 with byte `0xFF` remains 126 across eight delta-1 attempts. |

## 4. Reference output and comparison method

Checked-in reference output: `expected/dmc_reference_v1.output.json` (canonical
pretty JSON + trailing newline, schema version 1, sha256
`e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0`).

Top-level output fields:

- `output_schema_version` (`1`)
- `tool`: name, scope, reference provenance (versions/checksums/git
  commits/licenses), reset/phase/DMA-service/event-order descriptions,
  `comparison_method`, and limitations.
- `fixture`: fixture id, schema version, description, fixture file sha256, and
  scenario count.
- `results_sha256`: sha256 of compact UTF-8 JSON serialization of `results`.
- `results[]`: one entry per scenario per region, in fixture scenario order and
  region order `ntsc`, `pal`:
  - `scenario`, `scenario_description`, `region`, `end_cycle`
  - `dmc_memory_base`, `dmc_memory_len`, `dmc_memory_sha256` (sha256 of
    `base.to_le_bytes()` followed by the raw declared fixture memory bytes)
  - `output_level_events[]`: `{cycle, level}` changes from reset baseline 0
  - `fetch_requests[]`: `{serial, kind, address, requested_cycle,
    not_before_cycle, first_observed_cycle}` (reference scheduling metadata)
  - `fetch_completions[]`: `{serial, kind, cycle, address, byte, accepted}`
  - `fetch_withdrawals[]`: uncompleted requests that disappeared
  - `status_reads[]`: `{cycle, label, open_bus, value, dmc_active, frame_irq,
    dmc_irq}`
  - `observations[]`: `{cycle, label, output_level, status_value, dmc_active,
    frame_irq, dmc_irq, irq_line}`
  - `irq_line_edges[]`: `{cycle, line}` sampled `irq_level` transitions
  - `final_state`: `{cycle, output_level, status_value, dmc_active, frame_irq,
    dmc_irq, irq_line}`
  - `digests`: SHA-256 of compact JSON serializations of each event array plus
    `fetched_bytes_sha256` over accepted fetched bytes in completion order.

**Golden comparison (this tool):** exact UTF-8 byte equality between generated
canonical JSON and the checked-in expected output. `check` reports both hashes
and exits nonzero on any byte change.

**Later ChipComposer comparison:** the same fixture can be consumed without
public API changes: fixture writes map to
`nes_apu::Apu::write_register(cycle, address, value)`, fixture reads to
`read_register(cycle, 0x4015, open_bus)`, `dmc_memory` to `DmcMemory::read_dmc`,
`end_cycle` to `advance_to`, and `DmcFetchObserver` records
`DmcFetch { cpu_cycle, address }`. Compare integers and sequences exactly:

- `output_level_events`: `(cycle, level)`
- `status_reads`: `(cycle, open_bus, value)` and derived DMC bits
- `observations`: `(cycle, output_level, status_value)` (label metadata only)
- `fetch_completions`: `(cycle, address)` from the observer; `byte` must equal
  the fixture memory byte at `address`
- `final_state`: `(cycle, output_level, status_value)` and derived DMC bits

No tolerance or silent normalization is authorized or defined. The adapter and
ChipComposer now share the declared deterministic comparison reset model and
the declared synchronous APU-side reader-service abstraction, so exact
cycle/state comparison is expected on the declared scope; any mismatch is
reported exactly and must be resolved through hardware/owner review rather than
by normalization. **Independence limitation:** because those reset and service
boundaries are shared declared comparison inputs aligned with ChipComposer's
APU-only policy, exact agreement validates rsemu's independent DMC
output/delta/8-bit-shifter/loop/IRQ/reader/status implementation under those
shared boundary conditions, **not** ChipComposer's reset-phase or
synchronous-reader-service policy choices against hardware or another model,
and it is not hardware DMA timing evidence. rsemu's
`not_before`/enable-latch/fetch-spacing behavior is deliberately not exercised
as a comparison input. `fetch_requests` scheduling metadata (including rsemu's
CPU-facing `not_before`), `fetch_withdrawals`, `observations.irq_line`, and
`irq_line_edges` remain reference metadata (the current ChipComposer public
API has no request/IRQ-line equivalents); use `$4015` bit 7 as primary DMC IRQ
evidence. The fixture's cycle-0 multiple register writes and same-cycle `$4015`
write/read are an abstract APU scheduling input, not hardware-emittable/hardware
timing evidence; cycle-0 status is not hardware timing evidence.

**Prior policy history (honest record; not a ChipComposer defect):** the first
version of this adapter constructed rsemu with `put-phase=0`, cold `timer=0`,
`bits_remaining=8`/`silence=true`, and gated `dma_complete` on
`request.not_before` (cycle 3 initial harness completion). Against unchanged
ChipComposer that produced an exact differential of 115 records, classified by
Hardware Research as 18 service-policy records (12 initial fetch cycles plus
six cycle-0 status/derived bits), 90 reset/output-unit phase records (81 output
level events, two observations, seven loop-reload fetch cycles), and 7 NTSC
fixture-horizon records. Those were differences between the prior adapter's
reference-specific reset/service policy and ChipComposer's declared APU-side
reset/synchronous-reader policy, not defects in the two already-corrected
hardware rules (APU-grid DMC timer input and `$4010` countdown preservation).
The fixture file and hash are unchanged; the old expected output is replaced
only by regenerating from the corrected adapter (`generate`), never hand-edited.

## 5. Reproduction commands

Run from the repository root with toolchain `1.100.1` (reference MSRV 1.95):

```sh
cargo fmt --manifest-path verification/m2-rsemu-dmc/Cargo.toml -- --check
cargo test --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked

cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- \
  generate \
  verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json \
  verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json

cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- \
  check \
  verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json \
  verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json

sha256sum \
  verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json \
  verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json \
  verification/m2-rsemu-dmc/Cargo.lock
```

Expected `generate`/`check` hashes:

- fixture: `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9` (unchanged)
- output: `e0577be8a82368ae9909642bdb38f229e23e612c96490717f0893f71c7bf2aa0`
- lock: `3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2` (unchanged)

## 6. Recorded reference behavior (from checked-in output, not hardware truth)

- Direct `$4011` writes produce level events 64, 1, 126, 127, 0; `$4015` stays
  `0x00` with no fetches.
- Single-byte `0xA5` at rate 15 (level 64): fetch request at cycle 0
  (`not_before=3`, serial 1), completion at cycle 0 (`byte=0xA5`, synchronous
  APU-side service); `$4015` reads: `0x00` before enable, `0x80` immediately
  after same-cycle enable (active false, IRQ true), `0x80` at cycle 4, still
  `0x80` at cycle 10, then `0x00` after `$4015=0` at cycle 20 and read at 21.
  Eight LSB-first level events decode to `66,64,66,64,62,64,62,64`; NTSC bit
  cycles 482..860, PAL 448..798.
- IRQ line edges in that scenario: high at cycle 1, low at cycle 21 (rsemu's
  one-cycle delayed `irq_out`; status bit 7 is the direct flag).
- Loop `0x00` at rate 15: fetch requests/completions at cycles 0/428/860/1292
  (NTSC) and 0/398/798/1198/1598 (PAL), with each reload completed at the
  output buffer-empty clock cycle; `$4015` reads stay `0x10` (active, no IRQ).
- Rate index 0 single byte: fetch completion at cycle 0; NTSC first bit update
  cycle 856, PAL 796; both produce eight `0xA5` level updates by cycle 6500.
- Conditional-delta boundaries: level 1/`0x00` remains 1; level 126/`0xFF`
  remains 126 through observations at cycles 500 and 850.

## 7. Limitations and review scope

1. DMC-only reference oracle; no pulse/triangle/noise channel getters, overall
   mixer comparison, filtered PCM, analog, or physical-console claim.
2. No CPU/PPU/bus/DMA arbitration, CPU stall counts, DMA halt/dummy/alignment/get
   timing, aborted-DMA timing, OAM interaction, or game-cycle claim.
3. Reference reset/phase and the declared synchronous APU-side service
   abstraction are deterministic model policies, not universal hardware rules.
   The reset model is behaviorally equivalent to ChipComposer's declared
   comparison state at the first timer clock via public rsemu save/load and is
   not a physical power-on/reset claim. Because reset/service boundaries are
   shared declared comparison inputs, exact agreement validates rsemu's DMC
   output/delta/status/IRQ/loop/fetch rules, not ChipComposer's reset/service
   policy choices or hardware DMA timing; rsemu
   `not_before`/enable-latch/fetch-spacing behavior is not exercised.
4. `$4011` same-cycle automatic-update collision is not modeled; fixtures avoid
   such collisions.
5. rsemu exposes no direct `bits_remaining`/`bytes_remaining`/shifter getters;
   the adapter validates its runtime-generated baseline payload's pinned v4
   layout and reset values in tests, while status bit 4 and fetch events remain
   the observable comparison surfaces.
6. `irq_level` follows rsemu's one-cycle-delayed output sampling; `$4015` bit 7
   is the primary IRQ flag evidence.
7. Cycle-0 multiple writes and same-cycle `$4015` write/read in the fixture are
   abstract APU scheduling inputs, not hardware-emittable evidence; cycle-0
   status is not hardware timing evidence.
8. The baseline `nes.apu` v4 payload is runtime-generated and its pinned layout
   is assertion/test-validated, not checked in; any rsemu pin change requires
   revalidating payload length/offsets and regenerating expected output.
9. No root workspace, specification, existing doc/report, or production crate
   source is changed by this tool; the comparator test pins the regenerated
   expected-output hash and captures the declared adapter policy. M3 is out of
   scope.

Reviewers: Hardware Research for hardware trace semantics, Rust Architect for
the standalone dependency/tool boundary, and independent QA for final evidence.
