//! Cycle-stamped NES APU register trace skeleton.
//!
//! This milestone intentionally implements only the pulse and triangle digital
//! path. It is a headless trace skeleton: register writes are timestamped in
//! CPU cycles, frame events are supplied explicitly, and no audio device,
//! domain song, DMC reader, noise LFSR, mixer, or resampler is present yet.
//!
//! Sources: NESdev APU pages cited in `docs/01-hardware-research.md`. The
//! deterministic reset model and the explicit frame-clock entry points are
//! emulation/product policy for this milestone, not claims of complete APU
//! conformance.

#![forbid(unsafe_code)]

mod envelope;
mod error;
mod pulse;
mod sweep;
mod triangle;

pub use error::ApuError;
pub use pulse::PulseState;
pub use triangle::TriangleState;

use nes_hardware::Region;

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
}

/// Headless pulse/triangle APU trace skeleton.
///
/// `write_register` advances the implemented channels to the requested CPU
/// cycle before applying the write. Calls with a lower cycle return
/// [`ApuError::NonMonotonicCycle`]; same-cycle calls preserve caller order.
///
/// Frame events are manual in this milestone: call [`Apu::clock_quarter_frame`]
/// and [`Apu::clock_half_frame`] at the documented event positions. Automatic
/// `$4017` frame-counter sequencing is not implemented yet, and `$4017` writes
/// are rejected rather than silently ignored.
#[derive(Debug, Clone)]
pub struct Apu {
    region: Region,
    last_cycle: u64,
    apu_phase: u8,
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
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

    /// Advance the implemented channels through `cycle` without writing a
    /// register. The resulting state represents time at `cycle`.
    ///
    /// A non-monotonic request returns [`ApuError::NonMonotonicCycle`] without
    /// advancing or mutating channel state. Work is proportional to the cycle
    /// delta; real-time callers must bound catch-up.
    pub fn advance_to(&mut self, cycle: u64) -> Result<(), ApuError> {
        if cycle < self.last_cycle {
            return Err(ApuError::NonMonotonicCycle {
                last_cycle: self.last_cycle,
                requested_cycle: cycle,
            });
        }
        let delta = cycle - self.last_cycle;
        if delta == 0 {
            return Ok(());
        }

        // Pulse timers clock at APU rate (CPU / 2). Carry the CPU-cycle parity
        // so a write at an odd cycle does not lose a half APU cycle.
        let total_apu_cycles = u64::from(self.apu_phase) + delta;
        let apu_ticks = total_apu_cycles / 2;
        self.apu_phase = (total_apu_cycles % 2) as u8;
        self.pulse1.advance_apu_ticks(apu_ticks);
        self.pulse2.advance_apu_ticks(apu_ticks);

        // The triangle timer clocks once per CPU cycle.
        self.triangle.advance_cpu_cycles(delta);

        self.last_cycle = cycle;
        Ok(())
    }

    /// Write an APU register at a CPU-cycle timestamp.
    ///
    /// Implemented registers are `$4000`–`$4007`, `$4008`, `$400A`–`$400B`, and
    /// `$4015`. Noise, DMC, `$4017`, and all other addresses are rejected until
    /// their owning implementation increments land.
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
            0x4015 => self.write_status(value),
            _ => return Err(ApuError::UnsupportedRegister { address }),
        }
        Ok(())
    }

    /// Read `$4015` status at a CPU-cycle timestamp.
    ///
    /// Bits 0–3 report nonzero length counters for pulse 1, pulse 2, triangle,
    /// and noise. Noise is not implemented, so bit 3 is zero. Bit 4 (DMC bytes
    /// remaining) is zero. Bit 5 is taken from the caller's pre-read open-bus
    /// byte. Frame/DMC IRQ bits are zero in this milestone.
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
        if pulse1.length_counter > 0 {
            status |= 0x01;
        }
        if pulse2.length_counter > 0 {
            status |= 0x02;
        }
        if triangle.length_counter > 0 {
            status |= 0x04;
        }
        Ok(status)
    }

    /// Clock quarter-frame units (envelopes and triangle linear counter).
    pub fn clock_quarter_frame(&mut self) {
        self.pulse1.clock_quarter_frame();
        self.pulse2.clock_quarter_frame();
        self.triangle.clock_quarter_frame();
    }

    /// Clock half-frame units (length counters and pulse sweeps).
    pub fn clock_half_frame(&mut self) {
        self.pulse1.clock_half_frame(true);
        self.pulse2.clock_half_frame(false);
        self.triangle.clock_half_frame();
    }

    /// Snapshot the implemented digital state.
    pub fn digital_state(&self) -> ApuDigitalState {
        ApuDigitalState {
            cpu_cycle: self.last_cycle,
            pulse1: self.pulse1.state(true),
            pulse2: self.pulse2.state(false),
            triangle: self.triangle.state(),
        }
    }

    fn write_status(&mut self, value: u8) {
        self.pulse1.set_enabled(value & 0x01 != 0);
        self.pulse2.set_enabled(value & 0x02 != 0);
        self.triangle.set_enabled(value & 0x04 != 0);
        // Noise and DMC enable bits are accepted for caller compatibility but
        // have no effect until those units are implemented.
    }
}
