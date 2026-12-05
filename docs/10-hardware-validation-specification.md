# Hardware Compatibility Analyzer Specification

**Status:** proposed  
**Owners:** pure rules in `nes-domain`/`nes-hardware`; compile/playback diagnostics in `nes-engine`; target/layout checks in `nes-export`; presentation in GUI.  
**Core rule:** distinguish document integrity, documented hardware behavior, driver restrictions, export/resource restrictions, emulation policy, and product preferences.

## 1. Operating modes

### Composer Mode

- Structurally valid but target-unsupported musical values may be stored and edited.
- Validation displays contextual diagnostics and Strict Target compatibility status is false until errors are resolved.
- Playback compiles only a defined safe approximation or silence for unsupported values and names that result; it never writes accidental wrapped register values.
- Acknowledged non-strict export can waive only diagnostics with `non_strict_loss: Some(...)`; the user accepts the exact rule set and loss-plan hash. Integrity/export/layout/output-validity errors always block. Unsupported values are lowered only by the declared silence/omit/approximation behavior and listed in the manifest, never emitted as accidental register values.

### Strict Target Mode

- A domain transaction is validated before commit. Error-severity violations for the active hardware+driver target reject the entire transaction and leave undo history unchanged. `project.validation.mode` is the only mode source used by editing and validation APIs.
- Switching Composer→Strict first validates the whole project and is rejected if existing errors remain; the project stays in Composer mode. Strict→Composer is allowed. Strict driver/profile changes are also atomic and rejected if the new target has errors.
- Hardware-valid but silent/click-prone configurations remain allowed with warnings. “Strict Target” means representable by the selected hardware profile and driver, not “always aesthetically safe.” A driver limitation is labeled Driver, never Hardware.
- Structural integrity errors are rejected in both modes.
- Export repeats full validation against frozen project/driver/target; edit-time success is not a cache-based bypass.

### Optional “Audible/Safe Musical Range” policy

A separate user preference may elevate low-pulse-timer, ultrasonic-triangle, sweep-overflow, or DMA-risk warnings to errors. Its diagnostics use `POLICY`, not `HARDWARE`, so users do not confuse a conservative editor preference with an APU limitation.

### Implemented Phase 1 static subset (2026-12-04)

`nes-domain` now has a separate `validate_static_hardware(project)` pass used by
the transaction and initial-state validation paths. It is not part of
`validate_integrity` because Composer Mode must be able to retain
target-unsupported values with diagnostics while Strict Target rejects them
before commit.

Implemented in this remediation:

- `HW-PULSE-TIMER-RANGE` — Error / Hardware / StaticHardware when the pulse
  timer would exceed 11 bits;
- `HW-TRI-TIMER-RANGE` — Error / Hardware / StaticHardware when the triangle
  timer would exceed 11 bits;
- `HW-PULSE-LOW-TIMER` — Warning / Hardware / StaticHardware for representable
  timers in the documented `0..=7` pulse silence range;
- `HW-DMC-REGION-VARIANT` — Error in Strict Target and Warning in Composer when
  a DMC sample referenced by a DMC instrument lacks the active-region converted
  variant;
- `HW-DMC-WRAP` — Warning when a referenced DMC sample's placement crosses
  `$FFFF`. Unreferenced library samples are not target-validated by this pass.
  The catalog's “Strict allowed only if the driver mapping defines wrapped data”
  condition is **not enforceable** until `DriverProfile` exposes a memory-map
  contract; this remediation therefore emits a Warning and does not claim the
  strict conditional is implemented.

Existing integrity validation already covers note/channel constraints, DMC
length/rate/base placement, instrument ranges, and the documented driver limits
are covered by `validate_against_driver`. Some of those existing checks use
`DOMAIN-*` rule IDs and `Integrity`/`SchemaReference` provenance where the future
catalog may prefer `HW-*`/`Hardware`; they still reject in both modes. Renaming
or re-layering those rule IDs remains a diagnostic-contract decision, not part of
this static-pass remediation.

Deferred because the source documents do not define an unambiguous rule or
because the required driver/layout contract is provisional:

- `HW-TRI-ULTRASONIC` (no numeric threshold in the rule catalog);
- `HW-PULSE-SWEEP-OVERFLOW`/`HW-PULSE-SWEEP-LOW` (effective register policy when
  `sweep: None` is unresolved);
- `HW-TRI-COUNTER-ZERO` (active-instrument/counter start semantics need a
  documented matrix);
- driver memory/cycle rules and any measured-runtime rule;
- sequence-applicability validation (no complete per-kind matrix is documented).

Warning-only rules are never promoted to Strict errors by this pass.

