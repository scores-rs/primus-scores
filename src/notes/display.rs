//! How a note is drawn: noteheads, accidentals, tremolos and the display
//! options.
//!
//! These are mostly paid-edition settings; PriMus Free draws them all, and
//! each was confirmed by setting it on a written note and rendering the
//! result there.
//!
//! # Per tone (in the tone entry)
//!
//! - Accidental code (entry +3, [`Accidental`]): `0` none, `1` natural,
//!   `2` sharp, `3` double sharp, `4` flat, `5` double flat, `6` quarter
//!   sharp, `7` three-quarter sharp, `8` quarter flat, `9` three-quarter
//!   flat. A quarter-tone note's alteration is the nearest semitone.
//! - Accidental style (entry +4, [`AccidentalStyle`]): bit `0x80` small,
//!   `0x40` in parentheses (small wins); `0x20` occurs with no visible
//!   effect.
//! - Notehead (entry +5, [`NoteHead`]): `0` normal, `1` slash, `2` diamond,
//!   `3` cross, `4` heavy cross (both circled on a half or whole note), `5`
//!   triangle, `6` square, `7` flat rectangle, `8` heavy cross and `9`
//!   circled cross on every value (the drum map's), `10` small plus; `11`
//!   and up make PriMus Free's layout fail.
//! - Tone flag `0x20`: the notehead in parentheses.
//!
//! # Per record
//!
//! | offset | meaning |
//! |---|---|
//! | `id + 13` | note kind: `2` cue size (`1` is a grace note) |
//! | `id + 19` | sideways shift (`i16`), positive to the right, in accidental-offset units |
//! | `id + 21..24` | colour, red/green/blue (all `0`: black) |
//! | `id + 56` | on a beam group's first note, `2` draws the beam (and stems) below |
//! | `id + 65` | stem length change (`i16`), positive longer |
//! | `id + 67` | flags: `0x01` no stem, `0x02` no noteheads, `0x08` no ledger lines, `0x10` drawn in the light "not printed" colour |
//! | `id + 83` | hand-made beaming: `1` beam starts, `2` beam ends (notes between join it), `3` unbeamed with its own flag |
//! | end − 13 | `1`: an arpeggio line before the chord |
//! | end − 12 | its arrow: `1` up, `-1` down, `0` none |
//! | end − 1 | `1`: the chord drawn as a cluster |
//!
//! Flags `0x04`, `0x20` and `0x40` at `id + 67` change nothing visible.
//! The `1` found at `id + 56` on most eighths and shorter changes nothing
//! seen, and neither it, `3`, `4` nor the flag word at `id + 57` moves a
//! beam PriMus draws below to above. After the arpeggio's arrow come its
//! position and extent (`i16`s, not decoded; zeros give a line over the
//! whole chord); where it spans only some tones, they carry tone flag
//! `0x10`. Records without hand-made beaming marks are beamed by PriMus.
//!
//! # Tremolo
//!
//! Counted back from the tone-count triple (not from the extras' end: a
//! symbol entry shifts the zero run between them): strokes (1–5) at −5,
//! kind (`1` single, `2` alternating) at −4. The pitch-signature format
//! also stores the tremolo's tuplet (the ratio its playback divides by,
//! `(2, 3)` on triplet notes) at −7/−6 and marks the tremolo with bit
//! `0x04` of the byte at −9; the staff-step format marks it with a
//! non-zero byte at −6. An eighth with one stroke plays as two sixteenths.
//! An alternating tremolo's two notes are stored with their drawn value but
//! half its duration each and hand-beamed together (marks `1` and `2`);
//! without the marks PriMus draws each note its own strokes.

use super::*;

