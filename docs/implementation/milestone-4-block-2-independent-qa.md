# Mandatory Milestone 4 Block 2 — Independent QA Verification

> **Current snapshot (recovery-integrity remediation, 2026-12-28): focused
> verdict PASS WITH FINDINGS — see §8.** Sections 1–7 below retain the prior
> F1/F2 re-verification history.

- **Verification date:** 2026-12-28 (re-verification after F1/F2 remediation;
  supersedes the earlier 2026-12-28 FAIL report in this file while retaining
  its history below).
- **Repository state verified:** `HEAD = bfef83298066b5c629176af11cd56fa93038804708eacc98f9b117941dd79e61`
  ("milestone 3 closed"), dirty working tree containing the uncommitted M4
  first vertical slice (Block 1) and the uncommitted M4 Block 2
  stability/recovery slice with remediation.
- **Dirty-tree note:** Git has no committed Block 1/Block 2 baseline. The
  working tree contains Block 1 modified/untracked files together with the
  Block 2 files. A Git diff between Block 1 and Block 2 is not possible;
  verification inspected the current Block 2 files, progress report §8/§8.6,
  and README M4 rows.
- **Toolchain / environment limitation:** `rust-toolchain.toml` pins `1.100.1`;
  host provides `cargo 1.101.0` / `rustc 1.101.0` (Arch system toolchain). All
  required commands used `--locked`. This host/toolchain limitation remains
  unchanged.
- **Documentation-only follow-up verified (same date):** after the PASS WITH
  FINDINGS re-verification, only `docs/implementation/milestone-4-progress.md`
  changed (documentation-only edits to §8.4 wording/final QA verdict and §8.6
  last bullet). Current SHA-256 checks confirm every previously recorded
  source/test/manifest/README/Block 1 QA hash is unchanged; `git status` shows
  the same working-tree file list. The updated §8.4/§8.6 wording is accurate
  (atomic single recovery-artifact write with no separate metadata write,
  PASS WITH FINDINGS recorded, M4 still IN PROGRESS / NOT ACCEPTED, A1–A3
  unchanged) and no validation commands needed re-running for this doc-only
  change. No production code, tests, manifests, fixtures, or other records
  changed.

## 1. History and remediation scope

**Initial review (same date): FAIL.** Found two must-fix defects:

- **F1:** `handle_open_result` synchronously replaced `self.ready` / cleared
  `self.faulted`, dropping a recoverable CPAL `DeviceHandle`
  (`needs_worker_teardown = true`) on the GUI/control thread when Play/open ran
  instead of explicit recovery or raced with recovery.
- **F2:** `FilesystemRecoveryStore::write` committed the package and metadata
  sidecar in two separate atomic transactions, leaving a failed/interrupted
  metadata write as a mismatched package/metadata pair (recovery invalid and
  previous valid recovery lost).

**Remediation under re-verification:** `begin_open` cancels pending recovery
and tears down the faulted handle via the worker path; `request_recover_device`
cancels pending opens; shared `install_ready_handle` tears down previous
ready/faulted handles instead of dropping them; recovery package+metadata are
now one atomically replaced artifact; `configure` bumps sequence; recovery
prompt is not silently cleared by New/Open; status shows
`Modified (autosaved)`; diagnostics show `Project I/O error`; `editor.rs` module
note updated; `milestone-4-progress.md` §8 updated with §8.6 and counts.

**Boundaries kept:** This is verification only. No production code, tests,
fixtures, manifests, lockfile, accepted M1/M2/M3 records, existing
implementation records, or `milestone-4-independent-qa.md` were modified. Only
this report was updated. Nothing was staged, committed, or pushed.

## 2. Evidence snapshot (SHA-256 before/after validation)

Hashes were identical before and after the validation commands.

