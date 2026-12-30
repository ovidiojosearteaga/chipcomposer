# Mandatory Milestone 4 — Independent QA Review of Acceptance Criterion A2

**Date:** 2026-12-29  
**Reviewer:** Independent QA verification session (no implementation ownership)  
**Scope:** Limited exclusively to Mandatory Milestone 4 Acceptance Criterion A2  
**Status:** **A2 verdict: PARTIAL** — see §12. **M4 remains IN PROGRESS / NOT ACCEPTED.** This report does not accept, close, or waive M4, and does not reopen or alter A1, A3, T1–T6, M1, M2, or M3.

## 1. Original A2 wording and governing requirements

Original criterion (`docs/13-development-roadmap.md` §6, line 372), preserved verbatim:

> A2 — Standard/stress fixture UI responsiveness and virtualization targets pass.

Applicable supporting requirements inspected directly:

- `docs/04-non-functional-requirements.md` §1 (lines 6–16): reference desktops;
  standard fixture (5 songs, 32 order rows/song, 64 rows/order, 5 channels,
  32 instruments, 4 DMC samples of 2,033 bytes each = 8,132 bytes, all
  `16L+1`, and 10 minutes of rendered audio); stress fixture (maximum supported
  orders/patterns/effects and the largest permitted DMC bank layout); optimized
  builds for runtime measurements; warm/cold I/O distinction; at least 10
  measured runs for latency/CPU percentiles.
- `docs/04-non-functional-requirements.md` §5 (lines 54–61):
  - NFR-UI-001 (Gate): pointer/keyboard edits update visible state in the next
    rendered frame under the standard fixture; p95 main-thread application work
    below 16.7 ms at 60 Hz on reference systems.
  - NFR-UI-002 (Gate): tracker and arrangement render only visible rows/cells;
    the stress fixture does not create one GUI widget per project event.
  - NFR-UI-004 (Provisional): warm standard-fixture load ≤ 500 ms and save
    ≤ 250 ms on reference SSD systems, with source-WAV copying reported
    separately.
- `docs/12-testing-strategy.md` §7 (lines 193–213) and §8 (lines 215–224):
  optimized/release performance verification, controlled reference hardware for
  release gates, visibility/virtualization GUI tests, editor responsiveness and
  keyboard/pointer behavior.
- `docs/10-hardware-validation-specification.md` (lines 185–197): DMC individual
  length `16L+1` ≤ 4,081, address `$C000 + 64A` in `$C000…$FFC0`; the total
  sample budget is not a universal constant and depends on banking/wrap/driver
  layout; no production driver/layout is approved.
- `docs/01-hardware-research.md` (lines 250–257): `$4012 = $C000 + 64A`,
  `$4013 = 16L+1`; a legal individual sample length does not imply an entire
  16 KiB region is available.
- `docs/15-risks-and-open-questions.md` Q-04 (lines 72–83): release OS/reference
  hardware remains an open owner decision.
- `docs/implementation/milestone-4-progress.md` §13 (lines 1299–1522) and
  `docs/implementation/milestone-4-acceptance-preparation.md` A2/limitations
  entries (lines 101–109, 139–142, 207–215). Historical host numbers recorded
  there were not treated as independently reproduced; §9 below records the
  numbers this review measured.

## 2. Reviewed snapshot, environment, and change boundary

- **Repository:** `/home/ovidio/Projects/chipcomposer`
- **Base commit:** `0dd7280` (`Milestone 4 A 1 Pass`)
- **Working tree:** uncommitted on HEAD; nothing staged/committed/pushed.
- **Changed paths confirmed by `git status --porcelain=v1 -uall`:**
  - `M crates/chipcomposer-gui/tests/common/m4_fixtures.rs`
  - `M crates/chipcomposer-gui/tests/responsiveness.rs`
  - `M docs/implementation/milestone-4-progress.md`
  - `?? crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh`
- **Change boundary verified:** only A2 test fixture/test code, the benchmark
  procedure script, and the §13 progress record changed. No production GUI
  source, Project JSON v2/domain serialization, public API, `crates/nes-*`,
  manifests/`Cargo.lock`, CI, A1/A3/T5/T6 records, or M1–M3 acceptance records
  were modified. `git diff --check` passed (no whitespace errors); diff stat was
  25/1 (`m4_fixtures.rs`), 616/90 (`responsiveness.rs`), 226/0
  (`milestone-4-progress.md`).
