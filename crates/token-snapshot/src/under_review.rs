//! How many of a token's outstanding units are under review. A token's
//! snapshot from layout version 7 carries that count after the matched
//! share. docs/snapshot.md is the layout.

use crate::leaf::Reader;
use crate::matched::SNAPSHOT_V6_LEN;
use crate::snapshot::SnapshotError;

/// The snapshot layout version that appends the units under review.
pub const SNAPSHOT_UNDER_REVIEW_VERSION: u8 = 7;

/// The bytes of a snapshot in layout version 7.
pub const SNAPSHOT_V7_LEN: usize = SNAPSHOT_V6_LEN + 8;

/// Of the token's outstanding units, those whose invoice has a change held
/// at its accounting system that would burn them if accepted, or is missing
/// there and would burn them if its deletion were confirmed, in base units.
/// They are a part of `outstandingUnits`, never added to it, and the aging
/// buckets and shares still count them. A pool weighs them by its own rules.
/// 0 when none are under review. `None` before layout version 7, which has
/// no such count, so a pool can't read a missing one as none under review.
/// Refuses what `Snapshot::parse` refuses, and a version 7 or later snapshot
/// shorter than SNAPSHOT_V7_LEN.
///
/// ```ignore
/// let Some(under_review) = parse_under_review_units(&bytes)? else { return refuse() };
/// ```
pub fn parse_under_review_units(bytes: &[u8]) -> Result<Option<u64>, SnapshotError> {
    let snapshot = crate::Snapshot::parse(bytes)?;
    if snapshot.version < SNAPSHOT_UNDER_REVIEW_VERSION {
        return Ok(None);
    }
    if bytes.len() < SNAPSHOT_V7_LEN {
        return Err(SnapshotError::TooShort);
    }
    Ok(Some(Reader::new(bytes, SNAPSHOT_V6_LEN).u64()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CustomerFacts, Snapshot, NEVER_PUBLISHED};

    fn snapshot_with(version: u8, under_review: u64) -> Vec<u8> {
        let mut b = Snapshot {
            version,
            ..Snapshot::default()
        }
        .to_bytes();
        b.extend_from_slice(&NEVER_PUBLISHED);
        b.extend_from_slice(&CustomerFacts::default().to_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&under_review.to_le_bytes());
        b
    }

    /// The layout is frozen once a mainnet pool pins a signer: this pins
    /// the count's offset as docs/snapshot.md gives it.
    #[test]
    fn test_layout_offset_is_pinned() {
        let b = snapshot_with(7, 0x0102_0304_0506_0708);
        assert_eq!(b.len(), SNAPSHOT_V7_LEN);
        assert_eq!(SNAPSHOT_V7_LEN, 293);
        assert_eq!(
            &b[285..293],
            &[0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_eq!(
            parse_under_review_units(&b).unwrap(),
            Some(0x0102_0304_0506_0708)
        );
    }

    #[test]
    fn test_an_earlier_version_has_no_units_under_review() {
        let b = snapshot_with(6, 7_000);
        assert_eq!(parse_under_review_units(&b).unwrap(), None);
    }

    #[test]
    fn test_a_short_version_7_snapshot_is_refused() {
        let b = snapshot_with(7, 7_000);
        assert_eq!(
            parse_under_review_units(&b[..SNAPSHOT_V7_LEN - 1]),
            Err(SnapshotError::TooShort)
        );
    }
}
