//! C4 callback-safety regression tests (unit-level private controller path).
//!
//! Every measured closure must perform zero heap allocations AND zero
//! deallocations. Warm-up and control-thread operations happen outside the
//! measured closures; `test_alloc::measure_clean` initializes the allocation
//! counter TLS first.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use nes_domain::InstrumentId;
use nes_engine::{
    CancelOutcome, ChannelLevels, CommandSource, EngineContext, EngineContextFactory, EngineEvent,
    PlaybackCommand, PlaybackController, PrepareError, PreparedRealtimeContext, PreviewNoteCommand,
    PreviewRegisterWrite, PreviewStopCommand, PreviewWrites, RealtimePrepareConfig,
    ReplaceErrorKind, ReplacementPermit, ReserveError, SeekPolicy, SubmitError, Timeline,
    TimelineContextFactory, TimelineIdentity, TransportCommand, TransportState,
};
use nes_hardware::{Channel, Region};

use super::{
    ControllerShared, CpalPlaybackController, MAX_INITIAL_COMMAND_SEED_ITERATIONS,
    PendingReplacement, RecoveredFields, StartedController, StartupAtomics, prepare_seeded_context,
    seed_initial_commands,
};
use crate::test_alloc::{measure_clean, warm};
use crate::test_workloads;
use crate::{
    AudioOutputConfig, AudioSampleFormat, DeviceErrorCode, DeviceErrorState, DeviceFormatConverter,
    NegotiatedAudioFormat,
};

struct Fixed(i16);

impl EngineContext for Fixed {
    fn process_mono_frames(&mut self, output: &mut [i16], _commands: &mut dyn CommandSource) {
        output.fill(self.0);
    }

    fn position_cycle(&self) -> u64 {
        0
    }
}

fn pulse_preview_note() -> PreviewNoteCommand {
    let mut note_on = PreviewWrites::new();
    for (address, value) in [
        (0x4015, 0x01),
        (0x4000, 0xBF),
        (0x4001, 0x00),
        (0x4002, 0x80),
        (0x4003, 0x00),
    ] {
        assert!(note_on.push(PreviewRegisterWrite { address, value }));
    }
    let mut note_off = PreviewWrites::new();
    assert!(note_off.push(PreviewRegisterWrite {
        address: 0x4000,
        value: 0x90,
    }));
    PreviewNoteCommand {
        channel: Channel::Pulse1,
        instrument: InstrumentId(40),
        note_on,
        note_off,
    }
}

fn preview_stop(note: &PreviewNoteCommand) -> PreviewStopCommand {
    PreviewStopCommand {
        channel: note.channel,
        note_off: note.note_off,
    }
}

struct TrackedContext {
    inner: nes_engine::TimelineContext,
    drops: Arc<AtomicUsize>,
}

impl EngineContext for TrackedContext {
    fn process_mono_frames(&mut self, output_frames: &mut [i16], commands: &mut dyn CommandSource) {
        self.inner.process_mono_frames(output_frames, commands);
    }

    fn position_cycle(&self) -> u64 {
        self.inner.position_cycle()
    }
}

impl Drop for TrackedContext {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::Relaxed);
    }
}

fn tracked_context(
    timeline: &Timeline,
    drops: Arc<AtomicUsize>,
    sample_rate: u32,
) -> Box<dyn EngineContext> {
    Box::new(TrackedContext {
        inner: test_workloads::prepare_timeline(timeline, sample_rate),
        drops,
    })
}

fn identity(tag: u8, sample_rate: u32) -> TimelineIdentity {
    TimelineIdentity {
        content_hash: [tag; 32],
        sample_rate,
        region: Region::Ntsc,
    }
}

#[allow(clippy::too_many_arguments)]
fn headless_custom(
    active: PreparedRealtimeContext,
    channels: u16,
    converter_frames: usize,
    command_capacity: usize,
    replacement_capacity: usize,
    retirement_capacity: usize,
    event_capacity: usize,
) -> (CpalPlaybackController, ControllerShared) {
    let initial_identity = active.identity;
    let (command_tx, command_rx) = rtrb::RingBuffer::new(command_capacity);
    let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(replacement_capacity);
    let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(retirement_capacity);
    let (event_tx, event_rx) = rtrb::RingBuffer::new(event_capacity);
    let position = Arc::new(AtomicU64::new(0));
    let installed_generation = Arc::new(AtomicU64::new(0));
    let cancelled_through = Arc::new(AtomicU64::new(0));
    let last_latency_ns = Arc::new(AtomicU64::new(u64::MAX));
    let device_error_state = Arc::new(DeviceErrorState::new());
    let callback_event_drops = Arc::new(AtomicU32::new(0));
    let monitor = Arc::new(crate::monitor::MonitorState::new());
    let shared = ControllerShared {
        active: active.context,
        converter: DeviceFormatConverter::new(converter_frames, channels),
        commands: command_rx,
        replacements: replacement_rx,
        retirements: retirement_tx,
        events: event_tx,
        position: position.clone(),
        installed_generation: installed_generation.clone(),
        cancelled_through: cancelled_through.clone(),
        last_latency_ns: last_latency_ns.clone(),
        callback_event_drops: callback_event_drops.clone(),
        deferred_retirement: None,
        pending_install: None,
        monitor: monitor.clone(),
    };
    let control = super::ControlPlane {
        stream: None,
        format: NegotiatedAudioFormat {
            sample_rate: initial_identity.sample_rate,
            channels,
            sample_format: AudioSampleFormat::I16,
        },
        commands: command_tx,
        replacements: replacement_tx,
        retirements: retirement_rx,
        events: event_rx,
        control_events: std::collections::VecDeque::new(),
        identity: Some(initial_identity),
        pending: None,
        closed: false,
    };
    let controller = CpalPlaybackController {
        control: Mutex::new(control),
        position,
        installed_generation,
        cancelled_through,
        last_latency_ns,
        device_error_state,
        reported_xruns: AtomicU64::new(0),
        reported_non_xrun_errors: AtomicU64::new(0),
        queue_overflow: AtomicU32::new(0),
        callback_event_drops,
        monitor,
        current_generation: AtomicU64::new(0),
        transport: AtomicU8::new(super::transport_code(TransportState::Playing)),
        config: AudioOutputConfig::default(),
    };
    (controller, shared)
}

fn headless(
    active: PreparedRealtimeContext,
    channels: u16,
    converter_frames: usize,
) -> (CpalPlaybackController, ControllerShared) {
    headless_custom(active, channels, converter_frames, 8, 4, 4, 16)
}

fn render_blocks<T: crate::OutputSample>(
    shared: &mut ControllerShared,
    output: &mut [T],
    channels: u16,
    blocks: &[usize],
    repeats: usize,
) {
    let channels = usize::from(channels);
    for _ in 0..repeats {
        for frames in blocks {
            let samples = frames * channels;
            shared.process(&mut output[..samples]);
        }
    }
}

