//! Kind 5: lines from note to note — arrows, waves, kinked lines, barré and text lines.
//!
//! Seen as an arrow to a note with a hidden head, a kinked line rising into
//! a note, a barré's dashed bracket with its Roman numeral ("CXXII - - -"),
//! voice-leading lines between chords and lines between the steps of a
//! scale, and a dashed line after a text ("poco cresc.").
//!
//! Body layout (offsets from the timestamp; 75 bytes, 84 in the newer
//! layout):
//!
//! | offset | meaning |
//! |---|---|
//! | 0-3 | timestamp |
//! | 4-7 | kind `5` |
//! | 8-11 | variant: `1` on most lines, `5` on a barré, `0`/`2` elsewhere (not decoded) |
//! | 12-15, 16-19 | start note, end note |
//! | 20-31 | zeros |
//! | 32-35 | `ff ff ff ff` |
//! | 36-37 | zeros |
//! | 38-53 | four `i32`s `[x1, y1, x2, y2]`: where the ends are drawn ([`NoteLine::offsets`]) |
//! | 54 | text flag: `1` a glyph text follows the body, `2` a text object |
//! | 57 | `1`: 7 more bytes follow the body (one sample; not decoded) |
//! | 62 | shape ([`LineShape`]) |
//! | 63 | the shape's parameter |
//! | 64-67 | end ([`LineEnd`]), a `u32` |
//! | 68-74 | `1e 00 00 32 00 46 00` in the newer layout (zeros at 71 and 73 in the older; not decoded) |
//!
//! **Newer layout**: 9 more bytes after the body — a zero, `SET`, four
//! zeros (PriMus 1.1's tutorial lines; what current versions need: PriMus
//! Free rejects a written 75-byte line as "wrong bool - data corruption").
//! [`crate::writer::Span::line`] writes this layout.
//!
//! **Ends**: `x1` is measured from the start note, `x2` from the end note
//! (positive to the right), the heights from the staff's bottom line, 88
//! per staff step, negative up; each value moves its end. With all four zero
//! PriMus draws a level line on the bottom line. The showcase's arrow rising
//! to a high note stores `385, -383, -89, -1368`.
//!
//! **Shapes** (offset 62, parameter at 63): `0` straight, the parameter the
//! dash pattern (`0` solid, `1`-`4` dashed); `1` nothing drawn; `2` a
//! horizontal wave; `3` a wave from note to note, as a glissando; `7` a
//! kinked line, rising from the first note, then running on to the second,
//! the parameter how high (`28` a small lift, `60` far above the staff).
//!
//! **Ends** (offset 64): `0` none, `1` dot, `2` a stroke across, `3` open
//! arrowhead, `4` filled arrowhead, `5`/`6` a hook to either side (the
//! barré's is `6`), `7`/`8` half an arrowhead on either side.
//!
//! **Glyph text** (flag `1`, a barré's numeral): after the body a glyph
//! count byte, that many `u16` glyph codes (`f6 f7 f7 f9 f9` = "CXXII":
//! `0xf6` C, `0xf7` X, `0xf9` I), then 22 bytes (two points and a flag
//! word; not decoded). One sample.
//!
//! **Text object** (flag `2`): after the body 45 bytes (style, position;
//! not decoded), the text's length (`u32`), its characters (Latin-1), a
//! count (`u32`) and that many `u16` character widths. PriMus reads the
//! length as given: a wrong one fails loading ("error reading string").
//! Texts are stored as typed (one real text, `\ipocorit.`, renders
//! literally).
//!
//! (Fields render-confirmed in PriMus Free.)

use super::*;

/// The bytes added after a kind-5 body when its byte 57 is `1`.
pub(super) const KIND_5_EXTENSION_LEN: usize = 7;

/// Kind 5's plain body length, where its text block (if any) starts.
pub(super) const KIND_5_BODY_LEN: usize = 75;

/// Body offset of the text flag: `1` a glyph text follows the body (a
/// count byte, `u16` glyph codes, then 22 bytes), `2` a text object.
pub(super) const KIND_5_TEXT_FLAG: usize = 54;

