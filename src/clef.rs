//! A staff's clef and clef changes, from its `STAF` header (the bytes
//! after the `STAF` tag, up to the next tag).
//!
//! # Clef
//!
//! Header byte +6 is the staff's clef ([`Clef`]); PriMus places every note
//! from its staff step under it, so nothing else needs changing when it is
//! set. Codes (each rendered in PriMus; `1`, `2`, `3`, `9`, `11`, `14`
//! also seen in real files):
//!
//! | Code | Clef |
//! |---|---|
//! | `1` | treble |
//! | `2` | bass |
//! | `3`-`7` | C clef on the middle, fourth, bottom, second, top line (alto, tenor, soprano, mezzo-soprano, baritone) |
//! | `8`, `9` | treble with an 8 above, below |
//! | `10`, `11` | bass with an 8 above, below |
//! | `12` | double treble (places notes like `9`) |
//! | `14` | percussion |
//! | `15` | tablature ("TAB") |
//! | `17` | treble with a 15 below |
//!
//! Unidentified, kept as [`Clef::Unknown`]: `0` and `16` draw no staff
//! lines, `13` a missing glyph, `18`/`19` look like `17`, `20` crashes
//! PriMus Free. Read and written by [`crate::PriDocument::instrument_clef`]
//! and [`crate::PriDocument::set_instrument_clef`].
//!
//! # Clef changes
//!
//! The header ends, right before the staff's `DRUM` tag, with its
//! clef-change list ([`ClefChange`]): two marker words, a `u32` count, then
//! one [`CLEF_CHANGE_LEN`]-byte entry per change:
//!
//! | Bytes | Field |
//! |---|---|
//! | 0-3 | the clef (`u32`, codes as above) |
//! | 4-7 | the measure (`u32`, from 0) |
//! | 8-11 | the tick within it (`u32`) |
//! | 12-15 | a marker: `b2 fa b1 fa` for a change at tick 0 (drawn before the barline), else `d2 ba d1 ba` |
//! | 16-23 | two `i32`s of layout (written as `0`; PriMus places the clef) |
//!
//! Every staff header has the list (empty in the templates). Notes also
//! carry the clef they are under (`ELST` record +68) and a flag for a
//! change before them (+69, `0x0a` instead of `0x02`); these are PriMus's
//! own copies and have no effect when changed. PriMus Free draws clef
//! changes but cannot enter them (Standard and up can). Read and written
//! by [`crate::PriDocument::instrument_clef_changes`] and
//! [`crate::PriDocument::set_instrument_clef_changes`].

use crate::markers;
/// A staff's clef: `STAF` header byte +6, or a clef change's first field
/// (codes in the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    /// C clef on the middle line (viola).
    Alto,
    /// C clef on the fourth line.
    Tenor,
    /// C clef on the bottom line.
    Soprano,
    /// C clef on the second line.
    MezzoSoprano,
    /// C clef on the top line.
    Baritone,
    /// Treble clef with an 8 above: sounds an octave higher than written.
    TrebleOctaveUp,
    /// Treble clef with an 8 below: sounds an octave lower (tenor voice).
    TrebleOctaveDown,
    /// Treble clef with a 15 below: sounds two octaves lower.
    TrebleTwoOctavesDown,
    /// Two overlapping treble clefs — a tenor voice's older sign, placing
    /// notes like [`Clef::TrebleOctaveDown`].
    DoubleTreble,
    /// Bass clef with an 8 above.
    BassOctaveUp,
    /// Bass clef, sounding an octave lower than written — seen for double
    /// bass parts.
    BassOctaveDown,
    /// A pitchless percussion staff (seen for a drum kit part).
    Percussion,
    /// A tablature staff's "TAB" sign (see
    /// [`crate::PriDocument::set_instrument_tablature`]).
    Tablature,
    /// A code not identified, kept as is.
    Unknown(u8),
}

/// Every identified clef with its byte.
const CLEFS: [(u8, Clef); 15] = [
    (1, Clef::Treble),
    (2, Clef::Bass),
    (3, Clef::Alto),
    (4, Clef::Tenor),
    (5, Clef::Soprano),
    (6, Clef::MezzoSoprano),
    (7, Clef::Baritone),
    (8, Clef::TrebleOctaveUp),
    (9, Clef::TrebleOctaveDown),
    (10, Clef::BassOctaveUp),
    (11, Clef::BassOctaveDown),
    (12, Clef::DoubleTreble),
    (14, Clef::Percussion),
    (15, Clef::Tablature),
    (17, Clef::TrebleTwoOctavesDown),
];

