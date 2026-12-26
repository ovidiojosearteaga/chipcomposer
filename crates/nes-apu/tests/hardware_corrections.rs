//! Focused regressions for the owner-approved Milestone 2 Criterion 2
//! hardware corrections (C2-D2 / C2-D3).
//!
//! Evidence boundaries:
//! - Frame IRQ transient flag while inhibited and `$4015` read-clear get/put
//!   races: AccuracyCoin commit `725a87f0` frame-counter tests 6–7/E–M on
//!   NTSC RP2A03G, with pinned rsemu/MesenCE agreement. PAL offsets use the
//!   analogous PAL frame table.
//! - Triangle timer progression while gated and deterministic reset phase/DAC:
//!   NESdev APU Triangle/Glossary and rsemu/MesenCE agreement; the reset
//!   selection (step 0, DAC 15) is a deterministic model, not physical power-on
//!   proof (C2-D3).
//! - Noise `$400E` countdown preservation: NESdev APU Glossary divider rule and
//!   rsemu/MesenCE agreement.
//! - Sweep low-timer update muting: NESdev APU Pulse sweep operation.
//!
//! Retained uncertainty (C2-D3): CPU/APU power-on get-put alignment is random
//! on hardware; this model fixes even=get / odd=put (phase 0). `$4017` mode and
//! inhibit changes apply at the existing delayed effective cycle, and frame
//! clocks are applied after channel timers have advanced to the same cycle.
//! Those ordering choices remain declared policies pending direct hardware
//! evidence.

use nes_apu::{Apu, ApuDigitalState, FrameMode, NoiseLfsrMode};
use nes_hardware::{Region, TRIANGLE_SEQUENCE, noise_period_cpu_cycles};

fn write(apu: &mut Apu, cycle: u64, address: u16, value: u8) {
    apu.write_register(cycle, address, value)
        .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
}

fn first_four_step_irq(region: Region) -> u64 {
    match region {
        Region::Ntsc => 29_828,
        Region::Pal => 33_252,
    }
}

fn quiet_flag_set_cycle(region: Region) -> u64 {
    match region {
        Region::Ntsc => 30_000,
        Region::Pal => 34_000,
    }
}

const PARTITIONS: [&[u64]; 3] = [
    // One jump past the target window.
    &[1_000_000],
    // One CPU cycle at a time.
    &[1],
    // Irregular chunk sizes crossing the read-clear window.
    &[1, 7, 2, 13, 3, 64, 5],
];

fn apu_with_audio(region: Region) -> Apu {
    let mut apu = Apu::new(region);
    write(&mut apu, 0, 0x4015, 0x05); // pulse 1 + triangle
    write(&mut apu, 0, 0x4000, 0xBF); // pulse 1: duty 2, halt, constant 15
    write(&mut apu, 0, 0x4002, 0x08);
    write(&mut apu, 0, 0x4003, 0x00);
    write(&mut apu, 0, 0x4008, 0xFF); // triangle control, linear reload 127
    write(&mut apu, 0, 0x400A, 0x00);
    write(&mut apu, 0, 0x400B, 0x00);
    apu
}

fn advance_in_chunks(apu: &mut Apu, start: u64, end: u64, chunks: &[u64]) {
    assert_eq!(apu.last_cycle(), start);
    assert!(!chunks.is_empty());
    let mut cycle = start;
    let mut index = 0usize;
    while cycle < end {
        let step = chunks[index % chunks.len()].max(1);
        let next = cycle.saturating_add(step).min(end);
        apu.advance_to(next)
            .unwrap_or_else(|error| panic!("advance to {next} from {cycle}: {error}"));
        cycle = next;
        index += 1;
    }
    assert_eq!(cycle, end);
    assert_eq!(apu.last_cycle(), end);
}

fn settled_snapshot(
    apu: &Apu,
    start: u64,
    end: u64,
    chunks: &[u64],
) -> (ApuDigitalState, Vec<i16>) {
    let mut clone = apu.clone();
    advance_in_chunks(&mut clone, start, end, chunks);
    let state = clone.digital_state();
    let mut pcm = vec![0i16; 64];
    clone.render_mono_frames(&mut pcm);
    (state, pcm)
}

