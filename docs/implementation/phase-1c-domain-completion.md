# Phase 1C — Phase 1 Domain Acceptance Surface

**Date:** 2026-12-03
**Scope:** Complete the remaining headless Phase 1 domain surface agreed after Phase 1B.
**Status:** **Complete for the declared prototype scope.** This is still a **pre-gate prototype**. It does not approve Phase 0, freeze the public API or project format, resolve ADR-006, approve a production driver, or claim external APU conformance.

## 1. Scope delivered

Phase 1C implemented the remaining Phase 1 domain work:

1. instrument preset package (`.chipinst`) with memory/file stores and import;
2. MIDI-note ↔ APU-timer conversion using `nes-hardware`, with NTSC/PAL tests;
3. effect registry schema, built-in provisional registry, and driver effect-support rules;
4. the remaining song/section/pattern/sample commands;
5. format v1→v2 migration for instrument preset provenance metadata;
6. reconciled golden fixture, package helpers, and public consumer tests.

No GUI, APU, audio-device, MIDI-backend, engine, or export crate was added.

## 2. Implemented functionality

### 2.1 Instrument preset package (`.chipinst`)

- Added `PresetPackage`, `PresetMetadata`, `PresetSampleAsset`,
  `PresetSampleReference`, `PresetImportResult`, and `LoadedPreset`.
- Added `PresetStore` plus `MemoryPresetStore` and `FilePresetStore`.
- Added `PresetCodec` for the versioned ZIP package:
  - `manifest.json` (`chipcomposer-instrument`, format version 1);
  - `instrument.json`;
  - embedded source/converted DMC assets;
  - `checksums.sha256`.
- Encoding and decoding reuse the shared package security rules for paths,
  duplicates, case collisions, symlinks, ZIP bombs, entry counts, and total
  size. Project and preset packages now share one implementation of those rules.
- Preset validation covers channel/kind mismatch, duplicate preset-local sample
  IDs, unresolved-sample names, DMC instrument references, and full DMC sample
  metadata legality.
- Preset import allocates new project-local instrument/sample IDs, embeds
  samples with new IDs, remaps DMC instrument references, and preserves package
  metadata on the imported instrument.
- Unresolved samples require an explicit preset-local → project sample map. If
  the reference carries expected source/converted hashes, the selected project
  sample is checked against them.
- Preset import is one session transaction: validation failure leaves the
  project and history untouched; undo restores the prior project.

### 2.2 Note/timer conversion

- Added `convert_pulse_note` and `convert_triangle_note`.
- Uses the exact nominal `nes-hardware` CPU clock, equal-tempered A4 = 440 Hz,
  and a documented provisional round-to-nearest-then-subtract-one policy.
- Reports the derived note frequency, ideal period count, quantized timer,
  quantized timer frequency, out-of-range state, and pulse low-timer mute state.
- Tests cover NTSC/PAL A4, boundaries, region differences, monotonicity, and the
  pulse/triangle period relationship.

### 2.3 Effect registry and driver effects

- Added `EffectSpec`, `EffectOperandKind`, `EffectTiming`, and `EffectRegistry`.
- Added a small provisional built-in registry for the effect IDs already named
  in the specification examples.
- Registry validation detects unknown effects (warning), operand-shape mismatch,
  and channel mismatch.
- `DriverProfile` now lists supported effect IDs. `validate_against_driver`
  rejects an effect the selected exact driver does not support (`DRV-EFFECT`).
- The checked-in golden fixture is validated against both the effect registry
  and the driver profile.

### 2.4 Remaining domain commands

Added transactional commands for:

- `SetVolume`;
- `CreatePattern`, `DeletePattern`, `DuplicatePattern`, `SetPatternName`;
- `CreateSong`, `DeleteSong`, `SetSongName`;
- `CreateSection`, `DeleteSection`, `SetSectionName`;
- `CreateOrderRow`, `DeleteOrderRow`;
- `ImportSample`, `DeleteSample`.

Pattern duplication produces independent content. Deletes are guarded against
live order-cell, instrument-sample, and loop references. New songs/sections get
one provisional 64-row empty order row; new patterns use an explicit row count.
`SetVolume` also rejects a conventional triangle volume register and
out-of-range `Set` values. All commands use the same candidate/validate/commit
path and undo history.

### 2.5 Format v2 and migration

- Added optional `Instrument.preset_metadata`.
- Bumped the native project format to version 2.
- Added a real v1→v2 migration step that materializes the explicit `null`
  default for every instrument.
- Added an integration fixture that rewrites a v2 package into a v1 package,
  loads it, verifies the migration report, verifies preset metadata is absent,
  and re-saves/reloads without migration.
- The pre-freeze status remains unchanged: v2 is an implementation version, not
  an approved frozen schema.

### 2.6 Shared package helpers

