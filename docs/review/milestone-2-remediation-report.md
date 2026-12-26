# Milestone 2 Remediation Report

- **Date:** 2026-12-22
- **Status:** **BLOCKED**
- **Scope:** One bounded remediation cycle for the M2 independent audit findings
  C-01, H-01–H-05, and M-01–M-03, against the five acceptance criteria in
  `docs/13-development-roadmap.md` §4.
- **Decision boundaries:** Milestone 1 remains accepted and closed. ADR-006
  remains provisional. No analog/physical-console identity, full CPU/DMC DMA
  scheduling, production hardware certification, M2 acceptance, or M3 start is
  claimed or authorized by this report.

## Owner-decision addendum (2026-12-22)

The explicit owner decisions following review of
[`docs/review/m2-owner-decision-package.md`](m2-owner-decision-package.md) are
recorded in
[`docs/implementation/milestone-2-owner-decisions.md`](../implementation/milestone-2-owner-decisions.md).
This addendum controls where the report below described the DMC dispositions as
pending:

- The 18 service-policy, 90 reset/output-unit phase, and seven fixture-horizon
  records are accepted as non-tracker-critical limitations/insufficient
  evidence within the owner-approved APU-side scope. The exact comparator still
  fails with all 115 records; they remain intact, and no hardware truth is
  claimed.
- Direct APU-level replay of unchanged v1 is approved for the M2 comparison,
  including all writes and the cycle-2,500,000 `$4015` status read with its
  `open_bus=0x20` input; CPU-emittability is not required for this comparison.
  The bounded independent reference feasibility study is authorized, but
  integration is not.
- Criterion 5 requires independent digital comparison of all five channels and
  the combined nonlinear mixer, plus reproducible PCM/filter comparison with
  controlled, fixture-specific tolerances. No numeric tolerance is set.
- The source-only candidate study found two unvalidated Rust options but no
  selected or COMP-3-verified reference; reported commit identifiers conflict
  and require reconciliation. Independent QA and Hardware Research follow-up
  reviews of the study record are complete; no current reference path satisfies
  COMP-3. No candidate build or Criterion 5 composition comparison was
  authorized.
- The five acceptance criteria remain unchanged. Overall M2 remains **BLOCKED**;
  M1 remains accepted/closed, the callback baseline remains limited to its
  documented workload/environment, ADR-006 remains provisional, and M3 remains
  prohibited.

## 1. Executive outcome

The DMC byte/bit sequencing, DMC IRQ status side effects, DMC disable/re-enable
behavior, and same-cycle frame IRQ read race were corrected. The implementation
adds NTSC/PAL channel, frame, mixer, DMC, and edge regression coverage. A
test-only instrumentation path measured the actual CPAL callback for two
optimized 48 kHz runs, including callback allocations, execution timing,
callback-thread/process CPU, backend-reported latency, buffer configurations,
and CPAL error/Xrun callbacks.

These results do **not** close Milestone 2. The previously pinned ROM tests
were run in MesenCE, not against ChipComposer's APU. The final closure phase has
since added a pinned, isolated rsemu DMC reference generator and attempted an
identical-input ChipComposer DMC comparison. The initial comparison reported 128
exact NTSC/PAL DMC timing/status/fetch mismatch records. Hardware Research then
identified a sourced DMC timer-grid/`$4010` discrepancy, and the owner
authorized its focused correction. The corrected APU passes focused timer-grid
tests, but the exact rsemu comparison still reports 115 timing/status/fetch
mismatch records; the 128-record result is historical pre-correction evidence.
Hardware Research classified the 115 post-correction records as reference
service-policy, reset/output-unit phase, and fixture-horizon differences; this
does not establish that either model is hardware truth. Subsequent owner
decisions accepted these records as non-tracker-critical within the documented
APU-side scope while preserving the exact failing comparison and all records.
The first post-correction
no-fail-fast workspace test run initially had three failed targets: the rsemu
differential and v1/v2 composition tests' local Trace PCM hashes after the APU
timing change. The owner authorized a full exact own-golden refresh for both
versions; Sequencing has completed it, preserving event schedules, timeline
hashes, and exact comparison/determinism assertions. Both `nes-engine` M2 tests
now pass on the refreshed local goldens. This is not independent reference
evidence.
The MesenCE pulse-only trace has an exact
local `nes-apu` differential at five checkpoints in both regions (20 channel
outputs matched), but does not establish full APU/composition parity. A
synthetic five-channel composition renders locally in both regions; the owner
approved and Sequencing implemented an additive v2 timing projection with local
own-goldens. Sequencing's instruction-level review found that 95 adjacent event
pairs are only one CPU cycle apart; that fact alone does not establish every
interval is impossible, but the v2 schedule includes different-address writes
`$4017` at cycle 13 and `$4011` at cycle 14, so it remains non-emittable as
listed (`crates/nes-engine/tests/fixtures/m2_representative_composition_v2/composition.json:84–94`)
and local-only. The owner has now approved direct APU-level replay of
unchanged v1 for the comparison, without a CPU-emittability requirement, and
authorized a bounded reference feasibility study. No independent composition
comparison exists yet. A bounded source-only study has since identified
TetaNES and RustyNES as unvalidated Rust harness options; neither has exact-v1
execution evidence, and neither is selected or established as meeting COMP-3.
Reviewers reported conflicting Git commit identifiers for both, requiring
reconciliation before further evaluation. Bounded QA and Hardware Research
follow-up reviews found no existing reference path satisfying COMP-3. The study
did not authorize integration.
The owner-approved actual-CPAL baseline remains limited to its documented,
silent workload/environment and is not reopened here. Accordingly the five
criteria are not all supported and M2 remains **BLOCKED**.

The initial owner decision recorded for this cycle (2026-12-22) approves the
two-run optimized 48 kHz callback baseline for the tested
workload/environment. That approval remains limited; it is not a general
performance budget or approval of Milestone 2.

The original bounded evidence plan used the version-pinned MesenCE pulse route
only after validating generated-ROM write cycles/checkpoints, retained
`rsemu-dev-nes` 0.2.2 with exact `rsemu-core` 0.2.3 solely as an isolated
DMC-only oracle, and used a synthetic two-phrase composition in NTSC and PAL.
The later owner decision explicitly approves exact direct APU replay of the
unchanged v1 composition schedule and authorizes only feasibility research for
an independent reference. The DMC oracle is not a production dependency or APU
selection. `BandLimitedBox4` remains provisional. These scope authorizations
are not M2 acceptance.

The owner directed that v2 remain local-only; no additional composition
schedule retiming or non-DMC projection is authorized. Criterion 5 remains
blocked until the approved exact-v1 replay has suitable independent-reference
evidence. The new feasibility authorization does not authorize implementation
or integration.

The prior Rust Architect and independent QA reviews and current closure-phase
reviews are recorded separately in §6; none constitutes owner acceptance.
Earlier focused QA and Rust Architect reviews have run; Hardware Research,
Sequencing, and independent QA have reviewed the DMC correction, residual
comparison, v2 metadata correction, and authorized golden refresh. Final QA
follow-up is complete. No new
M3 work was started. Pre-existing Phase 3
prototype code remains a historical, pre-gate implementation, not Milestone 3
acceptance.

## 2. Finding disposition

