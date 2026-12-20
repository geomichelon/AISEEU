//! SPDX-License-Identifier: Apache-2.0
//! LangSmith v2 query adapter: bounded, read-only, minimal project-scoped runs.
use super::{
    connector::{config, field, iso, latest_window_snapshot, load_json, ms, request},
    overview::Section,
};
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) fn host(region: &str) -> Result<&'static str, String> {
    match region {
        "us" => Ok("api.smith.langchain.com"),
        "eu" => Ok("eu.api.smith.langchain.com"),
        _ => Err("unsupported LangSmith Cloud region".into()),
    }
}

pub(super) fn validate_id(value: &str) -> Result<(), String> {
    if value.len() == 36
        && value.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
            }
        })
    {
        Ok(())
    } else {
        Err("expected lowercase UUID from LangSmith project/workspace settings".into())
    }
}

const TYPES: [&str; 7] = [
    "LLM",
    "CHAIN",
    "TOOL",
    "RETRIEVER",
    "EMBEDDING",
    "PROMPT",
    "PARSER",
];

fn estimate(value: &Value) -> Option<u64> {
    let n = value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())?;
    if !n.is_finite() || n <= 0.0 || n > 1_000_000_000.0 {
        return None;
    }
    Some((n * 1_000_000.0).round() as u64)
}

fn row_projection(
    row: &Value,
    cfg: &Value,
    start: u64,
    end: u64,
) -> Result<(String, Value), String> {
    if row["project_id"] != cfg["remote_project"] {
        return Err("LangSmith returned a run from a different project".into());
    }
    let started = ms(field(row, "start_time")?)?;
    if started < start || started >= end {
        return Err("LangSmith run outside requested window".into());
    }
    let id = field(row, "id")?;
    validate_id(id)?;
    let run_type = field(row, "run_type")?;
    // Future run types are grouped separately without persisting the unknown label.
    let kind = if TYPES.contains(&run_type) {
        run_type
    } else {
        "OTHER"
    };
    let duration = match &row["end_time"] {
        Value::Null => None,
        Value::String(s) => Some(ms(s)?.checked_sub(started).ok_or("invalid run interval")?),
        _ => return Err("invalid LangSmith end time".into()),
    };
    let status = match row["status"].as_str() {
        Some("SUCCESS") => "success",
        Some("ERROR") => "error",
        _ => "unknown",
    };
    let model = if kind == "LLM" {
        row["price_model_id"]
            .as_str()
            .filter(|s| validate_id(s).is_ok())
    } else {
        None
    };
    // Parent workflow spans can contain rolled-up child usage; never sum those.
    let (tokens, cost) = if kind == "LLM" {
        (row["total_tokens"].as_u64(), estimate(&row["total_cost"]))
    } else {
        (None, None)
    };
    Ok((
        format!("{:x}", Sha256::digest(id.as_bytes())),
        json!({
            "kind":kind,"status":status,"duration_ms":duration,"price_model_id":model,
            "total_tokens":tokens,"positive_estimated_cost_micros":cost
        }),
    ))
}

fn collect<F>(
    cfg: &Value,
    scope: &Scope,
    start: u64,
    end: u64,
    mut fetch: F,
) -> Result<Value, String>
where
    F: FnMut(&Value) -> Result<Value, String>,
{
    let mut rows = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut cursor = None::<String>;
    for _ in 0..10 {
        let mut body = json!({
            "project_ids":[field(cfg,"remote_project")?],
            "min_start_time":iso(start)?,"max_start_time":iso(end)?,"page_size":100,
            "selects":["ID","PROJECT_ID","RUN_TYPE","STATUS","START_TIME","END_TIME","PRICE_MODEL_ID","TOTAL_TOKENS","TOTAL_COST"]
        });
        if let Some(c) = &cursor {
            body["cursor"] = json!(c);
        }
        let page = fetch(&body)?;
        if !page["errors"].is_null() || !page["detail"].is_null() {
            return Err("invalid or partial LangSmith response".into());
        }
        let items = page["items"]
            .as_array()
            .filter(|a| a.len() <= 100)
            .ok_or("invalid LangSmith page")?;
        for row in items {
            let (hash, projected) = row_projection(row, cfg, start, end)?;
            if rows
                .insert(hash, projected.clone())
                .is_some_and(|p| p != projected)
            {
                return Err("conflicting duplicate LangSmith run".into());
            }
        }
        match page.get("next_cursor") {
            Some(Value::Null) => {
                return Ok(json!({
                    "schema":"aiseeu.langsmith-runs.v1","project":scope.project,"revision":scope.revision,
                    "region":cfg["region"],"workspace":cfg["workspace"],"remote_project":cfg["remote_project"],
                    "start_ms":start,"end_ms":end,"rows":rows.into_values().collect::<Vec<_>>()
                }));
            }
            Some(Value::String(s))
                if !s.is_empty() && s.len() <= 4096 && seen.insert(s.clone()) =>
            {
                cursor = Some(s.clone());
            }
            _ => return Err("invalid, missing or repeated LangSmith cursor".into()),
        }
    }
    Err("LangSmith page limit reached; no snapshot saved; use a smaller window".into())
}

