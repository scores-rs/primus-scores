//! Kind 0: slurs — their placement, line style and stored curve.
//!
//! Body layout (offsets from the timestamp; 38 bytes plus the curve):
//!
//! | offset | meaning |
//! |---|---|
//! | 0-15 | timestamp, kind `0`, start note, end note |
//! | 16-27 | zeros |
//! | 28-31 | `ff ff ff ff` |
//! | 32-33 | zeros |
//! | 34 | point count: `4` on every ordinary slur, `13` on the one freely shaped (S-curved) slur seen |
//! | 35 | curve flag: `1` = the points follow the body |
//! | 36 | placement: `1` or `2` above (`1` in every corpus file), `0xfe` (-2) below, `0xff` PriMus chooses (what PriMus Free saves for a new slur) |
//! | 37 | line: `0` solid, `1` dotted, `2` dashed; `0xff` also draws dashed |
//! | 38.. | the curve, 8 × point count bytes, when byte 35 is `1` |
//!
//! A slur over more than two notes references only its first and last note.
//! Dotted and dashed slurs are a paid-edition style, but PriMus Free renders
//! them.
//!
//! # The curve
//!
//! All the points' heights (`i32`), then all their `x`s (`i32`). Four points
//! are one cubic Bézier curve: its start, two control points and its end.
//! The first two points are placed from the start note, the last two from the
//! end note, `x` positive to the right; heights count from the staff's bottom
//! line, 88 per staff step, negative up (as a glissando's). Rendered in
//! PriMus Free: all zeros draw a straight line on the bottom line from note to
//! note; control-point heights of `800` a bowl under the staff; ends at
//! `-1000` with control points at `-1800` an arch over it, flatter as the
//! control points' `x`s move inwards; end `x`s of `-800` and `800` extend it
//! past both notes. Thirteen points (`1 + 3 × 4`) chain four such curves; how
//! their `x`s are placed was not checked. Without a stored curve PriMus lays
//! the slur out itself.
//!
//! # Rare variants
//!
//! Two variants seen once each, their tails resembling a hairpin's close
//! (an `ff ff` pair, `CLEAR`, a repeated width-like value), not decoded:
//! byte 34 `1` with byte 35 not `1` adds 4 bytes (42 in all; end note `0`),
//! and a body with `CLEAR` at offset 23 is 39 bytes (start and end note `0`).
//!
//! Written slurs ([`crate::writer::Span::slur`]) store point count `4`,
//! placement `0xff` and the line; a curve
//! ([`crate::writer::Span::with_curve`]) sets the flag and its 4 points.

use super::*;

/// Bytes per stored curve point (a height and an `x`, both `i32`).
pub(super) const KIND_0_POINT_LEN: usize = 8;

/// The extra bytes of the variant with byte 34 `1` (and byte 35 not `1`).
pub(super) const KIND_0_SECOND_EXTENSION_LEN: usize = 4;

/// Where `CLEAR` starts in the 39-byte variant (25 in the 42-byte one);
/// checked only when neither flag applies.
pub(super) const KIND_0_THIRD_SHAPE_MAGIC_OFFSET: usize = 23;

pub(super) const KIND_0_THIRD_SHAPE_BODY_LEN: usize = 39;

/// The line a slur (body offset 37) or a horizontal line is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlurLine {
    Solid,
    Dotted,
    Dashed,
}

/// A slur's line byte: `0` solid, `1` dotted, `2` dashed (`0xff` also
/// draws dashed).
pub(super) const SLUR_LINE_OFFSET: usize = 37;

/// A slur's stored curve as `(x, y)` points; `None` for other kinds and
/// when byte 35 isn't `1`. See [`SpanEntry::slur_curve`].
pub(super) fn slur_curve(entry: &SpanEntry) -> Option<Vec<(i32, i32)>> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 0 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let b = r.raw.get(if prefixed { 4 } else { 0 }..)?;
    if *b.get(35)? != 1 {
        return None;
    }
    let n = usize::from(*b.get(34)?);
    let at = |k: usize| {
        Some(i32::from_le_bytes(
            b.get(38 + 4 * k..42 + 4 * k)?.try_into().ok()?,
        ))
    };
    (0..n).map(|k| Some((at(n + k)?, at(k)?))).collect()
}

/// The curve bytes for `points`: the heights, then the `x`s (see
/// [`slur_curve`]).
pub(crate) fn encode_slur_curve(points: &[(i32, i32)]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 * points.len());
    for &(_, y) in points {
        b.extend_from_slice(&y.to_le_bytes());
    }
    for &(x, _) in points {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b
}

/// The line a slur entry is drawn with; `None` for other kinds.
pub(super) fn slur_line(entry: &SpanEntry) -> Option<SlurLine> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 0 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let body = if prefixed { 4 } else { 0 };
    Some(match *r.raw.get(body + SLUR_LINE_OFFSET)? {
        0 => SlurLine::Solid,
        1 => SlurLine::Dotted,
        _ => SlurLine::Dashed,
    })
}
