//! Instrument definitions as stored domain data.

use nes_hardware::Channel;
use serde::{Deserialize, Deserializer, Serialize};

use crate::ids::{DutyIndex, InstrumentId, SampleId};
use crate::project::Extensions;

/// A channel-specific instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    /// Instrument identity.
    pub id: InstrumentId,
    /// Display name.
    pub name: String,
    /// User tags used for filtering.
    pub tags: Vec<String>,
    /// Optional metadata carried from an imported/exported preset.
    ///
    /// Canonical format-v2 JSON always includes this field; `null` means no
    /// preset provenance.
    #[serde(default)]
    pub preset_metadata: Option<PresetMetadata>,
    /// Channel-family parameters.
    pub parameters: InstrumentParameters,
    /// Optional driver macro sequences.
    pub sequences: InstrumentSequences,
    /// Preserved extension data.
    pub extensions: Extensions,
}

/// Provenance metadata for an instrument imported from a preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetMetadata {
    /// Preset author.
    pub author: String,
    /// Free-form description.
    pub description: String,
    /// Application/preset tool that created the preset.
    pub created_with: String,
}

/// Channel-family instrument parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum InstrumentParameters {
    /// Pulse instrument.
    Pulse {
        /// Pulse parameters.
        instrument: PulseInstrument,
    },
    /// Triangle instrument.
    Triangle {
        /// Triangle parameters.
        instrument: TriangleInstrument,
    },
    /// Noise instrument.
    Noise {
        /// Noise parameters.
        instrument: NoiseInstrument,
    },
    /// DMC instrument.
    Dmc {
        /// DMC parameters.
        instrument: DmcInstrument,
    },
}

/// Instrument family used to check channel compatibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentKind {
    Pulse,
    Triangle,
    Noise,
    Dmc,
}

impl InstrumentKind {
    /// Whether an instrument of this family can target `channel`.
    pub const fn accepts(self, channel: Channel) -> bool {
        match self {
            Self::Pulse => channel.is_pulse(),
            Self::Triangle => matches!(channel, Channel::Triangle),
            Self::Noise => matches!(channel, Channel::Noise),
            Self::Dmc => matches!(channel, Channel::Dmc),
        }
    }
}

impl InstrumentParameters {
    /// Instrument family.
    pub const fn kind(&self) -> InstrumentKind {
        match self {
            Self::Pulse { .. } => InstrumentKind::Pulse,
            Self::Triangle { .. } => InstrumentKind::Triangle,
            Self::Noise { .. } => InstrumentKind::Noise,
            Self::Dmc { .. } => InstrumentKind::Dmc,
        }
    }

    /// Whether this instrument can target `channel`.
    pub const fn supports_channel(&self, channel: Channel) -> bool {
        self.kind().accepts(channel)
    }
}

/// Pulse channel parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulseInstrument {
    /// Duty index `0..=3`.
    pub duty: DutyIndex,
    /// Volume source.
    pub volume_mode: PulseVolumeMode,
    /// Optional hardware sweep.
    pub sweep: Option<SweepSettings>,
    /// Length policy.
    pub length: LengthPolicy,
}

/// Pulse volume source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PulseVolumeMode {
    /// Constant 4-bit volume.
    Constant {
        /// Volume `0..=15`.
        volume: u8,
    },
    /// Hardware envelope.
    HardwareEnvelope {
        /// Envelope settings.
        settings: EnvelopeSettings,
    },
    /// Driver sequence values live in [`InstrumentSequences`].
    DriverSequence,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum PulseVolumeModeWire {
    Constant { volume: u8 },
    HardwareEnvelope { settings: EnvelopeSettings },
    DriverSequence {},
}

