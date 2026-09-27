//! The `VCBA` chunk: each voice's per-measure table (`VOIC` -> `VCBA` ->
//! `ELST` -> ...), right before its element list.
//!
//! # Layout
//!
//! A 4-byte header, one 12-byte record per boundary between two measures,
//! and an 8-byte trailer. The table is offset by one against the measures:
//!
//! | Part    | Bytes | Content |
//! |---------|-------|---------|
//! | header  | 0-3   | measure 0's length in ticks (`u32`) |
//! | record `k` | 0  | measure `k`'s element count (`value`) |
//! |         | 1     | `0x00` |
//! |         | 2     | the voice's stem direction ([`crate::VoiceStems`]: `0` up, `1` down, `2` auto) |
//! |         | 3-6   | a marker ([`markers::SET`] or [`markers::CLEAR`]; both occur, even alternating within one table; meaning unknown) |
//! |         | 7     | `0x00` |
//! |         | 8-9   | measure `k + 1`'s length in ticks (`u16`) |
//! |         | 10-11 | `0x00 0x00` |
//! | trailer | 0-7   | the first 8 bytes of one more record: the last measure's count, `0x00`, stem byte, marker, `0x00` |
//!
//! So a voice with `n` measures has `n - 1` records
//! ([`VoiceEvents::measure_count`]), and its measure lengths are the header
//! followed by every record's `measure_ticks`
//! ([`VoiceEvents::effective_measure_ticks`]); ticks are 960 per quarter
//! note. The count always matches the document-wide measure table in
//! `VOBJ` ([`crate::measures`]).
//!
//! - `value` is `0` for an empty (all-rest) measure, otherwise the number
//!   of notes and rests notated in it (adding one note to an empty measure
//!   turns `0` into `1`).
//! - A length of `0` means the measure hasn't been given one yet (PriMus's
//!   templates store `0` for their empty measures); it then has its time
//!   signature's full length.
//! - The header is measure 0's length in every piece, so a pickup shows up
//!   as a short header.
//!
//! [`encode`] reproduces every real table byte for byte.

use crate::markers;
pub(crate) const RECORD_LEN: usize = 12;
pub(crate) const HEADER_LEN: usize = 4;


/// One `VCBA` record: record `k` sits on the boundary between measures
/// `k` and `k + 1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasureRecord {
    /// Measure `k`'s element count: 0 for an empty measure, otherwise the
    /// number of notes and rests notated in it.
    pub value: u8,
    /// The voice's stem direction (offset 2; see [`crate::VoiceStems`]),
    /// stored with every record.
    pub stems: u8,
    /// The marker at offsets 3-6 (either of two values).
    pub marker: [u8; 4],
    /// Measure `k + 1`'s length in ticks (960 ticks per quarter note).
    pub measure_ticks: u16,
}

/// A decoded `VCBA` chunk: the header (measure 0's length), one record per
/// measure boundary, and the trailer (the last measure's element count,
/// stem byte and marker).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceEvents {
    pub header: [u8; HEADER_LEN],
    pub records: Vec<MeasureRecord>,
    pub trailer: Vec<u8>,
}

impl VoiceEvents {
    /// Number of measures in this voice: one more than the records.
    pub fn measure_count(&self) -> usize {
        self.records.len() + 1
    }

    /// The first measure's (measure 0's) length in ticks (960 per quarter
    /// note), from the table's 4-byte header — a pickup's own length in a
    /// piece that opens with one.
    pub fn measure_1_ticks(&self) -> u32 {
        u32::from_le_bytes(self.header)
    }

    /// Each measure's length in ticks: the header, then every record's
    /// `measure_ticks`. `0` for a measure that hasn't been given a length.
    pub fn effective_measure_ticks(&self) -> Vec<u32> {
        std::iter::once(self.measure_1_ticks())
            .chain(self.records.iter().map(|r| u32::from(r.measure_ticks)))
            .collect()
    }

}

/// Decode a `VCBA` chunk's raw payload (the bytes between the `VCBA` and
/// `ELST` tags). `None` if the bytes don't match the record shape (stem
/// byte above `2`, unknown marker, non-zero padding).
pub(crate) fn decode(raw: &[u8]) -> Option<VoiceEvents> {
    let header = raw.get(..HEADER_LEN)?.try_into().ok()?;
    let body = &raw[HEADER_LEN..];
    let (chunks, remainder) = body.as_chunks::<RECORD_LEN>();
    let mut records = Vec::with_capacity(chunks.len());
    for rec in chunks {
        if rec[1] != 0x00
            || rec[2] > 0x02
            || (rec[3..7] != markers::SET && rec[3..7] != markers::CLEAR)
            || rec[7] != 0x00
            || rec[10] != 0x00
            || rec[11] != 0x00
        {
            return None;
        }
        records.push(MeasureRecord {
            value: rec[0],
            stems: rec[2],
            marker: rec[3..7].try_into().ok()?,
            measure_ticks: u16::from_le_bytes([rec[8], rec[9]]),
        });
    }
    let trailer = remainder.to_vec();
    Some(VoiceEvents {
        header,
        records,
        trailer,
    })
}