| File | SHA-256 |
|---|---|
| `crates/chipcomposer-gui/src/background.rs` | `04a59049545400fcc93e3e56a8a6e1b5df9a2ee567d7d546a86e186e67ab61b6` |
| `crates/chipcomposer-gui/src/autosave.rs` (remediated) | `15e1d0cd99068354e448af1a9823edea4fc6bd32f0775480325b378e99af9621` |
| `crates/chipcomposer-gui/src/project_io.rs` | `1d23491f6fd3f5ac0196a29ee0c611942f81816952eb126ff7f021b29a19a762` |
| `crates/chipcomposer-gui/src/playback.rs` (remediated) | `67e756dcb26ab5b9f9a7314d4295cb5bfe24a20df8bacd8f85049572caab7fc4` |
| `crates/chipcomposer-gui/src/editor.rs` (doc note updated) | `c88ad056dc93560e4d90b33a55d90dda7797f4d32772a08d5c9443acd3817cf6` |
| `crates/chipcomposer-gui/src/app.rs` | `859909a3320432122e72f7b1a58b95876ab52adfc1b4b4e8c3e43d2affbd4a3c` |
| `crates/chipcomposer-gui/src/lib.rs` | `eaa91ad773d49eca1846584ef9080e34b2f23131833d2429caf2e4921998c46a` |
| `crates/chipcomposer-gui/src/main.rs` | `37b373f90393a8d14a5d9efda608e3b9f6b73643835a0b8e4e13e3031cb023f8` |
| `crates/chipcomposer-gui/tests/autosave_recovery.rs` (remediated) | `1100dcabafc1098a653f2ed06679d945550970c363fd8fb8612cbd781207fca0` |
| `crates/chipcomposer-gui/tests/device_recovery.rs` (remediated, 14 tests) | `644c81d85fd91f35415e5327818833aa4ee7e3bb2b2239e70065d97a0b0a07c3` |
| `crates/chipcomposer-gui/tests/gui_kittest.rs` | `a9e5c7bdc71b58c675cfea84a08110f21052920bee38c0088a29967ef0f06ed6` |
| `crates/chipcomposer-gui/tests/playback_flow.rs` | `ee12636ea4a328d7e88b90ab05b41bc0638dc052a1b4ff9a38431fb6c147d198` |
| `crates/chipcomposer-gui/tests/new_project.rs` | `0c444a5a6e2e8076e5d2f27cad3f6399fb3d42cf45976418f27e966a7b6a8184` |
| `docs/implementation/milestone-4-progress.md` (§8/§8.6 plus doc-only follow-up) | `8687d97291635ec108b805e9abebc6d9a6329a3c160be786ca133fa5eaf09683` (prior validated re-verification hash: `db388b4be5986e4de70d54d24109eeaa89cac1b405031e7a9749d0709a977450`) |
| `docs/implementation/README.md` (unchanged since prior report) | `1487437c6e8e942f112950f4f7c2b1fb78dfb34a5a8ad6da07046cf0c4806275` |
| `docs/implementation/milestone-4-independent-qa.md` (Block 1 report, untouched) | `aa56aa8d24eeb43340662ce61cdbddafe175f6a5143ffbb37180e8bead7db64e` |

## 3. Validation commands and exact results

Run from repository root on the current snapshot with host system toolchain
(`cargo 1.101.0` vs pinned `1.100.1`).

| # | Command (exact) | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | 0 | **PASS** (no formatting diffs). |
| 2 | `cargo check --workspace --locked` | 0 | **PASS**. |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS** (no warnings/errors). |
| 4 | `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 451 passed, 0 failed, 7 ignored.** Breakdown: `chipcomposer-gui` 70 passed / 0 failed / 1 ignored (lib unit `autosave` atomic-commit tests 2, `autosave_recovery` 7, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `piano_roll` 6, `playback_flow` 12 pass + 1 ignored real-device, `tracker_model` 4, `workspace_layout` 2); `nes-apu` 104/0/0; `nes-audio-output` 53/0/2 ignored; `nes-domain` 144/0/1 ignored; `nes-engine` 64/0/3 ignored; `nes-hardware` 16/0/0. Ignored (7): `nes-audio-output` `hardware` 2 host-dependent tests; `nes-domain` `golden_fixture` regeneration helper; `nes-engine` `m2_criterion5_reference`, `m2_representative_composition`, `m2_representative_composition_v2` regeneration helpers; `chipcomposer-gui` real-device preview. |
| 5 | `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| 6 | `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test device_recovery --test playback_flow --test gui_kittest --test new_project --test editor_flow` | 0 | **PASS — 56 passed, 0 failed, 1 ignored.** (`autosave_recovery` 7, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `playback_flow` 12 pass + 1 ignored real-device.) |
| 7 | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS on this host's explicit PulseAudio device** — negotiated `48000 Hz, 2 channels, F32`; position advanced `19090 -> 782727` (`latency Some(64104167) ns`, `xruns Some(0)`, `callback errors Some(0)`, `queue overflows Some(0)`); playing Seek `500000` acknowledged and advanced to `801818`; replacement snapshot advanced to `19090` at negotiated format. Host-specific evidence only. |

