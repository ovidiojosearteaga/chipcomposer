//! Automatic `$4017` frame counter.
//!
//! Sources: NESdev "APU Frame Counter", summarized in
//! `docs/01-hardware-research.md` §10. Event offsets and mode tables live in
//! `nes-hardware`; this module owns the delayed-write and sequencing policy.
//!
//! The exact 3/4-cycle write delay is phase-dependent on hardware. This
//! skeleton uses a documented deterministic policy: 4 cycles when the APU
//! half-cycle phase is 0 (a get/even cycle on the reset grid), otherwise 3
//! cycles. It is not a complete physical write-timing model.
//!
//! Frame IRQ flag semantics follow AccuracyCoin frame-counter tests I–M and
//! the pinned rsemu/MesenCE models: in four-step mode the flag is raised at
//! `29_828` and `29_829` (NTSC; `33_252`/`33_253` PAL) regardless of the
//! inhibit bit, and at the wrap position (`29_830`/`33_254`) it is cleared if
//! inhibited or set if not inhibited. The inhibit bit gates the IRQ line; this
//! APU exposes only the status flag, not an IRQ line.
//!
//! A non-peek `$4015` read reports the current flag and arms its clear for the
//! next get cycle (AccuracyCoin frame-counter tests 6–7/E–H). A frame-counter
//! set event on that clear cycle wins, leaving the flag set. On the
//! deterministic reset phase-0 grid even CPU cycles are get cycles and odd
//! cycles are put cycles, matching the documented 4-cycle get / 3-cycle put
//! `$4017` write delay.

use nes_hardware::{FrameCounterEvent, FrameMode, Region, frame_sequence};

/// Public debug/test snapshot of the frame counter.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FrameCounterState {
    /// Current mode.
    pub mode: FrameMode,
    /// `$4017` IRQ inhibit bit.
    pub irq_inhibit: bool,
    /// Pending frame IRQ flag.
    pub frame_irq: bool,
    /// CPU cycles since the current frame-counter base.
    pub cycle_in_frame: u64,
    /// Index of the next event in the region/mode sequence.
    pub next_step: usize,
    /// Effective cycle of a pending delayed `$4017` write.
    pub pending_write_cycle: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct PendingWrite {
    effective_cycle: u64,
    value: u8,
}

#[derive(Debug, Clone)]
pub(crate) struct FrameCounter {
    mode: FrameMode,
    irq_inhibit: bool,
    frame_irq: bool,
    clear_cycle: Option<u64>,
    base_cycle: u64,
    step: usize,
    pending: Option<PendingWrite>,
}

impl Default for FrameCounter {
    fn default() -> Self {
        Self {
            mode: FrameMode::FourStep,
            irq_inhibit: false,
            frame_irq: false,
            clear_cycle: None,
            base_cycle: 0,
            step: 0,
            pending: None,
        }
    }
}

impl FrameCounter {
    pub(crate) fn write(&mut self, cycle: u64, value: u8, apu_phase: u8) {
        let delay = if apu_phase == 0 { 4 } else { 3 };
        self.pending = Some(PendingWrite {
            effective_cycle: cycle.saturating_add(delay),
            value,
        });
    }

    pub(crate) fn pending_cycle(&self) -> Option<u64> {
        self.pending.map(|pending| pending.effective_cycle)
    }

    /// Apply the pending write when `cycle` matches its effective cycle.
    /// Returns the new mode when a write was applied.
    pub(crate) fn apply_pending(&mut self, cycle: u64) -> Option<FrameMode> {
        let pending = self.pending.take()?;
        if pending.effective_cycle != cycle {
            self.pending = Some(pending);
            return None;
        }
        self.mode = if pending.value & 0x80 != 0 {
            FrameMode::FiveStep
        } else {
            FrameMode::FourStep
        };
        self.irq_inhibit = pending.value & 0x40 != 0;
        if self.irq_inhibit {
            self.clear_irq();
        }
        self.base_cycle = cycle;
        self.step = 0;
        Some(self.mode)
    }

    pub(crate) fn next_event(&self, region: Region) -> Option<(u64, FrameCounterEvent)> {
        let events = frame_sequence(region, self.mode);
        let event = *events.get(self.step)?;
        Some((self.base_cycle + event.offset, event))
    }

    pub(crate) fn mark_event(&mut self, cycle: u64, event: FrameCounterEvent) {
        self.step = self.step.saturating_add(1);
        if event.wrap {
            self.base_cycle = cycle;
            self.step = 0;
        }
    }

    /// Raise the pending frame IRQ flag.
    ///
    /// This models the flag-setting event or signal itself, not the IRQ line:
    /// whether the line is asserted depends on the inhibit bit, which
    /// ChipComposer does not expose. A set event wins over an armed `$4015`
    /// read-clear.
    pub(crate) fn set_irq(&mut self) {
        self.frame_irq = true;
        self.clear_cycle = None;
    }

    /// Clear the frame IRQ flag unconditionally (not an armed read-clear).
    pub(crate) fn clear_irq(&mut self) {
        self.frame_irq = false;
        self.clear_cycle = None;
    }

    /// Apply the frame IRQ flag effect of a frame-sequencer event.
    ///
    /// The two non-wrap four-step IRQ events raise the flag regardless of
    /// inhibit. The wrap event clears the flag when inhibited and sets it
    /// otherwise. Five-step events never carry `irq`.
    pub(crate) fn apply_event_irq(&mut self, event: FrameCounterEvent) {
        if !event.irq {
            return;
        }
        if event.wrap && self.irq_inhibit {
            self.clear_irq();
        } else {
            self.set_irq();
        }
    }

