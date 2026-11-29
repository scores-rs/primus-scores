//! Creates a new `.pri` file from a template (e.g. one of PriMus's own
//! `Vorlagen`): gives it as many measures as the melody needs, writes the
//! melody into the first voice, empties every other voice, and sets the
//! title — see [`primus_scores::writer`].
//!
//! Usage: `cargo run --example write_melody -- <template.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::PriFile;
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");

    // "Alle meine Entchen", with a tie, eighths and a rest thrown in.
    let n = |step: u8, value: Value| Element::Note(Note::new(step, 0, value));
    let (q, h, w) = (Value::QUARTER, Value::HALF, Value::WHOLE);
    let mut tied = Note::new(39, 0, q);
    tied.tie_to_next = true;
    let (c, d, e, f, g, a) = (35, 36, 37, 38, 39, 40);
    let measure = |elements: Vec<Element>| Measure {
        ticks: 3840,
        elements,
    };
    let melody = vec![
        measure(vec![n(c, q), n(d, q), n(e, q), n(f, q)]),
        measure(vec![n(g, h), Element::Note(tied), n(g, q)]),
        measure(vec![
            n(a, q),
            n(a, q),
            n(a, Value::EIGHTH),
            n(a, Value::EIGHTH),
            n(a, q),
        ]),
        measure(vec![n(g, h.dotted()), Element::Rest(q)]),
        measure(vec![n(a, q), n(a, q), n(a, q), n(a, q)]),
        measure(vec![n(g, w)]),
        measure(vec![n(f, q), n(f, q), n(f, q), n(f, q)]),
        measure(vec![n(e, h), n(e, h)]),
        measure(vec![n(d, q), n(d, q), n(d, q), n(d, q)]),
        measure(vec![n(c, w)]),
    ];
    let empty: Vec<Measure> = melody
        .iter()
        .map(|m| Measure {
            ticks: m.ticks,
            elements: vec![],
        })
        .collect();

    let doc = &mut file.document;
    let mut specs = [MeasureSpec::new(TimeSignature::new(4, 4), 0); 10];
    specs[9] = specs[9].with_barline(Barline::Final);
    doc.set_measures(&specs, 4).expect("set measures");
    doc.write_voice(0, &melody).expect("write voice 0");
    for v in 1..doc.voice_count() {
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Alle meine Entchen");
    file.save(output).expect("write output");

    // Read it back.
    let back = PriFile::open(output).unwrap();
    let notes = back.document.voice_notes(0).unwrap();
    println!(
        "wrote {output}: title {:?}, {:?} measures, voice 0 has {} notes {:?}, {} rests, ties {:?}",
        back.document.title(),
        back.document.measure_table_count(),
        notes.len(),
        notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
        back.document.voice_rests(0).unwrap().len(),
        back.document
            .voice_ties(0)
            .unwrap()
            .iter()
            .map(|t| (t.start_note, t.end_note))
            .collect::<Vec<_>>()
    );
}
