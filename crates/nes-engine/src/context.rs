//! Headless engine context and prepared real-time handoff.

use std::sync::Arc;

use nes_apu::{Apu, DmcMemory, NullDmaObserver, RenderingMode};
use nes_hardware::{Region, cpu_clock_rate};

use crate::command::{CommandSource, TransportCommand};
use crate::timeline::{ApuOperationKind, Timeline};

const COMMAND_BUDGET: usize = 16;

/// Seek policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeekPolicy {
    /// Reset voices at the destination (deterministic but may differ from play-through).
    ResetVoices,
    /// Replay the timeline from the start without rendering to reconstruct play-through state.
    ReplayFromStart,
}

/// Engine processing contract used by offline and real-time adapters.
pub trait EngineContext: Send {
    /// Render exactly one mono signed-16-bit sample per output frame.
    ///
    /// Implementations must drain at most a fixed command budget and must not
    /// allocate or perform unbounded catch-up work.
    fn process_mono_frames(&mut self, output_frames: &mut [i16], commands: &mut dyn CommandSource);

    /// Latest processed CPU cycle, when the context exposes one.
    fn position_cycle(&self) -> u64 {
        0
    }
}

/// Realtime preparation configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealtimePrepareConfig {
    /// Canonical output sample rate.
    pub sample_rate: u32,
    /// Initial timeline loop state.
    pub loop_enabled: bool,
    /// Rendering mode.
    pub rendering_mode: RenderingMode,
}

/// Stable identity of a prepared timeline context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineIdentity {
    /// Timeline content hash.
    pub content_hash: [u8; 32],
    /// Canonical output sample rate.
    pub sample_rate: u32,
    /// Hardware region.
    pub region: Region,
}

/// Fully allocated context ready for the audio callback.
pub struct PreparedRealtimeContext {
    /// Identity of the prepared timeline.
    pub identity: TimelineIdentity,
    /// Boxed context; allocation occurs before handoff.
    pub context: Box<dyn EngineContext>,
}

/// Preparation failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PrepareError {
    /// The selected sample rate must be positive.
    #[error("sample rate must be greater than zero")]
    InvalidSampleRate,
}

/// Control-thread context factory.
pub trait EngineContextFactory {
    /// Prepare all callback-owned state off-RT.
    fn prepare(
        &self,
        timeline: Box<Timeline>,
        config: &RealtimePrepareConfig,
    ) -> Result<PreparedRealtimeContext, PrepareError>;
}

/// Default timeline context factory.
#[derive(Debug, Default, Clone, Copy)]
pub struct TimelineContextFactory;

impl EngineContextFactory for TimelineContextFactory {
    fn prepare(
        &self,
        timeline: Box<Timeline>,
        config: &RealtimePrepareConfig,
    ) -> Result<PreparedRealtimeContext, PrepareError> {
        if config.sample_rate == 0 {
            return Err(PrepareError::InvalidSampleRate);
        }
        let identity = TimelineIdentity {
            content_hash: timeline.content_hash(),
            sample_rate: config.sample_rate,
            region: timeline.region(),
        };
        Ok(PreparedRealtimeContext {
            identity,
            context: Box::new(TimelineContext::with_rendering_mode(
                *timeline,
                config.sample_rate,
                config.loop_enabled,
                config.rendering_mode,
            )),
        })
    }
}

#[derive(Debug, Clone)]
struct SliceDmcMemory {
    base_address: u16,
    bytes: Arc<[u8]>,
}

impl SliceDmcMemory {
    fn empty() -> Self {
        Self {
            base_address: 0,
            bytes: Arc::from([]),
        }
    }
}

impl DmcMemory for SliceDmcMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let Some(offset) = cpu_address.checked_sub(self.base_address) else {
            return 0;
        };
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

/// Opaque full checkpoint of a manually stepped timeline context.
#[derive(Clone)]
pub struct TimelineCheckpoint {
    apu: Apu<SliceDmcMemory, NullDmaObserver>,
    render_phase: u64,
    operation_index: usize,
    iteration: u64,
    loop_enabled: bool,
    rendering_mode: RenderingMode,
    paused: bool,
    panic: bool,
}

impl TimelineCheckpoint {
    /// Absolute CPU cycle captured by this checkpoint.
    pub fn cycle(&self) -> u64 {
        self.apu.last_cycle()
    }
}

/// Manually stepped engine context over one immutable timeline.
pub struct TimelineContext {
    timeline: Timeline,
    apu: Apu<SliceDmcMemory, NullDmaObserver>,
    sample_rate: u32,
    render_phase: u64,
    operation_index: usize,
    iteration: u64,
    loop_enabled: bool,
    rendering_mode: RenderingMode,
    paused: bool,
    panic: bool,
}

