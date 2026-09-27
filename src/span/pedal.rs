//! Kind 4: sustain-pedal brackets and their lifts.
//!
//! "Ped." under the start note and a line to the release, drawn at the end
//! note. Body layout (offsets from the timestamp; 64 bytes, as PriMus Free
//! saves it):
//!
//! | offset | meaning |
//! |---|---|
//! | 0-15 | timestamp, kind `4`, start note, end note |
//! | 16-27 | zeros |
//! | 28-31 | `ff ff ff ff` |
//! | 32-37 | zeros |
//! | 38-41, 42-45 | the same `u32` twice, growing with the bracket's length (`438`, `1054` in two samples) |
//! | 46-49 | `CLEAR` |
//! | 50-55 | `03 01 00 00 00 00` |
//! | 56 | `245` |
//! | 57-63 | zeros |
//!
//! The repeated value and byte 56 are layout PriMus recomputes: brackets
//! written with `614` and `245` ([`crate::writer::Span::pedal`]) render at
//! their own length in PriMus Free.
//!
//! # Lifts
//!
//! A bracket can lift the pedal and put it straight down again at notes
//! along it (a "^" notch in the line; a paid-edition option). Only an older
//! layout with lifts has been seen (PriMus's notation showcase, two lifts):
//! the lift count (`u32`) at body offset 16, right after the end note, then
//! each lift's note identity; at the entry's end the count again, with a
//! value per lift. The body is 60 + 8 × lifts bytes. A bracket without
//! lifts has `0` at offset 16 (the zero run).

use super::*;

/// Body offset of the lift count; each lift's note identity follows.
pub(super) const PEDAL_LIFT_COUNT: usize = 16;

/// A body with lifts is this long plus [`PEDAL_LIFT_LEN`] per lift.
pub(super) const PEDAL_LIFTS_BASE_LEN: usize = 60;

pub(super) const PEDAL_LIFT_LEN: usize = 8;

/// The largest lift count accepted; larger values are not a count.
pub(super) const MAX_PEDAL_LIFTS: usize = 64;

/// A kind-4 body's lift count; `None` for none (or an implausible value).
pub(super) fn pedal_lift_count(body: &[u8]) -> Option<usize> {
    let n = u32::from_le_bytes(
        body.get(PEDAL_LIFT_COUNT..PEDAL_LIFT_COUNT + 4)?
            .try_into()
            .ok()?,
    ) as usize;
    (1..=MAX_PEDAL_LIFTS).contains(&n).then_some(n)
}

/// The lift notes of a kind-4 entry, as identities (empty for none);
/// `None` for other kinds. See [`SpanEntry::pedal_lifts`].
pub(super) fn pedal_lifts(entry: &SpanEntry) -> Option<Vec<u32>> {
    let SpanEntry::Other(r) = entry else {
        return None;
    };
    if r.kind() != 4 {
        return None;
    }
    let prefixed = u32::from_le_bytes(r.raw.get(..4)?.try_into().ok()?) < LEADING_FIELD_MAX;
    let b = r.raw.get(if prefixed { 4 } else { 0 }..)?;
    let Some(n) = pedal_lift_count(b) else {
        return Some(Vec::new());
    };
    (0..n)
        .map(|i| {
            let at = PEDAL_LIFT_COUNT + 4 + 4 * i;
            Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
        })
        .collect()
}
