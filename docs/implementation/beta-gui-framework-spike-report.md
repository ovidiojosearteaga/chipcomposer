# BETA-01 — GUI Framework Evaluation and Internal Editor Prototype Report

**Status:** Internal-only prototype executed under explicit project-owner
authorization dated 2026-12-26. Not a framework adoption decision, not Phase 0
exit, not milestone acceptance evidence, and not an audio/APU claim.
**Scope executed:** BETA-01 framework spike plus the explicitly authorized
mock-backed first editor slice (supported Music Domain commands and native
Project JSON v2 open/save).

## 1. Claim boundaries and unchanged formal status

- **M1:** accepted and closed within its recorded scope; unchanged.
- **M2:** **BLOCKED** and not accepted. The exact DMC comparator still reports
  115 visible mismatch records; no M2 criteria, evidence, fixtures, or status
  were edited by this work.
- **Phase 0:** **NOT EXITED**.
- **ADR-004:** remains **Provisional**. This report evaluates and uses a
  candidate tier; it does not select or adopt a framework.
- **ADR-006:** remains **Provisional**; no production APU selection is implied.
- **M3:** not started or extended. The GUI crate does not depend on
  `nes-engine`, `nes-apu`, or `nes-audio-output` and does not compile, render,
  or play audio.
- **Distribution:** internal-only. The project license remains undecided and
  the GUI candidate's new transitive licenses have **not** been approved.
- **Excluded as required:** audible playback, MIDI, musical export, New
  Project, engine/DMC/comparator changes, external distribution, and production
  driver/APU claims. No commit, stage, or push was performed.

This work establishes only: tested canonical project edits through the
implemented command subset, candidate open/save behavior, and a demonstrable
graphical tracker workflow. It does not establish composition correctness,
sound quality, hardware conformance, cross-platform accessibility, or general
Rust API stability.

## 2. Framework and dependency evaluation

### 2.1 Candidate evaluated in code

The implementation used the compatible `egui`/`eframe` candidate tier actually
available at execution time:

| Crate | Exact version | Declared license |
|---|---|---|
| `eframe` | 0.38.1 | MIT OR Apache-2.0 |
| `egui` | 0.38.1 | MIT OR Apache-2.0 |
| `egui_dock` | 0.23.0 (`serde` feature) | MIT |
| `egui_kittest` (dev-only) | 0.38.1 | MIT OR Apache-2.0 |
| `kittest` (transitive dev) | 0.5.0 | MIT OR Apache-2.0 |
| `accesskit` | 0.25.2 | MIT OR Apache-2.0 |
| `accesskit_winit` / `accesskit_unix` | 0.34.3 / 0.24.2 | MIT OR Apache-2.0 |

`eframe` features were restricted to `accesskit`, `default_fonts`, `glow`,
`wayland`, and `x11` (default features disabled); `system_fonts`, `clipboard`,
`links`, `persistence`, and `wgpu` were not enabled. `eframe` re-exports `egui`,
so no separate direct `egui` dependency was added. `egui_dock` supplies
tabbed/split docking with JSON serialization; `egui_kittest` supplies
AccessKit-backed UI tests without an audio device.

**Research-snapshot deviation:** `docs/18-rust-technology-stack.md` named
`egui 0.37` + `egui_dock 0.22`; that exact tier was not available in the
current registry/ROOT lock resolution. This execution evaluated the current
compatible 0.38.1 / 0.23.0 tier instead and records the difference rather than
implying approval of either pin.

### 2.2 Licensing, native, and supply-chain findings

- License review is **not complete**. `cargo deny check` failed:
  - `epaint_default_fonts 0.38.1` is
    `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0`; `OFL-1.1` and
    `Ubuntu-font-1.0` are not in `deny.toml`'s allow list. This crate is pulled
    by `egui/default_fonts` and is used for the embedded default UI fonts.
  - `libloading 0.8.9` is `ISC`, also not in the allow list; it is pulled by
    the Wayland/Glutin/native-loader path (`wayland-sys`/`dlib`/`xkbcommon-dl`).
  - `cargo deny` also reports pre-existing advisories/yanked warnings for
    `serde` 1.0.229 / `serde_json` 1.0.154, which were already in the baseline
    `HEAD` lockfile before this work: RUSTSEC-2026-0649, RUSTSEC-2026-0650,
    RUSTSEC-2026-0659 plus yanked-crate warnings. They were not introduced or
    suppressed by this work.
  - Summary: `advisories FAILED, bans ok, licenses FAILED, sources ok`.
