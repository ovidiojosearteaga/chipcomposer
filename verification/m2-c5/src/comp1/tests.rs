use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;

const CHECKED_IN_INPUT_SHA256: &str =
    "18d17343676385d7067695822273161b0603c3fcdbc130e087d195ed0a8b2ac9";
const CHECKED_IN_EXPECTED_SHA256: &str =
    "9ef5397e1abe26061750bc2d858e3522e3a0887f39c01bf07668166afbe285fa";

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/c5_reference_input_v1_comp1.json")
}

fn expected_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("expected/c5_reference_v1_comp1.output.json")
}

fn checked_in_fixture_bytes() -> Vec<u8> {
    fs::read(fixture_path()).expect("read checked-in C5 input fixture")
}

fn checked_in_expected_bytes() -> Vec<u8> {
    fs::read(expected_path()).expect("read checked-in C5 expected output")
}

fn zero_hash() -> String {
    "0".repeat(64)
}

fn pcm_from_hex(value: &str) -> Vec<i16> {
    let bytes = hex::decode(value).expect("decode pcm hex");
    assert_eq!(bytes.len() % 2, 0);
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| i16::from_le_bytes(*chunk))
        .collect()
}

fn synthetic_fixture_value() -> Value {
    let dmc_bytes = vec![0xAAu8];
    let dmc_sha = sha256_hex(&dmc_bytes);
    let mut ops = Vec::new();
    let mut push_write = |cycle: u64, address: u16, value: u8| {
        ops.push(json!({
            "address": address,
            "cycle": cycle,
            "kind": "write",
            "value": value,
        }));
    };
    // DMC setup before $4015 enable so the enable schedules a cycle-0 fetch.
    push_write(0, 0x4010, 0x4F); // loop + rate 15
    push_write(0, 0x4012, 0x00); // $C000
    push_write(0, 0x4013, 0x00); // length 1 byte
    push_write(0, 0x4011, 0x40); // direct load 64
    push_write(0, 0x4000, 0xBF); // pulse 1 duty2 halt const 15
    push_write(0, 0x4001, 0x00);
    push_write(0, 0x4002, 0x40);
    push_write(0, 0x4003, 0x01);
    push_write(0, 0x4004, 0xBF); // pulse 2 duty2 halt const 15
    push_write(0, 0x4005, 0x00);
    push_write(0, 0x4006, 0x20);
    push_write(0, 0x4007, 0x01);
    push_write(0, 0x4008, 0xFF); // triangle control + linear 127
    push_write(0, 0x400A, 0x20);
    push_write(0, 0x400B, 0x01);
    push_write(0, 0x400C, 0x3F); // noise halt const 15
    push_write(0, 0x400E, 0x00);
    push_write(0, 0x400F, 0x01);
    push_write(0, 0x4015, 0x1F); // enable all channels incl DMC
    push_write(0, 0x4017, 0x40); // inhibit, delayed effective cycle 4
    // Loop-range operations (500..1000) plus a status read.
    push_write(500, 0x4002, 0x80);
    push_write(600, 0x4003, 0x01);
    push_write(700, 0x4002, 0x60);
    ops.push(json!({
        "address": 16405,
        "cycle": 800,
        "kind": "read",
        "label": "synthetic_status_read",
        "open_bus": 0,
    }));
    json!({
        "cases": [
            {
                "case_id": "ntsc",
                "compiler": {
                    "compilation_identity_hash": zero_hash(),
                    "compiler_version": 2,
                    "diagnostics": [
                        {
                            "message": "synthetic compiler warning",
                            "rule_id": "SYNTHETIC-WARNING",
                            "severity": "warning",
                        }
                    ],
                    "driver_binary_hash": null,
                    "driver_profile_hash": zero_hash(),
                    "driver_profile_version": 1,
                    "driver_reference": {"id": "test-driver", "version": "1"},
                    "driver_source_hash": null,
                    "duration_cycles": 20000,
                    "effect_registry_hash": zero_hash(),
                    "effect_registry_version": 1,
                    "loop_range": {"end": 1000, "start": 500},
                    "project_revision": 1,
                    "refresh_hz": 60,
                    "song_id": 2,
                    "timeline_content_hash": zero_hash(),
                },
                "dmc_memory": {
                    "base_address": 49152,
                    "bytes_hex": "aa",
                    "sha256": dmc_sha,
                },
                "hardware_model": "rp2a03",
                "operation_count": ops.len(),
                "operations": ops.clone(),
                "region": "ntsc",
                "source_project_path": "verification/m2-c5/fixtures/synthetic.json",
                "source_project_sha256": zero_hash(),
            }
        ],
        "description": "synthetic small C5 tool fixture for deterministic tests",
        "fixture_id": "m2-c5-synthetic-tests",
        "provenance": {
            "compiled_timeline_provenance": "synthetic test input",
            "generated_by": "m2-c5 tool tests",
            "reference_tool_input_rule": "synthetic small test fixture; not checked-in C5 evidence",
        },
        "reference_config": {
            "checkpoint_min_cycle": 4,
            "checkpoint_stride_cycles": 8192,
            "host_audio": {
                "include_looped": false,
                "include_unlooped": true,
                "looped_horizon": "declared_duration_cycles",
                "sample_rates_hz": [8000],
            },
            "include_final_checkpoint": true,
            "include_operation_cycle_checkpoints": true,
            "per_frame_mixer": {
                "include_looped": true,
                "include_unlooped": true,
                "looped_horizon": "declared_duration_cycles",
                "modes": ["trace", "band_limited_box4"],
                "sample_rate_hz": 8000,
            },
        },
        "schema": "chipcomposer.m2-c5-reference-input.v1",
        "schema_version": 1,
        "v1_cases": [
            {
                "case_id": "v1_ntsc",
                "declared_end_cycle": 20000,
                "dmc_image": {
                    "base_address": 49152,
                    "bytes_hex": "aa",
                    "sha256": dmc_sha,
                },
                "fixture_id": "synthetic-v1-fixture",
                "fixture_observations": [
                    {
                        "cross_model_full_state_checkpoint": false,
                        "cycle": 0,
                        "label": "cycle0_setup",
                        "note": "excluded from full-state checkpoints because $4017 at cycle 0 is in the C2-D3 pending window",
                    },
                    {
                        "cross_model_full_state_checkpoint": true,
                        "cycle": 20000,
                        "label": "tail_end",
                        "note": "final observation full-state checkpoint",
                    },
                ],
                "frame_timer_coincidence_cycles": [12000],
                "hardware_model": "rp2a03",
                "operation_count": ops.len(),
                "operations": ops,
                "region": "ntsc",
                "render_window": {
                    "frames": 90,
                    "loop_enabled": false,
                    "rendering_mode": "trace",
                    "sample_rate_hz": 8000,
                    "start_cycle": 0,
                },
                "source_fixture_path": "verification/m2-c5/fixtures/synthetic-v1.json",
                "source_fixture_sha256": zero_hash(),
            }
        ],
    })
}