/// Encode [`VoiceEvents`] as a `VCBA` chunk's bytes (header, records,
/// trailer) — every real chunk re-encodes byte for byte.
pub(crate) fn encode(events: &VoiceEvents) -> Vec<u8> {
    let mut out =
        Vec::with_capacity(HEADER_LEN + events.records.len() * RECORD_LEN + events.trailer.len());
    out.extend_from_slice(&events.header);
    for rec in &events.records {
        out.extend_from_slice(&[rec.value, 0x00, rec.stems]);
        out.extend_from_slice(&rec.marker);
        out.push(0x00);
        out.extend_from_slice(&rec.measure_ticks.to_le_bytes());
        out.extend_from_slice(&[0x00, 0x00]);
    }
    out.extend_from_slice(&events.trailer);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(value: u8, stems: u8, measure_ticks: u16) -> MeasureRecord {
        MeasureRecord { value, stems, marker: markers::SET, measure_ticks }
    }

    #[test]
    fn roundtrips() {
        let events = VoiceEvents {
            header: [0xc0, 0x03, 0x00, 0x00],
            records: vec![
                rec(1, 2, 3840),
                rec(0, 2, 3840),
                rec(0, 2, 3840),
                rec(0, 2, 3840),
            ],
            trailer: vec![0; 8],
        };
        let raw = encode(&events);
        assert_eq!(decode(&raw), Some(events));
    }

    #[test]
    fn rejects_mismatched_bytes() {
        assert_eq!(
            decode(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]),
            None
        );
    }

    #[test]
    fn real_sample_shape() {
        // From an actual PriMus-saved file (Avengers): header = 3840 ticks
        // (one 4/4 measure), then a populated measure record.
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x01, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(encode(&decoded), raw);
        assert_eq!(decoded.measure_1_ticks(), 3840);
        assert_eq!(
            decoded.records,
            vec![rec(1, 2, 3840)]
        );
    }

    #[test]
    fn pickup_measure_ticks() {
        // From a real hymn arrangement with a one-eighth-note pickup measure.
        let raw: Vec<u8> = [
            0xe0, 0x01, 0x00, 0x00, // header: 480 (one eighth note)
            0x01, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0xe0, 0x01, 0x00, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(decoded.measure_1_ticks(), 480);
        assert_eq!(decoded.records[0].measure_ticks, 480);
    }

    #[test]
    fn accepts_a_meter_change_mid_piece() {
        // From a real piece (Shape of My Heart) with one 2/4 measure amid
        // otherwise-4/4 measures: the record at that measure's index reads
        // 1920 ticks (one 2/4 measure) instead of the usual 3840.
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x04, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00,
            0x00, // measure: 3840 ticks
            0x01, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x80, 0x07, 0x00,
            0x00, // measure: 1920 ticks
            0x04, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00,
            0x00, // measure: 3840 ticks
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        let ticks: Vec<u16> = decoded.records.iter().map(|r| r.measure_ticks).collect();
        assert_eq!(ticks, vec![3840, 1920, 3840]);
    }

    #[test]
    fn accepts_the_alternate_magic() {
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x01, 0x00, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x0f, 0x00, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(decoded.records[0].marker, markers::CLEAR);
        assert_eq!(encode(&decoded), raw);
    }

    #[test]
    fn accepts_the_alternate_offset_2_value() {
        // From a real single-instrument hymn part.
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x03, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(
            decoded.records,
            vec![rec(3, 1, 3840)]
        );
    }

    #[test]
    fn accepts_the_third_offset_2_value() {
        // First record of "Alle Jahre wieder.pri" voice 0 (Columbussoft
        // corpus), a staff's first voice (stem byte `0`).
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x04, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00, 0x00,
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(
            decoded.records,
            vec![rec(4, 0, 3840)]
        );
    }

    #[test]
    fn rejects_an_unknown_offset_2_value() {
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, 0x03, 0x00, 0x03, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f,
            0x00, 0x00,
        ]
        .to_vec();
        assert_eq!(decode(&raw), None);
    }

    #[test]
    fn effective_measure_ticks_starts_with_the_header() {
        // From a real hymn ("Auf dem Berge, da wehet der Wind", 6/8): a
        // two-sixteenth-note anacrusis PriMus itself numbers measure 0,
        // header 480, followed by full 6/8 measures at 2880 each.
        let raw: Vec<u8> = [
            0xe0, 0x01, 0x00, 0x00, // header: 480
            0x04, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x40, 0x0b, 0x00, 0x00, // 2880
            0x03, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x40, 0x0b, 0x00, 0x00, // 2880
            0x02, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x40, 0x0b, 0x00, 0x00, // 2880
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(
            decoded.effective_measure_ticks(),
            vec![480, 2880, 2880, 2880]
        );
        assert_eq!(decoded.measure_count(), 4);
    }

    #[test]
    fn effective_measure_ticks_in_a_mixed_meter() {
        // From a real piece in an alternating "2/2 + 3/2" meter.
        let raw: Vec<u8> = [
            0x00, 0x0f, 0x00, 0x00, // header: 3840
            0x01, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x80, 0x16, 0x00, 0x00, // 5760
            0x02, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00, 0x00, // 3840
            0x02, 0x00, 0x01, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x0f, 0x00, 0x00, // 3840
        ]
        .to_vec();
        let decoded = decode(&raw).unwrap();
        assert_eq!(
            decoded.effective_measure_ticks(),
            vec![3840, 5760, 3840, 3840]
        );
    }
}
