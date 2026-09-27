//! A record's extras between its sentinel and its tail: the annotation
//! string, the text block and the symbol list, and how the list's entries
//! are sized.
//!
//! After the sentinel (`id + 87`), in order:
//!
//! 1. the annotation string: `u32` length and text (almost always empty);
//! 2. the text block: a line count byte, `0` for none (layout in the
//!    `text` submodule, [`text_block_lines`]);
//! 3. the symbol list: a count byte, then that many entries.
//!
//! A record without texts or symbols just has the two zero count bytes.
//! Every entry starts with 3 bytes (byte 1 is `0xFF` when another entry
//! precedes it, else `0`) and a `u32` class at +3:
//!
//! | class | entry | length |
//! |---|---|---|
//! | `0` | plain symbol ([`NoteSymbol`]) | 37 |
//! | `2` | plain symbol with 3 more bytes after the class (trill with extension line) | 40 |
//! | `1` | graphic ([`NoteGraphic`]), kind at +7 | 62 for lines (`0`, `1`), 64 kind `6`, 76 kind `14` |
//! | `3` | text ([`NoteText`]) | 77 + 3 per character |
//! | `4` (then `3`) | chord symbol ([`ChordSymbol`]) | 48 + both texts |
//! | `5` (then `4`) | chord symbol with fretboard diagram | 65 + both texts |
//!
//! Each length includes the 2 bytes that follow the entry (before the next
//! entry, or after the list). The byte at offset 1 of whatever follows the
//! list is also a follow flag: `0` when the record has no symbols, `0xFF`
//! on most records with some. That flag matters: leaving it set after
//! removing the last symbol makes PriMus misread the rest of the voice.
//!
//! Older files pack entries without the 2 bytes between them, and their
//! glissandi and bends are 9 bytes shorter (a line graphic 4 bytes shorter
//! still in one file); such a list is read by accepting whichever shorter
//! length makes the next entry parse. An entry of an unknown shape ends
//! the list (the entries before it are still reported, but the tail
//! position `q` is then unknown).

use super::*;

/// Byte 1 of an entry — and of whatever follows the last one — reads
/// `FOLLOWS_ENTRY` when a symbol entry precedes it.
pub(super) const FOLLOWS_ENTRY_FLAG_OFFSET: usize = 1;

pub(super) const FOLLOWS_ENTRY: u8 = 0xff;

/// Whether the symbol entry at `e` is a plain symbol (class `0`) — not a
/// chord symbol, text or graphic.
pub(super) fn is_plain_entry(payload: &[u8], e: usize) -> bool {
    read_u32_at(payload, e + CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_PLAIN)
}

/// Symbol-list entry classes (the `u32` at +3): a plain symbol, a graphic
/// and a text — the latter two the same objects as in the measure tables
/// ([`crate::measures`]), attached to a note.
pub(super) const ENTRY_CLASS_PLAIN: u32 = 0;

pub(super) const ENTRY_CLASS_GRAPHIC: u32 = 1;

pub(super) const ENTRY_CLASS_TEXT: u32 = 3;

/// A symbol with three more bytes after its class (`2`), then a plain
/// symbol's fields — seen only as trills ("tr", kind `44`) with a wavy
/// extension line over the following notes; the three bytes likely shape
/// it (not decoded).
pub(super) const ENTRY_CLASS_EXTENDED: u32 = 2;

pub(super) const EXTENDED_LEN: usize = 3;

/// Where a text entry's object starts, and its fields from there: the
/// position (two `i32`s), the paragraph style (`u16`), the text's length
/// (then the text, the length again and 2 bytes per character).
pub(super) const NOTE_OBJECT_OFFSET: usize = 3;

/// Where a glissando's or bend's marker sits (newer layout only).
pub(super) const GRAPHIC_MARKER: usize = 49;

/// How much shorter a graphic is in older files (as in the measure
/// tables' older layout).
pub(super) const OLD_GRAPHIC_SHORTER: usize = 9;

/// A line graphic 4 bytes shorter still in older files (a Chopin mazurka
/// among PriMus's examples: 58 bytes up to the next entry, not 62).
pub(super) const OLDER_LINE_SHORTER: usize = 4;