- No `deny.toml` change was made; adding licenses or accepting terms is an
  owner/licensing decision, not a GUI task decision.
- Native/runtime dependencies observed in the tree: `winit 0.30.13`,
  `glow 0.17.0`, `glutin 0.32.3`, X11 (`x11rb 0.13.2`) and Wayland
  (`wayland-client 0.31.15`, `smithay-client-toolkit`), and AccessKit Unix
  AT-SPI/ZBus support. The host had X11, Wayland, GL/EGL, and Rust headers
  available; the workspace builds successfully on this Arch Linux host.
- `egui_kittest` has no audio/MIDI/native-device requirement and ran without a
  display or audio device.
- Cargo resolved 260 new transitive package names (including platform-specific
  duplicates) into `Cargo.lock`; no existing locked version was upgraded.
  `Cargo.lock` was generated, not hand-edited.

### 2.3 Comparison with the other named candidates

Iced 0.14.0 and Slint 1.19.1 were checked from crate metadata/repository
research only; neither was built or substituted for the candidate:

| Criterion | egui/eframe 0.38.1 + egui_dock 0.23.0 | Iced 0.14.0 | Slint 1.19.1 |
|---|---|---|---|
| Dense custom tracker canvas | `Painter`/custom cells; virtualization demonstrated | Strong `canvas::Program`; more widget plumbing | Possible via wgpu/custom paths; declarative-object density concern |
| Docking/layout persistence | `egui_dock` tabs/splits/in-window windows; JSON cache works after rect normalization | `PaneGrid`-style splits need app work | No comparably mature general dock in checked research |
| Accessibility | AccessKit nodes + `egui_kittest`; custom cells need explicit semantics; **dock splitters are unnamed in 0.23.0** | No shipped AccessKit integration found in checked research | Strong declarative properties but custom work remains |
| Physical/logical keys | `Event::Key` exposes both `key` and `physical_key`; router verified both | Rich logical/physical data | Logical key bindings; physical-layout limitation noted in research |
| Licensing | MIT/Apache-2.0; dock MIT; **new transitive OFL/Ubuntu-font/ISC findings need approval** | MIT | GPL-3.0-only / royalty-free / commercial terms need legal review |
| Practical spike result | Built and ran; UI tests pass | Not built | Not built |

**Framework evaluation conclusion:** the egui candidate is technically viable
for a virtualized tracker prototype and AccessKit semantics, but the spike
also surfaced real adoption costs: immediate-mode API churn between the
research tier and current tier (`App::ui`, unified `Panel`, `DockArea::
show_inside`), JSON serialization of non-finite `Rect::NOTHING` values needing
normalization, unnamed third-party dock splitters, and unresolved transitive
licenses. No framework is selected; ADR-004 and Phase 0 remain open.

## 3. Implementation summary

### 3.1 Workspace and crate boundaries

- Added leaf workspace member `crates/chipcomposer-gui` with binary
  `chipcomposer-gui` and library API.
- Direct dependencies: `nes-domain` (existing persistence/session/commands),
  `nes-hardware` (existing canonical `Channel`/`Region` types used by domain
  command and driver-profile signatures; domain does not re-export them; this
  narrow direct edge needs owner/Rust Architect confirmation if retained
  permanently), `eframe`, `egui_dock`, `serde`, and `serde_json`. Dev-only:
  `egui_kittest`, `tempfile`, `zip`, `sha2`, and `hex` (the latter four are
  existing workspace dependencies).
- No dependency on `nes-engine`, `nes-apu`, `nes-audio-output`, CPAL, MIDI, or
  export crates. No core/domain/audio files were modified.
