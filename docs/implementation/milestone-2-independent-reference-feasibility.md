# Milestone 2 Independent Reference Feasibility Study

- **Study date:** 2026-12-22
- **Authorization:** COMP-2 in
  [`milestone-2-owner-decisions.md`](milestone-2-owner-decisions.md)
- **Status:** bounded, source-only candidate feasibility review complete;
  independent QA and Hardware Research follow-up reviews completed 2026-12-24;
  no candidate selected, built, integrated, or validated by execution.
- **Decision boundary:** this report supports a later owner decision only. It
  does not approve a dependency, harness, API, crate boundary, license, reference
  adoption, M2 acceptance, or M3.

## 1. Claim and scope

**Question:** Can an independent, version-pinned APU reference provide a
test-only path for replaying the exact v1 fixture and producing COMP-3's
all-channel, combined-mixer, and reproducible PCM/filter comparison evidence?

**Evidence class:** source-derived feasibility, provenance, API and licensing
review. This is not an execution result, hardware-accuracy result, or PCM
comparison.

This study assesses whether an independent APU reference could compare a fixed
register schedule. It does not assess canonical composition/domain correctness,
general deterministic software playback, or Strict Target/driver compatibility.
A successful comparison would not itself establish hardware truth or M2
acceptance.

**Authorized input:** unchanged
`crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json`,
SHA-256
`02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1`.
It contains 110 operations: 109 writes and one `$4015` `read_status` at CPU
cycle 2,500,000 with `open_bus=0x20`. Same-cycle order is the fixture array
order. It spans 15 distinct CPU-cycle positions, including 14 tied-operation
groups and 19 ordered writes at CPU cycle 0. The fixture also carries a 33-byte
DMC image at `$C000`, NTSC/PAL cases, checkpoints, and a 44.1 kHz PCM
configuration. The read and open-bus value are part of the input and must not
be omitted or changed. Direct APU replay is approved; CPU-emittability is not
required.

## 2. Result

No candidate was shown by this source-only study to satisfy the complete
COMP-3 evidence requirement. Two Rust APU implementations expose enough
cycle-stepping and channel state to be **plausible subjects for a separately
authorized test-harness evaluation**:

- TetaNES `tetanes-core` 1.0.0, using its `unstable` direct APU API.
- RustyNES `rustynes-apu` v3.8.0, using its public APU and snapshot APIs.

Neither provides a ready-made exact-v1 replay adapter. Each would need a new
test-only harness to define cycle mapping, DMC memory service, checkpoint
serialization/mapping, and PCM capture/comparison. Both `read_status` APIs lack
an open-bus input parameter and implement candidate-specific IRQ side effects;
the harness would need to preserve the fixture's exact read time and separately
handle or report open-bus composition. No execution established that either
candidate reproduces the required status semantics, digital traces, mixer
values, or PCM comparison for v1.

MesenCE 2.2.1 cannot replay the schedule through its existing unmodified
TestRunner/Lua/debug interfaces. Its source has C++ internals that might permit
a custom linked harness, but that route was not demonstrated and would require
separate architecture, tooling, provenance, and license review. It is not a
candidate through the existing interface.

**Conclusion:** TetaNES and RustyNES are possible subjects for a future owner
decision only; neither is recommended, selected, or approved. There is no
verified candidate meeting the complete COMP-3 checklist, and no integration or
implementation is authorized by this study.

## 3. Provenance discrepancy requiring resolution

The two source reviews returned conflicting Git commit identifiers for the same
nominal Rust candidate versions:

- TetaNES `tetanes-core` 1.0.0: one review reports
  `515b40f50af02a0399aac0efc02f86c80e7bf015` and the crate's `.cargo_vcs_info`,
  while the Rust Architect review reports
  `fd88b1514e85ad11ed77b94b32ea07be8fe15f27`. Both report crate checksum
  `36cc59c9090c75eb9fe4e80c8e7148143d4a2d2c3139af85627f25da2f46b38b`.
- RustyNES `rustynes-apu` v3.8.0: one review reports
  `97e09d908ecc4314de8b8b078d3991cb6a289af0`, while the Rust Architect review
  reports `7ee3bb2a068fc24464aac1ca8c42005e6d1e4b03`.

