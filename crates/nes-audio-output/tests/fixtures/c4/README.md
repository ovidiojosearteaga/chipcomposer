# C4 callback workload fixtures

`strict_project.json` is **not** copied here: the normal C4 workload reuses
`crates/nes-engine/tests/fixtures/m3/strict_project.json` unchanged (SHA-256
`83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d`). It is
compiled in tests with the production compiler, the same test driver profile
and asset bytes as the M3 tests, and
`EffectExecutionRegistry::with_provisional_builtins()`.

`stress_project.json` (SHA-256
`1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78`) is the
deterministic output of transform v1 applied to the strict fixture:

1. Metadata: `title = "All Entities (C4 Stress)"`, documented `comments`,
   `revision = 8`.
2. Song 2: `timing.ticks_per_row = [1, 1]`; Main section (id 3) has four
   64-row orders `[4,5,6,7,8]`, `[4,null,6,null,8]`, `[4,5,6,7,8]`,
   `[4,5,6,7,8]`; Tail section (id 9) keeps one 16-row order
   `[4,5,6,7,8]`. Loops become an order-scope loop at Main order 0 row 0 and a
   song-scope loop at Main order 0 row 0 (the compiler selects the order loop,
   so loop range is `[0, 1909090)` CPU cycles).
3. Patterns 4..8 become 64-row dense five-channel patterns:
   - Pulse 1: chromatic notes on rows `0,4,...,60` alternating instruments 40
     and 44; sustained `pitch.slide_up`/`pitch.slide_down`/`pitch.bend` and
     immediate `volume.set` effects; volume-only rows `2,6,...,58`; cut at 63.
   - Pulse 2: chromatic notes on rows `0,4,...,60` alternating instruments 44
     and 40; `pitch.slide_up`/`pitch.slide_down`/`pitch.bend`/`volume.set`
     effects; volume-only rows `2,6,...,58`; cut at 62.
   - Triangle: chromatic notes on rows `0,4,...,60` (instrument 41 on row 0);
     sustained pitch effects alternating per note; cuts at 10 and 30; release
     at 62.
   - Noise: noise notes on rows `0,4,...,60` alternating instruments 42 and 45;
     `volume.set` effects on alternating notes and rows `2,6,...,54`; release
     at 19; cut at 63.
   - DMC: repeated DMC notes on rows `0,2,...,62` with rate indices cycling
     `[3,5,7,9,4,6,8,10]` (instrument 43 on rows 0 and 32); cuts at
     `11,27,43,59`.
4. Instrument 45 `Noise Alt` is appended (normal mode, constant volume 12,
   length halt false/index 4, no macro sequences).

The integration test `stress_fixture_matches_documented_derivation` recomputes
this transform from the strict JSON value and asserts equality with the
checked-in stress fixture, so drift between the two files fails the suite.

## Recorded compiled identities (48 kHz test profile)

| Workload | Fixture SHA-256 | Timeline content hash | Compilation identity hash | Ops | Loop ops | Duration cycles | Loop range |
|---|---|---|---|---|---|---|---|
| strict | `83c92d49fb0992e0f6a0523c256d969a99d4310220493e2100a1002437c9ab8d` | `65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1` | `02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80` | 633 | 144 | 4,205,965 | `(1,193,181, 2,416,193)` |
| stress | `1474723b720e4744752a3bc74028855276e23e28f5735d39178e6d0921da1b78` | `28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92` | `6fc9e9deba76dac2baaa6110682f827c7a4a9e27be99bdd49bc04cb3fdb1cd48` | 3141 | 806 | 8,113,636 | `(0, 1,909,090)` |

Both workloads exercise all five NES channels (status enable bits `0x1F`),
active pulse1/pulse2 timer/control voices, triangle, noise, DMC playback with
a preloaded DMC memory image, note starts/cuts/releases, macro/voice changes,
all four registered effects (`pitch.slide_up`, `pitch.slide_down`,
`pitch.bend`, `volume.set`), and pattern reuse/order transitions. Stress loop
operation density is >3x strict and total DMC/pulse2 activity is >10x strict,
while remaining inside the test driver limits (patterns/orders <= 1024 rows,
instruments/samples well below limits).
