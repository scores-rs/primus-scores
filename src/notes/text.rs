//! Lyrics, verse labels and texts attached to notes.
//!
//! # Text block (lyrics)
//!
//! Right after a record's annotation string. Header: a line count, a flag
//! word (`b2 fa b1 fa` when the lines carry verse labels, else `d2 ba d1
//! ba`), a 4-byte value (usually 0), and in newer files one more flag word.
//! Then per line, from its start:
//!
//! | offset | meaning |
//! |---|---|
//! | 0 | text length `n` (`u32`) |
//! | 4 | text (Windows-1252) |
//! | 4 + n | `ff ff 00 00` |
//! | 8 + n | position (two `i16`s) |
//! | 14 + n | connector ([`LyricConnector`]): `0` word ends, `1` hyphen, `2` extender |
//! | 15 + n | flag word: set on a hyphen |
//! | 19 + n | flag word: set on an extender |
//! | 24 + n | `n` again (`u32`) |
//! | 28 + n | 2 bytes per character (widths PriMus recomputes) |
//!
//! Lines are verses, in order. A held syllable and the empty syllables
//! under the notes it is held over carry the extender. In a labelled block
//! the lines come in pairs: a verse's syllable, then that verse's label
//! ("1.", "2.", "1.-3.", "Vorsänger:"; empty for a verse without one), in
//! the same layout; [`decode_lyrics`] returns the syllables only (so a
//! line's index stays its verse) and [`decode_verse_labels`] the labels.
//! A line's two length fields must agree for a block to be trusted.
//!
//! # Note texts
//!
//! Any other text attached to a note ("espressivo", "pizz", a worksheet's
//! note names) is a symbol-list entry of class `3`, laid out from +3 like
//! a measure text ([`crate::measures::MeasureText`]): position (two
//! `i32`s) at +7, paragraph style (`u16`) at +15, then from +60 the text's
//! length, the text, the length again and 2 bytes per character — 77 bytes
//! plus 3 per character. The `u16` after the style is its size variant
//! (PriMus rejects one the style doesn't have). PriMus Free itself stores
//! a free text placed under a note as a measure text instead.

use super::*;

pub(super) const NOTE_TEXT_POSITION: usize = 4;

pub(super) const NOTE_TEXT_STYLE: usize = 12;

pub(super) const NOTE_TEXT_LEN: usize = 57;

/// A text entry's length without its text (it holds the text once, then
/// 2 bytes per character).
pub(super) const NOTE_TEXT_ENTRY_BASE_LEN: usize = 77;

pub(super) const MAX_NOTE_TEXT: usize = 255;

/// Most text lines seen on one note is 8 (4 verses with labels); allow a
/// little more.
pub(super) const MAX_TEXT_LINES: u8 = 16;

/// Generous bound on one line's length.
pub(super) const MAX_LYRIC_LEN: usize = 64;

/// One text line's byte layout within its record.
#[derive(Clone)]
pub(super) struct TextLineSpan {
    /// The whole line: from its length field to its last per-character byte.
    pub(super) bytes: std::ops::Range<usize>,
    pub(super) text: std::ops::Range<usize>,
    pub(super) connector: u8,
}

/// A text block's layout: whether it has the newer files' extra marker,
/// its lines, and where it ends (where the symbol count follows).
pub(super) struct TextBlock {
    pub(super) newer: bool,
    /// Each syllable line is followed by its verse's label ("1.", "Chor:").
    pub(super) labelled: bool,
    pub(super) lines: Vec<TextLineSpan>,
    pub(super) end: usize,
}

/// Offsets from a text line's tail (right after its text) to its fields.
pub(super) const TEXT_LINE_CONNECTOR_OFFSET: usize = 10;

pub(super) const TEXT_LINE_SECOND_LEN_OFFSET: usize = 20;

pub(super) const TEXT_LINE_FIXED_TAIL: usize = 24;

