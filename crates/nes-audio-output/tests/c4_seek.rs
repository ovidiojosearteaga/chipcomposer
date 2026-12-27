//! C4 R1 bounded callback-seek regression tests.
//!
//! Large seeks must make bounded per-callback progress, emit silence while
//! pending, be allocation/deallocation-free per callback, and converge to the
//! exact state of direct `TimelineContext::seek_with_policy`.

use nes_engine::{
    CommandQueue, CommandSource, EngineContext, NullCommandSource, RenderRequest, RenderingMode,
    SeekPolicy, Timeline, TimelineContext, TransportCommand,
};
use nes_hardware::Region;

const SEEK_TARGET: u64 = 2_000_123;
/// Documented fixed per-callback cycle budget from `nes-engine` bounded seek.
const EXPECTED_FIRST_CALLBACK_POSITION: u64 = 262_144;

fn test_timeline(has_loop_range: bool) -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x0F);
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0);
    builder.write(100, 0x4002, 12);
    builder.write(10_000, 0x4006, 20);
    builder.write(50_000, 0x400A, 40);
    builder.read_status(75_000, 0);
    builder.write(100_000, 0x4002, 16);
    // State-shaping loop operations: timer-high/length restart resets pulse
    // phase/sequencer/envelope, and $4015 read arms a frame-clear. Their
    // repeated timing must be preserved exactly across loop iterations.
    builder.write(105_000, 0x4003, 0x18);
    builder.read_status(107_000, 0x20);
    builder.write(120_000, 0x4000, 0xBF);
    builder.write(130_000, 0x4004, 0x3F);
    builder.write(160_000, 0x4006, 30);
    builder.write(190_000, 0x400A, 50);
    builder.read_status(195_000, 0);
    builder.write(2_500_000, 0x4002, 24);
    if has_loop_range {
        builder.loop_range(100_000, 199_997);
    }
    builder.build().expect("test timeline builds")
}

fn assert_zero_alloc_and_dealloc(context: &str, info: allocation_counter::AllocationInfo) {
    let deallocations = i128::from(info.count_total) - i128::from(info.count_current);
    let dealloc_bytes = i128::from(info.bytes_total) - i128::from(info.bytes_current);
    assert_eq!(info.count_total, 0, "{context}: allocations {info:?}");
    assert_eq!(deallocations, 0, "{context}: deallocations {info:?}");
    assert_eq!(info.count_current, 0, "{context}: count_current {info:?}");
    assert_eq!(info.bytes_total, 0, "{context}: bytes_total {info:?}");
    assert_eq!(info.bytes_current, 0, "{context}: bytes_current {info:?}");
    assert_eq!(dealloc_bytes, 0, "{context}: dealloc bytes {info:?}");
}

fn warm_alloc_tls() {
    let _ = allocation_counter::measure(|| {});
}

fn process_measured_zero_alloc(
    context: &mut TimelineContext,
    output: &mut [i16],
    commands: &mut dyn CommandSource,
    label: &str,
) {
    let info = allocation_counter::measure(|| {
        context.process_mono_frames(output, commands);
    });
    assert_zero_alloc_and_dealloc(label, info);
}

fn fresh_context(timeline: &Timeline, loop_enabled: bool) -> TimelineContext {
    TimelineContext::with_rendering_mode(
        timeline.clone(),
        48_000,
        loop_enabled,
        RenderingMode::BandLimitedBox4,
    )
}

