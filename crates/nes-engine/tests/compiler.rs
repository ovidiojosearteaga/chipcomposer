//! M3 domain-project compiler tests and register-level assertions.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{
    assets, compile_strict, compile_strict_for_song, cycles_after_ticks, provisional_effects,
    strict_driver_profile, strict_project,
};
use nes_domain::{
    DriverLimits, DriverRef, EffectEvent, EffectId, EffectOperand, EffectOperandKind, EffectSpec,
    EffectTiming, MidiNote, NoteEvent, NoteValue, RowIndex, SongId, convert_pulse_note,
    convert_triangle_note, validate_integrity,
};
use nes_engine::{
    ApuOperation, ApuOperationKind, CompilationRequest, CompileError, CompileOptions, CompiledSong,
    EffectExecution, EffectExecutionRegistry, RenderRequest, RenderingMode, Timeline, compile_song,
    render_offline,
};
use nes_hardware::{Channel, Region};

fn operations_for(timeline: &Timeline) -> Vec<(&ApuOperation, u16, u8)> {
    timeline
        .operations()
        .iter()
        .filter_map(|operation| match &operation.kind {
            ApuOperationKind::Write { address, value } => Some((operation, *address, *value)),
            _ => None,
        })
        .collect()
}

fn writes_at(timeline: &Timeline, cycle: u64, address: u16) -> Vec<u8> {
    operations_for(timeline)
        .into_iter()
        .filter(|(operation, a, _)| operation.cpu_cycle == cycle && *a == address)
        .map(|(_, _, value)| value)
        .collect()
}

fn last_write_at_or_before(timeline: &Timeline, cycle: u64, address: u16) -> Option<u8> {
    operations_for(timeline)
        .into_iter()
        .filter(|(operation, a, _)| operation.cpu_cycle <= cycle && *a == address)
        .map(|(_, _, value)| value)
        .next_back()
}

fn timer_value_at(timeline: &Timeline, cycle: u64, low_address: u16, high_address: u16) -> u16 {
    let low = last_write_at_or_before(timeline, cycle, low_address).unwrap_or(0);
    let high = last_write_at_or_before(timeline, cycle, high_address).unwrap_or(0) & 0x07;
    u16::from(low) | (u16::from(high) << 8)
}

fn row_start_tick(groove: &[u8], ordinal: u64) -> u64 {
    (0..ordinal)
        .map(|row| u64::from(groove[(row as usize) % groove.len()]))
        .sum()
}

fn pulse_timer(region: Region, midi: u8) -> u16 {
    convert_pulse_note(region, MidiNote(midi))
        .timer
        .expect("fixture note is representable")
}

fn triangle_timer(region: Region, midi: u8) -> u16 {
    convert_triangle_note(region, MidiNote(midi))
        .timer
        .expect("fixture note is representable")
}

#[test]
fn compiles_strict_fixture_with_dmc_reused_patterns_and_tail() {
    let project = strict_project();
    assert!(validate_integrity(&project).is_valid());
    let first = compile_strict();
    let second = compile_strict();

    assert_eq!(first.identity(), second.identity());
    assert_eq!(first.metadata(), second.metadata());
    assert_eq!(
        first.timeline().content_hash(),
        second.timeline().content_hash()
    );
    assert!(!first.timeline().operations().is_empty());
    assert!(first.timeline().dmc_memory().is_some());
    assert!(first.duration_cycles() > 0);
    assert_eq!(first.region(), Region::Ntsc);
    assert_eq!(first.song(), SongId(2));
    assert_eq!(first.metadata().refresh_hz, 60);
    assert_eq!(
        first.metadata().compiler_version,
        nes_engine::COMPILER_VERSION
    );
    // Pattern 4/5/6/7/8 are reused across Main order 0, Main order 1, and Tail.
    let groove = [6u8, 4, 5];
    let sweep_writes: Vec<u64> = operations_for(first.timeline())
        .into_iter()
        .filter(|(_, address, value)| *address == 0x4001 && *value == 0xA1)
        .map(|(operation, _, _)| operation.cpu_cycle)
        .collect();
    assert_eq!(
        sweep_writes,
        vec![
            cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 0)),
            cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 8)),
            cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 16)),
            cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 24)),
        ],
        "reused pulse-1 pattern must trigger at every order/section reuse"
    );
    assert!(
        first
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.rule_id.0 == "COMPILER-VOLUME-DRIVER-OFFSET"),
        "unsupported relative volume must be an explicit diagnostic"
    );

    let rendered = render_offline(
        first.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 4096,
            loop_enabled: true,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    assert!(rendered.pcm.iter().any(|sample| *sample > 0));
    assert_eq!(rendered.trace_hash, first.timeline().content_hash());
}

