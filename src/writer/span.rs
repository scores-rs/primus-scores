//! Marks between elements of a voice being written (slurs, hairpins,
//! lines, ottavas, pedal brackets), plus tuplet display and fanned beams,
//! as passed to [`crate::PriDocument::write_voice_with_spans`].

/// A mark over a stretch of a voice being written, from the element at
/// `start` to the one at `end` (both included; the same element for a mark
/// on a single note), passed to
/// [`crate::PriDocument::write_voice_with_spans`]. Both ends must be notes,
/// chords or grace notes, `end` not before `start`. Most kinds become
/// `SPAN` entries; [`Span::tuplet`] goes into the voice's `TUPL` chunk and
/// [`Span::fan_beam`] into its `BEAM` chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub kind: SpanKind,
    pub start: ElementRef,
    pub end: ElementRef,
}

impl Span {
    /// A slur, placed and curved by PriMus.
    pub fn slur(start: ElementRef, end: ElementRef) -> Span {
        Span {
            kind: SpanKind::Slur,
            start,
            end,
        }
    }

    /// This slur drawn dotted.
    pub fn dotted(self) -> Span {
        Span {
            kind: SpanKind::DottedSlur,
            ..self
        }
    }

    /// This slur drawn dashed.
    pub fn dashed(self) -> Span {
        Span {
            kind: SpanKind::DashedSlur,
            ..self
        }
    }

    /// This slur drawn along a curve of its own rather than PriMus's: a
    /// cubic Bézier curve through `points[0]` and `points[3]`, pulled
    /// towards `points[1]` and `points[2]`, each `(x, y)` — the first two
    /// from the start note, the last two from the end note, `y` from the
    /// staff's bottom line (88 per step, negative up); read back with
    /// [`crate::span::SpanEntry::slur_curve`]. `[(0, -1000), (300, -1500),
    /// (-300, -1500), (0, -1000)]` arches over a staff. Not a slur:
    /// unchanged.
    pub fn with_curve(self, points: [(i32, i32); 4]) -> Span {
        let line = match self.kind {
            SpanKind::Slur => crate::span::SlurLine::Solid,
            SpanKind::DottedSlur => crate::span::SlurLine::Dotted,
            SpanKind::DashedSlur => crate::span::SlurLine::Dashed,
            SpanKind::CurvedSlur { line, .. } => line,
            _ => return self,
        };
        Span {
            kind: SpanKind::CurvedSlur { line, points },
            ..self
        }
    }

    /// A line from `start`'s note to `end`'s, of `shape`, ending in
    /// `end_marker` (a paid-edition object).
    pub fn line(
        start: ElementRef,
        end: ElementRef,
        shape: crate::span::LineShape,
        end_marker: crate::span::LineEnd,
    ) -> Span {
        Span {
            kind: SpanKind::Line(shape, end_marker),
            start,
            end,
        }
    }

    /// A crescendo hairpin (opening).
    pub fn crescendo(start: ElementRef, end: ElementRef) -> Span {
        Span {
            kind: SpanKind::Crescendo,
            start,
            end,
        }
    }

    /// A decrescendo hairpin (closing).
    pub fn decrescendo(start: ElementRef, end: ElementRef) -> Span {
        Span {
            kind: SpanKind::Decrescendo,
            start,
            end,
        }
    }

    /// How the tuplet from `start` to `end` (notes with a
    /// [`super::Value::tuplet`] value) is drawn: its bracket and number
    /// ("3:2" in a bracket, or no bracket although unbeamed). Without one,
    /// PriMus draws the count, with a bracket unless the notes are beamed.
    /// Stored in the voice's `TUPL` chunk ([`crate::tuplet::TupletRecord`]),
    /// not as a `SPAN` entry.
    pub fn tuplet(
        start: ElementRef,
        end: ElementRef,
        bracket: crate::tuplet::TupletBracket,
        number: crate::tuplet::TupletNumber,
    ) -> Span {
        Span {
            kind: SpanKind::Tuplet {
                bracket,
                number,
                small_number: false,
            },
            start,
            end,
        }
    }

    /// The beam over the notes from `start` to `end` fanned ("feathered":
    /// its secondary beams spreading out or closing in; a paid-edition
    /// feature). Only shows where PriMus beams exactly those notes itself,
    /// e.g. a group of 16ths within a beat. Stored in the voice's `BEAM`
    /// chunk, not as a `SPAN` entry.
    pub fn fan_beam(start: ElementRef, end: ElementRef, fan: crate::FanBeam) -> Span {
        Span {
            kind: SpanKind::FanBeam(fan),
            start,
            end,
        }
    }