## 4. Re-verification of F1 and F2

### F1 — Device teardown / recovery+open race: RESOLVED

- `playback.rs:2033-2077` (`begin_open`) now detects `self.faulted` or
  `self.pending_recovery` and calls `cancel_pending_recovery_and_faulted()`
  before submitting the open job; faulted handles go through
  `spawn_ready_teardown` (`2286-2306`, `2449-2457`).
- `playback.rs:1186-1195` (`request_recover_device`) cancels a pending open by
  bumping `open_generation`, clearing `pending_open`, and cancelling queued
  open work before starting recovery.
- `playback.rs:2390-2400` (`install_ready_handle`) is now the single install
  path used by open success (`2134`) and recovery success (`2214`); it calls
  `spawn_ready_teardown` on any previous `ready` and any `faulted` handle.
  Direct assignments remain only in the constructor (`694`) and inside
  `install_ready_handle` (`2399`); `self.faulted` is assigned only in
  `handle_device_fault` (`2259`). No synchronous replacement/drop path remains
  in the faulted/open/recovery paths inspected.
- **Deterministic proof for `needs_worker_teardown = true`:**
  `tests/device_recovery.rs` adds `TrackedController` (Drop records
  `std::thread::current().id()` into shared `Arc<Mutex<Vec<ThreadId>>>`) and
  `tracked_handle` sets `needs_worker_teardown: true` (`280-383`).
  - `play_after_fault_tears_down_recoverable_handle_on_worker_thread`
    (`858-899`) faults a tracked recoverable handle, calls Play, waits for the
    replacement controller, and asserts the drop thread is not the test/GUI
    thread. This exercises `begin_open -> cancel_pending_recovery_and_faulted ->
    spawn_ready_teardown`.
  - `concurrent_recovery_and_play_discards_stale_recovery_and_tears_down_off_thread`
    (`902-968`) blocks recovery on a gate, calls Play, installs the new device,
    releases recovery, polls, and asserts (a) the stale handle drop thread is
    not the test thread, (b) status remains Ready on the new device, (c) the
    obsolete recovered position/DeviceRecovered notification is not applied.
  - Both tests pass in debug workspace and release runs; `device_recovery` now
    contains 14 tests.
- **Residual non-blocking note:** `request_recover_device` cancels a pending
  open before validating whether a fault/recovery path exists (`playback.rs:1186-1205`);
  calling it when recovery is unavailable can cancel an otherwise valid
  pending open as a side effect. UI disables the button when unavailable.

### F2 — Atomic recovery artifact: RESOLVED

- `autosave.rs:53-60, 212-309` replaces the two files with one artifact
  (`RECOVERY_FILE = "recovery.chipcomposer"`) containing:
  `RECOVERY_MAGIC` (`CCRECOV1`) + little-endian `u32` metadata length + `u64`
  package length + metadata JSON + canonical `ProjectCodec` package bytes.
  `decode_recovery_artifact` validates header/magic, checked length arithmetic,
  exact total file length, metadata JSON; `load_recovery_artifact` still
  validates metadata version, codec decode (including checksums), no unexpected
  migration, metadata/package revision equality, `saved_revision <= revision`,
  and referenced assets.
