# M2 Criterion 2 — Reproducible MesenCE CPU-Emitted Base-APU Probe Corpus

**Status:** Project-owned reproducible probe corpus for the owner-approved
C2-D6 option B. Test-only; not a production dependency, not a hardware-truth
claim, and not a replacement for the primary rsemu base-APU/deeper-DMC corpus
(`verification/m2-rsemu-base-apu/`) or the preserved DMC tool
(`verification/m2-rsemu-dmc/`).

This directory contains the new project-owned generator, generated NROM image,
MesenCE Lua adapter, portable settings, pinned NTSC/PAL expected traces, and
provenance. The historical checked-in traces under
`crates/nes-apu/tests/fixtures/m2_mesen_pulse_reference_v1/` are immutable
historical evidence and are **not** modified, replaced, or regenerated here.
Their original generator/ROM/Lua/raw capture artifacts are not recoverable from
the repository and remain documented as non-regenerable historical evidence.

## 1. External tool provenance, license boundary, and exact pins

MesenCE is used strictly as an **external, locally verified executable**.
No MesenCE source, binary, archive, or derivative is vendored, linked, copied,
or redistributed in this repository. MesenCE is GPL-3.0; see its upstream
repository/license at `https://github.com/nesdev-org/MesenCE` and releases at
`https://github.com/nesdev-org/MesenCE/releases`.

| External artifact | Pinned value |
|---|---|
| Tool | MesenCE `2.2.1` |
| Source commit | `20ba206cef5ba207c21203176d02cb9f43dda9fb` |
| Source archive SHA-256 (`mesence-src.tar.gz`, GitHub commit archive) | `10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395` |
| Linux release zip SHA-256 (`mesence-linux-x64.zip`) | `c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f` |
| Extracted Linux binary SHA-256 (`release/Mesen`) | `64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334` |
| License | GPL-3.0 (external executable only) |

The pinned archives/binary were verified locally before use. The source archive
is the upstream commit archive for the pinned commit
(`https://github.com/nesdev-org/MesenCE/archive/20ba206cef5ba207c21203176d02cb9f43dda9fb.tar.gz`);
the release zip and binary are the verified prior-evidence Linux artifacts
(not included in this repository; release assets are published at
`https://github.com/nesdev-org/MesenCE/releases`).

## 2. Project-owned artifacts and pinned hashes

| Path | SHA-256 |
|---|---|
| `verification/m2-mesence-probe/gen_probe_rom.rs` | `82a577fd40473c636ab38c0d5cf004440ccbca795f982f25ab6f1999c89981a4` |
| `verification/m2-mesence-probe/m2_mesence_probe_v1.nes` | `cb11894d3aa2b19409db57cecbd475aa2c64604d455da46bed1aac40c783054e` |
| `verification/m2-mesence-probe/m2_mesence_probe.lua` | `e5fd4b918ab17e4de455b6489c66c09d5b1902500783e8f02cee94f456918956` |
| `verification/m2-mesence-probe/settings.json` | `44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a` |
| `verification/m2-mesence-probe/expected/ntsc_trace.jsonl` | `aedbd0dfaf6930f59c2e327e1e2a2de8489cc7aa76e5a295a7dfc85a7fd1f638` |
| `verification/m2-mesence-probe/expected/pal_trace.jsonl` | `7c1b84cd8911b17b959d2de9232d1f7abc965af337dfd56b2dcd05d1835dcef1` |

`settings.json` is the portable empty `{}` settings file (2 bytes, SHA above).
Command-line switches below—not hidden GUI configuration—determine behavior.
The comparator is
`crates/nes-apu/tests/m2_mesence_probe_reference.rs`; it consumes only public
`nes_apu` API and has no rsemu or MesenCE dependency.

