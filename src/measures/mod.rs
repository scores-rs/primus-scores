//! The document-wide measure tables: the score `VOBJ` chunk, each staff's
//! `TUNE` chunk and the `FORM` system layout.
//!
//! Besides each voice's `VCBA` table, a piece records its measures in
//! these three places; PriMus checks them on load (a file whose voices
//! have fewer measures than these tables fails to open). A document can
//! hold several pieces (PriMus's "Stücke"), each with its own score `VOBJ`
//! and staves ([`crate::PriDocument::piece_measure_table`]).
//!
//! Markers are the words `d2 ba d1 ba` ("clear") and `b2 fa b1 fa`
//! ("set"). Offsets are in the current layout unless noted.
//!
//! # `VOBJ`
//!
//! A piece's score `VOBJ` holds, among fields not decoded, its header
//! texts ([`HeaderTexts`]), tempo ([`Tempo`]), staff groups
//! ([`StaffGroups`]) and repeat endings ([`RepeatEnding`]), and ends with
//! the measure table: a `u32` measure count `n`, `n + 1` records (one per
//! measure, then a terminator), and a `u32` staff count. Records vary in
//! length with their lists, so the table is found as the count from which
//! that many records (and the terminator, whose number is `0xFFFF`) reach
//! exactly to the chunk's end.
//!
//! A measure record is [`VOBJ_RECORD_LEN`] bytes with its lists empty:
//!
//! | Offset | Field |
//! |---|---|
//! | +0 | the barline at the start of the record's measure, i.e. the closing barline of the one before ([`Barline`]); the terminator's is the last measure's closing barline |
//! | +3 | time signature, 5 bytes: style ([`TimeStyle`]), numerator, denominator, a composite meter's second numerator and denominator (`4, 4` otherwise) |
//! | +11, +12 | key signature, signed fifths (`-1` one flat, `2` two sharps), stored twice (always equal; both set make PriMus draw the key) |
//! | +13, +17 | markers |
//! | +25 | `u32` nominal length in ticks: the time signature's full length, even for a pickup or shortened measure (the actual length is in the voices' `VCBA`) |
//! | +29 | a byte absent in the old layout |
//! | +30 | `u16` displayed measure number (`0xFFFF` in the terminator) |
//! | +32 | `2` when the measure's closing barline isn't normal, else `0` |
//! | +33 | `1` on a measure continuing the one before under the same number (as after a mid-measure repeat) |
//! | +48 | a set marker where the number is printed, else a clear one |
//! | +52 | the number as NUL-padded text, 5 bytes |
//! | +65 | the record lists: column spacing, playback jumps, rehearsal-mark number ([`ColumnSpace`], [`RehearsalMark`]) |
//! | +73 | with the lists empty: the object list — a `u32` count, then the objects above the score |
//! | last 4 | not decoded |
//!
//! Other bytes are identical across all records of PriMus's templates. The
//! terminator's lists are laid out like a measure record's and hold the
//! end of the piece's playback jumps.
//!
//! Barline codes: `0` normal, `1` double, `2` thick-thin, `3` final, `4`
//! thin-thick-thin, `5` start repeat, `6` end repeat, `7` end and start
//! repeat with two thick lines, `8` end and start repeat around one line
//! (the form real files use), `9` invisible, `10` dotted, `11` dashed
//! (`12` draws garbage). Time signature styles: `1` numbers, `2` C, `3` ¢,
//! `7` composite "2/2 + 3/2" (`4` makes PriMus reject the file).
//!
//! # `TUNE`
//!
//! Once per staff: a header, a first unit, `n` measure units, then a tail.
//!
//! - **Header**: a `u32` string count and one MIDI pitch byte per string
//!   (a tablature staff's tuning, `40 45 50 55 59 64` for a guitar; count
//!   `0` on other staves), a `u32` count of 8-byte entries (`1` in the
//!   templates), the entries and 2 more bytes — 18 bytes in the templates.
//! - **First unit**: starts with three markers (two in the old layout);
//!   41 bytes in the templates, longer on some staves (the note colours
//!   of the Boomwhacker examples lengthen it). It ends where
//!   the first measure unit starts, and holds measure 0's time signature
//!   (the same five bytes as `VOBJ`, starting 17 bytes before its end) and
//!   its key byte (the last byte).
//! - **Measure units**, [`TUNE_UNIT_LEN`] bytes with an empty object list.
//!   Unit `k` holds measure `k`'s staff objects, then the barline closing
//!   measure `k` and measure `k + 1`'s time signature and key byte; the
//!   last unit holds the final barline and the last measure's signatures
//!   again. The tail starts with three markers too. Fields after the
//!   object list move with its length:
//!
//! | Offset | Field |
//! |---|---|
//! | +0 | three markers (set markers among them where the unit flags something) |
//! | +25 | the object list: a `u32` count, then the objects belonging to this staff |
//! | +30 | the barline code (as `VOBJ` +0 of the next measure) |
//! | +31 | time signature, 5 bytes as in `VOBJ` |
//! | +39 | a set marker where the time signature differs from the previous measure's (PriMus then draws the change), else clear |
//! | +47 | key byte (signed fifths) |
//!
//! The key bytes are written with the score's key in PriMus's templates,
//! but real files don't follow the score's key or a staff's transposition
//! there (`-1` in about half), so they are not a per-staff key; left at an
//! old key in the last unit, PriMus draws a stray key change after the
//! final barline.
//!
//! # `FORM`
//!
//! The system layout: a `u32` system count `s`, a `u32` (`0` in all but
//! two files seen), then `s` `u32` measures-per-system counts summing to
//! `n`.
//!
//! # Measure objects
//!
//! An object list's entries each start with a `u32` type:
//!
//! - `0`, a **symbol**: 35 bytes; kinds as on notes (dynamics in real
//!   files).
//! - `1`, a **graphic**, with a `u32` kind at +4: a line (60 bytes, 51 in
//!   the old layout: the kind and two points); a picture (kind `9`: 78
//!   bytes plus its file name, whose length is at +56); a button (kind
//!   `15`: 68 bytes plus a PriMus command such as `StartPlayOrStop`, run
//!   when it is clicked, whose length is at +58).
//! - `3`, a **text** (75 bytes plus 3 per character): free texts
//!   ([`MeasureText`]), rehearsal letters ([`RehearsalMark`]) and
//!   metronome marks ([`TempoMark`]), told apart by paragraph style.
//!
//! # Old layout
//!
//! Many of the example scores PriMus ships use tables one byte shorter per
//! record: an 80-byte `VOBJ` record lacks the byte at +29 (every later
//! offset is one less), a `TUNE` measure unit is 47 bytes (every offset
//! from +24 one less: object list at +24, barline at +29), and the first
//! unit is 31 bytes with two markers. Reading tries the current layout
//! first; time signatures, keys and nominal lengths read alike in both.
//! Changing measure tables (resizing, the text and list writers) is only
//! done in the current layout and in documents with one piece; every
//! template is both.

