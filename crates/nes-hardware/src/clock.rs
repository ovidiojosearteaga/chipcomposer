//! Exact nominal clock ratios and timer/frequency conversion.
//!
//! Sources: NESdev "Cycle reference chart — Clock rates" and "APU Pulse" /
//! "APU Triangle" timer sections, as summarized in
//! `docs/01-hardware-research.md`. Frequencies are exposed as exact rational
//! values; callers must not round a region clock independently.

use crate::Region;

/// An exact rational frequency measured in hertz.
///
/// `numerator_hz / denominator` avoids the per-crate rounding that would make
/// long renders or region comparisons drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuClockRate {
    numerator_hz: u64,
    denominator: u32,
}

impl CpuClockRate {
    /// Construct an exact rate. A zero denominator is rejected at compile time
    /// for the constants below and at runtime for dynamic callers.
    pub const fn new(numerator_hz: u64, denominator: u32) -> Self {
        assert!(denominator != 0, "clock denominator must be nonzero");
        Self {
            numerator_hz,
            denominator,
        }
    }

    /// Numerator of the exact rate.
    pub const fn numerator_hz(self) -> u64 {
        self.numerator_hz
    }

    /// Denominator of the exact rate.
    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    /// Approximate hertz for display and measurement only.
    pub fn as_hz(self) -> f64 {
        self.numerator_hz as f64 / f64::from(self.denominator)
    }

    /// Divide the exact rate by a positive integer.
    pub const fn divide(self, divisor: u32) -> Self {
        assert!(divisor != 0, "clock divisor must be nonzero");
        Self {
            numerator_hz: self.numerator_hz,
            denominator: self.denominator * divisor,
        }
    }
}

/// Nominal NTSC RP2A03 CPU clock: 19,687,500 / 11 Hz.
pub const NTSC_CPU_CLOCK: CpuClockRate = CpuClockRate::new(19_687_500, 11);

/// Nominal PAL RP2A07 CPU clock: 53,203,425 / 32 Hz.
pub const PAL_CPU_CLOCK: CpuClockRate = CpuClockRate::new(53_203_425, 32);

/// Nominal CPU clock for a region.
pub const fn cpu_clock_rate(region: Region) -> CpuClockRate {
    match region {
        Region::Ntsc => NTSC_CPU_CLOCK,
        Region::Pal => PAL_CPU_CLOCK,
    }
}

/// CPU cycles in one complete 8-step pulse waveform for timer value `timer`.
///
/// The timer reload is 11 bits (`0..=2047`). Values below 8 are writable but
/// silent; this function deliberately returns the period for all representable
/// values so callers can test the documented silence separately.
pub const fn pulse_period_cpu_cycles(timer: u16) -> Option<u32> {
    if timer > 0x07FF {
        return None;
    }
    Some(16 * (timer as u32 + 1))
}

/// CPU cycles in one complete 32-step triangle waveform for timer value `timer`.
pub const fn triangle_period_cpu_cycles(timer: u16) -> Option<u32> {
    if timer > 0x07FF {
        return None;
    }
    Some(32 * (timer as u32 + 1))
}

/// Exact pulse frequency for a representable timer value.
///
/// `f = f_CPU / (16 * (t + 1))`. The result is returned even for `t < 8`; call
/// [`pulse_timer_is_muted`] to apply the documented audible-range rule.
pub fn pulse_frequency(region: Region, timer: u16) -> Option<CpuClockRate> {
    pulse_period_cpu_cycles(timer).map(|divisor| cpu_clock_rate(region).divide(divisor))
}

/// Exact triangle frequency for a representable timer value.
///
/// `f = f_CPU / (32 * (t + 1))`. Triangle has no pulse-style low-timer mute.
pub fn triangle_frequency(region: Region, timer: u16) -> Option<CpuClockRate> {
    triangle_period_cpu_cycles(timer).map(|divisor| cpu_clock_rate(region).divide(divisor))
}

