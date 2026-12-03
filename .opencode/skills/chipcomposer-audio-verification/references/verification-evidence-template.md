# ChipComposer Verification Evidence

Use one record per claim or clearly bounded group of checks. Mark fields `not applicable` rather than silently omitting relevant context. This template records evidence; it does not define pass thresholds.

## Claim and scope

- **Claim / question:**
- **Evidence class:** functional correctness / hardware accuracy / renderer behavior / real-time safety or performance / reproducibility / target-driver parity / other
- **Layer and scope:**
- **Requirement, rule ID, contract, or gate:**
- **Status:** pass / fail / not run / blocked / out of scope
- **Known limitations or exclusions:**

## Fixture and provenance

- **Fixture name, version, source, and license/provenance:**
- **Fixture hash(es):**
- **Hardware region and CPU/APU revision (or not applicable):**
- **Reset/initial-state model:**
- **CPU/APU alignment and timing/order assumptions:**
- **Input data, register operations, song/project, or artifact:**
- **Input file/content hash(es):**

## Implementation and environment

- **Implementation commit/version:**
- **APU/engine/compiler/renderer version and configuration:**
- **Driver ID, source revision/hash, configuration/feature flags, binary hash (if applicable):**
- **Reference emulator/player/ROM/tool version and configuration:**
- **Platform:** OS/version, CPU/device/backend, build mode, and other relevant environment
- **Dependencies or external tools relevant to the result:**

## Expected and observed behavior

- **Expected digital state/register/event trace:**
- **Observed digital state/register/event trace:**
- **Expected PCM/render result and hash (if applicable):**
- **Observed PCM/render result and hash (if applicable):**
- **Trace/PCM artifacts and locations:**
- **Comparison method:** exact integer / same-algorithm / metrics / other
- **Alignment, filter, gain, channel, and sample-rate settings:**
- **Tolerance and its evidence/approval source (or exact comparison):**
- **Discrepancies and investigation status:**

## Real-time measurements (when applicable)

- **Callback workload and actual/variable frame sizes:**
- **Allocation/deallocation result and guard scope:**
- **Queue capacity, producer/consumer assumptions, saturation behavior:**
- **Deadline metrics and measurement method:**
- **Underruns/xruns, device recovery, and soak duration:**
- **Reference device/budget approval status:**

## Reproduction and outcome

- **Exact command(s), arguments, and working directory:**
- **Setup and reproduction steps:**
- **Result details:** passed checks, failed checks, and raw output/log location
- **Checks not run or blocked, with reason:**
- **Approval/gate status affecting interpretation:**
- **Outstanding hardware/device/export/target verification:**
- **Report author/date:**
