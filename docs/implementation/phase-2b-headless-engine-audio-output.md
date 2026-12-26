# Phase 2B — Headless Sequencer/Renderer and CPAL Adapter

**Date:** 2026-12-03
**Scope:** Headless timeline engine, offline context, prepared real-time handoff,
and isolated CPAL output adapter.
**Status:** **Complete for the declared prototype scope.** This is a pre-gate
manual-timeline engine. Domain song compilation (`CompiledSong`), full playback
controller/event surface, checkpoint seek, device recovery, and external
conformance remain open.

## 1. Implemented

### 1.1 `nes-engine` crate

- Added an immutable `Timeline` of cycle-stamped `ApuOperation`s:
  - register writes and `$4015` status reads;
  - preloaded DMC memory image;
  - deterministic content hash;
  - optional whole-timeline loop length.
- Added a stable-sort `TimelineBuilder` with loop-boundary validation.
- Added `TimelineContext`:
  - manually stepped `EngineContext` implementation;
  - exact rational CPU-cycle/sample-rate phase accumulation;
  - operation scheduling at cycle boundaries;
  - whole-timeline loop with continuing APU state;
  - `ResetVoices` seek;
  - Play/Pause/Stop/SetLoop/PanicSilence commands;
  - fixed command budget per block.
- Added `CommandQueue`/`CommandSource` with fixed capacity and no growth.
- Added offline `render_offline`, `RenderSink`/`render_to_sink`, frame ceilings,
  and timeline trace hashes.
- Added `TimelineContextFactory`/`PreparedRealtimeContext` for all-off-RT
  preparation and boxed callback-owned context handoff.

### 1.2 `nes-audio-output` crate (CPAL 0.18.2)

- Isolated CPAL native dependency in the adapter crate only.
- Device selection by name or system default; requested sample rate/buffer hint.
- Negotiated sample rate/channel format; i16/u16/f32 device conversion.
- Preallocated callback scratch and bounded chunking for host callbacks larger
  than the scratch.
- Canonical mono frame duplication/interleaving to device channels.
- Fixed-capacity `rtrb` command queue for control-thread transport commands; no
  allocation or unbounded drain in the callback.
- Atomic device-error flag reported from the CPAL error callback.
- Stream play/pause controls and prepared timeline identity access.
- No CPAL type leaks into domain/engine/APU contracts.

- Added stable `RenderingMode::Trace` and `RenderingMode::BandLimitedBox4`.
  `BandLimitedBox4` averages four point samples per output frame as a named
  prototype anti-alias approximation; it is not a verified sinc resampler.
- Added a device/engine rendering-mode setting; the CPAL adapter selects
  `BandLimitedBox4` by default, while trace/golden tests use `Trace`.

### 1.3 Verification and parity

- Engine offline and manually stepped outputs are identical across 1, 17, 128,
  256, 500, and irregular block partitions for both rendering modes.
- Band-limited prototype output is distinct from point sampling and remains
  block-partition invariant.
- Engine streaming sink output matches offline rendering.
- The engine reproduces the APU representative trace PCM hash from the
  cross-crate fixture, proving the shared register/PCM path.
- Transport pause/play/stop/seek and panic-silence behavior are tested.
- Whole-timeline looping is tested against non-looping playback.
- CPAL format conversion and bounded scratch rendering are tested without a
  physical device.
- Steady-state engine stepping and device-format conversion report zero
  allocations under the allocation-counter guard.
- Unknown device names fail closed.

## 2. Files

Workspace:

- `Cargo.toml` (members/dependencies)
- `Cargo.lock`
- `README.md`
- `AGENTS.md`
- `docs/implementation/README.md`

Engine:

- `crates/nes-engine/Cargo.toml`
- `crates/nes-engine/src/{lib,timeline,command,context,render}.rs`
- `crates/nes-engine/tests/{engine,engine_golden}.rs`

Audio output:

- `crates/nes-audio-output/Cargo.toml`
- `crates/nes-audio-output/src/{lib,format}.rs`
- `crates/nes-audio-output/tests/output.rs`

APU support:

- `crates/nes-apu/src/lib.rs` (public `current_sample` for the shared render path)
- `crates/nes-apu/tests/dmc_mixer_pcm.rs`
- `crates/nes-apu/tests/fixtures/representative_trace_v1.json`
- `crates/nes-apu/tests/golden_trace.rs`

## 3. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **192 passed, 0 failed, 1 ignored**. |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed: advisories, bans, licenses, sources. |

## 4. Retained limitations

- No domain song compiler/`CompiledSong`; timelines are manually constructed.
  Domain→timeline integration remains Phase 3.
- No full `PlaybackController`, GUI state/event queue, snapshot replacement
  permit/retirement, or latest-value telemetry; only bounded transport commands.
- Loop scope is whole-timeline; song/section/order/pattern scopes await the
  compiler.
- Seek is `ResetVoices` only; no full checkpoint reconstruction.
- `BandLimitedBox4` is a prototype 4x box average, not a windowed-sinc
  band-limited resampler; renderer quality/conformance remains subject to the
  Phase 2 gate.
- CPAL device recovery is not implemented beyond reporting an error flag; no
  real-device, device-loss, or xrun test was executed.
- Allocation-counter guards cover steady-state engine stepping and device-format
  conversion. A real CPAL callback allocation/deadline baseline and device/xrun
  test were not executed.
- CPAL 0.18.2 and its native backends are a provisional research-tier
  dependency; license/advisory gate passes, but project license approval and
  platform/device testing remain open.
- No external ROM/emulator conformance; representative PCM is a self-golden
  regression and APU/engine parity check.

## 5. Next

Phase 3: compile canonical domain songs into immutable engine timelines, add
strict/direct-driver fixture comparison, and integrate playback commands with
the engine context. Phase 4 GUI work can then consume the mockable controller.

## 6. Milestone 2 callback-baseline addendum (2026-12-22)

A test-only probe measured the real `AudioStreamHandle` and
`CpalPlaybackController` CPAL callback paths twice in optimized builds at a
negotiated 48 kHz on one Linux host. Across accepted configurations, the
callback-thread allocation guard recorded zero allocations/deallocations and
CPAL reported no Xruns or other stream errors. The test used an empty/silent
NTSC timeline, PulseAudio and JACK ALSA devices, and requested buffer hints
128/256/512; actual host blocks differed from hints and JACK rejected 128/256.
The host-reported callback-to-playback delay was about 43–61 ms on PulseAudio
and 10.667 ms on JACK 512. The owner approved this two-run optimized 48 kHz
baseline for the tested workload/environment, subject to the limitations below.
This is evidence only for the measured silent-timeline/single-host workload; it
does not establish round-trip latency, backend-internal XRUN counts,
active-composition performance, a soak result, or a universal/cross-platform
performance claim. Explicit
48 kHz selection on the PulseAudio device returned `UnsupportedSampleFormat`;
the successful PulseAudio runs used its default configuration, which negotiated
48 kHz stereo `f32`. Full raw
measurements, reproduction command, and limitations are in the M2 remediation
report.
