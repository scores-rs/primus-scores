//! Free texts in measures, rehearsal marks and the text objects they are
//! stored as.
//!
//! # Text objects
//!
//! Texts sit in the measure tables' object lists: a `VOBJ` record's for
//! texts above the score, a `TUNE` measure unit's for texts with that
//! staff. A text object is 75 bytes plus 3 per character:
//!
//! | Offset | Field |
//! |---|---|
//! | +0 | `u32` `3` |
//! | +4 | position, two `i32`s: x right of the measure's start, y below the staff's top line (negative is above) |
//! | +12 | `u16` paragraph style (`15` "Ausdruck" for free texts in the templates) |
//! | +14 | layout, not decoded |
//! | +57 | `u32` text length, the Windows-1252 text, the length again, two bytes per character, 10 bytes of layout |
//!
//! The paragraph style tells the kinds apart: `27` ("Studierzeichen",
//! framed and smaller) is a rehearsal mark's letter, `19`
//! ("Metronomangabe") a metronome mark ([`TempoMark`]), anything else a
//! free text ([`MeasureText`]). New texts are written from entries PriMus
//! saved, with only the text and position changed (PriMus lays them out
//! at their own lengths); other objects in a list are kept.
//!
//! # Rehearsal marks
//!
//! A rehearsal mark ([`RehearsalMark`]) is two things: the number in its
//! measure record's lists (`1`, `2`, … in measure order) and its letter,
//! a text object in style `27` above the score. PriMus stores only the
//! text, without a number, when that style is picked for a free text. A
//! number without its text crashes PriMus Free. A text entry taken from
//! another document can name a style size the template lacks (PriMus then
//! reports a "Scale-Index" error and rejects the file), so letters are
//! written from an entry PriMus saved in the template.
//!
//! Read and written by [`crate::PriDocument::measure_texts`],
//! [`crate::PriDocument::set_measure_texts`] and
//! [`crate::PriDocument::set_rehearsal_marks`].

use super::*;

/// Where a `TUNE` measure unit's object list sits (a `u32` count, then
/// the objects), in the current layout.
pub(super) const TUNE_TEXTS: usize = 25;

/// A text entry's length without its text (which it holds once, then as
/// two bytes per character).
pub(super) const TEXT_ENTRY_BASE_LEN: usize = 75;

/// Where a text entry holds its position (`i32`s) and its text's length.
pub(super) const TEXT_POSITION: usize = 4;

pub(super) const TEXT_LEN: usize = 57;

pub(super) const MAX_TEXTS: usize = 64;

pub(super) const MAX_TEXT_LEN: usize = 255;

/// Record or unit `base`, whose object list is at `base_at`, with that
/// list taken from `texts` (another record or unit of the same layout,
/// with its list's offset), or emptied.
pub(super) fn with_texts_of(
    base: &[u8],
    base_at: usize,
    texts: Option<(&[u8], usize)>,
) -> Option<Vec<u8>> {
    let len = text_list_len(base, base_at, Layout::Current)?;
    let mut out = base[..base_at].to_vec();
    match texts {
        Some((t, at)) => out.extend_from_slice(&t[at..at + text_list_len(t, at, Layout::Current)?]),
        None => out.extend_from_slice(&[0; 4]),
    }
    out.extend_from_slice(&base[base_at + len..]);
    Some(out)
}

/// A free text in a measure ("dolce", "rit.", "a tempo"): above the whole
/// score (`staff` `None`, stored with the measure in `VOBJ`) or with one
/// staff (`Some(index)`, in its `TUNE` table), `x` to the right of the
/// measure's start and `y` below the staff's top line (negative is above),
/// in PriMus's layout units (just above a staff `y` is about `-1100` to
/// `-1500`, just below it `400` to `650`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasureText {
    pub measure: usize,
    pub staff: Option<usize>,
    pub text: String,
    pub x: i32,
    pub y: i32,
}

impl MeasureText {
    /// A text above the score at the start of `measure` — where PriMus
    /// puts one clicked just above the top staff.
    pub fn above(measure: usize, text: impl Into<String>) -> MeasureText {
        MeasureText {
            measure,
            staff: None,
            text: text.into(),
            x: 200,
            y: -1100,
        }
    }

    /// A text below staff `staff` at the start of `measure`.
    pub fn below(measure: usize, staff: usize, text: impl Into<String>) -> MeasureText {
        MeasureText {
            measure,
            staff: Some(staff),
            text: text.into(),
            x: 200,
            y: 500,
        }
    }
}