/// A graphic entry's length by its kind (the `u32` after the class), for
/// the kinds seen: lines (`0`, `1`), glissandi (`6`) and bends (`14`).
pub(super) fn graphic_entry_len(kind: u32) -> Option<usize> {
    match kind {
        0 | 1 => Some(62),
        6 => Some(64),
        14 => Some(76),
        _ => None,
    }
}

/// The bytes between two symbol entries (the second one's `0xFF` flags it
/// as following another), and after the last — missing between the
/// entries of older files.
pub(super) const ENTRY_SEPARATOR_LEN: usize = 2;

/// The length of the well-formed symbol-list entry at `e`, of any class,
/// if one is there.
pub(super) fn symbol_entry_len(payload: &[u8], e: usize) -> Option<usize> {
    match read_u32_at(payload, e + CHORD_CLASS_OFFSET)? {
        ENTRY_CLASS_TEXT => {
            let o = e + NOTE_OBJECT_OFFSET;
            let len = read_u32_at(payload, o + NOTE_TEXT_LEN)? as usize;
            return (len <= MAX_NOTE_TEXT
                && read_u32_at(payload, o + NOTE_TEXT_LEN + 4 + len)? as usize == len)
                .then_some(NOTE_TEXT_ENTRY_BASE_LEN + 3 * len)
                .filter(|&l| payload.get(e + l - 1).is_some());
        }
        ENTRY_CLASS_EXTENDED => {
            return is_symbol_flags(payload.get(e + SYMBOL_MARKER_OFFSET + EXTENDED_LEN))
                .then_some(SYMBOL_ENTRY_LEN + EXTENDED_LEN)
                .filter(|&l| payload.get(e + l - 1).is_some());
        }
        ENTRY_CLASS_GRAPHIC => {
            let kind = read_u32_at(payload, e + NOTE_OBJECT_OFFSET + 4)?;
            let mut len = graphic_entry_len(kind)?;
            // A glissando or bend in the older layout lacks the 9 bytes
            // ending in the marker at +49.
            if matches!(kind, 6 | 14)
                && !payload
                    .get(e + GRAPHIC_MARKER..e + GRAPHIC_MARKER + 4)
                    .is_some_and(markers::is_marker)
            {
                len -= OLD_GRAPHIC_SHORTER;
            }
            return payload.get(e + len - 1).is_some().then_some(len);
        }
        _ => {}
    }
    if let Some(base) = chord_entry_base_len(payload, e) {
        let l1 = read_u32_at(payload, e + CHORD_TEXTS_OFFSET)? as usize;
        let l2 = read_u32_at(payload, e + CHORD_TEXTS_OFFSET + 4 + l1)? as usize;
        let len = base + l1 + l2;
        return (l1 <= MAX_CHORD_TEXT
            && l2 <= MAX_CHORD_TEXT
            && payload.get(e + len - 6) == Some(&SYMBOL_MARKER))
        .then_some(len);
    }
    (is_symbol_kind(payload, e) && is_symbol_flags(payload.get(e + SYMBOL_MARKER_OFFSET)))
        .then_some(SYMBOL_ENTRY_LEN)
}

/// Where a note or rest record's texts, symbols and tail are.
pub(super) struct RecordExtras {
    /// Where the text block (or, with no texts, the zero line count) starts.
    pub(super) texts_at: usize,
    /// Where the first symbol entry starts.
    pub(super) symbols_at: usize,
    /// Each entry's start and length, in order (plain symbols and chord
    /// symbols alike). An entry's length includes the 2 bytes before the
    /// next one — or, for the last, after the list —, except between
    /// packed entries.
    pub(super) entries: Vec<(usize, usize)>,
    /// Whether the entries are packed, without the 2 bytes between them, as
    /// in older files. Such a list isn't rewritten.
    pub(super) packed: bool,
    /// Where the record's format-specific tail begins (`q`): for a record
    /// with no annotation, texts or symbols, right after the sentinel and
    /// the annotation length. `None` when a symbol entry has a shape this
    /// crate doesn't know (so its length isn't known either); the entries
    /// before it are still reported.
    pub(super) q: Option<usize>,
}