pub(super) fn sync(
    root: &Path,
    scope: &Scope,
    cfg: &Value,
    auth: &[(&str, String)],
    start: u64,
    end: u64,
) -> Result<(), String> {
    let mut headers = auth.to_vec();
    headers.push(("x-tenant-id", field(cfg, "workspace")?.into()));
    let hostname = host(field(cfg, "region")?)?;
    let snapshot = collect(cfg, scope, start, end, |body| {
        request(hostname, "/api/v2/runs/query", &headers, body)
    })?;
    let view = summarize(&snapshot, cfg, scope)?;
    super::onboarding::write_new(
        &root.join(format!("langsmith-{end:020}-{start:020}.json")),
        &snapshot.to_string(),
    )?;
    println!("LangSmith snapshot saved. {}", view.detail);
    Ok(())
}

#[derive(Default)]
struct Group {
    count: u64,
    success: u64,
    error: u64,
    latency: Vec<u64>,
    tokens: u64,
    token_known: u64,
    cost: u64,
    cost_known: u64,
}

fn optional_number(row: &Value, key: &str) -> Result<Option<u64>, String> {
    match row.get(key) {
        Some(Value::Null) => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or("invalid snapshot number".into()),
        None => Err("missing snapshot number".into()),
    }
}

fn summarize(snapshot: &Value, cfg: &Value, scope: &Scope) -> Result<Section, String> {
    if snapshot["schema"] != "aiseeu.langsmith-runs.v1"
        || snapshot["project"] != scope.project
        || snapshot["revision"] != scope.revision
        || ["region", "workspace", "remote_project"]
            .iter()
            .any(|k| snapshot[*k] != cfg[*k])
    {
        return Err("LangSmith snapshot scope mismatch".into());
    }
    let start = snapshot["start_ms"].as_u64().ok_or("missing start")?;
    let end = snapshot["end_ms"]
        .as_u64()
        .filter(|e| *e > start && *e - start <= 86_400_000)
        .ok_or("invalid window")?;
    let observations = snapshot["rows"]
        .as_array()
        .filter(|a| a.len() <= 1000)
        .ok_or("invalid runs")?;
    let mut groups = BTreeMap::<(String, Option<String>), Group>::new();
    for row in observations {
        if row.as_object().is_none_or(|o| o.len() != 6) {
            return Err("unexpected run fields".into());
        }
        let kind = field(row, "kind")?;
        if !TYPES.contains(&kind) && kind != "OTHER" {
            return Err("invalid run type".into());
        }
        let price_model = match &row["price_model_id"] {
            Value::Null => None,
            Value::String(s) if kind == "LLM" && validate_id(s).is_ok() => Some(s.clone()),
            _ => return Err("invalid price model ID".into()),
        };
        let group = groups.entry((kind.into(), price_model)).or_default();
        group.count += 1;
        match field(row, "status")? {
            "success" => group.success += 1,
            "error" => group.error += 1,
            "unknown" => {}
            _ => return Err("invalid status".into()),
        }
        if let Some(n) = optional_number(row, "duration_ms")? {
            group.latency.push(n);
        }
        let tokens = optional_number(row, "total_tokens")?;
        let cost = optional_number(row, "positive_estimated_cost_micros")?;
        if kind != "LLM" && (tokens.is_some() || cost.is_some()) {
            return Err("non-LLM cost or usage rejected".into());
        }
        if let Some(n) = tokens {
            group.tokens = group.tokens.checked_add(n).ok_or("token total overflow")?;
            group.token_known += 1;
        }
        if let Some(n) = cost {
            group.cost = group.cost.checked_add(n).ok_or("cost total overflow")?;
            group.cost_known += 1;
        }
    }
    let mut rows = Vec::new();
    for ((kind, model), mut g) in groups {
        g.latency.sort_unstable();
        let p95 = if g.latency.is_empty() {
            "unknown".into()
        } else {
            format!("{} ms", g.latency[(g.latency.len() * 95).div_ceil(100) - 1])
        };
        let llm = kind == "LLM";
        rows.push(vec![
            kind,
            model.unwrap_or_else(|| "—".into()),
            g.count.to_string(),
            g.success.to_string(),
            g.error.to_string(),
            (g.count - g.success - g.error).to_string(),
            p95,
            format!("{}/{}", g.latency.len(), g.count),
            if !llm {
                "not applicable".into()
            } else if g.token_known == 0 {
                "unknown".into()
            } else {
                g.tokens.to_string()
            },
            if llm {
                format!("{}/{}", g.token_known, g.count)
            } else {
                "—".into()
            },
            if llm {
                super::display_cost((g.cost_known > 0).then_some(g.cost))
            } else {
                "not applicable".into()
            },
            if llm {
                format!("{}/{}", g.cost_known, g.count)
            } else {
                "—".into()
            },
        ]);
    }
    Ok(Section {
        title: "LangSmith".into(),
        detail: format!(
            "{} observed runs in the selected tracing project, {} to {} (end exclusive). Parent and child runs may overlap; not end-user request counts. Price model ID is an opaque pricing reference, not a model name. LLM-only positive estimated costs, rounded to USD micros, are not billed charges; zero/missing is unknown. No repository or retry attribution inferred.",
            observations.len(),
            iso(start)?,
            iso(end)?
        ),
        headers: vec![
            "Run type",
            "Price model ID",
            "Runs",
            "Success",
            "Error",
            "Unknown status",
            "p95 completed",
            "Latency coverage",
            "LLM reported tokens",
            "Token coverage",
            "LLM estimated cost",
            "Cost coverage",
        ],
        rows,
    })
}

