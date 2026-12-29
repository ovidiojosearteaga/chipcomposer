//! Direct-APU note-preview command and engine-context tests.

mod common;

use common::strict_project;
use nes_domain::{
    InstrumentId, MidiNote, NoteValue, PeriodIndex, Project, convert_pulse_note,
    convert_triangle_note,
};
use nes_engine::{
    CommandQueue, EngineContext, MockPlaybackController, NullCommandSource, PlaybackCommand,
    PlaybackController, PreviewError, PreviewNoteCommand, PreviewStopCommand, PreviewWrites,
    RenderRequest, RenderingMode, Timeline, TimelineContext, TransportCommand, TransportState,
    preview_note_command, render_offline,
};
use nes_hardware::{Channel, Region};

fn pairs(writes: &PreviewWrites) -> Vec<(u16, u8)> {
    writes
        .as_slice()
        .iter()
        .map(|write| (write.address, write.value))
        .collect()
}

fn pulse_preview(project: &Project) -> PreviewNoteCommand {
    preview_note_command(
        project,
        Channel::Pulse1,
        InstrumentId(40),
        &NoteValue::Chromatic { midi: MidiNote(60) },
    )
    .expect("strict fixture pulse note preview")
}

fn preview_stop(command: &PreviewNoteCommand) -> PreviewStopCommand {
    PreviewStopCommand {
        channel: command.channel,
        note_off: command.note_off,
    }
}

fn empty_timeline() -> Timeline {
    Timeline::builder(Region::Ntsc).build().unwrap()
}

fn sounding_timeline() -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x0F);
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0);
    builder.write(0, 0x4008, 0xFF);
    builder.write(0, 0x400A, 128);
    builder.write(0, 0x400B, 0);
    builder.write(0, 0x400C, 0x3F);
    builder.write(0, 0x400E, 5);
    builder.write(0, 0x400F, 0);
    builder.build().unwrap()
}

#[test]
fn compiler_preview_encodes_pulse_triangle_noise_and_stop_writes() {
    let project = strict_project();

    let pulse = preview_note_command(
        &project,
        Channel::Pulse1,
        InstrumentId(40),
        &NoteValue::Chromatic { midi: MidiNote(60) },
    )
    .unwrap();
    let pulse_timer = convert_pulse_note(Region::Ntsc, MidiNote(60))
        .timer
        .unwrap();
    assert_eq!(pulse.channel, Channel::Pulse1);
    assert_eq!(pulse.instrument, InstrumentId(40));
    assert_eq!(
        pairs(&pulse.note_on),
        vec![
            (0x4015, 0x01),
            (0x4000, 0xBF),
            (0x4001, 0xA1),
            (0x4002, (pulse_timer & 0xFF) as u8),
            (0x4003, ((pulse_timer >> 8) & 0x07) as u8 | (3 << 3)),
        ]
    );
    assert_eq!(pairs(&pulse.note_off), vec![(0x4000, 0x90)]);

    let pulse2 = preview_note_command(
        &project,
        Channel::Pulse2,
        InstrumentId(40),
        &NoteValue::Chromatic { midi: MidiNote(60) },
    )
    .unwrap();
    assert_eq!(
        pairs(&pulse2.note_on),
        vec![
            (0x4015, 0x02),
            (0x4004, 0xBF),
            (0x4005, 0xA1),
            (0x4006, (pulse_timer & 0xFF) as u8),
            (0x4007, ((pulse_timer >> 8) & 0x07) as u8 | (3 << 3)),
        ]
    );
    assert_eq!(pairs(&pulse2.note_off), vec![(0x4004, 0x90)]);

    // Driver-sequence pulse defaults to constant volume 15 in the canonical
    // direct-engine encoding.
    let sequence = preview_note_command(
        &project,
        Channel::Pulse1,
        InstrumentId(44),
        &NoteValue::Chromatic { midi: MidiNote(60) },
    )
    .unwrap();
    assert_eq!(pairs(&sequence.note_on)[1], (0x4000, 0x5F));
    assert_eq!(pairs(&sequence.note_off), vec![(0x4000, 0x50)]);

    let triangle = preview_note_command(
        &project,
        Channel::Triangle,
        InstrumentId(41),
        &NoteValue::Chromatic { midi: MidiNote(48) },
    )
    .unwrap();
    let triangle_timer = convert_triangle_note(Region::Ntsc, MidiNote(48))
        .timer
        .unwrap();
    assert_eq!(
        pairs(&triangle.note_on),
        vec![
            (0x4015, 0x04),
            (0x4008, 0xFF),
            (0x400A, (triangle_timer & 0xFF) as u8),
            (0x400B, ((triangle_timer >> 8) & 0x07) as u8 | (1 << 3)),
        ]
    );
    assert_eq!(pairs(&triangle.note_off), vec![(0x4008, 0x00)]);

    let noise = preview_note_command(
        &project,
        Channel::Noise,
        InstrumentId(42),
        &NoteValue::Noise {
            period: PeriodIndex(5),
        },
    )
    .unwrap();
    assert_eq!(
        pairs(&noise.note_on),
        vec![
            (0x4015, 0x08),
            (0x400C, 0x24),
            (0x400E, 0x85),
            (0x400F, 0x10),
        ]
    );
    assert_eq!(pairs(&noise.note_off), vec![(0x400C, 0x10)]);
}