#[test]
fn frame_inhibit_transient_flag_offsets_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let offsets = match region {
            Region::Ntsc => [29_827u64, 29_828, 29_829, 29_830],
            Region::Pal => [33_251, 33_252, 33_253, 33_254],
        };
        let expected = [false, true, true, false];

        for (offset, expected_flag) in offsets.into_iter().zip(expected) {
            let mut apu = Apu::new(region);
            write(&mut apu, 0, 0x4017, 0x40); // inhibit, M=0; delay 4 at cycle 0
            apu.advance_to(4).unwrap();
            assert!(apu.digital_state().frame.irq_inhibit, "{region:?}");
            apu.advance_to(4 + offset).unwrap();
            assert_eq!(
                apu.digital_state().frame.frame_irq,
                expected_flag,
                "{region:?}: frame IRQ flag at reset+{offset} while inhibited"
            );
            let status = apu.read_register(4 + offset, 0x4015, 0).unwrap();
            assert_eq!(
                status & 0x40 != 0,
                expected_flag,
                "{region:?}: $4015 bit 6 at reset+{offset} while inhibited"
            );
        }
    }
}

#[test]
fn frame_uninhibited_flag_set_offsets_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let offsets = match region {
            Region::Ntsc => [29_827u64, 29_828, 29_829, 29_830],
            Region::Pal => [33_251, 33_252, 33_253, 33_254],
        };
        let expected = [false, true, true, true];

        for (offset, expected_flag) in offsets.into_iter().zip(expected) {
            let mut apu = Apu::new(region);
            apu.advance_to(offset).unwrap();
            assert_eq!(
                apu.digital_state().frame.frame_irq,
                expected_flag,
                "{region:?}: frame IRQ flag at reset+{offset} uninhibited"
            );
            let status = apu.read_register(offset, 0x4015, 0).unwrap();
            assert_eq!(
                status & 0x40 != 0,
                expected_flag,
                "{region:?}: $4015 bit 6 at reset+{offset} uninhibited"
            );
        }
    }
}

fn apu_with_quiet_flag(region: Region) -> Apu {
    let mut apu = Apu::new(region);
    apu.advance_to(quiet_flag_set_cycle(region)).unwrap();
    assert!(apu.digital_state().frame.frame_irq);
    apu
}

#[test]
fn frame_read_clear_get_put_race_and_jump_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let quiet = quiet_flag_set_cycle(region);
        assert_eq!(quiet % 2, 0, "test quiet cycle is a get cycle");

        // Get-cycle read: reports set, arms clear for the next get (+2).
        let mut get_read = apu_with_quiet_flag(region);
        let status = get_read.read_register(quiet, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0x40, "{region:?}");
        assert!(
            get_read.digital_state().frame.frame_irq,
            "{region:?}: get-cycle read does not clear immediately"
        );
        get_read.advance_to(quiet + 1).unwrap();
        assert!(
            get_read.digital_state().frame.frame_irq,
            "{region:?}: put cycle after get read does not clear"
        );
        let second = get_read.read_register(quiet + 1, 0x4015, 0).unwrap();
        assert_eq!(
            second & 0x40,
            0x40,
            "{region:?}: double read (get then put) still sees set"
        );
        get_read.advance_to(quiet + 2).unwrap();
        assert!(
            !get_read.digital_state().frame.frame_irq,
            "{region:?}: armed clear lands on the next get cycle"
        );
        let cleared = get_read.read_register(quiet + 2, 0x4015, 0).unwrap();
        assert_eq!(cleared & 0x40, 0, "{region:?}");

        // Put-cycle read: reports set, arms clear for the following get (+1).
        let mut put_read = apu_with_quiet_flag(region);
        let status = put_read.read_register(quiet + 1, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0x40, "{region:?}");
        assert!(
            put_read.digital_state().frame.frame_irq,
            "{region:?}: put-cycle read does not clear immediately"
        );
        put_read.advance_to(quiet + 2).unwrap();
        assert!(
            !put_read.digital_state().frame.frame_irq,
            "{region:?}: put-cycle read clear lands on following get"
        );

        // A jump over the scheduled clear cycle still applies it chronologically.
        let mut jumped = apu_with_quiet_flag(region);
        let status = jumped.read_register(quiet, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0x40, "{region:?}");
        jumped.advance_to(quiet + 1_000).unwrap();
        assert!(
            !jumped.digital_state().frame.frame_irq,
            "{region:?}: jumped advance still applies the armed clear"
        );
    }
}