#[test]
fn representative_and_stress_workloads_callback_zero_alloc_and_dealloc() {
    let strict = test_workloads::strict_compiled();
    let stress = test_workloads::stress_compiled();
    // Cross one full loop range for both workloads with mixed host buffer sizes.
    let blocks = [1usize, 7, 31, 64, 65, 255, 1024, 4096, 9000];
    for (name, compiled) in [("strict", &strict), ("stress", &stress)] {
        for channels in [1u16, 2, 3] {
            let prepared =
                test_workloads::prepare_realtime(Box::new(compiled.timeline().clone()), 48_000);
            // Scratch is deliberately smaller than several host blocks so the
            // callback chunking path is exercised too.
            let (controller, mut shared) = headless(prepared, channels, 64);
            let max_samples = 9000 * usize::from(channels);
            let mut out_i16 = vec![0i16; max_samples];
            let mut out_u16 = vec![0u16; max_samples];
            let mut out_f32 = vec![0f32; max_samples];
            // Normal playback warm-up outside measurement.
            shared.process(&mut out_i16[..256 * usize::from(channels)]);

            // Pause -> silence, then Play -> normal playback through loop wrap,
            // cycling all sample formats and variable block partitions.
            controller.submit(PlaybackCommand::Pause).unwrap();
            measure_clean(&format!("{name}/pause silence/channels={channels}"), || {
                shared.process(&mut out_i16[..257 * usize::from(channels)]);
            });
            assert!(
                out_i16[..257 * usize::from(channels)]
                    .iter()
                    .all(|sample| *sample == 0),
                "{name}: paused callback output must be silence"
            );
            let paused_monitor = controller
                .latest_monitor()
                .expect("monitor stays valid during paused callback");
            assert_eq!(paused_monitor.post_mix_peak, 0);
            assert_eq!(paused_monitor.post_mix_rms, 0);
            assert_eq!(paused_monitor.channel_levels, ChannelLevels::ZERO);
            controller.submit(PlaybackCommand::Play).unwrap();

            // 6 repetitions of the mixed-block sequence total ~87k frames,
            // crossing the strict (~64.8k) and stress (~51.2k) loop-end frame
            // positions. Formats rotate across repetitions.
            let samples = 9000 * usize::from(channels);
            warm();
            let info = allocation_counter::measure(|| {
                for format_round in 0..6usize {
                    match format_round % 3 {
                        0 => render_blocks(
                            &mut shared,
                            &mut out_i16[..samples],
                            channels,
                            &blocks,
                            1,
                        ),
                        1 => render_blocks(
                            &mut shared,
                            &mut out_u16[..samples],
                            channels,
                            &blocks,
                            1,
                        ),
                        _ => render_blocks(
                            &mut shared,
                            &mut out_f32[..samples],
                            channels,
                            &blocks,
                            1,
                        ),
                    }
                }
            });
            crate::test_alloc::assert_no_alloc_or_dealloc(
                &format!("{name}/playback loop wrap/channels={channels}"),
                info,
            );
            // Nonzero audio is rendered at some point for the representative
            // and stress workloads.
            let mut any_nonzero = out_i16.iter().any(|s| *s != 0);
            any_nonzero |= out_u16.iter().any(|s| *s != 32_768);
            any_nonzero |= out_f32.iter().any(|s| *s != 0.0);
            assert!(any_nonzero, "{name}: workload produced only silence");
            // Monitoring is active through the measured zero-alloc path and
            // publishes coherent nonzero post-mix/channel observations.
            let monitor = controller
                .latest_monitor()
                .expect("active monitored callback publishes a snapshot");
            assert!(monitor.valid);
            assert!(
                monitor.post_mix_peak > 0
                    || monitor.post_mix_rms > 0
                    || monitor.channel_levels != ChannelLevels::ZERO,
                "{name}: monitoring must observe playback activity"
            );
        }
    }
}

#[test]
fn command_drain_play_pause_stop_setloop_panic_small_seek_zero_alloc_and_dealloc() {
    let compiled = test_workloads::strict_compiled();
    let prepared = test_workloads::prepare_realtime(Box::new(compiled.timeline().clone()), 48_000);
    // Small command queue to exercise saturation/overflow and recovery.
    let (controller, mut shared) = headless_custom(prepared, 2, 32, 4, 2, 4, 8);
    let mut output = [0i16; 128];
    let frames = 64usize;
    let samples = frames * 2;

    controller.submit(PlaybackCommand::Play).unwrap();
    measure_clean("command Play", || {
        shared.process(&mut output[..samples]);
    });

    let commands = [
        ("Pause", PlaybackCommand::Pause),
        ("SetLoop false", PlaybackCommand::SetLoop { enabled: false }),
        ("PanicSilence", PlaybackCommand::PanicSilence),
        ("Play", PlaybackCommand::Play),
        ("SetLoop true", PlaybackCommand::SetLoop { enabled: true }),
        (
            "Seek ResetVoices small",
            PlaybackCommand::Seek {
                cycle: 64,
                policy: SeekPolicy::ResetVoices,
            },
        ),
        (
            "Seek ReplayFromStart small",
            PlaybackCommand::Seek {
                cycle: 128,
                policy: SeekPolicy::ReplayFromStart,
            },
        ),
        ("Stop", PlaybackCommand::Stop),
        ("Play after Stop", PlaybackCommand::Play),
    ];
    for (label, command) in commands {
        controller.submit(command).unwrap();
        measure_clean(&format!("command {label}"), || {
            shared.process(&mut output[..samples]);
        });
    }

    // Queue saturation: fill capacity 4, overflow one submission, drain on the
    // callback without allocation, then recover with another measured callback.
    controller.submit(PlaybackCommand::Play).unwrap();
    controller
        .submit(PlaybackCommand::SetLoop { enabled: false })
        .unwrap();
    controller.submit(PlaybackCommand::Play).unwrap();
    controller.submit(PlaybackCommand::Pause).unwrap();
    assert_eq!(
        controller.submit(PlaybackCommand::Stop),
        Err(nes_engine::SubmitError::Full)
    );
    assert_eq!(controller.queue_overflow_count(), 1);
    measure_clean("command saturation drain", || {
        shared.process(&mut output[..samples]);
    });
    controller.submit(PlaybackCommand::Stop).unwrap();
    measure_clean("command saturation recovery", || {
        shared.process(&mut output[..samples]);
    });
    let mut events = Vec::new();
    controller.try_drain_events(&mut events);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::QueueOverflow { dropped: 1 }))
    );
}

#[test]
fn preview_commands_map_into_command_ring_and_preserve_transport_state() {
    let prepared = test_workloads::prepare_realtime(
        Box::new(
            Timeline::builder(Region::Ntsc)
                .build()
                .expect("empty timeline builds"),
        ),
        48_000,
    );
    let (controller, _shared) = headless_custom(prepared, 1, 32, 4, 4, 4, 16);
    let note = pulse_preview_note();
    let stop = preview_stop(&note);

    // Replace the control-side producer with one whose consumer this test
    // drains directly, proving the exact TransportCommand translation.
    let (command_tx, mut command_rx) = rtrb::RingBuffer::new(4);
    controller.control.lock().unwrap().commands = command_tx;

    // Preview does not alter transport and is forwarded while Playing.
    assert_eq!(controller.latest_state().transport, TransportState::Playing);
    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::PreviewNote(note)));
    assert_eq!(controller.latest_state().transport, TransportState::Playing);

    controller.submit(PlaybackCommand::Pause).unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::Pause));
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    controller
        .submit(PlaybackCommand::PreviewStop(stop))
        .unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::PreviewStop(stop)));
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    controller.submit(PlaybackCommand::Stop).unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::Stop));
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::PreviewNote(note)));
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
}

