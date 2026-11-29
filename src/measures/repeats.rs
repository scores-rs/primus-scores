//! Repeat endings (voltas) and the playback jumps PriMus derives from
//! repeats.
//!
//! # Repeat endings
//!
//! The "1." / "2." brackets are a list in the score `VOBJ` ending where
//! the measure table starts. It follows `00 00 00 00`, a marker and a run
//! of `ff ff ff ff` words (1 to 5; one real file has a marker instead):
//! a `u32` count, then per ending ([`RepeatEnding`]):
//!
//! | Bytes | Field |
//! |---|---|
//! | 0-1 | `u16` first measure (from 0) |
//! | 2-3 | `u16` last measure |
//! | 4-7 | `u32` label length |
//! | 8.. | the label, Windows-1252 ("1.", "2.", "1.-3.", …) |
//! | then 4 | a marker: set if the right end is open (the usual last ending), else clear |
//! | then 4 | `u32` `0` |
//!
//! PriMus lays the brackets out itself. The repeat barlines are the
//! measure table's own barline codes. Read and written by
//! [`crate::PriDocument::repeat_endings`] and
//! [`crate::PriDocument::set_repeat_endings`].
//!
//! # Playback jumps
//!
//! Each measure record's playback-jump list holds one `i16` per pass
//! through the measure: the measure playback goes on at instead of playing
//! it, or [`NO_JUMP`] to play it. With "1." and "2." endings, the first
//! ending gets `[NO_JUMP, start of the second]` and the second `[start of
//! the repeat]`; a plain repeat puts `[start, NO_JUMP]` on the measure after
//! it — for a repeat closing the last measure, on the table's terminator.
//! Measures without a jump have an empty list.
//!
//! PriMus recomputes the jumps from barlines and endings on saving, but
//! only for the piece it shows; later pieces of a document may store none.
//! Derived this way they match the stored jumps in all real pieces that
//! store any, except two pieces saved by PriMus 1.1 that store `[-2, -1,
//! -2]` on a measure closed by a repeat (meaning of `-1` unknown). Texts
//! such as "Fine" play no part. The writers store the derived jumps.

use super::*;

/// The playback jumps PriMus derives from repeat barlines and endings:
/// one list per measure (per pass, the measure to jump to or [`NO_JUMP`]),
/// then one for the end of the piece (the terminator); empty where there
/// is no jump.
pub(crate) fn playback_jumps(barlines: &[Barline], endings: &[RepeatEnding]) -> Vec<Vec<i16>> {
    let mut jumps = vec![Vec::new(); barlines.len() + 1];
    let mut start = 0;
    for (k, &barline) in barlines.iter().enumerate() {
        if matches!(
            barline,
            Barline::RepeatEnd | Barline::RepeatEndStart | Barline::RepeatEndStartHeavy
        ) {
            let first = endings.iter().find(|e| usize::from(e.last) == k);
            let next = endings.iter().find(|e| usize::from(e.first) == k + 1);
            match (first, next) {
                // The first ending is skipped on the second pass, and the
                // second one's start is where the first pass turns back.
                (Some(first), Some(next)) => {
                    jumps[usize::from(first.first)] = vec![NO_JUMP, next.first as i16];
                    jumps[k + 1] = vec![start as i16];
                }
                _ => jumps[k + 1] = vec![start as i16, NO_JUMP],
            }
        }
        if matches!(
            barline,
            Barline::RepeatStart | Barline::RepeatEndStart | Barline::RepeatEndStartHeavy
        ) {
            start = k + 1;
        }
    }
    jumps
}

/// In a measure's playback-jump list: this pass plays the measure.
pub const NO_JUMP: i16 = -2;

/// A `VOBJ` body with each measure record's playback jumps replaced by
/// `jumps` (one list per measure and one for the end, as from
/// [`playback_jumps`]; missing lists are empty). Current layout only.
pub(crate) fn with_playback_jumps(body: &[u8], jumps: &[Vec<i16>]) -> Option<Vec<u8>> {
    with_lists(body, |k, lists| {
        lists.jumps = jumps.get(k).cloned().unwrap_or_default()
    })
}

/// Each measure record's playback jumps, then the terminator's (the end
/// of the piece), from a `VOBJ` body (see [`playback_jumps`]).
pub(crate) fn vobj_playback_jumps(body: &[u8]) -> Option<Vec<Vec<i16>>> {
    Some(
        vobj_lists_to_end(body)?
            .into_iter()
            .map(|l| l.jumps)
            .collect(),
    )
}

/// A repeat ending ("1.", "2." bracket, *volta*) over measures `first` to
/// `last` (from 0, both included), labelled `text`; `open` leaves its
/// right end without a downward stroke (the usual last ending).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepeatEnding {
    pub first: u16,
    pub last: u16,
    pub text: String,
    pub open: bool,
}

