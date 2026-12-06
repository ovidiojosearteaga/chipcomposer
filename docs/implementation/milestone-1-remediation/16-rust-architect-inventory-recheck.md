# Milestone 1 Closure — Rust Architect Inventory Recheck

**Date:** 2026-12-06  
**Review mode:** Bounded, read-only recheck of the four corrections requested by
`11-rust-architect-implementation-review.md`  
**Status:** All four corrections are accurately reflected by inspection. This is
not Record A approval, QA certification, Milestone 1 acceptance, or Phase 0 exit.

## 1. Question and controlling status

Do the current Record A / Record B documents, domain-model wording, implementation,
and specified test reflect the four bounded corrections from review 11, without
reopening ODR-01–ODR-07?

ODR-01–ODR-07 in `00-owner-decisions.md` control. Record A remains pending
separate project-owner approval; Record B and independent QA are also pending.
This recheck does not reopen those decisions or expand the inventory scope.

## 2. Findings and evidence

1. **`TickIndex` is excluded from the Project JSON v2 symbol inventory.** In
   `12-project-json-v2-freeze-inventory.md` §2.3, the scalar row lists only
   types present in Project JSON and explicitly says `TickIndex` is not present
   in the Project JSON object graph and is excluded. Source inspection confirms
   `crates/nes-domain/src/ids.rs:40-43` defines it, while the repository's Rust
   source references it only at that definition and its re-export in
   `crates/nes-domain/src/lib.rs:45-48`. The note is explanatory exclusion,
   not an included schema symbol.

2. **The explicit-null `EffectOperand::None` input and canonical form agree
   across inventory, implementation, and test.** Inventory §2.5 states that
   `"none"` accepts a missing `value` or `"value": null` and canonical output
   omits `value`. `crates/nes-domain/src/pattern.rs:179-226` implements the
   custom wire deserializer; the `None` branch accepts the deserialized absence
   and rejects a non-null value. The focused case
   `crates/nes-domain/tests/walking_skeleton.rs:500-509`,
   `effect_operand_none_accepts_explicit_null_but_serializes_canonically_without_value`,
   parses `{"type":"none","value":null}` and asserts canonical
   `{"type":"none"}`.

3. **Diagnostic scope is described as in-process only in the domain model.**
   `docs/07-domain-model.md:469-492` labels the approved six-field core as an
   in-process representation only, states that the schema-version constant is
   not a serialized version field, and excludes Diagnostic Serde/wire
   compatibility and the other provisional areas. This matches ODR-03.

4. **Review provenance and pending gates are accurately stated.**
   `12-project-json-v2-freeze-inventory.md:8-14` identifies reports 09/10 as
   preceding the exact symbol inventory, attributes the bounded corrections to
   report 11, and says final inventory recheck and independent QA are pending.
   The header and owner-decision section keep Record A not frozen pending owner
   approval. `13-milestone-1-acceptance-preparation.md:124-135` separately
   records this recheck as pending and independent QA as pending; §7 keeps
   Milestone 1 owner sign-off separate.

## 3. Other symbol-level mismatch checked

No newly obvious symbol-level inventory mismatch tied to these corrections was
found. In particular, `TickIndex` is not an occurrence in the Project object
graph; its continued Rust definition/re-export does not add it to the wire
inventory. The `EffectOperand` entry's accepted input and canonical output
distinction matches the implementation and focused test. This is limited to the
specified corrections and is not a general inventory audit.

## 4. Risks, alternatives, and test implications

No concrete remaining objection was found in the bounded scope. Keeping
`TickIndex` named only in an explicit exclusion note clarifies rather than
freezes its standalone Serde form. The explicit-null behavior is now observable
in both documentation and a regression case while preserving canonical output.
The diagnostic wording and review attribution preserve the owner-approved
boundary and pending status.

No tests or QA commands were run, as instructed. The focused test was inspected
but not executed; no test result is asserted here. Independent QA remains
necessary under the owner-directed process.

## 5. Precise human decision needed

No new human decision is needed for these four corrections. The project owner
still must separately approve, reject, or defer the exact Record A inventory;
Record B acceptance remains a separate decision and must await its required
verification and independent QA. This review grants neither approval.
