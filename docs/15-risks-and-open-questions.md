# Risks, Assumptions, and Open Questions

**Status:** proposed risk register and human decision log  
**Rule:** uncertainty is explicit. Provisional recommendations permit investigation, not unverified production claims.

## 1. Technical risk register

| ID | Risk / impact | Likelihood / severity | Mitigation and release gate | Owner |
|---|---|---|---|---|
| R-01 | Reused APU has inaccurate edge behavior or unsuitable buffering/API | Medium / Critical | Application-owned API, exact pin, versioned ROM/trace tests, 10k-cycle buffering audit, vendor/replace fallback | Audio + Hardware |
| R-02 | DMC DMA/CPU/OAM/revision timing is oversimplified | High / High for game claims | Separate APU-only preview from driver/game timing; actual CPU schedules and hardware/reference tests; scope accuracy profile | Hardware + QA |
| R-03 | Direct Rust playback diverges from exported 6502 driver | High / Critical | One canonical compiler/effect registry, strict trace corpus, independent NSF execution, parity release blocker | Engine + Export |
| R-04 | FamiStudio data/feature mapping cannot support desired domain semantics | Medium / High | Candidate pinned to 4.5.4 commit in ADR-011; Phase 0 minimal compiler/parity spike; limit strict subset; choose alternate/custom driver through ADR rather than hidden emulation-only features | Export + Architect |
| R-05 | Driver/source/binary licensing or provenance is unsuitable | Medium / Critical | Exact notice inventory, human project-license decision, prebuilt hashes; avoid unclear FamiTracker driver | Product + Export |
| R-06 | Audio callback allocates/deallocates or blocks under edits/snapshot replacement | Medium / Critical | Bounded rtrb, preallocation, off-RT reclamation, allocation guard and queue/device stress | Audio + Engine |
| R-07 | Seek/loop doesn't reconstruct noise/APU/effect state accurately | High / Medium | Expose ResetVoices policy first; complete serializable checkpoints or simulate-from-start offline; conformance fixtures | Engine |
| R-08 | MIDI and CPAL clocks cannot be mapped consistently cross-platform | High / Medium | Next-buffer policy baseline, monotonic timestamp calibration tests, optional JACK if tighter sync is required | MIDI + Audio |
| R-09 | Dense egui canvas misses UI or accessibility targets | Medium / High | Virtualization/cache spike, semantic current-cell interface, real screen readers, Iced fallback ADR | UI |
| R-10 | Physical musical typing causes stuck notes/layout conflicts | Medium / High | Central input router, physical/logical separation, release/focus-loss tests across layouts/IME | UI + MIDI |
| R-11 | DPCM conversion is deterministic but poor sounding or interoperability-incompatible | Medium / Medium | Preserve source/settings, compare decoded/reference outputs, version encoders/resamplers, preview before commit | Export accountable; Audio + QA review |
| R-12 | Tempo/groove model cannot map exactly to game/NSF refresh | Medium / High | Derive BPM from ticks, target capability validation, explicit approximation report; no hidden fractional APU capability | Engine + Export |
| R-13 | Fixed-point mixer/resampler isn't cross-platform deterministic | Medium / High | Integer core/versioned coefficients, canonical integer PCM, block/platform goldens | Audio + QA |
| R-14 | Project format evolution loses data or ZIP input attacks resources | Medium / High | Sequential migrations, extension preservation, future-version rejection, resource/path limits, atomic saves/fuzzing | Domain + QA |
| R-15 | DMC bank remains mapped during driver call but not throughout hardware playback | Medium / Critical for game | Explicit sample lifetime/manifest, mapper tests and real-game integration verification | Export + QA |
| R-16 | Performance targets are arbitrary or measured on unsuitable CI | Medium / Medium | Agree reference rigs/workloads, p99/max callback and soak tests, publish baselines before hard gates | Product + QA |
| R-17 | Scope expands to expansions/collaboration/video before base engine works | High / High | Base-APU non-goals and phase gates; expansions require new ADR/profile | Product + Architect |
| R-18 | Warning fatigue or false “strict” claims reduce trust | Medium / Medium | Layered diagnostics, valid-hardware warnings vs target errors, suppression review and measured/estimated labels | Domain + UI |

## 2. Documented assumptions

These are design assumptions, not hardware findings:

1. Users want a local single-window desktop application; no backend/collaboration is required for v1.
2. One project may contain multiple songs; multi-song NSF is therefore part of the model.
3. Base APU/NTSC/PAL is sufficient for initial release; Dendy/early revisions/expansions are separate profiles.
4. Deterministic digital rendering is more valuable than claiming one universal analog-console sound.
5. Direct interactive register sequencing is acceptable if strict exported-driver behavior is independently proven equivalent.
6. Source WAV and processed DMC should both be retained to make upgrades non-destructive.
7. A fixed-size low-latency command set plus prepared snapshot replacement can cover required live editing without locks.
8. Initial game integration targets a developer-controlled source build, not arbitrary binary ROM patching.
9. In-window floating panels are acceptable for MVP; native tear-off panels are optional.
10. General MIDI output is interchange only; faithful NES instrument/effect round-trip is impossible and must be reported.

