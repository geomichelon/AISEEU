//! SPDX-License-Identifier: Apache-2.0
//! Read-only cloud operational metric evidence (not individual attempts).

use super::billing_projection::{array, field_str, fields, integer};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

const PERIOD: u64 = 60_000;
const MAX_VALUE: u64 = (1 << 53) - 1;
const MAX_BYTES: u64 = 1024 * 1024;
const AWS: &[(&str, &str, &str)] = &[
    ("Invocations", "sum", "count"),
    ("InvocationClientErrors", "sum", "count"),
    ("InvocationServerErrors", "sum", "count"),
    ("InvocationThrottles", "sum", "count"),
    ("InputTokenCount", "sum", "count"),
    ("OutputTokenCount", "sum", "count"),
    ("InvocationLatency", "maximum", "microseconds"),
];
const AZURE: &[(&str, &str, &str)] = &[
    ("AzureOpenAIRequests", "total", "count"),
    ("ProcessedPromptTokens", "total", "count"),
    ("GeneratedTokens", "total", "count"),
    ("AzureOpenAITTLTInMS", "maximum", "microseconds"),
];

fn valid_aws_scope(scope: &str) -> bool {
    scope.split_once('/').is_some_and(|(account, region)| {
        account.len() == 12
            && account.bytes().all(|b| b.is_ascii_digit())
            && (3..=32).contains(&region.len())
            && region
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn valid_aws_target(target: &str) -> bool {
    !target.is_empty()
        && target.len() <= 256
        && target
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    let [action, tail @ ..] = args else {
        return Err("expected metrics cloud".into());
    };
    if action != "cloud" {
        return Err("expected metrics cloud".into());
    }
    let mut options = BTreeMap::new();
    let mut iter = tail.iter();
    while let Some(flag) = iter.next() {
        if ![
            "--file",
            "--project",
            "--revision",
            "--source",
            "--scope",
            "--target",
        ]
        .contains(&flag.as_str())
        {
            return Err("unrecognized metrics option".into());
        }
        let value = iter.next().ok_or("missing metrics option value")?;
        if options.insert(flag.as_str(), value.as_str()).is_some() {
            return Err("duplicate metrics option".into());
        }
    }
    let opt = |key: &str| options.get(key).copied().ok_or("missing required option");
    let scope = Scope {
        project: opt("--project")?.into(),
        revision: opt("--revision")?.into(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    if !aiseeu_application::code::full_oid(&scope.revision) {
        return Err("full revision required".into());
    }
    let source = opt("--source")?;
    let selected_scope = opt("--scope")?;
    let target = opt("--target")?;
    let expected = match source {
        "aws" if valid_aws_scope(selected_scope) && valid_aws_target(target) => AWS,
        "azure"
            if super::azure_billing::valid_resource(selected_scope) && valid_identifier(target) =>
        {
            AZURE
        }
        _ => return Err("invalid cloud metrics scope".into()),
    };
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "cloud metric projection unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cloud metric projection unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("cloud metric projection exceeds limit".into());
    }
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid cloud metrics JSON")?;
    fields(
        &value,
        &[
            "schema",
            "source",
            "project",
            "revision",
            "cloud_scope",
            "target",
            "start_ms",
            "end_ms",
            "period_ms",
            "series",
        ],
    )?;
    if field_str(&value, "schema")? != "aiseeu-cloud-metrics-v1"
        || field_str(&value, "source")? != source
        || field_str(&value, "project")? != scope.project
        || field_str(&value, "revision")? != scope.revision
        || field_str(&value, "cloud_scope")? != selected_scope
        || field_str(&value, "target")? != target
    {
        return Err("cloud metrics scope mismatch".into());
    }
    let start = integer(&value, "start_ms")?;
    let end = integer(&value, "end_ms")?;
    let period = integer(&value, "period_ms")?;
    if period != PERIOD
        || start >= end
        || end - start > 86_400_000
        || !start.is_multiple_of(PERIOD)
        || !end.is_multiple_of(PERIOD)
    {
        return Err("invalid cloud metrics window".into());
    }
    let expected_buckets = (end - start) / PERIOD;
    let series = array(&value, "series")?;
    if series.len() != expected.len() {
        return Err("unexpected cloud metrics series count".into());
    }
    let mut reports = BTreeMap::new();
    for row in series {
        fields(row, &["metric", "aggregation", "unit", "points"])?;
        let metric = field_str(row, "metric")?;
        let aggregation = field_str(row, "aggregation")?;
        let unit = field_str(row, "unit")?;
        if !expected.contains(&(metric, aggregation, unit)) || reports.contains_key(metric) {
            return Err("unexpected or duplicate metric".into());
        }
        let points = array(row, "points")?;
        if points.len() as u64 > expected_buckets {
            return Err("excess metric buckets".into());
        }
        let mut seen = BTreeSet::new();
        let mut sum = 0u128;
        let mut peak = None::<(u64, u64)>;
        for point in points {
            fields(point, &["start_ms", "value"])?;
            let time = integer(point, "start_ms")?;
            let amount = integer(point, "value")?;
            if time < start
                || time >= end
                || !time.is_multiple_of(PERIOD)
                || amount > MAX_VALUE
                || !seen.insert(time)
            {
                return Err("invalid or duplicate metric bucket".into());
            }
            sum += u128::from(amount);
            if peak.is_none_or(|(current, at)| amount > current || (amount == current && time < at))
            {
                peak = Some((amount, time));
            }
        }
        let known = seen.len() as u64;
        let report = json!({
            "metric": metric,
            "aggregation": aggregation,
            "unit": unit,
            "expected_buckets": expected_buckets,
            "known_buckets": known,
            "missing_buckets": expected_buckets - known,
            "known_total": (known > 0 && unit == "count").then(|| sum.to_string()),
            "known_maximum_us": if unit == "microseconds" { peak.map(|(n, _)| n.to_string()) } else { None },
            "peak_latency_bucket_ms": if unit == "microseconds" { peak.map(|(_, t)| t) } else { None },
        });
        reports.insert(metric, report);
    }
    let metrics: Vec<_> = reports.values().collect();
    let report = json!({
        "schema": "aiseeu-cloud-metrics-report-v1",
        "source": source,
        "project": scope.project,
        "revision": scope.revision,
        "cloud_scope": selected_scope,
        "target": target,
        "start_ms": start,
        "end_ms": end,
        "period_ms": PERIOD,
        "metrics": metrics,
        "limitations": [
            "Owner-attested aggregate series; no authenticated query or independently verified workload identity.",
            "Missing buckets are unknown, including when the provider suppresses zero-valued points.",
            "AWS ModelId errors can omit requests whose model is not known; throttles are separate from invocations.",
            "Azure deployment request total is not an error breakdown; Azure TTLT and Bedrock InvocationLatency are different measures.",
            "No global p95, billing, per-attempt allocation, retry inference or cross-cloud ranking."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
