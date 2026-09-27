//! A staff's names, MIDI playback settings, line spacing and
//! transposition, from its `STAF` header (the bytes after the `STAF` tag,
//! up to the next tag; its clef and clef changes: [`crate::Clef`],
//! [`crate::ClefChange`]).
//!
//! # Names
//!
//! From +20 the header holds four strings, each a `u32` length and
//! Windows-1252 text (length `0` when empty): the staff's long name (drawn
//! on the first system) and short name (on the others), then the long and
//! short name of a staff group (a piano's brace, a pair of choir staves)
//! starting at this staff ([`InstrumentNames`]). A group's first staff
//! usually has empty own names ("", "", "Klavier", "Kl."), and the byte
//! just before its MIDI settings is `1` (`0` on staves without a group
//! name); PriMus draws the group name only with that byte set. (All 1,502
//! corpus staves read this way.)
//!
//! # MIDI settings
//!
//! After the names and some zero bytes come five bytes ending 3 bytes
//! before the first marker word after the names ([`MidiSettings`]):
//!
//! | Byte | Field |
//! |---|---|
//! | 0 | MIDI channel, `0`-`15` |
//! | 1 | `0` |
//! | 2 | General MIDI program, `0`-based (`73` flute, `71` clarinet, `40` violin; PriMus's mixer shows it counted from 1) |
//! | 3 | volume, `0`-`127` |
//! | 4 | pan, `0`-`127` (`63`/`64` centre) |
//!
//! (Matched against PriMus's own MIDI exports: program change, controller 7
//! and controller 10 of 105 of 105 channels.)
//!
//! The staff's line spacing is an `f64` `0x20` bytes
//! past that marker word: `1.0` on ordinary staves, `1.3` on a tablature
//! staff.
//!
//! # Transposition
//!
//! Right before the two marker words of the clef-change list at the
//! header's end ([`crate::ClefChange`]) sit three byte pairs, each a value
//! and a `0`: a diatonic distance (`0`-`21`), its direction (`1` up, `-1`
//! down; `0` on non-transposing staves) and the key change in fifths
//! ([`Transposition`]). They give how the instrument sounds relative to
//! what is written:
//!
//! | Instrument | Distance, direction, fifths |
//! |---|---|
//! | B♭ clarinet, trumpet, soprano saxophone (a second down) | `1`, `-1`, `-2` |
//! | E♭ alto saxophone (a sixth down) | `5`, `-1`, `-3` |
//! | tenor saxophone (a ninth down) | `8`, `-1`, `-2` |
//! | trumpet, timpani in D (a second up) | `1`, `1`, `2` |
//! | non-transposing | `0`, `0`, `0` |
//!
//! Decoded pitches ([`crate::notes::DecodedNote::pitch`]) are the written
//! ones; adding [`Transposition::semitones`] gives the sounding pitch. The
//! written key is not stored per staff: PriMus derives it as the score's
//! key ([`crate::PriDocument::key_signatures`]) minus
//! [`Transposition::fifths`] (a B♭ clarinet in a C-major score reads in D
//! major). The writer uses that key to work out a staff's accidentals, so
//! a staff's transposition must be set before its notes are written.
//!
//! Read and written by [`crate::PriDocument::instrument_names`],
//! [`crate::PriDocument::set_instrument_names`],
//! [`crate::PriDocument::instrument_midi`],
//! [`crate::PriDocument::set_instrument_midi`],
//! [`crate::PriDocument::instrument_transposition`] and
//! [`crate::PriDocument::set_instrument_transposition`].

use crate::markers;
/// A staff's names: its own long name (drawn on the first system) and
/// short name (on the systems after), and the long and short names of a
/// staff group (a piano's brace) that starts at it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstrumentNames {
    pub long: String,
    pub short: String,
    pub group_long: String,
    pub group_short: String,
}

/// Longest name accepted.
const MAX_NAME_LEN: usize = 255;

/// The four names in a `STAF` header, and where they end.
pub(crate) fn names(header: &[u8]) -> Option<(InstrumentNames, usize)> {
    let mut at = NAMES_AT;
    let mut read = || {
        let len = u32_at(header, at)?;
        if len > MAX_NAME_LEN {
            return None;
        }
        let text = header.get(at + 4..at + 4 + len)?;
        at += 4 + len;
        Some(encoding_rs::WINDOWS_1252.decode(text).0.into_owned())
    };
    let names = InstrumentNames {
        long: read()?,
        short: read()?,
        group_long: read()?,
        group_short: read()?,
    };
    Some((names, at))
}

/// `header` (a `STAF` chunk's body) with its names replaced; `None` if
/// they aren't found, or one isn't Windows-1252 or is too long.
pub(crate) fn with_names(header: &[u8], new: &InstrumentNames) -> Option<Vec<u8>> {
    let (_, end) = names(header)?;
    let mut out = header[..NAMES_AT].to_vec();
    for name in [&new.long, &new.short, &new.group_long, &new.group_short] {
        let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(name);
        if unmappable || bytes.len() > MAX_NAME_LEN {
            return None;
        }
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&bytes);
    }
    out.extend_from_slice(&header[end..]);
    // The byte before the MIDI settings is 1 exactly on staves with a
    // group name.
    let flag = midi_at(&out)?.checked_sub(1)?;
    if out[flag] > 1 {
        return None;
    }
    out[flag] = u8::from(!new.group_long.is_empty() || !new.group_short.is_empty());
    Some(out)
}

