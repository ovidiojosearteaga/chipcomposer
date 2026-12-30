# ChipComposer — Specification Change Log

**Purpose:** traceable record of specification updates following the independent architecture audit.  
**Change scope:** specification/documentation only. No application source, Rust crate, dependency, generated driver, or build artifact was created.

**Audit findings reviewed:** 0 Critical, 2 High, 8 Medium, 1 Low (11 total).

## Pre-change checkpoint

Before editing the original specifications, a complete copy of the pre-change Markdown specification set (the 19 numbered documents and `docs/README.md`) was archived outside the repository:

- **Archive:** `/tmp/opencode/chipcomposer-original-specifications-pre-corrections.tar.gz`
- **SHA-256:** `56ceffdf37694952efd98cf21816e8162da1a885a03ca952fb72938039141321`
- **Verification:** archive contents listed and inspected successfully. No Git commit was made because the original specifications were untracked user material.

The archive is an equivalent checkpoint; it is not part of the repository.

## Finding disposition

| Finding | Disposition | Result |
|---|---|---|
| Critical findings | None identified in the audit | No Critical correction was required. |
| **H-01** — Driver/export contract provisional | **Applied as a provisional candidate; final gate remains open** | FamiStudio Sound Engine release 4.5.4 is pinned to commit `07b8c22c6c84e568ee405301737056fd53998ca5`. Candidate capabilities and known limits are recorded. Strict export remains blocked pending the minimal compiler/parity fixture, reproducible binary hash, approved capability profile, and human license/notice decision. |
| **H-02** — Audio-frame and channel contract ambiguous | **Applied** | Canonical engine/APU output is mono signed-16-bit PCM, one element per frame. CPAL negotiation, channel mapping, sample conversion, variable callback sizing, bounded chunking, and preallocation ownership are assigned to `nes-audio-output`. |
| **M-01** — Product identity inconsistent | **Applied** | Product identity is ChipComposer throughout the original specifications. Pre-implementation project/preset extensions and format identifiers use ChipComposer names; the GUI crate is `chipcomposer-gui`. Hardware/domain crate names remain `nes-*` because those names describe component roles, not the product brand. |
| **M-02** — Fractional clock representation | **Applied** | The hardware/API contracts use exact nominal ratios: NTSC `19,687,500 / 11` Hz and PAL `53,203,425 / 32` Hz, with a shared integer rational phase accumulator. |
| **M-03** — `$4015` open-bus context missing | **Applied** | The APU status-read API accepts the pre-read CPU open-bus byte; bit 5 behavior is explicit and included in trace/test requirements. |
| **M-04** — Resampling ownership overlaps | **Applied** | APU-cycle-to-canonical-PCM rendering/band-limiting belongs to `nes-apu`/`nes-engine`; source-WAV-to-DPCM resampling/encoding and WAV file encoding belong to `nes-export`; device-format/channel adaptation belongs to `nes-audio-output`. |
| **M-05** — Groove phase, loops, pattern copy semantics ambiguous | **Applied** | Groove phase uses absolute song-row ordinal and is derived from arrangement position on seek/loop. Loop destination scope and precedence are specified (`Order > Section > Song`). Shared pattern edits update all references; duplication is explicit, never silent copy-on-write. |
| **M-06** — “Strict Hardware” includes driver rules | **Applied** | The mode/API/project-format term is “Strict Target.” Requirements say it evaluates hardware plus the selected driver, and diagnostics retain Hardware/Driver provenance. |
| **M-07** — Out-of-order APU timestamps undefined | **Applied** | Public timestamped register operations return a typed non-monotonic-cycle error; same-cycle order is preserved; external traces are validated and are never silently reordered. |
| **M-08** — Device reconfiguration continuity undefined | **Applied** | Device loss/configuration changes pause at the last acknowledged song position, rebuild device-specific state off-RT, and resume with `ResetVoices` unless complete checkpoint support is available. Exact APU-state continuation is not claimed by default. |
| **L-01** — Duplicate sidecar sentence | **Not applied** | This was an optional editorial cleanup with no architectural or correctness effect. The duplicate sentence in `docs/11-export-specification.md` remains intentionally unchanged. |

## Modified original specifications

