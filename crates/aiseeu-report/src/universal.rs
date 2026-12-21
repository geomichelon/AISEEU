//! SPDX-License-Identifier: Apache-2.0
//! Bounded declarative JSON projection. No network, filesystem, secrets or code execution.
use crate::connector_contract::{self as contract, fields, label};
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PAGES: usize = 5;
pub const MAX_EVENTS: usize = 5_000;
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;
const COUNTERS: [&str; 7] = [
    "input_tokens",
    "output_tokens",
    "estimated_usd_micros",
    "output_images",
    "output_video_ms",
    "output_audio_ms",
    "compute_ms",
];

pub fn template(id: &str) -> Value {
    json!({
        "schema":contract::MANIFEST,"id":id,"driver":"https-json-map",
        "endpoint":"https://example.invalid/events","credential_env":null,"hours":1,
        "query":{"scope":"project","start_ms":"from_ms","end_ms":"to_ms"},
        "pagination":null,
        "mapping":{
            "rows":"/data","event_id":"/id","scope":"/project","scope_value":"your-project",
            "timestamp_ms":"/created_ms","provider":"example","model":"/model",
            "status":"/status","success_values":["succeeded"],"failure_values":["failed"],
            "latency_ms":"/latency_ms","input_tokens":null,"output_tokens":null,
            "estimated_usd_micros":null,"output_images":null,"output_video_ms":null,
            "output_audio_ms":null,"compute_ms":null
        }
    })
}

pub fn schema_info() -> Value {
    json!({
        "template":template("custom-example"),
        "sample_format":{"start_ms":3600000,"end_ms":7200000,"pages":[{"data":[]}]},
        "pagination_example":{"cursor":"/next_cursor","parameter":"cursor","max_pages":3},
        "limits":{"pages":MAX_PAGES,"records":MAX_EVENTS,"total_response_bytes":MAX_BYTES,"groups":999},
        "rules":[
            "GET only, fixed reviewed HTTPS endpoint; no redirects or next URLs.",
            "JSON pointers restricted to object-key paths; no expressions, code or arbitrary request bodies.",
            "Every event must match the reviewed remote scope and closed UTC window; duplicate IDs reject the batch.",
            "Every configured metric is a nonnegative integer in its named unit; unknown is null. Missing or null samples make that group metric unknown.",
            "One row represents one observed event; status values not explicitly classified remain unknown. p95 is nearest rank.",
            "Costs are source estimates in integer USD millionths, not bills. No counts or cost derived from private content.",
            "Cursor must be a bounded opaque token, null terminates; incomplete or repeated cursor sequences reject the entire batch."
        ]
    })
}

fn pointer(s: &str) -> bool {
    s.starts_with('/')
        && s.len() <= 256
        && s[1..].split('/').count() <= 8
        && s[1..].split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                && !matches!(
                    part.to_ascii_lowercase().as_str(),
                    "prompt"
                        | "prompts"
                        | "completion"
                        | "input"
                        | "output"
                        | "messages"
                        | "text"
                        | "content"
                        | "logs"
                        | "error"
                        | "secret"
                        | "token"
                        | "authorization"
                        | "password"
                        | "api_key"
                )
        })
}

fn optional_pointer(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(pointer)
}

fn parameter(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

pub fn validate_mapping(m: &Value) -> Result<(), &'static str> {
    let map = &m["mapping"];
    let mut keys = vec![
        "rows",
        "event_id",
        "scope",
        "scope_value",
        "timestamp_ms",
        "provider",
        "model",
        "status",
        "success_values",
        "failure_values",
        "latency_ms",
    ];
    keys.extend(COUNTERS);
    if !fields(map, &keys) {
        return Err("mapping: missing or unexpected fields");
    }
    for key in ["rows", "event_id", "scope", "timestamp_ms", "model"] {
        if !map[key].as_str().is_some_and(pointer) {
            return Err("mapping: invalid required JSON pointer");
        }
    }
    if !label(&map["scope_value"]) || !label(&map["provider"]) {
        return Err("mapping: invalid scope_value or provider label");
    }
    for key in COUNTERS.into_iter().chain(["status", "latency_ms"]) {
        if !optional_pointer(&map[key]) {
            return Err("mapping: invalid optional JSON pointer");
        }
    }
    let mut statuses = BTreeSet::new();
    for key in ["success_values", "failure_values"] {
        let values = map[key]
            .as_array()
            .filter(|a| a.len() <= 16)
            .ok_or("mapping: invalid status values")?;
        for v in values {
            if !label(v) || !statuses.insert(v.as_str().unwrap()) {
                return Err("mapping: invalid or overlapping status values");
            }
        }
    }
    if map["status"].is_null() != statuses.is_empty() {
        return Err("mapping: status pointer requires explicit status values");
    }
    let query = &m["query"];
    if !fields(query, &["scope", "start_ms", "end_ms"]) {
        return Err("query: expected scope, start_ms and end_ms parameter names");
    }
    let mut params = BTreeSet::new();
    for key in ["scope", "start_ms", "end_ms"] {
        if !parameter(&query[key]) || !params.insert(query[key].as_str().unwrap()) {
            return Err("query: invalid or duplicate parameter name");
        }
    }
    let page = &m["pagination"];
    if !page.is_null()
        && (!fields(page, &["cursor", "parameter", "max_pages"])
            || !page["cursor"].as_str().is_some_and(pointer)
            || !parameter(&page["parameter"])
            || !params.insert(page["parameter"].as_str().unwrap())
            || page["max_pages"]
                .as_u64()
                .is_none_or(|n| !(1..=MAX_PAGES as u64).contains(&n)))
    {
        return Err("pagination: invalid cursor, parameter or page bound");
    }
    Ok(())
}

