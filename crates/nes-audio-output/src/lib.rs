//! CPAL output adapter for canonical NesEngine mono PCM.
//!
//! This crate owns OS device discovery, stream configuration, callback format
//! conversion, and device error reporting. It must not leak CPAL types into the
//! domain/engine/APU contracts.

#![forbid(unsafe_code)]

mod controller;
mod format;
mod monitor;
#[cfg(all(test, feature = "callback-probe"))]
mod probe;
#[cfg(test)]
mod test_alloc;
#[cfg(test)]
mod test_workloads;

pub use controller::CpalPlaybackController;
pub use format::{AudioSampleFormat, DeviceFormatConverter, NegotiatedAudioFormat, OutputSample};

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use monitor::MonitorState;
use nes_engine::{
    CommandSource, EngineContext, EngineContextFactory, MonitorSnapshot, RealtimePrepareConfig,
    Timeline, TimelineIdentity, TransportCommand,
};

/// Callback scratch size; larger host callbacks are processed in bounded chunks.
pub const MAX_CALLBACK_FRAMES: usize = 8_192;

/// Audio output configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioOutputConfig {
    /// Optional output device name. `None` uses the default output device.
    pub device: Option<String>,
    /// Optional requested sample rate. `None` uses the device default.
    ///
    /// For an explicit rate, negotiation selects the first adapter-supported
    /// format range containing the rate in CPAL enumeration order; that can be
    /// a mono/I16 range before a stereo range on some hosts. Callers must
    /// inspect `NegotiatedAudioFormat` instead of assuming stereo.
    pub requested_sample_rate: Option<u32>,
    /// Optional requested buffer size hint.
    pub requested_buffer_frames: Option<u32>,
}

/// Device-error codes reported by the CPAL error callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeviceErrorCode {
    /// CPAL reported a generic stream/device error.
    StreamError = 1,
    /// CPAL reported a buffer underrun or overrun (`ErrorKind::Xrun`).
    Xrun = 2,
    /// The output device is no longer available or must be rebuilt.
    DeviceUnavailable = 3,
    /// The audio route/device changed without necessarily stopping the stream.
    DeviceChanged = 4,
}

impl DeviceErrorCode {
    fn from_code(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::StreamError),
            2 => Some(Self::Xrun),
            3 => Some(Self::DeviceUnavailable),
            4 => Some(Self::DeviceChanged),
            _ => None,
        }
    }
}

pub(crate) fn map_error_code(error: &cpal::Error) -> DeviceErrorCode {
    match error.kind() {
        cpal::ErrorKind::Xrun => DeviceErrorCode::Xrun,
        cpal::ErrorKind::DeviceNotAvailable
        | cpal::ErrorKind::HostUnavailable
        | cpal::ErrorKind::StreamInvalidated => DeviceErrorCode::DeviceUnavailable,
        cpal::ErrorKind::DeviceChanged => DeviceErrorCode::DeviceChanged,
        _ => DeviceErrorCode::StreamError,
    }
}

/// Callback-safe error/xrun observability shared across control and audio threads.
#[derive(Debug)]
pub(crate) struct DeviceErrorState {
    last_code: AtomicU8,
    xrun_count: AtomicU64,
    non_xrun_error_count: AtomicU64,
}

impl DeviceErrorState {
    pub(crate) fn new() -> Self {
        Self {
            last_code: AtomicU8::new(0),
            xrun_count: AtomicU64::new(0),
            non_xrun_error_count: AtomicU64::new(0),
        }
    }