mod header;
mod lists;
mod repeats;
mod resize;
mod staff_groups;
mod tempo;
#[cfg(test)]
mod tests;
mod texts;

pub use header::*;
pub use lists::*;
pub use repeats::*;
pub(crate) use resize::*;
pub use staff_groups::*;
pub use tempo::*;
pub use texts::*;

use crate::markers;

/// Length of a `VOBJ` measure record (with nothing in its lists).
pub const VOBJ_RECORD_LEN: usize = 81;

/// Length of a `TUNE` measure unit (with nothing in its object list).
pub const TUNE_UNIT_LEN: usize = 48;

/// A `TUNE` header with one 8-byte entry, as in every template.
#[cfg(test)]
pub(super) const TUNE_HEADER_LEN: usize = 18;

/// Where a `TUNE` header holds its entry count, in a staff without
/// strings.
#[cfg(test)]
pub(super) const TUNE_HEADER_COUNT: usize = 4;

/// Most strings a tablature staff's `TUNE` header is taken to tune.
pub(super) const MAX_STRINGS: usize = 16;

/// Length of a `TUNE` first unit in every template.
#[cfg(test)]
pub(super) const TUNE_FIRST_UNIT_LEN: usize = 41;

#[cfg(test)]
pub(super) const TUNE_FIRST_SIGNATURE: usize = TUNE_FIRST_UNIT_LEN - TUNE_FIRST_SIGNATURE_FROM_END;

#[cfg(test)]
pub(super) const TUNE_FIRST_KEY: usize = TUNE_FIRST_UNIT_LEN - 1;

/// Where a `TUNE` unit holds the time signature's numerator (its style
/// byte is just before): first unit (counted back from its end, which
/// varies), measure unit.
pub(super) const TUNE_FIRST_SIGNATURE_FROM_END: usize = 16;

