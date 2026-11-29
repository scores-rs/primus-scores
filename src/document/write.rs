//! Writing a voice's content from scratch (see [`crate::writer`]).

use super::*;

impl PriDocument {
    /// Where a glissando written on `note` (identity `id`) in voice
    /// `index` runs: from `note` to the next note or chord's first tone,
    /// as PriMus measures heights — 88 per staff step up from the staff's
    /// bottom line, negative upwards — in the staff's clef (clef changes
    /// aren't taken into account). PriMus places it horizontally itself.
    pub(super) fn glissando_points(
        &self,
        index: usize,
        note: &crate::writer::Note,
        identities: &[(u32, crate::writer::Element)],
        id: u32,
    ) -> Option<[i32; 4]> {
        const X: [i32; 2] = [315, 1500];
        let k = identities.iter().position(|(i, _)| *i == id)?;
        let to = identities[k + 1..].iter().find_map(|(_, e)| match e {
            crate::writer::Element::Grace(_) => None,
            e => element_staff_step(e),
        })?;
        Some([
            X[0],
            self.staff_height(index, note.staff_step)?,
            X[1],
            self.staff_height(index, to)?,
        ])
    }

    /// The height PriMus stores for staff step `step` (middle C `35`) on
    /// voice `index`'s staff, for lines and glissandi: 88 per step up
    /// (negative) from the bottom line, in the staff's clef.
    pub(super) fn staff_height(&self, index: usize, step: u8) -> Option<i32> {
        const STEP: i32 = 88;
        let bottom = self
            .instrument_clef(self.voice_instrument(index)?)?
            .bottom_line_step()?;
        Some(-STEP * (i32::from(step) - i32::from(bottom)))
    }

