# ChipComposer — Final Permissions Remediation and Closure

**Date:** 2026-12-04

**Final status:** CLOSED WITH ACCEPTED LIMITATIONS

## 1. Scope and purpose

This report records the final, narrowly scoped remediation of the permissions
implementation findings. It reconciles the APU hardware-table approval
wording, bounds Rust Architect research delegation, corrects the interpretation
of effective permission-rule counts, and records the accepted operational
limitations. It does not redesign permissions, repeat the broad permissions
audit, or begin the Milestone 1 audit.

## 2. Owner decisions applied and findings addressed

### A — APU output approval wording

No explicit formal approval of the hardware-table work was found in the
reviewed project records. The APU/Output profile now describes this role as
the **proposed** owner of the hardware-table implementation. Its body continues
to require reviewed evidence and approved contracts. This wording matches
`docs/14-agent-work-breakdown.md`, which calls the table implementation owner
proposed. No table or technical proposal was changed or approved.

### B — Rust Architect research delegation

The Rust Architect profile now allows delegation only for focused technical
research, read-only inspection, and evidence gathering directly relevant to
an assigned architectural review. It explicitly prohibits project-wide
coordination, implementation-owner assignment or reassignment, management of
other specialists' tasks, overriding the Orchestrator, and authority expansion
through delegation. The Orchestrator retains project-wide coordination, task
assignment, integration, and milestone management. This is consistent with
the Orchestrator profile and the advisory Rust Architect role in
`docs/14-agent-work-breakdown.md`; that work-breakdown document was not edited.

### C — Permissions and QA limitations accepted for this remediation

The shared permissions policy remains unchanged. The following limits are
explicitly accepted and documented; they are not treated as solved by this
remediation:

1. The project-wide wildcard allow can broaden effective permissions inherited
   by built-in agents as well as project agents.
2. Agent ownership and task-scope boundaries are primarily behavioral
   instructions, not filesystem-enforced restrictions.
3. QA's `edit: ask` rule does not prevent modifications made through shell
   commands.
4. QA independence is procedural, not a technical isolation guarantee.
5. Shell execution runs with the privileges available to the OpenCode process;
   this configuration is not an operating-system sandbox.
6. External-directory approval is an OpenCode permission prompt and does not
   establish process isolation.

The implementation report's characterization of QA independence as “both
technical and behavioral” is not treated as a technical-isolation claim here.
The `edit: ask` rule only governs the direct edit action; the procedural
independence instructions remain necessary because shell actions can modify
files.

No attempt was made to redesign or technically enforce these boundaries.

## 3. Effective permission-rule count reconciliation

The `57-rule shared core` statement in
`docs/review/agents-permissions/00-unified-permissions-report.md` is not
supported by the current effective configuration and is superseded here; the
historical report is preserved unchanged.

The count below is the number of ordered permission entries in the effective
arrays returned by the installed OpenCode CLI, not a count of unique
capabilities or behaviors:

- 5 OpenCode base entries;
- 64 entries in the project `opencode.jsonc` policy;
- 2 inherited browser-related deny entries;
- **71 effective entries for each of the nine non-QA ChipComposer agents**;
- **72 effective entries for QA**, which adds one agent-specific `edit: ask`
  entry.

Thus, the common base-plus-project portion is 69 entries (5 + 64); the final
effective non-QA arrays contain 71 after the two inherited entries. The
project configuration itself contains 64 authored entries. This count is
specific to the inspected `opencode v2.4.3` configuration and its current
effective policy.

## 4. Evidence reproduced versus evidence only reported

### Reproduced during this closure

The Orchestrator ran these non-destructive checks against the current
repository:

- `opencode --version` returned `opencode v2.4.3`.
- `opencode debug config` listed
  `/home/ovidio/Projects/chipcomposer/opencode.jsonc` as a loaded project
  configuration source.
- `grep -c '"action"' opencode.jsonc` returned `64`.
- `opencode debug agents` parsed the project definitions. A read-only summary
  of its returned JSON showed all ten ChipComposer agents: nine effective
  arrays of 71 entries and the QA array of 72 entries (with exactly one
  `edit: ask` entry).
- The configuration SHA-256 was
  `bbaa6ceda268167db4f16c527e0536de22f8e2766788992e36be36fe4e097628` at
  the initial inspection and matched during final validation. Since the
  configuration was untracked at task start, this comparison is against the
  recorded initial hash, not a Git-tracked baseline.
