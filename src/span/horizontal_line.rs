//! Kind 3: horizontal lines between notes (continuation lines).
//!
//! A level line from one note to another, solid, dotted or dashed — the
//! continuation line after a "cresc." or "rit.". Every one of the 8 real
//! entries in the corpora is dotted, above or below the staff.
//!
//! Body layout (offsets from the timestamp; 59 bytes). The newer layout has
//! 4 more zeros before the style byte than the older:
//!
//! | newer | older | meaning |
//! |---|---|---|
//! | 0-15 | 0-15 | timestamp, kind `3`, start note, end note |
//! | 16-27 | 16-27 | zeros |
//! | 28-31 | 28-31 | `ff ff ff ff` (`ff ff 10 00` in one older entry) |
//! | 32-37 | 32-33 | zeros |
//! | 38 | 34 | style: `0` solid, `1` dotted, `2` dashed (as a slur's) |
//! | 39-42 | 35-38 | `CLEAR` (`SET` also accepted) |
//! | 43-46 | 39-42 | `y`: height from the staff's bottom line, 88 per staff step, negative up (`-1000` above the staff, `0` on the bottom line, `880` ten steps below it) |
//! | 47-50 | 43-46 | `y2`: stored equal to `y`; changing it alone changes nothing drawn |
//! | 51-54 | 47-50 | `x1`: the start's shift from the start note (positive to the right) |
//! | 55-58 | 51-54 | `x2`: how far the line runs past the end note |
//! | — | 55-58 | not decoded (a timestamp-like value) |
//!
//! When body byte 34 is `1` — in the older layout, a dotted line's style
//! byte — 8 more bytes follow (67 in all): two `u32`s, not decoded (`3, 0`
//! and `2`, a note-identity-like value, in the two samples). (Fields
//! render-confirmed in PriMus Free.) [`crate::writer::Span::horizontal_line`]
//! writes the newer layout.

use super::*;

/// The bytes added to a kind-3 body when its byte 34 is `1`.
pub(super) const KIND_3_EXTENSION_LEN: usize = 8;

/// A horizontal line from note to note (kind 3), as the continuation line
/// after "cresc." or "rit.".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HorizontalLine {
    /// `0` solid, `1` dotted (short dashes far apart), `2` dashed.
    pub style: SlurLine,
    /// Its height from the staff's bottom line (88 per staff step,
    /// negative up), as a glissando's.
    pub y: i32,
    /// A second height, stored equal to `y`; changing it alone changed
    /// nothing drawn (the line stays level).
    pub y2: i32,
    /// Where it starts, from its start note (positive to the right).
    pub x1: i32,
    /// How far it runs past its end note (`0`: to the end note).
    pub x2: i32,
}

/// Where a kind-3 body's marker sits in the older layout, and (next) in the
/// newer one; the style byte precedes it.
pub(super) const HORIZONTAL_LINE_MARKER_OLD: usize = 35;

pub(super) const HORIZONTAL_LINE_MARKER: usize = 39;

/// The horizontal line a kind-3 entry draws; `None` for other kinds.
pub(super) fn horizontal_line(entry: &SpanEntry) -> Option<HorizontalLine> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 3 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let b = r.raw.get(if prefixed { 4 } else { 0 }..)?;
    let is_marker = |at: usize| matches!(b.get(at..at + 4), Some(m) if m == crate::markers::SET || m == crate::markers::CLEAR);
    let m = [HORIZONTAL_LINE_MARKER, HORIZONTAL_LINE_MARKER_OLD]
        .into_iter()
        .find(|&m| is_marker(m))?;
    let i32_at = |k: usize| {
        Some(i32::from_le_bytes(
            b.get(m + 4 + 4 * k..m + 8 + 4 * k)?.try_into().ok()?,
        ))
    };
    Some(HorizontalLine {
        style: match *b.get(m - 1)? {
            0 => SlurLine::Solid,
            1 => SlurLine::Dotted,
            _ => SlurLine::Dashed,
        },
        y: i32_at(0)?,
        y2: i32_at(1)?,
        x1: i32_at(2)?,
        x2: i32_at(3)?,
    })
}

/// A kind-3 body (without leading field) in the newer, 59-byte layout.
pub(crate) fn encode_horizontal_line(
    timestamp: u32,
    start: u32,
    end: u32,
    line: &HorizontalLine,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(59);
    for v in [timestamp, 3, start, end] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&[0; 12]);
    b.extend_from_slice(&[0xff; 4]);
    b.extend_from_slice(&[0; 6]);
    b.push(match line.style {
        SlurLine::Solid => 0,
        SlurLine::Dotted => 1,
        SlurLine::Dashed => 2,
    });
    b.extend_from_slice(&crate::markers::CLEAR);
    for v in [line.y, line.y2, line.x1, line.x2] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}
