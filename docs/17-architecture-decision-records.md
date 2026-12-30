# Architecture Decision Records

**Status:** consolidated proposed ADRs. `Accepted` means recommended by this blueprint for approval; `Provisional` requires the stated Phase 0 gate. Implementation must not treat a provisional selection as an audited fact.

> **Owner decision note (2026-12-04):** the project owner approved a staged
> Phase 0 technical baseline → Phase 1 scoped-ratification process and authorized
> Milestone 1 remediation. No ADR status below is thereby changed to “frozen,”
> no Phase 0 exit is recorded, and Milestone 1 remains **NOT ACCEPTED**. See
> `docs/implementation/milestone-1-remediation/00-owner-decisions.md`.

> **Owner closure decision note (2026-12-06):** the authorized freeze scope is
> Project JSON Schema v2 and its documented compatibility behavior only. The
> owner approved the exact inventory in
> `docs/implementation/milestone-1-remediation/12-project-json-v2-freeze-inventory.md`;
> no broader Rust API stability is implied. Record B separately accepts
> Milestone 1 within its stated scope and limitations. Phase 0 remains
> **NOT EXITED**. These owner decisions do not change the status of any ADR
> below. See
> `docs/implementation/milestone-1-remediation/00-owner-decisions.md`.

> **Owner Milestone 2 direction (2026-12-22):** The M2 accuracy target is
> deterministic digital behavior for the documented NTSC/PAL base APU profiles,
> with no analog or physical-console identity claim. Correct DMC buffering,
> output, IRQ, and disable behavior takes priority over prototype behavior. The
> DMC observer is limited to explicitly documented APU-side sample-reader
> fetches; it is not a complete DMA emulator. CPU bus arbitration, OAM-DMA
> interaction, and game-cycle scheduling are deferred. M2 does not authorize a
> complete CPU emulator, analog modeling, or production hardware certification.
> ADR-006 remains provisional regarding production implementation selection;
> Milestone 1 remains accepted and closed. These directions do not change any
> ADR status.

## ADR-001 — Rust is the application language

- **Status:** Accepted / mandatory
- **Context:** The product requires safe, performant native desktop and real-time audio code.
- **Decision:** Implement domain, hardware rules, APU, sequencing, UI, MIDI/audio adapters, project format, export and verification harnesses in Rust.
- **Alternatives:** C#/C++ application, web/JavaScript frontend, C++ audio core.
- **Consequences:** Rust GUI/APU candidates need spikes; native dependencies are minimized. NES target machine code remains 6502 assembly/binary (ADR-015), not desktop application logic.

## ADR-002 — Modular Rust workspace, not GUI-centric monolith