pub(super) fn section(root: &Path, scope: &Scope) -> Result<Section, String> {
    let cfg = config(root, scope, "langsmith")?;
    let value = load_json(&latest_window_snapshot(root, "langsmith-")?)?;
    summarize(&value, &cfg, scope)
}

pub(super) fn print_report(root: &Path, scope: &Scope) -> Result<(), String> {
    let view = section(root, scope)?;
    println!("{}", view.detail);
    for row in view.rows {
        println!(
            "{}",
            view.headers
                .iter()
                .zip(row)
                .map(|(h, v)| format!("{h}: {v}"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROJECT: &str = "12345678-1234-1234-1234-123456789012";
    const WORKSPACE: &str = "87654321-1234-1234-1234-123456789012";
    #[test]
    fn v2_query_scope_privacy_and_no_parent_cost() {
        let cfg = json!({"region":"us","workspace":WORKSPACE,"remote_project":PROJECT});
        let scope = Scope {
            project: "example".into(),
            revision: "a".repeat(40),
        };
        let start = ms("2026-01-01T00:00:00Z").unwrap();
        let end = start + 3600000;
        let llm = json!({"id":"11111111-1111-1111-1111-111111111111","project_id":PROJECT,"run_type":"LLM","status":"SUCCESS","start_time":"2026-01-01T00:00:01Z","end_time":"2026-01-01T00:00:02Z","total_tokens":50,"total_cost":"0.01","inputs":"private prompt","outputs":"private output"});
        let mut parent = llm.clone();
        parent["id"] = json!("22222222-2222-2222-2222-222222222222");
        parent["run_type"] = json!("CHAIN");
        parent["status"] = json!("ERROR");
        let mut calls = 0;
        let snapshot = collect(&cfg, &scope, start, end, |q| {
            calls += 1;
            assert_eq!(q["project_ids"], json!([PROJECT]));
            assert!(!q["selects"].to_string().contains("INPUTS"));
            match calls {
                1 => Ok(json!({"items":[llm,parent],"next_cursor":"next"})),
                _ => {
                    assert_eq!(q["cursor"], "next");
                    Ok(json!({"items":[llm],"next_cursor":null}))
                }
            }
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert!(!snapshot.to_string().contains("private"));
        assert!(!snapshot.to_string().contains("11111111"));
        let view = summarize(&snapshot, &cfg, &scope).unwrap();
        assert_eq!(view.rows[0][0], "CHAIN");
        assert_eq!(view.rows[0][10], "not applicable");
        assert_eq!(view.rows[1][0], "LLM");
        assert_eq!(view.rows[1][2], "1");
        assert_eq!(view.rows[1][10], "USD 0.010000");
        let mut foreign = llm.clone();
        foreign["project_id"] = json!("wrong");
        assert!(
            collect(&cfg, &scope, start, end, |_| Ok(
                json!({"items":[foreign],"next_cursor":null})
            ))
            .is_err()
        );
        assert!(
            collect(&cfg, &scope, start, end, |_| Ok(
                json!({"items":[],"next_cursor":"repeat"})
            ))
            .is_err()
        );
        assert!(collect(&cfg, &scope, start, end, |_| Ok(json!({"items":[]}))).is_err());
    }
}
