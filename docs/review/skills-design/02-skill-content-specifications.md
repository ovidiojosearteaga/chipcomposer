# ChipComposer — Skill Content Specifications

**Status:** proposed content plan only. The frontmatter blocks below are metadata proposals for future `SKILL.md` files, not files created by this design.

## 1. Shared authoring requirements

Every future `SKILL.md` should:

- Start with valid YAML frontmatter between `---` delimiters. Set `name` and a concise `description`; use the official project Skill path as the Skill ID. Keep the description useful for discovery by stating both task context and relevant specialty.
- Give a short “Use when” section, its scope and non-scope, then a repeatable procedure, common failure modes, verification/escalation notes, and direct authoritative links.
- Treat `AGENTS.md` as the home of permanent project-wide rules and link to it rather than restating the full policy.
- Cite the relevant files/sections under `docs/`; do not copy tables, API definitions, whole test plans, or hardware behavior manuals into the Skill.
- State that the current document status, ADR status definition, approvals, and gates must be checked before interpreting proposals as binding.
- Avoid creating commands, dependencies, scripts, policy, or acceptance thresholds not approved in the project documents.

## 2. `chipcomposer-nes-apu-hardware`

### Identity and discovery

**Proposed path:** `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md`

**Skill ID:** `chipcomposer-nes-apu-hardware`

**Name:** `ChipComposer NES APU Hardware`

**Purpose:** Provide a source-led way to reason about base-APU facts without confusing hardware with emulation or driver behavior.
**Description:** `Use when researching or changing original NES APU behavior, hardware tables, channel/register timing, region differences, hardware diagnostics, or hardware-based test expectations. Keep cited hardware facts distinct from emulation, driver, and product policy.`

### Scope and relationships

- Owns method for reading and citing the project's NESdev-backed base-APU research, classifying uncertainty, and translating a factual question into a traceable hardware expectation.
- Does not own domain modeling, effect/tick semantics, analog output policy, a particular emulator implementation, driver capabilities, or real-time scheduling.
- Conceptually consult `chipcomposer-audio-verification` when the work needs a trace/ROM/reference test; consult `chipcomposer-rust-architecture` if the task changes a public boundary or accuracy-profile contract.
- Trigger for hardware claims, APU/channel behavior, hardware rule IDs, hardware-related UI or validation, and test fixtures whose expected result is a chip fact.

### Essential content and procedure

1. Read the relevant sections of `docs/01-hardware-research.md` and the cited NESdev source, not memory or an emulator's output alone.
2. Label the statement as documented, derived, uncertain/revision-dependent, emulation/render policy, driver policy, or product policy. Retain the source and uncertainty with the claim.
3. Check base-APU scope and region/revision; do not silently add expansion audio, Dendy, early-CPU variants, or advanced DMA behavior.
4. Keep APU facts distinct from driver capability, game CPU scheduling, and product-level audible-range policy.
5. Link expected behavior to a focused test in `docs/12-testing-strategy.md`; escalate unresolved documentation/reference disagreement rather than selecting whichever emulator agrees with the current code.

### High-risk mistakes to call out

- Calling pulse duty 3 an ordinary 75% mode instead of inverted 25%.
- Treating triangle as having a conventional volume register or assuming a halted triangle DAC becomes zero.
- Using one pulse sweep negate formula for both pulse channels.
- Saturating DMC output deltas instead of leaving the output unchanged when the conditional ±2 step is disallowed.
- Assuming short noise mode has one fixed period/sequence length, or ignoring NTSC/PAL tables.
- Treating normal DMC DMA as unconditionally four cycles, or inferring game/CPU timing safety from an APU-only model.
- Claiming physical-console or analog identity from emulator PCM or a digital APU trace.
- Treating deterministic reset as a universal physical power-on state.

These are reminders, not replacement definitions: agents must obtain exact rules and qualifications from the source specifications.

### Validation and authoritative references

