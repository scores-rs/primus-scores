use crate::clef::Clef;
use crate::layout::{Layout, build_layout};
use crate::pstring::PString;
use crate::segment::{Segment, parse_segments, serialize_segments};
use crate::tag;
use crate::vcba::VoiceEvents;

/// How PriMus draws a voice's stems: by pitch ([`VoiceStems::Auto`], a
/// staff's only voice), all up (usually the first of two voices on a
/// staff) or all down (the second). Stored as byte 2 of each of the
/// voice's `VCBA` records: `2`, `0`, `1`. Two-voice staves are mostly
/// up/down, some auto/auto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceStems {
    /// Stem direction by pitch.
    Auto,
    /// All stems up.
    Up,
    /// All stems down.
    Down,
}

impl VoiceStems {
    fn from_byte(b: u8) -> Option<VoiceStems> {
        match b {
            0 => Some(VoiceStems::Up),
            1 => Some(VoiceStems::Down),
            2 => Some(VoiceStems::Auto),
            _ => None,
        }
    }

    fn to_byte(self) -> u8 {
        match self {
            VoiceStems::Up => 0,
            VoiceStems::Down => 1,
            VoiceStems::Auto => 2,
        }
    }
}

/// A `STAF` header's first byte: the staff's kind: `0` normal, `1` a drum
/// staff without a drum map (e.g. a one-line kit staff), `2` a drum staff
/// with one, `3` tablature.
const STAFF_KIND: usize = 0;
const STAFF_KIND_DRUMS: u8 = 2;
const STAFF_KIND_TABLATURE: u8 = 3;
/// A staff header's line count (`u32`).
const STAFF_LINES: usize = 10;
/// The line spacing of PriMus's own tablature staff (ordinary staves:
/// `1.0`).
const TAB_LINE_SPACING: f64 = 1.3;
/// Most strings a tablature staff is given.
const MAX_TAB_STRINGS: usize = 10;

/// Where a `VFRM` body holds its staff count (the staves' vertical offsets
/// follow it), and PriMus's usual distance between two staves' offsets.
const VFRM_STAVES: usize = 24;
const VFRM_STAFF_STEP: u32 = 2100;

fn u32_at_bytes(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Where a `VOIC` body's two staff indices start, counted from its end.
const VOICE_STAVES_FROM_END: usize = 12;

/// One tie from [`PriDocument::voice_ties`]: its start and end as note
/// indices into [`PriDocument::voice_notes`] (`None` where a note didn't
/// resolve). A tie PriMus stores as two halves is one `ResolvedTie`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedTie {
    pub start_note: Option<usize>,
    pub end_note: Option<usize>,
    /// One entry per tied chord tone (see [`crate::TieTone`]).
    pub tones: Vec<crate::ties::TieTone>,
}

/// One beam from [`PriDocument::voice_beams`]: the first and last element
/// under it, as indices into [`PriDocument::voice_notes`] or, for an end
/// that is a rest, [`PriDocument::voice_rests`] (both `None` where it
/// didn't resolve).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedBeam {
    pub start_note: Option<usize>,
    pub end_note: Option<usize>,
    /// Where an end isn't a note but a rest (beams can start or end on
    /// one): its index into [`PriDocument::voice_rests`].
    pub start_rest: Option<usize>,
    pub end_rest: Option<usize>,
    /// The beam's start and end heights when placed by hand (y grows
    /// downward; reference point and unit not confirmed).
    pub heights: Option<(i32, i32)>,
    /// A fanned ("feathered") beam's direction (paid editions).
    pub fan: Option<crate::FanBeam>,
}

/// New identities are this far apart (real ones are 8-byte aligned).
const IDENTITY_SPACING: u32 = 0x100;
/// How far before its main note each grace note starts, in ticks.
const GRACE_NOTE_TICKS: u32 = 120;

/// One piece of a document (see [`PriDocument::piece_count`]): its score
/// `VOBJ` chunk's segment range, its instruments, and each staff's `TUNE`
/// chunk's segment range.
struct Piece {
    vobj: Option<(usize, usize)>,
    instruments: std::ops::Range<usize>,
    tunes: Vec<(usize, usize)>,
    /// Whether a `VOBJ` after its staves (the next piece's) was seen.
    closed: bool,
}

