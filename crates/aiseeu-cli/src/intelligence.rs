//! SPDX-License-Identifier: Apache-2.0
//! Operator-only preparation; MCP and dashboard never accept paths or writes.
use aiseeu_domain::{Scope, valid_relative_path};
use aiseeu_report::intelligence::Snapshot;
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read, path::Path};

const FILE: &str = "intelligence.snapshot.json";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn load(workspace: &Path, scope: &Scope) -> Option<Snapshot> {
    let path = workspace.join(FILE);
    super::onboarding::regular(&path).ok()?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    Snapshot::parse(serde_json::from_slice(&bytes).ok()?, scope).ok()
}

fn rows<'a>(v: &'a Value, key: &str) -> Result<&'a [Value], String> {
    v[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "missing report rows".into())
}

fn project(
    scope: &Scope,
    inventory: &Value,
    models: &Value,
    review: &Value,
    validation: Option<&Value>,
) -> Result<Value, String> {
    let mut callsites = Vec::new();
    for row in rows(inventory, "callsites")? {
        let m = &row["metrics"];
        let t = &m["totals"];
        for location in rows(row, "locations")? {
            callsites.push(json!([
                row["callsite"],
                row["state"],
                location["file"],
                location["line"],
                location["blob"],
                t["observed_attempts"],
                m["errors"],
                m["timeouts"],
                t["confirmed_retries"],
                m["p95_duration_ms"],
                t["known_estimated_cost_usd_micros"],
                t["known_cost_attempts"],
                m["runtime_evidence_preview"][0]
            ]));
        }
    }
    let mut model_rows = Vec::new();
    for row in rows(models, "models")? {
        let refs = rows(row, "references")?.len() + rows(row, "configuration_references")?.len();
        let sources = rows(row, "observed_sources")?;
        if sources.is_empty() {
            model_rows.push(json!([
                row["provider_hint"],
                row["model"],
                row["correlation"],
                row["catalog_status"],
                refs,
                null,
                null
            ]));
        }
        for source in sources {
            model_rows.push(json!([
                row["provider_hint"],
                row["model"],
                row["correlation"],
                row["catalog_status"],
                refs,
                source["source"],
                source["matched_group_rows"]
            ]));
        }
    }
    let mut recommendations = Vec::new();
    for row in rows(review, "review_candidates")? {
        let m = &row["metrics"];
        let t = &m["totals"];
        let location = &row["source_location"];
        recommendations.push(json!([
            row["callsite"],
            row["rule"],
            row["state"],
            location["file"],
            location["line"],
            location["blob"],
            t["observed_attempts"],
            t["confirmed_retries"],
            m["p95_duration_ms"],
            t["known_estimated_cost_usd_micros"],
            t["known_cost_attempts"],
            m["runtime_evidence_preview"][0]
        ]));
    }
    let mut validations = Vec::new();
    if let Some(row) = validation {
        let delta = &row["candidate_minus_baseline"];
        validations.push(json!([
            row["callsite"],
            row["rule"],
            row["status"],
            row["candidate_revision"],
            row["paired_cases"],
            row["complete_fresh_pairs"],
            row["quality_regressions"],
            delta["confirmed_retries"],
            delta["case_latency_p95_ms"],
            delta["estimated_cost_usd_micros"],
            row["review_sha256"],
            row["projection_sha256"]
        ]));
    }
    let config = &models["configuration"];
    let configuration = rows(config, "references")?
        .iter()
        .map(|r| {
            json!([
                r["kind"],
                r["status"],
                r["provider_hint"],
                r["model"],
                r["alias"],
                r["modality"],
                r["modality_source"],
                r["file"],
                r["entry"],
                r["blob"],
                r["assertion_index"]
            ])
        })
        .collect::<Vec<_>>();
    let c = &config["coverage"];
    Ok(json!({
        "schema":"aiseeu.intelligence-snapshot.v2",
        "configuration_coverage":[c["eligible_files"],c["attempted_files"],c["unsupported_files"],
            c["skipped_entries"],c["truncated"],c["unresolved"],c["ambiguous"],c["partial"]],
        "scope":{"project":scope.project,"revision":scope.revision},
        "coverage":[inventory["runtime_source"],rows(inventory,"selected_files")?.len(),
            inventory["observed_attempts"],inventory["matched_attempts"],inventory["ambiguous_attempts"],
            inventory["runtime_only_attempts"]],
        "tables":{"configuration":configuration,"callsites":callsites,"models":model_rows,"recommendations":recommendations,"validation":validations}
    }))
}

