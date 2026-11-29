//! Creates a new `.pri` song from a template (e.g. PriMus's own
//! `Vorlagen/Favoriten/Singstimme.pri`): a melody with two verses of lyrics
//! and a few symbols (a dynamic, staccatos, an accent, a fermata), slurs
//! and hairpins written with it — see [`primus_scores::writer`].
//!
//! Usage: `cargo run --example write_song -- <template.pri> <out.pri>`
//! (the template's time signature should be 4/4).
use primus_scores::measures::{Barline, MeasureSpec, TimeSignature};
use primus_scores::writer::{Element, ElementRef as At, Measure, Note, Span, Value};
use primus_scores::{LyricConnector, LyricLine, NoteSymbol, PriFile};

/// One syllable: a trailing `-` continues the word, `_` holds it.
fn syllable(s: &str) -> LyricLine {
    match (s.strip_suffix('-'), s.strip_suffix('_')) {
        (Some(t), _) => LyricLine {
            text: t.into(),
            connector: LyricConnector::Hyphen,
            label: None,
        },
        (_, Some(t)) => LyricLine {
            text: t.into(),
            connector: LyricConnector::Extender,
            label: None,
        },
        _ => LyricLine::new(s),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, template, output] = &args[..] else {
        panic!("usage: <template.pri> <out.pri>")
    };
    let mut file = PriFile::open(template).expect("read template");

    const STACCATO: u8 = 0;
    const ACCENT: u8 = 2;
    const FERMATA: u8 = 53;
    const MF: u8 = 120;
    let (q, h, w, e) = (Value::QUARTER, Value::HALF, Value::WHOLE, Value::EIGHTH);
    let (c, d, ee, f, g, a) = (35, 36, 37, 38, 39, 40);
    let verse1 = "Al- le mei- ne Ent- chen schwim- men auf dem See, schwim- men auf dem See";
    let verse2 = "Köpf- chen in das Was- ser, Schwänz- chen in die Höh, Schwänz- chen in die Höh";
    let mut verses = (verse1.split(' '), verse2.split(' '));
    let mut sung = |step: u8, value: Value, symbols: &[u8]| {
        let lines = vec![
            syllable(verses.0.next().unwrap()),
            syllable(verses.1.next().unwrap()),
        ];
        Element::Note(
            Note::new(step, 0, value)
                .with_lyrics(lines)
                .with_symbols(symbols.iter().map(|&k| NoteSymbol::new(k)).collect()),
        )
    };
    let measure = |elements: Vec<Element>| Measure {
        ticks: 3840,
        elements,
    };
    let melody = vec![
        measure(vec![
            sung(c, q, &[MF]),
            sung(d, q, &[]),
            sung(ee, q, &[]),
            sung(f, q, &[]),
        ]),
        measure(vec![sung(g, h, &[ACCENT]), sung(g, h, &[])]),
        measure(vec![
            sung(a, e, &[STACCATO]),
            sung(a, e, &[STACCATO]),
            sung(a, e, &[STACCATO]),
            sung(a, e, &[STACCATO]),
            Element::Rest(h),
        ]),
        measure(vec![sung(g, w, &[FERMATA])]),
        measure(vec![
            sung(a, q, &[]),
            sung(a, q, &[]),
            sung(a, q, &[]),
            sung(a, q, &[]),
        ]),
        measure(vec![sung(g, w, &[FERMATA])]),
    ];
    let empty: Vec<Measure> = melody
        .iter()
        .map(|m| Measure {
            ticks: m.ticks,
            elements: vec![],
        })
        .collect();

    let doc = &mut file.document;
    let mut specs = vec![MeasureSpec::new(TimeSignature::new(4, 4), 0); melody.len()];
    *specs.last_mut().unwrap() = specs[0].with_barline(Barline::Final);
    doc.set_measures(&specs, 3).expect("set measures");
    let spans = [
        Span::slur(At::new(0, 0), At::new(0, 3)),
        Span::decrescendo(At::new(2, 0), At::new(2, 3)),
        Span::crescendo(At::new(4, 0), At::new(4, 3)),
        Span::slur(At::new(4, 3), At::new(5, 0)),
    ];
    doc.write_voice_with_spans(0, &melody, &spans)
        .expect("write voice 0");
    for v in 1..doc.voice_count() {
        doc.write_voice(v, &empty).expect("empty voice");
    }
    doc.set_title("Alle meine Entchen");
    file.save(output).expect("write output");

    // Read it back.
    let back = PriFile::open(output).unwrap();
    let doc = &back.document;
    println!(
        "wrote {output}: {} notes, spans {:?}",
        doc.voice_notes(0).unwrap().len(),
        doc.voice_span_entries(0)
            .unwrap()
            .iter()
            .map(primus_scores::SpanEntry::note_refs)
            .collect::<Vec<_>>()
    );
    for (note, lines) in doc.voice_lyrics(0).unwrap() {
        let symbols = doc
            .voice_note_symbols(0)
            .unwrap()
            .into_iter()
            .find(|(n, _)| *n == note)
            .map(|(_, s)| s)
            .unwrap_or_default();
        let lines: Vec<String> = lines
            .iter()
            .map(|l| format!("{}{:?}", l.text, l.connector))
            .collect();
        println!(
            "  note {note}: {lines:?} {:?}",
            symbols.iter().map(|s| s.name()).collect::<Vec<_>>()
        );
    }
}
