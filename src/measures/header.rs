//! The header texts: title, subtitle, composer, lyricist, copyright.
//!
//! A score `VOBJ` holds five header-text slots (what PriMus's
//! "Titeltexte" dialog fills in) after a `u32` `5`, in this order: title,
//! subtitle, composer, lyricist ("Texter"), copyright. Each slot is either
//! `ff ff ff ff` (empty) or a text entry of 77 bytes plus 3 per character:
//!
//! | Offset | Field |
//! |---|---|
//! | +0 | `u32` `3` (a text object) |
//! | +4 | `u32` slot number, `0`-`4` |
//! | +8 | position, two `i32`s: x, y |
//! | +16 | `u16` paragraph style: `8` Title, `9` Subtitle, `10` Composer (composer and lyricist), `11` Copyright |
//! | +18 | layout, not decoded |
//! | +61 | `u32` text length, the Windows-1252 text, the length again, two bytes per character, 8 bytes |
//!
//! The title's x is the page's centre; the other slots' is its right edge
//! (twice that). New texts are written from entries PriMus saved for texts
//! typed into that dialog. Read and written by
//! [`crate::PriDocument::header_texts`] and
//! [`crate::PriDocument::set_header_texts`].

use super::*;

/// A piece's header texts: what PriMus's "Titeltexte" dialog (Text →
/// Titel erzeugen) fills in. `None` for an empty slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderTexts {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub composer: Option<String>,
    /// The lyricist ("Texter"), or an arranger in the same place.
    pub lyricist: Option<String>,
    pub copyright: Option<String>,
}

impl HeaderTexts {
    fn slots(&self) -> [&Option<String>; 5] {
        [
            &self.title,
            &self.subtitle,
            &self.composer,
            &self.lyricist,
            &self.copyright,
        ]
    }
}

/// The header texts' slot count, an empty slot, a text entry's offset of
/// its text length, and its length without the text (it holds the text
/// once, then two bytes per character, then 8 more bytes).
pub(super) const HEADER_SLOTS: u32 = 5;

pub(super) const HEADER_EMPTY: [u8; 4] = [0xff; 4];

pub(super) const HEADER_TEXT_LEN: usize = 61;

pub(super) const HEADER_ENTRY_BASE_LEN: usize = 77;

/// Where a header text entry holds its slot, position (`i32`s) and
/// paragraph style.
pub(super) const HEADER_SLOT: usize = 4;

pub(super) const HEADER_POSITION: usize = 8;

#[cfg(test)]
pub(super) const HEADER_STYLE: usize = 16;

/// The five entries PriMus saved for texts typed into its "Titeltexte"
/// dialog: before their texts, their per-character bytes, and what follows.
pub(super) const HEADER_ENTRY_HEADS: [[u8; HEADER_TEXT_LEN]; 5] = [
    [
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xbe, 0x23, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x64, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xff, 0xd0, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ],
    [
        0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xbe, 0x23, 0x00, 0x00, 0x78, 0x03, 0x00,
        0x00, 0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x64, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xff, 0xce, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ],
    [
        0x03, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x7c, 0x47, 0x00, 0x00, 0xad, 0x05, 0x00,
        0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x64, 0x00, 0x02, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xff, 0x68, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ],
    [
        0x03, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x7c, 0x47, 0x00, 0x00, 0x40, 0x07, 0x00,
        0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x64, 0x00, 0x02, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xff, 0xbd, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ],
    [
        0x03, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x7c, 0x47, 0x00, 0x00, 0xc8, 0x00, 0x00,
        0x00, 0x0b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x64, 0x00, 0x02, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba, 0x28, 0x00, 0xe0, 0xe0, 0xe0, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0xb2, 0xfa, 0xb1, 0xfa, 0xff, 0xc5, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ],
];

pub(super) const HEADER_ENTRY_CHARS: [[u8; 2]; 5] = [
    [0x07, 0x00],
    [0x08, 0x00],
    [0x00, 0x00],
    [0x00, 0x00],
    [0x09, 0x00],
];

pub(super) const HEADER_ENTRY_TAILS: [[u8; 8]; 5] = [
    [0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba],
    [0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba],
    [0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba],
    [0x00, 0x00, 0x00, 0x00, 0xd2, 0xba, 0xd1, 0xba],
    [0x00, 0x00, 0x00, 0x00, 0xb2, 0xfa, 0xb1, 0xfa],
];

/// A header-text slot: its byte range and its text (`None` if empty).
pub(super) type HeaderSlot = (std::ops::Range<usize>, Option<String>);