fn synthetic_fixture_bytes() -> Vec<u8> {
    let mut bytes =
        serde_json::to_vec_pretty(&synthetic_fixture_value()).expect("serialize synthetic");
    bytes.push(b'\n');
    bytes
}

#[test]
fn pinned_v4_layout_patch_offsets_markers_roundtrip_and_fail_closed() {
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
        let baseline = fresh_rsemu_apu(region, 0).expect("fresh");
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
        assert_eq!(baseline_payload[NOISE_TIMER_OFFSET + 1], 0);
        assert_eq!(patched_payload[NOISE_TIMER_OFFSET + 1], 0);
        assert_eq!(baseline_payload[DMC_TIMER_OFFSET + 1], 0);
        assert_eq!(patched_payload[DMC_TIMER_OFFSET + 1], 0);
        assert_eq!(patched.ticks(), 0);
    }

    // Host-audio comparison APU uses explicit nonzero capacity with the same
    // pinned payload patch/layout.
    let host_apu =
        initialized_comparison_apu_with_capacity(Region::Ntsc, 128).expect("capacity APU");
    assert_eq!(host_apu.samples_dropped(), 0);
    assert_eq!(
        save_apu_payload(&host_apu).expect("payload").len(),
        NES_APU_V4_CHUNK_LEN
    );
    assert!(initialized_comparison_apu_with_capacity(Region::Ntsc, MAX_SAMPLE_BUFFER + 1).is_err());

    let fresh = fresh_rsemu_apu(Region::Ntsc, 0).expect("fresh");
    assert!(load_apu_payload(&fresh, &[0u8; NES_APU_V4_CHUNK_LEN - 1]).is_err());
    let mut bad = save_apu_payload(&fresh).expect("payload");
    bad[DMC_BITS_REMAINING_OFFSET] = 0;
    assert!(load_apu_payload(&fresh, &bad).is_err());
}

#[test]
fn reset_initial_state_and_first_noise_shift_align() {
    for region in [Region::Ntsc, Region::Pal] {
        let apu = initialized_comparison_apu(region).expect("init");
        let initial = extract_state(&apu, region).expect("state");
        assert_eq!(initial.pulse1.output, 0);
        assert_eq!(initial.pulse2.output, 0);
        assert_eq!(initial.triangle.output, 15);
        assert_eq!(initial.noise.shift, 1);
        assert_eq!(initial.noise.period_cpu_cycles, 4);
        assert_eq!(
            initial.dmc.rate_cpu_cycles,
            if region == Region::Ntsc { 428 } else { 398 }
        );
        assert_eq!(initial.frame.mode, "four_step");
        for expected_shift in [1u16, 1, 1, 0x4000] {
            apu.advance(1);
            let state = extract_state(&apu, region).expect("state");
            assert_eq!(state.noise.shift, expected_shift);
        }
    }
}

