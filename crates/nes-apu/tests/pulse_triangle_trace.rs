use nes_apu::{Apu, ApuError};
use nes_hardware::Region;

fn write(apu: &mut Apu, cycle: u64, address: u16, value: u8) {
    apu.write_register(cycle, address, value)
        .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
}

#[test]
fn pulse_timer_duty_and_period_are_deterministic() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01); // enable pulse 1
    write(&mut apu, 0, 0x4000, 0xBF); // duty 2, halt, constant volume 15
    write(&mut apu, 0, 0x4002, 8); // timer low
    write(&mut apu, 0, 0x4003, 0x00); // timer high 0, length index 0

    let initial = apu.digital_state().pulse1;
    assert_eq!(initial.timer_period, 8);
    assert_eq!(initial.length_counter, 10);
    assert_eq!(initial.duty_step, 0);
    assert_eq!(initial.output, 0, "duty 2 step 0 is low");

    // The first APU tick advances the sequencer; subsequent steps are
    // 16 * (t + 1) = 144 CPU cycles apart.
    apu.advance_to(2).unwrap();
    assert_eq!(apu.digital_state().pulse1.duty_step, 1);
    assert_eq!(apu.digital_state().pulse1.output, 15);

    for (cycle, expected_step, expected_output) in [
        (20, 2, 15),
        (38, 3, 15),
        (56, 4, 15),
        (74, 5, 0),
        (92, 6, 0),
        (110, 7, 0),
        (128, 0, 0),
        (146, 1, 15),
    ] {
        apu.advance_to(cycle).unwrap();
        let state = apu.digital_state().pulse1;
        assert_eq!(state.duty_step, expected_step, "cycle {cycle}");
        assert_eq!(state.output, expected_output, "cycle {cycle}");
    }
}

#[test]
fn pulse_low_timer_is_writable_but_silent() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4002, 7);
    write(&mut apu, 0, 0x4003, 0x00);
    apu.advance_to(2).unwrap();
    let state = apu.digital_state().pulse1;
    assert_eq!(state.timer_period, 7);
    assert_eq!(state.duty_step, 1);
    assert_eq!(state.output, 0);
}

#[test]
fn sweep_target_overflow_mutes_even_when_sweep_is_disabled() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4001, 0x00); // disabled, non-negated, shift 0
    write(&mut apu, 0, 0x4002, 0xFF);
    write(&mut apu, 0, 0x4003, 0x07); // timer 0x7FF, length index 0
    apu.advance_to(2).unwrap();

    let muted = apu.digital_state().pulse1;
    assert_eq!(muted.timer_period, 0x07FF);
    assert_eq!(muted.sweep_target, 0x0FFE);
    assert!(muted.sweep_muting);
    assert_eq!(muted.output, 0);

    // A representable target clears the overflow mute. Changing the timer does
    // not reset the current countdown, so wait out the old 0x7FF reload before
    // expecting the phase-reset duty step to advance.
    write(&mut apu, 2, 0x4002, 0x00);
    write(&mut apu, 2, 0x4003, 0x01); // timer 0x100
    apu.advance_to(2 + 2 * 2048).unwrap();
    let restored = apu.digital_state().pulse1;
    assert_eq!(restored.timer_period, 0x0100);
    assert!(!restored.sweep_muting);
    assert_eq!(restored.output, 15, "{restored:?}");
}

#[test]
fn pulse_one_and_two_negation_differ_by_one() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4001, 0x19); // disabled, period 1, negate, shift 1
    write(&mut apu, 0, 0x4005, 0x19);
    write(&mut apu, 0, 0x4002, 0x00);
    write(&mut apu, 0, 0x4003, 0x04); // pulse 1 timer 0x400
    write(&mut apu, 0, 0x4006, 0x00);
    write(&mut apu, 0, 0x4007, 0x04); // pulse 2 timer 0x400

    let state = apu.digital_state();
    assert_eq!(state.pulse1.sweep_target, 0x01FF);
    assert_eq!(state.pulse2.sweep_target, 0x0200);
}

#[test]
fn triangle_sequence_and_held_dac() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x04); // enable triangle
    write(&mut apu, 0, 0x4008, 0xFF); // control/halt, linear reload 127
    write(&mut apu, 0, 0x400A, 0x00);
    write(&mut apu, 0, 0x400B, 0x00); // timer 0, length index 0, reload flag

    apu.clock_quarter_frame();
    assert_eq!(apu.digital_state().triangle.linear_counter, 127);
    assert!(apu.digital_state().triangle.sequence_active);

    apu.advance_to(1).unwrap();
    let step_one = apu.digital_state().triangle;
    assert_eq!(step_one.sequence_step, 1);
    assert_eq!(step_one.output, 14);

    apu.advance_to(15).unwrap();
    assert_eq!(apu.digital_state().triangle.output, 0);
    apu.advance_to(16).unwrap();
    assert_eq!(apu.digital_state().triangle.sequence_step, 16);
    assert_eq!(apu.digital_state().triangle.output, 0);
    apu.advance_to(31).unwrap();
    assert_eq!(apu.digital_state().triangle.output, 15);

    // Disabling the channel clears length and halts phase; the last DAC value
    // is held rather than forced to zero.
    write(&mut apu, 31, 0x4015, 0x00);
    let held = apu.digital_state().triangle;
    assert_eq!(held.length_counter, 0);
    assert_eq!(held.output, 15);
    apu.advance_to(200).unwrap();
    let still_held = apu.digital_state().triangle;
    assert_eq!(still_held.sequence_step, held.sequence_step);
    assert_eq!(still_held.output, 15);
}

