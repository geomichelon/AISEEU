//! SPDX-License-Identifier: Apache-2.0
//! Explicit owner-selected, read-only Replicate prediction metadata.
use aiseeu_application::replicate::{Catalog, Report, summarize};
use aiseeu_domain::Scope;
use aiseeu_report::overview::Section;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const MAX_IDS: usize = 10;
const MAX_BODY: u64 = 8 * 1024 * 1024;

pub(super) fn ids(cfg: &Value) -> Result<Vec<&str>, String> {
    let list = cfg["prediction_ids"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= MAX_IDS)
        .ok_or("choose 1–10 owner-approved prediction IDs")?;
    let mut seen = BTreeSet::new();
    list.iter()
        .map(|v| {
            v.as_str()
                .filter(|s| {
                    (10..=64).contains(&s.len())
                        && s.bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                        && seen.insert(*s)
                })
                .ok_or_else(|| "invalid or duplicate Replicate prediction ID".into())
        })
        .collect()
}

fn timestamp(v: &Value) -> Result<Option<u64>, String> {
    if v.is_null() {
        return Ok(None);
    }
    super::connector::ms(v.as_str().ok_or("invalid timestamp")?).map(Some)
}

fn micros(v: &Value) -> Result<Option<u64>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let seconds = v.as_f64().ok_or("invalid timing metric")?;
    if !seconds.is_finite() || !(0.0..=86_400.0).contains(&seconds) {
        return Err("timing metric outside supported bounds".into());
    }
    Ok(Some((seconds * 1_000_000.0).round() as u64))
}

fn project(row: &Value, expected_id: &str) -> Result<Value, String> {
    if row["id"] != expected_id {
        return Err("Replicate response ID differs from approved ID".into());
    }
    // Explicit allowlist: input, output, logs, error text and URLs never reach disk.
    let safe = json!({
        "id": expected_id,
        "model": row["model"],
        "version": row["version"],
        "status": row["status"],
        "created_ms": timestamp(&row["created_at"])?.ok_or("missing created_at")?,
        "started_ms": timestamp(&row["started_at"])?,
        "completed_ms": timestamp(&row["completed_at"])?,
        "predict_us": micros(&row["metrics"]["predict_time"])?,
        "total_us": micros(&row["metrics"]["total_time"])?,
        "billing_mode": "unknown",
        "output_units": null
    });
    super::replicate_billing::parse_prediction(&safe)?;
    Ok(safe)
}

fn validate(saved: &Value, cfg: &Value, scope: &Scope) -> Result<Report, String> {
    if saved["schema"] != "aiseeu-replicate-predictions-v1"
        || saved["project"] != scope.project
        || saved["revision"] != scope.revision
        || saved.as_object().is_none_or(|v| v.len() != 5)
    {
        return Err("Replicate snapshot scope mismatch".into());
    }
    let snapshot = saved["snapshot_ms"]
        .as_u64()
        .ok_or("invalid snapshot timestamp")?;
    let approved = ids(cfg)?;
    let rows = saved["predictions"]
        .as_array()
        .filter(|r| r.len() == approved.len())
        .ok_or("Replicate scope coverage mismatch")?;
    let rows = rows
        .iter()
        .map(super::replicate_billing::parse_prediction)
        .collect::<Result<Vec<_>, _>>()?;
    if rows.iter().any(|r| !approved.contains(&r.id.as_str())) {
        return Err("prediction outside approved scope".into());
    }
    // No price or billing-mode inference. The existing reviewed offline catalog
    // estimator remains separate until pricing provenance is configured.
    let catalog = Catalog {
        version: "unknown".into(),
        provenance: "not configured".into(),
        from_ms: 0,
        until_ms: u64::MAX,
        rates: vec![],
    };
    summarize(&rows, &catalog, snapshot).map_err(str::to_owned)
}