#[test]
fn input_schema_order_hash_loop_dmc_and_pending_window_rejections() {
    let original = checked_in_fixture_bytes();
    let base: Value = serde_json::from_slice(&original).expect("fixture JSON value");
    assert!(parse_fixture(&original).is_ok());

    let assert_rejected = |value: Value, label: &str| {
        let bytes = serde_json::to_vec(&value).expect("serialize mutated fixture");
        assert!(parse_fixture(&bytes).is_err(), "{label} should be rejected");
    };

    let mut v = base.clone();
    v["unexpected_top_level"] = json!(true);
    assert_rejected(v, "unknown top-level field");

    let mut v = base.clone();
    v["schema"] = json!("wrong.schema");
    assert_rejected(v, "wrong schema string");

    let mut v = base.clone();
    v["schema_version"] = json!(2);
    assert_rejected(v, "wrong schema version");

    let mut v = base.clone();
    v["cases"][1]["case_id"] = v["cases"][0]["case_id"].clone();
    assert_rejected(v, "duplicate case id");

    let mut v = base.clone();
    v["cases"][0]["region"] = json!("pal");
    assert_rejected(v, "case id/region/hardware mismatch");

    let mut v = base.clone();
    v["cases"][0]["hardware_model"] = json!("rp2a07");
    assert_rejected(v, "hardware model mismatch");

    let mut v = base.clone();
    v["cases"][0]["source_project_sha256"] = json!("abc");
    assert_rejected(v, "short source hash");

    let mut v = base.clone();
    v["cases"][0]["source_project_sha256"] = json!("A".repeat(64));
    assert_rejected(v, "uppercase source hash");

    let mut v = base.clone();
    v["cases"][0]["dmc_memory"]["sha256"] = json!("0".repeat(64));
    assert_rejected(v, "dmc sha256 mismatch");

    let mut v = base.clone();
    v["cases"][0]["dmc_memory"]["bytes_hex"] = json!("abc");
    assert_rejected(v, "odd dmc hex");

    let mut v = base.clone();
    v["cases"][0]["dmc_memory"]["bytes_hex"] = json!("gg");
    assert_rejected(v, "invalid dmc hex");

    let mut v = base.clone();
    v["cases"][0]["dmc_memory"]["base_address"] = json!(65530);
    v["cases"][0]["dmc_memory"]["bytes_hex"] = json!("aa".repeat(17));
    let new_dmc_sha = sha256_hex(&[0xAAu8; 17]);
    v["cases"][0]["dmc_memory"]["sha256"] = json!(new_dmc_sha);
    assert_rejected(v, "dmc memory crosses $FFFF");

    let mut v = base.clone();
    v["cases"][0]["operation_count"] = json!(1);
    assert_rejected(v, "operation_count mismatch");

    let mut v = base.clone();
    v["cases"][0]["operations"][0]["cycle"] = json!(1);
    v["cases"][0]["operations"][1]["cycle"] = json!(0);
    assert_rejected(v, "nonmonotonic operation cycles");

    let mut v = base.clone();
    let duration = v["cases"][0]["compiler"]["duration_cycles"]
        .as_u64()
        .unwrap();
    v["cases"][0]["operations"][0]["cycle"] = json!(duration + 1);
    assert_rejected(v, "operation cycle beyond duration");

    let mut v = base.clone();
    v["cases"][0]["operations"][0]["address"] = json!(16408);
    assert_rejected(v, "write address outside whitelist");

    let mut v = base.clone();
    v["cases"][0]["operations"][5] = json!({
        "address": 16404,
        "cycle": 0,
        "kind": "read",
        "label": "bad",
        "open_bus": 0,
    });
    assert_rejected(v, "read address not $4015");

    let mut v = base.clone();
    v["cases"][0]["operations"][0]["kind"] = json!("bogus");
    assert_rejected(v, "unknown op kind");

    let mut v = base.clone();
    v["cases"][0]["operations"][0]["extra"] = json!(1);
    assert_rejected(v, "unknown op field");

    let mut v = base.clone();
    v["cases"][0]["compiler"]["loop_range"] = json!({"start": 100, "end": 100});
    assert_rejected(v, "invalid loop range equal");

    let mut v = base.clone();
    v["cases"][0]["compiler"]["loop_range"] = json!({"start": 100, "end": duration + 1});
    assert_rejected(v, "loop range beyond duration");

    let mut v = base.clone();
    v["cases"][0]["compiler"]["compilation_identity_hash"] = json!("xyz");
    assert_rejected(v, "bad identity hash");

    let mut v = base.clone();
    v["cases"][0]["compiler"]["diagnostics"][0]["severity"] = json!("fatal");
    assert_rejected(v, "bad diagnostic severity");

    let mut v = base.clone();
    v["reference_config"]["checkpoint_min_cycle"] = json!(0);
    assert_rejected(v, "zero checkpoint min");

    let mut v = base.clone();
    v["reference_config"]["checkpoint_stride_cycles"] = json!(0);
    assert_rejected(v, "zero checkpoint stride");

    let mut v = base.clone();
    v["reference_config"]["per_frame_mixer"]["modes"] = json!(["bogus"]);
    assert_rejected(v, "unsupported per-frame mode");

    let mut v = base.clone();
    v["reference_config"]["per_frame_mixer"]["modes"] = json!(["trace", "trace"]);
    assert_rejected(v, "duplicate per-frame mode");

    let mut v = base.clone();
    v["reference_config"]["per_frame_mixer"]["sample_rate_hz"] = json!(0);
    assert_rejected(v, "zero per-frame sample rate");

    let mut v = base.clone();
    v["reference_config"]["per_frame_mixer"]["include_unlooped"] = json!(false);
    v["reference_config"]["per_frame_mixer"]["include_looped"] = json!(false);
    assert_rejected(v, "no per-frame loop mode");

    let mut v = base.clone();
    v["reference_config"]["per_frame_mixer"]["looped_horizon"] = json!("other");
    assert_rejected(v, "bad per-frame horizon");

    let mut v = base.clone();
    v["reference_config"]["host_audio"]["include_unlooped"] = json!(false);
    assert_rejected(v, "host audio unlooped disabled");

    let mut v = base.clone();
    v["reference_config"]["host_audio"]["include_looped"] = json!(true);
    assert_rejected(v, "host audio looped unsupported");

    let mut v = base.clone();
    v["reference_config"]["host_audio"]["sample_rates_hz"] = json!([0]);
    assert_rejected(v, "host audio zero rate");

    let mut v = base.clone();
    v["reference_config"]["host_audio"]["sample_rates_hz"] = json!([44100, 44100]);
    assert_rejected(v, "host audio duplicate rate");

    // Pending $4017 window guard: insert a status read at cycle 1 (window
    // [0,4)) into the C5 fixture.
    let mut v = base.clone();
    let ops = v["cases"][0]["operations"].as_array_mut().unwrap();
    // Insert a read after the initial cycle-0 operations but before positive ops.
    let insert_index = ops
        .iter()
        .position(|op| op["cycle"].as_u64().unwrap() > 1)
        .unwrap_or(ops.len());
    ops.insert(
        insert_index,
        json!({
            "address": 16405,
            "cycle": 1,
            "kind": "read",
            "label": "pending_window_read",
            "open_bus": 0,
        }),
    );
    let count = ops.len() as u64;
    v["cases"][0]["operation_count"] = json!(count);
    assert_rejected(v, "status read inside $4017 pending window");

    // COMP-1 manual v1 schema/hash/order/read/pending-window rejections.
    let mut v = base.clone();
    v["v1_cases"] = json!([]);
    assert_rejected(v, "empty v1_cases");

    let mut v = base.clone();
    v["v1_cases"][0]["case_id"] = json!("ntsc");
    assert_rejected(v, "v1 case id collides with compiled case id");

    let mut v = base.clone();
    v["v1_cases"][0]["case_id"] = json!("manual_wrong");
    assert_rejected(v, "v1 case id not matching v1_region contract");

    let mut v = base.clone();
    v["v1_cases"][0]["source_fixture_sha256"] = json!("00");
    assert_rejected(v, "bad v1 source fixture hash");

    let mut v = base.clone();
    v["v1_cases"][0]["render_window"]["loop_enabled"] = json!(true);
    assert_rejected(v, "v1 render window loop enabled");

    let mut v = base.clone();
    v["v1_cases"][0]["render_window"]["frames"] = json!(0);
    assert_rejected(v, "v1 render window zero frames");

    let mut v = base.clone();
    v["v1_cases"][0]["declared_end_cycle"] = json!(0);
    assert_rejected(v, "v1 zero declared end");

    let mut v = base.clone();
    v["v1_cases"][0]["dmc_image"]["sha256"] = json!("0".repeat(64));
    assert_rejected(v, "v1 dmc sha mismatch");

    let mut v = base.clone();
    v["v1_cases"][0]["operation_count"] = json!(109);
    assert_rejected(v, "v1 operation count mismatch");

    let mut v = base.clone();
    let count = v["v1_cases"][0]["operations"].as_array().unwrap().len();
    v["v1_cases"][0]["operations"].as_array_mut().unwrap().pop();
    v["v1_cases"][0]["operation_count"] = json!(count - 1);
    assert_rejected(v, "v1 missing read_status operation");

    let mut v = base.clone();
    v["v1_cases"][0]["operations"][0]["address"] = json!(16408);
    assert_rejected(v, "v1 unsupported write address");

    let mut v = base.clone();
    let read_index = v["v1_cases"][0]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .position(|op| op["kind"] == "read")
        .unwrap();
    v["v1_cases"][0]["operations"][read_index]["label"] = json!("");
    assert_rejected(v, "v1 read status empty label");

    let mut v = base.clone();
    let read_index = v["v1_cases"][0]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .position(|op| op["kind"] == "read")
        .unwrap();
    v["v1_cases"][0]["operations"][read_index]["address"] = json!(16404);
    assert_rejected(v, "v1 read status wrong address");

    let mut v = base.clone();
    v["v1_cases"][0]["operations"][0]["cycle"] = json!(1);
    v["v1_cases"][0]["operations"][1]["cycle"] = json!(0);
    assert_rejected(v, "v1 nonmonotonic operation order");

    let mut v = base.clone();
    v["v1_cases"][0]["fixture_observations"][0]["cross_model_full_state_checkpoint"] = json!(true);
    assert_rejected(v, "v1 cycle0 full-state checkpoint inside pending window");

    let mut v = base.clone();
    v["v1_cases"][0]["fixture_observations"][0]["label"] = json!("");
    assert_rejected(v, "v1 observation empty label");

    let mut v = base.clone();
    v["v1_cases"][0]["frame_timer_coincidence_cycles"] = json!([2349115, 2341657]);
    assert_rejected(v, "v1 unsorted collision cycles");

    let mut v = base.clone();
    v["v1_cases"][0]["frame_timer_coincidence_cycles"] = json!([2]);
    assert_rejected(v, "v1 collision cycle inside pending window");

    let mut v = base.clone();
    v["v1_cases"][0]["operations"][0]["extra"] = json!(1);
    assert_rejected(v, "v1 unknown operation field");

    // Pending window guard for dense checkpoints: synthetic fixture with
    // checkpoint_min_cycle 2 falls inside [0,4) after cycle-0 $4017 write.
    let mut synthetic = synthetic_fixture_value();
    synthetic["reference_config"]["checkpoint_min_cycle"] = json!(2);
    assert_rejected(synthetic, "checkpoint inside $4017 pending window");
}

