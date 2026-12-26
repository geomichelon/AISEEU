//! SPDX-License-Identifier: Apache-2.0
//! Explicitly owner-reviewed local recommendation benchmark projections.
use super::billing_projection::{array, field_str, fields, integer};
use aiseeu_application::{
    code::full_oid,
    recommendations::{MIN_SAMPLE, Rule},
    validation::{Measurement, Pair, Summary, validate},
};
use aiseeu_domain::{Scope, valid_identifier, valid_relative_path};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read};

const MAX_BYTES: u64 = 8 * 1024 * 1024;

fn read(path: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "benchmark input unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "benchmark input unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("benchmark input exceeds limit".into());
    }
    Ok(bytes)
}

fn optional_integer(value: &Value, key: &str) -> Result<Option<u64>, String> {
    if value.get(key).is_some_and(Value::is_null) {
        Ok(None)
    } else {
        integer(value, key).map(Some)
    }
}

fn optional_bool(value: &Value, key: &str) -> Result<Option<bool>, String> {
    if value.get(key).is_some_and(Value::is_null) {
        Ok(None)
    } else {
        value
            .get(key)
            .and_then(Value::as_bool)
            .map(Some)
            .ok_or_else(|| "invalid boolean measurement".into())
    }
}

fn measurement(value: &Value) -> Result<Measurement, String> {
    fields(
        value,
        &[
            "fresh",
            "quality_pass",
            "terminal_error",
            "attempts",
            "failed_attempts",
            "confirmed_retries",
            "latency_ms",
            "estimated_cost_usd_micros",
        ],
    )?;
    Ok(Measurement {
        fresh: optional_bool(value, "fresh")?,
        quality_pass: optional_bool(value, "quality_pass")?,
        terminal_error: optional_bool(value, "terminal_error")?,
        attempts: optional_integer(value, "attempts")?,
        failed_attempts: optional_integer(value, "failed_attempts")?,
        retries: optional_integer(value, "confirmed_retries")?,
        latency_ms: optional_integer(value, "latency_ms")?,
        estimated_cost_micros: optional_integer(value, "estimated_cost_usd_micros")?,
    })
}

fn summary(s: &Summary) -> Value {
    json!({
        "quality_passes": s.quality_passes,
        "terminal_errors": s.terminal_errors,
        "attempts": s.attempts,
        "failed_attempts": s.failed_attempts,
        "attempt_failure_rate_ppm": s.failed_attempts * 1_000_000 / s.attempts,
        "confirmed_retries": s.retries,
        "case_latency_p95_ms": s.p95_ms,
        "estimated_cost_usd_micros": s.estimated_cost_micros.to_string()
    })
}

