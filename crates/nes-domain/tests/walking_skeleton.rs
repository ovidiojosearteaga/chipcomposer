use std::collections::BTreeMap;

use nes_domain::{
    AccuracyProfile, Articulation, BaseApuModel, CompositionMode, ConvertedSampleRef,
    DmcInstrument, DmcSample, DownmixMode, DpcmConversionSettings, DpcmLengthPolicy,
    DpcmSourceMode, DpcmVariant, DriverRef, EffectEvent, EffectId, EffectOperand,
    ExportConfiguration, HardwareProfile, Instrument, InstrumentId, InstrumentParameters,
    InstrumentSequences, LengthPolicy, MidiNote, NoiseInstrument, NoiseMode, NoiseVolumeMode,
    NoteEvent, NoteValue, OrderRow, Pattern, PatternId, PatternRow, PeriodIndex, Project,
    ProjectCodec, ProjectId, ProjectLoadError, ProjectMetadata, ProjectSaveError, ProjectStore,
    PulseInstrument, PulseVolumeMode, RefreshProfile, RowIndex, SampleId, SamplePlacement, Section,
    SectionColor, SectionId, Song, SongId, SongTiming, SourceAudioAsset, TriangleInstrument,
    TriangleRetriggerPolicy, ValidationPreferences, validate_integrity,
};
use nes_hardware::{Channel, Region};
use sha2::{Digest, Sha256};