- Every implemented hardware rule should have source provenance and boundary tests; use digital state/register traces before PCM comparisons.
- Refer to `docs/01-hardware-research.md`, `docs/10-hardware-validation-specification.md`, `docs/12-testing-strategy.md`, `docs/09-audio-engine-specification.md`, and `docs/16-api-contracts.md`.
- The sole hardware-fact implementation remains the project-owned `nes-hardware` boundary if/when that proposed architecture is approved.

### Supporting file

`references/hardware-source-map.md` should be a compact topic-to-section/source index only: e.g. pulse/sweep, triangle, noise, DMC/DMA, frame/status, mixer, clocks/reset. It should point to exact sections in `docs/01-hardware-research.md` and applicable NESdev pages, record known uncertainty locations, and contain no copied tables or new interpretation.

## 3. `chipcomposer-realtime-audio`

### Identity and discovery

**Proposed path:** `.opencode/skills/chipcomposer-realtime-audio/SKILL.md`

**Skill ID:** `chipcomposer-realtime-audio`

**Name:** `ChipComposer Real-Time Audio`

**Purpose:** Help agents preserve bounded, allocation-free callback behavior and correct resource ownership across real-time and non-real-time boundaries.
**Description:** `Use when changing or reviewing the audio callback, real-time engine context, bounded queues, snapshot handoff, device-format adaptation, or device recovery. Apply ChipComposer's allocation-free and bounded-work contracts; keep preparation and reclamation off the callback.`

### Scope and relationships

- Owns a repeatable RT-safety review procedure for the engine/output boundary and the prescribed callback ownership lifecycle.
- Does not own the hardware behavior the callback computes, music timing semantics, choice of audio/APU dependency, product-wide performance budgets, or proof that an implementation passes its gates.
- Conceptually consult `chipcomposer-rust-architecture` for shared contracts and `chipcomposer-audio-verification` for tests/evidence. Consult hardware Skill only when determining APU behavior.
- Trigger on callback code, RT state, bounded queues, audio commands/events, prepared contexts, replacement/reclamation, device stream formats, or reconfiguration.

### Essential content and procedure

1. Read `docs/04-non-functional-requirements.md`, `docs/06-system-architecture.md`, `docs/09-audio-engine-specification.md`, and applicable contracts in `docs/16-api-contracts.md`.
2. Draw the touched work across callback, control/UI, worker, MIDI, and device lifecycle. Identify the owner of every allocation, lock, queue, buffer, and resource destruction.
3. Check all callback work for bounded execution and ensure no waits, locks, I/O, logging/formatting, GUI/MIDI/device discovery, allocation/deallocation, collection growth, compilation, validation, conversion, export, panic propagation, or unbounded catch-up.
4. Ensure large state is prepared off-RT and passed through bounded ownership transfer; retire old state on a non-RT thread. Do not treat `Arc` or “lock-free” as proof of RT safety.
5. Check that canonical engine output remains mono signed-16-bit PCM, one element per frame, while the output adapter alone maps device channels/sample formats and handles actual variable host callback sizes without growing storage.
6. Check device loss/reconfiguration against the documented pause-at-last-acknowledged-position and `ResetVoices` recovery; do not claim exact APU continuation without supported complete checkpointing.
7. Report unresolved resource contention or a proposed change to callback contract as an architecture/contract decision, not an informal exception.

### High-risk mistakes

- Letting the callback perform file access, DPCM conversion, compilation, full validation, export, device discovery, or arbitrary UI callbacks.
- Dropping the last large snapshot/sample handle or freeing a queue payload in the callback.
- Assuming queue capacity or lock-free operations guarantee bounded destructors, producer cardinality, or no allocation.
- Treating requested CPAL buffer size as guaranteed, or confusing frames, samples, channels, and bytes.
- Handling device changes inside the callback or pretending a reset-voices recovery is bit-exact continuation.
- Using Criterion throughput alone as evidence of deadline safety.

### Validation and authoritative references