- **Status:** Accepted
- **Decision:** Use eight crates: `nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, `nes-audio-output`, `nes-midi`, `nes-export`, `chipcomposer-gui`.
- **Rationale:** Separate factual hardware, document model, register emulation, musical scheduling and native I/O. Project codec stays with domain to avoid a crate whose only job is tightly coupled migrations.
- **Dependency rule:** GUI is a leaf. APU/domain never depend on GUI. `nes-apu` does not import domain songs. Export reuses engine compiler.
- **Consequences:** More contract discipline, but independent tests and agent ownership; no unnecessary IPC/microservices.

## ADR-003 — Audio Core and domain before complete GUI

- **Status:** Accepted
- **Decision:** Validate headless domain round-trip and headless audio/reference rendering before functional completeness. GUI prototypes use `ProjectSession`/`PlaybackController` mocks.
- **Rationale:** Reduces the risk of a polished editor attached to an inaccurate or non-exportable engine.
- **Consequences:** Parallel UI work is allowed, but mandatory audio/domain gates cannot be waived for demos.

## ADR-004 — egui/eframe with egui_dock

- **Status:** Provisional until Phase 0 GUI spike
- **Decision:** Use egui custom virtualized widgets for tracker/piano roll, egui_dock for workspace, AccessKit/`egui_kittest` for semantics.
- **Alternatives:** Iced (good canvas/MVU, weaker checked docking/accessibility), Slint (retained/DSL but docking/physical-key/license friction), web frontend (rejected).
- **Rationale:** Best combined custom drawing, docking, physical-key input, accessibility and permissive-license fit.
- **Limits:** No assumption of native tear-off docks or automatic canvas accessibility; egui tier APIs can change.
- **Exit criteria:** Dense rendering, physical-key/focus, non-US layouts, screen readers and layout persistence pass on reference OSes.

## ADR-005 — CPAL for device output, separate from APU

- **Status:** Accepted, isolated adapter
- **Decision:** `nes-audio-output` uses CPAL; `nes-apu` renders without CPAL.
- **Alternatives:** JACK (optional future), Rodio (unnecessary mixing facade), cubeb/SDL/native backends (extra dependency/maintenance).
- **Consequences:** Handle variable callback sizes/formats and device loss. Buffer request is not total latency. No core CPAL dependency.

## ADR-006 — Native Rust APU, reuse before rewrite

- **Status:** Provisional candidate, accepted strategy
- **Decision:** Prototype exact-pinned `tetanes-core` 1.0.0 behind application-owned `nes-apu` contract. Retain, minimally vendor permitted modules, or replace based on accuracy/RT gates.
- **Alternatives:** Fresh Rust APU (fallback), GPL `rustynes-apu` (license decision), C/C++ FFI (not recommended).
- **Rationale:** Avoid underestimating sweep/frame/DMC/DMA/mixer/resampler complexity while preserving Rust-native implementation.
- **Risks:** TetaNES direct API is `unstable`; synthesis batching/instrumentation/allocation need audit.
- **Exit criteria:** Versioned ROM/trace accuracy, DMC access, deterministic output, no steady-state allocation, callback deadline and required taps. Third-party types never leak.

## ADR-007 — Immutable snapshots and bounded RT ownership transfer

- **Status:** Accepted
- **Decision:** UI owns mutable project; workers compile immutable `CompiledSong`; callback exclusively owns RT context. Fixed-size `rtrb` commands and latest-value atomics connect threads. Old snapshots return off-RT for destruction.
- **Alternatives:** Global `Arc<Mutex<Project>>`, lock-free atomic Arc swap without reclamation policy, sample-ring playback thread.
- **Rationale:** Prevents callback blocking and hidden deallocation; shared deterministic compiler for RT/offline.
- **Consequences:** Snapshot compilation and retirement are explicit. Queue saturation/coalescing and allocation guard are mandatory.

## ADR-008 — Canonical row events with channel-specific reusable patterns

- **Status:** Accepted
- **Decision:** Five independent pattern references per order row; channel patterns are monophonic. Piano-roll spans derive from note/cut/release/retrigger events.
- **Alternatives:** Separate DAW note document, one five-channel pattern only, arbitrary polyphonic note container.
- **Rationale:** Tracker precision and DAW usability share one model; independent pattern reuse matches established trackers; no fake channel polyphony.
- **Consequences:** Overlap/chord assist requires explicit resolution; long-pattern/order-length rules need diagnostics.

## ADR-009 — Versioned JSON + binary assets in ZIP

- **Status:** Accepted
- **Decision:** `.chipcomposer` contains manifest/project JSON and hashed source/converted assets. TOML stores app settings; binary-only formats are not canonical.
- **Alternatives:** Base64 JSON, directory-only, TOML project, postcard/rkyv.
- **Rationale:** Readable versioned musical data plus efficient audio assets and single-file portability.
- **Consequences:** ZIP security/resource validation, migrations and atomic whole-package saves required. Content hashes, not compressed bytes, define identity. The owner approved the exact Project JSON Schema v2 inventory in Record A; preset package behavior is separate. “Accepted” here does not extend the approved inventory or imply a broader Project API/format freeze.

## ADR-010 — Hardware and driver validation are separate layers

- **Status:** Accepted
- **Decision:** Stable diagnostic IDs identify Hardware, Driver, Export, Emulation, ProductPolicy or Integrity. Strict Target rejects unrepresentable values for the selected hardware+driver; hardware-valid silence/quirks are warnings unless optional policy elevates them.
- **Rationale:** Prevents false hardware claims and makes Composer experimentation safe.
- **Consequences:** Every rule needs provenance/tests. DMC total memory and cycle cost are driver/layout concerns, not universal APU constants. Phase 1 now implements the documented pulse/triangle timer-representability rules plus selected static warnings; the full rule catalog and compiled/measured rules remain Phase 6 work.

## ADR-011 — Driver-neutral domain, provisional pinned FamiStudio runtime

- **Status:** Provisional. Candidate pin recorded; Phase 0 semantic mapping and human license/notice approval remain open.
- **Decision:** Keep domain driver-neutral. Investigate FamiStudio Sound Engine release 4.5.4 at repository commit `07b8c22c6c84e568ee405301737056fd53998ca5` as the first target. No strict production profile is approved until the Phase 0 mapping/conformance gate and project-owner licensing review pass.
- **Alternatives:** FamiTone2 restricted public-domain target, unclear-license official FamiTracker driver, WIP bhop, new project-owned 6502 driver.
- **Rationale:** Mature NSF/native homebrew pipeline and permissive notices reduce target-runtime risk.
- **Known candidate constraints:** default 17 songs, 64 instruments, C0–B7; optional feature flags change some limits. Tempo modes are mutually exclusive per driver configuration. FamiStudio’s documented import feature set excludes hardware sweep, so raw hardware-sweep semantics are not Strict Target-compatible without a proven mapping. Missing required engine flags can cause BRK/undefined behavior.
- **License note:** the repository has a top-level MIT license, while the selected sound-engine source carries its own permissive notice. Preserve the exact source notice and obtain human approval for source/binary distribution; this ADR does not make a legal determination.
- **Consequences:** Rust compiler maps to FamiStudio data/semantics; only mapped features are strict. Exact source/binary notices and version are distributed. A new driver is a separately approved project.
- **Exit criteria:** minimal base-APU composition compiled from ChipComposer domain data, built with explicit feature flags and pinned source, independently executed, and compared to the direct-engine strict corpus; approved capability profile; human license/notice decision.

## ADR-012 — Integer digital core and versioned output renderer

- **Status:** Accepted
- **Decision:** CPU-cycle scheduling and APU state are integer/deterministic. Region CPU clocks are exact rational rates consumed by a shared integer phase accumulator. Nonlinear mixer uses versioned fixed-point/table evaluation; band limiting/resampling/filter presets are named separately from hardware behavior.
- **Alternatives:** Per-sample floating hardware state, point-sampled output only, arbitrary emulator WAV as absolute reference.
- **Consequences:** Canonical integer traces/PCM hashes and block-size invariance. Analog console/emulator comparisons use aligned metrics, not blind WAV equality.

## ADR-013 — midir + midly, MIDI as input/interchange only

- **Status:** Accepted
- **Decision:** `midir` handles OS input; `midly` parses live messages and writes SMF. MIDI events never define APU capabilities.
- **Alternatives:** `wmidi` typed codec (viable if SMF approach changes), scheduled output/JACK (future requirement).
- **Consequences:** Timestamp calibration policy needs spike; simultaneous notes use channel-aware assignment; MIDI export has mandatory loss report.

## ADR-014 — Base APU only for v1

- **Status:** Accepted scope decision
- **Decision:** Two pulse, triangle, noise and DMC; NTSC/PAL. No expansion enum pretending support is free.
- **Rationale:** Expansion channels multiply domain/UI/emulation/driver/validation/export work and are not part of the original base APU requirement.
- **Consequences:** NSF expansion flags zero. Future expansion requires major profile contracts and independent conformance.

## ADR-015 — 6502 target code is a target artifact, not a desktop-language exception

- **Status:** Accepted
- **Decision:** NSF/game runtime is approved third-party or project-owned 6502 assembly/prebuilt machine code. Rust desktop tools generate/package data and wrappers.
- **Rationale:** Native Rust desktop code cannot execute as the NES's 6502 runtime; claiming otherwise would conceal a required component.
- **Consequences:** Driver source/binary hashes, licenses, ABI, build provenance and tests are mandatory. An assembler may be build tooling; ordinary NSF users need not install it.

## ADR-016 — Independent emulators/players are external verification tools

- **Status:** Accepted
- **Decision:** MesenCE/NSFPlay/FCEUX/test ROMs provide versioned verification; no linked C++ APU production dependency.
- **Rationale:** Preserves native Rust architecture, independent oracle value and clear GPL/native license boundaries.
- **Consequences:** CI has optional pinned external-tool jobs; release records results. Digital trace comparison precedes filtered PCM comparison.

## ADR-017 — One song compiler for direct playback and export

- **Status:** Accepted, with driver conformance gate
- **Decision:** `nes-engine` owns canonical domain→tick/effect semantics. Export uses that compiler/mapping; target 6502 driver is checked against strict fixtures.
- **Alternatives:** Independent GUI preview and exporter interpretations (rejected), only execute 6502 for all interactive preview (deferred due latency/complexity).
- **Consequences:** Direct preview is responsive, but production strict export requires driver parity. Omitted/extra operations or changed musical semantics are release-blocking. Only explicitly enumerated, ADR-approved cycle-timing tolerances with identical operation order and fixture-specific bounds may pass.

## ADR-018 — M4 prototype observation and preview API extensions (Provisional — not approved)

- **Status:** Provisional — **not approved**; documentation-reconciliation record only (2026-12-29).
- **Decision (recorded, not approved):** Record the existing M4 prototype additive surfaces as **provisional and unfrozen**: `nes-apu` channel-output taps (`ApuChannelOutputs`, `current_channel_outputs`, `render_mono_frames_with_tap`); `nes-engine` monitor values and defaulted observation methods (`ChannelLevels`, `MonitorSnapshot`, `EngineContext::take_channel_levels`, `PlaybackController::latest_monitor`, `MockPlaybackController::script_monitor`); `nes-audio-output` `AudioStreamHandle::latest_monitor` and monitor invalidation/epoch policy; `DomainSession::project_arc`/`EditorState::shared_project`; GUI `ValidationStage`/`ValidationSnapshot`/`ValidationManager`; and the direct-APU preview API (`PreviewRegisterWrite`/`PreviewWrites`/`PreviewNoteCommand`/`PreviewStopCommand`/`PreviewError`/`preview_note_command`). Exact descriptions live in `docs/16` §15 and `docs/09` §6.3/§7.
- **Rationale:** Keeps documentation traceable to implemented/verified prototype behavior without silently creating a contract freeze or approving prior provisional ADRs.
- **Consequences / limits:** No API, ABI, Project JSON v2, or architecture change is approved by this record. No public Rust API is frozen; `docs/16` remains proposed; ADR-004, ADR-006, ADR-011, and all other ADR statuses remain unchanged. Any future freeze or production contract requires separate explicit owner/architect authorization and ADR review. This record does not accept or close Mandatory Milestone 4.
