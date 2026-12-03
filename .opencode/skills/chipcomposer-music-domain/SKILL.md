---
name: ChipComposer Music Domain
description: Use when changing ChipComposer's canonical project model, musical events, commands, pattern reuse, timing positions, validation transactions, presets, or persistence and migrations. Keep domain semantics headless and shared by tracker and piano roll.
---

# ChipComposer Music Domain

## Purpose

Keep musical intent canonical, typed, deterministic, and independent of both GUI projections and APU implementation state.

## Use when

Load for domain entities, commands/history, songs and arrangements, patterns/events, instruments-as-data, validation, project or preset format/migrations, or model-level tests. Do not load for routine GUI presentation or APU register implementation unless the task crosses those boundaries.

## Scope and handoffs

This Skill owns canonical stored musical intent, domain invariants and transactions, validation provenance, and persistence/migration considerations. It does not own APU registers/state, musical effect execution or tick scheduling, GUI view state, or driver-specific runtime behavior.

Load `chipcomposer-rust-architecture` for shared API/format changes or decision-status questions; `chipcomposer-nes-apu-hardware` when a rule depends on chip facts; and `chipcomposer-audio-verification` when domain fixtures support compiler/render/audio claims. Handoffs do not transfer contract ownership.

## Technical knowledge

- Tracker and piano roll are projections over one canonical project edited through domain commands; GUI state is not project truth.
- The proposed model uses stable typed IDs, channel-specific values, reusable channel patterns, and monophonic per-channel event streams. Empty/no-new-trigger, explicit cut, release, and no-change semantics must not be conflated.
- Musical events and stored effects are domain data. Engine tick/effect execution and APU state belong elsewhere.
- Hardware profiles and driver profiles describe different things. Validation diagnostics retain their provenance (integrity, hardware, driver, export, emulation, or product policy).
- Project schema, migration, asset identity, extension preservation, and failure-safe persistence are contracts documented in the project format/API specifications; check their status before treating a proposed detail as frozen.

## Mandatory rules

1. Keep the domain headless and GUI-independent. Do not add widgets, selection, window/application state, device IDs, or audio buffers to domain truth or its public APIs.
2. Keep stored musical intent distinct from its engine projection. Do not put APU state, hardware-register behavior, effect execution algorithms, or driver runtime code in the domain.
3. Preserve typed/stable identity, channel/kind/reference invariants, explicit event semantics, pattern reuse, and monophony as specified. Shared pattern edits affect uses; independent copies require explicit duplication.
4. Do not relabel driver/product restrictions as hardware facts. Use the specified primary diagnostic provenance and retain related layers where a rule is mixed.
5. Treat serialized projects as untrusted input. Never silently lose IDs, assets, extensions, unsupported values, or unresolved references during load, migration, save, or failed transactions.
6. The domain may consume an injected, versioned target profile for validation; a project file must not install executable behavior or make unverified capabilities authoritative.

## Workflow

1. Read the applicable portions of `docs/07-domain-model.md`, `docs/08-project-format.md`, `docs/16-api-contracts.md`, and `docs/03-functional-requirements.md`. Read `docs/10-hardware-validation-specification.md` when diagnostics or target validation are affected.
2. Classify the change: stored intent/schema, domain command/transaction/integrity, validation, serialization/migration, or an engine/UI projection. Keep the change in its owning layer.
3. Check current status labels, contract owner, ADR/approval gates, and affected consumers before changing a shared type, rule ID, schema, or format. A proposed model or ADR marked “Accepted” is not formal approval by itself.
4. Preserve references, event/channel/instrument consistency, reusable-pattern behavior, absolute song-row groove phase, explicit loop scopes/precedence, and derived piano-roll spans where applicable. Do not use a musical tick as an APU frame tick.
5. For validation, separate structural integrity from compatibility with hardware/driver targets and from optional product policy. Keep strict-target edits transactional where the current contract requires it; do not broaden or reinterpret a validation mode locally.
6. For format work, preserve asset hashes/identity, extension data, migration safety, path/resource checks, and failure-safe save/load behavior. Require explicit, traceable migrations rather than silently dropping or guessing fields.
7. Add headless domain tests for the changed invariants and failure cases. Tests must not require a GUI, audio device, APU, or MIDI connection.

## Common mistakes

- Duplicating project truth in a piano-roll note/span structure or GUI type.
- Treating an empty row as cut/release, hiding simultaneous voices in one channel, or silently copying a reused pattern on edit.
- Treating a music tick as an APU frame-counter tick, or making groove phase depend on callback count, seek history, or loop history.
- Defining APU facts or executing musical effects in the domain.
- Treating driver limits as hardware properties or trusting driver capabilities serialized by a project.
- Losing fields, assets, extension data, or reference identity through partial migration; mutating the open project on a failed load or transaction.

## Validation criteria

Choose applicable checks for the changed contract, including:

- reference/channel/kind invariants and transactional rollback/undo/redo;
- pattern reuse, explicit duplication, resize, monophony, and event semantics;
- deterministic groove/loop position behavior and derived note-span behavior;
- canonical save/load round trips, migration fixtures, and extension/asset/hash failure cases;
- headless tests that exercise the public domain boundary without GUI/device dependencies.

Use property tests where appropriate, alongside hand-checked boundary cases and canonical fixtures. Report unrun migration, corruption, or integration tests rather than implying they passed.

## Authoritative references

- `AGENTS.md` — project-wide constraints and status-aware workflow.
- `docs/03-functional-requirements.md` — proposed user-visible semantics and acceptance criteria.
- `docs/06-system-architecture.md` — proposed dependency direction and layer boundaries.
- `docs/07-domain-model.md` — proposed entities, invariants, commands, and timing semantics.
- `docs/08-project-format.md` — proposed project/preset persistence, migrations, and asset safety.
- `docs/10-hardware-validation-specification.md` — diagnostic provenance and validation layers.
- `docs/12-testing-strategy.md` — domain, property, integration, and persistence tests.
- `docs/13-development-roadmap.md` — proposed phase dependencies and contract gates.
- `docs/16-api-contracts.md` — proposed shared domain and persistence interfaces.
- `docs/17-architecture-decision-records.md` — status convention; check owner approval and open gates.