The generated ROM is a 24,592-byte iNES NROM image: mapper 0, vertical
mirroring, 1×16 KiB PRG, 1×8 KiB CHR (zeros), reset vector `$C000`, sample byte
`$FF` at `$E000`. The generator is Rust-only (`rustc` standard library; no
external assembler or crates), emits machine-code bytes directly, and was
verified byte-identical across repeated runs.

## 3. Reset / cycle mapping

- Both references start from their deterministic reset state; ChipComposer
  `Apu::new(region)` is reset at CPU cycle `0`. No cycle offset, tolerance, or
  output normalization is applied anywhere.
- MesenCE's first CPU-emitted APU register write callback is at CPU cycle `13`
  (`LDA #$0F` / `STA $4015` cadence), matching the prior verified pulse probe
  reset/cycle origin. The generated reset routine uses ordinary `LDA`/`STA`
  instruction spacing and marker writes to fixed RAM address `$00F0`; marker
  checkpoints are at cycles `228, 513, 554, 595, 630, 641, 755 (NTSC) / 756
  (PAL), 1900 (NTSC) / 1901 (PAL), 1931/1932, 2030/2031`.
- At each marker write the Lua adapter performs the verified catch-up route:
  `emu.read(0x4015, emu.memType.nesDebug)` then `emu.getState()`. The trace
  records callback `cpu_cycle`, caught-up `state_cpu_cycle`, and
  `state_masterClock` (equal at every checkpoint), plus `debug_peek_status`.
- Normal CPU write callbacks on `nesMemory` record `$4000-$4017` writes with
  exact CPU cycles/address/value. Normal CPU read callbacks record `$4015` and
  CPU test-mode `$4018-$401A` reads with exact cycles/address/value.
- CPU-emitted DMC DMA may stall the CPU; the trace records the resulting actual
  cycles (PAL shifts post-enable events by one cycle in this run). ChipComposer
  replay uses those exact recorded cycles; no CPU/DMA stall model is claimed.

## 4. Probe coverage

Selected CPU-emitted writes (27 per region; exact schedule pinned in the
comparator):

- `$4015`: enable channels `$0F`, enable all including DMC `$1F`, later disable
  DMC `$0F` (clears DMC IRQ).
- Pulse 1: `$4000=$BC` (duty 2, halt, constant volume 12), `$4001=$08`
  (disabled sweep with negate setup), `$4002=$20`, `$4003=$08` (period/length
  index, phase/envelope restart).
- Pulse 2: `$4004=$FA` (duty 3/inverted pattern, halt, constant volume 10),
  `$4005=$00` (disabled sweep), `$4006=$40`, `$4007=$08`.
- Triangle: `$4008=$FF` (linear control/halt + reload `$7F`), `$400A=$20`,
  `$400B=$08` (timer/length, linear reload flag).
- Noise: `$400C=$39` (halt/constant volume 9), `$400E=$04` (normal mode,
  period index 4), `$400F=$08` (length/envelope restart), later `$400E=$84`
  (short mode switch preserving LFSR).
- Frame counter `$4017`: `$C0` (M=1 immediate clock + five-step + IRQ inhibit),
  `$40` (four-step + IRQ inhibit), `$80` (five-step, IRQ not inhibited). All
  checkpoints are settled outside the 3/4-cycle pending window and away from
  frame-event boundaries.
- DMC: `$4010=$4F` then `$4010=$8F` (loop setup then final IRQ-enable/loop-off,
  rate index 15), `$4012=$80` (sample `$E000`), `$4013=$00` (1 byte),
  `$4011=$40` then `$4011=$20` direct loads, enable via `$4015=$1F`, then
  disable via `$4015=$0F`.
- CPU reads: `$4015` status read, and CPU test-mode reads of `$4018`
  (`pulse1 | pulse2<<4`), `$4019` (`triangle | noise<<4`), and `$401A`
  (DMC output level).
- Checkpoints markers `0..=9` record channel/frame/DMC/status state snapshots.

## 5. Exact comparator surfaces, diagnostics, and known reset-policy limits

