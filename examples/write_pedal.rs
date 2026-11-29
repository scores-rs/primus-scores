//! Creates a new piano piece from PriMus Free's `Klavier.pri` template with
//! sustain-pedal brackets of different lengths in the left hand — see
//! [`primus_scores::writer::Span::pedal`].
//!
//! Usage: `cargo run --example write_pedal -- <Klavier.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::PriFile;
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::writer::{Chord, Element, ElementRef as At, Measure, Note, Span, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <Klavier.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    let chord = |steps: &[u8], value: Value| {
        Element::Chord(Chord::new(
            value,
            &steps.iter().map(|&s| (s, 0)).collect::<Vec<_>>(),
        ))
    };
    // Right hand: a C major arpeggio figure; left hand: C, F, G, C.
    let rh: Vec<Measure> = [
        [42, 44, 46, 44],
        [41, 43, 45, 43],
        [43, 45, 46, 45],
        [42, 44, 46, 49],
    ]
    .iter()
    .map(|m| Measure {
        ticks: 3840,
        elements: m.iter().map(|&s| q(s)).collect(),
    })
    .collect();
    let lh = vec![
        Measure {
            ticks: 3840,
            elements: vec![q(21), q(25), q(28), q(25)],
        },
        Measure {
            ticks: 3840,
            elements: vec![chord(&[24, 28, 31], Value::WHOLE)],
        },
        Measure {
            ticks: 3840,
            elements: vec![
                chord(&[25, 29, 32], Value::HALF),
                chord(&[25, 29, 32], Value::HALF),
            ],
        },
        Measure {
            ticks: 3840,
            elements: vec![chord(&[21, 25, 28], Value::WHOLE)],
        },
    ];
    let doc = &mut file.document;
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); 4];
    specs[3] = specs[3].with_barline(Barline::Final);
    doc.set_measures(&specs, 4).expect("set measures");
    doc.write_voice(0, &rh).expect("right hand");
    // Pedal: one short (two beats), one a whole measure, one over two measures.
    let pedals = [
        Span::pedal(At::new(0, 0), At::new(0, 1)),
        Span::pedal(At::new(1, 0), At::new(1, 0)),
        Span::pedal(At::new(2, 0), At::new(3, 0)),
    ];
    doc.write_voice_with_spans(1, &lh, &pedals)
        .expect("left hand");
    for v in 2..doc.voice_count() {
        let empty: Vec<Measure> = rh
            .iter()
            .map(|m| Measure {
                ticks: m.ticks,
                elements: vec![],
            })
            .collect();
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Pedal");
    file.save(output).expect("write output");
    let back = PriFile::open(output).unwrap();
    println!(
        "wrote {output}: left-hand spans {:?}",
        back.document
            .voice_span_entries(1)
            .unwrap()
            .iter()
            .map(primus_scores::SpanEntry::note_refs)
            .collect::<Vec<_>>()
    );
}
