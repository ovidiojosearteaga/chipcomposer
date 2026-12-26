//! Pulse sweep unit.
//!
//! Source: NESdev "APU Pulse — Sweep unit operation", summarized in
//! `docs/01-hardware-research.md`. The target-overflow mute applies even when
//! the sweep is disabled; negative targets clamp to zero rather than wrapping.

#[derive(Debug, Clone, Default)]
pub(crate) struct Sweep {
    enabled: bool,
    period: u8,
    negate: bool,
    shift: u8,
    divider: u8,
    reload: bool,
}

impl Sweep {
    pub(crate) fn write(&mut self, value: u8) {
        self.enabled = value & 0x80 != 0;
        self.period = (value >> 4) & 0x07;
        self.negate = value & 0x08 != 0;
        self.shift = value & 0x07;
        self.reload = true;
    }

    /// Calculate the sweep target using wide signed arithmetic.
    ///
    /// Pulse 1 negation is one's complement (`t - c - 1`); pulse 2 negation is
    /// two's complement (`t - c`). `S=0` yields `c=t`, not zero change.
    pub(crate) fn target(&self, timer: u16, pulse1: bool) -> i32 {
        let timer = i32::from(timer);
        let change = timer >> self.shift;
        if self.negate {
            if pulse1 {
                timer - change - 1
            } else {
                timer - change
            }
        } else {
            timer + change
        }
    }

    /// Target overflow mutes the channel regardless of `enabled`.
    pub(crate) fn mutes(&self, timer: u16, pulse1: bool) -> bool {
        self.target(timer, pulse1) > 0x07FF
    }

    /// Clock on a half-frame event.
    ///
    /// The current-period update is skipped when the channel is currently
    /// muted by either condition: current period `t < 8` or target overflow
    /// above `$7FF`. Timing details beyond the documented divider/reload
    /// conditions and muting checks are a declared trace-skeleton limitation.
    pub(crate) fn clock_half_frame(&mut self, timer: &mut u16, pulse1: bool) {
        let muted = *timer < 8 || self.mutes(*timer, pulse1);
        if self.divider == 0 && self.enabled && self.shift > 0 && !muted {
            *timer = self.target(*timer, pulse1).clamp(0, 0x07FF) as u16;
        }
        if self.divider == 0 || self.reload {
            self.divider = self.period;
            self.reload = false;
        } else {
            self.divider -= 1;
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn negate(&self) -> bool {
        self.negate
    }

    pub(crate) fn shift(&self) -> u8 {
        self.shift
    }
}
