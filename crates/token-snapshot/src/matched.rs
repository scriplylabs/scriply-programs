//! How much of the payment history a token's snapshot draws on is dated by
//! the transaction that moved the cash, not the books alone. A token's snapshot from layout version 6 carries the share
//! after its customers' facts. docs/snapshot.md is the layout.

use crate::customers::SNAPSHOT_V5_LEN;
use crate::leaf::Reader;
use crate::snapshot::SnapshotError;

/// The snapshot layout version that appends the matched share.
pub const SNAPSHOT_MATCHED_VERSION: u8 = 6;

/// The bytes of a snapshot in layout version 6.
pub const SNAPSHOT_V6_LEN: usize = SNAPSHOT_V5_LEN + 2;

/// The share, in basis points, of the cash in the payment history a
/// snapshot's `weightedDaysToPay`, `weightedDaysBeyondTerms` and
/// `paidOnTimeShare` are drawn from whose payment is dated by the
/// transaction that moved the cash (a bank posting matched to the books, or
/// the payment Scriply recorded), the rest by the day the business's books
/// say. `None` before layout version 6, which has no such share, so a pool
/// can't read a missing one as none matched or all matched. Refuses what
/// `Snapshot::parse` refuses, and a version 6 or later snapshot shorter
/// than SNAPSHOT_V6_LEN.
///
/// ```ignore
/// let Some(matched) = parse_matched_share_bps(&bytes)? else { return refuse() };
/// ```
pub fn parse_matched_share_bps(bytes: &[u8]) -> Result<Option<u16>, SnapshotError> {
    let snapshot = crate::Snapshot::parse(bytes)?;
    if snapshot.version < SNAPSHOT_MATCHED_VERSION {
        return Ok(None);
    }
    if bytes.len() < SNAPSHOT_V6_LEN {
        return Err(SnapshotError::TooShort);
    }
    Ok(Some(Reader::new(bytes, SNAPSHOT_V5_LEN).u16()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CustomerFacts, Snapshot, NEVER_PUBLISHED};

    fn snapshot_with(version: u8, matched: u16) -> Vec<u8> {
        let mut b = Snapshot {
            version,
            ..Snapshot::default()
        }
        .to_bytes();
        b.extend_from_slice(&NEVER_PUBLISHED);
        b.extend_from_slice(&CustomerFacts::default().to_bytes());
        b.extend_from_slice(&matched.to_le_bytes());
        b
    }

    /// The layout is frozen once a mainnet pool pins a signer: this pins
    /// the share's offset as docs/snapshot.md gives it.
    #[test]
    fn test_layout_offset_is_pinned() {
        let b = snapshot_with(6, 0x1234);
        assert_eq!(b.len(), SNAPSHOT_V6_LEN);
        assert_eq!(SNAPSHOT_V6_LEN, 285);
        assert_eq!(&b[283..285], &[0x34, 0x12]);
        assert_eq!(parse_matched_share_bps(&b).unwrap(), Some(0x1234));
    }

    #[test]
    fn test_an_earlier_version_has_no_matched_share() {
        let b = snapshot_with(5, 7_000);
        assert_eq!(parse_matched_share_bps(&b).unwrap(), None);
    }

    #[test]
    fn test_a_short_version_6_snapshot_is_refused() {
        let b = snapshot_with(6, 7_000);
        assert_eq!(
            parse_matched_share_bps(&b[..SNAPSHOT_V6_LEN - 1]),
            Err(SnapshotError::TooShort)
        );
    }
}