pub(super) fn sync(
    root: &Path,
    scope: &Scope,
    cfg: &Value,
    auth: &[(&str, String)],
) -> Result<(), String> {
    let mut rows = Vec::new();
    for id in ids(cfg)? {
        let url = format!("https://api.replicate.com/v1/predictions/{id}");
        let (raw, _) = super::native_billing::get_json(&url, &[], auth, MAX_BODY)?;
        rows.push(project(&raw, id)?);
    }
    let snapshot = super::native_billing::now_ms()?;
    let saved = json!({
        "schema":"aiseeu-replicate-predictions-v1",
        "project":scope.project,
        "revision":scope.revision,
        "snapshot_ms":snapshot,
        "predictions":rows
    });
    validate(&saved, cfg, scope)?;
    let path = root.join(format!("replicate-{snapshot:020}-{snapshot:020}.json"));
    super::onboarding::write_new(&path, &saved.to_string())?;
    println!("Saved selected Replicate predictions; no raw input/output or billed cost stored.");
    Ok(())
}

pub(super) fn section(root: &Path, scope: &Scope) -> Result<Section, String> {
    let cfg = super::connector::config(root, scope, "replicate")?;
    let saved = super::connector::load_json(&super::connector::latest_window_snapshot(
        root,
        "replicate-",
    )?)?;
    let report = validate(&saved, &cfg, scope)?;
    let metric = |v: Option<u64>| v.map_or_else(|| "unknown".into(), |n| n.to_string());
    Ok(Section {
        title: "Replicate selected predictions".into(),
        detail: format!(
            "{} owner-selected predictions; no account-wide coverage or billed costs. Success-only nearest-rank p95; compute and total in microseconds, queue in milliseconds. Output units and estimates unknown.",
            report.total.count()
        ),
        headers: vec![
            "Model",
            "Version",
            "Predictions",
            "Succeeded",
            "Failed",
            "Canceled",
            "Aborted",
            "Pending",
            "Compute p95 (us)",
            "Compute samples",
            "Total p95 (us)",
            "Total samples",
            "Queue p95 (ms)",
            "Queue samples",
            "Estimated cost",
        ],
        rows: report
            .models
            .iter()
            .map(|((model, version), stats)| {
                vec![
                    model.clone(),
                    version.clone().unwrap_or_else(|| "unknown".into()),
                    stats.count().to_string(),
                    stats.succeeded.to_string(),
                    stats.failed.to_string(),
                    stats.canceled.to_string(),
                    stats.aborted.to_string(),
                    stats.pending.to_string(),
                    metric(stats.compute_p95_us()),
                    stats.compute_count().to_string(),
                    metric(stats.total_p95_us()),
                    stats.total_count().to_string(),
                    metric(stats.queue_p95_ms()),
                    stats.queue_count().to_string(),
                    "unknown".into(),
                ]
            })
            .collect(),
    })
}

pub(super) fn print_report(root: &Path, scope: &Scope) -> Result<(), String> {
    let section = section(root, scope)?;
    println!("{}\n{}", section.title, section.detail);
    println!("{}", section.headers.join(" | "));
    for row in section.rows {
        println!("{}", row.join(" | "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_metadata_without_content() {
        let id = "syntheticprediction123";
        let raw = json!({
            "id":id,"model":"fixture/image","version":"abc","status":"succeeded",
            "created_at":"2025-01-01T00:00:00Z",
            "started_at":"2025-01-01T00:00:01Z",
            "completed_at":"2025-01-01T00:00:03Z",
            "metrics":{"predict_time":2.0,"total_time":3.0},
            "input":{"prompt":"PRIVATE"},"output":["PRIVATE"],"logs":"PRIVATE","error":"PRIVATE"
        });
        let result = project(&raw, id).unwrap();
        assert!(!result.to_string().contains("PRIVATE"));
        assert_eq!(result["predict_us"], 2_000_000);
        assert_eq!(result["billing_mode"], "unknown");
        assert!(result["output_units"].is_null());
        assert!(project(&raw, "differentprediction123").is_err());
        assert!(ids(&json!({"prediction_ids":[id,id]})).is_err());
    }
}