/// A text entry as PriMus saved one ("rit." in the "Ausdruck" style),
/// before its text, and after it.
pub(super) const TEXT_ENTRY_HEAD: [u8; TEXT_LEN] = [
    0x03, 0x00, 0x00, 0x00, 0x6f, 0x01, 0x00, 0x00, 0x8c, 0x02, 0x00, 0x00, 0x0f, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x64, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1,
    0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa,
    0xff, 0xcc, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub(super) const TEXT_ENTRY_TAIL: [u8; 10] =
    [0x00, 0x00, 0x00, 0x00, 0x60, 0x00, 0x60, 0x00, 0x02, 0x00];

/// The two bytes stored per character.
pub(super) const TEXT_CHAR: [u8; 2] = [0x0c, 0x02];

/// A rehearsal mark's letter as PriMus saved one in the templates' style
/// sheet: a text in [`REHEARSAL_STYLE`], before its text, and after it.
pub(super) const REHEARSAL_ENTRY_HEAD: [u8; TEXT_LEN] = [
    0x03, 0x00, 0x00, 0x00, 0x13, 0x02, 0x00, 0x00, 0xf7, 0xfa, 0xff, 0xff, 0x1b, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x01, 0x64, 0x00, 0x01, 0x04, 0x78, 0x00, 0x0a, 0x00, 0x04, 0xd2, 0xba, 0xd1,
    0xba, 0x14, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa,
    0xff, 0xeb, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub(super) const REHEARSAL_ENTRY_TAIL: [u8; 10] =
    [0x00, 0x00, 0x00, 0x00, 0x7b, 0x00, 0x7b, 0x00, 0x02, 0x00];

pub(super) const REHEARSAL_CHAR: [u8; 2] = [0x10, 0x01];

/// A metronome mark ("♩ = 60") as PriMus saved one, in
/// [`METRONOME_STYLE`]: before its text, and after it; its note glyph's
/// two per-character bytes, and the others'.
pub(super) const METRONOME_ENTRY_HEAD: [u8; TEXT_LEN] = [
    0x03, 0x00, 0x00, 0x00, 0xd5, 0x03, 0x00, 0x00, 0xf7, 0xfa, 0xff, 0xff, 0x13, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x64, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1,
    0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa,
    0xff, 0x74, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub(super) const METRONOME_ENTRY_TAIL: [u8; 10] =
    [0x00, 0x00, 0x00, 0x00, 0xc4, 0x00, 0xc4, 0x00, 0x02, 0x00];

pub(super) const METRONOME_GLYPH_CHAR: [u8; 2] = [0x00, 0x20];

pub(super) const METRONOME_CHAR: [u8; 2] = [0x00, 0x00];

/// Where a text entry holds its paragraph style, and the style of a
/// rehearsal mark's letter.
pub(super) const TEXT_STYLE: usize = 12;

pub(super) const REHEARSAL_STYLE: u16 = 27;

/// What a text object is, by its paragraph style: a free text, a
/// rehearsal mark's letter or a metronome mark — each read and written by
/// its own methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextClass {
    Plain,
    Rehearsal,
    Metronome,
}

/// The class of the text object at `e`.
pub(super) fn text_class(body: &[u8], e: usize) -> TextClass {
    match u16_at(body, e + TEXT_STYLE) {
        Some(REHEARSAL_STYLE) => TextClass::Rehearsal,
        Some(METRONOME_STYLE) => TextClass::Metronome,
        _ => TextClass::Plain,
    }
}

/// The texts of the list at `at` — only those of `class`, if given — as
/// `(text, x, y)`.
pub(super) fn decode_text_list(
    body: &[u8],
    at: usize,
    layout: Layout,
    class: Option<TextClass>,
) -> Vec<(String, i32, i32)> {
    measure_objects(body, at, layout)
        .unwrap_or_default()
        .into_iter()
        .filter(|&(e, kind, _)| {
            kind == OBJECT_TEXT && class.is_none_or(|c| text_class(body, e) == c)
        })
        .map(|(e, _, _)| {
            let i = |o: usize| i32::from_le_bytes(body[e + o..e + o + 4].try_into().unwrap());
            let len = i(TEXT_LEN) as usize;
            let (text, _, _) =
                encoding_rs::WINDOWS_1252.decode(&body[e + TEXT_LEN + 4..e + TEXT_LEN + 4 + len]);
            (text.into_owned(), i(TEXT_POSITION), i(TEXT_POSITION + 4))
        })
        .collect()
}

/// A text to encode: its text, position and class.
pub(super) type TextEntry<'a> = (&'a str, i32, i32, TextClass);

/// An object list holding `others` (whole objects kept from the list it
/// replaces) and then `texts`; `None` if a text isn't representable
/// (Windows-1252, at most 255 bytes) or there are too many.
pub(super) fn encode_text_list(others: &[&[u8]], texts: &[TextEntry]) -> Option<Vec<u8>> {
    if others.len() + texts.len() > MAX_TEXTS {
        return None;
    }
    let mut out = ((others.len() + texts.len()) as u32).to_le_bytes().to_vec();
    for o in others {
        out.extend_from_slice(o);
    }
    for &(text, x, y, class) in texts {
        let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(text);
        if unmappable || bytes.len() > MAX_TEXT_LEN {
            return None;
        }
        let (mut head, char, tail) = match class {
            TextClass::Rehearsal => (REHEARSAL_ENTRY_HEAD, REHEARSAL_CHAR, REHEARSAL_ENTRY_TAIL),
            TextClass::Metronome => (METRONOME_ENTRY_HEAD, METRONOME_CHAR, METRONOME_ENTRY_TAIL),
            TextClass::Plain => (TEXT_ENTRY_HEAD, TEXT_CHAR, TEXT_ENTRY_TAIL),
        };
        head[TEXT_POSITION..TEXT_POSITION + 4].copy_from_slice(&x.to_le_bytes());
        head[TEXT_POSITION + 4..TEXT_POSITION + 8].copy_from_slice(&y.to_le_bytes());
        out.extend_from_slice(&head);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&bytes);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        for k in 0..bytes.len() {
            // A metronome mark's note glyph has its own pair.
            if class == TextClass::Metronome && k == 0 {
                out.extend_from_slice(&METRONOME_GLYPH_CHAR);
            } else {
                out.extend_from_slice(&char);
            }
        }
        out.extend_from_slice(&tail);
    }
    Some(out)
}

