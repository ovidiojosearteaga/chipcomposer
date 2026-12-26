use chipcomposer_gui::tracker::{
    format_effect_event, format_instrument_id, format_midi_note, format_note_event,
    format_note_value, format_volume, parse_chromatic_note, parse_effect_token,
    parse_instrument_token, parse_note_token, parse_volume_token,
};
use nes_domain::{
    Articulation, EffectId, EffectOperand, InstrumentId, MidiNote, NoteEvent, NoteValue,
    PeriodIndex, VolumeOperation,
};
use nes_hardware::Channel;

#[test]
fn chromatic_note_tokens_parse_and_format_canonically() {
    assert_eq!(parse_chromatic_note("C-4"), Some(MidiNote(60)));
    assert_eq!(parse_chromatic_note("C#4"), Some(MidiNote(61)));
    assert_eq!(parse_chromatic_note("Db4"), Some(MidiNote(61)));
    assert_eq!(parse_chromatic_note("A-4"), Some(MidiNote(69)));
    assert_eq!(parse_chromatic_note("C4"), Some(MidiNote(60)));
    assert_eq!(parse_chromatic_note("B-8"), Some(MidiNote(119)));
    assert_eq!(parse_chromatic_note("H-4"), None);
    assert_eq!(format_midi_note(MidiNote(60)), "C-4");
    assert_eq!(format_midi_note(MidiNote(61)), "C#4");
    assert_eq!(format_midi_note(MidiNote(69)), "A-4");
    assert_eq!(format_midi_note(MidiNote(0)), "M000");
}

#[test]
fn channel_specific_note_tokens_parse_and_clear() {
    assert_eq!(
        parse_note_token(Channel::Pulse1, "C-4").unwrap(),
        Some(NoteValue::Chromatic { midi: MidiNote(60) })
    );
    assert_eq!(
        parse_note_token(Channel::Pulse1, "M076").unwrap(),
        Some(NoteValue::Chromatic { midi: MidiNote(76) })
    );
    assert_eq!(
        parse_note_token(Channel::Noise, "P05").unwrap(),
        Some(NoteValue::Noise {
            period: PeriodIndex(5)
        })
    );
    assert_eq!(
        parse_note_token(Channel::Dmc, "R03").unwrap(),
        Some(NoteValue::Dmc {
            rate: PeriodIndex(3)
        })
    );
    assert_eq!(
        parse_note_token(Channel::Pulse1, "1").unwrap(),
        Some(NoteValue::Cut)
    );
    assert_eq!(
        parse_note_token(Channel::Pulse1, "REL").unwrap(),
        Some(NoteValue::Release)
    );
    assert_eq!(parse_note_token(Channel::Pulse1, "---").unwrap(), None);
    assert!(parse_note_token(Channel::Noise, "P16").is_err());
    assert!(parse_note_token(Channel::Dmc, "R-1").is_err());

    let legato = NoteEvent {
        value: NoteValue::Chromatic { midi: MidiNote(64) },
        articulation: Articulation::Legato,
    };
    assert_eq!(format_note_event(&legato), "E-4~");
    assert_eq!(format_note_value(&NoteValue::Cut), "CUT");
}

#[test]
fn instrument_and_volume_tokens_parse_and_clear() {
    assert_eq!(
        parse_instrument_token("040").unwrap(),
        Some(InstrumentId(40))
    );
    assert_eq!(
        parse_instrument_token("#42").unwrap(),
        Some(InstrumentId(42))
    );
    assert_eq!(parse_instrument_token("---").unwrap(), None);
    assert!(parse_instrument_token("abc").is_err());
    assert_eq!(format_instrument_id(Some(InstrumentId(40))), "040");

    assert_eq!(
        parse_volume_token("V09").unwrap(),
        Some(VolumeOperation::Set { value: 9 })
    );
    assert_eq!(
        parse_volume_token("09").unwrap(),
        Some(VolumeOperation::Set { value: 9 })
    );
    assert_eq!(
        parse_volume_token("-02").unwrap(),
        Some(VolumeOperation::DriverOffset { offset: -2 })
    );
    assert_eq!(parse_volume_token("---").unwrap(), None);
    assert!(parse_volume_token("+999").is_err());
    assert_eq!(
        format_volume(Some(&VolumeOperation::Set { value: 9 })),
        "V09"
    );
    assert_eq!(
        format_volume(Some(&VolumeOperation::DriverOffset { offset: -2 })),
        "-02"
    );
}

#[test]
fn effect_mnemonics_use_the_domain_registry() {
    let event = parse_effect_token("PSU02").unwrap().unwrap();
    assert_eq!(event.column, 0);
    assert_eq!(event.effect, EffectId("pitch.slide_up".to_owned()));
    assert_eq!(event.operand, EffectOperand::Byte(2));
    assert_eq!(format_effect_event(Some(&event)), "PSU2");

    let signed = parse_effect_token("PBN-04").unwrap().unwrap();
    assert_eq!(signed.effect, EffectId("pitch.bend".to_owned()));
    assert_eq!(signed.operand, EffectOperand::Signed(-4));
    assert_eq!(format_effect_event(Some(&signed)), "PBN-4");

    let volume = parse_effect_token("VOL0F").unwrap().unwrap();
    assert_eq!(volume.operand, EffectOperand::Byte(15));

    assert_eq!(parse_effect_token("---").unwrap(), None);
    assert!(parse_effect_token("XYZ01").is_err());
    assert!(parse_effect_token("PSU").is_err());
}
