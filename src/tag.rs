/// The 4-byte ASCII chunk tags known to appear in a `.pri` stream.
///
/// Reverse-engineered from sample files; not documented anywhere by PriMus.
/// `GUIS` (styles/fonts) and `VOBJ` (document/page properties) appear once each.
/// `STAF`/`DRUM`/`LINE`/`TUNE` repeat once per instrument (staff). `VOIC`/`VCBA`/
/// `ELST`/`SPAN`/`TUPL`/`BEAM`/`TIES` repeat once per voice, in that order, after
/// all staff headers.
///
/// Files saved by newer PriMus versions (e.g. the example scores PriMus
/// itself ships) additionally carry `FORM`/`VFRM`/`SLCT` (and sometimes
/// `TRAI`) after a voice's `TIES` chunk. Their contents aren't decoded; they
/// are listed here so they end the preceding `TIES` chunk instead of being
/// read as part of it.
pub const KNOWN_TAGS: &[[u8; 4]] = &[
    *b"GUIS", *b"VOBJ", *b"STAF", *b"DRUM", *b"LINE", *b"TUNE", *b"VOIC", *b"VCBA", *b"ELST",
    *b"SPAN", *b"TUPL", *b"BEAM", *b"TIES", *b"FORM", *b"VFRM", *b"SLCT", *b"TRAI",
];

pub const GUIS: [u8; 4] = *b"GUIS";
pub const VOBJ: [u8; 4] = *b"VOBJ";
pub const STAF: [u8; 4] = *b"STAF";
pub const ELST: [u8; 4] = *b"ELST";

pub(crate) fn is_known_tag(bytes: &[u8]) -> Option<[u8; 4]> {
    debug_assert_eq!(bytes.len(), 4);
    KNOWN_TAGS.iter().find(|t| t.as_slice() == bytes).copied()
}