/// Parses the text block at `at`; `None` unless its whole layout checks
/// out.
pub(super) fn text_block_lines(payload: &[u8], at: usize) -> Option<TextBlock> {
    let lines = *payload.get(at)?;
    if !(1..=MAX_TEXT_LINES).contains(&lines) || !markers::is_marker(payload.get(at + 1..at + 5)?) {
        return None;
    }
    // A 4-byte value (usually 0), then — in newer files only — one more
    // marker.
    let mut pos = at + 9;
    let newer = markers::is_marker(payload.get(pos..pos + 4)?);
    if newer {
        pos += 4;
    }
    let mut spans = Vec::with_capacity(usize::from(lines));
    for _ in 0..lines {
        let len = read_u32_at(payload, pos)? as usize;
        if len > MAX_LYRIC_LEN {
            return None;
        }
        payload.get(pos + 4..pos + 4 + len)?;
        let tail = pos + 4 + len;
        // `ff ff 00 00`, a position (two i16s), 2 bytes, the connector,
        // two markers, one byte, the length again, then two bytes per
        // character.
        if payload.get(tail..tail + 4)? != [0xff, 0xff, 0, 0]
            || read_u32_at(payload, tail + TEXT_LINE_SECOND_LEN_OFFSET)? as usize != len
        {
            return None;
        }
        let end = tail + TEXT_LINE_FIXED_TAIL + 2 * len;
        payload.get(..end)?;
        spans.push(TextLineSpan {
            bytes: pos..end,
            text: pos + 4..tail,
            connector: payload[tail + TEXT_LINE_CONNECTOR_OFFSET],
        });
        pos = end;
    }
    Some(TextBlock {
        newer,
        labelled: payload[at + 1..at + 5] == markers::SET,
        lines: spans,
        end: pos,
    })
}

/// The back-offset shift for a pitch-signature note, from its own record:
/// the record whose sentinel sits where, with its extras (annotation,
/// texts, symbols — see [`record_extras`]) accounted for, its pitch byte
/// lands exactly at `pitch_pos`.
pub(super) fn lyric_shift(payload: &[u8], pitch_pos: usize) -> Option<usize> {
    let base = pitch_pos.checked_sub(SIGNATURE_FROM_Q + 4 + 8)?;
    (0..=MAX_EXTRAS_SHIFT).find_map(|shift| {
        let s = base.checked_sub(shift)?;
        (s >= SENTINEL_OFFSET
            && is_sentinel(payload, s)
            && record_extras(payload, s).is_some_and(|e| e.q == Some(s + 8 + shift)))
        .then_some(shift)
    })
}

/// A text attached to a note or rest — a note name in a theory worksheet,
/// a step numeral, "pizz" — as opposed to its lyrics: the same object as a
/// free text in a measure ([`crate::measures::MeasureText`]), in one of the
/// document's paragraph styles (see
/// [`crate::PriDocument::style_english_name`]), placed relative to the note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteText {
    pub text: String,
    /// The paragraph style's index (`32` "Notename", `21` "Voice", …).
    pub style: u16,
    pub x: i32,
    pub y: i32,
}

impl NoteText {
    /// `text` above its note's staff, in the document's paragraph style
    /// `15` ("Expression" in PriMus's templates). `x` counts from the note,
    /// `y` from the staff (as a measure text's, whatever the note's pitch:
    /// `-1100` just above the staff).
    pub fn above(text: impl Into<String>) -> NoteText {
        NoteText {
            text: text.into(),
            style: 15,
            x: 0,
            y: -1100,
        }
    }

    /// `text` below its note's staff, clear of a note on its first ledger
    /// line (see [`NoteText::above`]).
    pub fn below(text: impl Into<String>) -> NoteText {
        NoteText {
            text: text.into(),
            style: 15,
            x: 0,
            y: 700,
        }
    }
}