- Extracted project/preset ZIP security, checksum parsing, path validation,
  SHA-256, and deterministic ZIP writing into one internal `package` module.
- Project and preset codecs now use the same limits and path rules.
- Package decode remains all-or-nothing for the asset cache.

## 3. Files created or modified

New source:

- `crates/nes-domain/src/package.rs`
- `crates/nes-domain/src/effect.rs`
- `crates/nes-domain/src/timing.rs`
- `crates/nes-domain/src/preset.rs`
- `crates/nes-domain/src/preset_codec.rs`

Modified source:

- `crates/nes-domain/src/lib.rs`
- `crates/nes-domain/src/codec.rs`
- `crates/nes-domain/src/command.rs`
- `crates/nes-domain/src/driver.rs`
- `crates/nes-domain/src/instrument.rs`
- `crates/nes-domain/src/migration.rs`
- `crates/nes-domain/src/serde_helpers.rs`
- `crates/nes-domain/src/session.rs`
- `crates/nes-domain/src/validation.rs`

Modified/new tests and fixtures:

- `crates/nes-domain/tests/common/mod.rs`
- `crates/nes-domain/tests/golden_fixture.rs`
- `crates/nes-domain/tests/fixtures/all_entities_v2.json` (regenerated for format v2)
- `crates/nes-domain/tests/session.rs`
- `crates/nes-domain/tests/store.rs`
- `crates/nes-domain/tests/preset.rs` (new)

Documentation:

- `README.md`
- `docs/08-project-format.md` (pre-freeze implementation note)
- `docs/implementation/README.md`
- `docs/implementation/phase-1c-domain-completion.md` (this report)

No numbered architecture/API specification was re-approved or marked frozen.

## 4. Important decisions and retained limits

- **Preset package format is v1.** It has no historical schema yet; decode
  rejects older/future versions explicitly rather than pretending to migrate.
- **Project format is v2 but still pre-freeze.** The v1→v2 migration is real and
  tested, but the schema/API freeze remains an owner/contract gate.
- **Effect IDs are provisional.** The built-in registry covers only IDs already
  used as examples in the specification. Driver effect support is an injected
  profile capability, not a project-trust claim.
- **Preset metadata is now stored on imported instruments.** This is the v2
  format change; it preserves preset provenance through project save/reload.
- **Default row counts are product defaults.** New songs/sections use a
  provisional 64-row order row; this is not an APU fact.
- **Preset import is a concrete `DomainSession` operation, not part of the
  `ProjectSession` trait.** The shared trait remains the documented
  project/edit contract; a future preset-import trait can be added by contract
  review if GUI mocking needs it.
- **No driver or format freeze is implied.** Strict Target still uses the
  provisional driver profile and remains subject to the Phase 0/ADR gates.

## 5. Verification

All commands were run from the repository root.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed; no diff. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed; no warnings. |
| `cargo test --workspace --locked` | **118 passed, 0 failed, 1 ignored** (golden regeneration helper). |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |

New evidence highlights:

- Preset package unit tests: pulse round-trip, tampered payload rejection,
  memory store round-trip.
- Preset integration tests: embedded DMC preset round-trip/import with sample
  remapping and undo; unresolved sample requiring and honoring explicit mapping.
- Effect registry tests: built-in match, unknown warning, operand/channel
  mismatches, deterministic registration.
- Timing tests: NTSC/PAL A4 timers, boundaries, monotonicity, period relation.
- Session tests: preset import transaction, pattern/song/section/order/sample
  commands, delete guards, volume undo, and the existing Strict/Composer suite.
- Store tests: real v1→v2 migration package rewrite and reload.
- Golden fixture: v2 all-entity fixture validates structurally, against the
  driver profile, and against the effect registry.

No GUI, audio device, MIDI, export, NSF, hardware, emulator corpus,
process-crash durability, `cargo deny`, or license audit was executed.

## 6. Remaining Phase 1 / approval gaps

- Public API and JSON schema **freeze** for Phase 3 consumers is not complete.
- Format v2 is pre-freeze and must go through contract review before being
  called v1/stable.
- Preset schema versioning has no historical migration yet (v1 is first).
- Built-in effect registry entries, exhaustive effect IDs/encodings, and
  complete driver-effect mappings remain provisional.
- Broader command surface (section/order reordering, advanced pattern/selection
  operations, metadata editing) remains future work.
- Phase 0 approval, ADR-006, dependency/license review, and external APU
  conformance remain unresolved.

## 7. Milestone conclusion

Phase 1C completes the planned headless domain acceptance surface for this
prototype: project/preset persistence, migrations, transaction/undo behavior,
driver/effect capability checks, note/timer conversion, and the remaining core
commands. The next implementation increment can move to the APU frame counter
and noise channel while the API/format freeze and Phase 0 gates remain tracked.
