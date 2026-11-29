//! The measure tables: measures, time and key signatures, barlines,
//! repeats, measure texts, tempo, staff groups, and resizing them.

use super::*;

impl PriDocument {
    /// Number of measures: from the document's measure table
    /// ([`PriDocument::measure_table_count`]), otherwise from the first
    /// voice whose `VCBA` table decodes (every voice has the same number).
    /// `None` if neither decodes.
    pub fn measure_count(&self) -> Option<usize> {
        self.measure_table_count().or_else(|| {
            (0..self.voice_count())
                .find_map(|i| self.voice_events(i))
                .map(|v| v.measure_count())
        })
    }

    /// Each measure's actual length in ticks (960 per quarter note),
    /// pickups and shortened last measures included, from the first voice
    /// whose `VCBA` table decodes. A length stored as `0` (PriMus templates)
    /// is filled in from [`PriDocument::measure_table_ticks`]. `None` if no
    /// voice's `VCBA` table decodes. A running sum gives each measure's
    /// start tick; see also [`PriDocument::tick_to_measure`].
    pub fn measure_ticks(&self) -> Option<Vec<u32>> {
        let mut ticks = (0..self.voice_count())
            .find_map(|i| self.voice_events(i))
            .map(|v| v.effective_measure_ticks())?;
        if let Some(nominal) = self
            .measure_table_ticks()
            .filter(|n| n.len() == ticks.len())
        {
            for (t, n) in ticks.iter_mut().zip(nominal) {
                if *t == 0 {
                    *t = n;
                }
            }
        }
        Some(ticks)
    }

    /// Each measure's actual length in ticks for voice `index`, from its
    /// `VCBA` table. `None` if the voice or its `VCBA` doesn't decode.
    pub fn voice_measure_ticks(&self, index: usize) -> Option<Vec<u32>> {
        Some(self.voice_events(index)?.effective_measure_ticks())
    }

    /// The measure (0-indexed) that `tick`, counted from the start of the
    /// piece, falls in, and the offset from that measure's start, using
    /// [`PriDocument::measure_ticks`]. (Notes already carry
    /// [`crate::DecodedNote::measure`] and [`crate::DecodedNote::start_tick`].)
    /// `None` if no `VCBA` table decodes or `tick` is past the last measure.
    pub fn tick_to_measure(&self, tick: u32) -> Option<(usize, u32)> {
        let ticks = self.measure_ticks()?;
        Self::tick_to_measure_using(&ticks, tick)
    }

    pub(super) fn tick_to_measure_using(measure_ticks: &[u32], tick: u32) -> Option<(usize, u32)> {
        let mut cursor = 0u32;
        for (i, &len) in measure_ticks.iter().enumerate() {
            if tick < cursor + len {
                return Some((i, tick - cursor));
            }
            cursor += len;
        }
        None
    }

    /// [`PriDocument::voice_notes`] for voice `voice_index`, one bucket per
    /// measure of the voice (by [`crate::DecodedNote::measure`]). An empty
    /// bucket is a measure without notes (e.g. a whole-measure rest). Notes
    /// without a measure, or past the last one, are dropped. `None` if the
    /// voice doesn't exist or its `VCBA` table or `ELST` doesn't decode.
    pub fn voice_notes_by_measure(
        &self,
        voice_index: usize,
    ) -> Option<Vec<Vec<crate::notes::DecodedNote>>> {
        let events = self.voice_events(voice_index)?;
        let mut buckets = vec![Vec::new(); events.measure_count()];
        for note in self.voice_notes(voice_index)? {
            if let Some(bucket) = note.measure.and_then(|m| buckets.get_mut(m)) {
                bucket.push(note);
            }
        }
        Some(buckets)
    }

