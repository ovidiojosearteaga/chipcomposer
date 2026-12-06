# Native Project and Preset Format

**Status:** Project JSON Schema v2 is the authorized freeze scope; the exact
symbol-level inventory is prepared for owner approval. It is not frozen until
the owner approves Record A.
**Recommended extension:** `.chipcomposer` for projects, `.chipinst` for instrument presets  
**Primary technologies:** Rust, Serde, JSON, ZIP container, SHA-256 asset hashes; TOML only for application configuration.

> **Implementation and scope note (2026-12-06):** the headless prototype writes
> native project format **v2**. Version 2 adds optional instrument
> `preset_metadata` and has a tested v1→v2 migration. Canonical v2 JSON always
> writes the field, using `null` for no preset provenance; current deserialization
> also accepts an omitted v2 value as `None`. The owner authorized a Project JSON
> v2-only freeze, separate from Rust API stability, package-store behavior,
> validation semantics, and runtime/compiler behavior. The exact inventory is
> awaiting Record A approval. The `.chipinst` preset package is implemented at
> preset format v1; its package/store guarantees are recorded separately.

The earlier planning draft used `.nesstudio`/`.nesinst`, `nes-studio-*` package identifiers, and the `strict_hardware` mode value. Those names were never implemented or released; the pre-implementation format-v1 names are `.chipcomposer`/`.chipinst`, `chipcomposer-*`, and `strict_target`. If prototype data using the former draft names exists, it must be explicitly identified and migrated before any applicable format contract is frozen; no shipped-file compatibility is implied.

## 1. Requirements and decision

The format must preserve the complete composition, imported source audio, deterministic DPCM conversion settings/results, hardware/driver choices, and forward-compatible extension data. It must be inspectable, diffable where practical, safe to load, and independently versioned from application releases.

A **single ZIP package containing human-readable JSON and binary assets** is recommended over one giant JSON/base64 file or an opaque binary-only document.

| Alternative | Advantages | Disadvantages | Decision |
|---|---|---|---|
| One JSON file, embedded base64 audio | Simple, readable, one file | ~33% audio expansion, huge diffs, expensive full-string parsing | Reject for projects |
| Directory with `project.json` + assets | Easy inspection and incremental asset writes | Easy to move incompletely; less convenient for users | Support as optional authoring/debug form later |
| Single ZIP with JSON + assets | Portable one file, readable metadata, binary-efficient assets | Requires path/security limits and atomic whole-package save | **Select** |
| TOML document | Friendly hand editing | Nested event data cumbersome; no binary advantage | App settings only |
| Postcard/bincode only | Compact/fast | Fragile schema evolution, poor inspection, weak human debugging | Optional internal caches, not source of truth |
| `rkyv`/zero-copy archive | Fast memory-mapped access | Architecture/version/validation complexity, unsafe scrutiny | Not v1 project format |

ZIP is a container, not a compatibility promise. No application code, executable driver, or arbitrary scripts are loaded from a project.

## 2. Package layout

```text
example.chipcomposer  (ZIP)
├── manifest.json
├── project.json
├── assets/
│   ├── samples/
│   │   ├── <sample-id>/source<original-extension>  (normally .wav; raw .dmc is also permitted)
│   │   ├── <sample-id>/ntsc.dmc        (region-specific converted variant)
│   │   ├── <sample-id>/pal.dmc         (required only when that region is used/exported)
│   │   └── <sample-id>/analysis.json   (optional derived cache)
│   └── presets/                 (optional embedded shared preset metadata)
└── checksums.sha256
```

- Paths are portable UTF-8 relative POSIX paths, independent of original absolute paths.
- The source asset is preserved byte-for-byte (normally WAV; an imported raw `.dmc` uses its original extension/format metadata). Every required region-specific converted DMC variant is included so playback does not depend on encoder version changes or reuse the wrong region's rate conversion.
- Analysis data is disposable and never required to reconstruct musical meaning.
- All required assets are listed in `project.json` and covered by SHA-256. Archive-level checksums are not a substitute for content hashes.
- Canonical archive determinism is desirable but secondary: reproducibility is defined by content and semantic hashes, not compressed ZIP bytes, timestamps, or compression-library versions.

## 3. Manifest

```json
{
  "format": "chipcomposer-project",
  "format_version": 2,
  "minimum_reader_version": 2,
  "created_by": "ChipComposer 0.1.0",
  "project_file": "project.json",
  "extensions": []
}
```

