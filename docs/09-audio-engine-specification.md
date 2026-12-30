# Audio Engine Specification

**Status:** proposed  
**Crates:** `nes-apu` (hardware emulation/rendering), `nes-engine` (domain compiler/sequencer/transport/offline), `nes-audio-output` (optional CPAL adapter).  
**Mandatory independence:** none of these crates depends on the GUI.

## 1. Goals and accuracy claim

The engine must turn canonical compositions and direct register traces into deterministic base-NES audio, with correct documented digital behavior and explicitly scoped analog/output approximations. It supports interactive preview, real-time song playback and headless offline rendering from the same compiled song/register scheduler.

“Accurate” means:

1. Documented register/cycle/channel behavior passes the selected versioned conformance corpus.
2. Nonlinear mixing follows NESdev equations within a versioned fixed-point approximation.
3. Band-limiting, resampling, external console filters, seek reset and power state are named emulation choices.
4. DMC DMA effects on a sound driver are only claimed when the corresponding CPU/driver schedule is modeled; an APU-only preview does not prove game timing.
5. Exported-driver parity is independently tested before strict production export.

## 2. Implementation strategy: native Rust, reuse first

### Alternatives

| Approach | Technical implications | License/interoperability | Decision |
|---|---|---|---|
| Fresh Rust APU | Maximum API/RT control; high cost in sweep/frame/DMC/DMA edge cases and validation | Project-controlled; substantial schedule risk | Fallback only after reuse prototype fails documented gates |
| Adapt `tetanes-core` | Maintained native Rust five-channel APU, band-limited output/tests; direct API unstable and batching may affect latency | MIT/Apache-2.0; exact-pin/wrap/vendor attribution | **Recommended first path** |
| `rustynes-apu` | Attractive modular safe Rust implementation | GPL-3.0-or-later; project license currently undecided | Evaluate only if GPL accepted |
| Link C/C++ emulator APU | Established accuracy potentially, but object/thread/allocator/build complexity | FFI unsafe and license review; violates Rust-native preference | No production recommendation |
| External emulator process for all audio | Avoids integration but adds IPC/latency/nondeterminism | Heavy external runtime, poor preview | Verification only |

### Selection gates

Prototype exact-pinned `tetanes-core = 1.0.0` behind the application-owned API. Its direct APU API is explicitly unstable, so no `tetanes` type appears in domain/engine/GUI public contracts. Evaluate:

- required ROM/register trace results and known failures;
- 10,000-CPU-cycle synthesis batching (~5.6 ms NTSC) and whether sample draining supports callback deadlines;
- no allocation after initialization and bounded buffer growth;
- cycle-stamped writes, DMC memory callback, region/reset control;
- per-channel taps/stems, deterministic offline output and CPU cost;
- feasibility of isolating only necessary APU modules if the full emulator dependency is undesirable.

If approved, keep the dependency with deliberate upgrades. If only the broad dependency/unstable access is problematic, vendor the minimum required modules with MIT/Apache notices and upstream revision in an ADR. If accuracy/RT gates fail, compare GPL candidate after license approval or implement fresh against the same contract. The rest of the architecture does not change.

## 3. Subcomponents

```mermaid
flowchart LR
    P[Project snapshot] --> C[Song compiler]
    C --> T[Immutable tick/effect timeline]
    T --> S[Sequencer transport]
    CMD[Fixed-size live commands] --> S
    S --> W[Cycle-stamped APU operations]
    W --> P1[Pulse 1]
    W --> P2[Pulse 2]
    W --> TR[Triangle]
    W --> N[Noise]
    W --> D[DMC + memory reader/fetch observer]
    W --> F[Frame counter/status]
    P1 --> MX[Nonlinear mixer]
    P2 --> MX
    TR --> MX
    N --> MX
    D --> MX
    F --> P1
    F --> P2
    F --> TR
    F --> N
    MX --> BL[Band-limit / resample / output filter]
    BL --> RT[CPAL integer-to-device conversion]
    BL --> OFF[Offline sink / WAV]
```

