//! Noise period tables.
//!
//! Sources: NESdev "APU Noise — Mode and period" and "CPU variants", summarized
//! in `docs/01-hardware-research.md` §6. Values are direct CPU cycles between
//! LFSR clocks with no `+1` reload adjustment.

use crate::Region;

/// NTSC RP2A03 noise periods indexed by `$400E` low nibble.
pub const NOISE_PERIOD_TABLE_NTSC: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

/// PAL RP2A07 noise periods indexed by `$400E` low nibble.
pub const NOISE_PERIOD_TABLE_PAL: [u16; 16] = [
    4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778,
];

/// CPU cycles between LFSR clocks for a region and 4-bit period index.
pub const fn noise_period_cpu_cycles(region: Region, index: u8) -> Option<u16> {
    if index > 15 {
        return None;
    }
    match region {
        Region::Ntsc => Some(NOISE_PERIOD_TABLE_NTSC[index as usize]),
        Region::Pal => Some(NOISE_PERIOD_TABLE_PAL[index as usize]),
    }
}

#[cfg(test)]
mod tests {
    use super::{NOISE_PERIOD_TABLE_NTSC, NOISE_PERIOD_TABLE_PAL, noise_period_cpu_cycles};
    use crate::Region;

    #[test]
    fn noise_period_tables_match_documented_values() {
        assert_eq!(
            NOISE_PERIOD_TABLE_NTSC,
            [
                4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
            ]
        );
        assert_eq!(
            NOISE_PERIOD_TABLE_PAL,
            [
                4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778,
            ]
        );
        assert_eq!(noise_period_cpu_cycles(Region::Ntsc, 0), Some(4));
        assert_eq!(noise_period_cpu_cycles(Region::Ntsc, 15), Some(4068));
        assert_eq!(noise_period_cpu_cycles(Region::Pal, 15), Some(3778));
        assert_eq!(noise_period_cpu_cycles(Region::Ntsc, 16), None);
    }
}