| Finding | Disposition in this cycle | Evidence / remaining limit |
|---|---|---|
| C-01 | **Corrected** | DMC shift-register bytes are consumed LSB-first over eight output clocks; bytes are not overwritten on each timer clock. Tests cover distinct bytes, all bit clocks, fetch count/timing, sample end, empty-buffer intervals, and wrap. |
| H-01 | **Corrected** | `$4015` reads report DMC IRQ without clearing it; `$4015` writes and clearing `$4010.7` clear it. Old read-clears assertion was replaced. |
| H-02 | **Corrected** | Disabling stops further reader fetches but preserves the output level, sample buffer, shifter, and timing for already buffered output; re-enable behavior is tested. |
| H-03 | **Owner disposition recorded; exact comparator still fails** | The owner accepted the 18 service-policy, 90 reset/output-unit phase, and 7 fixture-horizon records as non-tracker-critical within the APU-side scope. The 115 exact records remain unchanged and visible; the comparator does not pass, and no hardware conformance is claimed. See the owner decision record. |
| H-04 | **Limited baseline approved; acceptance remains scoped** | Two actual-callback release runs recorded zero steady-state allocations and performance metrics. The owner approved this baseline for its measured workload/environment; limitations are listed in §5. |
| H-05 | **Not met; bounded study and follow-up reviews complete** | Direct APU replay of unchanged v1 is approved. The source-only study identified two unvalidated Rust options, but no candidate is selected or validated; QA and Hardware Research found no existing path satisfying COMP-3. No independent all-channel/combined-mixer or PCM/filter comparison/tolerance exists. |
| M-01 | **Corrected** | Same-cycle `$4015` read at frame IRQ assertion returns the IRQ and leaves it pending; later read clears it. NTSC/PAL assertion cycles are tested. |
| M-02 | **Scope corrected; full DMA timing explicitly deferred** | The observer reports modeled APU-side DMC reader fetch events, not stall duration, CPU-bus arbitration, OAM-DMA interaction, DMA phases, or game-cycle timing. Batched/fine-grained fetch event traces are compared. |
| M-03 | **Coverage expanded** | Added NTSC/PAL traces for pulse/triangle, noise period table, 31/93-step short-noise cases, all DMC rate indices, frame boundaries/race, mixer, and rational sample phase. This is local regression coverage, not external hardware conformance. |

## 3. Five roadmap criteria

| # | Criterion | Current status | Evidence and remaining gap |
|---|---|---|---|
| 1 | All base channel/frame/mixer unit tests pass NTSC/PAL. | **Test evidence: PASS for this scope; independent QA confirmed.** | The final QA no-fail-fast workspace run reported 286 passed, 1 failed, and 1 ignored; the only failure was the exact rsemu DMC comparator. The APU channel/frame/mixer and region-matrix tests passed. `region_matrix.rs` covers documented region-sensitive paths. Passing tests do not themselves establish external hardware conformance. |
| 2 | Chosen versioned ROM/trace scope passes or Phase 2 cannot exit with unresolved tracker-critical discrepancy. | **Owner disposition recorded; exact comparator still fails.** | The 115-record comparison remains an exact failure, with no cycle shift, normalization, exclusion, or fixture change. The owner accepted its 18 service-policy, 90 reset/output-unit phase, and 7 horizon records as non-tracker-critical limitations/insufficient evidence within the approved APU-side scope. This is not a comparator pass or a hardware-conformance claim; full CPU/DMA arbitration remains out of scope. |
| 3 | Offline and manually stepped RT output identical across block partitions. | **Test evidence: PASS; independent QA confirmed.** | The named `nes-engine` integration test `offline_and_manual_stepping_are_block_partition_invariant` and related renderer tests passed in the final independent QA workspace run. This remains the tested fixture/timeline scope, not device-output equivalence. |
| 4 | Steady-state callback allocation guard reports zero; initial latency/CPU/xrun baseline approved. | **PASS for the measured baseline and its limited scope.** | Two optimized release runs of the actual CPAL callbacks recorded zero allocation/deallocation activity and zero CPAL-reported errors/Xruns for each accepted configuration. The owner approved this two-run 48 kHz baseline for the tested workload/environment, with limitations recorded in §5. The workload was silent; PulseAudio's explicit requested 48 kHz selection failed negotiation; CPAL exposes no backend-internal server Xrun counter. This is not a general active-composition, cross-platform, backend-Xrun, or universal performance guarantee. |
| 5 | Representative composition render matches established reference under documented digital/filter comparison. | **BLOCKED; no existing reference path satisfies COMP-3.** | Direct APU replay of unchanged v1 is approved. The eventual evidence must compare all five channel outputs and combined nonlinear mixer, plus reproducible PCM/filter output with justified fixture-specific tolerances. QA and Hardware Research reviewed the source-only study; rsemu is DMC-only, MesenCE is pulse-only, local own-goldens are not independent, and neither Rust candidate was executed. No composition comparison or tolerance is established. `BandLimitedBox4` remains provisional. |

## 4. Pinned external ROM/emulator evidence (supplementary only)

### Sources and artifacts

- ROM corpus: `christopherpow/nes-test-roms`, commit
  `95d8f621ae55cee0d09b91519a8989ae0e64753b`.
- Downloaded source archive SHA-256:
  `78aab1d5e5d1fb717fd4200c0525ec08a32e4c7e4094590cb6ace95a8ae81d7f`.
- Emulator: MesenCE release `2.2.1`, source commit
  `20ba206cef5ba207c21203176d02cb9f43dda9fb`.
- Linux release archive SHA-256:
  `c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f`.
- The ROM collection has no repository-wide license grant; artifacts were
  acquired only into `/tmp/opencode/chipcomposer-m2-evidence` and are not
  committed or redistributed. MesenCE is used as an external verification
  executable, not linked into ChipComposer.
- The pinned source/archive and extracted ROM/emulator artifacts remain under
  `/tmp/opencode/chipcomposer-m2-evidence/`; per-ROM emulator stdout logs are
  named `*.mesence.log` in that directory. The status Lua scripts are also
  retained there as `blargg-final-result.lua` and `pal-result.lua`. These are
  external working artifacts, not committed repository fixtures.

### Executed ROM results

`Mesen --testRunner` was run with explicit region flags and a local Lua status
probe. For the NTSC Blargg single-ROM tests, the probe watches writes to `$6000`
and stops with `status + 1` on the second status write (initial `$80`, then
terminal result); Mesen exit code `1` therefore means test result `$00`/pass.
For PAL ROMs, the probe reads the documented result byte at `$F8` after 300
emulated frames; Mesen exit code `1` means pass. Timeout/no result is not pass.
The runner is headless and audio-disabled.

| Region | ROM | Mesen exit / result | ROM SHA-256 |
|---|---|---:|---|
| NTSC | `apu_test/rom_singles/1-len_ctr.nes` | 1 / pass | `aacf86c1d773badd11392e54506a43a06a3dd0b67a4c255909d1daf770a4a1e2` |
| NTSC | `apu_test/rom_singles/2-len_table.nes` | 1 / pass | `c002ff1483b4dfb36a6eb004d49739cd58a2dff16e0bac167d5a7c12235caeeb` |
| NTSC | `apu_test/rom_singles/3-irq_flag.nes` | 1 / pass | `dd888551665937391a2d691b1f96d1858316dbfce4951306146e9e396367f079` |
| NTSC | `apu_test/rom_singles/4-jitter.nes` | 1 / pass | `bff573d72d0f134fe307f0bb8b968b8d2ffdb85e8aadad9c152839068d6db32a` |
| NTSC | `apu_test/rom_singles/5-len_timing.nes` | 1 / pass | `4d88f8cc0b21303dc151af4d0f4169d79284634a73082d7ea1ae5cfafedd1e46` |
| NTSC | `apu_test/rom_singles/6-irq_flag_timing.nes` | 1 / pass | `fc1daff82dd1a49c7c1242392ffbf1c6f44fb70156868582117f2a844cc4dffd` |
| NTSC | `apu_test/rom_singles/7-dmc_basics.nes` | 1 / pass | `547324867ee0ba2aa11401001d8d1288530aa4e0ecaaac1667ce79980a388ec1` |
| NTSC | `apu_test/rom_singles/8-dmc_rates.nes` | 1 / pass | `5d9a79a505b37fa277cacc95a362f7e2a56e59ace7a698213d78432cc06a8867` |
| PAL | `pal_apu_tests/01.len_ctr.nes` | 1 / pass | `5e4a07738703232dfefce6a26f12da304f333008c60224b27e7fbadf4a7cdc0c` |
| PAL | `pal_apu_tests/02.len_table.nes` | 1 / pass | `ac5537885469a85e733df1a7a6a0a76a76f157f080c60d04f1128902a45423d4` |
| PAL | `pal_apu_tests/03.irq_flag.nes` | 1 / pass | `e0c04111c61d0fc671990c5c3ac6cb7f57082ad687b5e11d380277c7d75e56d1` |
| PAL | `pal_apu_tests/04.clock_jitter.nes` | 1 / pass | `dc85b14f7ece5e7bd4010b831f5b796debfdf338837c8a29a1d221de8c63776d` |
| PAL | `pal_apu_tests/05.len_timing_mode0.nes` | 1 / pass | `04896f081373f5ab6ce83ce115c5fc0ff823acf831f1499d7d406f4a651e7cbc` |
| PAL | `pal_apu_tests/06.len_timing_mode1.nes` | 1 / pass | `454b1b6339bd2ea27e3f4e8a8de7e2d95e3afc26940a88255e24a033d42d5a05` |
| PAL | `pal_apu_tests/07.irq_flag_timing.nes` | 1 / pass | `c91aa1fc7bcb2638f3b07996270eb38c67e8b0fefa1a0db02a34b2e2ffd883c7` |
| PAL | `pal_apu_tests/08.irq_timing.nes` | 1 / pass | `dee9e8fac623327b04e8160456362cc1fe4ca0b2c8e3f45eedcb6851ebb00aae` |
| PAL | `pal_apu_tests/10.len_halt_timing.nes` | 1 / pass | `c41238ed0e7f4044c21fcd14c99b9e4516611adbee5c5f139d3bb95bebebcec9` |
| PAL | `pal_apu_tests/11.len_reload_timing.nes` | 1 / pass | `1e94a9c0d829378f93b460c2c5f875418490401afd50c30cd05ea22113819909` |

