//! M3 explicit direct-vs-exported semantic-gap fixture corpus.
//!
//! Direct expectations are self-generated own deterministic checks. No target
//! driver trace or external reference is fabricated; every exported entry is
//! explicitly missing/blocked and `compare_traces` must report `MissingTarget`.

mod common;

use std::collections::BTreeSet;

use common::{
    assets, compile_strict, compile_strict_for_song, cycles_after_ticks, provisional_effects,
    strict_driver_profile, strict_project,
};
use nes_domain::{
    Articulation, EffectEvent, EffectId, EffectOperand, EffectOperandKind, EffectSpec,
    EffectTiming, InstrumentId, LoopScope, MidiNote, NoteEvent, NoteValue, PatternId, RowIndex,
    SongId, convert_pulse_note, convert_triangle_note,
};
use nes_engine::{
    ApuOperationKind, CompilationRequest, CompileError, EffectExecution, EffectExecutionRegistry,
    ParityStatus, RenderRequest, RenderingMode, Timeline, compare_traces, compile_song,
    render_offline,
};
use nes_hardware::{Channel, Region};
use serde::Deserialize;

const CORPUS: &str = include_str!("fixtures/m3/semantic_gap_corpus.json");

#[derive(Debug, Deserialize)]
struct Corpus {
    schema: String,
    provenance: Provenance,
    hardware_assumptions: HardwareAssumptions,
    driver_assumptions: DriverAssumptions,
    disposition_conventions: DispositionConventions,
    fixtures: Vec<Fixture>,
}

#[derive(Debug, Deserialize)]
struct Provenance {
    status: String,
    source_project_fixture: String,
    external_reference_status: String,
    independence_classification: String,
}

#[derive(Debug, Deserialize)]
struct HardwareAssumptions {
    model: String,
    region: String,
    base_apu_only: bool,
    reset_model: String,
    clock: String,
    uncertainty: String,
}

#[derive(Debug, Deserialize)]
struct DriverAssumptions {
    injected_driver_reference: DriverReference,
    profile_kind: String,
    target_candidate: String,
    target_encoder_status: String,
}

#[derive(Debug, Deserialize)]
struct DriverReference {
    id: String,
    version: String,
}

#[derive(Debug, Deserialize)]
struct DispositionConventions {
    owner_recorded_provisional_direction: String,
    owner_authorized_m3_direct_implementation: String,
    pending_driver_gate: String,
}

#[derive(Debug, Deserialize)]
struct Fixture {
    id: String,
    category: String,
    effects: Vec<String>,
    sequencing_behavior: String,
    direct_check: String,
    expected_direct: serde_json::Value,
    exported: ExportedExpectation,
    semantic_difference: SemanticDifference,
}

#[derive(Debug, Deserialize)]
struct ExportedExpectation {
    target_trace_status: String,
    expected_compare_status: String,
    strict_target_outcome: String,
    external_reference: Option<serde_json::Value>,
    reason: String,
}

#[derive(Debug, Deserialize)]
struct SemanticDifference {
    direct: String,
    target_or_export: String,
    intentional: bool,
    owner: String,
    disposition: String,
    disposition_status: String,
    approval_basis: String,
}

fn writes(timeline: &Timeline) -> Vec<(u64, u16, u8)> {
    timeline
        .operations()
        .iter()
        .filter_map(|operation| match &operation.kind {
            ApuOperationKind::Write { address, value } => {
                Some((operation.cpu_cycle, *address, *value))
            }
            _ => None,
        })
        .collect()
}

fn row_start_ticks(groove: &[u8], ordinal: u64) -> u64 {
    (0..ordinal)
        .map(|row| u64::from(groove[(row as usize) % groove.len()]))
        .sum()
}

fn strict_groove() -> Vec<u8> {
    strict_project().songs[0].timing.ticks_per_row.clone()
}

fn cycle_for_ordinal(ordinal: u64) -> u64 {
    cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&strict_groove(), ordinal))
}

