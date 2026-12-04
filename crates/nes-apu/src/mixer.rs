//! Versioned nonlinear NES mixer and canonical PCM scaling.
//!
//! Source: NESdev "APU Mixer", summarized in `docs/01-hardware-research.md` §11.
//! The documented formulas are evaluated with integer fixed-point arithmetic so
//! rendering is deterministic and does not depend on host floating-point
//! behavior. Version 1 maps the normalized 0..~1 output to nonnegative signed
//! 16-bit samples; silence is exactly zero.

/// Mixer/scaling version for trace and PCM regression identity.
pub const MIXER_VERSION: u32 = 1;

const MICRO: u64 = 1_000_000;
const PULSE_COEFFICIENT: u64 = 95_880_000; // 95.88 * 1e6
const TND_COEFFICIENT: u64 = 159_790_000; // 159.79 * 1e6
const PCM_MAX: u64 = i16::MAX as u64;

/// Mix pulse 1, pulse 2, triangle, noise, and DMC levels into one canonical
/// signed-16-bit mono sample.
pub fn mix_channels(pulse1: u8, pulse2: u8, triangle: u8, noise: u8, dmc: u8) -> i16 {
    let pulse_sum = u64::from(pulse1) + u64::from(pulse2);
    let pulse_micro = if pulse_sum == 0 {
        0
    } else {
        PULSE_COEFFICIENT * pulse_sum / (8_128 + 100 * pulse_sum)
    };

    let tnd_micro = u64::from(triangle) * MICRO / 8_227
        + u64::from(noise) * MICRO / 12_241
        + u64::from(dmc) * MICRO / 22_638;
    let tnd_output = if tnd_micro == 0 {
        0
    } else {
        TND_COEFFICIENT * tnd_micro / (MICRO + 100 * tnd_micro)
    };

    let total = pulse_micro.saturating_add(tnd_output);
    (total.saturating_mul(PCM_MAX) / MICRO).min(PCM_MAX) as i16
}

#[cfg(test)]
mod tests {
    use super::{MIXER_VERSION, mix_channels};

    fn reference(pulse1: u8, pulse2: u8, triangle: u8, noise: u8, dmc: u8) -> f64 {
        let pulse = f64::from(pulse1) + f64::from(pulse2);
        let pulse_out = if pulse == 0.0 {
            0.0
        } else {
            95.88 / (8128.0 / pulse + 100.0)
        };
        let tnd =
            f64::from(triangle) / 8227.0 + f64::from(noise) / 12241.0 + f64::from(dmc) / 22638.0;
        let tnd_out = if tnd == 0.0 {
            0.0
        } else {
            159.79 / (1.0 / tnd + 100.0)
        };
        pulse_out + tnd_out
    }

    fn expected_pcm(pulse1: u8, pulse2: u8, triangle: u8, noise: u8, dmc: u8) -> f64 {
        reference(pulse1, pulse2, triangle, noise, dmc) * f64::from(i16::MAX)
    }

    #[test]
    fn mixer_version_is_stable() {
        assert_eq!(MIXER_VERSION, 1);
    }

    #[test]
    fn silence_is_exactly_zero() {
        assert_eq!(mix_channels(0, 0, 0, 0, 0), 0);
    }

    #[test]
    fn fixed_point_output_tracks_documented_formula() {
        for values in [
            (0, 0, 0, 0, 0),
            (15, 0, 0, 0, 0),
            (15, 15, 0, 0, 0),
            (0, 0, 15, 0, 0),
            (0, 0, 0, 15, 0),
            (0, 0, 0, 0, 127),
            (15, 15, 15, 15, 127),
            (7, 3, 11, 9, 64),
        ] {
            let actual = f64::from(mix_channels(
                values.0, values.1, values.2, values.3, values.4,
            ));
            let expected = expected_pcm(values.0, values.1, values.2, values.3, values.4);
            assert!(
                (actual - expected).abs() <= 4.0,
                "{values:?}: actual {actual}, expected {expected}"
            );
        }
    }

    #[test]
    fn output_is_monotonic_in_pulse_and_tnd_inputs() {
        let mut previous = 0;
        for pulse in 0..=30u8 {
            let sample = mix_channels(pulse / 2, pulse % 2, 0, 0, 0);
            assert!(sample >= previous, "pulse {pulse}");
            previous = sample;
        }
        let mut previous = 0;
        for dmc in 0..=127u8 {
            let sample = mix_channels(0, 0, 0, 0, dmc);
            assert!(sample >= previous, "dmc {dmc}");
            previous = sample;
        }
    }

    #[test]
    fn maximum_levels_do_not_overflow_or_clip_pathologically() {
        let sample = mix_channels(15, 15, 15, 15, 127);
        assert!(sample > 30_000, "{sample}");
    }
}
