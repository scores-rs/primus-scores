//! Prints what a `.pri` file holds: its header texts, staves, measures,
//! tempo and, per voice, its notes and what is attached to them.
//!
//! Usage: `cargo run --example read_score -- <file.pri> [notes to list per voice]`
use primus_scores::PriFile;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = PriFile::open(&args[1]).expect("read");
    let shown: usize = args.get(2).map_or(8, |n| n.parse().expect("a number"));
    let doc = &file.document;

    if let Some(h) = doc.header_texts() {
        for (what, text) in [
            ("title", h.title),
            ("subtitle", h.subtitle),
            ("composer", h.composer),
            ("lyricist", h.lyricist),
            ("copyright", h.copyright),
        ] {
            if let Some(text) = text {
                println!("{what}: {text}");
            }
        }
    }
    println!("pieces: {}", doc.piece_count());

    for i in 0..doc.instrument_count() {
        let name = doc.instrument_names(i).map(|n| n.long).unwrap_or_default();
        let midi = doc.instrument_midi(i);
        print!(
            "staff {i}: {name:?}, clef {:?}, MIDI program {:?}",
            doc.instrument_clef(i),
            midi.map(|m| m.program)
        );
        if let Some(t) = doc
            .instrument_transposition(i)
            .filter(|t| t.semitones() != 0)
        {
            print!(", sounds {} semitones from written", t.semitones());
        }
        if let Some(strings) = doc.instrument_strings(i).filter(|s| !s.is_empty()) {
            print!(", tablature {strings:?}");
        }
        println!();
    }

    let times = doc.time_signatures().unwrap_or_default();
    println!(
        "measures: {:?}, first in {}/{}, key {:?}, tempo {:?} bpm",
        doc.measure_count(),
        times.first().map_or(0, |t| t.numerator),
        times.first().map_or(0, |t| t.denominator),
        doc.key_signatures().and_then(|k| k.first().copied()),
        doc.piece_tempo(0).map(|t| t.bpm().round()),
    );

    for v in 0..doc.voice_count() {
        let notes = doc.voice_notes(v).unwrap_or_default();
        let rests = doc.voice_rests(v).unwrap_or_default();
        let spans = doc.voice_span_entries(v).unwrap_or_default();
        let kinds: Vec<u32> = spans.iter().map(|e| e.kind()).collect();
        println!(
            "voice {v} (staff {:?}): {} notes, {} rests, {} lyric notes, {} with symbols, {} chord symbols, marks of kinds {kinds:?}, {} tuplets",
            doc.voice_instrument(v),
            notes.len(),
            rests.len(),
            doc.voice_lyrics(v).map_or(0, |l| l.len()),
            doc.voice_note_symbols(v).map_or(0, |s| s.len()),
            doc.voice_chord_symbols(v).map_or(0, |c| c.len()),
            doc.voice_tuplet_records(v).map_or(0, |t| t.len()),
        );
        for n in notes.iter().take(shown) {
            println!(
                "  measure {:?} tick {:?}: pitch {} for {:?} ticks",
                n.measure, n.start_tick, n.pitch, n.duration_ticks
            );
        }
    }
}
