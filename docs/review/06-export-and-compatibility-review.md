# ChipComposer — Export and Hardware Compatibility Review

## Overall judgment

The export architecture makes the correct distinctions among native project persistence, rendered WAV, NSF, game integration data, raw DMC, and lossy MIDI. It avoids two common but serious errors: treating an NSF as a ROM, and presenting an NSF export as proof that a game-specific driver/mapper integration is correct.

The design’s loss-plan state machine and mandatory validation of structural output are unusually robust. The remaining major dependency is the exact driver contract (H-01).

## NSF assessment

`docs/11-export-specification.md` correctly states that an NSF needs a 6502 executable plus data and header, and that INIT/PLAY conventions and NSF-player bank windows are distinct from a generic cartridge mapper. Its conservative NSF1 header treatment is appropriate for a v1 target that does not need NSF2 fields. Header byte layout, song index convention, region/speed fields, reserved fields, and independent playback tests are all specified.

The [NESdev NSF specification](https://www.nesdev.org/wiki/NSF) is the authoritative reference for the 128-byte header, song selection, speed fields, bank initialization, region bits, and driver entry points. The existing document’s own NESdev and FCEUX citations are appropriate; generated artifacts should still be independently parsed and played.

Important caveats:

- Valid structure and header fields do not prove that the INIT/PLAY code is correct.
- NSF players may differ in permissive behavior; an emulator success is not a physical-hardware guarantee.
- Dual-region export must select the correct tables and sample variants, not merely set a header bit.
- NSF bank-window conventions must not be copied into a game integration manifest as if they were a cartridge mapper.

## Game integration assessment

The game-integration specification is realistic because it requires a selected driver ABI, toolchain/linker inputs, mapped sample lifetime, vectors, RAM/ROM use, update scheduling, and clean example builds. It correctly avoids arbitrary ROM patching and distinguishes measured driver cycle cost from general hardware claims.

For actual game compatibility, hardware validation can verify declared address/length constraints and analyze a modeled driver schedule. It cannot certify unknown game timing, mapper bank lifetimes, IRQ/NMI conflicts, OAM/DMC interactions, or the game’s cycle budget without the target game/toolchain and workload. The spec mostly says this correctly; retain those qualifiers in user-facing diagnostics and release language.

## DMC assessment

The address/length alignment rules, 4081-byte per-sample limit, wrap behavior, region tables, conversion provenance, and driver-specific aggregate memory accounting are appropriate. The documents correctly avoid claiming that a complete 16 KiB region is necessarily available for samples.

One useful distinction to preserve in implementation:

- **DMC hardware encoding:** legal address/length/rate and playback behavior.
- **Driver/game layout:** where bytes live and how mapping remains valid for the whole DMA playback.
- **Conversion policy:** downmix/resampling/encoding choices and sound quality.
- **DMA timing:** effect on CPU execution and game code, which is not inferred from sample bytes alone.

## Non-strict export policy

The three export policies are conceptually sound:

- Native/preset persistence remains lossless for structurally valid but strict-incompatible projects.
- Strict musical exports block on all errors.
- Acknowledged non-strict exports require an exact loss plan and still cannot waive malformed encoding, integrity, layout, or verification failures.

This is safer than a generic “force export” boolean. The project should keep the exact generated loss report and require new acknowledgement if the plan changes.

## High finding

### H-01 — Driver/ABI is not frozen

The initial driver is explicitly provisional. Until the exact runtime and profile are pinned and compiled/played through an independent verifier, strict export cannot be promised. See [H-01](01-critical-findings.md#h-01--strict-export-has-no-approved-frozen-driver-contract).

## Other findings

- **M-01:** Product name is inconsistent (“NES Studio” vs required “ChipComposer”).
- **M-06:** “Strict Hardware” mode includes driver conformance; retain separate provenance labels.
- **M-08:** Device reconfiguration details affect preview only, not file export.
- **L-01:** `docs/11-export-specification.md` §1.1 repeats the WAV/MIDI/DMC manifest-sidecar sentence. Editorial cleanup only.

## Decisions that can remain unchanged

- NSF and game integration are separate targets.
- No arbitrary ROM patcher in v1.
- 6502 source/binary is a target artifact and remains outside the Rust desktop implementation.
- DMC layout totals are driver/mapper-dependent.
- Independent verification is required; external emulators are not silently bundled.
- Export artifacts carry a reproducibility manifest and hashes.

## References

- [NESdev NSF](https://www.nesdev.org/wiki/NSF)
- [NESdev APU DMC](https://www.nesdev.org/wiki/APU_DMC)
- [NESdev DMA](https://www.nesdev.org/wiki/DMA)
- [FamiStudio Sound Engine](https://famistudio.org/doc/soundengine/)
- [FamiStudio export](https://famistudio.org/doc/export/)
- [FCEUX NSF format reference](https://fceux.com/web/help/NSFFormat.html)

