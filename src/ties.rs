//! The `TIES` chunk: one record per tie of a voice (`VOIC` -> ... ->
//! `TIES`), read publicly through [`crate::PriDocument::voice_ties`] as
//! [`crate::ResolvedTie`]s. PriMus draws ties from this chunk, not from the
//! notes' own `ELST` tie markers.
//!
//! # Layout
//!
//! ```text
//! 0-3   count: u32 LE, number of records
//! 4-7   split_pairs: u32 LE, number of split ties (see below)
//! then `count` records:
//!   0-3    lead: `00 00 <lead_flags> 00`
//!   4-7    start_identity: u32 LE
//!   8-11   end_identity: u32 LE
//!   12     tone_count: u8 (k)
//!   13-15  `00 00 00`
//!   then k tone groups, 3 bytes each: start_tone, end_tone, flags,
//!   plus 8 more bytes (four i16 LE) when flags & 0x40
//! then optionally 4 more bytes (see below)
//! ```
//!
//! In older files the chunk is directly followed by the next voice's
//! `VOIC` tag; when that voice is the first of another staff, the 4 bytes
//! before it (that staff's voice count) end up at the end of this chunk
//! ([`trailer`]). Newer files put `FORM`/`VFRM`/`SLCT` chunks in between,
//! and the chunk ends after the last record. The layout consumes every
//! real `TIES` chunk exactly.
//!
//! # Records
//!
//! - `start_identity` / `end_identity` are note identities (as
//!   [`crate::notes::DecodedNote::identity`]). For a single-tone tie the
//!   end is the start's next note, same pitch; for a chord tie it is the
//!   same pitch in the next chord.
//! - `k` is the number of tied chord tones (`1` for a plain note). Each
//!   group's `start_tone` / `end_tone` are chord-tone indices, usually
//!   `(0, 0)`, `(1, 1)`, ...; crossed pairs occur. Group `flags` is
//!   `0x00` or `0x08` (in chords the top tone has `0x08`: plausibly the
//!   curve direction, not confirmed). Bit `0x40` adds four `i16`s,
//!   plausibly curve control points, exposed raw as [`TieTone::shape`].
//!   `k = 0` occurs once in real files.
//!
//! # Split ties
//!
//! `lead_flags` `0x05` and `0x09` mark one tie stored as two records:
//!
//! - `0x05` (first half): `start_identity` is the real start note,
//!   `end_identity` the **record index** of the second half.
//! - `0x09` (second half): `start_identity` is the **record index** of the
//!   first half, `end_identity` the real end note.
//!
//! Partners always point at each other, and `split_pairs` equals the number
//! of `0x05` records. The end note is at the start of a measure in every
//! sample; why PriMus splits a tie is unknown. [`TieRecord::split`] exposes
//! the pairing.
//!
//! # Not decoded
//!
//! - `lead_flags` `0x11`, `0x21`, `0x80` (a few records): one identity is
//!   `0` or doesn't resolve. Exposed raw.
//! - Tone-group `flags` beyond the direction guess, and the `0x40` shape
//!   values.

/// One decoded tie record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TieRecord {
    /// Identity of the note the tie starts from — or, for the second half
    /// of a split tie, the record index of its first half (see
    /// [`TieRecord::split`]).
    pub start_identity: u32,
    /// Identity of the note the tie continues into — or, for the first half
    /// of a split tie, the record index of its second half.
    pub end_identity: u32,
    /// Byte 2 of the record's lead: `0x00` for an ordinary tie, `0x05`/`0x09`
    /// for the two halves of a split tie; others are undecoded.
    pub lead_flags: u8,
    /// One entry per tied chord tone — a single entry for a plain note.
    pub tones: Vec<TieTone>,
}

/// One tied tone of a tie: which chord tone at the start note is tied to
/// which at the end note (`0` / `0` for a plain note).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TieTone {
    /// Chord-tone index at the start note (`0` for a plain note).
    pub start_tone: u8,
    /// Chord-tone index at the end note.
    pub end_tone: u8,
    /// Raw flags: `0x08` plausibly the curve direction, `0x40` means
    /// [`TieTone::shape`] is present.
    pub flags: u8,
    /// Four raw `i16`s stored when `flags & 0x40` — plausibly curve
    /// control points; not decoded.
    pub shape: Option<[i16; 4]>,
}

/// Which half of a split tie (one tie stored as two records) a record is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitHalf {
    /// First half: `start_identity` is a real note; the second half is
    /// record `partner` of the same chunk.
    First { partner: usize },
    /// Second half: `end_identity` is a real note; the first half is record
    /// `partner` of the same chunk.
    Second { partner: usize },
}

const SPLIT_FIRST: u8 = 0x05;
const SPLIT_SECOND: u8 = 0x09;
const SHAPE_FLAG: u8 = 0x40;
/// Record length before its tone groups.
const RECORD_FIXED_LEN: usize = 16;

