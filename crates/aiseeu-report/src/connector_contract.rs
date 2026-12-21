//! SPDX-License-Identifier: Apache-2.0
//! Pure versioned connector contract. No filesystem, secrets, execution or network.
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const MANIFEST: &str = "aiseeu.connector-manifest.v1";
pub const SNAPSHOT: &str = "aiseeu.connector-snapshot.v1";
pub const SNAPSHOT_V2: &str = "aiseeu.connector-snapshot.v2";
pub const MEDIA_METRICS: [&str; 4] = [
    "output_images",
    "output_video_ms",
    "output_audio_ms",
    "compute_ms",
];
pub const METRICS: [&str; 8] = [
    "provider",
    "model",
    "requests",
    "failures",
    "p95_ms",
    "input_tokens",
    "output_tokens",
    "estimated_usd_micros",
];

pub fn valid_id(id: &str) -> bool {
    id == "cloudflare"
        || id.strip_prefix("custom-").is_some_and(|s| {
            !s.is_empty()
                && id.len() <= 48
                && s.as_bytes()[0].is_ascii_lowercase()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

pub(crate) fn fields(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k)))
}
fn token_name(s: &str) -> bool {
    s.strip_prefix("AISEEU_CUSTOM_").is_some_and(|rest| {
        !rest.is_empty()
            && s.len() <= 96
            && rest.ends_with("_TOKEN")
            && rest
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    })
}
// No credentials, query strings, ports, fragments, literal IPs or ambiguous URL encoding.
// The explicitly approved DNS endpoint may resolve to an internal host; this is local CLI, not a sandbox.
fn endpoint(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let Some((host, path)) = rest.split_once('/') else {
        return false;
    };
    s.len() <= 512
        && host.contains('.')
        && host.bytes().any(|b| b.is_ascii_alphabetic())
        && host.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && part.as_bytes()[0].is_ascii_alphanumeric()
                && part.as_bytes()[part.len() - 1].is_ascii_alphanumeric()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && !path.is_empty()
        && path.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        })
}
pub fn template(id: &str, driver: &str) -> Result<Value, &'static str> {
    if !valid_id(id) {
        return Err("invalid connector ID; use custom-<name> or cloudflare");
    }
    match (id, driver) {
        ("cloudflare", "cloudflare-analytics") => Ok(
            json!({"schema":MANIFEST,"id":id,"driver":driver,"account_id":"00000000000000000000000000000000","gateway":"replace-me","hours":1}),
        ),
        (id, "https-json-map") if id.starts_with("custom-") => Ok(crate::universal::template(id)),
        (id, "https-json") if id.starts_with("custom-") => Ok(
            json!({"schema":MANIFEST,"id":id,"driver":driver,"endpoint":"https://example.invalid/metrics","credential_env":null,"hours":1}),
        ),
        _ => Err("driver and connector ID mismatch"),
    }
}
pub fn validate_manifest(v: &Value) -> Result<(), &'static str> {
    let id = v["id"]
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or("invalid connector ID")?;
    if v["schema"] != MANIFEST {
        return Err("schema: unsupported manifest version");
    }
    if v["hours"].as_u64().is_none_or(|n| !(1..=24).contains(&n)) {
        return Err("hours: expected an integer in 1..24");
    }
    match v["driver"].as_str() {
        Some("cloudflare-analytics") if id == "cloudflare" => {
            if !fields(
                v,
                &["schema", "id", "driver", "account_id", "gateway", "hours"],
            ) || v["account_id"].as_str().is_none_or(|s| {
                s.len() != 32
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            }) || v["gateway"].as_str().is_none_or(|s| {
                s.is_empty()
                    || s.len() > 64
                    || s.split('-').any(|p| {
                        p.is_empty()
                            || !p
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                    })
            }) {
                return Err("invalid Cloudflare account or gateway");
            }
        }
        Some("https-json-map") if id.starts_with("custom-") => {
            if !fields(
                v,
                &[
                    "schema",
                    "id",
                    "driver",
                    "endpoint",
                    "credential_env",
                    "hours",
                    "mapping",
                    "query",
                    "pagination",
                ],
            ) {
                return Err("manifest: missing or unexpected https-json-map fields");
            }
            if v["endpoint"].as_str().is_none_or(|s| !endpoint(s)) {
                return Err("endpoint: HTTPS DNS host and path required");
            }
            if !v["credential_env"].is_null()
                && v["credential_env"].as_str().is_none_or(|s| !token_name(s))
            {
                return Err("credential_env: use AISEEU_CUSTOM_*_TOKEN or null; see schema");
            }
            crate::universal::validate_mapping(v)?;
        }
        Some("https-json") if id.starts_with("custom-") => {
            if !fields(
                v,
                &[
                    "schema",
                    "id",
                    "driver",
                    "endpoint",
                    "credential_env",
                    "hours",
                ],
            ) {
                return Err("manifest: missing or unexpected https-json fields");
            }
            if v["endpoint"].as_str().is_none_or(|s| !endpoint(s)) {
                return Err(
                    "endpoint: HTTPS DNS host and path required; no query, port or credentials",
                );
            }
            if !v["credential_env"].is_null()
                && v["credential_env"].as_str().is_none_or(|s| !token_name(s))
            {
                return Err("credential_env: use AISEEU_CUSTOM_*_TOKEN or null; see schema");
            }
        }
        _ => return Err("unsupported connector driver"),
    }
    Ok(())
}
pub(crate) fn label(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
    })
}
pub fn validate_snapshot(v: &Value, id: &str, scope: &Scope) -> Result<(), &'static str> {
    let media = v["schema"] == SNAPSHOT_V2 && id.starts_with("custom-");
    if !fields(
        v,
        &[
            "schema",
            "connector",
            "project",
            "revision",
            "start_ms",
            "end_ms",
            "sampling",
            "rows",
        ],
    ) || (v["schema"] != SNAPSHOT && !media)
        || v["connector"] != id
        || !valid_id(id)
        || v["project"] != scope.project
        || v["revision"] != scope.revision
    {
        return Err("snapshot schema or scope mismatch");
    }
    let start = v["start_ms"].as_u64().ok_or("invalid start")?;
    let end = v["end_ms"].as_u64().ok_or("invalid end")?;
    if start == 0
        || end <= start
        || end - start > 86_400_000
        || end > 253_402_300_799_000
        || !matches!(
            v["sampling"].as_str(),
            Some("sampled" | "source_declared_complete" | "unknown")
        )
    {
        return Err("invalid window or sampling");
    }
    if id == "cloudflare" && v["sampling"] != "sampled" {
        return Err("Cloudflare sampling must be declared");
    }
    let rows = v["rows"]
        .as_array()
        .filter(|a| a.len() < 1000)
        .ok_or("invalid or truncated row count")?;
    let mut keys = METRICS.to_vec();
    if media {
        keys.extend(MEDIA_METRICS);
    }
    let mut groups = BTreeSet::new();
    for r in rows {
        if !fields(r, &keys)
            || !label(&r["provider"])
            || !label(&r["model"])
            || !groups.insert((r["provider"].as_str(), r["model"].as_str()))
        {
            return Err("invalid or duplicate model group");
        }
        for k in &METRICS[2..7] {
            if !r[*k].is_null() && r[*k].as_u64().is_none_or(|n| n > i64::MAX as u64) {
                return Err("invalid metric counter");
            }
        }
        if media {
            for k in MEDIA_METRICS {
                if !r[k].is_null() && r[k].as_u64().is_none_or(|n| n > i64::MAX as u64) {
                    return Err("invalid media metric");
                }
            }
        }
        if let (Some(f), Some(n)) = (r["failures"].as_u64(), r["requests"].as_u64())
            && f > n
        {
            return Err("failures exceed requests");
        }
        if !r["estimated_usd_micros"].is_null() {
            let s = r["estimated_usd_micros"]
                .as_str()
                .ok_or("invalid estimated cost")?;
            let n = s.parse::<u64>().map_err(|_| "invalid estimated cost")?;
            if n > i64::MAX as u64 || s != n.to_string() {
                return Err("invalid estimated cost");
            }
        }
        if id == "cloudflare"
            && ["failures", "p95_ms", "input_tokens", "output_tokens"]
                .iter()
                .any(|k| !r[*k].is_null())
        {
            return Err("Cloudflare reference supports sampled requests and estimated cost only");
        }
    }
    Ok(())
}
pub fn schema_info() -> Value {
    json!({"manifest_version":MANIFEST,"snapshot_version":SNAPSHOT,"drivers":["https-json","cloudflare-analytics","https-json-map"],"mapped_snapshot_version":SNAPSHOT_V2,"media_metrics":MEDIA_METRICS,"universal":crate::universal::schema_info(),"metric_fields":METRICS,
        "credential_env":{"nullable":true,"pattern":"^AISEEU_CUSTOM_[A-Z0-9_]*_TOKEN$","max_length":96,"description":"Environment variable name only; never the credential value."},
        "snapshot_fields":["schema","connector","project","revision","start_ms","end_ms","sampling","rows"],
        "units":{"p95_ms":"milliseconds","estimated_usd_micros":"nonnegative integer USD millionths encoded as string; null unknown","requests":"count; source-declared or sampled"},
        "example_snapshot":{"schema":SNAPSHOT,"connector":"custom-example","project":"YOUR_PROJECT","revision":"YOUR_COMMIT","start_ms":3600000,"end_ms":7200000,"sampling":"unknown","rows":[{"provider":"example","model":"example","requests":42,"failures":null,"p95_ms":null,"input_tokens":null,"output_tokens":null,"estimated_usd_micros":null}]},"limits":{"rows":999,"hours":24},"rules":["Use custom-<name> for custom connectors. All fields required; unavailable metrics null. No prompt/response fields, arbitrary code or secrets.","https-json must return the canonical snapshot; https-json-map projects scoped event records locally.","MCP only generates and validates data in memory; user reviews manifest and explicitly installs via CLI. No network or file changes by MCP."]})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unsafe_manifest() {
        let mut v = template("custom-fixture", "https-json").unwrap();
        validate_manifest(&v).unwrap();
        v["endpoint"] = json!("https://example.invalid@evil.invalid/path");
        assert!(validate_manifest(&v).unwrap_err().starts_with("endpoint:"));
        v["endpoint"] = json!("https://example.invalid/metrics");
        v["credential_env"] = json!("OPENAI_ADMIN_KEY");
        assert!(
            validate_manifest(&v)
                .unwrap_err()
                .starts_with("credential_env:")
        );
        v["credential_env"] = json!("AISEEU_CUSTOM_REPLICATE_TOKEN");
        validate_manifest(&v).unwrap();
        v["hours"] = json!(25);
        assert!(validate_manifest(&v).unwrap_err().starts_with("hours:"));
        assert!(template("../bad", "https-json").is_err());
        assert!(template("openai", "https-json").is_err());
    }
}
