use super::*;

#[test]
fn chord_entries_match_primus() {
    // Four chord symbols typed into PriMus Free (C, Dm7, G7, F#m7b5):
    // each entry as it saved it.
    let head = [
        0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00,
    ];
    let tail = [
        0x00, 0x00, 0x00, 0x00, 0xe6, 0xfb, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xe6, 0xfb,
        0xff, 0xff, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let saved: [&[u8]; 4] = [
        &[
            0x02, 0x00, 0x00, 0x00, 0x23, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00,
        ],
        &[
            0x16, 0x00, 0x01, 0x00, 0x23, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x2e, 0x6d, 0x5e,
            0x37, 0x02, 0x00, 0x00, 0x00, 0x6d, 0x37,
        ],
        &[
            0x0c, 0x00, 0x04, 0x00, 0x23, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x5e, 0x37, 0x01,
            0x00, 0x00, 0x00, 0x37,
        ],
        &[
            0x1f, 0x00, 0x03, 0x01, 0x23, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x2e, 0x25, 0x04,
            0x00, 0x00, 0x00, 0x6d, 0x37, 0x62, 0x35,
        ],
    ];
    for (text, fields) in ["C", "Dm7", "G7", "F#m7b5"].iter().zip(saved) {
        let chord = ChordSymbol::parse(text).unwrap();
        assert_eq!(chord.name(), *text);
        let bytes = chord_entry_bytes(&chord).unwrap();
        let expected = [&head[..], fields, &tail[..]].concat();
        assert_eq!(bytes, expected, "{text}");
        assert_eq!(symbol_entry_len(&bytes, 0), Some(bytes.len()));
    }
    // A slash chord (C/E): the bass instead of the placeholder.
    let slash = ChordSymbol::parse("C/E").unwrap();
    assert_eq!((slash.kind, slash.bass), (2, Some((2, 0))));
    assert_eq!(
        chord_entry_bytes(&slash).unwrap()[15..18],
        [0x02, 0x00, 0x01]
    );
    assert_eq!(ChordSymbol::parse("Bb-7").unwrap().name(), "Bbm7");
    assert_eq!(ChordSymbol::parse("Ebmaj7/G").unwrap().name(), "Ebmaj7/G");
    assert_eq!(ChordSymbol::parse("C7b9").unwrap().kind, 36);
    assert!(ChordSymbol::parse("Cxyz").is_none());
}

#[test]
fn canonical_text_block_parses() {
    let block = text_block_lines(&CANONICAL_TEXT_BLOCK, 0).expect("parses");
    assert!(block.newer);
    assert_eq!(block.lines.len(), 1);
    assert_eq!(block.end, CANONICAL_TEXT_BLOCK.len());
}

/// A synthetic 149-byte main record using `lead` as its signature (in
/// place of `FF FF`), for exercising [`discover_alt_marker`] without
/// needing a full real capture. Bytes outside the fields this cares
/// about are filled with per-record noise (seeded from `start_tick`,
/// which the caller varies) rather than left at zero — an earlier
/// version of this test left everything else zero, which let one
/// all-zero field immediately followed by the varying `start_tick`
/// field look like its own consistent (and spurious) alternate
/// signature, since that coincidence then repeated identically at every
/// record. Real records don't have that problem (their own
/// otherwise-unused bytes aren't uniformly zero either), so per-record
/// noise is the more faithful synthetic construction, not just a
/// workaround.
fn build_record(
    lead: (u8, u8),
    pitch: u8,
    dur_byte: u8,
    start_tick: u32,
) -> [u8; MAIN_RECORD_LEN] {
    let mut rec = [0u8; MAIN_RECORD_LEN];
    let mut state = start_tick
        .wrapping_mul(2_654_435_761)
        .wrapping_add(0x9e37_79b9)
        .max(1);
    for b in rec.iter_mut() {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        *b = (state & 0xff) as u8;
    }
    rec[129] = lead.0;
    rec[130] = lead.1;
    rec[131] = 0;
    rec[133] = pitch;
    rec[133 - DURATION_SIXTEENTHS_BACK_OFFSET] = dur_byte;
    rec[133 - START_TICK_BACK_OFFSET..][..4].copy_from_slice(&start_tick.to_le_bytes());
    rec
}

#[test]
fn discovers_an_alternate_marker_used_throughout_a_voice() {
    // No `FF FF` anywhere, but 20 records using a consistent alternate
    // lead, all with plausible duration/start_tick/pitch content — the
    // shape of the real 2014-era corpus files this was built from (see
    // the module docs' "An older, differently-signatured era").
    let pitches = [60u8, 62, 64, 65, 67, 69, 71, 72];
    let mut payload = Vec::new();
    for (i, &pitch) in pitches.iter().cycle().take(20).enumerate() {
        payload.extend_from_slice(&build_record((0xab, 0xcd), pitch, 3, i as u32 * 960));
    }
    let notes = decode(&payload);
    assert_eq!(notes.len(), 20);
    for (n, &expected_pitch) in notes.iter().zip(pitches.iter().cycle()) {
        assert_eq!(n.pitch, expected_pitch);
    }
}

#[test]
fn does_not_search_for_an_alternate_marker_once_ff_ff_covers_the_payload() {
    // 10 genuine `FF FF` records is already well above the 25% coverage
    // gate, so no alternate-marker search should even be attempted —
    // confirmed by making sure decode() finds exactly the 10 real notes,
    // not more (nothing else in this all-zero-otherwise payload should
    // pass the signature check).
    let mut payload = Vec::new();
    for i in 0..10u32 {
        payload.extend_from_slice(&build_record((0xff, 0xff), 60, 3, i * 960));
    }
    let notes = decode(&payload);
    assert_eq!(notes.len(), 10);
}

#[test]
fn rejects_a_periodic_candidate_with_no_pitch_variety() {
    // Mirrors the real false lead this discriminator was built to
    // reject (`0x7F 0x00`, found reading straight into a known all-zero
    // padding/sentinel region): perfect 149-byte spacing and plausible
    // duration/start_tick, but every "pitch" is the same constant.
    let mut payload = Vec::new();
    for i in 0..20u32 {
        payload.extend_from_slice(&build_record((0xab, 0xcd), 0, 3, i * 960));
    }
    assert!(decode(&payload).is_empty());
}

#[test]
fn rejects_a_periodic_candidate_with_an_implausible_duration() {
    // Same as the positive case, but the derived duration byte
    // (0xfa -> 251 sixteenths) is never in the plausible 1-16 range.
    let pitches = [60u8, 62, 64, 65, 67, 69, 71, 72];
    let mut payload = Vec::new();
    for (i, &pitch) in pitches.iter().cycle().take(20).enumerate() {
        payload.extend_from_slice(&build_record((0xab, 0xcd), pitch, 0xfa, i as u32 * 960));
    }
    assert!(decode(&payload).is_empty());
}

#[test]
fn finds_a_note() {
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[102] = 0x00;
    payload[104] = 60; // middle C, at pitch_pos = 104
    payload[104 - DURATION_SIXTEENTHS_BACK_OFFSET] = 3; // -> duration 4 (quarter)
    payload[104 - DURATION_TICKS_BACK_OFFSET..][..4].copy_from_slice(&960u32.to_le_bytes());
    payload[104 - START_TICK_BACK_OFFSET..][..4].copy_from_slice(&1920u32.to_le_bytes());
    payload[104 + MARKER_FORWARD_OFFSET] = 1;
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].duration_ticks, Some(960));
    assert_eq!(notes[0].start_tick, Some(1920));
    assert_eq!(notes[0].tied_to_next, Some(true));
}

#[test]
fn suppresses_implausible_tick_values() {
    // A confirmed-garbage duration_ticks reading (see the module docs'
    // "Implausible tick values" section) — its little-endian bytes spell
    // out the `d2 ba d1 ba` marker sequence, not real tick data — must
    // decode to `None`, not the literal huge number. A merely-large but
    // still-plausible start_tick must survive unsuppressed.
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[104] = 60;
    payload[104 - DURATION_TICKS_BACK_OFFSET..][..4]
        .copy_from_slice(&3_134_307_026u32.to_le_bytes());
    payload[104 - START_TICK_BACK_OFFSET..][..4].copy_from_slice(&700_000u32.to_le_bytes());
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].duration_ticks, None);
    assert_eq!(notes[0].start_tick, Some(700_000));
}

