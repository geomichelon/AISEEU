//! SPDX-License-Identifier: Apache-2.0
//! Read-only projected Anthropic Analytics Usage and Cost evidence.

use super::billing_projection::{array, field_str, fields, integer, label};
use aiseeu_application::billing::reported_variance;
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

const DAY_MS: u64 = 86_400_000;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

fn reported_cost(costs: &[Value]) -> Result<i64, String> {
    if costs.is_empty() {
        return Err("empty costs are not proof of zero charges".into());
    }
    let mut seen = BTreeSet::new();
    let mut total = 0i128;
    for row in costs {
        fields(
            row,
            &["model", "cost_type", "token_type", "reported_micros"],
        )?;
        if !seen.insert((
            label(row, "model")?,
            label(row, "cost_type")?,
            label(row, "token_type")?,
        )) {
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

fn validate_usage(usage: &[Value]) -> Result<Option<u64>, String> {
    let mut seen = BTreeSet::new();
    let mut requests = Some(0u64);
    let counters = [
        "uncached_input_tokens",
        "cache_read_input_tokens",
        "output_tokens",
        "total_tokens",
        "requests",
        "ephemeral_1h_input_tokens",
        "ephemeral_5m_input_tokens",
    ];
    for row in usage {
        let mut keys = vec!["model"];
        keys.extend(counters);
        fields(row, &keys)?;
        if !seen.insert(label(row, "model")?) {
            return Err("duplicate usage model".into());
        }
        for key in counters {
            if !row[key].is_null() {
                integer(row, key)?;
            }
        }
        requests = match (requests, row["requests"].is_null()) {
            (Some(total), false) => Some(
                total
                    .checked_add(integer(row, "requests")?)
                    .ok_or("request total overflow")?,
            ),
            _ => None,
        };
    }
    Ok(if usage.is_empty() { None } else { requests })
}

pub(super) fn validate_projection(
    input: &Value,
    workspace: &str,
) -> Result<(i64, Option<u64>), String> {
    fields(
        input,
        &[
            "schema",
            "workspace",
            "currency",
            "start_ms",
            "end_ms",
            "snapshot_ms",
            "costs",
            "usage",
            "cost_refreshed_ms",
            "usage_refreshed_ms",
        ],
    )?;
    if field_str(input, "schema")? != "aiseeu-anthropic-billing-v1"
        || field_str(input, "workspace")? != workspace
    {
        return Err("Anthropic export schema or workspace mismatch".into());
    }
    let currency = field_str(input, "currency")?;
    if currency != "USD" {
        return Err("unsupported Analytics currency".into());
    }
    let start = integer(input, "start_ms")?;
    let end = integer(input, "end_ms")?;
    let snapshot = integer(input, "snapshot_ms")?;
    let cost_refreshed = integer(input, "cost_refreshed_ms")?;
    let usage_refreshed = integer(input, "usage_refreshed_ms")?;
    if start < 1_767_225_600_000
        || !start.is_multiple_of(DAY_MS)
        || !end.is_multiple_of(DAY_MS)
        || end <= start
        || end - start > 31 * DAY_MS
        || snapshot < end
        || !(end..=snapshot).contains(&cost_refreshed)
        || !(end..=snapshot).contains(&usage_refreshed)
    {
        return Err("invalid closed UTC daily interval".into());
    }
    let costs = array(input, "costs")?;
    let usage = array(input, "usage")?;
    let billed = reported_cost(costs)?;
    let requests = validate_usage(usage)?;
    Ok((billed, requests))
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
            "--workspace",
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
    let workspace = opt("--workspace")?;
    if !workspace.starts_with("wrkspc_") || !valid_identifier(workspace) {
        return Err("invalid Anthropic workspace".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "Anthropic export unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Anthropic export unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Anthropic export exceeds byte limit".into());
    }
    let input: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid Anthropic export JSON")?;
    let (billed, requests) = validate_projection(&input, workspace)?;
    let currency = field_str(&input, "currency")?;
    let start = integer(&input, "start_ms")?;
    let end = integer(&input, "end_ms")?;
    let snapshot = integer(&input, "snapshot_ms")?;
    let cost_refreshed = integer(&input, "cost_refreshed_ms")?;
    let usage_refreshed = integer(&input, "usage_refreshed_ms")?;
    let costs = array(&input, "costs")?;
    let usage = array(&input, "usage")?;
    let (catalog, totals, unknown_provider) = super::billing::local_estimates(
        &scope,
        "anthropic",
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
        "schema": "aiseeu-anthropic-reconciliation-v1",
        "source": "Anthropic workspace Usage and Cost Analytics beta projection",
        "project": scope.project,
        "revision": scope.revision,
        "workspace": workspace,
        "start_ms": start,
        "end_ms": end,
        "snapshot_ms": snapshot,
        "cost_refreshed_ms": cost_refreshed,
        "usage_refreshed_ms": usage_refreshed,
        "billing_currency": currency,
        "reported_cost_micros": billed.to_string(),
        "reported_cost_basis": "after discounts, before credits",
        "cost_by_model_type_and_token": costs,
        "usage_by_model": usage,
        "provider_requests": requests,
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
            "Provider-reported aggregate cost, not a final invoice or separated credits.",
            "Priority commitments and other fees may not appear; earlier records may still change.",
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
