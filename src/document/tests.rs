use super::*;

fn synthetic_vcba_record(measure_ticks: u16) -> [u8; 12] {
    let ticks = measure_ticks.to_le_bytes();
    [
        0x01, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, ticks[0], ticks[1], 0x00, 0x00,
    ]
}

fn synthetic_voice_with_measures(measure_ticks: &[u16]) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"VOIC");
    data.extend_from_slice(b"VCBA");
    // Header: measure 0's length; record k: measure k + 1's.
    data.extend_from_slice(&(measure_ticks[0] as u32).to_le_bytes());
    for &t in &measure_ticks[1..] {
        data.extend_from_slice(&synthetic_vcba_record(t));
    }
    data.extend_from_slice(&[0u8; 8]); // trailer
    data.extend_from_slice(b"ELST");
    data.extend_from_slice(&0u32.to_le_bytes()); // element count, no notes
    data
}

#[test]
fn tick_to_measure_finds_the_right_measure() {
    let data = synthetic_voice_with_measures(&[3840, 1920, 3840]);
    let doc = PriDocument::from_bytes(&data);
    assert_eq!(doc.tick_to_measure(0), Some((0, 0)));
    assert_eq!(doc.tick_to_measure(3839), Some((0, 3839)));
    assert_eq!(doc.tick_to_measure(3840), Some((1, 0)));
    assert_eq!(doc.tick_to_measure(3840 + 1919), Some((1, 1919)));
    assert_eq!(doc.tick_to_measure(3840 + 1920), Some((2, 0)));
    assert_eq!(doc.tick_to_measure(3840 + 1920 + 3839), Some((2, 3839)));
    assert_eq!(doc.tick_to_measure(3840 + 1920 + 3840), None);
}

#[test]
fn tick_to_measure_none_without_decodable_vcba() {
    let doc = PriDocument::from_bytes(&[]);
    assert_eq!(doc.tick_to_measure(0), None);
}

fn synthetic_voice_with_measures_and_notes(
    measure_ticks: &[u16],
    notes: &[(u16, u32, u8)],
) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"VOIC");
    data.extend_from_slice(b"VCBA");
    data.extend_from_slice(&(measure_ticks[0] as u32).to_le_bytes());
    for &t in &measure_ticks[1..] {
        data.extend_from_slice(&synthetic_vcba_record(t));
    }
    data.extend_from_slice(&[0u8; 8]); // trailer
    data.extend_from_slice(b"ELST");
    data.extend_from_slice(&(notes.len() as u32).to_le_bytes());

    // Lay out one 149-byte-ish record per note, far enough apart that
    // notes::decode's fixed back-offsets from the pitch byte (up to 92)
    // land inside each note's own slot rather than a neighbor's.
    const SLOT: usize = 200;
    let mut payload = vec![0u8; notes.len() * SLOT + 100];
    for (i, &(measure, start_tick, pitch)) in notes.iter().enumerate() {
        let base = i * SLOT + 140;
        payload[base] = 0xff;
        payload[base + 1] = 0xff;
        payload[base + 2] = 0x00;
        payload[base + 4] = pitch;
        payload[base + 4 - 88..][..4].copy_from_slice(&start_tick.to_le_bytes());
        payload[base + 4 - 118..][..2].copy_from_slice(&measure.to_le_bytes());
    }
    data.extend_from_slice(&payload);
    data
}

#[test]
fn voice_notes_by_measure_buckets_by_measure_index() {
    let data = synthetic_voice_with_measures_and_notes(
        &[3840, 3840, 3840],
        &[(0, 0, 60), (0, 1920, 62), (1, 0, 64), (2, 0, 67)],
    );
    let doc = PriDocument::from_bytes(&data);
    let buckets = doc.voice_notes_by_measure(0).expect("decodable voice");
    assert_eq!(buckets.len(), 3);
    assert_eq!(
        buckets[0].iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![60, 62]
    );
    assert_eq!(
        buckets[1].iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![64]
    );
    assert_eq!(
        buckets[2].iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![67]
    );
}

#[test]
fn voice_notes_by_measure_none_without_decodable_vcba() {
    let doc = PriDocument::from_bytes(&[]);
    assert_eq!(doc.voice_notes_by_measure(0), None);
}

#[test]
fn voice_tuplet_records_decodes_through_the_document() {
    // A real TUPL chunk body (one record, from "Mamma Mia", Oboe voice)
    // — see crate::tuplet's module docs for the byte layout.
    let mut data = Vec::new();
    data.extend_from_slice(b"VOIC");
    data.extend_from_slice(b"ELST");
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(b"TUPL");
    data.extend_from_slice(&[
        0x01, 0x00, 0x00, 0x00, 0x80, 0xcc, 0x48, 0x01, 0x90, 0xce, 0x48, 0x01, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x02, 0x03, 0x07, 0x00, 0x02, 0x01,
        0x01, 0x01, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
        0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
    ]);
    data.extend_from_slice(b"BEAM");

    let doc = PriDocument::from_bytes(&data);
    let records = doc.voice_tuplet_records(0).expect("decodable TUPL chunk");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].note_value, crate::tuplet::NoteValue::Sixteenth);
    assert_eq!(records[0].byte_24, 1);
    assert_eq!(doc.voice_tuplet_records(1), None);
}

