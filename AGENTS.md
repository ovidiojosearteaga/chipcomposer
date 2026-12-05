# AGENTS.md — ChipComposer Development Instructions

Permanent instructions for AI coding agents contributing to ChipComposer. Detailed design lives in `docs/`; this file defines how to work, not a second copy of the specifications.

## A. Project Overview

ChipComposer is a native desktop music composition application for the original NES APU. It combines tracker and piano-roll editing, channel-aware instruments, deterministic audio rendering, MIDI input, hardware/driver validation, DMC sample management, project persistence, NSF export, and game-integration exports.

- **Target hardware:** base NES APU — Pulse 1, Pulse 2, Triangle, Noise, and DMC; NTSC/PAL. Expansion audio is out of v1 scope.
- **Primary language:** Rust is mandatory for all application, domain, audio, sequencing, GUI, MIDI, export, and verification logic.
- **Core architecture:** Audio Core First. The NES Audio Core and NES Music Domain are headless and must not depend on the GUI.
- **NES runtime exception:** NSF/game playback requires a separate 6502 target artifact. This does not change Rust's status as the desktop implementation language.
- **Implementation state at last inspection:** a Cargo workspace now exists with `nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, and `nes-audio-output`. The APU trace/fallback path covers pulse, triangle, noise, DMC, the automatic frame counter, the nonlinear mixer, and integer mono PCM rendering. The engine provides manual timelines, a domain→timeline compiler with instrument macros and checkpoint/replay seek, transport, offline/RT contexts, and mock/real playback controller contracts; an isolated CPAL adapter provides stream output and a CPAL-backed controller. It is a pre-gate prototype; GUI, target-driver parity, MIDI, and export are not present. A CI workflow and provisional dependency/license gate now exist. See `docs/implementation/README.md` and re-check the tree before assuming this snapshot remains current.

## B. Source of Truth and Documentation

Read the relevant documents before implementing or changing behavior.

| Need | Authoritative document |
|---|---|
| Documentation index and vocabulary | `docs/README.md` |
| Product scope and principles | `docs/00-product-vision.md` |
| NES APU facts and uncertainty | `docs/01-hardware-research.md` |
| Functional behavior | `docs/03-functional-requirements.md` |
| Latency, determinism, safety, platform requirements | `docs/04-non-functional-requirements.md` |
| UX/interaction contract | `docs/05-ux-ui-specification.md` |
| Crate boundaries and threading | `docs/06-system-architecture.md` |
| Domain entities, commands, invariants | `docs/07-domain-model.md` |
| Native project/preset format | `docs/08-project-format.md` |
| APU engine, sequencing, rendering, device recovery | `docs/09-audio-engine-specification.md` |
| Hardware/driver/export validation rules | `docs/10-hardware-validation-specification.md` |
| WAV/NSF/game/DMC/MIDI export contracts | `docs/11-export-specification.md` |
| Test and release-gate strategy | `docs/12-testing-strategy.md` |
| Phase order and dependencies | `docs/13-development-roadmap.md` |
| Roles, ownership, integration sequence | `docs/14-agent-work-breakdown.md` |
| Open decisions and accepted risks | `docs/15-risks-and-open-questions.md` |
| Public Rust APIs and contract semantics | `docs/16-api-contracts.md` |
| Accepted and provisional decisions | `docs/17-architecture-decision-records.md` |
| Rust technology candidates and gates | `docs/18-rust-technology-stack.md` |
| Applied audit corrections and remaining gates | `docs/review/10-specification-change-log.md` |

Rules:

1. Numbered specifications `docs/00-product-vision.md` through `docs/18-rust-technology-stack.md` are the current written baseline, not blanket approval. Their status labels, explicit owner approvals, ADR status conventions, and stated gates determine what is binding. Historical reviews `docs/review/00-executive-review.md` through `docs/review/09-final-architecture-assessment.md` describe the pre-correction state; use `docs/review/10-specification-change-log.md` for dispositions.
2. Do not treat a planning proposal, audit suggestion, or rejected recommendation as an approved decision.
3. Do not treat a decision explicitly marked **Provisional**, **Phase 0**, or blocked by a gate as settled.
4. Read `docs/17-architecture-decision-records.md` before changing architecture, public interfaces, security/RT strategy, platform choices, formats, or target runtimes.
5. Read `docs/16-api-contracts.md` before changing a shared type, trait, command/event, diagnostic, or crate boundary.
6. Read `docs/13-development-roadmap.md` before starting work that other modules depend on.
7. If documents conflict, report the exact conflict and affected files. Do not silently choose one interpretation.
8. If required information is missing, identify the gap and ask for a decision. Do not invent requirements.

### Key provisional items

- TetaNES APU reuse (`tetanes-core 1.0.0`) is a candidate, not a final selection.
- egui/eframe + `egui_dock` is provisional pending the Phase 0 GUI spike.
- FamiStudio Sound Engine 4.5.4 (`07b8c22c6c84e568ee405301737056fd53998ca5`) is the provisional 6502 target; strict profile, binary provenance, parity, and human license/notice approval remain open.
- Accuracy profile, supported OS/device matrix, performance budgets, MIDI timestamp policy, custom timing scope, hardware access, release distribution, and acknowledged non-strict NSF/game policy are unresolved. See `docs/15-risks-and-open-questions.md`.
- ChipComposer's own license is undecided. Do not assume a project license or approve third-party terms.

## C. Mandatory Technology Rules

- Use Rust for all first-party application code. Do not introduce another primary language, runtime, or framework without explicit human approval and an ADR.
- `docs/06-system-architecture.md` proposes an eight-crate workspace; `docs/17-architecture-decision-records.md` defines “Accepted” as recommended for approval. A five-crate prototype workspace (`nes-hardware`, `nes-domain`, `nes-apu`, `nes-engine`, `nes-audio-output`) now exists, but the full eight-crate layout and owner approval remain unconfirmed. Verify manifests and obtain confirmation before creating or freezing further crate boundaries; do not treat the proposed layout as approved solely because it is listed here.
- Pin the toolchain with `rust-toolchain.toml` once the workspace exists. Keep a committed `Cargo.lock`; use `--locked` in verification.
- Prefer small, maintained, Rust-native dependencies. Verify license, maintenance, platform support, transitive native dependencies, and real-time behavior before adoption.
- Pin third-party versions deliberately; do not use floating branches or assume research-snapshot versions (`docs/18-rust-technology-stack.md`) are approved.
- C/C++ FFI is not an approved default. It requires measured technical justification, an ADR, safety/ownership analysis, unwinding rules, license review, and isolation behind an adapter.
- Project-owned core crates default to `#![forbid(unsafe_code)]` where specified. Any exception needs an ADR or approved contract, a narrow module, documented invariants, and targeted tests/Miri where applicable. Unsafe internals in dependencies still require review.
- Do not add a dependency or generated asset without explaining why it is needed.