#[test]
fn suppresses_an_implausible_duration_sixteenths_value() {
    // The format saturates at a raw byte of 15 (duration 16, a whole
    // note) for anything longer — see the module docs' "How this was
    // found" section — so a decoded value above that (`0xba + 1 = 187`,
    // the exact real value found reading into the `d2 ba d1 ba` marker
    // family before this suppression existed) can only be a misread,
    // never a real duration. A value right at the legitimate ceiling
    // (16) must still survive.
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[104] = 60;
    payload[104 - DURATION_SIXTEENTHS_BACK_OFFSET] = 0xba;
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].duration_sixteenths, None);

    payload[104 - DURATION_SIXTEENTHS_BACK_OFFSET] = 15;
    let notes = decode(&payload);
    assert_eq!(notes[0].duration_sixteenths, Some(16));
}

/// Real bytes captured from a controlled PriMus Free experiment: a
/// plain leading quarter, then a real 3-note eighth-note triplet built
/// via the toolbar's "3" tool (a real "3" bracket rendered, confirmed
/// via screenshot) — this fixture covers the triplet's first two notes,
/// back-to-back. See the module docs' "The tuplet bracket" section for
/// the full mutate-and-reopen causal confirmation this led to.
#[test]
fn real_sample_controlled_eighth_triplet_tuplet_marker() {
    #[rustfmt::skip]
    let payload: [u8; 298] = [
        0x28, 0x48, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf1, 0x01, 0x00, 0x00, 0xe2, 0x03, 0x00,
        0x00, 0xfc, 0x00, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0x40, 0x01, 0x00, 0x00, 0xc0, 0x03, 0x00,
        0x00, 0x06, 0x00, 0x02, 0x03, 0x01, 0x00, 0x00, 0x01, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1,
        0xba, 0x00, 0x00, 0x00, 0x01, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0xd2, 0xba,
        0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00,
        0x05, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xff, 0xff, 0x00, 0x64, 0x48, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x38, 0x49, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf1, 0x01,
        0x00, 0x00, 0xe2, 0x03, 0x00, 0x00, 0xfc, 0x00, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0x40, 0x01,
        0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x06, 0x00, 0x02, 0x03, 0x01, 0x00, 0x00, 0x01, 0xd2, 0xba,
        0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xd2,
        0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x01, 0x01, 0x00, 0x05, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x48, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let notes = decode(&payload);
    assert_eq!(notes.len(), 2);
    for n in &notes {
        assert_eq!(n.duration_sixteenths, Some(2)); // notated as an eighth
        assert_eq!(n.tuplet_marker, Some((2, 3)));
    }
    // The real per-note tick duration is compressed (320, not the
    // nominal 480 an eighth would otherwise take) — but this alone
    // does *not* draw the bracket (see the module docs); confirmed
    // separately below with the plain-note fixture, whose own
    // duration_ticks is genuinely nominal.
    assert_eq!(notes[0].duration_ticks, Some(320));
    assert_eq!(notes[1].duration_ticks, Some(320));
}

/// Real bytes captured from the same controlled experiment as above: a
/// plain (non-tuplet) eighth note placed right after the triplet, same
/// pitch and notated duration, no bracket drawn.
#[test]
fn real_sample_controlled_plain_eighth_no_tuplet_marker() {
    #[rustfmt::skip]
    let payload: [u8; 149] = [
        0x58, 0x4b, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x62, 0x02, 0x00, 0x00, 0xc4, 0x04, 0x00,
        0x00, 0x6d, 0x01, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xe0, 0x01, 0x00, 0x00, 0x80, 0x07, 0x00,
        0x00, 0x06, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1,
        0xba, 0x00, 0x00, 0x00, 0x01, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0xd2, 0xba,
        0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00,
        0x05, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xff, 0xff, 0x00, 0x64, 0x48, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].duration_sixteenths, Some(2));
    assert_eq!(notes[0].duration_ticks, Some(480)); // nominal, uncompressed
    assert_eq!(notes[0].tuplet_marker, Some((1, 1)));
}

#[test]
fn real_note_rest_note_payload_decodes_the_rest_correctly() {
    // Real `ELST` payload captured 2026-09-07 via a controlled PriMus
    // experiment (see the module docs' "Explicit rests" section): a
    // quarter note, an explicit quarter rest, then another quarter
    // note. Confirms the exact 149+112+149 = 410 byte chaining and
    // every field decode_rests reads.
    let payload: Vec<u8> = [
        0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00,
        0x00, 0x8c, 0x06, 0x00, 0x00, 0x51, 0x02, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00,
        0x06, 0x2b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x4a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28, 0x3b, 0xa3, 0x01, 0x01,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00, 0x00, 0x8c, 0x06, 0x00, 0x00,
        0x95, 0x02, 0x00, 0x00, 0xb1, 0x00, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0xc0, 0x03,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa,
        0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2,
        0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80,
        0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xe0, 0x4f, 0x96, 0x01, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd6, 0x06, 0x00, 0x00, 0xac, 0x0d, 0x00, 0x00,
        0xca, 0x05, 0x00, 0x00, 0x0c, 0x01, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0x80, 0x07,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba,
        0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2,
        0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80,
        0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x06, 0x2b, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x4a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 410);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 0x4a);
    assert_eq!(notes[0].start_tick, Some(0));
    assert_eq!(notes[1].pitch, 0x4a);
    assert_eq!(notes[1].start_tick, Some(1920));

    let rests = decode_rests(&payload);
    assert_eq!(rests.len(), 1);
    assert_eq!(rests[0].offset, 149);
    assert_eq!(rests[0].duration_sixteenths, Some(4));
    assert_eq!(rests[0].duration_ticks, Some(960));
    assert_eq!(rests[0].start_tick, Some(960));
    assert_eq!(rests[0].identity, Some(0x01a3_3b28));
}

#[test]
fn decode_rests_finds_a_synthetic_run_of_two_rests() {
    // Two back-to-back 112-byte rest records between two normal notes,
    // each with a real rest's element type and sentinel.
    let mut payload = Vec::new();
    payload.extend_from_slice(&build_record((0xff, 0xff), 60, 3, 0));
    let rest_record = || {
        let mut rest = [0u8; REST_RECORD_LEN];
        rest[ELEMENT_TYPE_OFFSET] = ELEMENT_REST;
        rest[SENTINEL_OFFSET..SENTINEL_OFFSET + 4]
            .copy_from_slice(&0x7fff_ffffu32.to_le_bytes());
        rest
    };
    let mut rest1 = rest_record();
    rest1[0..4].copy_from_slice(&0xaaaa_bbbbu32.to_le_bytes());
    rest1[REST_DURATION_SIXTEENTHS_OFFSET] = 1; // -> 2
    rest1[REST_DURATION_TICKS_OFFSET..][..4].copy_from_slice(&480u32.to_le_bytes());
    rest1[REST_START_TICK_OFFSET..][..4].copy_from_slice(&960u32.to_le_bytes());
    payload.extend_from_slice(&rest1);
    let mut rest2 = rest_record();
    rest2[0..4].copy_from_slice(&0xaaaa_bbbbu32.to_le_bytes());
    rest2[REST_DURATION_SIXTEENTHS_OFFSET] = 1;
    rest2[REST_DURATION_TICKS_OFFSET..][..4].copy_from_slice(&480u32.to_le_bytes());
    rest2[REST_START_TICK_OFFSET..][..4].copy_from_slice(&1440u32.to_le_bytes());
    payload.extend_from_slice(&rest2);
    payload.extend_from_slice(&build_record((0xff, 0xff), 62, 7, 1920));

    let rests = decode_rests(&payload);
    assert_eq!(rests.len(), 2);
    assert_eq!(rests[0].duration_sixteenths, Some(2));
    assert_eq!(rests[0].start_tick, Some(960));
    assert_eq!(rests[1].duration_sixteenths, Some(2));
    assert_eq!(rests[1].start_tick, Some(1440));
}

#[test]
fn decode_rests_ignores_a_note_record() {
    // A lone note record is not a rest.
    let payload = build_record((0xff, 0xff), 60, 3, 0).to_vec();
    assert!(decode_rests(&payload).is_empty());
}

