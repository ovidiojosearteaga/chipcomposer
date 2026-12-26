//! Hand-authored cycle-stamped reference trace for the pulse/triangle skeleton.
//!
//! This is a **documentation-derived reference**, not an emulator or ROM
//! conformance oracle. The expected states are derived from NESdev pulse
//! timer/duty and triangle timer/linear-counter behavior as summarized in
//! `docs/01-hardware-research.md`:
//!
//! - region: NTSC;
//! - reset model: deterministic phase-0 skeleton reset with triangle sequence
//!   step 0 and held DAC output 15 (`TRIANGLE_SEQUENCE[0]`), a selected
//!   deterministic model rather than universal physical power-on proof;
//! - CPU/APU alignment: cycle 0 is the first CPU cycle, pulse timers tick every
//!   two CPU cycles, triangle timers tick every CPU cycle;
//! - all register writes and expected checkpoints are explicitly listed below.
//!
//! External emulator/ROM comparison remains future work.

use nes_apu::{Apu, ApuDigitalState};
use nes_hardware::Region;

struct Checkpoint {
    cycle: u64,
    pulse1_step: Option<u8>,
    pulse1_output: u8,
    pulse1_length: u8,
    triangle_step: u8,
    triangle_output: u8,
    triangle_linear: u8,
    triangle_length: u8,
}

const TRACE: &[(u64, u16, u8)] = &[
    // Enable Pulse 1, duty 2, halt, constant volume 15, timer t=8, length index 0.
    (0, 0x4015, 0x01),
    (0, 0x4000, 0xBF),
    (0, 0x4002, 0x08),
    (0, 0x4003, 0x00),
];

const CHECKPOINTS: &[Checkpoint] = &[
    Checkpoint {
        cycle: 2,
        pulse1_step: Some(1),
        pulse1_output: 15,
        pulse1_length: 10,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 0,
        triangle_length: 0,
    },
    Checkpoint {
        cycle: 20,
        pulse1_step: Some(2),
        pulse1_output: 15,
        pulse1_length: 10,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 0,
        triangle_length: 0,
    },
    Checkpoint {
        cycle: 38,
        pulse1_step: Some(3),
        pulse1_output: 15,
        pulse1_length: 10,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 0,
        triangle_length: 0,
    },
    Checkpoint {
        cycle: 56,
        pulse1_step: Some(4),
        pulse1_output: 15,
        pulse1_length: 10,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 0,
        triangle_length: 0,
    },
    Checkpoint {
        cycle: 74,
        pulse1_step: Some(5),
        pulse1_output: 0,
        pulse1_length: 10,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 0,
        triangle_length: 0,
    },
    // Triangle is enabled at cycle 100. Its timer t=0 advances once per CPU
    // cycle; control=1 sustains the linear reload flag at 127.
    Checkpoint {
        cycle: 101,
        pulse1_step: None,
        pulse1_output: 0,
        pulse1_length: 0,
        triangle_step: 1,
        triangle_output: 14,
        triangle_linear: 127,
        triangle_length: 10,
    },
    Checkpoint {
        cycle: 115,
        pulse1_step: None,
        pulse1_output: 0,
        pulse1_length: 0,
        triangle_step: 15,
        triangle_output: 0,
        triangle_linear: 127,
        triangle_length: 10,
    },
    Checkpoint {
        cycle: 116,
        pulse1_step: None,
        pulse1_output: 0,
        pulse1_length: 0,
        triangle_step: 16,
        triangle_output: 0,
        triangle_linear: 127,
        triangle_length: 10,
    },
    Checkpoint {
        cycle: 131,
        pulse1_step: None,
        pulse1_output: 0,
        pulse1_length: 0,
        triangle_step: 31,
        triangle_output: 15,
        triangle_linear: 127,
        triangle_length: 10,
    },
    Checkpoint {
        cycle: 132,
        pulse1_step: None,
        pulse1_output: 0,
        pulse1_length: 0,
        triangle_step: 0,
        triangle_output: 15,
        triangle_linear: 127,
        triangle_length: 10,
    },
];

fn assert_checkpoint(state: &ApuDigitalState, expected: &Checkpoint) {
    assert_eq!(state.cpu_cycle, expected.cycle);
    if let Some(step) = expected.pulse1_step {
        assert_eq!(
            state.pulse1.duty_step, step,
            "pulse step at cycle {}",
            expected.cycle
        );
    }
    assert_eq!(
        state.pulse1.output, expected.pulse1_output,
        "pulse output at cycle {}",
        expected.cycle
    );
    assert_eq!(
        state.pulse1.length_counter, expected.pulse1_length,
        "pulse length at cycle {}",
        expected.cycle
    );
    assert_eq!(
        state.triangle.sequence_step, expected.triangle_step,
        "triangle step at cycle {}",
        expected.cycle
    );
    assert_eq!(
        state.triangle.output, expected.triangle_output,
        "triangle output at cycle {}",
        expected.cycle
    );
    assert_eq!(
        state.triangle.linear_counter, expected.triangle_linear,
        "triangle linear counter at cycle {}",
        expected.cycle
    );
    assert_eq!(
        state.triangle.length_counter, expected.triangle_length,
        "triangle length at cycle {}",
        expected.cycle
    );
}

#[test]
fn hand_authored_pulse_triangle_reference_trace_matches() {
    let mut apu = Apu::new(Region::Ntsc);

    for &(cycle, address, value) in TRACE {
        apu.write_register(cycle, address, value)
            .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
    }

    for expected in CHECKPOINTS
        .iter()
        .filter(|checkpoint| checkpoint.cycle <= 74)
    {
        apu.advance_to(expected.cycle).unwrap();
        assert_checkpoint(&apu.digital_state(), expected);
    }

    // Triangle setup at cycle 100. The quarter-frame clock is an explicit
    // skeleton event; it occurs after the writes at cycle 100 and before the
    // next sampled cycle.
    for &(address, value) in &[
        (0x4015, 0x04),
        (0x4008, 0xFF),
        (0x400A, 0x00),
        (0x400B, 0x00),
    ] {
        apu.write_register(100, address, value)
            .unwrap_or_else(|error| panic!("write ${address:04X} at 100: {error}"));
    }
    apu.clock_quarter_frame();

    for expected in CHECKPOINTS
        .iter()
        .filter(|checkpoint| checkpoint.cycle > 74)
    {
        apu.advance_to(expected.cycle).unwrap();
        assert_checkpoint(&apu.digital_state(), expected);
    }
}