impl TieRecord {
    /// Whether this record is half of a split tie, and where its partner is.
    pub fn split(&self) -> Option<SplitHalf> {
        match self.lead_flags {
            SPLIT_FIRST => Some(SplitHalf::First {
                partner: self.end_identity as usize,
            }),
            SPLIT_SECOND => Some(SplitHalf::Second {
                partner: self.start_identity as usize,
            }),
            _ => None,
        }
    }
}

fn u32_at(bytes: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(pos..pos + 4)?.try_into().ok()?,
    ))
}

/// Decodes a voice's raw `TIES` chunk bytes (count and everything after
/// it). `None` unless every byte is accounted for (allowing the trailing
/// `u32` of older files), `split_pairs` matches, and every split half's
/// partner points back. [`encode`] reproduces everything but the trailing
/// `u32` (see [`trailer`]).
pub(crate) fn decode(raw: &[u8]) -> Option<Vec<TieRecord>> {
    let count = u32_at(raw, 0)? as usize;
    let split_pairs = u32_at(raw, 4)? as usize;
    let mut pos = 8;
    let mut out = Vec::with_capacity(count.min(raw.len() / RECORD_FIXED_LEN));
    for _ in 0..count {
        let record = raw.get(pos..pos + RECORD_FIXED_LEN)?;
        if record[0..2] != [0, 0] || record[3] != 0 || record[13..16] != [0, 0, 0] {
            return None;
        }
        pos += RECORD_FIXED_LEN;
        let mut tones = Vec::with_capacity(record[12] as usize);
        for _ in 0..record[12] {
            let group = raw.get(pos..pos + 3)?;
            pos += 3;
            let shape = if group[2] & SHAPE_FLAG != 0 {
                let bytes = raw.get(pos..pos + 8)?;
                pos += 8;
                Some(std::array::from_fn(|i| {
                    i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]])
                }))
            } else {
                None
            };
            tones.push(TieTone {
                start_tone: group[0],
                end_tone: group[1],
                flags: group[2],
                shape,
            });
        }
        out.push(TieRecord {
            start_identity: u32_at(record, 4)?,
            end_identity: u32_at(record, 8)?,
            lead_flags: record[2],
            tones,
        });
    }
    if !matches!(raw.len() - pos, 0 | 4) {
        return None;
    }
    let splits_consistent = out.iter().enumerate().all(|(i, tie)| match tie.split() {
        Some(SplitHalf::First { partner }) => {
            out.get(partner).and_then(TieRecord::split) == Some(SplitHalf::Second { partner: i })
        }
        Some(SplitHalf::Second { partner }) => {
            out.get(partner).and_then(TieRecord::split) == Some(SplitHalf::First { partner: i })
        }
        None => true,
    });
    let first_halves = out.iter().filter(|t| t.lead_flags == SPLIT_FIRST).count();
    (splits_consistent && first_halves == split_pairs).then_some(out)
}

