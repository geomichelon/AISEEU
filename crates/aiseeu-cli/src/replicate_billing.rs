//! SPDX-License-Identifier: Apache-2.0
//! Read-only Replicate metadata and explicitly reviewed pricing projection.

use super::billing_projection::{array, field_str, fields, integer, label};
use aiseeu_application::replicate::{Basis, Catalog, Prediction, Rate, Stats, Status, summarize};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read};

fn read_json(path: &str) -> Result<Value, String> {
    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "Replicate input unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Replicate input unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Replicate input exceeds byte limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid Replicate input JSON".into())
}

fn optional_integer(row: &Value, key: &str) -> Result<Option<u64>, String> {
    if row.get(key).is_some_and(Value::is_null) {
        return Ok(None);
    }
    integer(row, key).map(Some)
}

fn model_name(value: &Value) -> Result<String, String> {
    let model = field_str(value, "model")?;
    let (owner, name) = model.split_once('/').ok_or("invalid model")?;
    if !valid_identifier(owner) || !valid_identifier(name) {
        return Err("invalid model".into());
    }
    Ok(model.into())
}

fn identifier(value: &Value, key: &str) -> Result<String, String> {
    let value = field_str(value, key)?;
    if !valid_identifier(value) {
        return Err("invalid identifier".into());
    }
    Ok(value.into())
}

pub(super) fn parse_prediction(row: &Value) -> Result<Prediction, String> {
    fields(
        row,
        &[
            "id",
            "model",
            "version",
            "status",
            "created_ms",
            "started_ms",
            "completed_ms",
            "predict_us",
            "total_us",
            "billing_mode",
            "output_units",
        ],
    )?;
    let version = label(row, "version")?;
    if version.is_some_and(|v| !valid_identifier(v)) {
        return Err("invalid version".into());
    }
    let status = match field_str(row, "status")? {
        "starting" => Status::Starting,
        "processing" => Status::Processing,
        "succeeded" => Status::Succeeded,
        "failed" => Status::Failed,
        "canceled" => Status::Canceled,
        "aborted" => Status::Aborted,
        _ => return Err("invalid prediction status".into()),
    };
    let public_on_demand = match field_str(row, "billing_mode")? {
        "public_on_demand" => true,
        "unknown" => false,
        _ => return Err("invalid billing mode".into()),
    };
    Ok(Prediction {
        id: identifier(row, "id")?,
        model: model_name(row)?,
        version: version.map(str::to_owned),
        status,
        created_ms: integer(row, "created_ms")?,
        started_ms: optional_integer(row, "started_ms")?,
        completed_ms: optional_integer(row, "completed_ms")?,
        predict_us: optional_integer(row, "predict_us")?,
        total_us: optional_integer(row, "total_us")?,
        public_on_demand,
        output_units: optional_integer(row, "output_units")?,
    })
}

fn parse_catalog(value: &Value) -> Result<Catalog, String> {
    fields(
        value,
        &[
            "schema",
            "version",
            "provenance",
            "currency",
            "from_ms",
            "until_ms",
            "rates",
        ],
    )?;
    if field_str(value, "schema")? != "aiseeu-replicate-pricing-v1"
        || field_str(value, "currency")? != "USD"
    {
        return Err("unsupported pricing schema or currency".into());
    }
    let mut rates = Vec::new();
    for row in array(value, "rates")? {
        fields(row, &["model", "version", "basis", "usd_micros_per_unit"])?;
        let basis = match field_str(row, "basis")? {
            "prediction" => Basis::Prediction,
            "output" => Basis::Output,
            "compute_second" => Basis::ComputeSecond,
            _ => return Err("unknown pricing basis".into()),
        };
        rates.push(Rate {
            model: model_name(row)?,
            version: identifier(row, "version")?,
            basis,
            usd_micros_per_unit: integer(row, "usd_micros_per_unit")?,
        });
    }
    Ok(Catalog {
        version: identifier(value, "version")?,
        provenance: label(value, "provenance")?
            .ok_or("missing price provenance")?
            .into(),
        from_ms: integer(value, "from_ms")?,
        until_ms: integer(value, "until_ms")?,
        rates,
    })
}

fn stats_json(stats: &Stats) -> Value {
    json!({
        "predictions": stats.count(),
        "succeeded": stats.succeeded,
        "failed": stats.failed,
        "canceled": stats.canceled,
        "aborted": stats.aborted,
        "pending": stats.pending,
        "known_estimate_predictions": stats.known_estimates,
        "unknown_estimate_predictions": stats.count() - stats.known_estimates,
        "known_estimated_usd_micros": stats.known_cost_micros.map(|n| n.to_string()),
        "success_compute_p95_us": stats.compute_p95_us(),
        "success_compute_samples": stats.compute_count(),
        "success_total_p95_us": stats.total_p95_us(),
        "success_total_samples": stats.total_count(),
        "success_created_to_started_p95_ms": stats.queue_p95_ms(),
        "success_created_to_started_samples": stats.queue_count(),
    })
}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    let mut options = BTreeMap::new();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if !["--file", "--project", "--revision", "--catalog"].contains(&flag.as_str()) {
            return Err("unknown Replicate option".into());
        }
        let value = iter.next().ok_or("missing option value")?;
        if options.insert(flag.as_str(), value.as_str()).is_some() {
            return Err("duplicate option".into());
        }
    }
    let opt = |key: &str| options.get(key).copied().ok_or("missing required option");
    let scope = Scope {
        project: opt("--project")?.into(),
        revision: opt("--revision")?.into(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    let projection = read_json(opt("--file")?)?;
    fields(
        &projection,
        &[
            "schema",
            "project",
            "revision",
            "snapshot_ms",
            "predictions",
        ],
    )?;
    if field_str(&projection, "schema")? != "aiseeu-replicate-predictions-v1"
        || field_str(&projection, "project")? != scope.project
        || field_str(&projection, "revision")? != scope.revision
    {
        return Err("Replicate projection scope mismatch".into());
    }
    let snapshot = integer(&projection, "snapshot_ms")?;
    let rows = array(&projection, "predictions")?
        .iter()
        .map(parse_prediction)
        .collect::<Result<Vec<_>, _>>()?;
    let catalog = parse_catalog(&read_json(opt("--catalog")?)?)?;
    let report = summarize(&rows, &catalog, snapshot)?;
    let models: Vec<_> = report
        .models
        .iter()
        .map(|((model, version), stats)| {
            json!({"model": model, "version": version, "metrics": stats_json(stats)})
        })
        .collect();
    let output = json!({
        "schema": "aiseeu-replicate-report-v1",
        "source": "owner-selected Replicate prediction metadata",
        "project": scope.project,
        "revision": scope.revision,
        "snapshot_ms": snapshot,
        "catalog": catalog.version,
        "catalog_provenance": catalog.provenance,
        "currency": "USD",
        "total": stats_json(&report.total),
        "models": models,
        "reported_billed_usd_micros": null,
        "limitations": [
            "Only selected predictions; not account-wide coverage, actual billing or invoice reconciliation.",
            "Only successful owner-attested public on-demand runs with matching version and price are estimated.",
            "Failed, canceled, aborted, pending and deployment or unknown billing modes are not priced.",
            "Output units are owner-supplied billing units, not inferred from private output content.",
            "Success-only nearest-rank p95 with metric coverage; timing is not proof of causal code attribution.",
            "Provider IDs are not correlated to local attempts or retries; no guaranteed savings."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&output).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