fn timer_from_writes_at_or_before(
    timeline: &Timeline,
    cycle: u64,
    low_address: u16,
    high_address: u16,
) -> u16 {
    let mut low = 0u8;
    let mut high = 0u8;
    for (op_cycle, address, value) in writes(timeline) {
        if op_cycle > cycle {
            continue;
        }
        if address == low_address {
            low = value;
        } else if address == high_address {
            high = value & 0x07;
        }
    }
    u16::from(low) | (u16::from(high) << 8)
}

fn expected_u64(value: &serde_json::Value) -> u64 {
    value.as_u64().expect("expected unsigned integer")
}

fn expected_values(value: &serde_json::Value) -> Vec<u64> {
    value
        .as_array()
        .expect("expected array")
        .iter()
        .map(|item| item.as_u64().expect("array item"))
        .collect()
}

fn expected_i64_values(value: &serde_json::Value) -> Vec<i64> {
    value
        .as_array()
        .expect("expected array")
        .iter()
        .map(|item| item.as_i64().expect("signed array item"))
        .collect()
}

#[test]
fn semantic_gap_corpus_covers_supported_behavior_and_explicit_gaps() {
    let corpus: Corpus = serde_json::from_str(CORPUS).expect("valid corpus fixture");
    assert_eq!(corpus.schema, "chipcomposer.m3-semantic-gap-corpus.v1");
    assert!(corpus.provenance.status.contains("not independent"));
    assert!(corpus.provenance.status.contains("self-generated"));
    assert!(
        corpus
            .provenance
            .source_project_fixture
            .ends_with("strict_project.json")
    );
    assert!(
        corpus
            .provenance
            .external_reference_status
            .contains("No external target-driver trace")
    );
    assert!(
        corpus
            .provenance
            .independence_classification
            .contains("not third-party")
    );
    assert_eq!(corpus.hardware_assumptions.model, "rp2a03");
    assert_eq!(corpus.hardware_assumptions.region, "ntsc");
    assert!(corpus.hardware_assumptions.base_apu_only);
    assert!(!corpus.hardware_assumptions.reset_model.is_empty());
    assert!(!corpus.hardware_assumptions.clock.is_empty());
    assert!(
        corpus
            .hardware_assumptions
            .uncertainty
            .contains("No analog")
    );
    assert_eq!(
        corpus.driver_assumptions.injected_driver_reference.id,
        "test-driver"
    );
    assert_eq!(
        corpus.driver_assumptions.injected_driver_reference.version,
        "1"
    );
    assert!(
        corpus
            .driver_assumptions
            .profile_kind
            .contains("provisional")
    );
    assert!(
        corpus
            .driver_assumptions
            .target_candidate
            .contains("provisional, unapproved candidate")
    );
    assert!(
        corpus
            .driver_assumptions
            .target_encoder_status
            .contains("not implemented")
    );
    assert!(
        !corpus
            .disposition_conventions
            .owner_recorded_provisional_direction
            .is_empty()
    );
    assert!(
        corpus
            .disposition_conventions
            .owner_authorized_m3_direct_implementation
            .contains("does not approve M2")
    );
    assert!(
        corpus
            .disposition_conventions
            .pending_driver_gate
            .contains("pending")
    );

    let compiled = compile_strict();
    let timeline = compiled.timeline();
    let mut handled = BTreeSet::new();
    for fixture in &corpus.fixtures {
        assert!(!fixture.id.is_empty(), "fixture id required");
        assert!(!fixture.category.is_empty(), "category required");
        assert!(!fixture.sequencing_behavior.is_empty());
        assert!(
            fixture.effects.iter().all(|effect| !effect.is_empty()),
            "fixture {} has an empty effect id",
            fixture.id
        );
        assert!(!fixture.exported.reason.is_empty());
        assert!(!fixture.exported.strict_target_outcome.is_empty());
        assert_eq!(
            fixture.exported.target_trace_status, "missing",
            "fixture {} must not fabricate a target trace",
            fixture.id
        );
        assert_eq!(
            fixture.exported.expected_compare_status, "MissingTarget",
            "fixture {} must not claim parity",
            fixture.id
        );
        assert!(
            fixture.exported.external_reference.is_none(),
            "fixture {} must not fabricate an external reference",
            fixture.id
        );
        assert!(
            [
                fixture.exported.reason.as_str(),
                fixture.exported.strict_target_outcome.as_str(),
            ]
            .iter()
            .any(|text| {
                [
                    "no ",
                    "No ",
                    "not ",
                    "missing",
                    "blocked",
                    "unverified",
                    "unapproved",
                ]
                .iter()
                .any(|needle| text.contains(needle))
            }),
            "fixture {} must describe an explicit missing/blocked exported state",
            fixture.id
        );
        let difference = &fixture.semantic_difference;
        assert!(!difference.direct.is_empty());
        assert!(!difference.target_or_export.is_empty());
        assert!(!difference.owner.is_empty());
        assert!(!difference.disposition.is_empty());
        assert!(!difference.approval_basis.is_empty());
        assert!(
            matches!(
                difference.disposition_status.as_str(),
                "owner_recorded_provisional_direction"
                    | "owner_authorized_m3_direct_implementation"
                    | "pending_driver_gate"
            ),
            "unknown disposition status {}",
            difference.disposition_status
        );
        assert!(
            difference.intentional,
            "every corpus entry documents an explicit intentional semantic boundary"
        );

        // No target trace: the parity comparator must report MissingTarget.
        let parity = compare_traces(timeline, None);
        assert_eq!(parity.status, ParityStatus::MissingTarget);
        assert_eq!(parity.direct_hash, timeline.content_hash());
        assert!(parity.target_hash.is_none());
        assert!(parity.first_difference.is_none());

        match fixture.direct_check.as_str() {
            "sustained_pitch_effects" => {
                check_sustained_pitch_effects(&fixture.expected_direct);
            }
            "volume_set_registers" => {
                check_volume_set_registers(timeline, &fixture.expected_direct);
            }
            "instrument_macros" => {
                check_instrument_macros(&fixture.expected_direct);
            }
            "groove_row_ordinal" => {
                check_groove_row_ordinal(timeline, &fixture.expected_direct);
            }
            "pattern_reuse_and_truncation" => {
                check_pattern_reuse_and_truncation(timeline, &fixture.expected_direct);
            }
            "order_loop_preserves_tail" => {
                check_order_loop_preserves_tail(&compiled, &fixture.expected_direct);
            }
            "section_and_song_loops" => {
                check_section_and_song_loops(&fixture.expected_direct);
            }
            "dmc_registers_and_memory" => {
                check_dmc_registers(timeline, &fixture.expected_direct);
            }
            "hardware_sweep_registers" => {
                check_hardware_sweep(timeline, &fixture.expected_direct);
            }
            "unknown_effect_rejected" => {
                check_unknown_effect_rejected(&fixture.expected_direct);
            }
            "nested_loop_scope_support" => {
                check_nested_loop_scopes(&fixture.expected_direct);
            }
            "pattern_truncation_short_pattern" => {
                check_pattern_truncation_short_pattern(timeline, &fixture.expected_direct);
            }
            other => panic!("unhandled fixture direct_check `{other}`"),
        }
        assert!(handled.insert(fixture.id.clone()));
    }
    assert_eq!(handled.len(), corpus.fixtures.len());
    assert!(handled.contains("hardware_sweep_target_gap"));
    assert!(handled.contains("unknown_custom_effect_strict_rejection"));
    assert!(handled.contains("order_local_pattern_loop_preserves_tail"));
}

