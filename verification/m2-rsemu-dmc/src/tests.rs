use std::fs;
use std::path::Path;

use super::*;

const FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/fixtures/dmc_reference_v1.json"
);
const EXPECTED_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/expected/dmc_reference_v1.output.json"
);

#[test]
fn checked_in_expected_output_is_exact_reference_golden() {
    let fixture = fs::read(FIXTURE_PATH).expect("read fixture");
    let expected = fs::read(EXPECTED_PATH).expect("read expected output");
    let generated = generate_output_bytes(&fixture).expect("generate output");
    assert_eq!(
        String::from_utf8_lossy(&generated),
        String::from_utf8_lossy(&expected),
        "expected output must match the pinned reference generation exactly"
    );
    let (fixture_sha, output_sha) =
        check_from_paths(Path::new(FIXTURE_PATH), Path::new(EXPECTED_PATH))
            .expect("check expected output");
    assert_eq!(fixture_sha, sha256_hex(&fixture));
    assert_eq!(output_sha, sha256_hex(&expected));
}

#[test]
fn fixture_covers_both_regions_and_required_dmc_surfaces() {
    let fixture_bytes = fs::read(FIXTURE_PATH).expect("read fixture");
    let fixture = parse_fixture(&fixture_bytes).expect("parse fixture");
    let output = run_fixture(&fixture_bytes).expect("run fixture");
    assert_eq!(output.results.len(), fixture.scenarios.len() * 2);
    for scenario in &fixture.scenarios {
        for region in ["ntsc", "pal"] {
            let result = output
                .results
                .iter()
                .find(|r| r.scenario == scenario.id && r.region == region)
                .unwrap_or_else(|| panic!("missing result {} {region}", scenario.id));
            assert_eq!(result.end_cycle, scenario.end_cycle);
            assert_eq!(
                result.dmc_memory_sha256,
                scenario.dmc_memory.canonical_sha256()
            );
        }
    }

    let single = output
        .results
        .iter()
        .find(|r| r.scenario == "single_byte_lsb_first_irq_status" && r.region == "ntsc")
        .expect("single byte result");
    assert_eq!(single.fetch_requests.len(), 1);
    assert_eq!(single.fetch_completions.len(), 1);
    assert_eq!(single.fetch_completions[0].byte, 0xA5);
    assert_eq!(
        single.output_level_events.len(),
        9,
        "direct load + eight LSB-first bit updates"
    );
    assert_eq!(
        single
            .output_level_events
            .iter()
            .skip(1)
            .map(|event| event.level)
            .collect::<Vec<_>>(),
        vec![66, 64, 66, 64, 62, 64, 62, 64],
        "0xA5 LSB-first conditional +/-2 decode from level 64"
    );
    let status_values = single
        .status_reads
        .iter()
        .map(|read| (read.label.as_str(), read.value))
        .collect::<Vec<_>>();
    assert_eq!(
        status_values,
        vec![
            ("before_enable", 0x00),
            ("after_enable_active", 0x80),
            ("after_final_fetch_irq", 0x80),
            ("read_does_not_clear_dmc_irq", 0x80),
            ("after_4015_write_clears_irq", 0x00),
        ]
    );

    let direct = output
        .results
        .iter()
        .find(|r| r.scenario == "direct_load_levels" && r.region == "pal")
        .expect("direct load result");
    assert_eq!(
        direct
            .output_level_events
            .iter()
            .map(|event| event.level)
            .collect::<Vec<_>>(),
        vec![64, 1, 126, 127, 0]
    );
    assert!(direct.fetch_requests.is_empty());
    assert!(direct.fetch_completions.is_empty());

    let looped = output
        .results
        .iter()
        .find(|r| r.scenario == "loop_reload_no_irq" && r.region == "ntsc")
        .expect("loop result");
    assert_eq!(looped.fetch_completions.len(), 4);
    assert!(looped.status_reads.iter().all(|read| !read.dmc_irq));
    assert!(looped.status_reads.iter().all(|read| read.dmc_active));

    let boundary_low = output
        .results
        .iter()
        .find(|r| r.scenario == "delta_boundary_low_level1_byte00" && r.region == "ntsc")
        .expect("low boundary result");
    assert_eq!(boundary_low.final_state.output_level, 1);
    assert_eq!(boundary_low.output_level_events.len(), 1);

    let boundary_high = output
        .results
        .iter()
        .find(|r| r.scenario == "delta_boundary_high_level126_byteff" && r.region == "pal")
        .expect("high boundary result");
    assert_eq!(boundary_high.final_state.output_level, 126);
    assert_eq!(boundary_high.output_level_events.len(), 1);

    let rate0_ntsc = output
        .results
        .iter()
        .find(|r| r.scenario == "rate_index_0_single_byte" && r.region == "ntsc")
        .expect("rate0 ntsc result");
    let rate0_pal = output
        .results
        .iter()
        .find(|r| r.scenario == "rate_index_0_single_byte" && r.region == "pal")
        .expect("rate0 pal result");
    assert_eq!(rate0_ntsc.output_level_events.len(), 9);
    assert_eq!(rate0_pal.output_level_events.len(), 9);
    assert_ne!(
        rate0_ntsc.output_level_events[1].cycle, rate0_pal.output_level_events[1].cycle,
        "rate index 0 has distinct region periods"
    );
}