- `write_atomic_checked` (`311-350`) writes a unique temp file in the same
  directory, `write_all` + `sync_all`, runs the stale check callback immediately
  before `rename`, renames atomically, and best-effort syncs the directory;
  temp files are removed on error or stale abort. There is no longer a second
  write/rename window for metadata.
- **Deterministic proof:** unit tests `interrupted_atomic_commit_preserves_previous_recovery_file`
  and `stale_atomic_commit_discards_partial_write_without_replacing_previous`
  (`autosave.rs:866-894`) prove a pre-rename failure and a stale pre-rename
  abort both leave the previous valid artifact intact and remove the temp
  artifact; they ran as 2 library unit tests in the workspace run. Integration
  test `missing_invalid_incomplete_and_incompatible_recovery_data_is_safe`
  (`tests/autosave_recovery.rs:441-575`) was updated for the artifact format and
  now also covers truncated header, length/body mismatch, malformed metadata,
  truncated package, checksum-corrupted package (rejected by codec), unsupported
  metadata version, and metadata/package revision mismatch; all 7 integration
  tests pass.
- **No remaining partial-commit window found:** an interrupted/failed write or
  hard process death before rename leaves only an ignored temp file and the
  previous complete artifact; rename publishes a complete single artifact, so
  package and metadata cannot become mismatched. A crash after rename leaves a
  coherent new artifact. A tiny check-to-rename TOCTOU remains inherent (a newer
  in-memory sequence can advance after the closure returns true and before
  rename), but there is only one writer/queue, the next queued write publishes
  the newest revision, and a crash in that window leaves a self-consistent
  older artifact rather than corrupt data. This is not a must-fix defect.

## 5. Claim and boundary verification

- **Progress report §8/§8.6:** `AutosaveManager::configure` now cancels queued
  work and bumps `next_seq`/`latest_seq` (`autosave.rs:523-536`);
  `on_project_replaced` preserves `Scanning`/`Available`/`Invalid` recovery
  probes (`613-629`); status bar shows `Modified (autosaved)` for
  `AutosaveStatus::Saved` while dirty (`app.rs:823-824`); diagnostics show
  `Project I/O error` from `jobs.last_error()` (`app.rs:1410-1411`); `editor.rs`
  module documentation now describes synchronous convenience APIs vs GUI
  background jobs (`editor.rs:9-15`). §8.3 counts match observed results
  exactly: workspace 451 passed / 0 failed / 7 ignored; release GUI targets
  56 passed / 0 failed / 1 ignored; PulseAudio real-device test passes.
  Doc-only follow-up: §8.4 now accurately describes the single atomic
  recovery-artifact write with no separate metadata write and records the final
  QA PASS WITH FINDINGS verdict; §8.6's last bullet accurately records the
  updated QA report/hash-verified snapshot and repeats that no must-fix defect
  remains while M4 stays IN PROGRESS / NOT ACCEPTED and A1–A3 are unchanged.
- **README:** hash unchanged from the prior validated Block 2 report; M4 remains
  IN PROGRESS / NOT ACCEPTED, M2/M3 acceptance rows unchanged. No false claim
  found in the M4 rows.
- **Boundaries:** `git diff HEAD --stat -- crates/nes-apu crates/nes-audio-output crates/nes-domain crates/nes-engine crates/nes-hardware docs/implementation/milestone-1-remediation docs/implementation/milestone-2-* docs/implementation/milestone-3-* docs/implementation/milestone-4-independent-qa.md`
  produced no diff. `docs/implementation/milestone-4-independent-qa.md` remains
  the pre-existing Block 1 report (same hash as prior report). No fixture or
  accepted M1–M3 record changed. `docs/implementation/README.md` was not
  modified by remediation.
- **M4 status unchanged:** `milestone-4-progress.md` header and §8 state M4
  IN PROGRESS / NOT ACCEPTED; §5.1 T1–T6 remain **PARTIAL**; §5.2 A1/A2 remain
  **NOT MET / PARTIAL evidence** and A3 remains **PARTIAL** — original A1–A3
  statuses not upgraded.