This study does not select which Git identifier is authoritative. The source
package checksum identifies the reviewed TetaNES crate archive, but the
commit-to-archive correspondence still needs reconciliation. RustyNES has no
crates.io package, so its exact source pin must also be resolved before further
technical evaluation. Do not treat either commit value below as a settled
integration pin.

## 4. Candidate capability matrix

| Candidate | Exact source/version and license declaration | Exact schedule, regions, checkpoints | DMC and status-read limits | Channels, mixer, PCM | Feasibility result |
|---|---|---|---|---|---|
| **TetaNES `tetanes-core`** | 1.0.0; crate SHA-256 `36cc59c9090c75eb9fe4e80c8e7148143d4a2d2c3139af85627f25da2f46b38b`; declares `MIT OR Apache-2.0`. Two review sources conflict on associated commit (`515b40f50af02a0399aac0efc02f86c80e7bf015` vs `fd88b1514e85ad11ed77b94b32ea07be8fe15f27`); see provenance note. | Public direct `Apu` calls cover fixture writes and preserve call order at tied cycles; explicit clock stepping and NTSC/PAL selection exist. `unstable` API is outside semver. No exact-fixture adapter or checkpoint schema exists. Reset/startup code has timing FIXMEs. | No APU-owned memory image; harness must service `dma_pending`/`load_buffer` under a declared policy. `read_status()` is callable at the fixture cycle, but accepts no open-bus input, does not set bit 5, and immediately clears frame IRQ. | Public five-channel outputs and nonlinear mixer tables are available. PCM is f32 band-limited synthesis with a fixed filter chain (including 440 Hz HP); no canonical i16 or exact-v1 capture CLI. No Trace/`BandLimitedBox4` parity established. | **Plausible for continued test-only harness feasibility**, conditional on a separately approved harness and execution. Capability and output comparison remain unverified. |
| **RustyNES `rustynes-apu`** | v3.8.0; no crates.io package found. Two review sources conflict on source commit (`97e09d908ecc4314de8b8b078d3991cb6a289af0` vs `7ee3bb2a068fc24464aac1ca8c42005e6d1e4b03`); crate declares `GPL-3.0-or-later`, while workspace declares `GPL-3.0-only`; source records derived-code provenance/notice obligations. | Public register writes, exact call-order mutation, NTSC/PAL, public cycle controls, and versioned snapshots exist. Direct harness must drive per-cycle DMC end-of-cycle promotion and define write placement. No exact-fixture adapter. | APU has a DMC polling protocol but no memory image; harness supplies memory and completion/service timing. `read_status()` accepts no open-bus input and schedules candidate-specific lazy frame-IRQ clearing. | Public five-channel outputs and nonlinear mixer are available. PCM is f32 band-limited BLEP output with configurable filter models; no canonical i16 CLI or final-tail flush. Optional debug trace has a bounded one-frame capacity. | **Plausible technically, but license/provenance is a prominent unresolved gate.** Not buildable/adoptable under this study; technical output remains unverified. |
| **MesenCE** | 2.2.1; commit `20ba206cef5ba207c21203176d02cb9f43dda9fb`; source archive SHA-256 `10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395`; source declares GPL-3.0. | Existing TestRunner/Lua/debug path has no arbitrary APU-cycle stepping/injection, no CPU/APU-cycle callback, and no synchronized arbitrary-cycle checkpoint API. Existing debug writes do not advance the APU. | Lua/debug `$4015` access is a peek, not side-effecting CPU read; it lacks the fixture open-bus merge. DMC is served through CPU DMA. | Combined nonlinear mixer exists in source, but headless TestRunner has no PCM/sample-buffer capture route. Existing WAV capture is through separate UI/Interop recording. | **No-candidate through existing interfaces** (high confidence from source review). A custom C++ linked harness is only an unverified possibility and is outside this authorization. |

These are capabilities inferred from source reviewed by Sequencing and the Rust
Architect, not validated behavior. The separate Hardware Research and QA
follow-up reviews of this feasibility record were completed on 2026-12-24;
neither validates candidate behavior by execution. A candidate's ability to
expose a call or state field does not demonstrate agreement with ChipComposer
or physical hardware.

