//! Noise channel and automatic `$4017` frame-counter trace tests.
//!
//! These are documentation-derived deterministic tests, not external emulator
//! or ROM conformance claims.

use nes_apu::{Apu, FrameMode, NoiseLfsrMode};
use nes_hardware::Region;

fn write(apu: &mut Apu, cycle: u64, address: u16, value: u8) {
    apu.write_register(cycle, address, value)
        .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
}

#[test]
fn noise_lfsr_normal_sequence_and_output_gate_trace_exactly() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x08);
    write(&mut apu, 0, 0x400C, 0x3F); // halt, constant volume 15
    write(&mut apu, 0, 0x400E, 0x00); // normal, period 4
    write(&mut apu, 0, 0x400F, 0x00); // length index 0 -> 10

    let initial = apu.digital_state().noise;
    assert_eq!(initial.lfsr, 1);
    assert_eq!(initial.output, 0, "initial LFSR bit 0 is set");

    let expected = [
        0x4000u16, 0x2000, 0x1000, 0x0800, 0x0400, 0x0200, 0x0100, 0x0080, 0x0040, 0x0020, 0x0010,
        0x0008, 0x0004, 0x0002, 0x4001,
    ];
    for (index, expected_lfsr) in expected.iter().enumerate() {
        apu.advance_to(4 * (index as u64 + 1)).unwrap();
        let state = apu.digital_state().noise;
        assert_eq!(state.lfsr, *expected_lfsr, "shift {}", index + 1);
        let expected_output = if expected_lfsr & 1 == 0 { 15 } else { 0 };
        assert_eq!(state.output, expected_output, "shift {}", index + 1);
    }
}

#[test]
fn noise_short_mode_sequence_length_depends_on_lfsr_state() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x08);
    write(&mut apu, 0, 0x400E, 0x80); // short mode, period 4
    apu.advance_to(4 * 93).unwrap();
    let state = apu.digital_state().noise;
    assert_eq!(state.mode, NoiseLfsrMode::Short);
    assert_eq!(
        state.lfsr, 1,
        "reset LFSR returns after 93 short-mode shifts"
    );
}

#[test]
fn noise_length_halt_enable_and_status_bit() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x08);
    write(&mut apu, 0, 0x400C, 0x3F); // halt
    write(&mut apu, 0, 0x400F, 0x00);
    assert_eq!(apu.digital_state().noise.length_counter, 10);
    assert_eq!(apu.read_register(0, 0x4015, 0).unwrap() & 0x08, 0x08);

    apu.clock_half_frame();
    assert_eq!(apu.digital_state().noise.length_counter, 10, "halt set");

    write(&mut apu, 0, 0x400C, 0x1F); // clear halt
    apu.clock_half_frame();
    assert_eq!(apu.digital_state().noise.length_counter, 9);

    write(&mut apu, 0, 0x4015, 0x00);
    assert_eq!(apu.digital_state().noise.length_counter, 0);
    assert_eq!(apu.read_register(0, 0x4015, 0).unwrap() & 0x08, 0);
}

#[test]
fn noise_period_table_selects_region_values() {
    let mut ntsc = Apu::new(Region::Ntsc);
    let mut pal = Apu::new(Region::Pal);
    write(&mut ntsc, 0, 0x400E, 0x0F);
    write(&mut pal, 0, 0x400E, 0x0F);
    assert_eq!(ntsc.digital_state().noise.period_cpu_cycles, 4068);
    assert_eq!(pal.digital_state().noise.period_cpu_cycles, 3778);
}

#[test]
fn frame_counter_event_positions_and_irq_clear() {
    let mut apu = Apu::new(Region::Ntsc);

    apu.advance_to(7_456).unwrap();
    let before = apu.digital_state().frame;
    assert_eq!(before.next_step, 0);
    assert_eq!(before.cycle_in_frame, 7_456);
    assert!(!before.frame_irq);

    apu.advance_to(7_457).unwrap();
    assert_eq!(apu.digital_state().frame.next_step, 1);

    apu.advance_to(14_913).unwrap();
    assert_eq!(apu.digital_state().frame.next_step, 2);
    apu.advance_to(22_371).unwrap();
    assert_eq!(apu.digital_state().frame.next_step, 3);
    apu.advance_to(29_828).unwrap();
    let irq = apu.digital_state().frame;
    assert_eq!(irq.next_step, 4);
    assert!(irq.frame_irq);

    // The 29_828 get-cycle read reports the flag and arms its clear for the
    // next get cycle (29_830); it does not clear immediately.
    let status = apu.read_register(29_828, 0x4015, 0x00).unwrap();
    assert_eq!(status & 0x40, 0x40);
    assert!(
        apu.digital_state().frame.frame_irq,
        "same-cycle assertion read reports but leaves frame IRQ pending"
    );
    let later = apu.read_register(29_829, 0x4015, 0x00).unwrap();
    assert_eq!(later & 0x40, 0x40);
    assert_eq!(
        apu.digital_state().frame.next_step,
        5,
        "read at 29_829 first advances to the 29_829 quarter/half event"
    );
    assert!(
        apu.digital_state().frame.frame_irq,
        "the 29_829 set event and the pending 29_830 clear leave the flag set"
    );

    apu.advance_to(29_830).unwrap();
    let wrapped = apu.digital_state().frame;
    assert_eq!(wrapped.next_step, 0);
    assert_eq!(wrapped.cycle_in_frame, 0);
    assert!(wrapped.frame_irq, "uninhibited wrap sets the flag again");

    // A get-cycle read at the wrap event arms a clear for 29_832.
    let at_wrap = apu.read_register(29_830, 0x4015, 0x00).unwrap();
    assert_eq!(at_wrap & 0x40, 0x40);
    assert!(apu.digital_state().frame.frame_irq);
    apu.advance_to(29_831).unwrap();
    assert!(
        apu.digital_state().frame.frame_irq,
        "odd put cycle does not apply the armed clear"
    );
    apu.advance_to(29_832).unwrap();
    assert!(
        !apu.digital_state().frame.frame_irq,
        "armed read-clear lands on the next get cycle"
    );
}