## 2. Analysis stages

| Stage | Inputs | Examples | When |
|---|---|---|---|
| Schema/reference | Raw package/domain | Unknown enum, duplicate ID, wrong channel pattern | Load and every transaction |
| Static hardware | Project + region | Note needs timer >2047; DMC length >4081 | Incremental after edit |
| Driver capability | Project + exact driver profile | Unsupported groove/effect/macro; instrument limit | Edit/compile |
| Compiled timeline | `CompiledSong` | Same-tick effect conflict, seek/loop state, tick density | Playback compile |
| Export/layout | Target + driver + mapper | NSF bank invalid, DMC bank lifetime, ROM vectors overlap | Export |
| Measured runtime | Real driver/CPU/game workload | Worst PLAY cycles, DMC/OAM timing risk | Verification/native game |

The UI labels measured values separately from estimates. A static analyzer must not claim exact driver cycle timing without executing/modeling that driver.

## 3. Diagnostic schema and presentation

Every diagnostic has:

- stable rule ID and rule version;
- severity `Info`, `Warning`, `Error`;
- layer `Hardware`, `Driver`, `Export`, `Emulation`, `ProductPolicy`, `Integrity`;
- primary entity/project location plus all related reused-pattern occurrence locations, and observed/expected values;
- explanation and concrete remediation;
- NESdev URL/section or driver/export contract reference;
- analysis stage and target identity;
- optional `non_strict_loss` behavior; `None` means the error can never be waived;
- optional suppression scope/reason.

Example:

```text
HW-PULSE-LOW-TIMER · Warning · Hardware
Pulse 1, Verse/order 2/row 18: MIDI note 96 quantizes to timer 5 on NTSC.
The register is writable, but timers below 8 silence pulse output.
Action: transpose down, choose another channel, or retain intentional silence.
Reference: NESdev APU Pulse, Sequencer operation.
```

Errors cannot be suppressed for strict export. Warnings may be suppressed per exact instance/rule/project with reason; suppression never changes the engine result and is listed in export review.

## 4. Document integrity rules (both modes)

| ID family | Rule |
|---|---|
| `INT-REF` | All song/section/order/pattern/instrument/sample/loop references resolve and have expected kind/channel |
| `INT-ID` | IDs unique, next-ID counter valid, no duplicate rows/effect columns |
| `INT-BOUNDS` | Rows/order counts and values fit declared software resource ceilings |
| `INT-CHANNEL` | Chromatic/noise/DMC note kinds and instrument/sequence kinds match channel |
| `INT-SCHEMA` | Package version, required fields, assets/hashes and paths validate |
| `INT-MONO` | Canonical channel stream has one note-on per position; overlaps are resolved before commit, not stored as hidden polyphony |
| `INT-TRI-VOLUME` | No serialized conventional triangle APU volume parameter; a driver/mixer trick must be a distinct supported construct |

These are not creative hardware warnings. Invalid integrity data is not handed to the engine.

## 5. Hardware rule catalog

Citations are consolidated in [Hardware Research](01-hardware-research.md); each implementation rule should link its precise section.

### 5.1 Pulse

| Rule ID | Condition | Default severity/layer | Strict behavior |
|---|---|---|---|
| `HW-PULSE-TIMER-RANGE` | Requested pitch requires `t<0` or `t>2047` | Error / Hardware | Reject target compile/edit |
| `HW-PULSE-LOW-TIMER` | Quantized current `t<8` | Warning / Hardware | Allow representable silence |
| `HW-PULSE-SWEEP-OVERFLOW` | Calculated target >`7FF`, including sweep disabled | Warning / Hardware | Allow intentional mute; show target calculation |
| `HW-PULSE-SWEEP-LOW` | Current/sweep result <8 | Warning / Hardware | Allow silence |
| `HW-PULSE-SWEEP-CHANNEL` | Compiler uses wrong P1/P2 negated arithmetic | Error / implementation conformance | Release-blocking test, not user suppression |
| `HW-PULSE-DUTY` | Duty not 0…3 after schema decode | Error / Integrity | Reject |
| `HW-PULSE-VOLUME` | Constant/envelope divider outside 4-bit register | Error / Integrity or conversion error | Reject |
| `HW-PULSE-HIGH-WRITE` | Driver pitch update repeatedly writes high bits/reset phase | Info or Warning / primary Driver, related Emulation | Show click risk; driver-specific mitigation |

Timer 0…7 must not be rejected as “unwritable.” Frequency conversion states region, rounding and exact resulting timer/frequency.

### 5.2 Envelope/length