| File | Finding(s) | Reason |
|---|---|---|
| `docs/README.md` | M-01, M-06 | Use ChipComposer branding and define Strict Target vocabulary in the shared glossary. |
| `docs/00-product-vision.md` | M-01, M-06 | Align product identity and describe strict compatibility as selected hardware plus driver. |
| `docs/01-hardware-research.md` | M-01, M-02, M-03 | Use ChipComposer name, state rational nominal clocks, and connect `$4015` open-bus behavior to the API boundary. |
| `docs/02-existing-solutions-analysis.md` | H-01, M-01 | Align product identity; pin the FamiStudio source reference and distinguish repository MIT licensing from the engine source notice. |
| `docs/03-functional-requirements.md` | M-05, M-06 | Clarify shared pattern edit semantics, canonical groove/loop behavior, and Strict Target acceptance. |
| `docs/04-non-functional-requirements.md` | H-02, M-08 | Specify mono-frame API semantics, device adaptation/variable callbacks, and reconfiguration recovery. |
| `docs/05-ux-ui-specification.md` | M-01, M-06 | Align user-facing brand and Strict Target labels while keeping Hardware and Driver diagnostics distinct. |
| `docs/06-system-architecture.md` | M-01, H-02, M-04, M-08 | Rename product/workspace GUI identity; define audio-rendering, file/DPCM conversion, and output-adapter ownership; document canonical PCM/event telemetry. |
| `docs/07-domain-model.md` | M-05, M-06 | Define loop scopes/target resolution and groove phase; rename the composition mode to `StrictTarget`. |
| `docs/08-project-format.md` | M-01, M-06 | Adopt `.chipcomposer`/`.chipinst`, `chipcomposer-*` package IDs, and `strict_target`; record that former draft names were never released. |
| `docs/09-audio-engine-specification.md` | H-02, M-02, M-03, M-04, M-05, M-07, M-08 | Define rational clock use, open-bus trace input, typed timeline ordering, mono PCM units, renderer ownership, groove/loop phase, and device-recovery behavior. |
| `docs/10-hardware-validation-specification.md` | M-06, H-01 | Rename Strict Hardware Mode to Strict Target Mode and identify unmapped driver behavior—including hardware sweep—as a Driver limitation. |
| `docs/11-export-specification.md` | H-01, M-01, M-04, M-06 | Pin and describe the provisional FamiStudio candidate, its constraints and license gate; align brand/format names; distinguish DPCM conversion from APU output rendering. |
| `docs/12-testing-strategy.md` | H-01, H-02, M-02, M-03, M-05, M-07, M-08 | Add rational-clock, bus, timestamp, groove/loop, driver-profile/parity, mono-buffer, variable-callback, and device-reconfiguration tests. |
| `docs/13-development-roadmap.md` | H-01 | Make the exact candidate pin, feature compatibility, independent minimal fixture, and human licensing review explicit Phase 0 exit conditions. |
| `docs/14-agent-work-breakdown.md` | H-01, M-01, M-04 | Assign the pinned driver mapping/provenance task, align the GUI crate name, and separate PCM rendering from DPCM/WAV conversion ownership. |
| `docs/15-risks-and-open-questions.md` | H-01, M-01 | Record the pinned candidate and remaining gates, clarify license risk, and resolve product identity while retaining distribution choice as open. |
| `docs/16-api-contracts.md` | H-01, H-02, M-02, M-03, M-05, M-06, M-07, M-08 | Define rational clocks, typed register timestamp errors, open-bus input, mono-frame API and negotiated device format, groove/loop rules, Strict Target mode, and candidate source/binary identity. |
| `docs/17-architecture-decision-records.md` | H-01, M-01, M-02, M-06 | Keep the driver provisional but pin its candidate; record known limits/license caveat, product GUI crate name, Strict Target semantics, and rational clocks. |
| `docs/18-rust-technology-stack.md` | H-01, M-01, M-04 | Pin the provisional runtime candidate and human approval gate, align product GUI crate identity, and assign DSP/WAV ownership to the appropriate Rust crates. |

The prior audit reports under `docs/review/00`–`09` remain unchanged as the historical pre-correction assessment. This file records which recommendations were applied afterward.

## Rejected or deferred recommendations

- **L-01** was not applied because it is an optional duplicate-sentence cleanup and does not affect correctness.
- No new audio thread, ring-buffer playback architecture, CPU emulator, FFI layer, sound-driver rewrite, expansion-audio support, or other scope expansion was introduced.
- No license was selected for ChipComposer, and FamiStudio was **not** marked as an approved production dependency. Those decisions require human review.
- No production Rust code, crate, dependency, build tool, or driver binary was created.
- Existing sound architectural decisions—Rust primary language, Audio Core First, GUI-independent core/domain, base APU scope, headless testing, and NSF/game-export separation—were retained.

## Unresolved decisions requiring human approval or a technical gate