These are pre-release format identifiers. The superseded `nes-studio-project`/`.nesstudio` and `nes-studio-instrument`/`.nesinst` names in the earlier planning draft were never released; see the migration note above.

- `format` rejects unrelated ZIP/JSON files.
- `format_version` is an integer schema generation. Breaking structural/semantic changes increment it.
- `minimum_reader_version` is the oldest reader schema that can safely interpret the package. A reader with schema version `R` accepts only when `minimum_reader_version <= R`; otherwise it reports an upgrade requirement before parsing the musical document.
- `created_by` is diagnostic metadata and never selects runtime semantics.
- A future reader may support an explicitly declared compatible path when
  `format_version > R` but `minimum_reader_version <= R`; that path must reject
  unknown core fields and must not silently drop data on resave. **No such
  forward-compatible path is implemented by the current v2 reader:** any
  `format_version > 2` is rejected (`FutureVersion`, or `UpgradeRequired` when
  `minimum_reader_version > 2`). Adding a compatible path requires a separately
  reviewed compatibility rule and fixture.

## 4. `project.json`

The top level contains `Project` from [Domain Model](07-domain-model.md), with stable names and explicit enum tags:

```json
{
  "id": 1,
  "metadata": { "title": "Example", "revision": 42 },
  "hardware": { "model": "rp2a03", "accuracy": "documented_digital" },
  "songs": [],
  "patterns": [],
  "instruments": [],
  "samples": [],
  "export": { "driver": { "id": "famistudio-sound-engine", "version": "4.5.4+07b8c22c6c84e568ee405301737056fd53998ca5" } },
  "validation": { "mode": "strict_target", "suppressions": [] },
  "extensions": {},
  "next_id": 100
}
```

Illustrative tagged values:

```json
{ "channel": "pulse1", "note": { "value": { "type": "chromatic", "midi": 60 }, "articulation": "normal" } }
{ "type": "noise", "period": 11 }
{ "type": "driver_sequence" }
```

Version 2 instrument metadata is always present in canonical JSON:

```json
"preset_metadata": null
```

or, when imported from a preset:

```json
"preset_metadata": {
  "author": "Example",
  "description": "Lead preset",
  "created_with": "ChipComposer 0.1.0"
}
```

`hardware.region` is derived from `hardware.model` (`rp2a03` = NTSC, `rp2a07` = PAL) and is not serialized as a second potentially contradictory value.

### Serde policy

- Use `#[serde(tag = "type")]` or externally explicit tagged forms consistently; do not mix conventions arbitrarily.
- Use string names for channels, regions, effect IDs, and enum variants.
- Required structural fields have no defaults. Defaults are permitted only for optional fields explicitly known to the reader's supported schema.
- Unknown core fields produce a load error. Forward-compatible third-party data belongs in `extensions`. Consequently, every new core field increments `format_version` and sets `minimum_reader_version` to at least the version that understands it; old readers reject it by version before unknown-field parsing.
- This strict rule applies to nested object fields and to payload fields for
  tagged enum variants, including unit variants. The implementation uses strict
  deserialization for these forms; tests cover known forms, unknown nested
  fields, and package-load rejection. Unknown keys inside the explicit
  `extensions` maps remain opaque and are preserved.
- Numeric range checks occur after deserialization through validated constructors. Serde accepting a `u8` does not make every value valid.
- No floating-point values are required for canonical music timing. Display-only BPM can be derived; any future decimal uses a versioned string/fixed-point representation.

## 5. Versioning and migration

### Version classes

1. **Breaking:** changed entity semantics, removed/renamed required fields, changed effect timing or sample encoding interpretation. Increment `format_version`, set `minimum_reader_version` to the introducing reader version, and provide a deterministic migration from older files where possible.
2. **Additive core field:** even an optional field increments `format_version` and sets `minimum_reader_version` to the introducing reader version because unknown core fields are rejected. This prevents silent data loss. Additive namespaced `extensions` values may leave both versions unchanged when built-in playback semantics are unaffected. A package-only additive manifest field can leave `minimum_reader_version` older only through an explicit compatibility ADR and golden old-reader test.
3. **Application-only:** UI/device/workspace changes do not change project format.

### Project format v1 → v2

- v1 is the first implemented project schema.
- v2 adds the canonical nullable `Instrument.preset_metadata` field. Canonical
  v2 JSON always serializes it, using `null` when absent.
- A v1 document loads through a deterministic migration that inserts
  `preset_metadata: null` for every instrument. IDs, assets, and extension data
  are preserved. Saving then writes v2.