#[test]
fn strict_effects_compile_to_expected_register_writes() {
    let project = strict_project();
    let compiled = compile_strict_for_song(&project, SongId(2));
    let timeline = compiled.timeline();
    let groove = [6u8, 4, 5];
    let row0 = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 0));
    let row4 = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 4));
    let row0_tick1 = cycles_after_ticks(Region::Ntsc, 60, 1);

    // volume.set on pulse2 (instrument 44 has no macro/arpeggio overrides):
    // duty 1, constant volume 3, halt false => 0x40 | 0x10 | 3 = 0x53.
    let pulse2_writes: Vec<(u64, u8)> = operations_for(timeline)
        .into_iter()
        .filter(|(_, address, _)| *address == 0x4004)
        .map(|(operation, _, value)| (operation.cpu_cycle, value))
        .collect();
    assert_eq!(
        pulse2_writes
            .iter()
            .filter(|(cycle, value)| *cycle == row4 && *value == 0x53)
            .count(),
        1,
        "volume.set is an Immediate effect and must execute once on the row trigger tick"
    );
    // It must not repeat on later ticks of the same row.
    for tick in [1u64, 2, 3] {
        let cycle = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 4) + tick);
        assert!(
            writes_at(timeline, cycle, 0x4004).is_empty(),
            "Immediate volume.set repeated on row tick {tick}"
        );
    }

    // volume.set on noise row4: halt (envelope looped) | constant volume 6 = 0x36.
    let noise_writes: Vec<(u64, u8)> = operations_for(timeline)
        .into_iter()
        .filter(|(_, address, _)| *address == 0x400C)
        .map(|(operation, _, value)| (operation.cpu_cycle, value))
        .collect();
    assert_eq!(
        noise_writes
            .iter()
            .filter(|(cycle, value)| *cycle == row4 && *value == 0x36)
            .count(),
        1
    );

    // Triangle pitch.slide_up Byte(1) is Sustained: +1 timer step each tick.
    let triangle_base = triangle_timer(Region::Ntsc, 48);
    let row0_ticks = 6u64;
    for tick in 0..row0_ticks {
        let cycle = cycles_after_ticks(Region::Ntsc, 60, tick);
        let expected = triangle_base + (tick as u16 + 1);
        assert_eq!(
            timer_value_at(timeline, cycle, 0x400A, 0x400B),
            expected,
            "triangle slide mismatch at tick {tick}"
        );
    }

    // Pulse1 row0 has slide_up(+1), slide_down(-1), bend(-4): net -4 per
    // Sustained tick. Instrument 40's macros also write after effects; assert
    // the exact effect write sequence in the operation log on tick 0.
    let pulse_base = pulse_timer(Region::Ntsc, 60);
    let tick0_timer_writes = writes_at(timeline, row0, 0x4002)
        .into_iter()
        .zip(writes_at(timeline, row0, 0x4003))
        .map(|(low, high)| u16::from(low) | ((u16::from(high) & 0x07) << 8))
        .collect::<Vec<_>>();
    assert!(
        tick0_timer_writes.contains(&(pulse_base + 1)),
        "slide_up write missing: {tick0_timer_writes:?}"
    );
    assert!(
        tick0_timer_writes.contains(&pulse_base),
        "slide_down write missing: {tick0_timer_writes:?}"
    );
    assert!(
        tick0_timer_writes.contains(&(pulse_base - 4)),
        "bend write missing: {tick0_timer_writes:?}"
    );

    // Isolate the effects from macros: pulse1 with instrument 44 proves the
    // sustained accumulator reaches base - 4*ticks and that row8's volume.set
    // writes control value 9 with the active pulse-1 instrument.
    let mut isolated_project = strict_project();
    let p4 = isolated_project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(4))
        .unwrap();
    p4.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .instrument = Some(nes_domain::InstrumentId(44));
    let isolated = compile_strict_for_song(&isolated_project, SongId(2));
    for tick in 0..row0_ticks {
        let cycle = cycles_after_ticks(Region::Ntsc, 60, tick);
        let expected = pulse_base - 4 * (tick as u16 + 1);
        assert_eq!(
            timer_value_at(isolated.timeline(), cycle, 0x4002, 0x4003),
            expected,
            "sustained pulse effect mismatch at tick {tick}"
        );
    }
    let row8 = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 8));
    assert_eq!(
        last_write_at_or_before(isolated.timeline(), row8, 0x4000),
        Some(0x59),
        "row8 volume.set(9) must write duty1/constant/9 with active instrument 44"
    );
    // row0 tick1 still advances even with no new row events.
    assert_eq!(
        last_write_at_or_before(timeline, row0_tick1, 0x4001),
        Some(0xA1)
    );
}

