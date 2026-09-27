//! The voice `SPAN` chunk (`VOIC` -> ... -> `SPAN`): marks drawn from one
//! note to another — slurs, ottavas, hairpins, horizontal lines, pedal
//! brackets and lines between notes.
//!
//! Read with [`crate::PriDocument::voice_span_entries`], which returns one
//! [`SpanEntry`] per entry; the kinds' fields are read through its methods
//! ([`SpanEntry::note_refs`], [`SpanEntry::slur_line`],
//! [`SpanEntry::slur_curve`], [`SpanEntry::ottava`],
//! [`SpanEntry::horizontal_line`], [`SpanEntry::pedal_lifts`],
//! [`SpanEntry::note_line`]). New marks are written as
//! [`crate::writer::Span`]s through
//! [`crate::PriDocument::write_voice_with_spans`]. Every `SPAN` chunk of the
//! available corpora (the Groove and Columbussoft/Hamburg collections and
//! PriMus's bundled examples) decodes and re-encodes byte for byte.
//!
//! All integers are little-endian. `SET` (`b2 fa b1 fa`) and `CLEAR`
//! (`d2 ba d1 ba`) are PriMus's 4-byte flag words, used here as markers.
//!
//! # Chunk layout
//!
//! ```text
//! [count: u32][entry] × count[4 zero bytes, optional]
//! ```
//!
//! An empty chunk is 8 bytes: a count of `0` and 4 zero bytes (a bare
//! 4-byte count has not been seen and is rejected). Entries are not a
//! fixed-size array: each kind has its own length, some with variants, so
//! the chunk is walked entry by entry. In one real file exactly 4 zero bytes
//! follow the last entry; they are kept with that entry's
//! [`RawSpanEntry::raw`] so re-encoding reproduces the chunk.
//!
//! # Entry layout
//!
//! ```text
//! [leading field: u32, optional][timestamp: u32][kind: u32][start note: u32][end note: u32][kind-specific]
//! ```
//!
//! Kind 5 has one more `u32` (its variant) between the kind and the start
//! note. "Body" and "body offset" count from the timestamp, i.e. without the
//! leading field.
//!
//! - **Leading field**: a small value (`0`-`6` seen, mostly `0`) of unknown
//!   meaning, present on some entries of any kind. It is told apart from a
//!   timestamp by magnitude: below `0x10000` it is a leading field (every
//!   timestamp seen is above `0x01000000`). PriMus Free saves it on a chunk's
//!   first entry only, and the writer does the same; a chunk whose only
//!   entry lacks it crashes PriMus Free on load.
//! - **Timestamp**: a large, session-local value, most likely an edit
//!   timestamp; not musical. The two halves of a mark split at a system
//!   break each store the other's timestamp (see [`SpanRecord`], [`Ottava`]).
//! - **Start note, end note**: the [`crate::notes::DecodedNote::identity`] of
//!   the first and the last note the mark spans — the same note for a mark
//!   under a single note; the notes in between are not referenced
//!   (confirmed for slurs, hairpins and pedal brackets drawn in PriMus Free).
//!
//! After the note references most kinds continue with 12 zero bytes (body
//! 16-27) and `ff ff ff ff` (28-31); kind 5 has them 4 bytes later.
//!
//! # Kinds
//!
//! | kind | mark | body length | decoded as |
//! |---|---|---|---|
//! | 0 | slur (~84% of all entries) | 38, + 8 per stored curve point; 42 or 39 in two rare variants | [`SlurLine`], curve points |
//! | 1 | ottava line (8va, 8vb, 15ma, 15mb) | 53 (older) or 57 (newer layout) | [`Ottava`] |
//! | 2 | crescendo or decrescendo hairpin | 62, or 58 with a compact gap | [`SpanRecord`] |
//! | 3 | horizontal line (a "cresc."/"rit." continuation line) | 59, + 8 with an extension | [`HorizontalLine`] |
//! | 4 | sustain-pedal bracket | 64; 60 + 8 per lift in an older layout | pedal lifts |
//! | 5 | line between two notes (arrow, wave, kinked line, barré) | 75, or 84 in the newer layout; + 7, or + a text | [`NoteLine`] |
//!
//! Any other kind value makes the chunk undecodable. Each kind's field
//! layout is documented with its type and in its source submodule
//! (`slur.rs`, `ottava.rs`, `hairpin.rs`, `horizontal_line.rs`, `pedal.rs`,
//! `note_line.rs`).
//!
//! # Entry lengths
//!
//! Per kind, with offsets in the body:
//!
//! - **0**: 38 bytes. If byte 35 is `1`, 8 × byte 34 more bytes follow (the
//!   curve points; byte 34 is `4` on every ordinary slur). Otherwise, if
//!   byte 34 is `1`, 42 bytes; otherwise, if `CLEAR` starts at byte 23, 39
//!   bytes (one real sample of each variant).
//! - **1**: 57 bytes if byte 34 is `0` (the newer layout, 4 more zeros after
//!   the `ff` marker), else 53 (byte 34 is then the octave shift, never 0).
//! - **2**: 62 bytes, or 58 in the compact-gap variant; the normal shape is
//!   tried first and each is validated by its kind, zero gap and `CLEAR`
//!   position.
//! - **3**: 59 bytes, + 8 if byte 34 is `1`.
//! - **4**: 64 bytes; if the `u32` at byte 16 is between 1 and 64, it is a
//!   lift count in the older layout and the body is 60 + 8 × count.
//! - **5**: 75 bytes, then, checked in this order: byte 54 `1` — a glyph
//!   text follows (1 + 2 × glyph count + 22 bytes); byte 54 `2` — a text
//!   object follows (45 + 4 + text length + 4 + 2 × width count bytes);
//!   `SET` at byte 76 — the newer layout's 9-byte tail (84 in all); byte 57
//!   `1` — 7 more bytes (one sample).
//!
//! # Not stored here
//!
//! Ties are per-note flags ([`crate::notes::DecodedNote::tied_to_next`]);
//! tremolos, including alternating ones, are stored in the notes
//! ([`crate::notes::Tremolo`]); ornaments are per-note symbols; glissandi
//! and bends are note graphics ([`crate::notes`]); tuplet brackets are in
//! the voice's `TUPL` chunk ([`crate::tuplet`]).

