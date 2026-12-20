//! SPDX-License-Identifier: Apache-2.0
//! Aggregate billing reconciliation; never mutate per-attempt evidence.

use aiseeu_domain::{EvidenceError, valid_identifier};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillingScope {
    pub cloud_project: String,
    pub service: String,
    pub currency: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub snapshot_ms: u64,
}

#[derive(Debug)]
pub struct BillingRow {
    pub scope: BillingScope,
    pub sku: String,
    pub before_credits: i64,
    pub credits: i64,
    pub source_rows: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BillingSummary {
    pub scope: BillingScope,
    pub before_credits: i64,
    pub credits: i64,
    pub net: i64,
    pub source_rows: u64,
}

pub fn aggregate(rows: &[BillingRow]) -> Result<BillingSummary, EvidenceError> {
    let scope = rows
        .first()
        .ok_or(EvidenceError::Invalid("empty billing export"))?
        .scope
        .clone();
    if rows.len() > 10_000
        || !valid_identifier(&scope.cloud_project)
        || !valid_identifier(&scope.service)
        || scope.currency.len() != 3
        || !scope.currency.bytes().all(|b| b.is_ascii_uppercase())
        || scope.start_ms >= scope.end_ms
        || scope.snapshot_ms < scope.end_ms
    {
        return Err(EvidenceError::Invalid("billing scope"));
    }
    let mut seen = BTreeSet::new();
    let mut out = BillingSummary {
        scope,
        before_credits: 0,
        credits: 0,
        net: 0,
        source_rows: 0,
    };
    for row in rows {
        if row.scope != out.scope {
            return Err(EvidenceError::ScopeMismatch);
        }
        if !valid_identifier(&row.sku) || row.source_rows == 0 {
            return Err(EvidenceError::Invalid("billing row"));
        }
        if !seen.insert(&row.sku) {
            return Err(EvidenceError::DuplicateConflict);
        }
        out.before_credits = out
            .before_credits
            .checked_add(row.before_credits)
            .ok_or(EvidenceError::Overflow)?;
        out.credits = out
            .credits
            .checked_add(row.credits)
            .ok_or(EvidenceError::Overflow)?;
        out.source_rows = out
            .source_rows
            .checked_add(row.source_rows)
            .ok_or(EvidenceError::Overflow)?;
    }
    out.net = out
        .before_credits
        .checked_add(out.credits)
        .ok_or(EvidenceError::Overflow)?;
    Ok(out)
}

/// The declaration concerns comparable billing and observation populations,
/// not merely the number of stored attempts that have a known price.
pub fn variance(
    bill: &BillingSummary,
    estimated: Option<u64>,
    attempts: usize,
    known: usize,
    unknown_provider: usize,
    comparable: bool,
) -> Option<i128> {
    reported_variance(
        bill.before_credits,
        &bill.scope.currency,
        estimated,
        attempts,
        known,
        unknown_provider,
        comparable,
    )
}

/// Provider-reported aggregate comparison, with no implied credit semantics.
pub fn reported_variance(
    reported: i64,
    currency: &str,
    estimated: Option<u64>,
    attempts: usize,
    known: usize,
    unknown_provider: usize,
    comparable: bool,
) -> Option<i128> {
    if !comparable
        || currency != "USD"
        || attempts == 0
        || known != attempts
        || unknown_provider != 0
    {
        return None;
    }
    estimated.map(|amount| i128::from(reported) - i128::from(amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(sku: &str) -> BillingRow {
        BillingRow {
            scope: BillingScope {
                cloud_project: "fixture".into(),
                service: "service".into(),
                currency: "USD".into(),
                start_ms: 100,
                end_ms: 200,
                snapshot_ms: 300,
            },
            sku: sku.into(),
            before_credits: 100,
            credits: -20,
            source_rows: 2,
        }
    }

    #[test]
    fn signed_credits_and_variance_are_distinct() {
        let bill = aggregate(&[row("a"), row("b")]).unwrap();
        assert_eq!(
            (bill.before_credits, bill.credits, bill.net),
            (200, -40, 160)
        );
        assert_eq!(variance(&bill, Some(150), 2, 2, 0, true), Some(50));
        assert_eq!(variance(&bill, Some(150), 2, 1, 0, true), None);
        assert_eq!(variance(&bill, Some(150), 2, 2, 1, true), None);
        assert_eq!(variance(&bill, Some(150), 2, 2, 0, false), None);
    }

    #[test]
    fn rejects_mixed_and_duplicate_rows_and_overflow() {
        let mut other = row("b");
        other.scope.currency = "BRL".into();
        assert!(aggregate(&[row("a"), other]).is_err());
        assert!(aggregate(&[row("a"), row("a")]).is_err());
        let mut large = row("a");
        large.before_credits = i64::MAX;
        assert!(aggregate(&[large, row("b")]).is_err());
        let mut brl = row("a");
        brl.scope.currency = "BRL".into();
        let bill = aggregate(&[brl]).unwrap();
        assert_eq!(variance(&bill, Some(100), 1, 1, 0, true), None);
    }
}
