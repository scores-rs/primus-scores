//! Writing new scores: filling the voices of a template document (its
//! fonts, page layout, instruments and staves) with music generated from
//! scratch.
//!
//! # Creating a score
//!
//! 1. Load a template (a PriMus-saved `.pri`, e.g. one of PriMus Free's
//!    templates) and optionally shape its staves:
//!    [`crate::PriDocument::add_staff`], [`crate::PriDocument::add_voice`],
//!    [`crate::PriDocument::set_instrument_clef`] /
//!    [`crate::PriDocument::set_instrument_clef_changes`],
//!    [`crate::PriDocument::set_instrument_tablature`],
//!    [`crate::PriDocument::set_instrument_percussion`],
//!    [`crate::PriDocument::set_staff_groups`].
//! 2. [`crate::PriDocument::set_measures`] gives it its measures: time and
//!    key signatures and barlines ([`crate::measures::MeasureSpec`]).
//! 3. [`crate::PriDocument::write_voice`] (or
//!    [`crate::PriDocument::write_voice_with_spans`], with [`Span`]s)
//!    replaces each voice's content with [`Measure`]s. Every voice needs
//!    exactly as many measures as the document, or PriMus refuses the file.
//! 4. The text and table setters fill in the rest:
//!    [`crate::PriDocument::set_title`],
//!    [`crate::PriDocument::set_header_texts`],
//!    [`crate::PriDocument::set_instrument_names`],
//!    [`crate::PriDocument::set_measure_texts`],
//!    [`crate::PriDocument::set_repeat_endings`],
//!    [`crate::PriDocument::set_rehearsal_marks`],
//!    [`crate::PriDocument::set_tempo_marks`], and after the voices
//!    [`crate::PriDocument::set_column_spaces`].
//!
//! # Elements and marks
//!
//! A [`Measure`] holds [`Element`]s:
//!
//! - [`Note`]: written pitch as staff step and alteration (or string and
//!   fret on a tablature staff, [`Note::tab`]), [`Value`] (longa to 64th,
//!   dots, tuplets via [`Value::tuplet`]), tie, lyrics, symbols, chord
//!   symbol, glissando, notehead, display options, tremolo, attached texts.
//!   Accidentals are derived from the key and earlier accidentals.
//! - [`Chord`]: several [`Tone`]s of one value, stored in ascending pitch.
//! - [`Element::Rest`] / [`Rest`]: a rest, optionally with a chord symbol
//!   or symbols (a fermata).
//! - [`Grace`]: a grace note or chord before the next note, taking no time
//!   (stored 120 ticks per grace note before its main note).
//! - [`Drums`]: General MIDI percussion keys struck together, on a drum
//!   staff.
//!
//! A measure shorter than its time signature is a pickup or shortened last
//! measure; an empty one is a whole-measure rest.
//!
//! A [`Span`] joins two elements: slurs (solid, dotted, dashed, custom
//! curve), crescendo/decrescendo hairpins, note-to-note lines, horizontal
//! continuation lines, ottavas (notes given as they sound) and pedal
//! brackets become `SPAN` entries; [`Span::tuplet`] sets a tuplet's
//! bracket and number in the `TUPL` chunk; [`Span::fan_beam`] fans a beam
//! in the `BEAM` chunk. PriMus lays out curves, wedges and beams itself.
//!
//! # Encoding
//!
//! Every `ELST` record is a copy of a canonical note or rest record saved
//! by PriMus Free, with the fields this crate understands filled in
//! (identity, element type, measure, duration, measure-relative start tick,
//! value and dots, and for a note its staff step, alteration, drawn
//! accidental and pitch) and lyrics, symbols and texts appended; the rest
//! is layout PriMus recomputes on load (it places noteheads from staff step
//! and clef). The voice's `VCBA` table is rebuilt from the measures (keeping
//! its stem byte), `TIES` from the tied notes, `SPAN`, `TUPL` and `BEAM`
//! from the spans; PriMus beams eighths and shorter by itself.

mod record;
mod span;
#[cfg(test)]
mod tests;

pub(crate) use record::*;
pub use span::*;

use crate::notes::{ChordSymbol, LyricLine, NoteSymbol, Tremolo};