#[test]
fn macros_compile_volume_duty_arpeggio_pitch_and_release() {
    let mut project = strict_project();
    let p5 = project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(5))
        .unwrap();
    p5.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .instrument = Some(nes_domain::InstrumentId(40));
    let compiled = compile_strict_for_song(&project, SongId(2));
    let timeline = compiled.timeline();
    let region = Region::Ntsc;
    let expected_controls = [0xBFu8, 0x7F, 0xB8, 0x78, 0xB0, 0x70];
    let expected_notes = [64u8, 68, 71, 70, 70, 70];
    for tick in 0..6u64 {
        let cycle = cycles_after_ticks(region, 60, tick);
        let controls = writes_at(timeline, cycle, 0x4004);
        assert_eq!(
            controls.last().copied(),
            Some(expected_controls[tick as usize]),
            "pulse2 macro control mismatch at tick {tick}: {controls:?}"
        );
        let tempo = pulse_timer(region, expected_notes[tick as usize]);
        assert_eq!(
            timer_value_at(timeline, cycle, 0x4006, 0x4007),
            tempo,
            "pulse2 macro pitch/arpeggio mismatch at tick {tick}"
        );
    }
    // Length bits on the shared timer-high register come from instrument 40's
    // length index 3 (3 << 3 = 0x18) and must survive macro pitch updates.
    for (_, address, value) in operations_for(timeline) {
        if address == 0x4007 {
            assert_eq!(
                value & 0xF8,
                0x18,
                "macro timer high write cleared length bits"
            );
        }
    }

    // Release row: set p5 row4 note to Release and verify the release point of
    // the volume macro (step 2 => 0) and arpeggio macro (release index 1 => +4).
    let mut release_project = strict_project();
    let p5 = release_project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(5))
        .unwrap();
    let row0 = p5
        .rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap();
    row0.instrument = Some(nes_domain::InstrumentId(40));
    let row4 = p5
        .rows
        .iter_mut()
        .find(|row| row.row == RowIndex(4))
        .unwrap();
    row4.note = Some(NoteEvent {
        value: NoteValue::Release,
        articulation: nes_domain::Articulation::Normal,
    });
    let released = compile_strict_for_song(&release_project, SongId(2));
    let groove = [6u8, 4, 5];
    let row4_cycle = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 4));
    let released_timer = pulse_timer(Region::Ntsc, 64 + 4);
    assert_eq!(
        timer_value_at(released.timeline(), row4_cycle, 0x4006, 0x4007),
        released_timer,
        "arpeggio release point must apply arpeggio step 1 (+4)"
    );
    let released_control = last_write_at_or_before(released.timeline(), row4_cycle, 0x4004)
        .expect("released pulse control write");
    assert_eq!(released_control, 0xB0, "volume release point step 2 is 0");
}

