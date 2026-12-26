use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/base_apu_reference_v1.json")
}

fn expected_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("expected/base_apu_reference_v1.output.json")
}

fn fixture_bytes() -> Vec<u8> {
    fs::read(fixture_path()).expect("read fixture")
}

fn fixture() -> FixtureFile {
    parse_fixture(&fixture_bytes()).expect("parse fixture")
}

fn scenario_by_id<'a>(fixture: &'a FixtureFile, id: &str) -> &'a Scenario {
    fixture
        .scenarios
        .iter()
        .find(|scenario| scenario.id == id)
        .unwrap_or_else(|| panic!("missing scenario {id}"))
}

#[test]
fn pinned_v4_layout_and_patch_offsets_are_exact_and_fail_closed() {
    assert_eq!(NES_APU_V4_CHUNK_LEN, 171);
    assert_eq!(FRAME_OFFSET, 0);
    assert_eq!(FRAME_LEN, 17);
    assert_eq!(PULSE1_OFFSET, 17);
    assert_eq!(PULSE_LEN, 21);
    assert_eq!(PULSE2_OFFSET, 38);
    assert_eq!(TRIANGLE_OFFSET, 59);
    assert_eq!(TRIANGLE_LEN, 12);
    assert_eq!(NOISE_OFFSET, 71);
    assert_eq!(NOISE_LEN, 15);
    assert_eq!(DMC_OFFSET, 86);
    assert_eq!(DMC_LEN, 59);
    assert_eq!(CORE_TICKS_OFFSET, 145);
    assert_eq!(CORE_PHASE_OFFSET, 153);
    assert_eq!(CORE_IRQ_OUT_OFFSET, 161);
    assert_eq!(CORE_STOP_FLAG_OFFSET, 162);
    assert_eq!(CORE_STOPPED_AT_OFFSET, 163);
    assert_eq!(NOISE_TIMER_OFFSET, 82);
    assert_eq!(DMC_BITS_REMAINING_OFFSET, 99);
    assert_eq!(DMC_TIMER_OFFSET, 101);

    for (region, expected_timer) in [
        (Region::Ntsc, RESET_DMC_TIMER_NTSC),
        (Region::Pal, RESET_DMC_TIMER_PAL),
    ] {
        let baseline = fresh_rsemu_apu(region).expect("fresh");
        let baseline_payload = save_apu_payload(&baseline).expect("baseline payload");
        validate_baseline_markers(&baseline_payload, region).expect("baseline markers");
        let patched = initialized_comparison_apu(region).expect("patched");
        let patched_payload = save_apu_payload(&patched).expect("patched payload");
        assert_eq!(patched_payload.len(), NES_APU_V4_CHUNK_LEN);
        let mut changed: Vec<usize> = baseline_payload
            .iter()
            .zip(patched_payload.iter())
            .enumerate()
            .filter_map(|(index, (before, after))| (before != after).then_some(index))
            .collect();
        changed.sort_unstable();
        let mut expected_changed = vec![
            NOISE_TIMER_OFFSET,
            DMC_BITS_REMAINING_OFFSET,
            DMC_TIMER_OFFSET,
        ];
        expected_changed.sort_unstable();
        assert_eq!(changed, expected_changed);
        assert_eq!(
            &patched_payload[NOISE_TIMER_OFFSET..NOISE_TIMER_OFFSET + 2],
            &RESET_NOISE_TIMER_APU_TICKS.to_le_bytes()
        );
        assert_eq!(patched_payload[DMC_BITS_REMAINING_OFFSET], 1);
        assert_eq!(
            &patched_payload[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2],
            &expected_timer.to_le_bytes()
        );
        // High bytes are part of the intended field and remain zero.
        assert_eq!(baseline_payload[NOISE_TIMER_OFFSET + 1], 0);
        assert_eq!(patched_payload[NOISE_TIMER_OFFSET + 1], 0);
        assert_eq!(baseline_payload[DMC_TIMER_OFFSET + 1], 0);
        assert_eq!(patched_payload[DMC_TIMER_OFFSET + 1], 0);
    }

    // Malformed payload length and invalid DMC bits_remaining are refused by
    // the public load path instead of being silently truncated/believed.
    let fresh = fresh_rsemu_apu(Region::Ntsc).expect("fresh");
    assert!(load_apu_payload(&fresh, &[0u8; NES_APU_V4_CHUNK_LEN - 1]).is_err());
    let mut bad = save_apu_payload(&fresh).expect("payload");
    bad[DMC_BITS_REMAINING_OFFSET] = 0;
    assert!(load_apu_payload(&fresh, &bad).is_err());
}

