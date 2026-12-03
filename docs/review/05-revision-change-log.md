# ChipComposer — AGENTS.md Controlled Revision Log

## Approval-status determination

The Cargo workspace is **not formally approved in the repository record**:

- `docs/06-system-architecture.md` labels the architecture “proposed.”
- `docs/17-architecture-decision-records.md` says its “Accepted” status means recommended by the blueprint for approval.
- `docs/13-development-roadmap.md` lists approval of the blueprint and ADRs as Phase 0 work.
- No Cargo workspace or separate owner-approval record exists.

Actual owner approval outside the repository is unknown. The conservative instruction is therefore to treat the eight-crate layout as proposed and not create or freeze it solely because it appears in the specifications. No spec or ADR status was changed.

## Audit recommendations

| Recommendation | Disposition | Rationale |
|---|---|---|
| F-01: Resolve the workspace approval contradiction | **ACCEPT — mandatory** | Changed `AGENTS.md` to identify the layout as proposed, state that approval is unrecorded, and require confirmation before creating or freezing crate boundaries. |
| F-03: Correct the repository-state note | **ACCEPT** | Reworded it to say no application source, Cargo workspace, or CI configuration was found, while acknowledging the existing docs, audits, README, asset, and AGENTS.md. |
| F-02: Reduce persistent-context duplication | **ACCEPT — targeted** | Condensed repeated hardware, RT, Rust, test, workflow, and driver details; retained safety-critical guardrails and links to the specifications. |
| Keep the source-of-truth index and core guardrails | **ACCEPT — unchanged** | These are useful, actionable project-wide instructions. |
| Put specialized procedures into Skills | **DEFER / not applied** | No project-local Skills exist, and the task forbids creating them. AGENTS.md does not require Skills. |
| Other recommendations | **None rejected** | No unrelated architecture or scope changes were introduced. |

## Changes made

### `AGENTS.md`

- Replaced the blanket “current project contract” wording with a status-aware source-of-truth rule. Proposed, provisional, and gated decisions are not treated as approvals.
- Replaced “approved Cargo workspace structure” with a conservative instruction to verify manifests and obtain confirmation before scaffolding or freezing crate boundaries.
- Updated the implementation-state note to reflect the actual documentation-only repository without implying that specifications are the only files.
- Shortened repeated hardware, real-time, Rust, test, workflow, driver, and completion guidance while retaining the mandatory project requirements and specification references.
- Preserved Rust-first development, Audio Core First, GUI separation, hardware uncertainty handling, strict RT rules, test-result reporting, scope control, and FamiStudio’s provisional status.

### `docs/review/05-revision-change-log.md`

- Added this requested traceability record.

No source, specifications, ADRs, existing audit reports, OpenCode configuration, Skills, or specialized agents were modified. The pre-existing `docs/review/10-specification-change-log.md` remains the record of specification corrections from the previous audit.

## Remaining decisions

- The owner must confirm whether to approve the proposed Cargo workspace before agents create or freeze it.
- The architecture specification/ADR status should be formally resolved through the project’s documented approval process; this revision deliberately does not change it.
- APU candidate, GUI framework, project/driver licensing, FamiStudio strict profile, platform targets, and other open questions remain as recorded in `docs/15-risks-and-open-questions.md`.

## Size comparison

| Measure | Before | Revised | Reduction |
|---|---:|---:|---:|
| Lines | 225 | 158 | 29.8% |
| Words | 2,236 | 1,765 | 21.1% |
| Bytes | 17,299 | 13,809 | 20.2% |
| Approximate tokens | 3,500–4,300 | 2,800–3,500 | Estimate only; no model tokenizer was run |

## Validation

- All `docs/...` references in `AGENTS.md` point to existing files.
- Workspace status wording matches the architecture spec, ADR preamble, roadmap, and current repository contents.
- Provisional choices remain explicitly provisional; no unsupported approval was added.
- Core Rust, architecture, hardware, RT, testing, scope, and export instructions remain.
- The root `AGENTS.md` location is supported by [official OpenCode instructions documentation](https://opencode.ai/docs/instructions/). Skills/agent guidance remains conditional; no project-local OpenCode config, Skill, or agent file was found.
- No code tests were run because this was a documentation-only change.

## Final status

**APPROVED WITH CONDITIONS.** `AGENTS.md` now prevents agents from assuming formal workspace approval and is shorter while retaining essential constraints. The workspace must remain unimplemented until owner approval is recorded.