/// Whether a pulse timer value is in the documented silent range `0..=7`.
pub const fn pulse_timer_is_muted(timer: u16) -> bool {
    timer < 8
}

#[cfg(test)]
mod tests {
    use super::{
        CpuClockRate, NTSC_CPU_CLOCK, PAL_CPU_CLOCK, cpu_clock_rate, pulse_frequency,
        pulse_period_cpu_cycles, pulse_timer_is_muted, triangle_frequency,
        triangle_period_cpu_cycles,
    };
    use crate::Region;
    use proptest::prelude::*;

    #[test]
    fn nominal_clock_ratios_are_exact() {
        assert_eq!(NTSC_CPU_CLOCK.numerator_hz(), 19_687_500);
        assert_eq!(NTSC_CPU_CLOCK.denominator(), 11);
        assert_eq!(PAL_CPU_CLOCK.numerator_hz(), 53_203_425);
        assert_eq!(PAL_CPU_CLOCK.denominator(), 32);
        assert_eq!(cpu_clock_rate(Region::Ntsc), NTSC_CPU_CLOCK);
        assert_eq!(cpu_clock_rate(Region::Pal), PAL_CPU_CLOCK);
    }

    #[test]
    fn pulse_period_and_frequency_use_16_t_plus_1() {
        assert_eq!(pulse_period_cpu_cycles(0), Some(16));
        assert_eq!(pulse_period_cpu_cycles(7), Some(128));
        assert_eq!(pulse_period_cpu_cycles(8), Some(144));
        assert_eq!(pulse_period_cpu_cycles(2047), Some(32_768));
        assert_eq!(pulse_period_cpu_cycles(2048), None);

        let ntsc_t8 = pulse_frequency(Region::Ntsc, 8).expect("t=8 is representable");
        assert_eq!(ntsc_t8, CpuClockRate::new(19_687_500, 11 * 144));
        let pal_t8 = pulse_frequency(Region::Pal, 8).expect("t=8 is representable");
        assert_eq!(pal_t8, CpuClockRate::new(53_203_425, 32 * 144));
        assert!(ntsc_t8.as_hz() > pal_t8.as_hz());
    }

    #[test]
    fn pulse_low_timers_are_silent_but_representable() {
        for timer in 0..8 {
            assert!(pulse_timer_is_muted(timer));
            assert!(pulse_period_cpu_cycles(timer).is_some());
        }
        assert!(!pulse_timer_is_muted(8));
    }

    #[test]
    fn triangle_uses_32_t_plus_1_and_has_no_low_timer_mute() {
        assert_eq!(triangle_period_cpu_cycles(0), Some(32));
        assert_eq!(triangle_period_cpu_cycles(1), Some(64));
        assert_eq!(triangle_period_cpu_cycles(2047), Some(65_536));
        assert_eq!(triangle_period_cpu_cycles(2048), None);

        let ntsc_t0 = triangle_frequency(Region::Ntsc, 0).expect("t=0 is representable");
        assert_eq!(ntsc_t0, CpuClockRate::new(19_687_500, 11 * 32));
        let pal_t0 = triangle_frequency(Region::Pal, 0).expect("t=0 is representable");
        assert_eq!(pal_t0, CpuClockRate::new(53_203_425, 32 * 32));
    }

    proptest! {
        #[test]
        fn pulse_period_strictly_increases_with_timer(timer in 0u16..2047) {
            let current = pulse_period_cpu_cycles(timer).expect("in range");
            let next = pulse_period_cpu_cycles(timer + 1).expect("in range");
            prop_assert!(next > current);
        }

        #[test]
        fn triangle_frequency_never_exceeds_cpu_clock(region_index in 0u8..2) {
            let region = if region_index == 0 { Region::Ntsc } else { Region::Pal };
            let clock = cpu_clock_rate(region);
            let frequency = triangle_frequency(region, 0).expect("t=0");
            prop_assert!(frequency.as_hz() < clock.as_hz());
        }
    }
}