/// A parsed `.pri` score body (the stream inside the ZIP container; see
/// [`crate::PriFile`]).
///
/// The stream is kept as a lossless token list: [`PriDocument::to_bytes`]
/// reproduces an unedited file byte for byte, and edits replace only the
/// chunks they touch. Indices are 0-based throughout; ticks are 960 per
/// quarter note. Methods by topic:
///
/// - **Header**: [`title`](PriDocument::title), header texts (title,
///   subtitle, composer, lyricist, copyright:
///   [`header_texts`](PriDocument::header_texts)), fonts and paragraph
///   styles ([`font_names`](PriDocument::font_names),
///   [`style_count`](PriDocument::style_count), `style_*`).
/// - **Staves**: instrument names, clef and clef changes, MIDI,
///   transposition, tablature strings, drum staves (`instrument_*`,
///   `set_instrument_*`); [`add_staff`](PriDocument::add_staff),
///   [`add_voice`](PriDocument::add_voice); which staff a voice is on
///   ([`voice_instrument`](PriDocument::voice_instrument)) and its stems
///   ([`voice_stems`](PriDocument::voice_stems)).
/// - **Measures**: measure count and lengths
///   ([`measure_count`](PriDocument::measure_count),
///   [`measure_ticks`](PriDocument::measure_ticks)), the measure tables
///   ([`piece_measure_table`](PriDocument::piece_measure_table)): time and
///   key signatures, barlines, repeat endings, rehearsal marks, measure
///   texts; tempo and tempo marks; staff groups; pieces; and
///   [`set_measures`](PriDocument::set_measures) with the other table
///   setters.
/// - **Voices**: notes and rests
///   ([`voice_notes`](PriDocument::voice_notes),
///   [`voice_rests`](PriDocument::voice_rests)) and everything attached:
///   lyrics, symbols, chord symbols, texts, graphics, grace notes,
///   tremolos, display options, tablature positions, ties, beams, tuplets
///   and `SPAN` marks (`voice_*`).
/// - **Writing**: [`write_voice`](PriDocument::write_voice) and
///   [`write_voice_with_spans`](PriDocument::write_voice_with_spans)
///   replace a voice's content (see [`crate::writer`]).
/// - **Inspection**: [`chunks`](PriDocument::chunks) lists the raw chunks.
///
/// Readers return `None` where a structure isn't found or doesn't decode;
/// writers return `false` or an error and change nothing on failure.
#[derive(Clone, Debug)]
pub struct PriDocument {
    segments: Vec<Segment>,
    layout: Layout,
}

mod header;
mod measures;
mod staves;
#[cfg(test)]
mod tests;
mod voices;
mod write;

impl PriDocument {
    /// Parse a score stream (the ZIP entry's bytes). Never fails: bytes
    /// that aren't understood are kept verbatim.
    pub fn from_bytes(data: &[u8]) -> Self {
        let segments = parse_segments(data);
        let layout = build_layout(&segments);
        PriDocument { segments, layout }
    }

    /// Serialize the score stream; byte-identical to the input if nothing
    /// was edited.
    pub fn to_bytes(&self) -> Vec<u8> {
        serialize_segments(&self.segments)
    }

    /// The document's chunks in file order: each tag (`VOBJ`, `STAF`,
    /// `ELST`, …) with its body — the bytes up to the next tag — for
    /// inspecting a file.
    pub fn chunks(&self) -> Vec<([u8; 4], Vec<u8>)> {
        (0..self.segments.len())
            .filter_map(|i| match &self.segments[i] {
                Segment::Tag(tag) => {
                    let end = self.any_tag_pos_from(i + 1).unwrap_or(self.segments.len());
                    Some((*tag, self.raw_range(i + 1, end)))
                }
                _ => None,
            })
            .collect()
    }

    pub(super) fn str_at(&self, idx: usize) -> String {
        match &self.segments[idx] {
            Segment::Str(s) => s.text().into_owned(),
            _ => unreachable!("layout index did not point at a Str segment"),
        }
    }

    /// Set the text of the string segment at `idx`. Most `VOBJ` and `TUNE`
    /// strings are followed by a second copy of their length and two bytes
    /// per character (as in a lyric line); when present it is kept in step
    /// (new length, first character's two bytes repeated), since PriMus
    /// opens an empty document instead of a file whose two lengths disagree.
    pub(super) fn set_text_at(&mut self, idx: usize, text: impl Into<String>) {
        let old_len = self.str_at(idx).chars().count();
        self.str_mut_at(idx).set(&text.into());
        let new_len = self.str_at(idx).chars().count();
        if let Some(Segment::Raw(next)) = self.segments.get_mut(idx + 1)
            && next.len() >= 4 + 2 * old_len
            && next[..4] == (old_len as u32).to_le_bytes()
        {
            let attr = if old_len > 0 {
                [next[4], next[5]]
            } else {
                [0, 0]
            };
            let mut rebuilt = (new_len as u32).to_le_bytes().to_vec();
            for _ in 0..new_len {
                rebuilt.extend_from_slice(&attr);
            }
            rebuilt.extend_from_slice(&next[4 + 2 * old_len..]);
            *next = rebuilt;
        }
    }

