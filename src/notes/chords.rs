//! Chord symbols ("Am7", "C/E") above notes and rests, with optional
//! fretboard diagrams.
//!
//! A chord symbol is an entry in its note's or rest's symbol list:
//!
//! | offset | meaning |
//! |---|---|
//! | 3, 7 | class: `4`, `3` (`u32`s); `5`, `4` for a chord with a fretboard diagram |
//! | 11 | chord type id (`u16`) |
//! | 13, 14 | root: letter (`0..=6`, C to B), alteration (`-1` flat, `1` sharp) |
//! | 15, 16, 17 | bass: letter, alteration, has-bass flag (`23 00 00` without a bass) |
//! | 18 | display code: `u32` length, text (".m^7"; `^` raises what follows) |
//! | … | PriMus's spelling of the type: `u32` length, text ("m7") |
//! | … | diagram class only: 17 diagram bytes |
//! | … | placement (four `i32`s, as a plain symbol's), flags byte `0x80`, 5 more bytes |
//!
//! That is 48 bytes plus the texts, 17 more with a diagram. PriMus draws
//! from the type id alone: changing a stored text changes nothing, and
//! entries with both texts empty render in full. The type ids were named
//! by writing every id from 0 to 127 and rendering them in PriMus Free
//! (`CHORD_KINDS` in the source).
//!
//! The 17 diagram bytes: the string count `6`, two zeros, five bytes that
//! look like an identity (not decoded; writing the ones copied from a
//! PriMus Free entry works), each string's fret from the lowest (`0x1f`
//! muted, `0x1e` open, else the fret number), then `1 0 0` — its first
//! byte read as the diagram's first fret. PriMus Free enters chord symbols
//! from its "6 Text" toolbox page, with a second button for chords with a
//! diagram.

use super::*;

/// A chord-symbol entry's class (the `u32` at +3; plain symbols have 0
/// there) and the `u32` after it.
pub(super) const CHORD_CLASS: [u8; 8] = [4, 0, 0, 0, 3, 0, 0, 0];

pub(super) const CHORD_CLASS_OFFSET: usize = 3;

/// Where a chord entry's fields start: type id (`u16`), root letter and
/// alteration, bass letter and alteration, a has-bass flag; then the two
/// length-prefixed texts.
pub(super) const CHORD_FIELDS_OFFSET: usize = 11;

pub(super) const CHORD_TEXTS_OFFSET: usize = 18;

/// A chord entry's length without its two texts.
pub(super) const CHORD_ENTRY_BASE_LEN: usize = 48;

/// Longest chord text accepted.
pub(super) const MAX_CHORD_TEXT: usize = 32;

/// The class of a chord symbol with a fretboard diagram: the same fields,
/// and [`CHORD_V2_EXTRA_LEN`] diagram bytes between the texts and the
/// placement.
pub(super) const CHORD_CLASS_V2: [u8; 8] = [5, 0, 0, 0, 4, 0, 0, 0];

pub(super) const CHORD_V2_EXTRA_LEN: usize = 17;

/// Whether the symbol entry at `e` is a chord symbol (of either class).
pub(super) fn is_chord_entry(payload: &[u8], e: usize) -> bool {
    chord_entry_base_len(payload, e).is_some()
}

/// A chord-symbol entry's length without its texts, by its class.
pub(super) fn chord_entry_base_len(payload: &[u8], e: usize) -> Option<usize> {
    match payload.get(e + CHORD_CLASS_OFFSET..e + CHORD_CLASS_OFFSET + 8)? {
        c if c == CHORD_CLASS => Some(CHORD_ENTRY_BASE_LEN),
        c if c == CHORD_CLASS_V2 => Some(CHORD_ENTRY_BASE_LEN + CHORD_V2_EXTRA_LEN),
        _ => None,
    }
}

/// A chord symbol above a note or rest ("C", "F#m7b5", "C/E"). The root
/// and the bass are a letter (`0..=6` for C D E F G A B) and an alteration
/// (`-1` flat, `1` sharp); `kind` is PriMus's chord type id, which alone
/// determines what is drawn ([`ChordSymbol::parse`] knows the common ones);
/// `suffix` is the spelling stored in the file ("m7", "7/4"), ignored when
/// writing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: (u8, i8),
    pub kind: u16,
    pub bass: Option<(u8, i8)>,
    pub suffix: String,
    /// A fretboard diagram drawn under the chord symbol.
    pub diagram: Option<ChordDiagram>,
}

