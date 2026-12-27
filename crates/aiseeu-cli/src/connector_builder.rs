//! SPDX-License-Identifier: Apache-2.0
//! Host-side registry and explicitly authorized read-only collection.
use super::connector::{field, iso, latest_window_snapshot, load_json, request, token};
use super::native_billing::{get_json, money, now_ms};
use aiseeu_domain::Scope;
use aiseeu_report::{
    connector_contract as contract,
    overview::{Section, Source},
    universal,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn file(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !contract::valid_id(id) {
        return Err("invalid builder connector ID".into());
    }
    Ok(root.join(format!("builder-{id}.json")))
}
fn digest(v: &Value) -> String {
    format!("{:x}", Sha256::digest(v.to_string()))
}
pub(super) fn original_installed(root: &Path, scope: &Scope, id: &str) -> Result<Value, String> {
    let v = load_json(&file(root, id)?)?;
    if v.as_object().is_none_or(|o| o.len() != 5)
        || v["schema"] != "aiseeu.connector-registration.v1"
        || v["project"] != scope.project
        || v["revision"] != scope.revision
        || v["manifest"]["id"] != id
        || v["digest"] != digest(&v["manifest"])
    {
        return Err("connector registration scope/digest mismatch".into());
    }
    contract::validate_manifest(&v["manifest"])?;
    Ok(v["manifest"].clone())
}
pub(super) fn installed(root: &Path, scope: &Scope, id: &str) -> Result<Value, String> {
    let original = original_installed(root, scope, id)?;
    let effective = super::connector_lifecycle::effective(root, scope, id, &original)?;
    super::connector::lifecycle_validate(scope, id, &effective)?;
    Ok(effective)
}
pub(super) fn ids(root: &Path) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for (i, e) in std::fs::read_dir(root)
        .map_err(|_| "workspace unavailable")?
        .enumerate()
    {
        if i >= 10000 {
            return Err("workspace entry limit".into());
        }
        let e = e.map_err(|_| "workspace entry unavailable")?;
        if let Some(id) = e
            .file_name()
            .to_str()
            .and_then(|s| s.strip_prefix("builder-"))
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|s| contract::valid_id(s))
        {
            ids.push(id.into());
            if ids.len() > 32 {
                return Err("builder connector limit (32)".into());
            }
        }
    }
    ids.sort();
    Ok(ids)
}
pub(super) fn install(
    root: &Path,
    scope: &Scope,
    manifest: &Value,
    apply: bool,
) -> Result<(), String> {
    contract::validate_manifest(manifest)?;
    let id = field(manifest, "id")?;
    if manifest["endpoint"]
        .as_str()
        .is_some_and(|s| s.starts_with("https://example.invalid/"))
        || manifest["account_id"] == "00000000000000000000000000000000"
        || manifest["gateway"] == "replace-me"
    {
        return Err("replace template placeholder before installation".into());
    }
    println!(
        "Review read-only connector manifest: {}",
        serde_json::to_string_pretty(manifest).map_err(|_| "manifest render failed")?
    );
    if !apply {
        println!(
            "Dry run only. Re-run connector install FILE --apply after reviewing endpoint and credentials."
        );
        return Ok(());
    }
    if ids(root)?.len() >= 32 {
        return Err("builder connector limit (32)".into());
    }
    let v = json!({"schema":"aiseeu.connector-registration.v1","project":scope.project,"revision":scope.revision,"digest":digest(manifest),"manifest":manifest});
    super::onboarding::write_new(&file(root, id)?, &v.to_string())?;
    if super::examples::is_offline(root) {
        println!("Installed synthetic {id}; provider sync is disabled.");
    } else {
        println!("Installed {id}; run aiseeu sync {id}. No network contacted.");
    }
    Ok(())
}
fn auth(manifest: &Value) -> Result<Vec<(&'static str, String)>, String> {
    let name = if manifest["driver"] == "cloudflare-analytics" {
        Some("CLOUDFLARE_API_TOKEN")
    } else {
        manifest["credential_env"].as_str()
    };
    match name {
        Some(n) => Ok(vec![("Authorization", format!("Bearer {}", token(n)?))]),
        None => Ok(vec![]),
    }
}
pub(super) fn connect(root: &Path, scope: &Scope, id: &str) -> Result<(), String> {
    if std::fs::symlink_metadata(file(root, id)?).is_ok() {
        let m = installed(root, scope, id)?;
        println!("Connector {id} already installed; no network contacted.");
        if let Err(e) = auth(&m) {
            println!("Next: {e}");
        }
        return Ok(());
    }
    if id != "cloudflare" {
        return Err(
            "generate and review manifest, then run aiseeu connector install FILE --apply".into(),
        );
    }
    let m = json!({"schema":contract::MANIFEST,"id":id,"driver":"cloudflare-analytics","account_id":super::connector::prompt("Cloudflare account ID","")?,"gateway":super::connector::prompt("Authorized AI Gateway ID","")?,"hours":super::connector::prompt("Previous complete UTC hours (1–24)","1")?.parse::<u64>().map_err(|_|"invalid hours")?});
    contract::validate_manifest(&m)?;
    println!("Review Cloudflare read-only scope: {m}");
    if super::connector::prompt("Approve and install? Type yes", "no")? != "yes" {
        return Err("cancelled; no connector installed".into());
    }
    install(root, scope, &m, true)
}