pub(super) const TUNE_SIGNATURE: usize = 32;

/// Where a measure unit marks a time signature change to be drawn:
/// [`markers::SET`] instead of [`markers::CLEAR`].
pub(super) const TUNE_SHOW_SIGNATURE: std::ops::Range<usize> = 39..43;

/// Where a measure unit holds a [`Barline`] code: the closing barline of
/// the measure whose objects it holds.
pub(super) const TUNE_BARLINE: usize = 30;

/// Where a measure unit holds its key byte (signed fifths): its last
/// byte, as in the first unit.
pub(super) const TUNE_KEY: usize = TUNE_UNIT_LEN - 1;

/// Where the time signature's five bytes start: style, numerator,
/// denominator, and a composite meter's second numerator and denominator.
pub(super) const TIME: usize = 3;

/// A `VOBJ` record's key signature, as signed fifths (stored twice, here
/// and at the next byte).
pub(super) const KEY: usize = 11;

/// A `VOBJ` record's nominal length in ticks (`u32`).
pub(super) const TICKS: usize = 25;

/// The barline at the start of the record's measure (the end of the one
/// before), a [`Barline`] code; the record's `SPECIAL_END` byte is `2` when
/// its own measure's closing barline isn't normal.
pub(super) const BARLINE: usize = 0;

pub(super) const SPECIAL_END: usize = 32;

/// `1` on a measure continuing the one before (it takes the same number).
pub(super) const CONTINUES: usize = 33;

/// A `VOBJ` record's displayed number (`u16`), and the same as NUL-padded
/// text.
pub(super) const NUMBER: usize = 30;

pub(super) const LABEL: std::ops::Range<usize> = 52..57;

/// The two layouts of the measure tables: the current one, and an older
/// one a byte shorter per `VOBJ` record (no byte +29) and `TUNE` measure
/// unit (offsets from +24 one less).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Current,
    Old,
}

impl Layout {
    /// A `VOBJ` record offset (as in the current layout) in this layout.
    fn vobj(self, offset: usize) -> usize {
        if self == Layout::Old && offset > 29 {
            offset - 1
        } else {
            offset
        }
    }

    /// A `TUNE` measure unit offset (as in the current layout) in this
    /// layout.
    fn unit(self, offset: usize) -> usize {
        if self == Layout::Old && offset >= 24 {
            offset - 1
        } else {
            offset
        }
    }
}

/// A measure object's type (its first `u32`): a symbol placed in the
/// measure (a dynamic, say), a graphic (a line or a picture) or a text.
pub(super) const OBJECT_SYMBOL: u32 = 0;

pub(super) const OBJECT_GRAPHIC: u32 = 1;

pub(super) const OBJECT_TEXT: u32 = 3;

/// A symbol object's length.
pub(super) const SYMBOL_OBJECT_LEN: usize = 35;

/// A graphic object's length (a line, in the current layout), and a
/// picture's (graphic kind `9`, at +4) without its file name, whose
/// length is at +56.
pub(super) const LINE_OBJECT_LEN: usize = 60;

pub(super) const GRAPHIC_PICTURE: u32 = 9;

pub(super) const PICTURE_OBJECT_BASE_LEN: usize = 78;

pub(super) const PICTURE_NAME_LEN: usize = 56;

/// A button (graphic kind `15`): an area running a PriMus command (such
/// as `StartPlayOrStop`) when clicked; its length without the command,
/// whose length is at +58.
pub(super) const GRAPHIC_BUTTON: u32 = 15;

pub(super) const BUTTON_OBJECT_BASE_LEN: usize = 68;

pub(super) const BUTTON_COMMAND_LEN: usize = 58;

pub(super) fn u32_at(body: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn u16_at(body: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?))
}

