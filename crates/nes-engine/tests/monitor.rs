//! Runtime monitoring observation-path tests for `TimelineContext`.

use nes_domain::InstrumentId;
use nes_engine::{
    ChannelLevels, CommandQueue, EngineContext, NullCommandSource, PreviewNoteCommand,
    PreviewRegisterWrite, PreviewStopCommand, PreviewWrites, RenderingMode, SeekPolicy, Timeline,
    TimelineContext, TransportCommand,
};
use nes_hardware::{Channel, Region};

fn pulse_timeline() -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x01); // pulse 1 only
    builder.write(0, 0x4000, 0xBF); // duty 2, halt, constant volume 15
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0x00);
    builder.build().expect("pulse timeline builds")
}

fn full_timeline() -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x1D); // pulse1, triangle, noise, DMC
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0x00);
    builder.write(0, 0x4008, 0xFF);
    builder.write(0, 0x400A, 128);
    builder.write(0, 0x400B, 0x00);
    builder.write(0, 0x400C, 0x3F);
    builder.write(0, 0x400E, 5);
    builder.write(0, 0x400F, 0x00);
    builder.write(0, 0x4010, 0x0F);
    builder.write(0, 0x4011, 0x20);
    builder.write(0, 0x4012, 0x00);
    builder.write(0, 0x4013, 0x01);
    builder.dmc_memory(0xC000, vec![0xAA; 32]);
    builder.build().expect("full timeline builds")
}

fn pulse_preview() -> (PreviewNoteCommand, PreviewStopCommand) {
    let mut note_on = PreviewWrites::new();
    for (address, value) in [
        (0x4015, 0x01),
        (0x4000, 0xBF),
        (0x4001, 0x00),
        (0x4002, 0x80),
        (0x4003, 0x18),
    ] {
        assert!(note_on.push(PreviewRegisterWrite { address, value }));
    }
    let mut note_off = PreviewWrites::new();
    assert!(note_off.push(PreviewRegisterWrite {
        address: 0x4000,
        value: 0x90,
    }));
    let note = PreviewNoteCommand {
        channel: Channel::Pulse1,
        instrument: InstrumentId(40),
        note_on,
        note_off,
    };
    let stop = PreviewStopCommand {
        channel: Channel::Pulse1,
        note_off,
    };
    (note, stop)
}

#[test]
fn pulse_channel_isolation_observation_accounts_for_triangle_reset_baseline() {
    let mut context = TimelineContext::with_rendering_mode(
        pulse_timeline(),
        48_000,
        false,
        RenderingMode::BandLimitedBox4,
    );
    let mut output = [0i16; 128];
    let mut commands = NullCommandSource;
    context.process_mono_frames(&mut output, &mut commands);
    let levels = context
        .take_channel_levels()
        .expect("TimelineContext reports channel levels");
    assert!(output.iter().any(|sample| *sample != 0));
    assert_eq!(
        levels.pulse1,
        u16::MAX,
        "active pulse1 reaches its 15/15 peak"
    );
    assert_eq!(levels.pulse2, 0);
    assert_eq!(levels.noise, 0);
    assert_eq!(levels.dmc, 0);
    // Default determinism keeps the triangle held DAC at reset step 0 (15/15)
    // even though the timeline never enables triangle.
    assert_eq!(levels.triangle, ((15u32 * u32::from(u16::MAX)) / 15) as u16);
    assert_eq!(levels.get(Channel::Pulse1), u16::MAX);
    assert_eq!(levels.get(Channel::Pulse2), 0);
    assert_eq!(levels.get(Channel::Triangle), u16::MAX);
    assert_eq!(levels.get(Channel::Noise), 0);
    assert_eq!(levels.get(Channel::Dmc), 0);
    // Reading drains the transient accumulator.
    assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
}

