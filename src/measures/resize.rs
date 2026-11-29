//! Rebuilding the measure tables for a new score's measures
//! ([`crate::PriDocument::set_measures`]).
//!
//! Records and units are copied from the template's: new measures copy the
//! last-but-one measure's, the last measure keeps the original last one's,
//! and each measure keeps its own objects (a copied record brings none).
//! Then each gets its time signature, nominal length, key (both `VOBJ` key
//! bytes), barline codes and number (numbered on from the first measure's,
//! with its text label); the terminator takes the last measure's time and
//! key so PriMus draws no change past the end. `TUNE` units get the
//! barline, the next measure's time signature and key byte, and a set
//! marker at +39 where the time signature changes. `FORM` is rebuilt with
//! a fixed number of measures per system. Unknown time-signature styles
//! and barline codes are refused. Current layout only.

use super::*;

/// A `VOBJ` body with its measure table resized to `specs.len()` measures
/// in those time and key signatures, numbered on from the first
/// measure's number. New measures copy the last-but-one measure's record;
/// the last measure keeps the original last measure's record.
pub(crate) fn resize_vobj(body: &[u8], specs: &[MeasureSpec]) -> Option<Vec<u8>> {
    let VobjTable {
        count_at,
        records,
        layout,
    } = vobj_records(body)?;
    let old = records.len() - 1;
    let n = specs.len();
    if n == 0 || layout != Layout::Current {
        return None;
    }
    let record = |k: usize| &body[records[k].range.clone()];
    let objects = |k: usize| records[k].objects - records[k].range.start;
    let first_number = u16::from_le_bytes([record(0)[NUMBER], record(0)[NUMBER + 1]]);
    let mut out = body[..count_at].to_vec();
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for (k, spec) in specs.iter().enumerate() {
        let sig = spec.time;
        // Unknown codes aren't written: time-signature style 4 makes
        // PriMus reject the file, barline code 12 draws garbage.
        if !(-7..=7).contains(&spec.key)
            || matches!(sig.style, TimeStyle::Other(_))
            || matches!(spec.barline, Barline::Other(_))
        {
            return None;
        }
        let source = if k + 1 == n {
            old - 1
        } else {
            k.min(old.saturating_sub(2))
        };
        // A measure keeps its own texts; a copied record doesn't bring any.
        let mut rec = with_texts_of(
            record(source),
            objects(source),
            (k < old).then(|| (record(k), objects(k))),
        )?;
        let number = first_number
            .checked_add(u16::try_from(k).ok()?)
            .filter(|&v| v != 0xffff)?;
        rec[KEY] = spec.key as u8;
        rec[KEY + 1] = spec.key as u8;
        rec[BARLINE] = if k == 0 {
            record(0)[BARLINE]
        } else {
            specs[k - 1].barline.code()
        };
        rec[SPECIAL_END] = if spec.barline == Barline::Normal {
            0
        } else {
            2
        };
        rec[CONTINUES] = 0;
        sig.write(&mut rec[TIME..]);
        rec[TICKS..TICKS + 4].copy_from_slice(&sig.ticks()?.to_le_bytes());
        rec[NUMBER..NUMBER + 2].copy_from_slice(&number.to_le_bytes());
        let mut label = number.to_string().into_bytes();
        label.resize(LABEL.len(), 0);
        rec[LABEL].copy_from_slice(&label);
        out.extend_from_slice(&rec);
    }
    // The terminator: as the last measure, so PriMus draws no change of
    // key or time signature past the end.
    let mut terminator = record(old).to_vec();
    let last = specs[n - 1];
    terminator[KEY] = last.key as u8;
    terminator[KEY + 1] = last.key as u8;
    last.time.write(&mut terminator[TIME..]);
    terminator[BARLINE] = last.barline.code();
    out.extend_from_slice(&terminator);
    out.extend_from_slice(&body[records[old].range.end..]);
    Some(out)
}

/// A `TUNE` body's units — the first unit, then one per measure, then the
/// tail — for `measures` measures: their offsets, and the layout.
pub(super) fn tune_units(body: &[u8], measures: usize) -> Option<(Vec<usize>, Layout)> {
    [Layout::Current, Layout::Old]
        .into_iter()
        .find_map(|layout| Some((tune_units_in(body, measures, layout)?, layout)))
}

