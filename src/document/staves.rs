//! Staves (instruments): names, clefs, MIDI, transposition, tablature and
//! drum staves, adding staves and voices, and which staff a voice is on.

use super::*;

impl PriDocument {
    // -- instruments (STAF chunks) -----------------------------------------

    /// Number of instruments (staves, one `STAF` chunk each) in the
    /// document, across all pieces.
    pub fn instrument_count(&self) -> usize {
        self.layout.instruments.len()
    }

    /// Segment index of instrument `index`'s `STAF` tag.
    pub(crate) fn instrument_segment_index(&self, index: usize) -> Option<usize> {
        self.layout.instruments.get(index).copied()
    }

    /// Instrument `index`'s clef at the start of the piece. `None` if the
    /// instrument wasn't found or its header isn't shaped as expected.
    pub fn instrument_clef(&self, index: usize) -> Option<Clef> {
        let tag_index = *self.layout.instruments.get(index)?;
        let Segment::Raw(bytes) = self.segments.get(tag_index + 1)? else {
            return None;
        };
        bytes.get(6).map(|&b| Clef::from_byte(b))
    }

    /// The raw segment holding instrument `index`'s clef-change list (the
    /// one right before its `DRUM` tag), and the list's position in it.
    pub(super) fn clef_change_segment(&self, index: usize) -> Option<(usize, usize, usize)> {
        let tag_index = *self.layout.instruments.get(index)?;
        let drum = (tag_index + 1..self.segments.len())
            .find(|&i| matches!(self.segments[i], Segment::Tag(_)))?;
        let (Segment::Tag(t), Segment::Raw(raw)) = (
            &self.segments[drum],
            self.segments.get(drum.checked_sub(1)?)?,
        ) else {
            return None;
        };
        if *t != *b"DRUM" {
            return None;
        }
        let (at, n) = crate::clef::clef_change_list(raw)?;
        Some((drum - 1, at, n))
    }

    /// Instrument `index`'s MIDI playback settings (channel, General MIDI
    /// program, volume, pan; see [`crate::MidiSettings`]). `None` if the
    /// instrument wasn't found or its header isn't shaped as expected.
    pub fn instrument_midi(&self, index: usize) -> Option<crate::instrument::MidiSettings> {
        let tag_index = *self.layout.instruments.get(index)?;
        let end = self
            .any_tag_pos_from(tag_index + 1)
            .unwrap_or(self.segments.len());
        crate::instrument::midi_settings(&self.raw_range(tag_index + 1, end))
    }

    /// Replace instrument `index`'s whole `STAF` header with `header`.
    pub(super) fn replace_staff_header(&mut self, index: usize, header: &[u8]) -> Option<()> {
        let tag_index = *self.layout.instruments.get(index)?;
        let end = self
            .any_tag_pos_from(tag_index + 1)
            .unwrap_or(self.segments.len());
        self.segments
            .splice(tag_index + 1..end, parse_segments(header));
        self.layout = build_layout(&self.segments);
        Some(())
    }

    /// Instrument `index`'s `STAF` header, raw.
    pub(super) fn staff_header(&self, index: usize) -> Option<Vec<u8>> {
        let tag_index = *self.layout.instruments.get(index)?;
        let end = self
            .any_tag_pos_from(tag_index + 1)
            .unwrap_or(self.segments.len());
        Some(self.raw_range(tag_index + 1, end))
    }

