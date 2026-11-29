//! Decoding of the `ELST` chunk: a voice's element list — its notes, chords
//! and rests, with everything attached to them.
//!
//! Each voice's `VCBA` chunk is followed by an `ELST` chunk: a `u32` count
//! of records (the voice's total; the `VCBA` table holds the per-measure
//! counts) and then the records back to back. A measure with nothing
//! entered has no records at all. The functions here take the payload
//! after the count; public access is through [`crate::PriDocument`]:
//! [`voice_notes`](crate::PriDocument::voice_notes),
//! [`voice_rests`](crate::PriDocument::voice_rests),
//! [`voice_note_symbols`](crate::PriDocument::voice_note_symbols),
//! [`voice_lyrics`](crate::PriDocument::voice_lyrics),
//! [`voice_verse_labels`](crate::PriDocument::voice_verse_labels),
//! [`voice_chord_symbols`](crate::PriDocument::voice_chord_symbols),
//! [`voice_note_texts`](crate::PriDocument::voice_note_texts),
//! [`voice_note_graphics`](crate::PriDocument::voice_note_graphics),
//! [`voice_tremolos`](crate::PriDocument::voice_tremolos),
//! [`voice_note_display`](crate::PriDocument::voice_note_display),
//! [`voice_grace_notes`](crate::PriDocument::voice_grace_notes),
//! [`voice_tablature`](crate::PriDocument::voice_tablature), and the
//! rest-side [`voice_rest_symbols`](crate::PriDocument::voice_rest_symbols),
//! [`voice_rest_lyrics`](crate::PriDocument::voice_rest_lyrics) and
//! [`voice_rest_chord_symbols`](crate::PriDocument::voice_rest_chord_symbols).
//! New records are written by [`crate::writer`].
//!
//! # Units
//!
//! - Time: 960 ticks per quarter note (240 per sixteenth). Start ticks count
//!   from the start of the record's measure.
//! - Staff step: `7 × (octave + 1) + letter`, letters `C D E F G A B` =
//!   `0..=6`, so `35` is C4 (middle C) and `40` is A4.
//! - Alteration: the sounding chromatic alteration, key signature already
//!   applied (`-1` flat, `1` sharp, ±2 double), so
//!   `pitch == natural(step) + alteration`.
//! - Pitch: the *written* MIDI pitch. For a transposing instrument it is
//!   what the part prints, not the concert pitch MIDI playback uses (a B♭
//!   clarinet's stored pitches are 2 semitones above its MIDI export's).
//! - Layout coordinates (accidental offsets, symbol placements, sideways
//!   shifts, stem lengths): about 25 units per screen pixel at PriMus's
//!   default zoom; a sharp sits 250 units before its notehead. Heights of
//!   graphics count from the staff's bottom line, 88 per staff step, up
//!   being negative.
//! - Text: Windows-1252, as everywhere in the format.
//!
//! # Records
//!
//! Every record — note or chord, rest, whole-measure rest — starts with a
//! 4-byte **identity** and has a **sentinel** 87 bytes after it: a
//! positive floating-point NaN, almost always `0x7FFFFFFF` (`0x7FFFFFxx`
//! and `0x7F8080D0` occur too). Records are found by their sentinels; the
//! identity is how other chunks refer to a record (`BEAM`, `TIES`, `SPAN`,
//! see [`crate::span::SpanRecord`]). Identities are session-local values,
//! distinct for practically every record, not musical data.
//!
//! Offsets from the identity (`id`), shared by all record kinds and both
//! note formats:
//!
//! | offset | meaning |
//! |---|---|
//! | 0 | identity (`u32`) |
//! | 4 | element type: `0` note, `1` rest, `2` whole-measure rest |
//! | 13 | note kind: `0` ordinary, `1` grace note ([`GraceNote`]), `2` cue size |
//! | 15 | measure index (`u16`, from 0; the byte after it is not part of it) |
//! | 19 | sideways shift (`i16`, [`NoteDisplay::x_shift`]) |
//! | 21-23 | colour, red/green/blue ([`NoteDisplay::color`]) |
//! | 41 | duration in ticks (`u32`); its second byte (42) is the duration in sixteenths minus one |
//! | 45 | start tick within the measure (`u32`) |
//! | 49 | value code: `1` longa, `2` breve, `3` whole, `4` half, `5` quarter, `6` eighth, `7` sixteenth, `8` 32nd, `9` 64th |
//! | 50 | dot count |
//! | 51, 52 | tuplet marker ([`DecodedNote::tuplet_marker`]) |
//! | 55, 56 | grace-note style (see [`GraceNote`]); 56 is also the beam side ([`NoteDisplay::beam_below`]) |
//! | 57 | flag word (`b2 fa b1 fa` set, `d2 ba d1 ba` clear): set on every grace note, turns its stem up |
//! | 65 | stem length change (`i16`, [`NoteDisplay::stem_length`]) |
//! | 67 | display flags (see [`NoteDisplay`]) |
//! | 83 | hand-made beaming mark ([`NoteDisplay::beam`]) |
//! | 87 | sentinel |
//! | 91 | annotation string: `u32` length, then text |
//!
//! Other bytes in this range are layout values PriMus recomputes, or not
//! decoded. Durations are the actual played length: a triplet eighth is 320
//! ticks, a quintuplet sixteenth 192, a sextuplet sixteenth 160. Longa and
//! breve are 15360 and 7680 ticks. A duration of a whole note or more
//! saturates the sixteenths byte.
//!
//! The annotation string is almost always empty. When populated it reads
//! like an import audit trail (`EditImportFile(61925,231)`) and pushes
//! everything after it later by its length. After it come the record's
//! **extras** — a text block (lyrics, see [`LyricLine`]) and a symbol list
//! ([`NoteSymbol`], [`ChordSymbol`], [`NoteText`], [`NoteGraphic`]) — each
//! reduced to a zero count byte when absent. Where the extras end (called
//! `q` in the code: `id + 95` in a record without annotation or extras)
//! the format-specific tail begins.
//!
//! # The two note formats
//!
//! A voice's note records are in one of two formats; [`DecodedNote::pitch_stored`]
//! tells which one a note came from.
//!
//! **Pitch-signature format** (most files): the tail stores each tone's MIDI
//! pitch. A one-tone record is 149 bytes without extras. From `q`:
//!
//! | offset from `q` | meaning |
//! |---|---|
//! | 14, 15, 16 | tone count, tone count again, first tone's flags |
//! | 17 | tone entries, 23 bytes each |
//! | 17 + 23 × tones | 14 closing bytes |
//!
//! Each 23-byte tone entry:
//!
//! | offset | meaning |
//! |---|---|
//! | 0 | staff position ([`DecodedNote::staff_position`]) |
//! | 1 | staff step |
//! | 2 | alteration (`i8`) |
//! | 3 | displayed accidental ([`Accidental`]) |
//! | 4 | accidental style flags ([`AccidentalStyle`]) |
//! | 5 | notehead ([`NoteHead`]) |
//! | 9 | accidental's horizontal offset from the notehead (`i16`) |
//! | 17, 18 | `FF FF` signature lead (on a tablature staff: string and fret, see [`TabPosition`]) |
//! | 19 | `0` or `1` (`01` on about a third of tones, meaning unknown; `0xCC` in one tutorial's Boomwhacker example) |
//! | 20 | velocity (usually `0x64` = 100) |
//! | 21 | MIDI pitch (`0xFF` for a percussion event, see below) |
//! | 22 | the next tone's flags byte (after the last tone: a closing byte) |
//!
//! Tones are stored in ascending pitch order, however they were entered. So
//! a chord of `n` tones is `126 + 23n` bytes (149, 172, 195, ...). The byte
//! two after a tone's pitch is the next tone's staff position — or, after
//! the last tone, `1` when the note is tied to the next one
//! ([`DecodedNote::tied_to_next`]). Some captures show chord tones 19
//! rather than 23 bytes apart, so the scan looks for the next tone within
//! 40 bytes instead of assuming a spacing.
//!
//! **Staff-step format** (many of PriMus's bundled examples): no MIDI pitch
//! at all; tones are spelled by staff step and alteration. After `q` come a
//! run of zeros (usually 11 bytes), the tone count twice, the first tone's
//! flags, one 20-byte entry per tone (the same first six fields as above:
//! staff position, step, alteration, accidental, accidental style,
//! notehead) and a 14-byte trailer, so a one-tone record is 143 bytes. A
//! chord is one record; its tones' order matches the chord-tone indices in
//! [`crate::TieTone`]. When a record carries an insert this crate can't
//! size, its tone-count triple is found from the record's end instead: it
//! always sits `17 + 20 × tones` bytes before the next record.
//!
//! A tone's flags byte (the third of the tone-count triple for the first
//! tone, the byte before each further entry for the others), in both
//! formats: `0x04` a tie starts here and `0x08` one ends here (confirmed
//! against `TIES` for the staff-step format; in the pitch-signature format
//! this byte also changes when a tie is added), `0x10` the tone is spanned by an arpeggio line
//! that doesn't span the whole chord, `0x20` the notehead is bracketed
//! ([`DecodedNote::bracketed_head`]); `0x01` occurs and is not decoded.
//!
//! **Percussion.** In the pitch-signature format a drum event is a main
//! record with pitch `0xFF`: three bytes after it a staff step and
//! alteration spell a General MIDI percussion key (38 snare as D2, 54
//! tambourine as F♯3, …), and the byte two after it is the drum's display
//! position. One further tone per sound struck follows, each with the
//! sound's key as its stored pitch; these come out as
//! [`DecodedNote::percussion`] notes carrying the main record's fields.
//! Alternatively (the drum-pattern tutorials, and what the writer writes),
//! a percussion tone has `0x80 | key` in its staff-step byte, alteration
//! `0`, in either format. Which drum staff a staff is (a one-line kit, or
//! five lines with a `DRUM` chunk's drum map) is set in its `STAF` header;
//! see [`crate::PriDocument::set_instrument_percussion`] and
//! [`crate::writer::Drums`].
//!
//! # Rests
//!
//! A rest's record is a note's with element type `1`, the tone-count
//! triple zeroed and everything after it gone: 112 bytes in the
//! pitch-signature format, 109 in the staff-step format (without extras).
//! A whole-measure rest (element type `2`) is 103 bytes (pitch-signature
//! format), its duration the measure's length (3840 in 4/4). See [`DecodedRest`].
//!
//! # Staff position and clef
//!
//! A tone's staff position is where its notehead sits, in diatonic steps
//! above the staff's bottom line (`0` the bottom line, negative below).
//! `staff_step - staff_position` is the clef's bottom-line step, constant
//! per voice: `37` treble (E4), `25` bass (G2), `31` alto (F3), `30`
//! treble sounding an octave lower, `18` bass sounding an octave lower.
//!
//! # Accidentals
//!
//! The alteration is what sounds; the displayed accidental is what is
//! printed, and PriMus does not derive one from the other — a note stored
//! without an accidental code shows no sign even where one is needed. Of
//! notes whose alteration differs from the key signature, about 91% carry
//! the matching sign (the rest repeat an earlier accidental in their
//! measure). The stored horizontal offsets are `-199` for a natural,
//! `-250` for a sharp and `-227` for a flat; PriMus draws a chord's
//! accidentals exactly at their stored offsets, so stacked ones need
//! offsets of their own.
//!
//! # Tuplets
//!
//! The tuplet marker at `id + 51`/`52` is `(in_time_of, count)`: `(1, 1)`
//! an ordinary note, `(2, 3)` a triplet, `(4, 5)` a quintuplet, `(4, 6)` a
//! sextuplet, `(3, 2)` a duplet. It alone makes PriMus draw a tuplet
//! bracket with its number (confirmed by patching bytes in real files:
//! clearing it removes the bracket even with compressed durations and the
//! voice's `TUPL` chunk intact; setting it on plain notes adds one). The
//! durations only affect timing. How the bracket looks (bracket, number,
//! position) is the voice's `TUPL` chunk, see [`crate::tuplet`].
//!
//! # How notes are found
//!
//! Pitch-signature notes are found by scanning for the signature (`FF FF`,
//! a byte ≤ 1, a byte, then a pitch in 1–127), with every field read at a
//! fixed distance back from the pitch byte (identity 133, duration 92,
//! start tick 88, tuplet marker 82/81, staff step 20), shifted by the
//! extras' length. Matches are then checked against the sentinel-anchored
//! records:
//!
//! - no signature is accepted inside a record's header (the extras'
//!   bytes can look like one);
//! - the first match in a record whose staff step and alteration spell its
//!   pitch (true of 99% of real notes) is the record's main note and reads
//!   its fields from the record start; later matches are chord tones and
//!   take the main note's identity, duration, start tick, measure and
//!   tuplet marker;
//! - a note whose fields would reach back into the previous note's record
//!   gets `None` for them;
//! - a record the scan missed (its lead bytes aren't `FF FF 0x`) is
//!   recovered from its sentinel when its spelling matches its pitch and
//!   its velocity is valid;
//! - tick values of 5,000,000 or more and sixteenth counts above 16 are
//!   reported as `None` (they come from marker bytes such as `d2 ba d1 ba`,
//!   not real data).
//!
//! A few voices in older files (a 2014 hymn corpus) use a different lead in
//! place of `FF FF` (`E6 12`), chosen per voice. It is only looked for when
//! `FF FF` covers well under a quarter of the expected records, and a
//! candidate must recur at 149-byte spacing with plausible durations, start
//! ticks and at least 5 distinct pitches. Those voices appear to store every
//! note twice in a row, for reasons not understood.
//!
//! Which format a voice uses is decided by counting records of each kind;
//! the staff-step path decodes one [`DecodedNote`] per tone directly from
//! the records.
//!
//! # Submodules
//!
//! - `staff_step`: the staff-step record format, staff-step arithmetic and
//!   drum keys.
//! - `extras`: the annotation string, text block and symbol list between the
//!   sentinel and the tail, and how symbol-list entries are sized.
//! - `symbols`: plain symbol-list entries ([`NoteSymbol`]).
//! - `chords`: chord symbols and fretboard diagrams ([`ChordSymbol`]).
//! - `text`: lyrics, verse labels ([`LyricLine`]) and note texts ([`NoteText`]).
//! - `graphics`: glissandi, lines and bends ([`NoteGraphic`], [`Bend`]).
//! - `display`: noteheads, accidentals, tremolos and display options
//!   ([`NoteHead`], [`Accidental`], [`Tremolo`], [`NoteDisplay`]).
//! - `grace`: grace notes ([`GraceNote`]).
//! - `rests`: rests ([`DecodedRest`]).
//! - `tablature`: tablature staves ([`TabPosition`]).