Reproduction command shape:

```text
Mesen --testRunner --enableStdout --doNotSaveSettings --timeout=10 \
  blargg-final-result.lua ROM.nes --nes.region=Ntsc
Mesen --testRunner --enableStdout --doNotSaveSettings --timeout=15 \
  pal-result.lua ROM.nes --nes.region=Pal
```

The local probes used for these executions were not added to the repository.
They are Mesen Lua adapters that only observe the ROM's documented result
locations. These results establish that the pinned emulator completed these
ROM tests under the selected configs. They do **not** establish that
ChipComposer's APU passes them. Coverage is limited: the NTSC set is CPU-visible
frame/length/DMC-control/rate tests; the PAL set is frame/length timing only.
They do not supply a digital pulse/triangle/noise waveform, mixer, DMC-delta,
or PAL DMC trace. AccuracyCoin was researched but not run.

The status probes used were:

```lua
-- blargg-final-result.lua
local statusWrites = 0
emu.addMemoryCallback(function(address, value)
  if address == 0x6000 then
    statusWrites = statusWrites + 1
    if statusWrites == 2 then
      emu.stop(value + 1)
    end
  end
end, emu.callbackType.write, 0x6000, 0x6000,
   emu.memType.nesMemory, emu.cpuType.nes)
```

```lua
-- pal-result.lua
local frames = 0
emu.addEventCallback(function()
  frames = frames + 1
  if frames == 300 then
    local result = emu.read(0x00F8, emu.memType.nesDebug)
    emu.stop(result == 0 and 255 or result)
  end
end, emu.eventType.endFrame)
```

### Independent QA reruns (MesenCE only)

QA independently reran one NTSC DMC ROM and one PAL length-counter ROM. Both
MesenCE processes returned exit code `1`, which the corresponding Lua result
probe maps to pass. These still test MesenCE's APU, not ChipComposer's APU.

```text
/tmp/opencode/chipcomposer-m2-evidence/mesence/Mesen --testRunner --enableStdout --doNotSaveSettings --timeout=10 /tmp/opencode/chipcomposer-m2-evidence/blargg-final-result.lua /tmp/opencode/chipcomposer-m2-evidence/nes-test-roms/apu_test/rom_singles/7-dmc_basics.nes --nes.region=Ntsc
```

ROM SHA-256:
`547324867ee0ba2aa11401001d8d1288530aa4e0ecaaac1667ce79980a388ec1`.

```text
/tmp/opencode/chipcomposer-m2-evidence/mesence/Mesen --testRunner --enableStdout --doNotSaveSettings --timeout=15 /tmp/opencode/chipcomposer-m2-evidence/pal-result.lua /tmp/opencode/chipcomposer-m2-evidence/nes-test-roms/pal_apu_tests/01.len_ctr.nes --nes.region=Pal
```

ROM SHA-256:
`5e4a07738703232dfefce6a26f12da304f333008c60224b27e7fbadf4a7cdc0c`.

## 5. Real CPAL callback baseline

### Reproduction

The `callback-probe` feature is opt-in and test-only. It instruments the real
`AudioStreamHandle::start` and `CpalPlaybackController::start` callback bodies,
uses fixed-capacity atomic statistics, and does not add a default-build API or
dependency. Each accepted configuration warmed the CPAL callback thread for at
least 50 callbacks and 500 ms, then measured a 5,000 ms armed interval. The
offline setup check rendered 48,000 frames from an empty NTSC timeline and
observed zero non-zero samples.

Command run twice, in release mode:

```text
cargo test -p nes-audio-output --locked --release --features callback-probe \
  --lib -- --ignored --exact probe::tests::cpal_callback_baseline_48k --nocapture
```

Logs are in `/tmp/opencode/cpal_callback_baseline_release_run1.log` and
`/tmp/opencode/cpal_callback_baseline_release_run2.log`; they are not repository
artifacts.

Host: Arch Linux, kernel `7.3.10-rt2-arch1-1-rt`, AMD Ryzen 7 5700U, 8 cores /
16 logical CPUs, governor `powersave`, shared machine load averages about 4.5–6.
ALSA is CPAL's host. PulseAudio 17 default sink was a JACK sink; JACK drove a
Focusrite Scarlett Solo 4th Gen at 48 kHz. Successful streams negotiated
48 kHz, stereo, `f32`.

Across both release runs and every accepted configuration:

- Steady-state callback allocations and deallocations: **0**.
- CPAL callback errors: **0**, including CPAL `ErrorKind::Xrun`.
- The callback workload was an empty/silent prepared timeline, not active
  composition playback.
- Instrumentation overhead calibration was about 2.48–2.51 µs per callback.

| Device/path | Requested buffer hint | Actual callback frames | Mean callback work (run range) | Callback-thread CPU per callback (run range) | CPAL callback→playback latency (run range) |
|---|---:|---:|---:|---:|---:|
| PulseAudio / `AudioStreamHandle` | 128 | 85 | 18.8–20.1 µs | 56.2–59.6 µs | 48.8–49.0 ms mean; about 43–55 ms min/max |
| PulseAudio / `CpalPlaybackController` | 128 | 85 | 18.2–20.1 µs | 50.5–59.9 µs | 48.8–49.7 ms mean; about 43–55 ms min/max |
| PulseAudio / `AudioStreamHandle` | 256 | 170 | 31.1–33.0 µs | 65.5–73.5 µs | 50.9–51.6 ms mean; about 45–57 ms min/max |
| PulseAudio / `CpalPlaybackController` | 256 | 170 | 33.9–36.7 µs | 70.9–73.8 µs | 50.7–51.4 ms mean; about 45–57 ms min/max |
| PulseAudio / `AudioStreamHandle` | 512 | 341 | 64.6–64.7 µs | 112.6–116.6 µs | 54.9–55.3 ms mean; about 49–61 ms min/max |
| PulseAudio / `CpalPlaybackController` | 512 | 341 | 67.8–75.6 µs | 120.3–126.9 µs | 54.5–54.9 ms mean; about 49–61 ms min/max |
| JACK / `AudioStreamHandle` | 512 | 512 | 102.1–102.8 µs | 170.9–173.6 µs | 10.667 ms (backend-reported one-period delay) |