Exact pass/fail under the pinned cycle mapping:

1. Trace/ROM/generator/adapter/settings hashes and header/summary metadata.
2. Ordered CPU-emitted write schedule/cycles/addresses/values (27 writes per
   region) and exact read/checkpoint schedule validation.
3. CPU `$4015` status read values (bit 5 open-bus passthrough is supplied from
   the recorded CPU read value because open bus is outside APU state) and
   checkpoint derived `$4015` status bytes (length/DMC-active/DMC-IRQ/frame-IRQ
   bits, no bit 5).
4. Bounded pulse 1/2 digital outputs at all checkpoints; CPU `$4018` pulse
   test-mode read; post-activation triangle outputs at all checkpoints and the
   `$4019` triangle nibble; direct DMC output levels at markers `0..=6` (before
   playback bit updates); settled frame mode/inhibit/frame-IRQ flags at all
   checkpoints.

The comparator prints explicit `DIAGNOSTIC(not pass/fail)` records—and never
uses them as pass/fail—for excluded surfaces:

- **Noise reset phase / output / LFSR.** NESdev documents period-4 CPU cycles /
  divider `P+1` and the full-period first-shift convention matching
  ChipComposer `timer_counter=4` / first shift at CPU cycle 4. MesenCE's cold
  `NoiseChannel::Reset` leaves its `ApuTimer` `timer=0` with `period=lookup-1`,
  producing an early first shift at CPU cycle 1 (shifts at `1,5,9,13` before
  the first write vs ChipComposer `4,8,12`); the one-shift state offset
  persists because `$400E` preserves the current countdown (C2-D2). Hardware
  Research adjudicated this as an **uncertain reset-policy difference, not a
  confirmed ChipComposer defect**. Production noise behavior is not changed.
  The trace retains all noise fields as reference metadata; diagnostics record
  observed mismatches (for example NTSC markers 2/3 at cycles 554/595 and PAL
  markers 1/2 at cycles 513/554: MesenCE noise output `9`, LFSR `0x5000` vs
  ChipComposer output `0`, LFSR `0x2001`). Pinned rsemu base-APU corpus is the
  primary exact noise oracle with its declared reset patch.
- **Triangle reset held-DAC policy.** ChipComposer deterministic reset output
  is `15` (C2-D3); MesenCE reset output is `0`. No pre-activation checkpoint is
  recorded; all recorded checkpoints are post-activation and compare triangle
  output exactly, while a diagnostic records the excluded reset held-DAC
  difference.
- **Strict DMC DMA/service timing and post-playback output timing.** The trace
  records DMC register/status/state data and actual CPU stall-influenced cycles;
  exact comparison covers direct-load markers `0..=6` and status bits.
  Post-playback outputs at markers `7..=9` and the `$401A` read, raw DMC
  timer/reader/buffer fields, and the local modeled reader-fetch observer are
  diagnostics only. No DMA halt/dummy/alignment/get timing, CPU stall duration,
  or hardware bus arbitration is claimed.
- **`$4017` pending-window internals / same-cycle frame-clock versus
  channel-timer ordering.** Checkpoint mode/inhibit/frame-IRQ values are
  settled and compared exactly; raw frame `previousCycle/currentStep/newValue/
  writeDelayCounter` diagnostics and same-cycle ordering policy are excluded
  (C2-D3 retained policy).
- **Raw non-equivalent internal fields** from MesenCE state tables are retained
  in the trace for audit but are not treated as directly equivalent ChipComposer
  struct fields.

## 6. Reproduction commands

All commands use the external pinned MesenCE executable; do not copy it into
the repository. The generator is reproducible without external tools:

```sh
rustc -O verification/m2-mesence-probe/gen_probe_rom.rs -o /tmp/m2_mesence_gen
/tmp/m2_mesence_gen /tmp/m2_mesence_probe_check.nes
cmp verification/m2-mesence-probe/m2_mesence_probe_v1.nes /tmp/m2_mesence_probe_check.nes
sha256sum verification/m2-mesence-probe/m2_mesence_probe_v1.nes
```

