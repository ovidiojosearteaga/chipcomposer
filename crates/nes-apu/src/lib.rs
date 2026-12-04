//! Cycle-stamped NES APU register trace skeleton.
//!
//! This milestone implements the pulse, triangle, and noise digital paths plus
//! the automatic `$4017` frame counter. It is headless: register writes are
//! timestamped in CPU cycles and no audio device, domain song, DMC reader,
//! mixer, or resampler is present yet.
//!
//! Sources: NESdev APU pages cited in `docs/01-hardware-research.md`. The
//! deterministic reset model, initial noise LFSR, and 3/4-cycle frame-write
//! phase policy are emulation/product policy for this milestone, not claims of
//! complete APU conformance.

#![forbid(unsafe_code)]

mod envelope;
mod error;
mod frame_counter;
mod noise;
mod pulse;
mod sweep;
mod triangle;

pub use error::ApuError;
pub use frame_counter::FrameCounterState;
pub use noise::{NoiseLfsrMode, NoiseState};
pub use pulse::PulseState;
pub use triangle::TriangleState;

pub use nes_hardware::FrameMode;

use nes_hardware::Region;

use frame_counter::FrameCounter;
use noise::Noise;
use pulse::Pulse;
use triangle::Triangle;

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
    /// Frame-counter state.
    pub frame: FrameCounterState,
}

/// Headless noise/frame-counter-capable APU trace skeleton.
///
/// `write_register` advances the implemented channels and frame counter to the
/// requested CPU cycle before applying the write. Calls with a lower cycle
/// return [`ApuError::NonMonotonicCycle`]; same-cycle calls preserve caller
/// order.
///
/// `$4017` frame-counter writes are applied after the documented 3/4-cycle
/// phase delay. Quarter/half frame events are sequenced automatically; the
/// public manual clock entry points remain available for trace fixtures but do
/// not advance frame-counter state.
#[derive(Debug, Clone)]
pub struct Apu {
    region: Region,
    last_cycle: u64,
    apu_phase: u8,
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
    noise: Noise,
    frame_counter: FrameCounter,
}

impl Apu {
    /// Create a deterministic reset-state APU for a region.
    pub fn new(region: Region) -> Self {
        Self {
            region,
            last_cycle: 0,
            apu_phase: 0,
            pulse1: Pulse::default(),
            pulse2: Pulse::default(),
            triangle: Triangle::default(),
            noise: Noise::default(),
            frame_counter: FrameCounter::default(),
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

        // Triangle and noise timers clock once per CPU cycle.
        self.triangle.advance_cpu_cycles(delta);
        self.noise.advance_cpu_cycles(delta);

        self.last_cycle = cycle;
    }

    /// Write an APU register at a CPU-cycle timestamp.
    ///
    /// Implemented registers are `$4000`–`$4008`, `$400A`–`$400F`, `$4015`,
    /// and `$4017`. DMC and all other addresses are rejected until their owning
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
            0x4015 => self.write_status(value),
            0x4017 => self.frame_counter.write(cycle, value, self.apu_phase),
            _ => return Err(ApuError::UnsupportedRegister { address }),
        }
        Ok(())
    }

    /// Read `$4015` status at a CPU-cycle timestamp.
    ///
    /// Bits 0–3 report nonzero length counters for pulse 1, pulse 2, triangle,
    /// and noise. Bit 4 (DMC bytes remaining) is zero. Bit 5 is taken from the
    /// caller's pre-read open-bus byte. Bit 6 reports the pending frame IRQ; the
    /// read clears it. Bit 7 (DMC IRQ) is zero in this milestone.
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
            frame: self.frame_counter.state(self.last_cycle),
        }
    }

    fn write_status(&mut self, value: u8) {
        self.pulse1.set_enabled(value & 0x01 != 0);
        self.pulse2.set_enabled(value & 0x02 != 0);
        self.triangle.set_enabled(value & 0x04 != 0);
        self.noise.set_enabled(value & 0x08 != 0);
        // DMC enable bit 4 is accepted for caller compatibility but has no
        // effect until the DMC unit lands.
    }
}