impl TimelineContext {
    /// Construct a trace-mode context at cycle zero.
    pub fn new(timeline: Timeline, sample_rate: u32, loop_enabled: bool) -> Self {
        Self::with_rendering_mode(timeline, sample_rate, loop_enabled, RenderingMode::Trace)
    }

    /// Construct a context at cycle zero with an explicit rendering mode.
    pub fn with_rendering_mode(
        timeline: Timeline,
        sample_rate: u32,
        loop_enabled: bool,
        rendering_mode: RenderingMode,
    ) -> Self {
        let sample_rate = sample_rate.max(1);
        let apu = Self::make_apu(&timeline, sample_rate);
        Self {
            timeline,
            apu,
            sample_rate,
            render_phase: 0,
            operation_index: 0,
            iteration: 0,
            loop_enabled,
            rendering_mode,
            paused: false,
            panic: false,
        }
    }

    /// Current absolute CPU cycle.
    pub fn position_cycle(&self) -> u64 {
        self.apu.last_cycle()
    }

    /// Seek with deterministic voice reset (`ResetVoices` policy).
    pub fn seek(&mut self, cycle: u64) {
        self.seek_with_policy(cycle, SeekPolicy::ResetVoices);
    }

    /// Seek using the selected policy.
    pub fn seek_with_policy(&mut self, cycle: u64, policy: SeekPolicy) {
        match policy {
            SeekPolicy::ResetVoices => self.reset_to(cycle),
            SeekPolicy::ReplayFromStart => self.replay_to(cycle),
        }
    }

    fn replay_to(&mut self, cycle: u64) {
        self.reset_to(0);
        while let Some(operation_cycle) = self.next_operation_cycle() {
            if operation_cycle > cycle {
                break;
            }
            if self.apu.advance_to(operation_cycle).is_err() {
                break;
            }
            self.apply_operation();
            self.advance_operation();
        }
        let _ = self.apu.advance_to(cycle);
        self.render_phase = 0;
    }

    /// Whether transport is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether panic silence is active.
    pub fn is_panic(&self) -> bool {
        self.panic
    }

    /// Digital APU snapshot for deterministic seek/parity tests.
    pub fn digital_state(&self) -> nes_apu::ApuDigitalState {
        self.apu.digital_state()
    }

    /// Capture complete APU/transport/render state.
    pub fn checkpoint(&self) -> TimelineCheckpoint {
        TimelineCheckpoint {
            apu: self.apu.clone(),
            render_phase: self.render_phase,
            operation_index: self.operation_index,
            iteration: self.iteration,
            loop_enabled: self.loop_enabled,
            rendering_mode: self.rendering_mode,
            paused: self.paused,
            panic: self.panic,
        }
    }

    /// Restore a previously captured checkpoint exactly.
    pub fn restore_checkpoint(&mut self, checkpoint: TimelineCheckpoint) {
        self.apu = checkpoint.apu;
        self.render_phase = checkpoint.render_phase;
        self.operation_index = checkpoint.operation_index;
        self.iteration = checkpoint.iteration;
        self.loop_enabled = checkpoint.loop_enabled;
        self.rendering_mode = checkpoint.rendering_mode;
        self.paused = checkpoint.paused;
        self.panic = checkpoint.panic;
    }

    fn make_apu(timeline: &Timeline, sample_rate: u32) -> Apu<SliceDmcMemory, NullDmaObserver> {
        let memory = timeline
            .dmc_memory()
            .map(|memory| SliceDmcMemory {
                base_address: memory.base_address,
                bytes: memory.bytes.clone(),
            })
            .unwrap_or_else(SliceDmcMemory::empty);
        Apu::with_dmc_memory_and_sample_rate(
            timeline.region(),
            memory,
            NullDmaObserver,
            sample_rate,
        )
    }

    fn reset_to(&mut self, cycle: u64) {
        self.apu = Self::make_apu(&self.timeline, self.sample_rate);
        let _ = self.apu.advance_to(cycle);
        self.render_phase = 0;
        self.reposition_operations(cycle);
    }

    fn reposition_operations(&mut self, cycle: u64) {
        if let Some((start, end)) = self.timeline.loop_range()
            && self.loop_enabled
        {
            let length = end - start;
            let relative = if cycle >= end {
                self.iteration = 1 + (cycle - end) / length;
                start + (cycle - end) % length
            } else {
                self.iteration = 0;
                cycle
            };
            self.operation_index = self
                .timeline
                .operations()
                .partition_point(|operation| operation.cpu_cycle < relative);
        } else {
            self.iteration = 0;
            self.operation_index = self
                .timeline
                .operations()
                .partition_point(|operation| operation.cpu_cycle < cycle);
        }
    }

