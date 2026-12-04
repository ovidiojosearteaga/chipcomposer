# Phase 1E — Freeze Remediation

**Date:** 2026-12-03
**Scope:** Implement the actionable Phase 1D freeze blockers without granting a
freeze or deciding owner-governance questions.
**Status:** **Remediation complete for implementable items. Freeze NOT granted.**
Owner decisions and approval gates listed in §5 remain open.

## 1. What changed

### 1.1 Canonical v2 instrument metadata

- `Instrument.preset_metadata` is now always serialized in canonical v2 JSON;
  `null` means no preset provenance. This removes the absent-versus-null
  ambiguity recorded in Phase 1D.
- The v1→v2 migration still inserts the explicit `null` default.
- The golden fixture was regenerated for the canonical form.

### 1.2 Public growth policy

Added `#[non_exhaustive]` to public enums/structs expected to grow:

- `DomainCommand`, `InstrumentChange`, `EntityRef`, `ChangeSet`;
- `ProjectLocation`, `SuppressionScope`;
- `PresetSampleAsset`;
- `EffectOperandKind`, `EffectTiming`;
- `ProjectLoadError`, `ProjectSaveError`.

`docs/16-api-contracts.md` now records that consumers must use wildcard matching
for these types.

### 1.3 Effect validation integrated into transactions

- `DomainSession` owns an `EffectRegistry`.
- `DomainSession::new`/`with_history_limit` use the provisional built-in
  registry; `with_effect_registry`/`with_effect_registry_and_history_limit` allow
  injection.
- Every transaction now runs registry operand/channel validation in addition to
  structural integrity and driver capability. Registry errors reject in both
  modes; unknown effects remain warnings.
- Added `validate_project_with_effects(project, driver, registry)` for consumers
  that need integrity + driver + effect validation in one pass.
- `EffectTiming` is documented as structural validation/display metadata, not an
  engine execution descriptor.

### 1.4 Preset asset-path remapping

- Preset import now remaps embedded source/converted assets under
  `assets/samples/<new-id>/...`.
- `PresetImportResult` now includes `asset_path_map` so callers can copy asset
  bytes into the project store.
- Added a regression test where a preset reuses an existing project's asset
  paths; import succeeds with new paths and a valid project.

### 1.5 Format resource limits

- Package JSON now enforces:
  - maximum nesting depth (64);
  - maximum JSON string/key size (16 MiB);
  - existing ZIP entry/size/compression/path limits.
- Project validation now enforces provisional resource ceilings:
  - 256 songs, 4096 sections/song, 4096 patterns, 1024 instruments, 1024 samples;
  - 1,000,000 total declared pattern rows.
- Preset validation now enforces the project sample-count ceiling.
- Save and load both reject over-limit JSON; load-side tests craft an
  over-deep document inside a valid package.

### 1.6 Evidence and tests

- Added a generated valid-project property round-trip test covering song,
  section, pattern, instrument, sample, note, effect, and timing variation.
- Added duplicate-entry guard coverage and a crafted symlink-entry load test.
- Added stale-temporary-file / failed-save tests proving the previous published
  target remains loadable.
- Added preset path-traversal and oversized-sample-list tests.
- Added package JSON depth/string-limit unit tests.
- Added a project resource-limit test.

### 1.7 CI and dependency gate

- Added `.github/workflows/ci.yml`:
  - format, Clippy, test, build, docs;
  - `cargo-deny` check.
- Added a provisional `deny.toml` with advisory/license/ban/source checks.
- Added an explicit version to the internal `nes-hardware` workspace dependency
  so the wildcard ban passes for workspace path dependencies.
- Ran `cargo deny check` locally: **advisories ok, bans ok, licenses ok,
  sources ok**.

### 1.8 Documentation reconciliation

- `docs/07-domain-model.md`: v2 `preset_metadata`, `PresetMetadata`, expanded
  command deltas, public-field policy, export-configuration status, effect-timing
  ownership.