/// One measure to write: its length in ticks (960 per quarter note; 3840
/// for a 4/4 measure) and its elements in order. An empty measure is
/// written the way PriMus stores a freshly created one — no records at
/// all, drawn as a whole-measure rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measure {
    pub ticks: u32,
    pub elements: Vec<Element>,
}

/// A note, chord or rest in a [`Measure`], or a grace note before one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Element {
    Note(Note),
    Chord(Chord),
    Rest(Value),
    /// A rest with more to it than its value (a chord symbol above it).
    RestWith(Rest),
    Grace(Grace),
    /// Drum sounds struck together, on a percussion staff.
    Drums(Drums),
}

/// Drum sounds struck together — General MIDI percussion keys (36 bass
/// drum, 38 snare, 42 closed hi-hat, 46 open hi-hat, 49 crash, …) — on a
/// percussion staff ([`crate::PriDocument::set_instrument_percussion`]).
/// Each sound is drawn on the staff position and with the notehead
/// PriMus's "GM-Standard" drum map gives its key (bass drum in the bottom
/// space, snare in the third, hi-hat above the top line).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drums {
    pub value: Value,
    pub sounds: Vec<u8>,
    /// Symbols attached (an accent: kind `2`).
    pub symbols: Vec<NoteSymbol>,
}

impl Drums {
    /// `sounds` (GM percussion keys) struck together, without symbols.
    pub fn new(value: Value, sounds: Vec<u8>) -> Drums {
        Drums {
            value,
            sounds,
            symbols: Vec::new(),
        }
    }
}

/// A rest with a chord symbol above it ("N.C." aside, a lead sheet's chord
/// changing on a rest) or symbols (a fermata) — see [`Element::RestWith`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rest {
    pub value: Value,
    pub chord_symbol: Option<ChordSymbol>,
    /// Symbols attached to the rest, as for a [`Note`] (a fermata: kind
    /// `53`).
    pub symbols: Vec<NoteSymbol>,
}

impl Rest {
    /// A plain rest of `value`.
    pub fn new(value: Value) -> Rest {
        Rest {
            value,
            chord_symbol: None,
            symbols: Vec::new(),
        }
    }

    /// The rest with `symbols` attached.
    pub fn with_symbols(mut self, symbols: Vec<NoteSymbol>) -> Rest {
        self.symbols = symbols;
        self
    }

    /// The rest with `chord` above it.
    pub fn with_chord_symbol(mut self, chord: ChordSymbol) -> Rest {
        self.chord_symbol = Some(chord);
        self
    }
}

impl Element {
    /// The element's written value.
    pub fn value(&self) -> Value {
        match self {
            Element::Note(n) => n.value,
            Element::Chord(c) => c.value,
            Element::Rest(v) => *v,
            Element::RestWith(r) => r.value,
            Element::Grace(g) => g.value,
            Element::Drums(d) => d.value,
        }
    }

    /// The texts attached to it.
    pub(crate) fn texts(&self) -> &[crate::notes::NoteText] {
        match self {
            Element::Note(n) => &n.texts,
            Element::Chord(c) => &c.texts,
            _ => &[],
        }
    }

    /// Whether any of its tones is given by string and fret.
    pub(crate) fn has_tab(&self) -> bool {
        match self {
            Element::Note(n) => n.tab.is_some(),
            Element::Chord(c) => c.tones.iter().any(|t| t.tab.is_some()),
            _ => false,
        }
    }

    /// This element with its tab tones spelled from their pitches on
    /// strings tuned `tuning` (lowest first); `None` if one's string
    /// isn't there or its pitch is out of range.
    pub(crate) fn with_tab_pitches(&self, tuning: &[u8]) -> Option<Element> {
        let spell = |t: crate::notes::TabPosition| -> Option<(u8, i8)> {
            let pitch = tuning.get(usize::from(t.string))?.checked_add(t.fret)?;
            let n = Note::from_midi(pitch, Value::QUARTER)?;
            Some((n.staff_step, n.alteration))
        };
        let mut e = self.clone();
        match &mut e {
            Element::Note(n) => {
                if let Some(t) = n.tab {
                    (n.staff_step, n.alteration) = spell(t)?;
                }
            }
            Element::Chord(c) => {
                for tone in &mut c.tones {
                    if let Some(t) = tone.tab {
                        (tone.staff_step, tone.alteration) = spell(t)?;
                    }
                }
            }
            _ => {}
        }
        Some(e)
    }

