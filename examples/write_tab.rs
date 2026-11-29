//! Creates a new `.pri` file with a guitar tablature staff (see
//! [`primus_scores::PriDocument::set_instrument_tablature`]): a melody by
//! string and fret, open strings and a C major chord.
//!
//! Usage: `cargo run --example write_tab -- <template.pri> <out.pri>`
use primus_scores::PriFile;
use primus_scores::measures::{MeasureSpec, TimeSignature};
use primus_scores::writer::{Chord, Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut file = PriFile::open(&args[1]).expect("read template");
    let doc = &mut file.document;
    let t = |string: u8, fret: u8| Element::Note(Note::tab(string, fret, Value::QUARTER));
    let measures = [
        Measure {
            ticks: 3840,
            elements: vec![t(5, 3), t(5, 4), t(4, 5), t(5, 4)],
        },
        Measure {
            ticks: 3840,
            elements: vec![t(0, 0), t(1, 0), t(2, 0), t(3, 2)],
        },
        Measure {
            ticks: 3840,
            elements: vec![Element::Chord(Chord::tab(
                Value::WHOLE,
                &[(1, 3), (2, 2), (3, 0), (4, 1), (5, 0)],
            ))],
        },
    ];
    doc.set_measures(&[MeasureSpec::new(TimeSignature::new(4, 4), 0); 3], 3)
        .expect("measures");
    assert!(doc.set_instrument_tablature(0, &[40, 45, 50, 55, 59, 64]));
    doc.write_voice(0, &measures).expect("voice");
    for v in 1..doc.voice_count() {
        doc.write_voice(
            v,
            &vec![
                Measure {
                    ticks: 3840,
                    elements: vec![]
                };
                3
            ],
        )
        .unwrap();
    }
    doc.set_title("Tabulatur");
    file.save(&args[2]).expect("write");
    let back = PriFile::open(&args[2]).unwrap();
    let doc = &back.document;
    println!("strings {:?}", doc.instrument_strings(0));
    for (n, t) in doc
        .voice_notes(0)
        .unwrap()
        .iter()
        .zip(doc.voice_tablature(0).unwrap())
    {
        println!("pitch {} {t:?}", n.pitch);
    }
}
