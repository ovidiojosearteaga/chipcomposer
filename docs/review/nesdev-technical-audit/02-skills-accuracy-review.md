# Skills Accuracy Review

## Overall result

The five Skills have distinct scopes and generally route hardware facts to the project’s detailed research rather than trying to duplicate an APU manual. They do not imply that ChipComposer develops physical NES hardware or that emulator PCM proves analog-console identity.

**Implementation-agent readiness is conditional in two narrow areas:** the Hardware Skill is not sufficient by itself for detailed DMC-DMA timing work until the missing local DMA source is supplied or the evidence gap is explicitly handled; the Rust Architecture Skill must not be relied on alone for FamiStudio adoption/redistribution because its conjunctive approval wording remains ambiguous. The Skills are otherwise suitable for their declared areas when paired with `AGENTS.md` and the relevant specifications.

## 1. `chipcomposer-nes-apu-hardware`

**File:** `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md`

- **Technical accuracy:** Strong. The cautions about duty 3, triangle held DAC/no volume, P1/P2 sweep arithmetic, conditional DMC steps, noise short-mode state dependence, regional tables, DMA timing, reset uncertainty and PCM-vs-analog scope agree with the relevant local pages and project research.
- **Completeness:** Appropriate for a Skill rather than a copied hardware specification. It intentionally directs detailed work to `docs/01` and the topic pages. Its duty-3 phrase “not an ordinary 75% mode” is defensible as a warning against treating it as a separate shape, but should not erase the fact that its sequence has six high bits. See NTA-02.
- **References:** `docs/01`, `docs/09`, `docs/10`, `docs/12`, `docs/16` and the source map are present and relevant. The source map correctly routes most topics to the detailed NESdev component pages. It links the detailed `DMA` page externally but does not point out that the local `APU DMA` file is empty.
- **Consistency:** Consistent with `AGENTS.md` §E and the proposed hardware/validation/testing contracts. It keeps hardware facts separate from driver, emulation, product and game-scheduling claims.
- **Misleading or ambiguous guidance:** It says to read the cited NESdev source and preserve uncertainty, which is sound. For DMC DMA the local source collection cannot fulfill that path: the cited detailed article is not present. This is a source-coverage blocker for DMA-specific implementation claims, not evidence that the Skill’s rule is false.
- **Recommended improvement:** Curate and revision-pin the actual `DMA` page; add the local source location/revision to the source map. Clarify the pulse sentence as in NTA-02.
- **Safe to guide implementation agent now?** **Yes for pulse, triangle, noise, envelope, sweep, DMC output, registers and frame behavior when paired with `docs/01`; conditional/no for detailed DMC DMA arbitration and exact CPU/OAM stall claims.** The Skill itself says to stop/report conflicts, which is the safe action under this source gap.

## 2. `chipcomposer-realtime-audio`

**File:** `.opencode/skills/chipcomposer-realtime-audio/SKILL.md`

- **Technical accuracy:** It makes no independent APU-behavior claims. Its callback constraints, ownership/reclamation rules, frame/sample/channel distinctions, prepared state, and device recovery language agree with `AGENTS.md` §F, `docs/04`, `docs/06`, `docs/09` and `docs/16`.
- **Completeness:** Good for its scope. It explicitly excludes APU and musical semantics, redirects those concerns to their owners, and distinguishes reset-based recovery from full APU continuation.
- **References:** The required specifications and `references/rt-review-checklist.md` exist and the checklist routes back to normative contracts.
- **Consistency:** Consistent with proposed architecture and NFRs. It does not turn a provisional device/performance target into an approved budget.
- **Misleading or ambiguous guidance:** None material for this audit. “Canonical output is mono signed-16-bit PCM” is a project API/output contract, not a claim about a physical console’s analog output.
- **Recommended improvement:** No APU-content correction required. Continue to load the Hardware Skill only when deciding the APU behavior being processed.
- **Safe to guide implementation agent now?** **Yes for callback safety, bounded work, ownership, output adaptation and recovery review.** Implementation still requires checking proposal status and executing the project’s gates.

## 3. `chipcomposer-rust-architecture`

**File:** `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`