/// A staff's MIDI playback settings (channel `0`-`15`, the others
/// `0`-`127`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiSettings {
    pub channel: u8,
    /// General MIDI program, `0`-based.
    pub program: u8,
    pub volume: u8,
    pub pan: u8,
}

/// How an instrument sounds relative to its written notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transposition {
    /// Diatonic steps, negative downwards (`-1` a second down, `-8` a
    /// ninth down).
    pub steps: i8,
    /// The key change in fifths (`-2`: two flats, as for a B♭ instrument).
    pub fifths: i8,
}

impl Transposition {
    /// No transposition.
    pub const NONE: Transposition = Transposition {
        steps: 0,
        fifths: 0,
    };

    /// The transposition in semitones: `-2` for a B♭ clarinet, `-9` for an
    /// E♭ alto saxophone, `-14` for a tenor saxophone.
    pub fn semitones(self) -> i32 {
        let within = (7 * i32::from(self.fifths)).rem_euclid(12);
        let octaves = i32::from(self.steps.unsigned_abs()) / 7;
        if self.steps < 0 {
            let down = if within == 0 { 0 } else { within - 12 };
            down - 12 * octaves
        } else {
            within + 12 * octaves
        }
    }
}

/// Where a `STAF` header's four names start (each a `u32` length, then
/// the text).
const NAMES_AT: usize = 0x14;
/// The MIDI settings' five bytes end this many bytes before the first
/// marker after the names.
const MIDI_BEFORE_MARKER: usize = 8;
/// The transposition's six bytes end at the clef-change list's two
/// markers.
const TRANSPOSITION_LEN: usize = 6;

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The MIDI settings in a `STAF` header (the chunk's body).
pub(crate) fn midi_settings(header: &[u8]) -> Option<MidiSettings> {
    let at = midi_at(header)?;
    let &[channel, _, program, volume, pan] = header.get(at..at + 5)? else {
        return None;
    };
    (channel < 16 && program < 128 && volume < 128 && pan < 128).then_some(MidiSettings {
        channel,
        program,
        volume,
        pan,
    })
}

/// Where a `STAF` header's line spacing (an `f64`: `1.0` on ordinary
/// staves, `1.3` on a tablature staff) sits, past the first marker after
/// the names.
const LINE_SPACING_PAST_MARKER: usize = 0x20;

/// `header` with its staff's line spacing `spacing`.
pub(crate) fn with_line_spacing(header: &[u8], spacing: f64) -> Option<Vec<u8>> {
    let at = midi_at(header)? + MIDI_BEFORE_MARKER + LINE_SPACING_PAST_MARKER;
    let mut h = header.to_vec();
    h.get_mut(at..at + 8)?
        .copy_from_slice(&spacing.to_le_bytes());
    Some(h)
}

/// Where a `STAF` header's MIDI settings start.
fn midi_at(header: &[u8]) -> Option<usize> {
    let long = u32_at(header, NAMES_AT)?;
    let short = u32_at(header, NAMES_AT + 4 + long)?;
    let names_end = NAMES_AT + 8 + long + short;
    let marker = (names_end..=header.len().checked_sub(4)?)
        .find(|&k| markers::is_marker(&header[k..]))?;
    marker.checked_sub(MIDI_BEFORE_MARKER)
}

/// `header` (a `STAF` chunk's body) with its MIDI settings replaced;
/// `None` if they aren't found or a value is out of MIDI's range.
pub(crate) fn with_midi_settings(header: &[u8], m: &MidiSettings) -> Option<Vec<u8>> {
    midi_settings(header)?;
    if m.channel > 15 || m.program > 127 || m.volume > 127 || m.pan > 127 {
        return None;
    }
    let at = midi_at(header)?;
    let mut out = header.to_vec();
    out[at] = m.channel;
    out[at + 2..at + 5].copy_from_slice(&[m.program, m.volume, m.pan]);
    Some(out)
}

/// `header` (a `STAF` chunk's body, which ends with the clef-change list)
/// with its transposition replaced; `None` if it isn't found or `t` isn't
/// representable.
pub(crate) fn with_transposition(header: &[u8], t: &Transposition) -> Option<Vec<u8>> {
    let (at, _) = crate::clef::clef_change_list(header)?;
    transposition(header, at)?;
    if t.steps.unsigned_abs() > 21 {
        return None;
    }
    let mut out = header.to_vec();
    let direction: i8 = if t.steps < 0 { -1 } else { 1 };
    out[at - 8 - TRANSPOSITION_LEN..at - 8].copy_from_slice(&[
        t.steps.unsigned_abs(),
        0,
        direction as u8,
        0,
        t.fifths as u8,
        0,
    ]);
    Some(out)
}

/// The transposition before the clef-change list whose count is at `at`
/// in `raw` (see [`crate::clef::clef_change_list`]).
pub(crate) fn transposition(raw: &[u8], at: usize) -> Option<Transposition> {
    let t = raw.get(at.checked_sub(8 + TRANSPOSITION_LEN)?..at - 8)?;
    let (steps, direction, fifths) = (t[0], t[2] as i8, t[4] as i8);
    if t[1] != 0 || t[3] != 0 || t[5] != 0 || !(-1..=1).contains(&direction) || steps > 21 {
        return None;
    }
    let steps = steps as i8;
    Some(Transposition {
        steps: if direction < 0 { -steps } else { steps },
        fifths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semitones() {
        let t = |steps, fifths| Transposition { steps, fifths }.semitones();
        assert_eq!(t(-1, -2), -2); // B♭ clarinet
        assert_eq!(t(-5, -3), -9); // E♭ alto saxophone
        assert_eq!(t(-8, -2), -14); // tenor saxophone
        assert_eq!(t(1, 2), 2); // trumpet in D
        assert_eq!(t(-7, 0), -12); // an octave down
        assert_eq!(Transposition::NONE.semitones(), 0);
    }

    #[test]
    fn names_roundtrip() {
        // A piano's upper staff: own names empty, the group's set.
        let mut header = vec![0u8; NAMES_AT];
        for name in ["", "", "Klavier", "Kl."] {
            header.extend_from_slice(&(name.len() as u32).to_le_bytes());
            header.extend_from_slice(name.as_bytes());
        }
        header.extend_from_slice(&[0; 32]);
        header.extend_from_slice(&[1, 2, 0, 0, 90, 63, 0, 0, 0]);
        header.extend_from_slice(&markers::CLEAR);
        let (stored, _) = names(&header).unwrap();
        assert_eq!(
            (stored.long.as_str(), stored.group_long.as_str()),
            ("", "Klavier")
        );
        assert_eq!(with_names(&header, &stored).unwrap(), header);
        let new = InstrumentNames {
            long: "Fl\u{f6}te".into(),
            short: "Fl.".into(),
            ..Default::default()
        };
        let changed = with_names(&header, &new).unwrap();
        assert_eq!(names(&changed).unwrap().0, new);
        // No group name: the flag byte before the MIDI settings is cleared.
        let at = midi_at(&changed).unwrap();
        assert_eq!(changed[at - 1], 0);
        assert_eq!(midi_settings(&changed).unwrap().channel, 2);
        let unmappable = InstrumentNames {
            long: "\u{263a}".into(),
            ..Default::default()
        };
        assert_eq!(with_names(&header, &unmappable), None);
    }

    #[test]
    fn reads_the_stored_bytes() {
        // A clarinet's tail: the transposition, two markers, no clef changes.
        let mut raw = vec![0x18, 0xfc, 0xff, 0xff, 1, 0, 0xff, 0, 0xfe, 0];
        raw.extend_from_slice(&markers::CLEAR);
        raw.extend_from_slice(&markers::CLEAR);
        raw.extend_from_slice(&[0; 4]);
        let at = raw.len() - 4;
        assert_eq!(
            transposition(&raw, at),
            Some(Transposition {
                steps: -1,
                fifths: -2
            })
        );
        // A flute's header start: names, zeros, the MIDI bytes, a marker.
        let mut header = vec![0u8; NAMES_AT];
        for name in ["Fl\u{f6}te1", "Fl.1"] {
            header.extend_from_slice(&(name.len() as u32).to_le_bytes());
            header.extend_from_slice(name.as_bytes());
        }
        header.extend_from_slice(&[0; 40]);
        header.extend_from_slice(&[0, 0, 73, 90, 63, 0, 0, 0]);
        header.extend_from_slice(&markers::CLEAR);
        assert_eq!(
            midi_settings(&header),
            Some(MidiSettings {
                channel: 0,
                program: 73,
                volume: 90,
                pan: 63
            })
        );
        let clarinet = MidiSettings {
            channel: 4,
            program: 71,
            volume: 100,
            pan: 20,
        };
        let changed = with_midi_settings(&header, &clarinet).unwrap();
        assert_eq!(midi_settings(&changed), Some(clarinet));
        assert_eq!(changed.len(), header.len());
        let loud = MidiSettings {
            volume: 128,
            ..clarinet
        };
        assert_eq!(with_midi_settings(&header, &loud), None);
        // A transposition written into the clarinet's tail reads back.
        let alto = Transposition {
            steps: -5,
            fifths: -3,
        };
        let raw = with_transposition(&raw, &alto).unwrap();
        assert_eq!(transposition(&raw, at), Some(alto));
        assert_eq!(
            with_transposition(&raw, &Transposition::NONE).map(|r| transposition(&r, at)),
            Some(Some(Transposition {
                steps: 0,
                fifths: 0
            }))
        );
    }
}
