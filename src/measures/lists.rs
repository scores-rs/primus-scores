//! The lists in each `VOBJ` measure record: column spacing, playback
//! jumps and the rehearsal-mark number.
//!
//! From record offset +65 (+64 in the old layout), before the object
//! list, in this order:
//!
//! 1. **Column spacing** ([`ColumnSpace`]): a `u32` count of 13-byte
//!    entries — an `i32` offset, a `u32` tick, a `u32` column and a byte
//!    `1`. Each gives extra horizontal room (negative: less) before the
//!    notes starting at that tick, as PriMus stores a dragged note column.
//!    The column is the tick's index among the measure's distinct note and
//!    rest onsets in all voices; PriMus ignores an entry whose column
//!    doesn't match its tick.
//! 2. **Playback jumps**: a `u16` count and, if not `0`, a marker and that
//!    many `i16`s (see [`NO_JUMP`]).
//! 3. **Rehearsal mark**: a `u16` number (`1`, `2`, … in measure order,
//!    `0` for none), followed by four bytes (zero) if not `0`. The letter
//!    itself is a text object ([`RehearsalMark`]).
//!
//! With all three empty the lists take 8 bytes and the object list starts
//! at +73. The terminator record has the same lists. Column spacing is
//! written by [`crate::PriDocument::set_column_spaces`].

use super::*;

/// Where a `VOBJ` record's lists start (one less in the old layout);
/// with all of them empty, its object list is at +73.
pub(super) const VOBJ_LISTS: usize = 65;

/// Length of a column-spacing entry.
pub(super) const LIST_ENTRY_LEN: usize = 13;

/// Longest list accepted in a record.
pub(super) const MAX_LIST: usize = 64;

/// A `VOBJ` record's lists: its column spacings (as `(offset, tick,
/// column, flag byte)`), its playback jumps and its rehearsal-mark number
/// with the four bytes after it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RecordLists {
    pub(super) spaces: Vec<(i32, u32, u32, u8)>,
    pub(super) jumps: Vec<i16>,
    pub(super) rehearsal: u16,
    pub(super) rehearsal_tail: [u8; 4],
}

/// The lists of the `VOBJ` record at `at`, and where they end.
pub(super) fn record_lists(body: &[u8], at: usize, layout: Layout) -> Option<(RecordLists, usize)> {
    let mut p = at + layout.vobj(VOBJ_LISTS);
    let entries = u32_at(body, p)? as usize;
    if entries > MAX_LIST {
        return None;
    }
    p += 4;
    let spaces = (0..entries)
        .map(|i| {
            let e = p + i * LIST_ENTRY_LEN;
            Some((
                u32_at(body, e)? as i32,
                u32_at(body, e + 4)?,
                u32_at(body, e + 8)?,
                *body.get(e + 12)?,
            ))
        })
        .collect::<Option<_>>()?;
    p += LIST_ENTRY_LEN * entries;
    let values = usize::from(u16_at(body, p)?);
    p += 2;
    let mut jumps = Vec::new();
    if values > 0 {
        if values > MAX_LIST || !markers::is_marker(body.get(p..p + 4)?) {
            return None;
        }
        p += 4;
        jumps = (0..values)
            .map(|i| Some(u16_at(body, p + 2 * i)? as i16))
            .collect::<Option<_>>()?;
        p += 2 * values;
    }
    let rehearsal = u16_at(body, p)?;
    p += 2;
    let mut rehearsal_tail = [0; 4];
    if rehearsal != 0 {
        rehearsal_tail.copy_from_slice(body.get(p..p + 4)?);
        p += 4;
    }
    let lists = RecordLists {
        spaces,
        jumps,
        rehearsal,
        rehearsal_tail,
    };
    Some((lists, p))
}

impl RecordLists {
    fn encode(&self) -> Vec<u8> {
        let mut out = (self.spaces.len() as u32).to_le_bytes().to_vec();
        for &(offset, tick, column, flag) in &self.spaces {
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(&tick.to_le_bytes());
            out.extend_from_slice(&column.to_le_bytes());
            out.push(flag);
        }
        out.extend_from_slice(&(self.jumps.len() as u16).to_le_bytes());
        if !self.jumps.is_empty() {
            out.extend_from_slice(&markers::CLEAR);
            for j in &self.jumps {
                out.extend_from_slice(&j.to_le_bytes());
            }
        }
        out.extend_from_slice(&self.rehearsal.to_le_bytes());
        if self.rehearsal != 0 {
            out.extend_from_slice(&self.rehearsal_tail);
        }
        out
    }
}

/// Each measure record's lists, from a `VOBJ` body.
pub(super) fn vobj_lists(body: &[u8]) -> Option<Vec<RecordLists>> {
    let mut lists = vobj_lists_to_end(body)?;
    lists.pop();
    Some(lists)
}

/// Each measure record's lists and the terminator's (which holds the
/// playback jumps of the end of the piece), from a `VOBJ` body.
pub(super) fn vobj_lists_to_end(body: &[u8]) -> Option<Vec<RecordLists>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    records
        .iter()
        .map(|r| Some(record_lists(body, r.range.start, layout)?.0))
        .collect()
}

/// A `VOBJ` body with each measure record's lists changed by `change`
/// (given the measure and its lists — the terminator's too, as measure
/// `n`); `None` if the table isn't in the current layout or a list gets
/// too long.
pub(super) fn with_lists(
    body: &[u8],
    mut change: impl FnMut(usize, &mut RecordLists),
) -> Option<Vec<u8>> {
    let VobjTable {
        count_at,
        records,
        layout,
    } = vobj_records(body)?;
    let n = records.len() - 1;
    if layout != Layout::Current {
        return None;
    }
    let mut out = body[..count_at + 4].to_vec();
    for (k, r) in records.iter().enumerate() {
        let (mut lists, end) = record_lists(body, r.range.start, layout)?;
        change(k, &mut lists);
        if lists.spaces.len() > MAX_LIST || lists.jumps.len() > MAX_LIST {
            return None;
        }
        out.extend_from_slice(&body[r.range.start..r.range.start + VOBJ_LISTS]);
        out.extend_from_slice(&lists.encode());
        out.extend_from_slice(&body[end..r.range.end]);
    }
    out.extend_from_slice(&body[records[n].range.end..]);
    Some(out)
}

/// Extra horizontal space before a column of notes (a tick at which a
/// note or rest starts in some voice): `offset` in the units of
/// [`MeasureText`] positions (negative narrows), `column` the tick's index
/// among the measure's distinct onsets in all voices (PriMus ignores an
/// entry whose column doesn't match its tick).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnSpace {
    pub measure: usize,
    pub tick: u32,
    pub column: u32,
    pub offset: i32,
}

/// The column spacings of a `VOBJ` body's measures.
pub(crate) fn vobj_column_spaces(body: &[u8]) -> Option<Vec<ColumnSpace>> {
    Some(
        vobj_lists(body)?
            .into_iter()
            .enumerate()
            .flat_map(|(measure, l)| {
                l.spaces
                    .into_iter()
                    .map(move |(offset, tick, column, _)| ColumnSpace {
                        measure,
                        tick,
                        column,
                        offset,
                    })
            })
            .collect(),
    )
}

/// A `VOBJ` body with its column spacings replaced by `spaces`. Only the
/// current layout is handled.
pub(crate) fn with_column_spaces(body: &[u8], spaces: &[ColumnSpace]) -> Option<Vec<u8>> {
    with_lists(body, |k, lists| {
        lists.spaces = spaces
            .iter()
            .filter(|s| s.measure == k)
            .map(|s| (s.offset, s.tick, s.column, 1))
            .collect();
    })
}
