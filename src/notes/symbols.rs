//! Plain symbol-list entries: articulations, dynamics, fingerings,
//! ornaments and other marks attached to a note or rest.
//!
//! A plain entry (class `0`, see the `extras` submodule) is 37 bytes:
//!
//! | offset | meaning |
//! |---|---|
//! | 0..3 | lead bytes (byte 1: `0xFF` if another entry precedes) |
//! | 3 | class `0` (`u32`) |
//! | 11 | kind: a byte and three zeros; for kind `167`, a byte, a zero and the glyph (`u16`) |
//! | 15 | placement: four `i32`s `[x, y, ref_x, ref_y]` |
//! | 31 | flags, first byte of a 4-byte field: `0x80` normally; `0x01`, `0x02`, `0x40` (with or without `0x80`) draw it small |
//! | 35, 36 | the 2 bytes counted with the entry (see the `extras` submodule) |
//!
//! The kinds were named by writing each value onto a real note and
//! rendering it in PriMus Free; [`NoteSymbol::name`] lists them (every kind
//! found in the corpora is identified). The symbol is drawn displaced by
//! `(x - ref_x, y - ref_y)` from its default place; in unedited files the
//! two pairs are usually equal. Some other flag bits make PriMus Free
//! reject the file. Staccato notes play half their written length.
//!
//! A chord's symbols belong to its record as a whole. New symbols are
//! written with an all-zero placement, which makes PriMus place them
//! itself; that works for single symbols, two articulations, or a dynamic
//! followed by an articulation, but an articulation listed before a
//! dynamic (both zero-placed) is not drawn — list dynamics first.

use super::*;

/// Length of a one-entry symbol list's block (see [`second_block_len`]).
#[cfg(test)]
pub(super) const SECOND_BLOCK_LEN: usize = 37;

/// How a one-entry symbol list without texts starts: the text-line count
/// (`0`), the symbol count (`1`), then the entry's first 11 bytes (zero).
#[cfg(test)]
pub(super) const SECOND_BLOCK_PREFIX: [u8; 13] = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// A plain symbol entry's length, including the 2 bytes after it.
pub(super) const SYMBOL_ENTRY_LEN: usize = 37;

/// Offsets within a symbol entry: the kind, the four placement `i32`s,
/// and the flags byte.
pub(super) const SYMBOL_KIND_OFFSET: usize = 11;

pub(super) const SYMBOL_PLACEMENT_OFFSET: usize = 15;

pub(super) const SYMBOL_MARKER_OFFSET: usize = 31;

pub(super) const SYMBOL_MARKER: u8 = 0x80;

/// Flag bits that draw a symbol small (`0x80` alone or `0x00`: normal
/// size). Trill signs in older files carry `0x01` or `0x82`.
pub(super) const SYMBOL_SIZE_BITS: u8 = 0x43;

/// The flags a symbol entry is recognized by, and the one written for a
/// small symbol (as the real ones).
pub(super) const SYMBOL_FLAGS: [u8; 5] = [SYMBOL_MARKER, 0x81, 0x82, 0x01, 0x02];

pub(super) const SYMBOL_SMALL: u8 = 0x01;

/// A plain symbol entry's kind field at `e`: a byte and three zeros —
/// or, for a [`GLYPH_SYMBOL`], a byte, a zero and its glyph (a `u16`).
pub(super) fn is_symbol_kind(payload: &[u8], e: usize) -> bool {
    matches!(
        payload.get(e + SYMBOL_KIND_OFFSET..e + SYMBOL_KIND_OFFSET + 4),
        Some(&[GLYPH_SYMBOL, 0, _, _] | &[_, 0, 0, 0])
    )
}

/// The symbol kind drawing a glyph of PriMus's music font, its number
/// (a `u16`) two bytes after the kind: `38` a sharp, `41` a double sharp,
/// `56` a treble clef, `0` nothing. Older bundled examples put small sharps
/// and double sharps over trills this way.
pub(crate) const GLYPH_SYMBOL: u8 = 167;

pub(super) const GLYPH_OFFSET: usize = 13;

