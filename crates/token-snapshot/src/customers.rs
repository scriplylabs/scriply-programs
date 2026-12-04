//! What business-information providers' reports say of the customers owing a
//! token's outstanding units, naming none of them. A token's snapshot from
//! layout version 5 carries them after its business's facts.
//! docs/snapshot.md is the layout.

use crate::business::{BUSINESS_FACTS_LEN, SNAPSHOT_V4_LEN};
use crate::leaf::Reader;
use crate::snapshot::{SnapshotError, SNAPSHOT_LEN};

/// The bytes of the customer facts a version 5 snapshot appends.
pub const CUSTOMER_FACTS_LEN: usize = 14;

/// The snapshot layout version that appends the customer facts.
pub const SNAPSHOT_CUSTOMERS_VERSION: u8 = 5;

/// The bytes of a snapshot in layout version 5.
pub const SNAPSHOT_V5_LEN: usize = SNAPSHOT_V4_LEN + CUSTOMER_FACTS_LEN;

/// The facts about a token's customers from their reports, each share of all
/// the token's outstanding units in basis points. A zero is clean only over
/// the units the matching coverage share says were read: with
/// `report_share_bps` 0, no customer's status is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomerFacts {
    /// Units whose customer has a report less than a year old.
    pub report_share_bps: u16,
    /// Units whose customer is reported as no longer trading, or in
    /// insolvency or liquidation.
    pub inactive_share_bps: u16,
    /// Units whose customer's report summarizes legal filings (US reports).
    pub filings_report_share_bps: u16,
    /// Units whose customer's report says it filed bankruptcy.
    pub bankruptcy_share_bps: u16,
    /// Units whose customer's report counts a judgment or tax lien against
    /// it.
    pub judgment_or_tax_lien_share_bps: u16,
    /// Units whose customer's report gives its days beyond terms.
    pub days_beyond_terms_share_bps: u16,
    /// Those customers' days beyond terms, as the provider measures how
    /// they pay their own suppliers, averaged by units; 0 when
    /// `days_beyond_terms_share_bps` is 0, which says nothing was read.
    pub weighted_days_beyond_terms: u16,
}

impl CustomerFacts {
    /// The facts as a version 5 snapshot carries them, after
    /// `Snapshot::to_bytes` and the business's facts.
    pub fn to_bytes(&self) -> [u8; CUSTOMER_FACTS_LEN] {
        let mut b = [0u8; CUSTOMER_FACTS_LEN];
        for (i, v) in [
            self.report_share_bps,
            self.inactive_share_bps,
            self.filings_report_share_bps,
            self.bankruptcy_share_bps,
            self.judgment_or_tax_lien_share_bps,
            self.days_beyond_terms_share_bps,
            self.weighted_days_beyond_terms,
        ]
        .into_iter()
        .enumerate()
        {
            b[2 * i..2 * i + 2].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    /// The customer facts a token's snapshot carries: `None` before layout
    /// version 5, which has none, so a pool can't read missing facts as a
    /// clean token. Refuses what `Snapshot::parse` refuses, and a version 5
    /// or later snapshot shorter than SNAPSHOT_V5_LEN.
    ///
    /// ```ignore
    /// let Some(customers) = CustomerFacts::parse_snapshot(&bytes)? else { return refuse() };
    /// ```
    pub fn parse_snapshot(bytes: &[u8]) -> Result<Option<Self>, SnapshotError> {
        let snapshot = crate::Snapshot::parse(bytes)?;
        if snapshot.version < SNAPSHOT_CUSTOMERS_VERSION {
            return Ok(None);
        }
        if bytes.len() < SNAPSHOT_V5_LEN {
            return Err(SnapshotError::TooShort);
        }
        let mut r = Reader::new(bytes, SNAPSHOT_LEN + BUSINESS_FACTS_LEN);
        Ok(Some(Self {
            report_share_bps: r.u16(),
            inactive_share_bps: r.u16(),
            filings_report_share_bps: r.u16(),
            bankruptcy_share_bps: r.u16(),
            judgment_or_tax_lien_share_bps: r.u16(),
            days_beyond_terms_share_bps: r.u16(),
            weighted_days_beyond_terms: r.u16(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AsOfFacts, BusinessFacts, Snapshot, NEVER_PUBLISHED};

    fn sample() -> CustomerFacts {
        CustomerFacts {
            report_share_bps: 9_000,
            inactive_share_bps: 100,
            filings_report_share_bps: 8_000,
            bankruptcy_share_bps: 200,
            judgment_or_tax_lien_share_bps: 300,
            days_beyond_terms_share_bps: 7_000,
            weighted_days_beyond_terms: 12,
        }
    }

    fn snapshot_with(version: u8, facts: &CustomerFacts) -> Vec<u8> {
        let mut b = Snapshot {
            version,
            ..Snapshot::default()
        }
        .to_bytes();
        b.extend_from_slice(&NEVER_PUBLISHED);
        b.extend_from_slice(&facts.to_bytes());
        b
    }

    /// The layout is frozen once a mainnet pool pins a signer: this pins
    /// each field's offset as docs/snapshot.md gives it.
    #[test]
    fn test_layout_offsets_are_pinned() {
        let b = snapshot_with(5, &sample());
        assert_eq!(b.len(), SNAPSHOT_V5_LEN);
        assert_eq!(SNAPSHOT_V5_LEN, 285);
        for (at, want) in [
            (271, 9_000u16),
            (273, 100),
            (275, 8_000),
            (277, 200),
            (279, 300),
            (281, 7_000),
            (283, 12),
        ] {
            assert_eq!(&b[at..at + 2], &want.to_le_bytes(), "offset {at}");
        }
        assert_eq!(CustomerFacts::parse_snapshot(&b).unwrap(), Some(sample()));
    }

    #[test]
    fn test_an_earlier_version_has_no_customer_facts() {
        let b = snapshot_with(4, &sample());
        assert_eq!(CustomerFacts::parse_snapshot(&b).unwrap(), None);
    }

    #[test]
    fn test_a_version_5_snapshot_keeps_the_business_facts() {
        let published = BusinessFacts {
            period_end_exclusive: 1_767_225_600,
            commitment: [7; 32],
            current_ratio_bps: Some(15_000),
            quick_ratio_bps: None,
            cash_to_current_assets_bps: None,
            cash_to_current_liabilities_bps: None,
            liabilities_to_assets_bps: None,
            operating_margin_bps: Some(-250),
            receivables_turnover_bps: None,
            cash_agreed_to_bank_bps: None,
            receivables_tied_to_invoices_bps: None,
            receivables_confirmed_bps: None,
            as_of_facts: Some(AsOfFacts::default()),
        };
        let mut b = Snapshot {
            version: 5,
            ..Snapshot::default()
        }
        .to_bytes();
        b.extend_from_slice(&published.to_bytes());
        b.extend_from_slice(&sample().to_bytes());
        assert_eq!(b.len(), SNAPSHOT_V5_LEN);
        assert_eq!(BusinessFacts::parse_snapshot(&b).unwrap(), Some(published));
        assert_eq!(CustomerFacts::parse_snapshot(&b).unwrap(), Some(sample()));
    }

    #[test]
    fn test_a_short_version_5_snapshot_is_refused() {
        let b = snapshot_with(5, &sample());
        assert_eq!(
            CustomerFacts::parse_snapshot(&b[..SNAPSHOT_V5_LEN - 1]),
            Err(SnapshotError::TooShort)
        );
    }
}