/// A guitar chord diagram: what each of six strings plays, lowest first —
/// `None` muted, `Some(0)` open, else the fret — and the fret the diagram
/// starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordDiagram {
    pub frets: [Option<u8>; 6],
    pub base_fret: u8,
}

/// A chord diagram's string count, fret codes for a muted and an open
/// string, and the five bytes after the string count in the newer chord
/// entries (an identity-like value and a byte; copied from an entry PriMus
/// Free saved, for a C major chord).
pub(super) const DIAGRAM_STRINGS: u8 = 6;

pub(super) const FRET_MUTED: u8 = 0x1f;

pub(super) const FRET_OPEN: u8 = 0x1e;

pub(super) const DIAGRAM_ID: [u8; 5] = [0xd8, 0x9f, 0x2d, 0x01, 0x10];

impl ChordDiagram {
    /// The diagram in the 17 bytes a newer chord entry holds after its
    /// texts; `None` if they don't read as one.
    pub(super) fn decode(b: &[u8]) -> Option<ChordDiagram> {
        let b = b.get(..CHORD_V2_EXTRA_LEN)?;
        if b[0] != DIAGRAM_STRINGS || b[1..3] != [0, 0] {
            return None;
        }
        let mut frets = [None; 6];
        for (f, &code) in frets.iter_mut().zip(&b[8..14]) {
            *f = match code {
                FRET_MUTED => None,
                FRET_OPEN => Some(0),
                n if n < FRET_OPEN => Some(n),
                _ => return None,
            };
        }
        Some(ChordDiagram {
            frets,
            base_fret: b[14],
        })
    }

    /// The 17 bytes for the entry.
    pub(super) fn encode(&self) -> [u8; CHORD_V2_EXTRA_LEN] {
        let mut b = [0u8; CHORD_V2_EXTRA_LEN];
        b[0] = DIAGRAM_STRINGS;
        b[3..8].copy_from_slice(&DIAGRAM_ID);
        for (code, f) in b[8..14].iter_mut().zip(self.frets) {
            *code = match f {
                None => FRET_MUTED,
                Some(0) => FRET_OPEN,
                Some(n) => n.min(FRET_OPEN - 1),
            };
        }
        b[14] = self.base_fret.max(1);
        b
    }
}

/// PriMus's chord types: id, its spelling as PriMus draws it after the
/// root, and the display code it stores (where seen; an empty code is
/// fine). Ids 19, 41, 42, 56, 65-100 and 102-127 draw nothing after the
/// root; 64 draws a bare slash; 33 and 37 draw alike.
pub(super) const CHORD_KINDS: [(u16, &str, &str); 61] = [
    (0, "5", "^5"),
    (1, "5DropD", ""),
    (2, "", ""),
    (3, "m", ".m"),
    (4, "dim", ".i"),
    (5, "aug", "^aug"),
    (6, "m#5", ""),
    (7, "sus4", "^sus4"),
    (8, "msus4", ""),
    (9, "sus2", "^sus2"),
    (10, "3", ""),
    (11, "add#4", ""),
    (12, "7", "^7"),
    (13, "maj7", ".j"),
    (14, "6", "^6"),
    (15, "6/9", "^6/9"),
    (16, "add9", "^add9"),
    (17, "4/add9", ""),
    (18, "7sus4", "^7/4"),
    (20, "7/6", ""),
    (21, "7b5", ""),
    (22, "m7", ".m^7"),
    (23, "m7sus4", ""),
    (24, "mmaj7", ".m.j"),
    (25, "m6", ".m^6"),
    (26, "mb6", ""),
    (27, "m7/6", ""),
    (28, "m4/add9", ""),
    (29, "madd9", ""),
    (30, "dim7", ".o"),
    (31, "m7b5", ".%"),
    (32, "7#5", "^5+/7"),
    (33, "7#9", ""),
    (34, "9", "^9"),
    (35, "maj9", ""),
    (36, "7b9", "^7/b9"),
    (37, "7#9", ""),
    (38, "m7/9", ""),
    (39, "m7b9", ""),
    (40, "7/9/13", ""),
    (43, "7(11)", ""),
    (44, "7(#11)", ""),
    (45, "maj7(#11)", ""),
    (46, "m7(11)", ""),
    (47, "m9", ".m^9"),
    (48, "m11", ""),
    (49, "6add9", ""),
    (50, "#9", ""),
    (51, "7#9#11", ""),
    (52, "7/13", ""),
    (53, "7b13", ""),
    (54, "11", "^11"),
    (55, "7/9/b13", ""),
    (57, "7#9b13", ""),
    (58, "7b9b13", ""),
    (59, "maj7#5", ""),
    (60, "m7b5b9", ""),
    (61, "7b9#11", ""),
    (62, "7b9/13", ""),
    (63, "N.C.", ""),
    (101, "13", "^13"),
];

