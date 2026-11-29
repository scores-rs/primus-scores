//! Validates the `ELST` note decoder ([`primus_scores::notes`]) against real
//! MIDI renditions of the same pieces, placed by the user alongside their
//! `.pri` files. Neither the `.pri` nor `.mid` files are part of this repo,
//! so this is `#[ignore]`d by default.
//!
//! Run with:
//! `PRI_SAMPLES_DIR=/path/to/dir cargo test --test notes_validate -- --ignored --nocapture`
//!
//! For each `.pri` file with a same-named `.mid` next to it, this pairs
//! voice `N` (0-indexed, per [`primus_scores::PriDocument::voice_count`] —
//! *not* [`primus_scores::PriDocument::instrument_count`], since a single
//! instrument's staff can carry more than one voice, confirmed common in an
//! independent real corpus where every file had `voice_count >
//! instrument_count`; looping over `instrument_count` there silently
//! skipped every second-or-later voice on a shared staff) with MIDI track
//! `N+1` (MIDI track 0 is conventionally the tempo/meta track) — true for
//! most voices in the sample files this was built against, but not all
//! (extra/reordered tracks break the pairing for some, particularly later
//! ones) — and checks what fraction of that MIDI track's note-on pitches
//! appear, in order, among the pitches
//! [`primus_scores::PriDocument::voice_notes`] decodes for that voice.
//! The decoded pitches are the written ones and MIDI's the sounding ones,
//! so each voice's are compared through its staff's stored transposition
//! ([`primus_scores::PriDocument::voice_instrument`],
//! [`primus_scores::PriDocument::instrument_transposition`]) — which
//! replaced a guess from the instrument's name.

use std::path::PathBuf;

use midly::{MidiMessage, Smf, Timing, TrackEventKind};
use primus_scores::PriFile;

/// In-order (pitch, duration-in-ticks) for one MIDI track's note-on/note-off
/// pairs (matching same-pitch note-on/offs in FIFO order, which is right for
/// monophonic lines and good enough for this check).
fn track_notes(smf: &Smf, track_index: usize) -> Vec<(u8, u32)> {
    let mut notes = Vec::new();
    let Some(track) = smf.tracks.get(track_index) else {
        return notes;
    };
    let mut tick = 0u32;
    let mut open: std::collections::HashMap<u8, Vec<u32>> = std::collections::HashMap::new();
    for event in track {
        tick += event.delta.as_int();
        let (key, vel, is_off) = match event.kind {
            TrackEventKind::Midi {
                message: MidiMessage::NoteOn { key, vel },
                ..
            } => (key.as_int(), vel.as_int(), vel.as_int() == 0),
            TrackEventKind::Midi {
                message: MidiMessage::NoteOff { key, vel },
                ..
            } => (key.as_int(), vel.as_int(), true),
            _ => continue,
        };
        if is_off {
            if let Some(start) = open.get_mut(&key).and_then(|v| {
                if v.is_empty() {
                    None
                } else {
                    Some(v.remove(0))
                }
            }) {
                notes.push((key, tick - start));
            }
        } else {
            open.entry(key).or_default().push(tick);
        }
        let _ = vel;
    }
    notes
}

/// Fraction of `expected` found as an in-order subsequence of `haystack`.
fn subsequence_match_rate(expected: &[u8], haystack: &[u8]) -> f64 {
    if expected.is_empty() {
        return 1.0;
    }
    let mut ei = 0;
    for &b in haystack {
        if ei < expected.len() && b == expected[ei] {
            ei += 1;
        }
    }
    ei as f64 / expected.len() as f64
}