## 5. Source locators and details

Locators below identify files and line ranges in the nominal-version source
copies examined by the delegated read-only reviewers. Because the Rust commit
identifiers conflict as described above, those Rust locators must be verified
against a reconciled pin before future work. MesenCE source is commit-pinned.
No source was compiled or executed for this study.

### TetaNES

- Provenance, license and `unstable` gate: `tetanes-core/Cargo.toml:1-34`,
  `tetanes-core/src/lib.rs:22-44`, `.cargo_vcs_info.json`; checksum and
  conflicting commit reports are described above. `tetanes-core` brings a
  broader emulator dependency set than an APU-only library.
- Cycle, reset, writes and status read: `tetanes-core/src/apu.rs:85-202`,
  `380-416`, `484-672`, `708-721`; `apu/dmc.rs:271-294`;
  `apu/frame_counter.rs:179-193`.
- Channel outputs and mixer: `apu/pulse.rs:178-217`,
  `apu/triangle.rs:91-116`, `apu/noise.rs:125-152`, `apu/dmc.rs:199-215`,
  `apu.rs:283-301,754-812`.
- DMC pending/service hooks: `apu.rs:681-693`, `apu/dmc.rs:103-139,177-198`;
  existing full CPU service path `cpu.rs:770-848`, `bus.rs:408-420,513-534`.
- Status semantics: `apu.rs:609-651`; existing bus path
  `bus.rs:444-448`.
- PCM/filter: `apu.rs:109-111,303-310`; `apu/band_limited.rs:49-60,141-187`;
  `apu/filter.rs:96-137`.
- Independence caveat: ADR-006 lists TetaNES as the provisional production APU
  candidate. If it is selected for production, it cannot also serve as the
  independent oracle for that implementation.

### RustyNES

- Provenance, license and feature/API surface:
  `Cargo.toml:82,89-92`, `crates/rustynes-apu/Cargo.toml:8,17-36`,
  `crates/rustynes-apu/src/lib.rs:12-16,49-100`; source notices in
  `apu.rs:1-4`, `dmc.rs:1-4`, `blip.rs:1-4`, and `provenance.rs:1-4`.
  Its APU source provenance names Mesen2/TriCNES lineage for DMC behavior,
  Mesen2/puNES for channel code, and TetaNES-derived length-counter logic;
  this overlap must be considered when judging reference independence.
- Cycle, writes, reset, DMC service and status:
  `apu.rs:349-411,589-650,919-1100,1315-1374,1624-1754,1931-2021,2154-2197`;
  `frame_counter.rs:289-318`; CPU-bus DMC service in
  `rustynes-core/src/bus.rs:4256-4265,4380-4424,5271-5307,5854-5890`.
- Snapshots: `snapshot.rs:1-25,86-160,747-894`; audio-resume tests are present
  at `snapshot.rs:948-997,1097-1133` but were not run in this study.
- Mixer, debug trace and PCM/filter:
  `mixer.rs:32-80,168-241`; `provenance.rs:263-307,348-421`;
  `blip.rs:1-36,91-93,184-232,614-675`; `apu.rs:679-695,838-847`.

### MesenCE

- Provenance and existing runner: pinned source at
  `/tmp/opencode/chipcomposer-m2-evidence/mesence-source`; commit and source
  archive hash above. Existing interfaces:
  `UI/Utilities/CommandLineHelper.cs:180-190`,
  `UI/Utilities/TestRunner.cs:16-66`,
  `Core/Debugger/LuaApi.cpp:89-169,268-282,405-489`.
- Cycle advancement/debug-write distinction:
  `Core/NES/APU/NesApu.cpp:130-229`,
  `Core/NES/NesConsole.cpp:63-73`,
  `Core/Debugger/MemoryDumper.cpp:246-348`,
  `Core/NES/NesMemoryManager.cpp:111-150`.
- DMC bus service and status-read distinction:
  `Core/NES/APU/DeltaModulationChannel.cpp:59-71,122-167,185-240`,
  `Core/NES/NesCpu.cpp:405-415`,
  `Core/NES/NesMemoryManager.cpp:111-117`,
  `Core/NES/APU/NesApu.cpp:93-128`.