fn check_sustained_pitch_effects(expected: &serde_json::Value) {
    let offsets = expected_i64_values(&expected["pulse_tick0_offsets"]);
    let triangle_per_tick = expected_u64(&expected["triangle_offset_per_tick"]) as u16;
    let compiled = compile_strict();
    let timeline = compiled.timeline();
    let base = convert_pulse_note(Region::Ntsc, MidiNote(60))
        .timer
        .unwrap();
    let lows: Vec<u8> = writes(timeline)
        .into_iter()
        .filter(|(cycle, address, _)| *cycle == 0 && *address == 0x4002)
        .map(|(_, _, value)| value)
        .collect();
    let highs: Vec<u8> = writes(timeline)
        .into_iter()
        .filter(|(cycle, address, _)| *cycle == 0 && *address == 0x4003)
        .map(|(_, _, value)| value)
        .collect();
    let tick0_write_values: Vec<u16> = lows
        .into_iter()
        .zip(highs)
        .map(|(low, high)| u16::from(low) | (u16::from(high & 7) << 8))
        .collect();
    for offset in offsets {
        let target = (i32::from(base) + offset as i32) as u16;
        assert!(
            tick0_write_values.contains(&target),
            "missing pulse offset {offset} write in {tick0_write_values:?}"
        );
    }
    let tri_base = convert_triangle_note(Region::Ntsc, MidiNote(48))
        .timer
        .unwrap();
    for tick in 0..6u64 {
        let cycle = cycles_after_ticks(Region::Ntsc, 60, tick);
        assert_eq!(
            timer_from_writes_at_or_before(timeline, cycle, 0x400A, 0x400B),
            tri_base + triangle_per_tick * (tick as u16 + 1)
        );
    }
}

