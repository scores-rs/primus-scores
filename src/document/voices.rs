//! Reading a voice: its notes, rests and everything attached to them.

use super::*;

impl PriDocument {
    /// Number of voices (`VOIC` chunks) in the document: at least one per
    /// staff, more on multi-voice staves.
    pub fn voice_count(&self) -> usize {
        self.voice_tag_positions().count()
    }

    /// Voice `index`'s decoded `VCBA` table (see [`crate::vcba`]). `None` if
    /// the voice wasn't found or the table doesn't decode.
    pub(crate) fn voice_events(&self, index: usize) -> Option<VoiceEvents> {
        let voic_pos = self.voice_tag_positions().nth(index)?;
        let vcba_pos = self.tag_pos_from(voic_pos, *b"VCBA")?;
        let elst_pos = self.tag_pos_from(vcba_pos, tag::ELST)?;
        let raw = self.raw_range(vcba_pos + 1, elst_pos);
        crate::vcba::decode(&raw)
    }

    /// Voice `index`'s `ELST` body without its leading element count.
    pub(super) fn voice_elst_payload(&self, index: usize) -> Option<Vec<u8>> {
        let voic_pos = self.voice_tag_positions().nth(index)?;
        let elst_pos = self.tag_pos_from(voic_pos, tag::ELST)?;
        let next_tag_pos = self
            .any_tag_pos_from(elst_pos + 1)
            .unwrap_or(self.segments.len());
        Some(
            self.raw_range(elst_pos + 1, next_tag_pos)
                .get(4..)?
                .to_vec(),
        )
    }