    /// Make instrument `index` a drum staff: drum-staff kind with PriMus's
    /// "GM-Standard" drum map, percussion clef and the General MIDI drum
    /// channel (10, stored as `9`). Write its notes as
    /// [`crate::writer::Element::Drums`]. `false`, changing nothing, if the
    /// instrument wasn't found or its header isn't shaped as expected.
    pub fn set_instrument_percussion(&mut self, index: usize) -> bool {
        let Some(mut midi) = self.instrument_midi(index) else {
            return false;
        };
        midi.channel = 9;
        midi.program = 0;
        let Some(mut header) = self.staff_header(index) else {
            return false;
        };
        header[STAFF_KIND] = STAFF_KIND_DRUMS;
        if self.replace_staff_header(index, &header).is_none() {
            return false;
        }
        // The staff's drum map: PriMus's "GM-Standard".
        let tag_index = self.layout.instruments[index];
        let Some(drum) = self.tag_pos_from(tag_index + 1, *b"DRUM") else {
            return false;
        };
        let end = self
            .any_tag_pos_from(drum + 1)
            .unwrap_or(self.segments.len());
        self.segments
            .splice(drum + 1..end, parse_segments(&crate::writer::GM_DRUM_MAP));
        self.layout = build_layout(&self.segments);
        self.set_instrument_midi(index, midi) && self.set_instrument_clef(index, Clef::Percussion)
    }

    /// Make instrument `index` a tablature staff for strings tuned
    /// `tuning` (MIDI pitches, lowest string first; `[40, 45, 50, 55, 59,
    /// 64]` for a guitar): one line per string and the "TAB" sign. Write its
    /// notes with [`crate::writer::Note::tab`] / [`crate::writer::Chord::tab`].
    /// The MIDI program is unchanged. `false`, changing nothing, if the
    /// instrument or its header isn't as expected, or `tuning` has 0 or
    /// more than 10 strings. Tablature displays in PriMus Standard and up.
    pub fn set_instrument_tablature(&mut self, index: usize, tuning: &[u8]) -> bool {
        if tuning.is_empty() || tuning.len() > MAX_TAB_STRINGS || tuning.iter().any(|&p| p > 127) {
            return false;
        }
        let Some(mut header) = self.staff_header(index) else {
            return false;
        };
        let Some(tune) = self
            .layout
            .instruments
            .get(index)
            .and_then(|i| self.tag_pos_from(*i, *b"TUNE"))
        else {
            return false;
        };
        let end = self
            .any_tag_pos_from(tune + 1)
            .unwrap_or(self.segments.len());
        let body = self.raw_range(tune + 1, end);
        let Some(old) = body
            .get(..4)
            .map(|n| u32::from_le_bytes(n.try_into().unwrap()) as usize)
        else {
            return false;
        };
        if body.len() < 4 + old || header.len() < STAFF_LINES + 4 {
            return false;
        }
        let mut new_tune = (tuning.len() as u32).to_le_bytes().to_vec();
        new_tune.extend_from_slice(tuning);
        new_tune.extend_from_slice(&body[4 + old..]);
        header[STAFF_KIND] = STAFF_KIND_TABLATURE;
        header[STAFF_LINES..STAFF_LINES + 4].copy_from_slice(&(tuning.len() as u32).to_le_bytes());
        let Some(header) = crate::instrument::with_line_spacing(&header, TAB_LINE_SPACING) else {
            return false;
        };
        if self.replace_staff_header(index, &header).is_none() {
            return false;
        }
        let tune = self
            .tag_pos_from(self.layout.instruments[index], *b"TUNE")
            .unwrap();
        let end = self
            .any_tag_pos_from(tune + 1)
            .unwrap_or(self.segments.len());
        self.segments
            .splice(tune + 1..end, parse_segments(&new_tune));
        self.layout = build_layout(&self.segments);
        self.set_instrument_clef(index, Clef::Tablature)
    }

    /// Replace instrument `index`'s MIDI settings (see
    /// [`PriDocument::instrument_midi`]). `false`, changing nothing, if the
    /// instrument wasn't found, its header isn't shaped as expected or a
    /// value is out of MIDI's range (channel 0-15, the others 0-127).
    pub fn set_instrument_midi(
        &mut self,
        index: usize,
        midi: crate::instrument::MidiSettings,
    ) -> bool {
        self.staff_header(index)
            .and_then(|h| crate::instrument::with_midi_settings(&h, &midi))
            .and_then(|h| self.replace_staff_header(index, &h))
            .is_some()
    }