- Require an RT allocation/deallocation guard during normal playback, command saturation, snapshot replacement, and variable callback sizes.
- Check bounded queue behavior and priority, offline/manual-step equivalence, callback deadline evidence, device recovery, and soak coverage as relevant.
- Measurements must use the workload and platform status specified by `docs/04`; provisional targets must remain labeled provisional until approved.

### Supporting file

`references/rt-review-checklist.md` should be a brief code-review checklist organized by callback entry, data ownership, bounded queues, buffer units, destruction path, device changes, and evidence. It may restate the check questions but must link all normative details to `docs/04`, `docs/06`, `docs/09`, and `docs/16`.

## 4. `chipcomposer-rust-architecture`

### Identity and discovery

**Proposed path:** `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`

**Skill ID:** `chipcomposer-rust-architecture`

**Name:** `ChipComposer Rust Architecture`

**Purpose:** Guide status-aware Rust architecture and contract work while preserving project boundaries and approval gates.
**Description:** `Use for Rust architecture, crate or dependency boundaries, shared API/contract changes, unsafe or FFI proposals, or questions about whether a documented decision is approved. Preserve headless core/domain boundaries and verify ADR status and gates before acting.`

### Scope and relationships

- Owns the architecture and change-control workflow, status classification, Rust/dependency review prompts, and cross-module boundary review.
- Does not own domain meaning, NES hardware evidence, detailed RT verification, or authority to approve a proposed decision.
- Conceptually routes domain semantics to `chipcomposer-music-domain`, RT implementation to `chipcomposer-realtime-audio`, and hardware claims to `chipcomposer-nes-apu-hardware`.
- Trigger for architecture/API/dependency changes, contract conflicts, cross-owner integration, unsafe/FFI proposals, and uncertainty about approval.

### Essential content and procedure

1. Start with current `AGENTS.md`; read relevant documents and `docs/README.md` vocabulary.
2. Check explicit document status, ADR preamble and status, owner approval record, and gates in `docs/13-development-roadmap.md` / `docs/15-risks-and-open-questions.md`. In particular, do not read “Accepted” as final approval when the ADR preamble defines it as recommended for approval.
3. Verify current repository manifests and approval before creating or freezing the proposed workspace/crate layout.
4. Trace dependency direction and identify affected contracts, consumers, mocks, fixtures, tests, and docs. Core/domain remain GUI-independent; no shared API acquires GUI state.
5. For a contract/architecture change, obtain authorization, update or propose the relevant ADR and contract with traceability, include migration/compatibility consequences, and get required owner review before implementation.
6. Review dependency version, maintenance, licensing, platform/native surface, unsafe internals, and RT behavior before proposing adoption. Rust remains the mandatory desktop implementation language; 6502 code is a separate target-artifact boundary.
7. If evidence is insufficient or documents conflict, report the exact conflict and request a decision; do not invent a requirement.

### High-risk mistakes

- Treating a planning proposal, audit recommendation, or ADR marked “Accepted” as formal approval without checking its status convention.
- Treating the eight-crate diagram as permission to create/freeze a workspace despite the approval caveat.
- Introducing non-Rust application logic, an unreviewed dependency, C/C++ FFI, or unsafe code as a convenience.
- Moving GUI types or state into the domain/audio core, duplicating canonical hardware facts, or creating a second compiler/validation interpretation.
- Quietly turning FamiStudio into the approved production driver or claiming strict export before technical and human gates pass.

### Validation and authoritative references

- Validate changes against `AGENTS.md`, `docs/06-system-architecture.md`, `docs/13-development-roadmap.md`, `docs/14-agent-work-breakdown.md`, `docs/16-api-contracts.md`, `docs/17-architecture-decision-records.md`, `docs/18-rust-technology-stack.md`, and both change logs as applicable.
- State unresolved owner approval explicitly. This Skill should never silently update authoritative specifications or ADRs.

### Supporting files