#[test]
fn silence_transport_paths_report_zero_channel_levels_without_preview() {
    let mut output = [0i16; 64];

    for (label, command) in [
        ("Pause", TransportCommand::Pause),
        ("Stop", TransportCommand::Stop),
        ("PanicSilence", TransportCommand::PanicSilence),
    ] {
        let mut context = TimelineContext::new(pulse_timeline(), 48_000, false);
        let mut queue = CommandQueue::new(4);
        assert!(queue.push(command));
        context.process_mono_frames(&mut output, &mut queue);
        assert!(
            output.iter().all(|sample| *sample == 0),
            "{label}: expected silence"
        );
        let levels = context
            .take_channel_levels()
            .expect("TimelineContext reports channel levels");
        assert_eq!(levels, ChannelLevels::ZERO, "{label}: no preview => zero");
        assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
    }

    // Pending seek (and the callback completing it) emits silence and no
    // channel observation without preview.
    let timeline = pulse_timeline();
    let mut context = TimelineContext::with_rendering_mode(
        timeline,
        48_000,
        false,
        RenderingMode::BandLimitedBox4,
    );
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Seek {
        cycle: 2_000_123,
        policy: SeekPolicy::ResetVoices,
    }));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.pending_seek_for_test_only_is_pending());
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
    // Drain the pending seek to completion; every pending/silence callback is
    // still observed as zero.
    let mut queue = CommandQueue::new(4);
    for _ in 0..64 {
        context.process_mono_frames(&mut output, &mut queue);
        assert!(output.iter().all(|sample| *sample == 0));
        assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
        if context.position_cycle() == 2_000_123 {
            break;
        }
    }
    assert_eq!(context.position_cycle(), 2_000_123);
}

trait PendingSeekTestExt {
    fn pending_seek_for_test_only_is_pending(&self) -> bool;
}

impl PendingSeekTestExt for TimelineContext {
    fn pending_seek_for_test_only_is_pending(&self) -> bool {
        // A first callback at the bounded cycle budget cannot complete this
        // multi-callback seek; position less than target proves pending.
        self.position_cycle() < 2_000_123
    }
}

#[test]
fn preview_note_stop_on_paused_timeline_reports_activity_then_zero_and_preserves_transport() {
    let (note, stop) = pulse_preview();
    let mut context = TimelineContext::new(
        Timeline::builder(Region::Ntsc)
            .build()
            .expect("empty timeline"),
        48_000,
        false,
    );
    let mut queue = CommandQueue::new(8);
    let mut output = [0i16; 128];
    assert!(queue.push(TransportCommand::Pause));
    context.process_mono_frames(&mut output, &mut queue);
    assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
    let cycle = context.position_cycle();
    assert!(context.is_paused());

    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));
    let levels = context
        .take_channel_levels()
        .expect("preview reports channel levels");
    assert!(levels.pulse1 > 0, "preview pulse activity is observed");
    assert_eq!(levels.get(Channel::Pulse1), levels.pulse1);
    assert_eq!(levels.pulse2, 0);
    assert_eq!(levels.noise, 0);
    assert_eq!(levels.dmc, 0);
    // Preview APU is independent and also starts from the triangle held-DAC
    // reset baseline.
    assert_eq!(levels.triangle, u16::MAX);
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), cycle);

    assert!(queue.push(TransportCommand::PreviewStop(stop)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(context.take_channel_levels(), Some(ChannelLevels::ZERO));
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), cycle);
}