#[test]
fn large_seek_progresses_bounded_over_multiple_callbacks_and_matches_direct_seek() {
    warm_alloc_tls();
    let cases = [
        ("reset-no-loop", SeekPolicy::ResetVoices, false, false),
        ("reset-loop-range", SeekPolicy::ResetVoices, true, true),
        (
            "reset-loop-range-disabled",
            SeekPolicy::ResetVoices,
            true,
            false,
        ),
        ("replay-no-loop", SeekPolicy::ReplayFromStart, false, false),
        (
            "replay-loop-range",
            SeekPolicy::ReplayFromStart,
            true,
            false,
        ),
        (
            "replay-loop-range-enabled",
            SeekPolicy::ReplayFromStart,
            true,
            true,
        ),
    ];
    for (name, policy, has_loop_range, loop_enabled) in cases {
        let timeline = test_timeline(has_loop_range);
        let mut direct = fresh_context(&timeline, loop_enabled);
        direct.seek_with_policy(SEEK_TARGET, policy);
        assert_eq!(direct.position_cycle(), SEEK_TARGET);

        let mut bounded = fresh_context(&timeline, loop_enabled);
        let mut queue = CommandQueue::new(4);
        assert!(queue.push(TransportCommand::Seek {
            cycle: SEEK_TARGET,
            policy,
        }));
        let mut output = [0i16; 257];
        let mut callbacks = 0usize;
        let mut first_position = None;
        loop {
            process_measured_zero_alloc(
                &mut bounded,
                &mut output,
                &mut queue,
                &format!("{name}/callback={callbacks}"),
            );
            callbacks += 1;
            assert!(
                output.iter().all(|sample| *sample == 0),
                "{name}: callback {callbacks} must emit silence while seek pending/complete"
            );
            let position = bounded.position_cycle();
            if callbacks == 1 {
                first_position = Some(position);
                assert_eq!(
                    position, EXPECTED_FIRST_CALLBACK_POSITION,
                    "{name}: first callback must make deterministic bounded progress"
                );
                assert!(
                    position < SEEK_TARGET,
                    "{name}: seek must not complete in one callback"
                );
            }
            assert!(
                bounded.position_cycle() <= SEEK_TARGET,
                "{name}: must not advance past target before completion"
            );
            if position == SEEK_TARGET && bounded.digital_state() == direct.digital_state() {
                break;
            }
            assert!(callbacks < 64, "{name}: bounded seek failed to converge");
        }
        assert!(callbacks > 1, "{name}: large seek must span callbacks");
        assert_eq!(first_position, Some(EXPECTED_FIRST_CALLBACK_POSITION));
        assert_eq!(bounded.position_cycle(), direct.position_cycle());
        assert_eq!(bounded.digital_state(), direct.digital_state());

        // Verify operation scheduling state (loop iteration/index) matches by
        // rendering the next block identically from both contexts.
        let mut bounded_next = [0i16; 512];
        let mut direct_next = [0i16; 512];
        let mut null = NullCommandSource;
        process_measured_zero_alloc(
            &mut bounded,
            &mut bounded_next,
            &mut null,
            &format!("{name}/post-seek render"),
        );
        direct.process_mono_frames(&mut direct_next, &mut null);
        assert_eq!(
            bounded_next, direct_next,
            "{name}: post-seek rendering differs"
        );
        assert_eq!(bounded.position_cycle(), direct.position_cycle());
        assert_eq!(bounded.digital_state(), direct.digital_state());
    }
}

#[test]
fn pending_seek_progresses_while_paused_and_resumes_after_play() {
    warm_alloc_tls();
    let timeline = test_timeline(false);
    let mut direct = fresh_context(&timeline, false);
    // Direct sequential Pause then synchronous seek leaves transport paused at target.
    let mut empty: [i16; 0] = [];
    let mut direct_pause = CommandQueue::new(1);
    assert!(direct_pause.push(TransportCommand::Pause));
    direct.process_mono_frames(&mut empty, &mut direct_pause);
    direct.seek_with_policy(SEEK_TARGET, SeekPolicy::ResetVoices);
    assert!(direct.is_paused());
    assert_eq!(direct.position_cycle(), SEEK_TARGET);

    let mut bounded = fresh_context(&timeline, false);
    let mut queue = CommandQueue::new(2);
    assert!(queue.push(TransportCommand::Pause));
    assert!(queue.push(TransportCommand::Seek {
        cycle: SEEK_TARGET,
        policy: SeekPolicy::ResetVoices,
    }));
    let mut output = [0i16; 128];
    let mut callbacks = 0usize;
    while bounded.position_cycle() < SEEK_TARGET {
        process_measured_zero_alloc(
            &mut bounded,
            &mut output,
            &mut queue,
            &format!("paused seek callback={callbacks}"),
        );
        assert!(bounded.is_paused());
        assert!(output.iter().all(|sample| *sample == 0));
        callbacks += 1;
        assert!(callbacks < 64);
    }
    assert!(
        callbacks > 1,
        "large paused seek must progress over callbacks"
    );
    assert_eq!(bounded.position_cycle(), direct.position_cycle());
    assert_eq!(bounded.digital_state(), direct.digital_state());

    // Paused callback after completion still emits silence and holds position.
    process_measured_zero_alloc(
        &mut bounded,
        &mut output,
        &mut NullCommandSource,
        "paused after seek",
    );
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(bounded.position_cycle(), SEEK_TARGET);

    // Play applies in order and resumes identical rendering from target.
    let mut play = CommandQueue::new(1);
    assert!(play.push(TransportCommand::Play));
    let mut direct_play = CommandQueue::new(1);
    assert!(direct_play.push(TransportCommand::Play));
    process_measured_zero_alloc(
        &mut bounded,
        &mut output,
        &mut play,
        "play after pending seek",
    );
    let mut direct_output = [0i16; 128];
    direct.process_mono_frames(&mut direct_output, &mut direct_play);
    assert_eq!(output, direct_output);
    assert_eq!(bounded.position_cycle(), direct.position_cycle());
    assert_eq!(bounded.digital_state(), direct.digital_state());
}