Callback execution max values were scheduling-sensitive; across the two runs
the largest observed callback body was 833.421 µs. No accepted configuration
recorded a callback at or above its 100% measured block period. PulseAudio
actual blocks were 85/170/341 frames for requested 128/256/512, demonstrating
that these hints are advisory; its callback interval distribution was bursty
and had many intervals over 1.5x the preceding callback period, despite no
CPAL-reported Xrun. JACK rejected 128 and 256 hints (supported range 512–32768)
and accepted 512.

Important caveats:

1. PulseAudio `requested_sample_rate=Some(48000)` returned
   `UnsupportedSampleFormat` because the current configuration selection found
   a 1-channel `U8` range before an adapter-supported format. PulseAudio
   measurements therefore used its default configuration, which negotiated
   48 kHz stereo `f32`; explicit 48 kHz was exercised successfully on JACK.
   No negotiation change was made in this remediation.
2. The probe counts CPAL `ErrorKind::Xrun` callbacks, not independent
   PulseAudio/JACK/ALSA server Xrun counters; none were available through CPAL.
3. This is a two-run, five-second-per-accepted-configuration initial baseline
   on one shared host, not a 10-run controlled benchmark, active composition
   workload, 10-minute stress/Xrun run, 60-minute soak, or cross-platform
   result.
4. Callback execution timing is wall-clock elapsed around callback work and
   includes preemption; callback-thread CPU was separately sampled through
   Linux `/proc/.../schedstat`. Callback-to-playback is not round-trip latency.
5. The owner approved this two-run optimized 48 kHz baseline for the tested
   workload/environment. That approval is limited to these measurements and
   does not establish active-composition performance, cross-platform behavior,
   backend-internal Xrun visibility, a soak result, or a universal budget.

## 6. Validation record

The Orchestrator's initial workspace validation ran before the final
cycle/address-only observer narrowing. It is retained here as historical
evidence, not represented as a post-narrowing workspace run:

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | Exit 0; no output, before final observer narrowing. |
| `cargo test --workspace --locked` | Exit 0; all workspace tests passed, with one pre-existing ignored fixture-regeneration test; before final observer narrowing. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0; before final observer narrowing. |

The callback baseline command above was separately executed twice by the
`chipcomposer-apu-output` owner; both complete release logs report one ignored
hardware test run as passed, `baseline_result=PASS`, and zero callback
allocations/errors.

After the final observer narrowing and terminology cleanup, the APU owner
reported these checks passing:

| Command | Observed result |
|---|---|
| `cargo test -p nes-apu --locked` | Exit 0 — 79 passed, 0 failed, 0 ignored. |
| `cargo fmt --all -- --check` | Exit 0 — no output. |
| `cargo clippy -p nes-apu --all-targets -- -D warnings` | Exit 0. |

These are implementation-owner results, not independent QA.

Independent QA subsequently ran:

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | Exit 0; no output. |
| `cargo test --workspace --locked` | Exit 0 — 279 passed, 0 failed, 1 ignored; includes 79 `nes-apu` tests. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0. |
| `cargo test -p nes-audio-output --locked --release --features callback-probe --lib -- --ignored --exact probe::tests::cpal_callback_baseline_48k --nocapture` | Exit 0 — 1 passed, 0 failed, 0 ignored, 6 filtered out. |

At the time of this earlier independent QA review, its criterion disposition
was: criteria 1 and 3 pass for their tested local scope; criteria 2 and 5 remain
blocked for missing direct ChipComposer-APU/reference and
representative-composition comparisons. The later DMC timer correction and
115-record post-correction differential, MesenCE pulse-only differential, and
v1/v2 own-golden evidence are recorded below. A later independent QA audit
verified these results before the authorized golden refresh; the final QA
follow-up after the refresh is now recorded below. Criterion 4's measurement
and limited baseline approval are recorded above. These local test results do not constitute external
hardware conformance. The QA callback-probe
rerun is recorded separately from the two-run owner baseline; no additional
per-configuration metrics from that rerun are asserted here. QA also reran the
two MesenCE ROM probes in §4; those results remain emulator-only.

The earlier read-only Rust Architect review of the observer narrowing concluded
at that time:

- The final `DmcFetch { cpu_cycle, address }` observer is within the owner-
  authorized M2 scope; it reports modeled APU-side reader fetches, not CPU/DMA
  stalls.
- The `DmaObserver` re-export preserves only the historical trait name.
  Implementers of the old `dmc_dma(start_cycle, stalled_cpu_cycles)` method
  are not source-compatible and must migrate. This is documented; the complete
  Rust API remains proposed/pre-gate. That review found no remaining payload
  decision within the observer-narrowing change.
- No APU/device/domain boundary violation was identified. This review does not
  accept M2 or resolve the independent-reference evidence gaps.
- The Architect did not run tests, ROMs, or callback measurements.

A read-only Architect follow-up after the owner-authorized timer-grid and
golden/metadata updates confirmed that the timer-grid correction is internal to
`nes-apu` and adds no public signature, crate, or dependency boundary. It does
change the observed value of the already-public `DmcState.timer_counter`.
Separately, the broader DMC remediation includes public observer/snapshot
surface changes covered by the proposed, pre-gate API contract. Before any
future API freeze, the project still needs to decide whether `DmcState` field
inventory and timer-counter semantics belong to a stable schema, and settle
observer compatibility. This is a future freeze decision, not a current M2
acceptance blocker or a demonstrated contract violation. The Architect did not
run tests or certify hardware behavior, M2, or M3.

### Final closure evidence added after the initial audit (2026-12-22)

#### Pinned MesenCE trace-capture feasibility

A Rust-generated pulse-only NROM and minimal Lua adapter validated the capture
route in both NTSC and PAL using MesenCE source commit
`20ba206cef5ba207c21203176d02cb9f43dda9fb`. The Linux release archive hash is
`c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f`; the
extracted Mesen binary hash is
`64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334`.
The pinned source archive hash is
`10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395`; no
independent rebuild from that source was performed.
The generated pulse ROM hash is
`d92c144668bf4c1338af79a2c41457521745bb4a0df977ff953e2dfbe7f7220a`;
the Rust generator source hash is
`429732e27f78e02240e29a5a17e87e644c3825519f1b03640548393680c4d1f9`.
The NTSC/PAL Lua adapter hashes are respectively
`7c55b9aee7301a70c5893c8d9e0d28594a7c54ba5dff9cf8f7ef449ee8b47f6a` and
`252c90a269859f7c6fc612f8de3cd19f9f53ba13eebc94c4d2d92910bd372aa9`.
Raw reports and traces are under
`/tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/` and
`/tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/`; they are not
checked-in project artifacts.

The generator commands both exited 0:

```text
rustc /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/src/gen_rom.rs \
  -o /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/gen_rom
/tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/gen_rom \
  /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/rom/m2_pulse_spike.nes
```

The region-specific Mesen commands (each exit 0; runtime binary copy and stdout
logs are under the corresponding temporary probe directory) were:

