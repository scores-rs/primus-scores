//! The playback tempo and tempo marks (metronome marks).
//!
//! # Tempo
//!
//! A piece's score `VOBJ` holds its playback tempo as a `u32` of
//! microseconds per quarter note, right after two `u32`s `4` and `480`
//! (meaning unknown; the eight bytes occur once per piece, usually putting
//! the tempo at +251). PriMus's default is 500,000 (120 BPM); its mixer
//! shows the value as "Originaltempo". (Matched against PriMus's own MIDI
//! exports.)
//!
//! # Tempo marks
//!
//! A tempo change is a metronome mark: a text object above the score
//! (in the `VOBJ` record's object list) in paragraph style `19`
//! ("Metronomangabe"), reading `"\u{4} = 60"`: the note value as a
//! character whose code is its denominator (`4` a quarter, `2` a half,
//! `8` an eighth, `16` a sixteenth), one more when dotted (`5` a dotted
//! quarter, `3` a dotted half, `9` a dotted eighth), then `=` and the
//! number. PriMus plays on at that tempo from the mark's measure; the
//! piece's tempo field is unchanged. A mark in the first measure gives the
//! piece's stored tempo (with two there, the later one's). The note
//! glyph's per-character bytes differ from the other characters'.
//! Metronome marks are not among the [`MeasureText`]s.
//!
//! Read and written by [`crate::PriDocument::piece_tempo`],
//! [`crate::PriDocument::set_tempo`],
//! [`crate::PriDocument::piece_tempo_marks`] and
//! [`crate::PriDocument::set_tempo_marks`].

use super::*;

/// A piece's playback tempo, as PriMus stores it: microseconds per quarter
/// note (as in MIDI).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tempo {
    pub micros_per_quarter: u32,
}

impl Tempo {
    /// A tempo of `bpm` quarter notes per minute.
    pub fn from_bpm(bpm: f64) -> Option<Tempo> {
        let micros = (60_000_000.0 / bpm).round();
        (bpm > 0.0 && micros >= 1.0 && micros <= f64::from(u32::MAX)).then_some(Tempo {
            micros_per_quarter: micros as u32,
        })
    }

    /// Quarter notes per minute.
    pub fn bpm(self) -> f64 {
        60_000_000.0 / f64::from(self.micros_per_quarter.max(1))
    }
}

/// What precedes the tempo in a score `VOBJ`: two `u32`s, `4` and `480`
/// (meaning unknown).
pub(super) const TEMPO_LEAD: [u8; 8] = [4, 0, 0, 0, 0xe0, 1, 0, 0];

/// Where a score `VOBJ` body holds its tempo: after [`TEMPO_LEAD`], which
/// occurs exactly once there in every real piece.
pub(super) fn tempo_at(body: &[u8]) -> Option<usize> {
    let mut hits = (0..body.len().saturating_sub(TEMPO_LEAD.len() + 4))
        .filter(|&i| body[i..i + TEMPO_LEAD.len()] == TEMPO_LEAD);
    let at = hits.next()? + TEMPO_LEAD.len();
    hits.next().is_none().then_some(at)
}

/// A score `VOBJ` body's tempo.
pub(crate) fn vobj_tempo(body: &[u8]) -> Option<Tempo> {
    let micros_per_quarter = u32_at(body, tempo_at(body)?)?;
    (micros_per_quarter > 0).then_some(Tempo { micros_per_quarter })
}

/// A score `VOBJ` body with its tempo replaced.
pub(crate) fn with_vobj_tempo(body: &[u8], tempo: Tempo) -> Option<Vec<u8>> {
    let at = tempo_at(body)?;
    let mut out = body.to_vec();
    out[at..at + 4].copy_from_slice(&tempo.micros_per_quarter.max(1).to_le_bytes());
    Some(out)
}

/// The paragraph style of metronome marks ("Metronomangabe").
pub(super) const METRONOME_STYLE: u16 = 19;

/// A tempo change written as a metronome mark ("♩ = 60") above the score:
/// PriMus plays on at that tempo from the mark's measure. `x` and `y` are
/// placed as a [`MeasureText`]'s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoMark {
    pub measure: usize,
    /// The note value the number counts, as its denominator: `4` a
    /// quarter, `2` a half, `8` an eighth, `16` a sixteenth.
    pub beat: u8,
    /// Whether that note value is dotted.
    pub dotted: bool,
    /// Beats per minute, as written.
    pub per_minute: u32,
    pub x: i32,
    pub y: i32,
}