## 6. Non-blocking observations and remaining limitations

1. **Recovery prompt persistence vs dirty active project.** Because
   `on_project_replaced` now keeps `Available`/`Invalid`/`Scanning` probes
   across New/Open, an `Available` recovery prompt can coexist with a dirty
   newly opened/new project. Clicking `Recover autosave` still applies
   immediately without a dirty-session confirmation modal, and autosave in the
   new session can overwrite the single recovery artifact while the UI still
   presents the older candidate. This resolves the previous silent-clear
   finding in the requested direction but leaves a UX/data-preservation edge
   worth ownership decision; no test currently covers New/Open while recovery is
   `Available`.
2. **Recovery-open side effect on error.** As noted in §4, `request_recover_device`
   cancels a pending open before validating availability; a failed recover
   request can cancel an in-flight open.
3. **Single recovery slot / one artifact.** Still one fixed recovery artifact
   in the recovery directory (documented); overwriting prior recovery on later
   autosave is inherent to the one-slot design.
4. **Existing limitations retained:** shallow check-to-rename stale race
   (non-corrupting; single writer); autosave snapshot clone on GUI thread;
   `AutosaveManager`/`EditorJobs` slots join workers on drop (`join_on_drop=true`)
   so shutdown can wait on in-flight file I/O; `spawn_ready_teardown` creates a
   new thread per teardown and falls back to caller-thread drop if spawn fails;
   no dedicated deterministic blocking test for stale background Save/Open; no
   GUI-level CPAL `DeviceErrorCode::Xrun` injection; physical device-loss/CPAL
   matrix and cross-platform claims remain gated.
5. **Progress-report wording (resolved in doc-only follow-up):** prior §8.4
   listed "atomic package write, metadata write" separately; the follow-up now
   says the single atomic recovery-artifact write with no separate metadata
   write. No remaining wording/claim issue found.
6. **Initial non-blocking test gaps remaining:** shutdown cancellation of a
   pending recovery has source handling (`Drop`) but no dedicated test; checksum
   corruption is now covered in integration; package migration incompatibility
   remains codec/source-covered only.

## 7. Overall focused QA verdict

**FOCUSED QA VERDICT: PASS WITH FINDINGS for the current M4 Block 2 snapshot —
F1 and F2 are resolved in code and by deterministic tests; all required
validation commands pass; no new must-fix defect or false count found. M4
remains IN PROGRESS / NOT ACCEPTED.**

- F1 remediation verified with `needs_worker_teardown = true` thread-ID drop
  assertions for Play-after-fault and concurrent recovery+Play; no synchronous
  ready/faulted handle drop path found.
- F2 remediation verified as one atomically replaced artifact with header/length
  validation, pre-rename stale recheck, temp cleanup, and interrupted/stale unit
  tests; no package/metadata mismatch window remains.
- Validation: fmt, check, clippy, workspace tests (451 passed / 0 failed / 7
  ignored), doc, release GUI targets (56 passed / 0 failed / 1 ignored), and
  explicit PulseAudio ignored test all passed on the current snapshot.
- Milestone status: M4 IN PROGRESS / NOT ACCEPTED; original §5.1/§5.2 A1–A3
  statuses unchanged; M1–M3 records, fixtures, `crates/nes-*`, and
  `milestone-4-independent-qa.md` untouched.

## 8. Recovery-integrity remediation re-verification (2026-12-28)

**Focused verdict on current snapshot: PASS WITH FINDINGS.** Narrow
re-verification only; no broad M4 audit and no reopening of M1–M3.

