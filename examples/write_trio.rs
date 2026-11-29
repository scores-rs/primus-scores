//! Creates a new string trio from PriMus Free's `Streichtrio.pri` template
//! (violin, viola, cello), giving the viola an alto clef and the cello a
//! bass clef that changes to tenor halfway through measure 2 and back at
//! measure 3 — see [`primus_scores::PriDocument::set_instrument_clef`] and
//! [`primus_scores::PriDocument::set_instrument_clef_changes`] — and a
//! scale in each part.
//!
//! Usage: `cargo run --example write_trio -- <Streichtrio.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};
use primus_scores::{Clef, ClefChange, PriFile};

/// Two measures: a scale up from staff step `from` in quarters, then a
/// whole note an octave above it.
fn scale(from: u8) -> Vec<Measure> {
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    vec![
        Measure {
            ticks: 3840,
            elements: (0..4).map(|i| q(from + i)).collect(),
        },
        Measure {
            ticks: 3840,
            elements: (4..8).map(|i| q(from + i)).collect(),
        },
        Measure {
            ticks: 3840,
            elements: vec![Element::Note(Note::new(from + 7, 0, Value::WHOLE))],
        },
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <Streichtrio.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let doc = &mut file.document;
    assert!(doc.set_instrument_clef(1, Clef::Alto), "viola clef");
    assert!(doc.set_instrument_clef(2, Clef::Bass), "cello clef");
    let changes = [
        ClefChange {
            measure: 1,
            tick: 1920,
            clef: Clef::Tenor,
        },
        ClefChange {
            measure: 2,
            tick: 0,
            clef: Clef::Bass,
        },
    ];
    assert!(
        doc.set_instrument_clef_changes(2, &changes),
        "cello clef changes"
    );
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); 3];
    specs[2] = specs[2].with_barline(Barline::Final);
    doc.set_measures(&specs, 3).expect("set measures");
    // C5, C4 and D3 up (staff steps: C4 = 35).
    for (voice, from) in [(0, 42), (1, 35), (2, 29)] {
        doc.write_voice(voice, &scale(from)).expect("write voice");
    }
    doc.set_title("Clefs");
    file.save(output).expect("write output");

    let back = PriFile::open(output).unwrap();
    for i in 0..back.document.instrument_count() {
        println!(
            "{:?}: {:?}, changes {:?}",
            back.document.instrument_names(i).map(|n| n.long),
            back.document.instrument_clef(i),
            back.document.instrument_clef_changes(i).unwrap()
        );
    }
}