#[test]
fn frame_read_clear_set_event_wins_on_same_get_cycle_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let first = first_four_step_irq(region);
        let mut apu = Apu::new(region);
        apu.advance_to(first - 1).unwrap();
        assert!(!apu.digital_state().frame.frame_irq);
        let before = apu.read_register(first - 1, 0x4015, 0).unwrap();
        assert_eq!(before & 0x40, 0, "{region:?}");
        // The put-cycle read at first - 1 armed a clear for the first get
        // cycle, where the frame-counter set event wins.
        apu.advance_to(first).unwrap();
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: frame set event wins over the armed clear on the same get cycle"
        );
        let at_first = apu.read_register(first, 0x4015, 0).unwrap();
        assert_eq!(at_first & 0x40, 0x40, "{region:?}");
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: same-cycle assertion read leaves the flag pending"
        );

        // The read at first (a get cycle) armed a clear for first + 2; the
        // next assertion event at first + 1 sets the flag again first.
        apu.advance_to(first + 1).unwrap();
        assert!(apu.digital_state().frame.frame_irq, "{region:?}");
        apu.advance_to(first + 2).unwrap();
        assert!(
            apu.digital_state().frame.frame_irq,
            "{region:?}: uninhibited wrap event sets the flag again on the clear cycle"
        );
    }
}

#[test]
fn triangle_reset_is_phase_zero_and_held_dac_15_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let apu = Apu::new(region);
        let triangle = apu.digital_state().triangle;
        assert_eq!(triangle.sequence_step, 0, "{region:?}");
        assert_eq!(triangle.output, TRIANGLE_SEQUENCE[0], "{region:?}");
        assert_eq!(triangle.output, 15, "{region:?}");
        assert!(!triangle.sequence_active, "{region:?}");
    }
}

#[test]
fn triangle_timer_runs_while_gated_and_preserves_phase_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x04); // enable triangle
        write(&mut apu, 0, 0x4008, 0x01); // control clear, linear reload 1
        write(&mut apu, 0, 0x400A, 0x03); // timer low 3 -> period 3
        write(&mut apu, 0, 0x400B, 0x00); // timer high 0, length 10, reload flag
        let initial = apu.digital_state().triangle;
        assert!(!initial.sequence_active, "{region:?}");
        assert_eq!(initial.sequence_step, 0, "{region:?}");
        assert_eq!(initial.output, 15, "{region:?}");

        // Five CPU cycles of a period-3 timer while gated: expiry at cycle 1
        // reloads 3, counts down, and expires again at cycle 5 -> counter 3.
        apu.advance_to(5).unwrap();
        let gated = apu.digital_state().triangle;
        assert!(!gated.sequence_active, "{region:?}");
        assert_eq!(gated.sequence_step, 0, "{region:?}: gated phase held");
        assert_eq!(gated.output, 15, "{region:?}: gated DAC held");
        assert_eq!(
            gated.timer_counter, 3,
            "{region:?}: timer divider advanced while gated"
        );

        // Activating the sequencer does not reset the divider phase: the next
        // expiry is four CPU cycles later, at cycle 9.
        apu.clock_quarter_frame();
        assert!(apu.digital_state().triangle.sequence_active, "{region:?}");
        apu.advance_to(6).unwrap();
        assert_eq!(apu.digital_state().triangle.timer_counter, 2, "{region:?}");
        assert_eq!(apu.digital_state().triangle.sequence_step, 0, "{region:?}");
        apu.advance_to(8).unwrap();
        assert_eq!(apu.digital_state().triangle.timer_counter, 0, "{region:?}");
        assert_eq!(apu.digital_state().triangle.sequence_step, 0, "{region:?}");
        apu.advance_to(9).unwrap();
        let resumed = apu.digital_state().triangle;
        assert_eq!(resumed.sequence_step, 1, "{region:?}");
        assert_eq!(resumed.output, TRIANGLE_SEQUENCE[1], "{region:?}");
        assert_eq!(resumed.timer_counter, 3, "{region:?}");
    }
}

