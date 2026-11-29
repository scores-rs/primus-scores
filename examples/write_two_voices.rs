//! Creates a new `.pri` file with two voices on one staff: the template's
//! voice and one added with [`primus_scores::PriDocument::add_voice`] —
//! the first with its stems up, the second down.
//!
//! Usage: `cargo run --example write_two_voices -- <template.pri> <out.pri>`
use primus_scores::PriFile;
use primus_scores::measures::{MeasureSpec, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let doc = &mut file.document;
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    let h = |step: u8| Element::Note(Note::new(step, 0, Value::HALF));
    // An upper line in quarters, a lower one in halves (steps: 35 = C4).
    let upper = vec![
        Measure {
            ticks: 3840,
            elements: vec![q(42), q(41), q(40), q(39)],
        },
        Measure {
            ticks: 3840,
            elements: vec![q(40), q(41), h(42)],
        },
    ];
    let lower = vec![
        Measure {
            ticks: 3840,
            elements: vec![h(35), h(36)],
        },
        Measure {
            ticks: 3840,
            elements: vec![h(37), h(35)],
        },
    ];
    doc.set_measures(&[MeasureSpec::new(TimeSignature::new(4, 4), 0); 2], 2)
        .expect("measures");
    let staff = doc.voice_instrument(0).expect("staff");
    let second = doc.add_voice(staff).expect("add voice");
    doc.write_voice(0, &upper).expect("upper");
    doc.write_voice(second, &lower).expect("lower");
    let empty: Vec<Measure> = (0..2)
        .map(|_| Measure {
            ticks: 3840,
            elements: vec![],
        })
        .collect();
    for v in 0..doc.voice_count() {
        if v != 0 && v != second {
            doc.write_voice(v, &empty).unwrap();
        }
    }
    doc.set_title("Zwei Stimmen");
    file.save(output).expect("write");
    let back = PriFile::open(output).unwrap();
    for v in 0..back.document.voice_count() {
        println!(
            "voice {v}: staff {:?}, stems {:?}, {} notes",
            back.document.voice_instrument(v),
            back.document.voice_stems(v),
            back.document.voice_notes(v).unwrap().len()
        );
    }
}
