//! The `TUPL` chunk of a voice block (`VOIC` -> ... -> `TUPL`): one record
//! per tuplet group whose display is set, saying how its bracket and
//! number are drawn.
//!
//! A tuplet itself comes from its notes' own markers
//! ([`crate::notes::DecodedNote::tuplet_marker`]); PriMus draws it without
//! a record, and removing a record never removes a bracket. A record only
//! sets the group's display.
//!
//! # Layout
//!
//! A `u32` record count, then the records. A record is 45 bytes (44 in an
//! older layout without the final zero byte, used by PriMus's bundled
//! examples; all records of a chunk share one layout), followed by 16 more
//! bytes when byte 31 has bit `0x01` set. Meanings were established by
//! changing one byte at a time and rendering in PriMus ([`TupletRecord`]):
//!
//! | Bytes | Meaning |
//! |---|---|
//! | 0-3, 4-7 | `u32` identities of the group's first and last notes (all 125 corpus records point at two notes of their voice) |
//! | 8-15 | `ff` ×8 |
//! | 16 | `1`: the number drawn small (`0` otherwise) |
//! | 17 | no visible effect; `1` makes PriMus reject the file |
//! | 18-19 | the ratio `(in the time of, count)`, `(2, 3)` for a triplet; PriMus draws a count its notes don't match in red |
//! | 20 | the base note value ([`NoteValue`]): `5` quarter, `6` eighth, `7` sixteenth (the only codes seen) |
//! | 21 | no visible effect |
//! | 22 | the bracket ([`TupletBracket`]): `0` never, `1`/`2` always, `3` unless the notes are beamed (PriMus's default without a record) |
//! | 23 | the number ([`TupletNumber`]): `0` none, `1` the count "3", `2` the ratio "3:2", `3` the count |
//! | 24 | no visible effect (`1` or `2`, independent of the note count) |
//! | 25 | no visible effect |
//! | 26-29 | a marker; no visible effect |
//! | 30 | no visible effect |
//! | 31 | flags: bit `0x01` means the bracket position follows (values `0`, `1`, `4`, `5` seen; the other bits have no known meaning) |
//! | 32-43 | the marker `d2 ba d1 ba` ×3 |
//! | 44 | `0` (absent in the older layout) |
//!
//! The 16-byte bracket position is four `i32`s `[x1, y1, x2, y2]`: the
//! bracket's start relative to the first note, its end relative to the
//! last, heights from the staff's bottom line (88 per staff step, negative
//! up; `y1 != y2` slants it).
//!
//! Every real chunk re-encodes byte for byte; fields without a known
//! meaning are kept verbatim.

use crate::markers;
const RECORD_LEN: usize = 45;
/// Byte 31's bit saying the 16-byte bracket position follows.
const EXTENSION_FLAG: u8 = 0x01;
/// The older layout's record length (no final zero byte).
const OLDER_RECORD_LEN: usize = 44;
const EXTRA_LEN: usize = 16;
const HEADER_LEN: usize = 4;

/// A tuplet group's base note value (record byte 20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteValue {
    Quarter,
    Eighth,
    Sixteenth,
    /// Any other code (half, whole or 32nd values were never seen).
    Unknown(u8),
}

impl NoteValue {
    /// The note value of a [`crate::writer::Value`]'s code (the same codes:
    /// `5` quarter, …).
    pub(crate) fn from_writer_code(code: u8) -> Self {
        NoteValue::from_code(code)
    }

    fn from_code(code: u8) -> Self {
        match code {
            5 => NoteValue::Quarter,
            6 => NoteValue::Eighth,
            7 => NoteValue::Sixteenth,
            other => NoteValue::Unknown(other),
        }
    }

    fn to_code(self) -> u8 {
        match self {
            NoteValue::Quarter => 5,
            NoteValue::Eighth => 6,
            NoteValue::Sixteenth => 7,
            NoteValue::Unknown(code) => code,
        }
    }

