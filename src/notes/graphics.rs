//! Graphics attached to notes: glissandi, lines and tablature bends.
//!
//! A graphic is a symbol-list entry of class `1`, the same kind of object
//! as a graphic in the measure tables ([`crate::measures`]):
//!
//! | offset | meaning |
//! |---|---|
//! | 3 | class `1` (`u32`) |
//! | 7 | kind (`u32`): `0`, `1` lines, `6` glissando, `14` bend |
//! | 11 | two points, `[x1, y1, x2, y2]` (`i32`s), relative to the note |
//! | 35, 36, 37 | line shape, parameter and end ([`LineShape`], [`LineEnd`]) |
//! | 41 | thickness (`0x1e` thin; `0x57` seen as thick) |
//! | 49 | flag word, newer layout only |
//! | 57 | bend only: peak point (two `i32`s) |
//! | 65, 66 | bend only: shape ([`BendShape`]) and label ([`Bend::amount`]) |
//!
//! Entries are 62 bytes for lines, 64 for glissandi and 76 for bends, in
//! the older layout 9 bytes shorter (no flag word at +49). PriMus Free
//! rejects an older-layout glissando in a new file ("wrong bool - data
//! corruption").
//!
//! **Glissando** (kind `6`): drawn from its note to the next, with a
//! "gliss."/"glissando" text of PriMus's choosing along it. Line codes:
//! shape `3` wave, `2` horizontal wave, `0` straight and dashed by its
//! parameter (`2`, `5` seen), `1` with parameter `1` a solid line (with `0`
//! nothing); end `3`
//! an open and `4` a filled arrow. Only the points' y values matter: they
//! place the two ends, in units of 88 per staff step from the staff's
//! bottom line (up negative), whatever the notes are — zero points draw a
//! level line on the bottom line. The x values and bytes +34 and +38 have
//! no visible effect. The writer computes the heights from the two notes
//! and the clef ([`crate::writer::Note::with_glissando`]). Symbol kinds `24`
//! and `27` are not glissandi but a short fixed fall and doit.
//!
//! **Bend** (kind `14`), on tablature notes: the first point is where the
//! bend starts, the second where a release ends (else the curve's corner),
//! the third (+57) the peak the arrow points to. All shapes and labels were
//! rendered in PriMus Free from byte-patched files.

use super::*;

/// A graphic attached to a note or rest (symbol-list class `1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteGraphic {
    /// The graphic kind: `0`/`1` lines, `6` a glissando
    /// ([`NoteGraphic::GLISSANDO`]), `14` a three-point curve (tablature
    /// bends).
    pub kind: u32,
    /// Two points, `[x1, y1, x2, y2]`, relative to the note. For a
    /// glissando only the y values count: its ends' heights, 88 per staff
    /// step above the staff's bottom line being negative.
    pub points: [i32; 4],
    /// A glissando's line: straight (dashed by its parameter), wavy, …
    /// (+35 and +36).
    pub line: LineShape,
    /// What a glissando's line ends in (+37).
    pub end: LineEnd,
    /// A straight glissando's thickness (+41; `0x1e` a thin line).
    pub thickness: u8,
    /// A tablature bend's shape and label (kind `14` only).
    pub bend: Option<Bend>,
}

/// A bend on a tablature note (graphic kind `14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bend {
    pub shape: BendShape,
    /// The label at its peak, as PriMus's code: `0` none, `1` "1/4", `2`
    /// "1/2", `3` "1", `4` "1 1/2", `5` "2", `6` "full" ([`Bend::label`]).
    pub amount: u8,
    /// Its peak (the arrow's tip), relative to the note like
    /// [`NoteGraphic::points`], which hold its start and, for a release,
    /// where the release ends (else the curve's corner).
    pub peak: [i32; 2],
}

/// How a [`Bend`] is drawn (+65).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BendShape {
    /// A curve up to the peak (`0`).
    Curve,
    /// A curve up, then a release down (`1`).
    CurveRelease,
    /// A straight line up to the peak (`2`).
    Straight,
    /// A straight line up, then a release down (`3`).
    StraightRelease,
    Other(u8),
}

impl Bend {
    /// The label PriMus draws at the peak, if it's a known code.
    pub fn label(&self) -> Option<&'static str> {
        Some(match self.amount {
            0 => "",
            1 => "1/4",
            2 => "1/2",
            3 => "1",
            4 => "1 1/2",
            5 => "2",
            6 => "full",
            _ => return None,
        })
    }
}

impl NoteGraphic {
    /// The graphic kind of a glissando.
    pub const GLISSANDO: u32 = 6;

    /// Whether this is a glissando to the next note.
    pub fn is_glissando(&self) -> bool {
        self.kind == Self::GLISSANDO
    }

    /// A thin glissando to the next note drawn as `line`, with no end
    /// mark and its points zeroed (both ends on the staff's bottom line
    /// until heights are set; the writer sets them from the notes).
    pub fn glissando(line: LineShape) -> NoteGraphic {
        NoteGraphic {
            kind: Self::GLISSANDO,
            points: [0; 4],
            line,
            end: LineEnd::None,
            thickness: GLISSANDO_THIN,
            bend: None,
        }
    }
}

/// A thin line's thickness.
pub(super) const GLISSANDO_THIN: u8 = 0x1e;

