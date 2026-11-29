//! Staff groups: barlines drawn through, brackets and braces.
//!
//! A score `VOBJ` holds, after a float `1.0` and a byte `2`
//! (`00 00 80 3f 02`), a `u32` `1` and three lists, each a `u32` count
//! and 16-byte entries of four `u32`s — first staff, last staff, `0`, and
//! the first staff again (nearly always; written so):
//!
//! 1. the staves whose **barlines** are drawn through (every staff in
//!    exactly one group),
//! 2. the staves joined by a **bracket** (a choir, a string section),
//! 3. the staves joined by a **brace** (a piano).
//!
//! Staff indices are within the piece. PriMus draws a group over as many
//! staves as its range says, so a staff inserted inside a group must widen
//! it ([`crate::PriDocument::add_staff`] does). Read and written by
//! [`crate::PriDocument::piece_staff_groups`] and
//! [`crate::PriDocument::set_staff_groups`].

use super::*;

/// A piece's staff groups: inclusive ranges of staff indices (within the
/// piece).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaffGroups {
    /// Staves whose barlines are drawn through; every staff is in one.
    pub barlines: Vec<(usize, usize)>,
    /// Staves joined by a bracket (a choir, a string section).
    pub brackets: Vec<(usize, usize)>,
    /// Staves joined by a brace (a piano).
    pub braces: Vec<(usize, usize)>,
}

/// What precedes the staff-group lists' `u32` `1` in a score `VOBJ` (a
/// float `1.0` and a byte `2`).
pub(super) const GROUPS_LEAD: [u8; 5] = [0, 0, 0x80, 0x3f, 2];

/// A group entry: first staff, last staff, `0`, and (nearly always) the
/// first staff again.
pub(super) const GROUP_ENTRY_LEN: usize = 16;

pub(super) const MAX_GROUPS: usize = 64;

/// The three staff-group lists, as raw entries.
pub(super) type GroupLists = [Vec<[u32; 4]>; 3];

/// The three staff-group lists of a score `VOBJ` body, as raw entries, and
/// the byte range they take.
pub(super) fn group_lists(body: &[u8]) -> Option<(GroupLists, std::ops::Range<usize>)> {
    let lead = (0..body.len().saturating_sub(GROUPS_LEAD.len()))
        .find(|&i| body[i..i + GROUPS_LEAD.len()] == GROUPS_LEAD)?;
    let start = lead + GROUPS_LEAD.len();
    if u32_at(body, start)? != 1 {
        return None;
    }
    let mut at = start + 4;
    let mut lists: GroupLists = Default::default();
    for list in &mut lists {
        let n = u32_at(body, at)? as usize;
        if n > MAX_GROUPS {
            return None;
        }
        at += 4;
        for _ in 0..n {
            let e = [0, 1, 2, 3].map(|f| u32_at(body, at + 4 * f));
            list.push([e[0]?, e[1]?, e[2]?, e[3]?]);
            at += GROUP_ENTRY_LEN;
        }
    }
    Some((lists, start..at))
}

/// A score `VOBJ` body's staff groups, if its lists read as such for
/// `staves` staves (every range within them, the barline groups covering
/// each staff once).
pub(crate) fn vobj_staff_groups(body: &[u8], staves: usize) -> Option<StaffGroups> {
    let (lists, _) = group_lists(body)?;
    let ranges = |l: &Vec<[u32; 4]>| -> Option<Vec<(usize, usize)>> {
        l.iter()
            .map(|e| {
                let (f, t) = (e[0] as usize, e[1] as usize);
                (f <= t && t < staves).then_some((f, t))
            })
            .collect()
    };
    let groups = StaffGroups {
        barlines: ranges(&lists[0])?,
        brackets: ranges(&lists[1])?,
        braces: ranges(&lists[2])?,
    };
    let mut covered = vec![0; staves];
    for &(f, t) in &groups.barlines {
        for c in &mut covered[f..=t] {
            *c += 1;
        }
    }
    covered.iter().all(|&c| c == 1).then_some(groups)
}

/// A score `VOBJ` body with its staff groups replaced by `groups` (for
/// `staves` staves); `None` if the lists aren't found or `groups` isn't
/// valid (a range past the last staff, barline groups not covering every
/// staff once).
pub(crate) fn with_vobj_staff_groups(
    body: &[u8],
    staves: usize,
    groups: &StaffGroups,
) -> Option<Vec<u8>> {
    let (_, range) = group_lists(body)?;
    let mut out = body[..range.start].to_vec();
    out.extend_from_slice(&1u32.to_le_bytes());
    for list in [&groups.barlines, &groups.brackets, &groups.braces] {
        if list.len() > MAX_GROUPS {
            return None;
        }
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        for &(f, t) in list {
            for v in [f as u32, t as u32, 0, f as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    out.extend_from_slice(&body[range.end..]);
    (vobj_staff_groups(&out, staves).as_ref() == Some(groups)).then_some(out)
}

/// A score `VOBJ` body with its staff groups made room for a staff
/// inserted after staff `after` (of `staves`): every index past `after`
/// moves up by one — a group reaching past `after` so takes the new staff
/// in — and the new staff gets barlines of its own if no barline group
/// holds it. `None` if the groups don't read as such.
pub(crate) fn with_staff_inserted(body: &[u8], staves: usize, after: usize) -> Option<Vec<u8>> {
    vobj_staff_groups(body, staves)?;
    let (mut lists, range) = group_lists(body)?;
    let after = after as u32;
    let new = after + 1;
    for e in lists.iter_mut().flatten() {
        for f in [0, 1, 3] {
            if e[f] > after {
                e[f] += 1;
            }
        }
    }
    if !lists[0].iter().any(|e| e[0] <= new && new <= e[1]) {
        lists[0].push([new, new, 0, new]);
    }
    let mut out = body[..range.start].to_vec();
    out.extend_from_slice(&1u32.to_le_bytes());
    for list in &lists {
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        for e in list {
            for f in e {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
    }
    out.extend_from_slice(&body[range.end..]);
    Some(out)
}
