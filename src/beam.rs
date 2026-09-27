//! The `BEAM` chunk: one record per beam of a voice (`VOIC` -> ... ->
//! `BEAM`), read publicly through [`crate::PriDocument::voice_beams`] as
//! [`crate::ResolvedBeam`]s.
//!
//! # Layout
//!
//! ```text
//! 0-3   count: u32 LE, number of records
//! 4-7   header: u32 LE, always 0
//! then `count` records:
//!   0-3    start_identity: u32 LE, the first note's identity
//!   4-7    end_identity: u32 LE, the last note's identity
//!   8-15   0xff x8
//!   16-18  tail: 3 bytes, usually `00 00 00` (see below)
//!   19-20  style: 2 bytes (unknown)
//!   21-22  `00 00`
//!   23-30  only if tail[2] & 0x08: two i32 LE beam-end heights
//! ```
//!
//! A chunk with no beams is `count = 0` plus the header. The layout
//! consumes every real `BEAM` chunk exactly.
//!
//! # Meaning
//!
//! - A record joins its first and last note (identities as in
//!   [`crate::notes::DecodedNote::identity`]); a beam over three or more
//!   notes is one first-to-last record. An end can also be a rest.
//! - PriMus beams short notes by itself: removing every record changes
//!   nothing visible unless heights were stored, and then only moves those
//!   beams back to their default position. `BEAM` records the beams as
//!   drawn, with any manual placement.
//! - The heights are the vertical positions of the beam's start and end
//!   (y grows downward; reference point and unit not confirmed). Moving
//!   them redraws the beam there.
//! - `tail[2]` bits `0x01` / `0x02` fan the beam, opening or closing
//!   ([`FanBeam`], a paid-edition feature). The record must span a group
//!   PriMus beams; over only part of one it changes nothing.
//!
//! # Unknown fields
//!
//! - `style` byte 0 is `0`, `1` or `2`, byte 1 is `1`, `2` or `3`; not the
//!   beam count. PriMus Free writes `01 01`.
//! - `tail[0]` is `1` on beams over grace notes and `2` over cue-size
//!   notes (`0` elsewhere): seemingly the beamed notes' size. `tail[1]` is
//!   always `0`; `tail[2]` bit `0x04` is undecoded.

/// One decoded beam: a first and a last note (referenced by their own
/// [`crate::notes::DecodedNote::identity`]) joined by a beam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamRecord {
    /// Identity of the first note under the beam.
    pub start_identity: u32,
    /// Identity of the last note under the beam — not necessarily the very
    /// next decoded note: a beam over 3+ notes is one record.
    pub end_identity: u32,
    /// The 3-byte tail after the `ff x8` marker, without byte 2's bit
    /// `0x08` (stored when [`BeamRecord::heights`] is); bits `0x01`/`0x02`
    /// of byte 2 fan the beam ([`BeamRecord::fan`]).
    pub tail: [u8; 3],
    /// Raw 2-byte field after the tail (meaning unknown).
    pub style: [u8; 2],
    /// Vertical positions of the beam's start and end (y grows downward,
    /// unit not confirmed), when stored.
    pub heights: Option<(i32, i32)>,
}

const MARKER: [u8; 8] = [0xff; 8];
/// Record length without the optional heights.
const RECORD_LEN: usize = 23;
const HEIGHTS_FLAG: u8 = 0x08;
const FAN_OPENING: u8 = 0x01;
const FAN_CLOSING: u8 = 0x02;

/// A fanned ("feathered") beam: its secondary beams spread out from, or
/// close in to, a point. Displayed by PriMus's paid editions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FanBeam {
    /// Narrow at the first note, wide at the last (accelerando).
    Opening,
    /// Wide at the first note, narrow at the last (ritardando).
    Closing,
}

impl BeamRecord {
    /// A beam from note `start` to note `end` (identities), as PriMus Free
    /// stores one it beams itself.
    pub(crate) fn new(start: u32, end: u32) -> BeamRecord {
        BeamRecord { start_identity: start, end_identity: end, tail: [0; 3], style: [1, 1], heights: None }
    }