/// The measure object at `e` (see [`text_list_len`]): its type and length.
pub(super) fn measure_object(body: &[u8], e: usize, layout: Layout) -> Option<(u32, usize)> {
    let kind = u32_at(body, e)?;
    let len = match kind {
        OBJECT_SYMBOL => SYMBOL_OBJECT_LEN,
        OBJECT_GRAPHIC => match (u32_at(body, e + 4)?, layout) {
            (GRAPHIC_PICTURE, Layout::Current) => {
                let len = u32_at(body, e + PICTURE_NAME_LEN)? as usize;
                if len > MAX_TEXT_LEN {
                    return None;
                }
                PICTURE_OBJECT_BASE_LEN + len
            }
            (GRAPHIC_BUTTON, Layout::Current) => {
                let len = u32_at(body, e + BUTTON_COMMAND_LEN)? as usize;
                if len > MAX_TEXT_LEN {
                    return None;
                }
                BUTTON_OBJECT_BASE_LEN + len
            }
            (GRAPHIC_PICTURE | GRAPHIC_BUTTON, Layout::Old) => return None,
            (_, Layout::Current) => LINE_OBJECT_LEN,
            (_, Layout::Old) => LINE_OBJECT_LEN - 9,
        },
        OBJECT_TEXT => {
            let len = u32_at(body, e + TEXT_LEN)? as usize;
            if len > MAX_TEXT_LEN || u32_at(body, e + TEXT_LEN + 4 + len)? as usize != len {
                return None;
            }
            TEXT_ENTRY_BASE_LEN + 3 * len
        }
        _ => return None,
    };
    body.get(e..e + len).map(|_| (kind, len))
}

/// The objects of the list at `at` — texts, symbols and graphics placed
/// in the measure — as `(start, type, length)`.
pub(super) fn measure_objects(
    body: &[u8],
    at: usize,
    layout: Layout,
) -> Option<Vec<(usize, u32, usize)>> {
    let count = u32_at(body, at)? as usize;
    if count > MAX_TEXTS {
        return None;
    }
    let mut e = at + 4;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let (kind, len) = measure_object(body, e, layout)?;
        out.push((e, kind, len));
        e += len;
    }
    Some(out)
}

/// The length of the object list at `at` — its count and its objects — if
/// one is there.
pub(super) fn text_list_len(body: &[u8], at: usize, layout: Layout) -> Option<usize> {
    let objects = measure_objects(body, at, layout)?;
    Some(objects.last().map_or(4, |&(e, _, len)| e + len - at))
}

/// A `VOBJ` measure record: its range, and where its object list starts.
#[derive(Clone, Debug)]
pub(super) struct VobjRecord {
    pub(super) range: std::ops::Range<usize>,
    pub(super) objects: usize,
}

/// A `VOBJ` body's measure table: the offset of its count, each record
/// (the measures', then the terminator's) and its layout.
pub(super) struct VobjTable {
    pub(super) count_at: usize,
    pub(super) records: Vec<VobjRecord>,
    pub(super) layout: Layout,
}

/// The measure table of a `VOBJ` body. Records vary in length with what
/// their lists hold, so the table is where a count is followed by that
/// many records (and a terminator) reaching exactly to the chunk's end —
/// in the current layout, or else in the old one.
pub(super) fn vobj_records(body: &[u8]) -> Option<VobjTable> {
    [Layout::Current, Layout::Old]
        .into_iter()
        .find_map(|layout| {
            (0..body.len().saturating_sub(4 + VOBJ_RECORD_LEN))
                .find_map(|count_at| vobj_records_at(body, count_at, layout))
        })
}

/// Where the object list of the `VOBJ` record at `at` starts, past its
/// other lists (see [`record_lists`]).
pub(super) fn vobj_objects_at(body: &[u8], at: usize, layout: Layout) -> Option<usize> {
    Some(record_lists(body, at, layout)?.1)
}

/// The measure table, if its count is at `count_at` — see [`vobj_records`].
pub(super) fn vobj_records_at(body: &[u8], count_at: usize, layout: Layout) -> Option<VobjTable> {
    let n = u32_at(body, count_at)? as usize;
    if n == 0 || n > 10_000 || !markers::is_marker(body.get(count_at + 4 + 13..count_at + 4 + 17)?)
    {
        return None;
    }
    let mut at = count_at + 4;
    let mut records = Vec::with_capacity(n + 1);
    for _ in 0..=n {
        let rec = body.get(at..at + 21)?;
        if !markers::is_marker(&rec[13..17]) || !markers::is_marker(&rec[17..21]) {
            return None;
        }
        let objects = vobj_objects_at(body, at, layout)?;
        let end = objects + text_list_len(body, objects, layout)? + 4;
        records.push(VobjRecord {
            range: at..end,
            objects,
        });
        at = end;
    }
    let terminator = &body[records[n].range.clone()];
    let number = layout.vobj(NUMBER);
    (at + 4 == body.len() && terminator.get(number..number + 2)? == [0xff, 0xff]).then_some(
        VobjTable {
            count_at,
            records,
            layout,
        },
    )
}