1. **Project and driver licensing:** choose ChipComposer’s own license and approve or reject redistribution of the pinned FamiStudio engine source/binary under its file-level notice. The repository MIT license must not be assumed to replace that notice.
2. **FamiStudio strict-profile approval:** produce the Rust-to-driver data compiler, build the exact pinned driver with explicit configuration, hash the resulting binary, test its ABI/memory/DPCM behavior, and pass the initial direct-engine versus exported-driver corpus. Hardware sweep and any other unmapped raw-register semantics remain unavailable in Strict Target unless verified.
3. **Audio implementation gate:** validate the selected APU and CPAL backend against the clarified mono-frame contract, allocation guard, callback-deadline budget, and device-loss/reconfiguration tests. This work was specified, not implemented.
4. **Existing product decisions left open:** selected APU candidate/accuracy profile, supported OS/device matrix and reference rigs, provisional performance targets, MIDI clock policy, custom timing scope, access to NTSC/PAL hardware, release distribution/signing, and the allowed target scope for acknowledged non-strict NSF/game exports. See `docs/15-risks-and-open-questions.md`.

## Cross-document consistency verification

- Product identity, native format/package identifiers, project extension, workspace path, and GUI crate naming were searched across the planning set. Remaining former names appear only in the explicit pre-release migration note or in unchanged historical audit reports.
- Rational CPU-clock values and API types match the hardware table and long-render test plan.
- `$4015` bit-5 open-bus input matches the hardware research, APU API, register-trace representation, and testing requirements.
- The mono `i16` frame contract matches APU rendering, engine processing, offline rendering, CPAL adaptation, and NFRs. Device channel/sample conversion remains outside the APU/domain.
- APU output rendering, DPCM source resampling, WAV file encoding, and CPAL adaptation now have distinct owners in architecture, audio, export, technology, and work-breakdown documents.
- Groove phase, loop-scope constraints/precedence, pattern sharing, and Strict Target semantics agree across requirements, domain model, API, UX, validation, and tests.
- The FamiStudio source pin and provisional status are consistent across driver strategy, ADR, risk register, API profile, roadmap, work breakdown, and technology stack. Human license approval and a binary/parity gate are still required.

No build or automated software tests were run because this task changes specifications only and explicitly excludes application implementation. Document consistency was checked by searching the updated contract terms and reviewing the affected sections against one another.

## Final implementation-readiness assessment

**READY WITH CONDITIONS.** The specifications now define the two previously ambiguous implementation boundaries and resolve the justified medium-severity contradictions. Domain, hardware, headless APU, and mock-driven work can proceed under the updated contracts. Strict NSF/game export remains blocked until FamiStudio mapping, binary provenance, independent parity, and human license/notice approval pass. Real audio-device integration remains subject to the specified CPAL/RT validation gate. Rust remains mandatory and Audio Core First remains intact.

## M4 provisional contract reconciliation (2026-12-29)

This documentation-only entry records the M4 owner/architect decision OD-09 and
OD-10 disposition (Path A prototype-scope preparation). It is not a new audit,
implementation change, API freeze, or ADR approval.

- **`docs/16-api-contracts.md`:** Added inline provisional notes in §§3/4/7/8 and
  a new §15 reconciling existing prototype APIs—APU observation taps, engine
  monitor values/defaulted methods, output-adapter monitor handle, `DomainSession::project_arc`,
  GUI validation APIs, and direct-APU preview write/command/error types—while
  explicitly keeping all of them proposed/unfrozen. No API is frozen and no
  Project JSON v2 freeze scope is expanded.
- **`docs/09-audio-engine-specification.md`:** Added provisional implementation
  notes in §6.3 (runtime monitoring: post-mix/pre-device-gain peak/RMS,
  per-channel DAC taps including triangle reset baseline, callback publication/
  invalidation/epoch, no UI gain) and §7 Preview (implemented direct-APU fixed-
  size preview path, ready-controller requirement, chromatic-only/DMC typed
  error, cleanup/saturation behavior, triangle held-DAC caveat, no prepared
  preview bank in the A1 prototype). No canonical PCM/audio architectural
  change is implied.
- **`docs/17-architecture-decision-records.md`:** Added ADR-018 as a clearly
  marked **Provisional — not approved** documentation-reconciliation record for
  the M4 prototype extensions. It does not approve ADR-004, ADR-006, ADR-011,
  this record, or any other ADR and does not freeze public Rust APIs.
- **`docs/13-development-roadmap.md`:** Unchanged; original M4 requirements and
  wording preserved. No milestone acceptance is implied or recorded by this
  entry.
- **No source, tests, fixtures, dependencies, or runtime behavior changed.**
  T5/A1 implementation QA records remain unchanged; T5 PASS and A1/A2/T6
  PARTIAL dispositions remain. See
  `docs/implementation/milestone-4-owner-decisions.md` and
  `docs/implementation/milestone-4-path-a-acceptance-preparation.md`.
