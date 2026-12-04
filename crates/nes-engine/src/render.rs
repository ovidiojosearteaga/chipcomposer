//! Offline rendering and streaming sink.

use crate::command::NullCommandSource;
use crate::context::{EngineContext, TimelineContext};
use crate::timeline::Timeline;
use nes_apu::RenderingMode;

/// Maximum frames accepted by one offline request (resource ceiling).
pub const MAX_RENDER_FRAMES: u64 = 10_000_000;

/// Offline render request for a manual timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderRequest {
    /// Canonical sample rate.
    pub sample_rate: u32,
    /// Absolute CPU cycle to start from using deterministic voice reset.
    pub start_cycle: u64,
    /// Number of mono frames to render.
    pub frames: u64,
    /// Whether to repeat the timeline loop.
    pub loop_enabled: bool,
    /// Rendering mode.
    pub rendering_mode: RenderingMode,
}

/// Offline render output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderResult {
    /// Canonical mono signed-16-bit frames.
    pub pcm: Vec<i16>,
    /// Render sample rate.
    pub sample_rate: u32,
    /// Timeline content hash.
    pub trace_hash: [u8; 32],
}

/// Offline render or sink failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    /// Sample rate must be positive.
    #[error("sample rate must be greater than zero")]
    InvalidSampleRate,
    /// Requested frame count is zero or exceeds the ceiling.
    #[error("requested frame count {frames} is outside 1..={max}")]
    InvalidFrameCount {
        /// Requested frames.
        frames: u64,
        /// Maximum accepted frames.
        max: u64,
    },
    /// The sink rejected frames.
    #[error("render sink error: {message}")]
    Sink {
        /// Sink-provided message.
        message: String,
    },
}

/// Destination for streamed canonical frames.
pub trait RenderSink {
    /// Write one frame block. Never called from the real-time callback.
    fn write_frames(&mut self, frames: &[i16]) -> Result<(), RenderSinkError>;
}

/// Sink-local failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("render sink error: {message}")]
pub struct RenderSinkError {
    /// Failure message.
    pub message: String,
}

/// Summary of a streamed render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSummary {
    /// Frames written.
    pub frames: u64,
    /// Timeline content hash.
    pub trace_hash: [u8; 32],
}

fn validate_request(request: &RenderRequest) -> Result<(), RenderError> {
    if request.sample_rate == 0 {
        return Err(RenderError::InvalidSampleRate);
    }
    if request.frames == 0 || request.frames > MAX_RENDER_FRAMES {
        return Err(RenderError::InvalidFrameCount {
            frames: request.frames,
            max: MAX_RENDER_FRAMES,
        });
    }
    Ok(())
}

fn context_for(timeline: &Timeline, request: &RenderRequest) -> TimelineContext {
    let mut context = TimelineContext::with_rendering_mode(
        timeline.clone(),
        request.sample_rate,
        request.loop_enabled,
        request.rendering_mode,
    );
    if request.start_cycle > 0 {
        context.seek(request.start_cycle);
    }
    context
}

/// Render one manual timeline into a newly allocated mono PCM buffer.
pub fn render_offline(
    timeline: &Timeline,
    request: &RenderRequest,
) -> Result<RenderResult, RenderError> {
    validate_request(request)?;
    let frames = request.frames as usize;
    let mut pcm = vec![0i16; frames];
    let mut context = context_for(timeline, request);
    let mut commands = NullCommandSource;
    context.process_mono_frames(&mut pcm, &mut commands);
    Ok(RenderResult {
        pcm,
        sample_rate: request.sample_rate,
        trace_hash: timeline.content_hash(),
    })
}

/// Render one manual timeline to a streaming sink in bounded blocks.
pub fn render_to_sink(
    timeline: &Timeline,
    request: &RenderRequest,
    sink: &mut dyn RenderSink,
) -> Result<RenderSummary, RenderError> {
    validate_request(request)?;
    let mut context = context_for(timeline, request);
    let mut commands = NullCommandSource;
    let mut remaining = request.frames;
    let mut buffer = vec![0i16; 4096];
    while remaining > 0 {
        let block = remaining.min(buffer.len() as u64) as usize;
        context.process_mono_frames(&mut buffer[..block], &mut commands);
        sink.write_frames(&buffer[..block])
            .map_err(|error| RenderError::Sink {
                message: error.message,
            })?;
        remaining -= block as u64;
    }
    Ok(RenderSummary {
        frames: request.frames,
        trace_hash: timeline.content_hash(),
    })
}
