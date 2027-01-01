//! SPDX-License-Identifier: Apache-2.0
//! Native first-slice connector management. No Python, shell, or arbitrary query input.

use aiseeu_application::{RuntimeSink, RuntimeSource, billing::aggregate};
use aiseeu_domain::{Scope, valid_identifier};
use aiseeu_infrastructure::sqlite::SqliteStore;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const SOURCES: [&str; 7] = [
    "datadog",
    "google",
    "langfuse",
    "langsmith",
    "openai",
    "anthropic",
    "replicate",
];
const MAX_BODY: u64 = 8 * 1024 * 1024;
const BQ_FIELDS: [&str; 11] = [
    "schema",
    "cloud_project",
    "service",
    "currency",
    "sku",
    "start_ms",
    "end_ms",
    "snapshot_ms",
    "before_credits_micros",
    "credits_micros",
    "source_rows",
];

fn region_host(region: &str) -> Result<&'static str, String> {
    match region {
        "us" => Ok("api.datadoghq.com"),
        "eu" => Ok("api.datadoghq.eu"),
        "us3" => Ok("api.us3.datadoghq.com"),
        "us5" => Ok("api.us5.datadoghq.com"),
        "ap1" => Ok("api.ap1.datadoghq.com"),
        "ap2" => Ok("api.ap2.datadoghq.com"),
        _ => Err("unsupported Datadog region".into()),
    }
}

pub(super) fn token(name: &str) -> Result<String, String> {
    super::credentials::read(name)
}

fn headers(source: &str) -> Result<Vec<(&'static str, String)>, String> {
    match source {
        "replicate" => Ok(vec![(
            "Authorization",
            format!("Bearer {}", token("REPLICATE_API_TOKEN")?),
        )]),
        "datadog" => Ok(vec![
            ("DD-API-KEY", token("DD_API_KEY")?),
            ("DD-APPLICATION-KEY", token("DD_APP_KEY")?),
        ]),
        "anthropic" => Ok(vec![
            ("x-api-key", token("ANTHROPIC_ANALYTICS_KEY")?),
            ("anthropic-version", super::anthropic_native::VERSION.into()),
            ("anthropic-beta", super::anthropic_native::BETA.into()),
        ]),
        "openai" => Ok(vec![(
            "Authorization",
            format!("Bearer {}", token("OPENAI_ADMIN_KEY")?),
        )]),
        "langsmith" => Ok(vec![("x-api-key", token("LANGSMITH_API_KEY")?)]),
        "langfuse" => Ok(vec![(
            "Authorization",
            format!("Bearer {}", token("LANGFUSE_SECRET_KEY")?),
        )]),
        "google" => Ok(vec![(
            "Authorization",
            format!("Bearer {}", token("AISEEU_GOOGLE_ACCESS_TOKEN")?),
        )]),
        _ => Err("unsupported native connector".into()),
    }
}

fn config_path(root: &Path, source: &str) -> Result<PathBuf, String> {
    if !SOURCES.contains(&source) {
        return Err(
            "native connectors currently support datadog, google, langfuse, langsmith, openai, anthropic and replicate"
                .into(),
        );
    }
    Ok(root.join(format!("connector-{source}.json")))
}

pub(super) fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing {key}"))
}

fn identifier(v: &Value, key: &str) -> Result<(), String> {
    if !valid_identifier(field(v, key)?) {
        return Err(format!("invalid {key}"));
    }
    Ok(())
}