/// A plain symbol entry at `e` of a kind other than `0` with its flags
/// byte `0x00` (see [`record_extras`]).
pub(super) fn is_zero_flag_symbol(payload: &[u8], e: usize) -> bool {
    read_u32_at(payload, e + CHORD_CLASS_OFFSET) == Some(ENTRY_CLASS_PLAIN)
        && is_symbol_kind(payload, e)
        && payload.get(e + SYMBOL_KIND_OFFSET).is_some_and(|&k| k != 0)
        && payload.get(e + SYMBOL_MARKER_OFFSET) == Some(&0)
        && payload.get(e + SYMBOL_ENTRY_LEN - 1).is_some()
}

pub(super) fn is_symbol_flags(b: Option<&u8>) -> bool {
    b.is_some_and(|b| SYMBOL_FLAGS.contains(b))
}

/// Most symbols accepted on one record (6 is the most seen).
pub(super) const MAX_SYMBOLS: u8 = 8;

/// Whether `count` well-formed plain symbol entries start at `at`.
pub(super) fn symbol_entries_ok(payload: &[u8], at: usize, count: usize) -> bool {
    (0..count).all(|k| {
        let e = at + k * SYMBOL_ENTRY_LEN;
        is_symbol_kind(payload, e) && is_symbol_flags(payload.get(e + SYMBOL_MARKER_OFFSET))
    })
}

/// The length of the plain symbol entries of a list with no texts before
/// it, starting at `payload[at..]` (text-line count `0`, symbol count,
/// entries), if there is one with at least one symbol. Used by
/// [`detect_annotation_shift`]; [`record_extras`] is the general parser.
pub(super) fn second_block_len(payload: &[u8], at: usize) -> Option<usize> {
    let count = *payload.get(at + 1)?;
    (payload.get(at)? == &0
        && (1..=MAX_SYMBOLS).contains(&count)
        && symbol_entries_ok(payload, at + 2, usize::from(count)))
    .then_some(SYMBOL_ENTRY_LEN * usize::from(count))
}

/// One symbol attached to a note or rest — an articulation, dynamic,
/// fingering, ornament, fermata, pedal or breath mark — from its record's
/// symbol list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteSymbol {
    /// The kind byte (see [`NoteSymbol::name`]).
    pub kind: u8,
    /// Two coordinate pairs, `[x, y, ref_x, ref_y]`. PriMus draws the
    /// symbol displaced by `(x - ref_x, y - ref_y)` from its default place
    /// ([`NoteSymbol::offset`]); the pairs are equal for a symbol that
    /// wasn't moved by hand, and all zero lets PriMus place it.
    pub placement: [i32; 4],
    /// Drawn small (flag bits `0x01`, `0x02` or `0x40` after the
    /// placement), as some trill signs in older files are.
    pub small: bool,
    /// For kind `167`, the music-font glyph it draws (`38` a sharp, `41`
    /// a double sharp, …); `0` otherwise.
    pub glyph: u16,
}

impl NoteSymbol {
    /// What PriMus draws for this kind; `None` for a kind not identified.
    pub fn name(&self) -> Option<&'static str> {
        Some(match self.kind {
            0 => "staccato",
            1 => "tenuto",
            2 => "accent",
            3 => "wedge accent (^)",
            4 => "wedge accent, inverted (v)",
            5 => "staccatissimo (stroke)",
            6 => "staccatissimo (wedge)",
            7 => "heavy wedge accent (^)",
            8 => "heavy wedge accent, inverted (v)",
            9 => "down-bow",
            10 => "up-bow",
            11 | 12 => "harmonic / open (o)",
            13 => "stopped (+)",
            19 => "curved line into the note (from below)",
            20 => "curved line into the note (from above)",
            24 => "fall (short wavy line down after the note)",
            27 => "doit (short straight line up after the note)",
            29 => "small arc above",
            35 => "short trill (shake)",
            36 => "mordent",
            37 => "turn",
            41 => "trill",
            44 => "trill (tr), extensible",
            46 => "trill wave",
            48 | 49 => "trill wave with hook",
            53 => "fermata",
            54 => "fermata, inverted",
            56 => "fermata, short",
            57 => "fermata, long",
            59 => "pedal (Ped.)",
            60 => "pedal (short sign)",
            61 => "pedal release",
            63 => "segno",
            90..=96 => "fingering",
            101..=103 => "circled number (string)",
            112 => "f",
            113 => "ff",
            114 => "fff",
            115 => "ffff",
            116 => "p",
            117 => "pp",
            118 => "ppp",
            119 => "pppp",
            120 => "mf",
            121 => "mp",
            122 => "fp",
            123 => "sfp",
            124 => "sfpp",
            125 => "fz",
            126 => "sf",
            127 => "sfz",
            132 => "breath mark (comma)",
            133 => "breath mark (tick)",
            135 => "caesura",
            136 => "two dots",
            137 => "three dots",
            138 => "four dots",
            167 => "music-font glyph (see `glyph`)",
            _ => return None,
        })
    }

    /// The fingering digit (0–6, kinds 90–96), for a fingering symbol.
    pub fn fingering(&self) -> Option<u8> {
        (FINGERING_KINDS)
            .contains(&self.kind)
            .then(|| self.kind - FINGERING_KINDS.start())
    }

    /// How far the symbol was moved from its default place, as `(dx, dy)`
    /// (`dy` grows downward; about 25 units per screen pixel at PriMus's
    /// default zoom). `(0, 0)` for a symbol that wasn't moved.
    pub fn offset(&self) -> (i32, i32) {
        let [x, y, ref_x, ref_y] = self.placement;
        (x - ref_x, y - ref_y)
    }

    /// Whether this is a dynamic marking (*f*, *pp*, *sfz*, …).
    pub fn is_dynamic(&self) -> bool {
        (112..=127).contains(&self.kind)
    }
}