#[test]
fn initialized_reset_model_has_declared_timer_phase_and_empty_shifter_boundary() {
    for (region, t0, rate15_first_level, rate0_first_level) in [
        (Region::Ntsc, 428u64, 482u64, 856u64),
        (Region::Pal, 398u64, 448u64, 796u64),
    ] {
        for (rate_index, expected_first_level) in
            [(0x0Fu8, rate15_first_level), (0x00u8, rate0_first_level)]
        {
            let apu = initialized_comparison_apu(region).expect("initialized comparison APU");
            apu.write(0x11, 0x40); // $4011 = 64
            apu.write(0x10, rate_index); // $4010 = rate index, no IRQ/loop
            apu.write(0x12, 0x00); // $4012 = sample address $C000
            apu.write(0x13, 0x00); // $4013 = 1 byte
            apu.write(0x15, 0x10); // enable: synchronous reader service
            let request = apu.dma_request().expect("enable schedules load request");
            assert_eq!(request.at, 0);
            assert!(apu.dma_complete(request.serial, 0x01));
            assert_eq!(apu.ticks(), 0);
            assert_eq!(apu.dmc_output(), 64);

            apu.advance_to(t0 - 1);
            assert_eq!(apu.dmc_output(), 64, "no output change before first clock");
            apu.advance_to(t0);
            assert_eq!(
                apu.dmc_output(),
                64,
                "{region:?} rate {rate_index}: empty-shifter boundary clock loads without delta"
            );
            apu.advance_to(expected_first_level - 1);
            assert_eq!(apu.dmc_output(), 64);
            apu.advance_to(expected_first_level);
            assert_eq!(
                apu.dmc_output(),
                66,
                "{region:?} rate {rate_index}: first level event must occur at {expected_first_level}"
            );
        }
    }
}

#[test]
fn snapshot_reset_payload_layout_and_round_trip_are_pinned() {
    for (region, expected_timer) in [
        (Region::Ntsc, RESET_DMC_TIMER_NTSC),
        (Region::Pal, RESET_DMC_TIMER_PAL),
    ] {
        let fresh = fresh_rsemu_apu(region).expect("fresh put-phase=1 APU");
        let baseline = save_apu_payload(&fresh).expect("save baseline payload");
        assert_eq!(baseline.len(), NES_APU_V4_CHUNK_LEN);
        assert_eq!(baseline[DMC_CHUNK_OFFSET + 13], 8);
        assert_eq!(baseline[DMC_CHUNK_OFFSET + 14], 1);
        assert_eq!(&baseline[DMC_TIMER_OFFSET..DMC_TIMER_OFFSET + 2], &[0, 0]);
        assert_eq!(
            &baseline[CORE_PHASE_OFFSET..CORE_PHASE_OFFSET + 8],
            &1u64.to_le_bytes()[..]
        );
        assert!(
            baseline[CORE_TICKS_OFFSET..CORE_PHASE_OFFSET]
                .iter()
                .all(|&byte| byte == 0)
        );

        let reloaded = fresh_rsemu_apu(region).expect("second fresh APU");
        load_apu_payload(&reloaded, &baseline).expect("load baseline payload");
        assert_eq!(reloaded.ticks(), 0);
        assert_eq!(
            save_apu_payload(&reloaded).expect("re-save baseline payload"),
            baseline,
            "baseline payload must round-trip through Device::save/Device::load"
        );

        let initialized = initialized_comparison_apu(region).expect("initialized comparison APU");
        assert_eq!(initialized.ticks(), 0);
        let patched = save_apu_payload(&initialized).expect("save initialized payload");
        assert_eq!(patched.len(), NES_APU_V4_CHUNK_LEN);
        let changed_offsets: Vec<usize> = baseline
            .iter()
            .zip(patched.iter())
            .enumerate()
            .filter_map(|(index, (before, after))| (before != after).then_some(index))
            .collect();
        assert_eq!(
            changed_offsets,
            vec![DMC_BITS_REMAINING_OFFSET, DMC_TIMER_OFFSET],
            "only the DMC bits_remaining and timer fields may differ from fresh construction"
        );
        assert_eq!(patched[DMC_BITS_REMAINING_OFFSET], 1);
        assert_eq!(patched[DMC_CHUNK_OFFSET + 14], 1);
        assert_eq!(
            u16::from_le_bytes([patched[DMC_TIMER_OFFSET], patched[DMC_TIMER_OFFSET + 1]]),
            expected_timer
        );

        let round_trip = fresh_rsemu_apu(region).expect("third fresh APU");
        load_apu_payload(&round_trip, &patched).expect("load initialized payload");
        assert_eq!(round_trip.ticks(), 0);
        assert_eq!(
            save_apu_payload(&round_trip).expect("re-save initialized payload"),
            patched
        );
    }
}

