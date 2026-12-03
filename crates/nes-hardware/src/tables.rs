//! Canonical APU lookup tables.
//!
//! Sources: NESdev "APU Pulse — Duty Cycle Sequences", "APU Triangle", and
//! "APU Length Counter", as summarized in `docs/01-hardware-research.md`.

/// Exact pulse duty sequences after phase reset, indexed by duty 0..=3.
///
/// Duty 3 is the complement of duty 1 (inverted 25%), not a conventional 75%
/// mode. The displayed order is the documented hardware lookup order.
pub const PULSE_DUTY_SEQUENCES: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

/// Exact 32-step, 4-bit triangle sequence.
pub const TRIANGLE_SEQUENCE: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

/// Public length-counter table in half-frame units.
///
/// The table is the documented public abstraction; implementations must not add
/// an ad hoc off-by-one correction.
pub const LENGTH_TABLE: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];

/// Length-counter value for a 5-bit table index.
pub const fn length_value(index: u8) -> Option<u8> {
    if index < 32 {
        Some(LENGTH_TABLE[index as usize])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{LENGTH_TABLE, PULSE_DUTY_SEQUENCES, TRIANGLE_SEQUENCE, length_value};

    #[test]
    fn duty_three_is_complement_of_duty_one() {
        for (index, (three, one)) in PULSE_DUTY_SEQUENCES[3]
            .iter()
            .zip(PULSE_DUTY_SEQUENCES[1].iter())
            .enumerate()
        {
            assert_eq!(*three, 1 - *one, "duty position {index}");
        }
    }

    #[test]
    fn triangle_sequence_is_the_documented_32_step_shape() {
        assert_eq!(TRIANGLE_SEQUENCE.len(), 32);
        assert_eq!(TRIANGLE_SEQUENCE[0], 15);
        assert_eq!(TRIANGLE_SEQUENCE[15], 0);
        assert_eq!(TRIANGLE_SEQUENCE[16], 0);
        assert_eq!(TRIANGLE_SEQUENCE[31], 15);
        for (index, pair) in TRIANGLE_SEQUENCE.windows(2).enumerate() {
            let difference = i16::from(pair[1]) - i16::from(pair[0]);
            if index == 15 {
                assert_eq!(difference, 0, "the documented sequence repeats zero");
            } else {
                assert!(difference == 1 || difference == -1);
            }
        }
    }

    #[test]
    fn length_table_boundaries_match_documentation() {
        assert_eq!(length_value(0), Some(10));
        assert_eq!(length_value(1), Some(254));
        assert_eq!(length_value(3), Some(2));
        assert_eq!(length_value(31), Some(30));
        assert_eq!(length_value(32), None);
        assert_eq!(LENGTH_TABLE.len(), 32);
    }
}

#[cfg(test)]
mod exhaustive_table_tests {
    use super::{LENGTH_TABLE, PULSE_DUTY_SEQUENCES};

    #[test]
    fn all_four_duty_sequences_match_documented_values() {
        assert_eq!(
            PULSE_DUTY_SEQUENCES,
            [
                [0, 1, 0, 0, 0, 0, 0, 0],
                [0, 1, 1, 0, 0, 0, 0, 0],
                [0, 1, 1, 1, 1, 0, 0, 0],
                [1, 0, 0, 1, 1, 1, 1, 1],
            ]
        );
    }

    #[test]
    fn length_table_matches_all_32_documented_values() {
        assert_eq!(
            LENGTH_TABLE,
            [
                10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48,
                20, 96, 22, 192, 24, 72, 26, 16, 28, 32, 30,
            ]
        );
    }
}