    /// The beam's fan, if it's fanned.
    pub fn fan(&self) -> Option<FanBeam> {
        match self.tail[2] & (FAN_OPENING | FAN_CLOSING) {
            FAN_OPENING => Some(FanBeam::Opening),
            FAN_CLOSING => Some(FanBeam::Closing),
            _ => None,
        }
    }

    /// This beam fanned as `fan` says (`None`: not fanned).
    pub fn with_fan(self, fan: Option<FanBeam>) -> BeamRecord {
        let mut tail = self.tail;
        tail[2] = tail[2] & !(FAN_OPENING | FAN_CLOSING)
            | match fan {
                Some(FanBeam::Opening) => FAN_OPENING,
                Some(FanBeam::Closing) => FAN_CLOSING,
                None => 0,
            };
        BeamRecord { tail, ..self }
    }
}
/// The chunk header after the count — `0` in every real file checked.
const HEADER: u32 = 0;

fn u32_at(bytes: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(pos..pos + 4)?.try_into().ok()?,
    ))
}

/// Decodes a voice's raw `BEAM` chunk bytes (count and everything after
/// it). `None` unless the whole chunk matches the layout exactly (header
/// `0`, every byte accounted for, every `ff x8` marker in place), so
/// [`encode`] reproduces any accepted chunk byte for byte.
pub(crate) fn decode(raw: &[u8]) -> Option<Vec<BeamRecord>> {
    let count = u32_at(raw, 0)? as usize;
    if u32_at(raw, 4)? != HEADER {
        return None;
    }
    let mut pos = 8;
    let mut out = Vec::with_capacity(count.min(raw.len() / RECORD_LEN));
    for _ in 0..count {
        let record = raw.get(pos..pos + RECORD_LEN)?;
        if record[8..16] != MARKER || record[21..23] != [0, 0] {
            return None;
        }
        let mut tail: [u8; 3] = record[16..19].try_into().unwrap();
        pos += RECORD_LEN;
        let has_heights = tail[2] & HEIGHTS_FLAG != 0;
        tail[2] &= !HEIGHTS_FLAG;
        let heights = if has_heights {
            let start = u32_at(raw, pos)? as i32;
            let end = u32_at(raw, pos + 4)? as i32;
            pos += 8;
            Some((start, end))
        } else {
            None
        };
        out.push(BeamRecord {
            start_identity: u32_at(record, 0)?,
            end_identity: u32_at(record, 4)?,
            tail,
            style: [record[19], record[20]],
            heights,
        });
    }
    (pos == raw.len()).then_some(out)
}