pub(super) fn build(args: &[String]) -> Result<Value, String> {
    let mut options = BTreeMap::new();
    let mut confirmed = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--confirm-equivalent-workload" && !confirmed {
            confirmed = true;
        } else if [
            "--review",
            "--file",
            "--project",
            "--baseline-revision",
            "--candidate-revision",
            "--callsite",
            "--rule",
        ]
        .contains(&flag.as_str())
        {
            let value = iter.next().ok_or("missing option value")?;
            if options.insert(flag.as_str(), value.as_str()).is_some() {
                return Err("duplicate benchmark option".into());
            }
        } else {
            return Err("invalid benchmark option".into());
        }
    }
    if !confirmed {
        return Err("owner confirmation of equivalent workload required".into());
    }
    let opt = |key: &str| options.get(key).copied().ok_or("missing required option");
    let scope = Scope {
        project: opt("--project")?.into(),
        revision: opt("--baseline-revision")?.into(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    let candidate_revision = opt("--candidate-revision")?;
    let callsite = opt("--callsite")?;
    let rule = match opt("--rule")? {
        "inspect_confirmed_retries" => Rule::InspectConfirmedRetries,
        "investigate_failures" => Rule::InvestigateFailures,
        "investigate_latency_tail" => Rule::InvestigateLatencyTail,
        "benchmark_model_cost" => Rule::BenchmarkModelCost,
        _ => return Err("unknown recommendation rule".into()),
    };
    if !full_oid(&scope.revision) || !full_oid(candidate_revision) || !valid_identifier(callsite) {
        return Err("invalid benchmark scope".into());
    }
    let review_bytes = read(opt("--review")?)?;
    let review_sha256 = format!("{:x}", Sha256::digest(&review_bytes));
    let review: Value =
        serde_json::from_slice(&review_bytes).map_err(|_| "invalid recommendation JSON")?;
    if field_str(&review, "schema")? != "aiseeu.recommendation-review.v1"
        || field_str(&review["scope"], "project")? != scope.project
        || field_str(&review["scope"], "revision")? != scope.revision
    {
        return Err("recommendation scope mismatch".into());
    }
    let mut matches = array(&review, "review_candidates")?.iter().filter(|r| {
        r.get("callsite").and_then(Value::as_str) == Some(callsite)
            && r.get("rule").and_then(Value::as_str) == Some(rule.id())
    });
    let matched = matches.next().ok_or("recommendation not found")?;
    if matches.next().is_some() || field_str(matched, "state")? != "review_required" {
        return Err("ambiguous or invalid recommendation".into());
    }
    let location = &matched["source_location"];
    fields(location, &["file", "line", "blob"])?;
    if !valid_relative_path(field_str(location, "file")?)
        || !full_oid(field_str(location, "blob")?)
        || !(1..=u64::from(u32::MAX)).contains(&integer(location, "line")?)
    {
        return Err("invalid recommendation location".into());
    }
    let bytes = read(opt("--file")?)?;
    let projection_sha256 = format!("{:x}", Sha256::digest(&bytes));
    let input: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid benchmark JSON")?;
    fields(
        &input,
        &[
            "schema",
            "project",
            "baseline_revision",
            "candidate_revision",
            "callsite",
            "rule",
            "review_sha256",
            "workload_sha256",
            "baseline_configuration",
            "candidate_configuration",
            "estimate_basis",
            "cases",
        ],
    )?;
    if field_str(&input, "schema")? != "aiseeu.recommendation-benchmark.v1"
        || field_str(&input, "project")? != scope.project
        || field_str(&input, "baseline_revision")? != scope.revision
        || field_str(&input, "candidate_revision")? != candidate_revision
        || field_str(&input, "callsite")? != callsite
        || field_str(&input, "rule")? != rule.id()
        || field_str(&input, "review_sha256")? != review_sha256
    {
        return Err("benchmark or recommendation digest mismatch".into());
    }
    let workload = field_str(&input, "workload_sha256")?;
    let baseline_config = field_str(&input, "baseline_configuration")?;
    let candidate_config = field_str(&input, "candidate_configuration")?;
    let estimate_basis = field_str(&input, "estimate_basis")?;
    if workload.len() != 64
        || !full_oid(workload)
        || !valid_identifier(baseline_config)
        || !valid_identifier(candidate_config)
        || baseline_config == candidate_config
        || !valid_identifier(estimate_basis)
    {
        return Err("invalid benchmark identity or estimate basis".into());
    }
    let rows = array(&input, "cases")?;
    if rows.len() > 5_000 {
        return Err("benchmark pair limit".into());
    }
    let mut pairs = Vec::new();
    for row in rows {
        fields(row, &["case_id", "baseline", "candidate"])?;
        pairs.push(Pair {
            id: field_str(row, "case_id")?.into(),
            baseline: measurement(&row["baseline"])?,
            candidate: measurement(&row["candidate"])?,
        });
    }
    let decision = validate(rule, &pairs).map_err(|e| e.to_string())?;
    let deltas = decision.baseline.as_ref().zip(decision.candidate.as_ref()).map(|(b, c)| {
        json!({
            "quality_passes": c.quality_passes as i64 - b.quality_passes as i64,
            "terminal_errors": c.terminal_errors as i64 - b.terminal_errors as i64,
            "failed_attempts": i128::from(c.failed_attempts) - i128::from(b.failed_attempts),
            "confirmed_retries": i128::from(c.retries) - i128::from(b.retries),
            "case_latency_p95_ms": i128::from(c.p95_ms) - i128::from(b.p95_ms),
            "estimated_cost_usd_micros": (i128::from(c.estimated_cost_micros) - i128::from(b.estimated_cost_micros)).to_string()
        })
    });
    Ok(json!({
            "schema": "aiseeu.recommendation-validation.v1",
            "project": scope.project,
            "baseline_revision": scope.revision,
            "candidate_revision": candidate_revision,
            "callsite": callsite,
            "rule": rule.id(),
            "review_sha256": review_sha256,
            "projection_sha256": projection_sha256,
            "reviewed_baseline_location": location,
            "workload_sha256": workload,
            "baseline_configuration": baseline_config,
            "candidate_configuration": candidate_config,
            "estimate_basis": estimate_basis,
            "owner_confirmed_equivalent_workload": confirmed,
            "paired_cases": pairs.len(),
            "minimum_pairs": MIN_SAMPLE,
            "complete_fresh_pairs": decision.complete_pairs,
            "status": decision.status,
            "reasons": decision.reasons,
            "quality_regressions": decision.quality_regressions,
            "baseline": decision.baseline.as_ref().map(summary),
            "candidate": decision.candidate.as_ref().map(summary),
            "candidate_minus_baseline": deltas,
            "actual_charges_usd_micros": null,
            "verified_savings_usd_micros": null,
            "limitations": "Owner-reviewed paired projection, not independently verified tests, source identity, workload equality, model suitability or cost basis. Digest binds exact local bytes, not their truth. Fixed conservative review policy, not a production SLO, statistical significance or causal claim. No inference, deployment, configuration or code changes performed."
        }))
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    println!("{}", build(args)?);
    Ok(())
}
