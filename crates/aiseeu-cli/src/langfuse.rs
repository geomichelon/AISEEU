//! SPDX-License-Identifier: Apache-2.0
//! Native Langfuse Cloud observation reader. No payloads or invented attempt links.
use super::{
    connector::{config, field, iso, load_json, ms},
    overview::Section,
};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) fn host(region: &str) -> Result<&'static str, String> {
    match region {
        "eu" => Ok("cloud.langfuse.com"),
        "us" => Ok("us.cloud.langfuse.com"),
        "jp" => Ok("jp.cloud.langfuse.com"),
        "hipaa" => Ok("hipaa.cloud.langfuse.com"),
        _ => Err("unsupported Langfuse Cloud region".into()),
    }
}

fn request(
    cfg: &Value,
    auth: &[(&str, String)],
    query: &[(&str, String)],
) -> Result<Value, String> {
    let tls = native_tls::TlsConnector::new().map_err(|_| "system TLS unavailable")?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    let url = format!(
        "https://{}/api/public/v2/observations",
        host(field(cfg, "region")?)?
    );
    let mut req = agent
        .get(&url)
        .set("Accept", "application/json")
        .set("langfuse-project-id", field(cfg, "remote_project")?);
    for (key, value) in auth {
        req = req.set(key, value);
    }
    for (key, value) in query {
        req = req.query(key, value);
    }
    let response = req
        .call()
        .map_err(|_| "Langfuse request failed; verify project access")?;
    if response.status() != 200 {
        return Err("unexpected Langfuse status".into());
    }
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Langfuse response unreadable")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Langfuse response exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid Langfuse JSON".into())
}

/// Langfuse may return zero for unrecorded cost; never interpret it as free.
fn positive_micros(value: &Value) -> Option<u64> {
    let n = value.as_f64()?;
    if !n.is_finite() || n <= 0.0 || n > 1_000_000_000.0 {
        return None;
    }
    Some((n * 1_000_000.0).round() as u64)
}

