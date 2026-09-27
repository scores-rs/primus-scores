//! The staff-step record format, staff-step arithmetic and drum keys.
//!
//! Many of PriMus's bundled examples (Bach, Chopin, Schumann, the
//! tutorials) store note records without a MIDI pitch. Up to the end of the
//! extras (`q`) they are laid out like pitch-signature records; the tail is:
//!
//! | offset | meaning |
//! |---|---|
//! | `q` .. | zeros, usually 11 bytes (a few fewer after a symbol list) |
//! | `k`, `k + 1` | tone count, written twice |
//! | `k + 2` | first tone's flags (`0x04` tie starts, `0x08` tie ends, `0x10` arpeggio, `0x20` bracketed head, `0x01` unknown) |
//! | `k + 3` | one 20-byte entry per tone |
//! | end − 14 | 14-byte trailer |
//!
//! A tone entry is `[staff position, staff step, alteration, accidental,
//! accidental style, notehead, …]`; its remaining bytes are not decoded.
//! The byte before each entry after the first is that tone's flags. A
//! percussion tone has `0x80 | key` (its General MIDI key) in the step
//! byte and alteration `0`. Identity, duration, start tick, measure and
//! tuplet marker sit at the same identity-relative offsets as in the other
//! format, and a chord's tones share them.
//!
//! Records carrying an insert this crate can't size are located from their
//! end: the tone-count triple is always `17 + 20 × tones` bytes before the
//! next record. The tie flags agree with the `TIES` chunk on every tie
//! checked; tones resolve the `BEAM` and `TIES` references of these files.
//!
//! A voice's format is decided by counting records of each shape
//! ([`count_record_formats`]).

use super::*;

/// Pitch byte of a pitch-signature percussion event's main record.
pub(super) const UNPITCHED: u8 = 0xff;

/// Offset from a percussion note's pitch byte to its sound's staff step
/// (the alteration follows it).
pub(super) const DRUM_STEP_FORWARD_OFFSET: usize = 3;

/// `(staff step, alteration, General MIDI key)` of the percussion note
/// whose `0xFF` pitch byte is at `pitch_pos`, if it reads as a plausible
/// drum sound (within PriMus's own drum-map range, `27..=87`).
pub(super) fn drum_sound(payload: &[u8], pitch_pos: usize) -> Option<(u8, i8, u8)> {
    let at = pitch_pos + DRUM_STEP_FORWARD_OFFSET;
    let &[step, alteration] = payload.get(at..at + 2)? else {
        return None;
    };
    let alteration = alteration as i8;
    if step < 7 || !(-2..=2).contains(&alteration) {
        return None;
    }
    let key = pitch_from_step(step, alteration)?;
    DRUM_KEYS.contains(&key).then_some((step, alteration, key))
}

/// Distance from a pitch-signature note's pitch byte back to its staff
/// step (the alteration follows it).
pub(super) const STAFF_STEP_BACK_OFFSET: usize = 20;

/// Semitones above C for each staff-step letter `C D E F G A B`.
pub(super) const NATURAL_SEMITONES: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// MIDI pitch of a staff step plus alteration, if it lands in 0-127.
pub(super) fn pitch_from_step(step: u8, alteration: i8) -> Option<u8> {
    let natural = 12 * i16::from(step / 7) + i16::from(NATURAL_SEMITONES[usize::from(step % 7)]);
    u8::try_from(natural + i16::from(alteration))
        .ok()
        .filter(|&p| p <= 127)
}

/// For a sentinel at `s`, the position `q` right after the record's
/// extras ([`record_extras`]), where the two formats' differing tails
/// begin.
pub(super) fn staff_step_record_body(payload: &[u8], s: usize) -> Option<usize> {
    if let Some(q) = record_extras(payload, s).and_then(|e| e.q) {
        return Some(q);
    }
    // Extras this crate can't parse: only the annotation string is
    // skipped, and the staff-step format falls back to locating its tones
    // from the record's end.
    let annotation_len = read_u32_at(payload, s + 4)? as usize;
    (annotation_len <= MAX_ANNOTATION_SHIFT).then_some(s + 8 + annotation_len)
}

/// Tone flag: a tie starts at this note.
pub(super) const TIE_STARTS_FLAG: u8 = 0x04;