    /// Replace instrument `index`'s transposition (see
    /// [`PriDocument::instrument_transposition`]). Notes are always written
    /// as given (written pitch). `false`, changing nothing, if the
    /// instrument wasn't found or its header isn't shaped as expected.
    pub fn set_instrument_transposition(
        &mut self,
        index: usize,
        transposition: crate::instrument::Transposition,
    ) -> bool {
        self.staff_header(index)
            .and_then(|h| crate::instrument::with_transposition(&h, &transposition))
            .and_then(|h| self.replace_staff_header(index, &h))
            .is_some()
    }

    /// How instrument `index` sounds relative to its written notes (a B♭
    /// clarinet a major second lower): add
    /// [`crate::Transposition::semitones`] to a decoded pitch for the
    /// sounding one. `None` if the instrument wasn't found or its header
    /// isn't shaped as expected.
    pub fn instrument_transposition(
        &self,
        index: usize,
    ) -> Option<crate::instrument::Transposition> {
        let (seg, at, _) = self.clef_change_segment(index)?;
        let Segment::Raw(raw) = &self.segments[seg] else {
            return None;
        };
        crate::instrument::transposition(raw, at)
    }

    /// Instrument `index`'s clef changes in stored order (see
    /// [`crate::ClefChange`]). `None` if the instrument wasn't found or its
    /// header isn't shaped as expected.
    pub fn instrument_clef_changes(&self, index: usize) -> Option<Vec<crate::clef::ClefChange>> {
        let (seg, at, n) = self.clef_change_segment(index)?;
        let Segment::Raw(raw) = &self.segments[seg] else {
            return None;
        };
        Some(
            (0..n)
                .map(|k| {
                    crate::clef::decode_clef_change(
                        &raw[at + 4 + k * crate::clef::CLEF_CHANGE_LEN..],
                    )
                })
                .collect(),
        )
    }

    /// Replace instrument `index`'s clef changes with `changes` (sorted by
    /// position here; see [`crate::ClefChange`]). PriMus draws each clef at
    /// its measure and tick and places the following notes under it.
    /// `false`, changing nothing, if the instrument wasn't found, its header
    /// isn't shaped as expected, or a clef is [`Clef::Unknown`].
    pub fn set_instrument_clef_changes(
        &mut self,
        index: usize,
        changes: &[crate::clef::ClefChange],
    ) -> bool {
        if changes.iter().any(|c| matches!(c.clef, Clef::Unknown(_))) {
            return false;
        }
        let Some((seg, at, _)) = self.clef_change_segment(index) else {
            return false;
        };
        let mut sorted = changes.to_vec();
        sorted.sort_by_key(|c| (c.measure, c.tick));
        let Segment::Raw(raw) = &mut self.segments[seg] else {
            return false;
        };
        raw.truncate(at);
        raw.extend_from_slice(&(sorted.len() as u32).to_le_bytes());
        for c in &sorted {
            raw.extend_from_slice(&crate::clef::encode_clef_change(c));
        }
        true
    }

    /// Set instrument `index`'s clef. PriMus places notes by staff step
    /// under the clef, so existing notes needn't be rewritten; set the clef
    /// before writing voices so stems follow it. `false`, changing nothing,
    /// if the instrument wasn't found or its header isn't shaped as expected.
    pub fn set_instrument_clef(&mut self, index: usize, clef: Clef) -> bool {
        let Some(tag_index) = self.layout.instruments.get(index).copied() else {
            return false;
        };
        let Some(Segment::Raw(bytes)) = self.segments.get_mut(tag_index + 1) else {
            return false;
        };
        let Some(b) = bytes.get_mut(6) else {
            return false;
        };
        *b = clef.to_byte();
        true
    }

    /// Instrument `index`'s names: its own long and short names and those
    /// of a staff group starting at it (a piano's brace); see
    /// [`crate::InstrumentNames`]. Includes one-character names. `None` if
    /// the instrument wasn't found or its header isn't shaped as expected.
    pub fn instrument_names(&self, index: usize) -> Option<crate::InstrumentNames> {
        Some(crate::instrument::names(&self.staff_header(index)?)?.0)
    }

