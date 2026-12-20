//! SPDX-License-Identifier: Apache-2.0
//! Read-only Promptfoo projected result adapter.

use super::billing_projection::{array, field_str, fields, integer};
use aiseeu_application::evaluation::{Cache, Cell, Outcome, analyze};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read};

const MAX_BYTES: u64 = 8 * 1024 * 1024;

fn optional_integer(value: &Value, key: &str) -> Result<Option<u64>, String> {
    if value.get(key).is_some_and(Value::is_null) {
        Ok(None)
    } else {
        integer(value, key).map(Some)
    }
}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) != Some("promptfoo") {
        return Err("expected eval promptfoo".into());
    }
    let mut options = BTreeMap::new();
    let mut comparable = false;
    let mut iter = args[1..].iter();
    while let Some(flag) = iter.next() {
        if flag == "--confirm-equivalent-tests" && !comparable {
            comparable = true;
        } else if ["--file", "--project", "--revision", "--run", "--baseline"]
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
    let run = opt("--run")?;
    let baseline = options.get("--baseline").copied();
    if !valid_identifier(run) || comparable != baseline.is_some() {
        return Err("invalid run or baseline confirmation".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(opt("--file")?)
        .map_err(|_| "evaluation projection unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "evaluation projection unreadable")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("evaluation projection exceeds limit".into());
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid evaluation JSON")?;
    fields(
        &value,
        &[
            "schema",
            "project",
            "revision",
            "run_id",
            "evaluated_ms",
            "configurations",
            "test_indices",
            "cells",
        ],
    )?;
    if field_str(&value, "schema")? != "aiseeu-promptfoo-evaluation-v1"
        || field_str(&value, "project")? != scope.project
        || field_str(&value, "revision")? != scope.revision
        || field_str(&value, "run_id")? != run
    {
        return Err("evaluation scope mismatch".into());
    }
    let evaluated_ms = integer(&value, "evaluated_ms")?;
    let configurations = array(&value, "configurations")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or("invalid configuration")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let tests = array(&value, "test_indices")?
        .iter()
        .map(|item| item.as_u64().ok_or("invalid test index"))
        .collect::<Result<Vec<_>, _>>()?;
    let mut cells = Vec::new();
    for row in array(&value, "cells")? {
        fields(
            row,
            &[
                "configuration",
                "test_idx",
                "outcome",
                "cache",
                "score_ppm",
                "latency_us",
                "reported_cost_micros",
            ],
        )?;
        let outcome = match field_str(row, "outcome")? {
            "pass" => Outcome::Pass,
            "assertion_failure" => Outcome::AssertionFailure,
            "error" => Outcome::Error,
            _ => return Err("invalid evaluation outcome".into()),
        };
        let cache = match field_str(row, "cache")? {
            "fresh" => Cache::Fresh,
            "cached" => Cache::Cached,
            "unknown" => Cache::Unknown,
            _ => return Err("invalid cache status".into()),
        };
        cells.push(Cell {
            configuration: field_str(row, "configuration")?.into(),
            test_idx: integer(row, "test_idx")?,
            outcome,
            cache,
            score_ppm: optional_integer(row, "score_ppm")?,
            latency_us: optional_integer(row, "latency_us")?,
            reported_cost_micros: optional_integer(row, "reported_cost_micros")?,
        });
    }
    let evaluation =
        analyze(&configurations, &tests, &cells, baseline).map_err(|e| e.to_string())?;
    let rows: Vec<_> = evaluation
        .summaries
        .iter()
        .map(|(id, summary)| {
            json!({
                "configuration": id,
                "test_cases": tests.len(),
                "passed": summary.passed,
                "assertion_failures": summary.assertion_failures,
                "errors": summary.errors,
                "pass_rate_ppm": summary.passed * 1_000_000 / tests.len(),
                "score_mean_ppm": summary.score_mean_ppm,
                "scored_cells": summary.scored,
                "cached_cells": summary.cached,
                "unknown_cache_cells": summary.unknown_cache,
                "fresh_latency_samples": summary.fresh_latency_samples,
                "fresh_latency_p95_us": summary.fresh_latency_p95_us,
                "known_cost_cells": summary.known_cost_cells,
                "known_reported_cost_micros": summary.known_reported_cost_micros.map(|n| n.to_string()),
            })
        })
        .collect();
    let comparisons: Vec<_> = evaluation
        .comparisons
        .iter()
        .map(|row| {
            json!({
                "candidate": row.candidate,
                "matched_cases": row.cases,
                "baseline_only_pass": row.baseline_only_pass,
                "candidate_only_pass": row.candidate_only_pass,
            })
        })
        .collect();
    let report = json!({
        "schema": "aiseeu-promptfoo-report-v1",
        "source": "owner-reviewed Promptfoo EvaluateSummary v3 projection",
        "project": scope.project,
        "revision": scope.revision,
        "run_id": run,
        "evaluated_ms": evaluated_ms,
        "configurations": rows,
        "baseline": baseline,
        "owner_confirmed_equivalent_tests": comparable,
        "paired_comparisons": comparisons,
        "reported_cost_currency": "USD",
        "limitations": [
            "Evaluation cells are not production requests or independently verified outcomes.",
            "Pass rates include evaluation errors; score means exclude errors and show coverage.",
            "Latency p95 includes only non-error cells with explicitly fresh uncached response metadata.",
            "Reported costs are Promptfoo estimates, not billed charges; absent and zero source costs are unknown.",
            "Paired comparisons require owner-confirmed equivalent tests; no model ranking, savings or proof of general model quality."
        ]
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