const CF_QUERY: &str = "query ($accountTag: string!, $gateway: string!, $start: Time!, $end: Time!) { viewer { accounts(filter: { accountTag: $accountTag }) { requests: aiGatewayRequestsAdaptiveGroups(limit: 1000, filter: { gateway: $gateway, datetime_geq: $start, datetime_lt: $end }, orderBy: [sum_cost_DESC]) { count sum { cost } dimensions { provider model gateway } } } } }";
fn cf_query(m: &Value, start: u64, end: u64) -> Result<Value, String> {
    Ok(
        json!({"query":CF_QUERY,"variables":{"accountTag":field(m,"account_id")?,"gateway":field(m,"gateway")?,"start":iso(start)?,"end":iso(end)?}}),
    )
}
fn cf_project(
    raw: &Value,
    m: &Value,
    scope: &Scope,
    start: u64,
    end: u64,
) -> Result<Value, String> {
    if !raw["errors"].is_null() && raw["errors"].as_array().is_none_or(|a| !a.is_empty()) {
        return Err("Cloudflare GraphQL partial errors".into());
    }
    let accounts = raw["data"]["viewer"]["accounts"]
        .as_array()
        .filter(|a| a.len() == 1)
        .ok_or("Cloudflare account result mismatch")?;
    let data = accounts[0]["requests"]
        .as_array()
        .filter(|a| a.len() < 1000)
        .ok_or("Cloudflare result missing or truncated; use shorter window")?;
    let mut rows = Vec::new();
    for r in data {
        let d = &r["dimensions"];
        if d["gateway"] != m["gateway"] {
            return Err("foreign Cloudflare gateway".into());
        }
        let count = r["count"]
            .as_u64()
            .ok_or("invalid Cloudflare sampled count")?;
        let cost = match r["sum"].get("cost") {
            Some(Value::Null) => None,
            Some(v) => {
                let n = super::openai_native::micros(super::openai_native::fixed(v)?)?;
                if n < 0 {
                    return Err("negative Cloudflare estimate".into());
                }
                Some(n.to_string())
            }
            None => return Err("missing Cloudflare cost field".into()),
        };
        let provider = d["provider"].as_str().unwrap_or("unknown");
        let model = d["model"].as_str().unwrap_or("unknown");
        rows.push(json!({"provider":provider,"model":model,"requests":count,"failures":null,"p95_ms":null,"input_tokens":null,"output_tokens":null,"estimated_usd_micros":cost}));
    }
    let snapshot = json!({"schema":contract::SNAPSHOT,"connector":"cloudflare","project":scope.project,"revision":scope.revision,"start_ms":start,"end_ms":end,"sampling":"sampled","rows":rows});
    contract::validate_snapshot(&snapshot, "cloudflare", scope)?;
    Ok(snapshot)
}
fn check_snapshot(m: &Value, v: &Value, scope: &Scope) -> Result<(), String> {
    let expected = if m["driver"] == "https-json-map" {
        contract::SNAPSHOT_V2
    } else {
        contract::SNAPSHOT
    };
    if v["schema"] != expected {
        return Err("snapshot version differs from installed driver".into());
    }
    contract::validate_snapshot(v, field(m, "id")?, scope)?;
    if v["end_ms"].as_u64().unwrap() - v["start_ms"].as_u64().unwrap()
        != m["hours"].as_u64().unwrap() * 3_600_000
        || v["end_ms"].as_u64().unwrap() > now_ms()?
    {
        return Err("snapshot interval differs from approved window or is future".into());
    }
    Ok(())
}
pub(super) fn persist(root: &Path, scope: &Scope, m: &Value, v: &Value) -> Result<(), String> {
    persist_origin(root, scope, m, v, "provider_get")
}