fn gcp_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn bq_view(s: &str) -> bool {
    let parts: Vec<_> = s.split('.').collect();
    parts.len() == 3
        && gcp_id(parts[0])
        && parts[1..].iter().all(|p| {
            !p.is_empty()
                && p.len() <= 128
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

pub(super) fn validate_config(v: &Value, source: &str, scope: &Scope) -> Result<(), String> {
    if v["source"] != source
        || v["project"] != scope.project
        || v["revision"] != scope.revision
        || v["schema"] != "aiseeu-connector-v1"
    {
        return Err("connector scope or schema mismatch".into());
    }
    let expected = match source {
        "replicate" => {
            super::replicate_native::ids(v)?;
            5
        }
        "anthropic" => {
            super::anthropic_native::validate_id(field(v, "workspace")?)?;
            super::native_billing::days(v)?;
            6
        }
        "openai" => {
            super::openai_native::validate_id(field(v, "remote_project")?)?;
            super::native_billing::days(v)?;
            6
        }
        "datadog" => {
            region_host(field(v, "region")?)?;
            identifier(v, "environment")?;
            6
        }
        "langsmith" => {
            super::langsmith::host(field(v, "region")?)?;
            super::langsmith::validate_id(field(v, "workspace")?)?;
            super::langsmith::validate_id(field(v, "remote_project")?)?;
            7
        }
        "langfuse" => {
            super::langfuse::host(field(v, "region")?)?;
            identifier(v, "remote_project")?;
            identifier(v, "environment")?;
            7
        }
        "google" => {
            for key in ["query_project", "cloud_project"] {
                if !gcp_id(field(v, key)?) {
                    return Err(format!("invalid {key}"));
                }
            }
            if !bq_view(field(v, "view")?) {
                return Err("expected approved project.dataset.view".into());
            }
            identifier(v, "location")?;
            identifier(v, "service")?;
            let limit = v["maximum_bytes_billed"]
                .as_u64()
                .ok_or("missing maximum bytes billed")?;
            if limit == 0 || limit > 1_000_000_000_000 {
                return Err("maximum bytes billed must be 1..1 TB".into());
            }
            10
        }
        _ => return Err("unsupported native connector".into()),
    };
    if v.as_object().is_none_or(|o| o.len() != expected) {
        return Err("unexpected connector configuration fields".into());
    }
    Ok(())
}

pub(super) fn load_json(path: &Path) -> Result<Value, String> {
    super::onboarding::regular(path)?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "file unavailable")?
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "file read failed")?;
    if bytes.len() as u64 > MAX_BODY {
        return Err("file exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid JSON".into())
}

pub(super) fn original_config(root: &Path, scope: &Scope, source: &str) -> Result<Value, String> {
    let path = config_path(root, source)?;
    let v = load_json(&path).map_err(|_| {
        format!("connector not configured or invalid; run aiseeu connector add {source}")
    })?;
    validate_config(&v, source, scope)?;
    Ok(v)
}

pub(super) fn config(root: &Path, scope: &Scope, source: &str) -> Result<Value, String> {
    let original = original_config(root, scope, source)?;
    let effective = super::connector_lifecycle::effective(root, scope, source, &original)?;
    validate_config(&effective, source, scope)?;
    Ok(effective)
}

pub(super) fn lifecycle_original(root: &Path, scope: &Scope, id: &str) -> Result<Value, String> {
    if aiseeu_report::connector_contract::valid_id(id) {
        super::connector_builder::original_installed(root, scope, id)
    } else {
        original_config(root, scope, id)
    }
}
pub(super) fn lifecycle_validate(scope: &Scope, id: &str, value: &Value) -> Result<(), String> {
    if aiseeu_report::connector_contract::valid_id(id) {
        if value["id"] != id {
            return Err("connector identity cannot change".into());
        }
        Ok(aiseeu_report::connector_contract::validate_manifest(value)?)
    } else {
        validate_config(value, id, scope)
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn lifecycle(
    root: &Path,
    scope: &Scope,
    id: &str,
    action: &str,
    actor: &str,
    role: &str,
    apply: bool,
    replacement: Option<&Value>,
) -> Result<Value, String> {
    if !matches!(action, "status" | "history") && !matches!(role, "owner" | "admin") {
        return Err("lifecycle permission denied".into());
    }
    let original = lifecycle_original(root, scope, id)?;
    match action {
        "status" => super::connector_lifecycle::status(root, scope, id, &original),
        "history" => {
            let configs =
                super::connector_lifecycle::configured_history(root, scope, id, &original)?;
            Ok(
                json!({"schema":"aiseeu.connector-config-history.v1", "id":id,"configurations":configs.iter().enumerate().map(|(i,c)|json!({"revision":i+1,"digest":super::connector_lifecycle::digest(c)})).collect::<Vec<_>>(),"note":"Original evidence files remain immutable and scoped; no network"}),
            )
        }
        _ => {
            super::connector_lifecycle::mutate(
                root,
                scope,
                id,
                &original,
                action,
                actor,
                role,
                apply,
                replacement,
                |v| {
                    lifecycle_validate(scope, id, v)?;
                    if action == "reconfigure" && !aiseeu_report::connector_contract::valid_id(id) {
                        let previous =
                            super::connector_lifecycle::effective(root, scope, id, &original)?;
                        let mut a = previous.clone();
                        let mut b = v.clone();
                        // These bounds do not rename remote identity. All other native fields are frozen.
                        for key in ["maximum_bytes_billed", "days"] {
                            if let Some(o) = a.as_object_mut() {
                                o.remove(key);
                            }
                            if let Some(o) = b.as_object_mut() {
                                o.remove(key);
                            }
                        }
                        if a != b {
                            return Err("native remote-scope reconfiguration unsupported; prior state retained".into());
                        }
                    }
                    Ok(())
                },
            )
        }
    }
}
pub(super) fn sync_guard(
    root: &Path,
    scope: &Scope,
    id: &str,
) -> Result<super::connector_lifecycle::Guard, String> {
    let guard = super::connector_lifecycle::lock(root)?;
    let original = lifecycle_original(root, scope, id)?;
    super::connector_lifecycle::check(root, scope, id, &original)?;
    Ok(guard)
}

pub(super) fn prompt(label: &str, default: &str) -> Result<String, String> {
    print!(
        "{label} [{}]: ",
        if default.is_empty() {
            "required"
        } else {
            default
        }
    );
    io::stdout().flush().map_err(|_| "prompt unavailable")?;
    let mut line = String::new();
    if io::stdin()
        .read_line(&mut line)
        .map_err(|_| "input unavailable")?
        == 0
    {
        return Err("configuration cancelled".into());
    }
    let value = line.trim();
    if value.len() > 512 {
        return Err("configuration input too long".into());
    }
    Ok(if value.is_empty() {
        default.into()
    } else {
        value.into()
    })
}

fn add(root: &Path, scope: &Scope, source: &str) -> Result<(), String> {
    let path = config_path(root, source)?;
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err("connector already configured; no overwrite".into());
    }
    println!(
        "Configure {source} for project {} (no network or secrets stored).",
        scope.project
    );
    let mut v = json!({"schema":"aiseeu-connector-v1","project":scope.project,"revision":scope.revision,"source":source});
    match source {
        "replicate" => {
            let input = prompt(
                "Owner-approved prediction IDs for this project (comma separated, 1–10)",
                "",
            )?;
            v["prediction_ids"] = json!(input.split(',').map(str::trim).collect::<Vec<_>>());
        }
        "anthropic" => {
            v["workspace"] = json!(prompt(
                "Authorized Anthropic workspace ID (wrkspc_...)",
                ""
            )?);
            v["days"] = json!(
                prompt("Closed UTC days (1–31; one day reporting lag)", "7")?
                    .parse::<u64>()
                    .map_err(|_| "invalid days")?
            );
        }
        "openai" => {
            v["remote_project"] = json!(prompt("Authorized OpenAI project ID (proj_...)", "")?);
            v["days"] = json!(
                prompt("Previous closed UTC days (1–31)", "7")?
                    .parse::<u64>()
                    .map_err(|_| "invalid days")?
            );
        }
        "datadog" => {
            v["region"] = json!(prompt("Datadog region", "us")?);
            v["environment"] = json!(prompt("Authorized staging environment", "staging")?);
        }
        "langsmith" => {
            v["region"] = json!(prompt("LangSmith Cloud region (us/eu)", "us")?);
            v["workspace"] = json!(prompt("LangSmith workspace UUID", "")?);
            v["remote_project"] = json!(prompt("LangSmith tracing project UUID", "")?);
        }
        "langfuse" => {
            v["region"] = json!(prompt("Langfuse Cloud region (eu/us/jp/hipaa)", "eu")?);
            v["remote_project"] = json!(prompt("Langfuse project ID", "")?);
            v["environment"] = json!(prompt("Authorized Langfuse environment", "default")?);
        }
        "google" => {
            v["query_project"] = json!(prompt("Google query job project ID", "")?);
            v["cloud_project"] = json!(prompt(
                "Billed project ID",
                v["query_project"].as_str().unwrap_or("")
            )?);
            v["view"] = json!(prompt(
                "Approved standard billing view (project.dataset.view)",
                ""
            )?);
            v["location"] = json!(prompt("BigQuery dataset location", "US")?);
            v["service"] = json!(prompt("Billing service ID", "")?);
            v["maximum_bytes_billed"] = json!(
                prompt("Maximum query bytes billed", "100000000")?
                    .parse::<u64>()
                    .map_err(|_| "invalid byte limit")?
            );
        }
        _ => return Err("unsupported native connector".into()),
    }
    validate_config(&v, source, scope)?;
    super::onboarding::write_new(&path, &v.to_string())?;
    println!(
        "Saved local configuration. Run aiseeu connector test {source}, then aiseeu sync {source}."
    );
    Ok(())
}

/// Non-secret settings accepted by the local dashboard. All values still pass native validation.
pub(super) fn dashboard_schema(source: &str) -> Option<Value> {
    let fields = match source {
        "replicate" => json!([[
            "prediction_ids",
            "Approved prediction IDs (comma-separated, 1–10)",
            "csv",
            ""
        ]]),
        "anthropic" => json!([
            ["workspace", "Authorized workspace ID", "text", ""],
            ["days", "Closed UTC days", "number", "7"]
        ]),
        "openai" => json!([
            ["remote_project", "Authorized project ID", "text", ""],
            ["days", "Closed UTC days", "number", "7"]
        ]),
        "datadog" => json!([
            ["region", "Datadog region", "text", "us"],
            ["environment", "Authorized environment", "text", "staging"]
        ]),
        "langsmith" => json!([
            ["region", "Region (us/eu)", "text", "us"],
            ["workspace", "Workspace UUID", "text", ""],
            ["remote_project", "Tracing project UUID", "text", ""]
        ]),
        "langfuse" => json!([
            ["region", "Region (eu/us/jp/hipaa)", "text", "eu"],
            ["remote_project", "Project ID", "text", ""],
            ["environment", "Authorized environment", "text", "default"]
        ]),
        "google" => json!([
            ["query_project", "Query job project", "text", ""],
            ["cloud_project", "Billed project", "text", ""],
            [
                "view",
                "Approved billing view (project.dataset.view)",
                "text",
                ""
            ],
            ["location", "Dataset location", "text", "US"],
            ["service", "Billing service ID", "text", ""],
            [
                "maximum_bytes_billed",
                "Maximum query bytes billed",
                "number",
                "100000000"
            ]
        ]),
        _ => return None,
    };
    Some(fields)
}

pub(super) fn dashboard_configure(
    root: &Path,
    scope: &Scope,
    source: &str,
    settings: &Value,
) -> Result<(), String> {
    let schema = dashboard_schema(source).ok_or("unsupported connector")?;
    let fields = schema.as_array().ok_or("invalid schema")?;
    let settings = settings.as_object().ok_or("settings must be an object")?;
    if fields.len() != settings.len() {
        return Err("unexpected settings fields".into());
    }
    let mut cfg = json!({"schema":"aiseeu-connector-v1","project":scope.project,"revision":scope.revision,"source":source});
    for descriptor in fields {
        let key = descriptor[0].as_str().ok_or("invalid schema key")?;
        let value = settings.get(key).ok_or("missing setting")?;
        match descriptor[2].as_str() {
            Some("number") if value.as_u64().is_some() => {}
            Some("text") if value.as_str().is_some_and(|v| v.len() <= 512) => {}
            Some("csv")
                if value.as_array().is_some_and(|a| {
                    a.len() <= 10 && a.iter().all(|v| v.as_str().is_some_and(|s| s.len() <= 128))
                }) => {}
            _ => return Err("invalid setting type or size".into()),
        }
        cfg[key] = value.clone();
    }
    validate_config(&cfg, source, scope)?;
    super::onboarding::write_new(&config_path(root, source)?, &cfg.to_string())
}

pub(super) fn dashboard_preflight(root: &Path, scope: &Scope, source: &str) -> Result<(), String> {
    if aiseeu_report::connector_contract::valid_id(source) {
        return super::connector_builder::preflight(root, scope, source);
    }
    let _guard = sync_guard(root, scope, source)?;
    config(root, scope, source)?;
    headers(source)?;
    Ok(())
}

pub(super) fn request(
    host: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &Value,
) -> Result<Value, String> {
    let tls = native_tls::TlsConnector::new().map_err(|_| "system TLS unavailable")?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    let url = format!("https://{host}{path}");
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    for (key, val) in headers {
        req = req.set(key, val);
    }
    let response = req
        .send_string(&body.to_string())
        .map_err(|_| "provider request failed; verify authorization and scope")?;
    if response.status() != 200 {
        return Err("unexpected provider status".into());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "provider response unreadable")?;
    if bytes.len() as u64 > MAX_BODY {
        return Err("provider response exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid provider JSON".into())
}

pub(super) fn ms(value: &str) -> Result<u64, String> {
    let instant =
        OffsetDateTime::parse(value, &Rfc3339).map_err(|_| "invalid provider timestamp")?;
    u64::try_from(instant.unix_timestamp_nanos() / 1_000_000)
        .map_err(|_| "timestamp out of range".into())
}

pub(super) fn iso(value: u64) -> Result<String, String> {
    OffsetDateTime::from_unix_timestamp(
        (value / 1000)
            .try_into()
            .map_err(|_| "timestamp overflow")?,
    )
    .map_err(|_| "timestamp overflow")?
    .format(&Rfc3339)
    .map_err(|_| "timestamp format".into())
}

fn current_window(hours: u64) -> Result<(u64, u64), String> {
    if !(1..=24).contains(&hours) {
        return Err("choose 1 to 24 hours".into());
    }
    let end = u64::try_from(OffsetDateTime::now_utc().unix_timestamp())
        .map_err(|_| "invalid local clock")?
        * 1000;
    Ok((
        end.checked_sub(hours * 3_600_000)
            .ok_or("invalid time window")?,
        end,
    ))
}

fn attribute<'a>(obj: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    let flat = obj.get(key).filter(|v| !v.is_null());
    let nested = key
        .split('.')
        .try_fold(obj, |node, part| node.get(part))
        .filter(|v| !v.is_null());
    if flat.is_some() && nested.is_some() && flat != nested {
        return Err("ambiguous attribute".into());
    }
    Ok(flat.or(nested))
}

fn dd_row(row: &Value, scope: &Scope, start: u64, end: u64) -> Result<Value, String> {
    let outer = &row["attributes"];
    let attr = &outer["attributes"];
    for (key, expected) in [
        ("aiseeu.project_id", scope.project.as_str()),
        ("aiseeu.revision", scope.revision.as_str()),
    ] {
        if attribute(attr, key)?.and_then(Value::as_str) != Some(expected) {
            return Err("foreign scope".into());
        }
    }
    let began = ms(field(outer, "start_timestamp")?)?;
    let finished = ms(field(outer, "end_timestamp")?)?;
    if began < start || began >= end || began == 0 || finished < began {
        return Err("invalid attempt interval".into());
    }
    let id = field(row, "id")?;
    if id.is_empty() || id.len() > 512 {
        return Err("invalid external identifier".into());
    }
    let mut projected = json!({"project":scope.project,"revision":scope.revision,
        "event_id":format!("{:x}", Sha256::digest(format!("datadog:{id}"))),
        "started_ms":began,"duration_ms":finished-began,"outcome":"unknown"});
    for (key, dest, required) in [
        ("aiseeu.operation_id", "operation_id", true),
        ("aiseeu.attempt_id", "attempt_id", true),
        ("aiseeu.callsite", "callsite", true),
        ("aiseeu.retry_of_attempt_id", "retry_of", false),
        ("gen_ai.provider.name", "provider", false),
        ("gen_ai.request.model", "requested_model", false),
        ("aiseeu.pricing_profile", "pricing_profile", false),
        ("aiseeu.usage.image_resolution", "image_resolution", false),
    ] {
        match attribute(attr, key)? {
            Some(v) if v.as_str().is_some_and(valid_identifier) => projected[dest] = v.clone(),
            None if !required => {}
            _ => return Err("invalid attempt identifier".into()),
        }
    }
    if let Some(outcome) = attribute(attr, "aiseeu.outcome")? {
        if !matches!(
            outcome.as_str(),
            Some("success" | "timeout" | "error" | "unknown")
        ) {
            return Err("invalid outcome".into());
        }
        projected["outcome"] = outcome.clone();
    }
    for (key, dest) in [
        ("gen_ai.usage.input_tokens", "input_tokens"),
        ("gen_ai.usage.output_tokens", "output_tokens"),
        ("aiseeu.usage.output_images", "output_images"),
        ("aiseeu.usage.output_text_tokens", "output_text_tokens"),
    ] {
        if let Some(v) = attribute(attr, key)? {
            if v.as_u64().is_none() {
                return Err("invalid usage".into());
            }
            projected[dest] = v.clone();
        }
    }
    Ok(projected)
}

fn dd_collect<F>(
    cfg: &Value,
    scope: &Scope,
    start: u64,
    end: u64,
    mut fetch: F,
) -> Result<Value, String>
where
    F: FnMut(&Value) -> Result<Value, String>,
{
    let mut rows = Vec::new();
    let mut skipped = 0;
    let mut cursor = None::<String>;
    let mut seen = BTreeSet::new();
    for _ in 0..10 {
        let mut body = json!({"filter":{"query":format!("env:\"{}\" @aiseeu.project_id:\"{}\" @aiseeu.revision:\"{}\"",field(cfg,"environment")?,scope.project,scope.revision),"from":iso(start)?,"to":iso(end)?},"sort":"timestamp","page":{"limit":100}});
        if let Some(c) = &cursor {
            body["page"]["cursor"] = json!(c);
        }
        let page = fetch(&body)?;
        if !page["errors"].is_null() && page["errors"].as_array().is_none_or(|a| !a.is_empty()) {
            return Err("partial Datadog response".into());
        }
        let data = page["data"]
            .as_array()
            .filter(|a| a.len() <= 100)
            .ok_or("invalid Datadog page")?;
        for row in data {
            match dd_row(row, scope, start, end) {
                Ok(attempt) => rows.push(attempt),
                Err(_) => skipped += 1,
            }
        }
        match &page["meta"]["page"]["after"] {
            Value::Null => {
                return Ok(
                    json!({"schema":"aiseeu.external-attempts.v1","source":"datadog","project":scope.project,"revision":scope.revision,"attempts":rows,"skipped_rows":skipped,"complete_query":true}),
                );
            }
            Value::String(s) if s.is_empty() => {
                return Ok(
                    json!({"schema":"aiseeu.external-attempts.v1","source":"datadog","project":scope.project,"revision":scope.revision,"attempts":rows,"skipped_rows":skipped,"complete_query":true}),
                );
            }
            Value::String(s) if s.len() <= 4096 && seen.insert(s.clone()) => {
                cursor = Some(s.clone())
            }
            _ => return Err("invalid Datadog pagination".into()),
        }
    }
    Err("Datadog page limit reached; use a smaller window".into())
}

fn google_query(cfg: &Value, start: u64, end: u64) -> Result<Value, String> {
    let view = field(cfg, "view")?;
    if !bq_view(view) {
        return Err("invalid approved view".into());
    }
    let sql = include_str!("../../../examples/billing/bigquery_standard.sql")
        .replace("YOUR_PROJECT.YOUR_DATASET.YOUR_APPROVED_VIEW", view);
    let param = |name: &str, kind: &str, value: String| json!({"name":name,"parameterType":{"type":kind},"parameterValue":{"value":value}});
    Ok(
        json!({"query":sql,"useLegacySql":false,"parameterMode":"NAMED",
        "queryParameters":[param("cloud_project","STRING",field(cfg,"cloud_project")?.into()),param("service","STRING",field(cfg,"service")?.into()),param("start_ms","INT64",start.to_string()),param("end_ms","INT64",end.to_string())],
        "location":field(cfg,"location")?,"maximumBytesBilled":cfg["maximum_bytes_billed"].as_u64().ok_or("missing byte cap")?.to_string(),"timeoutMs":10000,"maxResults":10000}),
    )
}

fn google_rows(response: &Value, cfg: &Value, start: u64, end: u64) -> Result<Vec<Value>, String> {
    if response["jobComplete"] != true
        || !response["pageToken"].is_null()
        || (!response["errors"].is_null()
            && response["errors"].as_array().is_none_or(|a| !a.is_empty()))
    {
        return Err("Google query incomplete or paginated; no report saved; check query job before retrying".into());
    }
    let schema = response["schema"]["fields"]
        .as_array()
        .ok_or("missing Google schema")?;
    if schema.len() != BQ_FIELDS.len()
        || !schema
            .iter()
            .zip(BQ_FIELDS)
            .all(|(f, name)| f["name"] == name && f["type"] == "STRING")
    {
        return Err("unexpected Google export schema".into());
    }
    let rows = response["rows"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 10000)
        .ok_or("no or too many Google rows; cost unknown")?;
    if response["totalRows"]
        .as_str()
        .and_then(|s| s.parse::<usize>().ok())
        != Some(rows.len())
    {
        return Err("Google row coverage incomplete".into());
    }
    let mut result = Vec::new();
    for row in rows {
        let cells = row["f"]
            .as_array()
            .filter(|a| a.len() == BQ_FIELDS.len())
            .ok_or("invalid Google row")?;
        let mut m = serde_json::Map::new();
        for (cell, name) in cells.iter().zip(BQ_FIELDS) {
            m.insert(name.into(), json!(field(cell, "v")?));
        }
        let item = Value::Object(m);
        if item["cloud_project"] != cfg["cloud_project"]
            || item["service"] != cfg["service"]
            || field(&item, "start_ms")?.parse::<u64>().ok() != Some(start)
            || field(&item, "end_ms")?.parse::<u64>().ok() != Some(end)
        {
            return Err("Google result scope mismatch".into());
        }
        super::billing::parse_row(&item)?;
        result.push(item);
    }
    let decoded = result
        .iter()
        .map(super::billing::parse_row)
        .collect::<Result<Vec<_>, _>>()?;
    aggregate(&decoded).map_err(|e| e.to_string())?;
    Ok(result)
}

fn google_report(rows: &[Value]) -> Result<(), String> {
    let decoded = rows
        .iter()
        .map(super::billing::parse_row)
        .collect::<Result<Vec<_>, _>>()?;
    let bill = aggregate(&decoded).map_err(|e| e.to_string())?;
    println!("Google Cloud regular usage projection (not final invoice):");
    let amount = |n: i64| {
        let abs = n.unsigned_abs();
        format!(
            "{}{}.{:06}",
            if n < 0 { "-" } else { "" },
            abs / 1_000_000,
            abs % 1_000_000
        )
    };
    println!(
        "Currency: {}; before credits: {}; credits: {}; net: {}",
        bill.scope.currency,
        amount(bill.before_credits),
        amount(bill.credits),
        amount(bill.net)
    );
    println!(
        "SKU rows: {}; no per-attempt allocation or verified savings.",
        rows.len()
    );
    Ok(())
}

pub(super) fn sync(root: &Path, scope: &Scope, source: &str, hours: u64) -> Result<(), String> {
    if aiseeu_report::connector_contract::valid_id(source) {
        return super::connector_builder::sync(root, scope, source);
    }
    sync_native(root, scope, source, hours, None)
}

fn native_sync_config(
    root: &Path,
    scope: &Scope,
    source: &str,
    approved: Option<&Value>,
) -> Result<(super::connector_lifecycle::Guard, Value), String> {
    let guard = sync_guard(root, scope, source)?;
    let cfg = config(root, scope, source)?;
    // Lifecycle edits can happen during the prompt. Bind the entire native
    // configuration, including the displayed BigQuery limit, to this sync.
    if approved.is_some_and(|previous| previous != &cfg) {
        return Err("connector configuration changed since preflight; review and retry".into());
    }
    Ok((guard, cfg))
}

fn sync_native(
    root: &Path,
    scope: &Scope,
    source: &str,
    hours: u64,
    approved: Option<&Value>,
) -> Result<(), String> {
    let (_guard, cfg) = native_sync_config(root, scope, source, approved)?;
    let auth = headers(source)?;
    if source == "replicate" {
        return super::replicate_native::sync(root, scope, &cfg, &auth);
    }
    if source == "anthropic" {
        return super::anthropic_native::sync(root, scope, &cfg, &auth);
    }
    if source == "openai" {
        return super::openai_native::sync(root, scope, &cfg, &auth);
    }
    let (start, end) = current_window(hours)?;
    match source {
        "datadog" => {
            let host = region_host(field(&cfg, "region")?)?;
            let value = dd_collect(&cfg, scope, start, end, |b| {
                request(host, "/api/v2/spans/events/search", &auth, b)
            })?;
            if value["attempts"].as_array().is_some_and(Vec::is_empty) {
                println!(
                    "No eligible attempts; skipped {}. No data saved.",
                    value["skipped_rows"]
                );
                return Ok(());
            }
            let events = super::external_import::decode(&value, scope)?;
            let db = root.join("connector-datadog.sqlite");
            if std::fs::symlink_metadata(&db).is_ok() {
                super::onboarding::regular(&db)?;
            }
            let store = SqliteStore::open(&db, scope.clone(), 10000)
                .map_err(|_| "connector database rejected")?;
            let summary = store
                .append(events)
                .map_err(|_| "connector append rejected")?;
            println!(
                "Datadog: inserted {}, replay duplicates {}, skipped {}. Separate source store.",
                summary.inserted, summary.duplicates, value["skipped_rows"]
            );
        }
        "langsmith" => super::langsmith::sync(root, scope, &cfg, &auth, start, end)?,
        "langfuse" => super::langfuse::sync(root, scope, &cfg, &auth, start, end)?,
        "google" => {
            let body = google_query(&cfg, start, end)?;
            let path = format!(
                "/bigquery/v2/projects/{}/queries",
                field(&cfg, "query_project")?
            );
            println!("Executing authorized BigQuery job with configured maximum bytes billed.");
            let result = request("bigquery.googleapis.com", &path, &auth, &body)?;
            let rows = google_rows(&result, &cfg, start, end)?;
            let out = root.join(format!("google-billing-{start:020}-{end:020}.json"));
            super::onboarding::write_new(&out, &json!(rows).to_string())?;
            google_report(&rows)?;
        }
        _ => return Err("unsupported native connector".into()),
    }
    Ok(())
}

pub(super) fn latest_window_snapshot(root: &Path, prefix: &str) -> Result<PathBuf, String> {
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
            .strip_prefix(prefix)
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
    path.ok_or("no saved window snapshot".into())
}

pub(super) fn latest_google(root: &Path, scope: &Scope) -> Result<(PathBuf, Vec<Value>), String> {
    let cfg = config(root, scope, "google")?;
    let mut latest = None::<PathBuf>;
    for (index, entry) in std::fs::read_dir(root)
        .map_err(|_| "workspace unavailable")?
        .enumerate()
    {
        if index >= 10000 {
            return Err("workspace entry limit reached; archive old snapshots".into());
        }
        let e = entry.map_err(|_| "workspace unreadable")?;
        let name = e.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name
            .strip_prefix("google-billing-")
            .and_then(|n| n.strip_suffix(".json"))
            .is_some_and(|n| {
                n.split_once('-').is_some_and(|(a, b)| {
                    a.len() == 20
                        && b.len() == 20
                        && a.bytes().all(|c| c.is_ascii_digit())
                        && b.bytes().all(|c| c.is_ascii_digit())
                })
            })
            && latest
                .as_ref()
                .is_none_or(|p| e.path().as_path() > p.as_path())
        {
            latest = Some(e.path());
        }
    }
    let snapshot = latest.ok_or("no Google snapshot; run aiseeu sync google")?;
    let value = load_json(&snapshot)?;
    let rows = value.as_array().ok_or("invalid billing snapshot")?;
    if rows
        .iter()
        .any(|row| row["cloud_project"] != cfg["cloud_project"] || row["service"] != cfg["service"])
    {
        return Err("billing snapshot scope mismatch".into());
    }
    if rows.is_empty() || rows.len() > 10000 {
        return Err("invalid billing snapshot row count".into());
    }
    Ok((snapshot, rows.to_vec()))
}

pub(super) fn connect(args: &[String]) -> Result<(), String> {
    let (root, scope) = super::onboarding::connector_workspace()?;
    let source = match args {
        [] => {
            println!("Connect a source (no external request yet):");
            let mut choices: Vec<String> = SOURCES.iter().map(|s| s.to_string()).collect();
            choices.push("cloudflare".into());
            choices.extend(
                super::connector_builder::ids(&root)?
                    .into_iter()
                    .filter(|id| id != "cloudflare"),
            );
            for (i, source) in choices.iter().enumerate() {
                let status = if SOURCES.contains(&source.as_str())
                    && config(&root, &scope, source).is_ok()
                {
                    "configured"
                } else {
                    "review settings"
                };
                println!("  {}. {source} — {status}", i + 1);
            }
            let selection = prompt("Select source number", "")?
                .parse::<usize>()
                .map_err(|_| "invalid selection")?;
            choices
                .get(selection.checked_sub(1).ok_or("invalid selection")?)
                .ok_or("no source selected")?
                .clone()
        }
        [source] => source.clone(),
        _ => {
            return Err(
                "use aiseeu connect [datadog|google|langfuse|langsmith|openai|anthropic|replicate|cloudflare|custom-NAME]".into(),
            );
        }
    };
    if aiseeu_report::connector_contract::valid_id(&source) {
        return super::connector_builder::connect(&root, &scope, &source);
    }
    if config(&root, &scope, &source).is_err() {
        add(&root, &scope, &source)?;
    }
    match headers(&source) {
        Ok(_) => println!("Credentials present; run aiseeu sync to validate provider access."),
        Err(message) => println!("Next: {message}. Then run aiseeu sync."),
    }
    Ok(())
}

fn sync_all(root: &Path, scope: &Scope, yes: bool) -> Result<(), String> {
    let mut configured = Vec::new();
    for source in SOURCES {
        let file = config_path(root, source)?;
        if std::fs::symlink_metadata(file).is_ok() {
            let (_guard, cfg) = native_sync_config(root, scope, source, None)?;
            headers(source)?;
            if source == "google" {
                println!(
                    "Google Cloud query may incur charges; maximum bytes billed: {}",
                    cfg["maximum_bytes_billed"]
                );
            }
            configured.push((source, cfg));
        }
    }
    let custom = super::connector_builder::ids(root)?;
    for id in &custom {
        super::connector_builder::preflight(root, scope, id)?;
    }
    if configured.is_empty() && custom.is_empty() {
        return Err("no sources configured; run aiseeu connect".into());
    }
    println!(
        "Sync configured sources: {}. Runtime sources use previous hour; OpenAI and Anthropic use configured closed UTC days (Anthropic has one day reporting lag). Replicate reads only approved prediction IDs.",
        configured
            .iter()
            .map(|(source, _)| source.to_string())
            .chain(custom.iter().cloned())
            .collect::<Vec<_>>()
            .join(", ")
    );
    if configured.iter().any(|(source, _)| *source == "google")
        && !yes
        && prompt("Authorize the Google billing query? Type yes", "no")? != "yes"
    {
        return Err("sync cancelled; no provider contacted".into());
    }
    let mut failures = 0;
    for (source, approved) in configured {
        if let Err(error) = sync_native(root, scope, source, 1, Some(&approved)) {
            eprintln!("{source}: {error}");
            failures += 1;
        }
    }
    for id in custom {
        if let Err(e) = super::connector_builder::sync(root, scope, &id) {
            eprintln!("{id}: {e}");
            failures += 1;
        }
    }
    if failures > 0 {
        return Err("sync incomplete; successful sources remain saved; run aiseeu analyze".into());
    }
    println!("Sync complete. Run aiseeu analyze or aiseeu dashboard.");
    Ok(())
}

fn report(root: &Path, scope: &Scope, source: &str) -> Result<(), String> {
    if aiseeu_report::connector_contract::valid_id(source) {
        return super::connector_builder::report(root, scope, source);
    }
    let cfg = config(root, scope, source)?;
    if source == "replicate" {
        return super::replicate_native::print_report(root, scope);
    }
    if source == "anthropic" {
        return super::anthropic_native::print_report(root, scope);
    }
    if source == "openai" {
        return super::openai_native::print_report(root, scope);
    }
    if source == "langfuse" {
        return super::langfuse::print_report(root, scope);
    }
    if source == "langsmith" {
        return super::langsmith::print_report(root, scope);
    }
    if source == "datadog" {
        let db = root.join("connector-datadog.sqlite");
        super::onboarding::regular(&db)?;
        let store = SqliteStore::open_read_only(&db, scope.clone(), 10000)
            .map_err(|_| "connector database unavailable")?;
        let events = store
            .load_runtime(scope)
            .map_err(|_| "connector snapshot rejected")?;
        println!(
            "Datadog observed attempts: {} (not proof of complete telemetry)",
            events.len()
        );
        let catalog = root.join("pricing.catalog");
        if catalog.is_file() {
            super::onboarding::regular(&catalog)?;
            super::estimate(
                &scope.project,
                &scope.revision,
                db.to_str().ok_or("invalid path")?,
                catalog.to_str().ok_or("invalid path")?,
            )?;
        } else {
            println!("Cost estimates unknown; supply a reviewed price catalog when available.");
        }
        return Ok(());
    }
    let (snapshot, rows) = latest_google(root, scope)?;
    google_report(&rows)?;
    let catalog = root.join("pricing.catalog");
    let runtime = root.join("telemetry.sqlite");
    if catalog.is_file() && runtime.is_file() {
        super::onboarding::regular(&catalog)?;
        super::onboarding::regular(&runtime)?;
        super::billing::dispatch(&[
            "reconcile".into(),
            "--file".into(),
            snapshot.to_str().ok_or("invalid path")?.into(),
            "--project".into(),
            scope.project.clone(),
            "--revision".into(),
            scope.revision.clone(),
            "--db".into(),
            runtime.to_str().ok_or("invalid path")?.into(),
            "--catalog".into(),
            catalog.to_str().ok_or("invalid path")?.into(),
            "--provider".into(),
            "google".into(),
            "--cloud-project".into(),
            field(&cfg, "cloud_project")?.into(),
            "--service".into(),
            field(&cfg, "service")?.into(),
        ])?;
    } else {
        println!(
            "Runtime cost comparison unavailable until a reviewed local catalog and telemetry exist."
        );
    }
    Ok(())
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    if args == ["list"] {
        println!(
            "Native: datadog (attempt telemetry), google (BigQuery billing), langfuse (generation metrics), langsmith (workflow run metrics), openai (reported billing and completion usage), anthropic (workspace billing and usage), replicate (selected prediction metadata). Cloudflare and custom HTTPS connectors use Connector Builder. Other adapters remain legacy/experimental."
        );
        return Ok(());
    }
    let (root, scope) = super::onboarding::connector_workspace()?;
    if args.first().is_some_and(|a| a == "sync") && super::examples::is_offline(&root) {
        return Err("Synthetic example: provider sync is disabled. Use your own project.".into());
    }
    match args {
        [a,id] if a == "lifecycle" => { println!("{}", lifecycle(&root,&scope,id,"status","local_cli","owner",false,None)?); Ok(()) },
        [a,id] if matches!(a.as_str(),"enable"|"disable") => { println!("{}", lifecycle(&root,&scope,id,a,"local_cli","owner",false,None)?); Ok(()) },
        [a,id,flag] if matches!(a.as_str(),"enable"|"disable") && flag=="--apply" => { println!("{}", lifecycle(&root,&scope,id,a,"local_cli","owner",true,None)?); Ok(()) },
        [a,id,file] if a=="reconfigure" => { let v=load_json(Path::new(file))?; println!("{}",lifecycle(&root,&scope,id,a,"local_cli","owner",false,Some(&v))?); Ok(()) },
        [a,id,file,flag] if a=="reconfigure" && flag=="--apply" => { let v=load_json(Path::new(file))?; println!("{}",lifecycle(&root,&scope,id,a,"local_cli","owner",true,Some(&v))?); Ok(()) },
        [a,id] if a=="config-history" => {println!("{}",lifecycle(&root,&scope,id,"history","local_cli","owner",false,None)?);Ok(())},
        [a] if a == "hub" => {
            let hub = super::overview::collect(&root, &scope).connector_hub();
            println!("AISeeU Connector Hub — local saved state, no network");
            for item in hub["connectors"].as_array().into_iter().flatten() {
                println!("{} — {} — credentials: {} — {}", field(item,"id")?,field(item,"state")?,field(item,"credential")?,field(item,"next")?);
            }
            println!("Create a custom connector: {}", field(&hub, "custom")?);
            Ok(())
        }
        [a,flag] if a == "hub" && flag == "--json" => {
            println!("{}", super::overview::collect(&root, &scope).connector_hub());
            Ok(())
        }
        [a] if a == "status" => {
            for source in SOURCES {
                println!("{source}: {}",if config(&root,&scope,source).is_ok() {"configured (not proof of live connection)"} else {"not configured or invalid"});
            }
            for id in super::connector_builder::ids(&root)?{println!("{id}: installed builder connector (check with connector test)");}
            Ok(())
        }
        [a,source] if a == "add" => add(&root,&scope,source),
        [a,source] if a=="test" && aiseeu_report::connector_contract::valid_id(source)=>{super::connector_builder::preflight(&root,&scope,source)?;println!("Local registration and credential presence checked; no network.");Ok(())},
        [a,source] if a == "test" => {
            let _guard=sync_guard(&root,&scope,source)?;
            config(&root,&scope,source)?;
            headers(source)?;
            println!("Configuration and local credential presence verified. Network not contacted; sync validates provider access.");
            Ok(())
        }
        [a,source] if a == "sync" && source != "--yes" => sync(&root,&scope,source,1),
        [a,source,flag,_] if a == "sync" && flag == "--hours" && source == "replicate" => Err("Replicate uses approved prediction IDs; run aiseeu sync replicate".into()),
        [a,source,flag,_] if a == "sync" && flag == "--hours" && matches!(source.as_str(),"openai"|"anthropic") => Err(format!("{source} uses configured closed UTC days; run aiseeu sync {source}")),
        [a,source,flag,_] if a=="sync"&&flag=="--hours"&&aiseeu_report::connector_contract::valid_id(source)=>Err("Builder connector uses installed manifest hours".into()),
        [a,source,flag,hours] if a == "sync" && flag == "--hours" => sync(&root,&scope,source,hours.parse().map_err(|_|"invalid hours")?),
        [a,source] if a == "report" => report(&root,&scope,source),
        [a] if a == "sync" => sync_all(&root, &scope, false),
        [a, flag] if a == "sync" && flag == "--yes" => sync_all(&root, &scope, true),
        _ => Err("use connector list|status|add SOURCE|test SOURCE|sync SOURCE [--hours N]|report SOURCE|lifecycle ID|enable ID [--apply]|disable ID [--apply]|reconfigure ID FILE [--apply]|config-history ID".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope {
            project: "northstar".into(),
            revision: "a".repeat(40),
        }
    }

    #[test]
    fn datadog_projection_and_pagination() {
        let s = scope();
        let cfg = json!({"environment":"staging"});
        let start = ms("2026-01-01T00:00:00Z").unwrap();
        let end = start + 3_600_000;
        let row = json!({"id":"private-id","attributes":{"start_timestamp":"2026-01-01T00:00:01Z","end_timestamp":"2026-01-01T00:00:02Z","attributes":{"aiseeu.project_id":s.project,"aiseeu.revision":s.revision,"aiseeu.operation_id":"op","aiseeu.attempt_id":"a1","aiseeu.callsite":"generate","aiseeu.outcome":"timeout","prompt":"private-text"}}});
        let mut calls = 0;
        let result = dd_collect(&cfg, &s, start, end, |query| {
            calls += 1;
            assert!(
                query["filter"]["query"]
                    .as_str()
                    .unwrap()
                    .contains("northstar")
            );
            if calls == 1 {
                Ok(json!({"data":[row],"meta":{"page":{"after":"cursor"}}}))
            } else {
                assert_eq!(query["page"]["cursor"], "cursor");
                Ok(json!({"data":[],"meta":{}}))
            }
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert!(!result.to_string().contains("private"));
        assert_eq!(
            super::super::external_import::decode(&result, &s)
                .unwrap()
                .len(),
            1
        );
        let invalid = dd_collect(&cfg, &s, start, end, |_| {
            Ok(json!({"data":[],"meta":{"page":{"after":"repeat"}}}))
        });
        assert!(invalid.is_err());
        let mut foreign = row.clone();
        foreign["attributes"]["attributes"]["aiseeu.revision"] = json!("other");
        assert!(dd_row(&foreign, &s, start, end).is_err());
    }

    #[test]
    fn reject_google_cap_change_between_preflight_and_sync() {
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let path = std::env::temp_dir().join(format!(
            "aiseeu-google-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        let fixture = Fixture(path);
        let root = &fixture.0;
        let scope = scope();
        let original = json!({
            "schema":"aiseeu-connector-v1","source":"google","project":scope.project,
            "revision":scope.revision,"query_project":"example","cloud_project":"example",
            "view":"example.dataset.approved","location":"US","service":"service",
            "maximum_bytes_billed":1000
        });
        super::super::onboarding::write_new(
            &config_path(root, "google").unwrap(),
            &original.to_string(),
        )
        .unwrap();
        let approved = {
            let (_guard, cfg) = native_sync_config(root, &scope, "google", None).unwrap();
            cfg
        };
        let mut changed = original;
        changed["maximum_bytes_billed"] = json!(2000);
        lifecycle(
            root,
            &scope,
            "google",
            "reconfigure",
            "fixture",
            "owner",
            true,
            Some(&changed),
        )
        .unwrap();
        let check = native_sync_config(root, &scope, "google", Some(&approved));
        assert!(matches!(check, Err(message) if message.contains("changed")));
        let (_guard, accepted) =
            native_sync_config(root, &scope, "google", Some(&changed)).unwrap();
        assert_eq!(accepted["maximum_bytes_billed"], 2000);
        assert!(super::super::connector_lifecycle::lock(root).is_err());
    }

    #[test]
    fn google_query_is_parameterized_and_checked() {
        let cfg = json!({"view":"example.dataset.approved","cloud_project":"example","service":"service","location":"US","maximum_bytes_billed":100000000});
        let body = google_query(&cfg, 100, 200).unwrap();
        assert!(
            body["query"]
                .as_str()
                .unwrap()
                .contains("`example.dataset.approved`")
        );
        assert_eq!(body["maximumBytesBilled"], "100000000");
        assert_eq!(body["queryParameters"][2]["parameterValue"]["value"], "100");
        let cells: Vec<_> = [
            "aiseeu-bigquery-billing-v1",
            "example",
            "service",
            "USD",
            "sku",
            "100",
            "200",
            "300",
            "2000000",
            "-500000",
            "1",
        ]
        .into_iter()
        .map(|v| json!({"v":v}))
        .collect();
        let schema: Vec<_> = BQ_FIELDS
            .into_iter()
            .map(|name| json!({"name":name,"type":"STRING"}))
            .collect();
        let response = json!({"jobComplete":true,"totalRows":"1","schema":{"fields":schema},"rows":[{"f":cells}]});
        let rows = google_rows(&response, &cfg, 100, 200).unwrap();
        assert_eq!(rows[0]["credits_micros"], "-500000");
        let mut invalid = response.clone();
        invalid["pageToken"] = json!("next");
        assert!(google_rows(&invalid, &cfg, 100, 200).is_err());
        assert!(google_rows(&response, &cfg, 100, 201).is_err());
        assert!(!bq_view("example.dataset.view` UNION SELECT *"));
    }

    #[test]
    fn configuration_rejects_injected_fields() {
        let s = scope();
        let mut cfg = json!({"schema":"aiseeu-connector-v1","source":"datadog","project":s.project,"revision":s.revision,"region":"us","environment":"staging"});
        validate_config(&cfg, "datadog", &s).unwrap();
        cfg["secret"] = json!("not allowed");
        assert!(validate_config(&cfg, "datadog", &s).is_err());
    }
}
