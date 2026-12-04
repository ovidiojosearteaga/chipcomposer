//! Mock playback controller behavior tests.

use nes_engine::{
    EngineContextFactory, EngineEvent, MockPlaybackController, PlaybackCommand, PlaybackController,
    RealtimePrepareConfig, RenderingMode, ReserveError, SubmitError, Timeline,
    TimelineContextFactory, TransportState,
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
    assert!(output.iter().all(|sample| *sample == 0));
}