- **Host environment:** Arch Linux kernel `7.3.11-rt2-arch1-2-rt` PREEMPT_RT
  x86_64; AMD Ryzen 7 5700U (16 logical CPUs); 21 GiB RAM. System
  `rustc/cargo 1.101.0`; repository `rust-toolchain.toml` pins `1.100.1`, and
  no rustup/pinned toolchain is installed (`rustup` unavailable; `/usr/bin/cargo`
  used). This is a developer host and **not** an approved reference system.

## 3. Fixture definitions and validity findings

### 3.1 Standard fixture

Verified in `crates/chipcomposer-gui/tests/common/m4_fixtures.rs:336–427` and
asserted by `responsiveness.rs:115–163, 484–500`:

- 5 songs; each 1 section with 32 orders; each order 64 rows with all five
  channels assigned; 5 patterns all 64 rows.
- 32 instruments (10 pulse, 8 triangle, 8 noise, 6 DMC referencing the four
  samples).
- 4 DMC samples of 2,033 bytes each (`2033 = 16 × 127 + 1`), 8,132 bytes total;
  source and converted assets are packaged in `fixture.assets`; converted asset
  byte length equals declared `byte_len`; placements are non-overlapping
  `$C000 + index × 0x800` addresses `$C000/$C800/$D000/$D800` within the legal
  `$C000…$FFC0` range.
- The test also asserts zero **errors** (not warnings) from domain/driver
  validation, static hardware validation, and the provisional effect registry
  for both fixtures.
- **Scope note:** the docs/04 §1 “10 minutes of rendered audio” field is not
  built or measured here. This is an audio/real-time workload assigned to
  NFR-AUD-006/Phase 9/M2 audio evidence, not a GUI responsiveness/virtualization
  operation. It is correctly identified as outside A2; it remains unmeasured
  under NFR-AUD-006, not under A2.

### 3.2 Stress fixture

Verified in `m4_fixtures.rs:429–548` and asserted by
`responsiveness.rs:165–218`:

- Domain maxima actually match `crates/nes-domain/src/validation.rs:386–407`:
  65,536 orders/song, 4,096 patterns, 1,024 pattern rows, 1,024 sample records
  of the maximum legal 16L+1 length 4,081 bytes.
- 4 effect columns on Pulse 1/Pulse 2 (Triangle 3, Noise 1, DMC 0) — the GUI's
  supported effect-column range (`tracker.rs` 0..=3). Domain `EffectEvent.column`
  is an arbitrary unique `u8`, so this is the maximum supported by the GUI, not
  a domain-wide maximum; prior Block 3 QA already recorded the same practical
  0..=3 vs domain `u8` distinction as non-blocking.
- 32 instruments, matching the docs/04 standard fixture count. The stress
  fixture definition does not require maximum instruments; domain max is 1,024
  (`MAX_INSTRUMENTS_PER_PROJECT`), so Instruments mode is not stress-tested at
  domain maximum. This is an explicit, honest scope limitation (not an A2
  regression).
- DMC records use synthetic `"00" × 32` hashes, no packaged assets, overlapping
  placements `0xC000 + (index % 64) × 64` (range `$C000…$CFC0`, 64-aligned, within
  the legal `$C000…$FFC0` range), and 1,024 × 4,081 bytes cannot fit disjointly
  in the 16 KiB `$C000…$FFFF` CPU window. The fixture is honestly documented as
  structural UI only and **not** a hardware-valid largest-bank package fixture
  (`m4_fixtures.rs:1–18, 429–439`), consistent with docs/10 §5.5 and the absence
  of an approved production driver/layout.
- The validation test checks only errors from the in-memory validators; it does
  not attempt to save/load the stress fixture as a package (which would fail
  because assets are absent). That limitation is disclosed; no package-validity
  claim should be inferred from `fixture_definitions_match_docs_04_contract_and_domain_validation`.

## 4. Virtualization and no-widget-per-project-event evidence

Source inspection confirmed the claimed bounded rendering paths:

- Tracker: `crates/chipcomposer-gui/src/tracker.rs:1698–1831` uses
  `show_rows(ui, TRACKER_ROW_HEIGHT, total_rows, ...)`; widgets/AccessKit cells
  are created only for the returned visible row range.