pub fn page_limit(m: &Value) -> usize {
    m["pagination"]["max_pages"].as_u64().unwrap_or(1) as usize
}

pub fn next_cursor<'a>(m: &Value, page: &'a Value) -> Result<Option<&'a str>, &'static str> {
    if m["pagination"].is_null() {
        return Ok(None);
    }
    let path = m["pagination"]["cursor"]
        .as_str()
        .ok_or("invalid cursor pointer")?;
    let value = page.pointer(path).ok_or("pagination cursor missing")?;
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 256
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._~-=".contains(&b))
        })
        .map(Some)
        .ok_or("invalid opaque cursor; URLs are not supported")
}

fn read<'a>(map: &Value, row: &'a Value, key: &str) -> Option<&'a Value> {
    map[key].as_str().and_then(|p| row.pointer(p))
}

fn number(map: &Value, row: &Value, key: &str) -> Result<Option<u64>, &'static str> {
    match read(map, row, key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= i64::MAX as u64)
            .map(Some)
            .ok_or("invalid mapped integer metric"),
    }
}

fn add(a: &mut Option<u64>, b: Option<u64>) -> Result<(), &'static str> {
    *a = match (*a, b) {
        (Some(x), Some(y)) => Some(
            x.checked_add(y)
                .filter(|n| *n <= i64::MAX as u64)
                .ok_or("metric aggregate overflow")?,
        ),
        _ => None,
    };
    Ok(())
}

struct Group {
    requests: u64,
    failures: Option<u64>,
    latencies: Option<Vec<u64>>,
    counters: [Option<u64>; COUNTERS.len()],
}
impl Default for Group {
    fn default() -> Self {
        Self {
            requests: 0,
            failures: Some(0),
            latencies: Some(Vec::new()),
            counters: [Some(0); COUNTERS.len()],
        }
    }
}

