use super::*;

#[test]
fn chord_accidentals_stack() {
    let t = |staff_step| Tone {
        staff_step,
        alteration: 0,
        tie_to_next: false,
        notehead: crate::notes::NoteHead::Normal,
        bracketed_head: false,
        tab: None,
    };
    let n = Some(crate::Accidental::Natural);
    // F and B (a fourth): two columns; C and C an octave up: one.
    assert_eq!(
        accidental_offsets(&[t(38), t(41)], &[n, n]),
        [-199 - 220, -199]
    );
    assert_eq!(accidental_offsets(&[t(35), t(42)], &[n, n]), [-199, -199]);
    assert_eq!(
        accidental_offsets(&[t(35), t(37), t(39)], &[n, None, n]),
        [-199 - 220, 0, -199]
    );
}

#[test]
fn grace_note_record() {
    let grace = Element::Grace(Grace::note(40, -1, Value::EIGHTH).slashed());
    let rec = encode_element(
        &grace,
        0x0100_0100,
        0,
        960 - 120,
        &[Some(crate::Accidental::Flat)],
    )
    .unwrap();
    // Kind, style (slashed), stem flag, written duration, start tick —
    // as PriMus's own grace-note tutorial stores them.
    assert_eq!((rec[13], rec[55], rec[56]), (1, 9, 2));
    assert_eq!(rec[57..61], crate::markers::SET);
    assert_eq!(rec[DURATION], 480u32.to_le_bytes());
    assert_eq!(rec[START_TICK], 840u32.to_le_bytes());
    assert_eq!(grace.ticks(), Some(0));
    let payload = [vec![0; 4], rec].concat();
    let found = crate::notes::decode_grace_notes(&payload[4..]);
    assert_eq!(
        found,
        [(0x0100_0100, crate::notes::GraceNote { slashed: true })]
    );
}

#[test]
fn pedal_matches_primus() {
    // A pedal bracket drawn in PriMus Free over a measure's four notes
    // (the first entry of the SPAN chunk it saved).
    let saved: [u8; 68] = [
        0x00, 0x00, 0x00, 0x00, 0x7c, 0x3e, 0xa7, 0x01, 0x04, 0x00, 0x00, 0x00, 0x90, 0x66,
        0xa6, 0x01, 0xc0, 0x69, 0xa6, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x66, 0x02, 0x00, 0x00, 0x66, 0x02, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x03, 0x01,
        0x00, 0x00, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let at = ElementRef::new(0, 0);
    let entry = encode_span(
        &Span::pedal(at, at),
        0x01a6_6690,
        0x01a6_69c0,
        0x01a7_3e7c,
        true,
        [0; 4],
    );
    let chunk = crate::span::encode_entries(std::slice::from_ref(&entry));
    assert_eq!(chunk[4..], saved);
    assert_eq!(crate::span::decode_entries(&chunk).unwrap(), [entry]);
}

#[test]
fn spans_match_primus() {
    // A slur and a decrescendo drawn in PriMus Free (the SPAN chunk it
    // saved), rebuilt from their timestamps and note identities.
    let saved: [u8; 108] = [
        0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x33, 0xe3, 0x01, 0x00, 0x00,
        0x00, 0x00, 0x40, 0x26, 0x9c, 0x01, 0x70, 0x29, 0x9c, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00,
        0x04, 0x00, 0xff, 0x00, 0x0c, 0x55, 0xe0, 0x01, 0x02, 0x00, 0x00, 0x00, 0xa0, 0x2c,
        0x9c, 0x01, 0xd0, 0x2f, 0x9c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xcf, 0x00, 0x01, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0x00, 0x00, 0x00, 0xd2, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1d, 0x02, 0x00, 0x00,
    ];
    let at = ElementRef::new(0, 0);
    let entries = [
        encode_span(
            &Span::slur(at, at),
            0x019c_2640,
            0x019c_2970,
            0x01e3_330c,
            true,
            [0; 4],
        ),
        encode_span(
            &Span::decrescendo(at, at),
            0x019c_2ca0,
            0x019c_2fd0,
            0x01e0_550c,
            false,
            [0; 4],
        ),
    ];
    assert_eq!(crate::span::encode_entries(&entries), saved.to_vec());
    assert_eq!(
        crate::span::decode_entries(&saved).unwrap(),
        entries.to_vec()
    );
}

#[test]
fn ottava_matches_primus() {
    // Notentabelle.pri's 8va as PriMus Free re-saves it, but for the
    // byte after the octaves (`0xcd` there, no visible effect).
    let saved: [u8; 65] = [
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0xd0, 0xe3, 0x01, 0x01, 0x00,
        0x00, 0x00, 0x68, 0xe0, 0xdf, 0x01, 0xa8, 0xe4, 0xdf, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0xbf, 0x00, 0x00, 0x00, 0x79, 0xf9, 0xff,
        0xff, 0x30, 0x00, 0x00, 0x00, 0x80, 0xfa, 0xff, 0xff,
    ];
    let at = ElementRef::new(0, 0);
    let entry = encode_span(
        &Span::ottava(at, at, 1),
        0x01df_e068,
        0x01df_e4a8,
        0x01e3_d004,
        true,
        [191, -1671, 48, -1408],
    );
    assert_eq!(crate::span::encode_entries(&[entry]), saved.to_vec());
}

#[test]
fn tuplet_lengths() {
    assert_eq!(Value::EIGHTH.triplet().ticks(), Some(320));
    assert_eq!(Value::QUARTER.triplet().ticks(), Some(640));
    assert_eq!(Value::SIXTEENTH.tuplet(4, 5).ticks(), Some(192));
    assert_eq!(Value::QUARTER.dotted().ticks(), Some(1440));
    assert_eq!(Value::THIRTY_SECOND.tuplet(1, 7).ticks(), None); // 120/7
}

#[test]
fn drums_follow_the_drum_map() {
    // Bass drum in the bottom space, snare in the third, crossed
    // hi-hat above the top line, as PriMus's "GM-Standard" map places
    // them.
    assert_eq!([36, 38, 42, 49].map(drum_position), [1, 5, 9, 12]);
    assert_eq!([36, 38, 42, 46].map(drum_notehead), [0, 0, 8, 9]);
    let drums = Element::Drums(Drums::new(Value::EIGHTH, vec![42, 36, 42]));
    let rec = encode_element(&drums, 1, 0, 0, &[]).unwrap();
    // Two sounds (the repeated one once), one tone each.
    assert_eq!(rec[TONES..TONES + 3], [2, 2, 0]);
    assert_eq!(rec.len(), TONES + 3 + 2 * TONE_LEN - 1 + TAIL_LEN);
    let second = TONES + 3 + TONE_LEN;
    assert_eq!(rec[second], 9);
    assert_eq!(rec[second + 1], 0x80 | 42);
    assert_eq!(rec[second + NOTEHEAD], 8);
    assert_eq!(rec[second + PITCH - STAFF_POSITION], 42);
    assert!(
        encode_element(
            &Element::Drums(Drums::new(Value::EIGHTH, vec![])),
            1,
            0,
            0,
            &[]
        )
        .is_none()
    );
}

#[test]
fn key_alterations() {
    // F major: B flat; D major: F and C sharp; E-flat major: B, E, A flat.
    assert_eq!(
        (0..7)
            .map(|l| key_alteration(-1, 35 + l))
            .collect::<Vec<_>>(),
        [0, 0, 0, 0, 0, 0, -1]
    );
    assert_eq!(
        (0..7)
            .map(|l| key_alteration(2, 35 + l))
            .collect::<Vec<_>>(),
        [1, 0, 0, 1, 0, 0, 0]
    );
    assert_eq!(
        (0..7)
            .map(|l| key_alteration(-3, 35 + l))
            .collect::<Vec<_>>(),
        [0, 0, -1, 0, 0, -1, -1]
    );
    assert_eq!(key_alteration(0, 38), 0);
}

#[test]
fn notehead_round_trips() {
    let note = Note::new(37, 0, Value::QUARTER).with_notehead(crate::notes::NoteHead::Triangle);
    let rec = encode_element(&Element::Note(note), 1, 0, 0, &[None]).unwrap();
    let notes = crate::notes::decode(&rec);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].notehead, crate::notes::NoteHead::Triangle);
}

