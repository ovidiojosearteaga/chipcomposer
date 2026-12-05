# Domain and Dependency Audit

## Repository/workspace observed

`Cargo.toml:1–8` currently lists five workspace members: `nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, and `nes-audio-output`. `nes-midi`, `nes-export`, and `chipcomposer-gui` are not workspace members. The eight-crate design in `docs/06-system-architecture.md` is proposed; the current workspace remains a prototype and is not taken as formal approval of that design.

`nes-domain` declares normal dependencies on:

- `nes-hardware`
- `serde`, `serde_json`
- `thiserror`
- `zip`
- `sha2`, `hex`
- `tempfile`

Its only direct dev dependency is `proptest` (`crates/nes-domain/Cargo.toml:11–22`). `tempfile` is normal because the domain implements atomic file persistence; its transitive `rustix`/`libc`/`getrandom` dependencies are filesystem/platform support, not audio or NES hardware drivers.

The current `cargo tree -p nes-domain -e normal` output contains no `nes-apu`, `nes-engine`, `nes-audio-output`, CPAL, MIDI, GUI, or export crate. `cargo tree -p nes-domain -e dev` lists `proptest` only. No GUI or device type is present in the domain’s public API. **The requested dependency-isolation criterion is met.**

## Domain behavior inspected

The domain has typed IDs and channel-specific musical data; songs/sections/orders, reusable patterns, note/effect events, channel instruments/macros, DMC samples and variants, extensions, driver references, validation preferences, preset metadata and import structures are implemented. The domain crate forbids unsafe code (`src/lib.rs:8`) and documents that APU state/device buffers/GUI selection do not belong in domain truth (`:1–6`).

`validate_integrity` checks IDs/`next_id`, project resource bounds, pattern row ordering/bounds, channel/instrument/note compatibility, effect column order, sample paths/hashes/lengths/placements, order references, loops, timing and suppression reasons (`validation.rs`). Project load/save invokes structural validation; invalid projects are not returned/saved.

`DomainSession` uses a candidate clone and commits only after validation. Batch operations use one history entry; no-op edits do not add history. Strict Target rejects integrity/effect errors and driver-capability errors or unresolved drivers; Composer commits structurally valid driver-incompatible values with diagnostics. Undo/redo revalidates snapshots. `tests/session.rs` exercises rollback, mode switching, history, command cases, and property-generated inversions.

### Strict Target limitation

The documented mode is hardware **and** selected-driver compatibility (`docs/10-hardware-validation-specification.md:16–23`). The roadmap says initial static rules begin in Phase 1 and Phase 6 completes later rule layers (`docs/13-development-roadmap.md:177–182`). Current `DomainSession::validate_candidate` runs integrity, effect-registry and `validate_against_driver` checks (`session.rs:258–285`); there is no hardware-profile rule pass. `validate_note` accepts any MIDI note in 0–127 after channel checking (`validation.rs:590–623`). The note/timer utility can report an unrepresentable result (`timing.rs:57–96`), but that result is not applied as a transaction diagnostic. Driver note-range enforcement is optional and is not a substitute for the documented hardware timer rule. Consequently, Strict/Composer behavior is evidenced for the implemented integrity/effect/driver subset but is not complete against the documented M1 static-hardware contract. This is M1-F02.

## Domain tests and quality of evidence

The current test suite exercises:

- current-format golden project equality, validation, package round-trip and byte-identical resave;
- project memory/file persistence and failed-save/load behavior;
- explicit v1→v2 migration, but with dynamically generated v1 input rather than a checked-in legacy golden;
- integrity bounds/references, asset checksums, ZIP/path/resource limits and extensions;
- Strict/Composer transaction behavior, batch rollback, undo/redo, bounded history, preset import and selected command inversion properties;
- preset memory package round-trip, metadata, embedded and unresolved DMC assets and path remapping;
- generated valid-project round-trips.

All current workspace tests passed in this audit. Property coverage is meaningful but selective: generated undo inversion covers note/effect edits rather than every command family. File-backed `FilePresetStore` has implementation but no test use was found. These are evidence limitations, not observed failures of those code paths.

## Dependency verdict

**MET:** normal dependency isolation is confirmed from the current manifest and Cargo graph; no prohibited audio/APU/MIDI/GUI/runtime layer leaks into `nes-domain`. Development-only `proptest` is distinguished from normal dependencies. This verdict does not approve the workspace’s overall dependency/license set or the formal crate layout; Phase 0/dependency approval remains open.

## Domain verdict

The core model, integrity checks, transactions, persistence and current-format round-trip form a substantial headless implementation. Acceptance remains partial because full documented Strict Target hardware checks, frozen shared APIs and historical migration golden evidence are absent. No behavioral defect was inferred solely from missing tests; the strict hardware gap is based on the implemented validation path and the explicit written requirement.