#[test]
fn replay_operation_budget_bounds_dense_timeline_and_matches_direct() {
    warm_alloc_tls();
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x0F);
    for index in 0..1_200u32 {
        let value = (index % 32) as u8;
        // Match-cycle writes exercise the fixed operation-count budget.
        builder.write(0, 0x4002, value);
    }
    let timeline = builder.build().expect("dense timeline builds");
    let target = 100u64;
    let mut direct = fresh_context(&timeline, false);
    direct.seek_with_policy(target, SeekPolicy::ReplayFromStart);
    assert_eq!(direct.position_cycle(), target);

    let mut bounded = fresh_context(&timeline, false);
    let mut queue = CommandQueue::new(2);
    assert!(queue.push(TransportCommand::Seek {
        cycle: target,
        policy: SeekPolicy::ReplayFromStart,
    }));
    let mut output = [0i16; 64];
    let mut callbacks = 0usize;
    loop {
        process_measured_zero_alloc(
            &mut bounded,
            &mut output,
            &mut queue,
            &format!("operation-budget callback={callbacks}"),
        );
        callbacks += 1;
        assert!(output.iter().all(|sample| *sample == 0));
        assert!(
            bounded.position_cycle() <= target,
            "must not advance past target while operation budget remains"
        );
        if bounded.position_cycle() == target && bounded.digital_state() == direct.digital_state() {
            break;
        }
        assert!(callbacks < 16, "dense replay seek failed to converge");
    }
    assert!(
        callbacks > 1,
        "operation budget must split dense replay across callbacks"
    );
    assert_eq!(bounded.position_cycle(), direct.position_cycle());
    assert_eq!(bounded.digital_state(), direct.digital_state());
    let mut bounded_next = [0i16; 128];
    let mut direct_next = [0i16; 128];
    let mut null = NullCommandSource;
    process_measured_zero_alloc(
        &mut bounded,
        &mut bounded_next,
        &mut null,
        "dense replay post-seek render",
    );
    direct.process_mono_frames(&mut direct_next, &mut null);
    assert_eq!(bounded_next, direct_next);
}

#[test]
fn checkpoint_restore_during_pending_seek_is_exact() {
    warm_alloc_tls();
    let timeline = test_timeline(true);
    let mut context = fresh_context(&timeline, true);
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Seek {
        cycle: SEEK_TARGET,
        policy: SeekPolicy::ReplayFromStart,
    }));
    let mut output = [0i16; 256];
    process_measured_zero_alloc(&mut context, &mut output, &mut queue, "first seek callback");
    assert!(context.position_cycle() < SEEK_TARGET);
    let checkpoint = context.checkpoint();
    let checkpoint_position = context.position_cycle();
    let checkpoint_state = context.digital_state();
    assert_eq!(checkpoint.cycle(), checkpoint_position);

    let mut completion_callbacks = 0usize;
    while context.position_cycle() < SEEK_TARGET {
        process_measured_zero_alloc(
            &mut context,
            &mut output,
            &mut queue,
            "seek completion callback",
        );
        assert!(output.iter().all(|sample| *sample == 0));
        completion_callbacks += 1;
        assert!(completion_callbacks < 64);
    }
    let expected_state = context.digital_state();
    let expected_position = context.position_cycle();
    let mut expected_next = [0i16; 512];
    let mut null = NullCommandSource;
    process_measured_zero_alloc(
        &mut context,
        &mut expected_next,
        &mut null,
        "render after completed seek",
    );
    let expected_after_position = context.position_cycle();
    let expected_after_state = context.digital_state();

    context.restore_checkpoint(checkpoint);
    assert_eq!(context.position_cycle(), checkpoint_position);
    assert_eq!(context.digital_state(), checkpoint_state);
    for callback in 0..completion_callbacks {
        process_measured_zero_alloc(
            &mut context,
            &mut output,
            &mut queue,
            &format!("restored completion callback={callback}"),
        );
        assert!(output.iter().all(|sample| *sample == 0));
    }
    assert_eq!(context.position_cycle(), expected_position);
    assert_eq!(context.digital_state(), expected_state);
    let mut actual_next = [0i16; 512];
    process_measured_zero_alloc(
        &mut context,
        &mut actual_next,
        &mut null,
        "render after restored seek",
    );
    assert_eq!(actual_next, expected_next);
    assert_eq!(context.position_cycle(), expected_after_position);
    assert_eq!(context.digital_state(), expected_after_state);
}