- Arrangement order matrix: `crates/chipcomposer-gui/src/app.rs:2653–2736` uses
  `show_rows` over `section.orders.len()` (65,536) and computes each visible
  timeline row via `arrangement::order_timeline_row` (`arrangement.rs:175–209`),
  avoiding the full 65,536-entry `order_timeline` vector allocation. The
  per-visible-row computation and `section_totals` are still O(order count)
  loops per frame, but bounded computations with no per-event widgets/allocation.
- Arrangement pattern-assignment picker: `app.rs:2835–2903` uses `show_rows`
  when compatible patterns exceed six (4,092 Pulse-1 patterns in the stress
  fixture); <= 6 remains a small inline list.
- Pattern browser: `app.rs:3175–3188` uses `show_rows`; arrangement use-count and
  limited-occurrence summaries are cached by `(session_id, revision)` in
  `arrangement.rs:16–108`.
- Piano roll: `piano_roll.rs:1395–1430` uses `show_rows` for the pattern picker;
  note widgets are generated only for blocks whose rect intersects the clip rect
  (`piano_roll.rs:1810–1864`).
- Samples mode: `app.rs:1339–1393` uses `show_rows` over `project.samples.len()`.

Reproduced stress virtualized counts from the release run (`responsiveness.rs`
and script, identical across all 10 runs): tracker cells `100/20480`, order rows
`2/65536`, piano-roll note widgets `20` (for ~513 note events in the dense
1,024-row pattern), arrangement assignment controls `8` (for 4,092 compatible
patterns), total accessibility nodes `627` (< 1,500), Samples-mode nodes `168`
(< 400) for 1,024 samples, Instruments-mode controls `32` (≤ 32). No
one-widget-per-project-event regression was observed.

## 5. Edit-next-frame responsiveness evidence (NFR-UI-001)

`standard_fixture_keyboard_and_pointer_edits_update_visible_state_next_frame`
(`responsiveness.rs:523–669`) genuinely drives input, not just idle frames:

- Standard fixture loaded through the file store; tracker focus requested;
  1280×2000 harness for pointer hit-testing.
- Keyboard navigation moves selection from row 0 to row 1 and verifies focus is
  on `cell_widget_id(1, Pulse1, CellField::Note)`.
- Eight keyboard note edits (`C-4`…`C-5`) start entry with Enter, inject
  `Event::Text`, commit with Enter; each asserts entry content, advancing
  selection, canonical storage in pattern row via `format_note_event`, and a
  visible AccessKit label `Selected cell: Pulse 1 row <next> Note` after the
  commit frame.
- A non-advancing keyboard clear (Home, Delete) verifies the rendered/accessible
  cell label `Tracker cell Pulse 1 row 0000 Note: ---` after the edit frame.
- Pointer move/press/release on a visible Pulse 2 cell verifies selection
  channel/row/field changed and the next frame’s visible label
  `Selected cell: Pulse 2 row 0002 Note = ---`.
- 32 timed edit/navigation frames; release p95 measured in this review:
  `3.666263 ms` (direct `--nocapture` run, responsiveness binary running tests
  concurrently) and `1.9923 ms` (single-threaded benchmark script run), both well
  below the 16.7 ms gate. Threshold assertion is active only in optimized builds.

## 6. Benchmark protocol and reproducibility

- `standard_and_stress_fixture_ten_run_release_benchmark`
  (`responsiveness.rs:671–779`) is release-only (`if cfg!(debug_assertions) {
  return; }`), runs the standard fixture measurement 10 times and the stress
  fixture measurement 10 times in one optimized test, prints per-run lines and
  min/median/p95/max aggregates for standard frame p95, first/warm open, save,
  and stress frame p95, and asserts every run against the thresholds and count
  stability. Debug workspace runs execute no measurements (documented).
- The `first_open`/`warm_open` distinction is fresh-editor-first-open vs
  repeat-open, both with warm OS page cache; save is also warm. True cold cache
  is **not** measured. This is explicitly documented in test comments,
  `milestone-4-progress.md` §13.5/§13.6, and the script; it is not claimed as a
  cold-I/O measurement.