pub(super) fn prepare(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) != Some("prepare") {
        return Err("expected intelligence prepare".into());
    }
    let mut files = Vec::new();
    let mut options = BTreeMap::new();
    let mut apply = false;
    let mut confirmed = false;
    let mut iter = args[1..].iter();
    while let Some(flag) = iter.next() {
        match flag.as_str() {
            "--apply" if !apply => apply = true,
            "--confirm-equivalent-workload" if !confirmed => confirmed = true,
            "--file" => {
                let file = iter.next().ok_or("missing source file")?;
                if !valid_relative_path(file) || files.contains(file) || files.len() >= 16 {
                    return Err("invalid or duplicate source file".into());
                }
                files.push(file.clone());
            }
            "--model-catalog"
            | "--bindings"
            | "--model-map"
            | "--review"
            | "--benchmark"
            | "--candidate-revision"
            | "--callsite"
            | "--rule" => {
                let value = iter.next().ok_or("missing option value")?;
                if options.insert(flag.as_str(), value.as_str()).is_some() {
                    return Err("duplicate intelligence option".into());
                }
            }
            _ => return Err("invalid intelligence option".into()),
        }
    }
    if !apply || files.is_empty() {
        return Err(
            "select committed files and explicitly authorize preparation with --apply".into(),
        );
    }
    let (workspace, scope) = super::onboarding::connector_workspace()?;
    let root = workspace.parent().ok_or("workspace unavailable")?;
    let db = workspace.join("telemetry.sqlite");
    super::onboarding::regular(&db)?;
    let path = |p: &Path| p.to_str().map(str::to_owned).ok_or("invalid local path");
    let mut report_args = vec![
        "--project".into(),
        scope.project.clone(),
        "--revision".into(),
        scope.revision.clone(),
        "--repo".into(),
        path(root)?,
        "--db".into(),
        path(&db)?,
    ];
    let catalog = workspace.join("pricing.catalog");
    if std::fs::symlink_metadata(&catalog).is_ok() {
        super::onboarding::regular(&catalog)?;
        report_args.extend(["--catalog".into(), path(&catalog)?]);
    }
    for file in files {
        report_args.extend(["--file".into(), file]);
    }
    let (inventory, review) = super::callsite_report::build(&report_args)?;
    let models = super::model_intelligence::offline(
        &workspace,
        &scope,
        options.get("--model-catalog").map(Path::new),
        options.get("--bindings").map(Path::new),
        options.get("--model-map").map(Path::new),
    )?;
    let benchmark_keys = [
        "--review",
        "--benchmark",
        "--candidate-revision",
        "--callsite",
        "--rule",
    ];
    let validation = if confirmed || benchmark_keys.iter().any(|k| options.contains_key(k)) {
        if !confirmed || benchmark_keys.iter().any(|k| !options.contains_key(k)) {
            return Err(
                "benchmark options and owner confirmation must be supplied together".into(),
            );
        }
        let mut args = vec![
            "--project".into(),
            scope.project.clone(),
            "--baseline-revision".into(),
            scope.revision.clone(),
            "--confirm-equivalent-workload".into(),
        ];
        for key in benchmark_keys {
            args.push(if key == "--benchmark" {
                "--file".into()
            } else {
                key.into()
            });
            args.push(options[key].to_owned());
        }
        Some(super::recommendation_validation::build(&args)?)
    } else {
        None
    };
    let snapshot = project(&scope, &inventory, &models, &review, validation.as_ref())?;
    Snapshot::parse(snapshot.clone(), &scope)?;
    if super::onboarding::head(root)? != scope.revision {
        return Err("project revision changed during preparation".into());
    }
    let text = snapshot.to_string();
    if text.len() as u64 > MAX_BYTES {
        return Err("intelligence snapshot exceeds limit".into());
    }
    super::onboarding::write_new(&workspace.join(FILE), &text)?;
    println!(
        "Prepared private intelligence snapshot. Restart MCP; refresh dashboard. To replace, review and remove the previous snapshot in the terminal first."
    );
    Ok(())
}