## D. Architecture Rules

Preserve the three-component split and dependency direction in `docs/06-system-architecture.md`.

- **NES Audio Core:** `nes-apu` + `nes-engine` + optional `nes-audio-output` adapter. Headless; no GUI dependency.
- **NES Music Domain:** `nes-domain` supported by `nes-hardware`. Owns canonical musical data, commands, validation, migrations, and the project codec.
- **ChipComposer GUI:** `chipcomposer-gui`. Consumes domain/engine/export APIs; owns views, view models, selection, and UI orchestration only.

Hard constraints:

- No GUI type, widget, window, or application state may enter a core/domain public API.
- `nes-apu` must not import songs, patterns, instruments, GUI, filesystem, or device code.
- Hardware tables/facts have one implementation in `nes-hardware`.
- `nes-engine` owns musical semantics and the canonical compiler; `nes-export` must reuse it rather than create a competing interpretation.
- APU-cycle-to-canonical-PCM rendering belongs to `nes-apu`/`nes-engine`; source-WAV-to-DPCM conversion and file encoding belong to `nes-export`; device channel/format adaptation belongs to `nes-audio-output`.
- Avoid dependency cycles. GUI is a leaf. Preserve the documented crate directions.
- Cross-module changes must update affected contracts, mocks/fixtures, consumers, tests, and documentation together.
- Significant architectural changes require an ADR before implementation.

## E. NES Hardware Accuracy

Use `docs/01-hardware-research.md` and its NESdev references; never invent behavior from memory or treat an emulator approximation as guaranteed hardware.

- Preserve independent pulses and exact duties (duty 3 is inverted, not conventional 75%); pulse-specific sweep; triangle held-DAC/no-volume behavior; noise LFSR; DMC conditional ±2 deltas, reader/address/length/IRQ/DMA; and NTSC/PAL timing. See the hardware spec for exact rules.
- Keep documented hardware, driver limits, emulation policy, and product policy distinct.
- Do not infer game CPU/DMC timing safety from an APU-only model or claim analog/real-console identity from emulator PCM.
- For uncertain or revision-dependent behavior, cite the uncertainty and state how it would be verified.

