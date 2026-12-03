//! Pulse and noise envelope divider.
//!
//! Source: NESdev "APU Envelope", summarized in `docs/01-hardware-research.md`.
//! This milestone implements the envelope used by the pulse trace skeleton.

#[derive(Debug, Clone, Default)]
pub(crate) struct Envelope {
    start: bool,
    divider: u8,
    decay: u8,
    period: u8,
    looped: bool,
    constant: bool,
    volume: u8,
}

impl Envelope {
    pub(crate) fn configure(&mut self, looped: bool, constant: bool, period: u8, volume: u8) {
        self.looped = looped;
        self.constant = constant;
        self.period = period & 0x0F;
        self.volume = volume & 0x0F;
    }

    pub(crate) fn start(&mut self) {
        self.start = true;
    }

    /// Clock on a quarter-frame event.
    ///
    /// A start event consumes the tick: it clears the start flag, loads decay
    /// 15, and reloads the divider without also performing an ordinary decay.
    pub(crate) fn clock_quarter_frame(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.period;
        } else if self.divider == 0 {
            self.divider = self.period;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.looped {
                self.decay = 15;
            }
        } else {
            self.divider -= 1;
        }
    }

    pub(crate) fn value(&self) -> u8 {
        if self.constant {
            self.volume
        } else {
            self.decay
        }
    }

    pub(crate) fn state(&self) -> (bool, u8, u8) {
        (self.start, self.divider, self.decay)
    }
}