/// How a time signature is drawn: the style byte before its numerator
/// (`1`, `2`, `3`, `7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeStyle {
    /// Numerator over denominator.
    Numeric,
    /// The C symbol ("common time").
    Common,
    /// The ¢ symbol ("alla breve").
    Cut,
    /// Two meters side by side, "2/2 + 3/2" — the measures may be either
    /// (or anything up to their sum, which is the nominal length).
    Composite { numerator: u8, denominator: u8 },
    /// Any other code (read only: `4` makes PriMus reject the file).
    Other(u8),
}

/// A measure's time signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub style: TimeStyle,
}

impl TimeSignature {
    /// `numerator/denominator`, drawn as numbers.
    pub fn new(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
            style: TimeStyle::Numeric,
        }
    }

    /// 4/4 drawn as C.
    pub fn common() -> TimeSignature {
        TimeSignature {
            style: TimeStyle::Common,
            ..TimeSignature::new(4, 4)
        }
    }

    /// 2/2 drawn as ¢.
    pub fn cut() -> TimeSignature {
        TimeSignature {
            style: TimeStyle::Cut,
            ..TimeSignature::new(2, 2)
        }
    }

    /// `n1/d1 + n2/d2`.
    pub fn composite(n1: u8, d1: u8, n2: u8, d2: u8) -> TimeSignature {
        TimeSignature {
            numerator: n1,
            denominator: d1,
            style: TimeStyle::Composite {
                numerator: n2,
                denominator: d2,
            },
        }
    }

    /// A full measure's length in ticks (960 per quarter note) — for a
    /// composite meter, both parts' — if each denominator is a power of
    /// two from 1 to 64.
    pub fn ticks(self) -> Option<u32> {
        let part = |num: u8, den: u8| {
            let den = u32::from(den);
            (den.is_power_of_two() && den <= 64 && num > 0).then(|| u32::from(num) * 3840 / den)
        };
        let first = part(self.numerator, self.denominator)?;
        match self.style {
            TimeStyle::Composite {
                numerator,
                denominator,
            } => Some(first + part(numerator, denominator)?),
            _ => Some(first),
        }
    }

    /// The style code and the second part's bytes, as stored.
    fn style_bytes(self) -> [u8; 3] {
        match self.style {
            TimeStyle::Numeric => [1, 4, 4],
            TimeStyle::Common => [2, 4, 4],
            TimeStyle::Cut => [3, 4, 4],
            TimeStyle::Composite {
                numerator,
                denominator,
            } => [7, numerator, denominator],
            TimeStyle::Other(c) => [c, 4, 4],
        }
    }

    /// Decode the five stored bytes: style, numerator, denominator, and the
    /// second part's numerator and denominator.
    fn from_bytes(b: &[u8]) -> TimeSignature {
        let style = match b[0] {
            1 => TimeStyle::Numeric,
            2 => TimeStyle::Common,
            3 => TimeStyle::Cut,
            7 => TimeStyle::Composite {
                numerator: b[3],
                denominator: b[4],
            },
            c => TimeStyle::Other(c),
        };
        TimeSignature {
            numerator: b[1],
            denominator: b[2],
            style,
        }
    }

    /// Write the five bytes [`TimeSignature::from_bytes`] reads.
    fn write(self, b: &mut [u8]) {
        let [code, n2, d2] = self.style_bytes();
        b[..5].copy_from_slice(&[code, self.numerator, self.denominator, n2, d2]);
    }
}

/// A barline, stored as a code: `0`-`11` in the order of the variants
/// (`Normal` to `Dashed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barline {
    Normal,
    Double,
    /// Thick then thin, as at the start of a section.
    HeavyThin,
    /// Thin then thick, the end of a piece.
    Final,
    ThinHeavyThin,
    RepeatStart,
    RepeatEnd,
    /// End and start repeat, back to back with two thick lines.
    RepeatEndStartHeavy,
    /// End and start repeat around one line — the form real files use.
    RepeatEndStart,
    Invisible,
    Dotted,
    Dashed,
    /// Any other code (read only: `12` draws garbage).
    Other(u8),
}

