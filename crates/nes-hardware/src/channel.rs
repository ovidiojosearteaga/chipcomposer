//! Region and channel identity.

use core::fmt;

/// Nominal NES base-APU region.
///
/// `Rp2a03` denotes NTSC and `Rp2a07` denotes PAL. Expansion audio is outside
/// the base-APU profile and is not represented as a channel variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Region {
    Ntsc,
    Pal,
}

impl Region {
    /// Short file/display name used by serializers and user-facing labels.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ntsc => "ntsc",
            Self::Pal => "pal",
        }
    }

    /// Parse a short region name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ntsc" => Some(Self::Ntsc),
            "pal" => Some(Self::Pal),
            _ => None,
        }
    }
}

impl fmt::Display for Region {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One of the five base-APU channels.
///
/// The declaration order is the canonical array/UI order: Pulse 1, Pulse 2,
/// Triangle, Noise, DMC. Serialization uses names, never numeric discriminants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Channel {
    Pulse1,
    Pulse2,
    Triangle,
    Noise,
    Dmc,
}

impl Channel {
    /// Canonical five-channel order.
    pub const ALL: [Self; 5] = [
        Self::Pulse1,
        Self::Pulse2,
        Self::Triangle,
        Self::Noise,
        Self::Dmc,
    ];

    /// Number of base-APU channels.
    pub const COUNT: usize = Self::ALL.len();

    /// Index in canonical channel order.
    pub const fn index(self) -> usize {
        match self {
            Self::Pulse1 => 0,
            Self::Pulse2 => 1,
            Self::Triangle => 2,
            Self::Noise => 3,
            Self::Dmc => 4,
        }
    }

    /// The channel at a canonical index, if it exists.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Pulse1),
            1 => Some(Self::Pulse2),
            2 => Some(Self::Triangle),
            3 => Some(Self::Noise),
            4 => Some(Self::Dmc),
            _ => None,
        }
    }

    /// Short file/display name used by serializers and user-facing labels.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pulse1 => "pulse1",
            Self::Pulse2 => "pulse2",
            Self::Triangle => "triangle",
            Self::Noise => "noise",
            Self::Dmc => "dmc",
        }
    }

    /// Parse a short channel name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pulse1" => Some(Self::Pulse1),
            "pulse2" => Some(Self::Pulse2),
            "triangle" => Some(Self::Triangle),
            "noise" => Some(Self::Noise),
            "dmc" => Some(Self::Dmc),
            _ => None,
        }
    }

    /// Whether this is one of the two independent pulse channels.
    pub const fn is_pulse(self) -> bool {
        matches!(self, Self::Pulse1 | Self::Pulse2)
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{Channel, Region};

    #[test]
    fn channel_order_and_names_are_stable() {
        for (index, channel) in Channel::ALL.iter().enumerate() {
            assert_eq!(channel.index(), index);
            assert_eq!(Channel::from_index(index), Some(*channel));
            assert_eq!(Channel::from_name(channel.as_str()), Some(*channel));
        }
        assert_eq!(Channel::from_index(Channel::COUNT), None);
        assert_eq!(Channel::from_name("pulse3"), None);
    }

    #[test]
    fn region_names_are_stable() {
        assert_eq!(Region::Ntsc.as_str(), "ntsc");
        assert_eq!(Region::Pal.as_str(), "pal");
        assert_eq!(Region::from_name("pal"), Some(Region::Pal));
        assert_eq!(Region::from_name("dendy"), None);
    }
}