#[test]
fn reset_first_noise_shift_and_initial_channel_state_align() {
    for region in [Region::Ntsc, Region::Pal] {
        let apu = initialized_comparison_apu(region).expect("init");
        let initial = extract_state(&apu, region).expect("state");
        assert_eq!(initial.pulse1.output, 0);
        assert_eq!(initial.pulse2.output, 0);
        assert_eq!(initial.triangle.output, 15);
        assert_eq!(initial.triangle.linear, 0);
        assert_eq!(initial.triangle.length_counter, 0);
        assert_eq!(initial.noise.shift, 1);
        assert_eq!(initial.noise.period_cpu_cycles, 4);
        assert_eq!(initial.noise.output, 0);
        assert_eq!(initial.dmc.output, 0);
        assert_eq!(initial.dmc.bytes_remaining, 0);
        assert!(!initial.dmc.irq);
        assert_eq!(
            initial.dmc.rate_cpu_cycles,
            if region == Region::Ntsc { 428 } else { 398 }
        );
        assert_eq!(initial.frame.mode, "four_step");
        assert!(!initial.frame.irq_inhibit);
        assert!(!initial.frame.irq);
        assert_eq!(initial.frame.cycle, 0);
        assert!(!initial.frame.reset_pending);

        // Noise timer patch = 1 APU tick: no shift at get cycles 2/3; first
        // shift at CPU cycle 4, matching ChipComposer's countdown-4 model.
        for expected_shift in [1u16, 1, 1, 0x4000] {
            apu.advance(1);
            let state = extract_state(&apu, region).expect("state");
            assert_eq!(
                state.noise.shift,
                expected_shift,
                "{region:?} after cycle {}",
                apu.ticks()
            );
        }
    }
}

#[test]
fn dmc_sync_ordering_and_loop_reload_service_cycle_are_exact() {
    let fixture = fixture();
    let wrap = scenario_by_id(&fixture, "dmc_multibyte_17_irq_status");
    for (region, expected_second_cycle) in [(Region::Ntsc, 428u64), (Region::Pal, 398u64)] {
        let result = run_scenario(wrap, region).expect("run 17-byte scenario");
        assert_eq!(result.fetch_completions.len(), 17);
        assert_eq!(result.fetch_completions[0].cycle, 0);
        assert_eq!(result.fetch_completions[0].address, 0xC000);
        assert_eq!(result.fetch_completions[0].kind, "load");
        assert_eq!(result.fetch_completions[1].cycle, expected_second_cycle);
        assert_eq!(result.fetch_completions[1].address, 0xC001);
        assert_eq!(result.fetch_completions[1].kind, "reload");
        assert_eq!(result.fetch_completions[16].address, 0xC010);
        assert!(
            result.fetch_completions.iter().all(|event| event.accepted),
            "all synchronous completions accepted"
        );
    }

    let loop_scenario = scenario_by_id(&fixture, "dmc_loop_irq_status");
    let ntsc = run_scenario(loop_scenario, Region::Ntsc).expect("run loop ntsc");
    let ntsc_cycles: Vec<u64> = ntsc
        .fetch_completions
        .iter()
        .map(|event| event.cycle)
        .collect();
    assert_eq!(ntsc_cycles, vec![0, 428, 860, 1292]);
    let pal = run_scenario(loop_scenario, Region::Pal).expect("run loop pal");
    let pal_cycles: Vec<u64> = pal
        .fetch_completions
        .iter()
        .map(|event| event.cycle)
        .collect();
    assert_eq!(pal_cycles, vec![0, 398, 798, 1198, 1598]);
    assert!(
        ntsc.fetch_completions
            .iter()
            .all(|event| event.address == 0xC000)
    );
}

