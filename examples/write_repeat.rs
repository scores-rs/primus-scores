//! Creates a new `.pri` file from a template with a repeated passage and
//! first and second endings — the "1." over two measures closed by an
//! end-repeat barline, the "2." open — see
//! [`primus_scores::PriDocument::set_repeat_endings`].
//!
//! Usage: `cargo run --example write_repeat -- <template.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::PriFile;
use primus_scores::measures::{Barline, MeasureSpec, RepeatEnding, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let q = |step: u8| Element::Note(Note::new(step, 0, Value::QUARTER));
    let w = |step: u8| Element::Note(Note::new(step, 0, Value::WHOLE));
    let measure = |elements: Vec<Element>| Measure {
        ticks: 3840,
        elements,
    };
    let (c, d, e, f, g) = (35, 36, 37, 38, 39);
    let melody = vec![
        measure(vec![q(c), q(d), q(e), q(f)]),
        measure(vec![q(g), q(f), q(e), q(d)]),
        measure(vec![q(e), q(f), q(g), q(e)]),
        measure(vec![w(d)]),
        measure(vec![w(c)]),
    ];
    let empty: Vec<Measure> = melody
        .iter()
        .map(|m| Measure {
            ticks: m.ticks,
            elements: vec![],
        })
        .collect();
    let doc = &mut file.document;
    let spec = MeasureSpec::new(TimeSignature::new(4, 4), 0);
    let specs = [
        spec,
        spec,
        spec,
        spec.with_barline(Barline::RepeatEnd),
        spec.with_barline(Barline::Final),
    ];
    doc.set_measures(&specs, 5).expect("set measures");
    doc.set_repeat_endings(&[
        RepeatEnding::new(2, "1.").to(3),
        RepeatEnding::new(4, "2.").open(),
    ])
    .expect("endings");
    doc.write_voice(0, &melody).expect("write voice 0");
    for v in 1..doc.voice_count() {
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Repeat");
    file.save(output).expect("write output");
    let back = PriFile::open(output).unwrap();
    println!(
        "wrote {output}: endings {:?}, barlines {:?}",
        back.document.repeat_endings().unwrap(),
        back.document.barlines().unwrap()
    );
}