#[test]
fn compiler_preview_rejects_invalid_and_uncompatible_requests() {
    let project = strict_project();
    let note = NoteValue::Chromatic { midi: MidiNote(60) };

    assert_eq!(
        preview_note_command(&project, Channel::Pulse1, InstrumentId(999), &note),
        Err(PreviewError::InstrumentMissing {
            instrument: InstrumentId(999),
        })
    );
    assert_eq!(
        preview_note_command(&project, Channel::Pulse2, InstrumentId(41), &note),
        Err(PreviewError::InstrumentChannelUnsupported {
            instrument: InstrumentId(41),
            channel: Channel::Pulse2,
        })
    );
    assert_eq!(
        preview_note_command(
            &project,
            Channel::Pulse1,
            InstrumentId(40),
            &NoteValue::Noise {
                period: PeriodIndex(3),
            },
        ),
        Err(PreviewError::NoteChannelUnsupported {
            channel: Channel::Pulse1,
        })
    );
    assert_eq!(
        preview_note_command(
            &project,
            Channel::Pulse1,
            InstrumentId(40),
            &NoteValue::Chromatic { midi: MidiNote(0) },
        ),
        Err(PreviewError::NoteOutOfRange {
            channel: Channel::Pulse1,
        })
    );
    assert_eq!(
        preview_note_command(&project, Channel::Pulse1, InstrumentId(40), &NoteValue::Cut),
        Err(PreviewError::NoteChannelUnsupported {
            channel: Channel::Pulse1,
        })
    );
    assert_eq!(
        preview_note_command(
            &project,
            Channel::Dmc,
            InstrumentId(43),
            &NoteValue::Dmc {
                rate: PeriodIndex(0),
            },
        ),
        Err(PreviewError::DmcPreviewUnsupported)
    );
}

#[test]
fn preview_is_audible_while_paused_or_stopped_and_silenced_by_stop_commands() {
    let project = strict_project();
    let note = pulse_preview(&project);
    let stop = preview_stop(&note);
    let mut context = TimelineContext::new(empty_timeline(), 44_100, false);
    let mut queue = CommandQueue::new(8);
    let mut output = vec![0i16; 256];

    assert!(queue.push(TransportCommand::Pause));
    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_paused());
    assert!(output.iter().any(|sample| *sample != 0));

    assert!(queue.push(TransportCommand::PreviewStop(stop)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().all(|sample| *sample == 0));
    assert!(context.is_paused());

    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));

    assert!(queue.push(TransportCommand::Stop));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_paused());
    assert_eq!(context.position_cycle(), 0);
    assert!(output.iter().all(|sample| *sample == 0));

    // Preview still works while stopped (paused at cycle zero).
    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));

    assert!(queue.push(TransportCommand::PanicSilence));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(context.is_panic());
    assert!(output.iter().all(|sample| *sample == 0));
}

#[test]
fn stop_and_panic_release_preview_state_without_transport_gating_residue() {
    let project = strict_project();
    let note = pulse_preview(&project);
    let timeline = empty_timeline();

    // PanicSilence releases the active preview so later Play matches a
    // no-preview control exactly.
    let mut context = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut control = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut queue = CommandQueue::new(8);
    let mut control_queue = CommandQueue::new(8);
    let mut output = vec![0i16; 128];

    assert!(queue.push(TransportCommand::Pause));
    assert!(control_queue.push(TransportCommand::Pause));
    context.process_mono_frames(&mut output, &mut queue);
    control.process_mono_frames(&mut output, &mut control_queue);

    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));

    assert!(queue.push(TransportCommand::PanicSilence));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().all(|sample| *sample == 0));

    assert!(queue.push(TransportCommand::Play));
    assert!(control_queue.push(TransportCommand::Play));
    let mut context_out = vec![0i16; 128];
    let mut control_out = vec![0i16; 128];
    context.process_mono_frames(&mut context_out, &mut queue);
    control.process_mono_frames(&mut control_out, &mut control_queue);
    assert_eq!(context_out, control_out);

    // Stop also releases preview state.
    let mut context = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut control = TimelineContext::new(timeline, 44_100, false);
    let mut queue = CommandQueue::new(8);
    let mut control_queue = CommandQueue::new(8);
    assert!(queue.push(TransportCommand::Pause));
    assert!(control_queue.push(TransportCommand::Pause));
    context.process_mono_frames(&mut output, &mut queue);
    control.process_mono_frames(&mut output, &mut control_queue);
    assert!(queue.push(TransportCommand::PreviewNote(note)));
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));

    assert!(queue.push(TransportCommand::Stop));
    assert!(control_queue.push(TransportCommand::Stop));
    context.process_mono_frames(&mut output, &mut queue);
    control.process_mono_frames(&mut output, &mut control_queue);
    assert!(output.iter().all(|sample| *sample == 0));

    assert!(queue.push(TransportCommand::Play));
    assert!(control_queue.push(TransportCommand::Play));
    let mut context_out = vec![0i16; 128];
    let mut control_out = vec![0i16; 128];
    context.process_mono_frames(&mut context_out, &mut queue);
    control.process_mono_frames(&mut control_out, &mut control_queue);
    assert_eq!(context_out, control_out);
}

