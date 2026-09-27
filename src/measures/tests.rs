use super::*;

fn vobj(n: usize) -> Vec<u8> {
    let mut body = vec![0xaa; 10];
    body.extend_from_slice(&(n as u32).to_le_bytes());
    for k in 0..=n {
        let mut rec = vec![0u8; VOBJ_RECORD_LEN];
        rec[13..17].copy_from_slice(&markers::CLEAR);
        rec[17..21].copy_from_slice(&markers::CLEAR);
        rec[TIME..TIME + 5].copy_from_slice(&[1, 4, 4, 4, 4]);
        rec[TICKS..TICKS + 4].copy_from_slice(&3840u32.to_le_bytes());
        let number: u16 = if k == n { 0xffff } else { k as u16 + 1 };
        rec[NUMBER..NUMBER + 2].copy_from_slice(&number.to_le_bytes());
        if k == n {
            rec[BARLINE] = 3; // final barline
        }
        if k + 1 == n {
            rec[SPECIAL_END] = 2;
        }
        body.extend_from_slice(&rec);
    }
    body.extend_from_slice(&1u32.to_le_bytes());
    body
}

#[test]
fn measure_texts_roundtrip() {
    // A table of two measures, then texts written into it and read back.
    let mut body = vec![0; 8];
    body.extend_from_slice(&2u32.to_le_bytes());
    for number in [1u16, 2, 0xffff] {
        let mut rec = vec![0u8; VOBJ_RECORD_LEN];
        rec[13..17].copy_from_slice(&markers::CLEAR);
        rec[17..21].copy_from_slice(&markers::CLEAR);
        rec[NUMBER..NUMBER + 2].copy_from_slice(&number.to_le_bytes());
        body.extend_from_slice(&rec);
    }
    body.extend_from_slice(&1u32.to_le_bytes());
    assert_eq!(vobj_measure_count(&body), Some(2));
    let texts = [
        MeasureText::above(1, "rit."),
        MeasureText::above(1, "a tempo"),
        MeasureText::below(0, 0, "p"),
    ];
    let with = with_vobj_texts(&body, &texts).unwrap();
    assert_eq!(
        with.len(),
        body.len() + 2 * TEXT_ENTRY_BASE_LEN + 3 * (4 + 7)
    );
    assert_eq!(vobj_measure_count(&with), Some(2));
    assert_eq!(
        vobj_texts(&with).unwrap(),
        [
            (1, "rit.".to_string(), 200, -1100),
            (1, "a tempo".to_string(), 200, -1100)
        ]
    );
    // Resizing keeps a measure's texts and doesn't copy them.
    let spec = MeasureSpec::new(TimeSignature::new(4, 4), 0);
    let grown = resize_vobj(&with, &[spec; 4]).unwrap();
    assert_eq!(
        vobj_texts(&grown)
            .unwrap()
            .iter()
            .map(|t| t.0)
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert_eq!(with_vobj_texts(&with, &[]).unwrap(), body);
    assert!(with_vobj_texts(&body, &[MeasureText::above(2, "x")]).is_none());
}

#[test]
fn header_texts_roundtrip() {
    // A template's list: the title "Titel", the other slots empty.
    let mut body = crate::markers::CLEAR.to_vec();
    body.extend_from_slice(&HEADER_SLOTS.to_le_bytes());
    body.extend_from_slice(&HEADER_ENTRY_HEADS[0]);
    body.extend_from_slice(&5u32.to_le_bytes());
    body.extend_from_slice(b"Titel");
    body.extend_from_slice(&5u32.to_le_bytes());
    body.extend_from_slice(&HEADER_ENTRY_CHARS[0].repeat(5));
    body.extend_from_slice(&HEADER_ENTRY_TAILS[0]);
    body.extend_from_slice(&HEADER_EMPTY.repeat(4));
    body.extend_from_slice(&[0, 0, 0, 0, 4, 0, 0, 0]);
    let texts = vobj_header_texts(&body).unwrap();
    assert_eq!(
        texts,
        HeaderTexts {
            title: Some("Titel".into()),
            ..Default::default()
        }
    );
    assert_eq!(with_vobj_header_texts(&body, &texts).unwrap(), body);
    let full = HeaderTexts {
        title: Some("Mein Titel".into()),
        subtitle: Some("Untertitel".into()),
        composer: Some("Komponist".into()),
        lyricist: Some("Texter".into()),
        copyright: Some("\u{a9} 2026".into()),
    };
    let written = with_vobj_header_texts(&body, &full).unwrap();
    assert_eq!(vobj_header_texts(&written).unwrap(), full);
    // Each entry in its slot's style.
    let (slots, _) = header_slots(&written).unwrap();
    let styles: Vec<u16> = slots
        .iter()
        .map(|(r, _)| u16_at(&written, r.start + HEADER_STYLE).unwrap())
        .collect();
    assert_eq!(styles, [8, 9, 10, 10, 11]);
    let cleared = with_vobj_header_texts(&written, &HeaderTexts::default()).unwrap();
    assert_eq!(vobj_header_texts(&cleared).unwrap(), HeaderTexts::default());
}

#[test]
fn staff_groups_roundtrip() {
    // Klavier: barlines and a brace over the two staves.
    let mut body = crate::markers::CLEAR.to_vec();
    body.extend_from_slice(&GROUPS_LEAD);
    for v in [1u32, 1, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend_from_slice(&[0x01, 0x33, 0x06, 0x00]);
    let groups = vobj_staff_groups(&body, 2).unwrap();
    assert_eq!(
        groups,
        StaffGroups {
            barlines: vec![(0, 1)],
            brackets: vec![],
            braces: vec![(0, 1)]
        }
    );
    assert_eq!(with_vobj_staff_groups(&body, 2, &groups).unwrap(), body);
    // A staff inserted after the first joins both groups; after the
    // last, it gets barlines of its own.
    let inside = with_staff_inserted(&body, 2, 0).unwrap();
    assert_eq!(
        vobj_staff_groups(&inside, 3).unwrap(),
        StaffGroups {
            barlines: vec![(0, 2)],
            brackets: vec![],
            braces: vec![(0, 2)]
        }
    );
    let outside = with_staff_inserted(&body, 2, 1).unwrap();
    assert_eq!(
        vobj_staff_groups(&outside, 3).unwrap(),
        StaffGroups {
            barlines: vec![(0, 1), (2, 2)],
            brackets: vec![],
            braces: vec![(0, 1)]
        }
    );
    // Barlines must cover every staff once.
    let gap = StaffGroups {
        barlines: vec![(0, 0)],
        ..groups.clone()
    };
    assert_eq!(with_vobj_staff_groups(&body, 2, &gap), None);
    assert_eq!(vobj_staff_groups(&body, 1), None);
}

#[test]
fn metronome_marks_parse() {
    assert_eq!(parse_metronome("\u{4} = 60"), Some((4, false, 60)));
    assert_eq!(parse_metronome("\u{10}  =  168"), Some((16, false, 168)));
    assert_eq!(parse_metronome("\u{2} = 100 "), Some((2, false, 100)));
    // Dotted values, as PriMus Free wrote them.
    assert_eq!(parse_metronome("\u{5} = 40"), Some((4, true, 40)));
    assert_eq!(parse_metronome("\u{3} = 50"), Some((2, true, 50)));
    assert_eq!(parse_metronome("\t = 70"), Some((8, true, 70)));
    assert_eq!(parse_metronome("= 60"), None);
    assert_eq!(parse_metronome("Allegro"), None);
    let mark = TempoMark {
        measure: 0,
        beat: 2,
        dotted: false,
        per_minute: 100,
        x: 0,
        y: 0,
    };
    assert_eq!(mark.tempo().unwrap().bpm(), 200.0);
    let dotted = TempoMark {
        beat: 4,
        dotted: true,
        per_minute: 40,
        ..mark
    };
    assert_eq!(dotted.tempo().unwrap().bpm(), 60.0);
    // Written marks read back, other texts kept.
    let body = with_vobj_texts(&vobj(3), &[MeasureText::above(2, "rit.")]).unwrap();
    let marks = [
        TempoMark::new(0, 4, false, 90),
        TempoMark::new(1, 8, true, 70),
    ];
    let with = with_vobj_tempo_marks(&body, &marks).unwrap();
    assert_eq!(vobj_tempo_marks(&with).unwrap(), marks);
    assert_eq!(vobj_texts(&with).unwrap(), [(2, "rit.".into(), 200, -1100)]);
    let without = with_vobj_tempo_marks(&with, &[]).unwrap();
    assert_eq!(vobj_tempo_marks(&without).unwrap(), []);
    assert_eq!(vobj_texts(&without).unwrap().len(), 1);
    assert!(with_vobj_tempo_marks(&body, &[TempoMark::new(3, 4, false, 60)]).is_none());
}

#[test]
fn tempo_reads_and_writes() {
    // The bytes around Dancing Queen's tempo (100 BPM).
    let mut body = crate::markers::CLEAR.to_vec();
    body.extend_from_slice(&TEMPO_LEAD);
    body.extend_from_slice(&600_000u32.to_le_bytes());
    body.extend_from_slice(&[0x46, 0xb2, 0xfa, 0xb1, 0xfa]);
    let tempo = vobj_tempo(&body).unwrap();
    assert_eq!(tempo.bpm(), 100.0);
    let fast = Tempo::from_bpm(138.0).unwrap();
    assert_eq!(fast.micros_per_quarter, 434_783);
    let changed = with_vobj_tempo(&body, fast).unwrap();
    assert_eq!(vobj_tempo(&changed), Some(fast));
    assert_eq!(changed.len(), body.len());
    assert_eq!(Tempo::from_bpm(0.0), None);
    // Two candidate places: not trusted.
    let mut twice = body.clone();
    twice.extend_from_slice(&body);
    assert_eq!(vobj_tempo(&twice), None);
}

#[test]
fn playback_jumps_follow_repeats() {
    use Barline::*;
    // As PriMus Free saved a file with endings "1." over measures 2-3
    // and "2." over 4: the second pass skips the first ending, the
    // first pass turns back on reaching the second.
    let endings = [
        RepeatEnding::new(2, "1.").to(3),
        RepeatEnding::new(4, "2.").open(),
    ];
    let barlines = [Normal, Normal, Normal, RepeatEnd, Final];
    assert_eq!(
        playback_jumps(&barlines, &endings),
        [vec![], vec![], vec![NO_JUMP, 4], vec![], vec![0], vec![]]
    );
    // A plain repeat from a start-repeat barline, as in a Mozart canon:
    // the first pass turns back, the second plays on.
    let barlines = [Normal, RepeatStart, Normal, RepeatEnd, Final];
    assert_eq!(
        playback_jumps(&barlines, &[]),
        [vec![], vec![], vec![], vec![], vec![2, NO_JUMP], vec![]]
    );
    // A repeat closing the last measure turns back from the end of the
    // piece (the terminator), as in a PriMus tutorial.
    let barlines = [Normal, Normal, RepeatEnd];
    assert_eq!(
        playback_jumps(&barlines, &[]),
        [vec![], vec![], vec![], vec![0, NO_JUMP]]
    );
}

#[test]
fn record_lists_roundtrip() {
    let body = vobj(3);
    let jumps = [vec![], vec![NO_JUMP, 2], vec![0], vec![1, NO_JUMP]];
    let with = with_playback_jumps(&body, &jumps).unwrap();
    assert_eq!(with.len(), body.len() + (4 + 4) + (4 + 2) + (4 + 4));
    assert_eq!(vobj_playback_jumps(&with).unwrap(), jumps);
    assert_eq!(vobj_measure_count(&with), Some(3));
    let space = ColumnSpace {
        measure: 1,
        tick: 960,
        column: 1,
        offset: -250,
    };
    let with = with_column_spaces(&with, &[space]).unwrap();
    assert_eq!(vobj_column_spaces(&with).unwrap(), [space]);
    assert_eq!(vobj_playback_jumps(&with).unwrap(), jumps);
    // A mark is its number and its letter; texts of other styles stay.
    let with = with_vobj_texts(&with, &[MeasureText::above(2, "rit.")]).unwrap();
    let marks = [RehearsalMark::new(0, "A"), RehearsalMark::new(2, "B")];
    let with = with_rehearsal_marks(&with, &marks).unwrap();
    assert_eq!(vobj_rehearsal_marks(&with).unwrap(), marks);
    let numbers: Vec<u16> = vobj_lists(&with)
        .unwrap()
        .iter()
        .map(|l| l.rehearsal)
        .collect();
    assert_eq!(numbers, [1, 0, 2]);
    assert_eq!(vobj_texts(&with).unwrap(), [(2, "rit.".into(), 200, -1100)]);
    assert_eq!(vobj_column_spaces(&with).unwrap(), [space]);
    let without = with_rehearsal_marks(&with, &[]).unwrap();
    assert_eq!(vobj_rehearsal_marks(&without).unwrap(), []);
    assert_eq!(vobj_texts(&without).unwrap().len(), 1);
    assert!(with_rehearsal_marks(&with, &[RehearsalMark::new(3, "C")]).is_none());
    let twice = [RehearsalMark::new(1, "A"), RehearsalMark::new(1, "B")];
    assert!(with_rehearsal_marks(&with, &twice).is_none());
}

#[test]
fn old_layout_and_record_lists() {
    // Two measures in the older 80-byte layout, as in PriMus's bundled
    // examples: the first with an entry in the first list, an `i16`
    // list and a rehearsal mark "A" (the record shapes of a Bach suite
    // and a Chopin prelude), the second plain.
    let record = |number: u16| {
        let mut rec = vec![0u8; VOBJ_RECORD_LEN - 1];
        rec[13..17].copy_from_slice(&markers::CLEAR);
        rec[17..21].copy_from_slice(&markers::CLEAR);
        rec[TIME..TIME + 5].copy_from_slice(&[1, 3, 4, 4, 4]);
        rec[TICKS..TICKS + 4].copy_from_slice(&2880u32.to_le_bytes());
        rec[NUMBER - 1..NUMBER + 1].copy_from_slice(&number.to_le_bytes());
        rec
    };
    let mut first = record(1);
    let lists = VOBJ_LISTS - 1;
    let mut middle = 1u32.to_le_bytes().to_vec();
    middle.extend_from_slice(&[0xe1, 0, 0, 0, 0xe0, 1, 0, 0, 2, 0, 0, 0, 1]);
    middle.extend_from_slice(&2u16.to_le_bytes());
    middle.extend_from_slice(&markers::CLEAR);
    middle.extend_from_slice(&[0, 0, 0xfe, 0xff]);
    middle.extend_from_slice(&1u16.to_le_bytes());
    middle.extend_from_slice(&[0; 4]);
    middle.extend_from_slice(
        &encode_text_list(&[], &[("A", 200, -1100, TextClass::Plain)]).unwrap(),
    );
    first.splice(lists..lists + 12, middle);
    let mut body = vec![0; 8];
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend(first);
    body.extend(record(2));
    body.extend(record(0xffff));
    body.extend_from_slice(&1u32.to_le_bytes());
    assert_eq!(vobj_measure_count(&body), Some(2));
    assert_eq!(vobj_measure_ticks(&body), Some(vec![2880, 2880]));
    assert_eq!(
        vobj_time_signatures(&body).unwrap()[1],
        TimeSignature::new(3, 4)
    );
    assert_eq!(
        vobj_texts(&body).unwrap(),
        [(0, "A".to_string(), 200, -1100)]
    );
    // Old tables are read, not changed.
    let spec = MeasureSpec::new(TimeSignature::new(3, 4), 0);
    assert!(resize_vobj(&body, &[spec; 3]).is_none());
    assert!(with_vobj_texts(&body, &[]).is_none());
}

#[test]
fn old_tune_units_and_graphics() {
    // A 31-byte first unit with two markers, then 47-byte units — one
    // holding a line (a 51-byte graphic in this layout).
    let unit = |len: usize| {
        let mut u = markers::CLEAR.repeat(3);
        u.resize(len, 0);
        u
    };
    let mut body = vec![0; TUNE_HEADER_LEN];
    body[TUNE_HEADER_COUNT] = 1;
    let mut first = markers::CLEAR.repeat(2);
    first.resize(31, 0);
    body.extend(first);
    let mut with_line = unit(TUNE_UNIT_LEN - 1);
    let list = TUNE_TEXTS - 1;
    with_line[list] = 1;
    let mut line = vec![0u8; LINE_OBJECT_LEN - 9];
    line[0] = OBJECT_GRAPHIC as u8;
    line[4] = 1;
    with_line.splice(list + 4..list + 4, line);
    body.extend(unit(TUNE_UNIT_LEN - 1));
    body.extend(with_line);
    body.extend(unit(28));
    let (units, layout) = tune_units(&body, 2).unwrap();
    assert_eq!(layout, Layout::Old);
    assert_eq!(units, [18, 49, 96, 194]);
    assert_eq!(tune_texts(&body, 2), Some(vec![]));
    assert!(tune_units(&body, 1).is_none());
    let spec = MeasureSpec::new(TimeSignature::new(4, 4), 0);
    assert!(resize_tune(&body, 2, &[spec; 2]).is_none());
}

#[test]
fn tablature_tune_and_button() {
    // A guitar staff's header (six strings, E A D G B E), a 41-byte
    // first unit, then one measure unit holding a button — the shape
    // of a PriMus tutorial's play button.
    let mut body = 6u32.to_le_bytes().to_vec();
    body.extend_from_slice(&[40, 45, 50, 55, 59, 64]);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.resize(body.len() + 10, 0);
    let mut first = markers::CLEAR.repeat(3);
    first.resize(TUNE_FIRST_UNIT_LEN, 0);
    body.extend(first);
    let mut unit = markers::CLEAR.repeat(3);
    unit.resize(TUNE_UNIT_LEN, 0);
    unit[TUNE_TEXTS] = 1;
    let command = b"StartPlayOrStop";
    let mut button = vec![0u8; BUTTON_OBJECT_BASE_LEN + command.len()];
    button[0] = OBJECT_GRAPHIC as u8;
    button[4] = GRAPHIC_BUTTON as u8;
    button[BUTTON_COMMAND_LEN] = command.len() as u8;
    button[BUTTON_COMMAND_LEN + 4..][..command.len()].copy_from_slice(command);
    unit.splice(TUNE_TEXTS + 4..TUNE_TEXTS + 4, button);
    body.extend(unit);
    let mut tail = markers::CLEAR.repeat(3);
    tail.resize(28, 0);
    body.extend(tail);
    let (units, layout) = tune_units(&body, 1).unwrap();
    assert_eq!(layout, Layout::Current);
    assert_eq!(units, [24, 65, 196]);
    assert_eq!(tune_texts(&body, 1), Some(vec![]));
}

#[test]
fn repeat_endings_roundtrip() {
    // The list PriMus Free saved for a "1."/"2." pair over measures 3
    // and 4, with the bytes around it.
    let mut body = vec![0x12, 0, 0, 0, 0, 0, 0, 0, 0xd2, 0xba, 0xd1, 0xba];
    body.extend_from_slice(&[0xff; 16]);
    let list = [
        0x02, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x00, 0x31, 0x2e,
        0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x03, 0x00, 0x02, 0x00,
        0x00, 0x00, 0x32, 0x2e, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x00,
    ];
    body.extend_from_slice(&list);
    body.extend_from_slice(&[0x0a, 0, 0, 0, 0, 0]);
    let endings = vobj_repeat_endings(&body).unwrap();
    assert_eq!(
        endings,
        [
            RepeatEnding::new(2, "1."),
            RepeatEnding::new(3, "2.").open()
        ]
    );
    assert_eq!(with_repeat_endings(&body, &endings).unwrap(), body);
    let none = with_repeat_endings(&body, &[]).unwrap();
    assert_eq!(none.len(), body.len() - list.len() + 4);
    assert_eq!(vobj_repeat_endings(&none), Some(vec![]));
}

#[test]
fn vobj_table_resizes_and_renumbers() {
    let body = vobj(4);
    assert_eq!(vobj_measure_count(&body), Some(4));
    let four = TimeSignature::new(4, 4);
    let spec = |time: TimeSignature| MeasureSpec::new(time, 0);
    let grown = resize_vobj(&body, &[spec(four); 6]).unwrap();
    assert_eq!(vobj_measure_count(&grown), Some(6));
    assert_eq!(grown.len(), body.len() + 2 * VOBJ_RECORD_LEN);
    let rec = |b: &[u8], k: usize| {
        b[14 + k * VOBJ_RECORD_LEN..14 + (k + 1) * VOBJ_RECORD_LEN].to_vec()
    };
    assert_eq!(&rec(&grown, 5)[NUMBER..NUMBER + 2], &[6, 0]);
    assert_eq!(&rec(&grown, 4)[NUMBER..NUMBER + 2], &[5, 0]);
    // Barlines come from the specs, not the copied records.
    assert_eq!(vobj_barlines(&grown), Some(vec![Barline::Normal; 6]));
    assert_eq!(&rec(&grown, 5)[LABEL], b"6\0\0\0\0");
    let shrunk = resize_vobj(
        &body,
        &[MeasureSpec::new(TimeSignature::new(6, 8), -2), spec(four)],
    )
    .unwrap();
    assert_eq!(vobj_keys(&shrunk), Some(vec![-2, 0]));
    let repeat = resize_vobj(
        &body,
        &[
            spec(four).with_barline(Barline::RepeatEnd),
            spec(four).with_barline(Barline::Final),
        ],
    )
    .unwrap();
    assert_eq!(
        vobj_barlines(&repeat),
        Some(vec![Barline::RepeatEnd, Barline::Final])
    );
    assert_eq!(rec(&repeat, 0)[SPECIAL_END], 2);
    assert_eq!(vobj_measure_count(&shrunk), Some(2));
    assert_eq!(vobj_measure_ticks(&shrunk), Some(vec![2880, 3840]));
    assert_eq!(
        vobj_time_signatures(&shrunk),
        Some(vec![TimeSignature::new(6, 8), four])
    );
    let styled = resize_vobj(
        &body,
        &[
            spec(TimeSignature::cut()),
            spec(TimeSignature::composite(2, 2, 3, 2)),
        ],
    )
    .unwrap();
    assert_eq!(
        vobj_time_signatures(&styled),
        Some(vec![
            TimeSignature::cut(),
            TimeSignature::composite(2, 2, 3, 2)
        ])
    );
    assert_eq!(vobj_measure_ticks(&styled), Some(vec![3840, 9600]));
    assert!(resize_vobj(&body, &[spec(TimeSignature::new(3, 5))]).is_none());
    assert!(resize_vobj(&body, &[MeasureSpec::new(four, 8)]).is_none());
    assert!(
        resize_vobj(
            &body,
            &[spec(TimeSignature {
                style: TimeStyle::Other(4),
                ..four
            })]
        )
        .is_none()
    );
    assert!(resize_vobj(&body, &[spec(four).with_barline(Barline::Other(12))]).is_none());
    let mut same = [spec(four); 4];
    same[3].barline = Barline::Final;
    assert_eq!(resize_vobj(&body, &same).unwrap(), {
        let mut same = body.clone();
        for k in 0..4 {
            let at = 14 + k * VOBJ_RECORD_LEN;
            let mut label = (k + 1).to_string().into_bytes();
            label.resize(5, 0);
            same[at + LABEL.start..at + LABEL.end].copy_from_slice(&label);
        }
        same
    });
}

#[test]
fn tune_units_resize() {
    let unit = |fill: u8, len: usize| {
        let mut u = markers::CLEAR.repeat(3);
        u.resize(len, fill);
        u
    };
    let mut body = vec![0; TUNE_HEADER_LEN];
    body[TUNE_HEADER_COUNT] = 1;
    let mut first = unit(9, TUNE_FIRST_UNIT_LEN);
    first[TUNE_FIRST_SIGNATURE - 1..TUNE_FIRST_SIGNATURE + 4].copy_from_slice(&[1, 4, 4, 4, 4]);
    first[TUNE_FIRST_KEY] = 0;
    body.extend(first);
    for k in 0..4u8 {
        let mut u = unit(k + 1, TUNE_UNIT_LEN);
        u[TUNE_SIGNATURE - 1..TUNE_SIGNATURE + 4].copy_from_slice(&[1, 4, 4, 4, 4]);
        u[TUNE_SHOW_SIGNATURE].copy_from_slice(&markers::CLEAR);
        u[TUNE_KEY] = 0;
        u[TUNE_BARLINE] = 0;
        // No texts.
        u[TUNE_TEXTS..TUNE_TEXTS + 4].copy_from_slice(&[0; 4]);
        body.extend(u);
    }
    body.extend(unit(7, 20));
    let four = MeasureSpec::new(TimeSignature::new(4, 4), 0);
    let grown = resize_tune(&body, 4, &[four; 6]).unwrap();
    assert_eq!(grown.len(), body.len() + 2 * TUNE_UNIT_LEN);
    let fills: Vec<u8> = (0..6)
        .map(|k| grown[TUNE_HEADER_LEN + TUNE_FIRST_UNIT_LEN + k * TUNE_UNIT_LEN + 12])
        .collect();
    assert_eq!(fills, [1, 2, 3, 3, 3, 4]);
    assert_eq!(resize_tune(&body, 4, &[four; 4]).unwrap(), body);
    assert!(resize_tune(&body, 3, &[four; 4]).is_none());
    let waltz = resize_tune(
        &body,
        4,
        &[MeasureSpec::new(TimeSignature::new(3, 4), 0); 2],
    )
    .unwrap();
    assert_eq!(
        &waltz[TUNE_HEADER_LEN + TUNE_FIRST_SIGNATURE..][..2],
        &[3, 4]
    );
    assert_eq!(
        &waltz[TUNE_HEADER_LEN + TUNE_FIRST_UNIT_LEN + TUNE_UNIT_LEN + TUNE_SIGNATURE..][..2],
        &[3, 4]
    );
    let three = MeasureSpec::new(TimeSignature::new(3, 4), -1);
    let change = resize_tune(&body, 4, &[four, three, three]).unwrap();
    let unit_at = |k: usize| TUNE_HEADER_LEN + TUNE_FIRST_UNIT_LEN + k * TUNE_UNIT_LEN;
    assert_eq!(&change[unit_at(0) + TUNE_SIGNATURE..][..2], &[3, 4]);
    assert_eq!(change[unit_at(0) + TUNE_SHOW_SIGNATURE.start..][..4], markers::SET);
    assert_eq!(
        change[unit_at(1) + TUNE_SHOW_SIGNATURE.start..][..4],
        markers::CLEAR
    );
    assert_eq!(change[TUNE_HEADER_LEN + TUNE_FIRST_KEY], 0);
    assert!((0..3).all(|k| change[unit_at(k) + TUNE_KEY] as i8 == -1));
}

#[test]
fn form_splits_into_systems() {
    let old = [1, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0];
    assert_eq!(form(&old, 4, 4), old);
    assert_eq!(
        form(&old, 9, 4),
        [3, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 1, 0, 0, 0]
    );
}
