//! Encoding written elements as `ELST` records, starting from canonical
//! note and rest records PriMus Free saved.

use super::*;

/// PriMus's "GM-Standard" drum map, as its drum-pattern tutorials store
/// it in a drum staff's `DRUM` chunk: a header, the map's name, then for
/// each key from 27 to 87 its staff position (half-steps above the bottom
/// line), notehead and a flag, then the 16 keys PriMus offers first.
pub(crate) const GM_DRUM_MAP: [u8; 286] = [
    0x01, 0x00, 0x00, 0x00, 0xfd, 0xff, 0xff, 0xff, 0x0c, 0x00, 0x00, 0x00, 0x1b, 0x00, 0x00, 0x00,
    0x57, 0x00, 0x00, 0x00, 0x0b, 0x00, 0x00, 0x00, 0x47, 0x4d, 0x2d, 0x53, 0x74, 0x61, 0x6e, 0x64,
    0x61, 0x72, 0x64, 0x08, 0x00, 0x00, 0x00, 0xfd, 0x06, 0x00, 0xfe, 0x06, 0x00, 0x0a, 0x03, 0x01,
    0x0b, 0x03, 0x01, 0x04, 0x01, 0x00, 0xfd, 0x03, 0x00, 0xfd, 0x04, 0x00, 0xfd, 0x02, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x05, 0x01, 0x00, 0x05, 0x00, 0x00, 0x04, 0x06, 0x00, 0x05, 0x03,
    0x00, 0x02, 0x00, 0x00, 0x09, 0x04, 0x01, 0x03, 0x00, 0x00, 0x00, 0x04, 0x00, 0x04, 0x00, 0x00,
    0x09, 0x05, 0x01, 0x06, 0x00, 0x00, 0x07, 0x00, 0x00, 0x0c, 0x04, 0x00, 0x08, 0x00, 0x00, 0x0a,
    0x04, 0x01, 0x03, 0x04, 0x01, 0x0a, 0x05, 0x00, 0x04, 0x07, 0x00, 0x07, 0x04, 0x01, 0xfe, 0x02,
    0x00, 0x0b, 0x05, 0x00, 0xfe, 0x01, 0x00, 0x0b, 0x04, 0x01, 0x0c, 0x01, 0x00, 0x0b, 0x01, 0x00,
    0x0a, 0x06, 0x00, 0x0a, 0x01, 0x00, 0x09, 0x01, 0x00, 0x08, 0x03, 0x01, 0x07, 0x03, 0x01, 0x07,
    0x02, 0x01, 0x05, 0x02, 0x01, 0x05, 0x07, 0x00, 0x03, 0x07, 0x00, 0x0c, 0x06, 0x00, 0x0b, 0x06,
    0x00, 0x00, 0x07, 0x00, 0xfe, 0x07, 0x00, 0x07, 0x07, 0x01, 0x00, 0x03, 0x00, 0xff, 0x03, 0x00,
    0x06, 0x06, 0x00, 0x06, 0x07, 0x00, 0x09, 0x02, 0x01, 0x0a, 0x02, 0x01, 0x01, 0x06, 0x00, 0x03,
    0x02, 0x00, 0x00, 0xff, 0x00, 0x01, 0x03, 0x00, 0x09, 0x06, 0x00, 0x09, 0x07, 0x00, 0x21, 0x00,
    0x00, 0x00, 0x38, 0x00, 0x00, 0x00, 0x4d, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x24, 0x00,
    0x00, 0x00, 0x29, 0x00, 0x00, 0x00, 0x2b, 0x00, 0x00, 0x00, 0x2d, 0x00, 0x00, 0x00, 0x26, 0x00,
    0x00, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x30, 0x00, 0x00, 0x00, 0x32, 0x00, 0x00, 0x00, 0x2a, 0x00,
    0x00, 0x00, 0x33, 0x00, 0x00, 0x00, 0x3b, 0x00, 0x00, 0x00, 0x31, 0x00, 0x00, 0x00,
];