- `crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh` (executable,
  `bash`) captures timestamp, uname/kernel, CPU model/count, memory, rustc/cargo
  versions, `rust-toolchain.toml` pin, git HEAD/worktree status, build profile,
  and exact command; runs the release responsiveness test with
  `--nocapture --test-threads=1`; logs to a configurable output directory; and
  preserves the test exit code. Reproduced exit 0 with host environment captured
  and log at `/tmp/opencode/chipcomposer-a2-benchmark/responsiveness.log`.
- The script correctly separates host/developer evidence from approved
  reference-desktop evidence and notes the warm-cache limitation.

## 7. Reference-hardware qualification and missing prerequisites

Repository inspection found **no approved reference desktop definition,
reference-rig matrix, or approved formal performance baseline**:

- `docs/04` §1 requires Phase 0 to define Windows/macOS/Linux reference desktops
  (CPU/RAM/OS/audio API/device/build profile).
- `docs/13` Phase 0 remains NOT EXITED; `docs/15` Q-04 remains open; `docs/12`
  §7 states release gates run on controlled reference hardware and shared CI
  timings are informational.
- Search across `docs/`, `crates/`, and `.opencode/` found no approved rig or
  baseline artifact; the only performance baseline records are the M2 C4
  audio-callback host baseline (different scope) and M4 host responsiveness runs.

Missing prerequisites to convert host evidence into approved reference-gate
evidence: (1) owner-approved reference desktops/OS versions for Windows, macOS,
and Linux including CPU/RAM/audio device/build profile; (2) execution of the
documented ≥10-run procedure on those rigs under controlled load; (3) controlled
cold and warm I/O load/save measurements (fresh boot or explicit cache drop);
(4) resolution of the `rust-toolchain.toml` 1.100.1 pin (install pinned toolchain
or record an owner waiver); and (5) for strict reading of the stress-fixture
definition, an approved production driver/mapper layout or explicit owner scope
acceptance of the structural/synthetic stress DMC fixture. None of these is
inventable in a QA review.

## 8. Change-boundary and non-regression assessment

- The A2 slice changed no production source; the existing virtualized tracker,
  arrangement, piano roll, and Samples paths already met the host targets after
  prior F1 remediation (order-timeline allocation/picker virtualization/cached
  summaries present in committed source).
- Existing standard/stress test assertions were preserved and strengthened by
  the shared helpers; no test was removed.
- No dependency, manifest, lockfile, CI, format, domain, engine, APU, export, or
  acceptance-record modification was found. No unrelated formatting churn.

## 9. Exact commands and independently reproduced results

Commands were run from `/home/ovidio/Projects/chipcomposer` on the host described
in §2. `cargo` used system toolchain `1.101.0` because pinned `1.100.1` is
unavailable.

| Command | Independent result |
|---|---|
| `cargo fmt --all -- --check` | **PASS** (exit 0) |
| `cargo check --workspace --locked` | **PASS** (exit 0, finished dev profile) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** (exit 0, no warnings) |
| `cargo test --workspace --locked --no-fail-fast` | **PASS** — **521 passed, 0 failed, 7 ignored** (exit 0) |
| `cargo test -p chipcomposer-gui --release --locked` | **PASS** — **129 passed, 0 failed, 1 ignored** (exit 0; ignored real-device playback test) |
| `cargo test -p chipcomposer-gui --release --locked --test responsiveness -- --nocapture` | **PASS** — **5 passed, 0 failed** (exit 0; measurements below) |
| `CHIPCOMPOSER_M4_BENCH_OUT_DIR=/tmp/opencode/chipcomposer-a2-benchmark bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh` | **PASS** (exit 0; environment captured; 5 passed) |

### 9.1 Reproduced release responsiveness measurements

Direct `--nocapture` run (test binary tests run in parallel by default):

- Standard single run: `load_first=902.422µs`, `load_warm=1.0889ms`,
  `save=1.417225ms`, `p95_frame=1.683182ms`, tracker cells `100/1280`.
- Stress single run: `p95_frame=2.167742ms`, tracker cells `100/20480`, order
  rows `2/65536`, note widgets `20`, assignment controls `8`, a11y nodes `627`,
  Samples-mode nodes `168`, Instruments controls `32`.
- Edit responsiveness: `frames=32`, `p95_frame=3.666263ms`.
- 10-run standard frame p95: min `1.095814ms`, median `1.142329ms`, p95/max
  `2.181082ms`; first open p95 `884.473µs`; warm open p95 `1.106011ms`; save p95
  `1.559911ms`.