#[test]
fn display_round_trips() {
    use crate::notes::NoteDisplay;
    let display = NoteDisplay {
        stemless: true,
        cue: true,
        cluster: true,
        arpeggio: Some(crate::notes::Arpeggio::Down),
        x_shift: -120,
        beam: Some(crate::notes::BeamMark::Unbeamed),
        color: [0, 0x80, 0xc0],
        stem_length: 525,
        beam_below: true,
        ..NoteDisplay::default()
    };
    let chord = Chord::new(Value::QUARTER, &[(35, 0), (39, 0)]).with_display(display);
    let rec = encode_element(&Element::Chord(chord), 7, 0, 0, &[None, None]).unwrap();
    assert_eq!(crate::notes::decode_note_display(&rec), vec![(7, display)]);
}

#[test]
fn tremolos_round_trip() {
    let note = Note::new(39, 0, Value::EIGHTH.triplet()).with_tremolo(Tremolo::single(1));
    let rec = encode_element(&Element::Note(note), 3, 0, 0, &[None]).unwrap();
    let want = Tremolo {
        strokes: 1,
        alternating: false,
        tuplet: (2, 3),
    };
    assert_eq!(crate::notes::decode_tremolos(&rec), vec![(3, want)]);
    // An alternating one's notes share their value's time.
    let half =
        Element::Note(Note::new(35, 0, Value::HALF).with_tremolo(Tremolo::alternating(3)));
    assert_eq!(half.ticks(), Some(960));
    let rec = encode_element(&half, 5, 0, 0, &[None]).unwrap();
    assert_eq!(crate::notes::decode(&rec)[0].duration_ticks, Some(960));
    assert_eq!(
        crate::notes::decode_tremolos(&rec),
        vec![(5, Tremolo::alternating(3))]
    );
    let chord = Chord::new(Value::HALF, &[(35, 0), (39, 0)]).with_tremolo(Tremolo::single(6));
    assert_eq!(
        encode_element(&Element::Chord(chord), 1, 0, 0, &[None, None]),
        None
    );
}