#[test]
#[ignore]
fn validates_note_decoding_against_midi() {
    let Ok(dir) = std::env::var("PRI_SAMPLES_DIR") else {
        eprintln!("skipping: set PRI_SAMPLES_DIR to a directory of .pri/.mid file pairs");
        return;
    };

    let mut pairs_checked = 0;
    let mut instrument_results: Vec<f64> = Vec::new();
    let mut duration_correct = 0usize;
    let mut duration_checked = 0usize;
    let (mut mismatch_tied, mut mismatch_midi_shorter, mut mismatch_midi_longer) =
        (0usize, 0usize, 0usize);
    let mut tied_chain_correct = 0usize;
    let mut shorter_staccato = 0usize;
    let mut start_tick_monotonic = 0usize;
    let mut start_tick_pairs = 0usize;
    let mut tie_next_same_pitch = 0usize;
    let mut tie_checked = 0usize;

    for entry in std::fs::read_dir(&dir).expect("read PRI_SAMPLES_DIR") {
        let pri_path: PathBuf = entry.unwrap().path();
        if pri_path.extension().and_then(|e| e.to_str()) != Some("pri") {
            continue;
        }
        let mid_path = pri_path.with_extension("mid");
        if !mid_path.exists() {
            continue;
        }
        pairs_checked += 1;
        println!("--- {} ---", pri_path.display());

        let pri_bytes = std::fs::read(&pri_path).expect("read .pri");
        let parsed = PriFile::from_bytes(&pri_bytes).expect("parse .pri");

        let mid_bytes = std::fs::read(&mid_path).expect("read .mid");
        let smf = Smf::parse(&mid_bytes).expect("parse .mid");
        let ticks_per_quarter = match smf.header.timing {
            Timing::Metrical(t) => t.as_int() as f64,
            Timing::Timecode(..) => continue,
        };
        // Ticks per sixteenth note, i.e. the decoder's duration unit.
        let ticks_per_sixteenth = ticks_per_quarter / 4.0;

        for voice in 0..parsed.document.voice_count() {
            let Some(notes) = parsed.document.voice_notes(voice) else {
                continue;
            };
            // Internal-consistency check (no MIDI needed): start_tick should
            // only ever increase across consecutive decoded notes, since
            // they're discovered in byte order which should match playback
            // order.
            for pair in notes.windows(2) {
                if let (Some(a), Some(b)) = (pair[0].start_tick, pair[1].start_tick) {
                    start_tick_pairs += 1;
                    if b >= a {
                        start_tick_monotonic += 1;
                    }
                }
                if pair[0].tied_to_next == Some(true) {
                    tie_checked += 1;
                    if pair[1].pitch == pair[0].pitch {
                        tie_next_same_pitch += 1;
                    }
                }
            }
            let decoded_pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
            let instrument = parsed.document.voice_instrument(voice);
            let name = instrument
                .and_then(|i| parsed.document.instrument_names(i))
                .map(|n| n.long)
                .unwrap_or_default();
            // MIDI holds sounding pitches; the decoded ones are written.
            let transposition = parsed
                .document
                .voice_instrument(voice)
                .and_then(|i| parsed.document.instrument_transposition(i))
                .map_or(0, |t| -t.semitones());
            let midi_notes = track_notes(&smf, voice + 1);
            let expected: Vec<u8> = midi_notes
                .iter()
                .map(|&(p, _)| (p as i32 + transposition).clamp(0, 127) as u8)
                .collect();
            if expected.len() < 20 {
                // Too short to be a meaningful check (likely an unpaired /
                // empty track from the naive index+1 alignment).
                continue;
            }
            let rate = subsequence_match_rate(&expected, &decoded_pitches);
            println!(
                "  instrument {voice} ({name:?}, transposition {transposition:+}): {} midi notes, {} decoded, match rate {:.1}%",
                expected.len(),
                decoded_pitches.len(),
                rate * 100.0
            );
            instrument_results.push(rate);

            if rate < 0.9 {
                continue; // pitch alignment itself is unreliable here; skip duration check
            }
            // Notes a tie starts from sound longer than written in MIDI (the
            // tied notes play as one); count those mismatches separately.
            let tie_next: std::collections::HashMap<usize, usize> = parsed
                .document
                .voice_ties(voice)
                .unwrap_or_default()
                .iter()
                .filter_map(|t| Some((t.start_note?, t.end_note?)))
                .collect();
            let tie_starts: std::collections::HashSet<usize> = tie_next.keys().copied().collect();
            // A tie's continuation has no MIDI note of its own (the tied
            // notes sound as one), so it's skipped when pairing notes with
            // MIDI — otherwise it would consume the next MIDI note of the
            // same pitch and shift every later pairing.
            let tie_ends: std::collections::HashSet<usize> = tie_next.values().copied().collect();
            // Staccato notes play shorter than written (half, in PriMus's
            // own playback) — expected, not a decoding error.
            let staccato: std::collections::HashSet<usize> = parsed
                .document
                .voice_note_symbols(voice)
                .unwrap_or_default()
                .into_iter()
                .filter(|(_, symbols)| symbols.iter().any(|s| s.kind == 0))
                .map(|(i, _)| i)
                .collect();
            // A tied chain's total written length, in sixteenths (`None` if
            // any link's duration didn't decode).
            let chain_sixteenths = |start: usize| -> Option<u32> {
                let (mut total, mut at, mut steps) = (0u32, start, 0);
                loop {
                    total += notes[at].duration_ticks?;
                    match tie_next.get(&at) {
                        Some(&next) if steps < 64 => (at, steps) = (next, steps + 1),
                        _ => break,
                    }
                }
                Some((total as f64 / 240.0).round() as u32)
            };
            let mut ei = 0;
            for (ni, note) in notes.iter().enumerate() {
                if ei >= expected.len() {
                    break;
                }
                if tie_ends.contains(&ni) {
                    continue;
                }
                if note.pitch == expected[ei] {
                    if let Some(d) = note.duration_sixteenths {
                        let expected_class = (midi_notes[ei].1 as f64 / ticks_per_sixteenth)
                            .round()
                            .clamp(1.0, 16.0) as u8;
                        duration_checked += 1;
                        if d.min(16) == expected_class {
                            duration_correct += 1;
                        } else if tie_starts.contains(&ni) {
                            mismatch_tied += 1;
                            if chain_sixteenths(ni).map(|t| t.clamp(1, 16) as u8)
                                == Some(expected_class)
                            {
                                tied_chain_correct += 1;
                            }
                        } else if expected_class < d.min(16) {
                            mismatch_midi_shorter += 1;
                            if staccato.contains(&ni) {
                                shorter_staccato += 1;
                            }
                        } else {
                            mismatch_midi_longer += 1;
                        }
                    }
                    ei += 1;
                }
            }
        }
    }

    assert!(pairs_checked > 0, "no .pri/.mid pairs found in {dir}");
    let high_confidence = instrument_results.iter().filter(|&&r| r >= 0.9).count();
    println!(
        "{high_confidence}/{} instrument tracks matched at >=90%",
        instrument_results.len()
    );
    println!(
        "duration byte correct (class, capped at whole note): {duration_correct}/{duration_checked} ({:.1}%)",
        100.0 * duration_correct as f64 / duration_checked.max(1) as f64
    );
    println!(
        "  mismatches: {mismatch_tied} on a tie's first note (MIDI plays the tied notes as one), \
         {mismatch_midi_shorter} with the MIDI note shorter than written, {mismatch_midi_longer} longer"
    );
    println!(
        "  of the tie mismatches, {tied_chain_correct} match once the whole tied chain's written length is compared; \
         counting those, {:.1}% of durations match",
        100.0 * (duration_correct + tied_chain_correct) as f64 / duration_checked.max(1) as f64
    );
    println!(
        "  of the shorter-in-MIDI mismatches, {shorter_staccato} are staccato notes; counting those as \
         explained too, {:.1}% of durations are accounted for",
        100.0 * (duration_correct + tied_chain_correct + shorter_staccato) as f64
            / duration_checked.max(1) as f64
    );
    println!(
        "start_tick monotonic non-decreasing: {start_tick_monotonic}/{start_tick_pairs} ({:.1}%)",
        100.0 * start_tick_monotonic as f64 / start_tick_pairs.max(1) as f64
    );
    // start_tick is a pure internal-consistency check (no MIDI alignment
    // needed): across every real sample file, ~77% of consecutive decoded
    // notes had a non-decreasing start_tick (the rest are consistent with
    // chords/reordering/misaligned false-positive note matches rather than
    // a wrong field — see notes.rs docs). A large regression here would mean
    // the field's offset broke.
    assert!(
        start_tick_pairs == 0 || start_tick_monotonic * 100 >= start_tick_pairs * 65,
        "start_tick monotonicity dropped well below its established baseline (~77%)"
    );
    println!(
        "tied_to_next notes where next decoded note has the same pitch: {tie_next_same_pitch}/{tie_checked} ({:.1}%)",
        100.0 * tie_next_same_pitch as f64 / tie_checked.max(1) as f64
    );
    // Confirmed via a controlled PriMus edit (tie two same-pitch quarter
    // notes, diff the save): across every sample file, 92.4% of notes
    // flagged tied_to_next are immediately followed by a same-pitch decoded
    // note (chords/false-positive note matches account for the rest).
    assert!(
        tie_checked == 0 || tie_next_same_pitch * 100 >= tie_checked * 75,
        "tied_to_next same-pitch-follows rate dropped well below its established baseline (~92%)"
    );
    // The pitch decoder itself is solid; failures here are expected to be
    // from the test's own naive track-alignment heuristic, not the decoder.
    // Most instruments should still line up under that heuristic.
    assert!(
        high_confidence * 2 >= instrument_results.len(),
        "fewer than half of instrument tracks matched well; the decoder may have regressed"
    );
}
