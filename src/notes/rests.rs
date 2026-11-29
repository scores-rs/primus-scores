//! Rests.
//!
//! A rest's record is a note's record with element type `1` (`id + 4`),
//! the tone-count triple zeroed and everything after it left out: 112
//! bytes in the pitch-signature format, 109 in the staff-step format
//! (without extras). Identity, duration, start tick and measure sit at the
//! same identity-relative offsets as a note's, and rests can carry symbols,
//! lyrics and chord symbols in their extras. `BEAM` chunks can start or end
//! a beam on a rest, by its identity.
//!
//! A whole-measure rest is a record of element type `2`, 103 bytes, whose
//! duration is the measure's length (3840 in 4/4, 2880 in 3/4). A measure
//! with nothing entered has no records at all.

use super::*;

/// A pitch-signature-format rest record's length without extras: a
/// one-tone note record's first 112 bytes.
#[cfg(test)]
pub(super) const REST_RECORD_LEN: usize = 112;

/// Offsets of a rest's duration (ticks, and sixteenths minus one) and
/// start tick from its identity — the same as a note's.
pub(super) const REST_DURATION_TICKS_OFFSET: usize =
    IDENTITY_BACK_OFFSET - DURATION_TICKS_BACK_OFFSET;

pub(super) const REST_DURATION_SIXTEENTHS_OFFSET: usize =
    IDENTITY_BACK_OFFSET - DURATION_SIXTEENTHS_BACK_OFFSET;
pub(super) const REST_START_TICK_OFFSET: usize = IDENTITY_BACK_OFFSET - START_TICK_BACK_OFFSET;

/// A rest record in an `ELST` payload: an entered rest or a whole-measure
/// rest (a measure with nothing entered has no record at all).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedRest {
    /// Byte offset of the rest's record (its identity) within the voice's
    /// `ELST` payload.
    pub offset: usize,
    /// Duration in sixteenths, as [`DecodedNote::duration_sixteenths`];
    /// `None` if implausible (above 16).
    pub duration_sixteenths: Option<u8>,
    /// Duration in ticks (960 per quarter), as
    /// [`DecodedNote::duration_ticks`].
    pub duration_ticks: Option<u32>,
    /// Tick position from the start of its measure, as
    /// [`DecodedNote::start_tick`].
    pub start_tick: Option<u32>,
    /// The rest's measure, from 0, as [`DecodedNote::measure`].
    pub measure: Option<usize>,
    /// The record's identity, as [`DecodedNote::identity`]; `BEAM` chunks
    /// refer to rests by it.
    pub identity: Option<u32>,
    /// A whole-measure rest (element type `2`), whose duration is the
    /// measure's length.
    pub whole_measure: bool,
}

/// Element-type byte right after a record's identity: `0` note, `1` rest,
/// `2` whole-measure rest.
pub(super) const ELEMENT_TYPE_OFFSET: usize = 4;

pub(super) const ELEMENT_REST: u8 = 1;

pub(super) const ELEMENT_WHOLE_MEASURE_REST: u8 = 2;

/// Every rest in an `ELST` payload, in payload order: each
/// sentinel-anchored record of element type `1` or `2`, in either record
/// format.
pub(crate) fn decode_rests(payload: &[u8]) -> Vec<DecodedRest> {
    sentinel_records(payload)
        .filter_map(|(s, _)| {
            let start = s - SENTINEL_OFFSET;
            let whole_measure = match payload[start + ELEMENT_TYPE_OFFSET] {
                ELEMENT_REST => false,
                ELEMENT_WHOLE_MEASURE_REST => true,
                _ => return None,
            };
            Some(DecodedRest {
                offset: start,
                duration_sixteenths: Some(
                    payload[start + REST_DURATION_SIXTEENTHS_OFFSET].wrapping_add(1),
                )
                .filter(|&v| v <= 16),
                duration_ticks: read_u32_at(payload, start + REST_DURATION_TICKS_OFFSET)
                    .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE),
                start_tick: read_u32_at(payload, start + REST_START_TICK_OFFSET)
                    .filter(|&v| v < IMPLAUSIBLE_TICK_VALUE),
                measure: read_u16_at(payload, start + MEASURE_FROM_ID),
                identity: read_u32_at(payload, start),
                whole_measure,
            })
        })
        .collect()
}