#[test]
fn detects_and_skips_a_populated_annotation_string() {
    // Mirrors the real 174-byte-record shape (see the module docs' "A
    // trailing annotation string" section): a 20-byte length-prefixed
    // string at rel91 pushes every back-offset field 20 bytes later
    // than the ordinary (empty-string) case.
    let text = b"EditImportFile(1,2)";
    let shift = text.len();
    let mut rec = vec![0u8; MAIN_RECORD_LEN + shift];
    rec[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes()); // identity
    rec[42] = 3; // duration_sixteenths byte -> 4
    rec[45..49].copy_from_slice(&960u32.to_le_bytes()); // start_tick
    rec[91..95].copy_from_slice(&(shift as u32).to_le_bytes());
    rec[95..95 + shift].copy_from_slice(text);
    let sig = 129 + shift;
    rec[sig] = 0xff;
    rec[sig + 1] = 0xff;
    rec[sig + 4] = 60;
    let notes = decode(&rec);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].start_tick, Some(960));
    assert_eq!(notes[0].identity, Some(0x1234_5678));
}

#[test]
fn real_record_with_an_edit_import_file_annotation_decodes_correctly() {
    // Real `ELST` record captured 2026-09-07 from an independent, older
    // real-world corpus (see the module docs' "A trailing annotation
    // string" section): a single note whose record carries a populated
    // `EditImportFile(61925,231)` annotation, making it 174 bytes
    // (149 + the 25-byte string) instead of the ordinary 149.
    let payload: Vec<u8> = [
        0x80, 0x85, 0x49, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0a, 0x03, 0x00,
        0x00, 0x14, 0x06, 0x00, 0x00, 0x26, 0x02, 0x00, 0x00, 0xe4, 0x00, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x02, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x7f, 0x19, 0x00, 0x00, 0x00, 0x45, 0x64, 0x69,
        0x74, 0x49, 0x6d, 0x70, 0x6f, 0x72, 0x74, 0x46, 0x69, 0x6c, 0x65, 0x28, 0x36, 0x31,
        0x39, 0x32, 0x35, 0x2c, 0x32, 0x33, 0x31, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
        0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x09, 0x22, 0xff,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xff, 0xff, 0x00, 0x64, 0x3a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x76, 0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 174);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 0x3a);
    assert_eq!(notes[0].offset, 158);
    assert_eq!(notes[0].identity, Some(0x0249_8580));
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].duration_ticks, Some(960));
    assert_eq!(notes[0].start_tick, Some(0));
}

#[test]
fn detects_a_populated_annotation_string_followed_by_the_second_block() {
    // Mirrors the real 211-byte-record shape (see the module docs' "A
    // second, fixed-size block" section): a 20-byte annotation string
    // immediately followed by the confirmed 37-byte second block, both
    // between the duration/tick fields and the pitch signature.
    let text = b"EditImportFile(1,2)";
    let str_len = text.len();
    let shift = str_len + SECOND_BLOCK_LEN;
    // Noise-filled, not zero-filled: an all-zero record (tried first)
    // let a stray byte inside the annotation string itself get
    // misread as a self-consistent (but wrong) shift of its own,
    // since a mostly-zero record has too little other content to
    // rule out a coincidental match — the same lesson `build_record`
    // above already encodes for the alternate-marker tests.
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut rec: Vec<u8> = (0..MAIN_RECORD_LEN + shift)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state & 0xff) as u8
        })
        .collect();
    rec[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes()); // identity
    rec[42] = 3; // duration_sixteenths byte -> 4
    rec[45..49].copy_from_slice(&960u32.to_le_bytes()); // start_tick
    rec[91..95].copy_from_slice(&(str_len as u32).to_le_bytes());
    rec[95..95 + str_len].copy_from_slice(text);
    let block_start = 95 + str_len;
    rec[block_start..block_start + SECOND_BLOCK_PREFIX.len()]
        .copy_from_slice(&SECOND_BLOCK_PREFIX);
    rec[block_start + 2 + SYMBOL_MARKER_OFFSET] = SYMBOL_MARKER; // a real entry's marker byte
    rec[block_start + 2 + SYMBOL_KIND_OFFSET..][..4].copy_from_slice(&0u32.to_le_bytes()); // kind: staccato
    let sig = 129 + shift;
    rec[sig] = 0xff;
    rec[sig + 1] = 0xff;
    rec[sig + 2] = 0;
    rec[sig + 4] = 60;
    let notes = decode(&rec);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].start_tick, Some(960));
    assert_eq!(notes[0].identity, Some(0x1234_5678));
}

#[test]
fn real_record_with_the_second_block_decodes_correctly() {
    // Real `ELST` record captured 2026-09-07, same voice as the
    // `EditImportFile`-only fixture above but a different note: this one
    // has the second, fixed-size 37-byte block (see the module docs'
    // "A second, fixed-size block" section) between its own
    // `EditImportFile(63160,245)` annotation and its pitch signature,
    // making it 211 bytes (149 + 25 + 37) rather than 174.
    let payload: Vec<u8> = [
        0x08, 0x97, 0x49, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf2, 0x03, 0x00,
        0x00, 0xe4, 0x07, 0x00, 0x00, 0xbf, 0x01, 0x00, 0x00, 0x33, 0x02, 0x00, 0x00, 0x40,
        0x0b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x02, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x7f, 0x19, 0x00, 0x00, 0x00, 0x45, 0x64, 0x69,
        0x74, 0x49, 0x6d, 0x70, 0x6f, 0x72, 0x74, 0x46, 0x69, 0x6c, 0x65, 0x28, 0x36, 0x33,
        0x31, 0x36, 0x30, 0x2c, 0x32, 0x34, 0x35, 0x29, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x84, 0x00, 0x00, 0x00, 0x81, 0x02, 0x00,
        0x00, 0x3e, 0xfd, 0xff, 0xff, 0x81, 0x02, 0x00, 0x00, 0x3e, 0xfd, 0xff, 0xff, 0x80,
        0xbc, 0x02, 0x00, 0x00, 0x03, 0x00, 0xff, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x09, 0x22, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x3a,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x76,
        0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 211);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 0x3a);
    assert_eq!(notes[0].identity, Some(0x0249_9708));
    assert_eq!(notes[0].duration_sixteenths, Some(12));
    assert_eq!(notes[0].start_tick, Some(0));
}

#[test]
fn detects_the_second_block_with_no_annotation_string_before_it() {
    // Mirrors the real 186-byte-record shape (see the module docs' "A
    // second, fixed-size block" section): the length field reads a
    // genuine `0` (no annotation string at all), and the block's own
    // fixed prefix sits directly where a string would otherwise start.
    let shift = SECOND_BLOCK_LEN;
    let mut state = 0x9e37_79b9_u64;
    let mut rec: Vec<u8> = (0..MAIN_RECORD_LEN + shift)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state & 0xff) as u8
        })
        .collect();
    rec[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes()); // identity
    rec[42] = 3; // duration_sixteenths byte -> 4
    rec[45..49].copy_from_slice(&960u32.to_le_bytes()); // start_tick
    rec[91..95].copy_from_slice(&0u32.to_le_bytes()); // empty annotation
    rec[95..95 + SECOND_BLOCK_PREFIX.len()].copy_from_slice(&SECOND_BLOCK_PREFIX);
    rec[95 + 2 + SYMBOL_MARKER_OFFSET] = SYMBOL_MARKER; // a real entry's marker byte
    rec[95 + 2 + SYMBOL_KIND_OFFSET..][..4].copy_from_slice(&0u32.to_le_bytes()); // kind: staccato
    let sig = 129 + shift;
    rec[sig] = 0xff;
    rec[sig + 1] = 0xff;
    rec[sig + 2] = 0;
    rec[sig + 4] = 60;
    let notes = decode(&rec);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].start_tick, Some(960));
    assert_eq!(notes[0].identity, Some(0x1234_5678));
}

