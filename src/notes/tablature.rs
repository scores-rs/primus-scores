//! Notes on tablature staves: string and fret.
//!
//! A tablature staff is one whose `TUNE` table names strings (see
//! [`crate::PriDocument::instrument_strings`]). Its notes are
//! pitch-signature records whose two signature-lead bytes hold the string
//! (`0` the lowest) and fret instead of `FF FF`: `string fret 00 64 pitch`,
//! with the string's open pitch plus the fret equal to the pitch. The
//! staff-step byte holds the tab line (twice the string) rather than a
//! spelling. To decode such a voice, a copy of the payload gets `FF FF`
//! put back wherever string and fret give the pitch, and those notes are
//! anchored by that instead of by their spelling. Bends are graphics of
//! kind `14` ([`crate::notes::Bend`]).
//!
//! The staff's `STAF` header differs from an ordinary one in its kind
//! (`3`), clef (`15`, [`crate::Clef::Tablature`]), line count (the
//! strings') and line spacing (`1.3`). The writer writes tablature staves
//! ([`crate::PriDocument::set_instrument_tablature`],
//! [`crate::writer::Note::tab`]), and PriMus Free draws them like the
//! bundled tutorial's. Tablature is a Standard-edition feature.

use super::*;

/// A note on a tablature staff: where it is played — the string (`0` the
/// lowest, an index into the staff's tuning, see
/// [`crate::PriDocument::instrument_strings`]) and the fret (`0` open).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabPosition {
    pub string: u8,
    pub fret: u8,
}

/// Highest fret accepted when reading a tablature note.
pub(super) const MAX_FRET: u8 = 36;

/// The tablature position stored in place of the `FF FF` signature lead
/// of the note whose pitch byte is at `pitch_pos`, if it is one on a staff
/// tuned to `tuning`: a string of the tuning and a fret that together give
/// the note's pitch.
pub(crate) fn tab_position(payload: &[u8], pitch_pos: usize, tuning: &[u8]) -> Option<TabPosition> {
    let &[string, fret, flag, _, pitch] = payload.get(pitch_pos.checked_sub(4)?..pitch_pos + 1)?
    else {
        return None;
    };
    let open = *tuning.get(usize::from(string))?;
    (flag <= 1 && fret <= MAX_FRET && open.checked_add(fret) == Some(pitch))
        .then_some(TabPosition { string, fret })
}

/// `payload` (a tablature staff's voice, tuned to `tuning`) with each note
/// record's tablature position replaced by the `FF FF` lead the decoders
/// look for — same length, so offsets stay valid —, and the pitch
/// positions of those notes, in order.
pub(super) fn with_tab_leads_cleared(payload: &[u8], tuning: &[u8]) -> (Vec<u8>, Vec<usize>) {
    let mut out = payload.to_vec();
    let mut pitches = Vec::new();
    // The lead sits `SIGNATURE_FROM_Q` bytes past the record's extras,
    // which may hold kinds this crate can't size: each record's span is
    // searched from its extras' (possibly underestimated) end instead.
    for (_, q, end) in records_with_ends(payload) {
        for lead in q..end.saturating_sub(4) {
            if tab_position(payload, lead + 4, tuning).is_some() {
                out[lead..lead + 2].copy_from_slice(&[0xff, 0xff]);
                pitches.push(lead + 4);
            }
        }
    }
    (out, pitches)
}

/// The notes of a tablature staff's voice (its `ELST` payload) on a staff
/// tuned to `tuning`, open-string MIDI pitches from the lowest string.
pub(crate) fn decode_tablature(payload: &[u8], tuning: &[u8]) -> Vec<DecodedNote> {
    let (cleared, pitches) = with_tab_leads_cleared(payload, tuning);
    decode_with_tab_leads(&cleared, &pitches)
}