fn persist_origin(
    root: &Path,
    scope: &Scope,
    m: &Value,
    v: &Value,
    origin: &str,
) -> Result<(), String> {
    check_snapshot(m, v, scope)?;
    let id = field(m, "id")?;
    let now = now_ms()?;
    let end = v["end_ms"].as_u64().unwrap();
    let mut wrapper = json!({"schema":"aiseeu.connector-saved.v1","project":scope.project,"revision":scope.revision,"manifest_digest":digest(m),"snapshot":v});
    if m["driver"] == "https-json-map" {
        wrapper["schema"] = json!("aiseeu.connector-saved.v2");
        wrapper["origin"] = json!(origin);
    }
    super::onboarding::write_new(
        &root.join(format!("builder-snapshot-{id}-{end:020}-{now:020}.json")),
        &wrapper.to_string(),
    )?;
    println!("Saved {id} evidence. Run aiseeu analyze or aiseeu dashboard; restart MCP.");
    Ok(())
}
pub(super) fn preflight(root: &Path, scope: &Scope, id: &str) -> Result<(), String> {
    let _guard = super::connector::sync_guard(root, scope, id)?;
    auth(&installed(root, scope, id)?)?;
    Ok(())
}
fn mapped_sync(
    m: &Value,
    scope: &Scope,
    auth: &[(&str, String)],
    start: u64,
    end: u64,
) -> Result<Value, String> {
    collect_mapped(m, scope, start, end, |url, query, limit| {
        get_json(url, query, auth, limit)
    })
}

fn collect_mapped(
    m: &Value,
    scope: &Scope,
    start: u64,
    end: u64,
    mut get: impl FnMut(&str, &[(&str, String)], u64) -> Result<(Value, u64), String>,
) -> Result<Value, String> {
    contract::validate_manifest(m)?;
    let q = &m["query"];
    let mut query = vec![
        (
            field(q, "scope")?,
            field(&m["mapping"], "scope_value")?.into(),
        ),
        (field(q, "start_ms")?, start.to_string()),
        (field(q, "end_ms")?, end.to_string()),
    ];
    let mut pages = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut remaining = universal::MAX_BYTES;
    for _ in 0..universal::page_limit(m) {
        let (page, bytes) = get(field(m, "endpoint")?, &query, remaining)?;
        remaining = remaining.checked_sub(bytes).ok_or("response byte limit")?;
        let cursor = universal::next_cursor(m, &page)?.map(str::to_owned);
        pages.push(page);
        let Some(cursor) = cursor else {
            return universal::project(
                m,
                &json!({"start_ms":start,"end_ms":end,"pages":pages}),
                scope,
            )
            .map_err(str::to_owned);
        };
        if !seen.insert(cursor.clone()) || remaining == 0 {
            return Err("repeated cursor or response byte limit".into());
        }
        query.truncate(3);
        query.push((field(&m["pagination"], "parameter")?, cursor));
    }
    Err("page limit reached before terminal cursor; no snapshot saved".into())
}

pub(super) fn sync(root: &Path, scope: &Scope, id: &str) -> Result<(), String> {
    let _guard = super::connector::sync_guard(root, scope, id)?;
    let m = installed(root, scope, id)?;
    let auth = auth(&m)?;
    let end = now_ms()? / 3_600_000 * 3_600_000;
    let start = end
        .checked_sub(m["hours"].as_u64().unwrap() * 3_600_000)
        .ok_or("invalid window")?;
    let v = if id == "cloudflare" {
        let raw = request(
            "api.cloudflare.com",
            "/client/v4/graphql",
            &auth,
            &cf_query(&m, start, end)?,
        )?;
        cf_project(&raw, &m, scope, start, end)?
    } else if m["driver"] == "https-json-map" {
        mapped_sync(&m, scope, &auth, start, end)?
    } else {
        let query = [
            ("connector", id.into()),
            ("project", scope.project.clone()),
            ("revision", scope.revision.clone()),
            ("start_ms", start.to_string()),
            ("end_ms", end.to_string()),
        ];
        let (v, _) = get_json(field(&m, "endpoint")?, &query, &auth, 8 * 1024 * 1024)?;
        if v["start_ms"] != start || v["end_ms"] != end {
            return Err("returned snapshot window mismatch".into());
        }
        v
    };
    persist(root, scope, &m, &v)
}
fn checked_saved(path: &Path, scope: &Scope, m: &Value) -> Result<Value, String> {
    let saved = load_json(path)?;
    let mapped = m["driver"] == "https-json-map";
    let expected_schema = if mapped {
        "aiseeu.connector-saved.v2"
    } else {
        "aiseeu.connector-saved.v1"
    };
    if saved
        .as_object()
        .is_none_or(|o| o.len() != if mapped { 6 } else { 5 })
        || saved["schema"] != expected_schema
        || (mapped
            && !matches!(
                saved["origin"].as_str(),
                Some("provider_get" | "owner_sample")
            ))
        || saved["project"] != scope.project
        || saved["revision"] != scope.revision
        || saved["manifest_digest"] != digest(m)
    {
        return Err("snapshot registration mismatch".into());
    }
    check_snapshot(m, &saved["snapshot"], scope)?;
    Ok(saved)
}