#[test]
fn canonical_expected_and_check_mutation_plus_trailing_newline() {
    let fixture = synthetic_fixture_bytes();
    let generated = generate_output_bytes(&fixture).expect("synthetic generate");
    let generated_again = generate_output_bytes(&fixture).expect("synthetic generate again");
    assert_eq!(
        generated, generated_again,
        "synthetic generation must be deterministic"
    );
    assert!(generated.ends_with(b"\n"));
    assert!(!generated.ends_with(b"\n\n"));
    let parsed: ReferenceOutput =
        serde_json::from_slice(&generated).expect("parse generated canonical output");
    let mut canonical = serde_json::to_vec_pretty(&parsed).expect("reserialize output");
    canonical.push(b'\n');
    assert_eq!(
        canonical, generated,
        "tool output must be canonical pretty JSON + newline"
    );
    assert!(check_bytes(&fixture, &generated).is_ok());

    let mut mutated_output = generated.clone();
    mutated_output[0] ^= 0x01;
    assert!(check_bytes(&fixture, &mutated_output).is_err());

    let mut missing_newline = generated.clone();
    missing_newline.pop();
    assert!(check_bytes(&fixture, &missing_newline).is_err());

    let mut extra_newline = generated.clone();
    extra_newline.push(b'\n');
    assert!(check_bytes(&fixture, &extra_newline).is_err());

    let mut mutated_fixture = fixture.clone();
    mutated_fixture.push(b'\n');
    assert!(check_bytes(&mutated_fixture, &generated).is_err());
}