mod hairpin;
mod horizontal_line;
mod note_line;
mod ottava;
mod pedal;
mod slur;
#[cfg(test)]
mod tests;

pub use hairpin::*;
pub use horizontal_line::*;
pub use note_line::*;
pub use ottava::*;
use pedal::*;
pub use slur::*;

use crate::markers;

pub(super) const HEADER_LEN: usize = 4;

/// The length of a `SPAN` chunk with no entries: the count `0` and 4 zero
/// bytes.
pub(super) const EMPTY_CHUNK_LEN: usize = HEADER_LEN + 4;

/// A `SPAN` entry of any kind but the hairpin, kept as its bytes: a slur
/// (0), ottava (1), horizontal line (3), pedal bracket (4) or line between
/// notes (5). Its fields are read through [`SpanEntry`]'s methods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawSpanEntry {
    /// The entry's complete bytes, including its leading field and any
    /// extension or text; a chunk's trailing 4-byte pad is kept with its
    /// last entry. Written back verbatim.
    pub raw: Vec<u8>,
}

impl RawSpanEntry {
    /// The kind: `0`, `1`, `3`, `4` or `5` (hairpins, kind `2`, are
    /// [`SpanEntry::Hairpin`]), read from the entry's bytes (after the
    /// timestamp, and the leading field where there is one).
    pub fn kind(&self) -> u32 {
        let u32_at = |at: usize| {
            self.raw.get(at..at + 4).map_or(u32::MAX, |b| u32::from_le_bytes(b.try_into().unwrap()))
        };
        u32_at(if u32_at(0) < LEADING_FIELD_MAX { 8 } else { 4 })
    }
}

/// One `SPAN` chunk entry (see [`crate::span`] for the kinds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanEntry {
    /// A crescendo or decrescendo hairpin (kind 2).
    Hairpin(SpanRecord),
    /// Any other kind (0, 1, 3, 4 or 5), as its bytes.
    Other(RawSpanEntry),
}

impl SpanEntry {
    /// The entry's kind (`2` for a hairpin).
    pub fn kind(&self) -> u32 {
        match self {
            SpanEntry::Hairpin(_) => HAIRPIN_KIND,
            SpanEntry::Other(r) => r.kind(),
        }
    }

    /// The first and last note the mark spans, as `(start, end)`
    /// [`crate::notes::DecodedNote::identity`] values (equal for a mark on
    /// one note). `None` for an entry too short to hold them.
    pub fn note_refs(&self) -> Option<(u32, u32)> {
        entry_note_refs(self)
    }

    /// The line a slur (kind 0) is drawn with; `None` for other kinds.
    pub fn slur_line(&self) -> Option<SlurLine> {
        slur_line(self)
    }

    /// A slur's (kind 0's) stored curve as `(x, y)` points; `None` for other
    /// kinds and for a slur without one (PriMus lays that out itself). Four
    /// points are one cubic Bézier curve (start, two control points, end):
    /// the first two placed from the start note, the last two from the end
    /// note, `x` positive to the right, `y` from the staff's bottom line (88
    /// per staff step, negative up). More points chain such curves.
    pub fn slur_curve(&self) -> Option<Vec<(i32, i32)>> {
        slur_curve(self)
    }

