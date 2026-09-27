//! Grace notes.
//!
//! A grace note is a note record of kind `1` (`id + 13`). Its style bytes
//! at `id + 55`/`56` are `(1, 2)`, or `(9, 2)` with a slash through stem
//! and flag (bit `0x08`); ordinary notes have `(0, 0..=2)`. The flag word at
//! `id + 57` is set on every grace note (and on about a third of other
//! notes); without it a written grace note's stem points down and its slur
//! to the main note is drawn as a stub.
//!
//! A grace note stores its written value as its duration (480 for an
//! eighth) but takes no time: its start tick is the main note's minus 120
//! per grace note from it up to the main note (a group of four before tick
//! 960 starts at 480, 600, 720 and 840). Before a measure's first note this
//! is negative, read as no start tick. A grace chord's tones share one
//! record. Grace records do count in the measure's `VCBA` element count.
//! Other bytes that differ (offsets 25–38, and an `i16` in each tone entry,
//! `-360` on eighths and `-120` on sixteenths) are layout: changing them
//! doesn't change the rendering.
//!
//! PriMus Free can't enter grace notes (Standard edition and up) but draws
//! them; the writer writes them ([`crate::writer::Grace`]).

use super::*;

/// A note record's kind, at record offset 13: `0` ordinary, `1` grace,
/// `2` cue size.
pub(crate) const NOTE_KIND_FROM_ID: usize = 13;

pub(crate) const NOTE_KIND_GRACE: u8 = 1;

/// A grace note's style bytes, at record offsets 55 and 56.
pub(crate) const GRACE_STYLE_FROM_ID: usize = 55;

/// A flag word at record offset 57: set (`b2 fa b1 fa`, [`markers::SET`]) on
/// every grace note in real files, and on about a third of other notes.
/// Setting it on a written grace note turns its stem up (and lets PriMus
/// draw a slur from it properly); left clear, its stem pointed down.
pub(crate) const STEM_UP_FROM_ID: usize = 57;

/// The style bit for a slash through the grace note's stem and flag.
pub(crate) const GRACE_SLASHED: u8 = 0x08;

/// A grace note: drawn small before the note it ornaments, taking no time
/// of the measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraceNote {
    /// A slash through its stem and flag (an acciaccatura).
    pub slashed: bool,
}

/// Every grace note record in an `ELST` payload, as `(identity, grace)`, in
/// payload order.
pub(crate) fn decode_grace_notes(payload: &[u8]) -> Vec<(u32, GraceNote)> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let id = s - SENTINEL_OFFSET;
            let (&element_type, &kind, &style) = (
                payload.get(id + 4)?,
                payload.get(id + NOTE_KIND_FROM_ID)?,
                payload.get(id + GRACE_STYLE_FROM_ID)?,
            );
            (element_type == 0 && kind == NOTE_KIND_GRACE).then(|| {
                (
                    read_u32_at(payload, id).unwrap_or(0),
                    GraceNote {
                        slashed: style & GRACE_SLASHED != 0,
                    },
                )
            })
        })
        .collect()
}