#[test]
fn channel_extraction_uses_public_getters_across_all_components() {
    let apu = initialized_comparison_apu(Region::Ntsc).expect("init");
    apu.write(0x15, 0x0F); // enable waveform channels before length-load writes
    apu.write(0x00, 0xBF); // p1 duty2 halt const vol15
    apu.write(0x01, 0x81); // p1 sweep enabled P0 shift1
    apu.write(0x02, 0x64);
    apu.write(0x03, 0x01); // p1 period 0x164, length 10
    apu.write(0x04, 0x3F);
    apu.write(0x06, 0x20);
    apu.write(0x07, 0x00);
    apu.write(0x08, 0x7F);
    apu.write(0x0A, 0x10);
    apu.write(0x0B, 0x00);
    apu.write(0x0C, 0x3F);
    apu.write(0x0E, 0x02);
    apu.write(0x0F, 0x00);
    apu.write(0x10, 0x8F);
    apu.write(0x11, 0x40);
    apu.write(0x12, 0x00);
    apu.write(0x13, 0x01);
    apu.write(0x15, 0x1F); // enable all after configuration
    if let Some(request) = apu.dma_request() {
        assert!(apu.dma_complete(request.serial, 0xA5));
    }

    let state = extract_state(&apu, Region::Ntsc).expect("extract");
    assert!(state.pulse1.enabled);
    assert_eq!(state.pulse1.period, 0x164);
    assert_eq!(state.pulse1.envelope_value, 15);
    assert!(state.pulse1.envelope_loop);
    assert_eq!(state.pulse1.length_counter, 10);
    assert!(state.pulse1.length_active);
    assert!(state.pulse1.length_halted);
    assert!(state.pulse1.length_enabled);
    assert_eq!(state.pulse1.sweep_target_clamped, 0x216); // 0x164 + 0xB2
    assert!(!state.pulse1.sweep_target_overflow_muting);
    assert!(!state.pulse1.hardware_muting);

    assert_eq!(state.pulse2.period, 0x20);
    assert_eq!(state.pulse2.envelope_value, 15);
    assert!(state.pulse2.length_halted);

    assert_eq!(state.triangle.period, 0x10);
    assert_eq!(state.triangle.linear, 0);
    assert_eq!(state.triangle.length_counter, 10);
    assert_eq!(state.triangle.output, 15);

    assert_eq!(state.noise.period_cpu_cycles, 16);
    assert_eq!(state.noise.shift, 1);
    assert_eq!(state.noise.length_counter, 10);

    assert_eq!(state.dmc.output, 64);
    assert!(state.dmc.active);
    assert_eq!(state.dmc.bytes_remaining, 16);
    assert!(!state.dmc.irq);
    assert_eq!(state.dmc.rate_cpu_cycles, 54);

    assert_eq!(state.frame.mode, "four_step");
    assert_eq!(state.frame.cycle, 0);
    assert!(!state.frame.reset_pending);
}

