//! Engine offline/manual stepping, transport, loop, and sink tests.

use nes_engine::{
    CommandQueue, EngineContext, EngineContextFactory, NullCommandSource, RenderRequest,
    RenderSink, RenderSinkError, RenderingMode, Timeline, TimelineContext, TimelineContextFactory,
    TransportCommand, render_offline, render_to_sink,
};
use nes_hardware::Region;

fn timeline(loop_end: Option<u64>) -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x1D); // pulse1, triangle, noise, DMC
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0);
    builder.write(0, 0x4008, 0xFF);
    builder.write(0, 0x400A, 128);
    builder.write(0, 0x400B, 0);
    builder.write(0, 0x400C, 0x3F);
    builder.write(0, 0x400E, 5);
    builder.write(0, 0x400F, 0);
    builder.write(0, 0x4010, 0x0F);
    builder.write(0, 0x4011, 0x20);
    builder.write(0, 0x4012, 0);
    builder.write(0, 0x4013, 1);
    builder.dmc_memory(0xC000, vec![0xAA; 32]);
    if let Some(loop_end) = loop_end {
        builder.loop_end_cycle(loop_end);
    }
    builder.build().unwrap()
}

fn render_blocks(timeline: &Timeline, frames: usize, blocks: &[usize]) -> Vec<i16> {
    let mut context = TimelineContext::new(timeline.clone(), 44_100, true);
    let mut commands = NullCommandSource;
    let mut output = vec![0i16; frames];
    let mut offset = 0;
    let mut block_index = 0;
    while offset < frames {
        let size = blocks[block_index % blocks.len()].min(frames - offset);
        context.process_mono_frames(&mut output[offset..offset + size], &mut commands);
        offset += size;
        block_index += 1;
    }
    output
}

#[test]
fn offline_and_manual_stepping_are_block_partition_invariant() {
    let timeline = timeline(None);
    let request = RenderRequest {
        sample_rate: 44_100,
        start_cycle: 0,
        frames: 777,
        loop_enabled: false,
        rendering_mode: RenderingMode::Trace,
    };
    let offline = render_offline(&timeline, &request).unwrap();
    for blocks in [vec![1], vec![17], vec![256, 3, 1, 500], vec![512, 1, 17, 2]] {
        let manual = render_blocks(&timeline, request.frames as usize, &blocks);
        assert_eq!(manual, offline.pcm, "blocks {blocks:?}");
    }
    assert!(offline.pcm.iter().any(|sample| *sample > 0));
}

#[test]
fn loops_repeat_operations_while_apu_state_continues() {
    let looped = timeline(Some(5_000));
    let unlooped = timeline(None);
    let request = RenderRequest {
        sample_rate: 44_100,
        start_cycle: 0,
        frames: 512,
        loop_enabled: true,
        rendering_mode: RenderingMode::Trace,
    };
    let looped_render = render_offline(&looped, &request).unwrap();
    let unlooped_render = render_offline(
        &unlooped,
        &RenderRequest {
            loop_enabled: false,
            ..request
        },
    )
    .unwrap();
    assert_ne!(looped_render.pcm, unlooped_render.pcm);
    assert!(
        looped_render
            .pcm
            .iter()
            .skip(256)
            .any(|sample| *sample != 0)
    );
}

#[test]
fn pause_play_stop_and_seek_update_transport_state() {
    let timeline = timeline(None);
    let mut context = TimelineContext::new(timeline, 44_100, false);
    let mut queue = CommandQueue::new(8);
    let mut output = [0i16; 64];

    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.position_cycle() > 0);
    assert!(output.iter().any(|sample| *sample > 0));

    assert!(queue.push(TransportCommand::Pause));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_paused());
    assert!(output.iter().all(|sample| *sample == 0));
    let paused_cycle = context.position_cycle();
    context.process_mono_frames(&mut output, &mut queue);
    assert_eq!(context.position_cycle(), paused_cycle);

    assert!(queue.push(TransportCommand::Play));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(!context.is_paused());
    assert!(context.position_cycle() > paused_cycle);

    assert!(queue.push(TransportCommand::Stop));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), 0);

    let mut queue = CommandQueue::new(8);
    assert!(queue.push(TransportCommand::Seek {
        cycle: 50_000,
        policy: nes_engine::SeekPolicy::ResetVoices,
    }));
    context.process_mono_frames(&mut output, &mut queue);
    assert_eq!(context.position_cycle(), 50_000);
}

#[test]
fn panic_silence_zeroes_output_and_suspends_processing() {
    let timeline = timeline(None);
    let mut context = TimelineContext::new(timeline, 44_100, false);
    let mut queue = CommandQueue::new(4);
    let mut output = [1i16; 32];
    assert!(queue.push(TransportCommand::PanicSilence));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_panic());
    assert!(output.iter().all(|sample| *sample == 0));
    let cycle = context.position_cycle();
    context.process_mono_frames(&mut output, &mut queue);
    assert_eq!(context.position_cycle(), cycle);
}

struct VecSink(Vec<i16>);
impl RenderSink for VecSink {
    fn write_frames(&mut self, frames: &[i16]) -> Result<(), RenderSinkError> {
        self.0.extend_from_slice(frames);
        Ok(())
    }
}