    /// The element's tones in ascending pitch order (none for a rest).
    pub(crate) fn tones(&self) -> Vec<Tone> {
        let mut tones = match self {
            Element::Note(n) => vec![Tone {
                staff_step: n.staff_step,
                alteration: n.alteration,
                tie_to_next: n.tie_to_next,
                notehead: n.notehead,
                bracketed_head: n.bracketed_head,
                tab: n.tab,
            }],
            Element::Chord(c) => c.tones.clone(),
            Element::Rest(_) | Element::RestWith(_) | Element::Drums(_) => vec![],
            Element::Grace(g) => g.tones.clone(),
        };
        tones.sort_by_key(|t| (t.midi_pitch(), t.staff_step));
        tones
    }

    /// How a note or chord is drawn.
    pub(crate) fn tremolo(&self) -> Option<Tremolo> {
        match self {
            Element::Note(n) => n.tremolo,
            Element::Chord(c) => c.tremolo,
            _ => None,
        }
    }

    pub(crate) fn display(&self) -> Option<crate::notes::NoteDisplay> {
        match self {
            Element::Note(n) => Some(n.display),
            Element::Chord(c) => Some(c.display),
            _ => None,
        }
    }

    /// The chord symbol above the element, if any.
    pub(crate) fn chord_symbol(&self) -> Option<&ChordSymbol> {
        match self {
            Element::Note(n) => n.chord_symbol.as_ref(),
            Element::Chord(c) => c.chord_symbol.as_ref(),
            Element::RestWith(r) => r.chord_symbol.as_ref(),
            _ => None,
        }
    }

    /// How many ticks of its measure the element takes (none for a grace
    /// note, half its value for one of an alternating tremolo's two notes).
    pub fn ticks(&self) -> Option<u32> {
        match self {
            Element::Grace(_) => Some(0),
            _ if self.tremolo().is_some_and(|t| t.alternating) => Some(self.value().ticks()? / 2),
            _ => self.value().ticks(),
        }
    }

    /// The element's lyric lines and symbols (none for a rest or grace
    /// note).
    pub(crate) fn extras(&self) -> (&[LyricLine], &[NoteSymbol]) {
        match self {
            Element::Note(n) => (&n.lyrics, &n.symbols),
            Element::Chord(c) => (&c.lyrics, &c.symbols),
            Element::RestWith(r) => (&[], &r.symbols),
            Element::Drums(d) => (&[], &d.symbols),
            Element::Rest(_) | Element::Grace(_) => (&[], &[]),
        }
    }
}

/// Several notes of one value struck together — see [`Note`] for how a
/// tone's pitch is given, and for its lyrics and symbols (a chord has one
/// set of each).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub value: Value,
    pub tones: Vec<Tone>,
    pub lyrics: Vec<LyricLine>,
    pub symbols: Vec<NoteSymbol>,
    pub chord_symbol: Option<ChordSymbol>,
    /// How it's drawn (stemless, cue size, as a cluster, …).
    pub display: crate::notes::NoteDisplay,
    /// A tremolo through its stem (see [`Note::with_tremolo`]).
    pub tremolo: Option<Tremolo>,
    /// Texts attached to it — see [`Note::with_texts`].
    pub texts: Vec<crate::notes::NoteText>,
}

impl Chord {
    /// A chord of `tones`, given as `(staff step, alteration)`.
    pub fn new(value: Value, tones: &[(u8, i8)]) -> Chord {
        let tones = tones
            .iter()
            .map(|&(staff_step, alteration)| Tone {
                staff_step,
                alteration,
                tie_to_next: false,
                notehead: crate::notes::NoteHead::Normal,
                bracketed_head: false,
                tab: None,
            })
            .collect();
        Chord {
            value,
            tones,
            lyrics: Vec::new(),
            symbols: Vec::new(),
            chord_symbol: None,
            display: crate::notes::NoteDisplay::default(),
            tremolo: None,
            texts: Vec::new(),
        }
    }

    /// This chord with `texts` attached (see [`Note::with_texts`]).
    pub fn with_texts(self, texts: Vec<crate::notes::NoteText>) -> Chord {
        Chord { texts, ..self }
    }