/// A note text entry's head, copied from one PriMus saved ("verm." in a
/// scale chart among its examples; another file's "pizz" entry made PriMus
/// Free reject the file): three bytes, then the text object up to the
/// text's length. Style and position are patched in by
/// [`note_text_entry_bytes`]; the style's size variant is `0`, which every
/// style has.
pub(super) const NOTE_TEXT_HEAD: [u8; 60] = [
    0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x94, 0x00, 0x00, 0x00, 0x07, 0x07, 0x00, 0x00, 0x0f,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x64, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xf0, 0xfa, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xd2,
    0xba, 0xd1, 0xba, 0xff, 0x26, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// The two bytes stored per character (a character width PriMus
/// recomputes), and the entry's last bytes.
pub(super) const NOTE_TEXT_CHAR: [u8; 2] = [0x0a, 0x00];

pub(super) const NOTE_TEXT_TAIL: [u8; 9] = [0; 9];

/// Longest note text written, in Windows-1252 bytes.
pub(super) const MAX_NOTE_TEXT_LEN: usize = 255;

/// A note text's symbol-list entry; `None` if its text isn't
/// Windows-1252 or too long.
pub(super) fn note_text_entry_bytes(t: &NoteText) -> Option<Vec<u8>> {
    let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(&t.text);
    if unmappable || bytes.is_empty() || bytes.len() > MAX_NOTE_TEXT_LEN {
        return None;
    }
    let mut e = NOTE_TEXT_HEAD.to_vec();
    let o = NOTE_OBJECT_OFFSET;
    e[o + NOTE_TEXT_POSITION..o + NOTE_TEXT_POSITION + 4].copy_from_slice(&t.x.to_le_bytes());
    e[o + NOTE_TEXT_POSITION + 4..o + NOTE_TEXT_POSITION + 8].copy_from_slice(&t.y.to_le_bytes());
    e[o + NOTE_TEXT_STYLE..o + NOTE_TEXT_STYLE + 2].copy_from_slice(&t.style.to_le_bytes());
    let len = (bytes.len() as u32).to_le_bytes();
    e.extend_from_slice(&len);
    e.extend_from_slice(&bytes);
    e.extend_from_slice(&len);
    for _ in 0..bytes.len() {
        e.extend_from_slice(&NOTE_TEXT_CHAR);
    }
    e.extend_from_slice(&NOTE_TEXT_TAIL);
    Some(e)
}

/// `payload` with `texts` attached to the record whose identity is
/// `identity` (replacing any it has), its other symbols kept.
pub(crate) fn with_note_texts(
    payload: &[u8],
    identity: u32,
    texts: &[NoteText],
) -> Option<Vec<u8>> {
    let (_, extras) = sentinel_records(payload)
        .filter(|&(s, _)| read_u32_at(payload, s - SENTINEL_OFFSET) == Some(identity))
        .find_map(|(s, _)| Some((s, record_extras(payload, s)?)))?;
    extras.q?;
    let mut entries: Vec<Vec<u8>> = extras
        .entries
        .iter()
        .map(|&(e, len)| payload[e..e + len].to_vec())
        .filter(|e| read_u32_at(e, CHORD_CLASS_OFFSET) != Some(ENTRY_CLASS_TEXT))
        .collect();
    for t in texts {
        entries.push(note_text_entry_bytes(t)?);
    }
    replace_symbol_list(payload, &extras, entries)
}

/// Every note text in an `ELST` payload, as `(identity of the note or rest
/// carrying them, texts)`, in payload order.
pub(crate) fn decode_note_texts(payload: &[u8]) -> Vec<(u32, Vec<NoteText>)> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let extras = record_extras(payload, s)?;
            let texts: Vec<NoteText> = extras
                .entries
                .iter()
                .filter(|&&(e, _)| {
                    read_u32_at(payload, e + CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_TEXT)
                })
                .filter_map(|&(e, _)| {
                    let o = e + NOTE_OBJECT_OFFSET;
                    let len = read_u32_at(payload, o + NOTE_TEXT_LEN)? as usize;
                    let at = o + NOTE_TEXT_LEN + 4;
                    let i32_at = |at: usize| read_u32_at(payload, at).map(|v| v as i32);
                    Some(NoteText {
                        text: encoding_rs::WINDOWS_1252
                            .decode(payload.get(at..at + len)?)
                            .0
                            .into_owned(),
                        style: u16::from_le_bytes(
                            payload
                                .get(o + NOTE_TEXT_STYLE..o + NOTE_TEXT_STYLE + 2)?
                                .try_into()
                                .ok()?,
                        ),
                        x: i32_at(o + NOTE_TEXT_POSITION)?,
                        y: i32_at(o + NOTE_TEXT_POSITION + 4)?,
                    })
                })
                .collect();
            (!texts.is_empty())
                .then(|| Some((read_u32_at(payload, s - SENTINEL_OFFSET)?, texts)))?
        })
        .collect()
}