- `git diff --check` passed. A read-only check of this new report confirmed
  valid UTF-8, a final newline, and no carriage returns or trailing
  whitespace.
- Final `git status --short` showed the pre-existing modified profiles and
  pre-existing untracked permissions report/configuration, plus this new
  closure report. No Rust source, Cargo file, Skill, ADR, roadmap,
  specification, or Milestone 1 path was changed by this remediation; no files
  were staged.
- The complete tracked diff was reviewed. The eight other profile diffs were
  already present at the initial status and were not edited by this closure;
  the two profile edits here are limited to the approval/delegation wording
  described above.

These are configuration parsing, discovery, and count checks; they do not
reproduce the individual permission probes or archived runtime sessions.

### Independent QA checks

The focused QA verification independently confirmed:

- OpenCode v2.4.3 loaded the project configuration; the project policy has 64
  entries.
- `opencode debug agents` returned ten ChipComposer profiles, with nine
  effective arrays of 71 entries and QA at 72, including one `edit: ask`.
  The merged output showed the five base entries and two final inherited
  browser-related deny entries, and showed the project wildcard in built-in
  profiles.
- The recorded configuration hash still matches; Git reports no staged paths.
- `git diff --check` and the read-only UTF-8/newline/whitespace check passed.

QA did not replay the 370 permission probes or the three reported runtime
sessions. It noted that Git cannot reconstruct the precise incremental
content delta for the two target profiles because they were already modified
at task start; the initial status and recorded scoped edits identify the
pre-existing state and this remediation's intended hunks.

### Results recorded by the permissions implementation report only

`docs/review/agents-permissions/00-unified-permissions-report.md` records
37/37 local evaluator probes for each of ten agents (370 checks total) and
three representative runtime probes. Those are implementation-report results.
The underlying per-probe outputs and archived session transcripts are not
included in the reviewed repository records.

The earlier independent permissions acceptance report,
`docs/review/agents-final-audit/03-permissions-and-opencode-acceptance.md`,
predates this permissions implementation and explicitly says custom-profile
permissions were not tested. It therefore does not independently reproduce
the later 370 checks or the reported runtime sessions. This closure did not
replay those probes or sessions, and does not describe them as independently
verified.

## 5. Files changed by this remediation

- `.opencode/agents/chipcomposer-apu-output.md` — corrected the opening
  description to preserve proposed status.
- `.opencode/agents/chipcomposer-rust-architect.md` — bounded technical
  research delegation and clarified retained Orchestrator authority.
- `docs/review/agents-permissions-closure/00-final-remediation-report.md` —
  this closure record.

The shared `opencode.jsonc` permission configuration, other agent profiles,
`docs/14-agent-work-breakdown.md`, Skills, specifications, ADRs, roadmap,
Cargo files, Rust implementation, and Milestone 1 files were not changed by
this remediation.

At the start of this closure, Git already showed all ten
`.opencode/agents/chipcomposer-*.md` profiles as modified, with
`docs/review/agents-permissions/` and `opencode.jsonc` untracked. Those are
pre-existing working-tree changes and are not attributed to this remediation.
The closure modified only the APU/Output and Rust Architect profile wording
described above and created this report.

## 6. QA verification results

**PASS — focused remediation accepted.** `chipcomposer-qa-verification`
independently inspected the APU wording, Rust Architect delegation,
Orchestrator/work-breakdown consistency, accepted limitations, effective
permission counts, evidence labels, permissions configuration, Git path
scope, and the required non-destructive checks. It reported no defects and
made no file changes. It did not stage or commit files.

QA confirmed that the eight other profile diffs and the untracked
permissions/configuration files were present at initial status. It also
recorded the evidence limitation that Git cannot recover the precise
incremental content delta in the two target profile files because those
files were already modified before this remediation. No Rust tests, 370
permission probes, archived runtime sessions, interactive prompts, or
Milestone 1 audit were run as part of this focused review.

## 7. Final closure verdict

**CLOSED WITH ACCEPTED LIMITATIONS.** All requested profile and documentation
corrections passed focused independent QA. The owner-accepted operational
limitations remain documented. No security, sandboxing, or technical-isolation
claim is made.

## 8. Milestone 1 handoff

Permissions remediation is closed, and QA verification passed. The
permissions configuration did not change. No Rust implementation or
Milestone 1 files changed. The Milestone 1 audit was not started, modified, or
repeated. The repository is ready to resume the independent Milestone 1
audit.