/// Other spellings [`ChordSymbol::parse`] accepts, and their type ids.
pub(super) const CHORD_ALIASES: [(&str, u16); 24] = [
    ("-", 3),
    ("min", 3),
    ("°", 4),
    ("+", 5),
    ("sus", 7),
    ("maj", 13),
    ("M7", 13),
    ("j7", 13),
    ("69", 15),
    ("add2", 16),
    ("7/4", 18),
    ("-7", 22),
    ("min7", 22),
    ("m(maj7)", 24),
    ("mM7", 24),
    ("°7", 30),
    ("ø", 31),
    ("m7-5", 31),
    ("7+", 32),
    ("aug7", 32),
    ("maj7/9", 35),
    ("7/b9", 36),
    ("7#11", 44),
    ("maj7#11", 45),
];

impl ChordSymbol {
    /// A chord symbol from its usual spelling: a root letter (`C`…`B`,
    /// also `H` for B), `#` or `b`, a chord type — any of PriMus's own
    /// spellings ("", "m", "7", "maj7", "m7", "m7b5", "dim7", "sus4",
    /// "7sus4", "9", "13", "7#9", … — see `CHORD_KINDS` in the source) or
    /// a common alias ("-7", "maj", "M7", "ø", "°7", "+", "69", …) — and
    /// optionally `/` and a bass note ("C/E"). `None` for anything else.
    pub fn parse(text: &str) -> Option<ChordSymbol> {
        let (main, bass) = match text.split_once('/') {
            Some((m, b)) if !b.is_empty() && !b.starts_with(|c: char| c.is_ascii_digit()) => {
                (m, Some(b))
            }
            _ => (text, None),
        };
        let (root, rest) = parse_chord_note(main)?;
        let kind = CHORD_KINDS
            .iter()
            .find(|(_, spelling, _)| *spelling == rest)
            .map(|(id, ..)| *id)
            .or_else(|| {
                CHORD_ALIASES
                    .iter()
                    .find(|(alias, _)| *alias == rest)
                    .map(|(_, id)| *id)
            })?;
        let spelling = CHORD_KINDS
            .iter()
            .find(|(id, ..)| *id == kind)
            .map_or("", |(_, s, _)| s);
        let bass = match bass {
            Some(b) => match parse_chord_note(b)? {
                (note, "") => Some(note),
                _ => return None,
            },
            None => None,
        };
        Some(ChordSymbol {
            root,
            kind,
            bass,
            suffix: spelling.to_string(),
            diagram: None,
        })
    }

    /// Its usual spelling ("F#m7b5", "C/E"): PriMus's own for the chord
    /// type, else the suffix stored with it.
    pub fn name(&self) -> String {
        let note = |(letter, alteration): (u8, i8)| {
            let l = ['C', 'D', 'E', 'F', 'G', 'A', 'B']
                .get(usize::from(letter))
                .copied()
                .unwrap_or('?');
            let a = match alteration {
                -2 => "bb",
                -1 => "b",
                1 => "#",
                2 => "##",
                _ => "",
            };
            format!("{l}{a}")
        };
        let suffix = CHORD_KINDS
            .iter()
            .find(|(id, ..)| *id == self.kind)
            .map_or(self.suffix.as_str(), |(_, s, _)| s);
        let mut s = note(self.root) + suffix;
        if let Some(b) = self.bass {
            s += "/";
            s += &note(b);
        }
        s
    }
}

/// A note name at the start of `text` — letter and accidental — and the
/// rest.
pub(super) fn parse_chord_note(text: &str) -> Option<((u8, i8), &str)> {
    let mut chars = text.chars();
    let letter = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 1,
        'E' => 2,
        'F' => 3,
        'G' => 4,
        'A' => 5,
        'B' | 'H' => 6,
        _ => return None,
    };
    let rest = chars.as_str();
    let (alteration, rest) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') if !rest.starts_with("b5") && !rest.starts_with("b9") => (-1, &rest[1..]),
        _ => (0, rest),
    };
    Some(((letter, alteration), rest))
}

