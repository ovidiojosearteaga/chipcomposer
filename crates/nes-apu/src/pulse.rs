//! Pulse channel state for the digital trace skeleton.
//!
//! Sources: NESdev "APU Pulse" timer, duty, sweep, and register-write sections,
//! summarized in `docs/01-hardware-research.md`.

use nes_hardware::{LENGTH_TABLE, PULSE_DUTY_SEQUENCES};

use crate::envelope::Envelope;
use crate::sweep::Sweep;

/// Public debug/test snapshot of one pulse channel.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PulseState {
    /// `$4015` enable bit.
    pub enabled: bool,
    /// Length halt / envelope loop flag.
    pub halt: bool,
    /// Constant-volume select.
    pub constant_volume: bool,
    /// Raw volume nibble (`V`).
    pub volume: u8,
    /// Current envelope output (decay or constant volume).
    pub envelope_value: u8,
    /// Pending envelope start flag.
    pub envelope_start: bool,
    /// Envelope divider countdown.
    pub envelope_divider: u8,
    /// Envelope decay level.
    pub envelope_decay: u8,
    /// Duty index 0..=3.
    pub duty: u8,
    /// Current position in the 8-step duty sequence.
    pub duty_step: u8,
    /// 11-bit timer reload.
    pub timer_period: u16,
    /// Current timer countdown in APU cycles.
    pub timer_counter: u16,
    /// Length counter value.
    pub length_counter: u8,
    /// Sweep enable flag.
    pub sweep_enabled: bool,
    /// Sweep negate flag.
    pub sweep_negate: bool,
    /// Sweep shift count.
    pub sweep_shift: u8,
    /// Sweep target computed with signed wide arithmetic.
    pub sweep_target: i32,
    /// Whether target overflow currently mutes the channel.
    pub sweep_muting: bool,
    /// Current 4-bit channel output.
    pub output: u8,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Pulse {
    enabled: bool,
    halt: bool,
    constant_volume: bool,
    volume: u8,
    envelope: Envelope,
    duty: u8,
    duty_step: u8,
    timer_period: u16,
    timer_counter: u16,
    length_counter: u8,
    sweep: Sweep,
}

impl Pulse {
    pub(crate) fn write_control(&mut self, value: u8) {
        self.duty = (value >> 6) & 0x03;
        self.halt = value & 0x20 != 0;
        self.constant_volume = value & 0x10 != 0;
        self.volume = value & 0x0F;
        self.envelope
            .configure(self.halt, self.constant_volume, self.volume, self.volume);
    }

    pub(crate) fn write_sweep(&mut self, value: u8) {
        self.sweep.write(value);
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
        self.envelope.start();
        self.duty_step = 0;
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.length_counter = 0;
        }
    }

    /// Advance by whole APU cycles. Pulse timers are clocked at APU rate.
    pub(crate) fn advance_apu_ticks(&mut self, ticks: u64) {
        if ticks == 0 {
            return;
        }
        let period_plus_one = u64::from(self.timer_period) + 1;
        let until_next = u64::from(self.timer_counter) + 1;
        if ticks < until_next {
            self.timer_counter -= ticks as u16;
            return;
        }
        let remaining = ticks - until_next;
        let steps = 1 + remaining / period_plus_one;
        let remainder = remaining % period_plus_one;
        self.duty_step = ((u64::from(self.duty_step) + steps) % 8) as u8;
        self.timer_counter = if remainder == 0 {
            self.timer_period
        } else {
            (u64::from(self.timer_period) - remainder) as u16
        };
    }

    pub(crate) fn clock_quarter_frame(&mut self) {
        self.envelope.clock_quarter_frame();
    }

    pub(crate) fn clock_half_frame(&mut self, pulse1: bool) {
        if !self.halt && self.length_counter > 0 {
            self.length_counter -= 1;
        }
        self.sweep.clock_half_frame(&mut self.timer_period, pulse1);
    }

    pub(crate) fn output(&self, pulse1: bool) -> u8 {
        if self.timer_period < 8
            || self.length_counter == 0
            || self.sweep.mutes(self.timer_period, pulse1)
        {
            return 0;
        }
        let duty_bit = PULSE_DUTY_SEQUENCES[self.duty as usize][self.duty_step as usize];
        if duty_bit == 0 {
            return 0;
        }
        self.envelope.value()
    }

    pub(crate) fn state(&self, pulse1: bool) -> PulseState {
        let (envelope_start, envelope_divider, envelope_decay) = self.envelope.state();
        PulseState {
            enabled: self.enabled,
            halt: self.halt,
            constant_volume: self.constant_volume,
            volume: self.volume,
            envelope_value: self.envelope.value(),
            envelope_start,
            envelope_divider,
            envelope_decay,
            duty: self.duty,
            duty_step: self.duty_step,
            timer_period: self.timer_period,
            timer_counter: self.timer_counter,
            length_counter: self.length_counter,
            sweep_enabled: self.sweep.enabled(),
            sweep_negate: self.sweep.negate(),
            sweep_shift: self.sweep.shift(),
            sweep_target: self.sweep.target(self.timer_period, pulse1),
            sweep_muting: self.sweep.mutes(self.timer_period, pulse1),
            output: self.output(pulse1),
        }
    }
}