## 3. Open questions requiring human decisions

### Q-01 — Project and runtime license

- **Question:** What license governs ChipComposer, and are GPL-licensed components acceptable?
- **Alternatives:** MIT/Apache permissive application; GPL application; dual/commercial licensing.
- **Tradeoffs:** Permissive choice favors TetaNES/FamiStudio and proprietary games. GPL would allow evaluating `rustynes-apu`/other GPL code but imposes distribution obligations. The pinned FamiStudio Sound Engine source file carries a specific notice distinct from the repository root MIT license; driver code is embedded in exported NSF/game artifacts, so the exact source/binary obligations need human review.
- **Risk:** Late license changes can force APU/driver reimplementation.
- **Investigation:** Human legal/project review of exact dependency and driver notices.
- **Provisional recommendation:** Choose MIT OR Apache-2.0 for original Rust code, keep GPL references external, use permissively licensed runtime. This is a recommendation, not legal advice.

### Q-02 — Initial driver commitment

- **Question:** Approve the pinned FamiStudio Sound Engine 4.5.4 candidate as the first strict target after semantic and licensing verification, or choose another target?
- **Alternatives/tradeoffs:** FamiStudio is capable and has a permissive source notice, but constrains semantics/configuration and needs human notice review; FamiTone2 is simple/public-domain but limited; custom driver maximizes control at high schedule/conformance cost.
- **Risk:** Domain effects exceed target runtime or preview parity becomes expensive.
- **Investigation:** Phase 0 compile representative notes/macros/groove/DMC, inspect data encoding/ABI, measure RAM/ROM/cycles and build binary.
- **Provisional recommendation:** Candidate pin `07b8c22c6c84e568ee405301737056fd53998ca5`, with a strict subset limited to verified capabilities; approval remains subject to the minimal compiler/parity gate and human license/notice review. Optional FamiTone2 later.

### Q-03 — Accuracy target and acceptable exceptions

- **Question:** Is the release goal tracker-critical digital accuracy, broad test-ROM accuracy, or revision-specific console/DMA accuracy?
- **Alternatives:** DocumentedDigital base; console-compatible preview including external filters; advanced revision model.
- **Tradeoffs:** More accuracy increases CPU/emulator-harness scope; some physical states/documentation are uncertain.
- **Risk:** Vague “100% accurate” claims or endless edge-case work.
- **Investigation:** Run versioned corpus, classify failures by musical impact and hardware evidence.
- **Provisional recommendation:** Require documented digital base behavior and relevant blargg/APU/DMC tests; publish exceptions. Treat analog/revision quirks as separate profiles.

### Q-04 — Release operating systems and reference hardware

- **Question:** Exact Windows/macOS/Linux versions, architectures and audio/MIDI rigs?
- **Alternatives:** Broad best-effort vs smaller certified matrix.
- **Tradeoffs:** CPAL/egui advertise portability, but device/accessibility/signing testing is real work.
- **Risk:** Unmeasurable CPU/latency targets and untested native backends.
- **Investigation:** Select at least one native rig per OS and standard/stress fixture; measure Phase 0 spikes.
- **Provisional recommendation:** Certify 64-bit Windows, macOS and Linux with explicit versions after stakeholder choice; other targets best-effort only.

### Q-05 — Performance/latency acceptance budgets

- **Question:** Are the provisional 256-frame preset, CPU/memory and UI targets appropriate on selected rigs?
- **Alternatives:** Lower latency with more device constraints vs conservative larger buffers/wider hardware support.
- **Tradeoffs:** Total latency is device-dependent; strict low buffers can cause xruns.
- **Risk:** Marketing buffer size as total latency or optimizing against meaningless averages.
- **Investigation:** Measure command-to-output and callback p99/max on every backend.
- **Provisional recommendation:** Configurable low/conservative presets, publish measured results, zero application-caused xruns in standard stress test.

### Q-06 — Tempo/custom-rate scope

- **Question:** Must v1 support arbitrary BPM/custom NSF PLAY periods and mid-song tempo changes, or only exact standard region tick/grooves?
- **Alternatives:** Standard-only strict subset; custom NSF-only profile; advanced game timer driver.
- **Tradeoffs:** Arbitrary BPM is approachable but may quantize or be unsupported in a vblank-driven game; custom timers increase driver complexity.
- **Risk:** UI displays BPM that export cannot reproduce.
- **Investigation:** Map FamiStudio tempo capabilities and representative BPM/grooves during driver spike.
- **Provisional recommendation:** Canonical ticks/grooves, derived BPM, exact/approximate display; enable custom rates only per target capability.

### Q-07 — Native floating/docked windows

