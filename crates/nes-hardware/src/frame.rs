//! Frame-counter event positions.
//!
//! Sources: NESdev "APU Frame Counter", summarized in
//! `docs/01-hardware-research.md` §10. Offsets are CPU cycles after the counter
//! reset (power-on or a delayed `$4017` write). The final event in each table
//! wraps the counter back to offset zero.

use crate::Region;

/// Frame-counter mode selected by `$4017` bit 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameMode {
    /// Traditional 4-step/freerun mode.
    FourStep,
    /// Traditional 5-step/external-synchronization mode.
    FiveStep,
}

/// One frame-counter event and the units it clocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCounterEvent {
    /// CPU cycles after the counter reset.
    pub offset: u64,
    /// Clock quarter-frame units.
    pub quarter: bool,
    /// Clock half-frame units.
    pub half: bool,
    /// Frame IRQ flag event.
    ///
    /// In four-step mode the flag is raised at the two final set positions
    /// (`29_828`/`29_829` NTSC, `33_252`/`33_253` PAL) regardless of the
    /// `$4017` interrupt-inhibit bit; the inhibit bit gates the IRQ line, not
    /// those flag writes. At the final wrap event (`29_830`/`33_254`) the flag
    /// is cleared when inhibited and set when not inhibited. Five-step events
    /// never carry this flag.
    pub irq: bool,
    /// Wrap the event sequence back to offset zero.
    pub wrap: bool,
}

/// NTSC four-step/freerun events.
///
/// The `29_829` event clocks quarter+half and raises the frame IRQ flag
/// regardless of inhibit; the `29_830` wrap event clears the flag when
/// inhibited and sets it when not inhibited.
pub const FRAME_SEQUENCE_NTSC_FOUR_STEP: [FrameCounterEvent; 6] = [
    event(7_457, true, false, false, false),
    event(14_913, true, true, false, false),
    event(22_371, true, false, false, false),
    event(29_828, false, false, true, false),
    event(29_829, true, true, true, false),
    event(29_830, false, false, true, true),
];

/// PAL four-step/freerun events.
///
/// The `33_253` event clocks quarter+half and raises the frame IRQ flag
/// regardless of inhibit; the `33_254` wrap event clears the flag when
/// inhibited and sets it when not inhibited.
pub const FRAME_SEQUENCE_PAL_FOUR_STEP: [FrameCounterEvent; 6] = [
    event(8_313, true, false, false, false),
    event(16_627, true, true, false, false),
    event(24_939, true, false, false, false),
    event(33_252, false, false, true, false),
    event(33_253, true, true, true, false),
    event(33_254, false, false, true, true),
];

/// NTSC five-step/external-synchronization events.
pub const FRAME_SEQUENCE_NTSC_FIVE_STEP: [FrameCounterEvent; 6] = [
    event(7_457, true, false, false, false),
    event(14_913, true, true, false, false),
    event(22_371, true, false, false, false),
    event(29_829, false, false, false, false),
    event(37_281, true, true, false, false),
    event(37_282, false, false, false, true),
];

/// PAL five-step/external-synchronization events.
pub const FRAME_SEQUENCE_PAL_FIVE_STEP: [FrameCounterEvent; 6] = [
    event(8_313, true, false, false, false),
    event(16_627, true, true, false, false),
    event(24_939, true, false, false, false),
    event(33_253, false, false, false, false),
    event(41_565, true, true, false, false),
    event(41_566, false, false, false, true),
];

const fn event(offset: u64, quarter: bool, half: bool, irq: bool, wrap: bool) -> FrameCounterEvent {
    FrameCounterEvent {
        offset,
        quarter,
        half,
        irq,
        wrap,
    }
}

/// Event sequence for a region and mode.
pub const fn frame_sequence(region: Region, mode: FrameMode) -> &'static [FrameCounterEvent; 6] {
    match (region, mode) {
        (Region::Ntsc, FrameMode::FourStep) => &FRAME_SEQUENCE_NTSC_FOUR_STEP,
        (Region::Pal, FrameMode::FourStep) => &FRAME_SEQUENCE_PAL_FOUR_STEP,
        (Region::Ntsc, FrameMode::FiveStep) => &FRAME_SEQUENCE_NTSC_FIVE_STEP,
        (Region::Pal, FrameMode::FiveStep) => &FRAME_SEQUENCE_PAL_FIVE_STEP,
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameMode, frame_sequence};
    use crate::Region;

    #[test]
    fn frame_sequences_match_documented_event_positions() {
        let ntsc_four = frame_sequence(Region::Ntsc, FrameMode::FourStep);
        assert_eq!(
            ntsc_four
                .iter()
                .map(|event| event.offset)
                .collect::<Vec<_>>(),
            vec![7_457, 14_913, 22_371, 29_828, 29_829, 29_830]
        );
        assert!(ntsc_four[0].quarter && !ntsc_four[0].half);
        assert!(ntsc_four[1].quarter && ntsc_four[1].half);
        assert!(ntsc_four[3].irq && !ntsc_four[3].quarter && !ntsc_four[3].half);
        assert!(ntsc_four[4].irq && ntsc_four[4].quarter && ntsc_four[4].half);
        assert!(ntsc_four[5].irq && ntsc_four[5].wrap);

        let pal_four = frame_sequence(Region::Pal, FrameMode::FourStep);
        assert_eq!(pal_four[5].offset, 33_254);
        assert!(pal_four[3].irq);
        assert!(pal_four[4].irq && pal_four[4].quarter && pal_four[4].half);
        assert!(pal_four[5].irq && pal_four[5].wrap);

        let ntsc_five = frame_sequence(Region::Ntsc, FrameMode::FiveStep);
        assert_eq!(ntsc_five[4].offset, 37_281);
        assert!(ntsc_five[4].quarter && ntsc_five[4].half);
        assert!(ntsc_five.iter().all(|event| !event.irq));
        assert!(ntsc_five[5].wrap);

        let pal_five = frame_sequence(Region::Pal, FrameMode::FiveStep);
        assert_eq!(pal_five[4].offset, 41_565);
        assert!(pal_five[5].wrap);
    }
}
