//! Mock playback controller behavior tests.
//!
//! 2026-12-26 C2-D2/C2-D3: empty-timeline stepping now expects the deterministic
//! triangle held-DAC reset baseline (`TRIANGLE_SEQUENCE[0] = 15`) rather than
//! silence after the approved triangle reset correction.

use nes_engine::{
    ChannelLevels, EngineContextFactory, EngineEvent, MockPlaybackController, MonitorSnapshot,
    PlaybackCommand, PlaybackController, RealtimePrepareConfig, RenderingMode, ReserveError,
    SubmitError, Timeline, TimelineContextFactory, TransportState,
};
use nes_hardware::Region;

fn prepared() -> nes_engine::PreparedRealtimeContext {
    let timeline = Timeline::builder(Region::Ntsc).build().unwrap();
    TimelineContextFactory
        .prepare(
            Box::new(timeline),
            &RealtimePrepareConfig {
                sample_rate: 44_100,
                loop_enabled: true,
                rendering_mode: RenderingMode::Trace,
            },
        )
        .unwrap()
}

#[test]
fn commands_are_bounded_recorded_and_reported() {
    let controller = MockPlaybackController::new(2, 8);
    assert_eq!(controller.submit(PlaybackCommand::Play), Ok(()));
    assert_eq!(controller.submit(PlaybackCommand::Pause), Ok(()));
    assert_eq!(
        controller.submit(PlaybackCommand::Stop),
        Err(SubmitError::Full)
    );
    assert_eq!(controller.queued_commands(), 2);
    assert_eq!(
        controller.take_commands(),
        vec![PlaybackCommand::Play, PlaybackCommand::Pause]
    );

    controller.set_inject_full(true);
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Full)
    );
    controller.set_inject_full(false);
    controller.close();
    assert_eq!(
        controller.submit(PlaybackCommand::Play),
        Err(SubmitError::Closed)
    );
}

#[test]
fn replacement_reservation_is_generation_safe() {
    let controller = MockPlaybackController::new(4, 8);
    let first = prepared();
    let identity = first.identity;
    let permit = controller.reserve_replacement().unwrap();
    assert!(matches!(
        controller.reserve_replacement(),
        Err(ReserveError::Busy)
    ));
    controller
        .replace_context(first, permit)
        .expect("valid replacement");

    let state = controller.latest_state();
    assert_eq!(state.identity, Some(identity));
    assert!(state.generation >= 1);

    let mut events = Vec::new();
    let drain = controller.try_drain_events(&mut events);
    assert_eq!(drain.remaining, 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::SnapshotInstalled(_)))
    );
}

#[test]
fn cancellation_clears_the_pending_reservation() {
    let controller = MockPlaybackController::new(4, 8);
    let prepared = prepared();
    let identity = prepared.identity;
    let _permit = controller.reserve_replacement().unwrap();
    assert_eq!(
        controller.cancel_replacement(&identity),
        nes_engine::CancelOutcome::CancellationRequested
    );
    assert!(controller.reserve_replacement().is_ok());
    controller.script_state(TransportState::Playing, 1234);
    assert_eq!(controller.latest_state().transport, TransportState::Playing);
    assert_eq!(controller.latest_state().position_cycle, 1234);
    controller.advance_position(10);
    assert_eq!(controller.latest_state().position_cycle, 1244);
}

#[test]
fn injected_events_are_drained() {
    let controller = MockPlaybackController::new(2, 4);
    controller.inject_event(EngineEvent::Position { cycle: 50 });
    controller.inject_event(EngineEvent::Underrun { count: 2 });
    let mut events = Vec::new();
    let drain = controller.try_drain_events(&mut events);
    assert_eq!(drain.drained, 2);
    assert_eq!(
        events,
        vec![
            EngineEvent::Position { cycle: 50 },
            EngineEvent::Underrun { count: 2 }
        ]
    );
}

#[test]
fn prepared_context_can_be_stepped_through_the_mock_boundary() {
    let mut context = prepared().context;
    let mut output = [0i16; 32];
    let mut commands = nes_engine::NullCommandSource;
    context.process_mono_frames(&mut output, &mut commands);
    // C2-D3 selects deterministic triangle reset phase 0 with held DAC output
    // 15. An empty timeline therefore has a nonzero constant reset baseline
    // from the triangle channel, not silence; all other channels remain zero.
    let reset_baseline = nes_apu::mix_channels(0, 0, nes_hardware::TRIANGLE_SEQUENCE[0], 0, 0);
    assert_ne!(
        reset_baseline, 0,
        "triangle held-DAC reset baseline is nonzero"
    );
    assert!(
        output.iter().all(|sample| *sample == reset_baseline),
        "unexpected empty-timeline reset sample; expected {reset_baseline}, got {output:?}"
    );
}