fn check_volume_set_registers(timeline: &Timeline, expected: &serde_json::Value) {
    let pulse_control = expected_u64(&expected["pulse2_row4_control"]) as u8;
    let noise_control = expected_u64(&expected["noise_row4_control"]) as u8;
    let row4_cycle = cycle_for_ordinal(4);
    let row4_tick1 = cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&strict_groove(), 4) + 1);
    let pulse_writes: Vec<u8> = writes(timeline)
        .into_iter()
        .filter(|(cycle, address, _)| *cycle == row4_cycle && *address == 0x4004)
        .map(|(_, _, value)| value)
        .collect();
    assert_eq!(pulse_writes.last().copied(), Some(pulse_control));
    let noise_writes: Vec<u8> = writes(timeline)
        .into_iter()
        .filter(|(cycle, address, _)| *cycle == row4_cycle && *address == 0x400C)
        .map(|(_, _, value)| value)
        .collect();
    assert_eq!(noise_writes.last().copied(), Some(noise_control));
    if expected["execute_once_per_row"].as_bool().unwrap() {
        assert!(
            writes(timeline)
                .into_iter()
                .all(|(cycle, address, _)| !(cycle == row4_tick1
                    && (address == 0x4004 || address == 0x400C)))
        );
    }
}

fn check_instrument_macros(expected: &serde_json::Value) {
    let controls: Vec<u8> = expected_values(&expected["pulse2_controls"])
        .into_iter()
        .map(|value| value as u8)
        .collect();
    let notes: Vec<u8> = expected_values(&expected["pulse2_note_midis"])
        .into_iter()
        .map(|value| value as u8)
        .collect();
    let mut project = strict_project();
    let p5 = project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == PatternId(5))
        .unwrap();
    p5.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .instrument = Some(InstrumentId(40));
    let compiled = compile_strict_for_song(&project, SongId(2));
    let timeline = compiled.timeline();
    for (tick, (&control, &midi)) in controls.iter().zip(&notes).enumerate() {
        let cycle = cycles_after_ticks(Region::Ntsc, 60, tick as u64);
        let actual_control = writes(timeline)
            .into_iter()
            .filter(|(c, a, _)| *c == cycle && *a == 0x4004)
            .map(|(_, _, value)| value)
            .next_back();
        assert_eq!(actual_control, Some(control), "macro control tick {tick}");
        let timer = timer_from_writes_at_or_before(timeline, cycle, 0x4006, 0x4007);
        assert_eq!(
            timer,
            convert_pulse_note(Region::Ntsc, MidiNote(midi))
                .timer
                .unwrap(),
            "macro note tick {tick}"
        );
    }
    // Release points.
    let mut release_project = project.clone();
    let p5 = release_project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == PatternId(5))
        .unwrap();
    let row4 = p5
        .rows
        .iter_mut()
        .find(|row| row.row == RowIndex(4))
        .unwrap();
    row4.note = Some(NoteEvent {
        value: NoteValue::Release,
        articulation: Articulation::Normal,
    });
    let released = compile_strict_for_song(&release_project, SongId(2));
    let row4_cycle = cycle_for_ordinal(4);
    let timer = timer_from_writes_at_or_before(released.timeline(), row4_cycle, 0x4006, 0x4007);
    let arpeggio = expected_u64(&expected["release_arpeggio"]) as u8;
    let release_volume = expected_u64(&expected["release_volume"]) as u8;
    assert_eq!(
        timer,
        convert_pulse_note(Region::Ntsc, MidiNote(64 + arpeggio))
            .timer
            .unwrap()
    );
    let control = writes(released.timeline())
        .into_iter()
        .filter(|(cycle, address, _)| *cycle == row4_cycle && *address == 0x4004)
        .map(|(_, _, value)| value)
        .next_back()
        .unwrap();
    assert_eq!(control & 0x0F, release_volume);
}