    /// An ottava line (kind 1); `None` for other kinds.
    pub fn ottava(&self) -> Option<Ottava> {
        ottava(self)
    }

    /// A horizontal line (kind 3); `None` for other kinds.
    pub fn horizontal_line(&self) -> Option<HorizontalLine> {
        horizontal_line(self)
    }

    /// The notes where a pedal bracket (kind 4) lifts the pedal and puts it
    /// straight down again, as identities (empty for none); `None` for other
    /// kinds.
    pub fn pedal_lifts(&self) -> Option<Vec<u32>> {
        pedal_lifts(self)
    }

    /// A line between two notes (kind 5); `None` for other kinds.
    pub fn note_line(&self) -> Option<NoteLine> {
        note_line(self)
    }
}

pub(super) const HAIRPIN_KIND: u32 = 2;

/// An entry's first `u32` below this is a leading field, else the timestamp
/// (leading fields seen: `0`-`6`; timestamps: above `0x01000000`).
pub(super) const LEADING_FIELD_MAX: u32 = 0x1_0000;

/// The zero bytes a chunk can end with after its last entry (one real
/// file); kept in that entry's [`RawSpanEntry::raw`].
pub(super) const TRAILING_PAD_LEN: usize = 4;

/// Each kind's plain body length (without leading field, extensions or
/// variants); `None` for an unknown kind.
pub(super) fn entry_body_len(kind: u32) -> Option<usize> {
    match kind {
        0 => Some(38),
        1 => Some(53),
        HAIRPIN_KIND => Some(RECORD_LEN - 4),
        3 => Some(59),
        4 => Some(64),
        5 => Some(75),
        _ => None,
    }
}