#[test]
fn synchronous_service_completes_same_cycle_and_updates_status() {
    let scenario = Scenario {
        id: "sync_service_same_cycle".into(),
        description: "One-byte non-loop enable with immediate same-cycle status read".into(),
        dmc_memory: DmcMemoryFixture {
            base: 0xC000,
            bytes: vec![0xA5],
        },
        end_cycle: 4,
        ops: vec![
            FixtureOp::Write {
                cycle: 0,
                address: 0x4017,
                value: 0x80,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4010,
                value: 0x8F,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4011,
                value: 64,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4012,
                value: 0,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4013,
                value: 0,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4015,
                value: 0x10,
            },
            FixtureOp::Read {
                cycle: 0,
                address: 0x4015,
                open_bus: 0,
                label: "after_enable_same_cycle".into(),
            },
            FixtureOp::Read {
                cycle: 4,
                address: 0x4015,
                open_bus: 0,
                label: "after_cycle_four".into(),
            },
        ],
    };
    for region in [Region::Ntsc, Region::Pal] {
        let result = run_scenario(&scenario, region).expect("run synchronous IRQ scenario");
        assert_eq!(result.fetch_requests.len(), 1);
        let request = &result.fetch_requests[0];
        assert_eq!(request.serial, 1);
        assert_eq!(request.kind, "load");
        assert_eq!(request.address, 0xC000);
        assert_eq!(request.requested_cycle, 0);
        assert_eq!(request.not_before_cycle, 3);
        assert_eq!(request.first_observed_cycle, 0);
        assert_eq!(result.fetch_completions.len(), 1);
        let completion = &result.fetch_completions[0];
        assert_eq!(completion.serial, 1);
        assert_eq!(completion.kind, "load");
        assert_eq!(completion.cycle, 0);
        assert_eq!(completion.address, 0xC000);
        assert_eq!(completion.byte, 0xA5);
        assert!(completion.accepted);
        assert_eq!(result.status_reads[0].label, "after_enable_same_cycle");
        assert_eq!(result.status_reads[0].value, 0x80);
        assert!(!result.status_reads[0].dmc_active);
        assert!(result.status_reads[0].dmc_irq);
        assert_eq!(result.status_reads[1].value, 0x80);
    }

    let loop_scenario = Scenario {
        id: "sync_service_loop_same_cycle".into(),
        description: "One-byte loop enable with immediate same-cycle status read".into(),
        dmc_memory: DmcMemoryFixture {
            base: 0xC000,
            bytes: vec![0],
        },
        end_cycle: 0,
        ops: vec![
            FixtureOp::Write {
                cycle: 0,
                address: 0x4017,
                value: 0x80,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4010,
                value: 0xCF,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4011,
                value: 64,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4012,
                value: 0,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4013,
                value: 0,
            },
            FixtureOp::Write {
                cycle: 0,
                address: 0x4015,
                value: 0x10,
            },
            FixtureOp::Read {
                cycle: 0,
                address: 0x4015,
                open_bus: 0,
                label: "after_enable_loop_same_cycle".into(),
            },
        ],
    };
    for region in [Region::Ntsc, Region::Pal] {
        let result = run_scenario(&loop_scenario, region).expect("run loop same-cycle scenario");
        assert_eq!(result.fetch_completions.len(), 1);
        assert_eq!(result.fetch_completions[0].cycle, 0);
        assert_eq!(result.fetch_completions[0].byte, 0);
        assert_eq!(result.status_reads[0].value, 0x10);
        assert!(result.status_reads[0].dmc_active);
        assert!(!result.status_reads[0].dmc_irq);
    }

    let fixture_bytes = fs::read(FIXTURE_PATH).expect("read fixture");
    let fixture = parse_fixture(&fixture_bytes).expect("parse fixture");
    let loop_fixture = fixture
        .scenarios
        .iter()
        .find(|scenario| scenario.id == "loop_reload_no_irq")
        .expect("loop fixture scenario");
    for (region, expected_cycles) in [
        (Region::Ntsc, vec![0u64, 428, 860, 1292]),
        (Region::Pal, vec![0u64, 398, 798, 1198, 1598]),
    ] {
        let result = run_scenario(loop_fixture, region).expect("run loop fixture scenario");
        let request_cycles: Vec<u64> = result
            .fetch_requests
            .iter()
            .map(|request| request.requested_cycle)
            .collect();
        let completion_cycles: Vec<u64> = result
            .fetch_completions
            .iter()
            .map(|completion| completion.cycle)
            .collect();
        assert_eq!(completion_cycles, expected_cycles, "{region:?}");
        assert_eq!(
            request_cycles, expected_cycles,
            "{region:?}: synchronous reload request/completion cycles must equal buffer-empty clocks"
        );
        assert_eq!(result.fetch_requests[0].not_before_cycle, 3);
        assert!(
            result
                .fetch_requests
                .iter()
                .skip(1)
                .all(|request| request.not_before_cycle <= request.requested_cycle)
        );
    }
}

