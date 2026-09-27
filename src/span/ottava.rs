//! Kind 1: ottava lines (8va, 8vb, 15ma, 15mb).
//!
//! Body layout (offsets from the timestamp). The older layout is 53 bytes,
//! the newer 57: 4 more zeros after the `ff` marker, moving the fields from
//! offset 34 to 38. Byte 34 tells them apart (the octave shift, never `0`,
//! in the older layout; a zero in the newer). PriMus Free saves the newer
//! layout and rejects the older one in a file written by its own version
//! ("unexpected end of file").
//!
//! | offset | meaning |
//! |---|---|
//! | 0-15 | timestamp, kind `1`, start note, end note |
//! | 16-27 | zeros; the two halves of a line split at a system break each store the other's timestamp here |
//! | 28-31 | `ff ff ff ff` |
//! | 32-33 (older), 32-37 (newer) | zeros |
//! | o | octaves, `i8`: `1` 8va, `2` 15ma, `-1` 8vb, `-2` 15mb (`3` loads but breaks the page layout) |
//! | o + 1 | `0xcd` or `0`; no visible effect |
//! | o + 2 | always `1`; `0` or `2` make PriMus reject the file |
//! | o + 3 .. o + 18 | four `i32`s `[x1, y1, x2, y2]` ([`Ottava::offsets`]) |
//!
//! with `o` = 34 (older) or 38 (newer). The notes under an ottava are stored
//! as they sound and drawn shifted. `x1` places the line's start from its
//! start note, `x2` its end from its end note; `y1` is its height from the
//! staff's bottom line (88 per staff step, negative up); `y2` greater than
//! `y1` draws the closing hook, towards the staff either way (real files
//! store `y1 + 263`). (Fields render-confirmed in PriMus Free.) Ottavas are
//! a Standard-edition feature; [`crate::writer::Span::ottava`] writes the
//! newer layout.

use super::*;

/// An ottava's body length: 57 (newer layout) if byte 34 is `0`, else 53.
pub(super) fn ottava_body_len(body: &[u8]) -> Option<usize> {
    Some(if *body.get(34)? == 0 {
        OTTAVA_NEWER_BODY_LEN
    } else {
        53
    })
}

pub(super) const OTTAVA_NEWER_BODY_LEN: usize = 57;

/// An ottava line (kind 1): how far it shifts the notes it spans and where
/// its line is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ottava {
    /// Octaves up (`1` "8va", `2` "15ma") or down (`-1` "8vb", `-2`
    /// "15mb"); the notes are stored as they sound.
    pub octaves: i8,
    /// `[x1, y1, x2, y2]`: the line's start `x` from its start note, its
    /// height (from the staff's bottom line, 88 per staff step, negative
    /// up), its end `x` from its end note, and a second height: `y2` greater
    /// than `y1` closes the line with a hook towards the staff (real files
    /// store `y1 + 263`), otherwise no hook.
    pub offsets: [i32; 4],
}

/// The ottava a kind-1 entry draws; `None` for other kinds.
pub(super) fn ottava(entry: &SpanEntry) -> Option<Ottava> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 1 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let b = r.raw.get(if prefixed { 4 } else { 0 }..)?;
    let at = ottava_body_len(b)? - 19;
    let mut offsets = [0; 4];
    for (k, v) in offsets.iter_mut().enumerate() {
        *v = i32::from_le_bytes(b.get(at + 3 + 4 * k..at + 7 + 4 * k)?.try_into().ok()?);
    }
    Some(Ottava {
        octaves: *b.get(at)? as i8,
        offsets,
    })
}
