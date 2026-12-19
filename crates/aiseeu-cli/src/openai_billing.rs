//! SPDX-License-Identifier: Apache-2.0
//! Read-only projected OpenAI Costs and Completions Usage evidence.

use aiseeu_application::billing::reported_variance;
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

const DAY_MS: u64 = 86_400_000;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

fn field_str<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| "missing or invalid string field".into())
}

fn integer(value: &Value, key: &str) -> Result<u64, String> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .filter(|n| *n <= i64::MAX as u64)
        .ok_or_else(|| "missing or invalid integer field".into())
}

fn fields(value: &Value, keys: &[&str]) -> Result<(), String> {
    let object = value.as_object().ok_or("expected object")?;
    if object.len() != keys.len() || !keys.iter().all(|key| object.contains_key(*key)) {
        return Err("unexpected project export fields".into());
    }
    Ok(())
}

fn label<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    let item = value.get(key).ok_or("missing group label")?;
    if item.is_null() {
        return Ok(None);
    }
    let text = item.as_str().ok_or("invalid group label")?;
    if text.is_empty() || text.len() > 256 || !text.bytes().all(|b| (32..=126).contains(&b)) {
        return Err("invalid group label".into());
    }
    Ok(Some(text))
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 10_000)
        .map(Vec::as_slice)
        .ok_or_else(|| "invalid group array".into())
}

fn reported_cost(costs: &[Value]) -> Result<i64, String> {
    if costs.is_empty() {
        return Err("empty costs are not proof of zero charges".into());
    }
    let mut seen = BTreeSet::new();
    let mut total = 0i128;
    for row in costs {
        fields(row, &["line_item", "reported_micros"])?;
        if !seen.insert(label(row, "line_item")?) {
            return Err("duplicate cost group".into());
        }
        let raw = field_str(row, "reported_micros")?;
        let amount: i64 = raw.parse().map_err(|_| "invalid cost integer")?;
        if raw != amount.to_string() {
            return Err("noncanonical cost integer".into());
        }
        total += i128::from(amount);
    }
    i64::try_from(total).map_err(|_| "cost total overflow".into())
}

fn validate_usage(usage: &[Value]) -> Result<u64, String> {
    let mut seen = BTreeSet::new();
    let mut requests = 0u64;
    for row in usage {
        fields(
            row,
            &[
                "model",
                "num_model_requests",
                "input_tokens",
                "output_tokens",
                "input_cached_tokens",
            ],
        )?;
        if !seen.insert(label(row, "model")?) {
            return Err("duplicate usage model".into());
        }
        requests = requests
            .checked_add(integer(row, "num_model_requests")?)
            .ok_or("request total overflow")?;
        integer(row, "input_tokens")?;
        integer(row, "output_tokens")?;
        if !row["input_cached_tokens"].is_null() {
            integer(row, "input_cached_tokens")?;
        }
    }
    Ok(requests)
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
            "--openai-project",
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
    let project = opt("--openai-project")?;
    if !project.starts_with("proj_") || !valid_identifier(project) {
        return Err("invalid OpenAI project".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "OpenAI export unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "OpenAI export unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("OpenAI export exceeds byte limit".into());
    }
    let input: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid OpenAI export JSON")?;
    fields(
        &input,
        &[
            "schema",
            "openai_project",
            "currency",
            "start_ms",
            "end_ms",
            "snapshot_ms",
            "costs",
            "completions_usage",
        ],
    )?;
    if field_str(&input, "schema")? != "aiseeu-openai-billing-v1"
        || field_str(&input, "openai_project")? != project
    {
        return Err("OpenAI export schema or project mismatch".into());
    }
    let currency = field_str(&input, "currency")?;
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("invalid currency".into());
    }
    let start = integer(&input, "start_ms")?;
    let end = integer(&input, "end_ms")?;
    let snapshot = integer(&input, "snapshot_ms")?;
    if !start.is_multiple_of(DAY_MS)
        || !end.is_multiple_of(DAY_MS)
        || end <= start
        || end - start > 31 * DAY_MS
        || snapshot < end
    {
        return Err("invalid closed UTC daily interval".into());
    }
    let costs = array(&input, "costs")?;
    let usage = array(&input, "completions_usage")?;
    let billed = reported_cost(costs)?;
    let requests = validate_usage(usage)?;
    let (catalog, totals, unknown_provider) = super::billing::local_estimates(
        &scope,
        "openai",
        start,
        end,
        opt("--db")?,
        opt("--catalog")?,
    )?;
    let delta = reported_variance(
        billed,
        currency,
        totals.known_cost,
        totals.attempts,
        totals.known,
        unknown_provider,
        comparable,
    );
    let report = json!({
        "schema": "aiseeu-openai-reconciliation-v1",
        "source": "OpenAI organization Costs and Completions Usage projection",
        "project": scope.project,
        "revision": scope.revision,
        "openai_project": project,
        "start_ms": start,
        "end_ms": end,
        "snapshot_ms": snapshot,
        "billing_currency": currency,
        "reported_cost_micros": billed.to_string(),
        "cost_line_items": costs,
        "completions_usage_by_model": usage,
        "completions_model_requests": requests,
        "estimated_currency": "USD",
        "estimated_known_micros": totals.known_cost.map(|n| n.to_string()),
        "catalog": catalog.version,
        "catalog_provenance": catalog.provenance,
        "observed_attempts": totals.attempts,
        "known_cost_attempts": totals.known,
        "unknown_provider_records": unknown_provider,
        "owner_declared_comparability": comparable,
        "reported_minus_estimated_usd_micros": delta.map(|n| n.to_string()),
        "limitations": [
            "Provider-reported aggregate cost, not final invoice or separated credits.",
            "Completions usage alone does not cover all billable services.",
            "Provider requests and local attempts are distinct populations.",
            "Variance requires owner-declared equivalent scope and complete known-cost coverage.",
            "No per-request allocation, currency conversion or guaranteed savings."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