#[test]
fn synthetic_replay_loop_expansion_service_ordering_and_checkpoints() {
    let fixture_bytes = synthetic_fixture_bytes();
    let fixture = parse_fixture(&fixture_bytes).expect("parse synthetic fixture");
    let case = &fixture.cases[0];
    assert_eq!(case.compiler.duration_cycles, 20_000);
    assert_eq!(
        case.compiler.loop_range,
        LoopRange {
            start: 500,
            end: 1000
        }
    );

    // Unlooped checkpoint cycles: min, operation cycles, stride multiples,
    // duration; labels and order deterministic.
    let sparse = unlooped_checkpoint_cycles(&fixture.reference_config, case);
    assert_eq!(sparse, vec![4, 500, 600, 700, 800, 8192, 16384, 20000]);
    let (dense_stride, dense) = dense_checkpoint_cycles(&fixture.reference_config, case, &sparse);
    assert_eq!(dense_stride, 512);
    assert!(dense.windows(2).all(|pair| pair[0] < pair[1]));
    for expected_cycle in [4, 500, 600, 700, 800, 512, 1024, 8192, 16384, 20000] {
        assert!(
            dense.contains(&expected_cycle),
            "missing dense cycle {expected_cycle}"
        );
    }
    assert!(max_checkpoint_gap(&dense) <= 512);
    assert_eq!(sparse.iter().filter(|&&c| c == 20000).count(), 1);

    let unlooped_case =
        replay_unlooped_digital(case, &fixture.reference_config).expect("unlooped replay");
    let unlooped = &unlooped_case.unlooped;
    assert_eq!(unlooped.checkpoint_cycles, sparse);
    assert_eq!(unlooped.checkpoints.len(), sparse.len());
    assert_eq!(unlooped.checkpoints[0].cycle, 4);
    assert_eq!(unlooped.checkpoints[0].label, "unlooped_cycle_4");
    assert_eq!(unlooped.checkpoints.last().unwrap().cycle, 20_000);
    assert_eq!(unlooped.final_state.cycle, 20_000);
    assert!(unlooped.dense_coverage.max_checkpoint_gap_cycles <= 512);
    assert_eq!(unlooped.dense_coverage.stride_cycles, 512);
    assert!(!unlooped.fetch_completions.is_empty());
    assert_eq!(unlooped.fetch_completions[0].cycle, 0);
    assert_eq!(unlooped.fetch_completions[0].address, 0xC000);
    assert_eq!(unlooped.fetch_completions[0].byte, 0xAA);
    assert_eq!(unlooped.fetch_completions[0].kind, "load");
    assert!(
        unlooped
            .fetch_completions
            .iter()
            .all(|f| f.accepted && f.address == 0xC000)
    );
    assert!(
        unlooped
            .fetch_completions
            .windows(2)
            .all(|pair| pair[0].cycle <= pair[1].cycle)
    );
    assert!(
        unlooped.fetch_completions.len() > 10,
        "DMC loop reloads must be serviced"
    );
    assert!(
        unlooped_case
            .collision_audit
            .unlooped
            .dmc_4011_collisions
            .is_empty()
    );
    assert!(
        unlooped_case
            .collision_audit
            .looped
            .dmc_4011_collisions
            .is_empty()
    );
    assert!(unlooped_case.collision_audit.unlooped.dmc_clock_count > 0);

    // Loop schedule expansion mirrors production TimelineContext semantics.
    let looped_schedule = scheduled_operations(
        &case.operations,
        true,
        Some(case.compiler.loop_range),
        20_000,
    )
    .expect("loop schedule");
    let pre_loop_ops = looped_schedule.iter().filter(|op| op.cycle < 500).count();
    let original_pre_loop = case.operations.iter().filter(|op| op.cycle() < 500).count();
    assert_eq!(pre_loop_ops, original_pre_loop, "pre-loop ops applied once");
    assert!(looped_schedule.iter().any(|op| op.cycle == 500));
    assert!(looped_schedule.iter().any(|op| op.cycle == 1000));
    assert!(looped_schedule.iter().any(|op| op.cycle == 1100));
    assert!(looped_schedule.iter().any(|op| op.cycle == 1200));
    assert!(looped_schedule.iter().any(|op| op.cycle == 1300));
    assert!(!looped_schedule.iter().any(|op| op.cycle == 1005));
    assert_eq!(
        looped_schedule.iter().filter(|op| op.cycle == 1000).count(),
        1,
        "original cycle-500 op repeats at 1000"
    );
    assert!(looped_schedule.iter().all(|op| op.cycle <= 20_000));
    // Same-cycle original ordering is preserved (e.g., multiple cycle-0 writes).
    let cycle_zero_orders: Vec<usize> = looped_schedule
        .iter()
        .filter(|op| op.cycle == 0)
        .map(|op| op.original_index)
        .collect();
    let mut sorted_orders = cycle_zero_orders.clone();
    sorted_orders.sort_unstable();
    assert_eq!(cycle_zero_orders, sorted_orders);
    assert_eq!(cycle_zero_orders.len(), 20);

    let looped_cycles = looped_checkpoint_cycles(case);
    assert_eq!(
        looped_cycles,
        vec![500, 1000, 1125, 1250, 1500, 2000, 20_000]
    );
    let (looped, looped_audit) =
        replay_looped_digital(case, Region::Ntsc, &looped_cycles).expect("looped replay");
    assert_eq!(looped.checkpoint_cycles, looped_cycles);
    assert_eq!(looped.checkpoints.len(), looped_cycles.len());
    assert_eq!(looped.checkpoints[0].label, "looped_cycle_500");
    assert!(looped_audit.dmc_4011_collisions.is_empty());
    let (looped_again, _) =
        replay_looped_digital(case, Region::Ntsc, &looped_cycles).expect("looped replay again");
    assert_eq!(
        looped.checkpoints, looped_again.checkpoints,
        "looped checkpoint replay must be deterministic"
    );
    let unlooped_again =
        replay_unlooped_digital(case, &fixture.reference_config).expect("unlooped replay again");
    assert_eq!(unlooped.checkpoints, unlooped_again.unlooped.checkpoints);

    // $4011/DMC-clock collision audit fails closed at a modeled clock cycle.
    let mut colliding_ops = vec![ScheduledOp {
        cycle: 0,
        original_index: 0,
        kind: ScheduledOpKind::Write {
            address: 0x4010,
            value: 0x0F,
        },
    }];
    colliding_ops.push(ScheduledOp {
        cycle: 428,
        original_index: 1,
        kind: ScheduledOpKind::Write {
            address: 0x4011,
            value: 0x40,
        },
    });
    assert!(
        audit_dmc_4011_collisions(Region::Ntsc, &colliding_ops, 500, "collision test").is_err()
    );
    let non_colliding_ops = vec![ScheduledOp {
        cycle: 427,
        original_index: 0,
        kind: ScheduledOpKind::Write {
            address: 0x4011,
            value: 0x40,
        },
    }];
    assert!(audit_dmc_4011_collisions(Region::Ntsc, &non_colliding_ops, 500, "ok test").is_ok());

    // COMP-1 manual v1 synthetic replay: original operation order/cycles
    // preserved, status read recorded exactly, cycle0 pending-window
    // observation excluded from full-state checkpoints, collision cycle and
    // observations included, deterministic repeat.
    let manual = &fixture.v1_cases[0];
    assert_eq!(manual.operations, fixture.cases[0].operations);
    let manual_ref =
        replay_manual_v1_case(manual, &fixture.reference_config).expect("manual v1 replay");
    assert_eq!(manual_ref.operation_count, manual.operations.len());
    assert_eq!(
        manual_ref.operations_sha256,
        json_sha256(&manual.operations).expect("manual ops sha")
    );
    assert_eq!(manual_ref.operation_cycles, vec![0, 500, 600, 700, 800]);
    assert_eq!(manual_ref.fixture_observations, manual.fixture_observations);
    assert_eq!(manual_ref.status_reads.len(), 1);
    assert_eq!(manual_ref.status_reads[0].cycle, 800);
    assert_eq!(manual_ref.status_reads[0].label, "synthetic_status_read");
    assert_eq!(manual_ref.status_reads[0].address, 0x4015);
    assert_eq!(manual_ref.status_reads[0].open_bus, 0);
    assert_eq!(manual_ref.status_reads[0].value, 0x11);
    assert!(!manual_ref.unlooped.checkpoint_cycles.contains(&0));
    for cycle in [4, 500, 600, 700, 800, 12000, 20000] {
        assert!(manual_ref.unlooped.checkpoint_cycles.contains(&cycle));
    }
    let manual_dense_cycles: Vec<u64> = manual_ref
        .unlooped
        .dense_coverage
        .checkpoints
        .iter()
        .map(|cp| cp.cycle)
        .collect();
    assert!(!manual_dense_cycles.contains(&0));
    assert!(manual_dense_cycles.contains(&800));
    assert!(manual_dense_cycles.contains(&12000));
    assert!(manual_dense_cycles.contains(&20000));
    assert!(manual_ref.unlooped.dense_coverage.max_checkpoint_gap_cycles <= 512);
    assert_eq!(manual_ref.unlooped.dense_coverage.stride_cycles, 512);
    assert!(
        manual_ref
            .collision_audit
            .unlooped
            .dmc_4011_collisions
            .is_empty()
    );
    assert!(!manual_ref.unlooped.fetch_completions.is_empty());
    assert!(
        manual_ref
            .unlooped
            .fetch_completions
            .iter()
            .all(|f| f.accepted)
    );
    let manual_repeat =
        replay_manual_v1_case(manual, &fixture.reference_config).expect("manual v1 replay again");
    assert_eq!(
        manual_ref.status_reads, manual_repeat.status_reads,
        "manual status read recording must be deterministic"
    );
    assert_eq!(
        manual_ref.unlooped.checkpoints,
        manual_repeat.unlooped.checkpoints
    );
}