- 10-run stress frame p95: min `1.817347ms`, median `1.853455ms`, p95/max
  `1.874338ms`. Counts identical in all 10 runs.

Benchmark script single-threaded run:

- Standard single run: `load_first=533.52µs`, `load_warm=489.729µs`,
  `save=772.099µs`, `p95_frame=979.877µs`, tracker cells `100/1280`.
- Stress single run: `p95_frame=1.816928ms`, tracker cells `100/20480`, order
  rows `2/65536`, note widgets `20`, assignment controls `8`, a11y nodes `627`,
  Samples-mode nodes `168`, Instruments controls `32`.
- Edit responsiveness: `frames=32`, `p95_frame=1.9923ms`.
- 10-run standard frame p95: min `978.48µs`, median `1.020245ms`, p95/max
  `1.174316ms`; first open p95 `607.412µs`; warm open p95 `512.149µs`; save p95
  `817.426µs`.
- 10-run stress frame p95: min `1.730395ms`, median `1.785639ms`, p95/max
  `1.795836ms`. Counts identical in all 10 runs.

All reproduced thresholds are far below NFR-UI-001 (16.7 ms) and provisional
NFR-UI-004 (500 ms load / 250 ms save). Host-load/concurrency variance is
visible (e.g., edit p95 3.67 ms direct vs 1.99 ms single-thread); no run
approached the gate.

## 10. Requirement classification matrix (A2 only)

| Applicable requirement | Classification | Independent justification |
|---|---|---|
| A2 wording — standard/stress UI responsiveness and virtualization targets | **PARTIAL** | Deterministic implementation/host evidence passes; reference-system gate, cold I/O, and hardware-valid stress DMC bank layout are not evidenced. |
| docs/04 §1 standard fixture structural fields (5 songs, 32 orders/song, 64 rows/order, 5 channels, 32 instruments, 4 × 2,033 B = 8,132 B, all 16L+1) | **PASS** | Fixture and assertions verified in `m4_fixtures.rs:336–427`, `responsiveness.rs:115–163`; packaged assets present; measured structure consistent. |
| docs/04 §1 standard fixture “10 minutes of rendered audio” | **NOT APPLICABLE (to A2)** | Audio/real-time workload governed by NFR-AUD-006 / Phase 9 / M2 audio evidence, not a GUI responsiveness/virtualization operation. Remains unmeasured under NFR-AUD-006; not waived. |
| docs/04 §1 stress fixture maximum orders/patterns/rows/effects | **PASS (with scope notes)** | 65,536 orders, 4,096 patterns, 1,024 rows, 4 GUI-supported effect columns match domain maxima / GUI column range; domain arbitrary `u8` effect columns and 1,024-instrument stress are outside this fixture scope. |
| docs/04 §1 stress fixture “largest permitted DMC bank layout” | **PARTIAL** | Fixture covers maximum 1,024 sample records × max 4,081-byte 16L+1 lengths with legal aligned addresses, but uses synthetic hashes, overlapping placements, no assets; not a hardware-valid bank/package. Driver/layout not approved (docs/10), so no hardware-valid largest bank is definable from current contracts. |
| NFR-UI-001 edit → visible state in next rendered frame (standard fixture) | **PASS** | New test drives keyboard entry/clear and pointer selection, asserts canonical storage and next-frame rendered AccessKit labels/selection; no longer idle-only. |
| NFR-UI-001 p95 main-thread app work <16.7 ms at 60 Hz **on reference systems** | **PARTIAL** | Release host p95 1.68–2.18 ms and edit p95 1.99–3.67 ms pass threshold; no approved reference system exists (Phase 0/Q-04), so the reference-system gate itself is unproven. |
| NFR-UI-002 visible-only rows/cells; no one-widget-per-project-event in stress fixture | **PASS** | Source `show_rows`/clip-intersection paths verified; stress counts 100/20480 cells, 2/65536 order rows, 20 note widgets, 8 picker controls for 4,092 patterns, 168 Samples nodes for 1,024 samples, 627 total a11y nodes. |
| NFR-UI-004 provisional warm load ≤500 ms / save ≤250 ms on reference SSD | **PARTIAL** | Warm host measurements sub-millisecond to ~1.6 ms pass; provisional target not verified on reference SSD, and true cold cache was not measured. |
| docs/04 §1 optimized builds + ≥10 measured runs for latency/CPU percentiles | **PASS** | Release-only 10-run-per-fixture protocol reports per-run and min/median/p95/max; verified independently for both fixtures; threshold assertions only in optimized builds. |
| docs/04 §1 warm/cold I/O distinction | **PARTIAL** | Only warm page-cache I/O measured (`load_first` and `load_warm` are both warm; save warm); cold-cache procedure not executed, but honestly documented in progress §13.5/§13.6, script, and test comments. |
| docs/04 §1 reference desktops (Windows/macOS/Linux CPU/RAM/OS/audio/device/build) | **NOT MET (external prerequisite)** | No approved reference desktop definition/baseline exists in repository; Phase 0 not exited; docs/15 Q-04 open. Host is not an approved reference system. |
| docs/12 §7/§8 applicable GUI/performance verification | **PARTIAL** | Optimized timing assertions, virtualization, and GUI input tests are present and pass; controlled reference-hardware release-gate execution is absent. |