`nes-apu` owns channel/frame/mixer and APU-cycle-to-canonical-mono-PCM rendering. `nes-engine` owns sequencing and shares the same headless renderer for offline output. `nes-audio-output` owns the OS stream, negotiated channel mapping, and device sample-format conversion. `nes-export` owns source-WAV-to-DPCM resampling/encoding and WAV file writing; these are distinct from APU output rendering.

## 4. APU state requirements

### 4.1 Pulse units

Each pulse unit SHALL implement:

- 11-bit reload/current timer and APU-rate clocking;
- 8-step duty sequencer with exact four sequences, including inverted 25%;
- high-write phase reset and envelope restart;
- constant volume/envelope and shared loop/halt behavior;
- length load/enable/halt behavior;
- sweep divider/reload/target calculation and update conditions;
- pulse 1 ones'-complement vs pulse 2 two's-complement negated sweep;
- current timer period `<8` and target `>7FF` muting, including disabled-sweep overflow (the transient countdown is not the mute comparison);
- output gating and channel DAC level `0…15`.

Writes to timer reload need not reset the current countdown unless documented. Avoid accidental simplifications such as resetting phase on every frequency change.

### 4.2 Triangle unit

- CPU-cycle timer, 11-bit reload and exact 32-step 4-bit sequence.
- Linear reload value/flag/control and quarter-frame ordering.
- Length counter and shared control/halt.
- Sequencer advances only when both counters are nonzero.
- Halt freezes phase and holds last DAC level; high write sets linear reload but does not reset phase.
- No conventional volume parameter and no pulse low-timer mute.

### 4.3 Noise unit

- 15-bit LFSR with documented bit 0/1 or 0/6 feedback, right shift and bit-14 insertion.
- Mode change does not reset state; support normal 32767 and state-dependent 31/93 short sequences.
- All 16 NTSC/PAL direct CPU-cycle table entries.
- Envelope/length and output gating.
- Deterministic model reset explicitly initializes LFSR for reproducibility while documentation acknowledges conflicting physical power-up references.

### 4.4 DMC unit

