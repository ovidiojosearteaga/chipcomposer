# ChipComposer — Audio Engine Review

## Overall judgment

The separation of APU emulation, music sequencing, deterministic offline rendering, and device output is sound. The callback policy is appropriately strict: no filesystem, GUI, logging, blocking locks, unbounded work, or post-initialization allocation. Immutable prepared contexts with off-thread reclamation are a strong design direction, not a guarantee by themselves; the ownership protocol needs stress tests.

The proposed engine is viable if it defines a precise PCM contract and proves the selected APU can satisfy timing, determinism, memory, and callback budgets.

## APU implementation strategy

Prototyping a maintained Rust APU behind the application-owned API is preferable to immediately rewriting a complex implementation. The spec correctly treats the candidate’s unstable direct API and batching behavior as risks and requires a pinned version, test corpus, allocation tests, and fallback decision.

The candidate gate should specifically record:

- exact register/cycle test scope and documented omissions;
- NTSC/PAL profile support and deterministic reset state;
- DMC read interface, DMA timing scope, status read behavior, and serialization/checkpoint completeness;
- whether the implementation accepts cycle-stamped writes at sufficient granularity;
- whether APU output is integer/deterministic across supported targets;
- worst-case callback cost with the actual maximum host buffer;
- licensed source/binary provenance if vendored.

## Rendering and timing

The integer cycle timeline, explicit rational phase accumulator, shared scheduler for offline and real-time processing, and block-size-invariance requirement are strong. Deterministic output should be stated as a property of a named renderer version and input state, not of all possible physical console output.

### H-02 — Define audio frame units and channel mapping

The current public PCM slice contracts do not say whether a length is mono frames or interleaved samples, and the CPAL adapter’s responsibility for channel mapping is only prose. See [H-02](01-critical-findings.md#h-02--real-time-pcm-frame-and-channel-contract-is-ambiguous). The least ambiguous contract is: engine renders canonical mono frames; output adapter adapts them to negotiated device channels/format using preallocated bounded work.

### M-04 — Select one owner for each resampling stage

The APU crate owns band-limit/resampling of APU output; `nes-export` is also described as owning WAV/resampling/DPCM conversion. These can be different stages (APU-cycle-to-PCM rendering versus source-WAV-to-DPCM conversion), but the documents should name them separately. Also identify the canonical WAV path so output conversion is not duplicated between engine and export. See [M-04](08-recommended-corrections.md#m-04--separate-apu-output-resampling-from-dpcm-source-resampling).

### M-08 — Specify device reconfiguration continuity

The device adapter negotiates actual rate and recreates streams after device loss, but does not state how a rate/channel change affects the resampler phase and playback state. Preserve engine/song position while rebuilding device-specific conversion state off the callback; define whether the transition pauses, crossfades, or resumes with a discontinuity. See [M-08](08-recommended-corrections.md#m-08--define-playback-state-across-device-reconfiguration).

## Real-time risks to keep visible

- **Callback size is not fixed by request.** CPAL documents that requested buffer sizes are approximate and actual callback slices may vary. The engine must be bounded by the actual slice and have an explicit maximum/preallocation strategy.
- **No allocation/deallocation includes drops.** The snapshot-reclamation plan correctly addresses this. Test rejected/cancelled replacement and device shutdown paths, not just successful swaps.
- **Queue overflow policy must preserve critical transport commands.** Existing priority/coalescing policy is reasonable; prove that panic/stop cannot be starved.
- **Logging and error formatting stay off-RT.** Static codes plus bounded queues are the right pattern.
- **Real-time success is platform-specific.** A zero-allocation callback is not enough; measure deadline margin, callback duration percentiles, xruns, and device behavior per supported backend.
- **Offline and RT equality is meaningful only at a defined canonical point.** Device format conversion, channel duplication, OS resampling, and device gain should not enter the canonical PCM hash.

## Accuracy limitations appropriately disclosed

The specs do not claim that APU-only emulation can reconstruct arbitrary game CPU stalls caused by DMC DMA. This is the right boundary. For game-level DMA/raster safety, the driver and game schedule, CPU reads/writes, OAM DMA, mapper behavior, and workload need to be modeled or measured. An APU register trace can establish APU behavior, not certify every game’s CPU timing.

The deterministic reset policy, filters, and band-limiting are correctly categorized as emulator/render choices. Triangle and DMC held DAC state should remain part of the state model; “stop” or “panic” may mute the host monitor but must not be described as a hardware reset.

## Testing acceptance

The test strategy is strong: exact boundary tests, a versioned ROM corpus, differential references, separate PCM/render tests, block partition equivalence, stress replacement, queue saturation, and cross-platform hash checks. Improve it by linking each gate to the selected APU revision and naming the scope excluded from the CPU/DMA model.

## References

- [NESdev APU](https://www.nesdev.org/wiki/APU), [DMC](https://www.nesdev.org/wiki/APU_DMC), [DMA](https://www.nesdev.org/wiki/DMA), [Mixer](https://www.nesdev.org/wiki/APU_Mixer)
- [CPAL buffer size](https://docs.rs/cpal/latest/cpal/enum.BufferSize.html)
- [CPAL device output callback](https://docs.rs/cpal/latest/cpal/trait.DeviceTrait.html)
- [rtrb](https://docs.rs/rtrb/latest/rtrb/)

