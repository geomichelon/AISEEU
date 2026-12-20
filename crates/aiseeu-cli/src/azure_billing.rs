//! SPDX-License-Identifier: Apache-2.0
//! Read-only reconciliation of owner-projected Azure MCA ActualCost aggregates.

use super::billing_projection::{array, field_str, fields, integer, label};
use aiseeu_application::billing::reported_variance;
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read};

const MAX_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn valid_resource(resource: &str) -> bool {
    let parts: Vec<_> = resource.split('/').collect();
    parts.len() == 9
        && parts[0].is_empty()
        && parts[1] == "subscriptions"
        && parts[2].len() == 36
        && parts[2].bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
        && parts[3] == "resourcegroups"
        && parts[5] == "providers"
        && parts[6] == "microsoft.cognitiveservices"
        && parts[7] == "accounts"
        && [parts[4], parts[8]].iter().all(|part| {
            !part.is_empty()
                && part.len() <= 90
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._()-".contains(&b))
        })
}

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
            "--resource",
            "--provider",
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
        .map_err(|_| "Azure projection unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Azure projection unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Azure projection exceeds limit".into());
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid Azure JSON")?;
    fields(
        &value,
        &[
            "schema",
            "resource",
            "currency",
            "start_ms",
            "end_ms",
            "snapshot_ms",
            "groups",
        ],
    )?;
    let resource = field_str(&value, "resource")?;
    let provider = opt("--provider")?;
    if !["azure.ai.openai", "azure.ai.inference"].contains(&provider) {
        return Err("unsupported Azure provider".into());
    }
    let currency = field_str(&value, "currency")?;
    let start = integer(&value, "start_ms")?;
    let end = integer(&value, "end_ms")?;
    let snapshot = integer(&value, "snapshot_ms")?;
    if field_str(&value, "schema")? != "aiseeu-azure-mca-actual-v1"
        || resource != opt("--resource")?.to_ascii_lowercase()
        || !valid_resource(resource)
        || currency.len() != 3
        || !currency.bytes().all(|b| b.is_ascii_uppercase())
        || start >= end
        || !start.is_multiple_of(86_400_000)
        || !end.is_multiple_of(86_400_000)
        || snapshot < end
    {
        return Err("invalid Azure billing scope".into());
    }
    let groups = array(&value, "groups")?;
    if groups.is_empty() {
        return Err("empty Azure projection; cost unknown".into());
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
                "meter_id",
                "charge_type",
                "pricing_model",
                "publisher_type",
                "cost_micros",
                "source_rows",
                "negative_rows",
                "allocated_rows",
            ],
        )?;
        let meter = label(row, "meter_id")?;
        let charge = label(row, "charge_type")?.ok_or("missing charge type")?;
        let pricing = label(row, "pricing_model")?;
        let publisher = label(row, "publisher_type")?;
        let raw = field_str(row, "cost_micros")?;
        let cost: i64 = raw.parse().map_err(|_| "invalid Azure amount")?;
        let count = integer(row, "source_rows")?;
        let negative = integer(row, "negative_rows")?;
        let allocated = integer(row, "allocated_rows")?;
        if cost.to_string() != raw
            || count == 0
            || negative > count
            || allocated > count
            || (cost < 0 && negative == 0)
        {
            return Err("invalid Azure amount or row count".into());
        }
        if unique
            .insert((meter, charge, pricing, publisher), row)
            .is_some()
        {
            return Err("duplicate Azure billing group".into());
        }
        total = total.checked_add(cost).ok_or("Azure cost overflow")?;
        source_rows = source_rows.checked_add(count).ok_or("Azure row overflow")?;
        if charge == "Usage" {
            usage = Some(
                usage
                    .unwrap_or(0)
                    .checked_add(cost)
                    .ok_or("Azure usage cost overflow")?,
            );
        }
        if charge != "Usage"
            || pricing != Some("OnDemand")
            || publisher != Some("Microsoft")
            || meter.is_none()
            || negative != 0
            || allocated != 0
        {
            only_usage = false;
        }
    }
    if source_rows > 200_000 {
        return Err("Azure source row count exceeds limit".into());
    }
    let (catalog, totals, unknown_provider) = super::billing::local_estimates(
        &scope,
        provider,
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
        "schema": "aiseeu-azure-mca-actual-reconciliation-v1",
        "source": "owner-supplied Azure MCA ActualCost export projection",
        "project": scope.project,
        "revision": scope.revision,
        "resource": resource,
        "provider": provider,
        "start_ms": start,
        "end_ms": end,
        "snapshot_ms": snapshot,
        "billing_currency": currency,
        "selected_cost_micros": total.to_string(),
        "usage_cost_micros": usage.map(|n| n.to_string()),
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
            "Selected ActualCost line items before credits and taxes; not a final invoice.",
            "Other resources, unassigned charges and out-of-window adjustments are excluded.",
            "Variance requires owner-declared equivalent population, USD, Microsoft OnDemand Usage-only rows without negative or allocated charges and complete known-cost coverage.",
            "No amortized cost, model allocation, per-attempt billed cost, savings or proof of complete telemetry."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
