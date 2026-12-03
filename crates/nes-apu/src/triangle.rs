//! Triangle channel state for the digital trace skeleton.
//!
//! Sources: NESdev "APU Triangle" timer, linear-counter, and halting sections,
//! summarized in `docs/01-hardware-research.md`. Triangle advances at CPU rate
//! and holds its last DAC value when either counter is zero.

use nes_hardware::{LENGTH_TABLE, TRIANGLE_SEQUENCE};

/// Public debug/test snapshot of the triangle channel.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TriangleState {
    /// `$4015` enable bit.
    pub enabled: bool,
    /// Control/halt flag (`$4008` bit 7).
    pub control: bool,
    /// Linear-counter reload value (`R`).
    pub linear_reload_value: u8,
    /// Current linear counter.
    pub linear_counter: u8,
    /// Pending linear-counter reload flag.
    pub linear_reload_flag: bool,
    /// Length counter value.
    pub length_counter: u8,
    /// 11-bit timer reload.
    pub timer_period: u16,
    /// Current timer countdown in CPU cycles.
    pub timer_counter: u16,
    /// Current position in the 32-step triangle sequence.
    pub sequence_step: u8,
    /// 4-bit DAC value; held when the sequencer is halted.
    pub output: u8,
    /// Whether both counters currently allow the sequencer to advance.
    pub sequence_active: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Triangle {
    enabled: bool,
    control: bool,
    linear_reload_value: u8,
    linear_counter: u8,
    linear_reload_flag: bool,
    length_counter: u8,
    timer_period: u16,
    timer_counter: u16,
    sequence_step: u8,
    output: u8,
}

impl Triangle {
    pub(crate) fn write_control(&mut self, value: u8) {
        self.control = value & 0x80 != 0;
        self.linear_reload_value = value & 0x7F;
    }

    pub(crate) fn write_timer_low(&mut self, value: u8) {
        self.timer_period = (self.timer_period & 0x0700) | u16::from(value);
    }

    pub(crate) fn write_timer_high(&mut self, value: u8) {
        self.timer_period = (self.timer_period & 0x00FF) | (u16::from(value & 0x07) << 8);
        if self.enabled {
            let index = (value >> 3) & 0x1F;
            self.length_counter = LENGTH_TABLE[index as usize];
        }
        self.linear_reload_flag = true;
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.length_counter = 0;
        }
    }

    pub(crate) fn clock_quarter_frame(&mut self) {
        if self.linear_reload_flag {
            self.linear_counter = self.linear_reload_value;
        } else if self.linear_counter > 0 {
            self.linear_counter -= 1;
        }
        if !self.control {
            self.linear_reload_flag = false;
        }
    }

    pub(crate) fn clock_half_frame(&mut self) {
        if !self.control && self.length_counter > 0 {
            self.length_counter -= 1;
        }
    }

    fn sequence_active(&self) -> bool {
        self.length_counter > 0 && self.linear_counter > 0
    }

    /// Advance by CPU cycles. The triangle timer clocks once per CPU cycle.
    pub(crate) fn advance_cpu_cycles(&mut self, cycles: u64) {
        if cycles == 0 || !self.sequence_active() {
            return;
        }
        let period_plus_one = u64::from(self.timer_period) + 1;
        let until_next = u64::from(self.timer_counter) + 1;
        if cycles < until_next {
            self.timer_counter -= cycles as u16;
            return;
        }
        let remaining = cycles - until_next;
        let steps = 1 + remaining / period_plus_one;
        let remainder = remaining % period_plus_one;
        self.sequence_step = ((u64::from(self.sequence_step) + steps) % 32) as u8;
        self.output = TRIANGLE_SEQUENCE[self.sequence_step as usize];
        self.timer_counter = if remainder == 0 {
            self.timer_period
        } else {
            (u64::from(self.timer_period) - remainder) as u16
        };
    }

    pub(crate) fn state(&self) -> TriangleState {
        TriangleState {
            enabled: self.enabled,
            control: self.control,
            linear_reload_value: self.linear_reload_value,
            linear_counter: self.linear_counter,
            linear_reload_flag: self.linear_reload_flag,
            length_counter: self.length_counter,
            timer_period: self.timer_period,
            timer_counter: self.timer_counter,
            sequence_step: self.sequence_step,
            output: self.output,
            sequence_active: self.sequence_active(),
        }
    }
}