- **Repository state:** `HEAD = bfef83298066b5c629176af11cd56fa93038804708eacc98f9b117941dd79e61`
  ("milestone 3 closed"), dirty working tree. Files changed since the prior
  validated snapshot: `crates/chipcomposer-gui/src/autosave.rs`,
  `crates/chipcomposer-gui/src/app.rs`,
  `crates/chipcomposer-gui/tests/autosave_recovery.rs`, and
  `docs/implementation/milestone-4-progress.md` (§8.2/§8.3/§8.7). All other
  previously recorded Block 2/Block 1 source/test/manifest/README/Block 1 QA
  hashes are unchanged (same `git status` file list; no `crates/nes-*`,
  accepted M1–M3 record, fixture, manifest/lockfile, or
  `milestone-4-independent-qa.md` change).
- **Environment:** `cargo`/`rustc` 1.101.0 host toolchain vs pinned `1.100.1`
  in `rust-toolchain.toml` (unchanged limitation); commands used `--locked`.
- **Boundaries:** Verification only; only this QA report was updated. Nothing
  staged/committed/pushed.
- **Doc-only follow-up (same date):** after the recovery-integrity
  re-verification, only `docs/implementation/milestone-4-progress.md` §8.7's
  final paragraph changed (doc-only). Current SHA-256 checks confirm all other
  previously recorded source/test/manifest/README/Block 1 QA hashes are
  unchanged and `git status` shows the same file list. The updated paragraph
  accurately records the QA §8 PASS WITH FINDINGS verdict, no must-fix defect,
  non-blocking observations in the QA report, and M4 still IN PROGRESS / NOT
  ACCEPTED with A1–A3 unchanged. No validation commands were re-run for this
  doc-only change.

### 8.1 Current snapshot hashes (SHA-256, identical before/after validation)

| File | SHA-256 |
|---|---|
| `crates/chipcomposer-gui/src/autosave.rs` | `e680580aa86df2aae231e231ed486123cd68bfe00865c7a71a927fd9a5b966a6` |
| `crates/chipcomposer-gui/src/app.rs` | `60b13a84a5349916cde3df4d225c7fbcc5a13eeeeade643176c33e4c9d3e5a84` |
| `crates/chipcomposer-gui/tests/autosave_recovery.rs` | `ad062e32fbecb4a1121db42a481fd28c9164b36411c71ffc0a729dd4436a420a` |
| `docs/implementation/milestone-4-progress.md` (including doc-only §8.7 final-paragraph follow-up) | `1c76331cb7d18227af6a430a66c4baf6743acf2600b7852ea42d4d4797e3897c` (prior verified hash: `25d24fed71d42832fd81667f465cf3e78342a85ecba6bb56fee4786774b9497a`) |

Unchanged from prior snapshot: `background.rs` `04a59049…`, `project_io.rs`
`1d23491f…`, `playback.rs` `67e756dc…`, `editor.rs` `c88ad056…`, `lib.rs`
`eaa91ad7…`, `main.rs` `37b373f9…`, `tests/device_recovery.rs` `644c81d8…`,
`tests/gui_kittest.rs` `a9e5c7bd…`, `tests/playback_flow.rs` `ee12636e…`,
`tests/new_project.rs` `0c444a5a…`, `docs/implementation/README.md`
`1487437c…`, `docs/implementation/milestone-4-independent-qa.md` `aa56aa8d…`.

### 8.2 Commands and exact results

| # | Command (exact) | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | 0 | **PASS**. |
| 2 | `cargo check --workspace --locked` | 0 | **PASS**. |
| 3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | **PASS**. |
| 4 | `cargo test --workspace --locked --no-fail-fast` | 0 | **PASS — 456 passed, 0 failed, 7 ignored.** GUI targets 75 (lib `autosave` unit 2, `autosave_recovery` 12, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `piano_roll` 6, `playback_flow` 12 pass + 1 ignored real-device, `tracker_model` 4, `workspace_layout` 2); `nes-apu` 104, `nes-audio-output` 53 + 2 ignored, `nes-domain` 144 + 1 ignored, `nes-engine` 64 + 3 ignored, `nes-hardware` 16. Same 7 ignored as prior snapshot. |
| 5 (verification of progress claims) | `cargo doc --workspace --no-deps --locked` | 0 | **PASS**. |
| 6 (verification of progress claims) | `cargo test -p chipcomposer-gui --locked --release --test autosave_recovery --test device_recovery --test playback_flow --test gui_kittest --test new_project --test editor_flow` | 0 | **PASS — 61 passed, 0 failed, 1 ignored** (`autosave_recovery` 12, `device_recovery` 14, `editor_flow` 10, `gui_kittest` 7, `new_project` 6, `playback_flow` 12 + 1 ignored). |
| 7 (verification of progress claims) | `CHIPCOMPOSER_TEST_AUDIO_DEVICE="PulseAudio Sound Server" cargo test -p chipcomposer-gui --test playback_flow --locked -- --ignored --nocapture --test-threads=1 real_cpal_preview_advances_position_and_reports_negotiated_format` | 0 | **PASS** (48 kHz / 2 ch / F32; position `38181 -> 782727`; seek `500000` -> `801818`; replacement `19090`; 0 xruns/callback errors/overflows). Host-specific only. |