    /// Replace instrument `index`'s names (see
    /// [`PriDocument::instrument_names`]), including empty ones. `false`,
    /// changing nothing, if the instrument wasn't found, its header isn't
    /// shaped as expected, or a name isn't Windows-1252 or exceeds 255 bytes.
    pub fn set_instrument_names(&mut self, index: usize, names: &crate::InstrumentNames) -> bool {
        self.staff_header(index)
            .and_then(|h| crate::instrument::with_names(&h, names))
            .and_then(|h| self.replace_staff_header(index, &h))
            .is_some()
    }

    /// A tablature staff's open-string pitches (MIDI, lowest string first;
    /// `[40, 45, 50, 55, 59, 64]` for a guitar), read from the head of its
    /// `TUNE` chunk; empty for other staves. `None` if the staff or its
    /// `TUNE` chunk wasn't found.
    pub fn instrument_strings(&self, index: usize) -> Option<Vec<u8>> {
        let staf_pos = self.instrument_segment_index(index)?;
        self.strings_of_tune(self.tag_pos_from(staf_pos, *b"TUNE")?)
    }

    /// The instrument (staff) voice `index` belongs to, as an index for the
    /// `instrument_*` methods. Read from the end of its `VOIC` chunk: two
    /// staff indices within the piece (own staff, lowest reachable staff)
    /// and four zero bytes. `None` if the voice wasn't found or its chunk is
    /// shaped otherwise.
    pub fn voice_instrument(&self, index: usize) -> Option<usize> {
        Some(self.voice_staves(index)?.0)
    }

    /// Voice `index`'s stem direction (see [`VoiceStems`]), as stored in
    /// its `VCBA` table. `None` if the voice or table isn't found or the
    /// byte is unknown.
    pub fn voice_stems(&self, index: usize) -> Option<VoiceStems> {
        let events = self.voice_events(index)?;
        VoiceStems::from_byte(*events.trailer.get(2)?)
    }

    /// Set voice `index`'s stem direction (see [`VoiceStems`]) in every
    /// `VCBA` record and the trailer. `false` if the voice wasn't found or
    /// its `VCBA` table isn't shaped as expected.
    pub fn set_voice_stems(&mut self, index: usize, stems: VoiceStems) -> bool {
        let Some(mut events) = self.voice_events(index) else {
            return false;
        };
        for r in &mut events.records {
            r.stems = stems.to_byte();
        }
        let Some(b) = events.trailer.get_mut(2) else {
            return false;
        };
        *b = stems.to_byte();
        self.replace_voice_chunk(index, *b"VCBA", crate::vcba::encode(&events))
    }

    /// Voice `index`'s `VOIC` body's segment range.
    pub(super) fn voic_body_range(&self, index: usize) -> Option<(usize, usize)> {
        let pos = self.voice_tag_positions().nth(index)?;
        let end = self
            .any_tag_pos_from(pos + 1)
            .unwrap_or(self.segments.len());
        Some((pos + 1, end))
    }

    /// Set voice `index`'s two staff indices (within its piece; see
    /// [`PriDocument::voice_staves`]).
    pub(super) fn set_voice_staff_indices(
        &mut self,
        index: usize,
        home: u32,
        lowest: u32,
    ) -> Option<()> {
        let (start, end) = self.voic_body_range(index)?;
        let mut body = self.raw_range(start, end);
        let at = body.len().checked_sub(VOICE_STAVES_FROM_END)?;
        body[at..at + 4].copy_from_slice(&home.to_le_bytes());
        body[at + 4..at + 8].copy_from_slice(&lowest.to_le_bytes());
        self.segments.splice(start..end, parse_segments(&body));
        Some(())
    }

