//! SPDX-License-Identifier: Apache-2.0
//! Read-only adapter for a projected Google Cloud Billing export.

use aiseeu_application::{
    RuntimeSource,
    billing::{BillingRow, BillingScope, aggregate, variance},
    pricing::{Catalog, Totals, summarize},
};
use aiseeu_domain::{Scope, valid_identifier};
use aiseeu_infrastructure::sqlite::SqliteStore;
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read, path::Path};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const FIELDS: [&str; 11] = [
    "schema",
    "cloud_project",
    "service",
    "currency",
    "sku",
    "start_ms",
    "end_ms",
    "snapshot_ms",
    "before_credits_micros",
    "credits_micros",
    "source_rows",
];

pub(super) fn parse_row(value: &Value) -> Result<BillingRow, String> {
    let obj = value.as_object().ok_or("billing row must be an object")?;
    if obj.len() != FIELDS.len() || !FIELDS.iter().all(|key| obj.contains_key(*key)) {
        return Err("unexpected billing fields".into());
    }
    let field = |key: &str| {
        obj.get(key)
            .and_then(Value::as_str)
            .ok_or("billing fields must be strings")
    };
    let unsigned = |key: &str| -> Result<u64, String> {
        let s = field(key)?;
        let n: u64 = s.parse().map_err(|_| "invalid billing integer")?;
        if n.to_string() != s {
            return Err("noncanonical billing integer".into());
        }
        Ok(n)
    };
    let signed = |key: &str| -> Result<i64, String> {
        let s = field(key)?;
        let n: i64 = s.parse().map_err(|_| "invalid billing integer")?;
        if n.to_string() != s {
            return Err("noncanonical billing integer".into());
        }
        Ok(n)
    };
    if field("schema")? != "aiseeu-bigquery-billing-v1" {
        return Err("unsupported billing schema".into());
    }
    Ok(BillingRow {
        scope: BillingScope {
            cloud_project: field("cloud_project")?.into(),
            service: field("service")?.into(),
            currency: field("currency")?.into(),
            start_ms: unsigned("start_ms")?,
            end_ms: unsigned("end_ms")?,
            snapshot_ms: unsigned("snapshot_ms")?,
        },
        sku: field("sku")?.into(),
        before_credits: signed("before_credits_micros")?,
        credits: signed("credits_micros")?,
        source_rows: unsigned("source_rows")?,
    })
}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    if args.len() == 2
        && args[0] == "estimate-replicate"
        && matches!(args[1].as_str(), "--help" | "-h")
    {
        println!(
            "Usage: aiseeu billing estimate-replicate --file PATH --project ID --revision SHA --catalog PATH\nRead a local AISeeU Replicate billing projection and estimate cost using the supplied catalog. No live API or actual invoice charges."
        );
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("reconcile-azure") {
        return super::azure_billing::dispatch(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("reconcile-aws") {
        return super::aws_billing::dispatch(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("estimate-replicate") {
        return super::replicate_billing::dispatch(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("reconcile-anthropic") {
        return super::anthropic_billing::dispatch(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("reconcile-openai") {
        return super::openai_billing::dispatch(&args[1..]);
    }
    if args.first().map(String::as_str) != Some("reconcile") {
        return Err("expected billing reconcile".into());
    }
    let mut options = BTreeMap::new();
    let mut comparable = false;
    let mut iter = args[1..].iter();
    while let Some(flag) = iter.next() {
        if flag == "--confirm-comparable-scope" && !comparable {
            comparable = true;
        } else if [
            "--file",
            "--project",
            "--revision",
            "--db",
            "--catalog",
            "--provider",
            "--cloud-project",
            "--service",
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
    let provider = opt("--provider")?;
    if !valid_identifier(provider) {
        return Err("invalid provider".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "billing file unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "billing file unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("billing file exceeds limit".into());
    }
    let raw: Vec<Value> = serde_json::from_slice(&bytes).map_err(|_| "invalid billing JSON")?;
    if raw.len() > 10_000 {
        return Err("billing row count exceeds limit".into());
    }
    let rows = raw.iter().map(parse_row).collect::<Result<Vec<_>, _>>()?;
    let bill = aggregate(&rows).map_err(|e| e.to_string())?;
    if bill.scope.cloud_project != opt("--cloud-project")?
        || bill.scope.service != opt("--service")?
    {
        return Err("billing project/service mismatch".into());
    }
    let (catalog, totals, unknown_provider) = local_estimates(
        &scope,
        provider,
        bill.scope.start_ms,
        bill.scope.end_ms,
        opt("--db")?,
        opt("--catalog")?,
    )?;
    let delta = variance(
        &bill,
        totals.known_cost,
        totals.attempts,
        totals.known,
        unknown_provider,
        comparable,
    );
    let mut sku_rows: Vec<_> = rows.iter().collect();
    sku_rows.sort_by(|a, b| a.sku.cmp(&b.sku));
    let sku_rows: Vec<_> = sku_rows
        .iter()
        .map(|row| {
            json!({
                "sku": row.sku,
                "before_credits_micros": row.before_credits.to_string(),
                "credits_micros": row.credits.to_string(),
                "source_rows": row.source_rows,
            })
        })
        .collect();
    let report = json!({
        "schema": "aiseeu-billing-reconciliation-v1",
        "source": "owner-supplied BigQuery standard export projection",
        "project": scope.project,
        "revision": scope.revision,
        "cloud_project": bill.scope.cloud_project,
        "service": bill.scope.service,
        "provider": provider,
        "start_ms": bill.scope.start_ms,
        "end_ms": bill.scope.end_ms,
        "snapshot_ms": bill.scope.snapshot_ms,
        "billing_currency": bill.scope.currency,
        "billing_before_credits_micros": bill.before_credits.to_string(),
        "billing_credits_micros": bill.credits.to_string(),
        "billing_net_micros": bill.net.to_string(),
        "billing_source_rows": bill.source_rows,
        "billing_sku_count": rows.len(),
        "billing_skus": sku_rows,
        "estimated_currency": "USD",
        "estimated_known_micros": totals.known_cost.map(|n| n.to_string()),
        "catalog": catalog.version,
        "catalog_provenance": catalog.provenance,
        "observed_attempts": totals.attempts,
        "known_cost_attempts": totals.known,
        "unknown_provider_records": unknown_provider,
        "owner_declared_comparability": comparable,
        "before_credits_minus_estimated_usd_micros": delta.map(|n| n.to_string()),
        "limitations": [
            "Regular usage export only, provisional, not a final invoice.",
            "Coverage concerns stored attempts, not proof of complete telemetry.",
            "Variance requires owner-declared equivalent population and complete known-cost coverage.",
            "No currency conversion, per-attempt allocation, causal attribution or savings."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}

pub(crate) fn local_estimates(
    scope: &Scope,
    provider: &str,
    start: u64,
    end: u64,
    db_path: &str,
    catalog_path: &str,
) -> Result<(Catalog, Totals, usize), String> {
    let catalog = super::load_catalog(catalog_path)?;
    let reader = SqliteStore::open_read_only(Path::new(db_path), scope.clone(), 10_000)
        .map_err(|_| "SQLite read rejected")?;
    let events = reader
        .load_runtime(scope)
        .map_err(|_| "snapshot rejected")?;
    let in_window = |ms| ms >= start && ms < end;
    let unknown_provider = events
        .iter()
        .filter(|event| in_window(event.observation.started_ms) && event.provider.is_none())
        .count();
    let selected: Vec<_> = events
        .into_iter()
        .filter(|event| {
            in_window(event.observation.started_ms) && event.provider.as_deref() == Some(provider)
        })
        .collect();
    let totals = summarize(&catalog, scope, &selected)
        .map_err(|e| e.to_string())?
        .total;
    Ok((catalog, totals, unknown_provider))
}