mod chords;
mod display;
mod extras;
mod grace;
mod graphics;
mod rests;
mod staff_step;
mod symbols;
mod tablature;
#[cfg(test)]
mod tests;
mod text;

pub use chords::*;
pub use display::*;
use extras::*;
pub use grace::*;
pub use graphics::*;
pub use rests::*;
pub(crate) use staff_step::*;
pub use symbols::*;
pub use tablature::*;
pub use text::*;

use crate::markers;

/// One note found in an `ELST` payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedNote {
    /// Byte offset of the pitch byte within the voice's `ELST` payload; for
    /// a staff-step-format note ([`DecodedNote::pitch_stored`] `false`), of
    /// its staff-step byte.
    pub offset: usize,
    /// Written MIDI pitch (0-127): stored in the pitch-signature format,
    /// computed from staff step and alteration in the staff-step format; a
    /// General MIDI percussion key for a percussion note.
    pub pitch: u8,
    /// Duration in sixteenths (1 sixteenth, 4 quarter, 16 whole), from the
    /// tick duration's second byte; saturates at 16. `None` when it can't be
    /// read reliably (see the [module docs](self)).
    pub duration_sixteenths: Option<u8>,
    /// Duration in ticks (960 per quarter): the played length, so tuplet
    /// notes are shorter than their written value. `None` when it can't be
    /// read reliably.
    pub duration_ticks: Option<u32>,
    /// Tick position from the start of the note's measure (960 per
    /// quarter). `None` when it can't be read reliably.
    pub start_tick: Option<u32>,
    /// The note's measure, from 0 (a `u16` at record offset 15). `None`
    /// when it can't be read reliably.
    pub measure: Option<usize>,
    /// Whether a tie starts at this note. Pitch-signature format: the byte
    /// two after the pitch is exactly `1` (other values there are a
    /// following chord tone's staff position, so a note with another tone
    /// after it is always `Some(false)`); staff-step format: flag `0x04`.
    /// `None` if the payload ends first.
    pub tied_to_next: Option<bool>,
    /// The record's identity (its first 4 bytes, 133 before the pitch byte
    /// of a one-tone record), shared by all tones of a chord. `SPAN`,
    /// `BEAM` and `TIES` entries refer to notes by it. `None` when it can't
    /// be read reliably.
    pub identity: Option<u32>,
    /// `(in_time_of, count)` at record offsets 51/52: `(1, 1)` an ordinary
    /// note, `(2, 3)` a triplet, `(4, 5)` a quintuplet, `(4, 6)` a
    /// sextuplet. This is what makes PriMus draw a tuplet bracket; how the
    /// bracket looks is the voice's [`crate::tuplet::TupletRecord`]. `None`
    /// when it can't be read reliably.
    pub tuplet_marker: Option<(u8, u8)>,
    /// Diatonic staff step, `7 × (octave + 1) + letter` (`35` is C4). `None`
    /// for percussion notes, and when it can't be read reliably.
    pub staff_step: Option<u8>,
    /// Sounding chromatic alteration (`-1` flat, `1` sharp, ±2 double), key
    /// signature applied: `pitch == natural(staff_step) + alteration`.
    /// `None` together with `staff_step`.
    pub alteration: Option<i8>,
    /// Notehead position in diatonic steps above the staff's bottom line
    /// (`0` bottom line, `-2` first ledger line below, `8` top line);
    /// `staff_step - staff_position` is the clef's bottom-line step (37
    /// treble, 25 bass). Percussion notes have one without a step (in the
    /// pitch-signature format only an event's first sound); otherwise `None`
    /// together with `staff_step`.
    pub staff_position: Option<i8>,
    /// The accidental drawn before the note. `None` when none is drawn,
    /// and together with `staff_step`.
    pub accidental: Option<Accidental>,
    /// How `accidental` is drawn (small, bracketed); the default when there
    /// is none.
    pub accidental_style: AccidentalStyle,
    /// The notehead's shape.
    pub notehead: NoteHead,
    /// The notehead drawn in parentheses (tone flag `0x20`).
    pub bracketed_head: bool,
    /// `true` for the pitch-signature format (MIDI pitch stored), `false`
    /// for the staff-step format (`pitch` computed from `staff_step` and
    /// `alteration`, and `offset` the staff-step byte's position).
    pub pitch_stored: bool,
    /// A drum-staff note: `pitch` is its General MIDI percussion key (38
    /// acoustic snare, …). Sounds struck together share one record's
    /// identity, duration, start tick and tuplet marker. `staff_step` and
    /// `alteration` are `None`, except for a pitch-signature tone stored as
    /// `0x80 | key`, whose `staff_step` is that byte.
    pub percussion: bool,
}