#[test]
fn preview_commands_reach_realtime_context_and_silence_without_transport_change() {
    let timeline = Timeline::builder(Region::Ntsc)
        .build()
        .expect("empty timeline builds");
    let prepared = test_workloads::prepare_realtime(Box::new(timeline), 48_000);
    let (controller, mut shared) = headless_custom(prepared, 1, 32, 8, 4, 4, 16);
    let note = pulse_preview_note();
    let stop = preview_stop(&note);
    let mut output = [0i16; 256];

    controller.submit(PlaybackCommand::Pause).unwrap();
    shared.process(&mut output);
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    assert!(output.iter().all(|sample| *sample == 0));

    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    measure_clean("preview note callback", || {
        shared.process(&mut output);
    });
    assert!(
        output.iter().any(|sample| *sample != 0),
        "preview note must be audible while transport is paused"
    );
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    controller
        .submit(PlaybackCommand::PreviewStop(stop))
        .unwrap();
    measure_clean("preview stop callback", || {
        shared.process(&mut output);
    });
    assert!(
        output.iter().all(|sample| *sample == 0),
        "preview stop must silence the preview channel"
    );
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    controller.submit(PlaybackCommand::Stop).unwrap();
    shared.process(&mut output);
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    measure_clean("preview note while stopped callback", || {
        shared.process(&mut output);
    });
    assert!(output.iter().any(|sample| *sample != 0));
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
    controller
        .submit(PlaybackCommand::PreviewStop(stop))
        .unwrap();
    measure_clean("preview stop while stopped callback", || {
        shared.process(&mut output);
    });
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
}

#[test]
fn preview_command_queue_overflow_is_bounded_and_preserves_transport() {
    let timeline = Timeline::builder(Region::Ntsc)
        .build()
        .expect("empty timeline builds");
    let prepared = test_workloads::prepare_realtime(Box::new(timeline), 48_000);
    // Command ring capacity 2: Pause + PreviewNote fit; PreviewStop overflows.
    let (controller, mut shared) = headless_custom(prepared, 1, 32, 2, 4, 4, 16);
    let note = pulse_preview_note();
    let stop = preview_stop(&note);
    let mut output = [0i16; 256];

    controller.submit(PlaybackCommand::Pause).unwrap();
    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    assert_eq!(
        controller.submit(PlaybackCommand::PreviewStop(stop)),
        Err(SubmitError::Full)
    );
    assert_eq!(controller.queue_overflow_count(), 1);
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    // Drained callback applies the queued Pause + PreviewNote without
    // changing the preserved paused transport state.
    measure_clean("preview overflow drain callback", || {
        shared.process(&mut output);
    });
    assert!(output.iter().any(|sample| *sample != 0));
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    // The ring is usable again after draining; the retried stop silences it.
    controller
        .submit(PlaybackCommand::PreviewStop(stop))
        .unwrap();
    measure_clean("preview overflow recovery callback", || {
        shared.process(&mut output);
    });
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(controller.latest_state().transport, TransportState::Paused);

    let mut events = Vec::new();
    controller.try_drain_events(&mut events);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::QueueOverflow { dropped: 1 }))
    );
}

#[test]
fn no_dmc_stop_reset_and_seek_zero_alloc_and_dealloc() {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.loop_end_cycle(200_000);
    builder.write(0, 0x4015, 0x0F);
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0);
    builder.write(1_000, 0x4002, 16);
    builder.write(2_000, 0x4006, 32);
    let timeline = builder.build().expect("no-DMC timeline builds");
    assert!(timeline.dmc_memory().is_none());

    let prepared = test_workloads::prepare_realtime(Box::new(timeline.clone()), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    let mut output = [0i16; 512];

    controller.submit(PlaybackCommand::Play).unwrap();
    measure_clean("no-DMC Play", || {
        shared.process(&mut output[..512]);
    });
    controller.submit(PlaybackCommand::Stop).unwrap();
    measure_clean("no-DMC Stop/reset", || {
        shared.process(&mut output[..512]);
    });
    assert!(
        output.iter().all(|sample| *sample == 0),
        "Stop must silence output"
    );
    controller.submit(PlaybackCommand::Play).unwrap();
    measure_clean("no-DMC Play after Stop", || {
        shared.process(&mut output[..256]);
    });
    controller
        .submit(PlaybackCommand::Seek {
            cycle: 512,
            policy: SeekPolicy::ResetVoices,
        })
        .unwrap();
    measure_clean("no-DMC Seek ResetVoices", || {
        shared.process(&mut output[..256]);
    });
    controller
        .submit(PlaybackCommand::Seek {
            cycle: 512,
            policy: SeekPolicy::ReplayFromStart,
        })
        .unwrap();
    measure_clean("no-DMC Seek ReplayFromStart", || {
        shared.process(&mut output[..256]);
    });

    // Isolate the engine context command path as well.
    let mut direct = test_workloads::prepare_timeline(&timeline, 48_000);
    let mut queue = nes_engine::CommandQueue::new(4);
    assert!(queue.push(TransportCommand::Stop));
    warm();
    let info = allocation_counter::measure(|| {
        direct.process_mono_frames(&mut output[..256], &mut queue);
    });
    crate::test_alloc::assert_no_alloc_or_dealloc("no-DMC direct TimelineContext Stop", info);
}

#[test]
fn repeated_replacement_deferred_retirement_zero_alloc_and_dealloc() {
    let strict = test_workloads::strict_compiled();
    let stress = test_workloads::stress_compiled();
    let drops = Arc::new(AtomicUsize::new(0));
    let initial_identity = identity(1, 48_000);
    let active = PreparedRealtimeContext {
        identity: initial_identity,
        context: tracked_context(strict.timeline(), drops.clone(), 48_000),
    };
    // Retirement capacity 1 forces every old context through deferred
    // retirement and control-side reclamation.
    let (controller, mut shared) = headless_custom(active, 2, 32, 8, 4, 1, 16);
    let mut output = [0i16; 128];

    for generation in 1..=6u64 {
        let timeline = if generation % 2 == 0 {
            strict.timeline()
        } else {
            stress.timeline()
        };
        let next_identity = identity(generation as u8 + 1, 48_000);
        let context = tracked_context(timeline, drops.clone(), 48_000);
        let permit = controller.reserve_replacement().unwrap();
        controller
            .replace_context(
                PreparedRealtimeContext {
                    identity: next_identity,
                    context,
                },
                permit,
            )
            .unwrap();
        let expected_before = (generation - 1) as usize;
        // Install replacement; old context moves to deferred retirement only.
        measure_clean(
            &format!("replacement install generation={generation}"),
            || {
                shared.process(&mut output[..128]);
            },
        );
        assert_eq!(
            drops.load(Ordering::Relaxed),
            expected_before,
            "old context must not be destroyed in install callback"
        );
        assert!(shared.deferred_retirement.is_some());
        // Flush deferred old context into the retirement queue.
        measure_clean(
            &format!("replacement flush generation={generation}"),
            || {
                shared.process(&mut output[..128]);
            },
        );
        assert_eq!(
            drops.load(Ordering::Relaxed),
            expected_before,
            "old context must not be destroyed in flush callback"
        );
        assert!(shared.deferred_retirement.is_none());
        assert_eq!(
            shared.installed_generation.load(Ordering::Relaxed),
            generation
        );
        // Reclaim on the control thread: deallocation happens outside callback.
        let reclaimed = controller.control.lock().unwrap().retirements.pop();
        assert!(reclaimed.is_ok());
        drop(reclaimed);
        assert_eq!(drops.load(Ordering::Relaxed), generation as usize);
    }
}