#[test]
fn fixture_schema_rejections_are_fail_closed() {
    let original = fixture_bytes();
    let base: Value = serde_json::from_slice(&original).expect("fixture value");

    let assert_rejected = |value: Value, label: &str| {
        let bytes = serde_json::to_vec(&value).expect("serialize");
        assert!(parse_fixture(&bytes).is_err(), "{label} should be rejected");
    };

    let mut v = base.clone();
    v["unexpected_top_level"] = json!(true);
    assert_rejected(v, "unknown top-level field");

    let mut v = base.clone();
    v["schema_version"] = json!(2);
    assert_rejected(v, "wrong schema version");

    let mut v = base.clone();
    v["scenarios"][1]["id"] = v["scenarios"][0]["id"].clone();
    assert_rejected(v, "duplicate scenario id");

    let mut v = base.clone();
    v["scenarios"][0]["ops"][0]["kind"] = json!("bogus");
    assert_rejected(v, "unknown op kind");

    let mut v = base.clone();
    v["scenarios"][0]["ops"][0]["extra"] = json!(1);
    assert_rejected(v, "unknown op field");

    let mut v = base.clone();
    v["scenarios"][0]["ops"][0]["cycle"] = json!(100);
    assert_rejected(v, "nonmonotonic cycles");

    let mut v = base.clone();
    v["scenarios"][0]["ops"][0]["address"] = json!(0x4018);
    assert_rejected(v, "write address outside whitelist");

    let mut v = base.clone();
    let read_scenario = v["scenarios"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|scenario| {
            scenario["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["kind"] == "read")
        })
        .unwrap();
    let read_op = read_scenario["ops"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|op| op["kind"] == "read")
        .unwrap();
    read_op["address"] = json!(0x4014);
    assert_rejected(v, "read address not $4015");

    let mut v = base.clone();
    let dmc_scenario = v["scenarios"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|scenario| scenario["id"] == "dmc_multibyte_17_irq_status")
        .unwrap();
    dmc_scenario["dmc_memory"]
        .as_array_mut()
        .unwrap()
        .push(json!({"base": 49160, "bytes": [1]}));
    assert_rejected(v, "overlapping dmc segments");

    let mut v = base.clone();
    let dmc_scenario = v["scenarios"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|scenario| scenario["id"] == "dmc_multibyte_17_irq_status")
        .unwrap();
    dmc_scenario["dmc_memory"] = json!([{"base": 65530, "bytes": [1,2,3,4,5,6,7,8,9,10]}]);
    assert_rejected(v, "dmc segment crosses FFFF");

    let mut v = base.clone();
    v["scenarios"][0]["dmc_memory"] = json!([{"base": 49152, "bytes": []}]);
    assert_rejected(v, "empty dmc segment");

    let mut v = base.clone();
    v["pcm_fixture"]["modes"] = json!(["bogus"]);
    assert_rejected(v, "unsupported pcm mode");

    let mut v = base.clone();
    v["pcm_fixture"]["frames"] = json!(0);
    assert_rejected(v, "zero pcm frames");

    let mut v = base.clone();
    v["pcm_fixture"]["sample_rates"] = json!([0]);
    assert_rejected(v, "zero pcm sample rate");

    let mut v = base.clone();
    v["pcm_fixture"]["writes"][0]["cycle"] = json!(10);
    assert_rejected(v, "pcm write not at cycle 0");

    let mut v = base.clone();
    v["timing_policy_exclusions"] = json!([]);
    assert_rejected(v, "empty timing policy exclusions");
}

#[test]
fn mixer_bounds_are_recomputed_and_self_consistent() {
    let mix = mixer_comparison().expect("mixer comparison");
    assert_eq!(mix.label, MIXER_LABEL);
    assert_eq!(mix.tables.pulse_table_q16.len(), 31);
    assert_eq!(mix.tables.tnd_table_q16.len(), 203);
    assert_eq!(mix.tables.pulse_table_q16, PULSE_TABLE.to_vec());
    assert_eq!(mix.tables.tnd_table_q16, TND_TABLE.to_vec());
    let recomputed = compute_mixer_metrics(&mix.tables.pulse_table_q16, &mix.tables.tnd_table_q16)
        .expect("recompute metrics");
    assert_eq!(recomputed, mix.metrics);
    assert_eq!(mix.metrics.combinations, 8_388_608);
    assert_eq!(mix.bounds.max_abs_delta, mix.metrics.max_abs_delta);
    assert_eq!(
        mix.bounds.max_mean_abs_delta_micros,
        mix.metrics.mean_abs_delta_micros
    );
    assert_eq!(
        mix.bounds.max_rms_delta_micros,
        mix.metrics.rms_delta_micros
    );
    assert_eq!(
        mix.bounds.max_relative_delta_ppm,
        mix.metrics.max_relative_delta_ppm
    );
    assert_eq!(
        mix.bounds.max_mean_relative_delta_ppm,
        mix.metrics.mean_relative_delta_ppm
    );
    assert_eq!(
        mix.bounds.max_rms_relative_delta_ppm,
        mix.metrics.rms_relative_delta_ppm
    );
    assert_eq!(
        mix.bounds.min_exact_match_count,
        mix.metrics.exact_match_count
    );
    assert_eq!(mix.bounds.min_correlation_ppb, mix.metrics.correlation_ppb);
    assert!(mix.metrics.max_abs_delta > 0);
    assert!(mix.metrics.max_relative_delta_ppm > 0);
    assert!(mix.metrics.mean_relative_delta_ppm > 0);
    assert!(mix.metrics.rms_relative_delta_ppm >= mix.metrics.mean_relative_delta_ppm);
    assert!(mix.metrics.exact_match_count > 0);
    assert!(mix.metrics.exact_match_count < mix.metrics.combinations);
    assert!(mix.metrics.correlation_ppb > 0);
    let first = compute_mixer_metrics(&mix.tables.pulse_table_q16, &mix.tables.tnd_table_q16)
        .expect("second recompute");
    assert_eq!(first, recomputed);
    assert_eq!(
        compute_mixer_metrics(&PULSE_TABLE, &TND_TABLE).expect("raw tables"),
        mix.metrics
    );
    assert!(compute_mixer_metrics(&PULSE_TABLE[..30], &TND_TABLE).is_err());
    assert!(compute_mixer_metrics(&PULSE_TABLE, &TND_TABLE[..202]).is_err());
}

#[test]
fn pcm_extraction_hash_frames_and_determinism_are_exact() {
    let fixture = fixture();
    let first = pcm_comparison(&fixture.pcm_fixture).expect("pcm first");
    let second = pcm_comparison(&fixture.pcm_fixture).expect("pcm second");
    assert_eq!(first.results, second.results);
    assert_eq!(first.results.len(), 8);
    assert_eq!(first.description, fixture.pcm_fixture.description);
    let mut saw_trace = false;
    let mut saw_box4 = false;
    let mut nonzero = false;
    for result in &first.results {
        assert_eq!(result.frames, fixture.pcm_fixture.frames);
        assert_eq!(result.pcm.len(), fixture.pcm_fixture.frames as usize);
        let mut bytes = Vec::new();
        for sample in &result.pcm {
            bytes.extend_from_slice(&sample.to_le_bytes());
            if *sample != 0 {
                nonzero = true;
            }
        }
        assert_eq!(result.pcm_sha256, sha256_hex(&bytes));
        assert_eq!(result.pcm_sha256.len(), 64);
        match result.mode {
            "trace" => saw_trace = true,
            "band_limited_box4" => saw_box4 = true,
            other => panic!("unexpected mode {other}"),
        }
        assert!(matches!(result.region, "ntsc" | "pal"));
        assert!(
            fixture
                .pcm_fixture
                .sample_rates
                .contains(&result.sample_rate)
        );
    }
    assert!(saw_trace && saw_box4);
    assert!(nonzero, "PCM fixture should produce non-silent output");
    // Region/rate/mode ordering: ntsc, pal outer; sample rates fixture order;
    // modes fixture order.
    let expected_order: Vec<(&str, u32, &str)> = {
        let mut out = Vec::new();
        for region in ["ntsc", "pal"] {
            for &rate in &fixture.pcm_fixture.sample_rates {
                for mode in &fixture.pcm_fixture.modes {
                    out.push((region, rate, mode.as_str()));
                }
            }
        }
        out
    };
    let actual_order: Vec<(&str, u32, &str)> = first
        .results
        .iter()
        .map(|result| (result.region, result.sample_rate, result.mode))
        .collect();
    assert_eq!(actual_order, expected_order);
}

#[test]
fn combined_and_pcm_scenarios_exercise_all_five_channels() {
    let fixture = fixture();
    let combined = scenario_by_id(&fixture, "combined_channels_safe");
    for region in [Region::Ntsc, Region::Pal] {
        let result = run_scenario(combined, region).expect("run combined");
        let counts = &result.output_event_counts;
        assert!(
            counts.pulse1 > 0
                && counts.pulse2 > 0
                && counts.triangle > 0
                && counts.noise > 0
                && counts.dmc > 0,
            "{region:?}: combined scenario must produce transitions on all five channels: {counts:?}"
        );
        let checkpoint = result
            .checkpoints
            .iter()
            .find(|checkpoint| {
                checkpoint.cycle == 4 && checkpoint.label == "m1_effective_all_channels"
            })
            .expect("combined cycle-4 checkpoint");
        let state = &checkpoint.state;
        assert!(state.pulse1.length_active && state.pulse1.length_counter > 0);
        assert!(state.pulse2.length_active && state.pulse2.length_counter > 0);
        assert!(state.triangle.linear > 0);
        assert!(state.triangle.length_active && state.triangle.length_counter > 0);
        assert!(state.noise.length_active && state.noise.length_counter > 0);
        assert!(state.dmc.active && state.dmc.bytes_remaining > 0);
    }

    let pcm = pcm_comparison(&fixture.pcm_fixture).expect("pcm");
    for result in &pcm.results {
        let min = *result.pcm.iter().min().expect("pcm non-empty");
        let max = *result.pcm.iter().max().expect("pcm non-empty");
        let distinct: std::collections::BTreeSet<i16> = result.pcm.iter().copied().collect();
        assert!(
            min < max && distinct.len() >= 8,
            "PCM result {:?}/{:?}/{} must be varied across channels (min={min}, max={max}, distinct={})",
            result.region,
            result.mode,
            result.sample_rate,
            distinct.len()
        );
    }
}

#[test]
fn golden_generation_is_repeatable_and_matches_checked_in_expected() {
    let bytes = fixture_bytes();
    let generated = generate_output_bytes(&bytes).expect("first generation");
    let repeated = generate_output_bytes(&bytes).expect("second generation");
    assert_eq!(generated, repeated, "generation must be deterministic");
    assert!(generated.ends_with(b"\n"));
    assert!(!generated.ends_with(b"\n\n"));
    let expected = fs::read(expected_path()).expect("checked-in expected output must exist");
    assert_eq!(
        generated, expected,
        "generated output differs from checked-in expected; run generate and review"
    );
    let value: Value = serde_json::from_slice(&expected).expect("expected JSON");
    assert_eq!(value["output_schema_version"], 1);
    let fixture = fixture();
    assert_eq!(value["fixture"]["fixture_id"], fixture.fixture_id.as_str());
    assert_eq!(
        value["fixture"]["scenario_count"].as_u64().unwrap() as usize,
        fixture.scenarios.len()
    );
    assert_eq!(
        value["results"].as_array().unwrap().len(),
        fixture.scenarios.len() * 2
    );
    for (index, scenario) in fixture.scenarios.iter().enumerate() {
        let ntsc = &value["results"][index * 2];
        let pal = &value["results"][index * 2 + 1];
        assert_eq!(ntsc["scenario"], scenario.id.as_str());
        assert_eq!(pal["scenario"], scenario.id.as_str());
        assert_eq!(ntsc["region"], "ntsc");
        assert_eq!(pal["region"], "pal");
        assert_eq!(ntsc["end_cycle"], scenario.end_cycle);
        assert_eq!(pal["end_cycle"], scenario.end_cycle);
    }
    assert_eq!(
        value["mixer_comparison"]["tables"]["pulse_table_q16"]
            .as_array()
            .unwrap()
            .len(),
        31
    );
    assert_eq!(
        value["mixer_comparison"]["tables"]["tnd_table_q16"]
            .as_array()
            .unwrap()
            .len(),
        203
    );
    assert_eq!(
        value["pcm_comparison"]["results"].as_array().unwrap().len(),
        8
    );
}

#[test]
fn check_detects_mutation_and_requires_trailing_newline() {
    let mini_fixture = json!({
        "schema_version": 1,
        "fixture_id": "m2-rsemu-base-apu-mini",
        "description": "mini fixture for check mutation test",
        "scenarios": [
            {
                "id": "mini",
                "description": "mini silent scenario",
                "dmc_memory": [],
                "end_cycle": 0,
                "ops": []
            }
        ],
        "pcm_fixture": {
            "description": "mini pcm",
            "dmc_memory": [],
            "writes": [
                { "cycle": 0, "address": 16384, "value": 0 }
            ],
            "frames": 1,
            "sample_rates": [8000],
            "modes": ["trace"]
        },
        "timing_policy_exclusions": [
            "mini fixture timing_policy_exclusions documents $4017 pending window and frame-clock-vs-timer ordering exclusions"
        ]
    });
    let fixture_bytes = serde_json::to_vec(&mini_fixture).expect("mini fixture");
    let generated = generate_output_bytes(&fixture_bytes).expect("mini generate");
    assert!(check_bytes(&fixture_bytes, &generated).is_ok());

    let mut mutated_output = generated.clone();
    mutated_output[0] ^= 0x01;
    assert!(check_bytes(&fixture_bytes, &mutated_output).is_err());

    let mut missing_newline = generated.clone();
    missing_newline.pop();
    assert!(check_bytes(&fixture_bytes, &missing_newline).is_err());

    let mut mutated_fixture = fixture_bytes.clone();
    mutated_fixture.push(b'\n');
    assert!(check_bytes(&mutated_fixture, &generated).is_err());
}