#[test]
fn mixer_reference_bounds_are_recomputed_exact() {
    let mix = mixer_reference().expect("mixer reference");
    assert!(mix.label.contains("quantitative/diagnostic"));
    assert!(mix.label.contains("not exact equality"));
    assert_eq!(mix.tables.pulse_table_q16.len(), 31);
    assert_eq!(mix.tables.tnd_table_q16.len(), 203);
    assert_eq!(mix.tables.pulse_table_q16, PULSE_TABLE.to_vec());
    assert_eq!(mix.tables.tnd_table_q16, TND_TABLE.to_vec());
    let recomputed = compute_mixer_metrics(&mix.tables.pulse_table_q16, &mix.tables.tnd_table_q16)
        .expect("recompute metrics");
    assert_eq!(recomputed, mix.metrics);
    assert_eq!(mix.metrics.combinations, 8_388_608);
    assert_eq!(mix.metrics.max_abs_delta, C2_D4_EXHAUSTIVE_MAX_ABS_DELTA);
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
    assert_eq!(
        compute_mixer_metrics(&mix.tables.pulse_table_q16, &mix.tables.tnd_table_q16).unwrap(),
        recomputed
    );
    assert_eq!(
        compute_mixer_metrics(&PULSE_TABLE, &TND_TABLE).unwrap(),
        mix.metrics
    );
    assert!(compute_mixer_metrics(&PULSE_TABLE[..30], &TND_TABLE).is_err());
    assert!(compute_mixer_metrics(&PULSE_TABLE, &TND_TABLE[..202]).is_err());
}