impl Barline {
    pub fn from_code(code: u8) -> Barline {
        use Barline::*;
        [
            Normal,
            Double,
            HeavyThin,
            Final,
            ThinHeavyThin,
            RepeatStart,
            RepeatEnd,
            RepeatEndStartHeavy,
            RepeatEndStart,
            Invisible,
            Dotted,
            Dashed,
        ]
        .get(usize::from(code))
        .copied()
        .unwrap_or(Other(code))
    }

    pub fn code(self) -> u8 {
        use Barline::*;
        match self {
            Normal => 0,
            Double => 1,
            HeavyThin => 2,
            Final => 3,
            ThinHeavyThin => 4,
            RepeatStart => 5,
            RepeatEnd => 6,
            RepeatEndStartHeavy => 7,
            RepeatEndStart => 8,
            Invisible => 9,
            Dotted => 10,
            Dashed => 11,
            Other(c) => c,
        }
    }
}

/// A measure for [`crate::PriDocument::set_measures`]: its time
/// signature, key signature (signed fifths: `-1` one flat, `2` two sharps)
/// and closing barline — so a repeat starting at measure `k` is
/// [`Barline::RepeatStart`] on measure `k - 1`. PriMus draws key changes
/// with their cancelling naturals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeasureSpec {
    pub time: TimeSignature,
    pub key: i8,
    pub barline: Barline,
}

impl MeasureSpec {
    /// A measure ending in a normal barline.
    pub fn new(time: TimeSignature, key: i8) -> MeasureSpec {
        MeasureSpec {
            time,
            key,
            barline: Barline::Normal,
        }
    }

    /// This measure, ending in `barline`.
    pub fn with_barline(self, barline: Barline) -> MeasureSpec {
        MeasureSpec { barline, ..self }
    }
}

/// A piece's measures, from its measure tables — see
/// [`crate::PriDocument::piece_measure_table`]. The per-measure lists
/// have one entry per measure; `barlines` holds each measure's closing
/// barline, `ticks` its nominal length (its time signature's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasureTable {
    pub time_signatures: Vec<TimeSignature>,
    pub key_signatures: Vec<i8>,
    pub barlines: Vec<Barline>,
    pub ticks: Vec<u32>,
    pub texts: Vec<MeasureText>,
    /// `None` if the list wasn't found (as in older files).
    pub repeat_endings: Option<Vec<RepeatEnding>>,
    pub rehearsal_marks: Vec<RehearsalMark>,
    pub column_spaces: Vec<ColumnSpace>,
    /// Per measure, then for the end of the piece, as stored (see
    /// [`NO_JUMP`]); older files and later pieces of a document may have
    /// none.
    pub playback_jumps: Vec<Vec<i16>>,
}

/// Each measure's closing barline from a `VOBJ` body's measure table (the
/// code at the start of the next record, the terminator's for the last).
pub(crate) fn vobj_barlines(body: &[u8]) -> Option<Vec<Barline>> {
    let records = vobj_records(body)?.records;
    Some(
        records[1..]
            .iter()
            .map(|r| Barline::from_code(body[r.range.start + BARLINE]))
            .collect(),
    )
}

/// Each measure's time signature from a `VOBJ` body's measure table.
pub(crate) fn vobj_time_signatures(body: &[u8]) -> Option<Vec<TimeSignature>> {
    let records = vobj_records(body)?.records;
    Some(
        records[..records.len() - 1]
            .iter()
            .map(|r| TimeSignature::from_bytes(&body[r.range.start + TIME..]))
            .collect(),
    )
}

/// Each measure's key signature from a `VOBJ` body's measure table, as
/// signed fifths.
pub(crate) fn vobj_keys(body: &[u8]) -> Option<Vec<i8>> {
    let records = vobj_records(body)?.records;
    Some(
        records[..records.len() - 1]
            .iter()
            .map(|r| body[r.range.start + KEY] as i8)
            .collect(),
    )
}

/// The measure count in a `VOBJ` body's measure table.
pub(crate) fn vobj_measure_count(body: &[u8]) -> Option<usize> {
    vobj_records(body).map(|t| t.records.len() - 1)
}

/// Each measure's nominal length in ticks (its time signature's) from a
/// `VOBJ` body's measure table.
pub(crate) fn vobj_measure_ticks(body: &[u8]) -> Option<Vec<u32>> {
    let records = vobj_records(body)?.records;
    records[..records.len() - 1]
        .iter()
        .map(|r| u32_at(body, r.range.start + TICKS))
        .collect()
}