/// [`tune_units`] in `layout`.
pub(super) fn tune_units_in(body: &[u8], measures: usize, layout: Layout) -> Option<Vec<usize>> {
    // Every measure unit (and the tail) starts with three marker words —
    // `b2 fa b1 fa` among them where a unit flags something.
    let is_start = |w: &[u8]| w.chunks(4).all(markers::is_marker);
    let starts_unit = |at: usize| body.get(at..at + 12).is_some_and(is_start);
    // The header: a `u32` string count, one MIDI pitch byte per string,
    // a `u32` entry count, 8 bytes per entry, 2 more bytes.
    let strings = u32_at(body, 0)? as usize;
    if strings > MAX_STRINGS {
        return None;
    }
    let entries = u32_at(body, 4 + strings)? as usize;
    if entries > MAX_LIST {
        return None;
    }
    let first = 10 + strings + 8 * entries;
    if !body
        .get(first..first + 8)?
        .chunks(4)
        .all(markers::is_marker)
    {
        return None;
    }
    // The first unit varies in length: it ends where the first measure
    // unit starts.
    let mut at = (first + 8..body.len().saturating_sub(12)).find(|&at| starts_unit(at))?;
    let mut offsets = vec![first];
    let mut objects = Vec::new();
    for _ in 0..measures {
        offsets.push(at);
        let list = at + layout.unit(TUNE_TEXTS);
        let len = text_list_len(body, list, layout)?;
        objects.push(list..list + len);
        at += layout.unit(TUNE_UNIT_LEN) - 4 + len;
    }
    offsets.push(at);
    // As many unit starts from the first measure unit on (outside the
    // objects, which may hold markers too) as units: a wrong measure count
    // doesn't pass for the right one.
    let unit_starts = (offsets[1]..body.len().saturating_sub(11))
        .filter(|&i| starts_unit(i) && !objects.iter().any(|o| o.contains(&i)))
        .count();
    (offsets[1..].iter().all(|&at| starts_unit(at)) && unit_starts == measures + 1)
        .then_some(offsets)
}

/// A `TUNE` body with `old` measure units resized to one per spec, in
/// those time and key signatures: new units copy the last-but-one
/// measure's unit, the last keeps the original last one. Current layout
/// only.
pub(crate) fn resize_tune(body: &[u8], old: usize, specs: &[MeasureSpec]) -> Option<Vec<u8>> {
    let (units, layout) = tune_units(body, old)?;
    let new = specs.len();
    let signatures: Vec<TimeSignature> = specs.iter().map(|s| s.time).collect();
    if old == 0 || new == 0 || layout != Layout::Current {
        return None;
    }
    // units[k + 1] is measure k's unit; units[old + 1] the tail.
    let unit = |k: usize| &body[units[k + 1]..units[k + 2]];
    let mut out = body[..units[1]].to_vec();
    signatures[0].write(&mut out[units[1] - TUNE_FIRST_SIGNATURE_FROM_END - 1..]);
    out[units[1] - 1] = specs[0].key as u8;
    for k in 0..new {
        let source = if k + 1 == new {
            old - 1
        } else {
            k.min(old.saturating_sub(2))
        };
        let mut u = with_texts_of(
            unit(source),
            TUNE_TEXTS,
            (k < old).then(|| (unit(k), TUNE_TEXTS)),
        )?;
        // The first unit is measure 0's; this one is measure k + 1's (the
        // last, past the end, repeats the last measure's).
        let sig = signatures[(k + 1).min(new - 1)];
        // The fields after the object list move with what it holds.
        let past = u.len() - TUNE_UNIT_LEN;
        u[TUNE_KEY + past] = specs[(k + 1).min(new - 1)].key as u8;
        u[TUNE_BARLINE + past] = specs[k].barline.code();
        sig.write(&mut u[TUNE_SIGNATURE - 1 + past..]);
        if k + 1 < new {
            let changes = sig != signatures[k];
            let show = TUNE_SHOW_SIGNATURE.start + past..TUNE_SHOW_SIGNATURE.end + past;
            u[show].copy_from_slice(if changes {
                &markers::SET
            } else {
                &markers::CLEAR
            });
        }
        out.extend_from_slice(&u);
    }
    out.extend_from_slice(&body[units[old + 1]..]);
    Some(out)
}

/// A `FORM` body laying `measures` measures out in systems of at most
/// `per_system`, keeping the old body's second field.
pub(crate) fn form(old: &[u8], measures: usize, per_system: usize) -> Vec<u8> {
    let per_system = per_system.max(1);
    let systems = measures.div_ceil(per_system).max(1);
    let mut out = (systems as u32).to_le_bytes().to_vec();
    out.extend_from_slice(old.get(4..8).unwrap_or(&[0; 4]));
    for s in 0..systems {
        let len = per_system.min(measures - s * per_system);
        out.extend_from_slice(&(len as u32).to_le_bytes());
    }
    out
}