## F. Real-Time Audio Rules

- The callback must not block, wait, spin unboundedly, take contended locks, access filesystem/network/GUI/devices, log/format, call arbitrary callbacks, allocate/deallocate, grow collections, drop final large handles, compile, validate, convert DPCM, export, or catch up without bound.
- Prepare buffers, queues, snapshots, sample storage, and scratch off-RT. Use bounded queues and reclaim replaced state off-RT.
- Canonical output is mono signed-16-bit PCM, one sample per frame; `nes-audio-output` handles negotiated device channels/formats and variable callback sizes.
- On device reconfiguration, pause at the last acknowledged position and follow the documented `ResetVoices` recovery unless a complete checkpoint is supported.
- Verify allocations and deadlines with `docs/04-non-functional-requirements.md` and `docs/12-testing-strategy.md`; Criterion alone does not prove RT safety.

## G. Rust Coding Standards

- Respect crate ownership; use explicit Rust ownership/borrowing and avoid hidden shared mutation.
- Use typed errors for recoverable failures; panics are programmer defects and must not cross FFI/audio boundaries.
- Prefer clear, minimal code over unnecessary cloning, abstractions, global state, or premature optimization.
- Document public APIs, RT contracts, unsafe invariants, and non-obvious hardware behavior. Do not suppress warnings without reason.
- Do not `unwrap`/`expect` user-controlled input, files, device state, or external data.

## H. Testing and Verification

Use `docs/12-testing-strategy.md`; choose tests for the changed layer, including property/integration tests where relevant, hardware traces before PCM comparisons, independent export checks, and RT/platform tests for affected paths.

Once the workspace exists, use its CI commands. The documented baseline is `cargo fmt --check`, configured Clippy, and `cargo test --workspace --locked`; do not assume these commands work before manifests exist.

Report commands executed, pass/fail results, tests not run and why, and any hardware/device/export verification outstanding. Never claim unrun tests passed.

## I. Project Modification Rules

- Inspect affected code, callers, tests, and contracts first; preserve existing behavior and avoid unrelated changes.
- Do not edit generated files directly or add dependencies/tooling without justification.
- Do not modify specifications, ADRs, APIs, or formats without explicit authorization and traceability.
- Do not implement rejected audit recommendations. Stop and request approval when a task requires a contract change.

## J. Agent Workflow

1. Establish scope and read relevant specifications, ADRs, APIs, and roadmap.
2. Inspect affected modules, callers, tests, dependencies, and provisional decisions.
3. For significant architecture/contract work, propose the approach and obtain approval first.
4. Implement only the requested scope; update dependent contracts/tests/docs when authorized.
5. Run relevant tests and review for regressions and architectural drift.
6. Report files changed, verification results, limitations, and unresolved decisions.

Do not expand scope independently. If you find a blocking ambiguity, report it rather than inventing a design.

## K. 6502 Driver and Export Rules

- Keep the desktop in Rust; the 6502 runtime is a separate target artifact with its own ABI, build provenance, license, and tests.
- FamiStudio Sound Engine 4.5.4 at `07b8c22c6c84e568ee405301737056fd53998ca5` is provisional, not approved for production.
- Isolate driver-specific behavior behind `DriverProfile`/ABI contracts; export only verified features and never silently approximate unsupported hardware behavior.
- Track exact source/configuration/binary hashes and notices. Strict export/compatibility claims require the Phase 0 compiler, parity, provenance, and human licensing gates in `docs/11-export-specification.md`, `docs/13-development-roadmap.md`, and `docs/17-architecture-decision-records.md`.
- NSF is executable music code/data, not a game ROM; game integration has a separate driver/mapper/build contract. Alternative drivers require technical review and an ADR.

## L. Skills and Specialized Agents

- Five project-local Skills are available under `.opencode/skills/`, and ten project-local profiles are defined under `.opencode/agents/`. Recheck those paths before assuming the current set is unchanged.
- Use a relevant Skill/agent only if it is present, and follow its scope and ownership in `docs/14-agent-work-breakdown.md`.
- Do not duplicate work, fork shared contracts, or delegate architectural decisions without approval.

## M. Completion Criteria

A task is complete only when it matches applicable approved requirements/contracts, relevant tests are reported, affected docs/fixtures are updated when authorized, and files changed, limitations, and unverified claims are summarized. Writing code alone is not completion.