    /// Voice `index`'s grace notes as `(note index into
    /// [`PriDocument::voice_notes`], grace)`, in note order; a grace chord
    /// is reported on its first tone (see [`crate::notes::GraceNote`]).
    /// `None` if the voice or its `ELST` chunk wasn't found.
    pub fn voice_grace_notes(&self, index: usize) -> Option<Vec<(usize, crate::notes::GraceNote)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_grace_notes(&payload)
            .into_iter()
            .filter_map(|(identity, grace)| Some((*by_identity.get(&identity)?, grace)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Voice `index`'s rests in stored order (see
    /// [`crate::notes::DecodedRest`]). `None` if the voice or its `ELST`
    /// chunk wasn't found.
    pub fn voice_rests(&self, index: usize) -> Option<Vec<crate::notes::DecodedRest>> {
        Some(crate::notes::decode_rests(&self.voice_elst_payload(index)?))
    }

    /// Voice `index`'s notes from its `ELST` (element list) chunk, one per
    /// chord tone, in stored order (see [`crate::notes::DecodedNote`]); on a
    /// tablature staff pitches come from string and fret. `None` if the
    /// voice or its `ELST` chunk wasn't found; empty if it holds no notes.
    pub fn voice_notes(&self, index: usize) -> Option<Vec<crate::notes::DecodedNote>> {
        let voic_pos = self.voice_tag_positions().nth(index)?;
        let elst_pos = self.tag_pos_from(voic_pos, tag::ELST)?;
        let next_tag_pos = self
            .any_tag_pos_from(elst_pos + 1)
            .unwrap_or(self.segments.len());
        let raw = self.raw_range(elst_pos + 1, next_tag_pos);
        // The chunk starts with a 4-byte little-endian element count, then
        // the actual payload the note scanner works on.
        let payload = raw.get(4..)?;
        // A tablature staff's notes store string and fret where other
        // notes have the scanner's signature.
        match self.voice_strings(index).filter(|t| !t.is_empty()) {
            Some(tuning) => Some(crate::notes::decode_tablature(payload, &tuning)),
            None => Some(crate::notes::decode(payload)),
        }
    }

    /// Where each of voice `index`'s notes ([`PriDocument::voice_notes`],
    /// in the same order) is played on a tablature staff: its string and
    /// fret, or `None` for a note stored without one. `None` if the voice
    /// isn't on a tablature staff (see [`PriDocument::instrument_strings`]).
    pub fn voice_tablature(&self, index: usize) -> Option<Vec<Option<crate::notes::TabPosition>>> {
        let tuning = self.voice_strings(index).filter(|t| !t.is_empty())?;
        let payload = self.voice_elst_payload(index)?;
        Some(
            self.voice_notes(index)?
                .iter()
                .map(|n| crate::notes::tab_position(&payload, n.offset, &tuning))
                .collect(),
        )
    }

    /// Map from note identity to index in [`PriDocument::voice_notes`].
    pub(super) fn note_index_by_identity(
        &self,
        index: usize,
    ) -> Option<std::collections::HashMap<u32, usize>> {
        let notes = self.voice_notes(index)?;
        // A chord's tones share one identity; map it to the first tone.
        let mut map = std::collections::HashMap::new();
        for (i, n) in notes.iter().enumerate() {
            if let Some(id) = n.identity {
                map.entry(id).or_insert(i);
            }
        }
        Some(map)
    }

    /// Voice `index`'s `TUPL` records: each tuplet group's base note value
    /// and note count (see [`crate::tuplet::TupletRecord`]). Which notes are
    /// bracketed comes from each note's own tuplet marker. `None` if the
    /// voice or its `TUPL` chunk wasn't found or the chunk doesn't decode.
    pub fn voice_tuplet_records(&self, index: usize) -> Option<Vec<crate::tuplet::TupletRecord>> {
        let raw = self.voice_chunk_raw(index, *b"TUPL")?;
        crate::tuplet::decode(&raw)
    }

    /// Voice `index`'s raw `TIES` records (see [`crate::ties`]). `None` if
    /// the voice or its `TIES` chunk wasn't found or the chunk doesn't
    /// decode.
    pub(crate) fn voice_tie_records(&self, index: usize) -> Option<Vec<crate::ties::TieRecord>> {
        let raw = self.voice_chunk_raw(index, *b"TIES")?;
        crate::ties::decode(&raw)
    }

    /// Voice `index`'s lyrics as `(note index into
    /// [`PriDocument::voice_notes`], one line per verse)`, in note order
    /// (see [`crate::notes::LyricLine`]). `None` if the voice or its `ELST`
    /// chunk wasn't found.
    pub fn voice_lyrics(&self, index: usize) -> Option<Vec<(usize, Vec<crate::notes::LyricLine>)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<(usize, Vec<crate::notes::LyricLine>)> =
            crate::notes::decode_lyrics(&payload)
                .into_iter()
                .filter_map(|(identity, text)| Some((*by_identity.get(&identity)?, text)))
                .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Other texts attached to voice `index`'s notes (note names, step
    /// numerals, labels; not lyrics) as `(note index into
    /// [`PriDocument::voice_notes`], texts)` for each note with any (see
    /// [`crate::notes::NoteText`]). `None` if the voice or its `ELST` chunk
    /// wasn't found.
    pub fn voice_note_texts(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, Vec<crate::notes::NoteText>)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<(usize, Vec<crate::notes::NoteText>)> =
            crate::notes::decode_note_texts(&payload)
                .into_iter()
                .filter_map(|(identity, texts)| Some((*by_identity.get(&identity)?, texts)))
                .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Graphics attached to voice `index`'s notes (glissandi, bends, lines)
    /// as `(note index into [`PriDocument::voice_notes`], graphics)` for
    /// each note with any (see [`crate::notes::NoteGraphic`]). `None` if the
    /// voice or its `ELST` chunk wasn't found.
    pub fn voice_note_graphics(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, Vec<crate::notes::NoteGraphic>)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_note_graphics(&payload)
            .into_iter()
            .filter_map(|(identity, g)| Some((*by_identity.get(&identity)?, g)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Voice `index`'s tremolos as `(note index into
    /// [`PriDocument::voice_notes`], tremolo)`, in note order, a chord's on
    /// its first tone (see [`crate::notes::Tremolo`]). `None` if the voice
    /// or its `ELST` chunk wasn't found.
    pub fn voice_tremolos(&self, index: usize) -> Option<Vec<(usize, crate::notes::Tremolo)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_tremolos(&payload)
            .into_iter()
            .filter_map(|(identity, t)| Some((*by_identity.get(&identity)?, t)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Display options of voice `index`'s notes that aren't drawn plainly
    /// (stemless, hidden, cue size, cluster, noteheads, …) as `(note index
    /// into [`PriDocument::voice_notes`], display)`, a chord on its first
    /// tone (see [`crate::notes::NoteDisplay`]). `None` if the voice or its
    /// `ELST` chunk wasn't found.
    pub fn voice_note_display(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, crate::notes::NoteDisplay)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_note_display(&payload)
            .into_iter()
            .filter_map(|(identity, d)| Some((*by_identity.get(&identity)?, d)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Verse labels ("1.", "2.", "1.-3.", "Chor:") printed before a note's
    /// syllables, as `(note index into [`PriDocument::voice_notes`], one
    /// label per verse in the order of the note's
    /// [`PriDocument::voice_lyrics`] lines)`. `None` if the voice or its
    /// `ELST` chunk wasn't found.
    pub fn voice_verse_labels(&self, index: usize) -> Option<Vec<(usize, Vec<String>)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<(usize, Vec<String>)> = crate::notes::decode_verse_labels(&payload)
            .into_iter()
            .filter_map(|(identity, labels)| Some((*by_identity.get(&identity)?, labels)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Symbols attached to voice `index`'s notes (articulations, dynamics,
    /// fingerings, fermatas, breath marks, …) as `(note index into
    /// [`PriDocument::voice_notes`], symbols)`, in note order, a chord's on
    /// its first tone (see [`crate::notes::NoteSymbol`]). `None` if the
    /// voice or its `ELST` chunk wasn't found.
    pub fn voice_note_symbols(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, Vec<crate::notes::NoteSymbol>)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_note_symbols(&payload)
            .into_iter()
            .filter_map(|(identity, symbols)| Some((*by_identity.get(&identity)?, symbols)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Chord symbols above voice `index`'s notes as `(note index into
    /// [`PriDocument::voice_notes`], chord)`, in note order, on a chord's
    /// first tone (see [`crate::notes::ChordSymbol`]). `None` if the voice
    /// or its `ELST` chunk wasn't found.
    pub fn voice_chord_symbols(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, crate::notes::ChordSymbol)>> {
        let payload = self.voice_elst_payload(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let mut out: Vec<_> = crate::notes::decode_chord_symbols(&payload)
            .into_iter()
            .filter_map(|(identity, chord)| Some((*by_identity.get(&identity)?, chord)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        Some(out)
    }

    /// Like [`PriDocument::voice_chord_symbols`], for chord symbols above
    /// rests: `(rest index into [`PriDocument::voice_rests`], chord)`.
    pub fn voice_rest_chord_symbols(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, crate::notes::ChordSymbol)>> {
        let payload = self.voice_elst_payload(index)?;
        Some(Self::by_rest(
            &self.voice_rests(index)?,
            crate::notes::decode_chord_symbols(&payload),
        ))
    }

    /// Like [`PriDocument::voice_lyrics`], for texts attached to rests:
    /// `(rest index into [`PriDocument::voice_rests`], lines)`.
    pub fn voice_rest_lyrics(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, Vec<crate::notes::LyricLine>)>> {
        let payload = self.voice_elst_payload(index)?;
        Some(Self::by_rest(
            &self.voice_rests(index)?,
            crate::notes::decode_lyrics(&payload),
        ))
    }

    /// Like [`PriDocument::voice_note_symbols`], for symbols attached to
    /// rests (a fermata over a rest, say): `(rest index into
    /// [`PriDocument::voice_rests`], symbols)`.
    pub fn voice_rest_symbols(
        &self,
        index: usize,
    ) -> Option<Vec<(usize, Vec<crate::notes::NoteSymbol>)>> {
        let payload = self.voice_elst_payload(index)?;
        Some(Self::by_rest(
            &self.voice_rests(index)?,
            crate::notes::decode_note_symbols(&payload),
        ))
    }

    /// Keeps the `(identity, item)` pairs whose identity is one of `rests`',
    /// as `(rest index, item)` in rest order.
    pub(super) fn by_rest<T>(
        rests: &[crate::notes::DecodedRest],
        items: Vec<(u32, T)>,
    ) -> Vec<(usize, T)> {
        let by_identity: std::collections::HashMap<u32, usize> = rests
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((r.identity?, i)))
            .collect();
        let mut out: Vec<(usize, T)> = items
            .into_iter()
            .filter_map(|(identity, item)| Some((*by_identity.get(&identity)?, item)))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        out
    }

    /// Voice `index`'s ties (from its `TIES` chunk; PriMus draws ties from
    /// it) with note indices into [`PriDocument::voice_notes`]. A tie PriMus
    /// stores as two halves is returned as one. An end that doesn't resolve
    /// reads `None`; nothing is dropped. `None` if the voice or its `TIES`
    /// chunk wasn't found or doesn't decode.
    pub fn voice_ties(&self, index: usize) -> Option<Vec<ResolvedTie>> {
        use crate::ties::SplitHalf;
        let ties = self.voice_tie_records(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let note = |identity: u32| by_identity.get(&identity).copied();
        let mut out = Vec::with_capacity(ties.len());
        for tie in &ties {
            let (start, end) = match tie.split() {
                None => (tie.start_identity, tie.end_identity),
                // `decode` already checked the partner exists and points back.
                Some(SplitHalf::First { partner }) => {
                    (tie.start_identity, ties[partner].end_identity)
                }
                Some(SplitHalf::Second { .. }) => continue,
            };
            out.push(ResolvedTie {
                start_note: note(start),
                end_note: note(end),
                tones: tie.tones.clone(),
            });
        }
        Some(out)
    }

    /// Replace voice `index`'s `BEAM` chunk with `beams` (see
    /// [`crate::beam`]); the notes aren't touched. `false`, changing
    /// nothing, if the voice has no `BEAM` chunk or it doesn't decode.
    /// Writing back [`PriDocument::voice_beam_links`] reproduces the chunk
    /// byte for byte.
    pub(crate) fn set_voice_beam_links(
        &mut self,
        index: usize,
        beams: &[crate::beam::BeamRecord],
    ) -> bool {
        let Some(raw) = self.voice_chunk_raw(index, *b"BEAM") else {
            return false;
        };
        if crate::beam::decode(&raw).is_none() {
            return false;
        }
        self.replace_voice_chunk(index, *b"BEAM", crate::beam::encode(beams))
    }

    /// Voice `index`'s beams (from its `BEAM` chunk): the first and last
    /// element under each, as indices into [`PriDocument::voice_notes`] or
    /// [`PriDocument::voice_rests`], plus stored heights and fan. PriMus
    /// beams short notes by itself; these records carry manual placement.
    /// An end that doesn't resolve reads `None`; nothing is dropped. `None`
    /// if the voice or its `BEAM` chunk wasn't found or doesn't decode.
    pub fn voice_beams(&self, index: usize) -> Option<Vec<ResolvedBeam>> {
        let beams = self.voice_beam_links(index)?;
        let by_identity = self.note_index_by_identity(index)?;
        let rests: std::collections::HashMap<u32, usize> = self
            .voice_rests(index)?
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((r.identity?, i)))
            .collect();
        let resolve = |identity: u32| match by_identity.get(&identity) {
            Some(&note) => (Some(note), None),
            None => (None, rests.get(&identity).copied()),
        };
        Some(
            beams
                .iter()
                .map(|b| {
                    let (start_note, start_rest) = resolve(b.start_identity);
                    let (end_note, end_rest) = resolve(b.end_identity);
                    ResolvedBeam {
                        start_note,
                        end_note,
                        start_rest,
                        end_rest,
                        heights: b.heights,
                        fan: b.fan(),
                    }
                })
                .collect(),
        )
    }

    /// Voice `index`'s raw `BEAM` records (see [`crate::beam`]). `None` if
    /// the voice or its `BEAM` chunk wasn't found or doesn't decode.
    pub(crate) fn voice_beam_links(&self, index: usize) -> Option<Vec<crate::beam::BeamRecord>> {
        let raw = self.voice_chunk_raw(index, *b"BEAM")?;
        crate::beam::decode(&raw)
    }

    /// Voice `index`'s `SPAN` entries: marks spanning notes, such as slurs,
    /// hairpins and lines (see [`crate::span::SpanEntry`]). `None` if the
    /// voice or its `SPAN` chunk wasn't found or an entry doesn't decode.
    pub fn voice_span_entries(&self, index: usize) -> Option<Vec<crate::span::SpanEntry>> {
        let raw = self.voice_chunk_raw(index, *b"SPAN")?;
        crate::span::decode_entries(&raw)
    }
}
