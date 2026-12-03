---
name: ChipComposer Real-Time Audio
description: Use when changing or reviewing the audio callback, real-time engine context, bounded queues, snapshot handoff, device-format adaptation, or device recovery. Apply ChipComposer's allocation-free and bounded-work contracts; keep preparation and reclamation off the callback.
---

# ChipComposer Real-Time Audio

## Purpose

Help preserve bounded, allocation-free audio callback behavior and correct resource ownership across real-time and non-real-time boundaries.

## Use when

Load when touching callback code, real-time engine state, command/event queues, prepared contexts or snapshot replacement, device-format adaptation, variable host callback sizes, stream shutdown, or device loss/reconfiguration. Consult `references/rt-review-checklist.md` during code review; it is a compact review aid, not a substitute for the contracts.

## Scope and handoffs

This Skill owns callback-safety reasoning, bounded-work and ownership review, off-RT preparation/reclamation, canonical-frame/device-adapter boundaries, and recovery review. It does not own APU or musical semantics, select an audio/APU dependency, set product performance budgets, or prove that a change passes its gates.

Load `chipcomposer-rust-architecture` for shared contracts or dependency changes and `chipcomposer-audio-verification` to select/report tests and measurements. Load the hardware Skill only when deciding the APU behavior being processed.

## Technical knowledge

- The callback must operate on exclusively owned/prepared state and perform bounded work for the actual requested output frames.
- Queue capacity alone does not establish bounded producer behavior, priority, destruction cost, or allocation freedom. `Send`/`Sync`, `Arc`, and “lock-free” labels do not establish real-time safety.
- Preparation, compilation, validation, conversion, device discovery, and resource reclamation belong off the callback. Final drops of large state are part of the ownership review.
- Canonical engine output is mono signed-16-bit PCM, one sample per frame. Device channel mapping and sample-format conversion belong to the output adapter and must accommodate actual variable host slices without growing callback storage.
- DSP work on the callback must be bounded and deterministic; prepare coefficients, lookup data, buffers, and scratch storage before use.
- Device recovery follows the documented pause-at-last-acknowledged-position behavior and `ResetVoices` unless complete supported checkpointing is available. Reset-based recovery is not bit-exact APU continuation.

## Mandatory rules

1. Do not block, wait, spin without a fixed bound, take contended locks, access filesystem/network/GUI/devices, log or format, call arbitrary callbacks, allocate/deallocate, grow collections, compile, validate, convert DPCM, export, or catch up without bound in the callback.
2. Preallocate callback-visible buffers, queues, sample references, snapshots, and DSP scratch off-RT. Keep ownership and every possible destructor path explicit; reclaim replaced state off-RT.
3. Bound callback command/event work and queue saturation behavior. Preserve critical transport/silence behavior according to the current contract; do not assume queue-full handling is safe without examining it.
4. Derive frame count from the provided host slice and negotiated channel count. Distinguish frames, mono samples, interleaved samples, and bytes.
5. Keep device discovery, stream lifecycle, configuration negotiation, and reconfiguration on the control side. Do not claim exact APU continuation when applying reset-voice recovery.
6. If a safe ownership path, callback bound, or contract is unclear, stop and escalate rather than adding an informal exception.

## Workflow

1. Read `docs/04-non-functional-requirements.md`, `docs/06-system-architecture.md`, `docs/09-audio-engine-specification.md`, and the applicable parts of `docs/16-api-contracts.md`. Check document status and gates; do not assume proposed backend or queue selections are approved.
2. Map the touched lifecycle across control/UI, worker, MIDI callback, audio callback, and device stream. Identify who creates, transfers, reads, replaces, retires, and destroys each queue payload, buffer, snapshot, sample reference, and handle.
3. Inspect the complete callback call graph, including error and shutdown paths. Account for work per actual frame count, fixed command budget, queue contention/cardinality, error reporting, and all implicit clone/drop/destructor behavior.
4. Verify large state is prepared off-RT and handed over through a bounded ownership protocol. Confirm replacements, cancellation, rejection, device close, and queue saturation cannot make the callback destroy large/final resources.
5. Verify the canonical mono `i16` frame contract and adapter conversion for negotiated channels/formats and variable host slices. Ensure scratch capacity is prepared and callback work is bounded without growth.
6. Check device loss/reconfiguration against the documented pause/position/rebuild/recovery procedure. Distinguish `ResetVoices` from a complete checkpoint.
7. Ask for `chipcomposer-audio-verification` evidence appropriate to the change. Report unresolved shared-interface changes through the architecture/contract process, not as implementation-only exceptions.

## Common mistakes

- Doing file access, DPCM conversion, compilation, full validation, export, device discovery, or arbitrary UI work from the callback.
- Dropping the last large snapshot/sample handle or freeing a queue payload in the callback.
- Treating “lock-free,” `Arc`, or bounded capacity as proof of allocation-free bounded destruction or correct producer cardinality.
- Assuming requested buffer size is guaranteed, or confusing frames, samples, channels, and bytes.
- Handling device changes inside the callback or presenting reset-voice recovery as bit-exact continuation.
- Using average offline throughput or Criterion alone as deadline-safety evidence.
- Designing a DSP algorithm without checking worst-case work, precomputed state, deterministic behavior, and callback allocation.

## Validation criteria

Select relevant evidence from `docs/12-testing-strategy.md`; examples include:

- allocation/deallocation guard during warm playback, dense work, queue saturation, replacement, cancellation, and variable callback sizes;
- bounded queue behavior and command priority under load;
- offline/manual-step equivalence and block-size behavior at the canonical mono-frame boundary;
- callback deadline distributions, xrun reporting, and soak coverage on specified reference devices;
- device loss/reconfiguration and ownership reclamation without callback blocking or destruction.

Treat performance budgets as provisional until the project approves them. Separate a safety invariant (such as zero callback allocation) from a measured target; do not invent thresholds or claim tests that were not run.

## Authoritative references

- `AGENTS.md` — permanent callback constraints and canonical output contract.
- `docs/04-non-functional-requirements.md` — proposed real-time, platform, and performance requirements; identify provisional targets.
- `docs/06-system-architecture.md` — proposed threading, ownership, snapshot handoff, and callback contract.
- `docs/09-audio-engine-specification.md` — proposed process sequence, output boundary, and recovery policy.
- `docs/12-testing-strategy.md` — allocation, deadline, block, device, and soak evidence.
- `docs/16-api-contracts.md` — proposed controller, engine-context, and output-adapter interfaces.
- `docs/17-architecture-decision-records.md` — decision status; verify owner approval and gates.
