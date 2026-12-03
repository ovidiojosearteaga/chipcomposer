# ChipComposer — Testing and Roadmap Review

## Testing strategy

The test strategy is broadly sufficient for a high-confidence implementation because it separates:

1. Hardware state/timing behavior.
2. Music-domain and sequencer semantics.
3. Renderer/filter behavior.
4. Driver/NSF execution.
5. Game integration.
6. GUI, device, and accessibility behavior.

It also uses property tests for invariants without confusing random testing with timing conformance, and it distinguishes exact own-golden PCM from cross-emulator/physical-console comparison. Those are technically sound choices.

### Necessary refinements

- Close the per-sample vs per-frame output contract first (H-02), then make RT/offline equivalence compare canonical mono frames before device conversion.
- Tie each ROM/reference fixture to exact revisions, reset state, CPU phase, and known accuracy scope.
- State what `$4015` open-bus bit behavior is expected for the selected APU API (M-03).
- Use exact/rational clock policy in test fixtures if the engine does not intentionally round clocks (M-02).
- Add a test that asserts groove phase, nested-loop precedence, seek, and loop-back all produce the same defined timeline (M-05).
- Measure device-change/reconfigure behavior while playing and ensure callback replacement/destruction remains off-RT (M-08).
- Keep hardware-assisted claims separate from emulator-only acceptance. A test ROM or emulator is valuable, but does not prove analog identity or every console revision.

### Provisional budgets

CPU, memory, UI timing, and latency targets are appropriately labeled provisional. A 256-frame request is a reasonable experiment, not a latency guarantee. Measurement on named reference rigs and backend-specific callback distributions is required before those budgets become release gates.

## Roadmap review

The Audio Core First ordering is correctly applied:

- Domain and APU work can proceed independently after contracts.
- Sequencer integration follows the domain and APU interfaces.
- The complete GUI waits for a real headless engine, while mock-driven visual/accessibility prototyping may happen earlier.
- Export implementation follows stable compiler, validation, DMC layout, and driver mapping.
- Production readiness has explicit independent export, RT, persistence, platform, and accessibility gates.

The first development milestone—domain walking skeleton and APU trace skeleton in parallel—is a sensible technical split. It does not violate the stated priority because the first integrated acceptance milestone remains domain round-trip, followed by validated headless audio.

## Parallelization and ownership

The agent/workstream map is detailed enough to reduce overlap. A few important interfaces should be declared single-owner during implementation:

- one owner of APU-output sample-rate conversion vs source-WAV-to-DPCM resampling (M-04);
- one control-thread producer for snapshot/command SPSC queues;
- one canonical groove/tick/loop compiler;
- one versioned driver profile and feature-detection implementation;
- one source of hardware timer/period tables.

Parallel work is safe for research, test harnesses, UI spikes against mocks, and independent hardware/APU/domain modules. Shared domain schema, effect semantics, audio units, and driver ABI must not be invented independently.

## Roadmap gates that should block affected work

1. **Before real audio output:** resolve H-02, then pass the CPAL format/buffer/device-loss spike and allocation/deadline tests.
2. **Before strict NSF/game exporter:** resolve H-01; publish the exact driver profile and minimal compiler fixture.
3. **Before freezing timing APIs:** resolve M-02 and M-05.
4. **Before claiming complete status-read conformance:** resolve M-03.
5. **Before release name/branding:** resolve M-01.

These are component gates, not reasons to halt all work. Driver-neutral domain entities, register-trace harnesses, and mock UI tests can proceed with explicit provisional contracts.

## Overall testing/roadmap judgment

**Testing:** sufficient as a framework, but individual expected traces, driver fixtures, physical hardware rigs, and measured performance baselines do not yet exist.  
**Roadmap:** executable with Phase 0 acting as a true technical gate. Avoid turning “parallel workstream” into implementation against unreviewed shared contracts.

