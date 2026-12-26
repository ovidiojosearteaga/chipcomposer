//! Noise channel state for the digital trace skeleton.
//!
//! Sources: NESdev "APU Noise" operation, mode/period, and envelope/length
//! sections, summarized in `docs/01-hardware-research.md` §6.
//!
//! Deterministic reset policy: the LFSR starts at 1 and mode changes do not
//! reset it. The hardware documentation conflicts on physical power-up LFSR
//! state; this skeleton value is an explicitly labeled test/emulation policy.
//!
//! Writing `$400E` updates only the LFSR mode and the divider's period reload
//! value. It preserves the current timer countdown; the next expiry reloads
//! the counter using the newly selected period.

use nes_hardware::{LENGTH_TABLE, Region, noise_period_cpu_cycles};

use crate::envelope::Envelope;

/// Noise LFSR mode selected by `$400E` bit 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseLfsrMode {
    /// Normal 32,767-step sequence (`bit 0 XOR bit 1` feedback).
    Normal,
    /// Short 31/93-step sequence (`bit 0 XOR bit 6` feedback).
    Short,
}

/// Public debug/test snapshot of the noise channel.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoiseState {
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
    /// LFSR mode.
    pub mode: NoiseLfsrMode,
    /// 4-bit period index.
    pub period_index: u8,
    /// CPU cycles between LFSR clocks.
    pub period_cpu_cycles: u16,
    /// Cycles remaining until the next LFSR clock.
    pub timer_counter: u16,
    /// Length counter value.
    pub length_counter: u8,
    /// 15-bit LFSR state.
    pub lfsr: u16,
    /// Current 4-bit channel output.
    pub output: u8,
}

#[derive(Debug, Clone)]
pub(crate) struct Noise {
    enabled: bool,
    halt: bool,
    constant_volume: bool,
    volume: u8,
    envelope: Envelope,
    mode: NoiseLfsrMode,
    period_index: u8,
    period: u16,
    timer_counter: u16,
    length_counter: u8,
    lfsr: u16,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            enabled: false,
            halt: false,
            constant_volume: false,
            volume: 0,
            envelope: Envelope::default(),
            mode: NoiseLfsrMode::Normal,
            period_index: 0,
            period: 4,
            timer_counter: 4,
            length_counter: 0,
            lfsr: 1,
        }
    }
}

impl Noise {
    pub(crate) fn write_control(&mut self, value: u8) {
        self.halt = value & 0x20 != 0;
        self.constant_volume = value & 0x10 != 0;
        self.volume = value & 0x0F;
        self.envelope
            .configure(self.halt, self.constant_volume, self.volume, self.volume);
    }

    pub(crate) fn write_period(&mut self, value: u8, region: Region) {
        self.mode = if value & 0x80 != 0 {
            NoiseLfsrMode::Short
        } else {
            NoiseLfsrMode::Normal
        };
        self.period_index = value & 0x0F;
        self.period = noise_period_cpu_cycles(region, self.period_index).unwrap_or(4);
        // The divider's period reload value changes; its current countdown is
        // preserved until the next expiry reloads the counter.
    }