#[test]
fn triangle_held_dac_survives_gating_and_resumes_its_phase_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x04);
        write(&mut apu, 0, 0x4008, 0xFF); // control 1, linear reload 127
        write(&mut apu, 0, 0x400A, 0x03); // period 3
        write(&mut apu, 0, 0x400B, 0x00); // length 10, reload flag
        apu.clock_quarter_frame();
        assert!(apu.digital_state().triangle.sequence_active, "{region:?}");

        apu.advance_to(3).unwrap();
        let active = apu.digital_state().triangle;
        assert_eq!(active.sequence_step, 1, "{region:?}");
        assert_eq!(active.output, TRIANGLE_SEQUENCE[1], "{region:?}");
        assert_eq!(active.timer_counter, 1, "{region:?}");

        // Disable length while the timer keeps running; phase and DAC hold.
        write(&mut apu, 3, 0x4015, 0x00);
        let gated = apu.digital_state().triangle;
        assert_eq!(gated.length_counter, 0, "{region:?}");
        assert_eq!(gated.sequence_step, 1, "{region:?}");
        assert_eq!(gated.output, TRIANGLE_SEQUENCE[1], "{region:?}");
        apu.advance_to(6).unwrap();
        let held = apu.digital_state().triangle;
        assert_eq!(held.sequence_step, 1, "{region:?}: held phase while gated");
        assert_eq!(
            held.output, TRIANGLE_SEQUENCE[1],
            "{region:?}: held DAC while gated"
        );
        assert_eq!(
            held.timer_counter, 2,
            "{region:?}: timer kept advancing while gated"
        );

        // Re-enable and reload length at cycle 6; phase resumes at the next
        // timer expiry (cycle 9), not immediately.
        write(&mut apu, 6, 0x4015, 0x04);
        write(&mut apu, 6, 0x400B, 0x00);
        assert!(apu.digital_state().triangle.sequence_active, "{region:?}");
        apu.advance_to(8).unwrap();
        assert_eq!(apu.digital_state().triangle.sequence_step, 1, "{region:?}");
        assert_eq!(apu.digital_state().triangle.timer_counter, 0, "{region:?}");
        apu.advance_to(9).unwrap();
        let resumed = apu.digital_state().triangle;
        assert_eq!(resumed.sequence_step, 2, "{region:?}");
        assert_eq!(resumed.output, TRIANGLE_SEQUENCE[2], "{region:?}");
        assert_eq!(resumed.timer_counter, 3, "{region:?}");
    }
}

#[test]
fn mode_one_immediate_clocks_keep_frame_clocks_after_timers_policy() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x04);
        write(&mut apu, 0, 0x4008, 0x7F); // control clear, reload 127
        write(&mut apu, 0, 0x400A, 0x00); // period 0
        write(&mut apu, 0, 0x400B, 0x00); // length 10, reload flag
        write(&mut apu, 0, 0x4017, 0x80); // M=1, delayed to cycle 4
        assert_eq!(apu.digital_state().frame.pending_write_cycle, Some(4));
        apu.advance_to(3).unwrap();
        assert_eq!(apu.digital_state().frame.mode, FrameMode::FourStep);
        assert!(!apu.digital_state().triangle.sequence_active);

        apu.advance_to(4).unwrap();
        let applied = apu.digital_state();
        assert_eq!(applied.frame.mode, FrameMode::FiveStep, "{region:?}");
        assert!(
            applied.triangle.sequence_active,
            "{region:?}: immediate quarter clock loads linear counter"
        );
        assert_eq!(applied.triangle.length_counter, 9, "{region:?}");
        // Retained C2-D3 ordering policy: timers advance through cycle 4
        // before the frame clocks are applied, so the immediate activation
        // does not also advance triangle phase on that same cycle.
        assert_eq!(
            applied.triangle.sequence_step, 0,
            "{region:?}: cycle-4 timer tick occurred while still gated"
        );
        assert_eq!(applied.triangle.output, 15, "{region:?}");
        assert!(!applied.frame.frame_irq, "{region:?}");

        apu.advance_to(5).unwrap();
        let next = apu.digital_state();
        assert_eq!(next.triangle.sequence_step, 1, "{region:?}");
        assert_eq!(next.triangle.output, TRIANGLE_SEQUENCE[1], "{region:?}");
        assert!(!next.frame.frame_irq, "{region:?}");
    }
}

