//! Cycle-stamped NES APU register trace skeleton.
//!
//! This milestone implements the pulse, triangle, noise, and DMC digital paths,
//! the automatic `$4017` frame counter, the nonlinear mixer, and integer mono
//! PCM rendering. It is headless: register writes are timestamped in CPU cycles
//! and no audio device, domain song, resampler, or export writer is present yet.
//!
//! Sources: NESdev APU pages cited in `docs/01-hardware-research.md`. The
//! deterministic reset model, initial noise LFSR, DMC reader scheduling, and
//! 3/4-cycle frame-write phase policy are emulation/product policy for this
//! milestone, not claims of complete APU conformance.

#![forbid(unsafe_code)]

mod dmc;
mod envelope;
mod error;
mod frame_counter;
mod mixer;
mod noise;
mod pulse;
mod sweep;
mod triangle;

pub use dmc::{DmaObserver, DmcMemory, DmcState, NullDmaObserver, NullDmcMemory};
pub use error::ApuError;
pub use frame_counter::FrameCounterState;
pub use mixer::{MIXER_VERSION, mix_channels};
pub use noise::{NoiseLfsrMode, NoiseState};
pub use pulse::PulseState;
pub use triangle::TriangleState;

pub use nes_hardware::FrameMode;

use nes_hardware::{Region, cpu_clock_rate};

use dmc::Dmc;
use frame_counter::FrameCounter;
use noise::Noise;
use pulse::Pulse;
use triangle::Triangle;

/// Named canonical output rendering mode.
///
/// `BandLimitedBox4` is a versioned 4x box-average prototype, not a claim of a
/// high-quality windowed-sinc resampler. It reduces point-sampling aliasing but
/// remains subject to the Phase 2 renderer/conformance gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenderingMode {
    /// Point samples at the requested output rate (trace/diagnostic).
    Trace,
    /// Four point samples per output frame, averaged (prototype anti-alias).
    BandLimitedBox4,
}

impl RenderingMode {
    const fn oversample(self) -> u32 {
        match self {
            Self::Trace => 1,
            Self::BandLimitedBox4 => 4,
        }
    }
}

/// Stable snapshot of the implemented digital APU state.
///
/// This is a test/debug value, not a mutable reference into real-time state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApuDigitalState {
    /// CPU cycle of the snapshot.
    pub cpu_cycle: u64,
    /// Pulse 1 state.
    pub pulse1: PulseState,
    /// Pulse 2 state.
    pub pulse2: PulseState,
    /// Triangle state.
    pub triangle: TriangleState,
    /// Noise state.
    pub noise: NoiseState,
    /// DMC state.
    pub dmc: DmcState,
    /// Frame-counter state.
    pub frame: FrameCounterState,
}

/// Headless pulse/triangle/noise/DMC APU trace path with automatic frame
/// counter, mixer, and PCM rendering.
///
/// `write_register` advances the implemented channels, DMC unit, and frame
/// counter to the requested CPU cycle before applying the write. Calls with a
/// lower cycle return [`ApuError::NonMonotonicCycle`]; same-cycle calls preserve
/// caller order.
///
/// `$4017` frame-counter writes are applied after the documented 3/4-cycle
/// phase delay. Quarter/half frame events are sequenced automatically; the
/// public manual clock entry points remain available for trace fixtures but do
/// not advance frame-counter state.
///
/// The default `Apu` uses empty DMC memory. Use [`Apu::with_dmc_memory`] to
/// provide preloaded immutable sample memory and a DMA observation hook.
#[derive(Debug, Clone)]
pub struct Apu<M = NullDmcMemory, D = NullDmaObserver> {
    region: Region,
    last_cycle: u64,
    apu_phase: u8,
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
    noise: Noise,
    dmc: Dmc,
    frame_counter: FrameCounter,
    dmc_memory: M,
    dma_observer: D,
    sample_rate: u32,
    render_phase: u64,
    rendering_mode: RenderingMode,
}

impl Apu<NullDmcMemory, NullDmaObserver> {
    /// Create a deterministic reset-state APU with empty DMC memory.
    pub fn new(region: Region) -> Self {
        Self::with_dmc_memory(region, NullDmcMemory, NullDmaObserver)
    }
}

impl<M: DmcMemory, D: DmaObserver> Apu<M, D> {
    /// Create an APU with an explicit DMC memory reader and DMA observer.
    pub fn with_dmc_memory(region: Region, memory: M, dma: D) -> Self {
        Self::with_dmc_memory_and_sample_rate(region, memory, dma, 44_100)
    }

    /// Create an APU with explicit DMC hooks and canonical PCM sample rate.
    pub fn with_dmc_memory_and_sample_rate(
        region: Region,
        memory: M,
        dma: D,
        sample_rate: u32,
    ) -> Self {
        Self {
            region,
            last_cycle: 0,
            apu_phase: 0,
            pulse1: Pulse::default(),
            pulse2: Pulse::default(),
            triangle: Triangle::default(),
            noise: Noise::default(),
            dmc: Dmc::new(region),
            frame_counter: FrameCounter::default(),
            dmc_memory: memory,
            dma_observer: dma,
            sample_rate: sample_rate.max(1),
            render_phase: 0,
            rendering_mode: RenderingMode::Trace,
        }
    }