    /// This tuplet's number drawn small (see [`Span::tuplet`]); others
    /// unchanged.
    pub fn small_number(self) -> Span {
        match self.kind {
            SpanKind::Tuplet {
                bracket, number, ..
            } => Span {
                kind: SpanKind::Tuplet {
                    bracket,
                    number,
                    small_number: true,
                },
                ..self
            },
            _ => self,
        }
    }

    /// A horizontal line from `start` to `end` (the continuation line of a
    /// "cresc." or "rit.", usually [`crate::span::SlurLine::Dotted`]; or
    /// solid or dashed), clear of the notes below them or, `above`, over
    /// them. One on a single note runs a note's width past it.
    pub fn horizontal_line(
        start: ElementRef,
        end: ElementRef,
        style: crate::span::SlurLine,
        above: bool,
    ) -> Span {
        Span {
            kind: SpanKind::HorizontalLine { style, above },
            start,
            end,
        }
    }

    /// An ottava line over the notes from `start` to `end`, `octaves`
    /// up (`1` "8va", `2` "15ma") or down (`-1` "8vb", `-2` "15mb"), with a
    /// dashed bracket (a paid-edition object). Give the notes as they
    /// sound: PriMus draws them shifted by the ottava.
    pub fn ottava(start: ElementRef, end: ElementRef, octaves: i8) -> Span {
        Span {
            kind: SpanKind::Ottava { octaves },
            start,
            end,
        }
    }

    /// A sustain-pedal bracket: "Ped." under `start` and a line to the
    /// release at `end`. To hold the pedal through a measure, end it on the
    /// next measure's first note; `start == end` draws "Ped." with the
    /// release right after it. For pedal signs without a line, use
    /// [`crate::NoteSymbol`]s (kinds 59-61).
    pub fn pedal(start: ElementRef, end: ElementRef) -> Span {
        Span {
            kind: SpanKind::Pedal,
            start,
            end,
        }
    }
}

/// What a [`Span`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanKind {
    Slur,
    /// A slur drawn dotted (a paid-edition style).
    DottedSlur,
    /// A slur drawn dashed (a paid-edition style).
    DashedSlur,
    /// A slur along a curve of its own ([`Span::with_curve`]).
    CurvedSlur {
        line: crate::span::SlurLine,
        points: [(i32, i32); 4],
    },
    Crescendo,
    Decrescendo,
    /// A sustain-pedal bracket.
    Pedal,
    /// A fanned beam ([`Span::fan_beam`]).
    FanBeam(crate::FanBeam),
    /// How a tuplet is drawn ([`Span::tuplet`]).
    Tuplet {
        bracket: crate::tuplet::TupletBracket,
        number: crate::tuplet::TupletNumber,
        small_number: bool,
    },
    /// A horizontal line, dotted, dashed or solid, under or over the notes.
    HorizontalLine {
        style: crate::span::SlurLine,
        above: bool,
    },
    /// An ottava line (a paid-edition object) shifting the notes it spans
    /// `octaves` up (drawn above them) or down (below).
    Ottava {
        octaves: i8,
    },
    /// A line from one note to another (a paid-edition object: arrows,
    /// kinked "lift" lines, waves); read back with
    /// [`crate::span::SpanEntry::note_line`].
    Line(crate::span::LineShape, crate::span::LineEnd),
}

/// An element of a voice being written: element `element` (from 0) of
/// measure `measure` (from 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementRef {
    pub measure: usize,
    pub element: usize,
}

impl ElementRef {
    /// Element `element` of measure `measure`, both from 0.
    pub fn new(measure: usize, element: usize) -> ElementRef {
        ElementRef { measure, element }
    }
}