#[test]
fn real_record_with_the_second_block_and_no_annotation_decodes_correctly() {
    // Real `ELST` record captured 2026-09-07 (a genuine tied-note
    // continuation, per its predecessor's `tied_to_next: Some(true)` —
    // see the module docs' "A second, fixed-size block" section for the
    // corpus-wide impact this specific shape turned out to have): the
    // annotation length field is a genuine `0`, and the block sits
    // directly after it, making this record 186 bytes (149 + 37).
    // Before this shape was recognized, this exact record decoded as
    // `identity: Some(237), duration_sixteenths: Some(187), start_tick:
    // Some(0)` — the `187` is `0xba + 1`, a stray byte of the `d2 ba d1
    // ba` marker family, not real duration data. The real record's own
    // signature used this voice's alternate `0xE6 0x12` lead (see the
    // module docs' "An older, differently-signatured era" section);
    // substituted here for plain `FF FF` so this single isolated record
    // decodes without needing 15+ repetitions to pass
    // `discover_alt_marker`'s own threshold — unrelated to what this
    // test is checking.
    let payload: Vec<u8> = [
        0xd0, 0x96, 0xaa, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2b, 0x04, 0x00,
        0x00, 0x56, 0x08, 0x00, 0x00, 0x3e, 0x03, 0x00, 0x00, 0xed, 0x00, 0x00, 0x00, 0x80,
        0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x84, 0x00, 0x00, 0x00,
        0x0f, 0x06, 0x00, 0x00, 0x3e, 0xfd, 0xff, 0xff, 0x0f, 0x06, 0x00, 0x00, 0x3e, 0xfd,
        0xff, 0xff, 0x80, 0xbc, 0x02, 0x00, 0x00, 0x03, 0x00, 0xff, 0x00, 0x00, 0x00, 0x01,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x08, 0x02, 0x27, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x43, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 186);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 0x43);
    assert_eq!(notes[0].identity, Some(0x01aa_96d0));
    assert_eq!(notes[0].duration_sixteenths, Some(8));
    assert_eq!(notes[0].start_tick, Some(0));
}

#[test]
fn ignores_out_of_range_pitch() {
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[104] = 200;
    assert!(decode(&payload).is_empty());
}

#[test]
fn accepts_pitch_127_boundary() {
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[104] = 127;
    assert_eq!(decode(&payload).len(), 1);
}

#[test]
fn accepts_offset2_value_of_one() {
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[102] = 1;
    payload[104] = 60;
    assert_eq!(decode(&payload).len(), 1);
}

#[test]
fn rejects_offset2_value_of_two() {
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[102] = 2;
    payload[104] = 60;
    assert!(decode(&payload).is_empty());
}

#[test]
fn handles_payloads_too_short_to_contain_a_note_without_panicking() {
    // No payload shorter than 5 bytes can contain even the minimal
    // `FF FF ?? ?? <pitch>` signature — every length below that must
    // return empty rather than panicking on the `len() - 4` bound.
    for len in 0..=4 {
        assert!(decode(&vec![0xffu8; len]).is_empty(), "len={len}");
    }
}

#[test]
fn handles_a_signature_at_the_very_end_of_the_payload_without_panicking() {
    // The last possible signature start (i = payload.len() - 5) reads
    // its pitch byte from the payload's very last byte.
    let mut payload = vec![0u8; 5];
    payload[0] = 0xff;
    payload[1] = 0xff;
    payload[4] = 60;
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].offset, 4);
    assert_eq!(notes[0].duration_sixteenths, None);
    assert_eq!(notes[0].duration_ticks, None);
    assert_eq!(notes[0].start_tick, None);
    assert_eq!(notes[0].identity, None);
    // Not even one byte after the pitch to read `tied_to_next` from.
    assert_eq!(notes[0].tied_to_next, None);
}

#[test]
fn never_panics_on_a_maximally_dense_signature_payload() {
    // Adversarial worst case for the scanner: a signature match packed
    // into every possible position (`FF FF 00 ?? <valid pitch>`
    // repeated with a 1-byte stride), maximizing both the number of
    // matches found and how often a later match's back-offset fields
    // would reach into an earlier match's own bytes.
    let mut payload = vec![0u8; 2000];
    for (i, byte) in payload.iter_mut().enumerate() {
        *byte = match i % 5 {
            0 | 1 => 0xff,
            2 => 0,
            4 => 60,
            _ => 0,
        };
    }
    let notes = decode(&payload);
    assert!(!notes.is_empty());
    check_invariants(&payload, &notes);
}

#[test]
fn marker_of_one_is_not_treated_as_tied_when_a_chord_tail_chains_after_it() {
    // The false positive found via a real 3-note-chord PriMus capture
    // (see the module docs' "Chord-chain framing" section): a marker
    // byte of exactly 1 normally means "tied", but if another note's
    // signature is found shortly after, it actually means "more chord
    // tones follow" and `tied_to_next` must be `Some(false)`, not
    // `Some(true)`.
    let mut payload = vec![0u8; 200];
    payload[100] = 0xff;
    payload[101] = 0xff;
    payload[104] = 60;
    payload[104 + MARKER_FORWARD_OFFSET] = 1; // would mean "tied" in isolation
    // A second signature shortly after (within the chord-chain search
    // window) turns that marker into a chord-chain confirmation instead.
    payload[120] = 0xff;
    payload[121] = 0xff;
    payload[124] = 64;
    let notes = decode(&payload);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[0].tied_to_next, Some(false));
}

#[test]
fn never_panics_on_random_bytes() {
    // Deterministic, dependency-free fuzz sweep: many random lengths and
    // contents, biased toward the `0xff`/pitch-range bytes the scanner
    // actually looks for so it isn't just exercising the length-guard
    // fast path. Only asserts "doesn't panic" plus basic output
    // invariants — this is a regression guard, not a correctness check
    // (see `tests/notes_validate.rs` for that against real files).
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        // xorshift64star
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d)
    };
    for _ in 0..500 {
        let len = (next() % 300) as usize;
        let mut payload = vec![0u8; len];
        for byte in &mut payload {
            *byte = match next() % 4 {
                0 => 0xff,
                1 => (next() % 130) as u8, // spills slightly past the pitch range
                2 => 0,
                _ => (next() % 256) as u8,
            };
        }
        let notes = decode(&payload);
        check_invariants(&payload, &notes);
    }
}

/// Shared sanity checks for [`decode`]'s output against whatever
/// `payload` it was decoded from — used by the fuzz-style tests above,
/// where the exact notes found aren't predictable but these properties
/// must always hold.
fn check_invariants(payload: &[u8], notes: &[DecodedNote]) {
    let mut last_offset: Option<usize> = None;
    for note in notes {
        assert!(note.offset < payload.len());
        assert!(note.pitch <= 127);
        if let Some(last) = last_offset {
            assert!(
                note.offset > last,
                "note offsets must be strictly increasing"
            );
        }
        last_offset = Some(note.offset);
    }
}

#[test]
fn chord_notes_get_no_back_offset_fields() {
    // Real `ELST` payload from a controlled PriMus experiment: a single
    // quarter note (pitch 72), then a second note (pitch 77) added as a
    // chord tone at the same position — confirmed via a real PriMus
    // install (see the module docs' "chords" section) to get a much
    // shorter ~20-byte record rather than a full independent one. The
    // duration_sixteenths/duration_ticks/start_tick back-offset reads
    // for that second note would otherwise land inside the first note's
    // own record (confirmed: an earlier version of this decoder read a
    // garbage start_tick of 3,134,325,249 here) — they must be `None`
    // instead, while the first, normally-spaced note is unaffected.
    let payload: Vec<u8> = [
        0xe8, 0x1a, 0x97, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5e, 0x07, 0x00,
        0x00, 0xbc, 0x0e, 0x00, 0x00, 0x52, 0x06, 0x00, 0x00, 0x0c, 0x01, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00,
        0x05, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x48, 0x00, 0x08, 0x2d, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x4d, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    let notes = decode(&payload);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 72);
    assert_eq!(notes[0].start_tick, Some(0));
    assert_eq!(notes[0].duration_sixteenths, Some(4));
    assert_eq!(notes[0].identity, Some(0x0197_1ae8));
    assert_eq!(notes[1].pitch, 77);
    assert_eq!(notes[1].start_tick, None);
    assert_eq!(notes[1].duration_sixteenths, None);
    assert_eq!(notes[1].duration_ticks, None);
    assert_eq!(notes[1].identity, None);
    // Marker byte is 8 (nonzero) on note 0, and a chord tail is indeed
    // found chained right after it — not a tie.
    assert_eq!(notes[0].tied_to_next, Some(false));
}