impl Clef {
    /// The staff step (as the writer counts them: middle C is `35`) of
    /// the note on the staff's bottom line; `None` for a percussion staff
    /// or an unidentified clef.
    pub fn bottom_line_step(self) -> Option<u8> {
        Some(match self {
            Clef::Treble => 37,
            Clef::Bass => 25,
            Clef::Alto => 31,
            Clef::Tenor => 29,
            Clef::Soprano => 35,
            Clef::MezzoSoprano => 33,
            Clef::Baritone => 27,
            Clef::TrebleOctaveUp => 44,
            Clef::TrebleOctaveDown | Clef::DoubleTreble => 30,
            Clef::TrebleTwoOctavesDown => 23,
            Clef::BassOctaveUp => 32,
            Clef::BassOctaveDown => 18,
            Clef::Percussion | Clef::Tablature | Clef::Unknown(_) => return None,
        })
    }

    pub(crate) fn from_byte(byte: u8) -> Self {
        CLEFS
            .iter()
            .find(|(b, _)| *b == byte)
            .map_or(Clef::Unknown(byte), |(_, c)| *c)
    }

    pub(crate) fn to_byte(self) -> u8 {
        match self {
            Clef::Unknown(b) => b,
            clef => CLEFS
                .iter()
                .find(|(_, c)| *c == clef)
                .map_or(1, |(b, _)| *b),
        }
    }
}

/// A clef change in a staff: from tick `tick` of measure `measure` on
/// (both from 0), the staff is in `clef`. A change at tick 0 is drawn
/// before the measure's barline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClefChange {
    pub measure: u32,
    pub tick: u32,
    pub clef: Clef,
}

/// Where the clef-change list's count sits in `raw` (the bytes right
/// before the staff's `DRUM` tag), and the entry count: a count after two
/// marker words, then that many [`CLEF_CHANGE_LEN`]-byte entries up to the
/// end.
pub(crate) fn clef_change_list(raw: &[u8]) -> Option<(usize, usize)> {
    (0..=raw.len() / CLEF_CHANGE_LEN).find_map(|n| {
        let at = raw.len().checked_sub(4 + CLEF_CHANGE_LEN * n)?;
        let count = u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize;
        let markers = raw.get(at.checked_sub(8)?..at)?;
        (count == n
            && markers
                .chunks(4)
                .all(markers::is_marker))
        .then_some((at, n))
    })
}

/// Length of a clef-change entry.
pub(crate) const CLEF_CHANGE_LEN: usize = 24;

pub(crate) fn decode_clef_change(entry: &[u8]) -> ClefChange {
    let u = |i: usize| u32::from_le_bytes(entry[i..i + 4].try_into().unwrap());
    ClefChange {
        clef: Clef::from_byte(u(0).min(255) as u8),
        measure: u(4),
        tick: u(8),
    }
}

/// A clef-change entry, with the two layout values left zero.
pub(crate) fn encode_clef_change(change: &ClefChange) -> [u8; CLEF_CHANGE_LEN] {
    let mut e = [0u8; CLEF_CHANGE_LEN];
    e[0..4].copy_from_slice(&u32::from(change.clef.to_byte()).to_le_bytes());
    e[4..8].copy_from_slice(&change.measure.to_le_bytes());
    e[8..12].copy_from_slice(&change.tick.to_le_bytes());
    e[12..16].copy_from_slice(if change.tick == 0 {
        &markers::SET
    } else {
        &markers::CLEAR
    });
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(Clef::from_byte(1), Clef::Treble);
        assert_eq!(Clef::from_byte(2), Clef::Bass);
        assert_eq!(Clef::from_byte(11), Clef::BassOctaveDown);
        assert_eq!(Clef::from_byte(14), Clef::Percussion);
        assert_eq!(Clef::from_byte(3), Clef::Alto);
        assert_eq!(Clef::from_byte(15), Clef::Tablature);
        assert_eq!(Clef::from_byte(16), Clef::Unknown(16));
        for (byte, clef) in CLEFS {
            assert_eq!(clef.to_byte(), byte);
        }
    }

    #[test]
    fn clef_change_list_roundtrips() {
        // The end of a real staff header (Beethoven's right hand): one
        // change to bass at the start of measure 20.
        let raw: Vec<u8> = [
            &[
                0x01, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x01, 0x00,
                0x00, 0x00,
            ][..],
            &[
                0x02, 0, 0, 0, 0x14, 0, 0, 0, 0, 0, 0, 0, 0xb2, 0xfa, 0xb1, 0xfa, 0xea, 0, 0, 0, 0,
                0, 0, 0,
            ],
        ]
        .concat();
        let (at, n) = clef_change_list(&raw).unwrap();
        assert_eq!((at, n), (12, 1));
        let change = decode_clef_change(&raw[16..]);
        assert_eq!(
            change,
            ClefChange {
                measure: 20,
                tick: 0,
                clef: Clef::Bass
            }
        );
        assert_eq!(encode_clef_change(&change)[..16], raw[16..32]);
        // A template's empty list.
        assert_eq!(
            clef_change_list(&[0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0, 0, 0, 0]),
            Some((8, 0))
        );
    }
}
