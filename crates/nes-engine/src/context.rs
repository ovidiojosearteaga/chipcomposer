//! Headless engine context and prepared real-time handoff.

use std::sync::Arc;

use nes_apu::{Apu, DmcMemory, NullDmaObserver, RenderingMode};
use nes_hardware::{Channel, Region, cpu_clock_rate};

use crate::command::{
    CommandSource, PreviewNoteCommand, PreviewStopCommand, PreviewWrites, TransportCommand,
};
use crate::monitor::ChannelLevels;
use crate::timeline::{ApuOperationKind, Timeline};

const COMMAND_BUDGET: usize = 16;
/// Fixed CPU-cycle work budget for one callback's pending-seek progress.
///
/// Kept large enough that the existing small-seek M3 tests (12,345 cycles,
/// 50,000 cycles, and recovery positions around 20k/152k) still complete in a
/// single callback, while remaining fixed and independent of the seek target.
const SEEK_CYCLE_BUDGET: u64 = 262_144;
/// Fixed timeline-operation budget for one callback's pending-seek progress.
const SEEK_OPERATION_BUDGET: usize = 512;

/// Seek policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeekPolicy {
    /// Reset voices at the destination (deterministic but may differ from play-through).
    ResetVoices,
    /// Replay the timeline from the start without rendering to reconstruct play-through state.
    ReplayFromStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingSeekPhase {
    ResetAdvance,
    Replay,
    FinalAdvance,
}

/// Stack-only progress state for a bounded callback seek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingSeek {
    target_cycle: u64,
    policy: SeekPolicy,
    phase: PendingSeekPhase,
    /// Loop state captured for ReplayFromStart operation scheduling; later
    /// SetLoop commands update effective `loop_enabled` but replay scheduling
    /// matches direct Seek-then-SetLoop order.
    replay_loop_enabled: bool,
    /// Whether a SetLoop command arrived after this seek started.
    loop_changed_after_start: bool,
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

    /// Drain the per-channel peak levels observed since the previous drain.
    ///
    /// Contexts that do not implement monitoring return `None`. Adapters drain
    /// after each bounded processing chunk and merge observations by maximum.
    fn take_channel_levels(&mut self) -> Option<ChannelLevels> {
        None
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
    /// `None` represents an empty DMC image without allocating an empty
    /// `Arc<[u8]>` control block, so `make_apu`/`Stop` resets on no-DMC
    /// timelines remain allocation- and deallocation-free in the callback.
    bytes: Option<Arc<[u8]>>,
}

impl SliceDmcMemory {
    fn empty() -> Self {
        Self {
            base_address: 0,
            bytes: None,
        }
    }
}