#[test]
fn retirement_queue_saturation_zero_alloc_and_dealloc_no_callback_drop() {
    let strict = test_workloads::strict_compiled();
    let drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 8, 2, 1, 8);
    // Saturate the single-slot retirement queue with a filler context.
    shared
        .retirements
        .push(Box::new(Fixed(0)))
        .expect("prefill retirement queue");
    let replacement_timeline = test_workloads::stress_compiled();
    controller
        .control
        .lock()
        .unwrap()
        .replacements
        .push(PendingReplacement {
            generation: 1,
            identity: identity(2, 48_000),
            context: tracked_context(replacement_timeline.timeline(), drops.clone(), 48_000),
            cancelled: false,
        })
        .unwrap();
    let mut output = [0i16; 16];
    measure_clean("retirement saturation install", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(shared.deferred_retirement.is_some());
    measure_clean("retirement saturation blocked flush", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(shared.deferred_retirement.is_some());
    // Control reclaims the filler, then callback can move the deferred context.
    assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
    measure_clean("retirement saturation unblocked flush", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(shared.deferred_retirement.is_none());
    let reclaimed = controller.control.lock().unwrap().retirements.pop();
    assert!(reclaimed.is_ok());
    drop(reclaimed);
    // Old active context was retired into the queue (one drop); replacement
    // context remains active and is not dropped in any callback.
    assert_eq!(drops.load(Ordering::Relaxed), 1);
}

#[test]
fn cancelled_replacement_zero_alloc_and_dealloc() {
    let strict = test_workloads::strict_compiled();
    let drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 8, 2, 1, 8);
    let cancel_identity = identity(7, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: cancel_identity,
                context: tracked_context(strict.timeline(), drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    assert_eq!(
        controller.cancel_replacement(&cancel_identity),
        nes_engine::CancelOutcome::CancellationRequested
    );
    let mut output = [0i16; 16];
    // Cancelled replacement is moved to deferred retirement; active continues.
    measure_clean("cancelled replacement defer", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(shared.deferred_retirement.is_some());
    measure_clean("cancelled replacement flush", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(shared.deferred_retirement.is_none());
    let reclaimed = controller.control.lock().unwrap().retirements.pop();
    assert!(reclaimed.is_ok());
    drop(reclaimed);
    assert_eq!(drops.load(Ordering::Relaxed), 1);
}

#[test]
fn replacement_queue_saturation_callback_zero_alloc_and_dealloc() {
    let strict = test_workloads::strict_compiled();
    let drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 8, 1, 2, 8);
    // Saturate the single-slot replacement queue.
    controller
        .control
        .lock()
        .unwrap()
        .replacements
        .push(PendingReplacement {
            generation: 0,
            identity: identity(0xEE, 48_000),
            context: Box::new(Fixed(5)),
            cancelled: false,
        })
        .unwrap();
    let permit = controller.reserve_replacement().unwrap();
    let replacement = PreparedRealtimeContext {
        identity: identity(2, 48_000),
        context: Box::new(Fixed(9)),
    };
    let error = controller
        .replace_context(replacement, permit)
        .expect_err("full replacement queue fails explicitly");
    assert_eq!(error.kind, nes_engine::ReplaceErrorKind::QueueFull);
    let mut output = [0i16; 16];
    measure_clean("replacement saturation drain", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(output.iter().all(|sample| *sample == 5));
    measure_clean("replacement saturation flush", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
    // Dropping the popped old tracked context happened off-callback.
    assert_eq!(drops.load(Ordering::Relaxed), 1);

    // Retry the returned context/permit after space is available; callback
    // installation once more allocates/deallocates nothing and drops nothing.
    controller
        .replace_context(error.replacement, error.permit)
        .expect("retry succeeds after queue drains");
    measure_clean("replacement retry install", || {
        shared.process(&mut output[..16]);
    });
    assert!(output.iter().all(|sample| *sample == 9));
    measure_clean("replacement retry flush", || {
        shared.process(&mut output[..16]);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 1);
}

#[test]
fn cancelled_generation_watermark_blocks_older_cancelled_replacements_until_newer_installs() {
    let strict = test_workloads::strict_compiled();
    let drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 8, 4, 4, 8);
    let mut output = [0i16; 16];

    let id1 = identity(2, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: id1,
                context: tracked_context(strict.timeline(), drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    assert_eq!(
        controller.cancel_replacement(&id1),
        CancelOutcome::CancellationRequested
    );

    let id2 = identity(3, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: id2,
                context: tracked_context(strict.timeline(), drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    assert_eq!(
        controller.cancel_replacement(&id2),
        CancelOutcome::CancellationRequested
    );

    // Both cancelled generations were queued before the callback pops gen1.
    measure_clean("watermark gen1 pop", || {
        shared.process(&mut output);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert_eq!(shared.installed_generation.load(Ordering::Relaxed), 0);
    measure_clean("watermark gen1 flush/gen2 pop", || {
        shared.process(&mut output);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    assert_eq!(shared.installed_generation.load(Ordering::Relaxed), 0);
    assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
    assert_eq!(drops.load(Ordering::Relaxed), 1);
    measure_clean("watermark gen2 flush", || {
        shared.process(&mut output);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 1);
    assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
    assert_eq!(drops.load(Ordering::Relaxed), 2);

    // A later generation above the watermark installs normally.
    let id3 = identity(4, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: id3,
                context: tracked_context(strict.timeline(), drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    measure_clean("watermark gen3 install", || {
        shared.process(&mut output);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 2);
    assert_eq!(shared.installed_generation.load(Ordering::Relaxed), 3);
    measure_clean("watermark gen3 flush old active", || {
        shared.process(&mut output);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 2);
    assert!(controller.control.lock().unwrap().retirements.pop().is_ok());
    assert_eq!(drops.load(Ordering::Relaxed), 3);
    let state = controller.latest_state();
    assert_eq!(state.identity, Some(id3));
    assert_eq!(state.generation, 3);
}

#[test]
fn callback_event_ring_saturation_is_bounded_alloc_free_and_reports_overflow() {
    let strict = test_workloads::strict_compiled();
    let active_drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), active_drops.clone(), 48_000),
    };
    // Event ring capacity 2; replacement/retirement queues are large enough
    // that saturation is specifically the callback event ring.
    let (controller, mut shared) = headless_custom(active, 1, 16, 8, 8, 8, 2);
    let mut output = [0i16; 16];
    for generation in 1..=5u64 {
        let replacement_identity = identity(generation as u8 + 1, 48_000);
        let permit = controller.reserve_replacement().unwrap();
        controller
            .replace_context(
                PreparedRealtimeContext {
                    identity: replacement_identity,
                    context: Box::new(Fixed(generation as i16)),
                },
                permit,
            )
            .unwrap();
        measure_clean("event saturation install", || {
            shared.process(&mut output);
        });
        assert!(output.iter().all(|sample| *sample == generation as i16));
        measure_clean("event saturation flush", || {
            shared.process(&mut output);
        });
        assert_eq!(active_drops.load(Ordering::Relaxed), 0);
    }
    // Five installs, two ring slots: three events dropped and counted.
    assert_eq!(controller.queue_overflow_count(), 3);
    let mut events = Vec::new();
    let drain = controller.try_drain_events(&mut events);
    assert_eq!(drain.remaining, 0);
    let overflow = events.iter().find_map(|event| match event {
        EngineEvent::QueueOverflow { dropped } => Some(*dropped),
        _ => None,
    });
    assert_eq!(overflow, Some(3));
    let installed_count = events
        .iter()
        .filter(|event| matches!(event, EngineEvent::SnapshotInstalled(_)))
        .count();
    assert_eq!(installed_count, 2);
    assert_eq!(controller.queue_overflow_count(), 0);
    let mut second = Vec::new();
    let drain = controller.try_drain_events(&mut second);
    assert_eq!(drain.drained, 0);
    assert_eq!(drain.remaining, 0);
    // Old active contexts remain reclaimable off-callback without drops in RT.
    while controller.control.lock().unwrap().retirements.pop().is_ok() {}
    assert_eq!(active_drops.load(Ordering::Relaxed), 1);
}

#[test]
fn recovery_detach_reclaims_preserves_pending_cancellation_and_install_swaps_fields() {
    let strict = test_workloads::strict_compiled();
    let active_drops = Arc::new(AtomicUsize::new(0));
    let queued_drops = Arc::new(AtomicUsize::new(0));
    let retire_drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), active_drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 4, 4, 4, 8);
    controller.position.store(123_456, Ordering::Release);
    controller.last_latency_ns.store(999, Ordering::Relaxed);

    let queued_identity = identity(2, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: queued_identity,
                context: tracked_context(strict.timeline(), queued_drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    shared
        .retirements
        .push(tracked_context(
            strict.timeline(),
            retire_drops.clone(),
            48_000,
        ))
        .unwrap();
    let old_event_identity = identity(0x55, 48_000);
    shared
        .events
        .push(EngineEvent::SnapshotInstalled(old_event_identity))
        .unwrap();

    let mut control = controller.control.lock().unwrap();
    let last_position = controller.detach_for_recovery(&mut control);
    assert_eq!(last_position, 123_456);
    assert_eq!(controller.position.load(Ordering::Relaxed), 123_456);
    assert_eq!(retire_drops.load(Ordering::Relaxed), 1);
    assert!(control.pending.is_none());
    assert_eq!(controller.last_callback_latency_ns(), None);
    assert!(control.control_events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotInstalled(installed) if *installed == old_event_identity
    )));
    assert!(control.control_events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotCancelled(cancelled) if *cancelled == queued_identity
    )));

    // Install a replacement stream's fields atomically. Keep the peer halves
    // alive to observe that the new rings are usable after the swap.
    controller
        .device_error_state
        .record(&cpal::Error::new(cpal::ErrorKind::Xrun));
    assert_eq!(controller.device_error(), Some(DeviceErrorCode::Xrun));
    let (command_tx, mut command_rx) = rtrb::RingBuffer::new(4);
    let (replacement_tx, replacement_rx) = rtrb::RingBuffer::new(2);
    let (retirement_tx, retirement_rx) = rtrb::RingBuffer::new(2);
    let (mut event_tx, event_rx) = rtrb::RingBuffer::new(4);
    let new_identity = identity(9, 44_100);
    let new_format = NegotiatedAudioFormat {
        sample_rate: 44_100,
        channels: 2,
        sample_format: AudioSampleFormat::F32,
    };
    controller.install_recovered_fields(
        &mut control,
        RecoveredFields {
            format: new_format,
            command_tx,
            replacement_tx,
            retirement_rx,
            event_rx,
            identity: new_identity,
        },
    );
    assert!(!control.closed);
    assert_eq!(control.format, new_format);
    assert_eq!(control.identity, Some(new_identity));
    assert_eq!(controller.device_error(), None);
    assert_eq!(controller.xrun_count(), 1);
    drop(control);

    assert_eq!(controller.negotiated_format(), new_format);
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    assert_eq!(controller.latest_state().identity, Some(new_identity));
    assert_eq!(controller.latest_state().position_cycle, 123_456);
    controller.submit(PlaybackCommand::Play).unwrap();
    assert_eq!(command_rx.pop(), Ok(TransportCommand::Play));
    event_tx
        .push(EngineEvent::SnapshotInstalled(new_identity))
        .unwrap();
    let mut events = Vec::new();
    controller.try_drain_events(&mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotInstalled(installed) if *installed == new_identity
    )));
    drop(replacement_rx);
    drop(retirement_tx);
    drop(event_tx);
    drop(command_rx);
    drop(shared);
    assert_eq!(active_drops.load(Ordering::Relaxed), 1);
    assert_eq!(queued_drops.load(Ordering::Relaxed), 1);
    assert_eq!(retire_drops.load(Ordering::Relaxed), 1);
}

#[test]
fn recovery_failure_fails_closed_without_stale_usable_rings() {
    let strict = test_workloads::strict_compiled();
    let active_drops = Arc::new(AtomicUsize::new(0));
    let queued_drops = Arc::new(AtomicUsize::new(0));
    let retire_drops = Arc::new(AtomicUsize::new(0));
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), active_drops.clone(), 48_000),
    };
    let (controller, mut shared) = headless_custom(active, 1, 16, 4, 4, 4, 8);
    controller.position.store(4_242, Ordering::Release);
    let queued_identity = identity(2, 48_000);
    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: queued_identity,
                context: tracked_context(strict.timeline(), queued_drops.clone(), 48_000),
            },
            permit,
        )
        .unwrap();
    shared
        .retirements
        .push(tracked_context(
            strict.timeline(),
            retire_drops.clone(),
            48_000,
        ))
        .unwrap();
    let old_event_identity = identity(0x66, 48_000);
    shared
        .events
        .push(EngineEvent::SnapshotInstalled(old_event_identity))
        .unwrap();
    // Drop the old callback side before recovery; old active/queued contexts
    // are reclaimed on this control thread when the old rings are replaced.
    drop(shared);
    assert_eq!(active_drops.load(Ordering::Relaxed), 1);

    let config = AudioOutputConfig {
        device: Some("chipcomposer-missing-recovery-device".to_owned()),
        ..AudioOutputConfig::default()
    };
    let result = controller.recover_device(
        &config,
        Box::new(strict.timeline().clone()),
        TimelineContextFactory,
    );
    assert!(matches!(result, Err(crate::AudioOutputError::NoDevice)));
    assert_eq!(queued_drops.load(Ordering::Relaxed), 1);
    assert_eq!(retire_drops.load(Ordering::Relaxed), 1);
    assert!(controller.control.lock().unwrap().closed);
    let state = controller.latest_state();
    assert_eq!(state.transport, TransportState::Stopped);
    assert_eq!(state.identity, None);
    assert_eq!(state.position_cycle, 4_242);
    assert_eq!(
        controller.negotiated_format(),
        NegotiatedAudioFormat {
            sample_rate: 0,
            channels: 0,
            sample_format: AudioSampleFormat::I16,
        }
    );
    assert_eq!(controller.last_callback_latency_ns(), None);
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Closed)
    );
    assert_eq!(
        controller.reserve_replacement().unwrap_err(),
        ReserveError::Busy
    );
    let returned_identity = identity(9, 48_000);
    let error = controller
        .replace_context(
            PreparedRealtimeContext {
                identity: returned_identity,
                context: Box::new(Fixed(1)),
            },
            ReplacementPermit::new(1),
        )
        .unwrap_err();
    assert_eq!(error.kind, ReplaceErrorKind::Closed);
    assert_eq!(error.replacement.identity, returned_identity);
    assert_eq!(
        controller.cancel_replacement(&returned_identity),
        CancelOutcome::NotPending
    );
    let mut events = Vec::new();
    let drain = controller.try_drain_events(&mut events);
    assert_eq!(drain.remaining, 0);
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotInstalled(installed) if *installed == old_event_identity
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::SnapshotCancelled(cancelled) if *cancelled == queued_identity
    )));
    // Recovery remains retryable, but stays fail-closed while it fails.
    let retry = controller.recover_device(
        &config,
        Box::new(strict.timeline().clone()),
        TimelineContextFactory,
    );
    assert!(matches!(retry, Err(crate::AudioOutputError::NoDevice)));
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Closed)
    );
}

