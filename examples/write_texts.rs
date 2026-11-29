//! Creates a new piano piece from PriMus Free's `Klavier.pri` template
//! with free texts in its measures — above the score, and below each
//! staff — see [`primus_scores::PriDocument::set_measure_texts`] —, two
//! rehearsal marks ([`primus_scores::PriDocument::set_rehearsal_marks`])
//! and extra room before a note column
//! ([`primus_scores::PriDocument::set_column_spaces`]).
//!
//! Usage: `cargo run --example write_texts -- <Klavier.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::PriFile;
use primus_scores::measures::{Barline, MeasureSpec, MeasureText, RehearsalMark, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <Klavier.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    let scale = |from: u8| -> Vec<Measure> {
        (0..4)
            .map(|m| Measure {
                ticks: 3840,
                elements: (0..4).map(|k| q(from + ((m * 4 + k) % 8) as u8)).collect(),
            })
            .collect()
    };
    let doc = &mut file.document;
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); 4];
    specs[3] = specs[3].with_barline(Barline::Final);
    doc.set_measures(&specs, 4).expect("set measures");
    doc.write_voice(0, &scale(42)).expect("right hand");
    doc.write_voice(1, &scale(21)).expect("left hand");
    let texts = [
        MeasureText::above(0, "Andante"),
        MeasureText::above(2, "poco a poco accelerando"),
        MeasureText::below(1, 0, "dolce"),
        MeasureText::below(3, 1, "rit."),
    ];
    doc.set_measure_texts(&texts).expect("texts");
    doc.set_rehearsal_marks(&[RehearsalMark::new(1, "A"), RehearsalMark::new(3, "B")])
        .expect("rehearsal marks");
    // More room before the third beat of measure 3.
    doc.set_column_spaces(&[(2, 1920, 600)])
        .expect("column space");
    doc.set_title("Texts");
    file.save(output).expect("write output");
    let back = PriFile::open(output).unwrap();
    let table = back.document.piece_measure_table(0).unwrap();
    println!(
        "wrote {output}: {:?}, {:?}, {:?}",
        table.texts, table.rehearsal_marks, table.column_spaces
    );
}