    pub(crate) fn write_length(&mut self, value: u8) {
        if self.enabled {
            let index = (value >> 3) & 0x1F;
            self.length_counter = LENGTH_TABLE[index as usize];
        }
        self.envelope.start();
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.length_counter = 0;
        }
    }

    pub(crate) fn clock_quarter_frame(&mut self) {
        self.envelope.clock_quarter_frame();
    }

    pub(crate) fn clock_half_frame(&mut self) {
        if !self.halt && self.length_counter > 0 {
            self.length_counter -= 1;
        }
    }

    /// Advance by CPU cycles. Noise periods are direct CPU-cycle counts.
    pub(crate) fn advance_cpu_cycles(&mut self, cycles: u64) {
        if cycles == 0 {
            return;
        }
        let period = u64::from(self.period.max(1));
        let until_next = u64::from(self.timer_counter.max(1));
        if cycles < until_next {
            self.timer_counter = (until_next - cycles) as u16;
            return;
        }
        let mut remaining = cycles - until_next;
        self.shift();
        let steps = remaining / period;
        remaining %= period;
        for _ in 0..steps {
            self.shift();
        }
        self.timer_counter = if remaining == 0 {
            period as u16
        } else {
            (period - remaining) as u16
        };
    }

    fn shift(&mut self) {
        let feedback = match self.mode {
            NoiseLfsrMode::Normal => (self.lfsr ^ (self.lfsr >> 1)) & 1,
            NoiseLfsrMode::Short => (self.lfsr ^ (self.lfsr >> 6)) & 1,
        };
        self.lfsr = (self.lfsr >> 1) | (feedback << 14);
    }

    pub(crate) fn output(&self) -> u8 {
        if self.length_counter == 0 || self.lfsr & 1 != 0 {
            return 0;
        }
        self.envelope.value()
    }

    pub(crate) fn state(&self) -> NoiseState {
        let (envelope_start, envelope_divider, envelope_decay) = self.envelope.state();
        NoiseState {
            enabled: self.enabled,
            halt: self.halt,
            constant_volume: self.constant_volume,
            volume: self.volume,
            envelope_value: self.envelope.value(),
            envelope_start,
            envelope_divider,
            envelope_decay,
            mode: self.mode,
            period_index: self.period_index,
            period_cpu_cycles: self.period,
            timer_counter: self.timer_counter,
            length_counter: self.length_counter,
            lfsr: self.lfsr,
            output: self.output(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Noise, NoiseLfsrMode};
    use nes_hardware::Region;

    #[test]
    fn normal_lfsr_sequence_returns_after_32767_shifts() {
        let mut noise = Noise::default();
        noise.write_period(0x00, Region::Ntsc); // period 4
        noise.advance_cpu_cycles(4 * 32_767);
        assert_eq!(noise.state().lfsr, 1);
        assert_eq!(noise.state().mode, NoiseLfsrMode::Normal);
    }

    #[test]
    fn short_lfsr_sequence_returns_after_93_shifts_from_reset_state() {
        let mut noise = Noise::default();
        noise.write_period(0x80, Region::Ntsc); // short, period 4
        noise.advance_cpu_cycles(4 * 93);
        assert_eq!(noise.state().lfsr, 1);
        assert_eq!(noise.state().mode, NoiseLfsrMode::Short);
    }

    #[test]
    fn short_lfsr_sequence_can_be_31_shifts_from_a_normal_sequence_state() {
        fn normal_step(lfsr: u16) -> u16 {
            let feedback = (lfsr ^ (lfsr >> 1)) & 1;
            (lfsr >> 1) | (feedback << 14)
        }
        fn short_step(lfsr: u16) -> u16 {
            let feedback = (lfsr ^ (lfsr >> 6)) & 1;
            (lfsr >> 1) | (feedback << 14)
        }

        // Verify the documented short-mode recurrence returns the seed after
        // 31 shifts (and not after 30), independently of the Noise struct.
        let seed = 0x0737u16;
        let mut expected = seed;
        for _ in 0..30 {
            expected = short_step(expected);
        }
        assert_ne!(expected, seed);
        expected = short_step(expected);
        assert_eq!(expected, seed);

        // Verify how many deterministic normal-mode shifts from the reset seed
        // reach 0x0737 using the documented normal recurrence.
        let mut normal = 1u16;
        let mut normal_steps = 0u32;
        while normal != seed {
            normal = normal_step(normal);
            normal_steps += 1;
            assert!(normal_steps <= 32_767, "normal LFSR never reaches seed");
        }
        assert_eq!(normal_steps, 14_739);

        let mut noise = Noise::default();
        noise.write_period(0x00, Region::Ntsc); // normal, period 4
        noise.advance_cpu_cycles(4 * u64::from(normal_steps));
        assert_eq!(noise.state().lfsr, seed);

        noise.write_period(0x80, Region::Ntsc); // short, period 4
        assert_eq!(noise.state().lfsr, seed, "mode change does not reset");
        noise.advance_cpu_cycles(4 * 30);
        assert_ne!(noise.state().lfsr, seed);
        noise.advance_cpu_cycles(4);
        assert_eq!(noise.state().lfsr, seed);
    }

    #[test]
    fn mode_change_does_not_reset_the_lfsr() {
        let mut noise = Noise::default();
        noise.write_period(0x00, Region::Ntsc);
        noise.advance_cpu_cycles(4 * 7);
        let before = noise.state().lfsr;
        noise.write_period(0x80, Region::Ntsc);
        assert_eq!(noise.state().lfsr, before);
    }

    #[test]
    fn output_requires_nonzero_length_and_lfsr_bit_zero_clear() {
        let mut noise = Noise::default();
        noise.write_control(0x1F); // constant volume 15
        noise.write_length(0x00);
        assert_eq!(noise.output(), 0, "disabled channel has no length");

        noise.set_enabled(true);
        noise.write_length(0x00);
        let mut observed_low = false;
        let mut observed_high = false;
        for _ in 0..16 {
            let state = noise.state();
            if noise.output() == 15 {
                observed_low = true;
                assert_eq!(state.lfsr & 1, 0);
            } else {
                observed_high = true;
                assert_eq!(state.lfsr & 1, 1);
            }
            noise.advance_cpu_cycles(4);
        }
        assert!(observed_low && observed_high);
    }

    #[test]
    fn noise_period_write_sets_region_specific_timer() {
        let mut noise = Noise::default();
        noise.write_period(0x0F, Region::Ntsc);
        assert_eq!(noise.state().period_cpu_cycles, 4068);
        noise.write_period(0x0F, Region::Pal);
        assert_eq!(noise.state().period_cpu_cycles, 3778);
    }
}