#[test]
fn synthetic_host_audio_integration_is_non_silent_deterministic_and_pinned() {
    let fixture_bytes = synthetic_fixture_bytes();
    let fixture = parse_fixture(&fixture_bytes).expect("parse synthetic");
    let case = &fixture.cases[0];
    assert_eq!(
        fixture.reference_config.host_audio.sample_rates_hz,
        vec![8000]
    );
    let first = render_host_audio_reference(case, 8000).expect("host audio first");
    let second = render_host_audio_reference(case, 8000).expect("host audio second");
    assert_eq!(
        serde_json::to_vec(&first).expect("serialize first host result"),
        serde_json::to_vec(&second).expect("serialize second host result"),
        "host audio reference must be deterministic"
    );
    assert!(first.capacity_samples > 0);
    assert!(first.capacity_samples <= MAX_SAMPLE_BUFFER);
    assert!(first.capacity_samples >= first.apu_get_cycle_samples_expected);
    assert_eq!(first.dropped, 0);
    assert_eq!(first.apu_samples_dropped, 0);
    assert_eq!(first.produced, first.frames);
    assert_eq!(first.pulled_frames, first.frames);
    assert!(first.frames > 0);
    assert!(first.frames <= first.production_frames);
    let first_pcm = pcm_from_hex(&first.pcm_le_hex);
    assert_eq!(first_pcm.len() as u64, first.frames);
    assert_eq!(first.pcm_sha256, sha256_hex(&pcm_le_bytes(&first_pcm)));
    assert!(
        first_pcm.iter().any(|&sample| sample != 0),
        "synthetic host PCM must be non-silent"
    );
    assert_eq!(first.source_info.rate_num, 9_843_750);
    assert_eq!(first.source_info.rate_den, 11);
    assert_eq!(first.source_info.channels, 1);
    assert_eq!(first.source_info.preferred_format, "s16");
    assert_eq!(
        first.source_info.output_stage,
        vec![
            PoleInfo {
                kind: "high-pass".to_string(),
                corner_hz: 90
            },
            PoleInfo {
                kind: "high-pass".to_string(),
                corner_hz: 440
            },
            PoleInfo {
                kind: "low-pass".to_string(),
                corner_hz: 14_000
            },
        ]
    );
    assert_eq!(first.stream_info.out_rate_hz, 8000);
    assert_eq!(first.stream_info.channels, 1);
    assert_eq!(first.stream_info.format, "s16");
    assert_eq!(first.resampler.period, 9_843_750);
    assert_eq!(first.resampler.step, 8000 * 11);
    assert_eq!(first.resampler.phase_initial, 0);
    assert_eq!(
        first.resampler.first_emission_input_frames,
        first.resampler.period.div_ceil(first.resampler.step)
    );
    assert!(!first.resampler.trailing_partial_window_emitted);
    assert!(first.queue_limit_frames > first.frames);
}

