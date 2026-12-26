//! Targeted NTSC/PAL integration coverage for base channels, frame events,
//! mixer integration, and documented edges.
//!
//! These are hand-authored, documentation-derived checks against the model;
//! they are not an external ROM/emulator conformance corpus.

use nes_apu::{Apu, FrameMode, NoiseLfsrMode, mix_channels};
use nes_hardware::{
    Region, TRIANGLE_SEQUENCE, cpu_clock_rate, frame_sequence, noise_period_cpu_cycles,
};

fn write(apu: &mut Apu, cycle: u64, address: u16, value: u8) {
    apu.write_register(cycle, address, value)
        .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
}

#[test]
fn pulse_and_triangle_digital_traces_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x05); // pulse 1 and triangle
        write(&mut apu, 0, 0x4000, 0xBF); // duty 2, halt, constant volume 15
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00); // timer 8, length index 0
        write(&mut apu, 0, 0x4008, 0xFF); // triangle control=1, linear reload 127
        write(&mut apu, 0, 0x400A, 0x00);
        write(&mut apu, 0, 0x400B, 0x00); // timer 0, length index 0, reload flag
        apu.clock_quarter_frame();

        apu.advance_to(2).unwrap();
        let two = apu.digital_state();
        assert_eq!(two.pulse1.duty_step, 1, "{region:?}");
        assert_eq!(two.pulse1.output, 15, "{region:?}");
        assert_eq!(two.triangle.sequence_step, 2, "{region:?}");
        assert_eq!(
            two.triangle.output, TRIANGLE_SEQUENCE[2],
            "{region:?} triangle sequence at step 2"
        );

        apu.advance_to(20).unwrap();
        let twenty = apu.digital_state();
        assert_eq!(twenty.pulse1.duty_step, 2, "{region:?}");
        assert_eq!(twenty.pulse1.output, 15, "{region:?}");
        assert_eq!(twenty.triangle.sequence_step, 20, "{region:?}");
        assert_eq!(
            twenty.triangle.output, TRIANGLE_SEQUENCE[20],
            "{region:?} triangle sequence at step 20"
        );
    }
}

#[test]
fn short_noise_31_and_93_sequences_cover_both_regions() {
    fn normal_step(lfsr: u16) -> u16 {
        let feedback = (lfsr ^ (lfsr >> 1)) & 1;
        (lfsr >> 1) | (feedback << 14)
    }
    fn short_step(lfsr: u16) -> u16 {
        let feedback = (lfsr ^ (lfsr >> 6)) & 1;
        (lfsr >> 1) | (feedback << 14)
    }

    let seed = 0x0737u16;
    let mut expected = seed;
    for _ in 0..31 {
        expected = short_step(expected);
    }
    assert_eq!(expected, seed, "documented short recurrence period 31");
    assert_ne!(
        {
            let mut after_30 = seed;
            for _ in 0..30 {
                after_30 = short_step(after_30);
            }
            after_30
        },
        seed
    );

    let mut normal = 1u16;
    let mut normal_steps = 0u32;
    while normal != seed {
        normal = normal_step(normal);
        normal_steps += 1;
        assert!(normal_steps <= 32_767);
    }

    for region in [Region::Ntsc, Region::Pal] {
        let period = u64::from(noise_period_cpu_cycles(region, 2).unwrap());

        // Reset seed in short mode repeats after 93 shifts.
        let mut reset_short = Apu::new(region);
        write(&mut reset_short, 0, 0x4015, 0x08);
        write(&mut reset_short, 0, 0x400C, 0x3F);
        write(&mut reset_short, 0, 0x400E, 0x82); // short, period index 2
        reset_short.advance_to(period * 92).unwrap();
        assert_eq!(reset_short.digital_state().noise.mode, NoiseLfsrMode::Short);
        assert_ne!(
            reset_short.digital_state().noise.lfsr,
            1,
            "{region:?}: reset seed must not repeat at 92 short shifts"
        );
        reset_short.advance_to(period * 93).unwrap();
        assert_eq!(
            reset_short.digital_state().noise.lfsr,
            1,
            "{region:?}: reset seed returns after 93 short shifts"
        );

        // A different entering state produces the 31-step short sequence.
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x08);
        write(&mut apu, 0, 0x400C, 0x3F);
        write(&mut apu, 0, 0x400E, 0x02); // normal, period index 2
        let seed_cycle = period * u64::from(normal_steps);
        apu.advance_to(seed_cycle).unwrap();
        assert_eq!(
            apu.digital_state().noise.lfsr,
            seed,
            "{region:?}: deterministic normal sequence reaches 0x0737"
        );
        write(&mut apu, seed_cycle, 0x400E, 0x82); // short, state preserved
        assert_eq!(apu.digital_state().noise.lfsr, seed);
        apu.advance_to(seed_cycle + period * 30).unwrap();
        assert_ne!(apu.digital_state().noise.lfsr, seed);
        apu.advance_to(seed_cycle + period * 31).unwrap();
        assert_eq!(
            apu.digital_state().noise.lfsr,
            seed,
            "{region:?}: 0x0737 returns after 31 short shifts"
        );
    }
}