/// The header-text slots of a score `VOBJ` body: each one's byte range and
/// its text (`None` if empty), and the range of the whole list.
pub(super) fn header_slots(body: &[u8]) -> Option<(Vec<HeaderSlot>, std::ops::Range<usize>)> {
    (0..body.len().saturating_sub(8)).find_map(|start| {
        if u32_at(body, start)? != HEADER_SLOTS {
            return None;
        }
        let mut p = start + 4;
        let mut slots = Vec::with_capacity(HEADER_SLOTS as usize);
        for k in 0..HEADER_SLOTS {
            if body.get(p..p + 4)? == HEADER_EMPTY {
                slots.push((p..p + 4, None));
                p += 4;
                continue;
            }
            if u32_at(body, p)? != OBJECT_TEXT || u32_at(body, p + HEADER_SLOT)? != k {
                return None;
            }
            let len = u32_at(body, p + HEADER_TEXT_LEN)? as usize;
            if len > MAX_TEXT_LEN || u32_at(body, p + HEADER_TEXT_LEN + 4 + len)? as usize != len {
                return None;
            }
            let text = body.get(p + HEADER_TEXT_LEN + 4..p + HEADER_TEXT_LEN + 4 + len)?;
            let end = p + HEADER_ENTRY_BASE_LEN + 3 * len;
            body.get(..end)?;
            slots.push((
                p..end,
                Some(encoding_rs::WINDOWS_1252.decode(text).0.into_owned()),
            ));
            p = end;
        }
        Some((slots, start..p))
    })
}

/// A score `VOBJ` body's header texts.
pub(crate) fn vobj_header_texts(body: &[u8]) -> Option<HeaderTexts> {
    let (slots, _) = header_slots(body)?;
    let mut t = slots.into_iter().map(|(_, text)| text);
    Some(HeaderTexts {
        title: t.next()?,
        subtitle: t.next()?,
        composer: t.next()?,
        lyricist: t.next()?,
        copyright: t.next()?,
    })
}

/// A score `VOBJ` body with its header texts replaced. An unchanged text
/// keeps its entry, a changed one its position; a new one is centred on
/// the page or at its right edge, the page taken from where the title
/// sits. `None` if the list isn't found or a text isn't representable
/// (Windows-1252, at most 255 bytes).
pub(crate) fn with_vobj_header_texts(body: &[u8], texts: &HeaderTexts) -> Option<Vec<u8>> {
    let (slots, list) = header_slots(body)?;
    // The page's centre: where the title sits, else the template's.
    let template_centre = i32::from_le_bytes(
        HEADER_ENTRY_HEADS[0][HEADER_POSITION..HEADER_POSITION + 4]
            .try_into()
            .ok()?,
    );
    let centre = slots[0]
        .1
        .as_ref()
        .and_then(|_| u32_at(body, slots[0].0.start + HEADER_POSITION))
        .map_or(template_centre, |x| x as i32);
    let mut out = body[..list.start + 4].to_vec();
    for (k, ((range, old), new)) in slots.iter().zip(texts.slots()).enumerate() {
        match new {
            None => out.extend_from_slice(&HEADER_EMPTY),
            Some(text) if old.as_deref() == Some(text.as_str()) => {
                out.extend_from_slice(&body[range.clone()])
            }
            Some(text) => {
                let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(text);
                if unmappable || bytes.len() > MAX_TEXT_LEN {
                    return None;
                }
                let mut head = HEADER_ENTRY_HEADS[k];
                // Keep an existing entry's position; else place it on
                // this page (centred, or at the right edge).
                let x = match old {
                    Some(_) => u32_at(body, range.start + HEADER_POSITION)? as i32,
                    None => {
                        let t = i32::from_le_bytes(
                            head[HEADER_POSITION..HEADER_POSITION + 4].try_into().ok()?,
                        );
                        if t > template_centre {
                            2 * centre
                        } else {
                            centre
                        }
                    }
                };
                head[HEADER_POSITION..HEADER_POSITION + 4].copy_from_slice(&x.to_le_bytes());
                if old.is_some() {
                    let y = body.get(
                        range.start + HEADER_POSITION + 4..range.start + HEADER_POSITION + 8,
                    )?;
                    head[HEADER_POSITION + 4..HEADER_POSITION + 8].copy_from_slice(y);
                }
                out.extend_from_slice(&head);
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(&bytes);
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                for _ in 0..bytes.len() {
                    out.extend_from_slice(&HEADER_ENTRY_CHARS[k]);
                }
                out.extend_from_slice(&HEADER_ENTRY_TAILS[k]);
            }
        }
    }
    out.extend_from_slice(&body[list.end..]);
    Some(out)
}