    /// Selected region.
    pub fn region(&self) -> Region {
        self.region
    }

    /// Last CPU cycle processed by this APU.
    pub fn last_cycle(&self) -> u64 {
        self.last_cycle
    }

    /// Advance the implemented channels and frame counter through `cycle`
    /// without writing a register. The resulting state represents time at
    /// `cycle`.
    ///
    /// A non-monotonic request returns [`ApuError::NonMonotonicCycle`] without
    /// advancing or mutating state. Frame events are processed at their exact
    /// documented cycles; work is proportional to the cycle delta plus the
    /// number of frame events crossed.
    pub fn advance_to(&mut self, cycle: u64) -> Result<(), ApuError> {
        if cycle < self.last_cycle {
            return Err(ApuError::NonMonotonicCycle {
                last_cycle: self.last_cycle,
                requested_cycle: cycle,
            });
        }

        while self.last_cycle < cycle {
            let pending = self.frame_counter.pending_cycle();
            let next_frame = self
                .frame_counter
                .next_event(self.region)
                .map(|(event_cycle, _)| event_cycle);
            let next = match (pending, next_frame) {
                (Some(pending), Some(frame)) => Some(pending.min(frame)),
                (Some(pending), None) => Some(pending),
                (None, Some(frame)) => Some(frame),
                (None, None) => None,
            };
            let target = next.map_or(cycle, |next| next.min(cycle));
            self.advance_units_to(target);

            if self.frame_counter.pending_cycle() == Some(target) {
                if self.frame_counter.apply_pending(target) == Some(FrameMode::FiveStep) {
                    // M=1 applies immediate quarter+half clocks when the
                    // delayed write takes effect.
                    self.clock_quarter_frame();
                    self.clock_half_frame();
                }
            } else if let Some((event_cycle, event)) = self.frame_counter.next_event(self.region)
                && event_cycle == target
            {
                if event.quarter {
                    self.clock_quarter_frame();
                }
                if event.half {
                    self.clock_half_frame();
                }
                if event.irq {
                    self.frame_counter.assert_irq();
                }
                self.frame_counter.mark_event(target, event);
            }

            if target == cycle {
                break;
            }
        }
        Ok(())
    }

    fn advance_units_to(&mut self, cycle: u64) {
        let delta = cycle.saturating_sub(self.last_cycle);
        if delta == 0 {
            return;
        }

        // Pulse timers clock at APU rate (CPU / 2). Carry the CPU-cycle parity
        // so a write at an odd cycle does not lose a half APU cycle.
        let total_apu_cycles = u64::from(self.apu_phase) + delta;
        let apu_ticks = total_apu_cycles / 2;
        self.apu_phase = (total_apu_cycles % 2) as u8;
        self.pulse1.advance_apu_ticks(apu_ticks);
        self.pulse2.advance_apu_ticks(apu_ticks);

        // Triangle, noise, and DMC timers clock once per CPU cycle.
        self.triangle.advance_cpu_cycles(delta);
        self.noise.advance_cpu_cycles(delta);
        let start_cycle = self.last_cycle;
        self.dmc.advance_cpu_cycles(
            delta,
            &mut self.dmc_memory,
            &mut self.dma_observer,
            start_cycle,
        );

        self.last_cycle = cycle;
    }