/// [`decode`], anchoring a record's main note by `tab_pitches` (the pitch
/// positions of tablature notes, sorted) as well as by its spelling.
pub(super) fn decode_with_tab_leads(payload: &[u8], tab_pitches: &[usize]) -> Vec<DecodedNote> {
    let mut notes = Vec::new();
    if payload.len() < 5 {
        return notes;
    }
    let (staff_step_records, signature_records) = count_record_formats(payload);
    if staff_step_records > signature_records {
        return decode_staff_step_records(payload);
    }
    let alt_marker = discover_alt_marker(payload);
    // The previous note's pitch position: a back-offset field is only
    // trusted if reading it wouldn't reach earlier than this, into the
    // previous note's record.
    let mut prev_pitch_pos = 0usize;
    // The most recent percussion main record, whose sounds follow it.
    let mut drum_event: Option<DecodedNote> = None;
    // Bytes inside a record's header (a text block's, a symbol entry's)
    // can look like a pitch signature.
    let (headers, record_starts) = record_headers(payload);
    let mut next_header = 0;
    // The record whose span the scan is in, and whether its main note has
    // been claimed yet.
    let mut record = 0;
    let mut claimed = usize::MAX;
    for i in 0..payload.len() - 4 {
        while headers.get(next_header).is_some_and(|r| r.end <= i) {
            next_header += 1;
        }
        if headers.get(next_header).is_some_and(|r| r.contains(&i))
            || !(matches_signature(payload, i, alt_marker) || matches_spelled_signature(payload, i))
        {
            continue;
        }
        let pitch_pos = i + 4;
        let drum = (payload[pitch_pos] == UNPITCHED)
            .then(|| drum_sound(payload, pitch_pos))
            .flatten();
        let pitch = drum.map_or(payload[pitch_pos], |(_, _, key)| key);
        // The first note in a sentinel-anchored record's span whose
        // spelling matches its pitch is that record's main note: its
        // fields are read from the record's start, whatever sits in
        // between.
        while record_starts
            .get(record + 1)
            .is_some_and(|&next| next <= pitch_pos)
        {
            record += 1;
        }
        let anchor = record_starts
            .get(record)
            .copied()
            .filter(|&start| start + IDENTITY_BACK_OFFSET <= pitch_pos && claimed != record)
            .filter(|_| {
                spelling_matches(payload, pitch_pos)
                    || tab_pitches.binary_search(&pitch_pos).is_ok()
            });
        if anchor.is_some() {
            claimed = record;
        }
        let far_enough = |back_offset: usize| {
            pitch_pos
                .checked_sub(back_offset)
                .is_some_and(|start| anchor.is_some() || start >= prev_pitch_pos)
        };
        // A record's extras push every back-offset field this many bytes
        // further from the pitch.
        let shift = match anchor {
            Some(start) => pitch_pos - IDENTITY_BACK_OFFSET - start,
            None => annotation_shift(payload, pitch_pos),
        };
        let duration_sixteenths = far_enough(DURATION_SIXTEENTHS_BACK_OFFSET + shift)
            .then(|| payload[pitch_pos - (DURATION_SIXTEENTHS_BACK_OFFSET + shift)].wrapping_add(1))
            .filter(|&v| v <= 16);
        let duration_ticks = far_enough(DURATION_TICKS_BACK_OFFSET + shift)
            .then(|| read_u32_before(payload, pitch_pos, DURATION_TICKS_BACK_OFFSET + shift))
            .flatten()
            .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE);
        let start_tick = far_enough(START_TICK_BACK_OFFSET + shift)
            .then(|| read_u32_before(payload, pitch_pos, START_TICK_BACK_OFFSET + shift))
            .flatten()
            .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE);
        let identity = far_enough(IDENTITY_BACK_OFFSET + shift)
            .then(|| read_u32_before(payload, pitch_pos, IDENTITY_BACK_OFFSET + shift))
            .flatten();
        let measure = far_enough(MEASURE_BACK_OFFSET + shift)
            .then(|| read_u16_at(payload, pitch_pos - (MEASURE_BACK_OFFSET + shift)))
            .flatten();
        let tuplet_marker = (far_enough(TUPLET_MARKER_A_BACK_OFFSET + shift)
            && far_enough(TUPLET_MARKER_B_BACK_OFFSET + shift))
        .then(|| {
            (
                payload[pitch_pos - (TUPLET_MARKER_A_BACK_OFFSET + shift)],
                payload[pitch_pos - (TUPLET_MARKER_B_BACK_OFFSET + shift)],
            )
        });
        // A percussion note's byte there is its drum's display position,
        // not the tie marker.
        let marker = payload
            .get(pitch_pos + MARKER_FORWARD_OFFSET)
            .copied()
            .filter(|_| drum.is_none());
        let chains_to_chord_tail = marker.is_some_and(|m| m != 0)
            && find_signature_within(
                payload,
                pitch_pos + 1,
                CHORD_CHAIN_SEARCH_WINDOW,
                alt_marker,
            )
            .is_some();
        let (
            staff_step,
            alteration,
            staff_position,
            accidental,
            accidental_style,
            notehead,
            bracketed_head,
        ) = if far_enough(STAFF_STEP_BACK_OFFSET + 1) {
            let at = pitch_pos - STAFF_STEP_BACK_OFFSET;
            (
                Some(payload[at]),
                Some(payload[at + 1] as i8),
                Some(payload[at - 1] as i8),
                Accidental::from_code(payload[at + 2]),
                AccidentalStyle::from_flags(payload[at + 3]),
                NoteHead::from_code(payload[at + 4]),
                at.checked_sub(TONE_FLAGS_BEFORE_STEP)
                    .is_some_and(|f| payload[f] & TONE_BRACKETED != 0),
            )
        } else {
            (
                None,
                None,
                None,
                None,
                AccidentalStyle::default(),
                NoteHead::Normal,
                false,
            )
        };
        let mut note = DecodedNote {
            offset: pitch_pos,
            pitch,
            duration_sixteenths,
            duration_ticks,
            start_tick,
            measure,
            tied_to_next: if chains_to_chord_tail {
                Some(false)
            } else {
                marker.map(|b| b == 1)
            },
            identity,
            tuplet_marker,
            staff_step,
            alteration,
            staff_position,
            accidental,
            accidental_style,
            notehead,
            bracketed_head,
            pitch_stored: true,
            // A drum staff's sound stored as the drum-pattern tutorials
            // store them (and the writer writes them): its staff-step byte
            // is `0x80 | key`.
            percussion: staff_step.is_some_and(|s| {
                s & PERCUSSION_TONE_FLAG != 0 && s & !PERCUSSION_TONE_FLAG == pitch
            }),
        };
        prev_pitch_pos = pitch_pos;
        if drum.is_some() {
            // A percussion event's main record: its sounds follow, each
            // with its real key. Keep its fields for them instead of
            // emitting it as a note of its own. Its display position sits
            // where a note's tie marker would.
            note.staff_position = payload
                .get(pitch_pos + MARKER_FORWARD_OFFSET)
                .map(|&b| b as i8);
            drum_event = Some(note);
            // Its sounds follow inside this record's span; none of them is
            // its main note.
            claimed = record;
            continue;
        }
        match drum_event.as_mut() {
            Some(event) if identity.is_none() => {
                note.duration_sixteenths = event.duration_sixteenths;
                note.duration_ticks = event.duration_ticks;
                note.start_tick = event.start_tick;
                note.identity = event.identity;
                note.tuplet_marker = event.tuplet_marker;
                note.staff_step = None;
                note.alteration = None;
                // The main record's position belongs to its first sound only.
                note.staff_position = event.staff_position.take();
                note.percussion = true;
            }
            _ => drum_event = None,
        }
        notes.push(note);
    }
    recover_anchored_notes(payload, &mut notes);
    inherit_chord_fields(payload, &mut notes);
    notes
}