/// The bytes after a glyph text's glyph codes.
pub(super) const KIND_5_TEXT_TAIL_LEN: usize = 22;

/// The newer layout's tail after the body: a zero, `SET`, four zeros.
pub(super) const KIND_5_NEWER_TAIL_LEN: usize = 9;

/// A text object's bytes before its length: 45 (style, position). Then the
/// length, the characters, a count and that many `u16` widths.
pub(super) const KIND_5_TEXT_OBJECT_HEAD: usize = 45;

/// Body offset of the shape byte (its parameter follows).
pub(super) const KIND_5_SHAPE: usize = 62;

/// Body offset of the four end values ([`NoteLine::offsets`]).
pub(super) const KIND_5_OFFSETS: usize = 38;

/// Body offset of the end byte.
pub(super) const KIND_5_END: usize = 64;

/// A line between two notes (a kind-5 `SPAN` entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteLine {
    /// The 4-byte field after the kind: `1` on most lines, `5` on a
    /// barré, `0`/`2` elsewhere (not decoded).
    pub variant: u32,
    /// How the line is drawn.
    pub shape: LineShape,
    /// What the line ends in at its second note.
    pub end: LineEnd,
    /// Where the ends are drawn, `[x1, y1, x2, y2]`: `x1` from the start
    /// note, `x2` from the end note, the heights from the staff's bottom
    /// line (88 per staff step, negative up). All zero: a level line on the
    /// bottom line.
    pub offsets: [i32; 4],
    /// A glyph text drawn with it (a barré's Roman numeral), as PriMus's
    /// glyph codes (`0xf6` C, `0xf7` X, `0xf9` I seen); empty for none.
    pub text_glyphs: Vec<u16>,
    /// A text drawn at the line's start, as a text object ("poco cresc."
    /// before a dashed line); `None` for none.
    pub text: Option<String>,
}

/// A [`NoteLine`]'s shape (body offset 62) and its parameter (63).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineShape {
    /// A straight line; `dashes` `0` solid, `1`-`4` dashed patterns.
    Straight {
        dashes: u8,
    },
    /// Nothing drawn (`1`).
    Hidden,
    /// A horizontal wavy line (`2`).
    HorizontalWave,
    /// A wavy line from note to note, as a glissando (`3`).
    Wave,
    /// A kinked line: rising from the first note, then running on to the
    /// second (`7`), `height` how far it rises.
    Kinked {
        height: u8,
    },
    Other {
        shape: u8,
        parameter: u8,
    },
}

/// What a [`NoteLine`] ends in (body offset 64).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    None,
    Dot,
    /// A short stroke across the line.
    Stroke,
    OpenArrow,
    FilledArrow,
    /// A hook to one side (`5`) or the other (`6`, a barré's).
    Hook {
        other_side: bool,
    },
    /// Half an arrowhead, on one side (`7`) or the other (`8`).
    HalfArrow {
        other_side: bool,
    },
    Other(u8),
}

impl LineShape {
    /// The shape for a shape byte and its parameter.
    pub fn from_codes(shape: u8, parameter: u8) -> LineShape {
        match (shape, parameter) {
            (0, dashes) => LineShape::Straight { dashes },
            (1, 0) => LineShape::Hidden,
            (2, 0) => LineShape::HorizontalWave,
            (3, 0) => LineShape::Wave,
            (7, height) => LineShape::Kinked { height },
            (shape, parameter) => LineShape::Other { shape, parameter },
        }
    }

    /// Its shape byte and parameter.
    pub fn codes(self) -> (u8, u8) {
        match self {
            LineShape::Straight { dashes } => (0, dashes),
            LineShape::Hidden => (1, 0),
            LineShape::HorizontalWave => (2, 0),
            LineShape::Wave => (3, 0),
            LineShape::Kinked { height } => (7, height),
            LineShape::Other { shape, parameter } => (shape, parameter),
        }
    }
}

