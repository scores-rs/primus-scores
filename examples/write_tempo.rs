//! Creates a new `.pri` file with tempo changes: metronome marks
//! "♩ = 100", "♩. = 40" and "♪ = 160" over its first three measures (see
//! [`primus_scores::PriDocument::set_tempo_marks`]).
//!
//! Usage: `cargo run --example write_tempo -- <template.pri> <out.pri>`
use primus_scores::PriFile;
use primus_scores::measures::{MeasureSpec, TempoMark, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let doc = &mut file.document;
    let n = 4;
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    let melody: Vec<Measure> = (0..n)
        .map(|k| Measure {
            ticks: 3840,
            elements: vec![q(35 + k as u8), q(37), q(39), q(37)],
        })
        .collect();
    doc.set_measures(&[MeasureSpec::new(TimeSignature::new(4, 4), 0); 4], n)
        .expect("measures");
    doc.write_voice(0, &melody).expect("voice");
    let empty: Vec<Measure> = (0..n)
        .map(|_| Measure {
            ticks: 3840,
            elements: vec![],
        })
        .collect();
    for v in 1..doc.voice_count() {
        doc.write_voice(v, &empty).unwrap();
    }
    doc.set_tempo_marks(&[
        TempoMark::new(0, 4, false, 100),
        TempoMark::new(1, 4, true, 40),
        TempoMark::new(2, 8, false, 160),
    ])
    .expect("tempo marks");
    doc.set_title("Tempo");
    file.save(output).expect("write");
    let back = PriFile::open(output).unwrap();
    println!(
        "wrote {output}: tempo {:?}, marks {:?}",
        back.document.piece_tempo(0).map(|t| t.bpm()),
        back.document
            .piece_tempo_marks(0)
            .unwrap()
            .iter()
            .map(|m| (m.measure, m.tempo().map(|t| t.bpm())))
            .collect::<Vec<_>>()
    );
}