/// Distances back from a one-tone pitch-signature record's pitch byte to
/// its fields (see the [module docs](self)).
pub(super) const DURATION_SIXTEENTHS_BACK_OFFSET: usize = 91;

pub(super) const DURATION_TICKS_BACK_OFFSET: usize = 92;

pub(super) const START_TICK_BACK_OFFSET: usize = 88;

pub(super) const IDENTITY_BACK_OFFSET: usize = 133;

/// A record's measure index: a `u16` this far after its identity.
pub(super) const MEASURE_FROM_ID: usize = 15;

pub(super) const MEASURE_BACK_OFFSET: usize = IDENTITY_BACK_OFFSET - MEASURE_FROM_ID;

/// The tuplet marker ([`DecodedNote::tuplet_marker`]), back from the pitch
/// byte: `in_time_of` (record offset 51), then `count` (52).
pub(crate) const TUPLET_MARKER_A_BACK_OFFSET: usize = 82;

pub(crate) const TUPLET_MARKER_B_BACK_OFFSET: usize = 81;

/// The byte two after a pitch: `1` a tie after the record's last tone,
/// otherwise the next chord tone's staff position.
pub(super) const MARKER_FORWARD_OFFSET: usize = 2;

/// A one-tone pitch-signature record's length without extras. Used as the
/// expected record spacing by [`discover_alt_marker`].
pub(super) const MAIN_RECORD_LEN: usize = 149;