### 8.3 Narrow scope verification

- **Dirty-session confirmation (UI and API):**
  - `autosave.rs:816-872` `request_apply_recovery(editor, confirm_replace_dirty)`
    refuses with an explicit error when `editor.is_dirty() &&
    !confirm_replace_dirty` (`821-825`), leaving the active session and
    `Available` candidate untouched. With confirmation it captures editor
    session/revision, candidate metadata, `artifact_id`, and artifact epoch in
    `PendingRecoveryApply` (`846-855`) and transitions to
    `RecoveryState::Applying`.
  - `app.rs:594-640` `render_recovery_confirmation` renders the explicit
    "Replace unsaved project with recovered autosave?" modal with
    "Cancel recovery" / "Discard and recover autosave"; Cancel clears only the
    modal flag and preserves active state/candidate. Top bar
    (`app.rs:807-853`) shows Available / Applying / Invalid states and routes a
    dirty Recover click through the modal.
  - Tests `dirty_recovery_requires_confirmation_and_cancel_preserves_session`
    (`autosave_recovery.rs:682-717`) and
    `ui_dirty_recovery_confirmation_cancel_and_confirm` (`719-861`) pass:
    unconfirmed API call errors and preserves project/revision/candidate;
    modal Cancel preserves project/revision/Available; confirm restores the
    intended candidate; blocked pre-recovery write is invalidated and does not
    replace the recovered artifact.
- **Candidate identity binding / stale candidate prevention:**
  - `RecoveryData.artifact_id` (`autosave.rs:103-112`) is set by
    `FilesystemRecoveryStore::scan` from `artifact_fingerprint(&bytes)` of the
    exact committed artifact bytes (`201-214`, `236-249`).
  - `finish_recovery_apply` (`935-991`) compares editor session/revision,
    artifact epoch, validated scan `artifact_id`/metadata, and current
    `candidate` identity before applying. A changed artifact refreshes the
    candidate + `Available` state and returns an explicit error instead of
    applying different data (`954-962`); a changed active project preserves the
    session and refreshes candidate metadata without applying (`963-973`);
    `Missing` clears candidate -> `Unavailable` and `Invalid` -> `Invalid`
    fail closed (`976-989`). Only matching data reaches
    `apply_validated_recovery_data` (`1006-1044`), which restores through the
    existing `EditorState::restore_recovered` without a source path.
  - Artifact epoch/sequence invalidation: `configure` (`590-605`),
    `on_project_replaced` (`696-724`), `invalidate_candidate_for_artifact_change`
    (`1051-1058`), successful autosave write (`1085-1099`), clear success
    (`1120-1126`), and recovery apply success (`1019-1033`, cancels queued
    autosave and bumps sequence). Scan results carry `artifact_epoch` and are
    ignored when stale (`1140-1146`).
  - Tests:
    `candidate_replaced_after_scan_is_refreshed_and_not_silently_applied`
    (`864-926`) replaces the artifact after scan, asserts the stale apply fails
    preserving the active session, candidate refreshes to the new metadata, and
    a second confirmation restores exactly the replacement project;
    `new_or_open_then_autosave_invalidates_stale_recovery_candidate` (`928-975`)
    asserts New/Open + autosave yields `Unavailable`, rejects stale apply, and
    the artifact matches the current session;
    `recovery_validation_failure_preserves_active_project_and_original_package`
    (`977-1016`) corrupts the artifact, asserts failed validation preserves
    active project/revision and original package bytes, and sets `Invalid`.
    All pass in debug workspace and release focused runs (`autosave_recovery`
    now 12 tests).
