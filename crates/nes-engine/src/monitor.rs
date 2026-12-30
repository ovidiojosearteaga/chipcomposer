//! Runtime audio monitoring values shared by engine and output adapters.
//!
//! These are fixed-size observation snapshots; they do not affect APU,
//! rendering, or transport state.

use nes_apu::ApuChannelOutputs;
use nes_hardware::Channel;

/// Fixed integer full-scale normalization for per-channel activity.
pub(crate) const CHANNEL_LEVEL_MAX: u16 = u16::MAX;

/// Per-channel peak activity normalized to fixed full scale `0..=u16::MAX`.
///
/// Pulse, triangle, and noise raw 4-bit DAC values (`0..=15`) map to
/// `raw * 65535 / 15`; DMC raw 7-bit values (`0..=127`) map to
/// `raw * 65535 / 127`. Zero raw output maps to zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChannelLevels {
    /// Pulse 1 peak level.
    pub pulse1: u16,
    /// Pulse 2 peak level.
    pub pulse2: u16,
    /// Triangle peak level.
    pub triangle: u16,
    /// Noise peak level.
    pub noise: u16,
    /// DMC peak level.
    pub dmc: u16,
}

impl ChannelLevels {
    /// All channels silent.
    pub const ZERO: Self = Self {
        pulse1: 0,
        pulse2: 0,
        triangle: 0,
        noise: 0,
        dmc: 0,
    };

    /// Normalized level for one canonical channel.
    pub fn get(self, channel: Channel) -> u16 {
        match channel {
            Channel::Pulse1 => self.pulse1,
            Channel::Pulse2 => self.pulse2,
            Channel::Triangle => self.triangle,
            Channel::Noise => self.noise,
            Channel::Dmc => self.dmc,
        }
    }

    /// Merge another observation by taking the per-channel maximum.
    pub fn merge_max(&mut self, other: Self) {
        self.pulse1 = self.pulse1.max(other.pulse1);
        self.pulse2 = self.pulse2.max(other.pulse2);
        self.triangle = self.triangle.max(other.triangle);
        self.noise = self.noise.max(other.noise);
        self.dmc = self.dmc.max(other.dmc);
    }

    /// Normalize one raw APU channel-output observation.
    pub(crate) fn from_apu_outputs(outputs: ApuChannelOutputs) -> Self {
        Self {
            pulse1: normalize_4bit(outputs.pulse1),
            pulse2: normalize_4bit(outputs.pulse2),
            triangle: normalize_4bit(outputs.triangle),
            noise: normalize_4bit(outputs.noise),
            dmc: normalize_7bit(outputs.dmc),
        }
    }
}

fn normalize_4bit(raw: u8) -> u16 {
    let raw = u32::from(raw.min(15));
    ((raw * u32::from(CHANNEL_LEVEL_MAX)) / 15) as u16
}

fn normalize_7bit(raw: u8) -> u16 {
    let raw = u32::from(raw.min(127));
    ((raw * u32::from(CHANNEL_LEVEL_MAX)) / 127) as u16
}

/// Latest coherent runtime audio monitor observation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MonitorSnapshot {
    /// Post-mix canonical PCM absolute peak, normalized to `0..=u16::MAX`.
    pub post_mix_peak: u16,
    /// Post-mix canonical PCM RMS amplitude, normalized to `0..=u16::MAX`.
    pub post_mix_rms: u16,
    /// Merged per-channel peak levels observed while producing this snapshot.
    pub channel_levels: ChannelLevels,
    /// Coherent publication sequence (strictly increasing per snapshot).
    pub sequence: u64,
    /// Installed snapshot/stream generation that produced this observation.
    pub generation: u64,
    /// Stream epoch incremented when a stream is retired/invalidated.
    pub stream_epoch: u64,
    /// Whether this snapshot is valid for the current stream.
    pub valid: bool,
}

#[cfg(test)]
mod tests {
    use super::{ChannelLevels, normalize_4bit, normalize_7bit};
    use nes_hardware::Channel;

    #[test]
    fn normalization_maps_raw_bounds_to_full_scale() {
        assert_eq!(normalize_4bit(0), 0);
        assert_eq!(normalize_4bit(15), u16::MAX);
        assert_eq!(normalize_4bit(0xFF), u16::MAX);
        assert_eq!(normalize_7bit(0), 0);
        assert_eq!(normalize_7bit(127), u16::MAX);
        assert_eq!(normalize_7bit(0xFF), u16::MAX);
    }

    #[test]
    fn merge_and_channel_get_are_fixed() {
        let mut levels = ChannelLevels {
            pulse1: 10,
            pulse2: 0,
            triangle: 65535,
            noise: 0,
            dmc: 100,
        };
        levels.merge_max(ChannelLevels {
            pulse1: 5,
            pulse2: 40,
            triangle: 7,
            noise: 0,
            dmc: 200,
        });
        assert_eq!(levels.pulse1, 10);
        assert_eq!(levels.pulse2, 40);
        assert_eq!(levels.triangle, 65535);
        assert_eq!(levels.noise, 0);
        assert_eq!(levels.dmc, 200);
        assert_eq!(levels.get(Channel::Pulse1), 10);
        assert_eq!(levels.get(Channel::Pulse2), 40);
        assert_eq!(levels.get(Channel::Triangle), 65535);
        assert_eq!(levels.get(Channel::Noise), 0);
        assert_eq!(levels.get(Channel::Dmc), 200);
    }
}
