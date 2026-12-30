//! Observation-tap tests for raw APU channel DAC levels.

use nes_apu::{Apu, ApuChannelOutputs, RenderingMode, mix_channels};
use nes_hardware::{Region, TRIANGLE_SEQUENCE};

fn write(apu: &mut Apu, cycle: u64, address: u16, value: u8) {
    apu.write_register(cycle, address, value)
        .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
}

#[test]
fn channel_outputs_match_dac_levels_without_mutating_state() {
    let mut apu = Apu::new(Region::Ntsc);
    // Deterministic reset baseline: triangle holds step 0 (15); other channels
    // are silent until configured.
    let baseline = apu.current_channel_outputs();
    assert_eq!(
        baseline,
        ApuChannelOutputs {
            pulse1: 0,
            pulse2: 0,
            triangle: TRIANGLE_SEQUENCE[0],
            noise: 0,
            dmc: 0,
        }
    );
    assert_eq!(baseline.triangle, 15);
    let state_before = apu.digital_state();
    let cycle_before = apu.last_cycle();
    let sample = apu.current_sample();
    assert_eq!(
        sample,
        mix_channels(
            baseline.pulse1,
            baseline.pulse2,
            baseline.triangle,
            baseline.noise,
            baseline.dmc
        )
    );
    assert_eq!(apu.digital_state(), state_before);
    assert_eq!(apu.last_cycle(), cycle_before);
    assert_eq!(apu.current_channel_outputs(), baseline);

    // Pulse 1: duty 2, halt, constant volume 15, timer 8, length index 0.
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4002, 8);
    write(&mut apu, 0, 0x4003, 0x00);
    // DMC direct load is 7-bit; triangle held DAC remains at its reset value.
    write(&mut apu, 0, 0x4011, 100);
    apu.advance_to(2).expect("advance to first APU tick");
    let pulse_high = apu.current_channel_outputs();
    assert_eq!(pulse_high.pulse1, 15);
    assert_eq!(pulse_high.pulse2, 0);
    assert_eq!(pulse_high.triangle, 15);
    assert_eq!(pulse_high.noise, 0);
    assert_eq!(pulse_high.dmc, 100);

    // Every raw tap matches the digital-state channel outputs exactly.
    let state = apu.digital_state();
    assert_eq!(pulse_high.pulse1, state.pulse1.output);
    assert_eq!(pulse_high.pulse2, state.pulse2.output);
    assert_eq!(pulse_high.triangle, state.triangle.output);
    assert_eq!(pulse_high.noise, state.noise.output);
    assert_eq!(pulse_high.dmc, state.dmc.output_level);

    // The getter is pure: repeated reads preserve digital state/cycle and PCM.
    let before = apu.digital_state();
    let before_sample = apu.current_sample();
    let first = apu.current_channel_outputs();
    let second = apu.current_channel_outputs();
    assert_eq!(first, second);
    assert_eq!(apu.digital_state(), before);
    assert_eq!(apu.current_sample(), before_sample);
}

fn configured_apu(mode: RenderingMode, sample_rate: u32) -> Apu {
    let mut apu = Apu::new(Region::Ntsc);
    apu.set_sample_rate(sample_rate);
    apu.set_rendering_mode(mode);
    write(&mut apu, 0, 0x4015, 0x05); // pulse 1 + triangle
    write(&mut apu, 0, 0x4000, 0xBF); // pulse 1 duty 2 constant 15
    write(&mut apu, 0, 0x4002, 8);
    write(&mut apu, 0, 0x4003, 0x00);
    write(&mut apu, 0, 0x4008, 0xFF); // triangle control, linear reload 127
    write(&mut apu, 0, 0x400A, 0x00); // fastest triangle advancement
    write(&mut apu, 0, 0x400B, 0x00);
    write(&mut apu, 0, 0x4011, 64); // DMC held output
    apu.clock_quarter_frame();
    apu
}

#[test]
fn tap_pcm_and_state_match_plain_render_and_report_each_subframe() {
    for (mode, divisor) in [
        (RenderingMode::Trace, 1usize),
        (RenderingMode::BandLimitedBox4, 4usize),
    ] {
        for sample_rate in [44_100u32, 4_000] {
            let frames = 8usize;
            let mut plain = configured_apu(mode, sample_rate);
            let mut tapped = configured_apu(mode, sample_rate);
            let mut plain_pcm = vec![0i16; frames];
            let mut tapped_pcm = vec![0i16; frames];
            let mut observations = Vec::new();

            plain.render_mono_frames(&mut plain_pcm);
            tapped.render_mono_frames_with_tap(&mut tapped_pcm, |outputs| {
                observations.push(outputs);
            });

            assert_eq!(
                tapped_pcm, plain_pcm,
                "{mode:?} sample_rate={sample_rate}: tap changed PCM"
            );
            assert_eq!(
                tapped.digital_state(),
                plain.digital_state(),
                "{mode:?} sample_rate={sample_rate}: tap changed state"
            );
            assert_eq!(tapped.last_cycle(), plain.last_cycle());
            assert_eq!(
                observations.len(),
                frames * divisor,
                "{mode:?} sample_rate={sample_rate}: one observation per subframe"
            );
            for outputs in &observations {
                assert!(outputs.pulse1 <= 15);
                assert!(outputs.pulse2 <= 15);
                assert!(outputs.triangle <= 15);
                assert!(outputs.noise <= 15);
                assert!(outputs.dmc <= 127);
            }
            if mode == RenderingMode::BandLimitedBox4 {
                assert!(
                    observations.windows(2).any(|pair| pair[0] != pair[1]),
                    "Box4 tap must report changing subframe observations"
                );
            }
        }
    }
}