- `docs/08-project-format.md`: v2 manifest/example, canonical null rule,
  v1→v2 migration, preset v1 manifest/no-migration policy, hash encoding,
  preset asset-path remapping.
- `docs/16-api-contracts.md`: `LoadedPreset`, `PresetMetadata`,
  `asset_path_map`, `validate_project_with_effects`, non-exhaustive growth
  policy, codec visibility, effect-timing ownership, and ChipComposer export
  source names.
- `docs/06-system-architecture.md`: effect-timing structural-metadata note.

## 2. Files changed

Source:

- `crates/nes-domain/src/package.rs`
- `crates/nes-domain/src/codec.rs`
- `crates/nes-domain/src/command.rs`
- `crates/nes-domain/src/effect.rs`
- `crates/nes-domain/src/instrument.rs`
- `crates/nes-domain/src/lib.rs`
- `crates/nes-domain/src/preset.rs`
- `crates/nes-domain/src/preset_codec.rs`
- `crates/nes-domain/src/session.rs`
- `crates/nes-domain/src/validation.rs`
- `Cargo.toml`
- `deny.toml`
- `.github/workflows/ci.yml`

Tests/fixtures:

- `crates/nes-domain/tests/store.rs`
- `crates/nes-domain/tests/preset.rs`
- `crates/nes-domain/tests/session.rs`
- `crates/nes-domain/tests/walking_skeleton.rs`
- `crates/nes-domain/tests/property_roundtrip.rs` (new)
- `crates/nes-domain/tests/fixtures/all_entities_v2.json` (regenerated)

Documentation:

- `README.md`
- `docs/06-system-architecture.md`
- `docs/07-domain-model.md`
- `docs/08-project-format.md`
- `docs/16-api-contracts.md`
- `docs/implementation/README.md`
- `docs/implementation/phase-1e-freeze-remediation.md` (this report)

## 3. Verification

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **131 passed, 0 failed, 1 ignored** (golden regeneration helper). |
| `cargo build --workspace --locked` | Passed. |
| `cargo doc --workspace --no-deps --locked` | Passed. |
| `cargo deny check` | Passed: advisories, bans, licenses, sources all ok. |

CI was added but not executed on GitHub from this environment. The local
`cargo deny` run used cargo-deny 0.22.3.

## 4. Freeze status after remediation

Not frozen. The remaining blockers are decisions/approval gates, not the
implementable remediation items:

- governance conflict between the recorded “do not freeze” decision and the
  Phase 1 acceptance criterion;
- Phase 0 sequencing and formal exit approval;
- full `Diagnostic` schema versus a versioned minimal envelope;
- complete `DriverProfile` content (ABI, source/binary hashes, DMC layout,
  cycle budgets, seek/loop semantics);
- `ExportConfiguration` completeness versus an explicit future version plan;
- public `ProjectCodec`/`PresetCodec` visibility;
- `ProjectSession` trait extras (`can_undo`, `can_redo`, preset import) and
  command/change contract freeze;
- project-owner license decision, final third-party notice plan, and CI
  enforcement;
- residual fuzzing and full crash-durability evidence beyond the added tests.

## 5. Required owner decisions still open

These are unchanged from the Phase 1D review and cannot be approved by an agent:

1. Freeze scope and authorization.
2. Resolution of the governance/Phase 0 sequencing conflict.
3. Diagnostic schema freeze timing/shape.
4. Driver/effect content freeze versus type-shape-only freeze.
5. Export configuration plan for v2 versus a future format version.
6. Codec visibility and `ProjectSession` trait surface.
7. Project license and dependency/notice approval.
8. Residual security/fuzz acceptance.

## 6. Conclusion

Phase 1E closes the actionable Phase 1D remediation list. The implementation is
materially closer to a scoped freeze, but **no freeze is granted**. The next
review must be an owner/decision review, not another implementation pass, unless
the owner explicitly expands scope.