#[test]
fn a_normal_note_after_a_chord_decodes_correctly_again() {
    // Real `ELST` payload: the same 2-note chord as above (pitch 72,
    // then chord tone 77, both at start_tick 0), followed by a third,
    // normally-spaced note (pitch 77 again, one quarter note later).
    // Confirms the chord fix doesn't over-suppress: once spacing
    // returns to a full record, the back-offset fields are trusted
    // again — this third note's start_tick correctly reads 960, not
    // `None` or something corrupted by the chord before it.
    let payload: Vec<u8> = [
        0xe8, 0x1a, 0x97, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00,
        0x00, 0x8c, 0x06, 0x00, 0x00, 0x51, 0x02, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00,
        0x05, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x48, 0x00, 0x08, 0x2d, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x4d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xf8, 0x1b, 0x97, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xd6, 0x06, 0x00, 0x00, 0xac, 0x0d, 0x00, 0x00, 0xca, 0x05, 0x00, 0x00, 0x0c,
        0x01, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0x05, 0x00, 0x01,
        0x01, 0x01, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00,
        0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
        0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x01, 0x01, 0x00, 0x08, 0x2d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x4d, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    let notes = decode(&payload);
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[2].pitch, 77);
    assert_eq!(notes[2].start_tick, Some(960));
    assert_eq!(notes[2].duration_sixteenths, Some(4));
    assert_eq!(notes[2].identity, Some(0x0197_1bf8));
    assert_eq!(notes[2].tied_to_next, Some(false));
}

#[test]
fn two_isolated_notes_both_decode_fully() {
    // Real `ELST` payload captured 2026-09-07 via `examples/dump_elst_raw.rs`
    // against a fresh PriMus install: two plain, non-chord quarter notes
    // (both pitch 65) placed sequentially. This is the experiment that
    // pinned down a normal record's length as exactly 149 bytes — the
    // second note's own leading identity field starts at byte offset 149
    // exactly. See the module docs' "Chord-chain framing" section.
    let payload: Vec<u8> = [
        0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00,
        0x00, 0x8c, 0x06, 0x00, 0x00, 0x51, 0x02, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00,
        0x01, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x41, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xe0, 0x4f, 0x96, 0x01, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd6, 0x06, 0x00, 0x00, 0xac, 0x0d, 0x00, 0x00,
        0xca, 0x05, 0x00, 0x00, 0x0c, 0x01, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0xc0, 0x03,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa,
        0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2,
        0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80,
        0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x01, 0x26, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x41, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 298);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].offset, 133);
    assert_eq!(notes[1].offset, 282);
    assert_eq!(
        notes[1].offset - notes[0].offset,
        MAIN_RECORD_LEN,
        "a normal record is exactly 149 bytes"
    );
    for note in &notes {
        assert_eq!(note.pitch, 65);
        assert_eq!(note.duration_sixteenths, Some(4));
        assert_eq!(note.duration_ticks, Some(960));
        assert_eq!(note.tied_to_next, Some(false));
    }
    assert_eq!(notes[0].start_tick, Some(0));
    assert_eq!(notes[1].start_tick, Some(960));
}

#[test]
fn chord_alone_and_chord_then_note_use_the_confirmed_23_byte_tail_shape() {
    // Real `ELST` payloads captured 2026-09-07: a 2-note chord (pitch 65
    // + 76) as the only content, and the same chord followed by a
    // trailing plain note (pitch 65 again). This capture's compact tail
    // is 23 bytes (3 leading zero bytes before its own `FF FF`) rather
    // than the 18-byte, no-leading-zeros shape the older real fixtures
    // above show — see the module docs' "Chord-chain framing" section
    // for why [`decode`] handles both without hard-coding either length.
    let chord_alone: Vec<u8> = [
        0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5e, 0x07, 0x00,
        0x00, 0xbc, 0x0e, 0x00, 0x00, 0x52, 0x06, 0x00, 0x00, 0x0c, 0x01, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00,
        0x01, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x41, 0x00, 0x07, 0x2c, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x4c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(chord_alone.len(), 172);
    let notes = decode(&chord_alone);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 65);
    assert_eq!(notes[0].start_tick, Some(0));
    assert_eq!(notes[0].tied_to_next, Some(false)); // marker 7, but a tail follows
    assert_eq!(notes[1].pitch, 76);
    // The second tone shares the chord record's fields.
    assert_eq!(notes[1].start_tick, Some(0));
    assert_eq!(notes[1].duration_sixteenths, notes[0].duration_sixteenths);
    assert_eq!(notes[1].identity, notes[0].identity);
    assert_eq!(notes[1].measure, notes[0].measure);
    assert_eq!(notes[1].tied_to_next, Some(false));

    // Same chord, immediately followed by a separate, fully-spaced
    // plain note (pitch 65 again) one beat later — confirms the 23-byte
    // tail's length holds regardless of what follows it: the trailing
    // note's own identity starts exactly 172 (149 + 23) bytes in, and it
    // decodes with full back-offset fields again.
    let chord_then_note: Vec<u8> = [
        0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0x03, 0x00,
        0x00, 0x8c, 0x06, 0x00, 0x00, 0x51, 0x02, 0x00, 0x00, 0xf5, 0x00, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00,
        0x01, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x41, 0x00, 0x07, 0x2c, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x4c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xe0, 0x4f, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xd6, 0x06, 0x00, 0x00, 0xac, 0x0d, 0x00, 0x00, 0xca, 0x05, 0x00, 0x00, 0x0c,
        0x01, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0xc0, 0x03, 0x00, 0x00, 0x05, 0x00, 0x01,
        0x01, 0x01, 0x00, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0x00,
        0x00, 0x00, 0x01, 0x02, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba,
        0xd1, 0xba, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x01, 0x01, 0x00, 0x01, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x41, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(chord_then_note.len(), 321);
    let notes = decode(&chord_then_note);
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[0].offset, 133);
    assert_eq!(notes[1].offset, 156);
    assert_eq!(notes[2].offset, 305);
    assert_eq!(notes[2].offset - notes[1].offset, MAIN_RECORD_LEN); // tail's pitch to the next main record's pitch
    assert_eq!(notes[2].pitch, 65);
    assert_eq!(notes[2].start_tick, Some(960));
    assert_eq!(notes[2].duration_sixteenths, Some(4));
    assert_eq!(notes[2].identity, Some(0x0196_4fe0));
}

#[test]
fn chord3_alone_chains_through_two_compact_tails() {
    // Real `ELST` payload captured 2026-09-07: a single 3-note chord
    // (pitches 55, 65, 76 — clicked in a different order, but PriMus
    // writes chord tones pitch-sorted ascending) and nothing else. The
    // main record's own marker byte is exactly `1` — the same value the
    // "Ties" section's real experiment established as a genuine tie —
    // yet this note demonstrably has two more chord tones chained after
    // it, not a tie. This is the concrete false positive that motivated
    // checking for a chained signature before trusting the marker value
    // as `tied_to_next`. See the module docs' "Chord-chain framing"
    // section.
    let payload: Vec<u8> = [
        0xd0, 0x4e, 0x96, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5e, 0x07, 0x00,
        0x00, 0xbc, 0x0e, 0x00, 0x00, 0x52, 0x06, 0x00, 0x00, 0x0c, 0x01, 0x00, 0x00, 0xc0,
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00,
        0x00, 0xb2, 0xfa, 0xb1, 0xfa, 0xb2, 0xfa, 0xb1, 0xfa, 0x00, 0x00, 0x00, 0x01, 0x02,
        0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0xd2, 0xba, 0xd1, 0xba, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd0, 0x80, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x03, 0x00,
        0xfb, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x37, 0x00, 0x01, 0x26, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        0x00, 0x64, 0x41, 0x00, 0x07, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x64, 0x4c, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
    .to_vec();
    assert_eq!(payload.len(), 195);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[0].pitch, 55);
    assert_eq!(notes[1].pitch, 65);
    assert_eq!(notes[2].pitch, 76);
    // The concrete false-positive fix: marker == 1 on note 0, but it's
    // demonstrably not a tie.
    assert_eq!(notes[0].tied_to_next, Some(false));
    assert_eq!(notes[1].tied_to_next, Some(false));
    assert_eq!(notes[2].tied_to_next, Some(false));
    for note in &notes[1..] {
        assert_eq!(note.start_tick, Some(0));
        assert_eq!(note.duration_sixteenths, notes[0].duration_sixteenths);
        assert_eq!(note.identity, notes[0].identity);
    }
    assert_eq!(notes[0].start_tick, Some(0));
}