    pub(crate) fn record(&self, error: &cpal::Error) {
        let code = map_error_code(error);
        self.last_code.store(code as u8, Ordering::Relaxed);
        match code {
            DeviceErrorCode::Xrun => {
                self.xrun_count.fetch_add(1, Ordering::Relaxed);
            }
            _ => {
                self.non_xrun_error_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn last(&self) -> Option<DeviceErrorCode> {
        DeviceErrorCode::from_code(self.last_code.load(Ordering::Relaxed))
    }

    /// Clear only the last-error code for a fresh recovered stream; cumulative
    /// xrun/non-xrun counters are preserved for diagnostics.
    pub(crate) fn clear_last_error(&self) {
        self.last_code.store(0, Ordering::Relaxed);
    }

    pub(crate) fn xrun_count(&self) -> u64 {
        self.xrun_count.load(Ordering::Relaxed)
    }

    pub(crate) fn non_xrun_error_count(&self) -> u64 {
        self.non_xrun_error_count.load(Ordering::Relaxed)
    }

    pub(crate) fn callback_error_count(&self) -> u64 {
        self.xrun_count()
            .saturating_add(self.non_xrun_error_count())
    }
}

/// Output adapter failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AudioOutputError {
    /// No matching output device exists.
    #[error("no matching output device")]
    NoDevice,
    /// The device exposes no suitable stream configuration.
    #[error("no suitable output stream configuration")]
    NoStreamConfig,
    /// CPAL device enumeration/configuration error.
    #[error("audio device error: {0}")]
    Device(String),
    /// CPAL stream construction error.
    #[error("audio stream build error: {0}")]
    BuildStream(String),
    /// The engine preparation failed.
    #[error(transparent)]
    Prepare(#[from] nes_engine::PrepareError),
    /// The selected sample format is unsupported.
    #[error("unsupported output sample format")]
    UnsupportedSampleFormat,
}

/// Failure to submit a transport command from the control thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SubmitError {
    /// The bounded command queue is full.
    #[error("audio command queue is full")]
    Full,
}

/// A live CPAL stream and its negotiated format.
pub struct AudioStreamHandle {
    _stream: cpal::Stream,
    identity: TimelineIdentity,
    format: NegotiatedAudioFormat,
    device_error_state: Arc<DeviceErrorState>,
    last_latency_ns: Arc<AtomicU64>,
    monitor: Arc<MonitorState>,
    commands: rtrb::Producer<TransportCommand>,
}

impl AudioStreamHandle {
    /// Negotiate a device, prepare the engine context, and start output.
    pub fn start<F: EngineContextFactory>(
        config: &AudioOutputConfig,
        timeline: Box<Timeline>,
        factory: F,
    ) -> Result<Self, AudioOutputError> {
        let host = cpal::default_host();
        let device = match &config.device {
            Some(name) => host
                .output_devices()
                .map_err(|error| AudioOutputError::Device(error.to_string()))?
                .find(|device| device.to_string() == *name)
                .ok_or(AudioOutputError::NoDevice)?,
            None => host
                .default_output_device()
                .ok_or(AudioOutputError::NoDevice)?,
        };

        let supported = choose_config(&device, config.requested_sample_rate)?;
        let sample_format = supported.sample_format();
        let mut stream_config = supported.config();
        if let Some(frames) = config.requested_buffer_frames {
            stream_config.buffer_size = cpal::BufferSize::Fixed(frames);
        }
        let negotiated = NegotiatedAudioFormat {
            sample_rate: stream_config.sample_rate,
            channels: stream_config.channels,
            sample_format: AudioSampleFormat::from_cpal(sample_format)
                .ok_or(AudioOutputError::UnsupportedSampleFormat)?,
        };
        let prepared = factory.prepare(
            timeline,
            &RealtimePrepareConfig {
                sample_rate: negotiated.sample_rate,
                loop_enabled: true,
                rendering_mode: nes_engine::RenderingMode::BandLimitedBox4,
            },
        )?;
        let identity = prepared.identity;
        let context = prepared.context;
        let (command_producer, command_consumer) = rtrb::RingBuffer::new(64);
        let device_error_state = Arc::new(DeviceErrorState::new());
        let error_state = device_error_state.clone();
        let last_latency_ns = Arc::new(AtomicU64::new(u64::MAX));
        let monitor = Arc::new(MonitorState::new());
        let err_fn = move |_error| {
            #[cfg(all(test, feature = "callback-probe"))]
            crate::probe::record_error(&_error);
            error_state.record(&_error);
        };

        let stream = match sample_format {
            cpal::SampleFormat::I16 => build_stream::<i16>(
                &device,
                &stream_config,
                negotiated,
                context,
                command_consumer,
                err_fn,
                last_latency_ns.clone(),
                monitor.clone(),
            )?,
            cpal::SampleFormat::U16 => build_stream::<u16>(
                &device,
                &stream_config,
                negotiated,
                context,
                command_consumer,
                err_fn,
                last_latency_ns.clone(),
                monitor.clone(),
            )?,
            cpal::SampleFormat::F32 => build_stream::<f32>(
                &device,
                &stream_config,
                negotiated,
                context,
                command_consumer,
                err_fn,
                last_latency_ns.clone(),
                monitor.clone(),
            )?,
            _ => return Err(AudioOutputError::UnsupportedSampleFormat),
        };
        stream
            .play()
            .map_err(|error| AudioOutputError::BuildStream(error.to_string()))?;
        Ok(Self {
            _stream: stream,
            identity,
            format: negotiated,
            device_error_state,
            last_latency_ns,
            monitor,
            commands: command_producer,
        })
    }

    /// Negotiated device format.
    pub fn negotiated_format(&self) -> NegotiatedAudioFormat {
        self.format
    }

    /// Identity of the prepared timeline.
    pub fn identity(&self) -> TimelineIdentity {
        self.identity
    }

    /// Submit one fixed-size transport command to the callback queue.
    ///
    /// A full bounded queue returns [`SubmitError::Full`]. `AudioStreamHandle`
    /// does not expose a queue-overflow diagnostic counter (unlike
    /// `CpalPlaybackController::queue_overflow_count`); no command is dropped
    /// silently by this method beyond its explicit `Full` result.
    pub fn submit(&mut self, command: TransportCommand) -> Result<(), SubmitError> {
        self.commands.push(command).map_err(|_| SubmitError::Full)
    }

    /// Latest coherent runtime audio monitor snapshot, when available.
    pub fn latest_monitor(&self) -> Option<MonitorSnapshot> {
        self.monitor.read()
    }

    /// Last device error code, or `None` when healthy.
    pub fn device_error(&self) -> Option<DeviceErrorCode> {
        self.device_error_state.last()
    }

    /// Host-reported CPAL xrun count (buffer underrun/overrun).
    pub fn xrun_count(&self) -> u64 {
        self.device_error_state.xrun_count()
    }

    /// Total callback errors reported by the host.
    pub fn callback_error_count(&self) -> u64 {
        self.device_error_state.callback_error_count()
    }

    /// Last CPAL callback-to-playback latency estimate in nanoseconds.
    ///
    /// Measurement boundary: this is the host timestamp estimate reported to
    /// the callback (`playback - callback`), not measured DAC or speaker
    /// latency. `None` means no callback has observed a timestamp yet.
    pub fn last_callback_latency_ns(&self) -> Option<u64> {
        let value = self.last_latency_ns.load(Ordering::Relaxed);
        (value != u64::MAX).then_some(value)
    }

    /// Pause the CPAL stream and invalidate the last runtime monitor sample.
    ///
    /// CPAL pause returns after stopping callbacks, so the invalidation occurs
    /// only after the callback writer is no longer active.
    pub fn pause(&self) -> Result<(), AudioOutputError> {
        self._stream
            .pause()
            .map_err(|error| AudioOutputError::Device(error.to_string()))?;
        self.monitor.invalidate_and_clear();
        Ok(())
    }

    /// Resume the CPAL stream.
    pub fn play(&self) -> Result<(), AudioOutputError> {
        self._stream
            .play()
            .map_err(|error| AudioOutputError::Device(error.to_string()))
    }
}

/// Choose the first supported format range containing `rate` that the adapter
/// can convert. Ranges whose sample format is unsupported by
/// [`AudioSampleFormat`] are skipped so a later supported range at the same
/// rate can still be negotiated; order among supported ranges is preserved.
/// When no supported range contains `rate`, negotiation fails with
/// `NoStreamConfig` rather than an unsupported-format build failure.
///
/// Note: because CPAL range order is preserved, an explicit requested rate can
/// select an earlier mono or non-stereo range (for example, some PulseAudio
/// setups list I16 mono before stereo). Callers/probes must report the actual
/// negotiated rate/channels/format rather than assuming stereo. The
/// default-config path (`requested_sample_rate == None`) is unchanged.
fn choose_supported_config_for_rate(
    ranges: impl IntoIterator<Item = cpal::SupportedStreamConfigRange>,
    rate: u32,
) -> Option<cpal::SupportedStreamConfig> {
    ranges.into_iter().find_map(|range| {
        let _ = AudioSampleFormat::from_cpal(range.sample_format())?;
        if range.min_sample_rate() <= rate && rate <= range.max_sample_rate() {
            Some(range.with_sample_rate(rate))
        } else {
            None
        }
    })
}

fn choose_config(
    device: &cpal::Device,
    requested_rate: Option<u32>,
) -> Result<cpal::SupportedStreamConfig, AudioOutputError> {
    if let Some(rate) = requested_rate {
        let ranges = device
            .supported_output_configs()
            .map_err(|error| AudioOutputError::Device(error.to_string()))?;
        return choose_supported_config_for_rate(ranges, rate)
            .ok_or(AudioOutputError::NoStreamConfig);
    }
    // Default-config behavior is intentionally unchanged: the host's default
    // configuration is used as-is.
    device
        .default_output_config()
        .map_err(|error| AudioOutputError::Device(error.to_string()))
}

struct RingCommandSource {
    consumer: rtrb::Consumer<TransportCommand>,
}

impl CommandSource for RingCommandSource {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        self.consumer.pop().ok()
    }
}

#[allow(clippy::too_many_arguments)]
fn build_stream<T>(
    device: &cpal::Device,
    stream_config: &cpal::StreamConfig,
    format: NegotiatedAudioFormat,
    context: Box<dyn EngineContext>,
    command_consumer: rtrb::Consumer<TransportCommand>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
    last_latency_ns: Arc<AtomicU64>,
    monitor: Arc<MonitorState>,
) -> Result<cpal::Stream, AudioOutputError>
where
    T: cpal::SizedSample + OutputSample + 'static,
{
    let mut converter = DeviceFormatConverter::new(MAX_CALLBACK_FRAMES, format.channels);
    let mut engine = context;
    let mut commands = RingCommandSource {
        consumer: command_consumer,
    };
    #[cfg(all(test, feature = "callback-probe"))]
    let probe_channels = usize::from(format.channels);
    #[cfg(all(test, feature = "callback-probe"))]
    let probe_sample_rate = format.sample_rate;
    device
        .build_output_stream(
            *stream_config,
            move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
                let latency_ns = _info
                    .timestamp()
                    .playback
                    .saturating_duration_since(_info.timestamp().callback)
                    .as_nanos()
                    .min(u128::from(u64::MAX)) as u64;
                last_latency_ns.store(latency_ns, Ordering::Relaxed);
                #[cfg(all(test, feature = "callback-probe"))]
                {
                    crate::probe::run_callback(
                        data.len() / probe_channels,
                        probe_sample_rate,
                        latency_ns,
                        || {
                            let accumulator = converter.render_into_with_commands_monitored(
                                &mut *engine,
                                data,
                                &mut commands,
                            );
                            monitor.publish(
                                0,
                                accumulator.post_mix_peak(),
                                accumulator.post_mix_rms(),
                                accumulator.channel_levels(),
                            );
                        },
                    );
                }
                #[cfg(not(all(test, feature = "callback-probe")))]
                {
                    let accumulator = converter.render_into_with_commands_monitored(
                        &mut *engine,
                        data,
                        &mut commands,
                    );
                    monitor.publish(
                        0,
                        accumulator.post_mix_peak(),
                        accumulator.post_mix_rms(),
                        accumulator.channel_levels(),
                    );
                }
            },
            err_fn,
            None,
        )
        .map_err(|error| AudioOutputError::BuildStream(error.to_string()))
}

