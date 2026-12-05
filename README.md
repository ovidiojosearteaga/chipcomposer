# ChipComposer

ChipComposer is a native desktop composer for the original NES APU. The
application is implemented in Rust and keeps the NES Audio Core and Music
Domain headless and independent of the GUI.

This repository currently contains headless implementation increments:

- `nes-hardware` — canonical region/channel/clock/timer tables and conversions.
- `nes-domain` — canonical project model, structural validation, `.chipcomposer`
  package codec, `ProjectStore` memory/file persistence, sequential project
  migrations, `.chipinst` preset packages and import, a transactional
  `ProjectSession` with bounded undo/redo, Strict/Composer driver and effect
  capability checks, and note/timer conversion.
- `nes-apu` — cycle-stamped Pulse 1/Pulse 2/Triangle/Noise/DMC trace path with
  an automatic `$4017` frame counter, nonlinear mixer, and integer mono PCM
  rendering.
- `nes-engine` — immutable manual register-log timelines, a canonical
  project→timeline compiler (notes, instruments, macros, loops, and initial
  strict effects), bounded transport commands, offline rendering, prepared
  real-time contexts, checkpoints/replay seek, and mock/real playback controller
  contracts.
- `nes-audio-output` — isolated CPAL stream adapter and CPAL-backed controller
  with bounded mono-to-device conversion, command/replacement queues, and
  off-callback context reclamation.

GUI, target-driver parity, MIDI, and export are not implemented yet. The
current compiler and contracts remain pre-gate and pre-freeze. See
`docs/13-development-roadmap.md`,
`docs/implementation/phase-1-initial-foundation.md`,
`docs/implementation/phase-1b-persistence-session.md`,
`docs/implementation/phase-1c-domain-completion.md`,
`docs/implementation/phase-1d-api-format-freeze-review.md`,
`docs/implementation/phase-1e-freeze-remediation.md`,
`docs/implementation/phase-2a-noise-frame-counter.md`,
`docs/implementation/phase-2a-dmc-mixer-pcm.md`,
`docs/implementation/phase-2b-headless-engine-audio-output.md`, and
`docs/implementation/phase-3-domain-engine-integration.md`.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo deny check
```

CI runs the same checks in `.github/workflows/ci.yml`. Core crates are headless
and do not require an audio, MIDI, or GUI environment. The checked-in golden
fixture can be regenerated explicitly with:

```sh
cargo test -p nes-domain --test golden_fixture -- --ignored regenerate_golden_fixture
```
