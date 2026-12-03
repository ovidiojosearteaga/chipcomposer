# ChipComposer `AGENTS.md` — Final Assessment

## Decision

**REVISION REQUIRED**

The document is a strong project-specific instruction foundation and is compatible with OpenCode’s root `AGENTS.md` convention. One high-severity status contradiction should be corrected before agents use it to create the workspace. The remaining issues are non-blocking clarity and token-efficiency improvements.

## Explicit answers

1. **Does AGENTS.md accurately represent ChipComposer?**  
   Mostly. The project purpose, Rust requirement, hardware scope, three-component split, and implementation status are represented well. The “specifications only” statement is stale; no source or workspace exists, but supporting documents, an asset, and AGENTS.md itself are present.

2. **Are all mandatory architectural constraints present?**  
   Yes. Rust-primary, Audio Core First, domain/core GUI independence, no duplicated GUI emulation, callback safety, explicit API/contracts, and the separate 6502 runtime are present.

3. **Are the NES hardware instructions accurate?**  
   Yes at the intended summary level. Duty 3, triangle volume behavior, DMC details, region differences, and uncertainty are characterized consistently with the hardware specification. AGENTS.md appropriately defers detailed behavior to NESdev-backed documentation.

4. **Are real-time audio constraints sufficient?**  
   Yes as permanent guardrails: no blocking, allocation, I/O, GUI work, or unbounded processing; bounded queues, preallocation, off-RT reclamation, and device recovery are covered.

5. **Are Rust development rules appropriate?**  
   Yes. They align with the specifications on ownership, typed errors, unsafe review, dependencies, and workspace boundaries. Some generic standards can be shortened.

6. **Are testing requirements adequate?**  
   Yes. The file requires relevant tests, performance checks where appropriate, and explicit reporting of passed, failed, and skipped tests. Detailed test matrices remain in `docs/12-testing-strategy.md`.

7. **Are provisional decisions correctly identified?**  
   Mostly. TetaNES, GUI toolkit, FamiStudio, and product decisions are marked provisional. However, the Cargo workspace is labeled “approved” while its architecture document is proposed and the ADR preamble defines “Accepted” as recommended for approval. This is F-01.

8. **Is the document compatible with OpenCode conventions?**  
   Yes. OpenCode V2’s official documentation recognizes root `AGENTS.md` as persistent project instructions. Its guidance on Skills and agent files is conditional and does not assume those files exist. No project-local OpenCode config, Skill, or agent file was found.

9. **Is the document sufficiently concise?**  
   It is usable, but not optimally token-efficient. At 225 lines/2,236 words, multiple sections repeat detailed specifications. A moderate reduction is recommended; critical guardrails should remain.

10. **Is AGENTS.md ready for use by development agents?**  
    **Not yet as an implementation authority.** It is useful for exploration, planning, and contract-aware work, but F-01 should be corrected before agents create or freeze crates based on an unapproved proposal.

## Open contradictions and remaining decisions

- **F-01:** “Approved Cargo workspace structure” conflicts with `docs/06-system-architecture.md`’s proposed status and the qualification in `docs/17-architecture-decision-records.md`. Resolve approval language, not the architecture itself.
- FamiStudio, APU implementation, GUI framework, project/license choices, platform matrix, performance targets, and hardware gates remain provisional as explicitly recorded in the specifications. `AGENTS.md` correctly warns agents not to finalize them.

## OpenCode references

- [Official OpenCode instructions documentation](https://opencode.ai/docs/instructions/) — root/nested `AGENTS.md` discovery and instruction precedence.
- [Official OpenCode Skills documentation](https://opencode.ai/docs/skills/) — project Skill discovery and conditional use.
- [Official OpenCode Agents documentation](https://opencode.ai/docs/agents/) — agent files, modes, and responsibilities.

No code, specifications, `AGENTS.md`, configuration, or Skills were modified by this audit. The only additions are the five review documents in `docs/review/agents-md-audit/`.