/// Parses the extras of the record whose sentinel is at `s`: the
/// annotation string, then a text-line count and the lines, then a symbol
/// count and the symbol entries. `None` if any part doesn't check out.
pub(super) fn record_extras(payload: &[u8], s: usize) -> Option<RecordExtras> {
    let annotation_len = read_u32_at(payload, s + 4)? as usize;
    if annotation_len > MAX_ANNOTATION_SHIFT
        || payload
            .get(s + 8..s + 8 + annotation_len)?
            .iter()
            .any(|&b| !(0x20..=0x7e).contains(&b))
    {
        return None;
    }
    let at = s + 8 + annotation_len;
    let text_len = if *payload.get(at)? == 0 {
        0
    } else {
        text_block_lines(payload, at)?.end - at - 1
    };
    let count_pos = at + text_len + 1;
    let declared = usize::from(*payload.get(count_pos)?.min(&(MAX_SYMBOLS + 1)));
    let mut entries: Vec<(usize, usize)> = Vec::new();
    let mut e = count_pos + 1;
    let mut packed = false;
    while entries.len() < declared.min(usize::from(MAX_SYMBOLS)) {
        let len = match symbol_entry_len(payload, e) {
            Some(len) => len,
            // Older files pack the entries without the 2 bytes between
            // them, and their graphics are shorter: the previous entry's
            // end is taken to be wherever the next entry then parses.
            None if !entries.is_empty() => {
                let &(prev, _) = entries.last().unwrap();
                let graphic =
                    read_u32_at(payload, prev + CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_GRAPHIC);
                let shorter: &[usize] = if graphic {
                    &[
                        ENTRY_SEPARATOR_LEN,
                        OLD_GRAPHIC_SHORTER,
                        OLD_GRAPHIC_SHORTER + ENTRY_SEPARATOR_LEN,
                        OLDER_LINE_SHORTER,
                    ]
                } else {
                    &[ENTRY_SEPARATOR_LEN]
                };
                let Some((d, len)) = shorter
                    .iter()
                    .find_map(|&d| Some((d, symbol_entry_len(payload, e.checked_sub(d)?)?)))
                else {
                    break;
                };
                packed = true;
                e -= d;
                entries.last_mut().unwrap().1 -= d;
                len
            }
            // A list's last entry may be a symbol with a clear flags byte
            // (drawn at its size; seen on one fingering) — accepted only
            // there, where nothing after it has to parse, and for a kind
            // other than `0`, so a run of zeros isn't taken for one.
            None if entries.len() + 1 == declared && is_zero_flag_symbol(payload, e) => {
                SYMBOL_ENTRY_LEN
            }
            None => break,
        };
        entries.push((e, len));
        e += len;
    }
    let q = (entries.len() == declared).then_some(e - ENTRY_SEPARATOR_LEN);
    Some(RecordExtras {
        texts_at: at,
        symbols_at: count_pos + 1,
        entries,
        packed,
        q,
    })
}

/// Largest shift [`lyric_shift`] looks for: an annotation string, a few
/// text lines and several symbols together.
pub(super) const MAX_EXTRAS_SHIFT: usize = 800;

/// For every sentinel-anchored record: its header — from its identity up
/// to where a pitch-signature note's signature would start, but never into
/// the next record — and the record's start. No real signature starts
/// inside a header.
pub(super) fn record_headers(payload: &[u8]) -> (Vec<std::ops::Range<usize>>, Vec<usize>) {
    let records: Vec<(usize, usize)> = sentinel_records(payload).collect();
    let mut headers = Vec::with_capacity(records.len());
    let mut starts = Vec::with_capacity(records.len());
    for (k, &(s, q)) in records.iter().enumerate() {
        let start = s - SENTINEL_OFFSET;
        let next = records
            .get(k + 1)
            .map_or(payload.len(), |&(s2, _)| s2 - SENTINEL_OFFSET);
        headers.push(start..(q + SIGNATURE_FROM_Q).min(next).max(start));
        starts.push(start);
    }
    (headers, starts)
}