/// Every tone flag bit seen in real files (`0x01` unknown, `0x04` tie
/// start, `0x08` tie end, `0x10` spanned by an arpeggio, `0x20`
/// [`TONE_BRACKETED`]); any other bit marks a false match.
pub(super) const KNOWN_TONE_FLAGS: u8 = 0x01 | TIE_STARTS_FLAG | 0x08 | 0x10 | TONE_BRACKETED;

/// A tone's flags byte (for a record's first tone the third byte of its
/// tone-count triple, for the others the byte between two tone entries)
/// sits this far before its staff step byte, in both formats.
pub(crate) const TONE_FLAGS_BEFORE_STEP: usize = 2;

/// Tone flag: the notehead is drawn in parentheses.
pub(crate) const TONE_BRACKETED: u8 = 0x20;

/// The position of the tone-count triple, the tone count and the flags of
/// a staff-step-format note record at `q`, if the record has that shape: a
/// run of zeros (usually [`TONE_COUNT_OFFSET`] bytes, a few fewer after the
/// symbol list — not fixed, so it's found rather than assumed), the tone
/// count written twice, then a flags byte; and no pitch signature where
/// the other format has one.
pub(super) fn staff_step_tone_count(payload: &[u8], q: usize) -> Option<(usize, usize, u8)> {
    if payload.get(q + SIGNATURE_FROM_Q..q + SIGNATURE_FROM_Q + 2) == Some(&[0xff, 0xff][..]) {
        return None;
    }
    let k = (q..q + TONE_COUNT_OFFSET + MAX_TONE_COUNT_SLACK)
        .find(|&k| payload.get(k).is_some_and(|&b| b != 0))?;
    let head = payload.get(k..k + 3)?;
    let (n, flags) = (head[0], head[2]);
    if head[1] != n || flags & !KNOWN_TONE_FLAGS != 0 {
        return None;
    }
    Some((k, usize::from(n), flags))
}

/// One tone of a staff-step-format record: `(step byte position, staff
/// position, staff step and alteration — `None` for a percussion tone —,
/// pitch)`.
pub(super) type StaffStepTone = (usize, i8, Option<(u8, i8)>, u8);

/// A percussion tone stores `PERCUSSION_TONE_FLAG | key` (its General MIDI
/// key) in place of a staff step.
pub(crate) const PERCUSSION_TONE_FLAG: u8 = 0x80;

/// PriMus's own drum-map range (`Config/drummaps.lua`'s `losound`/`hisound`).
pub(super) const DRUM_KEYS: std::ops::RangeInclusive<u8> = 27..=87;

/// One staff-step-format note record's tones, plus the record's flags byte. `None`
/// unless the record body at `q` has that shape and every
/// tone reads as a plausible note (step at least C0, alteration within a
/// double sharp/flat, pitch within MIDI range).
pub(super) fn staff_step_tones(
    payload: &[u8],
    q: usize,
    record_end: usize,
) -> Option<(Vec<StaffStepTone>, u8)> {
    staff_step_tone_count(payload, q)
        .and_then(|(head, n, flags)| staff_step_tones_at(payload, head, n, flags))
        .or_else(|| {
            // Located from the record's end instead, for records carrying
            // an insert this crate can't size.
            (1..=MAX_TONES).find_map(|n| {
                let head = record_end.checked_sub(TONE_TAIL_LEN + TONE_ENTRY_LEN * n)?;
                let &[a, b, flags] = payload.get(head..head + 3)? else {
                    return None;
                };
                let ok =
                    head >= q && usize::from(a) == n && b == a && flags & !KNOWN_TONE_FLAGS == 0;
                ok.then(|| staff_step_tones_at(payload, head, n, flags))
                    .flatten()
            })
        })
}

/// A staff-step note record ends this many bytes after its tones: the
/// tone-count triple plus a fixed 14-byte tail.
pub(super) const TONE_TAIL_LEN: usize = 17;

/// Most tones one chord record can hold, for the end-anchored search.
pub(super) const MAX_TONES: usize = 16;

