//! Kind 2: crescendo and decrescendo hairpins.
//!
//! Body layout (offsets from the timestamp; 62 bytes). The [`SpanRecord`]
//! field names count from the start of an entry with a leading field, i.e.
//! body offset + 4.
//!
//! | offset | field | meaning |
//! |---|---|---|
//! | 0-3 | `timestamp` | |
//! | 4-7 | | kind `2` |
//! | 8-11 | `start_note_ref` | |
//! | 12-15 | `end_note_ref` | |
//! | 16-27 | `unknown_20_31` | zeros; in a linked pair the last 4 bytes hold the other half's timestamp |
//! | 28-31 | `unknown_32_35` | `ff ff ff ff`; partly replaced in a linked pair (`ff ff 36 00`, `37 00 ff ff`) |
//! | 32-37 | | zero gap: 6 bytes, or 2 with `compact_gap` (everything after moves 4 bytes earlier; 58-byte body) |
//! | 38 | `byte_42` | usually `0xcf` (`0xa5` seen); no visible effect |
//! | 39 | | `0` |
//! | 40 | `direction` | `0` crescendo, `1` decrescendo |
//! | 41-44 | | `CLEAR` |
//! | 45-52 | `unknown_49_56` | two `i32`s shaping the wedge |
//! | 53-57 | `unknown_57_61` | usually zeros; no visible effect |
//! | 58-61 | `width` | a `u32` that varies with the hairpin's length |
//!
//! **Linked pairs**: a hairpin split at a system break is two entries with
//! the same note references, cross-referencing each other's timestamps as
//! above; in one corpus both halves also use the compact gap.
//!
//! **Shape** (`unknown_49_56`, render-tested on real hairpins): two equal
//! values draw a closed wedge scaled by their magnitude within a range
//! (about -1750 to 300 still drew; -2000 and below, or 700 and above, drew
//! nothing); unequal values leave it open or tilted, the larger one setting
//! the tilt. Real files store equal negative values (`-1145`, `-1250`,
//! `-909`).
//!
//! **Width**: `700` for a one-note hairpin and `245` for a two-note one in
//! two controlled samples; no formula known.
//!
//! **Validity**: nonzero bytes in the first 8 of `unknown_20_31` make
//! PriMus reject the file ("unexpected end of file"); changing its last 4
//! bytes, or `unknown_32_35` away from `ff ff ff ff`, without a partner
//! entry makes PriMus draw nothing.
//!
//! PriMus Free stores the same values for every freshly drawn hairpin,
//! whatever its length (`byte_42` `0xcf`, `unknown_49_56` `[210, 210]`,
//! `width` `541`) and lays it out from the notes; written hairpins
//! ([`crate::writer::Span`]) copy them.

use super::*;

/// A hairpin entry's length with a leading field (62-byte body).
pub(super) const RECORD_LEN: usize = 66;

/// A hairpin's direction (byte 44 of its [`SpanRecord`]: `0` crescendo,
/// `1` decrescendo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairpinDirection {
    Crescendo,
    Decrescendo,
    /// Any other byte (not seen).
    Unknown(u8),
}

impl HairpinDirection {
    fn from_byte(byte: u8) -> Self {
        match byte {
            0 => HairpinDirection::Crescendo,
            1 => HairpinDirection::Decrescendo,
            other => HairpinDirection::Unknown(other),
        }
    }

    fn to_byte(self) -> u8 {
        match self {
            HairpinDirection::Crescendo => 0,
            HairpinDirection::Decrescendo => 1,
            HairpinDirection::Unknown(byte) => byte,
        }
    }
}

