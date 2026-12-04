//! DMC rate tables.
//!
//! Sources: NESdev "APU DMC — Rates", summarized in
//! `docs/01-hardware-research.md` §7.3. Values are direct CPU cycles between
//! output-unit clocks.

use crate::Region;

/// NTSC RP2A03 DMC rates indexed by `$4010` low nibble.
pub const DMC_RATE_TABLE_NTSC: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];

/// PAL RP2A07 DMC rates indexed by `$4010` low nibble.
pub const DMC_RATE_TABLE_PAL: [u16; 16] = [
    398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
];

/// CPU cycles between DMC output-unit clocks for a region and 4-bit rate index.
pub const fn dmc_rate_cpu_cycles(region: Region, index: u8) -> Option<u16> {
    if index > 15 {
        return None;
    }
    match region {
        Region::Ntsc => Some(DMC_RATE_TABLE_NTSC[index as usize]),
        Region::Pal => Some(DMC_RATE_TABLE_PAL[index as usize]),
    }
}

#[cfg(test)]
mod tests {
    use super::{DMC_RATE_TABLE_NTSC, DMC_RATE_TABLE_PAL, dmc_rate_cpu_cycles};
    use crate::Region;

    #[test]
    fn dmc_rate_tables_match_documented_values() {
        assert_eq!(
            DMC_RATE_TABLE_NTSC,
            [
                428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
            ]
        );
        assert_eq!(
            DMC_RATE_TABLE_PAL,
            [
                398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
            ]
        );
        assert_eq!(dmc_rate_cpu_cycles(Region::Ntsc, 0), Some(428));
        assert_eq!(dmc_rate_cpu_cycles(Region::Ntsc, 15), Some(54));
        assert_eq!(dmc_rate_cpu_cycles(Region::Pal, 15), Some(50));
        assert_eq!(dmc_rate_cpu_cycles(Region::Ntsc, 16), None);
    }
}