Run MesenCE from a local release directory containing the pinned `Mesen`
binary and supporting release files, with `settings.json` copied next to the
binary (only `settings.json` is project-owned; all MesenCE files stay external).
Set the trace metadata environment variables to the pinned hashes above:

```sh
MESEN_DIR=/path/to/external/mesen-release   # contains pinned Mesen binary
PROBE=/absolute/path/to/verification/m2-mesence-probe
cp "$PROBE/settings.json" "$MESEN_DIR/settings.json"

export M2_MESENCE_ADAPTER_SHA256=$(sha256sum "$PROBE/m2_mesence_probe.lua" | cut -d' ' -f1)
export M2_MESENCE_SETTINGS_SHA256=$(sha256sum "$PROBE/settings.json" | cut -d' ' -f1)
export M2_MESENCE_ROM_SHA256=$(sha256sum "$PROBE/m2_mesence_probe_v1.nes" | cut -d' ' -f1)

cd "$MESEN_DIR"
for region in Ntsc Pal; do
  lower=$(printf '%s' "$region" | tr '[:upper:]' '[:lower:]')
  M2_MESENCE_TRACE_OUT="/tmp/${lower}_trace.jsonl" ./Mesen \
    --testRunner "$PROBE/m2_mesence_probe.lua" "$PROBE/m2_mesence_probe_v1.nes" \
    --nes.region="$region" --nes.consoleType=Nes001 \
    --nes.randomizeCpuPpuAlignment=false \
    --nes.randomizeMapperPowerOnState=false \
    --nes.ramPowerOnState=AllZeros \
    --nes.swapDutyCycles=false \
    --nes.enableHdPacks=false \
    --nes.disableGameDatabase=true \
    --nes.enableCpuTestMode=true \
    --nes.disableGameGenieBusConflicts=true \
    --debug.scriptWindow.allowIoOsAccess=true \
    --enableStdout
done
```

`--testRunner` is headless; `--enableStdout` writes log-window output; the
TestRunner default timeout is 100 seconds (no explicit `--timeout` flag was
passed; adding `--timeout=100` is equivalent). Rerun determinism was verified
with two independent runs per region producing byte-identical traces (NTSC
`aedbd0df…`, PAL `7c1b84cd…`).

Run the ChipComposer comparator:

```sh
cargo test -p nes-apu --locked --test m2_mesence_probe_reference -- --nocapture
```

Expected: 2 tests passed; exact included surfaces have 0 mismatches in both
regions; explicit non-failing diagnostics record the excluded noise/triangle/
DMC/frame surfaces, including the observed noise reset-phase mismatches.

## 7. Limitations and unresolved scope

- Bounded CPU-emitted probe only; not exact v1 composition replay, not
  cycle-0/same-cycle multiwrite injection, not arbitrary scheduling, and not
  full reset conformance.
- No headless canonical PCM or filtered audio comparison; MesenCE headless
  runner is not used as a PCM reference. No combined nonlinear mixer parity
  claim. Criterion 5 remains separate.
- No claim of physical NES hardware truth, analog-console identity, early
  letterless RP2A03 noise variants, `$4011` collision, or complete CPU/DMA stall
  and bus-arbitration timing.
- Noise reset-phase agreement is intentionally not a pass/fail surface here;
  the rsemu base-APU corpus is the primary exact noise oracle under its declared
  reset patch, and the owner-approved C2-D8 unresolved limitation remains
  documented.
- AccuracyCoin is not copied, derived, or included; it remains external cited
  evidence only under its MITNC-1.0 license caveat.
- MesenCE source/binary remain external GPL-3.0 artifacts; the repository
  contains only project-owned generator/ROM/adapter/settings/expected traces
  and the comparator test.