fn check_groove_row_ordinal(timeline: &Timeline, expected: &serde_json::Value) {
    let groove: Vec<u8> = expected_values(&expected["groove"])
        .into_iter()
        .map(|value| value as u8)
        .collect();
    assert_eq!(groove, strict_groove());
    let ordinals = expected_values(&expected["pulse2_trigger_ordinals"]);
    let mut actual: Vec<u64> = writes(timeline)
        .into_iter()
        .filter(|(_, address, value)| *address == 0x4005 && *value == 0)
        .map(|(cycle, _, _)| cycle)
        .collect();
    actual.sort_unstable();
    let expected_cycles: Vec<u64> = ordinals
        .iter()
        .map(|ordinal| cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&groove, *ordinal)))
        .collect();
    assert_eq!(actual, expected_cycles);
    assert_eq!(expected_u64(&expected["refresh_hz"]), 60);
}

fn check_pattern_reuse_and_truncation(timeline: &Timeline, expected: &serde_json::Value) {
    let row0_ordinals = expected_values(&expected["pattern4_row0_trigger_ordinals"]);
    let sweep_cycles: Vec<u64> = writes(timeline)
        .into_iter()
        .filter(|(_, address, value)| *address == 0x4001 && *value == 0xA1)
        .map(|(cycle, _, _)| cycle)
        .collect();
    for &ordinal in &row0_ordinals {
        let cycle = cycle_for_ordinal(ordinal);
        assert_eq!(
            sweep_cycles
                .iter()
                .filter(|candidate| **candidate == cycle)
                .count(),
            1,
            "pattern row0 trigger missing at ordinal {ordinal}"
        );
    }
    if expected["pattern4_row8_present_in_order0"]
        .as_bool()
        .unwrap()
    {
        let row8 = cycle_for_ordinal(8);
        assert!(sweep_cycles.contains(&row8));
    }
    if expected["pattern4_row8_excluded_in_order1"]
        .as_bool()
        .unwrap()
    {
        let tail_start = cycle_for_ordinal(24);
        assert_eq!(
            sweep_cycles
                .iter()
                .filter(|candidate| **candidate == tail_start)
                .count(),
            1,
            "truncated order1 row8 must not add an extra pattern trigger at tail start"
        );
    }
    assert_eq!(
        row0_ordinals.len(),
        3,
        "pattern 4 is reused in Main order0, Main order1, and Tail"
    );
    let project = strict_project();
    let song = &project.songs[0];
    assert_eq!(
        u64::from(song.sections[0].orders[1].row_count),
        expected_u64(&expected["order1_row_count"])
    );
}