#[test]
fn checked_in_expected_pins_validate_and_mirror_tool_metadata() {
    let input_bytes = checked_in_fixture_bytes();
    let expected_bytes = checked_in_expected_bytes();
    assert_eq!(sha256_hex(&input_bytes), CHECKED_IN_INPUT_SHA256);
    assert_eq!(sha256_hex(&expected_bytes), CHECKED_IN_EXPECTED_SHA256);
    validate_expected_document(&input_bytes, &expected_bytes)
        .expect("checked-in expected validates");
    let fixture = parse_fixture(&input_bytes).expect("parse checked-in input");
    let output: ReferenceOutput =
        serde_json::from_slice(&expected_bytes).expect("parse checked-in expected");
    assert_eq!(output.tool.name, TOOL_NAME);
    assert_eq!(
        output.tool.reference.rsemu_dev_nes.version,
        R_SEMU_DEV_NES_VERSION
    );
    assert_eq!(
        output
            .tool
            .reference
            .rsemu_dev_nes
            .crates_io_checksum_sha256,
        R_SEMU_DEV_NES_CHECKSUM
    );
    assert_eq!(
        output.tool.reference.rsemu_dev_nes.git_commit,
        R_SEMU_DEV_NES_GIT_COMMIT
    );
    assert_eq!(output.tool.reference.rsemu_dev_nes.license, "MIT");
    assert_eq!(
        output.tool.reference.rsemu_core.version,
        R_SEMU_CORE_VERSION
    );
    assert_eq!(
        output.tool.reference.rsemu_core.crates_io_checksum_sha256,
        R_SEMU_CORE_CHECKSUM
    );
    assert_eq!(
        output.tool.reference.rsemu_core.git_commit,
        R_SEMU_CORE_GIT_COMMIT
    );
    assert_eq!(output.tool.reference.rsemu_core.license, "MIT");
    assert_eq!(output.tool.tool_lockfile_sha256, TOOL_LOCKFILE_SHA256);
    assert_eq!(output.fixture.input_file_sha256, CHECKED_IN_INPUT_SHA256);
    assert_eq!(output.fixture.fixture_id, fixture.fixture_id);
    assert_eq!(output.cases.len(), fixture.cases.len());
    assert_eq!(output.v1_cases.len(), fixture.v1_cases.len());
    assert_eq!(fixture.v1_cases.len(), 2);
    assert_eq!(output.fixture.v1_case_count, 2);
    for (index, v1) in output.v1_cases.iter().enumerate() {
        let source = &fixture.v1_cases[index];
        assert_eq!(v1.case_id, source.case_id);
        assert_eq!(v1.operation_count, 110);
        assert_eq!(v1.fixture_observations, source.fixture_observations);
        assert_eq!(
            v1.frame_timer_coincidence_cycles,
            source.frame_timer_coincidence_cycles
        );
        assert_eq!(v1.status_reads.len(), 1);
        assert_eq!(v1.status_reads[0].cycle, 2_500_000);
        assert_eq!(v1.status_reads[0].open_bus, 0x20);
        assert_eq!(v1.status_reads[0].value, 0x20);
        assert_eq!(v1.status_reads[0].address, 0x4015);
        assert!(v1.collision_audit.unlooped.dmc_4011_collisions.is_empty());
        assert_eq!(
            v1.collision_audit.unlooped.dmc_4011_write_cycles,
            vec![0, 2_450_000]
        );
        assert!(v1.unlooped.dense_coverage.max_checkpoint_gap_cycles <= 512);
        assert!(!v1.unlooped.checkpoint_cycles.contains(&0));
        assert!(v1.unlooped.checkpoint_cycles.contains(&2_500_000));
        assert!(v1.unlooped.checkpoint_cycles.contains(&2_600_000));
        assert!(
            v1.unlooped
                .dense_coverage
                .checkpoints
                .iter()
                .any(|cp| cp.cycle == 2_500_000)
        );
        assert!(
            v1.unlooped
                .checkpoints
                .iter()
                .any(|cp| cp.cycle == 2_500_000)
        );
        for &cycle in &v1.frame_timer_coincidence_cycles {
            assert!(v1.unlooped.checkpoints.iter().any(|cp| cp.cycle == cycle));
        }
        assert!(!v1.unlooped.fetch_completions.is_empty());
        assert!(v1.unlooped.fetch_completions.iter().all(|f| f.accepted));
    }
    assert_eq!(
        output
            .v1_cases
            .iter()
            .find(|c| c.case_id == "v1_ntsc")
            .unwrap()
            .frame_timer_coincidence_cycles,
        vec![2_341_657, 2_349_115, 2_356_573, 2_364_031]
    );
    assert!(
        output
            .v1_cases
            .iter()
            .find(|c| c.case_id == "v1_pal")
            .unwrap()
            .frame_timer_coincidence_cycles
            .is_empty()
    );
    assert_eq!(output.mixer_reference.metrics.max_abs_delta, 456);
    assert_eq!(output.mixer_reference.bounds.max_abs_delta, 456);
    assert_eq!(
        output.per_frame_mixer.mixer_bound_abs_delta_canonical,
        C2_D4_EXHAUSTIVE_MAX_ABS_DELTA
    );
    assert_eq!(
        output.per_frame_mixer.results.len(),
        fixture.cases.len() * 2 * 2 + fixture.v1_cases.len() * 2
    );
    assert_eq!(
        output.host_audio_pcm.results.len(),
        (fixture.cases.len() + fixture.v1_cases.len()) * 2
    );
    for result in &output.per_frame_mixer.results {
        let pcm = pcm_from_hex(&result.pcm_le_hex);
        assert_eq!(pcm.len() as u64, result.frames);
        assert_eq!(result.pcm_sha256, sha256_hex(&pcm_le_bytes(&pcm)));
        if result.case_id.starts_with("v1_") {
            assert_eq!(result.loop_mode, "unlooped");
            assert_eq!(result.sample_rate_hz, 44_100);
            assert_eq!(
                result.frames,
                if result.case_id == "v1_ntsc" {
                    64_064
                } else {
                    68_964
                }
            );
            assert_eq!(result.horizon_cycles, 2_600_000);
        }
    }
    for result in &output.host_audio_pcm.results {
        let pcm = pcm_from_hex(&result.pcm_le_hex);
        assert_eq!(pcm.len() as u64, result.frames);
        assert_eq!(result.pcm_sha256, sha256_hex(&pcm_le_bytes(&pcm)));
        assert_eq!(result.dropped, 0);
        assert_eq!(result.apu_samples_dropped, 0);
        assert!(result.capacity_samples > 0);
        assert!(result.production_frames >= result.frames);
        assert!(result.production_frames - result.frames <= 1);
        if result.case_id.starts_with("v1_") {
            let expected_diff = if result.case_id == "v1_ntsc" && result.sample_rate_hz == 44_100 {
                0
            } else {
                1
            };
            assert_eq!(result.production_frames - result.frames, expected_diff);
            assert_eq!(result.horizon_cycles, 2_600_000);
        } else {
            assert_eq!(result.frames + 1, result.production_frames);
        }
    }
    // Canonical pretty JSON + trailing newline round-trip.
    let mut canonical = serde_json::to_vec_pretty(&output).expect("reserialize checked-in output");
    canonical.push(b'\n');
    assert_eq!(canonical, expected_bytes);
    // Mutation detection through structural validation.
    let mut mutated = expected_bytes.clone();
    mutated[0] ^= 0x01;
    assert!(validate_expected_document(&input_bytes, &mutated).is_err());
    let mut changed_fixture = input_bytes.clone();
    changed_fixture.push(b'\n');
    assert!(validate_expected_document(&changed_fixture, &expected_bytes).is_err());
}