impl TempoMark {
    /// A mark "`beat` = `per_minute`" above the score at the start of
    /// `measure` (where PriMus puts one clicked there).
    pub fn new(measure: usize, beat: u8, dotted: bool, per_minute: u32) -> TempoMark {
        TempoMark {
            measure,
            beat,
            dotted,
            per_minute,
            x: 200,
            y: -1300,
        }
    }

    /// The mark's text as PriMus stores it ("\u{4} = 60"); `None` if the
    /// note value isn't one PriMus writes.
    fn text(self) -> Option<String> {
        if !matches!(self.beat, 1 | 2 | 4 | 8 | 16 | 32) || self.per_minute == 0 {
            return None;
        }
        let code = u32::from(self.beat) + u32::from(self.dotted);
        Some(format!("{} = {}", char::from_u32(code)?, self.per_minute))
    }

    /// The tempo it sets, in quarter notes.
    pub fn tempo(self) -> Option<Tempo> {
        let dot = if self.dotted { 1.5 } else { 1.0 };
        Tempo::from_bpm(f64::from(self.per_minute) * 4.0 / f64::from(self.beat) * dot)
    }
}

/// A metronome mark's text: the note glyph (its value's denominator as a
/// character code, plus one if dotted: `\u{4}` a quarter, `\u{5}` a
/// dotted quarter), `=`, the number, spaces anywhere — as `(beat,
/// dotted, number)`.
pub(super) fn parse_metronome(text: &str) -> Option<(u8, bool, u32)> {
    // Only spaces are padding: a dotted eighth's code is a tab.
    let mut chars = text.trim_matches(' ').chars();
    let code = chars.next()? as u32;
    let (beat, dotted) = match code {
        1 | 2 | 4 | 8 | 16 | 32 => (code, false),
        3 | 5 | 9 | 17 | 33 => (code - 1, true),
        _ => return None,
    };
    let rest = chars
        .as_str()
        .trim_matches(' ')
        .strip_prefix('=')?
        .trim_matches(' ');
    Some((beat as u8, dotted, rest.parse().ok().filter(|&n| n > 0)?))
}

/// The metronome marks above the score, from a `VOBJ` body: texts in the
/// "Metronomangabe" style whose text reads as one.
pub(crate) fn vobj_tempo_marks(body: &[u8]) -> Option<Vec<TempoMark>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    let mut marks = Vec::new();
    for (k, r) in records[..records.len() - 1].iter().enumerate() {
        for (e, kind, _) in measure_objects(body, r.objects, layout).unwrap_or_default() {
            if kind != OBJECT_TEXT || u16_at(body, e + TEXT_STYLE) != Some(METRONOME_STYLE) {
                continue;
            }
            let len = u32_at(body, e + TEXT_LEN)? as usize;
            let (text, _, _) = encoding_rs::WINDOWS_1252
                .decode(body.get(e + TEXT_LEN + 4..e + TEXT_LEN + 4 + len)?);
            let Some((beat, dotted, per_minute)) = parse_metronome(&text) else {
                continue;
            };
            let i = |o: usize| u32_at(body, e + o).map(|v| v as i32);
            marks.push(TempoMark {
                measure: k,
                beat,
                dotted,
                per_minute,
                x: i(TEXT_POSITION)?,
                y: i(TEXT_POSITION + 4)?,
            });
        }
    }
    Some(marks)
}

/// A `VOBJ` body with its metronome marks replaced by `marks` (other
/// texts and objects kept); `None` if the table isn't in the current
/// layout, a mark is past the end or can't be written.
pub(crate) fn with_vobj_tempo_marks(body: &[u8], marks: &[TempoMark]) -> Option<Vec<u8>> {
    let VobjTable {
        records, layout, ..
    } = vobj_records(body)?;
    if layout != Layout::Current || marks.iter().any(|m| m.measure >= records.len() - 1) {
        return None;
    }
    let texts: Vec<(usize, String, i32, i32)> = marks
        .iter()
        .map(|m| Some((m.measure, m.text()?, m.x, m.y)))
        .collect::<Option<_>>()?;
    let lists: Vec<(usize, Vec<TextEntry>)> = (0..records.len() - 1)
        .map(|k| {
            (
                records[k].objects,
                texts
                    .iter()
                    .filter(|t| t.0 == k)
                    .map(|t| (t.1.as_str(), t.2, t.3, TextClass::Metronome))
                    .collect(),
            )
        })
        .collect();
    replace_text_lists(body, &lists, TextClass::Metronome)
}
