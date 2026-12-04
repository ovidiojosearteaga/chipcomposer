//! Device sample-format conversion and bounded callback rendering.

use nes_engine::{CommandSource, EngineContext, NullCommandSource};

/// Canonical device sample formats supported by the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioSampleFormat {
    /// Signed 16-bit.
    I16,
    /// Unsigned 16-bit.
    U16,
    /// 32-bit float.
    F32,
}

impl AudioSampleFormat {
    pub(crate) fn from_cpal(format: cpal::SampleFormat) -> Option<Self> {
        match format {
            cpal::SampleFormat::I16 => Some(Self::I16),
            cpal::SampleFormat::U16 => Some(Self::U16),
            cpal::SampleFormat::F32 => Some(Self::F32),
            _ => None,
        }
    }

    /// Short display name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::I16 => "i16",
            Self::U16 => "u16",
            Self::F32 => "f32",
        }
    }
}

/// Negotiated device output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NegotiatedAudioFormat {
    /// Device sample rate.
    pub sample_rate: u32,
    /// Device channel count.
    pub channels: u16,
    /// Device sample format.
    pub sample_format: AudioSampleFormat,
}

/// A device sample target that can be produced from canonical `i16` PCM.
pub trait OutputSample: Copy {
    /// Convert one canonical sample.
    fn from_canonical(value: i16) -> Self;
}

impl OutputSample for i16 {
    fn from_canonical(value: i16) -> Self {
        value
    }
}

impl OutputSample for u16 {
    fn from_canonical(value: i16) -> Self {
        (i32::from(value) + 32_768) as u16
    }
}

impl OutputSample for f32 {
    fn from_canonical(value: i16) -> Self {
        f32::from(value) / 32_768.0
    }
}

/// Preallocated mono-to-interleaved conversion and callback chunker.
#[derive(Debug, Clone)]
pub struct DeviceFormatConverter {
    scratch: Vec<i16>,
    channels: u16,
}

impl DeviceFormatConverter {
    /// Allocate callback scratch off-RT.
    pub fn new(max_frames: usize, channels: u16) -> Self {
        Self {
            scratch: vec![0i16; max_frames.max(1)],
            channels: channels.max(1),
        }
    }

    /// Maximum frames processed per internal chunk.
    pub fn max_frames(&self) -> usize {
        self.scratch.len()
    }

    /// Render and interleave canonical mono frames into a device callback buffer.
    ///
    /// The scratch buffer is fixed. Host callbacks larger than the scratch size
    /// are processed in bounded chunks; no allocation occurs here.
    pub fn render_into<T: OutputSample>(
        &mut self,
        engine: &mut dyn EngineContext,
        output: &mut [T],
    ) {
        let channels = usize::from(self.channels);
        let frames = output.len() / channels;
        let mut commands = NullCommandSource;
        let mut frame_offset = 0;
        while frame_offset < frames {
            let block = (frames - frame_offset).min(self.scratch.len());
            engine.process_mono_frames(&mut self.scratch[..block], &mut commands);
            for (index, sample) in self.scratch[..block].iter().enumerate() {
                let source = T::from_canonical(*sample);
                let base = (frame_offset + index) * channels;
                for channel in 0..channels {
                    output[base + channel] = source;
                }
            }
            frame_offset += block;
        }
    }

    /// Render with a caller-supplied command source, preserving the bounded
    /// chunking behavior.
    pub fn render_into_with_commands<T: OutputSample>(
        &mut self,
        engine: &mut dyn EngineContext,
        output: &mut [T],
        commands: &mut dyn CommandSource,
    ) {
        let channels = usize::from(self.channels);
        let frames = output.len() / channels;
        let mut frame_offset = 0;
        while frame_offset < frames {
            let block = (frames - frame_offset).min(self.scratch.len());
            engine.process_mono_frames(&mut self.scratch[..block], commands);
            for (index, sample) in self.scratch[..block].iter().enumerate() {
                let source = T::from_canonical(*sample);
                let base = (frame_offset + index) * channels;
                for channel in 0..channels {
                    output[base + channel] = source;
                }
            }
            frame_offset += block;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AudioSampleFormat, DeviceFormatConverter, NegotiatedAudioFormat, OutputSample};
    use nes_engine::{CommandSource, EngineContext};

    struct Ramp(i16);

    impl EngineContext for Ramp {
        fn process_mono_frames(
            &mut self,
            output_frames: &mut [i16],
            _commands: &mut dyn CommandSource,
        ) {
            for sample in output_frames {
                *sample = self.0;
                self.0 = self.0.saturating_add(1);
            }
        }
    }

    #[test]
    fn negotiated_format_is_stable() {
        let format = NegotiatedAudioFormat {
            sample_rate: 48_000,
            channels: 2,
            sample_format: AudioSampleFormat::F32,
        };
        assert_eq!(format.sample_rate, 48_000);
        assert_eq!(format.channels, 2);
        assert_eq!(format.sample_format.as_str(), "f32");
    }

    #[test]
    fn conversion_maps_canonical_signed_values() {
        assert_eq!(i16::from_canonical(i16::MIN), i16::MIN);
        assert_eq!(i16::from_canonical(i16::MAX), i16::MAX);
        assert_eq!(u16::from_canonical(0), 32_768);
        assert_eq!(u16::from_canonical(-32_768), 0);
        assert!((f32::from_canonical(0) - 0.0).abs() < f32::EPSILON);
        assert!((f32::from_canonical(16_384) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn converter_interleaves_and_chunks_without_allocation() {
        let mut converter = DeviceFormatConverter::new(4, 2);
        let mut engine = Ramp(0);
        let mut output = vec![0i16; 16]; // 8 frames, two channels
        converter.render_into(&mut engine, &mut output);
        assert_eq!(output, vec![0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7]);
        assert_eq!(converter.max_frames(), 4);
    }
}