- The GUI remains a leaf; no GUI type enters domain/engine/APU APIs.
- Deterministic fixture constructors and synthetic asset hashes live only in
  integration-test support (`tests/common/fixture.rs`), not in the production
  library; the application has no New Project/fixture factory path.

### 3.2 Headless editor state and persistence

`chipcomposer_gui::editor::EditorState` owns the application/domain boundary:

- **Open:** creates a fresh concrete `FileProjectStore` and loads a complete
  native `.chipcomposer` package through `ProjectStore`/`LoadSource::File`.
  It then creates a fresh `DomainSession` with the injected driver provider.
  Only after both steps succeed are the candidate store and session swapped
  into active state; any failure discards both candidates and preserves the
  active project, revision/history, concrete asset store, and source path.
- **Save:** encodes and atomically writes through the same concrete store that
  owns the active project's asset set, using `SaveTarget::File`. A failed save
  leaves project, revision/history, saved revision, source path, and asset
  store ownership unchanged.
- **Editing:** only implemented `DomainCommand` operations are issued; no GUI
  code mutates public `Project` fields directly. Implemented UI actions include
  `SetNote`, `SetInstrument`, `SetVolume`, `SetEffect`, `ResizePattern`,
  `CreatePattern`, `DuplicatePattern`, `SetPatternName`, and `SetOrderPattern`,
  plus session `undo`/`redo`. Command-result diagnostics are displayed;
  rejected transactions leave project/revision/history unchanged.
- **Driver provider:** the GUI injects `StaticDriverProvider` with one clearly
  non-production profile, `chipcomposer-beta-provisional` version `0`, covering
  both regions, all five channels, and the provisional built-in effect IDs.
  The project's composition mode is read from the project (the deterministic
  fixture uses Composer). No production driver profile is approved and Strict
  Target compatibility is not claimed. `DomainSession::new` returns the session
  without the successful initial validation report, so an unresolved driver in
  Composer mode is not surfaced at Open time; after an edit transaction the
  existing `DRV-DRIVER-UNAVAILABLE` warning appears in `ChangeSet.diagnostics`.
  Strict Target unresolved drivers fail session initialization and preserve
  the active session.
- **Historical v1 limitation:** the implemented handling is the proposed
  minimum from the Beta plan: a structurally loadable historical v1 package
  migrates to v2, may then fail `DomainSession::new` with `EFFECT-OPERAND`,
  and is rejected while the current session/store/assets remain untouched and
  the initialization error is shown. No read-only fallback, normalization, or
  broader v1 editability claim is made.
- **Diagnostics scope:** the Diagnostics panel shows load warnings and
  command-result diagnostics only. It makes no claim to display a complete
  initial aggregate validation report; no new domain diagnostics API was
  added.
- **Synchronous persistence deviation:** file-backed open/save currently run
  synchronously in the UI-thread click handlers rather than on a background
  job as `docs/16-api-contracts.md` describes. This internal-prototype
  deviation is not approved as final design and is recorded in §5/§6 for an
  owner decision; large package I/O can block the frame loop.

### 3.3 Tracker editor and interface

- Four-panel dockable workspace: **Arrangement** (song/section/order matrix,
  pattern assignment/create/resize/duplicate/rename), **Tracker**
  (five-channel grid), **Inspector** (selected cell/project metadata,
  instrument list and "set selected row instrument"), and **Diagnostics**
  (textual diagnostic list with "Go to"/instrument navigation).
- Five-channel tracker uses `ScrollArea::show_rows` virtualization: only the
  visible row window is painted/interacted with; a row is looked up by binary
  search in sparse pattern rows. The view displays channel codes `P1`, `P2`,
  `TRI`, `NOI`, `DMC` plus full names, so channel identity is not color-only.
- Keyboard workflow: arrow/PageUp/PageDown/Home/End navigation, Tab/Shift+Tab
  field cycling, Enter commit, Esc cancel, Delete clear, Ctrl/Cmd+Z and
  Ctrl/Cmd+Shift+Z (plus Ctrl+Y) undo/redo, Ctrl+Up/Down order stepping, and
  optional "Physical piano keys" mode. Logical keys drive shortcuts and typed
  cell tokens; physical key positions drive the optional musical entry mode.
  Focus routing is explicit: tracker keyboard handling requires the selected
  cell widget to hold focus, text-field focus blocks tracker routing, and a
  focus-lock filter prevents egui Tab/arrow focus movement from stealing
  tracker keys. Visible selected-cell border/marker and a textual selected-cell
  summary provide non-color focus feedback.
