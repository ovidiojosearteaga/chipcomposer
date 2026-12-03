//! Canonical NES APU hardware facts shared by the domain, APU, and export layers.
//!
//! This crate is deliberately free of project-format and GUI dependencies. Values
//! here are hardware facts or exact derivations from the nominal clocks cited in
//! `docs/01-hardware-research.md`; product policy belongs to higher layers.

#![forbid(unsafe_code)]

mod channel;
mod clock;
mod tables;

pub use channel::{Channel, Region};
pub use clock::{
    CpuClockRate, NTSC_CPU_CLOCK, PAL_CPU_CLOCK, cpu_clock_rate, pulse_frequency,
    pulse_period_cpu_cycles, pulse_timer_is_muted, triangle_frequency, triangle_period_cpu_cycles,
};
pub use tables::{LENGTH_TABLE, PULSE_DUTY_SEQUENCES, TRIANGLE_SEQUENCE, length_value};