/// The texts above the score, from a `VOBJ` body: `(measure, text, x, y)`.
pub(crate) fn vobj_texts(body: &[u8]) -> Option<Vec<(usize, String, i32, i32)>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    Some(
        records[..records.len() - 1]
            .iter()
            .enumerate()
            .flat_map(|(k, r)| {
                decode_text_list(body, r.objects, layout, Some(TextClass::Plain))
                    .into_iter()
                    .map(move |(t, x, y)| (k, t, x, y))
            })
            .collect(),
    )
}

/// A staff's texts, from its `TUNE` body (with `measures` measures).
pub(crate) fn tune_texts(body: &[u8], measures: usize) -> Option<Vec<(usize, String, i32, i32)>> {
    let (units, layout) = tune_units(body, measures)?;
    Some(
        (0..measures)
            .flat_map(|k| {
                decode_text_list(body, units[k + 1] + layout.unit(TUNE_TEXTS), layout, None)
                    .into_iter()
                    .map(move |(t, x, y)| (k, t, x, y))
            })
            .collect(),
    )
}

/// `body` (a record table's chunk) with the text list at each of
/// `lists` — `(offset of the list, texts for it)`, in order — replaced.
pub(super) fn replace_text_lists(
    body: &[u8],
    lists: &[(usize, Vec<TextEntry>)],
    class: TextClass,
) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(body.len());
    let mut from = 0;
    for (at, texts) in lists {
        out.extend_from_slice(&body[from..*at]);
        // Other objects (symbols placed in the measure, and the texts of
        // the other kind) are kept.
        let objects = measure_objects(body, *at, Layout::Current)?;
        let others: Vec<&[u8]> = objects
            .iter()
            .filter(|&&(e, kind, _)| kind != OBJECT_TEXT || text_class(body, e) != class)
            .map(|&(e, _, len)| &body[e..e + len])
            .collect();
        out.extend_from_slice(&encode_text_list(&others, texts)?);
        from = at + text_list_len(body, *at, Layout::Current)?;
    }
    out.extend_from_slice(&body[from..]);
    Some(out)
}

/// A `VOBJ` body with its texts above the score replaced by `texts` (those
/// with `staff` `None`); `None` if the table isn't readable, a measure is
/// past the end, or a text isn't representable.
pub(crate) fn with_vobj_texts(body: &[u8], texts: &[MeasureText]) -> Option<Vec<u8>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    if layout != Layout::Current {
        return None;
    }
    let n = records.len() - 1;
    let mine: Vec<&MeasureText> = texts.iter().filter(|t| t.staff.is_none()).collect();
    if mine.iter().any(|t| t.measure >= n) {
        return None;
    }
    let lists: Vec<(usize, Vec<TextEntry>)> = (0..n)
        .map(|k| {
            (
                records[k].objects,
                mine.iter()
                    .filter(|t| t.measure == k)
                    .map(|t| (t.text.as_str(), t.x, t.y, TextClass::Plain))
                    .collect(),
            )
        })
        .collect();
    replace_text_lists(body, &lists, TextClass::Plain)
}