- Separate output timer/shift/silence counter, sample buffer, memory reader address/bytes remaining, IRQ/loop/restart behavior.
- 7-bit output level, direct `$4011`, LSB-first deltas: subtract 2 only at level ≥2 and add 2 only at level ≤125; otherwise leave the level unchanged (not arithmetic saturation), and never wrap.
- All NTSC/PAL rate entries and eight-clock empty-buffer behavior. Rate-table periods remain measured in CPU cycles and are all even.
- DMC timer input is clocked on the APU phase grid (every second CPU cycle), per NESdev "APU", "APU DMC", and "APU Divider" timer/divider semantics. The deterministic model's reset uses `apu_phase = 0` (the first advanced APU-rate tick is at CPU cycle 2) and starts the DMC countdown at the region's rate-index-0 period; these are emulation/product reset policies, not claims of universal physical power-on phase. `DmcState.timer_counter` retains CPU-cycle units and decrements by two only on APU-grid ticks.
- `$4010` changes the rate/reload value without restarting or replacing the current countdown (NESdev "APU Divider": changing a divider's period reload value does not affect its current counter). The current countdown expires first; that output clock's reload and subsequent spacing use the newly selected period.
- Start `$C000+64A`, length `16L+1`, address wrap to `$8000`.
- `$4015` start/stop/status/IRQ behavior and final-fetch IRQ semantics.
- Nonblocking one-byte memory trait; preloaded immutable memory for RT.
- The M2 DMC reader-fetch observer reports only the APU model's sample-reader fetch request (modeled request cycle and CPU address). It does not report CPU stall duration or model the CPU bus, halt/get phases, OAM-DMA arbitration, register conflicts, or game-cycle timing. Full CPU-bus arbitration, OAM-DMA interaction, and game-cycle scheduling are deferred; the documented hardware's normal 3/4-cycle stalls remain hardware facts, not claims made by this APU observer.

An APU-only engine can account for DMA stalls only when its declared timing model receives the schedule information needed to derive them; the M2 reader-fetch observer does not model or apply stalls. It cannot infer arbitrary game instruction delays. A future driver/game verification layer must supply the required CPU read/write and OAM-DMA schedule before making such claims.

### 4.5 Frame counter/status/global

- Exact NTSC/PAL 4/5-step event cycles and quarter/half distribution.
- `$4017` 3/4-cycle delayed reset and immediate quarter+half clocks for mode 1.
- Frame IRQ inhibit/status/races and DMC IRQ clearing distinctions.
- `$4015` enable/disable/length/DMC semantics and status reads.
- Explicit reset kind (`PowerOnModel`, `ResetModel`, `DeterministicRender`) with documented state initialization. Do not imply physical power state is universally deterministic.

Early RP2A03 noise/frame variants, open-bus bit 5 and revision-specific stop-DMA bugs are optional accuracy-profile work, not silently included in base correctness claims.

## 5. Time and sequencing

### 5.1 Canonical clocks

- `CpuCycle(u64)` is authoritative for APU operations.
- NTSC and PAL nominal CPU clocks are exact rational rates from `nes-hardware` (`19_687_500 / 11` Hz and `53_203_425 / 32` Hz). CPU-cycle-to-output-frame conversion uses an integer rational phase accumulator; any deliberate approximation is versioned and tested.
- `Tick(u64)` is one driver/engine music update.
- `Row` maps to one or more ticks according to song timing/groove. Groove phase is derived from the absolute song-row ordinal, including row counts across section/order boundaries; seeks and loop-backs derive phase from the destination position.
- `OutputFrame(u64)` maps to requested host sample rate through a deterministic rational phase accumulator.

No host wall clock or callback count changes song speed. RT advances by exact frames requested and carries fractional CPU-cycle remainder.

### 5.2 Compiler output

For each song, the compiler resolves:

1. Section/order/pattern traversal, pattern lengths and loops.
2. Tick timestamps from refresh/groove and tempo effects.
3. Row note/instrument/volume/effect operations in stable column order.
4. Instrument hardware register initialization and per-tick macro/effect programs.
5. Note pitch to region-specific timer/period index; unsupported values become diagnostics.
6. Note cut/release and length-counter behavior.
7. DMC sample memory and rate/loop/start/stop operations.
8. Loop/seek checkpoints and total duration where finite.

A register log representation is used for conformance:

```rust
pub struct ApuOperation {
    pub cpu_cycle: u64,
    pub kind: ApuOperationKind,
}

pub enum ApuOperationKind {
    Write { address: u16, value: u8 },
    ReadStatus { open_bus: u8 }, // CPU open-bus input; result/side effects included where relevant
    CpuRead,    // timing-model operations when DMA precision is enabled
    OamDma { page: u8 },
}
```

Not every direct preview needs `CpuRead`/OAM events; strict driver verification does. Operations are sorted deterministically, with same-cycle ordering documented from target driver semantics.

### 5.3 Instrument/effect execution

- Hardware envelope/length/sweep execute in the APU.
- Volume/duty/arpeggio/pitch macros execute in the sequencer at defined ticks and are labeled driver behavior.
- Pulse software volume sequences and hardware envelope are mutually exclusive unless the selected driver defines composition.
- Pitch slides update low/high register writes according to phase-reset policy; no hidden per-sample pitch capability.
- Noise “pitch” selects discrete indices. DMC triggers select rate index and instrument sample.
- Effects persist/cancel exactly as the effect registry states. Initial supported effect set is the strict driver subset, not every FamiTracker/0CC effect by implication.

### 5.4 Transport and seek

- Play starts/resumes the selected scope. **Pause** freezes both musical transport and APU state at an exact processed cycle; a short monitor-output ramp avoids a click but does not advance envelopes/counters/DMC, so resume continues the frozen state. **Stop** silences monitor output, returns transport to the scope start, and makes the next Play use the deterministic start/seek policy rather than pretending that triangle/DMC held DAC levels are instant hardware zero. **PanicSilence** immediately zeros device output and suspends processing; the next Play requires deterministic reset/resume selection. Monitor ramps/silence are host playback controls, not exported APU behavior.
- Pattern/section/song loop scope affects sequencer traversal, not APU hardware. At coincident boundaries, the most specific applicable scope wins (`Order > Section > Song`); loop destinations remain within their declared scopes.
- `ResetVoices` seek initializes a deterministic state at the target; `ReconstructFromCheckpoint` restores complete sequencer/APU state needed by the declared accuracy.
- A checkpoint includes frame counter, channel timers/phases/counters/envelopes/sweeps, noise LFSR, DMC reader/output/buffer state and active effect programs. If the reused APU cannot serialize all state, initial release exposes only `ResetVoices` plus optional simulate-from-start offline seek; it must not claim full seek fidelity.
- APU channel/DMC state follows actual continuous playback across a loop-back. Sequencer groove phase is derived from the canonical destination row, as specified by the domain timing contract. Offline loop count is bounded.

## 6. Mixing, band limiting, and output

### 6.1 Nonlinear mixing

Implement NESdev pulse and TND equations before host resampling:

```text
pulse_out = 95.88 / (8128 / (p1 + p2) + 100)
tnd_out   = 159.79 / (1 / (tri/8227 + noise/12241 + dmc/22638) + 100)
```

Zero-input groups return zero. For deterministic cross-platform output, use a versioned fixed-point evaluation or precomputed integer lookup table with documented precision. Native floating-point UI values are not allowed to change mixer state.

### 6.2 Output rendering modes

| Mode | Purpose | Requirement |
|---|---|---|
| `Trace` | Digital conformance | Cycle/DAC/register state without analog filter claims |
| `BandLimited` | Default preview/render | Band-limit step changes to reduce aliasing; deterministic versioned kernel |
| `UnfilteredDiagnostic` | Debugging | Clearly labeled aliased point samples; not default musical output |
| `ConsoleFilter` optional | RCA/console-style presentation | Versioned external filter preset, separate from APU correctness |

> **Pre-freeze implementation note:** the current prototype exposes `Trace`
> (point samples) and `BandLimitedBox4` (four point samples averaged per output
> frame). `BandLimitedBox4` is a named anti-alias approximation, not a verified
> windowed-sinc band-limited renderer; conformance/quality gates remain open.
> The CPAL adapter selects it by default, while trace/golden tests use `Trace`.

The selected TetaNES band-limited approach can satisfy `BandLimited` if its determinism/instrumentation passes tests. Output sample rate is configurable at initialization. Resampling coefficients/kernel state are precomputed/preallocated; no arbitrary allocation per callback.

Base APU output is canonical mono signed-16-bit PCM, one element per output frame. The engine/APU slice length is a frame count, not a byte count or interleaved-sample count. The CPAL adapter maps each mono frame to the negotiated device channels and converts to the negotiated sample format. It handles variable callback lengths based on the actual host slice and performs no allocation/deallocation in the callback. Channel stems use identical full-APU timing/state with selected taps; simply disabling other channels can change nonlinear mixing and must be labeled differently.

### 6.3 PCM conversion

- Offline canonical PCM is mono signed 16-bit by default with documented fixed scaling/clipping; optional 32-bit float export uses the same master before conversion.
- No normalization by default because it changes gain based on whole-song content. Optional gain/dither is explicit and versioned.
- `nes-audio-output` converts canonical mono frames to CPAL `i16`, `u16`, or `f32` buffers and channel interleaving outside APU logic.
- Metering taps post-mix/pre-device-gain are defined consistently; UI monitor gain does not alter exported PCM unless explicitly selected.

> **M4 prototype monitoring implementation note (2026-12-29; provisional, unfrozen):**
> The current prototype implements runtime observation as fixed-size,
> allocation-free state only; it does not change canonical PCM or add UI monitor
> gain. `nes-apu` exposes `ApuChannelOutputs` (raw mixer-input DAC values:
> pulse/triangle/noise `0..=15`, DMC `0..=127`), `Apu::current_channel_outputs()`,
> and the allocation-free `Apu::render_mono_frames_with_tap` callback;
> `render_mono_frames` delegates with a no-op tap. Triangle taps include the
> deterministic held/reset baseline (including reset step 15) and must not be
> read alone as musical activity. `nes-engine` normalizes per-channel peaks
> (`raw * 65535 / 15`; DMC `raw * 65535 / 127`) into fixed `ChannelLevels`, and
> publishes fixed `MonitorSnapshot` values (`post_mix_peak`, `post_mix_rms`,
> `channel_levels`, `sequence`, `generation`, `stream_epoch`, `valid`) via
> defaulted `EngineContext::take_channel_levels` and
> `PlaybackController::latest_monitor` (default `None`). `nes-audio-output`
> measures post-mix peak/RMS from canonical mono `i16` scratch before device
> format conversion, merges engine channel taps over bounded chunks, publishes
> once per callback through preallocated atomics, and invalidates/advances the
> stream epoch on pause/stream retire/recovery/fatal fault (transient XRUNs leave
> the monitor intact). `AudioStreamHandle::latest_monitor()` exposes the same
> snapshot; internal monitor/accumulator types remain private. The GUI consumer
> gates live display on current generation/epoch/sequence freshness and shows
> unsupported/inactive states otherwise. These APIs are provisional/unfrozen
> (`docs/16` §15); no gain control or physical/analog measurement claim is made.

## 7. Real-time processing

### Callback sequence

1. Drain at most a fixed budget of prioritized fixed-size commands. Panic/stop/transport take precedence; excess preview commands coalesce or return diagnostics.
2. Install any prepared context/snapshot through bounded ownership swap and return old ownership off-RT.
3. For each requested output block, advance CPU-cycle phase and apply scheduled operations in order.
4. Clock APU/DMC/mixer and render exactly the requested frames into the provided/preallocated buffer.
5. Update latest-value position/levels and enqueue bounded important events.
6. Never wait, allocate, access files/GPU/GUI/MIDI or process unbounded catch-up work.

If the host is late, the engine does not simulate unbounded missed wall time. It renders the next requested song frames and records device xrun separately. A long callback cannot trigger an unbounded command/event backlog.

### Preview

MIDI/computer-key preview sends fixed-size channel/note/instrument commands. If the instrument is not already in the active prepared preview bank, control first prepares it. Note-off occurs on release/focus loss/device disconnect/stop. Polyphonic computer/MIDI input can preview on explicitly assigned different APU channels, never extra voices in one channel.

> **M4 prototype preview implementation note (2026-12-29; provisional, unfrozen):**
> The implemented A1 prototype path is direct-APU audition, not export/target
> driver parity, and has documented limits:
> - `preview_note_command(project, channel, instrument, &NoteValue)` reuses the
>   canonical compiler's instrument/note-timer/register encoding to produce
>   bounded `PreviewNoteCommand`/`PreviewStopCommand` values carrying up to
>   `MAX_PREVIEW_WRITES = 8` `PreviewRegisterWrite` entries (`PreviewWrites`,
>   `Copy`, allocation-free). `TransportCommand`/`PlaybackCommand` carry these
>   precompiled writes through the bounded RT ring; the RT callback does not
>   allocate or compile.
> - Physical-key audition is explicit opt-in (`audition_physical_keys`, default
>   off). Chromatic pulse/triangle preview is supported; Noise/DMC physical-key
>   audition is not supported, and DMC preview returns typed
>   `PreviewError::DmcPreviewUnsupported`. Other typed errors cover missing/
>   incompatible instruments, unsupported/out-of-range notes, and write-capacity
>   overflow.
> - Preview requires an already-ready `PlaybackController` (no automatic
>   device-open path). Note-off/release/focus loss/device disconnect/Stop/
>   PanicSilence/project edit/fault/teardown cleanup is implemented; bounded
>   pending-stop retry handles command-ring saturation without reporting false
>   release. Stop/PanicSilence release preview APU state; concurrent preview on
>   another channel can still leave triangle held-DAC behavior per
>   `$4008=0x00` canonical cut encoding.
> - Unlike this section's general "control prepares the instrument bank" text,
>   the A1 prototype does not implement a prepared preview instrument bank; this
>   is a disclosed prototype deviation. See `docs/16` §15 and
>   `NATIVE_A1_VERIFICATION.md`; APIs remain provisional/unfrozen.

## 8. Offline rendering

- Uses `CompiledSong` and the same `nes_engine::EngineContext::process` state transitions in manually stepped blocks. `EngineContext` is a headless engine contract; `nes-audio-output` only adapts it to CPAL, so offline rendering has no output-crate or CPAL dependency.
- Block size must not change trace or PCM. Test 1, 17, 256, 512 and irregular blocks.
- Supports sample rate, start/duration/loop/tail, channel taps, Trace/BandLimited/filter mode, and streaming sink.
- Cancellation occurs between bounded blocks; partial artifact remains staging only.
- Result includes compiler/APU/renderer versions, content/trace hash and diagnostics.
- For bit-exact cross-platform claims, expose integer output from `nes-apu`; CPAL-only float conversion is not part of the canonical hash.

## 9. Audio output/device management

- Enumerate defaults and supported configurations outside playback callback.
- Request 48 kHz/256 frames low-latency preset but negotiate actual supported rate/format/buffer.
- Handle variable buffer sizes and device loss; recreate stream on control thread.
- Device loss or negotiated rate/channel change pauses transport at the last acknowledged song position, stops/recreates the stream on the control thread, and rebuilds device-specific conversion state off-RT. Resume at that position with `ResetVoices` unless a complete checkpoint is explicitly supported; exact oscillator/DMC continuation is not claimed by default. A short host-output ramp is allowed to suppress a click, but does not advance or alter APU state.
- Preserve musical position using engine frame count, not device clock guesses.
- Report measured buffer and xruns; do not promise total latency from requested frames.
- Offline operations remain available with no device.

## 10. Error handling and diagnostics

| Condition | Engine behavior |
|---|---|
| Invalid note/timer | Strict compile error; Composer diagnostic and documented silent/unsupported result |
| Driver effect unsupported | Strict compile error before playback/export |
| DMC memory missing/invalid | Compile/device initialization error; never file load in callback |
| Command queue full | Nonblocking error/coalescing with counter; transport errors surfaced |
| Output buffer config unsupported | Negotiate alternative or typed device error |
| APU invariant failure in debug | Fail test/debug assertion; release uses safe defined behavior and error code where user-triggerable |
| Device disconnect/xrun | Bounded event, pause/recovery policy, project unaffected |
| Driver parity mismatch | Release-blocking strict-export defect |

## 11. Required engine fixtures

1. Each pulse duty/timer/sweep/envelope/length boundary.
2. Triangle counters/halt/resume/ultrasonic timer and held DAC.
3. Noise all region periods/modes from known LFSR states.
4. DMC rates/address/length/loop/IRQ/empty buffer/direct level/DMA schedules.
5. `$4017` exact sequence/write delays and `$4015` status races.
6. Mixer zero/max/DMC attenuation and filter/resampler goldens.
7. A song with patterns reused across sections, groove, loops, all effects and DMC.
8. Offline vs RT block-size equivalence and snapshot replacement under load.
9. Direct engine vs exported driver trace for strict effect corpus.

Detailed verification thresholds and references are in [Testing Strategy](12-testing-strategy.md).