/// Every chord symbol in an `ELST` payload, as `(identity of the note or
/// rest carrying it, chord)`, in payload order.
pub(crate) fn decode_chord_symbols(payload: &[u8]) -> Vec<(u32, ChordSymbol)> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let extras = record_extras(payload, s)?;
            let &(e, _) = extras
                .entries
                .iter()
                .find(|&&(e, _)| is_chord_entry(payload, e))?;
            let f = e + CHORD_FIELDS_OFFSET;
            let kind = u16::from_le_bytes(payload.get(f..f + 2)?.try_into().ok()?);
            let root = (payload[f + 2], payload[f + 3] as i8);
            let bass = (payload[f + 6] != 0).then(|| (payload[f + 4], payload[f + 5] as i8));
            let l1 = read_u32_at(payload, e + CHORD_TEXTS_OFFSET)? as usize;
            let at2 = e + CHORD_TEXTS_OFFSET + 4 + l1;
            let l2 = read_u32_at(payload, at2)? as usize;
            let (suffix, _, _) =
                encoding_rs::WINDOWS_1252.decode(payload.get(at2 + 4..at2 + 4 + l2)?);
            // The newer class holds a diagram after the texts.
            let diagram = (chord_entry_base_len(payload, e)? != CHORD_ENTRY_BASE_LEN)
                .then(|| ChordDiagram::decode(payload.get(at2 + 4 + l2..)?))
                .flatten();
            Some((
                read_u32_at(payload, s - SENTINEL_OFFSET)?,
                ChordSymbol {
                    root,
                    kind,
                    bass,
                    suffix: suffix.into_owned(),
                    diagram,
                },
            ))
        })
        .collect()
}

/// A chord entry's bytes, as PriMus Free saves one; the display code and
/// spelling are filled in for known types (PriMus draws from the type id
/// either way).
pub(super) fn chord_entry_bytes(chord: &ChordSymbol) -> Option<Vec<u8>> {
    let known = CHORD_KINDS.iter().find(|(id, ..)| *id == chord.kind);
    let (code, spelling) = known.map_or(("", ""), |(_, s, c)| (*c, *s));
    let mut e = vec![0u8; CHORD_FIELDS_OFFSET];
    let class = if chord.diagram.is_some() {
        CHORD_CLASS_V2
    } else {
        CHORD_CLASS
    };
    e[CHORD_CLASS_OFFSET..CHORD_CLASS_OFFSET + 8].copy_from_slice(&class);
    e.extend_from_slice(&chord.kind.to_le_bytes());
    let (letter, alteration) = chord.root;
    if letter > 6 {
        return None;
    }
    e.extend_from_slice(&[letter, alteration as u8]);
    match chord.bass {
        Some((l, a)) if l <= 6 => e.extend_from_slice(&[l, a as u8, 1]),
        Some(_) => return None,
        // No bass: a placeholder letter.
        None => e.extend_from_slice(&[0x23, 0, 0]),
    }
    for text in [code, spelling] {
        e.extend_from_slice(&(text.len() as u32).to_le_bytes());
        e.extend_from_slice(text.as_bytes());
    }
    if let Some(d) = &chord.diagram {
        e.extend_from_slice(&d.encode());
    }
    // Placement (PriMus's default offset above the staff), the marker and
    // five trailing bytes.
    for v in [0i32, -1050, 0, -1050] {
        e.extend_from_slice(&v.to_le_bytes());
    }
    e.extend_from_slice(&[SYMBOL_MARKER, 0, 0, 0, 0, 0]);
    debug_assert_eq!(
        e.len(),
        chord_entry_base_len(&e, 0)? + code.len() + spelling.len()
    );
    Some(e)
}

/// `payload` with the record whose identity is `identity` given `chord`
/// (replacing any it has; `None` removes it), its other symbols kept.
pub(crate) fn with_chord_symbol(
    payload: &[u8],
    identity: u32,
    chord: Option<&ChordSymbol>,
) -> Option<Vec<u8>> {
    let (_, extras) = sentinel_records(payload)
        .filter(|&(s, _)| read_u32_at(payload, s - SENTINEL_OFFSET) == Some(identity))
        .find_map(|(s, _)| Some((s, record_extras(payload, s)?)))?;
    extras.q?;
    let mut entries: Vec<Vec<u8>> = extras
        .entries
        .iter()
        .map(|&(e, len)| payload[e..e + len].to_vec())
        .filter(|e| !is_chord_entry(e, 0))
        .collect();
    if let Some(c) = chord {
        entries.push(chord_entry_bytes(c)?);
    }
    replace_symbol_list(payload, &extras, entries)
}