    /// Add a staff after instrument `after`: a copy of it (clef,
    /// transposition, sound, names; no group name) with one empty voice to
    /// fill with [`PriDocument::write_voice`]. Returns the new instrument's
    /// index; later instruments and voices shift up by one. It gets a free
    /// MIDI channel if there is one, and a staff group it lands inside grows
    /// to include it. Only for single-piece documents not yet laid out in
    /// systems (as the templates are). Errors, changing nothing, if the
    /// staff isn't found or the document isn't shaped as expected.
    pub fn add_staff(&mut self, after: usize) -> crate::Result<usize> {
        self.single_piece()?;
        let bad = |what: &str| crate::PriError::InvalidScore(format!("add_staff: {what}"));
        let count = self.instrument_count();
        if after >= count {
            return Err(bad("no such staff"));
        }
        let new = after + 1;
        // Everything is checked and gathered first.
        let staff_voices: Vec<usize> = (0..self.voice_count())
            .filter(|&v| self.voice_instrument(v) == Some(after))
            .collect();
        let (&first_voice, &last_voice) = staff_voices
            .first()
            .zip(staff_voices.last())
            .ok_or_else(|| bad("the staff has no voice"))?;
        let (vs, ve) = self
            .voice_group_range(first_voice)
            .ok_or_else(|| bad("voice"))?;
        let mut source = serialize_segments(&self.segments[vs..ve]);
        // The first voice's chunks end with the next staff's voice count
        // if the next voice is another staff's.
        let next_is_other_staff = first_voice + 1 < self.voice_count()
            && self.voice_instrument(first_voice + 1) != Some(after);
        if next_is_other_staff {
            source.truncate(source.len() - 4);
        }
        let used: Vec<u8> = (0..count)
            .filter_map(|i| self.instrument_midi(i).map(|m| m.channel))
            .collect();
        let channel = (0..16u8).find(|c| *c != 9 && !used.contains(c));
        let vobj = self
            .score_vobj_range()
            .ok_or_else(|| bad("no score VOBJ"))?;
        let vobj_body = self.raw_range(vobj.0, vobj.1);
        let staff_count = vobj_body
            .get(vobj_body.len().checked_sub(4).ok_or_else(|| bad("VOBJ"))?..)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .ok_or_else(|| bad("VOBJ"))?;
        if staff_count as usize != count {
            return Err(bad("the score VOBJ's staff count doesn't match"));
        }
        if crate::measures::vobj_staff_groups(&vobj_body, count).is_none() {
            return Err(bad("the staff groups don't read as expected"));
        }
        let vfrm = self.chunk_ranges(*b"VFRM");
        let &(fs, fe) = vfrm.first().ok_or_else(|| bad("no VFRM"))?;
        let mut vfrm_body = self.raw_range(fs, fe);
        let listed = u32_at_bytes(&vfrm_body, VFRM_STAVES).ok_or_else(|| bad("VFRM"))? as usize;
        if listed != count {
            return Err(bad(
                "VFRM isn't a template's single system (the document is laid out in systems)",
            ));
        }
        if (0..self.voice_count()).any(|v| self.voice_staves(v).is_none()) {
            return Err(bad("a voice's staff indices"));
        }

        // VFRM: one more staff, as far below the last as the last is below
        // the one before (or PriMus's usual 2100).
        let offset_at = |k: usize| VFRM_STAVES + 4 + 4 * k;
        let last_offset = u32_at_bytes(&vfrm_body, offset_at(count - 1)).unwrap_or(0);
        let step = if count >= 2 {
            last_offset.saturating_sub(u32_at_bytes(&vfrm_body, offset_at(count - 2)).unwrap_or(0))
        } else {
            VFRM_STAFF_STEP
        };
        let step = if step == 0 { VFRM_STAFF_STEP } else { step };
        vfrm_body[VFRM_STAVES..VFRM_STAVES + 4]
            .copy_from_slice(&((count + 1) as u32).to_le_bytes());
        let at = offset_at(count);
        vfrm_body.splice(at..at, (last_offset + step).to_le_bytes());
        self.segments.splice(fs..fe, parse_segments(&vfrm_body));

        // Voices: the later voices' staff indices move up; the new voice
        // goes after the staff's voices, with its staff's voice count (1)
        // before it.
        for v in (0..self.voice_count()).rev() {
            let Some((home, lowest)) = self.voice_staves(v) else {
                return Err(bad("a voice's staff indices"));
            };
            let bump = |i: usize| (if i >= new { i + 1 } else { i }) as u32;
            if home >= new || lowest >= new {
                self.set_voice_staff_indices(v, bump(home), bump(lowest))
                    .ok_or_else(|| bad("voice"))?;
            }
        }
        let (ls, le) = self
            .voice_group_range(last_voice)
            .ok_or_else(|| bad("voice"))?;
        let mut group = serialize_segments(&self.segments[ls..le]);
        let followed = matches!(self.segments.get(le), Some(Segment::Tag(t)) if *t == *b"VOIC");
        let tail = if followed {
            group.split_off(group.len() - 4)
        } else {
            Vec::new()
        };
        group.extend_from_slice(&1u32.to_le_bytes());
        group.extend_from_slice(&source);
        group.extend_from_slice(&tail);
        self.segments.splice(ls..le, parse_segments(&group));
        self.layout = build_layout(&self.segments);
        let new_voice = last_voice + 1;
        self.set_voice_staff_indices(new_voice, new as u32, new as u32)
            .ok_or_else(|| bad("new voice"))?;
        self.set_voice_stems(new_voice, VoiceStems::Auto);

        // The staff's chunks: STAF to the next STAF (or the first voice).
        // The last staff's end with the first voice's staff count, which
        // moves to the copy if that is now the last.
        let staf = self.layout.instruments[after];
        let staff_end = (staf + 1..self.segments.len())
            .find(|&i| matches!(&self.segments[i], Segment::Tag(t) if *t == tag::STAF || *t == *b"VOIC"))
            .ok_or_else(|| bad("staff chunks"))?;
        let mut chunks = serialize_segments(&self.segments[staf..staff_end]);
        let copy = if after + 1 == count {
            let prefix = chunks.split_off(chunks.len() - 4);
            let mut c = chunks.clone();
            c.extend_from_slice(&prefix);
            c
        } else {
            chunks.clone()
        };
        chunks.extend_from_slice(&copy);
        self.segments
            .splice(staf..staff_end, parse_segments(&chunks));
        self.layout = build_layout(&self.segments);
        if let Some(mut names) = self.instrument_names(new) {
            names.group_long.clear();
            names.group_short.clear();
            self.set_instrument_names(new, &names);
        }
        if let (Some(c), Some(mut m)) = (channel, self.instrument_midi(new)) {
            m.channel = c;
            self.set_instrument_midi(new, m);
        }

        // The score's staff count, and its staff groups.
        let (vs0, ve0) = self
            .score_vobj_range()
            .ok_or_else(|| bad("no score VOBJ"))?;
        let mut body =
            crate::measures::with_staff_inserted(&self.raw_range(vs0, ve0), count, after)
                .ok_or_else(|| bad("staff groups"))?;
        let n = body.len();
        body[n - 4..].copy_from_slice(&(staff_count + 1).to_le_bytes());
        self.segments.splice(vs0..ve0, parse_segments(&body));
        self.layout = build_layout(&self.segments);
        Ok(new)
    }