/// A tremolo on a note (a paid-edition feature): the note is played as
/// repeated notes, `strokes` beams finer than its own value (an eighth with
/// one stroke as sixteenths, a quarter with two as sixteenths too), in
/// `tuplet` proportion — or, alternating, between it and the next note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tremolo {
    pub strokes: u8,
    /// Alternating with the next note (both notes carry the tremolo).
    pub alternating: bool,
    /// `(in_time_of, count)` of the repeated notes: `(1, 1)` plain, `(2, 3)`
    /// triplets.
    pub tuplet: (u8, u8),
}

impl Tremolo {
    /// `strokes` through the stem of one note.
    pub fn single(strokes: u8) -> Tremolo {
        Tremolo {
            strokes,
            alternating: false,
            tuplet: (1, 1),
        }
    }

    /// `strokes` between a note and the next one (give both this).
    pub fn alternating(strokes: u8) -> Tremolo {
        Tremolo {
            strokes,
            alternating: true,
            tuplet: (1, 1),
        }
    }
}

/// Where a note record holds its tremolo, counted back from its tone-count
/// triple: the strokes and the kind (1 single, 2 alternating) right before
/// a byte of padding in both formats; in the pitch-signature format also
/// the tuplet (before the strokes, after a zero byte) and a flag byte
/// (bit [`TREMOLO_FLAG`]) further back, in the staff-step format a
/// non-zero byte before the strokes (the run of zeros holds nothing else).
pub(super) const TREMOLO_STROKES_BACK: usize = 5;

pub(super) const TREMOLO_KIND_BACK: usize = 4;

pub(super) const TREMOLO_TUPLET_BACK: usize = 7;

pub(super) const TREMOLO_FLAGS_BACK: usize = 9;

pub(super) const STAFF_STEP_TREMOLO_FLAGS_BACK: usize = 6;

pub(super) const TREMOLO_FLAG: u8 = 0x04;

pub(super) const TREMOLO_ALTERNATING: u8 = 2;

pub(super) const MAX_TREMOLO_STROKES: u8 = 5;

/// A note record's tone-count triple in the staff-step format: past the
/// extras' end `q`, a count written twice and a known flags byte, followed
/// by a plausible tone (a staff step, or a percussion key).
pub(super) fn staff_step_triple(payload: &[u8], q: usize, end: usize) -> Option<usize> {
    (q..(q + TONE_COUNT_OFFSET + MAX_TONE_COUNT_SLACK).min(end.saturating_sub(5))).find(|&k| {
        let (n, m, flags, step) = (payload[k], payload[k + 1], payload[k + 2], payload[k + 4]);
        (1..=16).contains(&n)
            && n == m
            && flags & !KNOWN_TONE_FLAGS == 0
            && (7..=90).contains(&(step & !PERCUSSION_TONE_FLAG))
    })
}

/// Every tremolo in an `ELST` payload, as `(identity of the note, tremolo)`,
/// in payload order.
pub(crate) fn decode_tremolos(payload: &[u8]) -> Vec<(u32, Tremolo)> {
    let staff_step = {
        let (a, b) = count_record_formats(payload);
        a > b
    };
    records_with_ends(payload)
        .into_iter()
        .filter_map(|(s, _, end)| {
            let start = s - SENTINEL_OFFSET;
            if payload[start + ELEMENT_TYPE_OFFSET] != 0 {
                return None;
            }
            let q = record_extras(payload, s)?.q?;
            let triple = if staff_step {
                staff_step_triple(payload, q, end)?
            } else {
                q + V1_TONE_COUNT_FROM_Q
            };
            let back = |n: usize| payload.get(triple.checked_sub(n)?).copied();
            let (strokes, kind) = (back(TREMOLO_STROKES_BACK)?, back(TREMOLO_KIND_BACK)?);
            if !(1..=MAX_TREMOLO_STROKES).contains(&strokes) || !(1..=2).contains(&kind) {
                return None;
            }
            let tremolo = if staff_step {
                (back(STAFF_STEP_TREMOLO_FLAGS_BACK)? != 0).then_some(Tremolo {
                    strokes,
                    alternating: kind == TREMOLO_ALTERNATING,
                    tuplet: (1, 1),
                })
            } else {
                (back(TREMOLO_FLAGS_BACK)? & TREMOLO_FLAG != 0).then_some(Tremolo {
                    strokes,
                    alternating: kind == TREMOLO_ALTERNATING,
                    tuplet: (back(TREMOLO_TUPLET_BACK)?, back(TREMOLO_TUPLET_BACK - 1)?),
                })
            }?;
            Some((read_u32_at(payload, start)?, tremolo))
        })
        .collect()
}