impl<'de> Deserialize<'de> for PulseVolumeMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match PulseVolumeModeWire::deserialize(deserializer)? {
            PulseVolumeModeWire::Constant { volume } => Self::Constant { volume },
            PulseVolumeModeWire::HardwareEnvelope { settings } => {
                Self::HardwareEnvelope { settings }
            }
            PulseVolumeModeWire::DriverSequence {} => Self::DriverSequence,
        })
    }
}

/// Hardware envelope settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvelopeSettings {
    /// Envelope period `0..=15`.
    pub period: u8,
    /// Loop the envelope.
    pub looped: bool,
    /// Restart the envelope on note-on.
    pub start_on_note: bool,
}

/// Pulse sweep settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SweepSettings {
    /// Sweep period `0..=7`.
    pub period: u8,
    /// Negate direction.
    pub negate: bool,
    /// Shift count `0..=7`.
    pub shift: u8,
    /// Sweep enable.
    pub enabled: bool,
}

/// Stored length policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LengthPolicy {
    /// Halt the length counter.
    pub halt: bool,
    /// Optional length-table index `0..=31`.
    pub index: Option<u8>,
}

/// Triangle channel parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriangleInstrument {
    /// Linear-counter reload `0..=127`.
    pub linear_counter: u8,
    /// Control/halt flag.
    pub control: bool,
    /// Length policy.
    pub length: LengthPolicy,
    /// Retrigger behavior.
    pub retrigger: TriangleRetriggerPolicy,
}

/// Triangle retrigger behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriangleRetriggerPolicy {
    /// Restart the linear counter.
    RestartLinearCounter,
    /// Continue the linear counter.
    ContinueLinearCounter,
}

/// Noise channel parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseInstrument {
    /// LFSR mode.
    pub mode: NoiseMode,
    /// Volume source.
    pub volume_mode: NoiseVolumeMode,
    /// Length policy.
    pub length: LengthPolicy,
}

/// Noise LFSR mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoiseMode {
    /// Normal 32,767-step sequence.
    Normal,
    /// Short 31/93-step sequence depending on entry state.
    Short,
}

/// Noise volume source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum NoiseVolumeMode {
    /// Constant 4-bit volume.
    Constant {
        /// Volume `0..=15`.
        volume: u8,
    },
    /// Hardware envelope.
    HardwareEnvelope {
        /// Envelope settings.
        settings: EnvelopeSettings,
    },
    /// Driver sequence values live in [`InstrumentSequences`].
    DriverSequence,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum NoiseVolumeModeWire {
    Constant { volume: u8 },
    HardwareEnvelope { settings: EnvelopeSettings },
    DriverSequence {},
}

impl<'de> Deserialize<'de> for NoiseVolumeMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match NoiseVolumeModeWire::deserialize(deserializer)? {
            NoiseVolumeModeWire::Constant { volume } => Self::Constant { volume },
            NoiseVolumeModeWire::HardwareEnvelope { settings } => {
                Self::HardwareEnvelope { settings }
            }
            NoiseVolumeModeWire::DriverSequence {} => Self::DriverSequence,
        })
    }
}

/// DMC channel parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DmcInstrument {
    /// Referenced sample.
    pub sample: SampleId,
    /// Loop the sample.
    pub looped: bool,
    /// Optional initial 7-bit output level.
    pub initial_output: Option<u8>,
}

/// Driver macro sequences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentSequences {
    /// Volume macro.
    pub volume: Option<MacroSequence<u8>>,
    /// Duty macro.
    pub duty: Option<MacroSequence<DutyIndex>>,
    /// Arpeggio macro.
    pub arpeggio: Option<MacroSequence<crate::ids::ArpeggioStep>>,
    /// Pitch macro in signed steps.
    pub pitch: Option<MacroSequence<i16>>,
}

/// A generic driver macro sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroSequence<T> {
    /// Step values.
    pub steps: Vec<T>,
    /// Optional loop start index.
    pub loop_point: Option<u32>,
    /// Optional release index.
    pub release_point: Option<u32>,
    /// Ticks per step.
    pub speed_ticks: u8,
}