#[test]
fn latest_seek_resets_pending_and_stop_cancels_pending() {
    warm_alloc_tls();
    let timeline = test_timeline(true);
    let mut context = fresh_context(&timeline, true);
    let mut output = [0i16; 128];
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Seek {
        cycle: SEEK_TARGET,
        policy: SeekPolicy::ResetVoices,
    }));
    process_measured_zero_alloc(
        &mut context,
        &mut output,
        &mut queue,
        "first large seek callback",
    );
    assert_eq!(context.position_cycle(), EXPECTED_FIRST_CALLBACK_POSITION);

    // Latest Seek resets pending state and converges to the new target/policy.
    let replacement_target = 12_345;
    assert!(queue.push(TransportCommand::Seek {
        cycle: replacement_target,
        policy: SeekPolicy::ReplayFromStart,
    }));
    process_measured_zero_alloc(
        &mut context,
        &mut output,
        &mut queue,
        "latest seek callback",
    );
    assert!(output.iter().all(|sample| *sample == 0));
    let mut direct = fresh_context(&timeline, true);
    direct.seek_with_policy(replacement_target, SeekPolicy::ReplayFromStart);
    assert_eq!(context.position_cycle(), replacement_target);
    assert_eq!(context.position_cycle(), direct.position_cycle());
    assert_eq!(context.digital_state(), direct.digital_state());

    // Start another large pending seek, then Stop cancels and resets to zero.
    assert!(queue.push(TransportCommand::Seek {
        cycle: SEEK_TARGET,
        policy: SeekPolicy::ResetVoices,
    }));
    process_measured_zero_alloc(
        &mut context,
        &mut output,
        &mut queue,
        "seek before stop callback",
    );
    assert_eq!(context.position_cycle(), EXPECTED_FIRST_CALLBACK_POSITION);
    assert!(queue.push(TransportCommand::Stop));
    process_measured_zero_alloc(
        &mut context,
        &mut output,
        &mut queue,
        "stop cancels pending seek",
    );
    assert!(output.iter().all(|sample| *sample == 0));
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), 0);
    let fresh = fresh_context(&timeline, true);
    assert_eq!(context.digital_state(), fresh.digital_state());
}