- **Progress/README claim check:** §8.2 now states 12 tests; §8.3 and §8.7
  counts match observed results (456/0/7 workspace, 61/0/1 focused release,
  real-device pass). §8.7 accurately describes the dirty confirmation modal,
  `request_apply_recovery` API guard, async validate-then-apply `apply_slot`,
  `artifact_id`/epoch revalidation, stale-candidate invalidation on
  write/clear/configure/project replacement, and pre-recovery autosave
  invalidation. No false claim found. README unchanged and still accurate.
  M4 remains **IN PROGRESS / NOT ACCEPTED**; §5.1 T1–T6 remain PARTIAL and §5.2
  A1/A2 remain NOT MET/PARTIAL, A3 PARTIAL (not upgraded).

### 8.4 Non-blocking observations (no must-fix defect found)

1. **Fingerprint scope.** `artifact_id` is a documented deterministic
   non-cryptographic 64-bit fingerprint used for drift detection; package
   integrity still relies on the canonical codec checksums. Collision risk is
   negligible for accidental drift but the fingerprint is not a cryptographic
   digest.
2. **External artifact changes are detected at apply time.** In-app artifact
   changes invalidate/refresh immediately; an out-of-band filesystem change is
   detected when re-validation scans at apply, which refreshes/rejects before
   applying rather than proactively refreshing the displayed prompt.
3. **Narrow write/apply TOCTOU remains.** Autosave writes and recovery apply
   run on separate bounded slots. Apply success bumps `latest_seq`/cancels
   queued writes, and an in-flight write that has not passed its pre-rename
   stale check is rejected (covered by the blocked-store test). A write that
   has already passed the pre-rename check can still race the rename with
   apply completion; this is the same inherent check-to-rename window noted
   earlier and does not produce a partially committed artifact.
4. **Silent fail-closed cancellation.** If a same-session autosave write
   completes while a confirmed recovery is validating, write-success
   invalidation clears `pending_apply`/candidate and the apply result is
   discarded without a dedicated UI error completion (state becomes
   `Unavailable`; active session preserved). Fail-closed, but feedback could be
   clearer.
5. **Minor UI flag cleanup.** `start_new_project` does not clear
   `ControlState::pending_recovery_confirmation` (Open/reset paths do); the
   modal is normally blocking, and `render_recovery_confirmation` clears the
   flag if recovery is no longer `Available`, but it does not re-check
   `editor.is_dirty()` before showing/confirming.
6. **Retained earlier limitations:** single recovery slot/artifact; shallow
   check-to-rename race; join-on-drop for autosave/editor workers; per-teardown
   thread spawn; gated physical device/CPAL claims and Remaining M4 scope.

### 8.5 Boundaries and final verdict

- `git diff HEAD --stat -- crates/nes-apu crates/nes-audio-output
  crates/nes-domain crates/nes-engine crates/nes-hardware
  docs/implementation/milestone-1-remediation docs/implementation/milestone-2-*
  docs/implementation/milestone-3-* docs/implementation/milestone-4-independent-qa.md`
  produced no diff; README unchanged; M4 status/A1–A3 unchanged. No production
  code, tests, fixtures, manifests, lockfile, accepted records, or Block 1 QA
  report were modified by this QA pass; only this report was updated.
- **Focused verdict: PASS WITH FINDINGS** — narrow recovery-integrity
  remediation verified in code and deterministic tests; no must-fix defect
  introduced; non-blocking observations listed in §8.4. M4 remains **IN
  PROGRESS / NOT ACCEPTED**.