- Cell tokens: chromatic `C-4`/`C#4`/raw `M000..M127`, noise `P00..P15`, DMC
  `R00..R15`, `CUT`/`REL`, instrument IDs, volume byte values (with optional
  `V` prefix; domain validation enforces `0..=15`) or signed offsets, and
  effect mnemonics read from the existing provisional `EffectRegistry` (not a
  GUI-local effect table). Tracker effect editing addresses column 0 only;
  existing higher effect columns are preserved but not displayed/edited in
  this slice. Instrument existence/channel and effect channel/operand
  applicability remain domain transaction checks; tests cover rejected
  Triangle volume, instrument channel mismatch, and effect channel mismatch.
- Accessibility: visible cells expose AccessKit `Role::Cell` nodes with
  channel/row/field/value labels and selected state; the selected-cell summary
  and status bar use `Role::Status`; diagnostics and controls are textual; the
  dedicated tracker-panel test runs the automatic unnamed-widget check, and a
  full-app check verifies every unnamed interactive widget is an egui_dock
  splitter. `egui_dock 0.23.0` exposes splitter handles as unnamed
  `Role::Splitter` nodes; that third-party gap is a reported limitation and
  the full-app automatic check is disabled while the own-widgets check remains
  enforced explicitly.
- Appearance/settings: dark default, High contrast visual override with white
  text/black panels/yellow table focus, and Large text via `Context::
  set_zoom_factor(1.25)`; channel/text labels remain visible in high contrast.
- Workspace layout: bounded JSON cache with save/load/reset. `egui_dock`
  stores `Rect::NOTHING` (`INFINITY`) in unrendered nodes, which serde_json
  serializes as `null` and cannot deserialize; `WorkspaceLayout::to_json`
  normalizes frame-local rectangles/scroll before writing and recomputes them
  on draw. Layout cache writes are direct small-file writes (not atomic project
  saves); corrupt/interrupted cache content falls back to the default layout.
  The JSON cache is provisional evaluation state, not the final TOML
  application-settings format.

## 4. Verification results executed on this host

Host: Arch Linux, `cargo 1.101.0` / `rustc 1.101.0` (the repository
`rust-toolchain.toml` declares `1.100.1`; the GUI crate declares MSRV 1.95 for
the candidate tier). No commit or push was made.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | **PASS** |
| `cargo check -p chipcomposer-gui --locked` | **PASS** |
| `cargo test -p chipcomposer-gui --locked --no-fail-fast` | **PASS** — 23 passed, 0 failed (10 editor/persistence flow, 7 kittest UI/accessibility/virtualization, 4 tracker token/model, 2 workspace layout) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** |
| `cargo doc --workspace --no-deps --locked` | **PASS** |
| `cargo build --workspace --locked` | **PASS** |
| `cargo test --workspace --locked --no-fail-fast` | **309 passed, 1 failed, 1 ignored** — sole failure is the pre-existing exact M2 `nes-apu` `m2_rsemu_dmc_reference` comparator with **115 mismatch records**; not changed or claimed as a pass |
| `cargo deny check` | **FAILED** — `advisories FAILED, bans ok, licenses FAILED, sources ok` (details in §2.2) |
| Native run attempt: `CHIPCOMPOSER_BETA_LAYOUT=/tmp/opencode/beta-layout.json timeout 8s ./target/debug/chipcomposer-gui` | Process remained in its event loop until timeout (`exit 124`) with no stderr output. This is a startup smoke observation only, not an interactive visual/manual acceptance test; no audio device was used. |

### 4.1 Focused evidence mapped to acceptance goals