/// Where [`GM_DRUM_MAP`]'s per-key entries start, and its first key.
pub(super) const DRUM_MAP_ENTRIES: usize = 39;

pub(super) const DRUM_MAP_FIRST_KEY: u8 = 27;

pub(super) const DRUM_MAP_LAST_KEY: u8 = 87;

/// A drum sound's staff position in [`GM_DRUM_MAP`] (keys outside it on
/// the middle line).
pub(super) fn drum_position(key: u8) -> i8 {
    if !(DRUM_MAP_FIRST_KEY..=DRUM_MAP_LAST_KEY).contains(&key) {
        return 4;
    }
    GM_DRUM_MAP[DRUM_MAP_ENTRIES + 3 * usize::from(key - DRUM_MAP_FIRST_KEY)] as i8
}

/// A drum sound's notehead code in its tone entry (byte 5): the map's
/// notehead plus 4 (a cross is 4 in the map, stored 8), `0` for a normal
/// one — as the drum-pattern tutorials store their hi-hats.
pub(super) fn drum_notehead(key: u8) -> u8 {
    if !(DRUM_MAP_FIRST_KEY..=DRUM_MAP_LAST_KEY).contains(&key) {
        return 0;
    }
    match GM_DRUM_MAP[DRUM_MAP_ENTRIES + 3 * usize::from(key - DRUM_MAP_FIRST_KEY) + 1] {
        0 => 0,
        head => head + 4,
    }
}

/// Where a tone entry holds the notehead (see [`crate::notes::NoteHead`]).
pub(super) const NOTEHEAD: usize = 5;

/// The MIDI pitch `staff_step` + `alteration` spells, if it's in range.
pub(super) fn spelled_pitch(staff_step: u8, alteration: i8) -> Option<u8> {
    const NATURAL: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];
    let p = 12 * i16::from(staff_step / 7)
        + NATURAL[usize::from(staff_step % 7)]
        + i16::from(alteration);
    u8::try_from(p)
        .ok()
        .filter(|&p| p <= 127 && staff_step >= 7 && (-2..=2).contains(&alteration))
}

/// A single-tone note record from a freshly created PriMus Free document
/// (a quarter D5 at the start of measure 0).
pub(super) const CANONICAL_NOTE: [u8; 149] = [
    0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00, 0x00, 0x8c, 0x06, 0x00,
    0x00, 0x51, 0x02, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1,
    0xba, 0x00, 0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
    0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00,
    0x06, 0x2b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xff, 0xff, 0x00, 0x64, 0x4a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00,
];