fn from_hex(hex: &[&str]) -> Vec<u8> {
    let hex: String = hex.concat();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

/// Real bytes from PriMus's bundled "Invention 1 C-Dur.pri" voice 0 —
/// its first three note records (143 bytes each, staff-step format, no
/// stored MIDI pitch). Bach's right hand opens with a sixteenth rest,
/// then C4 D4 E4 in sixteenths, which is exactly what decodes.
#[test]
fn staff_step_format_real_sample() {
    let payload = from_hex(&[
        "389df003000000000000000000000000000000000000000000bc01000078030000c6000000f6000000f0000000f00000",
        "000700010101000001b2fab1fab2fab1fa0000000102b2fab1fab2fab1fad2bad1ba0001000000ffffff7f0000000000",
        "00000000000000000000010100fe2300000000000000000000000000006ce81200000000000000000000000000000010",
        "577002000000000000000000000000000000000000000000bc01000078030000c6000000f6000000f0000000e0010000",
        "0700010101000001b2fab1fab2fab1fa0000000102b2fab1fad2bad1bad2bad1ba0000000000ffffff7f000000000000",
        "000000000000000000010100ff2400000000000000000000000000006ce8120000000000000000000000000000000059",
        "7002000000000000000000000000000000000000000000bc01000078030000c6000000f6000000f0000000d002000007",
        "00010101000001b2fab1fab2fab1fa0000000102b2fab1fad2bad1bab2fab1fa0002000000ffffff7f00000000000000",
        "0000000000000000010100002500000000000000000000000000006ce812000000000000000000000000000000",
    ]);
    assert_eq!(count_record_formats(&payload), (3, 0));
    let notes = decode(&payload);
    let got: Vec<_> = notes
        .iter()
        .map(|n| {
            (
                n.pitch,
                n.staff_step,
                n.alteration,
                n.start_tick,
                n.duration_sixteenths,
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (60, Some(35), Some(0), Some(240), Some(1)),
            (62, Some(36), Some(0), Some(480), Some(1)),
            (64, Some(37), Some(0), Some(720), Some(1)),
        ]
    );
    assert!(
        notes
            .iter()
            .all(|n| !n.pitch_stored && n.tied_to_next == Some(false))
    );
    assert_eq!(notes[0].identity, Some(66_100_536));
    // Treble clef: C4 on the first ledger line below, E4 on the bottom line.
    assert_eq!(
        notes.iter().map(|n| n.staff_position).collect::<Vec<_>>(),
        vec![Some(-2), Some(-1), Some(0)]
    );
}

/// Real bytes from PriMus's bundled "Fröhlicher Landmann.pri" voice 0 —
/// one staff-step record holding a three-tone chord (C4 F4 A4, an
/// F-major triad in this F-major piece): one note per tone, sharing the
/// record's identity and timing.
#[test]
fn staff_step_format_real_chord() {
    let payload = from_hex(&[
        "584e700200000000000000000000000100000000000000000062020000c40400006c010000f6000000e0010000e00100",
        "000600010101000001b2fab1fab2fab1fa0000000102b2fab1fab2fab1fad2bad1ba00010000003bffff7f0000000000",
        "00000000000000000000030300fe230000000000000000000000000000ffff0000012600000000000000000000000000",
        "00ffff000003280000000000000000000000000000ffff00000000000000000000000000000000",
    ]);
    let notes = decode(&payload);
    assert_eq!(
        notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![60, 65, 69]
    );
    assert!(
        notes
            .iter()
            .all(|n| n.identity == Some(40_914_520) && n.start_tick == Some(480))
    );
}

#[test]
fn pitch_from_staff_step() {
    assert_eq!(pitch_from_step(35, 0), Some(60)); // C4
    assert_eq!(pitch_from_step(40, 0), Some(69)); // A4
    assert_eq!(pitch_from_step(38, 1), Some(66)); // F#4
    assert_eq!(pitch_from_step(41, -1), Some(70)); // Bb4
    assert_eq!(pitch_from_step(0, -1), None);
}

/// Real bytes from "Sombody that...GO, ´23.pri" voice 14 (Groove corpus,
/// its "Standard Kit" drum staff): one percussion event's main record
/// (pitch byte `0xFF`, the low tom spelled as A2 right after it) and
/// the compact record carrying the sound's stored key, 45. One note
/// comes out, with the main record's identity and timing.
#[test]
fn percussion_event_real_sample() {
    let payload = from_hex(&[
        "88a15201000000000000000000000004000000000000000000ce0200009c050000fc010000d2000000c0030000000000",
        "000500010101000000b2fab1fab2fab1fa0000000202d2bad1bad2bad1bad2bad1ba0000000001ffffff7f0000000000",
        "000000000300010100000000000102000000000000000000000000000000000000ffff0064ff00011a00000000000000",
        "0000000000000000ffff005a2d000000000000000000000000000100",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    let n = notes[0];
    assert_eq!(
        (n.pitch, n.percussion, n.identity, n.start_tick),
        (45, true, Some(22_192_520), Some(0))
    );
    assert_eq!(n.staff_position, Some(1));
}

/// Real bytes from PriMus's bundled "Drumpattern.pri" voice 0 — a
/// staff-step-format percussion tone storing `0x80 | 42` (closed
/// hi-hat) where a staff step would be.
#[test]
fn staff_step_percussion_real_sample() {
    let payload = from_hex(&[
        "e0f14502000000000000000000000000000000000000000000bc0100007803000002010000ba000000f0000000000000",
        "000700010101000000b2fab1fad2bad1ba0000000e02b2fab1fab2fab1fad2bad1ba0000000000ffffff7f0000000000",
        "0000000000000000000001010009aa0000000800000000000000000000ffff00000000000000000000000000000000",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].pitch, notes[0].percussion, notes[0].staff_step),
        (42, true, None)
    );
    // The closed hi-hat's line in PriMus's own GM drum map (`drummaps.lua`).
    assert_eq!(notes[0].staff_position, Some(9));
}

/// Real bytes from the Columbussoft "Blaeserheft-WeihnachtenA4.pri"
/// voice 320: a note whose signature lead reads `7C 00` instead of
/// `FF FF`, so the scan can't find it — recovered from its record's
/// sentinel because its staff step (41, B4) and alteration (-1) spell
/// exactly its stored pitch, 70 (B♭4).
#[test]
fn anchored_recovery_real_sample() {
    let payload = from_hex(&[
        "b8c69c070000000000000000000000010000000000000000007d040000fa0800007e030000ff00000080070000000000",
        "000400010101000000b2fab1fad2bad1ba0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f1800000045",
        "646974496d706f727446696c6528343535352c3234312900000000000000010100000000000101000429ff0000000000",
        "0000000000000000007c00006446000000000000000000000000000000",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].pitch, notes[0].staff_step, notes[0].alteration),
        (70, Some(41), Some(-1))
    );
    assert!(notes[0].pitch_stored && notes[0].identity.is_some());
}

/// Checks `payload` holds exactly one note carrying `lines`, at `pitch`.
fn assert_note_text(payload: &[u8], lines: &[&str], pitch: u8) {
    let texts = decode_lyrics(payload);
    assert_eq!(texts.len(), 1);
    assert_eq!(
        texts[0]
            .1
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        lines
    );
    let notes = decode(payload);
    let note = notes
        .iter()
        .find(|n| n.identity == Some(texts[0].0))
        .expect("text's note decodes");
    assert_eq!(note.pitch, pitch);
}

/// Real bytes from PriMus's bundled "Mozart-Ave Verum.pri" voice 0: the
/// syllable "cru" (in-cru-ce), in the older text-block layout, on D5.
#[test]
fn note_text_older_layout_real_sample() {
    let payload = from_hex(&[
        "00523b0100000000000000000000000c000000000000000000ec040000d809000033020000b9020000000f0000000000",
        "000300010101000000b2fab1fad2bad1ba0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000001",
        "d2bad1ba0000000003000000637275ffff0000be01c0ff000001b2fab1fad2bad1ba0003000000000000000000000000",
        "00000000000000010104062b00000000000000000000000000006ce812000100000000000000000000000000",
    ]);
    assert_note_text(&payload, &["cru"], 74);
}

/// Real bytes from PriMus's bundled "Liedblatt.pri" voice 2: one note
/// carrying two verses' syllables at once ("Tü" and "Ni"), on G4.
#[test]
fn note_text_two_verses_real_sample() {
    let payload = from_hex(&[
        "68e58201000000000000000000000001000000000000000000df010000be03000012000000cd010000e0010000000000",
        "000600010101000000b2fab1fab2fab1fa0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000002",
        "d2bad1ba000000000200000054fcffff00003001c9ff000001b2fab1fad2bad1ba000200000018001800020000004e69",
        "ffff00001001d9ff000001b2fab1fad2bad1ba0002000000180018000000000000000000000001010002270000000000",
        "000000000000000000f85e05000000000000000000000000000000",
    ]);
    assert_note_text(&payload, &["T\u{fc}", "Ni"], 67);
    // Both are first syllables of their word: "Tü-re", "Ni-ko-laus".
    let (identity, lines) = decode_lyrics(&payload).remove(0);
    assert!(lines.iter().all(|l| l.connector == LyricConnector::Hyphen));
    // Writing: the same lines back reproduce the bytes; new ones decode
    // back; none leaves the note itself intact.
    assert_eq!(
        with_note_lyrics(&payload, identity, &lines, None).unwrap(),
        payload
    );
    let edited = [
        LyricLine {
            text: "Kü".into(),
            connector: LyricConnector::Hyphen,
        },
        LyricLine::new("Mond"),
    ];
    let changed = with_note_lyrics(&payload, identity, &edited, None).unwrap();
    assert_eq!(decode_lyrics(&changed)[0].1, edited);
    assert_eq!(
        decode(&changed).iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![67]
    );
    let removed = with_note_lyrics(&payload, identity, &[], None).unwrap();
    assert_eq!(decode_lyrics(&removed), vec![]);
    assert_eq!(decode(&removed)[0].identity, Some(identity));
    // With nothing to model a new line on, adding is refused.
    assert_eq!(with_note_lyrics(&removed, identity, &edited, None), None);
}

/// Real bytes from PriMus's bundled "De-Neues in PriMus 1.1.pri" (the
/// verse-label example): "Mei-" in two verses labelled "Vorsänger:" and
/// "Chor:", on A4 — a labelled block, its lines in (syllable, label)
/// pairs.
#[test]
fn note_text_verse_labels_real_sample() {
    let payload = from_hex(&[
        "d0333001000000000000000000000002000000000000000000460300008c060000d80000006e020000c0030000000000",
        "000500010101000000b2fab1fab2fab1fa0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000004",
        "b2fab1fa00000000d2bad1ba030000004d6569ffff0000340260ff000001b2fab1fad2bad1ba00030000000000000000",
        "000a000000566f7273e46e6765723affff00001106daf8000000d2bad1bad2bad1ba000a000000000000000000000000",
        "0000000000000000000000030000004d6569ffff0000340260ff000001b2fab1fad2bad1ba0003000000000000000000",
        "0500000043686f723affff00001d03cefb000000d2bad1bad2bad1ba0005000000000000000000000000000000000003",
        "00010100000000000101000328000000000000000000000000000000ffff006445000000000000000000000000007c00",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [69]);
    let (identity, lines) = decode_lyrics(&payload).remove(0);
    assert_eq!(identity, notes[0].identity.unwrap());
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["Mei", "Mei"]);
    assert!(lines.iter().all(|l| l.connector == LyricConnector::Hyphen));
    assert_eq!(
        decode_verse_labels(&payload),
        [(
            identity,
            vec!["Vors\u{e4}nger:".to_string(), "Chor:".to_string()]
        )]
    );
    // Such a block isn't rewritten.
    assert_eq!(with_note_lyrics(&payload, identity, &lines, None), None);
}

#[test]
fn chord_diagrams_roundtrip() {
    // Übung 4's C, as PriMus Free saved it.
    let c = [
        0x06, 0x00, 0x00, 0xd8, 0x9f, 0x2d, 0x01, 0x10, 0x1f, 0x03, 0x02, 0x1e, 0x01, 0x1e,
        0x01, 0x00, 0x00,
    ];
    let d = ChordDiagram::decode(&c).unwrap();
    assert_eq!(d.frets, [None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
    assert_eq!(d.base_fret, 1);
    assert_eq!(d.encode(), c);
    // An entry with a diagram is the newer class, and reads back.
    let chord = ChordSymbol {
        diagram: Some(d),
        ..ChordSymbol::parse("C").unwrap()
    };
    let entry = chord_entry_bytes(&chord).unwrap();
    assert_eq!(
        chord_entry_base_len(&entry, 0),
        Some(CHORD_ENTRY_BASE_LEN + CHORD_V2_EXTRA_LEN)
    );
    assert_eq!(symbol_entry_len(&entry, 0), Some(entry.len()));
    let plain = chord_entry_bytes(&ChordSymbol::parse("C").unwrap()).unwrap();
    assert_eq!(plain.len(), CHORD_ENTRY_BASE_LEN);
}

/// Real bytes from PriMus's bundled "Chopin Prelude No4-e-moll.pri"
/// voice 0: a B4 carrying the text "espressivo" in the "Expression"
/// paragraph style — a text entry in its symbol list.
#[test]
fn note_text_entry_real_sample() {
    let payload = from_hex(&[
        "3053700200000000000000000000000100000000000000000051050000a20a000077030000da010000400b0000000000",
        "000401010101000002d2bad1bad2bad1ba0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000000",
        "010000000300000080fdffff350000000f00000000000100640000000000000000d2bad1ba2800f0faff000000000002",
        "d2bad1baff46060000000000000a0000006573707265737369766f0a0000000c020c020c020c020c020c020c020c020c",
        "020c020000000080fd0000000000000000000001010004290000000000000000000000000000009cf100000000000000",
        "0000000000006c00",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [71]);
    let (identity, texts) = decode_note_texts(&payload).remove(0);
    assert_eq!(identity, notes[0].identity.unwrap());
    assert_eq!(texts.len(), 1);
    assert_eq!((texts[0].text.as_str(), texts[0].style), ("espressivo", 15));
    // The list parses to its end, and the text isn't a plain symbol.
    let (s, _) = sentinel_records(&payload).next().unwrap();
    assert!(record_extras(&payload, s).unwrap().q.is_some());
    assert!(
        decode_note_symbols(&payload)
            .iter()
            .all(|(_, v)| v.is_empty())
    );
}

/// Real bytes from "Shape of My Heart GO ´25.pri" voice 10 (Groove
/// corpus): the syllable "the" in the newer layout (one more marker in
/// its header), on A3. The block's own bytes include an `ff ff 00 00`
/// run that the signature scan must not mistake for a note.
#[test]
fn note_text_newer_layout_real_sample() {
    let payload = from_hex(&[
        "70d3c80100000000000000000000000800000000000000000013030000780300000000000013030000f0000000900600",
        "000700010101000001b2fab1fab2fab1fa0000000102b2fab1fad2bad1bab2fab1fa0000000000ffffff7f0000000001",
        "d2bad1ba00000000d2bad1ba03000000746865ffff0000ab01a5ff000000d2bad1bad2bad1ba00030000000000000000",
        "0000000000030001010000000000010100fc21000000000000000000000000000000ffff006439000000000000000000",
        "000000000000",
    ]);
    assert_note_text(&payload, &["the"], 57);
    assert_eq!(decode(&payload).len(), 1);
}

/// Real bytes from "Dancing Queen GO ´24.pri" voice 0 (Groove corpus): a
/// note record carrying a 64-byte insert this crate doesn't decode, so
/// no back-offset shift explains where its pitch sits. Found anyway by
/// its sentinel, its fields come from its own record — the identity a
/// real `TIES` record references.
#[test]
fn record_anchoring_real_sample() {
    let payload = from_hex(&[
        "2043d50100000000000000000000001d0000000000000000007d040000fa0800007e030000ff00000080070000000000",
        "000400010101000000d2bad1bad2bad1ba0000000102d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000000",
        "0100000001000000060000003b010000a0feffff9806000048feffff00000000000000000300000000001e0000320046",
        "0000b2fab1fa0000000001003b01a8ff0100ff00030001010000000000010108072c0000000000000006ff0000000000",
        "00ffff00644c010000000000000000000000000000",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    let n = notes[0];
    assert_eq!(n.offset, 197);
    assert_eq!(
        (n.pitch, n.identity, n.duration_ticks, n.start_tick),
        (76, Some(0x01d5_4320), Some(1920), Some(0))
    );
}

/// Real bytes from the Columbussoft "Schneeflöckchen, Weißröckchen.pri"
/// voice 0: a G4 half note carrying one symbol, the breath mark (kind
/// 133) PriMus draws after it — identified by rendering this very
/// record with the kind byte changed (see the module docs' "Note
/// symbols").
#[test]
fn note_symbol_real_sample() {
    let mut payload = from_hex(&[
        "98e7ae020000000000000000000000040000000000000000007d040000fa0800007e030000ff00000080070000000000",
        "000400010101000000b2fab1fab2fab1fa0000000102d2bad1bad2bad1bad2bad1ba0000000000d080807f0000000000",
        "010000000000000000000000850000000004000024fdffff0004000024fdffff80bc0200000300ff0003000101000000",
        "00000101000227000000000000000000000000000000ffff006443000000000000000000000000000000",
    ]);
    let notes = decode(&payload);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].pitch, 67);
    let symbols = decode_note_symbols(&payload);
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].0, notes[0].identity.unwrap());
    assert_eq!(symbols[0].1.len(), 1);
    let symbol = symbols[0].1[0];
    assert_eq!(
        (symbol.kind, symbol.name()),
        (133, Some("breath mark (tick)"))
    );
    assert_eq!(symbol.placement, [1024, -732, 1024, -732]);
    assert_eq!(symbol.offset(), (0, 0));
    // Writing symbols: removing the breath mark shrinks the record by
    // one entry and clears the follow flag; adding two grows it by two,
    // flagging the second entry; writing the original back restores
    // the bytes exactly.
    let identity = notes[0].identity.unwrap();
    let none = with_note_symbols(&payload, identity, &[]).unwrap();
    assert_eq!(none.len(), payload.len() - SYMBOL_ENTRY_LEN);
    assert_eq!(decode_note_symbols(&none), vec![]);
    assert_eq!(decode(&none)[0].pitch, 67);
    let two = with_note_symbols(&none, identity, &[NoteSymbol::new(112), NoteSymbol::new(2)])
        .unwrap();
    assert_eq!(two.len(), payload.len() + SYMBOL_ENTRY_LEN);
    let kinds: Vec<u8> = decode_note_symbols(&two)[0]
        .1
        .iter()
        .map(|s| s.kind)
        .collect();
    assert_eq!(kinds, vec![112, 2]);
    assert_eq!(decode(&two)[0].identity, Some(identity));
    assert_eq!(
        with_note_symbols(&payload, identity, &[symbol]).unwrap(),
        payload
    );
    assert_eq!(with_note_symbols(&payload, 0xdead_beef, &[]), None);
    // The same record with the kind patched to 0 reads as staccato.
    payload[108] = 0;
    assert_eq!(
        decode_note_symbols(&payload)[0].1[0].name(),
        Some("staccato")
    );
    assert!(
        !NoteSymbol {
            kind: 116,
            placement: [0; 4],
            small: false,
            glyph: 0,
        }
        .fingering()
        .is_some()
    );
    assert_eq!(
        NoteSymbol {
            kind: 93,
            placement: [0; 4],
            small: false,
            glyph: 0,
        }
        .fingering(),
        Some(3)
    );
}

/// A real tablature note: the first record of the guitar staff in
/// PriMus's bundled "De-Neues in PriMus 1.1.pri" (a G4 quarter at fret
/// 3 of the high E string, with a bend symbol), whose string and fret
/// stand where other notes have the `FF FF` signature lead.
#[test]
fn tablature_note_real_sample() {
    let payload = from_hex(&[
        "407e2501000000000000000000000000000000000000000000460300008c06000097020000af000000c0030000000000",
        "000500010101000002d2bad1bab2fab1fa0000000f02d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000000",
        "01000000010000000e000000490000009dfaffffdf0000009dfaffff00000000000000000000000000001e0000320046",
        "0000b2fab1fa0000000049000000e1f7ffff0202b2fab1fa490000000000ff000300010100000000000101000a0a0000",
        "000000000000000000000000000503006443000000000000000000000000000000",
    ]);
    assert!(decode(&payload).is_empty());
    let guitar = [40, 45, 50, 55, 59, 64];
    let notes = decode_tablature(&payload, &guitar);
    assert_eq!(notes.len(), 1);
    let n = &notes[0];
    assert_eq!(n.pitch, 67);
    assert_eq!(
        (n.measure, n.start_tick, n.duration_ticks),
        (Some(0), Some(0), Some(960))
    );
    assert_eq!(
        tab_position(&payload, n.offset, &guitar),
        Some(TabPosition { string: 5, fret: 3 })
    );
    // Another tuning doesn't give that pitch there.
    assert_eq!(
        tab_position(&payload, n.offset, &[40, 45, 50, 55, 59, 65]),
        None
    );
}

/// Real tremolos: an eighth with one stroke in "Avengers GO ´25.pri"
/// (pitch-signature format; the MIDI export plays it as two 16ths), and
/// a half with two strokes in PriMus's bundled "PriMus-Notation-1.pri"
/// (staff-step format), whose "four dots" symbol entry moves the
/// tremolo bytes relative to the extras' end but not to the triple.
#[test]
fn tremolo_real_samples() {
    let eighth = from_hex(&[
        "c0a33d0100000000000000000000002800000000000000000062020000c40400006d010000f5000000e0010000000000",
        "000600010101000001b2fab1fab2fab1fa0000000102b2fab1fab2fab1fad2bad1ba0000000000ffffff7f0000000000",
        "000000000700010101010000000101000227000000000000000000000000000000ffff01644300000000000000000000",
        "0000000000",
    ]);
    let t = Tremolo {
        strokes: 1,
        alternating: false,
        tuplet: (1, 1),
    };
    assert_eq!(decode_tremolos(&eighth), vec![(0x013d_a3c0, t)]);
    let half = from_hex(&[
        "88d235010000000000000000000000000000000000000000007d040000fa0800006d0300001001000080070000500a00",
        "000400010101000000b2fab1fab2fab1fa0000000202d2bad1bad2bad1bad2bad1ba0000000000ffffff7f0000000000",
        "0100000000000000000000008a000000cdffffffd4fbffffcdffffffd4fbffff80000000000000070201000000010100",
        "031c0000000300000000000000000000ffff00000000000000000000000000000000",
    ]);
    let t = Tremolo {
        strokes: 2,
        alternating: false,
        tuplet: (1, 1),
    };
    assert_eq!(decode_tremolos(&half), vec![(0x0135_d288, t)]);
}

#[test]
fn glissando_entries_encode_and_size_in_both_layouts() {
    let g = NoteGraphic {
        points: [315, -440, 1500, -704],
        end: LineEnd::FilledArrow,
        thickness: 0x57,
        ..NoteGraphic::glissando(LineShape::Straight { dashes: 2 })
    };
    let e = glissando_entry_bytes(&g).unwrap();
    assert_eq!(symbol_entry_len(&e, 0), Some(64));
    assert_eq!(read_u32_at(&e, GRAPHIC_POINTS + 12), Some(-704i32 as u32));
    assert_eq!(e[GRAPHIC_LINE..GRAPHIC_LINE + 3], [0, 2, 4]);
    assert_eq!(e[GRAPHIC_THICKNESS], 0x57);
    assert_eq!(
        e[GLISSANDO_X1_COPY..GLISSANDO_X1_COPY + 2],
        315i16.to_le_bytes()
    );
    // The older layout: the same fields without the 9 bytes ending in
    // the marker at +49.
    let mut old = e[..44].to_vec();
    old.extend_from_slice(&e[53..]);
    old.extend_from_slice(&[0; 9]);
    assert_eq!(symbol_entry_len(&old, 0), Some(55));
    assert!(glissando_entry_bytes(&NoteGraphic { kind: 14, ..g }).is_none());
}