#[cfg(test)]
mod choose_config_tests {
    use super::{AudioSampleFormat, choose_supported_config_for_rate};
    use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfigRange};

    fn range(
        channels: u16,
        min: u32,
        max: u32,
        sample_format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            min,
            max,
            SupportedBufferSize::Unknown,
            sample_format,
        )
    }

    #[test]
    fn requested_rate_skips_adapter_unsupported_formats() {
        let ranges = vec![
            range(2, 44_100, 96_000, SampleFormat::I32),
            range(2, 44_100, 96_000, SampleFormat::I24),
            range(2, 44_100, 96_000, SampleFormat::F32),
            range(2, 44_100, 96_000, SampleFormat::I16),
        ];
        let selected =
            choose_supported_config_for_rate(ranges, 48_000).expect("supported range picked");
        assert_eq!(selected.sample_rate(), 48_000);
        assert_eq!(selected.channels(), 2);
        assert_eq!(selected.sample_format(), SampleFormat::F32);
        assert_eq!(
            AudioSampleFormat::from_cpal(selected.sample_format()),
            Some(AudioSampleFormat::F32)
        );
    }

    #[test]
    fn requested_rate_preserves_order_among_supported_ranges() {
        let ranges = vec![
            range(1, 22_050, 48_000, SampleFormat::U16),
            range(2, 48_000, 192_000, SampleFormat::I16),
        ];
        let selected =
            choose_supported_config_for_rate(ranges.clone(), 48_000).expect("supported range");
        assert_eq!(selected.channels(), 1);
        assert_eq!(selected.sample_format(), SampleFormat::U16);
        // A rate only covered by a supported later range still negotiates.
        let selected = choose_supported_config_for_rate(ranges, 96_000).expect("later range");
        assert_eq!(selected.sample_rate(), 96_000);
        assert_eq!(selected.channels(), 2);
        assert_eq!(selected.sample_format(), SampleFormat::I16);
    }

    #[test]
    fn requested_rate_fails_when_only_unsupported_format_covers_rate() {
        let ranges = vec![
            range(2, 44_100, 192_000, SampleFormat::I32),
            range(2, 44_100, 192_000, SampleFormat::F64),
        ];
        assert!(
            choose_supported_config_for_rate(ranges, 48_000).is_none(),
            "unsupported adapter formats must not be selected for an explicit requested rate"
        );
    }

    #[test]
    fn requested_rate_fails_when_no_range_contains_rate() {
        let ranges = vec![range(2, 44_100, 48_000, SampleFormat::F32)];
        assert!(choose_supported_config_for_rate(ranges, 96_000).is_none());
    }

    #[test]
    fn adapter_supported_formats_are_exact() {
        assert_eq!(
            AudioSampleFormat::from_cpal(SampleFormat::I16),
            Some(AudioSampleFormat::I16)
        );
        assert_eq!(
            AudioSampleFormat::from_cpal(SampleFormat::U16),
            Some(AudioSampleFormat::U16)
        );
        assert_eq!(
            AudioSampleFormat::from_cpal(SampleFormat::F32),
            Some(AudioSampleFormat::F32)
        );
        for unsupported in [
            SampleFormat::I8,
            SampleFormat::I24,
            SampleFormat::I32,
            SampleFormat::I64,
            SampleFormat::U8,
            SampleFormat::U24,
            SampleFormat::U32,
            SampleFormat::U64,
            SampleFormat::F64,
        ] {
            assert_eq!(AudioSampleFormat::from_cpal(unsupported), None);
        }
    }
}