fn check_order_loop_preserves_tail(
    compiled: &nes_engine::CompiledSong,
    expected: &serde_json::Value,
) {
    assert_eq!(expected["selected_loop_scope"].as_str(), Some("order"));
    let groove = strict_groove();
    let start = cycles_after_ticks(
        Region::Ntsc,
        60,
        row_start_ticks(&groove, expected_u64(&expected["loop_start_row_ordinal"])),
    );
    let end = cycles_after_ticks(
        Region::Ntsc,
        60,
        row_start_ticks(&groove, expected_u64(&expected["loop_end_row_ordinal"])),
    );
    let full_end = cycles_after_ticks(
        Region::Ntsc,
        60,
        row_start_ticks(&groove, expected_u64(&expected["full_end_row_ordinal"])),
    );
    assert_eq!(compiled.timeline().loop_range(), Some((start, end)));
    assert_eq!(compiled.duration_cycles(), full_end);
    if expected["tail_preserved"].as_bool().unwrap() {
        let tail_start = cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&groove, 24));
        assert!(
            compiled
                .timeline()
                .operations()
                .iter()
                .any(|operation| operation.cpu_cycle >= tail_start)
        );
    }
    let looped = render_offline(
        compiled.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 150_000,
            loop_enabled: true,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    let unlooped = render_offline(
        compiled.timeline(),
        &RenderRequest {
            sample_rate: 44_100,
            start_cycle: 0,
            frames: 150_000,
            loop_enabled: false,
            rendering_mode: RenderingMode::Trace,
        },
    )
    .unwrap();
    assert_ne!(looped.pcm, unlooped.pcm);
}

fn check_section_and_song_loops(expected: &serde_json::Value) {
    let mut section_project = strict_project();
    let song = &mut section_project.songs[0];
    song.loops
        .retain(|point| matches!(point.scope, LoopScope::Section { .. }));
    let section = compile_strict_for_song(&section_project, SongId(2));
    let section_start = cycle_for_ordinal(expected_u64(&expected["section_start_ordinal"]));
    let section_end = cycle_for_ordinal(expected_u64(&expected["section_end_ordinal"]));
    assert_eq!(
        section.timeline().loop_range(),
        Some((section_start, section_end))
    );

    let mut song_project = strict_project();
    let song = &mut song_project.songs[0];
    song.loops
        .retain(|point| matches!(point.scope, LoopScope::Song));
    let song_only = compile_strict_for_song(&song_project, SongId(2));
    let full_end = cycle_for_ordinal(expected_u64(&expected["song_end_ordinal"]));
    assert_eq!(song_only.timeline().loop_range(), Some((0, full_end)));

    // Precedence on the full fixture: Order > Section > Song.
    let compiled = compile_strict();
    assert_eq!(
        compiled.timeline().loop_range(),
        Some((cycle_for_ordinal(8), cycle_for_ordinal(16)))
    );
    let precedence: Vec<String> = expected["precedence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(precedence, vec!["order", "section", "song"]);
}

fn check_dmc_registers(timeline: &Timeline, expected: &serde_json::Value) {
    let control = expected_u64(&expected["control"]) as u8;
    let initial = expected_u64(&expected["initial_output"]) as u8;
    let address_register = expected_u64(&expected["address_register"]) as u8;
    let length_register = expected_u64(&expected["length_register"]) as u8;
    let memory = timeline.dmc_memory().expect("DMC memory image");
    assert_eq!(
        memory.base_address as u64,
        expected_u64(&expected["memory_base"])
    );
    assert_eq!(
        memory.bytes.len() as u64,
        expected_u64(&expected["memory_bytes"])
    );
    assert!(
        writes(timeline).iter().any(|(cycle, address, value)| {
            *cycle == 0 && *address == 0x4010 && *value == control
        })
    );
    assert!(
        writes(timeline).iter().any(|(cycle, address, value)| {
            *cycle == 0 && *address == 0x4011 && *value == initial
        })
    );
    assert!(writes(timeline).iter().any(|(cycle, address, value)| {
        *cycle == 0 && *address == 0x4012 && *value == address_register
    }));
    assert!(writes(timeline).iter().any(|(cycle, address, value)| {
        *cycle == 0 && *address == 0x4013 && *value == length_register
    }));
}

fn check_hardware_sweep(timeline: &Timeline, expected: &serde_json::Value) {
    let register = expected_u64(&expected["sweep_register"]) as u16;
    let value = expected_u64(&expected["sweep_value"]) as u8;
    assert!(expected["instrument_sweep_enabled"].as_bool().unwrap());
    assert!(
        writes(timeline)
            .iter()
            .any(|(cycle, address, actual)| *cycle == 0
                && *address == register
                && *actual == value)
    );
}

fn check_unknown_effect_rejected(expected: &serde_json::Value) {
    let effect = expected["effect"].as_str().unwrap().to_owned();
    let mut project = strict_project();
    let p4 = project
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == PatternId(4))
        .unwrap();
    p4.rows
        .iter_mut()
        .find(|row| row.row == RowIndex(0))
        .unwrap()
        .effects
        .push(EffectEvent {
            column: 4,
            effect: EffectId(effect.clone()),
            operand: EffectOperand::Byte(1),
        });
    let mut driver = strict_driver_profile();
    driver.supported_effects.insert(EffectId(effect.clone()));
    let error = compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), driver.clone()),
        &provisional_effects(),
        &assets(),
    )
    .expect_err("unknown effect must fail closed");
    match error {
        CompileError::UnsupportedEffect { id } => assert_eq!(id, effect),
        other => panic!("expected UnsupportedEffect, got {other:?}"),
    }
    assert_eq!(expected["error"].as_str(), Some("UnsupportedEffect"));
    assert!(expected["strict_fail_closed"].as_bool().unwrap());

    // Registering one explicit engine descriptor makes the same fixture
    // extensible without a compiler code change (not a driver mapping claim).
    let mut registry = provisional_effects();
    registry.insert(
        EffectSpec::new(
            EffectId(effect.clone()),
            "XC",
            EffectOperandKind::Byte,
            BTreeSet::from([Channel::Pulse1]),
            EffectTiming::Immediate,
            "fixture-registered effect",
        ),
        EffectExecution::SetVolume,
    );
    let compiled = compile_song(
        &project,
        CompilationRequest::new(&project, SongId(2), driver.clone()),
        &registry,
        &assets(),
    );
    assert!(compiled.is_ok());
    let _: EffectExecutionRegistry = registry;
}