- State and PCM limitations:
  `Core/NES/APU/NesApu.cpp:244-260`,
  `Core/NES/NesConsole.cpp:100-110`,
  `Core/Debugger/LuaApi.cpp:1078-1103`,
  `Core/Shared/Audio/SoundMixer.cpp:68-165,186-199`,
  `Core/Shared/Audio/WaveRecorder.cpp:24-64`.
- C++ internals that might support a custom harness:
  `Core/NES/APU/NesApu.h:54-82`, `Core/NES/NesConsole.h:73-78`. This
  possibility is unbuilt and unverified.

## 6. License, architecture, and approval boundaries

- TetaNES's crate declares `MIT OR Apache-2.0`; that declaration is provenance
  information, not a legal review or authorization to add it as a dependency.
  Its direct API requires the semver-exempt `unstable` feature, brings a broader
  emulator dependency set, and overlaps with the provisional ADR-006 production
  candidate. The reported commit identifiers also need reconciliation.
- RustyNES's GPL declarations and source-derived provenance/notice records need
  human license and redistribution review before any build or use. This report
  makes no compatibility or legal conclusion. Its reported commit identifiers
  need reconciliation and its source lineage is not fully independent from
  TetaNES/Mesen-derived code.
- MesenCE's existing executable/tool route is external, but a new linked C++
  harness would introduce non-Rust implementation/tooling and GPL/provenance
  questions. It is neither authorized nor recommended by this feasibility
  result.
- Any dependency, candidate build, test-harness implementation, new API/crate
  boundary, or integration requires separate explicit owner authorization.
  ADR-006 remains provisional; no choice here changes its status.

## 7. Evidence limitations and next gate

| Check | Status | Notes |
|---|---|---|
| Pinned source, declared version/license, API surface | **Partially source-reviewed** | TetaNES archive checksum is recorded; both Rust candidates have conflicting commit reports requiring reconciliation. No legal review. |
| Exact v1 cycle/order replay | **Plausible, not run** | Both Rust candidates expose direct calls; harness-owned cycle mapping is still needed. |
| NTSC/PAL, reset/cycle origin and synchronized checkpoints | **Partially exposed, not validated** | Candidate policies differ; no fixture checkpoint comparison was run. |
| Five-channel and combined-mixer trace | **Plausible, not run** | Public taps/formula exist; no output data was produced. |
| DMC image/service policy | **Harness work required, not run** | Candidate APU APIs do not themselves provide the fixture's immutable memory-image service contract. |
| `$4015` read at cycle 2,500,000 and `open_bus=0x20` | **Partial API fit, not run** | Both Rust APIs can be called at a cycle but do not consume open bus; side effects differ. Exact replay/comparison is not established. |
| PCM/filter comparison | **Not run; COMP-3 gap** | Candidate renderers differ in filter/resampler, scaling, and output format. No PCM, alignment/phase policy, or fixture-specific tolerance was measured or justified. |
| MesenCE existing-interface injection/PCM | **No-candidate** | Existing interfaces cannot provide the requested combined exact-input path. |
| Hardware truth / physical-console conformance | **Out of scope** | No claim is made. |

The source-only candidate study did not build, install, link, or execute either
Rust candidate. It generated no COMP-3 five-channel/combined-mixer trace or
PCM/filter comparison. No dependency was added, and no fixture, schedule,
comparator, API, or production source was changed for the study.

The bounded QA and Hardware Research follow-up results and the exact DMC
comparator rerun are recorded in §8. No existing reference path satisfies
COMP-3. A separate owner decision is required before writing/building a
test-only harness, adding a dependency, or integrating a reference; resolve
applicable license/provenance gates before candidate execution. Such work would
be M2 Criterion 5 evidence work, not M3 authorization or acceptance. Keep the v1
fixture byte-for-byte unchanged. If authorized, first verify operation order
and CPU-cycle coordinates, region/reset policy, DMC service, status-read/open-bus
behavior, and synchronized digital traces. Only then can the harness produce
the required combined-mixer and PCM/filter evidence. No tolerance is set by this
source-only study.