- **Editing/domain integration:** keyboard note entry and undo/redo; instrument,
  volume, effect entry and clearing; rejected Triangle volume with
  `DOMAIN-TRIANGLE-VOLUME`, instrument channel mismatch with
  `DOMAIN-PATTERN-INSTRUMENT-CHANNEL`, and effect channel mismatch with
  `EFFECT-CHANNEL`, all leaving revision/history/project unchanged; invalid
  cell input reported without mutation; malformed `DomainCommand` rejected as
  `InvalidCommand` without mutation; unresolved-driver warning appears in
  command-result diagnostics only; Strict Target unavailable-driver session
  initialization preserves active state. UI-level arrangement/inspector tests
  exercise `SetOrderPattern`, `CreatePattern`, `ResizePattern`,
  `SetPatternName`, `DuplicatePattern`, and inspector `SetInstrument`.
  Failed session initialization preserves active diagnostics and reports the
  candidate's rule detail only in the status message so stale candidate
  locations cannot be navigated against the active project.
- **Persistence:** open/edit/save/fresh-store reload with canonical project and
  exact asset bytes/hashes; failed decode, failed session initialization after
  successful candidate asset loading, historical v1 migration→session failure,
  and failed save all preserve active project/revision/history/assets; old
  project remains saveable with correct assets; UI-level (kittest) failure
  injection covers failed Open and Save through the actual controls.
- **Keyboard/focus:** keyboard-only move/type/commit/undo/redo through kittest;
  text-field vs tracker focus routing; Tab/Shift+Tab, arrows,
  PageUp/PageDown, Home/End, Ctrl+Up/Down order stepping, Escape cancel, and
  Delete clear at tracker-state level; logical shortcut vs physical-key note
  entry distinction with mismatched logical/physical key data (synthetic
  non-US-style case).
- **Accessibility:** semantic `Role::Cell` selected node, `Role::Status` nodes,
  channel codes, textual diagnostics and both Event/Instrument navigation,
  high-contrast/large-text state, tracker-panel automatic unnamed-widget check,
  and full-app check that every unnamed interactive widget is an egui_dock
  splitter.
- **Virtualization:** declared fixture of 1024 rows × 5 channels × 4 fields
  (20,480 cells); rendered tracker cell nodes remain far below total and a far
  row (`0900`) is not rendered until selection scrolls to it. No new
  performance budget was invented.
- **Layout:** JSON round-trip of default and modified layouts (including an
  added window), file save/load, reset to default, corrupt/missing layout
  fallback, app-level missing/corrupt/saved layout loading, and UI Save
  layout/Reset layout wiring (including reset following a modified dock state).
- **Independent reviews:** a Rust Architect boundary review, a QA evidence
  review, and a Music Domain integration review were run read-only. The Rust
  Architect and QA must-fix findings (test-only fixture relocation, explicit
  synchronous UI-thread persistence disclosure, added UI command coverage,
  fixture/report consistency) were addressed and rechecked; the Music Domain
  review found no domain-contract misuse and its advisory items (preserve
  active diagnostics on rejected session initialization, volume/parser wording,
  effect-column limitation, domain rejection coverage, synthetic-v1 note, and
  permissive-profile caveat) were addressed and disclosed.

## 5. Limitations and unrun checks

- No real screen-reader session (NVDA/VoiceOver/Orca) or OS accessibility
  automation was run. AccessKit semantics were tested through `egui_kittest`;
  report these as unrun, not passed.
- No physical non-US keyboard layout, IME composition, focus-loss, or real
  platform key-event session was run. The logical/physical routing distinction
  is verified synthetically.
- No cross-platform Windows/macOS host matrix, Wayland-vs-X11 interactive
  matrix, or GPU rendering backend comparison was run. The `wgpu` backend and
  system-font strategy were not evaluated; `glow` was used.
- The full-app kittest accessibility auto-check cannot pass because of unnamed
  `egui_dock` splitter widgets; the explicit own-widget check excludes only
  those splitters and the third-party gap is not waived.
- `cargo deny check` remains failed (license gate open; baseline advisories
  also visible). No license/notice acceptance decision was made.
- `cargo test --workspace` still reports the known M2 DMC comparator failure
  with 115 mismatches; it was neither suppressed nor normalized.