- **Question:** Are in-window floating panels sufficient, or are native tear-off windows mandatory?
- **Alternatives:** egui_dock in-window surfaces vs custom eframe multi-viewport integration.
- **Tradeoffs:** Native drag between windows raises focus/layout/platform complexity.
- **Risk:** GUI selection changes late due to a small but mandatory visual feature.
- **Investigation:** Phase 0 stakeholder prototype.
- **Provisional recommendation:** In-window docking for MVP, native tear-off post-MVP.

### Q-08 — Hardware verification access

- **Question:** Who provides original NTSC/PAL consoles/flash carts and controlled recordings for final tests?
- **Alternatives:** Emulator/test-ROM-only claim vs actual hardware verification.
- **Tradeoffs:** Hardware adds lab time but independently validates permissive-emulator/ABI/analog assumptions.
- **Risk:** “Hardware compatible” claim exceeds evidence.
- **Investigation:** Establish hardware test owners, console revisions and recording setup before Phase 9.
- **Provisional recommendation:** Use original hardware for release certification of representative strict corpus; label results by revision.

### Q-09 — Distribution

- **Question:** What installer/signing/update model is desired for ChipComposer?
- **Alternatives:** Portable archives vs signed installers/auto-update.
- **Tradeoffs:** Distribution affects build/signing credentials and release scope.
- **Risk:** Platform release delays if signing/distribution decisions are deferred.
- **Investigation:** Product/legal/platform review before public release.
- **Provisional recommendation:** Use portable unsigned dev builds, signed release installers if credentials are available. No auto-update in core scope.

### Q-10 — Post-MVP priorities

- **Question:** After base APU is production-ready, prioritize expansion audio, SFX editor/runtime, video export, instrument recording, collaboration, or additional drivers?
- **Tradeoffs:** Each changes different domain/runtime surfaces; collaboration is especially large.
- **Risk:** Post-MVP features leak into Phase 1 and destabilize base contracts.
- **Investigation:** User research after mandatory milestones.
- **Provisional recommendation:** Additional driver/SFX integration and editing quality before expansion audio; collaboration last.

### Q-11 — Non-strict executable export policy

- **Question:** Should acknowledged lossy export be allowed for NSF/game artifacts, or restricted to WAV/MIDI previews while NSF/game remain Strict-only?
- **Alternatives/tradeoffs:** Allowing all targets supports experimentation but can confuse users about source-vs-runtime differences; Strict-only executable export is simpler and safer but less flexible.
- **Risk:** An acknowledged omission is mistaken for hardware compatibility or a valid lossless game soundtrack.
- **Investigation:** Product review of the proposed loss-plan UI, per-rule waiver metadata, independent verification and manifest wording.
- **Provisional recommendation:** Permit non-strict export only through the exact acknowledged loss-plan state machine, with valid output and prominent source→runtime differences. Integrity/layout/encoding/verification errors always block. A human may restrict NSF/game to Strict without changing the core contract.

## 3a. Accepted prototype limitations (owner decision 2026-12-04)

The project owner accepted the following limitations **for the current
development prototype only**. This is not a claim that any area passed
validation, and it does not approve a release baseline.

- **Fuzzing coverage:** not comprehensive; current tests exercise specific
  malformed-package cases rather than a sustained fuzz campaign.
- **Crash durability:** atomic-save and interrupted-write tests exist, but
  full crash/power-loss durability is not proven.
- **Security hardening:** package path/entry/resource limits are implemented and
  tested, but no independent security audit or adversarial campaign is claimed.
- **External dependency review:** the provisional dependency set is accepted for
  prototype development; `cargo deny`/license/advisory review remains required
  before any baseline, distribution, or redistribution claim.

Dependency and licensing approval remains a **separate required gate**. This
decision is not approval of any third-party license, dependency, asset, or
redistribution right. The project's own license decision (Q-01) remains open.

## 4. Investigation questions owned by technical teams

These do not all require product decisions, but must be answered by spikes/tests:

- Can TetaNES serve register writes/DMC memory at required cycle precision and drain audio without allocation/latency issues?
- Does its serializable state support complete seek checkpoints, or is ResetVoices/simulation required?
- Which exact fixed-point/band-limited renderer meets cross-platform hashes?
- What MIDI timestamp policy is reliable per OS, and is next-buffer onset acceptable?
- Which FamiStudio compile-time features are needed by the initial strict subset and what are their measured resource costs?
- How are prebuilt driver/wrapper objects reproduced and verified on clean builds?
- What ZIP/save performance results require asset-package optimization?
- What reference PCM/filter tolerances are empirically appropriate for each comparison?

## 5. Risk review cadence

- Phase 0: resolve Q-01/Q-02/Q-03/Q-04 enough to select technologies and scope.
- Every phase exit: update likelihood/severity and evidence links; critical risks cannot be silently deferred.
- Before strict export: R-03/R-04/R-05/R-15 must have passing gates.
- Before production: all critical risks closed or explicitly accepted by human release owner with public limitation documentation.