    /// A chord on a tablature staff, given as `(string, fret)` (see
    /// [`Note::tab`]).
    pub fn tab(value: Value, tones: &[(u8, u8)]) -> Chord {
        let mut chord = Chord::new(value, &vec![(0, 0); tones.len()]);
        for (tone, &(string, fret)) in chord.tones.iter_mut().zip(tones) {
            tone.tab = Some(crate::notes::TabPosition { string, fret });
        }
        chord
    }

    /// This chord with a tremolo (see [`Note::with_tremolo`]).
    pub fn with_tremolo(self, tremolo: Tremolo) -> Chord {
        Chord {
            tremolo: Some(tremolo),
            ..self
        }
    }

    /// This chord drawn as `display` says.
    pub fn with_display(self, display: crate::notes::NoteDisplay) -> Chord {
        Chord { display, ..self }
    }

    /// This chord with `lyrics`, one line per verse.
    pub fn with_lyrics(self, lyrics: Vec<LyricLine>) -> Chord {
        Chord { lyrics, ..self }
    }

    /// This chord with `symbols`.
    pub fn with_symbols(self, symbols: Vec<NoteSymbol>) -> Chord {
        Chord { symbols, ..self }
    }

    /// This chord with a chord symbol above it.
    pub fn with_chord_symbol(self, chord: ChordSymbol) -> Chord {
        Chord {
            chord_symbol: Some(chord),
            ..self
        }
    }
}

/// A grace note (or grace chord): drawn small before the element after
/// it, taking none of the measure's time. A measure's grace notes must be
/// followed by a note or chord in it (several in a row form a group).
/// `slashed` draws a slash through its stem and flag (an acciaccatura).
/// PriMus Free can't enter grace notes itself, but draws them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grace {
    pub value: Value,
    pub tones: Vec<Tone>,
    pub slashed: bool,
}

impl Grace {
    /// A grace note spelled `staff_step` + `alteration` (see [`Note`]).
    pub fn note(staff_step: u8, alteration: i8, value: Value) -> Grace {
        Grace::chord(value, &[(staff_step, alteration)])
    }

    /// A grace chord of `tones`, given as `(staff step, alteration)`.
    pub fn chord(value: Value, tones: &[(u8, i8)]) -> Grace {
        let tones = tones
            .iter()
            .map(|&(staff_step, alteration)| Tone {
                staff_step,
                alteration,
                tie_to_next: false,
                notehead: crate::notes::NoteHead::Normal,
                bracketed_head: false,
                tab: None,
            })
            .collect();
        Grace {
            value,
            tones,
            slashed: false,
        }
    }

    /// This grace note with a slash.
    pub fn slashed(self) -> Grace {
        Grace {
            slashed: true,
            ..self
        }
    }
}

/// One note of a [`Chord`]: its pitch as in [`Note`], and whether it's
/// tied to the same pitch in the next element (a note or a chord).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub staff_step: u8,
    pub alteration: i8,
    pub tie_to_next: bool,
    /// Its notehead's shape (a paid-edition setting PriMus Free draws).
    pub notehead: crate::notes::NoteHead,
    /// Its notehead drawn in parentheses.
    pub bracketed_head: bool,
    /// On a tablature staff: the string and fret it's played on, which
    /// give its pitch (the staff step and alteration are then ignored).
    pub tab: Option<crate::notes::TabPosition>,
}

impl Tone {
    /// The MIDI pitch this spells, if it's in range.
    pub fn midi_pitch(&self) -> Option<u8> {
        spelled_pitch(self.staff_step, self.alteration)
    }
}

/// A written note value: `code` `1` longa, `2` breve, `3` whole, `4`
/// half, `5` quarter, `6` eighth, `7` sixteenth, `8` thirty-second, `9`
/// sixty-fourth, with `dots` dots (0-2), and
/// for a note in a tuplet, `(in the time of, count)` — `(2, 3)` for a
/// triplet (three in the time of two), `(4, 5)` a quintuplet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub code: u8,
    pub dots: u8,
    pub tuplet: Option<(u8, u8)>,
}