    /// This note value in sixteenths (the units of
    /// [`crate::notes::DecodedNote::duration_sixteenths`]); `None` for
    /// [`NoteValue::Unknown`].
    pub fn duration_sixteenths(self) -> Option<u8> {
        match self {
            NoteValue::Quarter => Some(4),
            NoteValue::Eighth => Some(2),
            NoteValue::Sixteenth => Some(1),
            NoteValue::Unknown(_) => None,
        }
    }
}

/// How a tuplet's bracket is drawn (record byte 22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupletBracket {
    /// Never — the number only (`0`).
    Never,
    /// Always (`2`; `1` draws alike and is kept as [`TupletBracket::Other`]).
    Always,
    /// Unless the notes are beamed together (`3`) — as PriMus draws a
    /// tuplet without a record.
    Auto,
    /// Another value, kept as is.
    Other(u8),
}

impl TupletBracket {
    fn from_code(code: u8) -> Self {
        match code {
            0 => TupletBracket::Never,
            2 => TupletBracket::Always,
            3 => TupletBracket::Auto,
            b => TupletBracket::Other(b),
        }
    }
}

/// What a tuplet's number shows (record byte 23).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupletNumber {
    /// Nothing (`0`).
    None,
    /// The count, "3" (`1`; `3` draws the same and is kept as
    /// [`TupletNumber::Other`]).
    Count,
    /// The ratio, "3:2" (`2`).
    Ratio,
    /// Another value, kept as is.
    Other(u8),
}

impl TupletNumber {
    fn from_code(code: u8) -> Self {
        match code {
            0 => TupletNumber::None,
            1 => TupletNumber::Count,
            2 => TupletNumber::Ratio,
            b => TupletNumber::Other(b),
        }
    }
}

/// One tuplet group's `TUPL` record: how its bracket and number are drawn.
/// The tuplet itself comes from its notes'
/// [`crate::notes::DecodedNote::tuplet_marker`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TupletRecord {
    /// The identities of the group's first and last notes (bytes 0-3,
    /// 4-7).
    pub first_note: u32,
    pub last_note: u32,
    /// Bytes 18-19: `(in the time of, count)`, `(2, 3)` for a triplet;
    /// drawn in red when it doesn't match the notes.
    pub ratio: (u8, u8),
    /// The base note value (byte 20).
    pub note_value: NoteValue,
    /// Byte 22.
    pub bracket: TupletBracket,
    /// Byte 23.
    pub number: TupletNumber,
    /// Byte 16 = `1`: the number drawn small.
    pub small_number: bool,
    /// The bracket's position when set by hand (the 16 bytes byte 31
    /// flags): `[x1, y1, x2, y2]`, its start from the first note, its end
    /// from the last, heights from the staff's bottom line (88 per step,
    /// negative up; `y1 != y2` slants it).
    pub bracket_points: Option<[i32; 4]>,
    /// Bytes with no visible effect, kept verbatim: 17 (`1` makes PriMus
    /// reject the file), 21, 24, 25, 26-29 (a marker), 30.
    pub byte_17: u8,
    pub byte_21: u8,
    pub byte_24: u8,
    pub byte_25: u8,
    pub marker: [u8; 4],
    pub byte_30: u8,
    /// Byte 31's other flag bits (`4` seen, no visible effect); its bit
    /// `0x01` is whether [`TupletRecord::bracket_points`] are stored.
    pub byte_31: u8,
    /// Stored in the older 44-byte layout, without the final zero byte.
    pub older_layout: bool,
}

impl TupletRecord {
    /// A new record's defaults (the bytes of no visible meaning as in a
    /// real file); the writer fills in the rest
    /// ([`crate::writer::Span::tuplet`]).
    pub(crate) const TEMPLATE: TupletRecord = TupletRecord {
        first_note: 0,
        last_note: 0,
        ratio: (2, 3),
        note_value: NoteValue::Eighth,
        bracket: TupletBracket::Always,
        number: TupletNumber::Count,
        small_number: false,
        bracket_points: None,
        byte_17: 0,
        byte_21: 0,
        byte_24: 1,
        byte_25: 1,
        marker: markers::CLEAR,
        byte_30: 0,
        byte_31: 0,
        older_layout: false,
    };
}