/// A rehearsal mark ("A", "B", … in a box above the score) at the start
/// of `measure`: a number in the measure's record and its letter as a
/// text in the rehearsal-mark style (both are needed). `x` and `y` place
/// the letter as a [`MeasureText`]'s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RehearsalMark {
    pub measure: usize,
    pub label: String,
    pub x: i32,
    pub y: i32,
}

impl RehearsalMark {
    /// A mark labelled `label` at `measure`, where real files place one.
    pub fn new(measure: usize, label: impl Into<String>) -> RehearsalMark {
        RehearsalMark {
            measure,
            label: label.into(),
            x: -53,
            y: -1191,
        }
    }
}

/// The rehearsal marks of a `VOBJ` body: every letter above the score in
/// the rehearsal-mark style (with or without a number), and every measure
/// numbered as having a mark but without its letter (with an empty label).
pub(crate) fn vobj_rehearsal_marks(body: &[u8]) -> Option<Vec<RehearsalMark>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    let lists = vobj_lists(body)?;
    let mut marks = Vec::new();
    for (k, l) in lists.iter().enumerate() {
        let texts = decode_text_list(body, records[k].objects, layout, Some(TextClass::Rehearsal));
        if texts.is_empty() && l.rehearsal != 0 {
            marks.push(RehearsalMark::new(k, ""));
        }
        marks.extend(texts.into_iter().map(|(label, x, y)| RehearsalMark {
            measure: k,
            label,
            x,
            y,
        }));
    }
    Some(marks)
}

/// A `VOBJ` body with its rehearsal marks replaced by `marks` (at most
/// one per measure), numbered 1, 2, … in measure order as PriMus does;
/// `None` if the table isn't in the current layout, a measure is past the
/// end or has two marks, or a label isn't representable.
pub(crate) fn with_rehearsal_marks(body: &[u8], marks: &[RehearsalMark]) -> Option<Vec<u8>> {
    let VobjTable { records, .. } = vobj_records(body)?;
    let n = records.len() - 1;
    let mut measures: Vec<usize> = marks.iter().map(|m| m.measure).collect();
    measures.sort_unstable();
    if measures.windows(2).any(|w| w[0] == w[1]) || measures.last().is_some_and(|&m| m >= n) {
        return None;
    }
    let body = with_lists(body, |k, lists| {
        lists.rehearsal = measures
            .iter()
            .position(|&m| m == k)
            .map_or(0, |i| i as u16 + 1);
        lists.rehearsal_tail = [0; 4];
    })?;
    // The lists changed length: find the object lists again.
    let VobjTable { records, .. } = vobj_records(&body)?;
    let lists: Vec<(usize, Vec<TextEntry>)> = (0..n)
        .map(|k| {
            (
                records[k].objects,
                marks
                    .iter()
                    .filter(|m| m.measure == k)
                    .map(|m| (m.label.as_str(), m.x, m.y, TextClass::Rehearsal))
                    .collect(),
            )
        })
        .collect();
    replace_text_lists(&body, &lists, TextClass::Rehearsal)
}

/// Staff `staff`'s `TUNE` body with its texts replaced by `texts` (those
/// with that staff).
pub(crate) fn with_tune_texts(
    body: &[u8],
    measures: usize,
    staff: usize,
    texts: &[MeasureText],
) -> Option<Vec<u8>> {
    let (units, layout) = tune_units(body, measures)?;
    let mine: Vec<&MeasureText> = texts.iter().filter(|t| t.staff == Some(staff)).collect();
    if layout != Layout::Current {
        return None;
    }
    if mine.iter().any(|t| t.measure >= measures) {
        return None;
    }
    let lists: Vec<(usize, Vec<TextEntry>)> = (0..measures)
        .map(|k| {
            (
                units[k + 1] + TUNE_TEXTS,
                mine.iter()
                    .filter(|t| t.measure == k)
                    .map(|t| (t.text.as_str(), t.x, t.y, TextClass::Plain))
                    .collect(),
            )
        })
        .collect();
    replace_text_lists(body, &lists, TextClass::Plain)
}