/// How a note or chord is drawn, beyond its tones. All paid-edition
/// settings, which PriMus Free draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteDisplay {
    /// Drawn without a stem (and flag).
    pub stemless: bool,
    /// The noteheads left out (the stem stays).
    pub hidden_heads: bool,
    /// The ledger lines left out.
    pub hidden_ledger_lines: bool,
    /// Drawn at cue size (a small note that, unlike a grace note, takes its
    /// time in the measure).
    pub cue: bool,
    /// A chord drawn as a cluster: one block from its lowest to its highest
    /// tone.
    pub cluster: bool,
    /// A wavy arpeggio line before the chord.
    pub arpeggio: Option<Arpeggio>,
    /// How much longer (positive) or shorter its stem is drawn than
    /// PriMus's own length, in its layout units (see `x_shift`).
    pub stem_length: i16,
    /// Its colour as red, green, blue (`[0, 0, 0]`: black, the default).
    pub color: [u8; 3],
    /// On a beam group's first note: the group's beam (and stems) drawn
    /// below the notes whatever PriMus would pick.
    pub beam_below: bool,
    /// Where a hand-made beam grouping starts or ends (PriMus beams the
    /// notes between); `None` leaves it to PriMus's own beaming.
    pub beam: Option<BeamMark>,
    /// Moved sideways from where PriMus lays it out, in its layout units
    /// (the ones accidental offsets use: a sharp sits 250 before its head;
    /// positive is to the right).
    pub x_shift: i16,
    /// Drawn in the light colour PriMus gives objects it leaves out of print
    /// (the answer notes of a worksheet, placeholder notes) — whether they
    /// print wasn't checked.
    pub invisible: bool,
}

/// An arpeggio line's arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arpeggio {
    Plain,
    /// With an arrow at the top: rolled upwards.
    Up,
    /// With an arrow at the bottom: rolled downwards.
    Down,
}

/// A note's part in a hand-made beam grouping (record offset 83).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamMark {
    /// A beam starts here and runs to the next [`BeamMark::End`].
    Start,
    /// The beam started at the last [`BeamMark::Start`] ends here.
    End,
    /// Not beamed at all: drawn with its own flag.
    Unbeamed,
}

impl NoteDisplay {
    /// Whether it's all defaults.
    pub fn is_plain(&self) -> bool {
        *self == NoteDisplay::default()
    }
}

/// A note record's display flags, at record offset 67.
pub(crate) const DISPLAY_FLAGS_FROM_ID: usize = 67;

pub(crate) const DISPLAY_STEMLESS: u8 = 0x01;

pub(crate) const DISPLAY_HIDDEN_HEADS: u8 = 0x02;

pub(crate) const DISPLAY_HIDDEN_LEDGER_LINES: u8 = 0x08;

pub(crate) const DISPLAY_INVISIBLE: u8 = 0x10;

/// A note record's stem length change (`i16`), at record offset 65.
pub(crate) const STEM_LENGTH_FROM_ID: usize = 65;

/// A note record's colour (red, green, blue), at record offsets 21-23.
pub(crate) const COLOR_FROM_ID: usize = 21;

/// A note record's beam placement byte, at record offset 56: `2` puts a
/// group's beam below (`1`, on most short notes, changes nothing seen).
pub(crate) const BEAM_SIDE_FROM_ID: usize = 56;

pub(crate) const BEAM_BELOW: u8 = 2;