fn decode_record(core: &[u8], extra: Option<[u8; 16]>) -> Option<TupletRecord> {
    let older_layout = core.len() == OLDER_RECORD_LEN;
    if extra.is_some() != (core[31] & EXTENSION_FLAG != 0) {
        return None;
    }
    if core[8..16] != [0xff; 8]
        || core[16] > 1
        || core[32..36] != markers::CLEAR
        || core[36..40] != markers::CLEAR
        || core[40..44] != markers::CLEAR
        || (!older_layout && core[44] != 0x00)
    {
        return None;
    }
    let u32_at = |at: usize| u32::from_le_bytes(core[at..at + 4].try_into().unwrap());
    Some(TupletRecord {
        first_note: u32_at(0),
        last_note: u32_at(4),
        ratio: (core[18], core[19]),
        note_value: NoteValue::from_code(core[20]),
        bracket: TupletBracket::from_code(core[22]),
        number: TupletNumber::from_code(core[23]),
        small_number: core[16] == 1,
        bracket_points: extra.map(|e| {
            let at = |k: usize| i32::from_le_bytes(e[4 * k..4 * k + 4].try_into().unwrap());
            [at(0), at(1), at(2), at(3)]
        }),
        byte_17: core[17],
        byte_21: core[21],
        byte_24: core[24],
        byte_25: core[25],
        marker: core[26..30].try_into().ok()?,
        byte_30: core[30],
        byte_31: core[31] & !EXTENSION_FLAG,
        older_layout,
    })
}