/// Encodes beam records as raw `BEAM` chunk bytes, the exact inverse of
/// [`decode`]. Bit `0x08` of `tail[2]` is written to match whether
/// [`BeamRecord::heights`] is set, so the chunk always re-reads correctly.
pub(crate) fn encode(records: &[BeamRecord]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + records.len() * (RECORD_LEN + 8));
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    out.extend_from_slice(&HEADER.to_le_bytes());
    for rec in records {
        out.extend_from_slice(&rec.start_identity.to_le_bytes());
        out.extend_from_slice(&rec.end_identity.to_le_bytes());
        out.extend_from_slice(&MARKER);
        let mut tail = rec.tail;
        if rec.heights.is_some() {
            tail[2] |= HEIGHTS_FLAG;
        }
        out.extend_from_slice(&tail);
        out.extend_from_slice(&rec.style);
        out.extend_from_slice(&[0, 0]);
        if let Some((start, end)) = rec.heights {
            out.extend_from_slice(&start.to_le_bytes());
            out.extend_from_slice(&end.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_mismatched_bytes() {
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[1, 0, 0, 0, 0, 0, 0, 0]), None); // count=1, but no record follows
        assert_eq!(decode(&[0, 0, 0, 0, 1, 0, 0, 0]), None); // nonzero header
        assert_eq!(decode(&[0, 0, 0, 0, 0, 0, 0, 0, 0]), None); // stray byte
    }

    #[test]
    fn accepts_zero_records() {
        assert_eq!(decode(&[0, 0, 0, 0, 0, 0, 0, 0]), Some(vec![]));
        assert_eq!(encode(&[]), vec![0; 8]);
    }

    #[test]
    fn encode_derives_the_heights_flag() {
        let mut rec = BeamRecord {
            start_identity: 1,
            end_identity: 2,
            tail: [0; 3],
            style: [1, 2],
            heights: Some((5, -5)),
        };
        let raw = encode(&[rec]);
        assert_eq!(raw[8 + 18] & HEIGHTS_FLAG, HEIGHTS_FLAG);
        assert_eq!(decode(&raw), Some(vec![rec]));
        rec.heights = None;
        assert_eq!(decode(&encode(&[rec])), Some(vec![rec]));
    }

    /// Real bytes captured from "Sombody that...GO, ´23.pri" voice 13 — a
    /// small chunk from the Groove corpus whose identities resolve to notes
    /// of an eighth or shorter.
    #[test]
    fn real_sample_two_beam_links() {
        #[rustfmt::skip]
        let raw: [u8; 54] = [
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd8, 0xd1, 0xcd, 0x01, 0xe0, 0xd2, 0xcd, 0x01,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0xa0,
            0x81, 0x52, 0x01, 0xa8, 0x82, 0x52, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00,
            0x00, 0x00, 0x01, 0x02, 0x00, 0x00,
        ];
        let records = decode(&raw).unwrap();
        assert_eq!(encode(&records), raw);
        assert_eq!(
            records,
            vec![
                BeamRecord {
                    start_identity: 30_265_816,
                    end_identity: 30_266_080,
                    tail: [0, 0, 0],
                    style: [1, 1],
                    heights: None,
                },
                BeamRecord {
                    start_identity: 22_184_352,
                    end_identity: 22_184_616,
                    tail: [0, 0, 0],
                    style: [1, 2],
                    heights: None,
                },
            ]
        );
    }

    /// Real bytes captured from PriMus's bundled "EnglischeSuite3.pri"
    /// voice 2 (first 5 of 14 records, count patched to 5) — records 4 and
    /// 5 carry beam heights (record 4's: `16 02 00 00 43 01 00 00`).
    #[test]
    fn real_sample_with_heights() {
        let hex = "050000000000000060ed760208a07802ffffffffffffffff00000001020000\
                   500a3601280f3601ffffffffffffffff0000000102000020103601f8143601\
                   ffffffffffffffff00000001020000f0153601e0173601ffffffffffffffff\
                   000008010200001602000043010000d8183601c81a3601ffffffffffffffff\
                   000008010200005801000061010000";
        let raw: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let records = decode(&raw).unwrap();
        assert_eq!(encode(&records), raw);
        assert_eq!(records.len(), 5);
        assert_eq!(
            records[..3].iter().map(|r| r.heights).collect::<Vec<_>>(),
            vec![None; 3]
        );
        assert_eq!(records[3].heights, Some((534, 323)));
        assert_eq!(records[3].start_identity, 0x0136_15f0);
        assert_eq!(records[3].end_identity, 0x0136_17e0);
        assert_eq!(records[4].heights, Some((344, 353)));
        assert_eq!(records[4].start_identity, 0x0136_18d8);
        assert!(records.iter().all(|r| r.style == [1, 2]));
    }

    #[test]
    fn fan_bits() {
        // The showcase's opening fan: heights stored, fan bit 0x01.
        let r = BeamRecord {
            start_identity: 1,
            end_identity: 2,
            tail: [0, 0, 9],
            style: [1, 1],
            heights: Some((-1070, -1070)),
        };
        assert_eq!(r.fan(), Some(FanBeam::Opening));
        let closing = r.with_fan(Some(FanBeam::Closing));
        assert_eq!(
            (closing.tail, closing.fan()),
            ([0, 0, 10], Some(FanBeam::Closing))
        );
        assert_eq!(closing.with_fan(None).tail, [0, 0, 8]);
    }
}