    /// An ottava's `[x1, y1, x2, y2]` over `elements` (their steps as they
    /// sound, drawn `octaves` lower): the line clear of the staff and of
    /// the drawn notes and their stems (an 8vb's text stands above its
    /// line, so a step more), the closing hook just past the end note.
    /// `y2` only has to be below `y1` for PriMus to draw the hook, which
    /// points to the staff either way; real files store `y1 + 263`.
    /// `octaves` `0` gives the height above unshifted notes.
    pub(super) fn ottava_offsets<'a>(
        &self,
        index: usize,
        elements: impl Iterator<Item = &'a crate::writer::Element>,
        octaves: i8,
    ) -> [i32; 4] {
        use crate::writer::Element;
        const STEP: i32 = 88;
        let drawn: Vec<i32> = elements
            .flat_map(|e| match e {
                Element::Note(n) => vec![n.staff_step],
                Element::Chord(c) => c.tones.iter().map(|t| t.staff_step).collect(),
                Element::Grace(g) => g.tones.iter().map(|t| t.staff_step).collect(),
                _ => vec![],
            })
            .filter_map(|step| self.staff_height(index, step))
            .map(|y| y + STEP * 7 * i32::from(octaves))
            .collect();
        // Stems point away from the middle line, three and a half steps
        // long: a note on the line's side of it needs room for its head,
        // one on the other side for its stem too.
        const MIDDLE: i32 = -4 * STEP;
        let y1 = if octaves >= 0 {
            let clear = |y: i32| y - if y <= MIDDLE { 3 } else { 8 } * STEP;
            drawn.iter().map(|&y| clear(y)).fold(-10 * STEP, i32::min)
        } else {
            let clear = |y: i32| y + if y >= MIDDLE { 4 } else { 9 } * STEP;
            drawn.iter().map(|&y| clear(y)).fold(3 * STEP, i32::max)
        };
        [0, y1, 150, y1 + 263]
    }

    /// The height below `elements` (and their stems) a line keeps clear
    /// at: an 8vb's, a step higher (no text above it) — the unshifted
    /// counterpart of [`PriDocument::ottava_offsets`]' `y1`.
    pub(super) fn clear_below<'a>(
        &self,
        index: usize,
        elements: impl Iterator<Item = &'a crate::writer::Element>,
    ) -> i32 {
        // An 8vb draws its notes an octave higher: over notes an octave
        // lower, it draws them where these are.
        let up: Vec<crate::writer::Element> = elements
            .map(|e| {
                let mut e = e.clone();
                match &mut e {
                    crate::writer::Element::Note(n) => {
                        n.staff_step = n.staff_step.saturating_sub(7)
                    }
                    crate::writer::Element::Chord(c) => c
                        .tones
                        .iter_mut()
                        .for_each(|t| t.staff_step = t.staff_step.saturating_sub(7)),
                    crate::writer::Element::Grace(g) => g
                        .tones
                        .iter_mut()
                        .for_each(|t| t.staff_step = t.staff_step.saturating_sub(7)),
                    _ => {}
                }
                e
            })
            .collect();
        self.ottava_offsets(index, up.iter(), -1)[1] - 88
    }

    /// Replace voice `index`'s whole content (`VCBA`, `ELST`, `SPAN`,
    /// `TUPL`, `BEAM`, `TIES`) with `measures` (see [`crate::writer`]).
    /// Write every voice with [`PriDocument::measure_table_count`] measures
    /// (set with [`PriDocument::set_measures`]) and the same lengths.
    /// Errors, changing nothing, if the voice wasn't found, there are no
    /// measures or the wrong number, a measure's elements don't add up to
    /// its length (empty is fine), a value or pitch is out of range, a tie
    /// or grace note has no matching next note, or lyrics or symbols exceed
    /// their limits (4 verses, 8 symbols, 64-byte Windows-1252 syllables).
    pub fn write_voice(
        &mut self,
        index: usize,
        measures: &[crate::writer::Measure],
    ) -> crate::Result<()> {
        self.write_voice_with_spans(index, measures, &[])
    }

    /// [`PriDocument::write_voice`] plus marks over its elements (see
    /// [`crate::writer::Span`]): slurs, hairpins, lines, ottavas and pedal
    /// brackets as `SPAN` entries, tuplet display in `TUPL`, fanned beams
    /// in `BEAM`. Also errors if a span's end isn't a note, chord or grace
    /// note, comes before its start, a tuplet display isn't on tuplet notes,
    /// or an ottava isn't 1 or 2 octaves.
    pub fn write_voice_with_spans(
        &mut self,
        index: usize,
        measures: &[crate::writer::Measure],
        spans: &[crate::writer::Span],
    ) -> crate::Result<()> {
        use crate::writer::Element;
        let invalid = |msg: String| crate::PriError::InvalidScore(msg);
        if measures.is_empty() {
            return Err(invalid("no measures".into()));
        }
        if let Some(n) = self.measure_table_count()
            && n != measures.len()
        {
            return Err(invalid(format!(
                "{} measures written, but the document has {n}",
                measures.len()
            )));
        }
        let Some(vcba_raw) = self.voice_chunk_raw(index, *b"VCBA") else {
            return Err(crate::PriError::TagNotFound { tag: *b"VCBA" });
        };
        // New identities above every one in use.
        let mut next = (0..self.voice_count())
            .flat_map(|v| {
                let notes = self
                    .voice_notes(v)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|n| n.identity);
                let rests = self
                    .voice_rests(v)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|r| r.identity);
                notes.chain(rests).collect::<Vec<_>>()
            })
            .max()
            .unwrap_or(0x0100_0000);
        let mut records = Vec::new();
        let mut identities: Vec<(u32, Element)> = Vec::new();
        // The key the voice's staff is written in: the score's, less a
        // transposing instrument's fifths (see `crate::instrument`).
        let fifths = self
            .voice_instrument(index)
            .and_then(|i| self.instrument_transposition(i))
            .map_or(0, |t| t.fifths);
        let keys: Vec<i8> = self
            .key_signatures()
            .unwrap_or_default()
            .into_iter()
            .map(|k| k - fifths)
            .collect();
        // Pitches tied over from the element before (they draw no sign).
        let mut tied_over: Vec<Option<u8>> = Vec::new();
        // A tablature staff's strings, for notes given by string and fret.
        let tuning = self.voice_strings(index).unwrap_or_default();
        for (m, measure) in measures.iter().enumerate() {
            let mut tick = 0u32;
            // Per staff line, the alteration in force: the key's, until an
            // accidental changes it for the rest of the measure.
            let key = keys.get(m).copied().unwrap_or(0);
            let mut in_force = std::collections::HashMap::<u8, i8>::new();
            let mut alternating_open = false;
            for (e, element) in measure.elements.iter().enumerate() {
                let resolved;
                let element = if element.has_tab() {
                    if tuning.is_empty() {
                        return Err(invalid(format!(
                            "measure {m}: a note given by string and fret needs a tablature staff: {element:?}"
                        )));
                    }
                    resolved = element.with_tab_pitches(&tuning).ok_or_else(|| {
                        invalid(format!(
                            "measure {m}: no such string, or fret out of range: {element:?}"
                        ))
                    })?;
                    &resolved
                } else {
                    element
                };
                // A grace note starts 120 ticks before its main note per
                // grace note from it to the main note.
                let mut start = tick;
                if let Element::Grace(_) = element {
                    let rest = &measure.elements[e..];
                    let graces = rest
                        .iter()
                        .take_while(|x| matches!(x, Element::Grace(_)))
                        .count();
                    if !matches!(rest.get(graces), Some(Element::Note(_) | Element::Chord(_))) {
                        return Err(invalid(format!(
                            "measure {m}: a grace note must be followed by a note or chord in its measure"
                        )));
                    }
                    start = tick.wrapping_sub(GRACE_NOTE_TICKS * graces as u32);
                }
                let tones = element.tones();
                let accidentals: Vec<Option<crate::Accidental>> = tones
                    .iter()
                    .map(|t| {
                        let current = *in_force
                            .entry(t.staff_step)
                            .or_insert_with(|| crate::writer::key_alteration(key, t.staff_step));
                        in_force.insert(t.staff_step, t.alteration);
                        let tied = tied_over.contains(&t.midi_pitch());
                        // Tablature draws frets, never accidentals.
                        (t.alteration != current && !tied && t.tab.is_none())
                            .then(|| crate::Accidental::for_alteration(t.alteration))
                            .flatten()
                    })
                    .collect();
                tied_over = tones
                    .iter()
                    .filter(|t| t.tie_to_next)
                    .map(|t| t.midi_pitch())
                    .collect();
                next = next.wrapping_add(IDENTITY_SPACING) & !(IDENTITY_SPACING - 1);
                let mut rec =
                    crate::writer::encode_element(element, next, m as u32, start, &accidentals)
                        .ok_or_else(|| {
                            invalid(format!(
                                "measure {m}: value or pitch out of range: {element:?}"
                            ))
                        })?;
                // An alternating tremolo's two notes: beamed together, the
                // way PriMus draws the strokes between them.
                if element.tremolo().is_some_and(|t| t.alternating) {
                    rec[crate::notes::BEAM_MARK_FROM_ID] = if alternating_open { 2 } else { 1 };
                    alternating_open = !alternating_open;
                } else if alternating_open {
                    return Err(invalid(format!(
                        "measure {m}: an alternating tremolo needs two notes in a row: {element:?}"
                    )));
                }
                records.extend_from_slice(&rec);
                identities.push((next, element.clone()));
                tick += element.ticks().unwrap_or(0);
            }
            if alternating_open {
                return Err(invalid(format!(
                    "measure {m}: an alternating tremolo needs its second note in the same measure"
                )));
            }
            if !measure.elements.is_empty() && tick != measure.ticks {
                return Err(invalid(format!(
                    "measure {m}: elements add up to {tick} ticks, not {}",
                    measure.ticks
                )));
            }
        }
        // Ties: each tied tone to the tone of the same pitch in the next
        // element (tone indices in pitch order, as the records store them).
        let mut ties = Vec::new();
        for (k, (id, element)) in identities.iter().enumerate() {
            let tones = element.tones();
            if !tones.iter().any(|t| t.tie_to_next) {
                continue;
            }
            let Some((next_id, next_element)) = identities.get(k + 1) else {
                return Err(invalid("the last note can't be tied to a next one".into()));
            };
            let next_tones = next_element.tones();
            let mut tie_tones = Vec::new();
            for (i, t) in tones.iter().enumerate().filter(|(_, t)| t.tie_to_next) {
                let j = next_tones
                    .iter()
                    .position(|n| n.midi_pitch() == t.midi_pitch())
                    .ok_or_else(|| {
                        invalid("a tied note must be followed by a note of the same pitch".into())
                    })?;
                tie_tones.push(crate::ties::TieTone {
                    start_tone: i as u8,
                    end_tone: j as u8,
                    flags: 0,
                    shape: None,
                });
            }
            ties.push(crate::ties::TieRecord {
                start_identity: *id,
                end_identity: *next_id,
                lead_flags: 0,
                tones: tie_tones,
            });
        }
        // VCBA: header = measure 0's length; record k = (count of measure k,
        // length of measure k + 1); trailer = the last measure's count. The
        // voice's own stem byte and marker are kept.
        let own = crate::vcba::decode(&vcba_raw);
        let own_record = own.as_ref().and_then(|e| e.records.first());
        let stems = own_record.map_or(2, |r| r.stems);
        let marker = own_record.map_or(crate::markers::SET, |r| r.marker);
        let count = |m: &crate::writer::Measure| {
            u8::try_from(m.elements.len())
                .map_err(|_| invalid("more than 255 elements in a measure".into()))
        };
        let mut boundaries = Vec::with_capacity(measures.len() - 1);
        for k in 0..measures.len() - 1 {
            boundaries.push(crate::vcba::MeasureRecord {
                value: count(&measures[k])?,
                stems,
                marker,
                measure_ticks: u16::try_from(measures[k + 1].ticks)
                    .map_err(|_| invalid("measure too long".into()))?,
            });
        }
        let mut trailer = vec![count(&measures[measures.len() - 1])?, 0, stems];
        trailer.extend_from_slice(&marker);
        trailer.push(0);
        let vcba = crate::vcba::encode(&VoiceEvents {
            header: measures[0].ticks.to_le_bytes(),
            records: boundaries,
            trailer,
        });
        // Lyrics and symbols, into the finished records. New text lines are
        // modelled on the document's first text, else on PriMus Free's own.
        let template_payload = (0..self.voice_count()).find_map(|v| {
            let p = self.voice_elst_payload(v)?;
            let at = crate::notes::first_text_block(&p)?;
            Some((p, at))
        });
        let template = template_payload
            .as_ref()
            .map_or((&crate::notes::CANONICAL_TEXT_BLOCK[..], 0), |(p, at)| {
                (p.as_slice(), *at)
            });
        for (id, element) in &identities {
            let (lyrics, symbols) = element.extras();
            if !symbols.is_empty() {
                records = crate::notes::with_note_symbols(&records, *id, symbols)
                    .ok_or_else(|| invalid(format!("symbols not writable: {symbols:?}")))?;
            }
            if !element.texts().is_empty() {
                records = crate::notes::with_note_texts(&records, *id, element.texts())
                    .ok_or_else(|| {
                        invalid(format!(
                            "texts not writable (Windows-1252, 1-255 bytes): {:?}",
                            element.texts()
                        ))
                    })?;
            }
            if let Some(chord) = element.chord_symbol() {
                records = crate::notes::with_chord_symbol(&records, *id, Some(chord))
                    .ok_or_else(|| invalid(format!("chord symbol not writable: {chord:?}")))?;
            }
            if let Element::Note(
                note @ crate::writer::Note {
                    glissando: Some(g), ..
                },
            ) = element
            {
                let mut g = *g;
                if g.points == [0; 4] {
                    g.points = self.glissando_points(index, note, &identities, *id).ok_or_else(|| {
                        invalid(format!("a glissando needs a next note on a pitched staff (or its points): {g:?}"))
                    })?;
                }
                records = crate::notes::with_glissando(&records, *id, &g)
                    .ok_or_else(|| invalid(format!("glissando not writable: {g:?}")))?;
            }
            if !lyrics.is_empty() {
                records = crate::notes::with_note_lyrics(&records, *id, lyrics, Some(template))
                    .ok_or_else(|| invalid(format!("lyrics not writable (at most 4 lines of 64 Windows-1252 bytes): {lyrics:?}")))?;
            }
        }
        // Spans, by their ends' identities.
        let first_of_measure: Vec<usize> = measures
            .iter()
            .scan(0, |n, m| {
                let first = *n;
                *n += m.elements.len();
                Some(first)
            })
            .collect();
        let flat = |r: crate::writer::ElementRef| -> crate::Result<usize> {
            let k = measures
                .get(r.measure)
                .filter(|m| r.element < m.elements.len())
                .map(|_| first_of_measure[r.measure] + r.element);
            match k.map(|k| (k, &identities[k].1)) {
                Some((k, Element::Note(_) | Element::Chord(_) | Element::Grace(_))) => Ok(k),
                _ => Err(invalid(format!(
                    "a span must start and end on a note, chord or grace note: {r:?}"
                ))),
            }
        };
        let mut span_entries = Vec::with_capacity(spans.len());
        let mut tuplets = Vec::new();
        let mut beams = Vec::new();
        for span in spans {
            let (start, end) = (flat(span.start)?, flat(span.end)?);
            if end < start {
                return Err(invalid(format!("a span ends before it starts: {span:?}")));
            }
            // A tuplet's display goes into the voice's TUPL chunk, from its
            // first note's value (see [`crate::tuplet`]).
            if let crate::writer::SpanKind::Tuplet {
                bracket,
                number,
                small_number,
            } = span.kind
            {
                let value = identities[start].1.value();
                let Some(ratio) = value.tuplet else {
                    return Err(invalid(format!(
                        "a tuplet's display needs tuplet notes: {span:?}"
                    )));
                };
                tuplets.push(crate::tuplet::TupletRecord {
                    first_note: identities[start].0,
                    last_note: identities[end].0,
                    ratio,
                    note_value: crate::tuplet::NoteValue::from_writer_code(value.code),
                    bracket,
                    number,
                    small_number,
                    ..crate::tuplet::TupletRecord::TEMPLATE
                });
                continue;
            }
            // A fanned beam goes into the voice's BEAM chunk (PriMus beams
            // the notes itself; the record only fans the beam).
            if let crate::writer::SpanKind::FanBeam(fan) = span.kind {
                beams.push(
                    crate::beam::BeamRecord::new(identities[start].0, identities[end].0)
                        .with_fan(Some(fan)),
                );
                continue;
            }
            let first = span_entries.is_empty();
            if let crate::writer::SpanKind::Ottava { octaves } = span.kind
                && !matches!(octaves, -2 | -1 | 1 | 2)
            {
                return Err(invalid(format!(
                    "an ottava shifts by 1 or 2 octaves, up or down: {span:?}"
                )));
            }
            next = next.wrapping_add(IDENTITY_SPACING) & !(IDENTITY_SPACING - 1);
            // A line's ends at its notes' heights, just after its start
            // note and just before its end note (level if unknown).
            let spanned = || identities[start..=end].iter().map(|(_, e)| e);
            let line_offsets = if let crate::writer::SpanKind::Ottava { octaves } = span.kind {
                self.ottava_offsets(index, spanned(), octaves)
            } else if let crate::writer::SpanKind::HorizontalLine { above, .. } = span.kind {
                // [y, x1, x2]: clear of the notes as an ottava's line (not
                // shifted), to the end note (a note's width past a single
                // one, as the reference file's).
                let y = self.ottava_offsets(index, spanned(), 0)[1];
                // Below, no higher than the reference file's (569: level with a
                // "cresc." under the staff).
                let y = if above {
                    y
                } else {
                    self.clear_below(index, spanned()).max(569)
                };
                [y, 0, if start == end { 650 } else { 0 }, 0]
            } else {
                match (
                    element_staff_step(&identities[start].1),
                    element_staff_step(&identities[end].1),
                ) {
                    (Some(a), Some(b)) => {
                        match (self.staff_height(index, a), self.staff_height(index, b)) {
                            (Some(y1), Some(y2)) => [300, y1, -100, y2],
                            _ => [0; 4],
                        }
                    }
                    _ => [0; 4],
                }
            };
            span_entries.push(crate::writer::encode_span(
                span,
                identities[start].0,
                identities[end].0,
                next,
                first,
                line_offsets,
            ));
        }
        let mut elst = (identities.len() as u32).to_le_bytes().to_vec();
        elst.extend_from_slice(&records);
        self.replace_voice_chunk(index, *b"VCBA", vcba);
        self.replace_voice_chunk(index, tag::ELST, elst);
        self.replace_voice_chunk(index, *b"SPAN", crate::span::encode_entries(&span_entries));
        self.replace_voice_chunk(index, *b"TUPL", crate::tuplet::encode(&tuplets));
        self.set_voice_beam_links(index, &beams);
        // The TIES chunk keeps its own trailing bytes, if any.
        let trailer = self
            .voice_chunk_raw(index, *b"TIES")
            .and_then(|raw| crate::ties::trailer(&raw).map(<[u8]>::to_vec))
            .unwrap_or_default();
        let mut ties_bytes = crate::ties::encode(&ties);
        ties_bytes.extend_from_slice(&trailer);
        self.replace_voice_chunk(index, *b"TIES", ties_bytes);
        Ok(())
    }
}

/// The staff step of a written note, a chord's or grace note's first tone.
pub(super) fn element_staff_step(element: &crate::writer::Element) -> Option<u8> {
    use crate::writer::Element;
    match element {
        Element::Note(n) => Some(n.staff_step),
        Element::Chord(c) => c.tones.first().map(|t| t.staff_step),
        Element::Grace(g) => g.tones.first().map(|t| t.staff_step),
        _ => None,
    }
}