pub(super) fn history(root: &Path, scope: &Scope, id: &str) -> Result<Value, String> {
    let original = original_installed(root, scope, id)?;
    let configurations =
        super::connector_lifecycle::configured_history(root, scope, id, &original)?;
    let prefix = format!("builder-snapshot-{id}-");
    let mut paths = Vec::new();
    for (index, entry) in std::fs::read_dir(root)
        .map_err(|_| "workspace unavailable")?
        .enumerate()
    {
        if index >= 10000 {
            return Err("workspace entry limit".into());
        }
        let entry = entry.map_err(|_| "workspace entry unavailable")?;
        let name = entry.file_name();
        let Some((end, saved)) = name
            .to_str()
            .and_then(|n| n.strip_prefix(&prefix))
            .and_then(|n| n.strip_suffix(".json"))
            .and_then(|n| n.split_once('-'))
        else {
            continue;
        };
        if end.len() == 20
            && saved.len() == 20
            && end.bytes().all(|b| b.is_ascii_digit())
            && saved.bytes().all(|b| b.is_ascii_digit())
        {
            paths.push(entry.path());
        }
    }
    paths.sort_unstable();
    paths.reverse();
    let total = paths.len();
    let mut entries = Vec::new();
    let mut rejected = 0;
    for path in paths.iter().take(50) {
        match configurations
            .iter()
            .find_map(|m| checked_saved(path, scope, m).ok())
            .ok_or("snapshot configuration unavailable")
        {
            Ok(saved) => {
                let v = &saved["snapshot"];
                entries.push(json!({
                    "manifest_digest":saved["manifest_digest"],"start_ms":v["start_ms"],"end_ms":v["end_ms"],
                    "origin":saved["origin"].as_str().unwrap_or("legacy_unspecified"),
                    "sampling":v["sampling"],"model_groups":v["rows"].as_array().map(Vec::len)
                }));
            }
            Err(_) => rejected += 1,
        }
    }
    Ok(json!({
        "schema":"aiseeu.connector-history.v1","source":id,"project":scope.project,
        "revision":scope.revision,"entries":entries,"rejected":rejected,"matching_files":total,
        "truncated":total>50,
        "note":"Latest 50 matching snapshots, validated against the saved configuration manifest and project revision. Overlapping windows are not summed."
    }))
}