    /// Add a voice to instrument `index`'s staff, after its voices: a copy
    /// of its last voice, to fill with [`PriDocument::write_voice`]; returns
    /// the voice's index. With two voices the first gets stems up and the
    /// new one down (as PriMus does); further voices get stems down too.
    /// The staff's stored voice count goes up by one. Errors, changing
    /// nothing, if the staff or its voices aren't found or the stored voice
    /// count doesn't match (rare in real files).
    pub fn add_voice(&mut self, index: usize) -> crate::Result<usize> {
        let not_found = || crate::PriError::InvalidScore(format!("no voice on staff {index}"));
        let voices: Vec<usize> = (0..self.voice_count())
            .filter(|&v| self.voice_instrument(v) == Some(index))
            .collect();
        let (&first, &last) = (
            voices.first().ok_or_else(not_found)?,
            voices.last().unwrap(),
        );
        // A staff's first voice is preceded by a `u32`, the staff's voice
        // count — the last four bytes of the chunk before it (a `TUNE`, or
        // the previous staff's last `TIES`); its other voices by nothing.
        // Checked before anything changes.
        let first_pos = self
            .voice_tag_positions()
            .nth(first)
            .ok_or_else(not_found)?;
        let chunk = (0..first_pos)
            .rev()
            .find(|&i| matches!(self.segments[i], Segment::Tag(_)))
            .ok_or_else(not_found)?;
        let mut before = serialize_segments(&self.segments[chunk + 1..first_pos]);
        let n = before.len();
        let count = before
            .get(n.checked_sub(4).ok_or_else(not_found)?..)
            .and_then(|w| w.try_into().ok())
            .map(u32::from_le_bytes)
            .ok_or_else(not_found)?;
        if count as usize != voices.len() {
            return Err(crate::PriError::InvalidScore(format!(
                "staff {index}: stored voice count {count}, but {} voices",
                voices.len()
            )));
        }
        // The copy goes after the staff's last voice, whose chunks end with
        // the next staff's count if another staff's voice follows: that
        // count moves to the copy's end.
        let (start, end) = self.voice_group_range(last).ok_or_else(not_found)?;
        let followed = matches!(self.segments.get(end), Some(Segment::Tag(t)) if *t == *b"VOIC");
        let mut group = serialize_segments(&self.segments[start..end]);
        let copy = group.clone();
        if followed {
            group.truncate(group.len() - 4);
        }
        group.extend_from_slice(&copy);
        self.segments.splice(start..end, parse_segments(&group));
        // Then the staff's count, which comes earlier in the stream.
        before[n - 4..].copy_from_slice(&(count + 1).to_le_bytes());
        self.segments
            .splice(chunk + 1..first_pos, parse_segments(&before));
        self.layout = build_layout(&self.segments);
        let new = last + 1;
        if voices.len() == 1 {
            self.set_voice_stems(last, VoiceStems::Up);
        }
        self.set_voice_stems(new, VoiceStems::Down);
        Ok(new)
    }