    pub(super) fn str_mut_at(&mut self, idx: usize) -> &mut PString {
        match &mut self.segments[idx] {
            Segment::Str(s) => s,
            _ => unreachable!("layout index did not point at a Str segment"),
        }
    }

    pub(super) fn voice_tag_positions(&self) -> impl Iterator<Item = usize> + '_ {
        self.segments
            .iter()
            .enumerate()
            .filter_map(|(i, s)| matches!(s, Segment::Tag(t) if *t == *b"VOIC").then_some(i))
    }

    /// The literal bytes `self.segments[start..end]` would serialize to
    /// (i.e. what that slice of the document looked like in the original
    /// file, or would look like now if it contains edited text) — a robust
    /// way to grab a byte range that may contain a mix of segment kinds.
    pub(super) fn raw_range(&self, start: usize, end: usize) -> Vec<u8> {
        serialize_segments(&self.segments[start..end])
    }

    pub(super) fn tag_pos_from(&self, from: usize, tag: [u8; 4]) -> Option<usize> {
        self.segments[from..]
            .iter()
            .position(|s| matches!(s, Segment::Tag(t) if *t == tag))
            .map(|p| p + from)
    }

    pub(super) fn any_tag_pos_from(&self, from: usize) -> Option<usize> {
        self.segments[from..]
            .iter()
            .position(|s| matches!(s, Segment::Tag(_)))
            .map(|p| p + from)
    }

    /// Segment range of voice `index`'s chunks: its `VOIC` tag up to the
    /// next voice's, or to the first tag that isn't a voice chunk.
    pub(super) fn voice_group_range(&self, index: usize) -> Option<(usize, usize)> {
        const VOICE_TAGS: [[u8; 4]; 7] = [
            *b"VOIC", *b"VCBA", *b"ELST", *b"SPAN", *b"TUPL", *b"BEAM", *b"TIES",
        ];
        let start = self.voice_tag_positions().nth(index)?;
        let end = (start + 1..self.segments.len())
            .find(|&i| match &self.segments[i] {
                Segment::Tag(t) => *t == *b"VOIC" || !VOICE_TAGS.contains(t),
                _ => false,
            })
            .unwrap_or(self.segments.len());
        Some((start, end))
    }

    /// Segment range `[start, end)` of voice `index`'s `tag` chunk body
    /// (after the tag, up to the next tag). `None` if the voice or the
    /// chunk isn't found; the search stops at the next `VOIC`, so a later
    /// voice's chunk is never taken for this one's.
    pub(super) fn voice_chunk_range(&self, index: usize, tag: [u8; 4]) -> Option<(usize, usize)> {
        let voic_pos = self.voice_tag_positions().nth(index)?;
        let next_voic_pos = self
            .voice_tag_positions()
            .nth(index + 1)
            .unwrap_or(self.segments.len());
        let tag_pos = self.tag_pos_from(voic_pos, tag)?;
        if tag_pos >= next_voic_pos {
            return None;
        }
        let next_tag_pos = self
            .any_tag_pos_from(tag_pos + 1)
            .unwrap_or(self.segments.len());
        Some((tag_pos + 1, next_tag_pos))
    }

    /// The raw body of voice `index`'s `tag` chunk (see
    /// [`PriDocument::voice_chunk_range`]).
    pub(crate) fn voice_chunk_raw(&self, index: usize, tag: [u8; 4]) -> Option<Vec<u8>> {
        let (start, end) = self.voice_chunk_range(index, tag)?;
        Some(self.raw_range(start, end))
    }

    /// Replace voice `index`'s `tag` chunk body with `bytes`, as one raw
    /// segment. The layout index is rebuilt afterwards, since the segment
    /// count may change.
    pub(super) fn replace_voice_chunk(
        &mut self,
        index: usize,
        tag: [u8; 4],
        bytes: Vec<u8>,
    ) -> bool {
        let Some((start, end)) = self.voice_chunk_range(index, tag) else {
            return false;
        };
        self.segments.splice(start..end, [Segment::Raw(bytes)]);
        self.layout = build_layout(&self.segments);
        true
    }

    /// Body range `[start, end)` of every chunk tagged `tag`, in order.
    pub(super) fn chunk_ranges(&self, tag: [u8; 4]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(pos) = self.tag_pos_from(from, tag) {
            let end = self
                .any_tag_pos_from(pos + 1)
                .unwrap_or(self.segments.len());
            out.push((pos + 1, end));
            from = pos + 1;
        }
        out
    }
}