/// One line of text on a note: a lyric syllable of one verse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub text: String,
    /// What connects this syllable to the next one in the same verse.
    pub connector: LyricConnector,
    /// A verse label ("1.", "2.", "1.-3.", "Chor:") printed before the
    /// syllable. When any line in a note's lyrics carries a label, the
    /// block is written as a labelled block (pairs of syllable + label).
    pub label: Option<String>,
}

/// How a lyric syllable continues: every syllable of a word but its last
/// carries [`LyricConnector::Hyphen`] ("me-di-ta-tion"); a held syllable
/// and the empty syllables on the notes it's held over carry
/// [`LyricConnector::Extender`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricConnector {
    /// The word ends here.
    None,
    /// A hyphen to the next syllable.
    Hyphen,
    /// An extender line: the syllable is held.
    Extender,
    /// A value not seen in real files.
    Other(u8),
}

impl LyricConnector {
    fn from_byte(b: u8) -> Self {
        match b {
            0 => LyricConnector::None,
            1 => LyricConnector::Hyphen,
            2 => LyricConnector::Extender,
            other => LyricConnector::Other(other),
        }
    }

    fn to_byte(self) -> u8 {
        match self {
            LyricConnector::None => 0,
            LyricConnector::Hyphen => 1,
            LyricConnector::Extender => 2,
            LyricConnector::Other(b) => b,
        }
    }
}

impl LyricLine {
    /// A syllable with no connector.
    pub fn new(text: impl Into<String>) -> Self {
        LyricLine {
            text: text.into(),
            connector: LyricConnector::None,
            label: None,
        }
    }
}

/// Every record's text-block lines (lyrics, one per verse; verse labels
/// left out) in an `ELST` payload, as `(identity, lines)`, in payload
/// order.
pub(crate) fn decode_lyrics(payload: &[u8]) -> Vec<(u32, Vec<LyricLine>)> {
    text_blocks(payload)
        .map(|(identity, block)| {
            let lines = if block.labelled {
                block
                    .lines
                    .chunks(2)
                    .map(|pair| {
                        let syllable = &pair[0];
                        let label_text = pair.get(1).map(|l| {
                            encoding_rs::WINDOWS_1252
                                .decode(&payload[l.text.clone()])
                                .0
                                .into_owned()
                        });
                        LyricLine {
                            text: encoding_rs::WINDOWS_1252
                                .decode(&payload[syllable.text.clone()])
                                .0
                                .into_owned(),
                            connector: LyricConnector::from_byte(syllable.connector),
                            label: label_text.filter(|l| !l.is_empty()),
                        }
                    })
                    .collect()
            } else {
                block
                    .lines
                    .iter()
                    .map(|l| LyricLine {
                        text: encoding_rs::WINDOWS_1252
                            .decode(&payload[l.text.clone()])
                            .0
                            .into_owned(),
                        connector: LyricConnector::from_byte(l.connector),
                        label: None,
                    })
                    .collect()
            };
            (identity, lines)
        })
        .collect()
}