fn check_nested_loop_scopes(expected: &serde_json::Value) {
    let supported: Vec<String> = expected["supported_scopes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(supported, vec!["song", "section", "order"]);
    assert_eq!(expected["most_specific_precedence"].as_str(), Some("order"));
    let dup_loops = strict_project().songs[0].loops.clone();
    assert!(
        dup_loops
            .iter()
            .any(|point| matches!(point.scope, LoopScope::Song))
    );
    assert!(
        dup_loops
            .iter()
            .any(|point| matches!(point.scope, LoopScope::Section { .. }))
    );
    assert!(
        dup_loops
            .iter()
            .any(|point| matches!(point.scope, LoopScope::Order { .. }))
    );
    // Every scope compiles individually (verified by check_section_and_song_loops
    // plus this explicit order scope assertion on the strict fixture).
    let compiled = compile_strict();
    assert_eq!(
        compiled.loop_range(),
        Some((cycle_for_ordinal(8), cycle_for_ordinal(16)))
    );
}

fn check_pattern_truncation_short_pattern(timeline: &Timeline, expected: &serde_json::Value) {
    assert_eq!(
        u64::from(strict_project().songs[0].sections[0].orders[1].row_count),
        expected_u64(&expected["order1_row_count"])
    );
    let groove = strict_groove();
    let order1_start = cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&groove, 16));
    let order1_end = cycles_after_ticks(Region::Ntsc, 60, row_start_ticks(&groove, 24));
    if expected["pattern_row8_excluded"].as_bool().unwrap() {
        let tail_start = order1_end;
        let sweep_count_at_tail = writes(timeline)
            .into_iter()
            .filter(|(cycle, address, value)| {
                *cycle == tail_start && *address == 0x4001 && *value == 0xA1
            })
            .count();
        assert_eq!(sweep_count_at_tail, 1);
    }
    if expected["active_channel_continues"].as_bool().unwrap() {
        assert!(timeline.operations().iter().any(
            |operation| operation.cpu_cycle >= order1_start && operation.cpu_cycle < order1_end
        ));
    }
}