#[test]
fn repeated_replacements_advance_generation_and_clear_reservation() {
    let controller = MockPlaybackController::new(8, 32);
    let mut last_identity = None;
    for generation in 1..=5u64 {
        let prepared = prepared();
        let identity = prepared.identity;
        let permit = controller.reserve_replacement().unwrap();
        assert_eq!(permit.generation(), generation);
        controller.replace_context(prepared, permit).unwrap();
        let state = controller.latest_state();
        assert_eq!(state.identity, Some(identity));
        assert_eq!(state.generation, generation);
        last_identity = Some(identity);
    }
    let state = controller.latest_state();
    assert_eq!(state.identity, last_identity);
}

#[test]
fn stale_permit_is_rejected_after_newer_reservation() {
    let controller = MockPlaybackController::new(8, 16);
    let first = prepared();
    let second = prepared();
    let identity = first.identity;
    let stale = controller.reserve_replacement().unwrap();
    assert_eq!(
        controller.cancel_replacement(&identity),
        nes_engine::CancelOutcome::CancellationRequested
    );
    let current = controller.reserve_replacement().unwrap();
    assert_eq!(stale.generation(), 1);
    assert_eq!(current.generation(), 2);
    let error = controller.replace_context(first, stale).unwrap_err();
    assert_eq!(error.kind, nes_engine::ReplaceErrorKind::StalePermit);
    // Ownership is returned to the control thread; dropping it there is safe.
    let _ = (error.replacement, error.permit);
    controller.replace_context(second, current).unwrap();
}

#[test]
fn command_queue_saturation_reports_overflow_and_recovers() {
    let controller = MockPlaybackController::new(2, 8);
    assert_eq!(controller.submit(PlaybackCommand::Play), Ok(()));
    assert_eq!(controller.submit(PlaybackCommand::Pause), Ok(()));
    assert_eq!(
        controller.submit(PlaybackCommand::Stop),
        Err(SubmitError::Full)
    );
    assert_eq!(controller.queue_overflow_count(), 1);
    let mut events = Vec::new();
    controller.try_drain_events(&mut events);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::QueueOverflow { dropped: 1 }))
    );
    assert_eq!(
        controller.take_commands(),
        vec![PlaybackCommand::Play, PlaybackCommand::Pause]
    );
    assert_eq!(controller.submit(PlaybackCommand::Stop), Ok(()));
}

#[test]
fn transport_commands_update_coalesced_mock_state() {
    let controller = MockPlaybackController::new(8, 16);
    controller.submit(PlaybackCommand::Play).unwrap();
    assert_eq!(controller.latest_state().transport, TransportState::Playing);
    controller.submit(PlaybackCommand::Pause).unwrap();
    assert_eq!(controller.latest_state().transport, TransportState::Paused);
    controller
        .submit(PlaybackCommand::Seek {
            cycle: 4096,
            policy: nes_engine::SeekPolicy::ResetVoices,
        })
        .unwrap();
    assert_eq!(controller.latest_state().position_cycle, 4096);
    controller.submit(PlaybackCommand::Stop).unwrap();
    let state = controller.latest_state();
    assert_eq!(state.transport, TransportState::Stopped);
    assert_eq!(state.position_cycle, 0);
}

#[test]
fn cancel_after_install_is_reported_as_already_installed() {
    let controller = MockPlaybackController::new(4, 8);
    let prepared = prepared();
    let identity = prepared.identity;
    let permit = controller.reserve_replacement().unwrap();
    controller.replace_context(prepared, permit).unwrap();
    assert_eq!(
        controller.cancel_replacement(&identity),
        nes_engine::CancelOutcome::AlreadyInstalled
    );
}

#[test]
fn mock_controller_reports_scripted_or_absent_monitor_snapshot() {
    let controller = MockPlaybackController::new(4, 8);
    assert_eq!(controller.latest_monitor(), None);

    let snapshot = MonitorSnapshot {
        post_mix_peak: 12345,
        post_mix_rms: 4321,
        channel_levels: ChannelLevels {
            pulse1: 65535,
            pulse2: 0,
            triangle: 65535,
            noise: 0,
            dmc: 32768,
        },
        sequence: 7,
        generation: 3,
        stream_epoch: 1,
        valid: true,
    };
    controller.script_monitor(Some(snapshot));
    assert_eq!(controller.latest_monitor(), Some(snapshot));
    // Scripting monitor state does not alter transport/state behavior.
    assert_eq!(controller.latest_state().transport, TransportState::Stopped);
    controller.script_monitor(None);
    assert_eq!(controller.latest_monitor(), None);
}
