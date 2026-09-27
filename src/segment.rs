use crate::pstring::{PString, looks_like_text};
use crate::tag::is_known_tag;

/// One token of a tokenized `.pri` byte stream.
///
/// A `.pri` stream is parsed into a flat list of segments that, concatenated
/// back together, reproduce the original bytes exactly. This is what makes
/// reading-and-writing lossless even though most of the format (in particular
/// the actual note/rhythm data) isn't understood: unrecognized bytes simply
/// become `Raw` segments that are carried through unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A recognized 4-byte chunk tag (`GUIS`, `VOBJ`, `STAF`, `VOIC`, ...).
    Tag([u8; 4]),
    /// A length-prefixed text field (name, title, style id, ...).
    Str(PString),
    /// Bytes with no known structure, preserved verbatim.
    Raw(Vec<u8>),
}

// 1-byte "strings" are excluded: a numeric field can coincidentally look like
// a length-1 printable string whose one byte happens to be the first letter
// of a real tag immediately following it, which would eat that tag's first
// byte and hide it from the tokenizer entirely (observed with `VOIC`).
// Genuine single-character text (e.g. single-letter rehearsal marks) still
// round-trips correctly, just as an (opaque) `Raw` segment instead of `Str`.
const MIN_STR_LEN: u32 = 2;
const MAX_STR_LEN: u32 = 200;

/// Whether treating `data[start..end]` as a string body would swallow a
/// known tag: either the body *is* a tag (a `u32` 4 right before `VOIC`), or
/// a tag starts inside the body and runs past its end (a `u32` 2 right
/// before `VOIC` reads as the 2-char string `"VO"`). Both happen in real
/// files — a small count field directly followed by the next voice's `VOIC`
/// — and would hide that tag, merging two voices into one. A tag fully
/// *inside* a longer body is left alone: that's plausible real text (an
/// instrument called `"DRUMS"`), not a misread.
fn swallows_tag(data: &[u8], start: usize, end: usize) -> bool {
    if end - start == 4 && is_known_tag(&data[start..end]).is_some() {
        return true;
    }
    (end.saturating_sub(3).max(start)..end).any(|p| {
        data.get(p..p + 4)
            .is_some_and(|w| is_known_tag(w).is_some())
    })
}

/// Tokenize a raw `.pri` inner stream into segments.
///
/// Every byte of `data` is accounted for by exactly one segment, so
/// `serialize_segments(&parse_segments(data)) == data` always holds.
pub(crate) fn parse_segments(data: &[u8]) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut raw_buf: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let n = data.len();

    macro_rules! flush_raw {
        () => {
            if !raw_buf.is_empty() {
                segments.push(Segment::Raw(std::mem::take(&mut raw_buf)));
            }
        };
    }

    while i < n {
        if i + 4 <= n {
            if let Some(tag) = is_known_tag(&data[i..i + 4]) {
                flush_raw!();
                segments.push(Segment::Tag(tag));
                i += 4;
                continue;
            }

            let len = u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
            if (MIN_STR_LEN..=MAX_STR_LEN).contains(&len) {
                let len = len as usize;
                if i + 4 + len <= n {
                    let body = &data[i + 4..i + 4 + len];
                    if looks_like_text(body) && !swallows_tag(data, i + 4, i + 4 + len) {
                        flush_raw!();
                        segments.push(Segment::Str(PString::from_raw(body.to_vec())));
                        i += 4 + len;
                        continue;
                    }
                }
            }
        }

        raw_buf.push(data[i]);
        i += 1;
    }
    flush_raw!();

    segments
}

/// Reassemble segments back into bytes.
pub(crate) fn serialize_segments(segments: &[Segment]) -> Vec<u8> {
    let mut out = Vec::with_capacity(segments.len() * 8);
    for seg in segments {
        match seg {
            Segment::Tag(t) => out.extend_from_slice(t),
            Segment::Str(s) => s.write_into(&mut out),
            Segment::Raw(bytes) => out.extend_from_slice(bytes),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_arbitrary_bytes() {
        let data = b"\x01\x02\x03\x04GUIS\x00\x00\x00\x00\x06\x00\x00\x00PriMus\xff\xff\xff\xffSTAF\x05\x00\x00\x00Fl.1\xf6";
        let segments = parse_segments(data);
        assert_eq!(serialize_segments(&segments), data.to_vec());
    }

    /// A small count field directly before a tag must not be read as a
    /// string length that swallows (part of) the tag — seen in real files
    /// right before `VOIC`.
    #[test]
    fn count_before_tag_does_not_swallow_it() {
        for count in [2u32, 3, 4] {
            let mut data = Vec::new();
            data.extend_from_slice(&count.to_le_bytes());
            data.extend_from_slice(b"VOIC");
            data.extend_from_slice(&[0x00, 0xff, 0xff, 0xff]);
            let segments = parse_segments(&data);
            assert!(
                segments.contains(&Segment::Tag(*b"VOIC")),
                "count {count}: {segments:?}"
            );
            assert_eq!(serialize_segments(&segments), data);
        }
    }

    #[test]
    fn finds_tags_and_strings() {
        let mut data = Vec::new();
        data.extend_from_slice(b"GUIS");
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&6u32.to_le_bytes());
        data.extend_from_slice(b"PriMus");
        let segments = parse_segments(&data);
        assert_eq!(segments[0], Segment::Tag(*b"GUIS"));
        assert!(matches!(&segments[1], Segment::Raw(r) if r.len() == 4));
        assert!(matches!(&segments[2], Segment::Str(s) if s.text() == "PriMus"));
    }
}