impl RepeatEnding {
    /// An ending over the single measure `measure`.
    pub fn new(measure: u16, text: impl Into<String>) -> RepeatEnding {
        RepeatEnding {
            first: measure,
            last: measure,
            text: text.into(),
            open: false,
        }
    }

    /// This ending over measures up to `last`.
    pub fn to(self, last: u16) -> RepeatEnding {
        RepeatEnding { last, ..self }
    }

    /// This ending with an open right end.
    pub fn open(self) -> RepeatEnding {
        RepeatEnding { open: true, ..self }
    }
}

/// Longest ending label accepted.
pub(super) const MAX_ENDING_TEXT: usize = 32;

/// The repeat-ending list in a `VOBJ` body: where its count starts, where
/// it ends, and its entries. It follows a run of `ff ff ff ff` words (or a
/// marker) and ends where the measure table starts; without a readable
/// table, it is the first list after `00 00 00 00`, a marker and such a
/// run that parses.
pub(super) fn find_endings(body: &[u8]) -> Option<(usize, usize, Vec<RepeatEnding>)> {
    let ff = |i: usize| body.get(i..i + 4) == Some(&[0xff; 4]);
    if let Some(table) = vobj_records(body) {
        // (One real file has a marker instead of the run.)
        return (4..table.count_at.saturating_sub(3))
            .filter(|&i| (ff(i - 4) || markers::is_marker(&body[i - 4..i])) && !ff(i))
            .find_map(|at| {
                let (end, endings) = parse_endings(body, at)?;
                (end == table.count_at).then_some((at, end, endings))
            });
    }
    let anchor = [0, 0, 0, 0, 0xd2, 0xba, 0xd1, 0xba];
    (0..body.len().saturating_sub(anchor.len()))
        .filter(|&i| body[i..i + 8] == anchor)
        .find_map(|i| {
            // At least one `ff ff ff ff` word (1-5 in real files); without
            // one, the anchor is something else.
            let mut at = i + 8;
            while ff(at) {
                at += 4;
            }
            if at == i + 8 {
                return None;
            }
            let (end, endings) = parse_endings(body, at)?;
            Some((at, end, endings))
        })
}

/// The repeat-ending list whose count is at `at`: where it ends, and its
/// entries.
pub(super) fn parse_endings(body: &[u8], at: usize) -> Option<(usize, Vec<RepeatEnding>)> {
    let count = u32_at(body, at)? as usize;
    if count > 255 {
        return None;
    }
    let mut pos = at + 4;
    let mut endings = Vec::with_capacity(count);
    for _ in 0..count {
        let (first, last) = (u16_at(body, pos)?, u16_at(body, pos + 2)?);
        let len = u32_at(body, pos + 4)? as usize;
        if len > MAX_ENDING_TEXT || last < first {
            return None;
        }
        let text = body.get(pos + 8..pos + 8 + len)?;
        let marker = body.get(pos + 8 + len..pos + 12 + len)?;
        if marker != markers::CLEAR && marker != markers::SET
            || body.get(pos + 12 + len..pos + 16 + len)? != [0; 4]
        {
            return None;
        }
        let (text, _, _) = encoding_rs::WINDOWS_1252.decode(text);
        endings.push(RepeatEnding {
            first,
            last,
            text: text.into_owned(),
            open: marker == markers::SET,
        });
        pos += 16 + len;
    }
    Some((pos, endings))
}

/// The repeat endings in a `VOBJ` body — see [`RepeatEnding`].
pub(crate) fn vobj_repeat_endings(body: &[u8]) -> Option<Vec<RepeatEnding>> {
    find_endings(body).map(|(_, _, e)| e)
}

/// `body` with its repeat-ending list replaced by `endings`; `None` if the
/// list wasn't found or a label isn't representable (Windows-1252, at most
/// 32 bytes).
pub(crate) fn with_repeat_endings(body: &[u8], endings: &[RepeatEnding]) -> Option<Vec<u8>> {
    let (at, end, _) = find_endings(body)?;
    let mut out = body[..at].to_vec();
    out.extend_from_slice(&u32::try_from(endings.len()).ok()?.to_le_bytes());
    for e in endings {
        let (text, _, unmappable) = encoding_rs::WINDOWS_1252.encode(&e.text);
        if unmappable || text.len() > MAX_ENDING_TEXT || e.last < e.first {
            return None;
        }
        out.extend_from_slice(&e.first.to_le_bytes());
        out.extend_from_slice(&e.last.to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(&text);
        out.extend_from_slice(if e.open {
            &markers::SET
        } else {
            &markers::CLEAR
        });
        out.extend_from_slice(&[0; 4]);
    }
    out.extend_from_slice(&body[end..]);
    Some(out)
}