/// A hairpin (a kind-2 `SPAN` entry). Field names give the byte offsets in
/// an entry with a leading field; the `unknown_*` fields and `byte_42` are
/// kept as stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanRecord {
    /// The entry's leading field (usually `0`, `1`-`6` seen; meaning
    /// unknown); `None` for an entry without one.
    pub leading_field: Option<u32>,
    /// A large, session-local value, most likely an edit timestamp.
    pub timestamp: u32,
    /// The zero gap before `byte_42` is 2 bytes instead of 6, making the
    /// entry 4 bytes shorter. Seen only on both halves of linked pairs;
    /// meaning unknown.
    pub compact_gap: bool,
    /// The first note's [`crate::notes::DecodedNote::identity`].
    pub start_note_ref: u32,
    /// The last note's [`crate::notes::DecodedNote::identity`]
    /// (`start_note_ref` for a hairpin under a single note).
    pub end_note_ref: u32,
    /// Crescendo or decrescendo. See [`HairpinDirection`].
    pub direction: HairpinDirection,
    /// Zeros; in a linked pair the last 4 bytes hold the other half's
    /// timestamp. Nonzero first 8 bytes make PriMus reject the file; nonzero
    /// last 4 without a partner make it draw nothing.
    pub unknown_20_31: [u8; 12],
    /// `ff ff ff ff`; partly replaced in a linked pair (`ff ff 36 00`,
    /// `37 00 ff ff`). Any other value without a partner makes PriMus draw
    /// nothing.
    pub unknown_32_35: [u8; 4],
    /// Usually `0xcf` (`0xa5` seen); no visible effect.
    pub byte_42: u8,
    /// Two `i32`s shaping the wedge: equal values draw a closed wedge
    /// scaled by their magnitude (within a range, else nothing is drawn),
    /// unequal ones leave it open or tilted.
    pub unknown_49_56: [u8; 8],
    /// Usually zeros; no visible effect.
    pub unknown_57_61: [u8; 5],
    /// Varies with the hairpin's length (`700` one note, `245` two notes in
    /// two samples); not otherwise decoded.
    pub width: u32,
}

/// Decode a hairpin body (without leading field): 62 bytes, or 58 with
/// `compact` ([`SpanRecord::compact_gap`]). `None` unless the kind, the zero
/// gap, the zero after `byte_42` and `CLEAR` are where expected.
pub(super) fn decode_hairpin_body(rec: &[u8], compact: bool) -> Option<SpanRecord> {
    let gap_len = if compact { 2 } else { 6 };
    let g = 32 + gap_len; // offset of byte_42, right after the gap
    debug_assert_eq!(rec.len(), g + 24);
    if rec[4..8] != [0x02, 0x00, 0x00, 0x00]
        || !rec[32..g].iter().all(|&b| b == 0)
        || rec[g + 1] != 0x00
        || rec[g + 3..g + 7] != markers::CLEAR
    {
        return None;
    }
    Some(SpanRecord {
        leading_field: None,
        compact_gap: compact,
        timestamp: u32::from_le_bytes(rec[0..4].try_into().ok()?),
        start_note_ref: u32::from_le_bytes(rec[8..12].try_into().ok()?),
        end_note_ref: u32::from_le_bytes(rec[12..16].try_into().ok()?),
        direction: HairpinDirection::from_byte(rec[g + 2]),
        unknown_20_31: rec[16..28].try_into().ok()?,
        unknown_32_35: rec[28..32].try_into().ok()?,
        byte_42: rec[g],
        unknown_49_56: rec[g + 7..g + 15].try_into().ok()?,
        unknown_57_61: rec[g + 15..g + 20].try_into().ok()?,
        width: u32::from_le_bytes(rec[g + 20..g + 24].try_into().ok()?),
    })
}

/// A hairpin's body bytes (without leading field).
pub(super) fn encode_hairpin_body(rec: &SpanRecord) -> Vec<u8> {
    let gap_len = if rec.compact_gap { 2 } else { 6 };
    let g = 32 + gap_len;
    let mut out = vec![0u8; g + 24];
    out[0..4].copy_from_slice(&rec.timestamp.to_le_bytes());
    out[4..8].copy_from_slice(&[0x02, 0x00, 0x00, 0x00]);
    out[8..12].copy_from_slice(&rec.start_note_ref.to_le_bytes());
    out[12..16].copy_from_slice(&rec.end_note_ref.to_le_bytes());
    out[16..28].copy_from_slice(&rec.unknown_20_31);
    out[28..32].copy_from_slice(&rec.unknown_32_35);
    // out[32..g] stays zero (the gap).
    out[g] = rec.byte_42;
    out[g + 1] = 0x00;
    out[g + 2] = rec.direction.to_byte();
    out[g + 3..g + 7].copy_from_slice(&markers::CLEAR);
    out[g + 7..g + 15].copy_from_slice(&rec.unknown_49_56);
    out[g + 15..g + 20].copy_from_slice(&rec.unknown_57_61);
    out[g + 20..g + 24].copy_from_slice(&rec.width.to_le_bytes());
    out
}
