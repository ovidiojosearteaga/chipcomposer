//! C4 workload evidence: pinned fixture/compiled hashes, five-channel/DMC
//! coverage verification, loop progression, and allocation-free public
//! `TimelineContext`/`DeviceFormatConverter` callback rendering.

#[path = "common/mod.rs"]
mod common;

use std::collections::BTreeSet;

use nes_audio_output::DeviceFormatConverter;
use nes_engine::{
    ApuOperationKind, EngineContext, NullCommandSource, RenderingMode, Timeline, TimelineContext,
};
use nes_hardware::{Channel, Region, cpu_clock_rate};

fn all_effect_ids(project: &nes_domain::Project) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for pattern in &project.patterns {
        for row in &pattern.rows {
            for effect in &row.effects {
                ids.insert(effect.effect.0.clone());
            }
        }
    }
    ids
}

fn pattern_instrument_ids(project: &nes_domain::Project) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    for pattern in &project.patterns {
        for row in &pattern.rows {
            if let Some(id) = row.instrument {
                ids.insert(id.0);
            }
        }
    }
    ids
}

fn pattern_channel_instruments(project: &nes_domain::Project, channel: Channel) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    for pattern in project
        .patterns
        .iter()
        .filter(|pattern| pattern.channel == channel)
    {
        for row in &pattern.rows {
            if let Some(id) = row.instrument {
                ids.insert(id.0);
            }
        }
    }
    ids
}

#[derive(Default)]
struct Coverage {
    p1: usize,
    p2: usize,
    triangle: usize,
    noise: usize,
    dmc: usize,
    other: usize,
    status_bits: u8,
    p1_timer: usize,
    p2_timer: usize,
    triangle_timer: usize,
    noise_timer: usize,
    p1_length_load: usize,
    p2_length_load: usize,
    triangle_length_load: usize,
    noise_length_load: usize,
    dmc_address_or_length: usize,
    p1_control_values: BTreeSet<u8>,
    p2_control_values: BTreeSet<u8>,
    triangle_low_values: BTreeSet<u8>,
    noise_control_values: BTreeSet<u8>,
    dmc_enabled_clear: usize,
    dmc_enabled_set: usize,
    pulse_cut_writes: usize,
    triangle_cut_writes: usize,
    noise_cut_writes: usize,
    dmc_cut_writes: usize,
    status_writes: usize,
}

fn analyze(timeline: &Timeline) -> Coverage {
    let mut coverage = Coverage::default();
    for operation in timeline.operations() {
        let ApuOperationKind::Write { address, value } = operation.kind else {
            coverage.other += 1;
            continue;
        };
        match address {
            0x4000..=0x4003 => {
                coverage.p1 += 1;
                if address == 0x4000 {
                    coverage.p1_control_values.insert(value);
                    if value & 0x1F == 0x10 {
                        coverage.pulse_cut_writes += 1;
                    }
                }
                if address == 0x4002 || address == 0x4003 {
                    coverage.p1_timer += 1;
                }
                if address == 0x4003 {
                    coverage.p1_length_load += 1;
                }
            }
            0x4004..=0x4007 => {
                coverage.p2 += 1;
                if address == 0x4004 {
                    coverage.p2_control_values.insert(value);
                    if value & 0x1F == 0x10 {
                        coverage.pulse_cut_writes += 1;
                    }
                }
                if address == 0x4006 || address == 0x4007 {
                    coverage.p2_timer += 1;
                }
                if address == 0x4007 {
                    coverage.p2_length_load += 1;
                }
            }
            0x4008..=0x400B => {
                coverage.triangle += 1;
                if address == 0x4008 && value == 0 {
                    coverage.triangle_cut_writes += 1;
                }
                if address == 0x400A {
                    coverage.triangle_low_values.insert(value);
                }
                if address == 0x400A || address == 0x400B {
                    coverage.triangle_timer += 1;
                }
                if address == 0x400B {
                    coverage.triangle_length_load += 1;
                }
            }
            0x400C..=0x400F => {
                coverage.noise += 1;
                if address == 0x400C {
                    coverage.noise_control_values.insert(value);
                    if value == 0x10 {
                        coverage.noise_cut_writes += 1;
                    }
                }
                if address == 0x400E || address == 0x400F {
                    coverage.noise_timer += 1;
                }
                if address == 0x400F {
                    coverage.noise_length_load += 1;
                }
            }
            0x4010..=0x4013 => {
                coverage.dmc += 1;
                if address == 0x4012 || address == 0x4013 {
                    coverage.dmc_address_or_length += 1;
                }
            }
            0x4015 => {
                coverage.status_writes += 1;
                coverage.status_bits |= value;
                if value & 0x10 != 0 {
                    coverage.dmc_enabled_set += 1;
                } else {
                    coverage.dmc_enabled_clear += 1;
                }
                if value & 0x10 == 0 {
                    coverage.dmc_cut_writes += 1;
                }
            }
            _ => coverage.other += 1,
        }
    }
    coverage
}