/// The tones of a staff-step record whose tone-count triple is at `head`.
pub(super) fn staff_step_tones_at(
    payload: &[u8],
    head: usize,
    tone_count: usize,
    flags: u8,
) -> Option<(Vec<StaffStepTone>, u8)> {
    if tone_count == 0 {
        return None;
    }
    let first_tone = head + 3;
    let mut tones = Vec::with_capacity(tone_count);
    for t in 0..tone_count {
        let entry = first_tone + t * TONE_ENTRY_LEN;
        let &[position, step, alteration] = payload.get(entry..entry + 3)? else {
            return None;
        };
        let position = position as i8;
        let alteration = alteration as i8;
        if step & PERCUSSION_TONE_FLAG != 0 {
            let key = step & !PERCUSSION_TONE_FLAG;
            if alteration != 0 || !DRUM_KEYS.contains(&key) {
                return None;
            }
            tones.push((entry + 1, position, None, key));
            continue;
        }
        if step < 7 || !(-2..=2).contains(&alteration) {
            return None;
        }
        tones.push((
            entry + 1,
            position,
            Some((step, alteration)),
            pitch_from_step(step, alteration)?,
        ));
    }
    Some((tones, flags))
}

/// `(staff-step-format note records, pitch-signature-format note records)`
/// in `payload` — [`decode`] uses whichever format dominates.
pub(super) fn count_record_formats(payload: &[u8]) -> (usize, usize) {
    let (mut staff_step, mut signature) = (0, 0);
    for (_, q, end) in records_with_ends(payload) {
        if payload.get(q + SIGNATURE_FROM_Q..q + SIGNATURE_FROM_Q + 2) == Some(&[0xff, 0xff][..]) {
            signature += 1;
        } else if staff_step_tones(payload, q, end).is_some() {
            staff_step += 1;
        }
    }
    (staff_step, signature)
}

/// Every note of a staff-step-format payload: one [`DecodedNote`] per
/// tone of each sentinel-anchored record, the tones sharing the record's
/// identity, duration, start tick, measure and tuplet marker.
pub(super) fn decode_staff_step_records(payload: &[u8]) -> Vec<DecodedNote> {
    let mut notes = Vec::new();
    for (s, q, end) in records_with_ends(payload) {
        let Some((tones, flags)) = staff_step_tones(payload, q, end) else {
            continue;
        };
        let id_pos = s - SENTINEL_OFFSET;
        let duration_ticks = read_u32_at(payload, id_pos + DURATION_TICKS_FROM_ID)
            .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE);
        let duration_sixteenths =
            Some(payload[id_pos + DURATION_SIXTEENTHS_FROM_ID].wrapping_add(1))
                .filter(|&v| v <= 16);
        let start_tick = read_u32_at(payload, id_pos + START_TICK_FROM_ID)
            .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE);
        let measure = read_u16_at(payload, id_pos + MEASURE_FROM_ID);
        let tuplet_marker = Some((
            payload[id_pos + TUPLET_MARKER_A_FROM_ID],
            payload[id_pos + TUPLET_MARKER_A_FROM_ID + 1],
        ));
        let identity = read_u32_at(payload, id_pos);
        for (offset, staff_position, spelling, pitch) in tones {
            notes.push(DecodedNote {
                offset,
                pitch,
                duration_sixteenths,
                duration_ticks,
                start_tick,
                measure,
                tied_to_next: Some(flags & TIE_STARTS_FLAG != 0),
                identity,
                tuplet_marker,
                staff_step: spelling.map(|(step, _)| step),
                alteration: spelling.map(|(_, alteration)| alteration),
                staff_position: Some(staff_position),
                accidental: spelling.and_then(|_| Accidental::from_code(*payload.get(offset + 2)?)),
                accidental_style: spelling
                    .and_then(|_| payload.get(offset + 3))
                    .map_or_else(AccidentalStyle::default, |&f| {
                        AccidentalStyle::from_flags(f)
                    }),
                notehead: payload
                    .get(offset + 4)
                    .map_or(NoteHead::Normal, |&c| NoteHead::from_code(c)),
                bracketed_head: offset
                    .checked_sub(TONE_FLAGS_BEFORE_STEP)
                    .is_some_and(|at| payload[at] & TONE_BRACKETED != 0),
                pitch_stored: false,
                percussion: spelling.is_none(),
            });
        }
    }
    notes
}