#[test]
fn output_clock_request_is_serviced_before_same_cycle_fixture_observations() {
    // Loop reload at the first output-clock/buffer-empty cycle: the request
    // created during advance(1) must be completed at the same logical cycle,
    // before fixture operations at that cycle observe status.
    for (region, reload_cycle) in [(Region::Ntsc, 428u64), (Region::Pal, 398u64)] {
        let scenario = Scenario {
            id: "clock_reload_before_same_cycle_ops".into(),
            description: "Loop reload request created by advance(1) is serviced before same-cycle status read/observe".into(),
            dmc_memory: DmcMemoryFixture {
                base: 0xC000,
                bytes: vec![0],
            },
            end_cycle: reload_cycle,
            ops: vec![
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4017,
                    value: 0x80,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4010,
                    value: 0xCF,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4011,
                    value: 64,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4012,
                    value: 0,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4013,
                    value: 0,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4015,
                    value: 0x10,
                },
                FixtureOp::Read {
                    cycle: reload_cycle,
                    address: 0x4015,
                    open_bus: 0,
                    label: "after_buffer_empty_clock".into(),
                },
                FixtureOp::Observe {
                    cycle: reload_cycle,
                    label: "after_buffer_empty_clock_observe".into(),
                },
            ],
        };
        let result = run_scenario(&scenario, region).expect("run loop ordering scenario");
        assert_eq!(result.fetch_completions.len(), 2, "{region:?}");
        assert_eq!(result.fetch_requests.len(), 2, "{region:?}");
        let reload_request = &result.fetch_requests[1];
        assert_eq!(reload_request.serial, 2);
        assert_eq!(reload_request.kind, "reload");
        assert_eq!(reload_request.requested_cycle, reload_cycle);
        assert_eq!(reload_request.first_observed_cycle, reload_cycle);
        let reload_completion = &result.fetch_completions[1];
        assert_eq!(reload_completion.serial, 2);
        assert_eq!(reload_completion.kind, "reload");
        assert_eq!(reload_completion.cycle, reload_cycle);
        assert_eq!(reload_completion.address, 0xC000);
        assert!(reload_completion.accepted);
        let read = &result
            .status_reads
            .iter()
            .find(|read| read.label == "after_buffer_empty_clock")
            .expect("buffer-empty cycle status read");
        assert_eq!(read.cycle, reload_cycle);
        assert_eq!(read.value, 0x10);
        assert!(read.dmc_active);
        assert!(!read.dmc_irq);
        let observation = &result
            .observations
            .iter()
            .find(|observation| observation.label == "after_buffer_empty_clock_observe")
            .expect("buffer-empty cycle observation");
        assert_eq!(observation.cycle, reload_cycle);
        assert_eq!(observation.status_value, 0x10);
        assert!(observation.dmc_active);
        assert!(!observation.dmc_irq);
    }

    // A 17-byte non-loop sample reaches its final reload fetch at the 16th
    // buffer-empty clock. Before that fetch is serviced, bytes_remaining is 1
    // and IRQ is false; after same-cycle service it is 0/true (status 0x80).
    // A same-cycle read/observe therefore proves the request is serviced
    // before fixture operations at that cycle run.
    for (region, final_reload_cycle) in [(Region::Ntsc, 6908u64), (Region::Pal, 6398u64)] {
        let scenario = Scenario {
            id: "clock_reload_before_same_cycle_ops_observable".into(),
            description:
                "Final non-loop reload is serviced before same-cycle fixture status read/observe"
                    .into(),
            dmc_memory: DmcMemoryFixture {
                base: 0xC000,
                bytes: vec![0; 17],
            },
            end_cycle: final_reload_cycle,
            ops: vec![
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4017,
                    value: 0x80,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4010,
                    value: 0x8F,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4011,
                    value: 64,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4012,
                    value: 0,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4013,
                    value: 1,
                },
                FixtureOp::Write {
                    cycle: 0,
                    address: 0x4015,
                    value: 0x10,
                },
                FixtureOp::Read {
                    cycle: final_reload_cycle,
                    address: 0x4015,
                    open_bus: 0,
                    label: "after_final_reload_fetch".into(),
                },
                FixtureOp::Observe {
                    cycle: final_reload_cycle,
                    label: "after_final_reload_fetch_observe".into(),
                },
            ],
        };
        let result = run_scenario(&scenario, region).expect("run non-loop ordering scenario");
        assert_eq!(result.fetch_completions.len(), 17, "{region:?}");
        assert_eq!(result.fetch_requests.len(), 17, "{region:?}");
        let final_request = result.fetch_requests.last().expect("final request");
        assert_eq!(final_request.serial, 17);
        assert_eq!(final_request.kind, "reload");
        assert_eq!(final_request.requested_cycle, final_reload_cycle);
        assert_eq!(final_request.first_observed_cycle, final_reload_cycle);
        let final_completion = result.fetch_completions.last().expect("final completion");
        assert_eq!(final_completion.serial, 17);
        assert_eq!(final_completion.kind, "reload");
        assert_eq!(final_completion.cycle, final_reload_cycle);
        assert_eq!(final_completion.address, 0xC010);
        assert!(final_completion.accepted);
        let read = &result
            .status_reads
            .iter()
            .find(|read| read.label == "after_final_reload_fetch")
            .expect("final reload status read");
        assert_eq!(read.cycle, final_reload_cycle);
        assert_eq!(read.value, 0x80);
        assert!(!read.dmc_active);
        assert!(read.dmc_irq);
        let observation = &result
            .observations
            .iter()
            .find(|observation| observation.label == "after_final_reload_fetch_observe")
            .expect("final reload observation");
        assert_eq!(observation.cycle, final_reload_cycle);
        assert_eq!(observation.status_value, 0x80);
        assert!(!observation.dmc_active);
        assert!(observation.dmc_irq);
    }
}

#[test]
fn fixture_rejects_non_monotonic_and_out_of_scope_operations() {
    let fixture_bytes = fs::read(FIXTURE_PATH).expect("read fixture");
    let mut value: serde_json::Value = serde_json::from_slice(&fixture_bytes).unwrap();
    value["scenarios"][0]["ops"][1]["cycle"] = serde_json::json!(5);
    let invalid = serde_json::to_vec(&value).unwrap();
    assert!(parse_fixture(&invalid).is_err());
    let mut value: serde_json::Value = serde_json::from_slice(&fixture_bytes).unwrap();
    value["scenarios"][0]["ops"][3]["address"] = serde_json::json!(0x4000);
    let invalid = serde_json::to_vec(&value).unwrap();
    assert!(parse_fixture(&invalid).is_err());
}

#[test]
fn check_detects_output_mutation() {
    let fixture = fs::read(FIXTURE_PATH).expect("read fixture");
    let expected = fs::read(EXPECTED_PATH).expect("read expected");
    let mut mutated = expected.clone();
    let last = mutated.len() - 1;
    mutated[last] = if mutated[last] == b'\n' { b' ' } else { b'\n' };
    let result = check_bytes(&fixture, &mutated);
    assert!(result.is_err());
}