impl DmcMemory for SliceDmcMemory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let Some(bytes) = self.bytes.as_deref() else {
            return 0;
        };
        let Some(offset) = cpu_address.checked_sub(self.base_address) else {
            return 0;
        };
        bytes.get(usize::from(offset)).copied().unwrap_or(0)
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
    pending_seek: Option<PendingSeek>,
    preview_apu: Apu<SliceDmcMemory, NullDmaObserver>,
    preview_active_channels: u8,
    preview_stop_writes: [PreviewWrites; Channel::COUNT],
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
    pending_seek: Option<PendingSeek>,
    preview_apu: Apu<SliceDmcMemory, NullDmaObserver>,
    preview_active_channels: u8,
    preview_stop_writes: [PreviewWrites; Channel::COUNT],
    /// Current-callback per-channel peak observation (observation-only; not part
    /// of checkpoints and never affects APU/transport/rendered state).
    monitor_levels: ChannelLevels,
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
        let preview_apu = Self::make_preview_apu(&timeline, sample_rate, rendering_mode);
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
            pending_seek: None,
            preview_apu,
            preview_active_channels: 0,
            preview_stop_writes: [PreviewWrites::new(); Channel::COUNT],
            monitor_levels: ChannelLevels::ZERO,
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
    ///
    /// Direct/offline seek is synchronous (unbounded work is allowed on the
    /// control/offline path). A callback-queued seek uses the bounded pending
    /// state machine instead; a direct seek clears any pending callback seek.
    pub fn seek_with_policy(&mut self, cycle: u64, policy: SeekPolicy) {
        self.pending_seek = None;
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

    /// Capture complete APU/transport/render/preview state.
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
            pending_seek: self.pending_seek,
            preview_apu: self.preview_apu.clone(),
            preview_active_channels: self.preview_active_channels,
            preview_stop_writes: self.preview_stop_writes,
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
        self.pending_seek = checkpoint.pending_seek;
        self.preview_apu = checkpoint.preview_apu;
        self.preview_active_channels = checkpoint.preview_active_channels;
        self.preview_stop_writes = checkpoint.preview_stop_writes;
        // The monitor accumulator is transient observation state, never restored
        // from a checkpoint; clear it so stale pre-checkpoint peaks cannot leak.
        self.monitor_levels = ChannelLevels::ZERO;
    }

    fn make_apu(timeline: &Timeline, sample_rate: u32) -> Apu<SliceDmcMemory, NullDmaObserver> {
        let memory = match timeline.dmc_memory() {
            Some(memory) => SliceDmcMemory {
                base_address: memory.base_address,
                bytes: Some(memory.bytes.clone()),
            },
            None => SliceDmcMemory::empty(),
        };
        Apu::with_dmc_memory_and_sample_rate(
            timeline.region(),
            memory,
            NullDmaObserver,
            sample_rate,
        )
    }

    fn make_preview_apu(
        timeline: &Timeline,
        sample_rate: u32,
        rendering_mode: RenderingMode,
    ) -> Apu<SliceDmcMemory, NullDmaObserver> {
        let mut apu = Self::make_apu(timeline, sample_rate);
        apu.set_rendering_mode(rendering_mode);
        apu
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

    fn loop_operation_indices_for(&self, loop_enabled: bool) -> Option<(usize, usize)> {
        if !loop_enabled {
            return None;
        }
        let (start, end) = self.timeline.loop_range()?;
        let operations = self.timeline.operations();
        let loop_start = operations.partition_point(|operation| operation.cpu_cycle < start);
        let loop_end = operations.partition_point(|operation| operation.cpu_cycle < end);
        Some((loop_start, loop_end))
    }

    fn next_operation_cycle_for(&self, loop_enabled: bool) -> Option<u64> {
        if loop_enabled
            && let Some((_, loop_end)) = self.loop_operation_indices_for(true)
            && self.operation_index >= loop_end
        {
            return None;
        }
        let operation = self.timeline.operations().get(self.operation_index)?;
        match (self.timeline.loop_range(), loop_enabled) {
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

    fn next_operation_cycle(&self) -> Option<u64> {
        self.next_operation_cycle_for(self.loop_enabled)
    }

    fn advance_operation_for(&mut self, loop_enabled: bool) {
        self.operation_index += 1;
        if loop_enabled
            && let Some((loop_start, loop_end)) = self.loop_operation_indices_for(true)
            && self.operation_index >= loop_end
        {
            self.iteration += 1;
            self.operation_index = loop_start;
        }
    }

    fn advance_operation(&mut self) {
        self.advance_operation_for(self.loop_enabled);
    }

    fn apply_operation_at(&mut self, cycle: u64) {
        let Some(operation) = self.timeline.operations().get(self.operation_index) else {
            return;
        };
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

    fn apply_operation(&mut self) {
        if self
            .timeline
            .operations()
            .get(self.operation_index)
            .is_none()
        {
            return;
        }
        let cycle = self.next_operation_cycle().unwrap_or(self.apu.last_cycle());
        self.apply_operation_at(cycle);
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
        let channel_outputs = self.apu.current_channel_outputs();
        self.monitor_levels
            .merge_max(ChannelLevels::from_apu_outputs(channel_outputs));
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

    fn begin_seek(&mut self, cycle: u64, policy: SeekPolicy) {
        match policy {
            SeekPolicy::ResetVoices => {
                self.apu = Self::make_apu(&self.timeline, self.sample_rate);
                self.render_phase = 0;
                self.operation_index = 0;
                self.iteration = 0;
                self.pending_seek = Some(PendingSeek {
                    target_cycle: cycle,
                    policy,
                    phase: PendingSeekPhase::ResetAdvance,
                    replay_loop_enabled: self.loop_enabled,
                    loop_changed_after_start: false,
                });
            }
            SeekPolicy::ReplayFromStart => {
                // Match direct replay_to(0) initialization using loop state at
                // command-application time; later SetLoop commands update the
                // effective flag without corrupting this replay's scheduling.
                let replay_loop_enabled = self.loop_enabled;
                self.reset_to(0);
                self.render_phase = 0;
                self.pending_seek = Some(PendingSeek {
                    target_cycle: cycle,
                    policy,
                    phase: PendingSeekPhase::Replay,
                    replay_loop_enabled,
                    loop_changed_after_start: false,
                });
            }
        }
    }

    /// Progress a pending seek within fixed cycle/operation budgets.
    /// Returns `true` when the pending seek completed during this call.
    fn progress_pending_seek(&mut self) -> bool {
        let Some(mut pending) = self.pending_seek else {
            return false;
        };
        let mut cycle_budget = SEEK_CYCLE_BUDGET;
        let mut operation_budget = SEEK_OPERATION_BUDGET;
        loop {
            match pending.phase {
                PendingSeekPhase::ResetAdvance => {
                    let target = pending.target_cycle;
                    if self.apu.last_cycle() < target {
                        if cycle_budget == 0 {
                            self.pending_seek = Some(pending);
                            return false;
                        }
                        let goal = target.min(self.apu.last_cycle().saturating_add(cycle_budget));
                        let before = self.apu.last_cycle();
                        let _ = self.apu.advance_to(goal);
                        let advanced = self.apu.last_cycle().saturating_sub(before);
                        if self.apu.last_cycle() < target || advanced == 0 {
                            self.pending_seek = Some(pending);
                            return false;
                        }
                    }
                    self.reposition_operations(target);
                    self.render_phase = 0;
                    self.pending_seek = None;
                    return true;
                }
                PendingSeekPhase::Replay => {
                    while operation_budget > 0 {
                        let Some(operation_cycle) =
                            self.next_operation_cycle_for(pending.replay_loop_enabled)
                        else {
                            pending.phase = PendingSeekPhase::FinalAdvance;
                            break;
                        };
                        if operation_cycle > pending.target_cycle {
                            pending.phase = PendingSeekPhase::FinalAdvance;
                            break;
                        }
                        if operation_cycle < self.apu.last_cycle() {
                            // Match direct replay_to: advance_to returns
                            // NonMonotonicCycle and the replay loop stops.
                            pending.phase = PendingSeekPhase::FinalAdvance;
                            break;
                        }
                        if self.apu.last_cycle() < operation_cycle {
                            if cycle_budget == 0 {
                                self.pending_seek = Some(pending);
                                return false;
                            }
                            let goal = operation_cycle
                                .min(self.apu.last_cycle().saturating_add(cycle_budget));
                            let before = self.apu.last_cycle();
                            let _ = self.apu.advance_to(goal);
                            let advanced = self.apu.last_cycle().saturating_sub(before);
                            cycle_budget = cycle_budget.saturating_sub(advanced);
                            if self.apu.last_cycle() < operation_cycle || advanced == 0 {
                                self.pending_seek = Some(pending);
                                return false;
                            }
                        }
                        // Apply at the exact cycle computed with the replay's
                        // frozen loop state; current loop_enabled may have been
                        // changed by a later SetLoop command.
                        self.apply_operation_at(operation_cycle);
                        self.advance_operation_for(pending.replay_loop_enabled);
                        operation_budget -= 1;
                    }
                    if pending.phase == PendingSeekPhase::Replay {
                        self.pending_seek = Some(pending);
                        return false;
                    }
                }
                PendingSeekPhase::FinalAdvance => {
                    let target = pending.target_cycle;
                    if self.apu.last_cycle() < target {
                        if cycle_budget == 0 {
                            self.pending_seek = Some(pending);
                            return false;
                        }
                        let goal = target.min(self.apu.last_cycle().saturating_add(cycle_budget));
                        let before = self.apu.last_cycle();
                        let _ = self.apu.advance_to(goal);
                        let advanced = self.apu.last_cycle().saturating_sub(before);
                        if self.apu.last_cycle() < target || advanced == 0 {
                            self.pending_seek = Some(pending);
                            return false;
                        }
                    }
                    self.render_phase = 0;
                    if pending.policy == SeekPolicy::ReplayFromStart
                        && pending.loop_changed_after_start
                    {
                        self.reposition_operations(target);
                    }
                    self.pending_seek = None;
                    return true;
                }
            }
        }
    }

    fn apply_preview_writes(&mut self, writes: PreviewWrites) {
        let cycle = self.preview_apu.last_cycle();
        for write in writes.as_slice() {
            let _ = self
                .preview_apu
                .write_register(cycle, write.address, write.value);
        }
    }

    fn apply_preview_note(&mut self, command: PreviewNoteCommand) {
        if command.note_on.is_empty() {
            return;
        }
        let index = command.channel.index();
        self.preview_active_channels |= 1u8 << index;
        self.preview_stop_writes[index] = command.note_off;
        let cycle = self.preview_apu.last_cycle();
        for write in command.note_on.as_slice() {
            // Preview commands carry a single-channel `$4015` enable; merge
            // the current active preview mask so other held preview channels
            // stay enabled in the shared preview APU.
            let value = if write.address == 0x4015 {
                write.value | self.preview_active_channels
            } else {
                write.value
            };
            let _ = self.preview_apu.write_register(cycle, write.address, value);
        }
    }

    fn apply_preview_stop(&mut self, command: PreviewStopCommand) {
        let index = command.channel.index();
        self.preview_active_channels &= !(1u8 << index);
        self.preview_stop_writes[index] = command.note_off;
        self.apply_preview_writes(command.note_off);
    }

    fn release_preview(&mut self) {
        let active = self.preview_active_channels;
        if active == 0 {
            return;
        }
        for channel in Channel::ALL {
            let index = channel.index();
            if active & (1u8 << index) != 0 {
                let writes = self.preview_stop_writes[index];
                self.apply_preview_writes(writes);
            }
        }
        self.preview_active_channels = 0;
    }

    fn render_preview_frames(&mut self, output_frames: &mut [i16]) {
        let mut levels = self.monitor_levels;
        self.preview_apu
            .render_mono_frames_with_tap(output_frames, |outputs| {
                levels.merge_max(ChannelLevels::from_apu_outputs(outputs));
            });
        self.monitor_levels = levels;
    }

    fn apply_command(&mut self, command: TransportCommand) {
        match command {
            TransportCommand::Play => {
                self.paused = false;
                self.panic = false;
            }
            TransportCommand::Pause => self.paused = true,
            TransportCommand::Stop => {
                self.release_preview();
                self.pending_seek = None;
                self.reset_to(0);
                self.paused = true;
            }
            TransportCommand::Seek { cycle, policy } => {
                self.begin_seek(cycle, policy);
            }
            TransportCommand::SetLoop { enabled } => {
                self.loop_enabled = enabled;
                if let Some(pending) = self.pending_seek.as_mut() {
                    pending.loop_changed_after_start = true;
                } else {
                    self.reposition_operations(self.apu.last_cycle());
                }
            }
            TransportCommand::PreviewNote(command) => self.apply_preview_note(command),
            TransportCommand::PreviewStop(command) => self.apply_preview_stop(command),
            TransportCommand::PanicSilence => {
                self.release_preview();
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

    fn take_channel_levels(&mut self) -> Option<ChannelLevels> {
        let levels = self.monitor_levels;
        self.monitor_levels = ChannelLevels::ZERO;
        Some(levels)
    }

    fn process_mono_frames(&mut self, output_frames: &mut [i16], commands: &mut dyn CommandSource) {
        self.monitor_levels = ChannelLevels::ZERO;
        let pending_at_entry = self.pending_seek.is_some();
        for _ in 0..COMMAND_BUDGET {
            let Some(command) = commands.pop_command() else {
                break;
            };
            self.apply_command(command);
        }
        if self.pending_seek.is_some() {
            let _ = self.progress_pending_seek();
        }
        if self.panic {
            output_frames.fill(0);
            return;
        }
        // While a seek was pending (including the callback that finishes it),
        // do not render past the target. A small seek that starts and completes
        // synchronously in the command phase preserves the previous
        // same-callback behavior. Preview remains independent of timeline
        // transport and continues to sound when no panic is active.
        if self.pending_seek.is_some() || pending_at_entry {
            if self.preview_active_channels == 0 {
                output_frames.fill(0);
            } else {
                self.render_preview_frames(output_frames);
            }
            return;
        }
        if self.paused {
            if self.preview_active_channels == 0 {
                output_frames.fill(0);
            } else {
                self.render_preview_frames(output_frames);
            }
            return;
        }
        if self.preview_active_channels == 0 {
            for sample in output_frames {
                *sample = self.process_frame();
            }
            return;
        }
        for sample in output_frames {
            let timeline_sample = self.process_frame();
            let mut preview_sample = [0i16; 1];
            self.render_preview_frames(&mut preview_sample);
            *sample = timeline_sample.saturating_add(preview_sample[0]);
        }
    }
}