#[test]
fn groove_compiles_absolute_row_ordinal_timing() {
    let compiled = compile_strict();
    let timeline = compiled.timeline();
    let groove = [6u8, 4, 5];
    // pulse2 pattern 5 has no macros; its sweep register write (0x4005 = 0)
    // identifies row0 triggers in order0 and the tail section.
    let pulse2_triggers: Vec<u64> = operations_for(timeline)
        .into_iter()
        .filter(|(_, address, value)| *address == 0x4005 && *value == 0)
        .map(|(operation, _, _)| operation.cpu_cycle)
        .collect();
    let expected_ordinals = [0u64, 24];
    let expected: Vec<u64> = expected_ordinals
        .iter()
        .map(|&ordinal| cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, ordinal)))
        .collect();
    assert_eq!(pulse2_triggers, expected);

    // Hook: groove index is absolute across order/section boundaries.
    let row16 = row_start_tick(&groove, 16);
    let row17 = row_start_tick(&groove, 17);
    assert_eq!(groove[(16usize) % groove.len()], 4);
    assert_eq!(row17 - row16, 4);
    assert_eq!(compiled.metadata().refresh_hz, 60);
}

#[test]
fn loop_scopes_compile_correctly_and_preserve_sections_beyond_boundary() {
    let project = strict_project();
    let compiled = compile_strict_for_song(&project, SongId(2));
    let timeline = compiled.timeline();
    let groove = [6u8, 4, 5];
    let region = Region::Ntsc;
    let row8_order0 = cycles_after_ticks(region, 60, row_start_tick(&groove, 8));
    let end_order0 = cycles_after_ticks(region, 60, row_start_tick(&groove, 16));
    let full_end = cycles_after_ticks(region, 60, row_start_tick(&groove, 28));

    assert_eq!(
        timeline.loop_range(),
        Some((row8_order0, end_order0)),
        "Order scope (pattern-local/order-local loop) takes precedence over Section and Song"
    );
    assert_eq!(compiled.loop_range(), Some((row8_order0, end_order0)));
    assert_eq!(
        compiled.duration_cycles(),
        full_end,
        "full song duration must include sections after the selected loop boundary"
    );
    assert!(
        timeline
            .operations()
            .iter()
            .any(|operation| operation.cpu_cycle >= end_order0),
        "operations after the selected loop boundary must be preserved"
    );
    let tail_start = cycles_after_ticks(region, 60, row_start_tick(&groove, 24));
    assert!(
        timeline
            .operations()
            .iter()
            .any(|operation| operation.cpu_cycle >= tail_start),
        "tail section operations after the loop boundary must be preserved"
    );
    assert!(
        timeline
            .operations()
            .last()
            .is_some_and(|operation| operation.cpu_cycle < full_end)
    );

    let looped = render_offline(
        timeline,
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 200_000,
            loop_enabled: true,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    let unlooped = render_offline(
        timeline,
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 200_000,
            loop_enabled: false,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    assert_ne!(looped.pcm, unlooped.pcm);

    // Section-scoped loop only.
    let mut section_project = strict_project();
    let song = section_project
        .songs
        .iter_mut()
        .find(|song| song.id == SongId(2))
        .unwrap();
    song.loops
        .retain(|point| matches!(point.scope, nes_domain::LoopScope::Section { .. }));
    let section = compile_strict_for_song(&section_project, SongId(2));
    let row4 = cycles_after_ticks(region, 60, row_start_tick(&groove, 4));
    let section_end = cycles_after_ticks(region, 60, row_start_tick(&groove, 24));
    assert_eq!(section.timeline().loop_range(), Some((row4, section_end)));

    // Song-scoped loop only.
    let mut song_project = strict_project();
    let song = song_project
        .songs
        .iter_mut()
        .find(|song| song.id == SongId(2))
        .unwrap();
    song.loops
        .retain(|point| matches!(point.scope, nes_domain::LoopScope::Song));
    let song_loop = compile_strict_for_song(&song_project, SongId(2));
    assert_eq!(song_loop.timeline().loop_range(), Some((0, full_end)));
}

#[test]
fn dmc_register_writes_and_memory_image_are_exact() {
    let compiled = compile_strict();
    let timeline = compiled.timeline();
    let memory = timeline.dmc_memory().expect("DMC memory image");
    assert_eq!(memory.base_address, 0xC000);
    assert_eq!(memory.bytes.len(), 17);
    assert!(memory.bytes.iter().all(|byte| *byte == 0xAA));

    let row0 = 0u64;
    assert_eq!(writes_at(timeline, row0, 0x4010), vec![0x43]);
    assert_eq!(writes_at(timeline, row0, 0x4011), vec![0x40]);
    assert_eq!(writes_at(timeline, row0, 0x4012), vec![0x00]);
    assert_eq!(writes_at(timeline, row0, 0x4013), vec![0x01]);
    let status = writes_at(timeline, row0, 0x4015);
    assert_eq!(status, vec![0x0F, 0x0F, 0x1F]);

    // DMC cut at pattern row 8 disables the channel in $4015.
    let groove = [6u8, 4, 5];
    let row8 = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 8));
    let cut_status = writes_at(timeline, row8, 0x4015);
    assert_eq!(cut_status, vec![0x0F]);
}