- The actual application is not interactively visually verified and no visual
  snapshot regression suite was added; layout persistence uses a provisional
  JSON cache (direct small-file writes, corrupt fallback), not the eventual
  TOML application-settings contract.
- File-backed open/save are synchronous on the UI thread, a declared deviation
  from the background-job expectation in `docs/16-api-contracts.md`.
- The historical-v1 failure test constructs a v1 package from fixture data to
  exercise the documented `EFFECT-OPERAND` rejection path; it is not a rerun of
  the domain's genuine historical all-entity golden fixture.
- The Beta-provisional driver profile is intentionally permissive (all regions,
  channels, and provisional effects) and therefore is not a meaningful Strict
  Target compatibility gate; no production/Strict Target claim is made.
- No instrument parameter editing, piano roll, DMC sample workflow, autosave/
  recovery, transport, audible preview, MIDI, export, or New Project workflow
  is implemented.

## 6. Remaining owner decisions and gates

1. **Framework adoption / ADR-004 disposition** and whether to keep or change
   the evaluated 0.38.1 / 0.23.0 candidate tier; the `docs/18` research
   snapshot named 0.37 / 0.22, so confirmation of this exact tier is required;
   Phase 0 exit remains open.
2. **License gate:** approve or replace `OFL-1.1`, `Ubuntu-font-1.0`, and `ISC`
   transitive dependencies (or change font/backend/feature strategy), and
   decide the project's own license. `deny.toml` was intentionally untouched.
3. **Production driver provider/profile** and whether Strict Target support is
   ever in Beta scope; the current profile is explicitly non-production.
4. Confirm the historical v1 failure handling policy; the proposed minimum
   (reject session entry while preserving active state) is implemented and
   tested but not a new owner-approved product decision.
5. **Synchronous UI-thread persistence:** approve moving file load/save to a
   background job or explicitly accept the blocking internal-prototype
   deviation with its frame-loop risk.
6. **Direct `nes-hardware` edge:** accept the narrow `Channel`/`Region` type
   import for the GUI or authorize a separate domain re-export contract change.
7. Application workspace-layout/settings persistence format (provisional
   non-atomic JSON cache here; TOML remains the proposed long-term settings
   format).
8. Native accessibility/key-layout/cross-platform verification matrix and
   resolution of the unnamed dock-splitter semantics if egui_dock is adopted.
9. Separate authorization for any audible playback, MIDI, export, M3, or
   driver work; M2 acceptance remains a prerequisite where applicable.

## 7. Changed files

- `Cargo.toml` — added `crates/chipcomposer-gui` workspace member and exact
  provisional GUI candidate dependency pins.
- `Cargo.lock` — generated dependency resolution update (not hand-edited).
- `crates/chipcomposer-gui/Cargo.toml`
- `crates/chipcomposer-gui/src/main.rs`
- `crates/chipcomposer-gui/src/lib.rs`
- `crates/chipcomposer-gui/src/app.rs`
- `crates/chipcomposer-gui/src/editor.rs`
- `crates/chipcomposer-gui/src/tracker.rs`
- `crates/chipcomposer-gui/src/workspace.rs`
- `crates/chipcomposer-gui/tests/common/mod.rs`
- `crates/chipcomposer-gui/tests/common/fixture.rs` (test-only deterministic fixture/asset data; not in the production library)
- `crates/chipcomposer-gui/tests/editor_flow.rs`
- `crates/chipcomposer-gui/tests/gui_kittest.rs`
- `crates/chipcomposer-gui/tests/tracker_model.rs`
- `crates/chipcomposer-gui/tests/workspace_layout.rs`
- `docs/implementation/beta-gui-spike-task.md` — execution status addendum.
- `docs/implementation/beta-development-track.md` — owner execution
  authorization addendum; formal statuses unchanged.
- `docs/implementation/beta-gui-framework-spike-report.md` — this report.
- `docs/implementation/README.md` — Beta GUI prototype status pointer.

No files under `crates/nes-hardware/**`, `crates/nes-domain/**`,
`crates/nes-engine/**`, `crates/nes-apu/**`, or `crates/nes-audio-output/**`
were modified. No M2 fixtures, records, criteria, or status were edited.
