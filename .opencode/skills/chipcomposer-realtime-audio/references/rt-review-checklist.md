# Real-Time Audio Review Checklist

Use this checklist for a callback, engine-context, queue, snapshot, output-adapter, or device-lifecycle change. It is a review aid; normative details and approval status remain in the linked project documents.

## Callback entry and bounded work

- [ ] Does the callback process only the actual host slice and a documented fixed command budget?
- [ ] Are loops, queue drains, DSP work, error paths, and catch-up bounded?
- [ ] Is there any wait, contended lock, I/O, logging/formatting, GUI/device discovery, arbitrary callback, or panic/unwind path?
- [ ] Are the complete callback call graph and dependency behavior understood?

See `AGENTS.md` §F, `docs/04-non-functional-requirements.md` §2, `docs/06-system-architecture.md` §§4–5, and `docs/09-audio-engine-specification.md` §7.

## Data ownership and queues

- [ ] Who owns each queue, command/event payload, buffer, sample reference, snapshot, and final drop?
- [ ] Is each producer/consumer relationship actually bounded and consistent with the queue contract?
- [ ] Are saturation, priority, coalescing/drop, cancellation, and rejection behaviors explicit?
- [ ] Is replacement state fully prepared before the callback can observe it?

See `docs/06-system-architecture.md` §§4–6, `docs/09-audio-engine-specification.md` §7, and `docs/16-api-contracts.md` §§7–8. Proposed queue/dependency choices still require their stated approval.

## Frame units and device adaptation

- [ ] Is canonical engine data mono signed-16-bit PCM, one sample per frame?
- [ ] Are frame count, channel count, interleaved samples, and bytes kept distinct?
- [ ] Does the adapter derive frames from the actual host slice and negotiated format?
- [ ] Are conversion buffers and DSP scratch prepared off-RT, with no callback growth?

See `AGENTS.md` §F, `docs/04-non-functional-requirements.md` §2, `docs/09-audio-engine-specification.md` §6, and `docs/16-api-contracts.md` §8.

## Destruction and recovery

- [ ] Can any callback operation drop the final reference, free a large payload, or run an unbounded destructor?
- [ ] Are old/rejected/cancelled contexts reclaimed off-RT on every path?
- [ ] Are device discovery, stream teardown/recreation, and format negotiation off-RT?
- [ ] Does recovery pause at the last acknowledged position and use `ResetVoices` unless complete checkpoint support is established?

See `docs/06-system-architecture.md` §4, `docs/09-audio-engine-specification.md` §9, `docs/04-non-functional-requirements.md` §6, and `docs/16-api-contracts.md` §§7–8.

## Evidence and decision status

- [ ] Are allocation/deallocation, saturation, variable-size, deadline, device-recovery, and relevant soak checks selected?
- [ ] Are measured budgets clearly marked provisional until approved?
- [ ] Does the report separate pass/fail/not run/blocked and avoid treating throughput as deadline proof?
- [ ] Are interface, backend, or ownership changes routed through the required contract/ADR approval process?

See `docs/12-testing-strategy.md` §7 and `docs/17-architecture-decision-records.md`. For test selection/reporting, load `chipcomposer-audio-verification`.