## 8. Bounded closure reviews and evidence (2026-12-24)

### Independent follow-up reviews

- **QA verdict: PASS for the source-only feasibility record reviewed; not M2
  acceptance.** QA found no material mismatch or overclaim, verified the
  unchanged v1 fixture hash, and concluded that no existing path satisfies
  COMP-3. The existing rsemu route is DMC-only; the MesenCE differential is
  pulse-only; local own-goldens are not independent reference evidence.
  TetaNES and RustyNES remain unexecuted source-review candidates, not ready
  exact-v1 paths. The review did not certify this later closure addendum.
- **Hardware Research verdict: claims acceptable; no factual correction
  required.** The review confirmed the fixture facts, APU-level replay boundary,
  open-bus/status-read framing, and separation of candidate behavior, reset and
  service policy, renderer policy, driver policy, and hardware facts. It found
  no existing physical-hardware or full-composition oracle evidence. The
  hardware notes below capture scoped qualifications for a future authorized
  harness; they are not a second review of this addendum.

For any separately authorized harness record, use CPU-cycle coordinates. Treat
the fixture's `open_bus=0x20` as the supplied pre-read CPU-bus byte, not as full
CPU-bus emulation; only status bit 5 derives from that value. Apply `$4015`
read/write IRQ semantics from `docs/01-hardware-research.md` §9 (including
frame-IRQ versus DMC-IRQ clear behavior and the same-moment read rule). State
which mixer formula or candidate lookup table is compared; NESdev lookup tables
are approximations, not hardware truth (`docs/01-hardware-research.md` §11).
Reset phase and DMC byte-service/fetch timing remain declared emulation/harness
policies, not universal hardware reset or DMA-stall evidence
(`docs/01-hardware-research.md` §§8.1, 12). These are future-scope
qualifications, not authorization to create a harness or choose a candidate.

### Bounded rerun and preserved comparator result

The unchanged v1 composition fixture and checked-in rsemu fixture/output hashes
were checked:

```text
sha256sum crates/nes-engine/tests/fixtures/m2_representative_composition_v1/composition.json \
  verification/m2-rsemu-dmc/fixtures/dmc_reference_v1.json \
  verification/m2-rsemu-dmc/expected/dmc_reference_v1.output.json
```

The hashes matched the recorded values:

| Artifact | SHA-256 |
|---|---|
| Unchanged v1 composition fixture | `02f1d7fdf5a006fe2669db593c19ed43508c5be41969a003c6399d52921e87f1` |
| rsemu DMC fixture | `641ce945202faf25fd559ca99d31961bb71502bd2495f4efc9388e25a4549ac9` |
| rsemu expected output | `8c240737aeda2973302f64240a22d8fd56a1fc96701ca653a28395147c73ddef` |

Executed:

```text
cargo test -p nes-apu --locked --test m2_rsemu_dmc_reference -- --nocapture
```

**Result:** exit 101; 1 artifact/hash test passed and the exact DMC comparison
failed with `mismatch_count=115`. The comparator applied no normalization,
tolerance, or cycle shift. This rerun does not change or reinterpret any
mismatch, and it is not Criterion 5 evidence. The earlier independent QA capture
at `/tmp/opencode/chipcomposer-m2-evidence/qa-final/post-dmc-reference.log`
remains outside the repository; its SHA-256 is
`89a9d59b8dbd3d52bc81579bd79780caa963ccb0709b11a5182ebf2ef1439e60` and it
contains 173 lines, including all 115 `MISMATCH` records.

### Criterion 5 disposition

No existing path provides the exact unchanged-v1 all-five-channel and combined
nonlinear-mixer digital comparison together with reproducible PCM/filter output
and justified fixture-specific tolerance. The available rsemu comparator is
DMC-only and failing; MesenCE's existing differential is pulse-only and lacks
the combined-mixer/PCM path; local own-goldens are not independent evidence.
Neither source-reviewed Rust candidate has been executed or shown to satisfy
the complete requirement. No composition comparison, PCM/filter result, or
tolerance was produced by this closure work. Criterion 5 remains **BLOCKED**;
the five original criteria and the prior 115-record owner disposition remain
unchanged.