fn encode_record(rec: &TupletRecord) -> Vec<u8> {
    let mut out = vec![0u8; RECORD_LEN];
    out[0..4].copy_from_slice(&rec.first_note.to_le_bytes());
    out[4..8].copy_from_slice(&rec.last_note.to_le_bytes());
    out[8..16].copy_from_slice(&[0xff; 8]);
    out[16] = u8::from(rec.small_number);
    out[17] = rec.byte_17;
    (out[18], out[19]) = rec.ratio;
    out[20] = rec.note_value.to_code();
    out[21] = rec.byte_21;
    out[22] = match rec.bracket {
        TupletBracket::Never => 0,
        TupletBracket::Always => 2,
        TupletBracket::Auto => 3,
        TupletBracket::Other(b) => b,
    };
    out[23] = match rec.number {
        TupletNumber::None => 0,
        TupletNumber::Count => 1,
        TupletNumber::Ratio => 2,
        TupletNumber::Other(b) => b,
    };
    out[24] = rec.byte_24;
    out[25] = rec.byte_25;
    out[26..30].copy_from_slice(&rec.marker);
    out[30] = rec.byte_30;
    out[31] = if rec.bracket_points.is_some() {
        rec.byte_31 | EXTENSION_FLAG
    } else {
        rec.byte_31
    };
    out[32..36].copy_from_slice(&markers::CLEAR);
    out[36..40].copy_from_slice(&markers::CLEAR);
    out[40..44].copy_from_slice(&markers::CLEAR);
    out[44] = 0x00;
    if rec.older_layout {
        out.truncate(OLDER_RECORD_LEN);
    }
    if let Some(points) = rec.bracket_points {
        for v in points {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Decode a `TUPL` chunk's payload; `None` if it doesn't match the record
/// layout exactly.
pub(crate) fn decode(raw: &[u8]) -> Option<Vec<TupletRecord>> {
    decode_in(raw, RECORD_LEN).or_else(|| decode_in(raw, OLDER_RECORD_LEN))
}

/// [`decode`] with records of `record_len` bytes.
fn decode_in(raw: &[u8], record_len: usize) -> Option<Vec<TupletRecord>> {
    let count_bytes: [u8; 4] = raw.get(..HEADER_LEN)?.try_into().ok()?;
    let count = u32::from_le_bytes(count_bytes) as usize;
    let mut body = &raw[HEADER_LEN..];
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        let core = body.get(..record_len)?;
        // Bit 0x01 of byte 31: the 16-byte bracket position follows.
        let (extra, consumed) = if core[31] & EXTENSION_FLAG != 0 {
            let extra: [u8; EXTRA_LEN] = body
                .get(record_len..record_len + EXTRA_LEN)?
                .try_into()
                .ok()?;
            (Some(extra), record_len + EXTRA_LEN)
        } else {
            (None, record_len)
        };
        records.push(decode_record(core, extra)?);
        body = &body[consumed..];
    }
    // Bytes left over past the counted records: not this layout.
    if !body.is_empty() {
        return None;
    }
    Some(records)
}

/// Encode [`TupletRecord`]s as a `TUPL` chunk's bytes (the count, then
/// each record: 45 bytes, 44 in the older layout, 16 more with
/// [`TupletRecord::bracket_points`]).
pub(crate) fn encode(records: &[TupletRecord]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + records.len() * RECORD_LEN);
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    for rec in records {
        out.extend_from_slice(&encode_record(rec));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(note_value: NoteValue, byte_24: u8, marker: [u8; 4], byte_30: u8) -> TupletRecord {
        TupletRecord {
            first_note: 0x0197_1d08,
            last_note: 0x0197_1f28,
            ratio: (2, 3),
            note_value,
            bracket: TupletBracket::Always,
            number: TupletNumber::Count,
            small_number: false,
            bracket_points: None,
            byte_17: 0,
            byte_21: 0,
            byte_24,
            byte_25: 1,
            marker,
            byte_30,
            byte_31: 0,
            older_layout: false,
        }
    }

    #[test]
    fn roundtrips() {
        let records = vec![sample(NoteValue::Eighth, 2, markers::SET, 0x03)];
        let raw = encode(&records);
        assert_eq!(decode(&raw), Some(records));
    }

    #[test]
    fn roundtrips_a_record_with_an_unusual_byte_31_and_no_extension() {
        // As two samples this crate once built: a byte 31 of 4 and no
        // extension, kept verbatim rather than normalized to 0.
        let mut rec = sample(NoteValue::Eighth, 2, markers::SET, 0x03);
        rec.byte_31 = 4;
        let records = vec![rec];
        let raw = encode(&records);
        assert_eq!(raw.len(), HEADER_LEN + RECORD_LEN);
        assert_eq!(decode(&raw), Some(records));
    }

    #[test]
    fn roundtrips_other_ratios_and_display_settings() {
        let mut rec = sample(NoteValue::Sixteenth, 1, markers::CLEAR, 0);
        rec.ratio = (4, 5);
        rec.bracket = TupletBracket::Auto;
        rec.number = TupletNumber::Ratio;
        rec.small_number = true;
        rec.bracket_points = Some([0, -1500, 245, -1319]);
        let raw = encode(&[rec]);
        assert_eq!(raw.len(), HEADER_LEN + RECORD_LEN + EXTRA_LEN);
        assert_eq!(decode(&raw), Some(vec![rec]));
        // `1` for the bracket and `3` for the number draw as `2` and `1`
        // do, but are kept as they are.
        let mut rec = sample(NoteValue::Eighth, 1, markers::CLEAR, 0);
        rec.bracket = TupletBracket::Other(1);
        rec.number = TupletNumber::Other(3);
        assert_eq!(decode(&encode(&[rec])), Some(vec![rec]));
    }

    #[test]
    fn rejects_mismatched_bytes() {
        assert_eq!(decode(&[1, 0, 0, 0, 1, 2, 3, 4, 5]), None);
    }

    #[test]
    fn accepts_zero_records() {
        assert_eq!(decode(&0u32.to_le_bytes()), Some(vec![]));
    }

    #[test]
    fn real_sample_mamma_mia() {
        // From "Mamma Mia" — one of its 12 identical sixteenth-note triplet
        // records (a "3" bracket over 3 notes in PriMus).
        let raw: Vec<u8> = [
            0x01, 0x00, 0x00, 0x00, // count: 1
            0x80, 0xcc, 0x48, 0x01, 0x90, 0xce, 0x48, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x07, 0x00, 0x02, 0x01, 0x01, 0x01, 0xd2, 0xba,
            0xd1, 0xba, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
            0xd1, 0xba, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(decoded.len(), 1);
        let r = decoded[0];
        assert_eq!((r.first_note, r.last_note), (0x0148_cc80, 0x0148_ce90));
        assert_eq!(r.ratio, (2, 3));
        assert_eq!(r.note_value, NoteValue::Sixteenth);
        assert_eq!(r.bracket, TupletBracket::Always);
        assert_eq!(r.number, TupletNumber::Count);
        assert_eq!(r.bracket_points, None);
        assert_eq!(encode(&decoded), raw);
    }

    #[test]
    fn controlled_triplets() {
        // Built in a real PriMus install: eighth triplets (after a leading
        // quarter, twice) and a sixteenth triplet — byte 24 reads 2, 1, 2
        // for the same 3-note shape.
        for (raw, value, byte_24) in [
            (
                [
                    0x01, 0x00, 0x00, 0x00, 0x08, 0x1d, 0x97, 0x01, 0x28, 0x1f, 0x97, 0x01, 0xff,
                    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x06, 0x00,
                    0x02, 0x01, 0x02, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x03, 0x04, 0xd2, 0xba, 0xd1,
                    0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
                ],
                NoteValue::Eighth,
                2,
            ),
            (
                [
                    0x01, 0x00, 0x00, 0x00, 0x70, 0xc3, 0x97, 0x01, 0x90, 0xc5, 0x97, 0x01, 0xff,
                    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x06, 0x00,
                    0x02, 0x01, 0x01, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x04, 0xd2, 0xba, 0xd1,
                    0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
                ],
                NoteValue::Eighth,
                1,
            ),
            (
                [
                    0x01, 0x00, 0x00, 0x00, 0x10, 0xbd, 0x97, 0x01, 0x30, 0xbf, 0x97, 0x01, 0xff,
                    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x07, 0x00,
                    0x02, 0x01, 0x02, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x03, 0x04, 0xd2, 0xba, 0xd1,
                    0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
                ],
                NoteValue::Sixteenth,
                2,
            ),
        ] {
            let decoded = decode(&raw).unwrap();
            assert_eq!(decoded[0].note_value, value);
            assert_eq!(decoded[0].byte_24, byte_24);
            assert_eq!(decoded[0].ratio, (2, 3));
            assert_eq!(decoded[0].byte_31, 4);
            assert_eq!(encode(&decoded), raw.to_vec());
        }
    }

    #[test]
    fn number_only_triplets() {
        // "Every Breath You Take": byte 22 `0` in all its records — the
        // number without a bracket, as PriMus Free draws it.
        let raw: Vec<u8> = [
            0x01, 0x00, 0x00, 0x00, 0x90, 0x68, 0x45, 0x01, 0x20, 0x6b, 0x45, 0x01, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x06, 0x00, 0x00, 0x01,
            0x02, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x03, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
            0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(decoded[0].bracket, TupletBracket::Never);
        assert_eq!(decoded[0].number, TupletNumber::Count);
        assert_eq!(encode(&decoded), raw);
    }

    #[test]
    fn decodes_a_record_with_a_bracket_position() {
        // "Shape of My Heart": an eighth-note triplet whose bracket was
        // placed by hand.
        let raw: Vec<u8> = [
            0x01, 0x00, 0x00, 0x00, // count: 1
            0x98, 0x65, 0x45, 0x01, 0xc8, 0x62, 0x45, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x06, 0x00, 0x02, 0x01, 0x02, 0x01, 0xb2, 0xfa,
            0xb1, 0xfa, 0x03, 0x01, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
            0xd1, 0xba, 0x00, // the bracket's points:
            0xdd, 0xff, 0xff, 0xff, 0xfe, 0xff, 0xff, 0xff, 0x14, 0x00, 0x00, 0x00, 0xa7, 0xff,
            0xff, 0xff,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].bracket_points, Some([-35, -2, 20, -89]));
        assert_eq!(encode(&decoded), raw);
    }

    #[test]
    fn note_value_duration_sixteenths() {
        assert_eq!(NoteValue::Quarter.duration_sixteenths(), Some(4));
        assert_eq!(NoteValue::Eighth.duration_sixteenths(), Some(2));
        assert_eq!(NoteValue::Sixteenth.duration_sixteenths(), Some(1));
        assert_eq!(NoteValue::Unknown(9).duration_sixteenths(), None);
    }
}