#[test]
fn channel_levels_are_block_size_invariant_when_merged_per_callback() {
    let timeline = full_timeline();
    let sample_rate = 48_000;
    let total_frames = 777usize;

    let mut single = TimelineContext::with_rendering_mode(
        timeline.clone(),
        sample_rate,
        false,
        RenderingMode::BandLimitedBox4,
    );
    let mut single_output = vec![0i16; total_frames];
    let mut null = NullCommandSource;
    single.process_mono_frames(&mut single_output, &mut null);
    let single_levels = single
        .take_channel_levels()
        .expect("single callback reports levels");

    for blocks in [
        vec![1usize],
        vec![17],
        vec![256, 3, 1, 500],
        vec![512, 1, 17, 2],
    ] {
        let mut context = TimelineContext::with_rendering_mode(
            timeline.clone(),
            sample_rate,
            false,
            RenderingMode::BandLimitedBox4,
        );
        let mut output = vec![0i16; total_frames];
        let mut merged = ChannelLevels::ZERO;
        let mut offset = 0usize;
        let mut block_index = 0usize;
        while offset < total_frames {
            let size = blocks[block_index % blocks.len()].min(total_frames - offset);
            context.process_mono_frames(&mut output[offset..offset + size], &mut null);
            let levels = context
                .take_channel_levels()
                .expect("each callback reports levels");
            merged.merge_max(levels);
            offset += size;
            block_index += 1;
        }
        assert_eq!(output, single_output, "blocks {blocks:?}: PCM changed");
        assert_eq!(
            merged, single_levels,
            "blocks {blocks:?}: merged channel peaks changed"
        );
        assert!(merged.pulse1 > 0);
        assert!(merged.triangle > 0);
        assert!(merged.noise > 0);
        assert!(merged.dmc > 0);
    }
}

#[test]
fn checkpoint_excludes_monitor_accumulator_and_restore_clears_stale_peaks() {
    let timeline = pulse_timeline();
    let mut context = TimelineContext::new(timeline.clone(), 48_000, false);
    let mut null = NullCommandSource;
    let mut output = [0i16; 128];

    context.process_mono_frames(&mut output, &mut null);
    assert_ne!(
        context.take_channel_levels(),
        Some(ChannelLevels::ZERO),
        "pre-checkpoint accumulator must be observable"
    );

    // Produce a nonzero accumulator and capture a checkpoint without draining.
    context.process_mono_frames(&mut output, &mut null);
    let checkpoint = context.checkpoint();
    let checkpoint_clone = checkpoint.clone();
    let checkpoint_state = context.digital_state();
    let checkpoint_cycle = context.position_cycle();
    assert_ne!(context.take_channel_levels(), Some(ChannelLevels::ZERO));

    context.restore_checkpoint(checkpoint);
    assert_eq!(context.digital_state(), checkpoint_state);
    assert_eq!(context.position_cycle(), checkpoint_cycle);
    assert_eq!(
        context.take_channel_levels(),
        Some(ChannelLevels::ZERO),
        "restore must reset transient monitor peaks"
    );

    // Restored context renders exactly the same next block and observations
    // as another restore of the same checkpoint.
    let mut actual_output = [0i16; 256];
    context.process_mono_frames(&mut actual_output, &mut null);
    let actual_levels = context.take_channel_levels();
    let mut expected = TimelineContext::new(timeline, 48_000, false);
    expected.restore_checkpoint(checkpoint_clone);
    let mut expected_output = [0i16; 256];
    expected.process_mono_frames(&mut expected_output, &mut null);
    let expected_levels = expected.take_channel_levels();
    assert_eq!(actual_output, expected_output);
    assert_eq!(actual_levels, expected_levels);
    assert_ne!(actual_levels, Some(ChannelLevels::ZERO));
}

#[test]
fn steady_state_stepping_with_channel_level_drains_allocation_free() {
    let timeline = full_timeline();
    let mut context = TimelineContext::with_rendering_mode(
        timeline,
        48_000,
        false,
        RenderingMode::BandLimitedBox4,
    );
    let mut queue = CommandQueue::new(8);
    let mut output = [0i16; 256];
    // Warm allocation counter TLS and code paths outside the measured region.
    context.process_mono_frames(&mut output, &mut queue);
    let _ = context.take_channel_levels();
    let _ = allocation_counter::measure(|| {});

    let info = allocation_counter::measure(|| {
        for _ in 0..32 {
            context.process_mono_frames(&mut output, &mut queue);
            let _ = context.take_channel_levels();
        }
    });
    let deallocations = i128::from(info.count_total) - i128::from(info.count_current);
    assert_eq!(info.count_total, 0, "stepping allocated: {info:?}");
    assert_eq!(deallocations, 0, "stepping deallocated: {info:?}");
    assert_eq!(info.count_current, 0, "stepping count_current: {info:?}");
}