fn loop_op_count(timeline: &Timeline) -> usize {
    let Some((start, end)) = timeline.loop_range() else {
        return 0;
    };
    timeline
        .operations()
        .iter()
        .filter(|operation| operation.cpu_cycle >= start && operation.cpu_cycle < end)
        .count()
}

fn fixture_and_compiled_hashes_are_pinned() {
    assert_eq!(
        common::sha256_hex(common::STRICT_PROJECT_JSON.as_bytes()),
        common::STRICT_PROJECT_SHA256,
        "M3 strict_project.json fixture bytes must remain unchanged"
    );
    assert_eq!(
        common::sha256_hex(common::STRESS_PROJECT_JSON.as_bytes()),
        common::STRESS_PROJECT_SHA256,
        "C4 stress fixture bytes must match pinned deterministic derivation"
    );
    // SHA-256 self-check against published vectors.
    assert_eq!(
        common::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        common::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let strict = common::strict_compiled();
    let stress = common::stress_compiled();
    println!(
        "strict: fixture_sha256={} timeline_sha256={} compilation_content_hash={} operations={} loop_ops={} duration_cycles={} loop_range={:?}",
        common::sha256_hex(common::STRICT_PROJECT_JSON.as_bytes()),
        common::hex(&strict.timeline().content_hash()),
        common::hex(&strict.identity().content_hash),
        strict.timeline().operations().len(),
        loop_op_count(strict.timeline()),
        strict.duration_cycles(),
        strict.loop_range(),
    );
    println!(
        "stress: fixture_sha256={} timeline_sha256={} compilation_content_hash={} operations={} loop_ops={} duration_cycles={} loop_range={:?}",
        common::sha256_hex(common::STRESS_PROJECT_JSON.as_bytes()),
        common::hex(&stress.timeline().content_hash()),
        common::hex(&stress.identity().content_hash),
        stress.timeline().operations().len(),
        loop_op_count(stress.timeline()),
        stress.duration_cycles(),
        stress.loop_range(),
    );

    assert_eq!(
        common::hex(&strict.timeline().content_hash()),
        "65e0608b0ca338059f33b0a8ae19978d4291ed7119bceb43f5e46d6e95b618d1"
    );
    assert_eq!(
        common::hex(&strict.identity().content_hash),
        "02bf6ff7c9c4431e30b2ec37505d55dd15e5464eea1d65be19ce793d63323e80"
    );
    assert_eq!(strict.timeline().operations().len(), 633);
    assert_eq!(loop_op_count(strict.timeline()), 144);
    assert_eq!(strict.duration_cycles(), 4_205_965);
    assert_eq!(strict.loop_range(), Some((1_193_181, 2_416_193)));

    assert_eq!(
        common::hex(&stress.timeline().content_hash()),
        "28379aab0d96bc6d623455249ad5e5087ccfeeb154aed6bee641d65f88ef7c92"
    );
    assert_eq!(
        common::hex(&stress.identity().content_hash),
        "6fc9e9deba76dac2baaa6110682f827c7a4a9e27be99bdd49bc04cb3fdb1cd48"
    );
    assert_eq!(stress.timeline().operations().len(), 3141);
    assert_eq!(loop_op_count(stress.timeline()), 806);
    assert_eq!(stress.duration_cycles(), 8_113_636);
    assert_eq!(stress.loop_range(), Some((0, 1_909_090)));

    // Stress workload is materially heavier per loop cycle and overall.
    let strict_density = loop_op_count(strict.timeline()) as f64
        / (strict.loop_range().unwrap().1 - strict.loop_range().unwrap().0) as f64;
    let stress_density = loop_op_count(stress.timeline()) as f64
        / (stress.loop_range().unwrap().1 - stress.loop_range().unwrap().0) as f64;
    assert!(
        stress_density > strict_density * 3.0,
        "stress loop operation density must be materially heavier: strict={strict_density:e} stress={stress_density:e}"
    );
    assert!(stress.timeline().operations().len() > strict.timeline().operations().len() * 4);
}

#[test]
fn strict_and_stress_workloads_exercise_all_five_channels_dmc_effects_and_loop() {
    fixture_and_compiled_hashes_are_pinned();

    let strict_project = common::strict_project();
    let stress_project = common::stress_project();
    let strict = common::strict_compiled();
    let stress = common::stress_compiled();

    // Project-level instrument/effect/pattern-reuse evidence.
    let strict_instruments = pattern_instrument_ids(&strict_project);
    assert_eq!(strict_instruments, BTreeSet::from([40, 41, 42, 43, 44]));
    let stress_instruments = pattern_instrument_ids(&stress_project);
    assert_eq!(stress_instruments, BTreeSet::from([40, 41, 42, 43, 44, 45]));
    assert_eq!(
        pattern_channel_instruments(&strict_project, Channel::Pulse1),
        BTreeSet::from([40])
    );
    assert_eq!(
        pattern_channel_instruments(&strict_project, Channel::Pulse2),
        BTreeSet::from([44])
    );
    assert_eq!(
        pattern_channel_instruments(&strict_project, Channel::Triangle),
        BTreeSet::from([41])
    );
    assert_eq!(
        pattern_channel_instruments(&strict_project, Channel::Noise),
        BTreeSet::from([42])
    );
    assert_eq!(
        pattern_channel_instruments(&strict_project, Channel::Dmc),
        BTreeSet::from([43])
    );
    assert_eq!(
        pattern_channel_instruments(&stress_project, Channel::Pulse1),
        BTreeSet::from([40, 44]),
        "stress pulse1 changes voice/instrument mid-pattern"
    );
    assert_eq!(
        pattern_channel_instruments(&stress_project, Channel::Pulse2),
        BTreeSet::from([40, 44]),
        "stress pulse2 changes voice/instrument mid-pattern"
    );
    assert_eq!(
        pattern_channel_instruments(&stress_project, Channel::Noise),
        BTreeSet::from([42, 45]),
        "stress noise changes voice/instrument mid-pattern"
    );

    let expected_effects = BTreeSet::from([
        "pitch.slide_up".to_owned(),
        "pitch.slide_down".to_owned(),
        "pitch.bend".to_owned(),
        "volume.set".to_owned(),
    ]);
    assert_eq!(all_effect_ids(&strict_project), expected_effects);
    assert_eq!(all_effect_ids(&stress_project), expected_effects);

    for project in [&strict_project, &stress_project] {
        let song = project.songs.iter().find(|song| song.id.0 == 2).unwrap();
        let mut pattern_uses = std::collections::BTreeMap::<u32, usize>::new();
        let mut order_layouts = BTreeSet::new();
        for section in &song.sections {
            for order in &section.orders {
                order_layouts.insert(order.cells);
                for pattern in order.cells.iter().flatten() {
                    *pattern_uses.entry(pattern.0).or_default() += 1;
                }
            }
        }
        for pattern in 4..=8u32 {
            assert!(
                pattern_uses.get(&pattern).copied().unwrap_or(0) >= 2,
                "pattern {pattern} must be reused across order rows"
            );
        }
        assert!(
            order_layouts.len() >= 2,
            "song must exercise pattern/order transitions (including empty cells)"
        );
    }

    // Compiled operation-level evidence for both workloads.
    for (name, compiled) in [("strict", &strict), ("stress", &stress)] {
        let timeline = compiled.timeline();
        let coverage = analyze(timeline);
        println!(
            "{name} coverage: p1={} p2={} triangle={} noise={} dmc={} other={} status_bits=0x{:02X} p1_timer={} p2_timer={} triangle_timer={} noise_timer={} p1_control_distinct={} p2_control_distinct={} triangle_low_distinct={} noise_control_distinct={} pulse_cuts={} triangle_cuts={} noise_cuts={} dmc_cuts={} dmc_enabled_set={}",
            coverage.p1,
            coverage.p2,
            coverage.triangle,
            coverage.noise,
            coverage.dmc,
            coverage.other,
            coverage.status_bits,
            coverage.p1_timer,
            coverage.p2_timer,
            coverage.triangle_timer,
            coverage.noise_timer,
            coverage.p1_control_values.len(),
            coverage.p2_control_values.len(),
            coverage.triangle_low_values.len(),
            coverage.noise_control_values.len(),
            coverage.pulse_cut_writes,
            coverage.triangle_cut_writes,
            coverage.noise_cut_writes,
            coverage.dmc_cut_writes,
            coverage.dmc_enabled_set,
        );
        assert!(coverage.p1 > 0 && coverage.p2 > 0 && coverage.triangle > 0);
        assert!(coverage.noise > 0 && coverage.dmc > 0);
        assert_eq!(
            coverage.status_bits, 0x1F,
            "{name}: all five channels enabled"
        );
        assert!(coverage.p1_timer > 0 && coverage.p2_timer > 0);
        assert!(coverage.triangle_timer > 0 && coverage.noise_timer > 0);
        assert!(
            coverage.p1_length_load > 0
                && coverage.p2_length_load > 0
                && coverage.triangle_length_load > 0
                && coverage.noise_length_load > 0,
            "{name}: note starts load length/timer high registers on all tonal/noise channels"
        );
        assert!(
            coverage.dmc_address_or_length > 0,
            "{name}: DMC sample address/length writes present"
        );
        assert!(
            coverage
                .p1_control_values
                .iter()
                .any(|value| value & 0x0F != 0)
                && coverage
                    .p2_control_values
                    .iter()
                    .any(|value| value & 0x0F != 0),
            "{name}: active pulse1/pulse2 voice control (nonzero volume/envelope) writes present"
        );
        assert!(
            coverage
                .noise_control_values
                .iter()
                .any(|value| value & 0x0F != 0),
            "{name}: noise voice control writes present"
        );
        assert!(
            coverage.p1_control_values.len() > 1,
            "{name}: pulse1 voice/macro/effect control values must vary"
        );
        assert!(
            coverage.triangle_low_values.len() > 2,
            "{name}: triangle pitch/effect timer writes must vary"
        );
        assert!(
            coverage.noise_control_values.len() > 1,
            "{name}: noise envelope/effect/cut control values must vary"
        );
        assert!(coverage.pulse_cut_writes > 0, "{name}: pulse note stop/cut");
        assert!(coverage.triangle_cut_writes > 0, "{name}: triangle cut");
        assert!(coverage.noise_cut_writes > 0, "{name}: noise release/cut");
        assert!(coverage.dmc_cut_writes > 0, "{name}: DMC cut/disable");
        assert!(coverage.dmc_enabled_set > 1, "{name}: DMC playback enabled");
        let dmc_memory = timeline.dmc_memory().expect("DMC memory image present");
        assert!(!dmc_memory.bytes.is_empty());

        // Timeline loop progression: process past the declared loop end using
        // the deterministic BandLimitedBox4 context.
        let (loop_start, loop_end) = compiled.loop_range().expect("declared loop range");
        assert!(compiled.duration_cycles() > loop_end);
        assert!(loop_start < loop_end);
        let clock = cpu_clock_rate(Region::Ntsc);
        let frames_to_cross = ((u128::from(loop_end) * 48_000 * u128::from(clock.denominator()))
            / u128::from(clock.numerator_hz())) as usize
            + 4_096;
        let mut context = TimelineContext::with_rendering_mode(
            timeline.clone(),
            48_000,
            true,
            RenderingMode::BandLimitedBox4,
        );
        let mut commands = NullCommandSource;
        let mut buffer = vec![0i16; 1_024];
        let mut processed = 0usize;
        let mut nonzero_after_loop_end = false;
        while processed < frames_to_cross {
            let block = (frames_to_cross - processed).min(buffer.len());
            context.process_mono_frames(&mut buffer[..block], &mut commands);
            if context.position_cycle() > loop_end
                && buffer[..block].iter().any(|sample| *sample != 0)
            {
                nonzero_after_loop_end = true;
            }
            processed += block;
        }
        assert!(
            context.position_cycle() > loop_end,
            "{name}: timeline progression must cross loop end"
        );
        assert!(
            nonzero_after_loop_end,
            "{name}: looping playback must continue producing audio after loop wrap"
        );
    }

    // Stress must be materially heavier in DMC and pulse2/dense activity.
    let strict_coverage = analyze(strict.timeline());
    let stress_coverage = analyze(stress.timeline());
    assert!(
        stress_coverage.dmc > strict_coverage.dmc * 10,
        "stress must exercise repeated DMC playback far more heavily"
    );
    assert!(
        stress_coverage.p2 > strict_coverage.p2 * 10,
        "stress must exercise pulse2 far more heavily"
    );
    assert!(
        stress_coverage.triangle > strict_coverage.triangle * 5
            && stress_coverage.noise > strict_coverage.noise * 10
    );
}

#[test]
fn public_format_converter_with_real_timeline_zero_alloc_and_dealloc() {
    let compiled = common::stress_compiled();
    let blocks = [1usize, 7, 31, 64, 65, 255, 1024, 4096, 9000];
    // Warm allocation-counter TLS on this test thread.
    let _ = allocation_counter::measure(|| {});

    for channels in [1u16, 2, 3] {
        let mut context = TimelineContext::with_rendering_mode(
            compiled.timeline().clone(),
            48_000,
            true,
            RenderingMode::BandLimitedBox4,
        );
        let mut converter = DeviceFormatConverter::new(64, channels);
        let mut commands = NullCommandSource;
        let max_samples = 9000 * usize::from(channels);
        let mut out_i16 = vec![0i16; max_samples];
        let mut out_u16 = vec![0u16; max_samples];
        let mut out_f32 = vec![0f32; max_samples];

        // Warm the engine/converter path outside the measured closure.
        converter.render_into_with_commands(
            &mut context,
            &mut out_i16[..64 * usize::from(channels)],
            &mut commands,
        );
        let info = allocation_counter::measure(|| {
            for round in 0..6usize {
                for frames in blocks {
                    let samples = frames * usize::from(channels);
                    match round % 3 {
                        0 => converter.render_into_with_commands(
                            &mut context,
                            &mut out_i16[..samples],
                            &mut commands,
                        ),
                        1 => converter.render_into_with_commands(
                            &mut context,
                            &mut out_u16[..samples],
                            &mut commands,
                        ),
                        _ => converter.render_into_with_commands(
                            &mut context,
                            &mut out_f32[..samples],
                            &mut commands,
                        ),
                    }
                }
            }
        });
        let deallocations = i128::from(info.count_total) - i128::from(info.count_current);
        let dealloc_bytes = i128::from(info.bytes_total) - i128::from(info.bytes_current);
        assert_eq!(
            info.count_total, 0,
            "channels={channels}: converter path allocated {info:?}"
        );
        assert_eq!(
            deallocations, 0,
            "channels={channels}: converter path deallocated {info:?}"
        );
        assert_eq!(info.count_current, 0);
        assert_eq!(info.bytes_total, 0);
        assert_eq!(info.bytes_current, 0);
        assert_eq!(dealloc_bytes, 0);
    }
}

/// Verifies the checked-in stress fixture is the documented deterministic
/// transform of the unchanged M3 strict fixture.
#[test]
fn stress_fixture_matches_documented_derivation() {
    let strict_value: serde_json::Value =
        serde_json::from_str(common::STRICT_PROJECT_JSON).unwrap();
    let stress_value: serde_json::Value =
        serde_json::from_str(common::STRESS_PROJECT_JSON).unwrap();
    assert_eq!(
        derive_stress_project(&strict_value),
        stress_value,
        "stress_project.json must match the deterministic transform v1 from strict_project.json"
    );
}

fn derive_stress_project(strict: &serde_json::Value) -> serde_json::Value {
    // Transform v1 (mirrors tests/fixtures/c4/README.md):
    // metadata title/comments/revision updated; song 2 ticks [1,1]; Main has
    // four 64-row orders, Tail one 16-row order; loops use order scope (order 0)
    // plus song scope; patterns 4..8 become dense 64-row five-channel patterns;
    // instrument 45 (noise alternate) appended.
    let mut project = strict.clone();
    project["metadata"]["title"] = serde_json::json!("All Entities (C4 Stress)");
    project["metadata"]["comments"] = serde_json::json!(
        "Deterministic C4 stress fixture derived from m3/strict_project.json (transform v1)"
    );
    project["metadata"]["revision"] = serde_json::json!(8);

    let songs = project["songs"].as_array_mut().unwrap();
    let song = songs
        .iter_mut()
        .find(|song| song["id"] == serde_json::json!(2))
        .expect("song 2");
    song["timing"]["ticks_per_row"] = serde_json::json!([1, 1]);
    for section in song["sections"].as_array_mut().unwrap() {
        match section["id"].as_u64() {
            Some(3) => {
                section["orders"] = serde_json::json!([
                    {"row_count": 64, "cells": [4, 5, 6, 7, 8]},
                    {"row_count": 64, "cells": [4, null, 6, null, 8]},
                    {"row_count": 64, "cells": [4, 5, 6, 7, 8]},
                    {"row_count": 64, "cells": [4, 5, 6, 7, 8]}
                ]);
            }
            Some(9) => {
                section["orders"] =
                    serde_json::json!([{"row_count": 16, "cells": [4, 5, 6, 7, 8]}]);
            }
            _ => {}
        }
    }
    song["loops"] = serde_json::json!([
        {
            "scope": {"type": "order", "section": 3, "order": 0},
            "target": {"section": 3, "order": 0, "row": 0}
        },
        {
            "scope": {"type": "song"},
            "target": {"section": 3, "order": 0, "row": 0}
        }
    ]);

    let chromatic = |midi: u8, articulation: &str| {
        serde_json::json!({
            "value": {"type": "chromatic", "midi": midi},
            "articulation": articulation
        })
    };
    let simple = |kind: &str| {
        serde_json::json!({
            "value": {"type": kind},
            "articulation": "normal"
        })
    };
    let noise = |period: u8| {
        serde_json::json!({
            "value": {"type": "noise", "period": period},
            "articulation": "normal"
        })
    };
    let dmc = |rate: u8| {
        serde_json::json!({
            "value": {"type": "dmc", "rate": rate},
            "articulation": "normal"
        })
    };
    let byte = |value: u8| serde_json::json!({"type": "byte", "value": value});
    let signed = |value: i32| serde_json::json!({"type": "signed", "value": value});
    let eff = |column: u8, name: &str, operand: serde_json::Value| serde_json::json!({"column": column, "effect": name, "operand": operand});
    let row = |r: u8,
               note: serde_json::Value,
               instrument: serde_json::Value,
               volume: serde_json::Value,
               effects: Vec<serde_json::Value>| {
        serde_json::json!({
            "row": r,
            "note": note,
            "instrument": instrument,
            "volume": volume,
            "effects": effects
        })
    };
    let pattern = |id: u8, name: &str, channel: &str, mut rows: Vec<serde_json::Value>| {
        rows.sort_by_key(|row| row["row"].as_u64().unwrap());
        serde_json::json!({
            "id": id,
            "name": name,
            "channel": channel,
            "row_count": 64,
            "rows": rows
        })
    };

    let mut p1 = Vec::new();
    let p1_notes = [
        60u8, 64, 67, 72, 65, 69, 72, 64, 60, 64, 67, 72, 65, 69, 72, 64,
    ];
    for (i, r) in (0u8..64).step_by(4).enumerate() {
        let instr = if i % 2 == 0 { 40u32 } else { 44 };
        let effects = match i % 4 {
            0 => vec![
                eff(0, "pitch.slide_up", byte(1)),
                eff(1, "pitch.slide_down", byte(1)),
                eff(3, "pitch.bend", signed(-4)),
            ],
            1 => vec![eff(2, "volume.set", byte(9))],
            2 => vec![
                eff(0, "pitch.slide_up", byte(2)),
                eff(1, "pitch.bend", signed(2)),
                eff(3, "volume.set", byte(11)),
            ],
            _ => vec![eff(0, "volume.set", byte(7))],
        };
        p1.push(row(
            r,
            chromatic(p1_notes[i], if i % 2 == 0 { "normal" } else { "legato" }),
            serde_json::json!(instr),
            serde_json::Value::Null,
            effects,
        ));
    }
    for (i, r) in (2u8..62).step_by(4).enumerate() {
        p1.push(row(
            r,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            vec![eff(0, "volume.set", byte(3 + (i % 4) as u8))],
        ));
    }
    p1.push(row(
        63,
        simple("cut"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));

    let mut p2 = Vec::new();
    let p2_notes = [
        64u8, 67, 71, 76, 62, 66, 69, 74, 64, 67, 71, 76, 62, 66, 69, 74,
    ];
    for (i, r) in (0u8..64).step_by(4).enumerate() {
        let instr = if i % 2 == 0 { 44u32 } else { 40 };
        let effects = match i % 3 {
            0 => vec![
                eff(0, "pitch.slide_up", byte(1)),
                eff(1, "pitch.bend", signed(-3)),
            ],
            1 => vec![eff(0, "volume.set", byte(10))],
            _ => vec![eff(0, "pitch.slide_down", byte(1))],
        };
        p2.push(row(
            r,
            chromatic(p2_notes[i], "normal"),
            serde_json::json!(instr),
            serde_json::Value::Null,
            effects,
        ));
    }
    for (i, r) in (2u8..60).step_by(4).enumerate() {
        p2.push(row(
            r,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            vec![eff(0, "volume.set", byte(4 + (i % 3) as u8))],
        ));
    }
    p2.push(row(
        62,
        simple("cut"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));

    let mut tri = Vec::new();
    let tri_notes = [
        48u8, 52, 55, 60, 45, 50, 53, 57, 48, 52, 55, 60, 45, 50, 53, 57,
    ];
    for (i, r) in (0u8..64).step_by(4).enumerate() {
        let effects = if i % 2 == 0 {
            vec![
                eff(0, "pitch.slide_up", byte(1)),
                eff(1, "pitch.slide_down", byte(1)),
            ]
        } else {
            vec![eff(0, "pitch.bend", signed(-2))]
        };
        tri.push(row(
            r,
            chromatic(tri_notes[i], "normal"),
            if i == 0 {
                serde_json::json!(41)
            } else {
                serde_json::Value::Null
            },
            serde_json::Value::Null,
            effects,
        ));
    }
    tri.push(row(
        10,
        simple("cut"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));
    tri.push(row(
        30,
        simple("cut"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));
    tri.push(row(
        62,
        simple("release"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));

    let mut noi = Vec::new();
    let noise_periods = [5u8, 7, 3, 9, 4, 6, 2, 8, 5, 7, 3, 9, 4, 6, 2, 8];
    for (i, r) in (0u8..64).step_by(4).enumerate() {
        let instr = if i % 2 == 0 { 42u32 } else { 45 };
        let effects = if i % 2 == 0 {
            vec![eff(0, "volume.set", byte(6 + (i % 4) as u8))]
        } else {
            vec![]
        };
        noi.push(row(
            r,
            noise(noise_periods[i]),
            serde_json::json!(instr),
            serde_json::Value::Null,
            effects,
        ));
    }
    for (i, r) in (2u8..58).step_by(4).enumerate() {
        noi.push(row(
            r,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            vec![eff(0, "volume.set", byte(3 + (i % 5) as u8))],
        ));
    }
    noi.push(row(
        19,
        simple("release"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));
    noi.push(row(
        63,
        simple("cut"),
        serde_json::Value::Null,
        serde_json::Value::Null,
        vec![],
    ));

    let mut dm = Vec::new();
    let dmc_rates = [3u8, 5, 7, 9, 4, 6, 8, 10];
    for (i, r) in (0u8..64).step_by(2).enumerate() {
        let instrument = if r == 0 || r == 32 {
            serde_json::json!(43)
        } else {
            serde_json::Value::Null
        };
        dm.push(row(
            r,
            dmc(dmc_rates[i % dmc_rates.len()]),
            instrument,
            serde_json::Value::Null,
            vec![],
        ));
    }
    for r in [11u8, 27, 43, 59] {
        dm.push(row(
            r,
            simple("cut"),
            serde_json::Value::Null,
            serde_json::Value::Null,
            vec![],
        ));
    }

    project["patterns"] = serde_json::json!([
        pattern(4, "Pulse 1 Stress", "pulse1", p1),
        pattern(5, "Pulse 2 Stress", "pulse2", p2),
        pattern(6, "Triangle Stress", "triangle", tri),
        pattern(7, "Noise Stress", "noise", noi),
        pattern(8, "DMC Stress", "dmc", dm)
    ]);
    project["instruments"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": 45,
            "name": "Noise Alt",
            "tags": ["percussion"],
            "preset_metadata": null,
            "parameters": {
                "type": "noise",
                "instrument": {
                    "mode": "normal",
                    "volume_mode": {"type": "constant", "volume": 12},
                    "length": {"halt": false, "index": 4}
                }
            },
            "sequences": {"volume": null, "duty": null, "arpeggio": null, "pitch": null},
            "extensions": {}
        }));
    project
}