## 11. Findings

### Must-fix findings

- **M1 — Documentation-only hardware-window error (non-behavioral).**
  `crates/chipcomposer-gui/tests/common/m4_fixtures.rs:435–436` states that
  1,024 maximum-length samples cannot be placed disjointly in the “64 KiB
  `$C000` window”. The NES CPU address window `$C000…$FFFF` is **16 KiB**, not
  64 KiB (`docs/01-hardware-research.md:257`; `docs/10-hardware-validation-specification.md:197`
  likewise refers to the 16 KiB non-universal total budget and driver banking).
  Correct the comment to the 16 KiB address window / driver-banked memory. This
  does not affect fixture logic or A2 measurement validity (the overlap
  conclusion remains true: 1,024 × 4,081 bytes far exceeds either window), so it
  requires no behavior/test change. No functional or test-code must-fix defect
  was found in the new A2 implementation.

### Non-blocking findings / observations

1. **Cold-cache I/O is not measured.** `first_open` vs `warm_open` distinguishes
   fresh-editor open from repeat open, both on warm page cache. The limitation is
   honestly documented; if strict docs/04 §1 I/O evidence is required, a
   controlled cold-cache run on an approved rig is needed.
2. **Stress DMC fixture is structural/synthetic.** Synthetic hashes, overlapping
   placements (`$C000…$CFC0`), no package assets, and no package save/load
   round-trip; it is not a hardware-valid largest-bank fixture. Validation test
   asserts zero **errors** only, not warnings, and Composer mode allows missing
   assets. This matches docs/10’s driver/mapper-dependent budget and must remain
   labeled as structural UI evidence.
3. **Instruments mode only exercises 32 instruments**, below domain maximum
   1,024. The docs/04 stress fixture wording does not require a maximum-instrument
   case, so this is a scalability-coverage note, not a failing requirement.
4. **Effect-column scope.** Fixture exercises 4 GUI-supported columns; domain
   `EffectEvent.column` allows unique arbitrary `u8`, so “maximum supported
   effects” is satisfied only in the GUI’s 0..=3 practical range (consistent with
   prior Block 3 QA note).
5. **10-minute rendered-audio workload remains outside A2** and is not executed
   anywhere in this GUI suite; it remains an NFR-AUD-006/audio-lane item. Do not
   treat this report as evidence for NFR-AUD-006.
6. **Timing tests are host/concurrency sensitive.** The required release command
   runs the five responsiveness tests in parallel by default; the benchmark
   script pins `--test-threads=1` for reproducibility. Debug runs of the 10-run
   benchmark return immediately without printing a skip marker (documented in
   code), so debug “pass” is not a timing measurement.
7. **Edit test strength nuance.** For the eight committed notes, the test asserts
   canonical pattern storage plus the next-row selected-cell summary, while
   rendered edited cell text is asserted for the row-0 clear. The pointer and
   clear checks do verify visible state update next frame; this is adequate but
   could also assert the committed row’s rendered cell label directly.
8. **Arrangement order computations remain O(order count) per frame**
   (`section_total_rows` and `order_timeline_row` scan orders; no full timeline
   allocation and no per-event widgets). Stress p95 passes comfortably; noted as
   an optimization opportunity rather than an A2 defect.