#[test]
fn noise_400e_mid_countdown_preserves_timer_and_next_reload_uses_new_period() {
    for region in [Region::Ntsc, Region::Pal] {
        let new_period = u64::from(noise_period_cpu_cycles(region, 0x0F).unwrap());
        assert_eq!(new_period, if region == Region::Ntsc { 4068 } else { 3778 });

        let mut apu = Apu::new(region);
        write(&mut apu, 0, 0x4015, 0x08); // enable noise
        write(&mut apu, 0, 0x400C, 0x3F); // halt, constant volume 15
        write(&mut apu, 0, 0x400E, 0x00); // normal, period 4
        write(&mut apu, 0, 0x400F, 0x00); // length 10

        apu.advance_to(6).unwrap();
        let before = apu.digital_state().noise;
        assert_eq!(
            before.timer_counter, 2,
            "{region:?}: first period-4 expiry at cycle 4 leaves countdown 2 at cycle 6"
        );
        let lfsr_after_one_shift = before.lfsr;
        assert_ne!(lfsr_after_one_shift, 1, "{region:?}");

        // Change to period index 0x0F mid-countdown; the counter stays at 2.
        write(&mut apu, 6, 0x400E, 0x0F);
        let after_write = apu.digital_state().noise;
        assert_eq!(after_write.period_index, 0x0F, "{region:?}");
        assert_eq!(
            after_write.period_cpu_cycles, new_period as u16,
            "{region:?}"
        );
        assert_eq!(
            after_write.timer_counter, 2,
            "{region:?}: $400E preserves the current countdown"
        );
        assert_eq!(after_write.lfsr, lfsr_after_one_shift, "{region:?}");

        apu.advance_to(7).unwrap();
        assert_eq!(apu.digital_state().noise.timer_counter, 1, "{region:?}");
        assert_eq!(
            apu.digital_state().noise.lfsr,
            lfsr_after_one_shift,
            "{region:?}"
        );
        apu.advance_to(8).unwrap();
        let expired = apu.digital_state().noise;
        assert_eq!(
            expired.timer_counter, new_period as u16,
            "{region:?}: next expiry reloads using the new period"
        );
        assert_ne!(
            expired.lfsr, lfsr_after_one_shift,
            "{region:?}: expiry shifted the LFSR"
        );

        // Verify the new period spacing after that expiry.
        let second_expiry = 8 + new_period;
        apu.advance_to(second_expiry - 1).unwrap();
        assert_eq!(apu.digital_state().noise.lfsr, expired.lfsr, "{region:?}");
        assert_eq!(apu.digital_state().noise.timer_counter, 1, "{region:?}");
        apu.advance_to(second_expiry).unwrap();
        assert_ne!(
            apu.digital_state().noise.lfsr,
            expired.lfsr,
            "{region:?}: next shift at new-period spacing"
        );
        assert_eq!(
            apu.digital_state().noise.timer_counter,
            new_period as u16,
            "{region:?}"
        );

        // Mode+period write mid-countdown also preserves the remaining count.
        let write_cycle = second_expiry + 10;
        apu.advance_to(write_cycle).unwrap();
        let remaining = apu.digital_state().noise.timer_counter;
        assert_eq!(remaining, (new_period - 10) as u16, "{region:?}");
        write(&mut apu, write_cycle, 0x400E, 0x85); // short, period index 5
        let switched = apu.digital_state().noise;
        assert_eq!(switched.mode, NoiseLfsrMode::Short, "{region:?}");
        assert_eq!(
            switched.period_cpu_cycles,
            noise_period_cpu_cycles(region, 5).unwrap(),
            "{region:?}"
        );
        assert_eq!(
            switched.timer_counter, remaining,
            "{region:?}: mode/period write preserves countdown"
        );
    }
}