/// Decode a `SPAN` chunk's payload into its entries. `None` if an entry has
/// an unknown kind or shape, the data is truncated, or the entry count
/// doesn't match. Public access: [`crate::PriDocument::voice_span_entries`].
pub(crate) fn decode_entries(raw: &[u8]) -> Option<Vec<SpanEntry>> {
    let count = u32::from_le_bytes(raw.get(..HEADER_LEN)?.try_into().ok()?) as usize;
    if count == 0 {
        // An empty chunk: the count, then 4 zero bytes.
        return (raw.len() == EMPTY_CHUNK_LEN && raw[HEADER_LEN..] == [0; 4]).then(Vec::new);
    }
    let mut entries = Vec::with_capacity(count);
    let mut pos = HEADER_LEN;
    while pos < raw.len() {
        // A trailing pad after the last entry, kept in that entry's bytes.
        if entries.len() == count
            && raw.len() - pos == TRAILING_PAD_LEN
            && raw[pos..] == [0; TRAILING_PAD_LEN]
        {
            let Some(SpanEntry::Other(last)) = entries.last_mut() else {
                return None;
            };
            last.raw.extend_from_slice(&raw[pos..]);
            pos = raw.len();
            break;
        }

        let head = u32::from_le_bytes(raw.get(pos..pos + 4)?.try_into().ok()?);
        let prefixed = head < LEADING_FIELD_MAX;
        let kind_offset = if prefixed { pos + 8 } else { pos + 4 };
        let kind = u32::from_le_bytes(raw.get(kind_offset..kind_offset + 4)?.try_into().ok()?);
        let body_start = kind_offset - 4;
        let prefix_len = if prefixed { 4 } else { 0 };

        if kind == HAIRPIN_KIND {
            // The normal 62-byte body, else the 58-byte compact-gap one.
            let normal_len = RECORD_LEN - 4;
            let compact_len = normal_len - 4;
            let (mut record, body_len) = raw
                .get(body_start..body_start + normal_len)
                .and_then(|b| decode_hairpin_body(b, false))
                .map(|r| (r, normal_len))
                .or_else(|| {
                    raw.get(body_start..body_start + compact_len)
                        .and_then(|b| decode_hairpin_body(b, true))
                        .map(|r| (r, compact_len))
                })?;
            record.leading_field = prefixed.then_some(head);
            pos = pos.checked_add(prefix_len + body_len)?;
            entries.push(SpanEntry::Hairpin(record));
            continue;
        }

        let (body_len, extension) = match kind {
            0 => match *raw.get(body_start + 35)? {
                // A stored curve: byte 34 points of 8 bytes.
                1 => (
                    entry_body_len(kind)?,
                    KIND_0_POINT_LEN * usize::from(raw[body_start + 34]),
                ),
                // The rare variants: 4 more bytes, or 39 bytes in all.
                _ => match *raw.get(body_start + 34)? {
                    1 => (entry_body_len(kind)?, KIND_0_SECOND_EXTENSION_LEN),
                    // 39 bytes, recognized by `CLEAR` at body offset 23.
                    _ if raw.get(
                        body_start + KIND_0_THIRD_SHAPE_MAGIC_OFFSET
                            ..body_start + KIND_0_THIRD_SHAPE_MAGIC_OFFSET + 4,
                    ) == Some(&markers::CLEAR[..]) =>
                    {
                        (KIND_0_THIRD_SHAPE_BODY_LEN, 0)
                    }
                    _ => (entry_body_len(kind)?, 0),
                },
            },
            // 8 more bytes when byte 34 is `1`.
            3 => (
                entry_body_len(kind)?,
                match *raw.get(body_start + 34)? {
                    1 => KIND_3_EXTENSION_LEN,
                    _ => 0,
                },
            ),
            // A glyph text, a text object, the newer tail, or the 7-byte
            // extension.
            5 => (
                entry_body_len(kind)?,
                if *raw.get(body_start + KIND_5_TEXT_FLAG)? == 1 {
                    // A glyph text (a barré's Roman numeral).
                    let n = usize::from(*raw.get(body_start + KIND_5_BODY_LEN)?);
                    1 + 2 * n + KIND_5_TEXT_TAIL_LEN
                } else if *raw.get(body_start + KIND_5_TEXT_FLAG)? == 2 {
                    // A text object ("poco cresc."): its characters, then
                    // a width per character.
                    let at = body_start + KIND_5_BODY_LEN + KIND_5_TEXT_OBJECT_HEAD;
                    let len = u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize;
                    let widths_at = at + 4 + len;
                    let widths =
                        u32::from_le_bytes(raw.get(widths_at..widths_at + 4)?.try_into().ok()?)
                            as usize;
                    KIND_5_TEXT_OBJECT_HEAD + 4 + len + 4 + 2 * widths
                } else if raw
                    .get(body_start + KIND_5_BODY_LEN + 1..body_start + KIND_5_BODY_LEN + 5)
                    == Some(&markers::SET[..])
                {
                    // The newer layout's tail: a pad byte, `SET`, four
                    // zeros (a following entry would start with a timestamp).
                    KIND_5_NEWER_TAIL_LEN
                } else {
                    match *raw.get(body_start + 57)? {
                        1 => KIND_5_EXTENSION_LEN,
                        _ => 0,
                    }
                },
            ),
            // An ottava, in its older or newer layout.
            1 => (ottava_body_len(raw.get(body_start..)?)?, 0),
            // A pedal with lifts, in the older layout.
            4 => match pedal_lift_count(raw.get(body_start..)?) {
                Some(n) => (PEDAL_LIFTS_BASE_LEN + PEDAL_LIFT_LEN * n, 0),
                None => (entry_body_len(kind)?, 0),
            },
            _ => (entry_body_len(kind)?, 0),
        };
        let entry_end = pos.checked_add(prefix_len + body_len + extension)?;
        let entry_raw = raw.get(pos..entry_end)?;
        entries.push(SpanEntry::Other(RawSpanEntry { raw: entry_raw.to_vec() }));
        pos = entry_end;
    }
    if pos != raw.len() || entries.len() != count {
        return None;
    }
    Some(entries)
}

/// The two note identities after an entry's kind (after kind 5's variant);
/// `None` for an entry too short to have them.
pub(super) fn entry_note_refs(entry: &SpanEntry) -> Option<(u32, u32)> {
    match entry {
        SpanEntry::Hairpin(r) => Some((r.start_note_ref, r.end_note_ref)),
        SpanEntry::Other(r) => {
            let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
            let at = if prefixed { 12 } else { 8 } + if r.kind() == 5 { 4 } else { 0 };
            let read = |i: usize| Some(u32::from_le_bytes(r.raw.get(i..i + 4)?.try_into().ok()?));
            Some((read(at)?, read(at + 4)?))
        }
    }
}

/// Encode entries as a `SPAN` chunk payload: the count, then each entry
/// ([`SpanEntry::Other`] verbatim); an empty list gives the 8-byte empty
/// chunk. The inverse of [`decode_entries`].
pub(crate) fn encode_entries(entries: &[SpanEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    if entries.is_empty() {
        out.extend_from_slice(&[0; 4]);
        return out;
    }
    for entry in entries {
        match entry {
            SpanEntry::Hairpin(rec) => {
                if let Some(leading) = rec.leading_field {
                    out.extend_from_slice(&leading.to_le_bytes());
                }
                out.extend_from_slice(&encode_hairpin_body(rec));
            }
            SpanEntry::Other(raw) => out.extend_from_slice(&raw.raw),
        }
    }
    out
}