/// How far past a pitch byte to look for a following chord tone's
/// signature when the byte two after the pitch is non-zero. Tones have been
/// seen 19 and 23 bytes apart.
pub(super) const CHORD_CHAIN_SEARCH_WINDOW: usize = 40;

/// Tick readings at or above this are reported as `None`: real values stay
/// under 750,000, while misreads of marker bytes (`d2 ba d1 ba`, `b2 fa b1
/// fa`, the sentinel) start at 8,388,607.
pub(super) const IMPLAUSIBLE_TICK_VALUE: u32 = 5_000_000;

/// Distance from a one-tone record's pitch byte back to its annotation
/// string's `u32` length. A populated string adds its length to every
/// back-offset.
pub(super) const ANNOTATION_LEN_BASE_BACK_OFFSET: usize = 42;

/// Longest annotation string accepted.
pub(super) const MAX_ANNOTATION_SHIFT: usize = 200;

/// The extra distance to add to every back-offset for the note whose
/// pitch byte is at `pitch_pos`: the length of its record's extras
/// (annotation, texts, symbols); `0` when there are none.
pub(crate) fn annotation_shift(payload: &[u8], pitch_pos: usize) -> usize {
    // Checked first: a lyric block's own trailing zeros would otherwise
    // pass for an empty annotation string.
    if let Some(shift) = lyric_shift(payload, pitch_pos) {
        return shift;
    }
    match read_u32_before(payload, pitch_pos, ANNOTATION_LEN_BASE_BACK_OFFSET) {
        Some(0) => 0,
        _ => detect_annotation_shift(payload, pitch_pos),
    }
}

