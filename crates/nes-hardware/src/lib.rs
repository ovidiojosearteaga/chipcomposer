//! Canonical NES APU hardware facts shared by the domain, APU, and export layers.
//!
//! This crate is deliberately free of project-format and GUI dependencies. Values
//! here are hardware facts or exact derivations from the nominal clocks cited in
//! `docs/01-hardware-research.md`; product policy belongs to higher layers.

#![forbid(unsafe_code)]

mod channel;
mod clock;
mod dmc;
mod frame;
mod noise;
mod tables;

pub use channel::{Channel, Region};
pub use clock::{
    CpuClockRate, NTSC_CPU_CLOCK, PAL_CPU_CLOCK, cpu_clock_rate, pulse_frequency,
    pulse_period_cpu_cycles, pulse_timer_is_muted, triangle_frequency, triangle_period_cpu_cycles,
};
pub use dmc::{DMC_RATE_TABLE_NTSC, DMC_RATE_TABLE_PAL, dmc_rate_cpu_cycles};
pub use frame::{
    FRAME_SEQUENCE_NTSC_FIVE_STEP, FRAME_SEQUENCE_NTSC_FOUR_STEP, FRAME_SEQUENCE_PAL_FIVE_STEP,
    FRAME_SEQUENCE_PAL_FOUR_STEP, FrameCounterEvent, FrameMode, frame_sequence,
};
pub use noise::{NOISE_PERIOD_TABLE_NTSC, NOISE_PERIOD_TABLE_PAL, noise_period_cpu_cycles};
pub use tables::{LENGTH_TABLE, PULSE_DUTY_SEQUENCES, TRIANGLE_SEQUENCE, length_value};