/// A note record's hand-made beaming mark (`1` start, `2` end, `3`
/// unbeamed), at record offset 83.
pub(crate) const BEAM_MARK_FROM_ID: usize = 83;

/// A note record's horizontal shift (`i16`), at record offset 19.
pub(crate) const X_SHIFT_FROM_ID: usize = 19;

/// A note record's arpeggio flag and arrow (`1` up, `-1` down), this far
/// before its end.
pub(crate) const ARPEGGIO_FROM_END: usize = 13;

pub(crate) const ARPEGGIO_ARROW_FROM_END: usize = 12;

/// The note kind ([`NOTE_KIND_FROM_ID`]) of a cue-size note.
pub(crate) const NOTE_KIND_CUE: u8 = 2;

/// Every note record of an `ELST` payload that isn't drawn plainly, as
/// `(identity, display)` in payload order.
pub(crate) fn decode_note_display(payload: &[u8]) -> Vec<(u32, NoteDisplay)> {
    records_with_ends(payload)
        .into_iter()
        .filter_map(|(s, _, end)| {
            let start = s - SENTINEL_OFFSET;
            if payload[start + ELEMENT_TYPE_OFFSET] != 0 {
                return None;
            }
            let flags = payload[start + DISPLAY_FLAGS_FROM_ID];
            let display = NoteDisplay {
                stemless: flags & DISPLAY_STEMLESS != 0,
                hidden_heads: flags & DISPLAY_HIDDEN_HEADS != 0,
                hidden_ledger_lines: flags & DISPLAY_HIDDEN_LEDGER_LINES != 0,
                cue: payload[start + NOTE_KIND_FROM_ID] == NOTE_KIND_CUE,
                cluster: payload[end - 1] == 1,
                arpeggio: (payload[end - ARPEGGIO_FROM_END] == 1).then(|| {
                    match payload[end - ARPEGGIO_ARROW_FROM_END] as i8 {
                        1 => Arpeggio::Up,
                        -1 => Arpeggio::Down,
                        _ => Arpeggio::Plain,
                    }
                }),
                invisible: flags & DISPLAY_INVISIBLE != 0,
                x_shift: read_u16_at(payload, start + X_SHIFT_FROM_ID)? as i16,
                stem_length: read_u16_at(payload, start + STEM_LENGTH_FROM_ID)? as i16,
                color: payload
                    .get(start + COLOR_FROM_ID..start + COLOR_FROM_ID + 3)?
                    .try_into()
                    .ok()?,
                // A grace note's style has its own `2` here.
                beam_below: payload[start + BEAM_SIDE_FROM_ID] == BEAM_BELOW
                    && payload[start + NOTE_KIND_FROM_ID] != NOTE_KIND_GRACE,
                beam: match payload[start + BEAM_MARK_FROM_ID] {
                    1 => Some(BeamMark::Start),
                    2 => Some(BeamMark::End),
                    3 => Some(BeamMark::Unbeamed),
                    _ => None,
                },
            };
            (!display.is_plain()).then_some((read_u32_at(payload, start)?, display))
        })
        .collect()
}

/// A note's notehead shape (tone entry +5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteHead {
    #[default]
    Normal,
    /// A slash (rhythm notation).
    Slash,
    Diamond,
    /// A cross; circled on a half or whole note.
    Cross,
    /// A heavy cross; circled on a half or whole note.
    HeavyCross,
    Triangle,
    Square,
    /// A flat rectangle.
    Rectangle,
    /// A heavy cross on every value (PriMus's drum-map cross).
    PlainHeavyCross,
    /// A circled cross on every value (PriMus's drum-map circled cross).
    CircledCross,
    /// A small plus.
    Plus,
    /// A code not identified yet (none seen; PriMus Free fails to lay out
    /// `11`).
    Other(u8),
}