- A v1 reader rejects v2 files by `minimum_reader_version` before unknown-field
  parsing. A v2 reader accepts v1 through the migration.

**Historical v1 golden evidence (owner decision D-15, 2026-12-04):** the
repository retains the genuine historical all-entity v1 fixture recovered from
commit `d610a9b` and a canonical v2 result produced by the checked-in migration
and `ProjectStore` save path. The golden test verifies the migration report,
ID/asset/extension preservation, and deterministic resave. It does **not**
rewrite historical effect operands to satisfy the current provisional effect
registry, and it does not claim that every historical v1 effect is semantically
valid under current effect semantics. That semantic gap is a documented
compatibility limitation; future normalization requires its own specification,
mappings, tests, and architecture review.

The migration changes no historical effect IDs or operands: it adds
`preset_metadata: null` only where absent.

**Accepted historical v1 limitation (owner decision ODR-06, 2026-12-06):**
structural migration/load may succeed without guaranteeing that every historical
effect is executable by the current Composer implementation. The genuine
all-entity fixture passes structural integrity, but the current provisional
effect registry reports `EFFECT-OPERAND`; `DomainSession::new` then returns that
integrity diagnostic, including in Composer mode. The original effect content
remains present and identifiable. The migration report does not promise effect
execution, and successful package load does not imply editable-session
construction. Semantic incompatibility is reported at effect validation/session
initialization, not in the migration report or structural load warnings. No
silent data loss, normalization, or validation bypass is allowed. Any future
semantic compatibility path requires a separate specification and approval.

### Migration pipeline

```text
bytes → ZIP/path/security checks → manifest/version check → parse old schema
     → sequential migrate vN→vN+1 → validate current schema/references/assets
     → return Project + migration report → user saves explicitly to upgrade
```

- Migrations are pure Rust functions with golden before/after fixtures.
- Loading a migrated project does not overwrite the original until Save/Save As.
- Each migration preserves IDs or writes an explicit ID map used by diagnostics.
- Unsupported future versions produce a future-version error. Optional read-only lossy inspection is for diagnostics only and cannot be exported to any target or silently resaved until the source is migrated to a fully supported schema; schema/integrity errors block every export policy.
- A failed migration leaves the current session untouched.

## 6. Backward compatibility and extensions

`extensions` is a map keyed by namespaced identifiers (for example `org.example.my_tool`). Values are JSON with a size/depth limit. ChipComposer preserves extension values on load/save even when it does not interpret them, except when a user explicitly removes the extension or a documented destructive migration makes preservation impossible.

Built-in behavior must not depend on an unknown extension. Strict export reports unsupported extensions only if they claim to affect playback through a declared capability. This prevents arbitrary metadata from blocking export unnecessarily. Preset packages use the separate optional `extensions.json` entry described in §10; the project and preset extension containers are distinct.

## 7. Asset integrity and conversion reproducibility

`checksums.sha256` contains sorted relative paths and lowercase SHA-256 digests. The loader verifies required asset hashes before compiling or exporting. A missing/corrupt derived cache can be regenerated; missing source or converted sample bytes is an error unless the user explicitly chooses a documented reconversion recovery.

DPCM output identity is:

```text
SHA-256(source bytes)
+ conversion.region (NTSC/PAL rate table)
+ normalized conversion settings
+ resampler implementation/version
+ DPCM encoder implementation/version
→ expected converted byte hash
```

The package stores both the expected hash and actual converted bytes. If the current encoder differs, the old bytes remain authoritative for that project until the user reconverts. This avoids unexpected composition changes after application upgrades.

## 8. Security and resource limits

A project is untrusted input. Before extraction or allocation, validate:

- total declared uncompressed size and per-entry limits;
- entry count, JSON depth/string lengths, song/pattern/event counts;
- compression ratio to mitigate ZIP bombs;
- no absolute paths, `..`, drive prefixes, symlinks, backslash confusion, or duplicate/case-colliding paths;
- asset paths exactly match normalized project references;
- sample lengths and CPU placements fit hardware/driver limits;
- no unexpected executable entries are run or installed.

Limits are software resource protections and must be configurable only within safe ceilings. Stream assets to temporary storage when practical; do not trust ZIP declared sizes blindly.

## 9. Save, autosave, and recovery