    /// Selected canonical PCM sample rate.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Change the canonical PCM sample rate. Existing render phase is preserved;
    /// callers should normally configure this before rendering.
    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(1);
    }

    /// Selected rendering mode.
    pub fn rendering_mode(&self) -> RenderingMode {
        self.rendering_mode
    }

    /// Select a named rendering mode before rendering.
    pub fn set_rendering_mode(&mut self, mode: RenderingMode) {
        self.rendering_mode = mode;
    }

    /// Render canonical signed-16-bit mono PCM, one sample per output frame.
    ///
    /// CPU cycles are advanced with an exact integer rational phase accumulator.
    /// Output is independent of how the requested frame range is partitioned
    /// into calls. `BandLimitedBox4` takes and averages four point samples per
    /// frame; it is a named prototype approximation, not a sinc resampler claim.
    pub fn render_mono_frames(&mut self, output: &mut [i16]) {
        let clock = cpu_clock_rate(self.region);
        let divisor = self.rendering_mode.oversample();
        let denominator =
            u64::from(clock.denominator()) * u64::from(self.sample_rate) * u64::from(divisor);
        for sample in output {
            let mut sum = 0i32;
            let mut failed = false;
            for _ in 0..divisor {
                let total = self.render_phase.saturating_add(clock.numerator_hz());
                let cycles = total / denominator;
                self.render_phase = total % denominator;
                let next = self.last_cycle.saturating_add(cycles);
                if next < self.last_cycle || self.advance_to(next).is_err() {
                    failed = true;
                    break;
                }
                sum += i32::from(self.mix_sample());
            }
            if failed {
                break;
            }
            *sample = (sum / divisor as i32) as i16;
        }
    }

    fn mix_sample(&self) -> i16 {
        mix_channels(
            self.pulse1.output(true),
            self.pulse2.output(false),
            self.triangle.state().output,
            self.noise.output(),
            self.dmc.output_level(),
        )
    }

    /// Current canonical mono PCM sample without advancing time.
    pub fn current_sample(&self) -> i16 {
        self.mix_sample()
    }

    /// Write an APU register at a CPU-cycle timestamp.
    ///
    /// Implemented registers are `$4000`–`$4008`, `$400A`–`$4013`, `$4015`, and
    /// `$4017`. All other addresses are rejected until their owning
    /// implementation increments land.
    pub fn write_register(&mut self, cycle: u64, address: u16, value: u8) -> Result<(), ApuError> {
        self.advance_to(cycle)?;
        match address {
            0x4000 => self.pulse1.write_control(value),
            0x4001 => self.pulse1.write_sweep(value),
            0x4002 => self.pulse1.write_timer_low(value),
            0x4003 => self.pulse1.write_timer_high(value),
            0x4004 => self.pulse2.write_control(value),
            0x4005 => self.pulse2.write_sweep(value),
            0x4006 => self.pulse2.write_timer_low(value),
            0x4007 => self.pulse2.write_timer_high(value),
            0x4008 => self.triangle.write_control(value),
            0x400A => self.triangle.write_timer_low(value),
            0x400B => self.triangle.write_timer_high(value),
            0x400C => self.noise.write_control(value),
            0x400E => self.noise.write_period(value, self.region),
            0x400F => self.noise.write_length(value),
            0x4010 => self.dmc.write_control(value, self.region),
            0x4011 => self.dmc.write_direct_load(value),
            0x4012 => self.dmc.write_address(value),
            0x4013 => self.dmc.write_length(value),
            0x4015 => self.write_status(value),
            0x4017 => self.frame_counter.write(cycle, value, self.apu_phase),
            _ => return Err(ApuError::UnsupportedRegister { address }),
        }
        Ok(())
    }

    /// Read `$4015` status at a CPU-cycle timestamp.
    ///
    /// Bits 0–3 report nonzero length counters for pulse 1, pulse 2, triangle,
    /// and noise. Bit 4 reports DMC bytes remaining. Bit 5 is taken from the
    /// caller's pre-read open-bus byte. Bit 6 reports the pending frame IRQ; the
    /// read clears it. Bit 7 reports and clears the DMC IRQ.
    pub fn read_register(
        &mut self,
        cycle: u64,
        address: u16,
        cpu_open_bus: u8,
    ) -> Result<u8, ApuError> {
        self.advance_to(cycle)?;
        if address != 0x4015 {
            return Err(ApuError::UnsupportedRegister { address });
        }
        let mut status = cpu_open_bus & 0x20;
        let pulse1 = self.pulse1.state(true);
        let pulse2 = self.pulse2.state(false);
        let triangle = self.triangle.state();
        let noise = self.noise.state();
        if pulse1.length_counter > 0 {
            status |= 0x01;
        }
        if pulse2.length_counter > 0 {
            status |= 0x02;
        }
        if triangle.length_counter > 0 {
            status |= 0x04;
        }
        if noise.length_counter > 0 {
            status |= 0x08;
        }
        if self.frame_counter.frame_irq() {
            status |= 0x40;
            self.frame_counter.clear_irq();
        }
        if self.dmc.bytes_remaining() > 0 {
            status |= 0x10;
        }
        if self.dmc.irq_pending() {
            status |= 0x80;
            self.dmc.clear_irq();
        }
        Ok(status)
    }

    /// Clock quarter-frame units (envelopes and triangle linear counter).
    ///
    /// This manual entry point does not advance the automatic frame counter.
    pub fn clock_quarter_frame(&mut self) {
        self.pulse1.clock_quarter_frame();
        self.pulse2.clock_quarter_frame();
        self.triangle.clock_quarter_frame();
        self.noise.clock_quarter_frame();
    }

    /// Clock half-frame units (length counters and pulse sweeps).
    ///
    /// This manual entry point does not advance the automatic frame counter.
    pub fn clock_half_frame(&mut self) {
        self.pulse1.clock_half_frame(true);
        self.pulse2.clock_half_frame(false);
        self.triangle.clock_half_frame();
        self.noise.clock_half_frame();
    }

    /// Snapshot the implemented digital state.
    pub fn digital_state(&self) -> ApuDigitalState {
        ApuDigitalState {
            cpu_cycle: self.last_cycle,
            pulse1: self.pulse1.state(true),
            pulse2: self.pulse2.state(false),
            triangle: self.triangle.state(),
            noise: self.noise.state(),
            dmc: self.dmc.state(),
            frame: self.frame_counter.state(self.last_cycle),
        }
    }

    fn write_status(&mut self, value: u8) {
        self.pulse1.set_enabled(value & 0x01 != 0);
        self.pulse2.set_enabled(value & 0x02 != 0);
        self.triangle.set_enabled(value & 0x04 != 0);
        self.noise.set_enabled(value & 0x08 != 0);
        self.dmc.set_enabled(value & 0x10 != 0);
    }
}