#[test]
fn noise_period_selection_covers_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        for index in 0..=15u8 {
            write(&mut apu, 0, 0x400E, index);
            assert_eq!(
                apu.digital_state().noise.period_cpu_cycles,
                noise_period_cpu_cycles(region, index).unwrap(),
                "{region:?} noise index {index}"
            );
        }
    }
}

#[test]
fn frame_event_boundaries_update_half_frame_channels_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x01);
        write(&mut apu, 0, 0x4000, 0x1F); // duty 0, halt clear, constant volume 15
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00); // length index 0 -> 10

        let events = frame_sequence(region, FrameMode::FourStep);
        let mut expected_length = 10u8;
        for (index, event) in events.iter().enumerate() {
            if event.offset > 0 {
                apu.advance_to(event.offset - 1).unwrap();
                let before = apu.digital_state();
                assert_eq!(
                    before.pulse1.length_counter, expected_length,
                    "{region:?} before event at {}",
                    event.offset
                );
                assert_eq!(
                    before.frame.next_step, index,
                    "{region:?} before event at {}",
                    event.offset
                );
            }

            apu.advance_to(event.offset).unwrap();
            if event.half && expected_length > 0 {
                expected_length -= 1;
            }
            let after = apu.digital_state();
            assert_eq!(
                after.pulse1.length_counter, expected_length,
                "{region:?} after event at {}",
                event.offset
            );
            if event.wrap {
                assert_eq!(after.frame.next_step, 0);
                assert_eq!(after.frame.cycle_in_frame, 0);
            } else {
                assert_eq!(after.frame.next_step, index + 1);
            }
            if event.irq {
                assert!(
                    after.frame.frame_irq,
                    "{region:?} IRQ at event {}",
                    event.offset
                );
            }
        }
        let half_events = events.iter().filter(|event| event.half).count();
        assert_eq!(expected_length, 10 - half_events as u8);
        assert_eq!(expected_length, 8);
    }
}

#[test]
fn mode_one_delayed_write_immediate_clocks_and_no_irq_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x04);
        write(&mut apu, 0, 0x4008, 0x05);
        write(&mut apu, 0, 0x400B, 0x00);
        assert_eq!(apu.digital_state().triangle.linear_counter, 0);

        write(&mut apu, 0, 0x4017, 0x80); // M=1, delayed to cycle 4
        assert_eq!(apu.digital_state().frame.pending_write_cycle, Some(4));
        apu.advance_to(3).unwrap();
        assert_eq!(apu.digital_state().frame.mode, FrameMode::FourStep);
        assert_eq!(apu.digital_state().triangle.linear_counter, 0);

        apu.advance_to(4).unwrap();
        let applied = apu.digital_state();
        assert_eq!(applied.frame.mode, FrameMode::FiveStep);
        assert_eq!(
            applied.triangle.linear_counter, 5,
            "immediate quarter clock"
        );
        assert_eq!(applied.triangle.length_counter, 9, "immediate half clock");
        assert!(!applied.triangle.linear_reload_flag);

        let events = frame_sequence(region, FrameMode::FiveStep);
        let wrap = events.last().expect("five-step wrap event").offset;
        apu.advance_to(4 + wrap).unwrap();
        let wrapped = apu.digital_state().frame;
        assert_eq!(wrapped.next_step, 0, "{region:?}");
        assert_eq!(wrapped.cycle_in_frame, 0, "{region:?}");
        assert!(!wrapped.frame_irq, "{region:?}: M=1 never asserts IRQ");
    }
}

