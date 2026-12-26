//! SPDX-License-Identifier: Apache-2.0
//! Allowlisted, paginated owner-prepared intelligence projection.
use aiseeu_domain::Scope;
use serde_json::{Value, json};

pub const VIEWS: [&str; 4] = ["callsites", "models", "recommendations", "validation"];

fn columns(view: &str) -> Option<&'static [&'static str]> {
    match view {
        "callsites" => Some(&[
            "Callsite",
            "State",
            "File",
            "Line",
            "Blob",
            "Attempts",
            "Errors",
            "Timeouts",
            "Confirmed retries",
            "P95 ms",
            "Known cost USD micros",
            "Priced attempts",
            "Evidence ID preview",
        ]),
        "models" => Some(&[
            "Provider hint",
            "Model",
            "Identity match",
            "Catalog status",
            "References",
            "Observed source",
            "Matched group rows",
        ]),
        "recommendations" => Some(&[
            "Callsite",
            "Rule",
            "State",
            "File",
            "Line",
            "Blob",
            "Attempts",
            "Confirmed retries",
            "P95 ms",
            "Known cost USD micros",
            "Priced attempts",
            "Evidence ID preview",
        ]),
        "validation" => Some(&[
            "Callsite",
            "Rule",
            "Status",
            "Candidate revision",
            "Pairs",
            "Complete pairs",
            "Quality regressions",
            "Retry delta",
            "P95 ms delta",
            "Cost USD micros delta",
            "Review SHA256",
            "Projection SHA256",
        ]),
        _ => None,
    }
}

fn safe_scalar(v: &Value) -> bool {
    v.is_null()
        || v.as_i64().is_some()
        || v.as_u64().is_some()
        || v.as_str().is_some_and(|s| {
            !s.is_empty()
                && s.len() <= 256
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-/:".contains(&b))
        })
}

pub struct Snapshot {
    data: Value,
}

impl Snapshot {
    pub fn parse(data: Value, scope: &Scope) -> Result<Self, &'static str> {
        let obj = data.as_object().ok_or("invalid intelligence snapshot")?;
        if obj.len() != 4
            || data["schema"] != "aiseeu.intelligence-snapshot.v1"
            || data["scope"] != json!({"project":scope.project,"revision":scope.revision})
        {
            return Err("intelligence snapshot scope mismatch");
        }
        let coverage = data["coverage"].as_array().ok_or("invalid coverage")?;
        if coverage.len() != 6 || !coverage.iter().all(safe_scalar) {
            return Err("invalid coverage");
        }
        let tables = data["tables"]
            .as_object()
            .ok_or("invalid intelligence tables")?;
        if tables.len() != VIEWS.len() {
            return Err("invalid intelligence views");
        }
        for view in VIEWS {
            let rows = tables
                .get(view)
                .and_then(Value::as_array)
                .ok_or("missing view")?;
            let width = columns(view).ok_or("unknown view")?.len();
            if rows.len() > 2048
                || (view == "validation" && rows.len() > 1)
                || rows.iter().any(|row| {
                    row.as_array()
                        .is_none_or(|r| r.len() != width || !r.iter().all(safe_scalar))
                })
            {
                return Err("invalid intelligence rows");
            }
        }
        Ok(Self { data })
    }

    pub fn page(
        snapshot: Option<&Self>,
        scope: &Scope,
        view: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Value, &'static str> {
        let labels = columns(view).ok_or("unknown intelligence view")?;
        if offset > 2048 || !(1..=50).contains(&limit) {
            return Err("invalid intelligence pagination");
        }
        let rows = snapshot.and_then(|s| s.data["tables"][view].as_array());
        let total = rows.map_or(0, Vec::len);
        let page: Vec<_> = rows
            .into_iter()
            .flatten()
            .skip(offset)
            .take(limit)
            .collect();
        Ok(json!({
            "schema":"aiseeu.intelligence-page.v1",
            "scope":{"project":scope.project,"revision":scope.revision},
            "view":view,
            "status":if snapshot.is_none() {"not_prepared"} else if total==0 {"prepared_empty"} else {"owner_prepared_snapshot"},
            "columns":labels,
            "rows":page,
            "total":total,
            "offset":offset,
            "next_offset":(offset+page.len()<total).then_some(offset+page.len()),
            "coverage_columns":["Runtime source","Selected file count","Observed attempts","Matched attempts","Ambiguous attempts","Runtime-only attempts"],
            "coverage":snapshot.map(|s| &s.data["coverage"]),
            "limitations":"Owner-prepared local projection, not live or independently authenticated. Selected-file, single-source callsite evidence; model matches are identity only. Review candidates are hypotheses; validation is a reviewed benchmark, not production savings. Unknowns are not zero. Empty is not proof of health. Restart MCP after refreshing the snapshot."
        }))
    }
}
