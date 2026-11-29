use std::borrow::Cow;

/// A length-prefixed text field (a `u32` LE length, then the bytes), as
/// used throughout the format for names, titles, style ids, etc. Only the
/// bytes are kept: the text is decoded from them (Windows-1252) when read,
/// and an edit replaces them, so an untouched field writes back exactly as
/// read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PString {
    raw: Vec<u8>,
}

impl PString {
    pub(crate) fn from_raw(raw: Vec<u8>) -> Self {
        PString { raw }
    }

    /// The text.
    pub(crate) fn text(&self) -> Cow<'_, str> {
        encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(&self.raw)
            .0
    }

    /// Replace the text (encoded as Windows-1252).
    pub(crate) fn set(&mut self, text: &str) {
        self.raw = encoding_rs::WINDOWS_1252.encode(text).0.into_owned();
    }

    pub(crate) fn write_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(self.raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.raw);
    }
}

/// Bytes that are considered "plausible" contents for a text field: printable
/// ASCII plus the CP1252 punctuation/diacritics that actually show up in these
/// files (German umlauts, ß, curly quotes, en/em dash, ellipsis).
pub(crate) fn looks_like_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    bytes.iter().all(|&b| {
        (0x20..=0x7e).contains(&b)
            || matches!(
                b,
                0x91 | 0x92
                    | 0x93
                    | 0x94
                    | 0x96
                    | 0x97
                    | 0x85
                    | 0xc4
                    | 0xd6
                    | 0xdc
                    | 0xdf
                    | 0xe4
                    | 0xf6
                    | 0xfc
                    | 0xa0
            )
    })
}