#[test]
fn streaming_sink_matches_offline_render() {
    let timeline = timeline(Some(8_000));
    let request = RenderRequest {
        sample_rate: 44_100,
        start_cycle: 0,
        frames: 2_000,
        loop_enabled: true,
        rendering_mode: RenderingMode::Trace,
    };
    let offline = render_offline(&timeline, &request).unwrap();
    let mut sink = VecSink(Vec::new());
    let summary = render_to_sink(&timeline, &request, &mut sink).unwrap();
    assert_eq!(summary.frames, request.frames);
    assert_eq!(summary.trace_hash, timeline.content_hash());
    assert_eq!(sink.0, offline.pcm);
}

#[test]
fn prepared_context_identity_and_factory_are_deterministic() {
    let timeline = timeline(None);
    let factory = TimelineContextFactory;
    let config = nes_engine::RealtimePrepareConfig {
        sample_rate: 48_000,
        loop_enabled: false,
        rendering_mode: RenderingMode::Trace,
    };
    let prepared = factory
        .prepare(Box::new(timeline.clone()), &config)
        .unwrap();
    assert_eq!(prepared.identity.content_hash, timeline.content_hash());
    assert_eq!(prepared.identity.sample_rate, 48_000);
    assert_eq!(prepared.identity.region, Region::Ntsc);
    let mut context = prepared.context;
    let mut output = [0i16; 32];
    let mut commands = NullCommandSource;
    context.process_mono_frames(&mut output, &mut commands);
    assert!(output.iter().any(|sample| *sample > 0));
}

#[test]
fn invalid_render_requests_are_typed_errors() {
    let timeline = timeline(None);
    assert!(matches!(
        render_offline(
            &timeline,
            &RenderRequest {
                sample_rate: 0,
                start_cycle: 0,
                frames: 1,
                loop_enabled: false,
                rendering_mode: RenderingMode::Trace,
            }
        ),
        Err(nes_engine::RenderError::InvalidSampleRate)
    ));
    assert!(matches!(
        render_offline(
            &timeline,
            &RenderRequest {
                sample_rate: 44_100,
                start_cycle: 0,
                frames: 0,
                loop_enabled: false,
                rendering_mode: RenderingMode::Trace,
            }
        ),
        Err(nes_engine::RenderError::InvalidFrameCount { .. })
    ));
}

#[test]
fn steady_state_stepping_reports_zero_allocations() {
    let timeline = timeline(None);
    let mut context = TimelineContext::new(timeline, 44_100, false);
    let mut commands = CommandQueue::new(8);
    let mut output = [0i16; 512];
    context.process_mono_frames(&mut output, &mut commands);
    let allocations = allocation_counter::measure(|| {
        for _ in 0..32 {
            context.process_mono_frames(&mut output, &mut commands);
        }
    })
    .count_total;
    assert_eq!(allocations, 0, "callback-shaped stepping allocated");
}

#[test]
fn band_limited_engine_mode_is_distinct_and_block_invariant() {
    let timeline = timeline(None);
    let request = RenderRequest {
        sample_rate: 44_100,
        start_cycle: 0,
        frames: 512,
        loop_enabled: false,
        rendering_mode: RenderingMode::Trace,
    };
    let trace = render_offline(&timeline, &request).unwrap().pcm;
    let band_limited = render_offline(
        &timeline,
        &RenderRequest {
            rendering_mode: RenderingMode::BandLimitedBox4,
            ..request
        },
    )
    .unwrap()
    .pcm;
    assert_ne!(trace, band_limited);

    let mut context = TimelineContext::with_rendering_mode(
        timeline,
        44_100,
        false,
        RenderingMode::BandLimitedBox4,
    );
    let mut commands = NullCommandSource;
    let mut manual = vec![0i16; 512];
    let mut offset = 0;
    for block in [1usize, 17, 256, 3, 500] {
        let end = (offset + block).min(512);
        context.process_mono_frames(&mut manual[offset..end], &mut commands);
        offset = end;
        if offset == 512 {
            break;
        }
    }
    assert_eq!(manual, band_limited);
}

#[test]
fn replay_seek_reconstructs_play_through_state() {
    let timeline = timeline(None);
    let mut played = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut commands = NullCommandSource;
    let mut output = [0i16; 128];
    played.process_mono_frames(&mut output, &mut commands);
    let cycle = played.position_cycle();
    let expected = played.digital_state();

    let mut sought = TimelineContext::new(timeline, 44_100, false);
    sought.seek_with_policy(cycle, nes_engine::SeekPolicy::ReplayFromStart);
    assert_eq!(sought.position_cycle(), cycle);
    assert_eq!(sought.digital_state(), expected);
}

#[test]
fn checkpoint_restore_resumes_exactly() {
    let timeline = timeline(None);
    let mut context = TimelineContext::new(timeline, 44_100, false);
    let mut commands = NullCommandSource;
    let mut before = vec![0i16; 128];
    context.process_mono_frames(&mut before, &mut commands);
    let checkpoint = context.checkpoint();
    let checkpoint_state = context.digital_state();
    assert_eq!(checkpoint.cycle(), context.position_cycle());

    let mut expected_next = vec![0i16; 256];
    context.process_mono_frames(&mut expected_next, &mut commands);
    let resumed_state = context.digital_state();

    context.restore_checkpoint(checkpoint);
    assert_eq!(context.digital_state(), checkpoint_state);
    let mut actual_next = vec![0i16; 256];
    context.process_mono_frames(&mut actual_next, &mut commands);
    assert_eq!(actual_next, expected_next);
    assert_eq!(context.digital_state(), resumed_state);
}