```text
cd /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/runtime
timeout --signal=KILL 60s ./Mesen --doNotSaveSettings --enableStdout \
  --testRunner /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/lua/m2_pulse_trace.lua \
  /tmp/opencode/chipcomposer-m2-evidence/m2-lua-trace-spike/rom/m2_pulse_spike.nes \
  --nes.region=Ntsc --nes.consoleType=Nes001 --nes.randomizeCpuPpuAlignment=false \
  --nes.randomizeMapperPowerOnState=false --nes.ramPowerOnState=AllZeros \
  --nes.swapDutyCycles=false --nes.enableHdPacks=false --nes.disableGameDatabase=true \
  --nes.enableCpuTestMode=false --nes.disableGameGenieBusConflicts=true \
  --debug.scriptWindow.allowIoOsAccess=true

cd /tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/runtime
timeout --signal=KILL 60s ./Mesen --doNotSaveSettings --enableStdout \
  --testRunner /tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/probe_pal/lua/m2_pulse_trace_pal.lua \
  /tmp/opencode/chipcomposer-m2-evidence/m2-lua-composition/probe_pal/rom/m2_pulse_spike.nes \
  --nes.region=Pal --nes.consoleType=Nes001 --nes.randomizeCpuPpuAlignment=false \
  --nes.randomizeMapperPowerOnState=false --nes.ramPowerOnState=AllZeros \
  --nes.swapDutyCycles=false --nes.enableHdPacks=false --nes.disableGameDatabase=true \
  --nes.enableCpuTestMode=false --nes.disableGameGenieBusConflicts=true \
  --debug.scriptWindow.allowIoOsAccess=true
```

The same commands with region-specific no-peek control scripts also exited 0.
The complete logs and probe scripts are in the temporary `m2-lua-composition/REPORT.md`.

The ROM's exact ordered writes matched the expected cycles in both regions:

| CPU cycle | Register write |
|---:|---|
| 13 | `$4015 = 0x03` |
| 19 | `$4000 = 0x9F` |
| 25 | `$4001 = 0x00` |
| 31 | `$4002 = 0x40` |
| 37 | `$4003 = 0x08` |
| 43 | `$4004 = 0x5A` |
| 49 | `$4005 = 0x00` |
| 55 | `$4006 = 0x80` |
| 61 | `$4007 = 0x10` |

Expected and observed cycles were identical (6-cycle spacing). Checkpoint
outputs were:

| CPU cycle | Pulse 1 output | Pulse 2 output | State |
|---:|---:|---:|---|
| 66 | 0 | 0 | Match |
| 199 | 15 | 0 | Match |
| 332 | 15 | 10 | Match |
| 721 | 0 | 10 | Match |
| 982 | 0 | 0 | Match |

At every checkpoint, debug-peek status was `3`; there were no IRQ/NMI events or
unexpected I/O writes. The Lua adapter had to read `$4015` through `nesDebug`
immediately before `getState()` to force emulation-thread catch-up. Controls
that called `getState()` alone stayed frozen at the first state. Region metadata
was NTSC `Ntsc` / clock rate `1789773`, PAL `Pal` / clock rate `1662607`;
pulse/frame checkpoint states shared SHA-256
`a39858926f905c3ea2efff833fa634ee53408d44a84497d625cb61e1ee783e2d`.

Raw trace hashes: NTSC `trace.jsonl`
`02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67`;
NTSC no-peek control `trace_no_peek_control.jsonl`
`c7fe840892a1609f99748e252d973610776e5dd5c7da3b6af1b12b6705d4150c`;
PAL `trace_pal.jsonl`
`d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921`;
PAL no-peek control `trace_pal_no_peek_control.jsonl`
`31ffdffd4688a56fabc7f28e5111a992d207ccacbcdec41132a052da851633a4`.

The Mesen probe established its own reset origin (eight reset cycles, first
opcode-fetch cycle 8, first probe write cycle 13) and observed
`apu.frameCounter.previousCycle = CPU cycle - 2`. The APU internal cycle relation
was source-derived, not serialized by the snapshot API. A bounded same-input
pulse-only differential now supports the direct CPU-cycle mapping for the exact
probe writes/checkpoints below; it does not establish a general reset mapping,
full APU parity, or composition parity.

The raw NTSC and PAL traces are copied byte-for-byte into
`crates/nes-apu/tests/fixtures/m2_mesen_pulse_reference_v1/` and verified by
`crates/nes-apu/tests/m2_mesen_pulse_reference.rs`:

| Artifact | SHA-256 |
|---|---|
| `ntsc_trace.jsonl` | `02657776867163c739160c1ccd58c252cdac55740317937130f151d4f1386a67` |
| `pal_trace.jsonl` | `d50c47e77760b179e8aafc09a25fa9b3845d670e8dedb74e16b3b3362c673921` |
| Differential test | `6c3cc6656d5bd5851b3e2e094cec812410121192c64f20614ba28b745ceeff75` |

The test replayed all nine ordered writes at the exact recorded CPU cycles and
compared the two local pulse DAC outputs against Mesen's caught-up digital
`timer.lastOutput` fields at cycles 66, 199, 332, 721, and 982. All 20
region/checkpoint/channel values matched exactly; there were no offsets,
tolerances, or output transformations. The implementation owner reported:

```text
cargo fmt --all -- --check
# exit 0
cargo test -p nes-apu --locked --test m2_mesen_pulse_reference
# exit 0; 1 passed
```

This is a bounded digital pulse differential only. It excludes DMC, mixer/PCM,
full reset conformance, hardware truth, and composition parity. The separate
composition ROM/capture remains unrun.

The composition extension did not generate or run a ROM. The current fixture
has 110 events over 15 distinct cycles; 14 cycles contain multiple events or
writes, and cycle 0 requires 19 ordered writes (15 non-DMC). Even when excluding
DMC configuration registers, 13 cycles require multiple non-DMC writes. A
6502 cannot perform multiple writes on one CPU cycle, and cannot issue a write
at cycle 0 after reset. The fixture also contains a late `$4015` read and DMC
register/enable operations. The exact-input requirement prohibits silently
spreading/re-timing or dropping those v1 operations. The v1 composition trace
capture is therefore **BLOCKED**. After Sequencing's initial read-only
assessment, the owner approved an additive, versioned v2 timing projection that
preserves all operations/order/values/form/DMC bytes and keeps v1 unchanged.
V2 now has local own-goldens and 95 one-cycle gaps; those gaps alone do not prove
every interval impossible, but the schedule includes different-address writes
`$4017` at cycle 13 and `$4011` at cycle 14, so it is not CPU-emittable as
listed. The owner directed that v2 remain local-only and that no further
schedule projection or retiming be done. The owner subsequently approved direct
APU-level replay of unchanged v1 for the M2 comparison, so the earlier
CPU-emitted-ROM blocker does not rule out a direct reference harness. The
bounded feasibility study is authorized; no such harness is yet established.
This does not authorize or establish CPU/DMC bus timing.

#### Isolated rsemu DMC reference and direct comparison

The test-only verifier is a nested workspace at
`verification/m2-rsemu-dmc/`; it is not a root workspace member or an
application dependency. It pins `rsemu-dev-nes 0.2.2` and exact
`rsemu-core 0.2.3`, with checksums and commit metadata recorded in its README.
The tool fixture SHA-256 is
`641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9`, the
checked-in reference output SHA-256 is
`8c240737aeda2973302f64240a22d8fd56a1fc96701ca653a28395147c73ddef`, and
the tool lockfile SHA-256 is
`3f8aa9bab0773d07df8de7d55a92059e7272ffe8730e4fba8ba120be214813a2`.
The reference tool's self-golden check is reproducibility evidence for the
pinned rsemu execution, not ChipComposer conformance or hardware truth.

The ChipComposer-side consumer is
`crates/nes-apu/tests/m2_rsemu_dmc_reference.rs`. It feeds identical
cycle-stamped operations, fixed bytes, region, reset-at-cycle-0, and ordering
into the current APU API and compares shared outputs with exact integer and
sequence equality. It does not compare rsemu-only `irq_level`, frame-IRQ,
withdrawal, digest, or separate DMA-request metadata as if the APIs were
equivalent. The local `DmcFetch` record is reported against both rsemu's
request metadata and completion schedule, with their semantic difference
explicit; it is not called a hardware DMA get cycle.

The initial, pre-correction comparator run reported **128 exact mismatches**:

| Scenario | NTSC mismatches | PAL mismatches | Observed difference |
|---|---:|---:|---|
| `direct_load_levels` | 0 | 0 | Direct `$4011` levels/status match. |
| `single_byte_lsb_first_irq_status` | 12 | 12 | DMC output event cycles, cycle-0 `$4015` value/derived bits, and local fetch at cycle 0 vs rsemu service at cycle 3. |
| `irq_clear_via_4010_control` | 1 | 1 | Fetch cycle 0 vs cycle 3; status/IRQ values match. |
| `loop_reload_no_irq` | 37 | 43 | Output event timing/count/final level and fetch cycles differ; PAL local model records one extra fetch before the fixture end. |
| `rate_index_0_single_byte` | 9 | 9 | Output event cycles and fetch cycle differ. |
| `delta_boundary_low_level1_byte00` | 1 | 1 | Fetch cycle differs; output/status observations match. |
| `delta_boundary_high_level126_byteff` | 1 | 1 | Fetch cycle differs; output/status observations match. |

The total is 128 emitted field/scenario/region mismatch records, not 128
independent root causes; two records are conceptual request-metadata
count/address differences.

#### Post-correction exact DMC differential

After the APU timer-grid/`$4010` change, the repeated locked comparator run
reports **115 exact mismatch records**. The report log is
`/tmp/opencode/chipcomposer-m2-evidence/qa-final/post-dmc-reference.log`;
the command exited 101, as expected for a differential with exact mismatches.
The per-scenario counts are:

| Scenario | NTSC mismatches | PAL mismatches | Selected observed discrepancy |
|---|---:|---:|---|
| `direct_load_levels` | 0 | 0 | Direct-load behavior still matches. |
| `single_byte_lsb_first_irq_status` | 14 | 12 | Output/status differences and cycle-0 local fetch vs rsemu completion at cycle 3. |
| `irq_clear_via_4010_control` | 1 | 1 | Local fetch at cycle 0 vs rsemu completion at cycle 3. |
| `loop_reload_no_irq` | 34 | 31 | Output timing/count, loop-fetch count/cycles, and final output differ. |
| `rate_index_0_single_byte` | 9 | 9 | Initial empty-shifter/output-unit phase produces different output-event timing; fetch completion cycle differs. |
| `delta_boundary_low_level1_byte00` | 1 | 1 | Fetch completion cycle differs; covered output/status values match. |
| `delta_boundary_high_level126_byteff` | 1 | 1 | Fetch completion cycle differs; covered output/status values match. |

For rate index 15, after the corrected retained countdown, the observed first
output-level change is at cycle 482 NTSC / 448 PAL versus rsemu's 433 / 401.
For rate index 0, the first observed change is at 856 NTSC / 796 PAL versus
3425 / 3185 in the pinned reference. The one-byte cycle-0 status difference
remains: local synchronous fetch has already completed and raised final-fetch
IRQ, while rsemu's harness service is scheduled at cycle 3. The exact comparator
was not shifted or weakened. These are comparison observations.

Hardware Research's read-only post-correction classification groups the 115
diagnostic records as follows (records are not independent root causes):

| Residual class | Records | Description |
|---|---:|---|
| Comparator service schedule / declared synchronous-fetch policy | 18 | 12 initial fetch-cycle differences (local APU-side service at cycle 0 vs rsemu harness completion at cycle 3) plus six cycle-0 status/derived-bit differences from the local synchronous final-byte fetch. |
| Reset timer countdown / output-unit initial phase | 90 | 81 shifted output-level-event records, two checkpoint observations, and seven shifted loop-reload fetch cycles. Covered value sequences, level changes, addresses, and subsequent periods match; timestamps differ. |
| NTSC fixture-horizon interaction | 7 | The local phase offset moves the final NTSC loop event/reload beyond the fixture's fixed end cycle, changing sequence lengths, conceptual request metadata, and final output state. |

This classification does **not** make the exact comparator pass or establish
which reset/output-unit policy is hardware truth. Hardware Research found no
residual record demonstrating a defect in the two specifically corrected
hardware rules (APU-grid timer input and countdown preservation on `$4010`).
The rsemu service cycle is its harness schedule, not a hardware DMA get-cycle
claim. The owner subsequently accepted these residual classes as
non-tracker-critical within the approved APU-side scope. The classification
does not pass the comparator; no cycle shift, normalization, or tolerance was
applied.

The mismatch table is the initial, pre-correction comparison. Hardware
Research's subsequent primary-source review found that the local implementation
advanced the DMC timer on every CPU cycle and reloaded the countdown on `$4010`,
whereas the cited NESdev divider description puts DMC timer input on every
second CPU cycle and does not restart the current count merely because the
reload value changes. The owner authorized and the APU specialist implemented
the focused correction. Local tests now verify odd/even split invariance,
every rate table's period on the selected APU grid, and preservation of the
current countdown across odd/even `$4010` writes. The post-correction
comparison still fails with 115 records, detailed below; the original 128
records cannot all be classified as harmless reset/service-policy differences.

Other comparison semantics remain distinct: rsemu begins with its own timer
and output-unit state and reports a harness request/service schedule; local
`DmcFetch` reports the synchronous APU-side reader service point. For example,
the original one-byte trace recorded a local fetch at cycle 0 versus rsemu's
service at cycle 3, and a cycle-0 `$4015` active/IRQ difference after local
synchronous final fetch. The residual significance of those differences must
be assessed against the declared APU-only scope and owner acceptance boundary.
No cycle shifting or tolerance is applied. These are not CPU-stall,
bus-arbitration, or game-cycle claims.