    /// Arm a `$4015` read-clear for the next get cycle after `cycle`.
    ///
    /// On the deterministic reset phase-0 grid even CPU cycles are get cycles
    /// and odd cycles are put cycles. A get-cycle read therefore lands its
    /// clear two cycles later; a put-cycle read lands it on the immediately
    /// following get cycle.
    pub(crate) fn arm_clear_after_read(&mut self, cycle: u64, apu_phase: u8) {
        let delay = if apu_phase == 0 { 2 } else { 1 };
        self.clear_cycle = Some(cycle.saturating_add(delay));
    }

    pub(crate) fn clear_cycle(&self) -> Option<u64> {
        self.clear_cycle
    }

    /// Apply an armed `$4015` read-clear that lands on `cycle`.
    ///
    /// The caller applies frame-counter set events for the same cycle after
    /// this call so a set event wins and leaves the flag set.
    pub(crate) fn apply_clear(&mut self, cycle: u64) {
        if self.clear_cycle == Some(cycle) {
            self.clear_cycle = None;
            self.frame_irq = false;
        }
    }

    pub(crate) fn frame_irq(&self) -> bool {
        self.frame_irq
    }

    pub(crate) fn state(&self, current_cycle: u64) -> FrameCounterState {
        FrameCounterState {
            mode: self.mode,
            irq_inhibit: self.irq_inhibit,
            frame_irq: self.frame_irq,
            cycle_in_frame: current_cycle.saturating_sub(self.base_cycle),
            next_step: self.step,
            pending_write_cycle: self.pending_cycle(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameCounter, FrameMode};
    use nes_hardware::{Region, frame_sequence};

    #[test]
    fn sequence_offsets_and_wrap_are_deterministic() {
        let mut counter = FrameCounter::default();
        let (cycle, event) = counter.next_event(Region::Ntsc).unwrap();
        assert_eq!(cycle, 7_457);
        assert!(event.quarter && !event.half);

        counter.mark_event(cycle, event);
        let (cycle, event) = counter.next_event(Region::Ntsc).unwrap();
        assert_eq!(cycle, 14_913);
        assert!(event.quarter && event.half);

        counter.mark_event(cycle, event);
        counter.mark_event(22_371, counter.next_event(Region::Ntsc).unwrap().1);
        counter.mark_event(29_828, counter.next_event(Region::Ntsc).unwrap().1);
        counter.mark_event(29_829, counter.next_event(Region::Ntsc).unwrap().1);
        let (cycle, event) = counter.next_event(Region::Ntsc).unwrap();
        assert_eq!(cycle, 29_830);
        assert!(event.wrap);
        counter.mark_event(cycle, event);
        assert_eq!(counter.next_event(Region::Ntsc).unwrap().0, 7_457 + 29_830);
    }

    #[test]
    fn pending_write_applies_after_delay_and_resets_sequence() {
        let mut counter = FrameCounter::default();
        counter.write(100, 0xC0, 0); // M=1, inhibit, 4-cycle delay
        assert_eq!(counter.pending_cycle(), Some(104));
        assert_eq!(counter.apply_pending(103), None);
        assert_eq!(counter.apply_pending(104), Some(FrameMode::FiveStep));
        assert!(counter.state(3_000).irq_inhibit);
        assert_eq!(counter.state(104).cycle_in_frame, 0);
    }

    #[test]
    fn irq_inhibit_clears_pending_irq_and_five_step_has_no_irq_events() {
        let mut counter = FrameCounter::default();
        counter.set_irq();
        assert!(counter.frame_irq());
        counter.write(0, 0x40, 1); // inhibit, 3-cycle delay
        counter.apply_pending(3);
        assert!(!counter.frame_irq());
        assert!(
            frame_sequence(Region::Ntsc, FrameMode::FiveStep)
                .iter()
                .all(|event| !event.irq)
        );
    }

    #[test]
    fn four_step_irq_events_raise_flag_with_inhibit_and_clear_on_inhibited_wrap() {
        let mut counter = FrameCounter::default();
        let events = frame_sequence(Region::Ntsc, FrameMode::FourStep);
        counter.irq_inhibit = true;

        counter.apply_event_irq(events[3]);
        assert!(counter.frame_irq(), "29828 raises the flag while inhibited");
        counter.apply_event_irq(events[4]);
        assert!(counter.frame_irq(), "29829 raises the flag while inhibited");
        counter.apply_event_irq(events[5]);
        assert!(
            !counter.frame_irq(),
            "29830 clears the flag while inhibited"
        );

        counter.irq_inhibit = false;
        counter.apply_event_irq(events[3]);
        assert!(counter.frame_irq());
        counter.apply_event_irq(events[5]);
        assert!(counter.frame_irq());
    }

    #[test]
    fn read_clear_arms_next_get_cycle_and_set_wins_same_cycle() {
        let mut counter = FrameCounter::default();
        counter.set_irq();

        // Get-cycle (even, phase 0) read arms the clear two cycles later.
        counter.arm_clear_after_read(100, 0);
        assert_eq!(counter.clear_cycle(), Some(102));
        assert!(counter.frame_irq());
        counter.apply_clear(101);
        assert!(counter.frame_irq());
        counter.apply_clear(102);
        assert!(!counter.frame_irq());

        // Put-cycle (odd, phase 1) read arms the next, immediately following
        // get cycle.
        counter.set_irq();
        counter.arm_clear_after_read(101, 1);
        assert_eq!(counter.clear_cycle(), Some(102));
        counter.apply_clear(102);
        assert!(!counter.frame_irq());

        // A set event on the clear cycle wins: clear first, then set.
        counter.set_irq();
        counter.arm_clear_after_read(101, 1);
        counter.apply_clear(102);
        counter.set_irq();
        assert!(counter.frame_irq());
        assert_eq!(counter.clear_cycle(), None);
    }
}