#[test]
fn length_counter_half_frame_and_halt() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0x8F); // duty 2, constant volume 15, not halted
    write(&mut apu, 0, 0x4003, 0x00);
    assert_eq!(apu.digital_state().pulse1.length_counter, 10);

    apu.clock_half_frame();
    assert_eq!(apu.digital_state().pulse1.length_counter, 9);
    apu.clock_half_frame();
    assert_eq!(apu.digital_state().pulse1.length_counter, 8);

    write(&mut apu, 0, 0x4000, 0xBF); // set halt
    apu.clock_half_frame();
    assert_eq!(apu.digital_state().pulse1.length_counter, 8);
}

#[test]
fn envelope_start_consumes_the_quarter_frame() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0x03); // duty 0, envelope mode, period 3
    write(&mut apu, 0, 0x4003, 0x00);

    let started = apu.digital_state().pulse1;
    assert!(started.envelope_start);
    apu.clock_quarter_frame();
    let after_start = apu.digital_state().pulse1;
    assert!(!after_start.envelope_start);
    assert_eq!(after_start.envelope_decay, 15);
    assert_eq!(after_start.envelope_divider, 3);

    for expected_divider in [2, 1, 0, 3] {
        apu.clock_quarter_frame();
        assert_eq!(
            apu.digital_state().pulse1.envelope_divider,
            expected_divider
        );
    }
    assert_eq!(apu.digital_state().pulse1.envelope_decay, 14);
}

#[test]
fn triangle_linear_counter_gates_sequencer() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x04);
    write(&mut apu, 0, 0x4008, 0x05); // control clear, linear reload 5
    write(&mut apu, 0, 0x400B, 0x00); // enable length and set reload flag
    assert!(!apu.digital_state().triangle.sequence_active);

    apu.clock_quarter_frame();
    let reloaded = apu.digital_state().triangle;
    assert_eq!(reloaded.linear_counter, 5);
    assert!(
        !reloaded.linear_reload_flag,
        "control clear consumes the flag"
    );
    assert!(reloaded.sequence_active);

    apu.clock_quarter_frame();
    assert_eq!(apu.digital_state().triangle.linear_counter, 4);
    apu.clock_half_frame();
    assert_eq!(apu.digital_state().triangle.length_counter, 9);

    write(&mut apu, 0, 0x4015, 0x00);
    assert!(!apu.digital_state().triangle.sequence_active);
}

#[test]
fn status_read_reports_lengths_and_open_bus_bit_five() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x05); // enable pulse 1 and triangle
    write(&mut apu, 0, 0x4003, 0x00);
    write(&mut apu, 0, 0x400B, 0x00);

    let with_open_bus = apu.read_register(0, 0x4015, 0x20).unwrap();
    assert_eq!(with_open_bus, 0x25);
    let without_open_bus = apu.read_register(0, 0x4015, 0x00).unwrap();
    assert_eq!(without_open_bus, 0x05);
}

#[test]
fn non_monotonic_cycles_and_unsupported_registers_are_typed_errors() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 10, 0x4000, 0x00);
    assert_eq!(
        apu.write_register(9, 0x4000, 0x00),
        Err(ApuError::NonMonotonicCycle {
            last_cycle: 10,
            requested_cycle: 9,
        })
    );
    assert_eq!(
        apu.write_register(10, 0x4009, 0x00),
        Err(ApuError::UnsupportedRegister { address: 0x4009 })
    );
    assert_eq!(
        apu.write_register(10, 0x4014, 0x00),
        Err(ApuError::UnsupportedRegister { address: 0x4014 })
    );
}

#[test]
fn same_cycle_writes_preserve_caller_order() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4000, 0x00); // duty 0
    write(&mut apu, 0, 0x4000, 0xC0); // duty 3
    assert_eq!(apu.digital_state().pulse1.duty, 3);
}

#[test]
fn all_four_duty_sequences_trace_exactly() {
    for (duty, sequence) in nes_hardware::PULSE_DUTY_SEQUENCES.iter().enumerate() {
        let mut apu = Apu::new(Region::Ntsc);
        write(&mut apu, 0, 0x4015, 0x01);
        write(&mut apu, 0, 0x4000, ((duty as u8) << 6) | 0x3F);
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00);

        let initial = apu.digital_state().pulse1;
        assert_eq!(initial.duty, duty as u8);
        assert_eq!(initial.output, sequence[0] * 15, "duty {duty} step 0");

        for step in 1..8u64 {
            apu.advance_to(2 + (step - 1) * 18).unwrap();
            let state = apu.digital_state().pulse1;
            assert_eq!(state.duty_step, step as u8, "duty {duty}");
            assert_eq!(
                state.output,
                sequence[step as usize] * 15,
                "duty {duty} step {step}"
            );
        }
    }
}

