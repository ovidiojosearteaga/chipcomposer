# Testing and Verification Strategy

**Status:** proposed release-gate strategy  
**Principle:** test documented digital hardware separately from musical semantics, output filtering, sound-driver behavior, and game integration.

## 1. Test pyramid and ownership

| Level | Scope | Primary tools/fixtures |
|---|---|---|
| Unit | Tables, conversions, counters, commands, rules, encoders | `cargo test`, hand-calculated edge cases |
| Property | Round-trips, undo, event streams, layout, queue invariants | `proptest`, persisted regression seeds |
| Component integration | Domain→compile→APU; project codec; MIDI mapping; export staging | Rust `tests/`, in-memory mocks/temp dirs |
| Digital hardware conformance | Register/cycle operations→state/DAC/status | NESdev-derived traces, versioned NES test ROMs |
| Reference differential | Same trace/input through ChipComposer and independent implementation | MesenCE/other pinned emulator as external oracle |
| Audio regression | Mixer/resampler/PCM and block-size independence | Golden integer traces/PCM hashes and measured tolerances |
| Export verification | NSF execution, clean game assembly/link, MIDI/DMC decode | NSFPlay + second emulator/player, clean toolchain |
| GUI/platform | Editing, keyboard/focus/accessibility/device recovery | `egui_kittest`, native OS/device rigs |
| Performance/soak | RT allocations/deadlines, CPU/memory, long sessions | Criterion + custom callback harness/profilers |

Core correctness never depends solely on a screenshot, listening test, or WAV hash from another emulator with different filters.

## 2. Unit-test requirements

### 2.1 Hardware/timer conversion

- Exact NTSC/PAL rational clock constants and CPU-cycle-to-output-frame phase accumulation over long renders; no per-crate clock rounding.
- Pulse `f=CPU/(16(t+1))`: `t=0,7,8,2047`; below/above representable pitch; rounding at half values; region differences.
- Triangle `f=CPU/(32(t+1))`: `t=0,1,2047`; no low-timer mute.
- All 16 noise and DMC period values for both regions; index bounds.
- Note names/MIDI conversion including A4 calibration as product policy and rounding disclosure.

### 2.2 Channel units

**Pulse**

- Four exact duty sequences; duty 3 is inverse 25%.
- Timer countdown/reload semantics and low-timer silence.
- High-write phase reset/envelope start/length load.
- Sweep P1 vs P2 negation, `S=0`, target overflow while disabled, negative clamp, divider reload/update conditions.

**Envelope/length**

- Start flag consumes correct quarter action; `V+1` divider; decay zero/loop/constant mode.
- All 32 length table values, enable/disable/re-enable, halt and half-frame decrement.

**Triangle**

- Exact 32-step sequence and CPU-rate timer.
- Linear reload/control ordering, sustained reload flag and shared length halt.
- Both counters gate sequencer; held DAC/phase; resume; status reports length only.

**Noise**

- Known-state LFSR sequences for both taps; mode switch without reset.
- Normal 32767 and short 31/93 cases; output gate and length/envelope.

**DMC**

- LSB-first bit consumption; conditional ±2 updates and unchanged out-of-range attempts, explicitly including level 1 with delta 0 remaining 1 and level 126 with delta 1 remaining 126; direct level.
- Start/length formulas including 1/17/4081 and wrap `$FFFF→$8000`.
- Empty buffer eight-clock silence, output/memory reader independence.
- Loop/final-fetch IRQ/`$4015` stop/restart/status semantics.
- For the M2 APU-only observer, verify the modeled DMC sample-reader fetch address/count/cycle events and their partition invariance; do not infer CPU stall duration from them. Normal 3/4-cycle stalls and special DMA cases require a separately defined CPU read/write schedule and remain outside the M2 observer scope, along with OAM-DMA arbitration and game-cycle timing.

### 2.3 Global/mixer