impl LineEnd {
    /// The end for an end byte.
    pub fn from_code(code: u8) -> LineEnd {
        match code {
            0 => LineEnd::None,
            1 => LineEnd::Dot,
            2 => LineEnd::Stroke,
            3 => LineEnd::OpenArrow,
            4 => LineEnd::FilledArrow,
            5 => LineEnd::Hook { other_side: false },
            6 => LineEnd::Hook { other_side: true },
            7 => LineEnd::HalfArrow { other_side: false },
            8 => LineEnd::HalfArrow { other_side: true },
            other => LineEnd::Other(other),
        }
    }

    /// Its end byte.
    pub fn code(self) -> u8 {
        match self {
            LineEnd::None => 0,
            LineEnd::Dot => 1,
            LineEnd::Stroke => 2,
            LineEnd::OpenArrow => 3,
            LineEnd::FilledArrow => 4,
            LineEnd::Hook { other_side } => 5 + u8::from(other_side),
            LineEnd::HalfArrow { other_side } => 7 + u8::from(other_side),
            LineEnd::Other(c) => c,
        }
    }
}

/// A kind-5 body (without leading field) for a line from `start` to `end`
/// in the newer, 84-byte layout, its ends at `offsets`
/// ([`NoteLine::offsets`]).
pub(crate) fn encode_note_line(
    timestamp: u32,
    start: u32,
    end: u32,
    shape: LineShape,
    line_end: LineEnd,
    offsets: [i32; 4],
) -> Vec<u8> {
    let mut b = Vec::with_capacity(KIND_5_BODY_LEN);
    for v in [timestamp, 5, 1, start, end] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&[0; 12]);
    b.extend_from_slice(&[0xff; 4]);
    b.resize(KIND_5_OFFSETS, 0);
    for v in offsets {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.resize(KIND_5_SHAPE, 0);
    let (code, parameter) = shape.codes();
    b.extend_from_slice(&[code, parameter]);
    b.extend_from_slice(&u32::from(line_end.code()).to_le_bytes());
    b.extend_from_slice(&[0x1e, 0, 0, 0x32, 0, 0x46, 0]);
    debug_assert_eq!(b.len(), KIND_5_BODY_LEN);
    b.push(0);
    b.extend_from_slice(&markers::SET);
    b.extend_from_slice(&[0; 4]);
    debug_assert_eq!(b.len(), KIND_5_BODY_LEN + KIND_5_NEWER_TAIL_LEN);
    b
}

/// The line a kind-5 entry draws; `None` for other kinds.
pub(super) fn note_line(entry: &SpanEntry) -> Option<NoteLine> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 5 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let b = r.raw.get(if prefixed { 4 } else { 0 }..)?;
    let (shape, parameter) = (*b.get(KIND_5_SHAPE)?, *b.get(KIND_5_SHAPE + 1)?);
    let text_glyphs = if b.get(KIND_5_TEXT_FLAG) == Some(&1) {
        let n = usize::from(*b.get(KIND_5_BODY_LEN)?);
        (0..n)
            .map(|i| {
                let at = KIND_5_BODY_LEN + 1 + 2 * i;
                Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
            })
            .collect::<Option<_>>()?
    } else {
        Vec::new()
    };
    let text = if b.get(KIND_5_TEXT_FLAG) == Some(&2) {
        let at = KIND_5_BODY_LEN + KIND_5_TEXT_OBJECT_HEAD;
        let len = u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
        // Latin-1, as PriMus's other texts.
        Some(
            b.get(at + 4..at + 4 + len)?
                .iter()
                .map(|&c| char::from(c))
                .collect(),
        )
    } else {
        None
    };
    let offsets = [0, 4, 8, 12].map(|k| KIND_5_OFFSETS + k).map(|at| {
        b.get(at..at + 4)
            .map_or(0, |v| i32::from_le_bytes(v.try_into().unwrap()))
    });
    Some(NoteLine {
        offsets,
        text,
        variant: u32::from_le_bytes(b.get(8..12)?.try_into().ok()?),
        shape: LineShape::from_codes(shape, parameter),
        end: LineEnd::from_code(*b.get(KIND_5_END)?),
        text_glyphs,
    })
}