#[test]
fn envelope_loop_decay_and_constant_modes() {
    let mut constant = Apu::new(Region::Ntsc);
    write(&mut constant, 0, 0x4015, 0x01);
    write(&mut constant, 0, 0x4000, 0x1F); // constant volume 15
    write(&mut constant, 0, 0x4003, 0x00);
    constant.clock_quarter_frame();
    let constant_state = constant.digital_state().pulse1;
    assert!(constant_state.constant_volume);
    assert_eq!(constant_state.envelope_value, 15);

    let mut looped = Apu::new(Region::Ntsc);
    write(&mut looped, 0, 0x4015, 0x01);
    write(&mut looped, 0, 0x4000, 0x20); // halt/envelope loop, V=0
    write(&mut looped, 0, 0x4003, 0x00);
    looped.clock_quarter_frame(); // start consumes this quarter
    for _ in 0..15 {
        looped.clock_quarter_frame();
    }
    assert_eq!(looped.digital_state().pulse1.envelope_decay, 0);
    looped.clock_quarter_frame();
    assert_eq!(
        looped.digital_state().pulse1.envelope_decay,
        15,
        "looped envelope reloads after reaching zero"
    );

    let mut unlooped = Apu::new(Region::Ntsc);
    write(&mut unlooped, 0, 0x4015, 0x01);
    write(&mut unlooped, 0, 0x4000, 0x00); // no loop, V=0
    write(&mut unlooped, 0, 0x4003, 0x00);
    unlooped.clock_quarter_frame();
    for _ in 0..15 {
        unlooped.clock_quarter_frame();
    }
    assert_eq!(unlooped.digital_state().pulse1.envelope_decay, 0);
    unlooped.clock_quarter_frame();
    assert_eq!(
        unlooped.digital_state().pulse1.envelope_decay,
        0,
        "unlooped envelope stays at zero"
    );
}

#[test]
fn length_loads_only_when_enabled_and_disable_clears_it() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4003, 0x00); // disabled: no length load
    assert_eq!(apu.digital_state().pulse1.length_counter, 0);

    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4003, 0x00);
    assert_eq!(apu.digital_state().pulse1.length_counter, 10);

    write(&mut apu, 0, 0x4015, 0x00);
    assert_eq!(apu.digital_state().pulse1.length_counter, 0);
    write(&mut apu, 0, 0x4015, 0x01);
    assert_eq!(
        apu.digital_state().pulse1.length_counter,
        0,
        "re-enabling does not restore the length counter"
    );
    write(&mut apu, 0, 0x4003, 0x00);
    assert_eq!(apu.digital_state().pulse1.length_counter, 10);
}

#[test]
fn triangle_control_sustains_the_linear_reload_flag() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x04);
    write(&mut apu, 0, 0x4008, 0xFF); // control set, reload 127
    write(&mut apu, 0, 0x400B, 0x00);
    apu.clock_quarter_frame();
    let first = apu.digital_state().triangle;
    assert_eq!(first.linear_counter, 127);
    assert!(first.linear_reload_flag);
    apu.clock_quarter_frame();
    let second = apu.digital_state().triangle;
    assert_eq!(second.linear_counter, 127);
    assert!(
        second.linear_reload_flag,
        "control=1 keeps the flag asserted across quarter frames"
    );
}

#[test]
fn sweep_zero_shift_uses_full_period_and_negative_target_does_not_wrap() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4001, 0x88); // enabled, negate, shift 0
    write(&mut apu, 0, 0x4002, 0x00);
    write(&mut apu, 0, 0x4003, 0x01); // timer 0x100
    let state = apu.digital_state().pulse1;
    assert_eq!(state.sweep_target, -1, "S=0 subtracts the full period");
    assert!(!state.sweep_muting, "negative targets clamp, not mute");
    apu.advance_to(2).unwrap();
    assert_eq!(apu.digital_state().pulse1.output, 15);
}

#[test]
fn status_irq_and_dmc_bits_are_zero() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4003, 0x00);
    let status = apu.read_register(0, 0x4015, 0xFF).unwrap();
    assert_eq!(status & 0x20, 0x20, "open-bus bit 5");
    assert_eq!(status & 0xD0, 0x00, "frame/DMC IRQ bits are zero");
}

#[test]
fn non_monotonic_advance_does_not_mutate_state() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4002, 8);
    write(&mut apu, 0, 0x4003, 0x00);
    apu.advance_to(2).unwrap();
    let before = apu.digital_state();

    assert_eq!(
        apu.advance_to(1),
        Err(ApuError::NonMonotonicCycle {
            last_cycle: 2,
            requested_cycle: 1,
        })
    );
    assert_eq!(apu.digital_state(), before);
    assert_eq!(apu.last_cycle(), 2);
}
