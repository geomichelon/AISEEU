//! SPDX-License-Identifier: Apache-2.0
//! Read-only reconciliation of owner-projected AWS CUR 2.0 aggregates.

use super::billing_projection::{array, field_str, fields, integer, label};
use aiseeu_application::billing::reported_variance;
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const SERVICE: &str = "bedrock";
const PROVIDER: &str = "aws.bedrock";

pub fn dispatch(args: &[String]) -> Result<(), String> {
    let mut options = BTreeMap::new();
    let mut comparable = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--confirm-comparable-scope" && !comparable {
            comparable = true;
        } else if [
            "--file",
            "--project",
            "--revision",
            "--db",
            "--catalog",
            "--account",
        ]
        .contains(&flag.as_str())
        {
            let value = iter.next().ok_or("missing option value")?;
            if options.insert(flag.as_str(), value.as_str()).is_some() {
                return Err("duplicate option".into());
            }
        } else {
            return Err("unrecognized option".into());
        }
    }
    let opt = |key: &str| options.get(key).copied().ok_or("missing required option");
    let scope = Scope {
        project: opt("--project")?.into(),
        revision: opt("--revision")?.into(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "AWS projection unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "AWS projection unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("AWS projection exceeds limit".into());
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid AWS JSON")?;
    fields(
        &value,
        &[
            "schema",
            "account",
            "service",
            "currency",
            "start_ms",
            "end_ms",
            "snapshot_ms",
            "groups",
        ],
    )?;
    let account = field_str(&value, "account")?;
    let currency = field_str(&value, "currency")?;
    let start = integer(&value, "start_ms")?;
    let end = integer(&value, "end_ms")?;
    let snapshot = integer(&value, "snapshot_ms")?;
    if field_str(&value, "schema")? != "aiseeu-aws-cur2-v1"
        || field_str(&value, "service")? != SERVICE
        || account != opt("--account")?
        || account.len() != 12
        || !account.bytes().all(|b| b.is_ascii_digit())
        || currency.len() != 3
        || !currency.bytes().all(|b| b.is_ascii_uppercase())
        || start >= end
        || snapshot < end
    {
        return Err("invalid AWS billing scope".into());
    }
    let groups = array(&value, "groups")?;
    if groups.is_empty() {
        return Err("empty AWS projection; cost unknown".into());
    }
    let mut unique = BTreeMap::new();
    let mut total = 0i64;
    let mut usage = None::<i64>;
    let mut source_rows = 0u64;
    let mut only_usage = true;
    for row in groups {
        fields(
            row,
            &[
                "product_code",
                "charge_type",
                "usage_type",
                "operation",
                "unblended_micros",
                "source_rows",
                "cross_boundary_rows",
            ],
        )?;
        let product = field_str(row, "product_code")?;
        if !["AmazonBedrock", "AmazonBedrockService"].contains(&product) {
            return Err("unexpected AWS product code".into());
        }
        let charge = label(row, "charge_type")?.ok_or("missing charge type")?;
        let usage_type = label(row, "usage_type")?;
        let operation = label(row, "operation")?;
        let raw = field_str(row, "unblended_micros")?;
        let cost: i64 = raw.parse().map_err(|_| "invalid AWS amount")?;
        let count = integer(row, "source_rows")?;
        if cost.to_string() != raw || count == 0 || integer(row, "cross_boundary_rows")? != 0 {
            return Err("invalid AWS amount, row count or boundary".into());
        }
        if unique
            .insert((product, charge, usage_type, operation), row)
            .is_some()
        {
            return Err("duplicate AWS billing group".into());
        }
        total = total.checked_add(cost).ok_or("AWS cost overflow")?;
        source_rows = source_rows.checked_add(count).ok_or("AWS row overflow")?;
        if charge == "Usage" {
            usage = Some(
                usage
                    .unwrap_or(0)
                    .checked_add(cost)
                    .ok_or("AWS usage cost overflow")?,
            );
        }
        if charge != "Usage" || cost < 0 {
            only_usage = false;
        }
    }
    let (catalog, totals, unknown_provider) = super::billing::local_estimates(
        &scope,
        PROVIDER,
        start,
        end,
        opt("--db")?,
        opt("--catalog")?,
    )?;
    let delta = usage.and_then(|amount| {
        reported_variance(
            amount,
            currency,
            totals.known_cost,
            totals.attempts,
            totals.known,
            unknown_provider,
            comparable && only_usage && amount >= 0,
        )
    });
    let rows: Vec<_> = unique.values().collect();
    let report = json!({
        "schema": "aiseeu-aws-cur2-reconciliation-v1",
        "source": "owner-supplied AWS CUR 2.0 Athena projection",
        "project": scope.project,
        "revision": scope.revision,
        "account": account,
        "service": SERVICE,
        "provider": PROVIDER,
        "start_ms": start,
        "end_ms": end,
        "snapshot_ms": snapshot,
        "billing_currency": currency,
        "selected_unblended_micros": total.to_string(),
        "usage_unblended_micros": usage.map(|n| n.to_string()),
        "source_rows": source_rows,
        "groups": rows,
        "estimated_currency": "USD",
        "estimated_known_micros": totals.known_cost.map(|n| n.to_string()),
        "catalog": catalog.version,
        "catalog_provenance": catalog.provenance,
        "observed_attempts": totals.attempts,
        "known_cost_attempts": totals.known,
        "unknown_provider_records": unknown_provider,
        "owner_declared_comparability": comparable,
        "usage_minus_estimated_usd_micros": delta.map(|n| n.to_string()),
        "limitations": [
            "Selected unblended line items only; provisional, not a final invoice.",
            "Other services, accounts and out-of-window adjustments are excluded.",
            "Variance requires owner-declared equivalent population, USD, Usage-only rows and complete known-cost coverage.",
            "No amortized cost, model allocation, per-attempt billed cost, savings or proof of complete telemetry."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
