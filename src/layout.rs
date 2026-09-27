use crate::segment::Segment;
use crate::tag;

/// Segment indices for one paragraph/character style entry in the `GUIS` table.
#[derive(Clone, Debug)]
pub struct StyleLayout {
    pub id: usize,
    pub native_name: usize,
    pub english_name: usize,
    pub font_name: usize,
}

/// Cached segment-index map built once after parsing, so lookups by field
/// (title, instrument names, fonts, styles, ...) are O(1) instead of rescanning
/// the whole segment list. Stays valid for the lifetime of a document because
/// editing [`crate::pstring::PString`] text never changes the segment list's
/// shape (see [`crate::segment`]).
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub title: Option<usize>,
    pub fonts: Vec<usize>,
    pub styles: Vec<StyleLayout>,
    pub instruments: Vec<usize>,
}

fn find_tag(segments: &[Segment], from: usize, tag: [u8; 4]) -> Option<usize> {
    segments[from..]
        .iter()
        .position(|s| matches!(s, Segment::Tag(t) if *t == tag))
        .map(|p| p + from)
}

fn next_str_before(segments: &[Segment], from: usize, before: usize) -> Option<usize> {
    segments[from..before.min(segments.len())]
        .iter()
        .position(|s| matches!(s, Segment::Str(_)))
        .map(|p| p + from)
}

fn is_style_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn str_text(segments: &[Segment], idx: usize) -> String {
    match &segments[idx] {
        Segment::Str(s) => s.text().into_owned(),
        _ => String::new(),
    }
}

pub(crate) fn build_layout(segments: &[Segment]) -> Layout {
    let mut layout = Layout::default();

    let vobj_pos = find_tag(segments, 0, tag::VOBJ);
    let first_staf_pos = vobj_pos.and_then(|p| find_tag(segments, p + 1, tag::STAF));

    if let Some(vobj_pos) = vobj_pos {
        let end = first_staf_pos.unwrap_or(segments.len());
        // The first string of two or more characters (shorter ones are
        // numeric fields).
        layout.title = (vobj_pos + 1..end).find(|&i| {
            matches!(&segments[i], Segment::Str(s) if s.text().chars().count() >= 2)
        });
    }

    // GUIS font & style table.
    if let Some(guis_pos) = find_tag(segments, 0, tag::GUIS) {
        let primus_idx = segments[guis_pos..]
            .iter()
            .position(|s| matches!(s, Segment::Str(p) if p.text() == "PriMus"))
            .map(|p| p + guis_pos);

        if let Some(primus_idx) = primus_idx {
            // Font entries are `Str(name), Raw(17 attribute bytes)`, so two
            // Str segments back-to-back signal we've reached the style table
            // (`id, native_name, english_name` with no gap between them).
            let mut pos = primus_idx + 1;
            let style_start = loop {
                let Some(s) = next_str_before(segments, pos, segments.len()) else {
                    break None;
                };
                if s + 1 < segments.len() && matches!(segments[s + 1], Segment::Str(_)) {
                    break Some(s);
                }
                layout.fonts.push(s);
                pos = s + 1;
            };

            let mut candidate = style_start;
            while let Some(id) = candidate {
                let (native, english) = (id + 1, id + 2);
                if english >= segments.len() {
                    break;
                }
                let (Segment::Str(_), Segment::Str(_), Segment::Str(_)) =
                    (&segments[id], &segments[native], &segments[english])
                else {
                    break;
                };
                if !is_style_id(&str_text(segments, id)) {
                    break;
                }
                let Some(font_name) = next_str_before(segments, english + 1, segments.len()) else {
                    break;
                };
                layout.styles.push(StyleLayout {
                    id,
                    native_name: native,
                    english_name: english,
                    font_name,
                });
                // The next style id isn't adjacent to font_name (there's a
                // fixed-size formatting record in between): search forward
                // for the next Str, then re-validate it's really the start
                // of another id/native/english triple (this also catches the
                // end of the style table, whose trailing entries don't have
                // that shape).
                candidate = next_str_before(segments, font_name + 1, segments.len());
            }
        }
    }

    // STAF (instrument) name pairs.
    let mut pos = first_staf_pos.unwrap_or(segments.len());
    while let Some(staf_pos) = find_tag(segments, pos, tag::STAF) {
        layout.instruments.push(staf_pos);
        pos = staf_pos + 1;
    }

    layout
}