impl NoteHead {
    /// The notehead a tone entry's code stands for.
    pub fn from_code(code: u8) -> NoteHead {
        use NoteHead::*;
        [
            Normal,
            Slash,
            Diamond,
            Cross,
            HeavyCross,
            Triangle,
            Square,
            Rectangle,
            PlainHeavyCross,
            CircledCross,
            Plus,
        ]
        .get(usize::from(code))
        .copied()
        .unwrap_or(Other(code))
    }

    /// Its code.
    pub fn code(self) -> u8 {
        use NoteHead::*;
        match self {
            Normal => 0,
            Slash => 1,
            Diamond => 2,
            Cross => 3,
            HeavyCross => 4,
            Triangle => 5,
            Square => 6,
            Rectangle => 7,
            PlainHeavyCross => 8,
            CircledCross => 9,
            Plus => 10,
            Other(c) => c,
        }
    }
}

/// How a note's accidental is drawn (tone entry +4). Both are paid-edition
/// display options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccidentalStyle {
    /// Drawn small (cue size); wins over `bracketed`.
    pub small: bool,
    /// Drawn in parentheses.
    pub bracketed: bool,
}

pub(super) const ACCIDENTAL_SMALL: u8 = 0x80;

pub(super) const ACCIDENTAL_BRACKETED: u8 = 0x40;

impl AccidentalStyle {
    /// The style a flags byte (the one after a tone's accidental code)
    /// gives.
    pub fn from_flags(flags: u8) -> AccidentalStyle {
        AccidentalStyle {
            small: flags & ACCIDENTAL_SMALL != 0,
            bracketed: flags & ACCIDENTAL_BRACKETED != 0,
        }
    }
}

/// An accidental sign drawn before a note (tone entry +3). The quarter-tone
/// signs are paid-edition features.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accidental {
    Natural,
    Sharp,
    DoubleSharp,
    Flat,
    DoubleFlat,
    /// A quarter-tone sharp (a sharp with one vertical stroke).
    QuarterSharp,
    /// A three-quarter-tone sharp (a sharp with three vertical strokes).
    ThreeQuarterSharp,
    /// A quarter-tone flat (a mirrored flat).
    QuarterFlat,
    /// A three-quarter-tone flat (a mirrored flat joined to a flat).
    ThreeQuarterFlat,
    /// A code not identified yet (none seen).
    Other(u8),
}

impl Accidental {
    /// The accidental a display code (the byte after a tone's alteration)
    /// stands for; `None` for `0`, no sign.
    pub fn from_code(code: u8) -> Option<Accidental> {
        Some(match code {
            0 => return None,
            1 => Accidental::Natural,
            2 => Accidental::Sharp,
            3 => Accidental::DoubleSharp,
            4 => Accidental::Flat,
            5 => Accidental::DoubleFlat,
            6 => Accidental::QuarterSharp,
            7 => Accidental::ThreeQuarterSharp,
            8 => Accidental::QuarterFlat,
            9 => Accidental::ThreeQuarterFlat,
            other => Accidental::Other(other),
        })
    }

    /// Its display code.
    pub fn code(self) -> u8 {
        match self {
            Accidental::Natural => 1,
            Accidental::Sharp => 2,
            Accidental::DoubleSharp => 3,
            Accidental::Flat => 4,
            Accidental::DoubleFlat => 5,
            Accidental::QuarterSharp => 6,
            Accidental::ThreeQuarterSharp => 7,
            Accidental::QuarterFlat => 8,
            Accidental::ThreeQuarterFlat => 9,
            Accidental::Other(c) => c,
        }
    }

    /// The sign that spells `alteration` (`0` a natural).
    pub fn for_alteration(alteration: i8) -> Option<Accidental> {
        Some(match alteration {
            0 => Accidental::Natural,
            1 => Accidental::Sharp,
            2 => Accidental::DoubleSharp,
            -1 => Accidental::Flat,
            -2 => Accidental::DoubleFlat,
            _ => return None,
        })
    }
}