impl Value {
    /// A longa (four whole notes; a paid-edition value).
    pub const LONGA: Value = Value {
        code: 1,
        dots: 0,
        tuplet: None,
    };
    /// A breve (two whole notes; a paid-edition value).
    pub const BREVE: Value = Value {
        code: 2,
        dots: 0,
        tuplet: None,
    };
    pub const WHOLE: Value = Value {
        code: 3,
        dots: 0,
        tuplet: None,
    };
    pub const HALF: Value = Value {
        code: 4,
        dots: 0,
        tuplet: None,
    };
    pub const QUARTER: Value = Value {
        code: 5,
        dots: 0,
        tuplet: None,
    };
    pub const EIGHTH: Value = Value {
        code: 6,
        dots: 0,
        tuplet: None,
    };
    pub const SIXTEENTH: Value = Value {
        code: 7,
        dots: 0,
        tuplet: None,
    };
    pub const THIRTY_SECOND: Value = Value {
        code: 8,
        dots: 0,
        tuplet: None,
    };
    pub const SIXTY_FOURTH: Value = Value {
        code: 9,
        dots: 0,
        tuplet: None,
    };

    /// This value with one more dot.
    pub fn dotted(self) -> Value {
        Value {
            dots: self.dots + 1,
            ..self
        }
    }

    /// This value as a triplet note (three in the time of two).
    pub fn triplet(self) -> Value {
        self.tuplet(2, 3)
    }

    /// This value as a tuplet note: `count` of them in the time of
    /// `in_time_of`.
    pub fn tuplet(self, in_time_of: u8, count: u8) -> Value {
        Value {
            tuplet: Some((in_time_of, count)),
            ..self
        }
    }

    /// Its length in ticks (a tuplet note's actual share), if `code` and
    /// `dots` are in range and a tuplet divides it evenly.
    pub fn ticks(self) -> Option<u32> {
        let plain = crate::notes::note_value_ticks(self.code, self.dots)?;
        match self.tuplet {
            None => Some(plain),
            Some((in_time_of, count)) => {
                let scaled = plain * u32::from(in_time_of);
                (count > 0 && in_time_of > 0 && scaled % u32::from(count) == 0)
                    .then(|| scaled / u32::from(count))
            }
        }
    }
}

/// A note in a [`Measure`]: its written pitch as a staff step (`7 ×
/// (octave + 1) + letter`, letters `C D E F G A B` = `0..=6`, so middle C
/// is `35`) and its effective alteration (`-1` flat, `+1` sharp: the pitch
/// it sounds — F♯ in G major is `+1` even though no sign is drawn), its
/// value, and whether it's tied to the next note (which must then have the
/// same pitch). The accidentals to draw are worked out when the voice is
/// written, the usual way: a sign wherever the alteration differs from
/// what the key signature, or an earlier accidental on the same staff
/// line in the measure, already gives — but not on a note tied over from
/// the one before.
///
/// `lyrics` are its text lines, one per verse (line `k` is verse `k + 1`;
/// give an earlier verse an empty line to skip it), and `symbols` the
/// symbols attached to it ([`NoteSymbol::new`] leaves their placement to
/// PriMus; list dynamics before articulations, or PriMus drops the
/// articulation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub staff_step: u8,
    pub alteration: i8,
    pub value: Value,
    pub tie_to_next: bool,
    pub lyrics: Vec<LyricLine>,
    pub symbols: Vec<NoteSymbol>,
    /// A chord symbol above the note ("Am7") — see [`ChordSymbol::parse`].
    pub chord_symbol: Option<ChordSymbol>,
    /// A glissando from it to the next note ([`crate::NoteGraphic::glissando`]).
    pub glissando: Option<crate::notes::NoteGraphic>,
    /// Its notehead's shape (a paid-edition setting PriMus Free draws).
    pub notehead: crate::notes::NoteHead,
    /// How it's drawn (stemless, cue size, …; `cluster` is for chords).
    pub display: crate::notes::NoteDisplay,
    /// Its notehead drawn in parentheses.
    pub bracketed_head: bool,
    /// A tremolo through its stem ([`Note::with_tremolo`]).
    pub tremolo: Option<Tremolo>,
    /// On a tablature staff: the string and fret it's played on ([`Note::tab`]).
    pub tab: Option<crate::notes::TabPosition>,
    /// Texts attached to it ("pizz.", "espressivo") — see [`Note::with_texts`].
    pub texts: Vec<crate::notes::NoteText>,
}