#[test]
fn set_loop_and_panic_flags_apply_in_order_around_pending_seek() {
    warm_alloc_tls();
    let timeline = test_timeline(true);
    let target = SEEK_TARGET;

    // Seek (ReplayFromStart with initial loop enabled) followed by SetLoop(false)
    // must replay under the initial loop state and reposition at target with
    // the new loop setting, matching direct sequential application.
    let mut direct = fresh_context(&timeline, true);
    direct.seek_with_policy(target, SeekPolicy::ReplayFromStart);
    let mut direct_set_loop = CommandQueue::new(1);
    assert!(direct_set_loop.push(TransportCommand::SetLoop { enabled: false }));
    let mut empty: [i16; 0] = [];
    direct.process_mono_frames(&mut empty, &mut direct_set_loop);

    let mut context = fresh_context(&timeline, true);
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Seek {
        cycle: target,
        policy: SeekPolicy::ReplayFromStart,
    }));
    let mut output = [0i16; 128];
    process_measured_zero_alloc(&mut context, &mut output, &mut queue, "seek start callback");
    assert!(context.position_cycle() < target);
    assert!(queue.push(TransportCommand::SetLoop { enabled: false }));
    let mut callbacks = 1usize;
    while context.position_cycle() < target {
        process_measured_zero_alloc(
            &mut context,
            &mut output,
            &mut queue,
            "seek with SetLoop callback",
        );
        assert!(output.iter().all(|sample| *sample == 0));
        callbacks += 1;
        assert!(callbacks < 64);
    }
    assert!(callbacks > 1);
    assert_eq!(context.position_cycle(), direct.position_cycle());
    assert_eq!(context.digital_state(), direct.digital_state());
    let mut bounded_next = [0i16; 256];
    let mut direct_next = [0i16; 256];
    let mut null = NullCommandSource;
    process_measured_zero_alloc(
        &mut context,
        &mut bounded_next,
        &mut null,
        "post SetLoop render",
    );
    direct.process_mono_frames(&mut direct_next, &mut null);
    assert_eq!(bounded_next, direct_next);
    assert_eq!(context.position_cycle(), direct.position_cycle());
    assert_eq!(context.digital_state(), direct.digital_state());

    // PanicSilence during a pending seek does not cancel bounded progress;
    // Play after completion clears panic/pause and resumes from target.
    let mut panic_context = fresh_context(&timeline, true);
    let mut panic_queue = CommandQueue::new(4);
    assert!(panic_queue.push(TransportCommand::Seek {
        cycle: target,
        policy: SeekPolicy::ResetVoices,
    }));
    process_measured_zero_alloc(
        &mut panic_context,
        &mut output,
        &mut panic_queue,
        "panic seek first callback",
    );
    assert!(panic_queue.push(TransportCommand::PanicSilence));
    let mut panic_callbacks = 1usize;
    while panic_context.position_cycle() < target {
        process_measured_zero_alloc(
            &mut panic_context,
            &mut output,
            &mut panic_queue,
            "panic pending seek callback",
        );
        assert!(output.iter().all(|sample| *sample == 0));
        assert!(panic_context.is_panic());
        panic_callbacks += 1;
        assert!(panic_callbacks < 64);
    }
    let mut direct_panic = fresh_context(&timeline, true);
    direct_panic.seek_with_policy(target, SeekPolicy::ResetVoices);
    let mut direct_panic_queue = CommandQueue::new(1);
    assert!(direct_panic_queue.push(TransportCommand::PanicSilence));
    direct_panic.process_mono_frames(&mut empty, &mut direct_panic_queue);
    assert_eq!(
        panic_context.position_cycle(),
        direct_panic.position_cycle()
    );
    assert_eq!(panic_context.digital_state(), direct_panic.digital_state());
    assert!(panic_context.is_panic());

    let mut play = CommandQueue::new(1);
    assert!(play.push(TransportCommand::Play));
    process_measured_zero_alloc(
        &mut panic_context,
        &mut output,
        &mut play,
        "play after panic seek",
    );
    let mut direct_panic_play = CommandQueue::new(1);
    assert!(direct_panic_play.push(TransportCommand::Play));
    direct_panic.process_mono_frames(&mut output, &mut direct_panic_play);
    assert_eq!(
        panic_context.position_cycle(),
        direct_panic.position_cycle()
    );
    assert_eq!(panic_context.digital_state(), direct_panic.digital_state());
}

#[test]
fn small_seek_still_completes_synchronously_in_one_callback() {
    warm_alloc_tls();
    let timeline = test_timeline(false);
    let mut direct = fresh_context(&timeline, false);
    direct.seek_with_policy(12_345, SeekPolicy::ResetVoices);
    let mut context = fresh_context(&timeline, false);
    let mut queue = CommandQueue::new(2);
    assert!(queue.push(TransportCommand::Pause));
    assert!(queue.push(TransportCommand::Seek {
        cycle: 12_345,
        policy: SeekPolicy::ResetVoices,
    }));
    let mut output = [0i16; 128];
    process_measured_zero_alloc(
        &mut context,
        &mut output,
        &mut queue,
        "small synchronous seek",
    );
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), 12_345);
    assert_eq!(context.position_cycle(), direct.position_cycle());
    assert_eq!(context.digital_state(), direct.digital_state());
    assert!(output.iter().all(|sample| *sample == 0));

    // Offline render start_cycle path remains synchronous and unchanged.
    let request = RenderRequest {
        sample_rate: 48_000,
        start_cycle: 50_000,
        frames: 256,
        loop_enabled: false,
        rendering_mode: RenderingMode::BandLimitedBox4,
    };
    let rendered = nes_engine::render_offline(&timeline, &request).expect("offline render");
    assert_eq!(rendered.pcm.len(), 256);
    let mut manual = fresh_context(&timeline, false);
    manual.seek_with_policy(50_000, SeekPolicy::ResetVoices);
    let mut manual_pcm = vec![0i16; 256];
    manual.process_mono_frames(&mut manual_pcm, &mut NullCommandSource);
    assert_eq!(rendered.pcm, manual_pcm);
}