No supporting reference is recommended initially. The procedure is short enough for `SKILL.md`; the authoritative decision history and contracts already exist in `docs/`. Add a reference only if a repeated, verified workflow cannot be maintained concisely in the Skill body.

## 5. `chipcomposer-music-domain`

### Identity and discovery

**Proposed path:** `.opencode/skills/chipcomposer-music-domain/SKILL.md`

**Skill ID:** `chipcomposer-music-domain`

**Name:** `ChipComposer Music Domain`

**Purpose:** Keep musical intent canonical, deterministic, and independent of both GUI projections and APU implementation state.
**Description:** `Use when changing ChipComposer's canonical project model, musical events, commands, pattern reuse, timing positions, validation transactions, presets, or persistence/migrations. Keep domain semantics headless and shared by tracker and piano roll.`

### Scope and relationships

- Owns guidance for musical intent as canonical, typed, deterministic domain data and its commands, invariants, validation, and format lifecycle.
- Does not own hardware implementation facts, APU state, effect execution algorithms, GUI view state, or driver-specific runtime behavior.
- Conceptually consults Rust Architecture for contract/status changes; consults Hardware for rules based on physical behavior; consults Audio Verification for relevant deterministic/property/integration evidence.
- Trigger for entities, commands, undo/redo, patterns/arrangement, note spans, effects-as-data, validation, `.chipcomposer`/`.chipinst`, migrations, and domain property tests.

### Essential content and procedure

1. Read the applicable sections of `docs/07-domain-model.md`, `docs/08-project-format.md`, `docs/16-api-contracts.md`, `docs/03-functional-requirements.md`, and `docs/10-hardware-validation-specification.md`.
2. Define whether a change affects stored musical intent, domain transaction/integrity, validation, project serialization, or an engine projection. Keep those responsibilities separate.
3. Preserve typed stable IDs, channel-specific values, explicit note/cut/release/no-change semantics, shared pattern content, explicit duplication, and monophonic per-channel event streams.
4. Preserve canonical groove phase from absolute song-row ordinal and explicit loop scopes/precedence; derive piano-roll spans from events rather than storing a second note-duration model.
5. Keep hardware, driver, emulation, product-policy, export, and integrity diagnostics distinct. Strict Target validation is target-specific and transactional; Composer is not permission to store malformed structure.
6. For format work, preserve asset identity, extension data, migration safety, path/resource checks, and failure-safe save semantics. Do not silently drop fields, sample assets, IDs, or unresolved references.
7. Add domain-level tests without requiring a GUI, device, APU, or MIDI connection.

### High-risk mistakes

- Duplicating project truth in a piano-roll model or GUI type.
- Confusing an empty row with cut/release; hiding polyphony in a channel; silently making a reused pattern copy-on-write.
- Treating musical tick as APU frame tick, or storing a groove phase that changes on seek/loop.
- Defining APU facts or executing musical effects in the domain.
- Treating driver limits as hardware properties or serializing untrusted project data as approved driver capability.
- Loading/saving through a partial migration, losing extension/asset identity, or mutating the open session on failed load/transaction.

### Validation and authoritative references

- Exercise command rollback/undo/redo, references/channel/kind invariants, pattern operations and reuse, groove/loop position determinism, mode behavior, canonical round trips, migration fixtures, and asset/hash/integrity failures as applicable.
- Use `proptest` where suitable, but retain hand-checked boundary cases and canonical fixtures.
- Domain core must remain testable without GUI/device dependencies per `docs/06`, `docs/12`, and `docs/16`.

### Supporting files

No supporting reference is recommended initially. The domain model, API contracts, project format, requirements, and validation rules are already detailed in authoritative docs; include a small link map in `SKILL.md` instead of duplicating a second schema.

## 6. `chipcomposer-audio-verification`

### Identity and discovery

**Proposed path:** `.opencode/skills/chipcomposer-audio-verification/SKILL.md`

**Skill ID:** `chipcomposer-audio-verification`

**Name:** `ChipComposer Audio Verification`

