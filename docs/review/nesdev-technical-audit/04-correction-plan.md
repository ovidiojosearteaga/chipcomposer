# Correction Plan

This plan is advisory only. **No corrections have been applied.** Exact technical source evidence is in `00-source-inventory.md` and `01-apu-technical-findings.md`.

## 1. Critical corrections

**None identified.**

## 2. High-priority corrections

**None identified from the available local evidence.** The DMA evidence gap is important but does not establish a false hardware claim; it is classified Medium and should be resolved before claiming that detailed DMA behavior has been locally source-verified.

## 3. Medium-priority corrections

### NTA-01 — Restore detailed DMC DMA source coverage

- **Exact files:** Add/curate the missing source under `assets/nesdev/` in a future source-curation task; then update `docs/01-hardware-research.md` §8.1, `.opencode/skills/chipcomposer-nes-apu-hardware/references/hardware-source-map.md` DMC-DMA row, and affected citations in `docs/09-audio-engine-specification.md` §4.4, `docs/10-hardware-validation-specification.md` §5.6, and `docs/12-testing-strategy.md` §§2.2/4.
- **Problem:** `assets/nesdev/components/APU DMA - NESdev Wiki.html` is a no-text placeholder; the actual `DMA` page cited by the project was not downloaded. The local APU-DMC article provides only an overview and directs readers to that page.
- **Proposed change:** Obtain the detailed NESdev `DMA` page snapshot, record its immutable revision ID and relevant sections, and review normal 3/4-cycle stalls, exceptional 1–4-cycle cases, read/write halt eligibility, OAM-DMA arbitration and side-effecting-read conflicts against it. Preserve uncertainty and the APU-only-vs-game-schedule boundary. Do not change the project’s current claim solely from the incomplete local snapshot.
- **Evidence:** Local `APU DMC`, “Memory reader” says “DMC DMA halts the CPU for 1-4 cycles” and points to `DMA#DMC_DMA`; the expected local APU-DMA page states it has no text. Project `docs/01` §8.1 contains more detailed claims.
- **Mandatory before relying on Skills?** **Yes for detailed DMC DMA/arbitration implementation and source-backed cycle claims.** Not required for other APU topics.

### SK-01 — Make FamiStudio approval gates explicitly conjunctive

- **Exact file:** `.opencode/skills/chipcomposer-rust-architecture/SKILL.md`, “Technical baseline” (line 28 in the audited file) and its references section.
- **Problem:** “technical and/or human approval gates” admits a reading that one class of gate can substitute for the other. The later Skill warning and higher-level requirements require both. The Skill also lacks a direct `docs/11-export-specification.md` link.
- **Proposed change:** State that FamiStudio is investigation-only and that production adoption/integration/redistribution requires both (1) technical mapping, conformance, source/configuration/binary provenance and parity gates, and (2) completed human license/notice review and explicit owner approval of the source/binary distribution and notice plan. Link `docs/11`, `docs/13` and `docs/17`. Do not make a licensing determination.
- **Evidence:** No NESdev page can establish licensing. Project evidence is `AGENTS.md` §§B/K, `docs/11` §5.1, `docs/13` §2 and `docs/17` ADR-011. The issue is the same Medium F-01 recorded in `docs/review/skills-audit-revision-2/01-detailed-findings.md`.
- **Mandatory before relying on Skills?** **Yes narrowly** for a FamiStudio adoption, integration or redistribution decision. Existing `AGENTS.md` safeguards remain controlling for all work.

## 4. Low-priority corrections

### NTA-02 — Clarify pulse duty-3 terminology

- **Exact files:** `AGENTS.md` §E; optionally `.opencode/skills/chipcomposer-nes-apu-hardware/SKILL.md` “Common mistakes.” Keep `docs/01-hardware-research.md` §3.2 as the detailed source.
- **Problem:** The concise warning “not conventional 75%” could be read as denying the sequence’s six high states. The APU overview/basic primer label it 75%; the detailed channel page labels the same bit sequence “25% negated.”
- **Proposed change:** Say that the exact sequence is `10011111` (six of eight high states), the complement of the 25% sequence and commonly called inverted/negated 25%; do not model a second independent sequence.
- **Evidence:** Local `APU Pulse`, “Duty Cycle Sequences” and “Implementation details”; local APU overview “Pulse” and APU basics “Pulse wave channels”; project `docs/01` §3.2 already notes six high states.
- **Mandatory before relying on Skills?** No. Current detailed hardware research is correct and the Skill’s warning is not materially wrong.

### Source revision manifest — reproducibility improvement

- **Exact files:** Future update to `.opencode/skills/chipcomposer-nes-apu-hardware/references/hardware-source-map.md` and/or `docs/01-hardware-research.md`.
- **Problem:** Current project citations link to live NESdev pages and named sections but generally do not pin the local snapshot’s MediaWiki revision ID. Page snapshot revision IDs are present in the downloaded HTML.
- **Proposed change:** Add a controlled inventory mapping source URL, page title, `oldid`, local snapshot path and known exclusions. The current report records the IDs recovered during this audit. Do not imply that a revision pin proves the implementation.
- **Evidence:** `assets/nesdev/**/*.html` includes `wgCurRevisionId` or the “Retrieved from … oldid” footer; no reliable last-modified dates were present.
- **Mandatory before relying on Skills?** No; this improves archival reproducibility.

## 5. Optional future research

1. Obtain local snapshots of the detailed NESdev `DMA`, `CPU power-up state`, `CPU variants`, and `Cycle reference chart` pages cited by `docs/01` and the Hardware Skill source map. Review immutable revisions and preserve distinctions between documented fact, derivation and uncertainty.
2. If a hardware-accuracy claim requires corroboration, select versioned test-ROMs and independent emulator references under `docs/12` §4. Treat an emulator as differential evidence, not as the primary authority or proof by itself.
3. When implementation exists, compare hand-checked digital state/register traces before renderer PCM. Record software tests and physical hardware tests as separate scopes; no physical test is required to complete this documentation audit.