/// A glissando entry as PriMus saves one (a wavy one, newer layout), with
/// its points, line and thickness patched in by [`glissando_entry_bytes`].
pub(super) const GLISSANDO_TEMPLATE: [u8; 64] = [
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x3b, 0x01, 0x00, 0x00, 0xa0,
    0xfe, 0xff, 0xff, 0x98, 0x06, 0x00, 0x00, 0x48, 0xfe, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1e, 0x00, 0x00, 0x32, 0x00, 0x46, 0x00,
    0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x3b, 0x01, 0xa8, 0xff, 0x01,
];

/// Where the entry repeats its first x (as an `i16`).
pub(super) const GLISSANDO_X1_COPY: usize = 59;

/// A glissando's symbol-list entry; `None` for another graphic kind.
pub(super) fn glissando_entry_bytes(g: &NoteGraphic) -> Option<Vec<u8>> {
    if !g.is_glissando() {
        return None;
    }
    let mut e = GLISSANDO_TEMPLATE.to_vec();
    for (k, v) in g.points.iter().enumerate() {
        let at = GRAPHIC_POINTS + 4 * k;
        e[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    let (shape, parameter) = g.line.codes();
    e[GRAPHIC_LINE..GRAPHIC_LINE + 3].copy_from_slice(&[shape, parameter, g.end.code()]);
    e[GRAPHIC_THICKNESS] = g.thickness;
    e[GLISSANDO_X1_COPY..GLISSANDO_X1_COPY + 2]
        .copy_from_slice(&(g.points[0] as i16).to_le_bytes());
    Some(e)
}

/// `payload` with a glissando added to the record whose identity is
/// `identity` (replacing any it has), its other symbols kept.
pub(crate) fn with_glissando(payload: &[u8], identity: u32, g: &NoteGraphic) -> Option<Vec<u8>> {
    let (_, extras) = sentinel_records(payload)
        .filter(|&(s, _)| read_u32_at(payload, s - SENTINEL_OFFSET) == Some(identity))
        .find_map(|(s, _)| Some((s, record_extras(payload, s)?)))?;
    extras.q?;
    let is_glissando = |e: &[u8]| {
        read_u32_at(e, CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_GRAPHIC)
            && read_u32_at(e, GRAPHIC_KIND) == Some(NoteGraphic::GLISSANDO)
    };
    let mut entries: Vec<Vec<u8>> = extras
        .entries
        .iter()
        .map(|&(e, len)| payload[e..e + len].to_vec())
        .filter(|e| !is_glissando(e))
        .collect();
    entries.push(glissando_entry_bytes(g)?);
    replace_symbol_list(payload, &extras, entries)
}

pub(super) const GRAPHIC_KIND: usize = 7;

pub(super) const GRAPHIC_POINTS: usize = 11;

pub(super) const GRAPHIC_LINE: usize = 35;

pub(super) const GRAPHIC_THICKNESS: usize = 41;

/// A bend's (kind `14`) peak, shape and label.
pub(super) const BEND_PEAK: usize = 57;

pub(super) const BEND_SHAPE: usize = 65;

pub(super) const BEND_KIND: u32 = 14;

/// Every graphic attached to a note or rest in an `ELST` payload, as
/// `(identity, graphics)`, in payload order.
pub(crate) fn decode_note_graphics(payload: &[u8]) -> Vec<(u32, Vec<NoteGraphic>)> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let extras = record_extras(payload, s)?;
            let graphics: Vec<NoteGraphic> = extras
                .entries
                .iter()
                .filter(|&&(e, _)| {
                    read_u32_at(payload, e + CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_GRAPHIC)
                })
                .filter_map(|&(e, _)| {
                    let i32_at = |k: usize| {
                        read_u32_at(payload, e + GRAPHIC_POINTS + 4 * k).map(|v| v as i32)
                    };
                    Some(NoteGraphic {
                        kind: read_u32_at(payload, e + GRAPHIC_KIND)?,
                        points: [i32_at(0)?, i32_at(1)?, i32_at(2)?, i32_at(3)?],
                        line: LineShape::from_codes(
                            *payload.get(e + GRAPHIC_LINE)?,
                            *payload.get(e + GRAPHIC_LINE + 1)?,
                        ),
                        end: LineEnd::from_code(*payload.get(e + GRAPHIC_LINE + 2)?),
                        thickness: *payload.get(e + GRAPHIC_THICKNESS)?,
                        bend: match read_u32_at(payload, e + GRAPHIC_KIND)? {
                            BEND_KIND => Some(Bend {
                                shape: match *payload.get(e + BEND_SHAPE)? {
                                    0 => BendShape::Curve,
                                    1 => BendShape::CurveRelease,
                                    2 => BendShape::Straight,
                                    3 => BendShape::StraightRelease,
                                    b => BendShape::Other(b),
                                },
                                amount: *payload.get(e + BEND_SHAPE + 1)?,
                                peak: [
                                    read_u32_at(payload, e + BEND_PEAK)? as i32,
                                    read_u32_at(payload, e + BEND_PEAK + 4)? as i32,
                                ],
                            }),
                            _ => None,
                        },
                    })
                })
                .collect();
            (!graphics.is_empty())
                .then(|| Some((read_u32_at(payload, s - SENTINEL_OFFSET)?, graphics)))?
        })
        .collect()
}