/// The back-offset shift for a record without a readable sentinel: a
/// populated annotation string (its length field must report exactly the
/// shift and its bytes be printable), optionally followed by a symbol list
/// with no texts ([`second_block_len`]). `0` if neither shape fits.
pub(super) fn detect_annotation_shift(payload: &[u8], pitch_pos: usize) -> usize {
    // Annotation string alone; the empty case is handled by the caller.
    for len in 1..=MAX_ANNOTATION_SHIFT {
        let back_offset = ANNOTATION_LEN_BASE_BACK_OFFSET + len;
        let Some(found_len) = read_u32_before(payload, pitch_pos, back_offset) else {
            break;
        };
        if found_len as usize != len {
            continue;
        }
        let Some(start) = pitch_pos.checked_sub(back_offset) else {
            continue;
        };
        let str_start = start + 4;
        let Some(str_bytes) = payload.get(str_start..str_start + len) else {
            continue;
        };
        if str_bytes.iter().all(|&b| (0x20..=0x7e).contains(&b)) {
            return len;
        }
    }
    // A symbol list, with or without an annotation string before it
    // (`len == 0`: no string).
    for entries in 1..=MAX_SYMBOLS {
        let block_len = SYMBOL_ENTRY_LEN * usize::from(entries);
        for len in 0..=MAX_ANNOTATION_SHIFT {
            let back_offset = ANNOTATION_LEN_BASE_BACK_OFFSET + block_len + len;
            let Some(found_len) = read_u32_before(payload, pitch_pos, back_offset) else {
                break;
            };
            if found_len as usize != len {
                continue;
            }
            let Some(start) = pitch_pos.checked_sub(back_offset) else {
                continue;
            };
            let str_start = start + 4;
            if len > 0 {
                let Some(str_bytes) = payload.get(str_start..str_start + len) else {
                    continue;
                };
                if !str_bytes.iter().all(|&b| (0x20..=0x7e).contains(&b)) {
                    continue;
                }
            }
            if second_block_len(payload, str_start + len) == Some(block_len) {
                return len + block_len;
            }
        }
    }
    0
}

/// Whether the pitch-signature note at `pitch_pos` has a staff step and
/// alteration (20 bytes before it) that spell exactly its stored pitch —
/// true of 99% of real notes, so a strong sign the match is real.
pub(super) fn spelling_matches(payload: &[u8], pitch_pos: usize) -> bool {
    let Some(at) = pitch_pos.checked_sub(STAFF_STEP_BACK_OFFSET) else {
        return false;
    };
    let (step, alteration) = (payload[at], payload[at + 1] as i8);
    step >= 7
        && (-2..=2).contains(&alteration)
        && pitch_from_step(step, alteration) == Some(payload[pitch_pos])
}

