//! SPDX-License-Identifier: Apache-2.0
//! Allowlisted, paginated owner-prepared intelligence projection.
use aiseeu_application::discovery::{configuration, models};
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
        "configuration" => Some(&[
            "Evidence",
            "Status",
            "Provider",
            "Model",
            "Gateway alias",
            "Modality",
            "Modality source",
            "File",
            "Entry index",
            "Git blob",
            "Private assertion index",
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

fn valid_configuration_row(row: &Value) -> bool {
    let Some(
        [
            kind,
            status,
            id,
            model,
            alias,
            mode,
            origin,
            file,
            index,
            blob,
            assertion,
        ],
    ) = row.as_array().map(Vec::as_slice)
    else {
        return false;
    };
    let Some(kind) = kind.as_str() else {
        return false;
    };
    let Some(mode) = mode.as_str() else {
        return false;
    };
    if file.as_str().and_then(configuration::file_kind) != Some(kind)
        || index
            .as_u64()
            .is_none_or(|n| n >= configuration::MAX_ENTRIES as u64)
        || !blob
            .as_str()
            .is_some_and(aiseeu_application::code::full_oid)
        || (!alias.is_null()
            && (kind != "gateway_candidate"
                || !alias.as_str().is_some_and(configuration::public_alias)))
        || !(mode == "unknown" && origin == "unknown"
            || configuration::modality(mode) && origin == "declared_metadata")
    {
        return false;
    }
    match status.as_str() {
        Some("configured") => {
            assertion.is_null()
                && model
                    .as_str()
                    .and_then(models::known)
                    .is_some_and(|(provider, _)| id == provider)
        }
        Some("reviewed_custom_identity") => {
            model.is_null()
                && id.as_str().is_some_and(configuration::provider)
                && assertion
                    .as_u64()
                    .is_some_and(|n| (1..=configuration::MAX_MAPPINGS as u64).contains(&n))
        }
        Some("ambiguous" | "unresolved") => id.is_null() && model.is_null() && assertion.is_null(),
        _ => false,
    }
}

fn valid_configuration(data: &Value) -> bool {
    let Some(
        [
            eligible,
            attempted,
            unsupported,
            skipped,
            truncated,
            unresolved,
            ambiguous,
            partial,
        ],
    ) = data["configuration_coverage"].as_array().map(Vec::as_slice)
    else {
        return false;
    };
    let Some(rows) = data["tables"]["configuration"].as_array() else {
        return false;
    };
    rows.len() <= configuration::MAX_REFERENCES
        && rows.iter().all(valid_configuration_row)
        && [eligible, attempted, unsupported, skipped]
            .iter()
            .all(|v| v.as_u64().is_some_and(|n| n <= 12))
        && [unresolved, ambiguous].iter().all(|v| {
            v.as_u64()
                .is_some_and(|n| n <= configuration::MAX_REFERENCES as u64)
        })
        && truncated.is_boolean()
        && partial.is_boolean()
}

pub struct Snapshot {
    data: Value,
}

impl Snapshot {
    pub fn parse(data: Value, scope: &Scope) -> Result<Self, &'static str> {
        let obj = data.as_object().ok_or("invalid intelligence snapshot")?;
        let extended = match data["schema"].as_str() {
            Some("aiseeu.intelligence-snapshot.v1") => false,
            Some("aiseeu.intelligence-snapshot.v2") if valid_configuration(&data) => true,
            _ => return Err("invalid intelligence schema or configuration"),
        };
        if obj.len() != 4 + usize::from(extended)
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
        if tables.len() != VIEWS.len() + usize::from(extended) {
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
        let config = view == "configuration";
        let snapshot = snapshot.filter(|s| !config || s.data["configuration_coverage"].is_array());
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
            "coverage_columns":if config{json!(["Eligible files","Attempted files","Unsupported files","Skipped entries","Truncated","Unresolved","Ambiguous","Partial"])}else{json!(["Runtime source","Selected file count","Observed attempts","Matched attempts","Ambiguous attempts","Runtime-only attempts"])},
            "coverage":snapshot.map(|s| &s.data[if config{"configuration_coverage"}else{"coverage"}]),
            "limitations":if config{"Owner-prepared declarations and assertions only. No effective route, execution, entitlement, availability or cost attribution. Unknown modality remains unknown."}else{"Owner-prepared local projection, not live or independently authenticated. Selected-file, single-source callsite evidence; model matches are identity only. Review candidates are hypotheses; validation is a reviewed benchmark, not production savings. Unknowns are not zero. Empty is not proof of health. Restart MCP after refreshing the snapshot."}
        }))
    }
}

#[cfg(test)]
mod configuration_contract {
    use super::*;

    #[test]
    fn prepared_configuration_has_scoped_read_only_bounds_and_closed_vocabulary() {
        let scope = Scope {
            project: "fixture".into(),
            revision: "a".repeat(40),
        };
        let old = json!({"schema":"aiseeu.intelligence-snapshot.v1","scope":{"project":"fixture","revision":scope.revision},
            "coverage":["local",1,0,0,0,0],"tables":{"models":[],"callsites":[],"recommendations":[],"validation":[]}});
        let legacy = Snapshot::parse(old.clone(), &scope).unwrap();
        let mut data = old;
        data["schema"] = json!("aiseeu.intelligence-snapshot.v2");
        data["configuration_coverage"] = json!([1, 1, 0, 0, false, 0, 1, true]);
        data["tables"]["configuration"] = json!([
            [
                "gateway_candidate",
                "ambiguous",
                null,
                null,
                "chat",
                "unknown",
                "unknown",
                "litellm.yaml",
                0,
                "b".repeat(40),
                null
            ],
            [
                "gateway_candidate",
                "configured",
                "openai",
                "gpt-4o",
                "primary",
                "text",
                "declared_metadata",
                "litellm.yaml",
                1,
                "b".repeat(40),
                null
            ]
        ]);
        let snapshot = Snapshot::parse(data.clone(), &scope).unwrap();
        assert_eq!(
            Snapshot::page(Some(&legacy), &scope, "configuration", 0, 1).unwrap()["status"],
            "not_prepared"
        );
        let page = Snapshot::page(Some(&snapshot), &scope, "configuration", 0, 1).unwrap();
        assert_eq!(page["rows"].as_array().unwrap().len(), 1);
        assert_eq!(page["next_offset"], 1);
        assert_eq!(page["coverage"], data["configuration_coverage"]);
        assert!(Snapshot::page(Some(&snapshot), &scope, "configuration", 0, 51).is_err());
        for (i, j, v) in [
            (0, 3, json!("gpt-4o")),
            (1, 3, json!("private-sentinel")),
            (1, 4, json!("unknown-alias")),
            (1, 7, json!("secret.json")),
            (1, 5, json!("unsupported")),
            (1, 9, json!("not-a-blob")),
        ] {
            let mut tampered = data.clone();
            tampered["tables"]["configuration"][i][j] = v;
            assert!(Snapshot::parse(tampered, &scope).is_err());
        }
    }
}