impl Note {
    /// A note spelled `staff_step` + `alteration`.
    pub fn new(staff_step: u8, alteration: i8, value: Value) -> Note {
        Note {
            staff_step,
            alteration,
            value,
            tie_to_next: false,
            lyrics: Vec::new(),
            symbols: Vec::new(),
            chord_symbol: None,
            glissando: None,
            notehead: crate::notes::NoteHead::Normal,
            display: crate::notes::NoteDisplay::default(),
            bracketed_head: false,
            tremolo: None,
            tab: None,
            texts: Vec::new(),
        }
    }

    /// This note with `texts` attached ([`crate::NoteText::above`],
    /// [`crate::NoteText::below`]): they move with it, unlike a measure's
    /// free texts ([`crate::measures::MeasureText`]).
    pub fn with_texts(self, texts: Vec<crate::notes::NoteText>) -> Note {
        Note { texts, ..self }
    }

    /// A note on a tablature staff (see
    /// [`crate::PriDocument::set_instrument_tablature`]): `fret` (`0`
    /// open) on `string` (`0` the lowest). Its pitch follows from the
    /// staff's tuning.
    pub fn tab(string: u8, fret: u8, value: Value) -> Note {
        Note {
            tab: Some(crate::notes::TabPosition { string, fret }),
            ..Note::new(0, 0, value)
        }
    }

    /// This note with a tremolo: `strokes` (1–5) through its stem, played
    /// as repeated notes that many beams finer (an eighth with one as
    /// sixteenths), or — [`Tremolo::alternating`] — alternating with the
    /// next note, which carries the same tremolo: two notes of the value
    /// drawn, sharing its time (two halves alternating over a half note's
    /// time, as PriMus stores them), in the same measure. Its
    /// [`Tremolo::tuplet`] is ignored: the note's own ([`Value::tuplet`])
    /// is written, as PriMus does. A paid-edition feature PriMus Free draws
    /// and plays.
    pub fn with_tremolo(self, tremolo: Tremolo) -> Note {
        Note {
            tremolo: Some(tremolo),
            ..self
        }
    }

    /// This note with its head in parentheses.
    pub fn bracketed(self) -> Note {
        Note {
            bracketed_head: true,
            ..self
        }
    }

    /// This note drawn as `display` says.
    pub fn with_display(self, display: crate::notes::NoteDisplay) -> Note {
        Note { display, ..self }
    }

    /// This note with a `notehead` shape.
    pub fn with_notehead(self, notehead: crate::notes::NoteHead) -> Note {
        Note { notehead, ..self }
    }

    /// This note, tied to the next one.
    pub fn tied(self) -> Note {
        Note {
            tie_to_next: true,
            ..self
        }
    }

    /// This note with `lyrics`, one line per verse.
    pub fn with_lyrics(self, lyrics: Vec<LyricLine>) -> Note {
        Note { lyrics, ..self }
    }

    /// This note with `symbols`.
    pub fn with_symbols(self, symbols: Vec<NoteSymbol>) -> Note {
        Note { symbols, ..self }
    }

    /// This note with a chord symbol above it.
    pub fn with_chord_symbol(self, chord: ChordSymbol) -> Note {
        Note {
            chord_symbol: Some(chord),
            ..self
        }
    }

    /// This note with a glissando to the next note — see
    /// [`crate::NoteGraphic::glissando`].
    pub fn with_glissando(self, glissando: crate::notes::NoteGraphic) -> Note {
        Note {
            glissando: Some(glissando),
            ..self
        }
    }

    /// A note from a MIDI pitch, spelled with sharps.
    pub fn from_midi(pitch: u8, value: Value) -> Option<Note> {
        const LETTER: [(u8, i8); 12] = [
            (0, 0),
            (0, 1),
            (1, 0),
            (1, 1),
            (2, 0),
            (3, 0),
            (3, 1),
            (4, 0),
            (4, 1),
            (5, 0),
            (5, 1),
            (6, 0),
        ];
        let (letter, alteration) = LETTER[usize::from(pitch % 12)];
        let staff_step = 7 * (pitch / 12) + letter;
        (staff_step >= 7 && pitch <= 127).then(|| Note::new(staff_step, alteration, value))
    }

    /// The MIDI pitch this spells, if it's in range.
    pub fn midi_pitch(&self) -> Option<u8> {
        spelled_pitch(self.staff_step, self.alteration)
    }
}