#[test]
fn poisoned_control_plane_fails_closed_explicitly() {
    let strict = test_workloads::strict_compiled();
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: tracked_context(strict.timeline(), Arc::new(AtomicUsize::new(0)), 48_000),
    };
    let (controller, shared) = headless_custom(active, 1, 16, 4, 4, 4, 8);
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = controller.control.lock().unwrap();
            panic!("poison controller control mutex");
        });
        assert!(handle.join().is_err());
    });
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Closed)
    );
    assert_eq!(
        controller.reserve_replacement().unwrap_err(),
        ReserveError::Busy
    );
    let returned_identity = identity(7, 48_000);
    let error = controller
        .replace_context(
            PreparedRealtimeContext {
                identity: returned_identity,
                context: Box::new(Fixed(2)),
            },
            ReplacementPermit::new(1),
        )
        .unwrap_err();
    assert_eq!(error.kind, ReplaceErrorKind::Closed);
    assert_eq!(error.replacement.identity, returned_identity);
    assert_eq!(
        controller.negotiated_format(),
        NegotiatedAudioFormat {
            sample_rate: 0,
            channels: 0,
            sample_format: AudioSampleFormat::I16,
        }
    );
    assert_eq!(controller.latest_state().identity, None);
    let mut events = Vec::new();
    let drain = controller.try_drain_events(&mut events);
    assert_eq!(drain.drained, 0);
    assert_eq!(drain.remaining, 0);
    let config = AudioOutputConfig {
        device: Some("chipcomposer-poisoned-recovery-device".to_owned()),
        ..AudioOutputConfig::default()
    };
    let result = controller.recover_device(
        &config,
        Box::new(strict.timeline().clone()),
        TimelineContextFactory,
    );
    assert!(matches!(result, Err(crate::AudioOutputError::Device(_))));
    drop(shared);
}