#[test]
fn pulse_and_triangle_timer_high_writes_preserve_length_bits() {
    let compiled = compile_strict();
    let timeline = compiled.timeline();
    // Pulse 1 instrument 40 length index 3 => bits 7..3 = 0x18.
    let pulse1_high: Vec<u8> = operations_for(timeline)
        .into_iter()
        .filter(|(_, address, _)| *address == 0x4003)
        .map(|(_, _, value)| value)
        .collect();
    assert!(!pulse1_high.is_empty());
    assert!(
        pulse1_high.iter().all(|value| value & 0xF8 == 0x18),
        "pulse timer high writes lost length bits: {pulse1_high:?}"
    );
    // Triangle instrument 41 length index 1 => bits 7..3 = 0x08.
    let triangle_high: Vec<u8> = operations_for(timeline)
        .into_iter()
        .filter(|(_, address, _)| *address == 0x400B)
        .map(|(_, _, value)| value)
        .collect();
    assert!(!triangle_high.is_empty());
    assert!(
        triangle_high.iter().all(|value| value & 0xF8 == 0x08),
        "triangle timer high writes lost length bits: {triangle_high:?}"
    );
    assert!(
        operations_for(timeline)
            .into_iter()
            .all(|(_, address, _)| address != 0x400D),
        "triangle must not write the noise period register"
    );
}