Hardware Research verified the relevant primary-source wording against the
project's archived NESdev snapshots (`assets/nesdev/overview/APU - NESdev
Wiki.html` and `assets/nesdev/channels/APU DMC - NESdev Wiki.html`; source
inventory `docs/review/dmc-dma-research/00-source-inventory.md`):

- NESdev [APU Glossary — Timer](https://www.nesdev.org/wiki/APU#Glossary)
  states that pulse, noise, and DMC timers are clocked only every second CPU
  cycle. [APU DMC — Pitch table](https://www.nesdev.org/wiki/APU_DMC#Pitch_table)
  specifies rate periods in CPU cycles, with even values; the output unit acts
  on the resulting timer clocks.
- NESdev [APU Glossary — Divider](https://www.nesdev.org/wiki/APU#Divider)
  describes the divider counter as unaffected by a changed reload value. The
  DMC `$4010` description does not identify a DMC-specific exception in the
  cited snapshot.
- The absolute CPU-cycle parity of the reset APU phase is not established by
  these facts. The owner selected deterministic local reset phase zero using
  existing `apu_phase`; this is an emulation reproducibility policy, not a
  claim about physical power-up alignment.

The owner-authorized implementation scope is limited to advancing DMC timer
input on that existing APU phase grid and preserving the current countdown on a
`$4010` rate write, then using the new period for the subsequent reload. It does
not add CPU/DMA arbitration or choose rsemu's phase. Separate reset/output-unit
initial-state and synchronous-fetch-versus-reference-service semantics remain
unresolved after that correction and must be reported without normalization.

The implementation owner reported:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Exit 0. |
| Initial `cargo test -p nes-apu --locked` | Exit 101; the new differential test failed on the 128 exact pre-correction mismatches. Other APU suites passed in the no-fail-fast run. |
| Post-correction `cargo test -p nes-apu --locked` | Exit 101; all non-differential APU targets passed, including 3 new `dmc_timer_grid` tests and the Mesen pulse differential. The exact rsemu test still fails with `mismatch_count=115`. |

The isolated reference tool's format check, four locked tests, and locked
`check` command passed. The focused Rust Architect review found the nested
workspace, exact pins, and active dependency graph isolated and in scope; it
identified a low-severity helper-provenance weakness. The helper now parses
fixture bytes internally, and the tool's locked tests and golden `check` were
rerun successfully. A read-only Architect follow-up confirmed the helper now
hashes the same bytes it parses and found no remaining API/boundary concern.
Independent QA confirmed the post-correction 115-mismatch result, the completed
v1/v2 golden refresh, and the final workspace failure set recorded below.

The independent QA run found two `clippy::single_match` warnings in the new
comparator, which made the repository's strict `-D warnings` CI lint fail.
Both branches were changed to `if let` without changing comparison behavior.
After that remediation, `cargo fmt --check` and
`cargo clippy --workspace --all-targets --locked -- -D warnings` both exited 0.
The independent QA audit re-ran strict Clippy after the behavior changes and
confirmed exit 0.

#### Synthetic composition fixture

`crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`
has current SHA-256
`02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1`;
its pre-correction SHA-256 was
`ca5497993169676255d83f9704125864ce0307f29cea1d8575c0e915a6941811`.
It describes the authorized two-phrase form, five channels, fixed DMC image,
transitions/cut/release, and finite repeated phrase followed by a changed
ending tail. It renders locally in both regions using the existing manual
timeline APIs; it does not compile a domain project or add loop-then-tail
semantics.

The historical local hashes and snapshots are identified as such below. The
first post-correction workspace run failed the trace assertion for both
versions. A Sequencing read-only observer confirmed the event lists and
timeline-content hashes are unchanged; the output drift is confined to
DMC-related state/output. Refreshing all expected data rebaselines the local
own-goldens; it does not validate the correction against an independent oracle.
The owner explicitly authorized refreshing both versions' exact expected
outputs while preserving their event schedules, timing/order checks, and
assertion strength. The refresh completed; v1/v2 remain local-only evidence.
Schedule/window/channel/DMC-image hashes are unchanged; no new external-reference
claim follows from the update. A subsequent `cargo test --workspace --locked
--no-fail-fast` run reported 286 passed, 1 failed, and 1 ignored: only the exact
rsemu DMC comparator failed; both refreshed engine composition targets passed.

Historical v1 pre-correction own-golden hashes:

| Region | Timeline content hash | Trace PCM SHA-256 | Provisional `BandLimitedBox4` PCM SHA-256 |
|---|---|---|---|
| NTSC | `97d626b89b097282845ed240004bf5f768d74cda83755931dfcf60de4f2cef9a` | `a9aa36ceffedb6acf545374dfb539310f5990081591a05bb04b64de3c205ff20` | `356f270933b47e8f4b5f64c44b14042cef6271d94adf7450ed6ab2e2e28ba0dc` |
| PAL | `6a1ceaed5a04d710a399b78ca3a9e746f7f81773b497ba434198244242fbff81` | `a3550d6eaf25b4d98a72afc33b3adc47de0163ec508d81e976eb6d60f1b0b575` | `500266006795b43f77ee641b6e6c66431c5c9e759a3278ecce9e76966e590a75` |

The refreshed current Trace PCM values are:

| Version/region | Observed PCM SHA-256 | Nonzero frames | Peak abs |
|---|---|---:|---:|
| v1 NTSC | `e7d847fc97681c778b255a17d2139fa9689cbcc8f3a54ebc2d98707c10b46389` | 64042 | 24743 |
| v1 PAL | `ab432fd8a073b8c3174c3ec1a5fa187a50fd7c8db9a3ce9171dd1d275050ea8e` | 68920 | 23301 |

These refreshed values remain local own-goldens, not an independent
hardware/reference result.
All five v1 checkpoints differ in DMC fields in both regions; no pulse,
triangle, noise, or frame checkpoint field differs. The v1 same-cycle event
coverage and event schedule remain unchanged by the expected-data refresh.

The refreshed v1 provisional Box4 results are:

| Region | PCM SHA-256 | Nonzero frames | Peak abs | Sum squares | Samples differing from Trace |
|---|---|---:|---:|---:|---:|
| NTSC | `1da5439eeb0e19aeefb311ce38ddb0aa87dcb3bfa513899d791465e772e535d1` | 64050 | 24743 | 7690980284766 | 26084 |
| PAL | `3ab50ae43044c2588f81ae6a10415e44b2538558a3a3517ccf01ebc0f8b0edf5` | 68931 | 23301 | 8347432814716 | 27616 |

After rebaseline, `cargo test -p nes-engine --locked` passed all 29 engine
tests, including both M2 fixture tests. These remain local determinism checks,
not an external comparison, hardware result, or PCM/filter tolerance.

#### Additive v2 composition timing projection

After the owner approved a distinct v2 projection, Sequencing added
`crates/nes-engine/tests/fixtures/m2_representative_composition_v2/composition.json`
and `crates/nes-engine/tests/m2_representative_composition_v2.rs`; v1 and its
same-cycle coverage remain unchanged. After the Architect review found the
incorrect “CPU-emittable” wording, Sequencing relabeled the v2 metadata and test
as local-only/non-driver/non-CPU-schedule. This was wording-only: the event,
schedule, DMC image, checkpoints, and all golden fields were verified unchanged
by the label correction. The owner-approved golden rebaseline then changed
only the trace, checkpoint, and provisional Box4 expected fields.

| Artifact / measure | Value |
|---|---|
| v2 fixture SHA-256 (current) | `eb4d60e75e59f8c8d8e1088ce057236c3d8a3bf6636762d65b1a7e8aef9a1063` |
| v2 fixture SHA-256 (before local-only label correction) | `ff0bf43d2e6c8a8e5b1ff2c571f92e120ed8c1b209661061e20483078968a923` |
| v2 fixture SHA-256 (after label correction, before golden refresh) | `e2b274dd6906d241d72cb8d5a16466cad9774868f48bfc817f1648f0504c0ebe` |
| v2 test SHA-256 | `0646b95075195b667e2063033388acdde698cb730f607f02c6429a54dd6b47cd` |
| v1 fixture SHA-256 (current) | `02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1` |
| Fixed DMC image SHA-256, unchanged | `2d47fbd7f12f0ec76d5e9d97d277d83f8eb9648c9d460877f31e3c0082b976a5` |
| NTSC timeline / Trace PCM SHA-256 | `cab769536e1713b1d8f8ac315cf6057204c4f67ecff823c144c02080923a0120` / `c17dee05870ac35bf80409716f60eb6d151f96791a08f0bd2e0cbc3772cc3b10` |
| PAL timeline / Trace PCM SHA-256 | `0970870c70fcb5403d3e12cdedfddad182f54458adc1a8e565a90949a13b04ac` / `e75a6711ea9a6da9206fe72a31f38e0e96c8f891c155192e2a8d61bf9e75a064` |
| NTSC / PAL provisional Box4 PCM SHA-256 | `579024111a6a5919c2c523d6f4aa3e4a3c35733d483016d8f23838e502837ea2` / `4ee65d685fed503d180d2926be73768d4ed837405ae5f4a1c9bb29476a4045fa` |

Sequencing's before/after canonical-field verification recorded:

| Unchanged input data | v1 hash | v2 hash |
|---|---|---|
| Events array | `accb2be57eacd1255095e711fe246b403fb2a3e4aec55a246cde9a9cf74c3a7b` | `c3c1cf8107faad52d12b1eab2fd2338ef95a9aed61ab7938d8d9f0bf252b2549` |
| `(cycle,kind,address,value,open_bus)` schedule | `b278d69b6bd36a3d859641b4d8ad56162d9389c99f01cc582063d040398508ad` | `df4e07cc45dd22810698ac2cdbb113fdb0d3b076cd4926d2165cc7779e9f714f` |
| DMC image canonical field | `aeb150c9219cd794b07331154414d7496859be9ca8868e52c0172a966fef8230` | `aeb150c9219cd794b07331154414d7496859be9ca8868e52c0172a966fef8230` |
| Render window | `9bcfcb7c599decf1ddb99a6d90314ae3155b10a4b1f13924920dfb006d70e719` | `9bcfcb7c599decf1ddb99a6d90314ae3155b10a4b1f13924920dfb006d70e719` |
| Region metadata | `27b7cd789a4ded3420a4eaedc46f1e9da49cdbe5eb04a4c1387f445efb1902c1` | `27b7cd789a4ded3420a4eaedc46f1e9da49cdbe5eb04a4c1387f445efb1902c1` |

The refreshed trace metrics are NTSC: 64047 nonzero frames, peak 24743; PAL:
68932 nonzero frames, peak 23301. The reset-boundary checkpoint at cycle 0
still matches; the post-setup and four form checkpoints differ only in DMC
fields. The refreshed provisional Box4 metrics are:

| Region | Nonzero frames | Peak abs | Sum squares | Samples differing from Trace |
|---|---:|---:|---:|---:|
| NTSC | 64054 | 24743 | 7695398422340 | 25654 |
| PAL | 68943 | 23301 | 8346576830177 | 27576 |

Timeline-content hashes remain unchanged. The new fixture hashes include these
approved expected-data refreshes.

The v2 fixture preserves all 110 ordered operations and values, the fixed DMC
image, form, channel coverage, transitions, cut/release, render window, and
A1-to-A2 shared-phrase offset, while assigning distinct increasing timestamps.
It adds reset-boundary and post-setup checkpoints and remains a manually built
timeline with no `loop_range`. It satisfies one-operation-per-cycle, but a
subsequent read-only Sequencing review found **95 adjacent event pairs with
one-cycle spacing**. The validated pulse ROM emits `LDA #imm; STA abs` writes
six cycles apart; an absolute store itself spans four cycles, so even
back-to-back stores with values already loaded cannot write on consecutive
cycles. Thus this timing projection is **not 6502-emittable as written** and
must not be used to claim or attempt an exact Mesen composition capture. This
instruction-timing conclusion is Sequencing's static execution analysis, not a
new Mesen experiment. The implementation owner reported:

```text
cargo fmt --all -- --check
# exit 0
cargo test -p nes-engine --locked
# exit 0; 29 passed, 0 failed
```

These are local own-golden results, not an external comparison. The first
operation is assigned coordinate 13 based on the observed Mesen probe write
coordinate; this does not establish a general reset/cycle mapping. The v2
schedule is not executable as written; a new timing schedule would be a
separately approved change. The fixture's `$4015` read/open-bus reproduction and
DMC playback under the fixture's APU-side preloaded-memory policy also remain
unvalidated. Accordingly, no composition ROM/capture or
representative-composition match is claimed. `BandLimitedBox4` remains
provisional; these hashes are not PCM tolerances.

#### Root and standalone validation after DMC/golden changes

Orchestrator integration reruns after the authorized correction and own-golden
refresh observed:

| Command | Result |
|---|---|
| `cargo fmt --check` | Exit 0. |
| `cargo clippy --workspace --all-targets --locked` | Exit 0. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0. |
| `cargo test -p nes-engine --locked` | Exit 0; 29 passed, including both M2 composition tests. |
| `cargo test --workspace --locked` | Exit 101; exact DMC differential fails with `mismatch_count=115`. |
| `cargo test --workspace --locked --no-fail-fast` | Exit 101; 286 passed, 1 failed, 1 ignored. The only failing target is `nes-apu --test m2_rsemu_dmc_reference`; both engine M2 fixtures pass. Full output: `/tmp/opencode/chipcomposer-m2-evidence/qa-final/workspace-post-golden-refresh.log`. |
| `cargo fmt --manifest-path verification/m2-rsemu-dmc/Cargo.toml -- --check` | Exit 0. |
| `cargo test --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked` | Exit 0; 4 passed. |
| `cargo run --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -- check verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json` | Exit 0; `result=match`. |
| `cargo tree --manifest-path verification/m2-rsemu-dmc/Cargo.toml --locked -e features` | Exit 0; isolated pinned rsemu graph, no CPU crate. |

The separate reference self-golden confirms the pinned rsemu output is
reproducible; it does not resolve the 115-record ChipComposer differential or
establish hardware truth.

#### Independent final QA follow-up after golden refresh

The independent QA specialist verified the current v1/v2 fixture hashes against
this report and confirmed both refreshed engine tests pass as local own-goldens.
Its read-only schedule checks found v1 still has 110 events with 14 duplicate-
cycle groups; v2 has 110 strictly increasing events beginning at cycle 13, with
95 adjacent one-cycle gaps. V2 remains labeled local-only/non-driver/non-CPU-
schedule and is not eligible for Mesen composition capture. QA also verified
the standalone rsemu fixture/output/lockfile hashes against its README. The
earlier independent audit file remains historical and unedited.

Independent QA observed:

| Command | Result |
|---|---|
| `cargo fmt --check` | Exit 0. |
| `cargo clippy --workspace --all-targets --locked` | Exit 0. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0. |
| `cargo test -p nes-engine --locked` | Exit 0; 29 passed. |
| `cargo test --workspace --locked` | Exit 101; stopped at `nes-apu --test m2_rsemu_dmc_reference`, 48 passed and 1 failed in 49 executed cases; the comparator reported 115 mismatches. Later workspace targets were not run in this invocation. |
| `cargo test --workspace --locked --no-fail-fast` | Exit 101; 286 passed, 1 failed, 1 ignored. Only `nes-apu --test m2_rsemu_dmc_reference` failed, with 115 mismatches. |
| Standalone rsemu verifier format check | Exit 0. |
| Standalone rsemu verifier locked tests | Exit 0; 4 passed. |
| Standalone rsemu `check` against its committed expected output | Exit 0; `result=match`. |
| Standalone rsemu `cargo tree --locked -e features` | Exit 0; dependency graph isolated, no CPU crate. |

The QA follow-up confirms criterion 1 for the tested local scope, criterion 3
for the tested engine fixture scope, and criterion 4 only for the already
owner-approved measured silent workload/environment; QA did not rerun the CPAL
measurement. The owner has dispositioned the 115 records as non-tracker-critical
within scope, but the exact comparator remains failed. Criterion 5 remains
blocked: no independent composition reference/PCM comparison or justified
fixture-specific tolerance exists yet. These findings are not
hardware-conformance claims, M2 acceptance, or M3 authorization. The
already-recorded CPAL approval remains limited to its measured
silent workload/environment.

## 7. Current status and next actions

**Do not start or extend Milestone 3.** M2 remains **BLOCKED**. The owner
disposition for criterion 2 is recorded: the exact DMC comparator still fails
with all 115 records preserved, but the residuals are accepted as
non-tracker-critical within the explicit APU-side scope. This is not a
comparator pass or hardware-conformance claim. The callback baseline remains
approved only for its documented workload/environment.

The owner approved direct APU replay of unchanged v1 for criterion 5 and
authorized a bounded independent-reference feasibility study. CPU-emittability
is not required for this comparison. The exact v1 operation stream—including
the status read/open-bus input—and same-cycle order must not change; v2 remains
local-only. Criterion 5 stays blocked until
an independent reference supports all five channel outputs, the combined
nonlinear mixer, and reproducible PCM/filter comparison under the owner-defined
evidence requirement. `BandLimitedBox4` remains provisional.

1. The source-only candidate findings and bounded QA/Hardware Research
   follow-ups are recorded in
   `docs/implementation/milestone-2-independent-reference-feasibility.md`.
   No existing path satisfies COMP-3. TetaNES and RustyNES remain unvalidated
   options with conflicting commit reports; neither is selected or established
   as meeting COMP-3.
2. Obtain a separate explicit owner decision before writing/building a
   test-only harness, adding any dependency, or integrating a reference. Resolve
   applicable license/provenance gates first.
3. If separately authorized, preserve unchanged v1 and its operation order;
   produce NTSC/PAL digital traces first, then the required combined-mixer and
   PCM/filter evidence. Complete focused technical and independent QA reviews
   and report remaining M2 gates.
4. Consider M2 acceptance only after the required independent composition
   evidence, final validation, and focused reviews are complete. No M3
   continuation before explicit M2 owner acceptance.

M1 remains accepted and closed. ADR-006 remains provisional. No changes were
staged or committed. The pre-existing untracked
`docs/review/11-milestone-2-independent-audit.md` was not edited.