struct StalledContext {
    calls: Arc<AtomicUsize>,
}

impl EngineContext for StalledContext {
    fn process_mono_frames(&mut self, _output: &mut [i16], _commands: &mut dyn CommandSource) {
        self.calls.fetch_add(1, Ordering::Relaxed);
    }

    fn position_cycle(&self) -> u64 {
        0
    }
}

struct StalledFactory {
    calls: Arc<AtomicUsize>,
}

impl EngineContextFactory for StalledFactory {
    fn prepare(
        &self,
        _timeline: Box<Timeline>,
        config: &RealtimePrepareConfig,
    ) -> Result<PreparedRealtimeContext, PrepareError> {
        Ok(PreparedRealtimeContext {
            identity: TimelineIdentity {
                content_hash: [0; 32],
                sample_rate: config.sample_rate,
                region: Region::Ntsc,
            },
            context: Box::new(StalledContext {
                calls: self.calls.clone(),
            }),
        })
    }
}

fn open_stalled_seed<F: EngineContextFactory>(
    _config: &AudioOutputConfig,
    timeline: Box<Timeline>,
    factory: F,
    _atomics: StartupAtomics,
    initial_commands: &[TransportCommand],
) -> Result<StartedController, crate::AudioOutputError> {
    let _ = prepare_seeded_context(timeline, factory, 48_000, initial_commands)?;
    Err(crate::AudioOutputError::BuildStream(
        "stalled seed unexpectedly completed".to_owned(),
    ))
}