1. Serialize and validate a complete candidate snapshot on a background thread.
2. Write package to a temporary sibling path with stable relative asset names.
3. Flush file data and close successfully; use OS-appropriate atomic replacement and directory flushing where supported.
4. Preserve previous file as `.bak` according to user preference; failure leaves it intact.
5. Update “saved revision” only after replacement succeeds.

Autosave writes `<project>.recovery/<generation>.chipcomposer` or a managed recovery directory, never the user's primary file. Recovery includes base project revision, timestamp, format version, and content hash. Save cancellation does not expose a partial target.

Large source assets make every full-package save potentially expensive. Phase 1 should benchmark whole-package writes. If unacceptable, a future content-addressed package/update strategy may be introduced without changing logical JSON semantics; atomicity takes priority over incremental optimization.

## 10. Instrument preset package (`.chipinst`)

A preset contains:

```text
manifest.json       # format "chipcomposer-instrument", format/minimum-reader versions
instrument.json    # name, tags, channel, preset metadata, parameters + sequences
extensions.json    # optional opaque namespaced extension map
assets/...          # required DMC source/converted data if self-contained
checksums.sha256
```

Preset manifest v1:

```json
{
  "format": "chipcomposer-instrument",
  "format_version": 1,
  "minimum_reader_version": 1,
  "created_by": "ChipComposer 0.1.0",
  "instrument_file": "instrument.json",
  "extensions": []
}
```

Preset format v1 is the first preset schema. There is no historical preset
migration; older or future preset versions are rejected until a real migration
with golden fixtures exists. Preset sample reference hashes are serialized as
lowercase SHA-256 hex strings in JSON and decoded to 32-byte values in memory.

**Opaque preset extensions (owner decision OD-11, 2026-12-04):** an optional
`extensions.json` entry carries a namespaced map of opaque third-party values.
It is not embedded in `instrument.json`, so the preset document schema is
unchanged. The manifest `extensions` names mirror the map keys. A package with
no `extensions.json` loads with an empty map; a supported load/save round-trip
preserves the entry and its checksum. If the manifest declares extension names,
the entry is required and its key set must match those names; a names-only or
mismatched package is rejected rather than silently normalized. An older reader
that predates this entry may not preserve it on resave; current reader/writer
round-trips are the supported guarantee. Import does not automatically merge
preset extensions into the project instrument; when they are present, the import
result reports `PRESET-EXTENSIONS-NOT-IMPORTED`. This keeps the current
limitation explicit until a reserved import-namespace policy exists. Direct
Serde serialization of `PresetPackage` is not a lossless persistence path
because `extensions` is Serde-skipped; the supported preservation guarantee is
the package/store round-trip.

A pulse/triangle/noise preset may be JSON-only inside its package. A DMC preset must either embed referenced sample assets or explicitly declare an unresolved external reference; strict import requires resolving it. Preset import allocates new project-local IDs while preserving names/tags and reports collisions. Import also remaps embedded asset paths under `assets/samples/<new-id>/` so a preset from another project cannot collide with an existing asset path.

## 11. Application settings

Application settings use a small versioned TOML file in the OS configuration directory:

- theme, font/density, workspace layout, shortcuts;
- recent projects with portable user-controlled paths;
- preferred audio/MIDI device names and buffer settings;
- export destination preferences.

Device names are hints, not stable hardware IDs. Missing devices do not invalidate a project. Project musical/hardware settings never move into TOML application settings.

## 12. Interchange formats are not native persistence

- NSF contains compiled driver/music data, not editable arrangement/source assets.
- MIDI omits most hardware semantics and is lossy.
- Game-data binary is driver/version/layout-specific.
- DMC `.dmc` contains sample bytes only.
- WAV is rendered audio only.

`.chipcomposer` is the native persistence format intended to preserve the full
Project document and required assets. This data-preservation guarantee does not
mean that every migrated historical effect is executable by the current
Composer implementation or that every structurally migrated file can initialize
a `DomainSession`; see §5 for the accepted v1 limitation.

## 13. Required format tests

- Golden current-format (v2) package round-trip with every entity/effect/instrument kind.
- Every migration fixture, including v1→v2, unknown future version and interrupted migration.
- Asset corruption, missing asset, duplicate path, ZIP bomb, traversal, oversized counts.
- Canonical equality after load/save/load and undo across save.
- Source/converted audio byte identity and encoder-version upgrade behavior.
- Atomic-save failure injection and recovery from a partially written temporary file.
- Extension preservation and strict-export treatment.
- Preset name/tags/channel/metadata round-trip, self-contained and unresolved DMC assets, and project-local instrument/sample ID remapping on import.