/// In the pitch-signature format, the tone-count triple sits this far
/// after `q` — right before the tone data's staff position byte.
pub(super) const V1_TONE_COUNT_FROM_Q: usize = V1_STEP_FROM_Q - 4;

/// The longest and shortest value codes.
pub(super) const VALUE_CODES: std::ops::RangeInclusive<u8> = 1..=9;

pub(super) const LONGA_TICKS: u32 = 15360;

/// Ticks of the written value `code` with `dots` dots (no tuplet).
pub(crate) fn note_value_ticks(code: u8, dots: u8) -> Option<u32> {
    if !VALUE_CODES.contains(&code) {
        return None;
    }
    let base = LONGA_TICKS >> (code - VALUE_CODES.start());
    match dots {
        0 => Some(base),
        1 => Some(base * 3 / 2),
        2 => Some(base * 7 / 4),
        _ => None,
    }
}

use crate::span::{LineEnd, LineShape};

pub(super) fn read_u32_before(payload: &[u8], pos: usize, back_offset: usize) -> Option<u32> {
    let start = pos.checked_sub(back_offset)?;
    read_u32_at(payload, start)
}

pub(super) fn read_u16_at(payload: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(
        payload.get(at..at + 2)?.try_into().ok()?,
    )))
}

pub(super) fn read_u32_at(payload: &[u8], pos: usize) -> Option<u32> {
    let bytes: [u8; 4] = payload.get(pos..pos + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// Whether a note signature starts at `payload[i]`: the `FF FF` lead (or
/// `alt`, see [`discover_alt_marker`]), a byte ≤ 1, a byte, then a pitch in
/// 1–127 (or `0xFF` followed by a drum sound).
pub(super) fn matches_signature(payload: &[u8], i: usize, alt: Option<(u8, u8)>) -> bool {
    let Some(&pitch) = payload.get(i + 4) else {
        return false;
    };
    let lead_ok = (payload[i] == 0xff && payload[i + 1] == 0xff)
        || alt.is_some_and(|(a, b)| payload[i] == a && payload[i + 1] == b);
    // Pitch 0 never occurs in real files but is what most misreads land on.
    lead_ok
        && payload[i + 2] <= 1
        && ((1..=127).contains(&pitch)
            || (pitch == UNPITCHED && drum_sound(payload, i + 4).is_some()))
}

/// A signature whose third byte isn't `0`/`1` (`0xCC` on the notes of a
/// PriMus tutorial's Boomwhacker example), accepted only where the staff
/// step before it spells its pitch.
pub(super) fn matches_spelled_signature(payload: &[u8], i: usize) -> bool {
    payload.get(i..i + 2) == Some(&[0xff, 0xff][..])
        && payload.get(i + 4).is_some_and(|p| (1..=127).contains(p))
        && spelling_matches(payload, i + 4)
}

/// The offset of the nearest signature match at or after `from`, within
/// `window` bytes — used to confirm that another chord tone follows.
pub(super) fn find_signature_within(
    payload: &[u8],
    from: usize,
    window: usize,
    alt: Option<(u8, u8)>,
) -> Option<usize> {
    let end = payload.len().min(from.saturating_add(window));
    (from..end).find(|&i| matches_signature(payload, i, alt))
}

/// A per-voice lead replacing `FF FF` in the signature (`E6 12` in some
/// older files), if the payload needs one. Only searched for when `FF FF`
/// matches cover under a quarter of the expected records; a candidate
/// must recur at about 149-byte spacing, mostly give durations of 1–16
/// sixteenths and sane start ticks, and read at least 5 distinct pitches
/// (spacing alone would also match any fixed field of a record).
pub(super) fn discover_alt_marker(payload: &[u8]) -> Option<(u8, u8)> {
    use std::collections::HashMap;

    let expected_records = payload.len() / MAIN_RECORD_LEN;
    if expected_records == 0 {
        return None;
    }
    let ff_ff_count = (0..payload.len().saturating_sub(4))
        .filter(|&i| matches_signature(payload, i, None))
        .count();
    if ff_ff_count * 4 >= expected_records {
        return None;
    }

    let mut positions: HashMap<(u8, u8), Vec<usize>> = HashMap::new();
    for i in 0..payload.len().saturating_sub(4) {
        if payload[i] == 0xff && payload[i + 1] == 0xff {
            continue;
        }
        if payload[i + 2] <= 1 && payload[i + 4] <= 127 {
            positions
                .entry((payload[i], payload[i + 1]))
                .or_default()
                .push(i);
        }
    }

    positions
        .into_iter()
        .filter_map(|(marker, pos)| {
            if pos.len() < 15 {
                return None;
            }
            let gaps: Vec<usize> = pos.windows(2).map(|w| w[1] - w[0]).collect();
            let close_to_main_record_len = gaps
                .iter()
                .filter(|&&g| g.abs_diff(MAIN_RECORD_LEN) <= 4)
                .count();
            if close_to_main_record_len * 100 < gaps.len() * 70 {
                return None;
            }

            let mut dur_checked = 0usize;
            let mut dur_plausible = 0usize;
            let mut tick_checked = 0usize;
            let mut tick_reasonable = 0usize;
            for &p in &pos {
                let pitch_pos = p + 4;
                if let Some(start) = pitch_pos.checked_sub(DURATION_SIXTEENTHS_BACK_OFFSET) {
                    dur_checked += 1;
                    if (1..=16).contains(&payload[start].wrapping_add(1)) {
                        dur_plausible += 1;
                    }
                }
                if let Some(tick) = read_u32_before(payload, pitch_pos, START_TICK_BACK_OFFSET) {
                    tick_checked += 1;
                    if tick < 2_000_000 {
                        tick_reasonable += 1;
                    }
                }
            }
            if dur_checked == 0 || dur_plausible * 100 < dur_checked * 70 {
                return None;
            }
            if tick_checked == 0 || tick_reasonable * 100 < tick_checked * 70 {
                return None;
            }

            let distinct_pitches: std::collections::HashSet<u8> =
                pos.iter().map(|&p| payload[p + 4]).collect();
            if distinct_pitches.len() < 5 {
                return None;
            }

            Some((marker, pos.len()))
        })
        .max_by_key(|&(_, count)| count)
        .map(|(marker, _)| marker)
}

/// Distance from a record's identity to its sentinel.
pub(super) const SENTINEL_OFFSET: usize = IDENTITY_BACK_OFFSET - 46;

/// Staff-step format, from the extras' end `q` (see
/// [`staff_step_record_body`]): the tone-count triple usually sits
/// [`TONE_COUNT_OFFSET`] bytes in (a few fewer after a symbol list) and is
/// searched for up to [`MAX_TONE_COUNT_SLACK`] bytes further; one
/// [`TONE_ENTRY_LEN`]-byte entry per tone follows it.
pub(super) const TONE_COUNT_OFFSET: usize = 11;

pub(super) const MAX_TONE_COUNT_SLACK: usize = 5;

pub(super) const TONE_ENTRY_LEN: usize = 20;

/// Where the pitch-signature format's first `FF FF` lead sits after `q`.
pub(super) const SIGNATURE_FROM_Q: usize = 34;

/// Identity-relative offsets of the fields all records share.
pub(super) const DURATION_TICKS_FROM_ID: usize = IDENTITY_BACK_OFFSET - DURATION_TICKS_BACK_OFFSET;

pub(super) const DURATION_SIXTEENTHS_FROM_ID: usize =
    IDENTITY_BACK_OFFSET - DURATION_SIXTEENTHS_BACK_OFFSET;

pub(super) const START_TICK_FROM_ID: usize = IDENTITY_BACK_OFFSET - START_TICK_BACK_OFFSET;

pub(super) const TUPLET_MARKER_A_FROM_ID: usize =
    IDENTITY_BACK_OFFSET - TUPLET_MARKER_A_BACK_OFFSET;

/// Whether the `u32` at `s` is a record's sentinel: a positive
/// floating-point NaN (`0x7FFFFFFF` almost always; `0x7FFFFFxx` and
/// `0x7F8080D0` occur too).
pub(super) fn is_sentinel(payload: &[u8], s: usize) -> bool {
    read_u32_at(payload, s).is_some_and(|v| v & 0xff80_0000 == 0x7f80_0000 && v & 0x007f_ffff != 0)
}

/// Every candidate record start: positions of a sentinel ([`is_sentinel`])
/// with room for an identity before it, paired with that record's `q`.
pub(super) fn sentinel_records(payload: &[u8]) -> impl Iterator<Item = (usize, usize)> + '_ {
    (SENTINEL_OFFSET..payload.len().saturating_sub(4))
        .filter(|&s| is_sentinel(payload, s))
        .filter_map(|s| Some((s, staff_step_record_body(payload, s)?)))
}

/// [`sentinel_records`] plus where each record ends: the next record's
/// start, or the payload's end.
pub(super) fn records_with_ends(payload: &[u8]) -> Vec<(usize, usize, usize)> {
    let records: Vec<(usize, usize)> = sentinel_records(payload).collect();
    (0..records.len())
        .map(|k| {
            let end = records
                .get(k + 1)
                .map_or(payload.len(), |&(s, _)| s - SENTINEL_OFFSET);
            (records[k].0, records[k].1, end)
        })
        .collect()
}

/// Every note (one per chord tone) in an `ELST` payload (the bytes after
/// the chunk's count), in payload order, in whichever record format
/// dominates. See the [module docs](self) for how notes are found.
pub(crate) fn decode(payload: &[u8]) -> Vec<DecodedNote> {
    decode_with_tab_leads(payload, &[])
}

/// Gives a pitch-signature chord's later tones the record's identity,
/// duration, start tick, measure and tuplet marker, taken from its first
/// tone (tone `i`'s pitch is [`V1_CHORD_PITCH`] `+ 23 × i` bytes after the
/// tone-count triple). Only records whose length matches that layout
/// exactly.
pub(super) fn inherit_chord_fields(payload: &[u8], notes: &mut [DecodedNote]) {
    for (s, _, end) in records_with_ends(payload) {
        let Some(q) = record_extras(payload, s).and_then(|e| e.q) else {
            continue;
        };
        let triple = q + V1_TONE_COUNT_FROM_Q;
        let Some(&n) = payload.get(triple) else {
            continue;
        };
        let n = usize::from(n);
        if n < 2
            || payload.get(triple + 1) != Some(&(n as u8))
            || triple + 3 + V1_CHORD_TONE_LEN * n + 14 != end
        {
            continue;
        }
        let pitch_at = |i: usize| triple + V1_CHORD_PITCH + V1_CHORD_TONE_LEN * i;
        let Some(main) = notes
            .iter()
            .position(|note| note.offset == pitch_at(0) && note.identity.is_some())
        else {
            continue;
        };
        let main = notes[main];
        for note in notes
            .iter_mut()
            .filter(|note| (1..n).any(|i| note.offset == pitch_at(i)))
        {
            note.identity = main.identity;
            note.duration_sixteenths = main.duration_sixteenths;
            note.duration_ticks = main.duration_ticks;
            note.start_tick = main.start_tick;
            note.measure = main.measure;
            note.tuplet_marker = main.tuplet_marker;
        }
    }
}

/// A pitch-signature tone entry's length, and where the first tone's
/// pitch sits after the tone-count triple.
pub(super) const V1_CHORD_TONE_LEN: usize = 23;

pub(super) const V1_CHORD_PITCH: usize = 24;

/// Pitch-signature format, first tone, from the extras' end `q`: staff
/// step (alteration right after), velocity, pitch.
pub(super) const V1_STEP_FROM_Q: usize = SIGNATURE_FROM_Q + 4 - STAFF_STEP_BACK_OFFSET;

pub(super) const V1_VELOCITY_FROM_Q: usize = SIGNATURE_FROM_Q + 3;

pub(super) const V1_PITCH_FROM_Q: usize = SIGNATURE_FROM_Q + 4;

/// Adds the pitch-signature notes the scan missed because the 3 bytes
/// before their velocity aren't an `FF FF 0x` lead (`7C 00 00`, `78 E4 00`,
/// … occur). Each is read from its record's sentinel and accepted only when
/// its staff step and alteration spell its stored pitch and its velocity
/// is 1–127. `notes` stays in payload order.
pub(super) fn recover_anchored_notes(payload: &[u8], notes: &mut Vec<DecodedNote>) {
    let known: std::collections::HashSet<usize> = notes.iter().map(|n| n.offset).collect();
    let mut added = Vec::new();
    for (s, q) in sentinel_records(payload) {
        let pitch_pos = q + V1_PITCH_FROM_Q;
        let Some(&[step, alteration]) = payload
            .get(q + V1_STEP_FROM_Q..q + V1_STEP_FROM_Q + 2)
            .map(|b| <&[u8; 2]>::try_from(b).unwrap())
        else {
            continue;
        };
        let (Some(&pitch), Some(&velocity)) =
            (payload.get(pitch_pos), payload.get(q + V1_VELOCITY_FROM_Q))
        else {
            continue;
        };
        let alteration = alteration as i8;
        if known.contains(&pitch_pos)
            || !(1..=127).contains(&velocity)
            || step < 7
            || !(-2..=2).contains(&alteration)
            || pitch_from_step(step, alteration) != Some(pitch)
        {
            continue;
        }
        let id_pos = s - SENTINEL_OFFSET;
        added.push(DecodedNote {
            offset: pitch_pos,
            pitch,
            duration_sixteenths: Some(
                payload[id_pos + DURATION_SIXTEENTHS_FROM_ID].wrapping_add(1),
            )
            .filter(|&v| v <= 16),
            duration_ticks: read_u32_at(payload, id_pos + DURATION_TICKS_FROM_ID)
                .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE),
            start_tick: read_u32_at(payload, id_pos + START_TICK_FROM_ID)
                .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE),
            measure: read_u16_at(payload, id_pos + MEASURE_FROM_ID),
            tied_to_next: payload
                .get(pitch_pos + MARKER_FORWARD_OFFSET)
                .map(|&b| b == 1),
            identity: read_u32_at(payload, id_pos),
            tuplet_marker: Some((
                payload[id_pos + TUPLET_MARKER_A_FROM_ID],
                payload[id_pos + TUPLET_MARKER_A_FROM_ID + 1],
            )),
            staff_step: Some(step),
            alteration: Some(alteration),
            staff_position: Some(payload[q + V1_STEP_FROM_Q - 1] as i8),
            accidental: Accidental::from_code(payload[q + V1_STEP_FROM_Q + 2]),
            accidental_style: AccidentalStyle::from_flags(payload[q + V1_STEP_FROM_Q + 3]),
            notehead: NoteHead::from_code(payload[q + V1_STEP_FROM_Q + 4]),
            bracketed_head: payload[q + V1_STEP_FROM_Q - TONE_FLAGS_BEFORE_STEP] & TONE_BRACKETED
                != 0,
            pitch_stored: true,
            percussion: false,
        });
    }
    if !added.is_empty() {
        notes.extend(added);
        notes.sort_by_key(|n| n.offset);
    }
}