    /// The document's pieces, in order: a document holds one or more
    /// (PriMus's "Stücke"), each with its own score `VOBJ` (the last
    /// `VOBJ` before its staves), staves and measure tables.
    pub(super) fn pieces(&self) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = Vec::new();
        let (mut vobj, mut instruments) = (None, 0);
        for (i, seg) in self.segments.iter().enumerate() {
            let Segment::Tag(t) = seg else { continue };
            let body = || {
                let end = self.any_tag_pos_from(i + 1).unwrap_or(self.segments.len());
                (i + 1, end)
            };
            match *t {
                tag::VOBJ => {
                    // A `VOBJ` after staves starts the next piece.
                    if pieces.last().is_some_and(|p| !p.closed) {
                        pieces.last_mut().unwrap().closed = true;
                    }
                    vobj = Some(body());
                }
                tag::STAF => {
                    if !pieces.last().is_some_and(|p| !p.closed) {
                        pieces.push(Piece {
                            vobj,
                            instruments: instruments..instruments,
                            tunes: Vec::new(),
                            closed: false,
                        });
                    }
                    instruments += 1;
                    pieces.last_mut().unwrap().instruments.end = instruments;
                }
                t if t == *b"TUNE" => {
                    if let Some(p) = pieces.last_mut().filter(|p| !p.closed) {
                        p.tunes.push(body());
                    }
                }
                _ => {}
            }
        }
        pieces
    }

    /// How many pieces the document holds (PriMus's "Stücke"; most
    /// documents have one). The measure-table methods without a piece
    /// argument read the first.
    pub fn piece_count(&self) -> usize {
        self.pieces().len()
    }

    /// The instruments (staves) of piece `piece`, as indices for
    /// [`PriDocument::instrument_names`] and the like.
    pub fn piece_instruments(&self, piece: usize) -> Option<std::ops::Range<usize>> {
        self.pieces().get(piece).map(|p| p.instruments.clone())
    }

    /// Replace the (first piece's) score `VOBJ` body.
    pub(crate) fn replace_score_vobj(&mut self, body: &[u8]) -> Option<()> {
        let (start, end) = self.score_vobj_range()?;
        self.segments.splice(start..end, parse_segments(body));
        self.layout = build_layout(&self.segments);
        Some(())
    }

    /// Piece `piece`'s staff groups — barlines drawn through, brackets,
    /// braces (see [`crate::measures::StaffGroups`]), with staff indices
    /// within the piece. `None` if the piece doesn't exist or they don't
    /// read as expected.
    pub fn piece_staff_groups(&self, piece: usize) -> Option<crate::measures::StaffGroups> {
        let p = self.pieces().into_iter().nth(piece)?;
        let (start, end) = p.vobj?;
        crate::measures::vobj_staff_groups(&self.raw_range(start, end), p.instruments.len())
    }

    /// Replace the document's (single piece's) staff groups (see
    /// [`crate::measures::StaffGroups`]). Errors, changing nothing, if the
    /// document has several pieces, the groups aren't found, or `groups`
    /// isn't valid (a range past the last staff, barline groups not
    /// covering every staff exactly once).
    pub fn set_staff_groups(&mut self, groups: &crate::measures::StaffGroups) -> crate::Result<()> {
        self.single_piece()?;
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_vobj_staff_groups(
            &self.raw_range(start, end),
            self.instrument_count(),
            groups,
        )
        .ok_or_else(|| {
            crate::PriError::InvalidScore(format!("staff groups not writable: {groups:?}"))
        })?;
        self.replace_score_vobj(&body)
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })
    }

    /// Piece `piece`'s playback tempo (see [`crate::measures::Tempo`]).
    /// `None` if the piece doesn't exist or its score `VOBJ` doesn't hold
    /// one where expected.
    pub fn piece_tempo(&self, piece: usize) -> Option<crate::measures::Tempo> {
        let (start, end) = self.pieces().into_iter().nth(piece)?.vobj?;
        crate::measures::vobj_tempo(&self.raw_range(start, end))
    }

    /// Piece `piece`'s tempo changes: its metronome marks (see
    /// [`crate::measures::TempoMark`]), in measure order. `None` if the
    /// piece doesn't exist or its table isn't in a layout
    /// [`crate::measures`] reads.
    pub fn piece_tempo_marks(&self, piece: usize) -> Option<Vec<crate::measures::TempoMark>> {
        let (start, end) = self.pieces().into_iter().nth(piece)?.vobj?;
        crate::measures::vobj_tempo_marks(&self.raw_range(start, end))
    }

    /// Replace the document's (single piece's) metronome marks with
    /// `marks` (see [`crate::measures::TempoMark`]): PriMus plays on at each
    /// mark's tempo from its measure. A mark in the first measure also
    /// sets the piece's tempo ([`PriDocument::set_tempo`]), as PriMus does
    /// (the last one, if several). Errors, changing nothing, if the
    /// document has several pieces, its table isn't in the current layout,
    /// or a mark is past the last measure or has a note value PriMus
    /// doesn't write.
    pub fn set_tempo_marks(&mut self, marks: &[crate::measures::TempoMark]) -> crate::Result<()> {
        self.single_piece()?;
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_vobj_tempo_marks(&self.raw_range(start, end), marks)
            .ok_or_else(|| {
                crate::PriError::InvalidScore("tempo marks couldn't be written".into())
            })?;
        let first = marks.iter().rev().find(|m| m.measure == 0);
        let body = match first.and_then(|m| m.tempo()) {
            Some(t) => crate::measures::with_vobj_tempo(&body, t).ok_or_else(|| {
                crate::PriError::InvalidScore("no tempo found in the score VOBJ".into())
            })?,
            None => body,
        };
        self.replace_score_vobj(&body)
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })
    }

    /// Set the document's (first piece's) playback tempo. Errors, changing
    /// nothing, if its score `VOBJ` doesn't hold one where expected.
    pub fn set_tempo(&mut self, tempo: crate::measures::Tempo) -> crate::Result<()> {
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_vobj_tempo(&self.raw_range(start, end), tempo)
            .ok_or_else(|| {
                crate::PriError::InvalidScore("no tempo found in the score VOBJ".into())
            })?;
        self.replace_score_vobj(&body)
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })
    }

    /// Piece `piece`'s whole measure table (see
    /// [`crate::measures::MeasureTable`]): time and key signatures,
    /// barlines, nominal ticks, measure texts (score-wide and per staff),
    /// repeat endings, rehearsal marks, column spaces and playback jumps.
    /// `None` if the piece doesn't exist or a table doesn't decode.
    pub fn piece_measure_table(&self, piece: usize) -> Option<crate::measures::MeasureTable> {
        use crate::measures as m;
        let p = self.pieces().into_iter().nth(piece)?;
        let (start, end) = p.vobj?;
        let vobj = self.raw_range(start, end);
        let n = m::vobj_measure_count(&vobj)?;
        let mut texts: Vec<_> = m::vobj_texts(&vobj)?
            .into_iter()
            .map(|(measure, text, x, y)| m::MeasureText {
                measure,
                staff: None,
                text,
                x,
                y,
            })
            .collect();
        for (staff, &(start, end)) in p.instruments.clone().zip(&p.tunes) {
            texts.extend(
                m::tune_texts(&self.raw_range(start, end), n)?
                    .into_iter()
                    .map(|(measure, text, x, y)| m::MeasureText {
                        measure,
                        staff: Some(staff),
                        text,
                        x,
                        y,
                    }),
            );
        }
        Some(m::MeasureTable {
            time_signatures: m::vobj_time_signatures(&vobj)?,
            key_signatures: m::vobj_keys(&vobj)?,
            barlines: m::vobj_barlines(&vobj)?,
            ticks: m::vobj_measure_ticks(&vobj)?,
            texts,
            repeat_endings: m::vobj_repeat_endings(&vobj),
            rehearsal_marks: m::vobj_rehearsal_marks(&vobj)?,
            column_spaces: m::vobj_column_spaces(&vobj)?,
            playback_jumps: m::vobj_playback_jumps(&vobj)?,
        })
    }

    /// An error unless the document has a single piece — what the
    /// measure-table writers handle.
    pub(super) fn single_piece(&self) -> crate::Result<()> {
        match self.piece_count() {
            1 => Ok(()),
            n => Err(crate::PriError::InvalidScore(format!(
                "the document has {n} pieces; only single-piece documents can be changed"
            ))),
        }
    }

    /// The measure count in the (first piece's) `VOBJ` measure table —
    /// the count PriMus works with, which every voice must match. `None` if
    /// the table isn't in a layout [`crate::measures`] reads.
    pub fn measure_table_count(&self) -> Option<usize> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_measure_count(&self.raw_range(start, end))
    }

    /// Each measure's nominal length in ticks (its time signature's full
    /// length, even for a pickup; actual lengths are in
    /// [`PriDocument::measure_ticks`]). `None` if the measure table
    /// doesn't decode.
    pub fn measure_table_ticks(&self) -> Option<Vec<u32>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_measure_ticks(&self.raw_range(start, end))
    }

    /// Each measure's time signature. `None` if the measure table doesn't
    /// decode.
    pub fn time_signatures(&self) -> Option<Vec<crate::measures::TimeSignature>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_time_signatures(&self.raw_range(start, end))
    }

    /// Each measure's key signature in signed fifths (`-1` one flat, `2`
    /// two sharps). `None` if the measure table doesn't decode.
    pub fn key_signatures(&self) -> Option<Vec<i8>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_keys(&self.raw_range(start, end))
    }

    /// The score's rehearsal marks, in measure order (see
    /// [`crate::measures::RehearsalMark`]). `None` if the measure table
    /// doesn't decode.
    pub fn rehearsal_marks(&self) -> Option<Vec<crate::measures::RehearsalMark>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_rehearsal_marks(&self.raw_range(start, end))
    }

    /// Each measure's closing barline. `None` if the measure table doesn't
    /// decode.
    pub fn barlines(&self) -> Option<Vec<crate::measures::Barline>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_barlines(&self.raw_range(start, end))
    }

    /// Every free text in the (first piece's) measures: score-wide ones,
    /// then each staff's (see [`crate::measures::MeasureText`]). `None` if
    /// a measure table doesn't decode.
    pub fn measure_texts(&self) -> Option<Vec<crate::measures::MeasureText>> {
        self.piece_measure_table(0).map(|t| t.texts)
    }

    /// Replace every free text in the score's measures with `texts` (after
    /// [`PriDocument::set_measures`]). Errors, changing nothing, if a
    /// measure table isn't readable, a text's measure or staff doesn't
    /// exist, or a text isn't Windows-1252 or is longer than 255 bytes.
    pub fn set_measure_texts(
        &mut self,
        texts: &[crate::measures::MeasureText],
    ) -> crate::Result<()> {
        let invalid = |msg: String| crate::PriError::InvalidScore(msg);
        self.single_piece()?;
        let tunes = self.chunk_ranges(*b"TUNE");
        if let Some(t) = texts
            .iter()
            .find(|t| t.staff.is_some_and(|s| s >= tunes.len()))
        {
            return Err(invalid(format!("no such staff: {t:?}")));
        }
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let vobj = self.raw_range(start, end);
        let n = crate::measures::vobj_measure_count(&vobj)
            .ok_or_else(|| invalid("the measure table isn't readable".into()))?;
        let not_writable = || {
            invalid("measure texts not writable (a measure past the end, or a text too long or not Windows-1252)".into())
        };
        let mut edits = vec![(
            start,
            end,
            crate::measures::with_vobj_texts(&vobj, texts).ok_or_else(not_writable)?,
        )];
        for (staff, (start, end)) in tunes.into_iter().enumerate() {
            let tune =
                crate::measures::with_tune_texts(&self.raw_range(start, end), n, staff, texts)
                    .ok_or_else(not_writable)?;
            edits.push((start, end, tune));
        }
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (start, end, bytes) in edits {
            self.segments.splice(start..end, parse_segments(&bytes));
        }
        self.layout = build_layout(&self.segments);
        Ok(())
    }

    /// The repeat endings ("1.", "2." brackets; see
    /// [`crate::measures::RepeatEnding`]). `None` if the score `VOBJ` or
    /// its list isn't found.
    pub fn repeat_endings(&self) -> Option<Vec<crate::measures::RepeatEnding>> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_repeat_endings(&self.raw_range(start, end))
    }

    /// The `VOBJ` chunk holding the score's own properties (the last one
    /// before the first staff; files with text frames have more).
    pub(super) fn score_vobj_range(&self) -> Option<(usize, usize)> {
        self.pieces().first()?.vobj
    }

    /// Replace the document's repeat endings with `endings` (after
    /// [`PriDocument::set_measures`], whose repeat barlines they go with:
    /// an end-repeat barline closing each ending but the last). Errors,
    /// changing nothing, if the list wasn't found, an ending goes past the
    /// last measure or ends before it starts, or a label isn't
    /// Windows-1252 or is longer than 32 bytes.
    pub fn set_repeat_endings(
        &mut self,
        endings: &[crate::measures::RepeatEnding],
    ) -> crate::Result<()> {
        let invalid = |msg: String| crate::PriError::InvalidScore(msg);
        let measures = self.measure_table_count().unwrap_or(usize::MAX);
        if let Some(e) = endings.iter().find(|e| usize::from(e.last) >= measures) {
            return Err(invalid(format!(
                "repeat ending past the last measure: {e:?}"
            )));
        }
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_repeat_endings(&self.raw_range(start, end), endings)
            .ok_or_else(|| invalid("repeat endings not writable (list not found, or a label too long or not Windows-1252)".into()))?;
        let body = with_derived_playback_jumps(body);
        self.segments.splice(start..end, parse_segments(&body));
        self.layout = build_layout(&self.segments);
        Ok(())
    }

    /// Replace the score's rehearsal marks with `marks` (after
    /// [`PriDocument::set_measures`]; see
    /// [`crate::measures::RehearsalMark`]). Errors, changing nothing, if
    /// the measure table isn't in the current layout, the document has
    /// several pieces, a mark's measure doesn't exist or has two marks, or
    /// a label isn't Windows-1252 or is longer than 255 bytes.
    pub fn set_rehearsal_marks(
        &mut self,
        marks: &[crate::measures::RehearsalMark],
    ) -> crate::Result<()> {
        self.single_piece()?;
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_rehearsal_marks(&self.raw_range(start, end), marks)
            .ok_or_else(|| {
                crate::PriError::InvalidScore(
                    "rehearsal marks not writable (table not in the current layout, a measure past the end or with two marks, or a label not representable)".into(),
                )
            })?;
        self.segments.splice(start..end, parse_segments(&body));
        self.layout = build_layout(&self.segments);
        Ok(())
    }

    /// Replace the extra space before note columns with `spaces`, each
    /// `(measure, tick, offset)`: `offset` more (negative: less) room before
    /// the notes and rests starting at `tick` (see
    /// [`crate::measures::ColumnSpace`]). Call after writing the voices: a
    /// space is stored by its column's index among the measure's onsets.
    /// Errors, changing nothing, if the table isn't in the current layout,
    /// there are several pieces, or nothing starts at a space's tick.
    pub fn set_column_spaces(&mut self, spaces: &[(usize, u32, i32)]) -> crate::Result<()> {
        use std::collections::{BTreeMap, BTreeSet};
        self.single_piece()?;
        let mut onsets: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
        for v in 0..self.voice_count() {
            let notes = self.voice_notes(v).unwrap_or_default();
            let rests = self.voice_rests(v).unwrap_or_default();
            let starts = notes
                .iter()
                .map(|n| (n.measure, n.start_tick))
                .chain(rests.iter().map(|r| (r.measure, r.start_tick)));
            for (m, t) in starts {
                if let (Some(m), Some(t)) = (m, t) {
                    onsets.entry(m).or_default().insert(t);
                }
            }
        }
        let spaces = spaces
            .iter()
            .map(|&(measure, tick, offset)| {
                let column = onsets
                    .get(&measure)
                    .and_then(|o| o.iter().position(|&t| t == tick))
                    .ok_or_else(|| {
                        crate::PriError::InvalidScore(format!(
                            "no note or rest starts at tick {tick} of measure {measure}"
                        ))
                    })?;
                Ok(crate::measures::ColumnSpace {
                    measure,
                    tick,
                    column: column as u32,
                    offset,
                })
            })
            .collect::<crate::Result<Vec<_>>>()?;
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_column_spaces(&self.raw_range(start, end), &spaces)
            .ok_or_else(|| {
                crate::PriError::InvalidScore(
                    "the measure table isn't in the current layout".into(),
                )
            })?;
        self.segments.splice(start..end, parse_segments(&body));
        self.layout = build_layout(&self.segments);
        Ok(())
    }

    /// Give the document one measure per spec (time and key signature,
    /// closing barline), `measures_per_system` to a line (PriMus reflows on
    /// load). Voices aren't touched: follow with
    /// [`PriDocument::write_voice`] for every voice, since PriMus refuses a
    /// file whose voices have a different measure count. Errors, changing
    /// nothing, on no measures, a denominator that isn't a power of two up
    /// to 64, more than 7 sharps/flats, an unknown style or barline code,
    /// several pieces, or a table not in the current layout (every PriMus
    /// template is).
    pub fn set_measures(
        &mut self,
        specs: &[crate::measures::MeasureSpec],
        measures_per_system: usize,
    ) -> crate::Result<()> {
        let signatures: Vec<crate::measures::TimeSignature> =
            specs.iter().map(|s| s.time).collect();
        let invalid = |msg: &str| crate::PriError::InvalidScore(msg.into());
        self.single_piece()?;
        let old = self.measure_table_count().ok_or_else(|| {
            invalid("the document's measure table isn't in a layout this crate can resize")
        })?;
        if signatures.is_empty() {
            return Err(invalid("no measures"));
        }
        // (segment range, new body), applied back to front so ranges stay valid.
        let mut edits = Vec::new();
        let (start, end) = self
            .score_vobj_range()
            .ok_or_else(|| invalid("no score VOBJ chunk"))?;
        let vobj =
            crate::measures::resize_vobj(&self.raw_range(start, end), specs).ok_or_else(|| {
                invalid("invalid time or key signature, or measure numbers out of range")
            })?;
        edits.push((start, end, with_derived_playback_jumps(vobj)));
        for (start, end) in self.chunk_ranges(*b"TUNE") {
            let tune = crate::measures::resize_tune(&self.raw_range(start, end), old, specs)
                .ok_or_else(|| {
                    invalid("a staff's measure table isn't in a layout this crate can resize")
                })?;
            edits.push((start, end, tune));
        }
        let (start, end) = *self
            .chunk_ranges(*b"FORM")
            .first()
            .ok_or(crate::PriError::TagNotFound { tag: *b"FORM" })?;
        edits.push((
            start,
            end,
            crate::measures::form(
                &self.raw_range(start, end),
                signatures.len(),
                measures_per_system,
            ),
        ));
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (start, end, bytes) in edits {
            self.segments.splice(start..end, parse_segments(&bytes));
        }
        self.layout = build_layout(&self.segments);
        Ok(())
    }
}

/// A score `VOBJ` body with the playback jumps PriMus stores derived from
/// its barlines and repeat endings (see [`crate::measures::playback_jumps`]);
/// unchanged if its measure table isn't in the current layout.
pub(super) fn with_derived_playback_jumps(body: Vec<u8>) -> Vec<u8> {
    use crate::measures as m;
    let jumps = m::vobj_barlines(&body).map(|barlines| {
        m::playback_jumps(
            &barlines,
            &m::vobj_repeat_endings(&body).unwrap_or_default(),
        )
    });
    jumps
        .and_then(|j| m::with_playback_jumps(&body, &j))
        .unwrap_or(body)
}
