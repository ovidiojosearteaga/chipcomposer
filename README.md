# ChipComposer

ChipComposer is a native desktop composer for the original NES APU. The
application is implemented in Rust and keeps the NES Audio Core and Music
Domain headless and independent of the GUI.

This repository currently contains the first headless implementation increment:

- `nes-hardware` — canonical region/channel/clock/timer tables and conversions.
- `nes-domain` — project model, structural validation, and `.chipcomposer`
  package codec.
- `nes-apu` — cycle-stamped Pulse 1/Pulse 2/Triangle register trace skeleton.

GUI, sequencing/compiler, audio output, MIDI, export, noise, DMC, frame counter,
mixer, and PCM rendering are not implemented yet. See
`docs/13-development-roadmap.md` and
`docs/implementation/phase-1-initial-foundation.md`.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

Core crates are headless and do not require an audio, MIDI, or GUI environment.
