//! Deterministic MIDI-note to APU-timer conversion.
//!
//! Pitch is converted from equal-tempered MIDI note numbers to the 11-bit pulse
//! and triangle timer values using the exact nominal region clock. The displayed
//! note frequency is a derivation, not stored canonical timing.
//!
//! Rounding policy: the ideal timer is computed in `f64`, rounded to the nearest
//! integer (half away from zero), then one is subtracted because the APU period
//! is `divisor * (timer + 1)`. This policy is provisional and is covered by
//! NTSC/PAL and boundary tests.

use nes_hardware::{
    Region, cpu_clock_rate, pulse_frequency, pulse_timer_is_muted, triangle_frequency,
};

use crate::ids::MidiNote;

/// Highest representable 11-bit APU timer.
pub const MAX_TIMER: u16 = 0x07FF;

/// Result of converting one chromatic note to an APU timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteTimer {
    /// Region used for the conversion.
    pub region: Region,
    /// Source MIDI note.
    pub note: MidiNote,
    /// Derived equal-tempered note frequency for display.
    pub note_frequency_hz: f64,
    /// Ideal pre-subtraction period count.
    pub required_period: u32,
    /// Representable timer, or `None` when the ideal timer exceeds 11 bits.
    pub timer: Option<u16>,
    /// Frequency produced by the quantized timer, when representable.
    pub timer_frequency_hz: Option<f64>,
    /// Whether the quantized pulse timer is in the documented `0..=7` silence range.
    pub pulse_muted: bool,
}

impl NoteTimer {
    /// Whether the note is representable by the channel timer.
    pub const fn is_representable(self) -> bool {
        self.timer.is_some()
    }

    /// Whether the conversion required an out-of-range timer.
    pub const fn is_out_of_range(self) -> bool {
        self.timer.is_none()
    }
}

/// Equal-tempered frequency for a MIDI note, using A4 (note 69) = 440 Hz.
pub fn midi_note_frequency_hz(note: MidiNote) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(note.0) - 69.0) / 12.0)
}

/// Convert a MIDI note to a pulse timer.
pub fn convert_pulse_note(region: Region, note: MidiNote) -> NoteTimer {
    convert_note(region, note, 16, true)
}

/// Convert a MIDI note to a triangle timer.
pub fn convert_triangle_note(region: Region, note: MidiNote) -> NoteTimer {
    convert_note(region, note, 32, false)
}

fn convert_note(region: Region, note: MidiNote, divisor: u32, pulse: bool) -> NoteTimer {
    let note_frequency_hz = midi_note_frequency_hz(note);
    let ideal = cpu_clock_rate(region).as_hz() / (f64::from(divisor) * note_frequency_hz);
    let rounded = ideal.round();
    let required_period = if rounded <= 1.0 {
        0
    } else {
        (rounded - 1.0).max(0.0) as u32
    };
    let timer = u16::try_from(required_period)
        .ok()
        .filter(|timer| *timer <= MAX_TIMER);
    let timer_frequency_hz = timer.and_then(|timer| {
        if pulse {
            pulse_frequency(region, timer)
        } else {
            triangle_frequency(region, timer)
        }
        .map(|frequency| frequency.as_hz())
    });

    NoteTimer {
        region,
        note,
        note_frequency_hz,
        required_period,
        timer,
        timer_frequency_hz,
        pulse_muted: pulse && timer.is_some_and(pulse_timer_is_muted),
    }
}

#[cfg(test)]
mod tests {
    use nes_hardware::Region;
    use proptest::prelude::*;

    use super::{MidiNote, convert_pulse_note, convert_triangle_note, midi_note_frequency_hz};

    fn note(value: u8) -> MidiNote {
        MidiNote(value)
    }

    #[test]
    fn a4_frequency_is_exact_display_value() {
        assert!((midi_note_frequency_hz(note(69)) - 440.0).abs() < f64::EPSILON);
        assert!((midi_note_frequency_hz(note(81)) - 880.0).abs() < 1e-9);
        assert!((midi_note_frequency_hz(note(57)) - 220.0).abs() < 1e-9);
    }

    #[test]
    fn ntsc_pulse_and_triangle_a4_use_expected_timers() {
        let pulse = convert_pulse_note(Region::Ntsc, note(69));
        assert_eq!(pulse.timer, Some(253));
        assert!(!pulse.pulse_muted);
        assert!(pulse.is_representable());
        assert!((pulse.timer_frequency_hz.unwrap() - 440.0).abs() < 0.5);

        let triangle = convert_triangle_note(Region::Ntsc, note(69));
        assert_eq!(triangle.timer, Some(126));
        assert!(triangle.is_representable());
        assert!((triangle.timer_frequency_hz.unwrap() - 440.0).abs() < 0.5);
    }

    #[test]
    fn pal_a4_produces_lower_timers_for_the_same_note() {
        let ntsc = convert_pulse_note(Region::Ntsc, note(69));
        let pal = convert_pulse_note(Region::Pal, note(69));
        assert_eq!(pal.timer, Some(235));
        assert!(pal.timer.unwrap() < ntsc.timer.unwrap());

        let ntsc_triangle = convert_triangle_note(Region::Ntsc, note(69));
        let pal_triangle = convert_triangle_note(Region::Pal, note(69));
        assert_eq!(pal_triangle.timer, Some(117));
        assert!(pal_triangle.timer.unwrap() < ntsc_triangle.timer.unwrap());
    }

    #[test]
    fn low_and_high_boundaries_are_reported() {
        for region in [Region::Ntsc, Region::Pal] {
            let low_pulse = convert_pulse_note(region, note(0));
            assert!(low_pulse.is_out_of_range(), "{low_pulse:?}");
            assert!(low_pulse.required_period > u32::from(super::MAX_TIMER));

            let low_triangle = convert_triangle_note(region, note(0));
            assert!(low_triangle.is_out_of_range(), "{low_triangle:?}");

            let high_pulse = convert_pulse_note(region, note(127));
            assert!(high_pulse.is_representable(), "{high_pulse:?}");
            assert!(high_pulse.timer.unwrap() <= super::MAX_TIMER);

            let high_triangle = convert_triangle_note(region, note(127));
            assert!(high_triangle.is_representable(), "{high_triangle:?}");
        }
    }

    proptest::proptest! {
        #[test]
        fn higher_notes_never_increase_the_timer(low in 0u8..127, high in 0u8..127) {
            prop_assume!(low < high);
            let low_timer = convert_pulse_note(Region::Ntsc, note(low)).required_period;
            let high_timer = convert_pulse_note(Region::Ntsc, note(high)).required_period;
            prop_assert!(high_timer <= low_timer);
        }

        #[test]
        fn triangle_timer_tracks_half_the_pulse_period(note_value in 20u8..108) {
            let pulse = convert_pulse_note(Region::Ntsc, note(note_value)).required_period;
            let triangle = convert_triangle_note(Region::Ntsc, note(note_value)).required_period;
            prop_assert!(triangle >= 1);
            prop_assert!(triangle.abs_diff(pulse.div_ceil(2)) <= 1);
        }
    }
}