- Every NTSC/PAL frame-counter event in 4/5-step; delayed `$4017` effect and immediate mode-1 clocks.
- `$4015` status/read/write IRQ behavior, bit-5 CPU open-bus input, and same-moment frame race.
- Mixer zero groups, individual/max channels, pulse interaction, DMC attenuation of triangle/noise.
- Fixed-point table/reference values within documented integer quantization error.
- Resampler initialization, fractional cycle phase, DC/filter preset version and output conversion clipping.

### 2.4 Domain/sequencer

- Section/order traversal, independent per-channel pattern reuse and shorter/longer pattern behavior.
- Absolute song-row groove indexing across sections/orders, seek, loop-back, nested-loop precedence, nominal BPM derivation, and finite render duration.
- Note-cut/release/retrigger derivation for piano-roll spans; mono overlap resolution.
- Effect registry operand/applicability/order/persistence/cancel semantics.
- Instrument hardware vs macro modes and driver support.
- Seek reset/checkpoint state completeness.
- Every validation rule positive/negative/boundary/mode behavior.

### 2.5 DMC/project/export

- WAV PCM variants, NTSC/PAL region-specific conversion determinism and variant selection, downmix/resample determinism, delta encode/decode, padding and maximum length; dual export requires both variants.
- Project every entity round-trip, unknown/future versions, migrations, extensions and asset hashes.
- NSF every header field/bank/address/metadata limit.
- MIDI delta/tempo conversion and loss report.
- ZIP traversal/bomb/duplicate-path/resource ceilings and atomic-save failures.

## 3. Property-based tests

Use constrained generators and persist minimized failures:

1. `deserialize(serialize(project))` equals canonical project for arbitrary valid projects.
2. Applying a command then its inverse restores canonical state; undo/redo across batches and reused references.
3. Any generated pattern resize/paste never creates duplicate/out-of-order rows or dangling references.
4. Timer conversion never wraps; representable results remain 11-bit and region formulas agree within rounding policy.
5. Sweep target arithmetic matches a wide-integer oracle for all relevant `t/S/negate/channel` combinations.
6. Arbitrary legal register streams never panic and advance monotonically/boundedly; out-of-order external operations return the declared typed timeline error, while same-cycle operations preserve input order.
7. Offline output is invariant under output block partitionings.
8. DMC address/length encode/decode round-trips legal values and rejects all others; layout segments never overlap illegally.
9. Queue saturation obeys drop/coalesce policy without blocking/losing priority panic/transport semantics.
10. MIDI parse/encode preserves supported message values and reports unsupported ones.

Properties supplement exact ROM tests; random streams cannot replace hand-calculated timing boundaries.

## 4. Hardware conformance corpus

### 4.1 References