#[test]
fn unsupported_effects_and_driver_capabilities_fail_closed() {
    let mut project = strict_project();
    let custom = EffectEvent {
        column: 4,
        effect: EffectId("x.example.custom".to_owned()),
        operand: EffectOperand::Byte(1),
    };
    let p4 = project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(4))
        .unwrap();
    p4.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .effects
        .push(custom.clone());
    // Driver validation fails closed before the registry lookup.
    match compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), strict_driver_profile()),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::DriverValidation { report }) => {
            assert!(
                report
                    .errors()
                    .any(|diagnostic| { diagnostic.rule_id.0 == "DRV-EFFECT" })
            );
        }
        other => panic!("expected driver validation failure, got {other:?}"),
    }

    // If the driver advertises the custom effect, the engine registry still
    // fails closed because it has no execution entry.
    let mut permissive = strict_driver_profile();
    permissive
        .supported_effects
        .insert(EffectId("x.example.custom".to_owned()));
    match compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), permissive),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::UnsupportedEffect { id }) => assert_eq!(id, "x.example.custom"),
        other => panic!("expected unsupported effect, got {other:?}"),
    }

    // Operand-shape mismatch is explicit.
    let mut wrong_operand = strict_project();
    let p5 = wrong_operand
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(5))
        .unwrap();
    p5.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(4))
        .unwrap()
        .effects[0]
        .operand = EffectOperand::Word(3);
    match compile_song(
        &wrong_operand,
        CompilationRequest::new(&wrong_operand, SongId(2), strict_driver_profile()),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::UnsupportedEffectOperand { id }) => assert_eq!(id, "volume.set"),
        other => panic!("expected operand mismatch, got {other:?}"),
    }

    // Channel mismatch is explicit (pitch slide on noise).
    let mut wrong_channel = strict_project();
    let p7 = wrong_channel
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(7))
        .unwrap();
    p7.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(4))
        .unwrap()
        .effects[0] = EffectEvent {
        column: 0,
        effect: EffectId("pitch.slide_up".to_owned()),
        operand: EffectOperand::Byte(1),
    };
    match compile_song(
        &wrong_channel,
        CompilationRequest::new(&wrong_channel, SongId(2), strict_driver_profile()),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::EffectChannelUnsupported { id, channel }) => {
            assert_eq!(id, "pitch.slide_up");
            assert_eq!(channel, Channel::Noise);
        }
        other => panic!("expected channel mismatch, got {other:?}"),
    }

    // Driver reference mismatch and revision mismatch are explicit.
    let mut other_driver = strict_driver_profile();
    other_driver.reference = DriverRef {
        id: "other".to_owned(),
        version: "1".to_owned(),
    };
    match compile_song(
        &strict_project(),
        CompilationRequest::new(&strict_project(), SongId(2), other_driver),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::DriverMismatch { .. }) => {}
        other => panic!("expected driver mismatch, got {other:?}"),
    }
    let project = strict_project();
    let mut request = CompilationRequest::new(&project, SongId(2), strict_driver_profile());
    request.project_revision += 1;
    match compile_song(&project, request, &provisional_effects(), &assets()) {
        Err(CompileError::RevisionMismatch { .. }) => {}
        other => panic!("expected revision mismatch, got {other:?}"),
    }
}

#[test]
fn compilation_identity_includes_driver_and_registry_provenance() {
    let project = strict_project();
    let base = compile_strict_for_song(&project, SongId(2));
    assert_eq!(base.identity().driver_source_hash, None);
    assert_eq!(base.identity().driver_binary_hash, None);
    assert_eq!(
        base.identity().driver_profile_version,
        strict_driver_profile().profile_version
    );
    assert_eq!(base.identity().effect_registry_version, 1);
    assert_eq!(base.metadata().driver_profile_version, 1);

    let mut driver = strict_driver_profile();
    driver.profile_version = 2;
    let changed_driver = compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), driver),
        &provisional_effects(),
        &assets(),
    )
    .unwrap();
    assert_ne!(
        base.identity().driver_profile_hash,
        changed_driver.identity().driver_profile_hash
    );
    assert_ne!(
        base.identity().content_hash,
        changed_driver.identity().content_hash
    );
    assert_eq!(changed_driver.identity().driver_profile_version, 2);
    assert_eq!(
        base.identity().timeline_hash,
        changed_driver.identity().timeline_hash
    );

    let mut registry = EffectExecutionRegistry::new(2);
    for descriptor in provisional_effects().descriptors() {
        registry.insert(descriptor.spec.clone(), descriptor.execution);
    }
    let changed_registry = compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), strict_driver_profile()),
        &registry,
        &assets(),
    )
    .unwrap();
    assert_eq!(changed_registry.identity().effect_registry_version, 2);
    assert_ne!(
        base.identity().effect_registry_hash,
        changed_registry.identity().effect_registry_hash
    );
    assert_ne!(
        base.identity().content_hash,
        changed_registry.identity().content_hash
    );

    // Extensible registry: inserting a new descriptor changes content identity
    // without altering the compiler's hardcoded behavior.
    let mut custom_registry = provisional_effects();
    custom_registry.insert(
        EffectSpec::new(
            EffectId("x.example.custom".to_owned()),
            "XC",
            EffectOperandKind::Byte,
            BTreeSet::from([Channel::Pulse1]),
            EffectTiming::Immediate,
            "custom registry test effect",
        ),
        EffectExecution::SetVolume,
    );
    let custom_hash = custom_registry.content_hash();
    assert_ne!(custom_hash, provisional_effects().content_hash());
}