/// Every record's text block, with the record's identity.
pub(super) fn text_blocks(payload: &[u8]) -> impl Iterator<Item = (u32, TextBlock)> + '_ {
    (SENTINEL_OFFSET..payload.len().saturating_sub(4))
        .filter(|&s| is_sentinel(payload, s))
        .filter_map(|s| {
            let at = record_extras(payload, s)?.texts_at;
            let block = text_block_lines(payload, at)?;
            Some((read_u32_at(payload, s - SENTINEL_OFFSET)?, block))
        })
}

/// The verse labels ("1.", "2.", "1.-3.", "Chor:") stored with notes'
/// lyrics, as `(identity, one label per verse)` for every record whose
/// text block has them. A verse without a label has an empty one.
pub(crate) fn decode_verse_labels(payload: &[u8]) -> Vec<(u32, Vec<String>)> {
    text_blocks(payload)
        .filter(|(_, block)| block.labelled)
        .map(|(identity, block)| {
            let labels = block
                .lines
                .iter()
                .skip(1)
                .step_by(2)
                .map(|l| {
                    encoding_rs::WINDOWS_1252
                        .decode(&payload[l.text.clone()])
                        .0
                        .into_owned()
                })
                .collect();
            (identity, labels)
        })
        .collect()
}

/// `payload` with the text lines of the record whose identity is
/// `identity` replaced by `lines`; used when writing new files. Each line
/// keeps the other bytes (position, per-character bytes) of the line it
/// replaces, else of the same line of the nearest note with texts in
/// `payload`, else of `template`'s (a text block from elsewhere), whose
/// layout variant a record without texts also takes. When any line
/// carries a label, the block is written as a labelled block (pairs of
/// syllable + label with the `SET` marker). `None` if no record has that
/// identity, its extras can't be parsed, a line is too long or not
/// representable in Windows-1252, or there's nothing to model a new line
/// on.
pub(crate) fn with_note_lyrics(
    payload: &[u8],
    identity: u32,
    lines: &[LyricLine],
    template: Option<(&[u8], usize)>,
) -> Option<Vec<u8>> {
    let labelled = lines.iter().any(|l| l.label.is_some());
    let total_lines = if labelled {
        lines.len() * 2
    } else {
        lines.len()
    };
    if total_lines > usize::from(MAX_TEXT_LINES) {
        return None;
    }
    let (s, extras) = sentinel_records(payload)
        .filter(|&(s, _)| read_u32_at(payload, s - SENTINEL_OFFSET) == Some(identity))
        .find_map(|(s, _)| Some((s, record_extras(payload, s)?)))?;
    let at = extras.texts_at;
    let own = text_block_lines(payload, at);
    let region_end = extras.symbols_at - 1;
    let nearby = || {
        let blocks: Vec<(usize, TextBlock)> = sentinel_records(payload)
            .filter_map(|(s2, _)| {
                let t_at = record_extras(payload, s2)?.texts_at;
                Some((s2, text_block_lines(payload, t_at)?))
            })
            .filter(|(_, b)| b.lines.len() >= total_lines)
            .collect();
        let before = blocks.iter().rposition(|(s2, _)| *s2 < s);
        let pick = before.or_else(|| blocks.iter().position(|(s2, _)| *s2 > s))?;
        let (_, block) = blocks.into_iter().nth(pick)?;
        Some((payload, block))
    };
    let model: Option<(&[u8], TextBlock)> = match &own {
        Some(_) => Some((payload, text_block_lines(payload, at)?)),
        None => nearby().or_else(|| {
            template.and_then(|(bytes, t_at)| Some((bytes, text_block_lines(bytes, t_at)?)))
        }),
    };
    let mut block = Vec::new();
    if lines.is_empty() {
        block.push(0);
    } else {
        let (model_bytes, model_block) = model?;
        let header_len = if model_block.newer { 13 } else { 9 };
        let model_at = model_block.lines.first()?.bytes.start - header_len;
        block.extend_from_slice(&model_bytes[model_at..model_at + header_len]);
        block[0] = total_lines as u8;
        let marker = if labelled {
            markers::SET
        } else {
            markers::CLEAR
        };
        block[1..5].copy_from_slice(&marker);
        if model_block.newer {
            block[9..13].copy_from_slice(&marker);
        }
        // For a labelled block, interleave syllable + label pairs.
        let flat: Vec<(&str, LyricConnector)> = if labelled {
            lines
                .iter()
                .flat_map(|l| {
                    [
                        (l.text.as_str(), l.connector),
                        (l.label.as_deref().unwrap_or(""), LyricConnector::None),
                    ]
                })
                .collect()
        } else {
            lines
                .iter()
                .map(|l| (l.text.as_str(), l.connector))
                .collect()
        };
        for (k, &(text, connector)) in flat.iter().enumerate() {
            let (encoded, _, unmappable) = encoding_rs::WINDOWS_1252.encode(text);
            if unmappable || encoded.len() > MAX_LYRIC_LEN {
                return None;
            }
            let span = model_block.lines.get(k).or(model_block.lines.last())?;
            let old = &model_bytes[span.bytes.clone()];
            let old_len = span.text.len();
            let old_tail = &old[4 + old_len..4 + old_len + TEXT_LINE_FIXED_TAIL];
            let attr: [u8; 2] = old
                .get(4 + old_len + TEXT_LINE_FIXED_TAIL..)
                .and_then(|a| a.get(..2)?.try_into().ok())
                .unwrap_or([0, 0]);
            block.extend_from_slice(&(encoded.len() as u32).to_le_bytes());
            block.extend_from_slice(&encoded);
            let mut tail = old_tail.to_vec();
            if tail[TEXT_LINE_CONNECTOR_OFFSET] != connector.to_byte() {
                tail[TEXT_LINE_CONNECTOR_OFFSET] = connector.to_byte();
                let flag = |set: bool| if set { markers::SET } else { markers::CLEAR };
                let at = TEXT_LINE_CONNECTOR_OFFSET + 1;
                tail[at..at + 4].copy_from_slice(&flag(connector == LyricConnector::Hyphen));
                tail[at + 4..at + 8].copy_from_slice(&flag(connector == LyricConnector::Extender));
            }
            tail[TEXT_LINE_SECOND_LEN_OFFSET..TEXT_LINE_SECOND_LEN_OFFSET + 4]
                .copy_from_slice(&(encoded.len() as u32).to_le_bytes());
            block.extend_from_slice(&tail);
            for _ in 0..encoded.len() {
                block.extend_from_slice(&attr);
            }
        }
    }
    let mut out = Vec::with_capacity(payload.len() + block.len());
    out.extend_from_slice(&payload[..at]);
    out.extend_from_slice(&block);
    out.extend_from_slice(&payload[region_end..]);
    Some(out)
}

/// A one-line text block as PriMus Free writes one (a syllable typed into
/// a fresh document, from its own "Liedtext eingeben" tutorial): the model
/// for the first lyrics in a document that has none (see
/// [`with_note_lyrics`]'s `template`).
pub(crate) const CANONICAL_TEXT_BLOCK: [u8; 44] = [
    0x01, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1,
    0xba, // 1 line, markers
    0x01, 0x00, 0x00, 0x00, b'a', 0xff, 0xff, 0x00, 0x00, 0x5e, 0x01, 0xcb,
    0xff, // "a", position
    0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba,
    0x00, // connector, flags
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, // length again, per-character bytes
];

/// Where a text block in `payload` starts, if any record has one — the
/// model [`with_note_lyrics`] gives a note that has no texts yet.
pub(crate) fn first_text_block(payload: &[u8]) -> Option<usize> {
    sentinel_records(payload).find_map(|(s, _)| {
        let at = record_extras(payload, s)?.texts_at;
        text_block_lines(payload, at)
            .filter(|b| !b.labelled)
            .map(|_| at)
    })
}