/// `span`'s `SPAN` entry between the records `start` and `end`, stamped
/// `timestamp`, in the shape PriMus Free saves a freshly drawn one: a
/// slur's curve and a hairpin's opening and length at the fixed defaults
/// PriMus lays out from the notes. Only a chunk's first entry carries the
/// leading field (a lone unprefixed entry crashes PriMus).
pub(crate) fn encode_span(
    span: &Span,
    start: u32,
    end: u32,
    timestamp: u32,
    first: bool,
    line_offsets: [i32; 4],
) -> crate::span::SpanEntry {
    use crate::span::{HairpinDirection, RawSpanEntry, SpanEntry, SpanRecord};
    let direction = match span.kind {
        SpanKind::Slur
        | SpanKind::DottedSlur
        | SpanKind::DashedSlur
        | SpanKind::CurvedSlur { .. } => {
            let mut raw = Vec::with_capacity(42);
            if first {
                raw.extend_from_slice(&[0; 4]);
            }
            for v in [timestamp, 0, start, end] {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            raw.extend_from_slice(&[0; 12]);
            raw.extend_from_slice(&[0xff; 4]);
            // Point count 4, the curve flag, the style PriMus Free gives a
            // new slur (`ff`: placed automatically), then the line style.
            let (line, curve) = match span.kind {
                SpanKind::DottedSlur => (1, None),
                SpanKind::DashedSlur => (2, None),
                SpanKind::CurvedSlur { line, points } => (
                    match line {
                        crate::span::SlurLine::Solid => 0,
                        crate::span::SlurLine::Dotted => 1,
                        crate::span::SlurLine::Dashed => 2,
                    },
                    Some(points),
                ),
                _ => (0, None),
            };
            // With a curve, the extension flag and its 4 points.
            raw.extend_from_slice(&[0x00, 0x00, 0x04, u8::from(curve.is_some()), 0xff, line]);
            if let Some(points) = curve {
                raw.extend(crate::span::encode_slur_curve(&points));
            }
            return SpanEntry::Other(RawSpanEntry { raw });
        }
        SpanKind::Pedal => {
            let mut raw = Vec::with_capacity(68);
            if first {
                raw.extend_from_slice(&[0; 4]);
            }
            for v in [timestamp, 4, start, end] {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            raw.extend_from_slice(&[0; 12]);
            raw.extend_from_slice(&[0xff; 4]);
            raw.extend_from_slice(&[0; 6]);
            // Layout values from a bracket drawn in PriMus Free.
            raw.extend_from_slice(&[0x66, 0x02, 0, 0, 0x66, 0x02, 0, 0]);
            raw.extend_from_slice(&[
                0xd2, 0xba, 0xd1, 0xba, 0x03, 0x01, 0, 0, 0, 0, 0xf5, 0, 0, 0, 0, 0, 0, 0,
            ]);
            return SpanEntry::Other(RawSpanEntry { raw });
        }
        SpanKind::HorizontalLine { style, .. } => {
            let mut raw = Vec::with_capacity(63);
            if first {
                raw.extend_from_slice(&[0; 4]);
            }
            let [y, x1, x2, _] = line_offsets;
            let line = crate::span::HorizontalLine {
                style,
                y,
                y2: y,
                x1,
                x2,
            };
            raw.extend(crate::span::encode_horizontal_line(
                timestamp, start, end, &line,
            ));
            return SpanEntry::Other(RawSpanEntry { raw });
        }
        SpanKind::Ottava { octaves } => {
            let mut raw = Vec::with_capacity(57);
            if first {
                raw.extend_from_slice(&[0; 4]);
            }
            for v in [timestamp, 1, start, end] {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            raw.extend_from_slice(&[0; 12]);
            raw.extend_from_slice(&[0xff; 4]);
            raw.extend_from_slice(&[0; 6]);
            // The octaves, then a byte always `1` (PriMus rejects `0`/`2`).
            raw.extend_from_slice(&[octaves as u8, 0, 1]);
            for v in line_offsets {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            return SpanEntry::Other(RawSpanEntry { raw });
        }
        SpanKind::Line(shape, line_end) => {
            let mut raw = Vec::with_capacity(79);
            if first {
                raw.extend_from_slice(&[0; 4]);
            }
            raw.extend(crate::span::encode_note_line(
                timestamp,
                start,
                end,
                shape,
                line_end,
                line_offsets,
            ));
            return SpanEntry::Other(RawSpanEntry { raw });
        }
        SpanKind::Crescendo => HairpinDirection::Crescendo,
        SpanKind::Decrescendo => HairpinDirection::Decrescendo,
        // Written into the voice's TUPL / BEAM chunk, never as an entry.
        SpanKind::Tuplet { .. } | SpanKind::FanBeam(_) => {
            unreachable!("tuplet displays and fanned beams aren't SPAN entries")
        }
    };
    SpanEntry::Hairpin(SpanRecord {
        leading_field: first.then_some(0),
        compact_gap: false,
        timestamp,
        start_note_ref: start,
        end_note_ref: end,
        direction,
        unknown_20_31: [0; 12],
        unknown_32_35: [0xff; 4],
        byte_42: 0xcf,
        unknown_49_56: [0xd2, 0, 0, 0, 0xd2, 0, 0, 0],
        unknown_57_61: [0; 5],
        width: 0x21d,
    })
}