9. **Progress documentation pointer.** `milestone-4-progress.md` §13.8 says the QA
   report is pending insertion; this report is now written, but per scope this
   review did not modify the progress file.

## 12. Remaining limitations and final independent A2 verdict

Confirmed limitations that remain open and cannot be repaired by the A2
implementation alone:

- No owner-approved reference desktops / formal performance baseline (Phase 0
  NOT EXITED; docs/15 Q-04). All timing numbers are developer-host evidence.
- True cold-cache load/save I/O not measured; only warm page cache.
- Host toolchain is system `1.101.0`; repository pin `1.100.1` unavailable.
- Stress DMC “largest permitted bank layout” cannot be represented without an
  approved production driver/mapper layout (docs/10); current fixture is
  structural/synthetic and not a validated package.
- 10-minute rendered-audio workload is an audio/NFR-AUD-006 item outside A2 and
  is not evidenced here.
- Instruments mode remains scoped to the 32-instrument fixture.

**Final independent A2 verdict: PARTIAL.**

Rationale: The new A2 slice genuinely closes prior evidence gaps for
edit-to-visible-frame behavior (NFR-UI-001 deterministic behavior), fixture
structural validation, and the docs/04 §1 ≥10-run optimized-build protocol, and
re-verifies bounded virtualization with no one-widget-per-project-event
regression. However, A2’s supporting docs/04 §1 / NFR-UI-001 / NFR-UI-004 scope
still requires approved reference-system evidence (absent external prerequisite)
and a complete warm/cold I/O protocol, and the stress fixture’s “largest
permitted DMC bank layout” is an honest structural/synthetic limitation rather
than a hardware-valid package. These are missing coverage/external-reference
evidence and one minor documentation correction (M1), not a failing functional
implementation defect. A2 therefore remains **PARTIAL**, not PASS, and no verdict
is assigned to M4; **M4 remains IN PROGRESS / NOT ACCEPTED**.

---

## 13. Addendum (2026-12-29 follow-up): M1 resolution

**Scope:** Independent follow-up limited to verifying the M1 documentation
correction and recording its resolution. No other criterion was reopened.

**Snapshot checks performed:**

- `git status --porcelain=v1 -uall` shows the same four A2 working-tree paths as
  the original review plus this QA report:
  - `M crates/chipcomposer-gui/tests/common/m4_fixtures.rs`
  - `M crates/chipcomposer-gui/tests/responsiveness.rs`
  - `M docs/implementation/milestone-4-progress.md`
  - `?? crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh`
  - `?? docs/implementation/milestone-4-a2-independent-qa.md`
- Diff-stat comparison against the reviewed snapshot: only
  `m4_fixtures.rs` changed (one additional comment line; 26/1 vs 25/1);
  `responsiveness.rs` remains 616/90 and `milestone-4-progress.md` remains 226/0.
  No production source, test logic, fixture data, manifest/lockfile, or other
  documentation was changed since the original review. Nothing is staged,
  committed, or pushed.
- `crates/chipcomposer-gui/tests/common/m4_fixtures.rs:429–440` now reads:

  > 1,024 maximum-length samples cannot be placed disjointly in the 16 KiB
  > `$C000…$FFFF` CPU address window (driver-banked layouts are driver/mapper
  > dependent and no production driver/layout is approved), and the true
  > "largest permitted DMC bank layout" requires an approved driver/layout
  > (docs/10). No hardware-valid bank/package claim is made.

**M1 resolution:** **RESOLVED.** The incorrect “64 KiB `$C000` window” statement
has been corrected to the 16 KiB `$C000…$FFFF` CPU address window and now
explicitly notes driver/mapper-dependent banking, consistent with
`docs/01-hardware-research.md:257` and `docs/10-hardware-validation-specification.md:197`.
The change is documentation-only; no test/fixture behavior changed, so the
reproduced command results and measurements in §9 remain applicable and did not
need to be re-run for this follow-up.

**Remaining must-fix defects:** **None identified.**

**Final independent A2 verdict:** **PARTIAL (unchanged).** The M1 documentation
correction removes the only must-fix finding but does not supply the missing
external reference-hardware baseline, controlled cold-cache I/O evidence, or a
hardware-valid largest DMC bank layout (driver/layout-dependent). All
non-blocking findings and limitations in §11–§12 remain visible and unchanged.
**M4 remains IN PROGRESS / NOT ACCEPTED.**
