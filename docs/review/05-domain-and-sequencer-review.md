# ChipComposer — Domain and Sequencer Review

## Overall judgment

The domain model is a strong starting point for a tracker and piano roll sharing one canonical document. Channel-specific pattern streams, explicit note/cut/release events, arrangement occurrences, hardware/driver separation, and transaction-based commands prevent several common representation failures. The model is not a GUI data model, and the documentation consistently keeps GUI behavior outside it.

## Accepted design decisions

- **One canonical event model:** tracker and piano roll are two projections over the same event stream. This avoids sync and conversion loss.
- **Per-channel patterns and monophony:** the model reflects the five available APU channels rather than implying polyphony within a channel.
- **Explicit arrangement references:** reusable patterns are clearly represented, and deep-copy behavior is an explicit user action.
- **Piano-roll durations are derived:** note duration is represented by cuts/releases/retriggers and driver behavior, not an imaginary APU duration field.
- **Typed instrument variants:** triangle has no general volume parameter; noise and DMC use period/rate mappings rather than arbitrary chromatic pitch.
- **Hardware profile vs driver profile:** correct separation. Driver-specific macros and effect execution do not become APU “facts.”
- **Project command independence:** transaction and undo semantics can be tested without GUI interaction.
- **Content-addressed DMC data and preserved source:** good for reproducibility and nondestructive conversion.

## Findings and refinements

### M-05 — Timing phase and overlapping loop semantics are incomplete

`SongTiming` defines a finite groove and a refresh profile, and the documents say the groove repeats deterministically. They do not completely define groove phase across song/section/order boundaries, loop jumps, seeks, or tempo-effect changes. `LoopPoint` permits song, section, and order scopes, but priority is not stated when scopes overlap (for example, a section loop inside a song loop).

This matters because the compiled event-to-CPU-cycle timeline, seeking, driver encoding, nominal BPM display, and exported playback all depend on the same phase rule. A deterministic implementation can still be inconsistent if each subsystem chooses a different reset point.

**Correction:** Specify a canonical rule for groove phase origin and continuation, behavior on loop-back/seek, effect ordering for timing changes, and scope precedence/rejection for nested loops. Add a fixture that asserts exact tick and CPU-cycle positions through a loop and seek. See [M-05](08-recommended-corrections.md#m-05--define-groove-phase-and-loop-precedence).

### M-06 — “Strict Hardware” mode also enforces driver capabilities

Strict mode rejects violations of the selected hardware **and** selected driver profile. The implementation is sensible, but the mode name can suggest that every rejection is a hardware limitation, contradicting the otherwise careful layer distinction.

**Correction:** Keep the existing product term if necessary, but label diagnostics and status consistently as “strict target compatibility” where driver restrictions are involved. Consider “Strict Target” as a clearer UI/API name while retaining a migration alias. Never relabel a driver-specific restriction as an APU fact. See [M-06](08-recommended-corrections.md#m-06--distinguish-strict-hardware-mode-from-strict-target-compatibility).

### Pattern copy behavior needs one canonical sentence

`FR-SONG-004` says pattern references are “copy-on-edit by explicit user choice” and then says editing an ordinary reused reference updates all uses. Elsewhere the documents consistently state that reused patterns are shared unless the user explicitly duplicates them. The requirement wording is contradictory enough to produce divergent UI behavior.

The correction is folded into M-05-related contract cleanup: state exactly that ordinary edits update shared pattern content; duplication creates an independent pattern; the UI may offer a duplicate-before-edit action but does not silently copy-on-write.

## Model gaps worth preserving as explicit constraints

1. **MIDI/chromatic pitch is not the hardware period.** Keep conversion policy and timer result visible; avoid assuming a MIDI number captures all possible driver pitch or tuning behavior.
2. **Volume operation semantics are channel/driver-specific.** The domain should reject or diagnose `VolumeOperation` on triangle unless it is an explicitly named driver/mixer construct.
3. **Empty cells do not imply silence.** The domain spec correctly says channel state may persist across pattern boundaries. This must remain in the compiler and piano-roll span logic.
4. **Pattern truncation is a target compatibility issue.** Longer reusable patterns need a warning/error rather than silent clamping; shorter patterns do not implicitly cut sustained notes.
5. **Driver profile data must be trusted configuration, not project-supplied executable behavior.** The project stores a `DriverRef`; it must not install or execute code on load.
6. **Undo/redo is domain behavior.** It should preserve reference integrity and DMC asset identity, and large immutable sample data should not be copied per history step.

## Decisions that can remain unchanged

- Canonical row events rather than separate DAW notes.
- Arrangement occurrence as piano-roll editing context.
- Explicit monophonic overlap resolution.
- Pattern reuse visible to the user.
- Instrument sequences as driver programs, not APU envelope registers.
- Integrity checks separated from creative compatibility diagnostics.