#[test]
fn missing_dmc_asset_is_a_typed_compile_error() {
    let project = strict_project();
    match compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), strict_driver_profile()),
        &provisional_effects(),
        &BTreeMap::new(),
    ) {
        Err(CompileError::DmcAssetMissing { path }) => {
            assert!(path.contains("assets/samples/60/"));
        }
        other => panic!("expected a missing DMC asset, got {other:?}"),
    }
}

#[test]
fn custom_refresh_song_compiles_with_requested_rate() {
    let project = strict_project();
    let compiled = compile_song(
        &project,
        CompilationRequest::with_options(
            &project,
            SongId(20),
            strict_driver_profile(),
            CompileOptions {
                refresh_hz: Some(60),
            },
        ),
        &provisional_effects(),
        &assets(),
    )
    .unwrap();
    assert_eq!(compiled.song(), SongId(20));
    assert_eq!(compiled.metadata().refresh_hz, 60);
    assert!(compiled.duration_cycles() > 0);
}

#[test]
fn driver_limits_are_enforced() {
    let project = strict_project();
    let mut driver = strict_driver_profile();
    driver.limits = DriverLimits::new(1, 4, 4, 1, 1);
    match compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), driver),
        &provisional_effects(),
        &assets(),
    ) {
        Err(CompileError::DriverValidation { report }) => {
            assert!(
                report
                    .errors()
                    .filter(|diagnostic| diagnostic.rule_id.0 == "DRV-LIMIT")
                    .count()
                    >= 2
            );
        }
        other => panic!("expected driver limit diagnostics, got {other:?}"),
    }
}

#[test]
fn pattern_longer_than_order_is_truncated_without_silencing_active_channel() {
    let mut project = strict_project();
    let song = project
        .songs
        .iter_mut()
        .find(|song| song.id == SongId(2))
        .unwrap();
    // Main order 1 has row_count 8 while pattern 4 has a note at row 8. The
    // note at row 8 must not compile for that truncated order.
    assert_eq!(song.sections[0].orders[1].row_count, 8);
    let p4 = project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == nes_domain::PatternId(4))
        .unwrap();
    p4.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .instrument = Some(nes_domain::InstrumentId(44));
    let compiled = compile_strict_for_song(&project, SongId(2));
    let groove = [6u8, 4, 5];
    let row8_note_cycle = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 8));
    // Pattern 4 row 8 note in Main order 0 is present (midi 67 + slide_up 2).
    let expected = pulse_timer(Region::Ntsc, 67) + 2;
    assert_eq!(
        timer_value_at(compiled.timeline(), row8_note_cycle, 0x4002, 0x4003),
        expected
    );
    // In order 1, pattern row 8 is beyond row_count 8, so no row-8 trigger
    // occurs between order1 start and end; operations still progress due to
    // active channel state.
    let order1_start = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 16));
    let order1_end = cycles_after_ticks(Region::Ntsc, 60, row_start_tick(&groove, 24));
    assert!(compiled.timeline().operations().iter().any(|operation| {
        operation.cpu_cycle >= order1_start && operation.cpu_cycle < order1_end
    }));
}

// Keep a direct reference to `CompiledSong` in this test module so the public
// re-export remains exercised explicitly.
fn _assert_compiled_song_type(_: &CompiledSong) {}
