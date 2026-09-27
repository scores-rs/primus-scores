//! Read and write PriMus `.pri` score files.
//!
//! `.pri` is the native, undocumented file format of the PriMus music
//! notation program. This crate reads everything in it — header texts,
//! staves, measures, notes, rests and everything attached to them — and
//! writes new scores from a template. The format was reverse-engineered
//! from real files and confirmed field by field in a real PriMus install
//! (PriMus Free under Wine), by rendering files with chosen values.
//!
//! # Reading
//!
//! ```no_run
//! use primus_scores::PriFile;
//!
//! let file = PriFile::open("song.pri")?;
//! let doc = &file.document;
//! println!("{:?}", doc.title());
//! for voice in 0..doc.voice_count() {
//!     for note in doc.voice_notes(voice).unwrap_or_default() {
//!         println!("measure {:?}: MIDI pitch {}", note.measure, note.pitch);
//!     }
//! }
//! # Ok::<(), primus_scores::PriError>(())
//! ```
//!
//! Reading and writing back an unchanged document reproduces its inner
//! stream byte for byte (the ZIP container around it is recompressed).
//!
//! # Writing
//!
//! A new score starts from a template file — one of PriMus's own, for its
//! fonts, page layout and staves: give it measures, then each voice its
//! elements (see [`writer`]).
//!
//! ```no_run
//! use primus_scores::PriFile;
//! use primus_scores::measures::{MeasureSpec, TimeSignature};
//! use primus_scores::writer::{Element, Measure, Note, Value};
//!
//! let mut file = PriFile::open("Singstimme.pri")?;
//! let doc = &mut file.document;
//! doc.set_measures(&[MeasureSpec::new(TimeSignature::new(4, 4), 0)], 4)?;
//! // Staff steps count diatonically, middle C is 35.
//! let notes = [35, 37, 39, 40].map(|step| Element::Note(Note::new(step, 0, Value::QUARTER)));
//! doc.write_voice(0, &[Measure { ticks: 3840, elements: notes.to_vec() }])?;
//! doc.set_title("Scale");
//! file.save("scale.pri")?;
//! # Ok::<(), primus_scores::PriError>(())
//! ```
//!
//! # Organization
//!
//! [`PriFile`] is the file (the ZIP container), [`PriDocument`] the score
//! inside it; its methods read and write everything, by topic: the
//! header, staves, measures, the voices' content, and writing voices.
//! The modules hold the types those methods take and return, and describe
//! the parts of the format they come from:
//!
//! - [`notes`] — the element list (`ELST`): notes, rests, chords, grace
//!   notes, and what is attached to them (symbols, lyrics, chord symbols,
//!   texts, graphics, tremolos, display options, tablature positions).
//! - [`span`] — marks between notes (`SPAN`): slurs, ottavas, hairpins,
//!   horizontal lines, pedal brackets, lines from note to note.
//! - [`tuplet`] — how each tuplet is drawn (`TUPL`).
//! - [`measures`] — the measure tables (`VOBJ`, `TUNE`): time and key
//!   signatures, barlines, repeats, measure texts, tempo, staff groups,
//!   header texts.
//! - [`instrument`] — staff settings (`STAF`): names, MIDI, transposition.
//! - [`writer`] — the elements and marks a new score is written from.
//!
//! # Conventions
//!
//! - Time: 960 ticks per quarter note.
//! - Pitch: MIDI note numbers; the writer spells notes as staff steps
//!   (7 per octave, middle C = 35) plus an alteration in semitones.
//! - Heights of lines, glissandi, slur curves and brackets: from the
//!   staff's bottom line, 88 units per staff step, negative upwards.
//! - Notes are referred to across chunks by their identity
//!   ([`DecodedNote::identity`]).

mod beam;
mod clef;
mod container;
#[cfg(test)]
mod corpus_tests;
mod document;
mod error;
pub mod instrument;
mod layout;
mod markers;
pub mod measures;
pub mod notes;
mod pstring;
mod segment;
pub mod span;
mod tag;
mod ties;
pub mod tuplet;
mod vcba;
pub mod writer;

pub use beam::FanBeam;
pub use clef::{Clef, ClefChange};
pub use container::PriFile;
pub use document::{PriDocument, ResolvedBeam, ResolvedTie, VoiceStems};
pub use error::{PriError, Result};
pub use instrument::{InstrumentNames, MidiSettings, Transposition};
pub use notes::{
    Accidental, AccidentalStyle, Arpeggio, BeamMark, Bend, BendShape, ChordDiagram, ChordSymbol,
    DecodedNote, DecodedRest, GraceNote, LyricConnector, LyricLine, NoteDisplay, NoteGraphic,
    NoteHead, NoteSymbol, NoteText, TabPosition, Tremolo,
};
pub use span::{HairpinDirection, RawSpanEntry, SpanEntry, SpanRecord};
pub use ties::TieTone;
pub use tuplet::{NoteValue, TupletRecord};