- Primary behavior: [NESdev APU](https://www.nesdev.org/wiki/APU) and linked pages cited in [Hardware Research](01-hardware-research.md).
- ROM corpus: [nes-test-roms](https://github.com/christopherpow/nes-test-roms), including applicable `apu_test`, `blargg_apu_2005.07.30`, `apu_reset`, `apu_mixer`, DMC/DMA, PAL, envelope/sweep/timer tests.
- [AccuracyCoin](https://github.com/100thCoin/AccuracyCoin) for its explicitly versioned NTSC/revision scope.
- Independent reference: [MesenCE](https://github.com/nesdev-org/MesenCE); optionally Nintendulator/FCEUX for a second opinion.

Pin exact ROM/reference versions and record licenses/provenance. “Passes APU tests” without version/scope is not an acceptable release statement. Some ROMs require a minimal 6502/bus/PPU harness; that belongs in verification tooling, not production APU logic.

### 4.2 Digital trace comparison

For each fixture record:

- region/revision and deterministic/physical reset model;
- CPU/APU alignment and initial register/LFSR/DMC state;
- ordered reads/writes with cycle and CPU read/write type;
- OAM DMA and controller/status read schedule where relevant;
- expected channel state/DAC/status at specified cycles;
- reference emulator version/configuration and known documentation conflicts.

Compare exact integers/state transitions before host filtering. A reference disagreement is resolved using NESdev/test-ROM/hardware evidence, not by blindly changing ChipComposer to match one emulator.

### 4.3 PCM/audio comparison

Three kinds of expected result:

1. **Own golden:** exact integer trace and canonical PCM hashes for regression.
2. **Reference algorithm:** same mixer/resampler/filter implementation and settings, exact or small documented integer tolerance.
3. **Different emulator/console recording:** frequency, event timing, envelope shape, spectral energy, peak/RMS and alignment metrics with empirically justified tolerances.

Do not demand bit-identical WAV from implementations with different band limiting, high-pass/low-pass, gain, seek state or resampling. Tolerances are established during Phase 2 from controlled reference comparisons and recorded per fixture; they are not invented universal percentages.

## 5. Engine integration tests

- Construct a complete song via public domain API, compile without GUI/device, render and assert trace/PCM.
- Pattern reuse: one edit changes all uses; deep copy changes one.
- All strict effects/instruments/grooves/loops and DMC playback through direct engine.
- Offline vs manually stepped RT context at block sizes 1, 17, 256, 512 and irregular sequences.
- Canonical mono-frame output matches across offline and RT contexts; the CPAL adapter handles variable host slices, negotiated channel count/sample format, and mono interleaving without allocations.
- Pause/stop/seek/loop across counter/LFSR/DMC boundaries.
- Audio-device loss/rate/channel reconfiguration pauses at the last acknowledged position, rebuilds output state off-RT, and resumes under the specified ResetVoices policy unless full checkpoints are supported.
- Live note preview and snapshot replacement while playing.
- DMC reader memory lifetime and missing/invalid data rejected before callback.
- Direct Rust sequencer vs exported 6502 driver register traces for the strict feature corpus. Omitted/extra operations or changed musical semantics are always release blockers. Only explicitly enumerated, ADR-approved cycle-timing tolerances with identical operations/order and fixture-specific bounds may pass.
- FamiStudio 4.5.4 candidate profile is tested against its exact source commit/configuration hash: default and extended song/instrument bounds, note range, one tempo mode per build, DPCM flags/bank callback, and rejection of unmapped hardware sweep.

## 6. Project and export integration tests

### Project

- Full package load/save/load canonical equality and sample byte identity.
- Each historical schema migration golden; future version rejected without overwrite.
- Corrupt source/converted asset, recovery/autosave, interrupted write and atomic replacement.
- Loading/saving with non-ASCII/portable paths and without audio/MIDI devices.

### Export policy

- Lossless native/preset persistence preserves Composer-mode unsupported musical values while blocking integrity/asset corruption.
- Strict blocks every error class. Acknowledged non-strict accepts only enumerated musical waivers, rejects stale/mismatched loss-plan hashes and unacknowledged rules, and emits exactly the declared omissions/approximations.
- Integrity, encoding, NSF/ABI, DMC/game layout, missing assets and required-verification errors block even with a non-strict acknowledgement.
- Manifest version/policy/loss fields and WAV/MIDI/raw-DMC sidecars are present for every export.

### NSF

- Static parser independently validates header, payload, bank map, INIT/PLAY locations and metadata.
- [NSFPlay](https://github.com/bbbradsmith/nsfplay) renders every song/region/loop/bank/DMC path; cross-check a second emulator/player.
- Compare exported-driver traces/audio with direct engine under matched conditions.
- Hardware/flash-cart player test for final hardware claim.
- Candidate driver fixture records source commit `07b8c22c6c84e568ee405301737056fd53998ca5`, assembler/tool version, configuration flags, binary hash, license notice, and the exact supported strict subset.

### Game integration

- Clean checkout/toolchain assembles and links generated example with emitted flags/layout.
- Run mapper, vector, DMC bank lifetime, song update and SFX arbitration tests.
- Measure worst-case update inside representative game load with OAM/DMC active.
- NSF success is not accepted as a substitute for any game test.

### DMC/MIDI/WAV

- Independent decoder checks DMC bits/level; optional byte comparison when emulating another converter's exact algorithm.
- Independent SMF parser reads MIDI; loss report matches intentionally unsupported constructs.
- Independent WAV reader validates lengths/rates/formats; canonical PCM hashes and stem timing match.

## 7. Real-time and performance verification

### RT allocation guard

A test allocator counters allocations/deallocations in callback during:

- ordinary playback and dense effects/DMC;
- command drain and queue saturation;
- snapshot replacement/old-context return;
- meters/position events;
- sample-rate conversion and variable host buffer sizes.

Expected steady-state count is zero. Third-party APU/backend allocations must be moved to initialization or the candidate rejected/adapted.

### Deadline and soak

- Benchmark worst callback time, not just average offline throughput.
- 10-minute standard/stress stream on each reference device; record application/device xruns.
- 60-minute edit/play/MIDI/device-reconnect soak with heap snapshots after warm-up.
- Criterion benchmarks for compile/render/serialize/DPCM; performance changes require before/after results and identical traces.
- Shared CI timings are informational; release gates run on controlled reference hardware.

## 8. MIDI and GUI tests

- MIDI Note On/Off, zero-velocity Note On, simultaneous notes, channel mapping, disconnect/reconnect and full input queue.
- Timestamp-to-audio policy and quantization at tick/row boundaries.
- Tracker complete keyboard-only workflow, selection/paste/resize/undo and incompatible channel paste.
- Physical-key note release on focus loss/window deactivation/dock drag; no repeats/stuck notes; US/Dvorak/AZERTY and IME cases.
- Piano roll cannot commit hidden polyphony; chord assist preview matches resulting domain events.
- Triangle has no conventional volume control; pulse duty/inverted labels and noise/DMC mappings are correct.
- Mock engine supports transport, errors and device states in every screen.
- `egui_kittest` accessible names/roles/actions plus NVDA/VoiceOver/Orca manual workflows; color-independent diagnostics and scaling/high contrast.

## 9. Continuous integration tiers

### Every change

- `cargo fmt --check`, Clippy with documented warnings policy, `cargo test --workspace --locked`.
- Headless unit/integration/property tests and canonical trace/PCM goldens.
- Domain/API consumer contract test and GUI mock tests.
- Dependency/license/advisory checks.

### Scheduled or pre-release

- Full versioned ROM/reference differential corpus.
- Native OS GUI accessibility/device tests.
- NSF independent-player matrix and clean game toolchain builds.
- Performance, RT allocation, deadline and soak tests.
- Hardware/flash-cart/audio recording comparisons for declared hardware accuracy.

External tools are pinned and optional for ordinary contributor builds; release artifacts record their exact results. GPL reference tools remain external and are not linked into ChipComposer.

## 10. Mandatory production-ready gate

Production release requires all of the following:

- [ ] All documented base channel/frame/status/mixer unit tests pass for NTSC and PAL.
- [ ] Chosen versioned ROM conformance scope passes or every exception is publicly documented and approved; no tracker-critical exception remains.
- [ ] Deterministic offline/RT equivalence passes across block sizes and supported platforms.
- [ ] RT steady-state allocation count is zero and reference stress playback meets approved xrun/deadline budgets.
- [ ] Complete project round-trip/migration/corruption/atomic-save suite passes.
- [ ] Every validation rule has boundary/mode tests and correct hardware-vs-driver provenance.
- [ ] Strict direct-engine vs target-driver conformance corpus passes.
- [ ] Every exported NSF song/region/bank passes independent playback; game example clean-builds/runs separately.
- [ ] DMC conversion/layout, MIDI loss, WAV/stem and package integrity tests pass.
- [ ] Keyboard/accessibility/device-loss workflows pass native platform tests.
- [ ] License inventory, third-party notices, reproducible driver binaries and verification reports are published.

A polished GUI or successful audible demo cannot waive any audio, strict parity, persistence, or independent-export gate.
