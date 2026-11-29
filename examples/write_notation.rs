//! Creates a new `.pri` file showing the notation the writer supports,
//! a measure per topic: slurs (one along its own curve) and articulations,
//! an ottava over a hairpin, a glissando and an arrow between notes, a
//! "cresc." with its continuation line, tremolos, tuplets drawn different
//! ways, a grace note, noteheads and a cue note, a fanned beam, and a pedal
//! bracket.
//!
//! Usage: `cargo run --example write_notation -- <template.pri> <out.pri>`
//! (a one-staff treble template, e.g. PriMus Free's `Singstimme.pri`).
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::span::{LineEnd, LineShape};
use primus_scores::tuplet::{TupletBracket, TupletNumber};
use primus_scores::writer::{Element, ElementRef as At, Grace, Measure, Note, Span, Value};
use primus_scores::{
    FanBeam, NoteDisplay, NoteGraphic, NoteHead, NoteSymbol, NoteText, PriFile, Tremolo,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut file = PriFile::open(&args[1]).expect("read template");
    let doc = &mut file.document;
    let q = Value::QUARTER;
    let note = |step: u8, value: Value| Note::new(step, 0, value);
    let el = Element::Note;
    let quarters = |steps: [u8; 4]| steps.map(|s| el(note(s, q))).to_vec();

    let measures: Vec<Vec<Element>> = vec![
        // 0: slurs and articulations.
        vec![
            el(note(37, q).with_symbols(vec![NoteSymbol::new(0)])), // staccato
            el(note(39, q).with_symbols(vec![NoteSymbol::new(2)])), // accent
            el(note(41, q)),
            el(note(39, q).with_symbols(vec![NoteSymbol::new(46).small()])), // small trill wave
        ],
        // 1: an ottava (the notes as they sound) over a decrescendo.
        quarters([46, 48, 49, 47]),
        // 2: a glissando, then an arrow from note to note.
        vec![
            el(note(35, q).with_glissando(NoteGraphic::glissando(LineShape::Wave))),
            el(note(42, q)),
            el(note(38, q)),
            el(note(41, q)),
        ],
        // 3: "cresc." and its continuation line.
        vec![
            el(note(37, q).with_texts(vec![NoteText::below("cresc.")])),
            el(note(38, q)),
            el(note(39, q)),
            el(note(40, q)),
        ],
        // 4: tremolos — single notes, then two halves alternating.
        vec![
            el(note(39, q).with_tremolo(Tremolo::single(2))),
            el(note(39, q).with_tremolo(Tremolo::single(3))),
            el(note(35, Value::HALF).with_tremolo(Tremolo::alternating(3))),
            el(note(39, Value::HALF).with_tremolo(Tremolo::alternating(3))),
        ],
        // 5: a triplet showing its ratio, a quintuplet, a half note.
        [37, 39, 41]
            .map(|s| el(note(s, Value::EIGHTH.triplet())))
            .into_iter()
            .chain([35, 36, 37, 38, 39].map(|s| el(note(s, Value::SIXTEENTH.tuplet(4, 5)))))
            .chain([el(note(40, Value::HALF))])
            .collect(),
        // 6: a grace note, noteheads, a cue-size note.
        vec![
            Element::Grace(Grace::note(38, 0, Value::EIGHTH).slashed()),
            el(note(37, q)),
            el(note(39, q).with_notehead(NoteHead::Cross)),
            el(note(41, q).with_notehead(NoteHead::Diamond)),
            el(note(39, q).with_display(NoteDisplay {
                cue: true,
                ..NoteDisplay::default()
            })),
        ],
        // 7: 32nd notes under one fanned beam (a fan shows over a group PriMus
        // beams itself).
        (0..16)
            .map(|k| el(note(37 + (k % 4) as u8, Value::THIRTY_SECOND)))
            .chain([el(note(39, Value::HALF))])
            .collect(),
        // 8: a pedal bracket over two halves.
        vec![el(note(35, Value::HALF)), el(note(39, Value::HALF))],
    ];
    let spans = [
        Span::slur(At::new(0, 0), At::new(0, 1)),
        Span::slur(At::new(0, 2), At::new(0, 3)).with_curve([
            (0, -1000),
            (200, -1400),
            (-200, -1400),
            (0, -1000),
        ]),
        Span::ottava(At::new(1, 0), At::new(1, 3), 1),
        Span::decrescendo(At::new(1, 0), At::new(1, 3)),
        Span::line(
            At::new(2, 2),
            At::new(2, 3),
            LineShape::Straight { dashes: 0 },
            LineEnd::FilledArrow,
        ),
        Span::horizontal_line(
            At::new(3, 1),
            At::new(3, 3),
            primus_scores::span::SlurLine::Dotted,
            false,
        ),
        Span::tuplet(
            At::new(5, 0),
            At::new(5, 2),
            TupletBracket::Always,
            TupletNumber::Ratio,
        ),
        Span::tuplet(
            At::new(5, 3),
            At::new(5, 7),
            TupletBracket::Always,
            TupletNumber::Count,
        ),
        Span::fan_beam(At::new(7, 0), At::new(7, 15), FanBeam::Opening),
        Span::pedal(At::new(8, 0), At::new(8, 1)),
    ];

    let n = measures.len();
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); n];
    specs[n - 1] = specs[n - 1].with_barline(Barline::Final);
    doc.set_measures(&specs, 3).expect("measures");
    let measures: Vec<Measure> = measures
        .into_iter()
        .map(|elements| Measure {
            ticks: 3840,
            elements,
        })
        .collect();
    doc.write_voice_with_spans(0, &measures, &spans)
        .expect("voice");
    let empty: Vec<Measure> = (0..n)
        .map(|_| Measure {
            ticks: 3840,
            elements: vec![],
        })
        .collect();
    for v in 1..doc.voice_count() {
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Notation");
    file.save(&args[2]).expect("write");
}
