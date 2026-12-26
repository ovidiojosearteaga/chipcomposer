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
            ("after_enable_active", 0x10),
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
    assert!(looped.fetch_completions.len() >= 4);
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