/// A rest record from the same document (a quarter rest).
pub(super) const CANONICAL_REST: [u8; 112] = [
    0x28, 0x3b, 0xa3, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00, 0x00, 0x8c, 0x06, 0x00,
    0x00, 0x95, 0x02, 0x00, 0x00, 0xb1, 0x00, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0xc0, 0x03, 0x00,
    0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1,
    0xfa, 0x00, 0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
    0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub(super) const IDENTITY: std::ops::Range<usize> = 0..4;

pub(super) const ELEMENT_TYPE: usize = 4;

pub(super) const MEASURE_INDEX: std::ops::Range<usize> = 15..19;

pub(super) const DURATION: std::ops::Range<usize> = 41..45;

pub(super) const START_TICK: std::ops::Range<usize> = 45..49;

pub(super) const VALUE_CODE: usize = 49;

pub(super) const DOTS: usize = 50;

/// A tuplet note's `(in the time of, count)`, `(1, 1)` otherwise; this is
/// what makes PriMus draw the tuplet bracket.
pub(super) const TUPLET: usize = 51;

pub(super) const STAFF_POSITION: usize = 112;

pub(super) const STAFF_STEP: usize = 113;

pub(super) const ALTERATION: usize = 114;

/// The drawn accidental's code ([`crate::Accidental::code`]), and its
/// horizontal offset from the notehead (`i16`; each sign has its own in
/// every real file: natural `-199`, sharp `-250`, flat `-227`).
pub(super) const ACCIDENTAL: usize = 115;

pub(super) const ACCIDENTAL_X: std::ops::Range<usize> = 121..123;

pub(super) const PITCH: usize = 133;

/// Two bytes past the pitch: `1` marks a tie to the next note.
pub(super) const TIE_MARKER: usize = 135;

/// Where the tone data starts: the tone-count triple (`[count, count,
/// flags]`), then one entry per tone — [`TONE_LEN`] bytes, the first
/// [`TONE_ENTRY_LEN`] of them the tone itself — then [`TAIL_LEN`] bytes.
pub(super) const TONES: usize = 109;

pub(super) const TONE_LEN: usize = 23;

pub(super) const TONE_ENTRY_LEN: usize = 22;

pub(super) const TAIL_LEN: usize = 15;

/// A drum event's record: `rec` (a note record with its fields set) with
/// one tone per sound, as the drum staves of PriMus's drum-pattern
/// tutorials store them: its staff-step byte `0x80 | key`, its staff
/// position the key's in [`GM_DRUM_MAP`] (the staff's drum map).
pub(super) fn encode_drums(mut rec: Vec<u8>, sounds: &[u8]) -> Option<Vec<u8>> {
    if sounds.is_empty() || sounds.len() > 16 || sounds.iter().any(|&k| k > 127) {
        return None;
    }
    let mut sorted = sounds.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    rec[ELEMENT_TYPE] = 0;
    let tail = CANONICAL_NOTE[TONES + 3 + TONE_ENTRY_LEN..].to_vec();
    let template = &CANONICAL_NOTE[STAFF_POSITION..STAFF_POSITION + TONE_ENTRY_LEN];
    rec.truncate(TONES);
    let n = sorted.len() as u8;
    rec.extend_from_slice(&[n, n, 0]);
    for (i, key) in sorted.into_iter().enumerate() {
        if i > 0 {
            rec.push(0);
        }
        let mut entry = template.to_vec();
        entry[0] = drum_position(key) as u8;
        entry[NOTEHEAD] = drum_notehead(key);
        entry[STAFF_STEP - STAFF_POSITION] = crate::notes::PERCUSSION_TONE_FLAG | key;
        entry[ALTERATION - STAFF_POSITION] = 0;
        entry[PITCH - STAFF_POSITION] = key;
        rec.extend_from_slice(&entry);
    }
    rec.extend_from_slice(&tail);
    Some(rec)
}

/// The record for one element, with `identity`, in measure `measure` at
/// measure-relative tick `start` (negative, wrapped, for a grace note
/// before a measure's first note), its tones (in [`Element::tones`] order)
/// drawn with `accidentals`. `None` for an out-of-range value or pitch.
pub(crate) fn encode_element(
    element: &Element,
    identity: u32,
    measure: u32,
    start: u32,
    accidentals: &[Option<crate::Accidental>],
) -> Option<Vec<u8>> {
    let value = element.value();
    let mut rec = match element {
        Element::Rest(_) | Element::RestWith(_) => CANONICAL_REST.to_vec(),
        _ => CANONICAL_NOTE.to_vec(),
    };
    rec[IDENTITY].copy_from_slice(&identity.to_le_bytes());
    rec[MEASURE_INDEX].copy_from_slice(&measure.to_le_bytes());
    let duration = match element {
        Element::Grace(_) => value.ticks()?,
        _ => element.ticks()?,
    };
    rec[DURATION].copy_from_slice(&duration.to_le_bytes());
    rec[START_TICK].copy_from_slice(&start.to_le_bytes());
    rec[VALUE_CODE] = value.code;
    rec[DOTS] = value.dots;
    let (in_time_of, count) = value.tuplet.unwrap_or((1, 1));
    rec[TUPLET] = in_time_of;
    rec[TUPLET + 1] = count;
    if let Element::Drums(d) = element {
        return encode_drums(rec, &d.sounds);
    }
    let tones = element.tones();
    if tones.is_empty() {
        return matches!(element, Element::Rest(_) | Element::RestWith(_)).then_some(rec);
    }
    rec[ELEMENT_TYPE] = 0;
    if let Element::Grace(g) = element {
        // Grace-note kind, style (slashed or not) and stem up.
        rec[crate::notes::NOTE_KIND_FROM_ID] = crate::notes::NOTE_KIND_GRACE;
        rec[crate::notes::GRACE_STYLE_FROM_ID] = 1 | if g.slashed {
            crate::notes::GRACE_SLASHED
        } else {
            0
        };
        rec[crate::notes::GRACE_STYLE_FROM_ID + 1] = 2;
        rec[crate::notes::STEM_UP_FROM_ID..crate::notes::STEM_UP_FROM_ID + 4]
            .copy_from_slice(&crate::markers::SET);
    }
    let n = u8::try_from(tones.len()).ok()?;
    let tail = CANONICAL_NOTE[TONES + 3 + TONE_ENTRY_LEN..].to_vec();
    let entry_template = &CANONICAL_NOTE[STAFF_POSITION..STAFF_POSITION + TONE_ENTRY_LEN];
    let offsets = accidental_offsets(&tones, accidentals);
    rec.truncate(TONES);
    rec.extend_from_slice(&[n, n, 0]);
    for (i, tone) in tones.iter().enumerate() {
        if i > 0 {
            rec.push(0);
        }
        if tone.bracketed_head {
            // The tone's flags byte: the triple's last for the first tone.
            *rec.last_mut()? |= crate::notes::TONE_BRACKETED;
        }
        let mut entry = entry_template.to_vec();
        entry[STAFF_STEP - STAFF_POSITION] = tone.staff_step;
        entry[ALTERATION - STAFF_POSITION] = tone.alteration as u8;
        entry[PITCH - STAFF_POSITION] = tone.midi_pitch()?;
        entry[NOTEHEAD] = tone.notehead.code();
        if let Some(t) = tone.tab {
            // As a tablature staff's notes are stored: the tab line (twice
            // the string) for staff position and step, the string and fret
            // in place of the `FF FF` lead.
            entry[0] = 2 * t.string;
            entry[STAFF_STEP - STAFF_POSITION] = 2 * t.string;
            entry[ALTERATION - STAFF_POSITION] = 0;
            entry[PITCH - STAFF_POSITION - 4] = t.string;
            entry[PITCH - STAFF_POSITION - 3] = t.fret;
        }
        if let Some(a) = accidentals.get(i).copied().flatten() {
            entry[ACCIDENTAL - STAFF_POSITION] = a.code();
            entry[ACCIDENTAL_X.start - STAFF_POSITION..ACCIDENTAL_X.end - STAFF_POSITION]
                .copy_from_slice(&offsets[i].to_le_bytes());
        }
        rec.extend_from_slice(&entry);
    }
    rec.extend_from_slice(&tail);
    if let [tone] = tones[..] {
        rec[TIE_MARKER] = u8::from(tone.tie_to_next);
    }
    if let Some(t) = element.tremolo() {
        if !(1..=5).contains(&t.strokes) {
            return None;
        }
        // Counted back from the tone-count triple: the tremolo flag, the
        // notes' tuplet, strokes and kind.
        rec[TONES - 9] |= 0x04;
        rec[TONES - 7] = in_time_of;
        rec[TONES - 6] = count;
        rec[TONES - 5] = t.strokes;
        rec[TONES - 4] = if t.alternating { 2 } else { 1 };
    }
    if let Some(d) = element.display() {
        use crate::notes as n;
        rec[n::DISPLAY_FLAGS_FROM_ID] = [
            (d.stemless, n::DISPLAY_STEMLESS),
            (d.hidden_heads, n::DISPLAY_HIDDEN_HEADS),
            (d.hidden_ledger_lines, n::DISPLAY_HIDDEN_LEDGER_LINES),
            (d.invisible, n::DISPLAY_INVISIBLE),
        ]
        .into_iter()
        .filter(|&(on, _)| on)
        .fold(0, |flags, (_, bit)| flags | bit);
        if d.cue {
            rec[n::NOTE_KIND_FROM_ID] = n::NOTE_KIND_CUE;
        }
        rec[n::X_SHIFT_FROM_ID..n::X_SHIFT_FROM_ID + 2].copy_from_slice(&d.x_shift.to_le_bytes());
        rec[n::COLOR_FROM_ID..n::COLOR_FROM_ID + 3].copy_from_slice(&d.color);
        rec[n::STEM_LENGTH_FROM_ID..n::STEM_LENGTH_FROM_ID + 2]
            .copy_from_slice(&d.stem_length.to_le_bytes());
        if d.beam_below {
            rec[n::BEAM_SIDE_FROM_ID] = n::BEAM_BELOW;
        }
        rec[n::BEAM_MARK_FROM_ID] = match d.beam {
            None => 0,
            Some(n::BeamMark::Start) => 1,
            Some(n::BeamMark::End) => 2,
            Some(n::BeamMark::Unbeamed) => 3,
        };
        if let Some(last) = rec.last_mut() {
            *last = u8::from(d.cluster);
        }
        if let Some(a) = d.arpeggio {
            let end = rec.len();
            rec[end - n::ARPEGGIO_FROM_END] = 1;
            rec[end - n::ARPEGGIO_ARROW_FROM_END] = match a {
                n::Arpeggio::Plain => 0,
                n::Arpeggio::Up => 1,
                n::Arpeggio::Down => 0xff,
            };
        }
    }
    debug_assert_eq!(rec.len(), TONES + 3 + tones.len() * TONE_LEN - 1 + TAIL_LEN);
    Some(rec)
}

/// Each tone's accidental offset from the notehead. PriMus draws them
/// where they're stored, so a chord's are stacked the usual way: the top
/// one nearest the notes, and each lower one a column further left while
/// it's within a sixth of one already placed in that column. (A single
/// sign's offset is the same in every real file: natural `-199`, sharp
/// `-250`, flat `-227`.)
pub(super) fn accidental_offsets(
    tones: &[Tone],
    accidentals: &[Option<crate::Accidental>],
) -> Vec<i16> {
    const COLUMN: i16 = 220;
    let base = |a: crate::Accidental| match a {
        crate::Accidental::Natural => -199,
        crate::Accidental::Flat | crate::Accidental::DoubleFlat => -227,
        _ => -250,
    };
    let mut offsets = vec![0; tones.len()];
    let mut columns: Vec<Vec<u8>> = Vec::new();
    for i in (0..tones.len()).rev() {
        let Some(a) = accidentals.get(i).copied().flatten() else {
            continue;
        };
        let step = tones[i].staff_step;
        let column = columns
            .iter()
            .position(|c| c.iter().all(|&s| s.abs_diff(step) > 5))
            .unwrap_or(columns.len());
        if column == columns.len() {
            columns.push(Vec::new());
        }
        columns[column].push(step);
        offsets[i] = base(a) - COLUMN * column as i16;
    }
    offsets
}

/// The alteration key signature `key` (signed fifths) gives staff step
/// `step`'s letter.
pub(crate) fn key_alteration(key: i8, step: u8) -> i8 {
    const SHARPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6]; // F C G D A E B
    let letter = step % 7;
    let n = usize::from(key.unsigned_abs()).min(7);
    if key > 0 && SHARPS[..n].contains(&letter) {
        1
    } else if key < 0 && SHARPS[7 - n..].contains(&letter) {
        -1
    } else {
        0
    }
}