#[test]
fn stalled_context_seed_is_bounded_and_start_recovery_fail_closed() {
    let commands = [
        TransportCommand::Seek {
            cycle: 1_000,
            policy: SeekPolicy::ResetVoices,
        },
        TransportCommand::Pause,
    ];
    let calls = Arc::new(AtomicUsize::new(0));
    let mut stalled = StalledContext {
        calls: calls.clone(),
    };
    let error = seed_initial_commands(&mut stalled, &commands)
        .expect_err("stalled context must hit the bounded seed guard");
    match error {
        crate::AudioOutputError::BuildStream(message) => {
            assert!(message.contains("bounded iterations"), "{message}");
        }
        other => panic!("expected typed BuildStream error, got {other:?}"),
    }
    assert_eq!(
        calls.load(Ordering::Relaxed),
        MAX_INITIAL_COMMAND_SEED_ITERATIONS
    );

    let timeline = Timeline::builder(Region::Ntsc)
        .build()
        .expect("empty timeline builds");
    let start_calls = Arc::new(AtomicUsize::new(0));
    let start_result = CpalPlaybackController::start_with_opener(
        &AudioOutputConfig::default(),
        Box::new(timeline.clone()),
        StalledFactory {
            calls: start_calls.clone(),
        },
        open_stalled_seed::<StalledFactory>,
    );
    match start_result {
        Err(crate::AudioOutputError::BuildStream(message)) => {
            assert!(message.contains("bounded iterations"), "{message}");
        }
        Err(other) => panic!("expected typed BuildStream error from start, got {other:?}"),
        Ok(_) => panic!("start unexpectedly succeeded with stalled context"),
    }
    assert_eq!(
        start_calls.load(Ordering::Relaxed),
        MAX_INITIAL_COMMAND_SEED_ITERATIONS
    );

    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: Box::new(Fixed(0)),
    };
    let (controller, shared) = headless_custom(active, 1, 16, 4, 4, 4, 8);
    controller.position.store(1_234, Ordering::Release);
    controller.last_latency_ns.store(999, Ordering::Relaxed);
    let recovery_calls = Arc::new(AtomicUsize::new(0));
    let recovery_result = controller.recover_device_with(
        &AudioOutputConfig::default(),
        Box::new(timeline),
        StalledFactory {
            calls: recovery_calls.clone(),
        },
        open_stalled_seed::<StalledFactory>,
    );
    match recovery_result {
        Err(crate::AudioOutputError::BuildStream(message)) => {
            assert!(message.contains("bounded iterations"), "{message}");
        }
        Err(other) => panic!("expected typed BuildStream error from recovery, got {other:?}"),
        Ok(()) => panic!("recovery unexpectedly succeeded with stalled context"),
    }
    assert_eq!(
        recovery_calls.load(Ordering::Relaxed),
        MAX_INITIAL_COMMAND_SEED_ITERATIONS
    );
    assert!(controller.control.lock().unwrap().closed);
    let state = controller.latest_state();
    assert_eq!(state.transport, TransportState::Stopped);
    assert_eq!(state.identity, None);
    assert_eq!(state.position_cycle, 1_234);
    assert_eq!(
        controller.negotiated_format(),
        NegotiatedAudioFormat {
            sample_rate: 0,
            channels: 0,
            sample_format: AudioSampleFormat::I16,
        }
    );
    assert_eq!(controller.last_callback_latency_ns(), None);
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Closed)
    );
    assert_eq!(
        controller.reserve_replacement().unwrap_err(),
        ReserveError::Busy
    );
    drop(shared);
}

#[test]
fn seed_initial_commands_rejects_unsupported_replay_initial_seek() {
    let strict = test_workloads::strict_compiled();
    let mut context = test_workloads::prepare_timeline(strict.timeline(), 48_000);
    let error = seed_initial_commands(
        &mut context,
        &[
            TransportCommand::Seek {
                cycle: 100,
                policy: SeekPolicy::ReplayFromStart,
            },
            TransportCommand::Pause,
        ],
    )
    .expect_err("generic ReplayFromStart initial seeding must fail closed");
    match error {
        crate::AudioOutputError::BuildStream(message) => {
            assert!(message.contains("ReplayFromStart"), "{message}");
        }
        other => panic!("expected typed BuildStream error, got {other:?}"),
    }
    assert_eq!(context.position_cycle(), 0);
}

#[test]
fn seed_initial_commands_preapplies_play_and_recovery_seek_off_rt() {
    let strict = test_workloads::strict_compiled();
    let timeline = strict.timeline();
    let mut start = test_workloads::prepare_timeline(timeline, 48_000);
    let position = seed_initial_commands(&mut start, &[TransportCommand::Play])
        .expect("play seeding succeeds");
    assert_eq!(position, 0);
    assert_eq!(start.position_cycle(), 0);
    assert!(!start.is_paused());

    let target = 2_000_000u64;
    let mut recovered = test_workloads::prepare_timeline(timeline, 48_000);
    let position = seed_initial_commands(
        &mut recovered,
        &[
            TransportCommand::Seek {
                cycle: target,
                policy: SeekPolicy::ResetVoices,
            },
            TransportCommand::Pause,
        ],
    )
    .expect("recovery seeding succeeds");
    assert_eq!(position, target);
    assert_eq!(recovered.position_cycle(), target);
    assert!(recovered.is_paused());
    let mut direct = test_workloads::prepare_timeline(timeline, 48_000);
    direct.seek_with_policy(target, SeekPolicy::ResetVoices);
    assert_eq!(recovered.digital_state(), direct.digital_state());
}

fn monitor_pulse_timeline() -> Timeline {
    let mut builder = Timeline::builder(Region::Ntsc);
    builder.write(0, 0x4015, 0x01);
    builder.write(0, 0x4000, 0xBF);
    builder.write(0, 0x4002, 8);
    builder.write(0, 0x4003, 0x00);
    builder.build().expect("monitor pulse timeline builds")
}

fn normalized_peak_rms(frames: &[i16]) -> (u16, u16) {
    let mut peak = 0u64;
    let mut sum_squares = 0u64;
    for sample in frames {
        let magnitude = u64::from(sample.unsigned_abs());
        peak = peak.max(magnitude);
        sum_squares = sum_squares.saturating_add(magnitude.saturating_mul(magnitude));
    }
    if frames.is_empty() {
        return (0, 0);
    }
    let normalize =
        |amplitude: u64| ((amplitude.min(32_768) * u64::from(u16::MAX)) / 32_768) as u16;
    let mean_square = sum_squares / frames.len() as u64;
    let mut root = (mean_square as f64).sqrt() as u64;
    while (root + 1).saturating_mul(root + 1) <= mean_square {
        root += 1;
    }
    while root.saturating_mul(root) > mean_square {
        root -= 1;
    }
    (normalize(peak), normalize(root))
}

#[test]
fn monitor_callback_reports_post_mix_and_channel_levels_matching_output() {
    let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
    // Scratch chunk smaller than host callback to exercise multi-chunk merge.
    let (controller, mut shared) = headless(prepared, 1, 64);
    let mut output = [0i16; 256];
    shared.process(&mut output);
    let snapshot = controller
        .latest_monitor()
        .expect("real TimelineContext callback publishes monitor snapshot");
    assert!(snapshot.valid);
    assert_eq!(snapshot.generation, 0);
    assert_eq!(snapshot.stream_epoch, 0);
    assert!(snapshot.sequence > 0);
    let (peak, rms) = normalized_peak_rms(&output);
    assert_eq!(snapshot.post_mix_peak, peak);
    assert_eq!(snapshot.post_mix_rms, rms);
    assert!(snapshot.post_mix_peak > 0);
    assert!(snapshot.post_mix_rms > 0);
    assert_eq!(snapshot.channel_levels.pulse1, u16::MAX);
    assert_eq!(snapshot.channel_levels.pulse2, 0);
    // Triangle reset baseline (15/15) is still present even though the
    // timeline only drives pulse 1.
    assert_eq!(snapshot.channel_levels.triangle, u16::MAX);
    assert_eq!(snapshot.channel_levels.noise, 0);
    assert_eq!(snapshot.channel_levels.dmc, 0);
}

#[test]
fn monitor_silence_paths_publish_zero_post_mix_and_channel_levels() {
    for command in [
        PlaybackCommand::Pause,
        PlaybackCommand::Stop,
        PlaybackCommand::PanicSilence,
    ] {
        let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
        let (controller, mut shared) = headless(prepared, 1, 32);
        controller.submit(command).unwrap();
        let mut output = [0i16; 64];
        shared.process(&mut output);
        assert!(
            output.iter().all(|sample| *sample == 0),
            "{command:?}: output must be silent"
        );
        let snapshot = controller
            .latest_monitor()
            .expect("silence callback still publishes a valid zero snapshot");
        assert!(snapshot.valid);
        assert_eq!(snapshot.post_mix_peak, 0, "{command:?}");
        assert_eq!(snapshot.post_mix_rms, 0, "{command:?}");
        assert_eq!(snapshot.channel_levels, ChannelLevels::ZERO, "{command:?}");
    }
}

