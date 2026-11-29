//! Creates a lead sheet from a template: a melody with chord symbols
//! ([`primus_scores::ChordSymbol::parse`]) — slash chords, flats and
//! sharps, extended chords — one of them on a note that also carries a
//! staccato and a lyric syllable.
//!
//! Usage: `cargo run --example write_leadsheet -- <template.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::writer::{Element, Measure, Note, Value};
use primus_scores::{ChordSymbol, LyricLine, NoteSymbol, PriFile};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");
    let (q, h, w) = (Value::QUARTER, Value::HALF, Value::WHOLE);
    let n = |step: u8, value: Value, chord: Option<&str>| {
        let note = Note::new(step, 0, value);
        Element::Note(match chord {
            Some(c) => {
                note.with_chord_symbol(ChordSymbol::parse(c).unwrap_or_else(|| panic!("chord {c}")))
            }
            None => note,
        })
    };
    let measure = |elements: Vec<Element>| Measure {
        ticks: 3840,
        elements,
    };
    let busy = Note::new(40, 0, q)
        .with_chord_symbol(ChordSymbol::parse("F#m7b5").unwrap())
        .with_symbols(vec![NoteSymbol::new(0)])
        .with_lyrics(vec![LyricLine::new("la")]);
    let melody = vec![
        measure(vec![
            n(35, q, Some("C")),
            n(36, q, None),
            n(37, q, Some("G7/B")),
            n(38, q, None),
        ]),
        measure(vec![n(39, h, Some("Am7")), n(39, h, Some("Dm7"))]),
        measure(vec![
            Element::Note(busy),
            n(40, q, Some("Bbmaj7")),
            n(40, q, Some("Ebdim7")),
            n(40, q, Some("C/E")),
        ]),
        measure(vec![n(39, h, Some("G7sus4")), n(38, h, Some("C13"))]),
        measure(vec![n(35, w, Some("C6/9"))]),
    ];
    let doc = &mut file.document;
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); melody.len()];
    *specs.last_mut().unwrap() = specs[0].with_barline(Barline::Final);
    doc.set_measures(&specs, 5).expect("set measures");
    doc.write_voice(0, &melody).expect("write voice 0");
    for v in 1..doc.voice_count() {
        let empty: Vec<Measure> = melody
            .iter()
            .map(|m| Measure {
                ticks: m.ticks,
                elements: vec![],
            })
            .collect();
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Lead sheet");
    file.save(output).expect("write output");
    let back = PriFile::open(output).unwrap();
    let chords: Vec<String> = back
        .document
        .voice_chord_symbols(0)
        .unwrap()
        .iter()
        .map(|(i, c)| format!("{i}:{}", c.name()))
        .collect();
    println!(
        "wrote {output}: chords {chords:?}, symbols {:?}, lyrics {:?}",
        back.document.voice_note_symbols(0).unwrap(),
        back.document.voice_lyrics(0).unwrap()
    );
}