#[test]
fn pal_frame_counter_uses_pal_offsets() {
    let mut apu = Apu::new(Region::Pal);
    apu.advance_to(8_312).unwrap();
    assert_eq!(apu.digital_state().frame.next_step, 0);
    apu.advance_to(8_313).unwrap();
    assert_eq!(apu.digital_state().frame.next_step, 1);
    apu.advance_to(33_252).unwrap();
    assert!(apu.digital_state().frame.frame_irq);
    apu.advance_to(33_253).unwrap();
    assert!(apu.digital_state().frame.frame_irq);
    apu.advance_to(33_254).unwrap();
    let wrapped = apu.digital_state().frame;
    assert_eq!(wrapped.next_step, 0);
    assert_eq!(wrapped.cycle_in_frame, 0);
    assert!(wrapped.frame_irq);
}

#[test]
fn irq_inhibit_keeps_transient_flag_and_clears_at_wrap() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4017, 0x40); // inhibit, M=0, delayed to cycle 4
    apu.advance_to(4).unwrap();
    assert!(apu.digital_state().frame.irq_inhibit);
    let base = 4;
    apu.advance_to(base + 29_827).unwrap();
    assert!(!apu.digital_state().frame.frame_irq);
    apu.advance_to(base + 29_828).unwrap();
    assert!(
        apu.digital_state().frame.frame_irq,
        "29828 raises the flag even while inhibited"
    );
    apu.advance_to(base + 29_829).unwrap();
    assert!(
        apu.digital_state().frame.frame_irq,
        "29829 raises the flag even while inhibited"
    );
    apu.advance_to(base + 29_830).unwrap();
    assert!(
        !apu.digital_state().frame.frame_irq,
        "29830 wrap clears the flag when inhibited"
    );
    assert_eq!(
        apu.read_register(base + 29_830, 0x4015, 0x00).unwrap() & 0x40,
        0
    );
}

#[test]
fn mode_one_applies_immediate_quarter_and_half_clocks_without_irq() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x04); // enable triangle
    write(&mut apu, 0, 0x4008, 0x05); // control clear, linear reload 5
    write(&mut apu, 0, 0x400B, 0x00); // length index 0, reload flag
    assert_eq!(apu.digital_state().triangle.linear_counter, 0);
    assert_eq!(apu.digital_state().triangle.length_counter, 10);

    write(&mut apu, 0, 0x4017, 0x80); // M=1, no inhibit, delayed to cycle 4
    assert_eq!(apu.digital_state().frame.pending_write_cycle, Some(4));
    apu.advance_to(3).unwrap();
    assert_eq!(apu.digital_state().frame.mode, FrameMode::FourStep);
    assert_eq!(apu.digital_state().triangle.linear_counter, 0);

    apu.advance_to(4).unwrap();
    let after_write = apu.digital_state();
    assert_eq!(after_write.frame.mode, FrameMode::FiveStep);
    assert_eq!(after_write.triangle.linear_counter, 5);
    assert_eq!(after_write.triangle.length_counter, 9);
    assert!(!after_write.triangle.linear_reload_flag);

    apu.advance_to(37_285).unwrap();
    let fifth = apu.digital_state();
    assert_eq!(fifth.frame.next_step, 5);
    assert_eq!(fifth.triangle.linear_counter, 1);
    assert_eq!(fifth.triangle.length_counter, 7);
    assert!(!fifth.frame.frame_irq);

    apu.advance_to(37_286).unwrap();
    let wrapped = apu.digital_state().frame;
    assert_eq!(wrapped.next_step, 0);
    assert_eq!(wrapped.cycle_in_frame, 0);
    assert!(!wrapped.frame_irq);
}

#[test]
fn frame_write_delay_tracks_apu_phase() {
    let mut even = Apu::new(Region::Ntsc);
    write(&mut even, 0, 0x4017, 0x00);
    assert_eq!(even.digital_state().frame.pending_write_cycle, Some(4));

    let mut odd = Apu::new(Region::Ntsc);
    odd.advance_to(1).unwrap();
    write(&mut odd, 1, 0x4017, 0x00);
    assert_eq!(odd.digital_state().frame.pending_write_cycle, Some(4));
}