#[test]
fn monitor_pending_seek_and_preview_paths_report_expected_levels() {
    // Pending seek: silence and zero engine channel levels without preview.
    let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    controller
        .submit(PlaybackCommand::Seek {
            cycle: 2_000_123,
            policy: SeekPolicy::ResetVoices,
        })
        .unwrap();
    let mut output = [0i16; 64];
    shared.process(&mut output);
    assert!(output.iter().all(|sample| *sample == 0));
    let seek_snapshot = controller.latest_monitor().expect("pending-seek snapshot");
    assert_eq!(seek_snapshot.post_mix_peak, 0);
    assert_eq!(seek_snapshot.post_mix_rms, 0);
    assert_eq!(seek_snapshot.channel_levels, ChannelLevels::ZERO);

    // Preview note on a paused timeline reports preview channel activity even
    // though the main timeline transport is frozen; PreviewStop returns zero.
    let timeline = Timeline::builder(Region::Ntsc)
        .build()
        .expect("empty timeline builds");
    let prepared = test_workloads::prepare_realtime(Box::new(timeline), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    let note = pulse_preview_note();
    let stop = preview_stop(&note);
    controller.submit(PlaybackCommand::Pause).unwrap();
    controller
        .submit(PlaybackCommand::PreviewNote(note))
        .unwrap();
    let mut preview_output = [0i16; 128];
    shared.process(&mut preview_output);
    assert!(preview_output.iter().any(|sample| *sample != 0));
    let preview_snapshot = controller.latest_monitor().expect("preview snapshot");
    assert!(preview_snapshot.post_mix_peak > 0);
    assert!(preview_snapshot.post_mix_rms > 0);
    assert!(preview_snapshot.channel_levels.pulse1 > 0);
    assert_eq!(preview_snapshot.channel_levels.pulse2, 0);
    assert_eq!(preview_snapshot.channel_levels.triangle, u16::MAX);
    assert_eq!(preview_snapshot.channel_levels.noise, 0);
    assert_eq!(preview_snapshot.channel_levels.dmc, 0);
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    assert_eq!(controller.latest_state().position_cycle, 0);

    controller
        .submit(PlaybackCommand::PreviewStop(stop))
        .unwrap();
    shared.process(&mut preview_output);
    assert!(preview_output.iter().all(|sample| *sample == 0));
    let stopped_snapshot = controller
        .latest_monitor()
        .expect("stopped preview snapshot");
    assert_eq!(stopped_snapshot.post_mix_peak, 0);
    assert_eq!(stopped_snapshot.post_mix_rms, 0);
    assert_eq!(stopped_snapshot.channel_levels, ChannelLevels::ZERO);
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    assert_eq!(controller.latest_state().position_cycle, 0);
}

#[test]
fn monitor_replacement_publishes_new_generation_and_stale_snapshot_is_not_current() {
    let active = PreparedRealtimeContext {
        identity: identity(1, 48_000),
        context: Box::new(Fixed(1_000)),
    };
    let (controller, mut shared) = headless(active, 1, 32);
    let mut output = [0i16; 16];
    shared.process(&mut output);
    let old_snapshot = controller.latest_monitor().expect("initial snapshot");
    assert_eq!(old_snapshot.generation, 0);
    assert!(old_snapshot.post_mix_peak > 0);
    assert_eq!(old_snapshot.channel_levels, ChannelLevels::ZERO);
    let old_sequence = old_snapshot.sequence;

    let permit = controller.reserve_replacement().unwrap();
    controller
        .replace_context(
            PreparedRealtimeContext {
                identity: identity(2, 48_000),
                context: Box::new(Fixed(i16::MIN)),
            },
            permit,
        )
        .unwrap();
    shared.process(&mut output);
    assert!(output.iter().all(|sample| *sample == i16::MIN));
    let new_snapshot = controller
        .latest_monitor()
        .expect("replacement callback publishes snapshot");
    assert_eq!(new_snapshot.generation, 1);
    assert_eq!(new_snapshot.stream_epoch, old_snapshot.stream_epoch);
    assert!(new_snapshot.sequence > old_sequence);
    assert_eq!(new_snapshot.post_mix_peak, u16::MAX);
    assert_eq!(new_snapshot.post_mix_rms, u16::MAX);
    assert_ne!(old_snapshot.generation, new_snapshot.generation);
    assert_eq!(
        controller.latest_state().generation,
        new_snapshot.generation
    );

    // If the installed generation advances before the next coherent
    // publication, the old snapshot is not reported as current.
    controller.installed_generation.store(2, Ordering::Release);
    assert_eq!(controller.latest_monitor(), None);
}

#[test]
fn monitor_invalidates_and_bumps_epoch_on_detach_and_fail_closed() {
    // detach_for_recovery invalidates after stopping the old stream.
    let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    let mut output = [0i16; 64];
    shared.process(&mut output);
    assert!(controller.latest_monitor().is_some());
    assert_eq!(controller.monitor.stream_epoch(), 0);
    {
        let mut control = controller.control.lock().unwrap();
        let _ = controller.detach_for_recovery(&mut control);
    }
    assert_eq!(controller.latest_monitor(), None);
    assert_eq!(controller.monitor.stream_epoch(), 1);
    // A new-stream callback publishes valid data under the bumped epoch.
    shared.process(&mut output);
    let new_epoch_snapshot = controller
        .latest_monitor()
        .expect("new epoch callback publishes valid snapshot");
    assert_eq!(new_epoch_snapshot.stream_epoch, 1);
    assert!(new_epoch_snapshot.valid);

    // fail_closed also clears/invalidates and bumps epoch.
    let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    shared.process(&mut output);
    assert_eq!(controller.monitor.stream_epoch(), 0);
    assert!(controller.latest_monitor().is_some());
    {
        let mut control = controller.control.lock().unwrap();
        controller.fail_closed(&mut control);
    }
    assert_eq!(controller.latest_monitor(), None);
    assert_eq!(controller.monitor.stream_epoch(), 1);
}

#[test]
fn transient_xrun_does_not_invalidate_or_clear_monitor() {
    let prepared = test_workloads::prepare_realtime(Box::new(monitor_pulse_timeline()), 48_000);
    let (controller, mut shared) = headless(prepared, 1, 32);
    let mut output = [0i16; 128];
    shared.process(&mut output);
    let before = controller.latest_monitor().expect("initial snapshot");
    controller
        .device_error_state
        .record(&cpal::Error::new(cpal::ErrorKind::Xrun));
    assert_eq!(controller.device_error(), Some(DeviceErrorCode::Xrun));
    assert_eq!(controller.xrun_count(), 1);
    let after = controller
        .latest_monitor()
        .expect("transient XRun must not invalidate monitor");
    assert_eq!(after, before);
    assert_eq!(controller.monitor.stream_epoch(), before.stream_epoch);
    assert!(after.valid);
}