| Rule ID | Condition | Default |
|---|---|---|
| `HW-ENVELOPE-PERIOD` | Envelope divider outside 4-bit | Integrity error |
| `HW-ENVELOPE-CONFLICT` | Instrument requests arbitrary software volume while hardware envelope active without driver composition rule | Driver error strict / warning Composer |
| `HW-LENGTH-INDEX` | Length index outside 5-bit | Integrity error |
| `HW-LENGTH-DISABLED` | Timeline loads length while channel disabled | Engine conformance error; compiler must enable correctly |
| `HW-LENGTH-SHORT` | Graphical duration exceeds selected nonhalting length or ends earlier than expected | Info/Warning, primary Driver with related Hardware explanation |

Length values are table entries/half-frames, not arbitrary milliseconds. Envelope loop/length halt sharing is displayed together.

### 5.3 Triangle

| Rule ID | Condition | Default |
|---|---|---|
| `HW-TRI-TIMER-RANGE` | Requested pitch outside 11-bit representable timer | Error strict |
| `HW-TRI-ULTRASONIC` | Very low timer/ultrasonic sequence or abrupt transition | Warning/Info; valid hardware |
| `HW-TRI-COUNTER-ZERO` | Note starts with linear/length counter zero | Warning; sequencer remains halted |
| `HW-TRI-HELD-DAC` | Note cut/halt assumed to produce immediate zero | Info/Warning; output holds last step |
| `HW-TRI-RETRIGGER` | Driver retrigger does not reload required counters/flags | Driver compile error |
| `HW-TRI-VOLUME-TRICK` | DMC `$4011` used to alter triangle/noise gain | Info/Warning nonlinear mix side effect, not triangle register |

There is no pulse-style `t<8` silence rule for triangle.

### 5.4 Noise

| Rule ID | Condition | Default |
|---|---|---|
| `HW-NOISE-PERIOD` | Index outside 0…15 | Integrity error |
| `HW-NOISE-REGION-TABLE` | Compiler uses NTSC table for PAL or reverse | Conformance error |
| `HW-NOISE-PITCH-APPROX` | MIDI/chromatic input mapped to noise index | Info; approximate mapping shown |
| `HW-NOISE-SHORT-SEQUENCE` | Documentation/UI assumes short mode always 93 | Conformance error; can be 31/93 by state |
| `HW-NOISE-VARIANT` | Earliest RP2A03-specific mode/rate requested on normal profile | Hardware profile error/unsupported variant |

### 5.5 DMC

| Rule ID | Condition | Default |
|---|---|---|
| `HW-DMC-RATE` | Rate index outside 0…15 | Integrity error |
| `HW-DMC-REGION-VARIANT` | Active/dual target lacks the required NTSC/PAL converted variant or selects the wrong region's rate table | Error strict target; Composer warns and requires explicit conversion before export |
| `HW-DMC-LENGTH` | Converted length not `16L+1` or >4081 | Error hardware encoding |
| `HW-DMC-ADDRESS` | Initial start not `$C000+64A` / outside `$C000…$FFC0` | Error hardware encoding |
| `HW-DMC-WRAP` | Playback crosses `$FFFF` and wraps to `$8000` | Warning hardware; strict allowed only if driver mapping defines data at wrapped addresses |
| `HW-DMC-DELTA` | Encoder uses signed/wrapping, ±1 delta, or arithmetic saturation | Conformance error; LSB-first conditional ±2 is required, leaving level unchanged when the step would exceed 0…127 |
| `HW-DMC-IRQ-LOOP` | Driver expects sample-end IRQ with loop set or at final-bit completion | Driver/hardware semantic error |
| `HW-DMC-RESTART` | Trigger writes D=1 while bytes remain and expects restart | Warning/driver semantic mismatch |
| `HW-DMC-HELD-LEVEL` | Stop expected to zero output immediately | Info; buffered bits/level persist |
| `HW-MIXER-TND` | `$4011`/sample level materially changes triangle/noise gain | Info/Warning with measured level context |

The 4081-byte limit applies to one `$4013` sample. The total sample budget is **not** universally “16 KiB”: banking, wrap, code/vectors and driver layout determine project totals. A driver memory overflow uses `DRV-DMC-MEMORY` or `EXP-LAYOUT`, not a fictitious APU total rule.

### 5.6 Frame/status/DMA