#[test]
fn playing_timeline_is_unchanged_without_preview_and_mixes_safely() {
    let project = strict_project();
    let note = pulse_preview(&project);
    let timeline = sounding_timeline();

    let request = RenderRequest {
        sample_rate: 44_100,
        start_cycle: 0,
        frames: 256,
        loop_enabled: false,
        rendering_mode: RenderingMode::Trace,
    };
    let offline = render_offline(&timeline, &request).unwrap();

    let mut timeline_only = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut null = NullCommandSource;
    let mut timeline_out = vec![0i16; request.frames as usize];
    timeline_only.process_mono_frames(&mut timeline_out, &mut null);
    assert_eq!(timeline_out, offline.pcm);

    let mut preview_only = TimelineContext::new(timeline.clone(), 44_100, false);
    let mut preview_queue = CommandQueue::new(4);
    assert!(preview_queue.push(TransportCommand::Pause));
    assert!(preview_queue.push(TransportCommand::PreviewNote(note)));
    let mut preview_out = vec![0i16; request.frames as usize];
    preview_only.process_mono_frames(&mut preview_out, &mut preview_queue);
    assert!(preview_out.iter().any(|sample| *sample != 0));

    let mut mixed = TimelineContext::new(timeline, 44_100, false);
    let mut mixed_queue = CommandQueue::new(4);
    assert!(mixed_queue.push(TransportCommand::PreviewNote(note)));
    let mut mixed_out = vec![0i16; request.frames as usize];
    mixed.process_mono_frames(&mut mixed_out, &mut mixed_queue);
    assert_ne!(mixed_out, timeline_out);
    for (index, ((mixed_sample, timeline_sample), preview_sample)) in mixed_out
        .iter()
        .zip(timeline_out.iter())
        .zip(preview_out.iter())
        .enumerate()
    {
        assert_eq!(
            *mixed_sample,
            timeline_sample.saturating_add(*preview_sample),
            "frame {index}"
        );
    }
}

#[test]
fn checkpoint_restore_includes_preview_state_and_preview_callback_is_allocation_free() {
    let project = strict_project();
    let note = pulse_preview(&project);
    let mut context = TimelineContext::new(empty_timeline(), 44_100, false);
    let mut queue = CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Pause));
    assert!(queue.push(TransportCommand::PreviewNote(note)));
    let mut output = vec![0i16; 64];
    context.process_mono_frames(&mut output, &mut queue);
    assert!(output.iter().any(|sample| *sample != 0));

    let checkpoint = context.checkpoint();
    let mut expected = vec![0i16; 128];
    context.process_mono_frames(&mut expected, &mut queue);
    context.restore_checkpoint(checkpoint);
    let mut actual = vec![0i16; 128];
    context.process_mono_frames(&mut actual, &mut queue);
    assert_eq!(actual, expected);

    let allocations = allocation_counter::measure(|| {
        for _ in 0..16 {
            context.process_mono_frames(&mut output, &mut queue);
        }
    })
    .count_total;
    assert_eq!(allocations, 0, "preview callback path allocated");
}

#[test]
fn mock_controller_records_preview_commands_and_preserves_transport() {
    let project = strict_project();
    let note = pulse_preview(&project);
    let stop = preview_stop(&note);
    let controller = MockPlaybackController::new(8, 16);
    controller.script_state(TransportState::Playing, 4321);

    assert_eq!(
        controller.submit(PlaybackCommand::PreviewNote(note)),
        Ok(())
    );
    assert_eq!(
        controller.submit(PlaybackCommand::PreviewStop(stop)),
        Ok(())
    );
    let state = controller.latest_state();
    assert_eq!(state.transport, TransportState::Playing);
    assert_eq!(state.position_cycle, 4321);
    assert_eq!(
        controller.take_commands(),
        vec![
            PlaybackCommand::PreviewNote(note),
            PlaybackCommand::PreviewStop(stop)
        ]
    );

    let stopped = MockPlaybackController::new(4, 4);
    stopped.submit(PlaybackCommand::PreviewNote(note)).unwrap();
    let state = stopped.latest_state();
    assert_eq!(state.transport, TransportState::Stopped);
    assert_eq!(state.position_cycle, 0);
}