#[test]
fn curved_slurs_encode() {
    let at = ElementRef::new(0, 0);
    let points = [(0, -1000), (300, -1300), (-300, -1300), (0, -1000)];
    let entry = encode_span(
        &Span::slur(at, at).dashed().with_curve(points),
        1,
        2,
        3,
        true,
        [0; 4],
    );
    assert_eq!(
        entry.slur_line(),
        Some(crate::span::SlurLine::Dashed)
    );
    assert_eq!(entry.slur_curve(), Some(points.to_vec()));
    let raw = crate::span::encode_entries(std::slice::from_ref(&entry));
    assert_eq!(crate::span::decode_entries(&raw).unwrap(), vec![entry]);
    // Not a slur: unchanged.
    assert_eq!(Span::pedal(at, at).with_curve(points), Span::pedal(at, at));
}

#[test]
fn small_symbols_round_trip() {
    let rec = encode_element(
        &Element::Note(Note::new(39, 0, Value::WHOLE)),
        4,
        0,
        0,
        &[None],
    )
    .unwrap();
    let symbols = [
        NoteSymbol::new(46).small(),
        NoteSymbol::glyph(38).small(),
        NoteSymbol::new(2),
    ];
    let rec = crate::notes::with_note_symbols(&rec, 4, &symbols).unwrap();
    assert_eq!(
        crate::notes::decode_note_symbols(&rec),
        vec![(4, symbols.to_vec())]
    );
}

#[test]
fn note_texts_round_trip() {
    use crate::notes::NoteText;
    let rec = encode_element(
        &Element::Note(Note::new(39, 0, Value::QUARTER)),
        9,
        0,
        0,
        &[None],
    )
    .unwrap();
    let texts = vec![
        NoteText::above("pizz."),
        NoteText {
            x: -120,
            ..NoteText::below("dolce")
        },
    ];
    let rec = crate::notes::with_note_texts(&rec, 9, &texts).unwrap();
    assert_eq!(crate::notes::decode_note_texts(&rec), vec![(9, texts)]);
    assert_eq!(crate::notes::decode(&rec)[0].pitch, 67);
    assert_eq!(
        crate::notes::with_note_texts(&rec, 9, &[NoteText::above("日本")]),
        None
    );
}

#[test]
fn tab_notes_round_trip() {
    let guitar = [40, 45, 50, 55, 59, 64];
    let chord = Element::Chord(Chord::tab(Value::HALF, &[(4, 1), (1, 3)]));
    let chord = chord.with_tab_pitches(&guitar).unwrap();
    let rec = encode_element(&chord, 1, 0, 0, &[None, None]).unwrap();
    let notes = crate::notes::decode_tablature(&rec, &guitar);
    let tabs: Vec<_> = notes
        .iter()
        .map(|n| (n.pitch, crate::notes::tab_position(&rec, n.offset, &guitar)))
        .collect();
    let at = |string, fret| Some(crate::notes::TabPosition { string, fret });
    assert_eq!(tabs, [(48, at(1, 3)), (60, at(4, 1))]);
    // No seventh string, and none at all off a tablature staff.
    assert_eq!(
        Element::Note(Note::tab(6, 0, Value::QUARTER)).with_tab_pitches(&guitar),
        None
    );
    assert_eq!(
        Element::Note(Note::tab(0, 0, Value::QUARTER)).with_tab_pitches(&[]),
        None
    );
}

#[test]
fn bracketed_heads_round_trip() {
    let mut chord = Chord::new(Value::HALF, &[(36, 0), (40, 0), (43, 0)]);
    chord.tones[1].bracketed_head = true;
    let rec = encode_element(&Element::Chord(chord), 1, 0, 0, &[None, None, None]).unwrap();
    let heads: Vec<bool> = crate::notes::decode(&rec)
        .iter()
        .map(|n| n.bracketed_head)
        .collect();
    assert_eq!(heads, [false, true, false]);
    let note = Note::new(37, 0, Value::QUARTER).bracketed();
    let rec = encode_element(&Element::Note(note), 1, 0, 0, &[None]).unwrap();
    assert!(crate::notes::decode(&rec)[0].bracketed_head);
}

#[test]
fn line_round_trips() {
    use crate::span::{LineEnd, LineShape};
    let at = |element| ElementRef {
        measure: 0,
        element,
    };
    let span = Span::line(
        at(0),
        at(1),
        LineShape::Kinked { height: 28 },
        LineEnd::Hook { other_side: true },
    );
    let entry = encode_span(&span, 11, 22, 0x0130_0000, true, [0; 4]);
    let raw = crate::span::encode_entries(&[entry]);
    let back = crate::span::decode_entries(&raw).unwrap();
    let line = back[0].note_line().unwrap();
    assert_eq!(
        (line.shape, line.end),
        (
            LineShape::Kinked { height: 28 },
            LineEnd::Hook { other_side: true }
        )
    );
    assert_eq!(back[0].note_refs(), Some((11, 22)));
}