    /// [`PriDocument::voice_instrument`] and the lowest instrument the
    /// voice may reach, as instrument indices.
    pub fn voice_staves(&self, index: usize) -> Option<(usize, usize)> {
        let voic_pos = self.voice_tag_positions().nth(index)?;
        // The piece's staves: the run of `STAF`s last before its voices
        // (a `STAF` after voices starts the next piece).
        let (mut base, mut count, mut in_voices) = (0usize, 0usize, false);
        for seg in &self.segments[..voic_pos] {
            match seg {
                Segment::Tag(t) if *t == tag::STAF => {
                    if in_voices {
                        base += count;
                        count = 0;
                        in_voices = false;
                    }
                    count += 1;
                }
                Segment::Tag(t) if *t == *b"VOIC" => in_voices = true,
                _ => {}
            }
        }
        let end = self
            .any_tag_pos_from(voic_pos + 1)
            .unwrap_or(self.segments.len());
        let body = self.raw_range(voic_pos + 1, end);
        let at = body.len().checked_sub(VOICE_STAVES_FROM_END)?;
        let u =
            |at: usize| Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?) as usize);
        let (home, lowest) = (u(at)?, u(at + 4)?);
        (home < count && lowest < count && body[at + 8..] == [0; 4])
            .then_some((base + home, base + lowest))
    }

    /// The strings of the staff voice `index` is on.
    pub(super) fn voice_strings(&self, index: usize) -> Option<Vec<u8>> {
        self.instrument_strings(self.voice_instrument(index)?)
    }

    /// The string tuning at the start of the `TUNE` table at segment
    /// `tune_pos`.
    pub(super) fn strings_of_tune(&self, tune_pos: usize) -> Option<Vec<u8>> {
        let end = self
            .any_tag_pos_from(tune_pos + 1)
            .unwrap_or(self.segments.len());
        let body = self.raw_range(tune_pos + 1, end);
        let n = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
        Some(body.get(4..4 + n)?.to_vec())
    }
}