#[test]
fn frame_irq_same_cycle_read_race_covers_both_assertions_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let irq_offsets: Vec<u64> = frame_sequence(region, FrameMode::FourStep)
            .iter()
            .filter(|event| event.irq)
            .map(|event| event.offset)
            .collect();
        assert_eq!(
            irq_offsets,
            match region {
                Region::Ntsc => vec![29_828, 29_830],
                Region::Pal => vec![33_252, 33_254],
            },
            "{region:?} documented IRQ assertion boundaries"
        );

        let first = irq_offsets[0];
        let mut apu = Apu::new(region);
        apu.advance_to(first - 1).unwrap();
        assert_eq!(
            apu.read_register(first - 1, 0x4015, 0).unwrap() & 0x40,
            0,
            "{region:?}: IRQ not yet asserted before the boundary"
        );
        assert!(!apu.digital_state().frame.frame_irq);
        apu.advance_to(first).unwrap();
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: assertion at cycle {first}"
        );
        // Right-edge ordering: the event at `first` is applied before the read,
        // the read reports it set, and the same-cycle read leaves it pending.
        assert_eq!(
            apu.read_register(first, 0x4015, 0).unwrap() & 0x40,
            0x40,
            "{region:?}: same-cycle read reports frame IRQ"
        );
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: same-cycle read leaves frame IRQ pending"
        );
        assert_eq!(apu.read_register(first, 0x4015, 0).unwrap() & 0x40, 0x40);
        assert!(apu.digital_state().frame.frame_irq);
        assert_eq!(
            apu.read_register(first + 1, 0x4015, 0).unwrap() & 0x40,
            0x40,
            "{region:?}: later read still reports the pending IRQ"
        );
        assert!(
            !apu.digital_state().frame.frame_irq,
            "{region:?}: ordinary later-cycle read clears frame IRQ"
        );
        assert_eq!(apu.read_register(first + 1, 0x4015, 0).unwrap() & 0x40, 0);

        let second = irq_offsets[1];
        let mut apu = Apu::new(region);
        apu.advance_to(second - 2).unwrap(); // crosses the first assertion
        assert!(apu.digital_state().frame.frame_irq);
        assert_eq!(
            apu.read_register(second - 1, 0x4015, 0).unwrap() & 0x40,
            0x40
        );
        assert!(
            !apu.digital_state().frame.frame_irq,
            "{region:?}: later read clears the first assertion"
        );
        assert_eq!(apu.read_register(second - 1, 0x4015, 0).unwrap() & 0x40, 0);
        apu.advance_to(second).unwrap();
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: second assertion at cycle {second}"
        );
        assert_eq!(apu.read_register(second, 0x4015, 0).unwrap() & 0x40, 0x40);
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: same-cycle second-assertion read leaves it pending"
        );
        assert_eq!(
            apu.read_register(second + 1, 0x4015, 0).unwrap() & 0x40,
            0x40
        );
        assert!(!apu.digital_state().frame.frame_irq);
        assert_eq!(apu.read_register(second + 1, 0x4015, 0).unwrap() & 0x40, 0);
    }
}

#[test]
fn mixer_current_sample_matches_channel_outputs_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x1F); // all five channels enabled
        write(&mut apu, 0, 0x4011, 90); // DMC direct level

        write(&mut apu, 0, 0x4000, 0xBF);
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00);
        write(&mut apu, 0, 0x4004, 0xBF);
        write(&mut apu, 0, 0x4006, 8);
        write(&mut apu, 0, 0x4007, 0x00);
        write(&mut apu, 0, 0x4008, 0xFF);
        write(&mut apu, 0, 0x400A, 0x00);
        write(&mut apu, 0, 0x400B, 0x00);
        write(&mut apu, 0, 0x400C, 0x3F);
        write(&mut apu, 0, 0x400E, 0x00);
        write(&mut apu, 0, 0x400F, 0x00);
        apu.clock_quarter_frame();

        apu.advance_to(4).unwrap();
        let state = apu.digital_state();
        assert!(state.pulse1.output > 0, "{region:?}");
        assert!(state.pulse2.output > 0, "{region:?}");
        assert!(state.triangle.output > 0, "{region:?}");
        assert!(state.noise.output > 0, "{region:?}");
        assert_eq!(state.dmc.output_level, 90, "{region:?}");
        let expected = mix_channels(
            state.pulse1.output,
            state.pulse2.output,
            state.triangle.output,
            state.noise.output,
            state.dmc.output_level,
        );
        assert!(expected > 0, "{region:?}");
        assert_eq!(apu.current_sample(), expected, "{region:?}");
    }
}

#[test]
fn pal_rational_sample_phase_covers_expected_cpu_cycles() {
    let mut apu = Apu::new(Region::Pal);
    let mut samples = vec![0i16; 44_100];
    apu.render_mono_frames(&mut samples);
    let rate = cpu_clock_rate(Region::Pal);
    let expected = rate.numerator_hz() / u64::from(rate.denominator());
    assert!(
        apu.last_cycle().abs_diff(expected) <= 64,
        "PAL last cycle {} expected around {expected}",
        apu.last_cycle()
    );
}