| Rule ID | Condition | Default |
|---|---|---|
| `HW-FRAME-REGION` | Wrong region sequence/table | Conformance error |
| `HW-FRAME-WRITE-DELAY` | Model omits 3/4-cycle `$4017` delay or mode-1 immediate Q/H | Conformance error |
| `HW-STATUS-IRQ` | Read/write clears wrong IRQ kind | Conformance error |
| `HW-DMC-DMA-BUDGET` | Constant unconditional four-cycle model used for detailed timing | Conformance error; normal 3/4 plus scoped exceptions |
| `EMU-DMC-DMA-RISK` | Active DMC + dense driver/game workload | Info/Warning only when schedule or bounded estimate supports it |
| `EMU-DMC-READ-CONFLICT` | Game repeatedly reads side-effect registers during NTSC DMC DMA | Hardware integration warning; game code input required |
| `EMU-RESET-STATE` | Render depends on uncertain physical power-up state | Emulation warning; deterministic reset model disclosed |

## 6. Driver and product rule catalog

Exact IDs/limits come from the selected versioned driver profile.

| ID family | Examples |
|---|---|
| `DRV-EFFECT` | Effect/operand unsupported or conflicting on channel/tick |
| `DRV-TEMPO` | Custom NSF rate, groove, tempo change or rows/beat unsupported |
| `DRV-INSTRUMENT` | Macro combination, sequence length/speed, arpeggio, or hardware-sweep configuration unsupported by the selected driver |
| `DRV-LIMIT` | Songs/orders/patterns/instruments/samples exceed compiler/runtime limits |
| `DRV-SEEK` | Row-level seek/loop cannot reproduce requested state |
| `DRV-DMC-MEMORY` | Samples exceed driver's fixed/banked layout or alignment constraints |
| `DRV-CYCLES` | Measured/worst-case update exceeds configured game budget |
| `POLICY-RANGE` | User's conservative audible range disallows hardware-valid silence/ultrasonic output |
| `POLICY-CHORD` | Chord assist lacks enough enabled channels; unassigned notes require user action |

Driver updates require revalidation. A project must not silently switch driver version to make errors disappear.

## 7. Export rules

| ID family | Checks |
|---|---|
| `EXP-NSF-HEADER` | Magic/version/song count/start/metadata/NUL/reserved/region/speed fields |
| `EXP-NSF-MAP` | Load/INIT/PLAY mapping, payload bounds, bank initial/runtime transitions |
| `EXP-NSF-ABI` | Driver wrapper preserves player stack and INIT/PLAY conventions |
| `EXP-GAME-ABI` | Native initialization/update pointers/region/song indices correct |
| `EXP-GAME-MAP` | Mapper/vectors/ZP/BSS/PRG/layout and active bank lifetime |
| `EXP-DMC-LAYOUT` | Addresses/lengths/banks/no vector overlap/alignment |
| `EXP-MIDI-LOSS` | Loss report includes effects/macros/noise/DMC/tempo/channel mappings |
| `EXP-VERIFY` | Required independent verification missing/failed; severity set by release policy |

NSF success never clears `EXP-GAME-*` rules.

## 8. Incremental analysis and caching

- Cache key includes project revision, changed entity closure, hardware region, driver ID/version, compiler/rule registry version and export target.
- Editing a pattern invalidates its diagnostics and all arrangement locations that reference it.
- Instrument edits invalidate instruments, referencing patterns, compiled songs and sample/feature requirements.
- Region/driver/timing changes invalidate all relevant results.
- UI may display stale results only with a visible “analysis pending” state; strict export always waits for fresh analysis.
- Background results carry generation IDs and cannot overwrite newer results.
- Full analysis is bounded by validated project resource ceilings and supports cancellation between entities/songs.

## 9. Remediation actions

Where safe, diagnostics offer one explicit command:

- transpose/clamp to a representable note (show new timer);
- select another channel or open chord assignment preview;
- resolve overlap by cut/retrigger;
- replace unsupported effect/instrument mode;
- reconvert/pad/truncate DMC with audible-preview warning;
- open DMC layout and move sample/bank;
- switch driver only as a deliberate project-wide operation with full report;
- navigate to exact tracker/roll/instrument/sample/export location.

No automatic fix is applied silently. Destructive sample truncation and pattern resizing require confirmation and are undoable.

## 10. Validation acceptance tests

1. Every rule has valid/invalid/boundary tests and citation/contract metadata.
2. Strict transaction rollback and Composer commit produce expected states.
3. Hardware-valid silence/ultrasonic cases remain allowed with warnings unless optional policy elevates them.
4. Hardware vs driver DMC total limits and wrap behavior are labeled correctly.
5. Reused-pattern edits invalidate all affected locations without duplicate stale results.
6. Region/driver version changes recompute all dependent values.
7. Suppressed warnings remain visible in review and cannot hide strict errors.
8. No analyzer performs audio/file/device work in the RT callback.
