//! SPDX-License-Identifier: Apache-2.0
//! Import one bounded, explicitly scoped normalized export. No network here.

use aiseeu_application::RuntimeSink;
use aiseeu_application::code::full_oid;
use aiseeu_domain::{Observation, Outcome, RuntimeEvidence, Scope, valid_identifier};
use aiseeu_infrastructure::{memory::MemorySink, sqlite::SqliteStore};
use serde_json::{Value, json};
use std::{fs::File, io::Read, path::Path};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ROWS: usize = 1000;

fn identifier(row: &Value, key: &str) -> Result<String, String> {
    row.get(key)
        .and_then(Value::as_str)
        .filter(|s| valid_identifier(s))
        .map(str::to_owned)
        .ok_or_else(|| format!("invalid identifier: {key}"))
}

fn optional_identifier(row: &Value, key: &str) -> Result<Option<String>, String> {
    match row.get(key) {
        None | Some(Value::Null) => Ok(None),
        _ => identifier(row, key).map(Some),
    }
}

fn number(row: &Value, key: &str) -> Result<u64, String> {
    row.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("invalid count: {key}"))
}

fn optional_number(row: &Value, key: &str) -> Result<Option<u64>, String> {
    match row.get(key) {
        None | Some(Value::Null) => Ok(None),
        _ => number(row, key).map(Some),
    }
}

pub(super) fn decode(value: &Value, scope: &Scope) -> Result<Vec<RuntimeEvidence>, String> {
    if value["schema"] != "aiseeu.external-attempts.v1"
        || value["project"] != scope.project.as_str()
        || value["revision"] != scope.revision.as_str()
    {
        return Err("external export scope or schema mismatch".into());
    }
    let source = match value["source"].as_str() {
        Some("datadog") => "datadog",
        Some("langfuse") => "langfuse",
        Some("langsmith") => "langsmith",
        Some("litellm") => "litellm",
        Some("phoenix") => "phoenix",
        _ => return Err("unsupported source".into()),
    };
    let rows = value["attempts"]
        .as_array()
        .ok_or("attempts array required")?;
    if rows.len() > MAX_ROWS || rows.is_empty() {
        return Err("export must contain 1 to 1000 attempts".into());
    }
    let allowed = [
        "project",
        "revision",
        "event_id",
        "operation_id",
        "attempt_id",
        "retry_of",
        "started_ms",
        "duration_ms",
        "callsite",
        "outcome",
        "provider",
        "requested_model",
        "pricing_profile",
        "input_tokens",
        "output_tokens",
        "image_resolution",
        "output_images",
        "output_text_tokens",
    ];
    let mut events = Vec::with_capacity(rows.len());
    for row in rows {
        if row
            .as_object()
            .is_none_or(|obj| obj.keys().any(|key| !allowed.contains(&key.as_str())))
        {
            return Err("non-allowlisted attempt field".into());
        }
        if row["project"] != scope.project.as_str() || row["revision"] != scope.revision.as_str() {
            return Err("attempt scope mismatch".into());
        }
        let outcome = match row["outcome"].as_str() {
            Some("success") => Outcome::Success,
            Some("timeout") => Outcome::Timeout,
            Some("error") => Outcome::Error,
            Some("unknown") => Outcome::Unknown,
            _ => return Err("invalid outcome".into()),
        };
        events.push(RuntimeEvidence {
            observation: Observation {
                scope: scope.clone(),
                source: source.into(),
                event_id: identifier(row, "event_id")?,
                operation_id: identifier(row, "operation_id")?,
                attempt_id: identifier(row, "attempt_id")?,
                retry_of: optional_identifier(row, "retry_of")?,
                started_ms: number(row, "started_ms")?,
                duration_ms: number(row, "duration_ms")?,
                callsite: identifier(row, "callsite")?,
                outcome,
                cost: None,
            },
            provider: optional_identifier(row, "provider")?,
            requested_model: optional_identifier(row, "requested_model")?,
            pricing_profile: optional_identifier(row, "pricing_profile")?,
            input_tokens: optional_number(row, "input_tokens")?,
            output_tokens: optional_number(row, "output_tokens")?,
            image_resolution: optional_identifier(row, "image_resolution")?,
            output_images: optional_number(row, "output_images")?,
            output_text_tokens: optional_number(row, "output_text_tokens")?,
        });
    }
    let validator = MemorySink::new(scope.clone(), MAX_ROWS).map_err(|_| "invalid scope")?;
    validator
        .append(events.clone())
        .map_err(|e| format!("invalid export: {e:?}"))?;
    Ok(events)
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let [action, p, project, r, revision, d, db, f, path, tail @ ..] = args else {
        return Err(
            "usage: import telemetry --project ID --revision SHA --db PATH --file PATH [--apply]"
                .into(),
        );
    };
    if action != "telemetry"
        || p != "--project"
        || r != "--revision"
        || d != "--db"
        || f != "--file"
        || !(tail.is_empty() || (tail.len() == 1 && tail[0] == "--apply"))
    {
        return Err("invalid import arguments".into());
    }
    let scope = Scope {
        project: project.clone(),
        revision: revision.clone(),
    };
    scope.validate().map_err(|_| "invalid scope")?;
    if !full_oid(revision) {
        return Err("full revision required".into());
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| "export unavailable")?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_BYTES as u64 {
        return Err("export must be a bounded regular file".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| "export unavailable")?
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "export read failed")?;
    if bytes.len() > MAX_BYTES {
        return Err("export too large".into());
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid export JSON")?;
    let events = decode(&value, &scope)?;
    if tail.is_empty() {
        println!(
            "{}",
            json!({"mode":"preview_only","source":value["source"],"validated_rows":events.len(),"db_written":false})
        );
    } else {
        let store = SqliteStore::open(Path::new(db), scope, 10_000)
            .map_err(|e| format!("database rejected: {e:?}"))?;
        let summary = store
            .append(events)
            .map_err(|e| format!("append rejected: {e:?}"))?;
        println!(
            "{}",
            json!({"mode":"applied","source":value["source"],"inserted":summary.inserted,"duplicates":summary.duplicates})
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scope_and_privacy_are_strict() {
        let scope = Scope {
            project: "pilot".into(),
            revision: "a".repeat(40),
        };
        let mut value = json!({"schema":"aiseeu.external-attempts.v1","source":"langfuse","project":"pilot","revision":scope.revision,"attempts":[{"project":"pilot","revision":scope.revision,"event_id":"e1","operation_id":"o1","attempt_id":"a1","started_ms":1,"duration_ms":2,"callsite":"generate","outcome":"unknown"}]});
        assert_eq!(decode(&value, &scope).unwrap().len(), 1);
        value["attempts"][0]["prompt"] = json!("not allowed");
        assert!(decode(&value, &scope).is_err());
    }
}