**Purpose:** Make audio correctness, determinism, real-time safety, and target-parity claims reproducible and appropriately scoped.
**Description:** `Use when adding or reviewing deterministic APU, engine, renderer, real-time audio, reference, or target-driver tests, or when making an accuracy, parity, or performance claim. Record reproducible inputs and compare digital traces before filtered PCM.`

### Scope and relationships

- Owns selection and reporting of evidence for deterministic audio/APU/engine and cross-boundary RT/target behavior. It standardizes how evidence is recorded, not what the hardware means.
- Does not own all project QA (GUI/accessibility, MIDI-only or generic persistence testing), implementation requirements, hardware facts, architecture approval, or target-driver approval.
- Conceptually consults Hardware for expected digital behavior, RT Audio for callback constraints, Rust Architecture for contract/status gates, and Domain for reproducible song fixtures.
- Trigger for golden tests, APU traces/ROMs, PCM regression, block-size determinism, RT allocation/deadline tests, engine-driver parity, verification corpus changes, or claims of accuracy.

### Essential content and procedure

1. Read the relevant sections of `docs/12-testing-strategy.md` and the applicable subject specification. Identify the claim before selecting a fixture.
2. Define the layer and oracle: digital hardware behavior, engine musical semantics, renderer/PCM, RT behavior, or target-driver/export behavior. Do not collapse these into one WAV comparison.
3. Pin or record fixture provenance, region/revision/reset model, input bytes/hash, cycle/order/timing, renderer/configuration version, tool version/configuration, environment, and reproduction steps.
4. Compare register/state traces before PCM. Distinguish own exact integer goldens, same-algorithm reference comparisons, and recordings/emulators with different filters/gain/alignment. Establish tolerances from controlled evidence; never invent universal percentages.
5. Cover exact edge cases and properties; random/property tests supplement, not replace, hand-calculated boundaries and versioned ROM tests.
6. For RT, measure allocations/deallocations, bounded queue behavior, variable callbacks, callback deadlines, and device recovery—not only offline throughput or average CPU.
7. For direct-engine versus target-driver parity, compare operations/order and semantics; only explicitly approved, fixture-bounded timing tolerances may pass. If the driver gate is still open, report it as blocked/unverified.
8. State pass, fail, not run, blocked, and out-of-scope verification separately. Preserve discrepancy investigation rather than changing expected results to make the implementation pass.

### High-risk mistakes

- Calling another emulator's filtered WAV “hardware truth” or requiring bit identity from different renderers.
- Comparing PCM before verifying event/register order and state.
- Omitting source/tool/fixture versions or hashes from a golden result.
- Calling an unrun ROM, hardware, device, export, or soak test “passed.”
- Treating a benchmark as an RT safety proof or an APU test as driver/game cycle proof.
- Treating the provisional FamiStudio candidate as approved because a local sample passes.

### Validation and authoritative references

- Use `docs/12-testing-strategy.md` as test taxonomy and production gate source; use `docs/01`, `docs/04`, `docs/09`, `docs/10`, `docs/11`, `docs/13`, and `docs/17` for subject-specific behavior, status, and gates.
- Report exact command/environment where applicable, fixture and tool versions, result, skipped/blocked checks, and hardware/device/export verification outstanding.

### Supporting file

`references/verification-evidence-template.md` should be a fillable record with fields for claim/scope, status, requirement/rule, fixture/provenance, hardware region/revision/reset, inputs/hashes, implementation/tool versions and flags, environment, expected/observed trace and PCM, comparison method/tolerance source, RT measurements where relevant, command/reproduction steps, result, deviations, and outstanding verification. This is a reusable report form, not a new acceptance threshold.

## 7. Agent-facing use note

These five Skills are intended for the proposed specialist roles in `docs/14-agent-work-breakdown.md`, not a new agent taxonomy. Exact role-to-Skill recommendations are in `03-agent-skill-mapping.md`. Skill availability is not authorization to change another role's contract or implement a provisional decision.