fn hash_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn fixture() -> (Project, ProjectCodec) {
    let source_bytes = vec![0x55; 17];
    let converted_bytes = vec![0xAA; 17];
    let source_hash = hash_hex(&source_bytes);
    let converted_hash = hash_hex(&converted_bytes);

    let mut codec = ProjectCodec::new();
    codec
        .insert_asset("assets/samples/20/source.dmc", source_bytes)
        .unwrap();
    codec
        .insert_asset("assets/samples/20/ntsc.dmc", converted_bytes)
        .unwrap();

    let pulse_instrument = Instrument {
        id: InstrumentId(10),
        name: "Pulse Lead".to_owned(),
        tags: vec!["lead".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(2),
                volume_mode: PulseVolumeMode::Constant { volume: 15 },
                sweep: None,
                length: LengthPolicy {
                    halt: false,
                    index: Some(1),
                },
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    };
    let pulse_harmony_instrument = Instrument {
        id: InstrumentId(14),
        name: "Pulse Harmony".to_owned(),
        tags: vec!["harmony".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Pulse {
            instrument: PulseInstrument {
                duty: nes_domain::DutyIndex(1),
                volume_mode: PulseVolumeMode::Constant { volume: 12 },
                sweep: None,
                length: LengthPolicy {
                    halt: false,
                    index: Some(1),
                },
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    };
    let triangle_instrument = Instrument {
        id: InstrumentId(11),
        name: "Triangle Bass".to_owned(),
        tags: vec!["bass".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Triangle {
            instrument: TriangleInstrument {
                linear_counter: 127,
                control: true,
                length: LengthPolicy {
                    halt: false,
                    index: Some(1),
                },
                retrigger: TriangleRetriggerPolicy::RestartLinearCounter,
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    };
    let noise_instrument = Instrument {
        id: InstrumentId(12),
        name: "Noise Hat".to_owned(),
        tags: vec!["percussion".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Noise {
            instrument: NoiseInstrument {
                mode: NoiseMode::Normal,
                volume_mode: NoiseVolumeMode::Constant { volume: 10 },
                length: LengthPolicy {
                    halt: false,
                    index: Some(1),
                },
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    };
    let dmc_instrument = Instrument {
        id: InstrumentId(13),
        name: "DMC Kick".to_owned(),
        tags: vec!["percussion".to_owned()],
        preset_metadata: None,
        parameters: InstrumentParameters::Dmc {
            instrument: DmcInstrument {
                sample: SampleId(20),
                looped: false,
                initial_output: Some(64),
            },
        },
        sequences: empty_sequences(),
        extensions: BTreeMap::new(),
    };

    let patterns = vec![
        note_pattern(
            PatternId(4),
            "Pulse 1 A",
            Channel::Pulse1,
            NoteValue::Chromatic { midi: MidiNote(60) },
            InstrumentId(10),
        ),
        note_pattern(
            PatternId(5),
            "Pulse 2 A",
            Channel::Pulse2,
            NoteValue::Chromatic { midi: MidiNote(64) },
            InstrumentId(14),
        ),
        note_pattern(
            PatternId(6),
            "Triangle A",
            Channel::Triangle,
            NoteValue::Chromatic { midi: MidiNote(48) },
            InstrumentId(11),
        ),
        note_pattern(
            PatternId(7),
            "Noise A",
            Channel::Noise,
            NoteValue::Noise {
                period: PeriodIndex(5),
            },
            InstrumentId(12),
        ),
        note_pattern(
            PatternId(8),
            "DMC A",
            Channel::Dmc,
            NoteValue::Dmc {
                rate: PeriodIndex(3),
            },
            InstrumentId(13),
        ),
    ];

    let song = Song {
        id: SongId(2),
        name: "Walking Skeleton".to_owned(),
        timing: SongTiming {
            ticks_per_row: vec![6],
            rows_per_beat: 4,
            refresh: RefreshProfile::Standard,
        },
        sections: vec![Section {
            id: SectionId(3),
            name: "Main".to_owned(),
            color: Some(SectionColor(0x33_66_99)),
            orders: vec![OrderRow {
                row_count: 16,
                cells: [
                    Some(PatternId(4)),
                    Some(PatternId(5)),
                    Some(PatternId(6)),
                    Some(PatternId(7)),
                    Some(PatternId(8)),
                ],
            }],
        }],
        loops: Vec::new(),
        extensions: BTreeMap::new(),
    };

    let sample = DmcSample {
        id: SampleId(20),
        name: "Kick".to_owned(),
        source: SourceAudioAsset {
            path: "assets/samples/20/source.dmc".to_owned(),
            sha256: source_hash,
            format: "dmc".to_owned(),
        },
        variants: vec![DpcmVariant {
            conversion: DpcmConversionSettings {
                source_mode: DpcmSourceMode::RawDmcPassthrough,
                region: Region::Ntsc,
                downmix: DownmixMode::Mono,
                trim_frames: None,
                gain_milli_db: 0,
                resampler: "none".to_owned(),
                resampler_version: "1".to_owned(),
                target_rate_index: PeriodIndex(3),
                initial_delta: 64,
                length_policy: DpcmLengthPolicy::RejectIfIllegal,
            },
            converted: ConvertedSampleRef {
                path: "assets/samples/20/ntsc.dmc".to_owned(),
                sha256: converted_hash,
                byte_len: 17,
                encoder_version: "test-1".to_owned(),
            },
            placements: vec![SamplePlacement {
                driver_bank: 0,
                cpu_address: 0xC000,
            }],
        }],
    };

    let project = Project {
        id: ProjectId(1),
        metadata: ProjectMetadata {
            title: "Walking Skeleton".to_owned(),
            author: "ChipComposer".to_owned(),
            copyright: "".to_owned(),
            comments: "five-channel domain fixture".to_owned(),
            created_with: "ChipComposer 0.1.0".to_owned(),
            revision: 3,
        },
        hardware: HardwareProfile {
            model: BaseApuModel::Rp2a03,
            accuracy: AccuracyProfile::DocumentedDigital,
        },
        songs: vec![song],
        patterns,
        instruments: vec![
            pulse_instrument,
            triangle_instrument,
            noise_instrument,
            dmc_instrument,
            pulse_harmony_instrument,
        ],
        samples: vec![sample],
        export: ExportConfiguration {
            driver: DriverRef {
                id: "test-driver".to_owned(),
                version: "1".to_owned(),
            },
        },
        validation: ValidationPreferences {
            mode: CompositionMode::Composer,
            suppressions: Vec::new(),
        },
        extensions: BTreeMap::new(),
        next_id: 21,
    };

    (project, codec)
}

fn empty_sequences() -> InstrumentSequences {
    InstrumentSequences {
        volume: None,
        duty: None,
        arpeggio: None,
        pitch: None,
    }
}

fn note_pattern(
    id: PatternId,
    name: &str,
    channel: Channel,
    value: NoteValue,
    instrument: InstrumentId,
) -> Pattern {
    Pattern {
        id,
        name: name.to_owned(),
        channel,
        row_count: 16,
        rows: vec![PatternRow::with_note(
            RowIndex(0),
            NoteEvent {
                value,
                articulation: Articulation::Normal,
            },
            Some(instrument),
        )],
    }
}

#[test]
fn walking_skeleton_fixture_is_structurally_valid() {
    let (project, _) = fixture();
    let report = validate_integrity(&project);
    assert!(report.is_valid(), "{report:?}");
    assert_eq!(report.error_count(), 0);
    assert!(report.diagnostics.is_empty(), "{report:?}");
}

#[test]
fn project_round_trips_through_zip_with_five_channels() {
    let (project, mut codec) = fixture();
    let encoded = codec.encode(&project).unwrap();
    let loaded = codec.decode(&encoded.bytes).unwrap();

    assert_eq!(loaded.project, project);
    assert!(loaded.migration.is_none());
    assert!(loaded.warnings.is_empty());
    assert_eq!(loaded.project.songs[0].sections[0].orders[0].cells.len(), 5);
    assert_eq!(
        loaded
            .project
            .patterns
            .iter()
            .map(|pattern| pattern.channel)
            .collect::<Vec<_>>(),
        Channel::ALL
    );
    assert_eq!(
        codec.asset("assets/samples/20/ntsc.dmc"),
        Some(&[0xAA; 17][..])
    );
}

#[test]
fn canonical_encoding_is_deterministic() {
    let (project, codec) = fixture();
    let first = codec.encode(&project).unwrap();
    let second = codec.encode(&project).unwrap();
    assert_eq!(first.bytes, second.bytes);
    assert_eq!(first.content_hash, second.content_hash);

    let mut decoder = codec.clone();
    let loaded = decoder.decode(&second.bytes).unwrap();
    let third = decoder.encode(&loaded.project).unwrap();
    assert_eq!(first.bytes, third.bytes);
    assert_eq!(first.content_hash, third.content_hash);
}

#[test]
fn atomic_file_save_and_load_preserve_the_project() {
    let (project, mut codec) = fixture();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("walking-skeleton.chipcomposer");
    let receipt = codec.save_atomic(&project, &path).unwrap();
    assert!(receipt.bytes_written > 0);
    assert!(path.is_file());

    let loaded = codec.load_file(&path).unwrap();
    assert_eq!(loaded.project, project);

    let backup_path = directory.path().join("walking-skeleton-copy.chipcomposer");
    let second_receipt = codec.save_atomic(&loaded.project, &backup_path).unwrap();
    assert_eq!(receipt.content_hash, second_receipt.content_hash);
}

#[test]
fn tampered_asset_bytes_are_rejected() {
    let (project, _) = fixture();
    let mut codec = ProjectCodec::new();
    codec
        .insert_asset("assets/samples/20/source.dmc", vec![0x55; 17])
        .unwrap();
    codec
        .insert_asset("assets/samples/20/ntsc.dmc", vec![0x00; 17])
        .unwrap();

    match codec.encode(&project) {
        Err(ProjectSaveError::AssetHashMismatch { path, .. }) => {
            assert_eq!(path, "assets/samples/20/ntsc.dmc");
        }
        other => panic!("expected an asset hash mismatch, got {other:?}"),
    }
}

#[test]
fn path_traversal_is_rejected_before_packaging() {
    let mut codec = ProjectCodec::new();
    match codec.insert_asset("../evil.dmc", vec![0]) {
        Err(ProjectSaveError::UnsafeAssetPath { path }) => assert_eq!(path, "../evil.dmc"),
        other => panic!("expected unsafe path, got {other:?}"),
    }
    assert!(matches!(
        codec.insert_asset("assets//double.dmc", vec![0]),
        Err(ProjectSaveError::UnsafeAssetPath { .. })
    ));
}

#[test]
fn dangling_order_reference_blocks_save() {
    let (mut project, codec) = fixture();
    project.songs[0].sections[0].orders[0].cells[0] = Some(PatternId(999));
    let report = validate_integrity(&project);
    assert!(
        report
            .errors()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-ORDER-PATTERN-MISSING")
    );

    match codec.encode(&project) {
        Err(ProjectSaveError::InvalidProject { report }) => {
            assert!(!report.is_valid());
        }
        other => panic!("expected invalid project, got {other:?}"),
    }
}

#[test]
fn wrong_pattern_channel_is_rejected() {
    let (mut project, _) = fixture();
    project.songs[0].sections[0].orders[0].cells[0] = Some(PatternId(6));
    let report = validate_integrity(&project);
    assert!(
        report
            .errors()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-ORDER-PATTERN-CHANNEL")
    );
}

#[test]
fn duplicate_effect_columns_are_rejected() {
    let (mut project, _) = fixture();
    project.patterns[0].rows[0].effects = vec![
        EffectEvent {
            column: 0,
            effect: EffectId("pitch.slide_up".to_owned()),
            operand: EffectOperand::Byte(1),
        },
        EffectEvent {
            column: 0,
            effect: EffectId("pitch.slide_down".to_owned()),
            operand: EffectOperand::Byte(1),
        },
    ];
    let report = validate_integrity(&project);
    assert!(
        report
            .errors()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-PATTERN-EFFECT-COLUMN")
    );
}

#[test]
fn unknown_core_fields_are_rejected_by_deserialization() {
    let (project, _) = fixture();
    let mut value = serde_json::to_value(&project).unwrap();
    value["unknown_core_field"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Project>(value).is_err());
}

#[test]
fn omitted_v2_preset_metadata_is_accepted_but_canonical_output_emits_null() {
    let (project, _) = fixture();
    let mut value = serde_json::to_value(project).unwrap();
    let instrument = value["instruments"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|instrument| instrument["preset_metadata"].is_null())
        .unwrap();
    instrument
        .as_object_mut()
        .unwrap()
        .remove("preset_metadata");

    let loaded: Project = serde_json::from_value(value).unwrap();
    let canonical = serde_json::to_value(loaded).unwrap();
    assert!(
        canonical["instruments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|instrument| instrument["preset_metadata"].is_null()),
        "canonical v2 JSON emits preset_metadata as null when absent"
    );
}

#[test]
fn downmix_channel_uses_the_external_json_variant_form() {
    let encoded = serde_json::to_value(DownmixMode::Channel(2)).unwrap();
    assert_eq!(encoded, serde_json::json!({"channel": 2}));
    assert_eq!(
        serde_json::from_value::<DownmixMode>(encoded).unwrap(),
        DownmixMode::Channel(2)
    );
}

#[test]
fn effect_operand_none_accepts_explicit_null_but_serializes_canonically_without_value() {
    let input = serde_json::json!({"type": "none", "value": null});
    let parsed = serde_json::from_value::<EffectOperand>(input).unwrap();
    assert_eq!(parsed, EffectOperand::None);
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        serde_json::json!({"type": "none"})
    );
}

#[test]
fn omitted_optional_v2_fields_are_accepted_and_canonicalized_as_null() {
    let (project, _) = fixture();
    let mut value = serde_json::to_value(project).unwrap();
    value["songs"][0]["sections"][0]
        .as_object_mut()
        .unwrap()
        .remove("color");
    let pattern_row = &mut value["patterns"][0]["rows"][0];
    for field in ["note", "instrument", "volume"] {
        pattern_row.as_object_mut().unwrap().remove(field);
    }

    let pulse = &mut value["instruments"][0]["parameters"]["instrument"];
    pulse.as_object_mut().unwrap().remove("sweep");
    pulse["length"].as_object_mut().unwrap().remove("index");
    let sequences = value["instruments"][0]["sequences"]
        .as_object_mut()
        .unwrap();
    sequences.remove("duty");
    sequences.remove("arpeggio");
    sequences.remove("pitch");
    sequences.insert(
        "volume".to_owned(),
        serde_json::json!({
            "steps": [1],
            "loop_point": 0,
            "release_point": 0,
            "speed_ticks": 1
        }),
    );
    value["instruments"][0]["sequences"]["volume"]
        .as_object_mut()
        .unwrap()
        .remove("loop_point");
    value["instruments"][0]["sequences"]["volume"]
        .as_object_mut()
        .unwrap()
        .remove("release_point");

    let dmc_instrument = value["instruments"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|instrument| instrument["parameters"]["type"] == "dmc")
        .unwrap();
    dmc_instrument["parameters"]["instrument"]
        .as_object_mut()
        .unwrap()
        .remove("initial_output");
    value["samples"][0]["variants"][0]["conversion"]
        .as_object_mut()
        .unwrap()
        .remove("trim_frames");

    let loaded: Project = serde_json::from_value(value).unwrap();
    let canonical = serde_json::to_value(loaded).unwrap();
    assert!(canonical["songs"][0]["sections"][0]["color"].is_null());
    assert!(canonical["patterns"][0]["rows"][0]["note"].is_null());
    assert!(canonical["patterns"][0]["rows"][0]["instrument"].is_null());
    assert!(canonical["patterns"][0]["rows"][0]["volume"].is_null());
    assert!(canonical["instruments"][0]["parameters"]["instrument"]["sweep"].is_null());
    assert!(canonical["instruments"][0]["parameters"]["instrument"]["length"]["index"].is_null());
    assert!(canonical["instruments"][0]["sequences"]["duty"].is_null());
    assert!(canonical["instruments"][0]["sequences"]["arpeggio"].is_null());
    assert!(canonical["instruments"][0]["sequences"]["pitch"].is_null());
    assert!(canonical["instruments"][0]["sequences"]["volume"]["loop_point"].is_null());
    assert!(canonical["instruments"][0]["sequences"]["volume"]["release_point"].is_null());
    assert!(canonical["samples"][0]["variants"][0]["conversion"]["trim_frames"].is_null());
    assert!(
        canonical["instruments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|instrument| instrument["parameters"]["type"] == "dmc")
            .unwrap()["parameters"]["instrument"]["initial_output"]
            .is_null()
    );
}

fn assert_tagged_variant_rejects_unknown_fields<T: serde::de::DeserializeOwned>(
    mut value: serde_json::Value,
) {
    let known_form = value.to_string();
    assert!(
        serde_json::from_value::<T>(value.clone()).is_ok(),
        "known tagged variant must deserialize: {value}"
    );
    value["unexpected_core_field"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<T>(value).is_err(),
        "unknown tagged payload fields must be rejected: {known_form}"
    );
}

#[test]
fn tagged_enum_payloads_reject_unknown_core_fields_and_accept_known_forms() {
    let instrument_parameters = serde_json::json!({
        "type": "pulse",
        "instrument": {
            "duty": 2,
            "volume_mode": { "type": "constant", "volume": 15 },
            "sweep": null,
            "length": { "halt": false, "index": 1 }
        }
    });
    assert!(
        serde_json::from_value::<InstrumentParameters>(instrument_parameters.clone()).is_ok(),
        "canonical instrument parameters must deserialize"
    );
    let mut unknown_instrument_parameters = instrument_parameters;
    unknown_instrument_parameters["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<InstrumentParameters>(unknown_instrument_parameters).is_err(),
        "internally tagged instrument payloads reject unknown fields"
    );
    let unknown_nested_instrument_parameters = serde_json::json!({
        "type": "pulse",
        "instrument": {
            "duty": 2,
            "volume_mode": {
                "type": "constant",
                "volume": 15,
                "unexpected": true
            },
            "sweep": null,
            "length": { "halt": false, "index": 1 }
        }
    });
    assert!(
        serde_json::from_value::<InstrumentParameters>(unknown_nested_instrument_parameters)
            .is_err(),
        "nested internally tagged volume payloads reject unknown fields"
    );

    let note_value = serde_json::json!({ "type": "chromatic", "midi": 60 });
    assert!(
        serde_json::from_value::<NoteValue>(note_value.clone()).is_ok(),
        "canonical note values must deserialize"
    );
    let mut unknown_note_value = note_value;
    unknown_note_value["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<NoteValue>(unknown_note_value).is_err(),
        "internally tagged note payloads reject unknown fields"
    );

    let loop_scope = serde_json::json!({ "type": "section", "section": 3 });
    assert!(
        serde_json::from_value::<nes_domain::LoopScope>(loop_scope.clone()).is_ok(),
        "canonical loop scopes must deserialize"
    );
    let mut unknown_loop_scope = loop_scope;
    unknown_loop_scope["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<nes_domain::LoopScope>(unknown_loop_scope).is_err(),
        "internally tagged loop payloads reject unknown fields"
    );

    let effect_operand = serde_json::json!({
        "type": "pair",
        "value": { "high": 1, "low": 2 }
    });
    assert!(
        serde_json::from_value::<EffectOperand>(effect_operand.clone()).is_ok(),
        "canonical adjacent-tagged effect operands must deserialize"
    );
    let mut unknown_effect_operand = effect_operand;
    unknown_effect_operand["value"]["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<EffectOperand>(unknown_effect_operand).is_err(),
        "adjacently tagged structured effect payloads reject unknown fields"
    );
}

#[test]
fn all_project_tagged_enum_variants_reject_unknown_payload_fields() {
    for value in [
        serde_json::json!({"type": "pulse", "instrument": {
            "duty": 1, "volume_mode": {"type": "constant", "volume": 8},
            "sweep": null, "length": {"halt": false, "index": null}
        }}),
        serde_json::json!({"type": "triangle", "instrument": {
            "linear_counter": 1, "control": false,
            "length": {"halt": false, "index": null},
            "retrigger": "restart_linear_counter"
        }}),
        serde_json::json!({"type": "noise", "instrument": {
            "mode": "normal", "volume_mode": {"type": "driver_sequence"},
            "length": {"halt": false, "index": null}
        }}),
        serde_json::json!({"type": "dmc", "instrument": {
            "sample": 1, "looped": false, "initial_output": null
        }}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<InstrumentParameters>(value);
    }

    for value in [
        serde_json::json!({"type": "constant", "volume": 8}),
        serde_json::json!({"type": "hardware_envelope", "settings": {
            "period": 2, "looped": false, "start_on_note": true
        }}),
        serde_json::json!({"type": "driver_sequence"}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<PulseVolumeMode>(value.clone());
        assert_tagged_variant_rejects_unknown_fields::<NoiseVolumeMode>(value);
    }

    for value in [
        serde_json::json!({"type": "chromatic", "midi": 60}),
        serde_json::json!({"type": "noise", "period": 3}),
        serde_json::json!({"type": "dmc", "rate": 3}),
        serde_json::json!({"type": "cut"}),
        serde_json::json!({"type": "release"}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<NoteValue>(value);
    }

    for value in [
        serde_json::json!({"type": "set", "value": 8}),
        serde_json::json!({"type": "driver_offset", "offset": -1}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<nes_domain::VolumeOperation>(value);
    }

    for value in [
        serde_json::json!({"type": "none"}),
        serde_json::json!({"type": "byte", "value": 1}),
        serde_json::json!({"type": "word", "value": 256}),
        serde_json::json!({"type": "pair", "value": {"high": 1, "low": 2}}),
        serde_json::json!({"type": "signed", "value": -1}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<EffectOperand>(value);
    }

    for value in [
        serde_json::json!({"type": "standard"}),
        serde_json::json!({"type": "custom_refresh", "period_us": 16667}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<RefreshProfile>(value);
    }

    for value in [
        serde_json::json!({"type": "song"}),
        serde_json::json!({"type": "section", "section": 3}),
        serde_json::json!({"type": "order", "section": 3, "order": 1}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<nes_domain::LoopScope>(value);
    }

    for value in [
        serde_json::json!({"type": "exact_instance", "location": {
            "type": "song", "song": 2
        }}),
        serde_json::json!({"type": "channel", "channel": "pulse1"}),
        serde_json::json!({"type": "rule"}),
        serde_json::json!({"type": "project"}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<nes_domain::SuppressionScope>(value);
    }

    for value in [
        serde_json::json!({"type": "song", "song": 2}),
        serde_json::json!({"type": "section", "song": 2, "section": 3}),
        serde_json::json!({
            "type": "cell", "song": 2, "section": 3, "order": 1, "channel": "pulse1"
        }),
        serde_json::json!({
            "type": "pattern_use", "song": 2, "section": 3, "order": 1,
            "channel": "pulse1", "pattern": 4
        }),
        serde_json::json!({"type": "event", "pattern": 4, "row": 1, "field": "note"}),
        serde_json::json!({"type": "instrument", "instrument": 5}),
        serde_json::json!({"type": "sample", "sample": 6}),
        serde_json::json!({"type": "export"}),
    ] {
        assert_tagged_variant_rejects_unknown_fields::<nes_domain::ProjectLocation>(value);
    }
}

#[test]
fn remaining_tagged_enum_payloads_reject_unknown_fields() {
    let preset_sample_asset = serde_json::json!({
        "type": "unresolved",
        "preset_local_id": 7,
        "name": "Kick"
    });
    assert!(
        serde_json::from_value::<nes_domain::PresetSampleAsset>(preset_sample_asset.clone())
            .is_ok(),
        "canonical preset sample assets must deserialize"
    );
    let mut unknown_preset_sample_asset = preset_sample_asset;
    unknown_preset_sample_asset["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<nes_domain::PresetSampleAsset>(unknown_preset_sample_asset)
            .is_err(),
        "preset sample asset payloads reject unknown fields"
    );

    let suppression_scope = serde_json::json!({
        "type": "channel",
        "channel": "pulse1"
    });
    assert!(
        serde_json::from_value::<nes_domain::SuppressionScope>(suppression_scope.clone()).is_ok(),
        "canonical suppression scopes must deserialize"
    );
    let mut unknown_suppression_scope = suppression_scope;
    unknown_suppression_scope["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<nes_domain::SuppressionScope>(unknown_suppression_scope).is_err(),
        "suppression scope payloads reject unknown fields"
    );

    let project_location = serde_json::json!({ "type": "song", "song": 2 });
    assert!(
        serde_json::from_value::<nes_domain::ProjectLocation>(project_location.clone()).is_ok(),
        "canonical diagnostic locations must deserialize"
    );
    let mut unknown_project_location = project_location;
    unknown_project_location["unexpected"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<nes_domain::ProjectLocation>(unknown_project_location).is_err(),
        "diagnostic location payloads reject unknown fields"
    );
}

#[test]
fn nested_unknown_project_fields_fail_package_load_instead_of_being_resaved() {
    let (project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();
    let mut store = nes_domain::MemoryProjectStore::new();
    store
        .insert_asset("assets/samples/20/source.dmc", vec![0x55; 17])
        .unwrap();
    store
        .insert_asset("assets/samples/20/ntsc.dmc", vec![0xAA; 17])
        .unwrap();
    store
        .load(nes_domain::LoadSource::Bytes(encoded.bytes.clone()))
        .unwrap();
    let cached_asset = store.asset("assets/samples/20/ntsc.dmc").unwrap().to_vec();

    let original_package = encoded.bytes.clone();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(original_package.clone())).unwrap();
    let mut project_json = String::new();
    let mut checksum_text = String::new();
    {
        use std::io::Read;
        archive
            .by_name("project.json")
            .unwrap()
            .read_to_string(&mut project_json)
            .unwrap();
        archive
            .by_name("checksums.sha256")
            .unwrap()
            .read_to_string(&mut checksum_text)
            .unwrap();
    }

    let mut project_value: serde_json::Value = serde_json::from_str(&project_json).unwrap();
    project_value["instruments"][0]["parameters"]["instrument"]["volume_mode"] = serde_json::json!({
        "type": "driver_sequence",
        "unexpected_core_field": {"must_not_be_discarded": true}
    });
    let changed_project = serde_json::to_vec_pretty(&project_value).unwrap();
    let changed_hash = hash_hex(&changed_project);
    let updated_checksums = checksum_text
        .lines()
        .map(|line| {
            if line.ends_with("  project.json") {
                format!("{changed_hash}  project.json")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";

    let replacements = BTreeMap::from([
        ("project.json".to_owned(), changed_project),
        (
            "checksums.sha256".to_owned(),
            updated_checksums.into_bytes(),
        ),
    ]);
    let rebuilt = rewrite_package(&original_package, &replacements, &BTreeMap::new());
    assert!(
        matches!(
            store.load(nes_domain::LoadSource::Bytes(rebuilt)),
            Err(ProjectLoadError::Json(_))
        ),
        "unsupported nested core fields must fail package load"
    );
    assert_eq!(
        store.asset("assets/samples/20/ntsc.dmc"),
        Some(cached_asset.as_slice()),
        "failed package loads must retain the previously loaded asset cache"
    );
}

#[test]
fn future_package_format_is_rejected() {
    let (project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(encoded.bytes)).expect("valid zip");
    let mut manifest = String::new();
    {
        use std::io::Read;
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
    }
    let mut value: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    value["format_version"] = serde_json::json!(99);
    value["minimum_reader_version"] = serde_json::json!(99);

    let mut rebuilt = Vec::new();
    {
        use std::io::{Read, Write};
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut rebuilt));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "manifest.json" {
                bytes = serde_json::to_vec_pretty(&value).unwrap();
            }
            writer.start_file(name, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    let mut decoder = ProjectCodec::new();
    match decoder.decode(&rebuilt) {
        Err(ProjectLoadError::UpgradeRequired { .. })
        | Err(ProjectLoadError::FutureVersion { .. }) => {}
        other => panic!("expected a future-version error, got {other:?}"),
    }
}

fn has_error(report: &nes_domain::ValidationReport, rule: &str) -> bool {
    report
        .errors()
        .any(|diagnostic| diagnostic.rule_id.0 == rule)
}

fn has_warning(report: &nes_domain::ValidationReport, rule: &str) -> bool {
    report
        .warnings()
        .any(|diagnostic| diagnostic.rule_id.0 == rule)
}

fn rewrite_package(
    package: &[u8],
    replacements: &BTreeMap<String, Vec<u8>>,
    additions: &BTreeMap<String, Vec<u8>>,
) -> Vec<u8> {
    use std::io::{Read, Write};

    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(package.to_vec())).expect("valid zip");
    let mut rebuilt = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut rebuilt));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if let Some(replacement) = replacements.get(&name) {
                bytes.clone_from(replacement);
            }
            writer.start_file(name, options).unwrap();
            writer.write_all(&bytes).unwrap();
        }
        for (name, bytes) in additions {
            writer.start_file(name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    rebuilt
}

#[test]
fn validation_rejects_duplicate_ids_and_invalid_next_id() {
    let (mut project, _) = fixture();
    project.next_id = 20; // maximum allocated id is 20
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-ID-NEXT"), "{report:?}");

    project.next_id = 21;
    project.patterns[1].id = project.patterns[0].id;
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-ID-DUPLICATE"), "{report:?}");
}

#[test]
fn validation_rejects_bad_timing_and_row_order() {
    let (mut project, _) = fixture();
    project.songs[0].timing.ticks_per_row.clear();
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-TIMING-GROOVE-EMPTY"),
        "{report:?}"
    );

    project.songs[0].timing.ticks_per_row = vec![0];
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-TIMING-GROOVE-ZERO"),
        "{report:?}"
    );

    project.songs[0].timing.ticks_per_row = vec![6];
    project.songs[0].timing.rows_per_beat = 0;
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-TIMING-ROWS-PER-BEAT"),
        "{report:?}"
    );

    project.songs[0].timing.rows_per_beat = 4;
    project.patterns[0]
        .rows
        .push(PatternRow::empty(RowIndex(0)));
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-PATTERN-ROW-ORDER"), "{report:?}");

    project.patterns[0].rows[1].row = RowIndex(99);
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-PATTERN-ROW-BOUNDS"),
        "{report:?}"
    );
}

#[test]
fn validation_rejects_instrument_and_sample_ranges() {
    let (mut project, _) = fixture();
    if let InstrumentParameters::Pulse { instrument } = &mut project.instruments[0].parameters {
        instrument.duty = nes_domain::DutyIndex(4);
    }
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-INSTRUMENT-DUTY"), "{report:?}");

    {
        let sample = &mut project.samples[0];
        sample.variants[0].converted.byte_len = 18;
        sample.variants[0].placements[0].cpu_address = 0xC001;
    }
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-SAMPLE-LENGTH"), "{report:?}");
    assert!(has_error(&report, "DOMAIN-SAMPLE-PLACEMENT"), "{report:?}");

    {
        let sample = &mut project.samples[0];
        let variant = sample.variants[0].clone();
        sample.variants.push(variant);
    }
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-SAMPLE-REGION-DUPLICATE"),
        "{report:?}"
    );
}

#[test]
fn validation_rejects_invalid_loop_targets() {
    let (mut project, _) = fixture();
    project.songs[0].loops.push(nes_domain::LoopPoint {
        scope: nes_domain::LoopScope::Song,
        target: nes_domain::SongPosition {
            section: SectionId(3),
            order: 9,
            row: RowIndex(0),
        },
    });
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-LOOP-ORDER-MISSING"),
        "{report:?}"
    );

    project.songs[0].loops[0].target.order = 0;
    project.songs[0].loops[0].target.row = RowIndex(99);
    let report = validate_integrity(&project);
    assert!(has_error(&report, "DOMAIN-LOOP-ROW-MISSING"), "{report:?}");
}

#[test]
fn validation_rejects_duplicate_loop_scopes_at_the_song() {
    let (mut project, _) = fixture();
    project.songs[0].loops = vec![
        nes_domain::LoopPoint {
            scope: nes_domain::LoopScope::Song,
            target: nes_domain::SongPosition {
                section: SectionId(3),
                order: 0,
                row: RowIndex(0),
            },
        },
        nes_domain::LoopPoint {
            scope: nes_domain::LoopScope::Song,
            target: nes_domain::SongPosition {
                section: SectionId(3),
                order: 0,
                row: RowIndex(1),
            },
        },
    ];

    let report = validate_integrity(&project);
    let diagnostic = report
        .errors()
        .find(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-LOOP-SCOPE-DUPLICATE")
        .expect("duplicate loop scopes must be an integrity error");
    assert_eq!(diagnostic.severity, nes_domain::Severity::Error);
    assert_eq!(diagnostic.layer, nes_domain::RuleLayer::Integrity);
    assert_eq!(diagnostic.stage, nes_domain::AnalysisStage::SchemaReference);
    assert_eq!(
        diagnostic.location,
        Some(nes_domain::ProjectLocation::Song { song: SongId(2) })
    );
}

#[test]
fn validation_rejects_duplicate_section_and_order_loop_scopes() {
    let duplicate_cases = [
        (
            nes_domain::LoopScope::Section {
                section: SectionId(3),
            },
            nes_domain::LoopScope::Section {
                section: SectionId(3),
            },
        ),
        (
            nes_domain::LoopScope::Order {
                section: SectionId(3),
                order: 0,
            },
            nes_domain::LoopScope::Order {
                section: SectionId(3),
                order: 0,
            },
        ),
    ];

    for (first_scope, second_scope) in duplicate_cases {
        let (mut project, _) = fixture();
        project.songs[0].loops = [first_scope, second_scope]
            .into_iter()
            .map(|scope| nes_domain::LoopPoint {
                scope,
                target: nes_domain::SongPosition {
                    section: SectionId(3),
                    order: 0,
                    row: RowIndex(0),
                },
            })
            .collect();
        let report = validate_integrity(&project);
        assert!(
            has_error(&report, "DOMAIN-LOOP-SCOPE-DUPLICATE"),
            "duplicate scope must be rejected: {report:?}"
        );
    }
}

#[test]
fn validation_accepts_distinct_loop_scopes() {
    let (mut project, _) = fixture();
    project.songs[0].loops = vec![
        nes_domain::LoopPoint {
            scope: nes_domain::LoopScope::Song,
            target: nes_domain::SongPosition {
                section: SectionId(3),
                order: 0,
                row: RowIndex(0),
            },
        },
        nes_domain::LoopPoint {
            scope: nes_domain::LoopScope::Section {
                section: SectionId(3),
            },
            target: nes_domain::SongPosition {
                section: SectionId(3),
                order: 0,
                row: RowIndex(1),
            },
        },
        nes_domain::LoopPoint {
            scope: nes_domain::LoopScope::Order {
                section: SectionId(3),
                order: 0,
            },
            target: nes_domain::SongPosition {
                section: SectionId(3),
                order: 0,
                row: RowIndex(2),
            },
        },
    ];

    let report = validate_integrity(&project);
    assert!(report.is_valid(), "{report:?}");
    assert!(
        !has_error(&report, "DOMAIN-LOOP-SCOPE-DUPLICATE"),
        "{report:?}"
    );
}

#[test]
fn order_truncation_is_a_warning_not_an_integrity_error() {
    let (mut project, _) = fixture();
    project.patterns[0].row_count = 32;
    let report = validate_integrity(&project);
    assert!(
        has_warning(&report, "DOMAIN-ORDER-PATTERN-TRUNCATED"),
        "{report:?}"
    );
    assert!(report.is_valid());
}

#[test]
fn hardware_region_is_derived_and_not_serialized() {
    let (project, _) = fixture();
    let value = serde_json::to_value(&project).unwrap();
    assert!(value["hardware"].get("region").is_none());
    assert_eq!(value["hardware"]["model"], serde_json::json!("rp2a03"));
}

#[test]
fn extensions_are_preserved_at_documented_scopes() {
    let (mut project, mut codec) = fixture();
    project.extensions.insert(
        "org.example.project".to_owned(),
        serde_json::json!({"enabled": true}),
    );
    project.songs[0].extensions.insert(
        "org.example.song".to_owned(),
        serde_json::json!({"notes": "preserve me"}),
    );
    project.instruments[0].extensions.insert(
        "org.example.instrument".to_owned(),
        serde_json::json!([1, 2, 3]),
    );

    let encoded = codec.encode(&project).unwrap();
    let loaded = codec.decode(&encoded.bytes).unwrap();
    assert_eq!(loaded.project.extensions, project.extensions);
    assert_eq!(
        loaded.project.songs[0].extensions,
        project.songs[0].extensions
    );
    assert_eq!(
        loaded.project.instruments[0].extensions,
        project.instruments[0].extensions
    );
}

#[test]
fn load_side_path_traversal_is_rejected() {
    let (project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();
    let mut additions = BTreeMap::new();
    additions.insert("../evil.dmc".to_owned(), vec![0x00]);
    let malicious = rewrite_package(&encoded.bytes, &BTreeMap::new(), &additions);

    let mut decoder = ProjectCodec::new();
    match decoder.decode(&malicious) {
        Err(ProjectLoadError::UnsafeAssetPath { path }) => assert_eq!(path, "../evil.dmc"),
        other => panic!("expected unsafe path rejection, got {other:?}"),
    }
}

#[test]
fn non_ascii_asset_paths_round_trip() {
    let (mut project, _) = fixture();
    let source_path = "assets/samples/20/音源.dmc";
    project.samples[0].source.path = source_path.to_owned();

    let mut codec = ProjectCodec::new();
    codec.insert_asset(source_path, vec![0x55; 17]).unwrap();
    codec
        .insert_asset("assets/samples/20/ntsc.dmc", vec![0xAA; 17])
        .unwrap();

    let encoded = codec.encode(&project).unwrap();
    let loaded = codec.decode(&encoded.bytes).unwrap();
    assert_eq!(loaded.project.samples[0].source.path, source_path);
}

#[test]
fn load_time_integrity_is_checked_before_returning_a_project() {
    let (mut project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();

    project.songs[0].sections[0].orders[0].cells[0] = Some(PatternId(999));
    let invalid_project_json = serde_json::to_vec_pretty(&project).unwrap();
    let project_hash = hash_hex(&invalid_project_json);

    let mut replacements = BTreeMap::new();
    replacements.insert("project.json".to_owned(), invalid_project_json);
    // Rebuild checksums with the new project digest while preserving asset
    // digests. The valid package's checksum text is read from the archive.
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(encoded.bytes.clone())).unwrap();
    let mut checksum_text = String::new();
    {
        use std::io::Read;
        archive
            .by_name("checksums.sha256")
            .unwrap()
            .read_to_string(&mut checksum_text)
            .unwrap();
    }
    let updated_checksums = checksum_text
        .lines()
        .map(|line| {
            if line.ends_with("  project.json") {
                format!("{project_hash}  project.json")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    replacements.insert(
        "checksums.sha256".to_owned(),
        updated_checksums.into_bytes(),
    );

    let rebuilt = rewrite_package(&encoded.bytes, &replacements, &BTreeMap::new());
    let mut decoder = ProjectCodec::new();
    match decoder.decode(&rebuilt) {
        Err(ProjectLoadError::InvalidProject { report }) => {
            assert!(
                has_error(&report, "DOMAIN-ORDER-PATTERN-MISSING"),
                "{report:?}"
            );
        }
        other => panic!("expected load-time integrity rejection, got {other:?}"),
    }
}

#[test]
fn load_side_absolute_backslash_and_case_collisions_are_rejected() {
    let (project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();

    for (bad, expected_case_collision) in [
        ("/absolute.dmc", false),
        ("C:/drive-prefixed.dmc", false),
        ("assets\\evil.dmc", false),
        ("ASSETS/SAMPLES/20/SOURCE.DMC", true),
    ] {
        let mut additions = BTreeMap::new();
        additions.insert(bad.to_owned(), vec![0x00]);
        let malicious = rewrite_package(&encoded.bytes, &BTreeMap::new(), &additions);
        let mut decoder = ProjectCodec::new();
        let result = decoder.decode(&malicious);
        if expected_case_collision {
            assert!(
                matches!(result, Err(ProjectLoadError::CaseCollidingEntry { ref path }) if path == bad),
                "expected case collision for {bad}, got {result:?}"
            );
        } else {
            assert!(
                matches!(result, Err(ProjectLoadError::UnsafeAssetPath { ref path }) if path == bad),
                "expected unsafe path for {bad}, got {result:?}"
            );
        }
    }
}

#[test]
fn case_colliding_sample_paths_are_rejected_before_save() {
    let (mut project, _) = fixture();
    project.samples[0].variants[0].converted.path = "ASSETS/SAMPLES/20/SOURCE.DMC".to_owned();
    let report = validate_integrity(&project);
    assert!(
        has_error(&report, "DOMAIN-SAMPLE-PATH-COLLISION"),
        "{report:?}"
    );
}

#[test]
fn atomic_save_failure_does_not_publish_a_partial_target() {
    let (project, codec) = fixture();
    let directory = tempfile::tempdir().unwrap();

    let existing_directory = directory.path().join("existing-directory");
    std::fs::create_dir(&existing_directory).unwrap();
    assert!(matches!(
        codec.save_atomic(&project, &existing_directory),
        Err(ProjectSaveError::Io(_))
    ));
    assert!(existing_directory.is_dir());

    let missing_parent = directory
        .path()
        .join("missing-parent")
        .join("project.chipcomposer");
    assert!(matches!(
        codec.save_atomic(&project, &missing_parent),
        Err(ProjectSaveError::Io(_))
    ));
    assert!(!missing_parent.exists());
}

#[test]
fn zip_bomb_compression_ratio_is_rejected() {
    let (project, codec) = fixture();
    let encoded = codec.encode(&project).unwrap();
    let mut additions = BTreeMap::new();
    additions.insert("bomb.bin".to_owned(), vec![0u8; 8 * 1024 * 1024]);
    let malicious = rewrite_package(&encoded.bytes, &BTreeMap::new(), &additions);

    let mut decoder = ProjectCodec::new();
    match decoder.decode(&malicious) {
        Err(ProjectLoadError::SuspiciousCompressionRatio { path }) => {
            assert_eq!(path, "bomb.bin");
        }
        other => panic!("expected compression-ratio rejection, got {other:?}"),
    }
}

#[test]
fn project_resource_limits_are_enforced() {
    let (mut project, _) = fixture();
    let template = project.songs[0].clone();
    project.songs.clear();
    for index in 0..=nes_domain::MAX_SONGS_PER_PROJECT {
        let mut song = template.clone();
        song.id = SongId(1_000 + index as u32);
        song.sections[0].id = SectionId(2_000 + index as u32);
        project.songs.push(song);
    }
    project.next_id = 3_000;

    let report = validate_integrity(&project);
    assert!(
        report
            .errors()
            .any(|diagnostic| diagnostic.rule_id.0 == "DOMAIN-PROJECT-LIMIT")
    );
}