fn section(root: &Path, scope: &Scope, id: &str) -> Result<Section, String> {
    let original = original_installed(root, scope, id)?;
    let configurations =
        super::connector_lifecycle::configured_history(root, scope, id, &original)?;
    let path = latest_window_snapshot(root, &format!("builder-snapshot-{id}-"))?;
    let (configuration_revision, saved) = configurations
        .iter()
        .enumerate()
        .find_map(|(i, m)| {
            checked_saved(&path, scope, m)
                .ok()
                .map(|saved| (i + 1, saved))
        })
        .ok_or("snapshot configuration unavailable")?;
    let v = &saved["snapshot"];
    let rows = v["rows"].as_array().ok_or("invalid rows")?;
    let mut headers = vec!["Provider", "Model", "Model requests", "Estimated cost"];
    let more = [
        ("failures", "Failures"),
        ("p95_ms", "p95 latency"),
        ("input_tokens", "Input tokens"),
        ("output_tokens", "Output tokens"),
        ("output_images", "Output images"),
        ("output_video_ms", "Output video (ms)"),
        ("output_audio_ms", "Output audio (ms)"),
        ("compute_ms", "Compute time (ms)"),
    ]
    .into_iter()
    .filter(|(k, _)| rows.iter().any(|r| !r[*k].is_null()))
    .collect::<Vec<_>>();
    headers.extend(more.iter().map(|(_, h)| *h));
    let display = |v: &Value| {
        v.as_u64()
            .map_or_else(|| "unknown".into(), |n| n.to_string())
    };
    let table = rows
        .iter()
        .map(|r| {
            let cost = r["estimated_usd_micros"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .map_or_else(|| "unknown".into(), |n| format!("USD {}", money(n)));
            let mut row = vec![
                r["provider"].as_str().unwrap().into(),
                r["model"].as_str().unwrap().into(),
                display(&r["requests"]),
                cost,
            ];
            for (k, _) in &more {
                let raw = display(&r[*k]);
                row.push(if *k == "p95_ms" && raw != "unknown" {
                    format!("{raw} ms")
                } else {
                    raw
                });
            }
            row
        })
        .collect();
    let provenance = if super::examples::is_offline(root) {
        "Synthetic fixture only; no provider contacted. "
    } else if saved["origin"] == "owner_sample" {
        "Owner-supplied sample; provider response not verified. "
    } else if saved["origin"] == "provider_get" {
        "Read-only provider GET; remote scope owner-approved. "
    } else {
        ""
    };
    Ok(Section {
        title: format!("{id} — connector evidence"),
        detail: format!(
            "{provenance}Saved configuration revision {configuration_revision}; manifest digest {}. Window {} to {} (exclusive); sampling: {}. External observed aggregates; estimated USD only, not invoice. Missing mapped metrics remain unknown. Empty or unknown is not proof of zero or health. No source revision attribution.",
            field(&saved, "manifest_digest")?,
            iso(v["start_ms"].as_u64().unwrap())?,
            iso(v["end_ms"].as_u64().unwrap())?,
            field(v, "sampling")?
        ),
        headers,
        rows: table,
    })
}
pub(super) fn sections(root: &Path, scope: &Scope) -> Vec<Source> {
    let mut ids = match ids(root) {
        Ok(v) => v,
        Err(_) => {
            return vec![Source::new(
                "connector-registry",
                "Connector Builder",
                Some(Err("registry invalid".into())),
                "Registry unavailable; review workspace.",
                "",
            )];
        }
    };
    if !ids.iter().any(|id| id == "cloudflare") {
        ids.push("cloudflare".into());
    }
    ids.into_iter().map(|id|Source::new(&id,&id,if std::fs::symlink_metadata(file(root,&id).unwrap()).is_ok(){Some(section(root,scope,&id))}else{None},"Installed; snapshot unavailable or rejected. Run aiseeu sync SOURCE.","Not configured. Run aiseeu connect cloudflare or install a reviewed custom manifest.")).collect()
}
pub(super) fn report(root: &Path, scope: &Scope, id: &str) -> Result<(), String> {
    let s = section(root, scope, id)?;
    println!("{}\n{}", s.title, s.detail);
    for row in s.rows {
        println!(
            "{}",
            s.headers
                .iter()
                .zip(row)
                .map(|(h, v)| format!("{h}: {v}"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
    }
    Ok(())
}
pub(super) fn dispatch(args: &[String]) -> Option<Result<(), String>> {
    match args {
        [a,id,driver] if a=="template"=>Some(contract::template(id,driver).map(|v|println!("{}",serde_json::to_string_pretty(&v).expect("JSON value"))).map_err(str::to_string)),
        [a] if a=="schema"=>{println!("{}",contract::schema_info());Some(Ok(()))},
        [a,path] if a=="validate"=>Some(load_json(Path::new(path)).and_then(|v|contract::validate_manifest(&v).map_err(str::to_string)).map(|_|println!("Manifest structurally valid; review endpoint and scope before installation."))),
        [a,path,flags @ ..] if a=="install"=>Some((||{
            if !flags.is_empty()&&flags!=["--apply"]{return Err("use connector install FILE [--apply]".into());}
            let (root,scope)=super::onboarding::connector_workspace()?;
            install(&root,&scope,&load_json(Path::new(path))?,!flags.is_empty())
        })()),
        [a,id] if a=="history"=>Some((||{
            let (root,scope)=super::onboarding::connector_workspace()?;
            println!("{}",history(&root,&scope,id)?);
            Ok(())
        })()),
        [a,manifest,sample] if a=="preview"=>Some((||{
            let (_,scope)=super::onboarding::connector_workspace()?;
            let v=universal::project(&load_json(Path::new(manifest))?,&load_json(Path::new(sample))?,&scope)?;
            println!("{}",serde_json::to_string_pretty(&v).map_err(|_|"projection render failed")?);
            Ok(())
        })()),
        [a,id,path,flag] if a=="ingest-sample"&&flag=="--apply"=>Some((||{
            let (root,scope)=super::onboarding::connector_workspace()?;
            let _guard=super::connector::sync_guard(&root,&scope,id)?;
            let m=installed(&root,&scope,id)?;
            let v=universal::project(&m,&load_json(Path::new(path))?,&scope)?;
            persist_origin(&root,&scope,&m,&v,"owner_sample")
        })()),
        [a,id,path,flag] if a=="ingest"&&flag=="--apply"=>Some((||{
            let (root,scope)=super::onboarding::connector_workspace()?;
            let _guard=super::connector::sync_guard(&root,&scope,id)?;
            let m=installed(&root,&scope,id)?;
            if m["driver"]=="https-json-map"{return Err("use connector ingest-sample for mapped sources".into());}
            persist(&root,&scope,&m,&load_json(Path::new(path))?)
        })()),
        _=>None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapped_transport_uses_only_approved_endpoint_and_cursor() {
        let mut m = universal::template("custom-fixture");
        m["pagination"] = json!({"cursor":"/next","parameter":"cursor","max_pages":2});
        let scope = Scope {
            project: "pilot".into(),
            revision: "a".repeat(40),
        };
        let mut calls = 0;
        let result = collect_mapped(&m, &scope, 3_600_000, 7_200_000, |url, query, limit| {
            assert_eq!(url, "https://example.invalid/events");
            assert_eq!(query[0], ("project", "your-project".to_owned()));
            assert_eq!(query[1], ("from_ms", "3600000".to_owned()));
            assert_eq!(query[2], ("to_ms", "7200000".to_owned()));
            calls += 1;
            if calls == 1 {
                assert_eq!(limit, universal::MAX_BYTES);
                assert_eq!(query.len(), 3);
                Ok((json!({"data":[],"next":"opaque-cursor"}), 64))
            } else {
                assert_eq!(limit, universal::MAX_BYTES - 64);
                assert_eq!(query[3], ("cursor", "opaque-cursor".to_owned()));
                Ok((json!({"data":[],"next":null}), 64))
            }
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(result["rows"], json!([]));
        let rejected = collect_mapped(&m, &scope, 3_600_000, 7_200_000, |_, _, _| {
            Ok((json!({"data":[],"next":"repeat"}), 64))
        });
        assert!(rejected.is_err());
    }

    #[test]
    fn cloudflare_projection_does_not_infer_other_metrics() {
        let mut m = contract::template("cloudflare", "cloudflare-analytics").unwrap();
        m["gateway"] = json!("fixture");
        let scope = Scope {
            project: "pilot".into(),
            revision: "a".repeat(40),
        };
        let body = cf_query(&m, 3_600_000, 7_200_000).unwrap();
        assert_eq!(body["variables"]["gateway"], "fixture");
        assert!(body["query"].as_str().unwrap().starts_with("query "));
        let page = json!({"data":{"viewer":{"accounts":[{"requests":[{"count":12,"sum":{"cost":0.25},"dimensions":{"provider":"openai","model":"fixture","gateway":"fixture"},"private":"discard"}]}]}},"errors":null});
        let v = cf_project(&page, &m, &scope, 3_600_000, 7_200_000).unwrap();
        assert_eq!(v["rows"][0]["estimated_usd_micros"], "250000");
        assert_eq!(v["sampling"], "sampled");
        assert!(v["rows"][0]["p95_ms"].is_null());
        assert!(!v.to_string().contains("discard"));
        let mut wrong = page.clone();
        wrong["data"]["viewer"]["accounts"][0]["requests"][0]["dimensions"]["gateway"] =
            json!("other");
        assert!(cf_project(&wrong, &m, &scope, 3_600_000, 7_200_000).is_err());
        let mut wrong = page;
        wrong["errors"] = json!([{"message":"partial"}]);
        assert!(cf_project(&wrong, &m, &scope, 3_600_000, 7_200_000).is_err());
    }
}
