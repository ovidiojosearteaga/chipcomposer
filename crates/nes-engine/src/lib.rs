//! Headless NES sequencing and rendering engine.
//!
//! Phase 2B provides an immutable manual register-log timeline, a manually
//! stepped engine context, bounded transport commands, offline rendering, and a
//! prepared real-time context. Domain song compilation and the CPAL adapter are
//! separate layers; `nes-engine` has no GUI or device dependency.

#![forbid(unsafe_code)]

pub mod command;
pub mod compiler;
pub mod context;
pub mod controller;
pub mod effect;
pub mod monitor;
pub mod parity;
pub mod render;
pub mod timeline;

pub use command::{
    CommandQueue, CommandSource, MAX_PREVIEW_WRITES, NullCommandSource, PreviewNoteCommand,
    PreviewRegisterWrite, PreviewStopCommand, PreviewWrites, TransportCommand,
};
pub use compiler::{
    COMPILER_VERSION, CompilationIdentity, CompilationRequest, CompileError, CompileOptions,
    CompiledMetadata, CompiledSong, PreviewError, compile_song, preview_note_command,
};
pub use context::{
    EngineContext, EngineContextFactory, PrepareError, PreparedRealtimeContext,
    RealtimePrepareConfig, SeekPolicy, TimelineCheckpoint, TimelineContext, TimelineContextFactory,
    TimelineIdentity,
};
pub use controller::{
    CancelOutcome, EngineEvent, EventDrain, MockPlaybackController, PlaybackCommand,
    PlaybackController, PlaybackUiState, ReplaceError, ReplaceErrorKind, ReplacementPermit,
    ReserveError, SubmitError, TransportState,
};
pub use effect::{
    EFFECT_EXECUTION_REGISTRY_VERSION, EffectDescriptor, EffectExecution, EffectExecutionRegistry,
};
pub use monitor::{ChannelLevels, MonitorSnapshot};
pub use nes_apu::RenderingMode;
pub use parity::{ParityStatus, TraceParity, compare_traces};
pub use render::{
    MAX_RENDER_FRAMES, RenderError, RenderRequest, RenderResult, RenderSink, RenderSinkError,
    RenderSummary, render_offline, render_to_sink,
};
pub use timeline::{
    ApuOperation, ApuOperationKind, DmcMemoryImage, Timeline, TimelineBuilder, TimelineError,
};

/// Engine/timeline contract version.
pub const ENGINE_VERSION: u32 = 1;