#[test]
fn pulse_sweep_skips_update_when_low_timer_or_overflow_muted() {
    // t < 8: target (4 + 2 = 6) does not overflow, but the channel is muted by
    // the low timer, so the half-frame update must be skipped.
    let mut low = Apu::new(Region::Ntsc);
    write(&mut low, 0, 0x4015, 0x01);
    write(&mut low, 0, 0x4000, 0xBF); // duty 2, halt, constant volume 15
    write(&mut low, 0, 0x4001, 0x81); // enabled, P=0, non-negate, shift 1
    write(&mut low, 0, 0x4002, 0x04); // timer low 4
    write(&mut low, 0, 0x4003, 0x00); // timer 4, length 10
    let initial = low.digital_state().pulse1;
    assert_eq!(initial.timer_period, 4);
    assert_eq!(initial.sweep_target, 6);
    assert!(!initial.sweep_muting, "target overflow mute is not set");
    assert_eq!(initial.output, 0, "low timer silences output");
    low.clock_half_frame();
    let skipped = low.digital_state().pulse1;
    assert_eq!(
        skipped.timer_period, 4,
        "t<8 mutes and skips the sweep period update"
    );
    assert_eq!(skipped.output, 0);

    // Audible timer t=8: a half-frame clock applies the target (8 + 4 = 12).
    write(&mut low, 0, 0x4002, 0x08);
    write(&mut low, 0, 0x4003, 0x00);
    assert_eq!(low.digital_state().pulse1.timer_period, 8);
    low.clock_half_frame();
    let updated = low.digital_state().pulse1;
    assert_eq!(updated.timer_period, 12);
    assert_eq!(updated.sweep_target, 18);
    assert!(!updated.sweep_muting);

    // Target overflow over $7FF still mutes output and skips the update.
    let mut overflow = Apu::new(Region::Ntsc);
    write(&mut overflow, 0, 0x4015, 0x01);
    write(&mut overflow, 0, 0x4000, 0xBF);
    write(&mut overflow, 0, 0x4001, 0x81);
    write(&mut overflow, 0, 0x4002, 0x00);
    write(&mut overflow, 0, 0x4003, 0x06); // timer 0x600
    let muted = overflow.digital_state().pulse1;
    assert_eq!(muted.timer_period, 0x0600);
    assert_eq!(muted.sweep_target, 0x0900);
    assert!(muted.sweep_muting);
    assert_eq!(muted.output, 0);
    overflow.clock_half_frame();
    let still_muted = overflow.digital_state().pulse1;
    assert_eq!(
        still_muted.timer_period, 0x0600,
        "overflow-muted update is skipped"
    );
    assert!(still_muted.sweep_muting);
    assert_eq!(still_muted.output, 0);
}

