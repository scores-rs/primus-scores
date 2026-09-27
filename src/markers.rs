//! The two 4-byte marker words PriMus writes between fields throughout the
//! format: [`SET`] where the option the position stands for is on, [`CLEAR`]
//! where it is off (or as a plain separator).

pub(crate) const SET: [u8; 4] = [0xb2, 0xfa, 0xb1, 0xfa];
pub(crate) const CLEAR: [u8; 4] = [0xd2, 0xba, 0xd1, 0xba];

/// Whether `bytes` starts with a marker.
pub(crate) fn is_marker(bytes: &[u8]) -> bool {
    bytes.get(..4).is_some_and(|b| b == SET || b == CLEAR)
}