fn project_row(row: &Value, cfg: &Value, start: u64, end: u64) -> Result<(String, Value), String> {
    if row["projectId"] != cfg["remote_project"]
        || row["environment"] != cfg["environment"]
        || row["type"] != "GENERATION"
    {
        return Err("Langfuse returned a foreign project, environment or observation type".into());
    }
    let began = ms(field(row, "startTime")?)?;
    if began < start || began >= end {
        return Err("Langfuse observation outside requested window".into());
    }
    let duration = match &row["endTime"] {
        Value::Null => None,
        Value::String(s) => Some(
            ms(s)?
                .checked_sub(began)
                .ok_or("invalid generation interval")?,
        ),
        _ => return Err("invalid Langfuse end time".into()),
    };
    let id = field(row, "id")?;
    if id.is_empty() || id.len() > 512 {
        return Err("invalid Langfuse observation ID".into());
    }
    let model = row["providedModelName"]
        .as_str()
        .filter(|s| valid_identifier(s));
    let tokens = row["usageDetails"]["total"].as_u64();
    Ok((
        format!("{:x}", Sha256::digest(id.as_bytes())),
        json!({
            "model": model, "duration_ms": duration, "error_level": row["level"] == "ERROR",
            "total_tokens": tokens, "positive_cost_micros": positive_micros(&row["totalCost"])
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
    F: FnMut(&[(&str, String)]) -> Result<Value, String>,
{
    let mut rows = BTreeMap::new();
    let mut cursor = None::<String>;
    let mut seen = BTreeSet::new();
    for _ in 0..10 {
        let mut query = vec![
            ("fields", "core,basic,model,usage".into()),
            ("type", "GENERATION".into()),
            ("environment", field(cfg, "environment")?.into()),
            ("fromStartTime", iso(start)?),
            ("toStartTime", iso(end)?),
            ("limit", "100".into()),
        ];
        if let Some(c) = &cursor {
            query.push(("cursor", c.clone()));
        }
        let page = fetch(&query)?;
        if !page["errors"].is_null() || !page["meta"].is_object() {
            return Err("invalid or partial Langfuse response".into());
        }
        let data = page["data"]
            .as_array()
            .filter(|a| a.len() <= 100)
            .ok_or("invalid Langfuse page")?;
        for row in data {
            let (id, projected) = project_row(row, cfg, start, end)?;
            if rows
                .insert(id, projected.clone())
                .is_some_and(|previous| previous != projected)
            {
                return Err("conflicting duplicate generation".into());
            }
        }
        match &page["meta"]["cursor"] {
            Value::Null => {
                return Ok(json!({
                    "schema":"aiseeu.langfuse-generations.v1","project":scope.project,
                    "revision":scope.revision,"region":cfg["region"],"remote_project":cfg["remote_project"],
                    "environment":cfg["environment"],"start_ms":start,"end_ms":end,
                    "rows":rows.into_values().collect::<Vec<_>>()
                }));
            }
            Value::String(s) if s.is_empty() => {
                return Err("invalid empty Langfuse cursor".into());
            }
            Value::String(s) if s.len() <= 4096 && seen.insert(s.clone()) => {
                cursor = Some(s.clone())
            }
            _ => return Err("invalid or repeated Langfuse cursor".into()),
        }
    }
    Err("Langfuse page limit reached; no snapshot saved; use a smaller window".into())
}

pub(super) fn sync(
    root: &Path,
    scope: &Scope,
    cfg: &Value,
    auth: &[(&str, String)],
    start: u64,
    end: u64,
) -> Result<(), String> {
    let snapshot = collect(cfg, scope, start, end, |q| request(cfg, auth, q))?;
    let view = summarize(&snapshot, cfg, scope)?;
    let path = root.join(format!("langfuse-{end:020}-{start:020}.json"));
    super::onboarding::write_new(&path, &snapshot.to_string())?;
    println!("Langfuse snapshot saved. {}", view.detail);
    Ok(())
}

fn latest(root: &Path) -> Result<PathBuf, String> {
    let mut path = None;
    for (i, entry) in std::fs::read_dir(root)
        .map_err(|_| "workspace unavailable")?
        .enumerate()
    {
        if i >= 10000 {
            return Err("workspace entry limit reached".into());
        }
        let e = entry.map_err(|_| "workspace unavailable")?;
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let valid = name
            .strip_prefix("langfuse-")
            .and_then(|n| n.strip_suffix(".json"))
            .and_then(|n| n.split_once('-'))
            .is_some_and(|(a, b)| {
                a.len() == 20
                    && b.len() == 20
                    && a.bytes().all(|x| x.is_ascii_digit())
                    && b.bytes().all(|x| x.is_ascii_digit())
            });
        if valid && path.as_ref().is_none_or(|p: &PathBuf| e.path() > *p) {
            path = Some(e.path());
        }
    }
    path.ok_or("no Langfuse snapshot".into())
}

#[derive(Default)]
struct Group {
    count: u64,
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
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| "invalid snapshot number".into()),
        None => Err("missing snapshot number".into()),
    }
}

fn summarize(snapshot: &Value, cfg: &Value, scope: &Scope) -> Result<Section, String> {
    if snapshot["schema"] != "aiseeu.langfuse-generations.v1"
        || snapshot["project"] != scope.project
        || snapshot["revision"] != scope.revision
        || ["region", "remote_project", "environment"]
            .iter()
            .any(|k| snapshot[*k] != cfg[*k])
    {
        return Err("Langfuse snapshot scope mismatch".into());
    }
    let start = snapshot["start_ms"].as_u64().ok_or("missing start")?;
    let end = snapshot["end_ms"]
        .as_u64()
        .filter(|e| *e > start && *e - start <= 86_400_000)
        .ok_or("invalid window")?;
    let observations = snapshot["rows"]
        .as_array()
        .filter(|a| a.len() <= 1000)
        .ok_or("invalid generation rows")?;
    let mut groups = BTreeMap::<Option<String>, Group>::new();
    for row in observations {
        if row.as_object().is_none_or(|o| o.len() != 5) {
            return Err("unexpected generation fields".into());
        }
        let model = match &row["model"] {
            Value::Null => None,
            Value::String(s) if valid_identifier(s) => Some(s.clone()),
            _ => return Err("invalid model".into()),
        };
        let g = groups.entry(model).or_default();
        g.count += 1;
        g.error += u64::from(row["error_level"].as_bool().ok_or("missing error level")?);
        if let Some(n) = optional_number(row, "duration_ms")? {
            g.latency.push(n);
        }
        if let Some(n) = optional_number(row, "total_tokens")? {
            g.tokens = g.tokens.checked_add(n).ok_or("token total overflow")?;
            g.token_known += 1;
        }
        if let Some(n) = optional_number(row, "positive_cost_micros")? {
            g.cost = g.cost.checked_add(n).ok_or("cost total overflow")?;
            g.cost_known += 1;
        }
    }
    let mut rows = Vec::new();
    for (model, mut g) in groups {
        g.latency.sort_unstable();
        let p95 = if g.latency.is_empty() {
            "unknown".into()
        } else {
            format!("{} ms", g.latency[(g.latency.len() * 95).div_ceil(100) - 1])
        };
        rows.push(vec![
            model.unwrap_or_else(|| "unknown".into()),
            g.count.to_string(),
            g.error.to_string(),
            p95,
            format!("{}/{}", g.latency.len(), g.count),
            if g.token_known == 0 {
                "unknown".into()
            } else {
                g.tokens.to_string()
            },
            format!("{}/{}", g.token_known, g.count),
            super::display_cost((g.cost_known > 0).then_some(g.cost)),
            format!("{}/{}", g.cost_known, g.count),
        ]);
    }
    Ok(Section {
        title: "Langfuse".into(),
        detail: format!(
            "{} observed generations; Langfuse project/environment scope, not source revision attribution. Window {} to {} (end exclusive). ERROR level is not a retry/failure classification. Positive reported cost is rounded to USD micros, not billed charges; zero/missing is unknown. No evidence of complete application usage.",
            observations.len(),
            iso(start)?,
            iso(end)?
        ),
        headers: vec![
            "Model",
            "Generations",
            "ERROR level",
            "p95 completed",
            "Latency coverage",
            "Reported total tokens",
            "Token coverage",
            "Positive reported cost",
            "Cost coverage",
        ],
        rows,
    })
}

pub(super) fn section(root: &Path, scope: &Scope) -> Result<Section, String> {
    let cfg = config(root, scope, "langfuse")?;
    let value = load_json(&latest(root)?)?;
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
    #[test]
    fn scope_privacy_pagination_and_coverage() {
        let cfg = json!({"region":"eu","remote_project":"remote","environment":"staging"});
        let scope = Scope {
            project: "example".into(),
            revision: "a".repeat(40),
        };
        let start = ms("2026-01-01T00:00:00Z").unwrap();
        let end = start + 3600000;
        let row = json!({"id":"secret-id","projectId":"remote","environment":"staging","type":"GENERATION","providedModelName":"model-1","startTime":"2026-01-01T00:00:01Z","endTime":"2026-01-01T00:00:02Z","level":"ERROR","usageDetails":{"total":50},"totalCost":0.01,"input":"secret prompt","output":"secret output"});
        let mut no_cost = row.clone();
        no_cost["id"] = json!("another");
        no_cost["endTime"] = Value::Null;
        no_cost["totalCost"] = json!(0);
        no_cost["usageDetails"] = Value::Null;
        let mut calls = 0;
        let snapshot = collect(&cfg, &scope, start, end, |q| {
            calls += 1;
            assert!(
                q.iter()
                    .any(|(k, v)| *k == "fields" && v == "core,basic,model,usage")
            );
            match calls {
                1 => Ok(json!({"data":[row],"meta":{"cursor":"next"}})),
                2 => Ok(json!({"data":[],"meta":{"cursor":"after-empty"}})),
                _ => Ok(json!({"data":[row,no_cost],"meta":{"cursor":null}})),
            }
        })
        .unwrap();
        assert_eq!(calls, 3);
        assert!(!snapshot.to_string().contains("secret"));
        let view = summarize(&snapshot, &cfg, &scope).unwrap();
        assert_eq!(view.rows[0][1], "2");
        assert_eq!(view.rows[0][4], "1/2");
        assert_eq!(view.rows[0][5], "50");
        assert_eq!(view.rows[0][7], "USD 0.010000");
        assert_eq!(view.rows[0][8], "1/2");
        let mut foreign = row.clone();
        foreign["projectId"] = json!("wrong");
        assert!(
            collect(&cfg, &scope, start, end, |_| Ok(
                json!({"data":[foreign],"meta":{}})
            ))
            .is_err()
        );
        assert!(
            collect(&cfg, &scope, start, end, |_| Ok(
                json!({"data":[],"meta":{"cursor":"repeat"}})
            ))
            .is_err()
        );
    }
}
