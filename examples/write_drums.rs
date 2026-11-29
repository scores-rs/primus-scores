//! Creates a new `.pri` file with a drum part: the template's first staff
//! made a percussion staff ([`primus_scores::PriDocument::set_instrument_percussion`])
//! and a rock beat in eighths — bass drum and snare under a closed hi-hat
//! ([`primus_scores::writer::Drums`]).
//!
//! Usage: `cargo run --example write_drums -- <template.pri> <out.pri>`
use primus_scores::PriFile;
use primus_scores::measures::{MeasureSpec, TimeSignature};
use primus_scores::writer::{Drums, Element, Measure, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let (kick, snare, hihat, crash) = (36, 38, 42, 49);
    let e = |sounds: &[u8]| Element::Drums(Drums::new(Value::EIGHTH, sounds.to_vec()));
    let beat = |first: &[u8]| Measure {
        ticks: 3840,
        elements: vec![
            e(first),
            e(&[hihat]),
            e(&[snare, hihat]),
            e(&[hihat]),
            e(&[kick, hihat]),
            e(&[kick, hihat]),
            e(&[snare, hihat]),
            e(&[hihat]),
        ],
    };
    let mut file = PriFile::open(template).expect("read template");
    let doc = &mut file.document;
    doc.set_measures(&[MeasureSpec::new(TimeSignature::new(4, 4), 0); 2], 2)
        .expect("measures");
    assert!(doc.set_instrument_percussion(0));
    doc.write_voice(0, &[beat(&[kick, crash]), beat(&[kick, hihat])])
        .expect("drums");
    for v in 1..doc.voice_count() {
        doc.write_voice(
            v,
            &[
                Measure {
                    ticks: 3840,
                    elements: vec![],
                },
                Measure {
                    ticks: 3840,
                    elements: vec![],
                },
            ],
        )
        .unwrap();
    }
    doc.set_title("Schlagzeug");
    file.save(output).expect("write");
    let back = PriFile::open(output).unwrap();
    let notes = back.document.voice_notes(0).unwrap();
    println!(
        "wrote {output}: clef {:?}, {} drum notes, first measure {:?}",
        back.document.instrument_clef(0),
        notes.iter().filter(|n| n.percussion).count(),
        notes
            .iter()
            .filter(|n| n.measure == Some(0))
            .map(|n| (n.start_tick.unwrap_or(0), n.pitch))
            .collect::<Vec<_>>()
    );
}
