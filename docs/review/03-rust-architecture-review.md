# ChipComposer — Rust Architecture Review

## Overall judgment

The proposed Rust structure is suitable for a native, headless-testable desktop composition tool. The eight-crate workspace separates genuine dependency and runtime boundaries. There is no need to convert it into microservices or add more crates before evidence of a separate boundary appears.

## Workspace and dependency direction

The planned crates—`nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, `nes-audio-output`, `nes-midi`, `nes-export`, and `nes-studio-gui`—have defensible ownership:

- Hardware facts are shared without pulling serialization or GUI code into the APU.
- The project model and migrations stay together in the domain.
- The APU is independent of tracker structures and musical sequencing.
- The engine/compiler is the explicit bridge from domain intent to APU operations.
- CPAL and MIDI dependencies are isolated behind adapters.
- Export is headless and can reuse the canonical engine compiler.
- GUI is a leaf.

The documented dependency graph is coherent. One nuance should remain explicit: the sequencer/compiler part of the “Audio Core” may depend on the domain crate, but the lower-level APU must not. The core’s independence requirement is “usable headlessly and not dependent on GUI,” not “no relationship to the music model.”

Cargo’s workspace model is compatible with this layout; shared lockfile and dependency policy are reasonable. Keep workspace dependencies centralized only where it reduces version drift. Do not make every crate re-export all dependency types.

## Rust-specific design

**Sound decisions**

- Typed IDs and channel-specific instruments reduce invalid states without over-generalizing hardware controls.
- Immutable compiled snapshots, owned state transfer, bounded queues, and off-callback reclamation are an idiomatic fit for Rust ownership.
- Domain command transactions and typed errors are better suited than shared mutable project state.
- `#![forbid(unsafe_code)]` for project-owned core crates is a useful default, provided third-party unsafe internals are still reviewed.
- Avoiding FFI for an APU where Rust candidates exist conforms to the mandatory Rust-primary requirement. The 6502 driver is correctly recognized as target machine code, not an alternate desktop application.

**Decisions appropriately left provisional**

- The TetaNES candidate is not accepted blindly; the documents gate it on accuracy, scheduling, allocation, and API isolation.
- egui/eframe is a reasonable Rust-native GUI candidate, but the custom tracker grid/accessibility requirements justify a vertical-slice proof.
- CPAL is a plausible output adapter, not an APU or guarantee of low latency.
- `rtrb` is suitable only when each queue truly has one producer and one consumer; the design calls out this constraint.

## Findings relevant to Rust contracts

### H-01 — Driver profile must be made concrete

The Rust API describes `DriverProfile` and injection correctly, but there is no approved initial profile content or exact target build provenance. See [High-Severity Findings](01-critical-findings.md#h-01--strict-export-has-no-approved-frozen-driver-contract).

### H-02 — Real-time slice contract needs explicit units

`&mut [i16]` is not a complete audio boundary until frame/sample/channel semantics are specified. The underlying ownership design remains sound; see [H-02](01-critical-findings.md#h-02--real-time-pcm-frame-and-channel-contract-is-ambiguous).

### M-02 — Use a clock representation consistent with the hardware profile

`CpuClockHz(u32)` is less expressive than the fractional NTSC/PAL nominal clocks documented in the research. Decide explicitly between exact rational clocks and a rounded emulator clock. Do not let each crate independently round or calculate cycle-to-sample conversion.

### M-07 — Define invalid timestamp behavior for public APU methods

`Apu::write_register` and `read_register` accept timestamps but return no error; the contract says out-of-order operations are programmer errors in debug/test, while release behavior is unspecified. Define one invariant and enforcement policy (e.g. a checked trace builder for external input, assertion for internal misuse, and no wrap/silent reorder). User-controlled malformed traces must not panic across the application boundary.

## API and ownership recommendations

1. Keep driver, effect, and renderer registries injected and versioned; do not make behavior depend on GUI-global or hidden registries.
2. Ensure callbacks are fed through one designated control/audio producer, rather than allowing multiple job threads to write to an SPSC queue.
3. Avoid requiring every public type to be object-safe. Static generics are appropriate for the inner APU; trait objects are reasonable at selected adapter boundaries.
4. Clarify that Rust `Send`/`Sync` are necessary but do not imply real-time safety. Bounded execution, no blocking, and no deallocation still require runtime tests.
5. Make the audio callback output contract and device config owned by the output adapter; keep CPAL format and device identifiers out of domain serialization.
6. Preserve error detail off the real-time thread; static error codes plus control-thread context are appropriate.

## Decisions that can remain unchanged

- Modular monolith and eight-crate organization.
- Domain codec staying with the domain.
- Shared hardware facts crate.
- No production C/C++ APU FFI absent measured need.
- SPSC queues only at actual SPSC boundaries.
- Rust-generated/packaged 6502 target artifacts with separate source/license/build provenance.
- Headless APIs and test doubles before UI integration.

## References

- [The Rust Book — ownership and borrowing](https://doc.rust-lang.org/book/)
- [Rust standard library atomics](https://doc.rust-lang.org/std/sync/atomic/)
- [Cargo workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html)
- [CPAL](https://docs.rs/cpal/latest/cpal/)
- [rtrb](https://docs.rs/rtrb/latest/rtrb/)