    fn loop_operation_indices(&self) -> Option<(usize, usize)> {
        let (start, end) = self.timeline.loop_range()?;
        let operations = self.timeline.operations();
        let loop_start = operations.partition_point(|operation| operation.cpu_cycle < start);
        let loop_end = operations.partition_point(|operation| operation.cpu_cycle < end);
        Some((loop_start, loop_end))
    }

    fn next_operation_cycle(&self) -> Option<u64> {
        if self.loop_enabled
            && let Some((_, loop_end)) = self.loop_operation_indices()
            && self.operation_index >= loop_end
        {
            return None;
        }
        let operation = self.timeline.operations().get(self.operation_index)?;
        match (self.timeline.loop_range(), self.loop_enabled) {
            (Some((start, end)), true) => {
                let length = end - start;
                let base = if self.iteration == 0 {
                    0
                } else {
                    self.iteration * length
                };
                Some(base + operation.cpu_cycle)
            }
            _ => Some(operation.cpu_cycle),
        }
    }

    fn advance_operation(&mut self) {
        self.operation_index += 1;
        if self.loop_enabled
            && let Some((loop_start, loop_end)) = self.loop_operation_indices()
            && self.operation_index >= loop_end
        {
            self.iteration += 1;
            self.operation_index = loop_start;
        }
    }

    fn apply_operation(&mut self) {
        let Some(operation) = self.timeline.operations().get(self.operation_index) else {
            return;
        };
        let cycle = self.next_operation_cycle().unwrap_or(self.apu.last_cycle());
        let kind = operation.kind.clone();
        match kind {
            ApuOperationKind::Write { address, value } => {
                let _ = self.apu.write_register(cycle, address, value);
            }
            ApuOperationKind::ReadStatus { open_bus } => {
                let _ = self.apu.read_register(cycle, 0x4015, open_bus);
            }
        }
    }

    fn process_subframe(&mut self, divisor: u32) -> i16 {
        let clock = cpu_clock_rate(self.timeline.region());
        let denominator =
            u64::from(clock.denominator()) * u64::from(self.sample_rate) * u64::from(divisor);
        let total = self.render_phase.saturating_add(clock.numerator_hz());
        let cycles = total / denominator;
        self.render_phase = total % denominator;
        let target = self.apu.last_cycle().saturating_add(cycles);

        while let Some(operation_cycle) = self.next_operation_cycle() {
            if operation_cycle > target {
                break;
            }
            if operation_cycle < self.apu.last_cycle() {
                self.advance_operation();
                continue;
            }
            let _ = self.apu.advance_to(operation_cycle);
            self.apply_operation();
            self.advance_operation();
        }
        let _ = self.apu.advance_to(target);
        self.apu.current_sample()
    }

    fn process_frame(&mut self) -> i16 {
        let divisor = match self.rendering_mode {
            RenderingMode::Trace => 1,
            RenderingMode::BandLimitedBox4 => 4,
            _ => 1,
        };
        let mut sum = 0i32;
        for _ in 0..divisor {
            sum += i32::from(self.process_subframe(divisor));
        }
        (sum / divisor as i32) as i16
    }

    fn apply_command(&mut self, command: TransportCommand) {
        match command {
            TransportCommand::Play => {
                self.paused = false;
                self.panic = false;
            }
            TransportCommand::Pause => self.paused = true,
            TransportCommand::Stop => {
                self.reset_to(0);
                self.paused = true;
            }
            TransportCommand::Seek { cycle, policy } => {
                self.seek_with_policy(cycle, policy);
            }
            TransportCommand::SetLoop { enabled } => {
                self.loop_enabled = enabled;
                self.reposition_operations(self.apu.last_cycle());
            }
            TransportCommand::PanicSilence => {
                self.panic = true;
                self.paused = true;
            }
        }
    }
}

impl EngineContext for TimelineContext {
    fn position_cycle(&self) -> u64 {
        self.position_cycle()
    }

    fn process_mono_frames(&mut self, output_frames: &mut [i16], commands: &mut dyn CommandSource) {
        for _ in 0..COMMAND_BUDGET {
            let Some(command) = commands.pop_command() else {
                break;
            };
            self.apply_command(command);
        }
        if self.paused || self.panic {
            output_frames.fill(0);
            return;
        }
        for sample in output_frames {
            *sample = self.process_frame();
        }
    }
}