#[test]
fn frame_read_clear_advance_partition_and_jump_invariance_cover_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let quiet = quiet_flag_set_cycle(region);

        // 1. Quiet-cycle get read arms the clear at read + 2. Verify the exact
        // clear cycle, then verify final digital state and PCM are invariant
        // across one-jump, one-cycle, and irregular advance partitions.
        let mut staged = apu_with_audio(region);
        staged.advance_to(quiet).unwrap();
        let status = staged.read_register(quiet, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0x40, "{region:?}");
        assert!(staged.digital_state().frame.frame_irq, "{region:?}");

        for chunks in PARTITIONS {
            let mut before = staged.clone();
            advance_in_chunks(&mut before, quiet, quiet + 1, chunks);
            assert!(
                before.digital_state().frame.frame_irq,
                "{region:?}: armed clear must not land before the get cycle ({chunks:?})"
            );
            let mut at = staged.clone();
            advance_in_chunks(&mut at, quiet, quiet + 2, chunks);
            assert!(
                !at.digital_state().frame.frame_irq,
                "{region:?}: armed clear must land on the next get cycle ({chunks:?})"
            );
        }

        let baseline = settled_snapshot(&staged, quiet, quiet + 128, PARTITIONS[0]);
        assert!(
            baseline.1.iter().any(|sample| *sample != 0),
            "{region:?}: audio baseline should not be silent"
        );
        for chunks in PARTITIONS {
            let snapshot = settled_snapshot(&staged, quiet, quiet + 128, chunks);
            assert_eq!(
                snapshot.0, baseline.0,
                "{region:?}: digital state must be partition invariant ({chunks:?})"
            );
            assert_eq!(
                snapshot.1, baseline.1,
                "{region:?}: PCM must be partition invariant ({chunks:?})"
            );
        }

        // 2. A put-cycle read immediately before the first four-step IRQ
        // event arms a clear for that event's get cycle. The set event wins;
        // the flag must be set on that exact cycle under every partition.
        let first = first_four_step_irq(region);
        let mut staged = apu_with_audio(region);
        staged.advance_to(first - 1).unwrap();
        let status = staged.read_register(first - 1, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0, "{region:?}");
        assert!(!staged.digital_state().frame.frame_irq, "{region:?}");

        for chunks in PARTITIONS {
            let mut at = staged.clone();
            advance_in_chunks(&mut at, first - 1, first, chunks);
            assert!(
                at.digital_state().frame.frame_irq,
                "{region:?}: set event at {first} must win over the armed clear ({chunks:?})"
            );
        }

        let baseline = settled_snapshot(&staged, first - 1, first + 128, PARTITIONS[0]);
        for chunks in PARTITIONS {
            let snapshot = settled_snapshot(&staged, first - 1, first + 128, chunks);
            assert_eq!(
                snapshot.0, baseline.0,
                "{region:?}: set-wins digital state must be partition invariant ({chunks:?})"
            );
            assert_eq!(
                snapshot.1, baseline.1,
                "{region:?}: set-wins PCM must be partition invariant ({chunks:?})"
            );
        }

        // 3. Armed clear and a pending delayed `$4017` write whose effective
        // cycle lands on the same get cycle: partition choice must not change
        // the clear/write interaction or the resulting state/PCM.
        let mut staged = apu_with_audio(region);
        let write_cycle = quiet - 1; // odd put cycle -> 3-cycle delay -> quiet + 2
        staged.advance_to(write_cycle).unwrap();
        write(&mut staged, write_cycle, 0x4017, 0x00);
        assert_eq!(
            staged.digital_state().frame.pending_write_cycle,
            Some(quiet + 2),
            "{region:?}"
        );
        let status = staged.read_register(quiet, 0x4015, 0).unwrap();
        assert_eq!(status & 0x40, 0x40, "{region:?}");

        for chunks in PARTITIONS {
            let mut at = staged.clone();
            advance_in_chunks(&mut at, quiet, quiet + 2, chunks);
            let frame = at.digital_state().frame;
            assert!(
                !frame.frame_irq,
                "{region:?}: armed clear applies with coincident pending write ({chunks:?})"
            );
            assert_eq!(frame.pending_write_cycle, None, "{region:?}");
            assert_eq!(frame.mode, FrameMode::FourStep, "{region:?}");
            assert_eq!(frame.cycle_in_frame, 0, "{region:?}");
        }

        let baseline = settled_snapshot(&staged, quiet, quiet + 128, PARTITIONS[0]);
        for chunks in PARTITIONS {
            let snapshot = settled_snapshot(&staged, quiet, quiet + 128, chunks);
            assert_eq!(
                snapshot.0, baseline.0,
                "{region:?}: pending-write digital state must be partition invariant ({chunks:?})"
            );
            assert_eq!(
                snapshot.1, baseline.1,
                "{region:?}: pending-write PCM must be partition invariant ({chunks:?})"
            );
        }
    }
}