/// Encodes tie records as raw `TIES` chunk bytes, the inverse of
/// [`decode`] without the optional trailing `u32` (append [`trailer`] to
/// reproduce the original). `split_pairs` is computed from the records and
/// each group's `0x40` flag follows whether [`TieTone::shape`] is set.
pub(crate) fn encode(ties: &[TieRecord]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(ties.len() as u32).to_le_bytes());
    let split_pairs = ties.iter().filter(|t| t.lead_flags == SPLIT_FIRST).count() as u32;
    out.extend_from_slice(&split_pairs.to_le_bytes());
    for tie in ties {
        out.extend_from_slice(&[0, 0, tie.lead_flags, 0]);
        out.extend_from_slice(&tie.start_identity.to_le_bytes());
        out.extend_from_slice(&tie.end_identity.to_le_bytes());
        out.push(tie.tones.len() as u8);
        out.extend_from_slice(&[0, 0, 0]);
        for tone in &tie.tones {
            let flags = match tone.shape {
                Some(_) => tone.flags | SHAPE_FLAG,
                None => tone.flags & !SHAPE_FLAG,
            };
            out.extend_from_slice(&[tone.start_tone, tone.end_tone, flags]);
            for v in tone.shape.iter().flatten() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    out
}

/// The bytes of a raw `TIES` chunk past its last record: the staff voice
/// count older files carry before the next staff's first `VOIC`, or
/// nothing. `None` if the chunk doesn't [`decode`].
pub(crate) fn trailer(raw: &[u8]) -> Option<&[u8]> {
    let len = encode(&decode(raw)?).len();
    raw.get(len..)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(start_identity: u32, end_identity: u32, flags: u8) -> TieRecord {
        TieRecord {
            start_identity,
            end_identity,
            lead_flags: 0,
            tones: vec![TieTone {
                start_tone: 0,
                end_tone: 0,
                flags,
                shape: None,
            }],
        }
    }

    fn from_hex(hex: &str) -> Vec<u8> {
        let hex: String = hex.split_whitespace().collect();
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn rejects_mismatched_bytes() {
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[1, 0, 0, 0, 0, 0, 0, 0]), None); // count=1, but no record follows
        assert_eq!(decode(&[0, 0, 0, 0, 0, 0, 0, 0, 0]), None); // stray byte
        assert_eq!(decode(&[0, 0, 0, 0, 1, 0, 0, 0]), None); // split_pairs=1, but no records
    }

    #[test]
    fn accepts_zero_records() {
        assert_eq!(decode(&[0, 0, 0, 0, 0, 0, 0, 0]), Some(vec![]));
        let with_trailer = [0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0];
        assert_eq!(decode(&with_trailer), Some(vec![]));
        assert_eq!(trailer(&with_trailer), Some(&[2, 0, 0, 0][..]));
        assert_eq!(encode(&[]), vec![0; 8]);
    }

    /// Every real sample below must re-encode to its own bytes (plus the
    /// trailer, where it has one).
    fn assert_roundtrips(raw: &[u8]) {
        let mut encoded = encode(&decode(raw).unwrap());
        encoded.extend_from_slice(trailer(raw).unwrap());
        assert_eq!(encoded, raw);
    }

    /// Real bytes captured from "Sombody that...GO, ´23.pri" voice 13 (Groove
    /// corpus) — a single tie, followed by the pre-`VOIC` `u32` (`1`).
    #[test]
    fn real_sample_single_tie() {
        #[rustfmt::skip]
        let raw: [u8; 31] = [
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x70, 0xde, 0x51, 0x01,
            0xe8, 0x9b, 0x3b, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x01, 0x00, 0x00, 0x00,
        ];
        assert_eq!(
            decode(&raw).unwrap(),
            vec![plain(22_142_576, 20_683_752, 0x08)]
        );
        assert_roundtrips(&raw);
    }

    /// Real bytes captured from "Avengers GO ´25.pri" voice 0 (Groove corpus)
    /// — one ordinary tie between the two halves of a split tie. Record 0
    /// (`0x05`) points at record 2 and record 2 (`0x09`) points back at
    /// record 0; the header's split-pair count is 1.
    #[test]
    fn real_sample_split_tie() {
        #[rustfmt::skip]
        let raw: [u8; 69] = [
            0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0xd0, 0xd7, 0xd2, 0x01,
            0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0xc0,
            0xd5, 0xd2, 0x01, 0xb8, 0xd4, 0xd2, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00,
            0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc8, 0xd6, 0xd2, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x08, 0x01, 0x00, 0x00, 0x00,
        ];
        let records = decode(&raw).unwrap();
        assert_roundtrips(&raw);
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].start_identity, 30_595_024);
        assert_eq!(records[0].split(), Some(SplitHalf::First { partner: 2 }));
        assert_eq!(records[1], plain(30_594_496, 30_594_232, 0x08));
        assert_eq!(records[2].end_identity, 30_594_760);
        assert_eq!(records[2].split(), Some(SplitHalf::Second { partner: 0 }));

        // A split half whose partner doesn't point back is rejected.
        let mut broken = raw;
        broken[16] = 1;
        assert_eq!(decode(&broken), None);
    }

    /// Real bytes captured from PriMus's bundled "Welkom.pri" (a newer file:
    /// `FORM` follows, so no trailing `u32`) — a two-tone chord tie, then an
    /// ordinary one.
    #[test]
    fn real_sample_chord_tie() {
        let raw = from_hex(
            "02000000 00000000 00000000 f0273e01 40293e01 02 000000 000000 010108
             00000000 902a3e01 c82b3e01 01 000000 000008",
        );
        let records = decode(&raw).unwrap();
        assert_roundtrips(&raw);
        assert_eq!(
            records[0].tones,
            vec![
                TieTone {
                    start_tone: 0,
                    end_tone: 0,
                    flags: 0x00,
                    shape: None
                },
                TieTone {
                    start_tone: 1,
                    end_tone: 1,
                    flags: 0x08,
                    shape: None
                },
            ]
        );
        assert_eq!(records[1], plain(0x013e_2a90, 0x013e_2bc8, 0x08));
    }

    /// Real bytes captured from PriMus's bundled "Beethoven-Beispielseite.pri"
    /// — a tone group with the `0x40` flag and its four `i16`s.
    #[test]
    fn real_sample_tie_with_shape() {
        let raw = from_hex(
            "01000000 00000000 00001100 08c48301 00000000 01 000000 000048 6600cb0192ff58fc",
        );
        let records = decode(&raw).unwrap();
        assert_roundtrips(&raw);
        assert_eq!(records[0].lead_flags, 0x11);
        assert_eq!(records[0].tones[0].shape, Some([102, 459, -110, -936]));
    }
}
