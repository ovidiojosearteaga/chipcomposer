//! Device sample-format conversion and bounded callback rendering.

use nes_engine::{ChannelLevels, CommandSource, EngineContext, NullCommandSource};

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
        let mut commands = NullCommandSource;
        self.render_core(engine, output, &mut commands, None);
    }

    /// Render with a caller-supplied command source, preserving the bounded
    /// chunking behavior.
    pub fn render_into_with_commands<T: OutputSample>(
        &mut self,
        engine: &mut dyn EngineContext,
        output: &mut [T],
        commands: &mut dyn CommandSource,
    ) {
        self.render_core(engine, output, commands, None);
    }

    /// Render with a caller-supplied command source while accumulating one
    /// callback's canonical post-mix peak/RMS and merged engine channel levels.
    pub(crate) fn render_into_with_commands_monitored<T: OutputSample>(
        &mut self,
        engine: &mut dyn EngineContext,
        output: &mut [T],
        commands: &mut dyn CommandSource,
    ) -> RenderMonitorAccumulator {
        let mut accumulator = RenderMonitorAccumulator::default();
        self.render_core(engine, output, commands, Some(&mut accumulator));
        accumulator
    }

    fn render_core<T: OutputSample>(
        &mut self,
        engine: &mut dyn EngineContext,
        output: &mut [T],
        commands: &mut dyn CommandSource,
        mut monitor: Option<&mut RenderMonitorAccumulator>,
    ) {
        let channels = usize::from(self.channels);
        let frames = output.len() / channels;
        let mut frame_offset = 0;
        while frame_offset < frames {
            let block = (frames - frame_offset).min(self.scratch.len());
            engine.process_mono_frames(&mut self.scratch[..block], commands);
            if let Some(accumulator) = monitor.as_deref_mut() {
                accumulator.observe_canonical(&self.scratch[..block]);
                if let Some(levels) = engine.take_channel_levels() {
                    accumulator.merge_channel_levels(levels);
                }
            }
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

/// Fixed per-callback canonical post-mix statistics before device conversion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RenderMonitorAccumulator {
    peak_absolute: u32,
    sum_squares: u64,
    frame_count: u64,
    channel_levels: ChannelLevels,
}

impl RenderMonitorAccumulator {
    const MAX_ABSOLUTE_SAMPLE: u64 = 32_768;
    const ISQRT_ITERATIONS: u32 = 32;

    /// Observe canonical mono i16 frames before device format conversion.
    pub(crate) fn observe_canonical(&mut self, frames: &[i16]) {
        for sample in frames {
            let magnitude = u64::from(sample.unsigned_abs());
            self.peak_absolute = self.peak_absolute.max(magnitude as u32);
            self.sum_squares = self
                .sum_squares
                .saturating_add(magnitude.saturating_mul(magnitude));
            self.frame_count = self.frame_count.saturating_add(1);
        }
    }

    /// Merge per-channel peaks drained from the engine after a bounded chunk.
    pub(crate) fn merge_channel_levels(&mut self, levels: ChannelLevels) {
        self.channel_levels.merge_max(levels);
    }

    pub(crate) fn channel_levels(&self) -> ChannelLevels {
        self.channel_levels
    }

    pub(crate) fn post_mix_peak(&self) -> u16 {
        normalize_amplitude(u64::from(self.peak_absolute))
    }

    pub(crate) fn post_mix_rms(&self) -> u16 {
        if self.frame_count == 0 {
            return 0;
        }
        let mean_square = self.sum_squares / self.frame_count;
        let rms_amplitude = isqrt_bounded(mean_square);
        normalize_amplitude(rms_amplitude)
    }
}

fn normalize_amplitude(amplitude: u64) -> u16 {
    let clamped = amplitude.min(RenderMonitorAccumulator::MAX_ABSOLUTE_SAMPLE);
    ((clamped * u64::from(u16::MAX)) / RenderMonitorAccumulator::MAX_ABSOLUTE_SAMPLE) as u16
}

/// Fixed-iteration integer square root bounded to the canonical i16 amplitude
/// range (input mean-square is at most 32768^2).
fn isqrt_bounded(value: u64) -> u64 {
    let mut low = 0u64;
    let mut high = u64::from(32_768u32) + 1;
    for _ in 0..RenderMonitorAccumulator::ISQRT_ITERATIONS {
        let mid = (low + high) / 2;
        if mid.saturating_mul(mid) <= value {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::{
        AudioSampleFormat, DeviceFormatConverter, NegotiatedAudioFormat, OutputSample,
        RenderMonitorAccumulator, isqrt_bounded,
    };
    use nes_engine::{ChannelLevels, CommandSource, EngineContext, NullCommandSource};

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

    fn expected_normalize(amplitude: u64) -> u16 {
        ((amplitude.min(32_768) * u64::from(u16::MAX)) / 32_768) as u16
    }

    fn expected_peak_rms(frames: &[i16]) -> (u16, u16) {
        let mut peak = 0u64;
        let mut sum_squares = 0u64;
        for sample in frames {
            let magnitude = u64::from(sample.unsigned_abs());
            peak = peak.max(magnitude);
            sum_squares = sum_squares.saturating_add(magnitude.saturating_mul(magnitude));
        }
        if frames.is_empty() {
            return (0, 0);
        }
        let mean_square = sum_squares / frames.len() as u64;
        let mut root = (mean_square as f64).sqrt() as u64;
        while (root + 1).saturating_mul(root + 1) <= mean_square {
            root += 1;
        }
        while root.saturating_mul(root) > mean_square {
            root -= 1;
        }
        (expected_normalize(peak), expected_normalize(root))
    }

    #[test]
    fn bounded_integer_sqrt_covers_canonical_amplitude_range() {
        assert_eq!(isqrt_bounded(0), 0);
        assert_eq!(isqrt_bounded(1), 1);
        assert_eq!(isqrt_bounded(2), 1);
        assert_eq!(isqrt_bounded(3), 1);
        assert_eq!(isqrt_bounded(4), 2);
        assert_eq!(isqrt_bounded(32_768 * 32_768), 32_768);
        assert_eq!(isqrt_bounded(u64::MAX), 32_768);
    }

    #[test]
    fn monitor_accumulator_matches_canonical_peak_rms_and_merges_chunk_levels() {
        struct ChunkContext {
            calls: usize,
            take_calls: usize,
        }
        impl EngineContext for ChunkContext {
            fn process_mono_frames(
                &mut self,
                output_frames: &mut [i16],
                _commands: &mut dyn CommandSource,
            ) {
                match self.calls {
                    0 => output_frames.fill(1_000),
                    1 => output_frames.fill(i16::MIN),
                    _ => output_frames.fill(0),
                }
                self.calls += 1;
            }

            fn take_channel_levels(&mut self) -> Option<ChannelLevels> {
                self.take_calls += 1;
                Some(match self.take_calls - 1 {
                    0 => ChannelLevels {
                        pulse1: 100,
                        pulse2: 50_000,
                        triangle: 0,
                        noise: 0,
                        dmc: 0,
                    },
                    1 => ChannelLevels {
                        pulse1: u16::MAX,
                        pulse2: 10,
                        triangle: 20,
                        noise: 30,
                        dmc: 40,
                    },
                    _ => ChannelLevels {
                        pulse1: 50,
                        pulse2: 0,
                        triangle: 0,
                        noise: u16::MAX,
                        dmc: 127,
                    },
                })
            }
        }

        let mut converter = DeviceFormatConverter::new(2, 2);
        let mut engine = ChunkContext {
            calls: 0,
            take_calls: 0,
        };
        let mut output = [0u16; 10]; // 5 stereo frames -> chunks 2, 2, 1 frames.
        let accumulator = converter.render_into_with_commands_monitored(
            &mut engine,
            &mut output,
            &mut NullCommandSource,
        );
        assert_eq!(engine.calls, 3, "bounded converter chunking");
        assert_eq!(engine.take_calls, 3, "channel levels drained per chunk");
        let canonical = [1_000i16, 1_000, i16::MIN, i16::MIN, 0];
        let (peak, rms) = expected_peak_rms(&canonical);
        assert_eq!(accumulator.post_mix_peak(), peak);
        assert_eq!(accumulator.post_mix_rms(), rms);
        assert_eq!(accumulator.post_mix_peak(), u16::MAX);
        assert_eq!(
            accumulator.channel_levels(),
            ChannelLevels {
                pulse1: u16::MAX,
                pulse2: 50_000,
                triangle: 20,
                noise: u16::MAX,
                dmc: 127,
            }
        );
        // Canonical i16 values were converted after observation.
        assert_eq!(
            output,
            [33_768, 33_768, 33_768, 33_768, 0, 0, 0, 0, 32_768, 32_768]
        );

        let empty = RenderMonitorAccumulator::default();
        assert_eq!(empty.post_mix_peak(), 0);
        assert_eq!(empty.post_mix_rms(), 0);
        assert_eq!(empty.channel_levels(), ChannelLevels::ZERO);
    }
}