pub(super) const FINGERING_KINDS: std::ops::RangeInclusive<u8> = 90..=96;

impl NoteSymbol {
    /// A symbol of `kind` for PriMus to place itself (both coordinate
    /// pairs zero). When adding several, list dynamics before
    /// articulations: an articulation before a zero-placed dynamic isn't
    /// drawn.
    pub fn new(kind: u8) -> Self {
        NoteSymbol {
            kind,
            placement: [0; 4],
            small: false,
            glyph: 0,
        }
    }

    /// A symbol drawing glyph `glyph` of PriMus's music font (`38` a
    /// sharp, `41` a double sharp — a trill's accidental, drawn
    /// [`NoteSymbol::small`]).
    pub fn glyph(glyph: u16) -> Self {
        NoteSymbol {
            glyph,
            ..NoteSymbol::new(GLYPH_SYMBOL)
        }
    }

    /// This symbol drawn small.
    pub fn small(self) -> Self {
        NoteSymbol {
            small: true,
            ..self
        }
    }
}

/// A plain symbol entry's bytes: `template`'s (an existing entry) with
/// kind, placement, flags and glyph replaced, or a fresh entry shaped like
/// real ones.
pub(super) fn symbol_entry_bytes(symbol: &NoteSymbol, template: Option<&[u8]>) -> Vec<u8> {
    let mut entry = match template {
        Some(t) => t.to_vec(),
        None => {
            let mut e = vec![0u8; SYMBOL_ENTRY_LEN];
            e[SYMBOL_MARKER_OFFSET] = SYMBOL_MARKER;
            e
        }
    };
    entry[SYMBOL_KIND_OFFSET..SYMBOL_KIND_OFFSET + 4]
        .copy_from_slice(&u32::from(symbol.kind).to_le_bytes());
    for (i, v) in symbol.placement.iter().enumerate() {
        let at = SYMBOL_PLACEMENT_OFFSET + 4 * i;
        entry[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    entry[SYMBOL_MARKER_OFFSET] = if symbol.small {
        SYMBOL_SMALL
    } else {
        SYMBOL_MARKER
    };
    if symbol.kind == GLYPH_SYMBOL {
        entry[GLYPH_OFFSET..GLYPH_OFFSET + 2].copy_from_slice(&symbol.glyph.to_le_bytes());
    }
    entry
}

/// `payload` with the plain symbols of the record whose identity is
/// `identity` replaced by `symbols` (chord symbols, texts and graphics
/// kept); used when writing new files. Replaced entries keep their other
/// bytes. `None` if no record has that identity or its extras can't be
/// parsed completely.
pub(crate) fn with_note_symbols(
    payload: &[u8],
    identity: u32,
    symbols: &[NoteSymbol],
) -> Option<Vec<u8>> {
    if symbols.len() > usize::from(MAX_SYMBOLS) {
        return None;
    }
    let (_, extras) = sentinel_records(payload)
        .filter(|&(s, _)| read_u32_at(payload, s - SENTINEL_OFFSET) == Some(identity))
        .find_map(|(s, _)| Some((s, record_extras(payload, s)?)))?;
    extras.q?;
    let plain: Vec<&[u8]> = extras
        .entries
        .iter()
        .map(|&(e, len)| &payload[e..e + len])
        .filter(|e| is_plain_entry(e, 0))
        .collect();
    // Chord symbols, texts and graphics are kept as they are.
    let chords: Vec<Vec<u8>> = extras
        .entries
        .iter()
        .map(|&(e, len)| payload[e..e + len].to_vec())
        .filter(|e| !is_plain_entry(e, 0))
        .collect();
    let mut entries: Vec<Vec<u8>> = symbols
        .iter()
        .enumerate()
        .map(|(k, symbol)| symbol_entry_bytes(symbol, plain.get(k).copied()))
        .collect();
    entries.extend(chords);
    replace_symbol_list(payload, &extras, entries)
}

/// `payload` with the symbol list described by `extras` replaced by
/// `entries` (whole entries, in order), keeping the follow flags
/// consistent and resizing the record. `None` for too many entries or a
/// packed list.
pub(super) fn replace_symbol_list(
    payload: &[u8],
    extras: &RecordExtras,
    mut entries: Vec<Vec<u8>>,
) -> Option<Vec<u8>> {
    if entries.len() > usize::from(MAX_SYMBOLS) || extras.packed {
        return None;
    }
    let old_end = extras
        .entries
        .last()
        .map_or(extras.symbols_at, |&(e, len)| e + len);
    let mut out = Vec::with_capacity(payload.len() + entries.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(&payload[..extras.symbols_at - 1]);
    out.push(entries.len() as u8);
    for (k, entry) in entries.iter_mut().enumerate() {
        // Every entry but the first is flagged as following another.
        entry[FOLLOWS_ENTRY_FLAG_OFFSET] = if k > 0 { FOLLOWS_ENTRY } else { 0 };
        out.extend_from_slice(entry);
    }
    let flag_pos = out.len() + FOLLOWS_ENTRY_FLAG_OFFSET;
    out.extend_from_slice(&payload[old_end..]);
    // The same flag right after the list: always clear on a record without
    // symbols (PriMus misreads the voice otherwise), set on most with some.
    // Left alone when the record keeps at least one symbol.
    match (extras.entries.len(), entries.len()) {
        (_, 0) => *out.get_mut(flag_pos)? = 0,
        (0, _) => *out.get_mut(flag_pos)? = FOLLOWS_ENTRY,
        _ => {}
    }
    Some(out)
}

/// Every record's plain symbols in an `ELST` payload, as `(identity,
/// symbols)`, in payload order; records without any are left out.
pub(crate) fn decode_note_symbols(payload: &[u8]) -> Vec<(u32, Vec<NoteSymbol>)> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let extras = record_extras(payload, s)?;
            if extras.entries.is_empty() {
                return None;
            }
            let symbols: Vec<NoteSymbol> = extras
                .entries
                .iter()
                .filter_map(
                    |&(e, _)| match read_u32_at(payload, e + CHORD_CLASS_OFFSET)? {
                        ENTRY_CLASS_PLAIN => Some(e),
                        // The same fields, three bytes later.
                        ENTRY_CLASS_EXTENDED => Some(e + EXTENDED_LEN),
                        _ => None,
                    },
                )
                .map(|e| {
                    let value = |i: usize| {
                        read_u32_at(payload, e + SYMBOL_PLACEMENT_OFFSET + 4 * i).unwrap_or(0)
                            as i32
                    };
                    NoteSymbol {
                        kind: payload[e + SYMBOL_KIND_OFFSET],
                        placement: [value(0), value(1), value(2), value(3)],
                        small: payload[e + SYMBOL_MARKER_OFFSET] & SYMBOL_SIZE_BITS != 0,
                        glyph: if payload[e + SYMBOL_KIND_OFFSET] == GLYPH_SYMBOL {
                            u16::from_le_bytes([
                                payload[e + GLYPH_OFFSET],
                                payload[e + GLYPH_OFFSET + 1],
                            ])
                        } else {
                            0
                        },
                    }
                })
                .collect();
            if symbols.is_empty() {
                return None;
            }
            Some((read_u32_at(payload, s - SENTINEL_OFFSET)?, symbols))
        })
        .collect()
}