- **Technical accuracy:** It contains no detailed APU behavior claim. Its Rust-first, headless-boundary, decision-status and no-implicit-approval guidance matches `AGENTS.md`, `docs/06` and the status preamble of `docs/17`.
- **Completeness:** Strong for architecture; it correctly says “Accepted” is not formal human approval and calls the FamiStudio target provisional.
- **References:** The core architecture/status references exist. The Skill does not directly link `docs/11-export-specification.md`, where the driver candidate’s source/binary notice and packaging requirements are specified.
- **Consistency:** General status language matches `AGENTS.md` and ADR gates. One sentence does not: “technical and/or human approval gates” can be read as alternatives, while project policy requires both technical/conformance/provenance work and explicit human license/notice approval.
- **Misleading or ambiguous guidance:** **Confirmed Medium issue.** Line 28’s “and/or” conflicts with the clearer later warning at line 54 and with `AGENTS.md` §§B/K, `docs/11` §5.1, `docs/13` §2 and `docs/17` ADR-011. The local NESdev pages cannot resolve licensing, and no attempt is made to do so here.
- **Recommended improvement:** Replace “and/or” with explicit conjunctive requirements; link `docs/11`, `docs/13` and `docs/17`. Keep investigation/prototype authorization distinct from adoption and redistribution authorization.
- **Safe to guide implementation agent now?** **Yes for ordinary architecture and contract-status work when read with `AGENTS.md`; no, not by itself, for FamiStudio adoption, integration or redistribution decisions.** The higher-level safeguards remain adequate and controlling.

## 4. `chipcomposer-music-domain`

**File:** `.opencode/skills/chipcomposer-music-domain/SKILL.md`

- **Technical accuracy:** It does not attempt to define APU register behavior. Its boundary between canonical musical intent, engine execution, APU state and driver behavior is consistent with `docs/06`, `docs/07`, `docs/10` and `docs/16`.
- **Completeness:** Appropriate. It correctly routes hardware-dependent rules to the Hardware Skill and documents separate hardware and driver profiles, diagnostic provenance, Composer retention, and transactional Strict Target behavior.
- **References:** The referenced domain, format, validation, API and requirements documents exist. The additional route to `docs/08` is relevant to persistence.
- **Consistency:** The project’s present terms are Composer and Strict Target. The old `strict_hardware` value is documented in `docs/08` as an unreleased historical draft, not an alternate current feature. The Skill uses current terminology.
- **Misleading or ambiguous guidance:** No current APU mismatch. It correctly warns not to put APU state, effect execution, or a music tick’s semantics into the domain.
- **Recommended improvement:** No correction necessary for APU accuracy. Keep domain-facing validation linked to `docs/10` rather than duplicating the hardware catalog.
- **Safe to guide implementation agent now?** **Yes for canonical domain-model, event, validation, and persistence work within the proposed contracts.** It is not an APU implementation guide and appropriately says so.

## 5. `chipcomposer-audio-verification`

**File:** `.opencode/skills/chipcomposer-audio-verification/SKILL.md`

- **Technical accuracy:** Its distinction among digital hardware traces, PCM renderer behavior, real-time evidence and driver parity is sound. Trace-before-PCM, scoped inputs, explicit reset/region, source/tool provenance and “not run/blocked” reporting match `docs/12`.
- **Completeness:** Good. It declines to define the hardware oracle and delegates that to the Hardware Skill; it does not require physical-console tests to validate ordinary software-model behavior.
- **References:** All five Skills’ related specifications and `references/verification-evidence-template.md` are present. The template captures source, claim, region/revision, reset, trace/PCM comparison and unresolved evidence.
- **Consistency:** Consistent with the project’s source hierarchy: NESdev/project research establishes expected behavior; test ROMs and independent references provide scoped corroboration/differential evidence; ChipComposer traces/tests establish implementation results. The template does not equate those evidence classes.
- **Misleading or ambiguous guidance:** The “and/or independent references” phrase in the hardware-accuracy bullet could be read in isolation as allowing an emulator alone. In context, the Skill says it does not define hardware expectations, directs agents to the Hardware Skill, requires a claim/oracle and preserves discrepancies. This repeats the previous audit’s F-02: **not reproduced as a blocker**. An explicit one-sentence clarification would still help.
- **Recommended improvement:** Optionally state that independent implementations are differential evidence, not primary authority or proof on their own. Keep the current source-led handoff and conflict-preservation rules.
- **Safe to guide implementation agent now?** **Yes for selecting and reporting evidence when used with the relevant subject Skill/specification.** It is not intended to establish the APU oracle by itself.

## Source hierarchy and physical-testing boundary

The combined Hardware + Verification workflow is reliable in principle: it directs expected behavior to NESdev-backed project research, calls for scoped traces/test ROMs, treats independent emulators as comparison evidence, preserves disagreements and separates PCM/filter comparisons. The local snapshot gap prevents complete source-led DMA review, but the Skills do not instruct agents to conceal that gap.

No Skill claims the engine has been implemented or verified. None treats Strict Target as a physical NES test. `docs/12` and `docs/11` reserve hardware/flash-cart tests for separately scoped hardware-compatible claims; physical testing is not required for this documentation audit or for the ordinary claim that software follows documented digital behavior.