// A sample is an owner-supplied or host-collected sequence of raw response pages. It is
// never persisted by this module. Only the resulting metric allowlist may be saved.
pub fn project(m: &Value, sample: &Value, scope: &Scope) -> Result<Value, &'static str> {
    contract::validate_manifest(m)?;
    if m["driver"] != "https-json-map" || !fields(sample, &["start_ms", "end_ms", "pages"]) {
        return Err("expected mapped manifest and sample envelope");
    }
    let start = sample["start_ms"].as_u64().ok_or("invalid sample start")?;
    let end = sample["end_ms"].as_u64().ok_or("invalid sample end")?;
    if start == 0
        || end.checked_sub(start) != Some(m["hours"].as_u64().unwrap() * 3_600_000)
        || end > 253_402_300_799_000
    {
        return Err("sample window differs from manifest");
    }
    let pages = sample["pages"]
        .as_array()
        .filter(|p| !p.is_empty() && p.len() <= page_limit(m))
        .ok_or("invalid page count")?;
    if sample.to_string().len() as u64 > MAX_BYTES {
        return Err("sample exceeds byte limit");
    }
    let map = &m["mapping"];
    let mut seen = BTreeSet::new();
    let mut cursors = BTreeSet::new();
    let mut groups = BTreeMap::<&str, Group>::new();
    for (index, page) in pages.iter().enumerate() {
        let cursor = next_cursor(m, page)?;
        if cursor.is_some() != (index + 1 < pages.len())
            || cursor.is_some_and(|c| !cursors.insert(c))
        {
            return Err("incomplete or repeated pagination");
        }
        let rows = page
            .pointer(map["rows"].as_str().unwrap())
            .and_then(Value::as_array)
            .ok_or("mapped rows are not an array")?;
        for row in rows {
            if read(map, row, "scope") != Some(&map["scope_value"]) {
                return Err("foreign or missing event scope");
            }
            let timestamp = number(map, row, "timestamp_ms")?.ok_or("missing timestamp")?;
            if timestamp < start || timestamp >= end {
                return Err("event outside approved window");
            }
            let id = read(map, row, "event_id")
                .filter(|v| label(v))
                .and_then(Value::as_str)
                .ok_or("invalid event ID")?;
            if !seen.insert(id) || seen.len() > MAX_EVENTS {
                return Err("duplicate event ID or event bound exceeded");
            }
            let model = read(map, row, "model")
                .filter(|v| label(v))
                .and_then(Value::as_str)
                .ok_or("invalid model label")?;
            let group = groups.entry(model).or_default();
            group.requests += 1;
            let status = read(map, row, "status");
            let failed = status.and_then(|v| {
                if map["failure_values"].as_array().unwrap().contains(v) {
                    Some(1)
                } else if map["success_values"].as_array().unwrap().contains(v) {
                    Some(0)
                } else {
                    None
                }
            });
            add(&mut group.failures, failed)?;
            let latency = number(map, row, "latency_ms")?;
            if let (Some(values), Some(n)) = (&mut group.latencies, latency) {
                values.push(n);
            } else {
                group.latencies = None;
            }
            for (index, key) in COUNTERS.iter().enumerate() {
                add(&mut group.counters[index], number(map, row, key)?)?;
            }
        }
        if groups.len() >= 1000 {
            return Err("model group bound exceeded");
        }
    }
    let mut rows = Vec::new();
    for (model, mut group) in groups {
        let p95 = group.latencies.as_mut().and_then(|v| {
            v.sort_unstable();
            v.get((v.len() * 95).div_ceil(100).saturating_sub(1))
                .copied()
        });
        let mut row = json!({"provider":map["provider"],"model":model,"requests":group.requests,"failures":group.failures,"p95_ms":p95});
        for (index, key) in COUNTERS.iter().enumerate() {
            row[*key] = if *key == "estimated_usd_micros" {
                json!(group.counters[index].map(|n| n.to_string()))
            } else {
                json!(group.counters[index])
            };
        }
        rows.push(row);
    }
    let v = json!({"schema":contract::SNAPSHOT_V2,"connector":m["id"],"project":scope.project,"revision":scope.revision,"start_ms":start,"end_ms":end,"sampling":"unknown","rows":rows});
    contract::validate_snapshot(&v, m["id"].as_str().unwrap(), scope)?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope {
            project: "fixture".into(),
            revision: "a".repeat(40),
        }
    }
    fn fixture() -> (Value, Value) {
        let mut m = template("custom-fixture");
        m["mapping"]["output_images"] = json!("/images");
        m["mapping"]["estimated_usd_micros"] = json!("/estimated_micros");
        m["pagination"] = json!({"cursor":"/next","parameter":"cursor","max_pages":2});
        let sample = json!({"start_ms":3600000,"end_ms":7200000,"pages":[
            {"data":[{"id":"a","project":"your-project","created_ms":4000000,"model":"image-model","status":"succeeded","latency_ms":50,"images":2,"estimated_micros":10000,"prompt":"PRIVATE"}],"next":"abc"},
            {"data":[{"id":"b","project":"your-project","created_ms":5000000,"model":"image-model","status":"failed","latency_ms":100,"images":0,"estimated_micros":20000}],"next":null}
        ]});
        (m, sample)
    }
    #[test]
    fn projects_paginated_multimodal_metrics_only() {
        let (m, s) = fixture();
        let result = project(&m, &s, &scope()).unwrap();
        let r = &result["rows"][0];
        assert_eq!(r["requests"], 2);
        assert_eq!(r["failures"], 1);
        assert_eq!(r["p95_ms"], 100);
        assert_eq!(r["output_images"], 2);
        assert_eq!(r["estimated_usd_micros"], "30000");
        assert!(r["input_tokens"].is_null());
        assert!(!result.to_string().contains("PRIVATE"));
    }
    #[test]
    fn rejects_scope_duplicates_cursor_and_preserves_unknown() {
        let (m, s) = fixture();
        let mut bad = s.clone();
        bad["pages"][1]["data"][0]["project"] = json!("other");
        assert!(project(&m, &bad, &scope()).is_err());
        bad = s.clone();
        bad["pages"][1]["data"][0]["id"] = json!("a");
        assert!(project(&m, &bad, &scope()).is_err());
        bad = s.clone();
        bad["pages"][1]["next"] = json!("abc");
        assert!(project(&m, &bad, &scope()).is_err());
        bad = s;
        bad["pages"][1]["data"][0]["images"] = Value::Null;
        bad["pages"][1]["data"][0]["status"] = json!("canceled");
        let result = project(&m, &bad, &scope()).unwrap();
        assert!(result["rows"][0]["output_images"].is_null());
        assert!(result["rows"][0]["failures"].is_null());
        let mut unsafe_m = m;
        unsafe_m["mapping"]["model"] = json!("/prompt");
        assert!(contract::validate_manifest(&unsafe_m).is_err());
    }
}
