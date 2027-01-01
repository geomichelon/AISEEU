//! SPDX-License-Identifier: Apache-2.0
//! Exact identity evidence, not callsite attribution or live model availability.

use aiseeu_domain::Scope;
use aiseeu_report::overview::Overview;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};

const MAX_CATALOG_BYTES: u64 = 256 * 1024;
const MAX_CATALOG_MODELS: usize = 4096;

struct Catalog {
    captured_at: String,
    models: BTreeSet<(String, String)>,
}

fn parse_catalog(value: &Value, scope: &Scope) -> Result<Catalog, String> {
    let invalid = || "invalid or out-of-scope provider model catalog".to_owned();
    if value.as_object().map(|o| o.len()) != Some(5)
        || value["schema"] != "aiseeu.provider-model-catalog.v1"
        || value["project"].as_str() != Some(scope.project.as_str())
        || value["revision"].as_str() != Some(scope.revision.as_str())
    {
        return Err(invalid());
    }
    let captured_at = value["captured_at"].as_str().ok_or_else(invalid)?;
    time::OffsetDateTime::parse(captured_at, &time::format_description::well_known::Rfc3339)
        .map_err(|_| invalid())?;
    let entries = value["models"].as_array().ok_or_else(invalid)?;
    if entries.len() > MAX_CATALOG_MODELS {
        return Err(invalid());
    }
    let mut models = BTreeSet::new();
    for entry in entries {
        let provider = entry["provider"].as_str().ok_or_else(invalid)?;
        let model = entry["model"].as_str().ok_or_else(invalid)?;
        if entry.as_object().map(|o| o.len()) != Some(2)
            || !matches!(
                provider,
                "openai" | "anthropic" | "google" | "replicate" | "mistral" | "deepseek" | "cohere"
            )
            || model.is_empty()
            || model.len() > 128
            || !model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b':'))
            || !models.insert((provider.to_owned(), model.to_owned()))
        {
            return Err(invalid());
        }
    }
    Ok(Catalog {
        captured_at: captured_at.to_owned(),
        models,
    })
}

fn load_catalog(path: &Path, scope: &Scope) -> Result<Catalog, String> {
    super::onboarding::regular(path)?;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| "provider model catalog unavailable")?
        .take(MAX_CATALOG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "provider model catalog read failed")?;
    if bytes.len() as u64 > MAX_CATALOG_BYTES {
        return Err("provider model catalog too large".into());
    }
    let value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid provider model catalog JSON")?;
    parse_catalog(&value, scope)
}

type Bindings = BTreeMap<&'static str, (&'static str, &'static str)>;

fn parse_bindings(value: &Value, scope: &Scope) -> Result<Bindings, String> {
    use aiseeu_application::discovery::models::{env_binding, known};
    let invalid = || "invalid or out-of-scope reviewed model bindings".to_owned();
    if value.as_object().map(|o| o.len()) != Some(4)
        || value["schema"] != "aiseeu.model-bindings.v1"
        || value["project"].as_str() != Some(scope.project.as_str())
        || value["revision"].as_str() != Some(scope.revision.as_str())
    {
        return Err(invalid());
    }
    let entries = value["bindings"].as_array().ok_or_else(invalid)?;
    if entries.len() > 16 {
        return Err(invalid());
    }
    let mut bindings = BTreeMap::new();
    for entry in entries {
        let (variable, expected) = entry["variable"]
            .as_str()
            .and_then(env_binding)
            .ok_or_else(invalid)?;
        let (provider, model) = entry["model"]
            .as_str()
            .and_then(known)
            .ok_or_else(invalid)?;
        if entry.as_object().map(|o| o.len()) != Some(3)
            || entry["provider"].as_str() != Some(provider)
            || expected.is_some_and(|expected| expected != provider)
            || bindings.insert(variable, (provider, model)).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(bindings)
}

fn load_bindings(path: &Path, scope: &Scope) -> Result<Bindings, String> {
    const MAX_BYTES: u64 = 16 * 1024;
    super::onboarding::regular(path)?;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| "reviewed model bindings unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "reviewed model bindings read failed")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("reviewed model bindings too large".into());
    }
    let value = serde_json::from_slice(&bytes).map_err(|_| "invalid model bindings JSON")?;
    parse_bindings(&value, scope)
}

fn apply_bindings(discovery: &mut Value, bindings: Option<&Bindings>) -> Result<Value, String> {
    let dynamic = discovery["dynamic_references"]
        .as_array()
        .ok_or("dynamic model references missing")?;
    let mut reviewed = Vec::new();
    let mut unresolved = Vec::new();
    let mut used = BTreeSet::new();
    for reference in dynamic {
        let variable = reference["variable"]
            .as_str()
            .ok_or("dynamic model reference missing variable")?;
        if let Some(&(provider, model)) = bindings.and_then(|b| b.get(variable)) {
            let mut matched = reference.clone();
            matched["status"] = json!("reviewed_binding_reference");
            matched["provider_hint"] = json!(provider);
            matched["model"] = json!(model);
            reviewed.push(matched);
            used.insert(variable.to_owned());
        } else {
            unresolved.push(reference.clone());
        }
    }
    let metadata = json!({
        "kind": if bindings.is_some() {"user_supplied_unverified_mapping"} else {"not_supplied"},
        "mapped_reference_count": reviewed.len(),
        "mapped_variables": used.len(),
        "unused_mapping_count": bindings.map_or(0, |b| b.len() - used.len()),
        "unresolved_references": unresolved,
        "limitations": "Reviewed mappings are user assertions for this project revision, not effective environment values, deployment configuration, or proof of execution."
    });
    discovery["references"]
        .as_array_mut()
        .ok_or("model discovery references missing")?
        .extend(reviewed);
    Ok(metadata)
}

#[derive(Default)]
struct Evidence<'a> {
    references: Vec<&'a Value>,
    configuration_references: Vec<&'a Value>,
    sources: BTreeMap<&'a str, usize>,
}

// The legacy overview stores source-specific time bounds in its display
// detail. Project only two validated timestamps, never copy the detail itself.
fn source_window(id: &str, detail: &str) -> Option<Value> {
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};
    let (kind, range) = match id {
        "local" | "datadog" => (
            "observed_envelope",
            detail
                .split_once(" observed time envelope ")?
                .1
                .split_once(". Known estimate")?
                .0,
        ),
        "openai-usage" | "anthropic-usage" => (
            "closed_utc_end_exclusive",
            detail
                .strip_prefix("Closed UTC window ")?
                .split_once(" (exclusive)")?
                .0,
        ),
        _ => return None,
    };
    let (start, end) = range.split_once(" to ")?;
    let start = OffsetDateTime::parse(start, &Rfc3339).ok()?;
    let end = OffsetDateTime::parse(end, &Rfc3339).ok()?;
    if start > end {
        return None;
    }
    Some(json!({"kind":kind,"start":start.format(&Rfc3339).ok()?,"end":end.format(&Rfc3339).ok()?}))
}

fn correlate(
    discovery: &Value,
    overview: &Overview,
    catalog: Option<&Catalog>,
) -> Result<Value, String> {
    if discovery["revision"].as_str() != Some(overview.scope.revision.as_str()) {
        return Err("model discovery revision differs from evidence scope".into());
    }
    let references = discovery["references"]
        .as_array()
        .ok_or("model discovery references missing")?;
    let mut identities: BTreeMap<(&str, &str), Evidence<'_>> = BTreeMap::new();
    let configured = discovery["configuration"]["references"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["status"] == "configured");
    for reference in references.iter().chain(configured) {
        let provider = reference["provider_hint"]
            .as_str()
            .ok_or("model discovery provider missing")?;
        let model = reference["model"]
            .as_str()
            .ok_or("model discovery identity missing")?;
        let evidence = identities.entry((provider, model)).or_default();
        if reference["status"] == "configured" {
            evidence.configuration_references.push(reference);
        } else {
            evidence.references.push(reference);
        }
    }
    let mut sources = Vec::new();
    for source in &overview.sources {
        // Only validated runtime groups and native usage with explicit provider identity.
        // Billing rows and generic aggregators cannot establish observed provider identity.
        let (fixed_provider, activity) = match source.id.as_str() {
            "local" | "datadog" => (None, "Attempts"),
            "openai-usage" => (Some("openai"), "Model requests"),
            "anthropic-usage" => (Some("anthropic"), "Model requests"),
            "replicate" => (Some("replicate"), "Predictions"),
            _ => {
                sources.push(json!({
                    "source": source.id, "state": source.state,
                    "identity_basis": "not_supported"
                }));
                continue;
            }
        };
        let column = |name| source.section.headers.iter().position(|h| *h == name);
        let mut eligible_rows = 0;
        let mut matched_rows = 0;
        if source.state == "saved_snapshot"
            && let (Some(model_col), Some(activity_col)) = (column("Model"), column(activity))
        {
            let provider_col = column("Provider");
            for row in &source.section.rows {
                let provider = fixed_provider
                    .or_else(|| provider_col.and_then(|i| row.get(i)).map(String::as_str));
                let Some((provider, model)) = provider.zip(row.get(model_col)) else {
                    continue;
                };
                if matches!(provider, "" | "unknown" | "—")
                    || matches!(model.as_str(), "" | "unknown" | "—")
                    || row
                        .get(activity_col)
                        .and_then(|v| v.parse::<u64>().ok())
                        .is_none_or(|n| n == 0)
                {
                    continue;
                }
                eligible_rows += 1;
                if let Some(evidence) = identities.get_mut(&(provider, model.as_str())) {
                    matched_rows += 1;
                    *evidence.sources.entry(source.id.as_str()).or_default() += 1;
                }
            }
        }
        sources.push(json!({
            "source": source.id, "state": source.state,
            "identity_basis": if fixed_provider.is_some() {"native_provider_usage"} else {"explicit_provider_column"},
            "eligible_rows": eligible_rows, "matched_rows": matched_rows,
            "saved_window":if source.state=="saved_snapshot"{source_window(&source.id,&source.section.detail)}else{None}
        }));
    }
    let models: Vec<_> = identities
        .into_iter()
        .map(|((provider, model), evidence)| {
            let catalog_status = match catalog {
                Some(c) if c.models.contains(&(provider.to_owned(), model.to_owned())) => {
                    "listed_in_snapshot"
                }
                Some(_) => "not_listed_in_snapshot",
                None => "not_supplied",
            };
            let observed: Vec<_> = evidence
                .sources
                .into_iter()
                .map(|(source, rows)| json!({"source": source, "matched_group_rows": rows}))
                .collect();
            json!({
                "provider_hint": provider, "model": model, "references": evidence.references,
                "configuration_references":evidence.configuration_references,
                "catalog_status": catalog_status,
                "correlation": if observed.is_empty() {"no_identity_match"} else {"exact_identity_match"},
                "observed_sources": observed
            })
        })
        .collect();
    Ok(json!({
        "schema": "aiseeu.model-intelligence.v1",
        "scope": {"project": overview.scope.project, "revision": overview.scope.revision},
        "coverage": discovery["coverage"],
        "configuration":discovery["configuration"],
        "catalog": catalog.map(|c| json!({
            "kind": "user_supplied_unverified_snapshot", "captured_at": c.captured_at,
            "entries": c.models.len()
        })),
        "models": models, "sources": sources, "source_note": overview.note,
        "limitations": "Exact case-sensitive provider/model identity only; matching groups do not prove a referenced line executed. Missing matches do not prove non-use. Group row counts are not request counts. No cross-source cost or latency aggregation. Catalog membership is user-supplied and does not prove live availability, entitlement or freshness."
    }))
}

pub(super) fn offline(
    workspace: &Path,
    scope: &Scope,
    catalog_path: Option<&Path>,
    bindings_path: Option<&Path>,
    map_path: Option<&Path>,
) -> Result<Value, String> {
    let root = workspace.parent().ok_or("workspace root unavailable")?;
    let discovery = super::discovery::inspect_mapped(root, map_path)?;
    if discovery.root != root || discovery.revision != scope.revision {
        return Err("workspace changed during model discovery".into());
    }
    let catalog = catalog_path.map(|p| load_catalog(p, scope)).transpose()?;
    let overview = super::overview::collect(workspace, scope);
    let bindings = bindings_path.map(|p| load_bindings(p, scope)).transpose()?;
    let mut hints = discovery.connector_hints();
    let model_discovery = &mut hints["model_discovery"];
    let binding_evidence = apply_bindings(model_discovery, bindings.as_ref())?;
    let mut result = correlate(model_discovery, &overview, catalog.as_ref())?;
    result["dynamic_bindings"] = binding_evidence;
    Ok(result)
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    use super::provider_catalog::{Provider, fetch};
    let (args, map_path) = match args {
        [first, rest @ .., flag, file]
            if first == "correlate"
                && flag == "--model-map"
                && !rest.iter().any(|arg| arg == "--provider") =>
        {
            (&args[..rest.len() + 1], Some(Path::new(file)))
        }
        _ => (args, None),
    };
    let (args, bindings_path) = match args {
        [first, rest @ .., flag, file] if first == "correlate" && flag == "--bindings" => {
            (&args[..rest.len() + 1], Some(Path::new(file)))
        }
        _ => (args, None),
    };
    let (catalog_path, live_provider) = match args {
        [action] if action == "correlate" => (None, None),
        [action, flag, path] if action == "correlate" && flag == "--catalog" => {
            (Some(Path::new(path)), None)
        }
        [action, flag, provider, yes]
            if action == "correlate" && flag == "--provider" && yes == "--yes" =>
        {
            (None, Some(Provider::parse(provider)?))
        }
        [action, provider, yes] if action == "catalog" && yes == "--yes" => {
            let provider = Provider::parse(provider)?;
            let (workspace, scope) = super::onboarding::connector_workspace()?;
            let catalog = fetch(&workspace, provider)?;
            println!("{}", catalog.report(&scope));
            return Ok(());
        }
        _ => {
            return Err(
                "usage: models correlate [--catalog FILE|--provider PROVIDER --yes] [--bindings FILE] [--model-map .aiseeu/model-map.json (offline only)]; models catalog PROVIDER --yes"
                    .into(),
            );
        }
    };
    let (workspace, scope) = super::onboarding::connector_workspace()?;
    let mut result = offline(&workspace, &scope, catalog_path, bindings_path, map_path)?;
    if let Some(provider) = live_provider {
        let live = fetch(&workspace, provider)?;
        result["live_catalog"] = live.metadata();
        let rows = result["models"]
            .as_array_mut()
            .ok_or("missing model rows")?;
        for row in rows {
            let provider = row["provider_hint"]
                .as_str()
                .ok_or("missing provider hint")?;
            let model = row["model"].as_str().ok_or("missing model ID")?;
            row["catalog_status"] = json!(live.status(provider, model));
        }
        result["limitations"] = json!(
            "Exact case-sensitive identity only; matches do not prove execution or causation. Missing matches do not prove non-use or unavailability. Provider listing uses the current credential, not a verified account binding to past telemetry. No cross-source cost or latency aggregation."
        );
    }
    println!("{result}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_report::overview::{Section, Source};

    fn scope() -> Scope {
        Scope {
            project: "pilot".into(),
            revision: "rev".into(),
        }
    }

    fn discovery() -> Value {
        json!({
            "revision": "rev", "coverage": {"partial": true},
            "references": [
                {"provider_hint": "openai", "model": "gpt-4o", "file": "one.go", "line": 5},
                {"provider_hint": "openai", "model": "gpt-4o", "file": "two.go", "line": 7},
                {"provider_hint": "google", "model": "gemini-2.5-flash", "file": "three.go", "line": 2}
            ]
        })
    }

    fn source(id: &str, headers: Vec<&'static str>, rows: &[&[&str]]) -> Source {
        Source::new(
            id,
            id,
            Some(Ok(Section {
                title: id.into(),
                detail: "fixture window".into(),
                headers,
                rows: rows
                    .iter()
                    .map(|row| row.iter().map(|s| (*s).into()).collect())
                    .collect(),
            })),
            "",
            "",
        )
    }

    fn catalog_fixture() -> Value {
        json!({
            "schema": "aiseeu.provider-model-catalog.v1",
            "project": "pilot", "revision": "rev",
            "captured_at": "2026-12-23T00:00:00Z",
            "models": [{"provider": "openai", "model": "gpt-4o"}]
        })
    }

    #[test]
    fn source_windows_exclude_unrelated_costs_and_arbitrary_text() {
        let range = "2026-12-01T01:00:00Z to 2026-12-01T02:00:00Z";
        let local=source_window("local",&format!("4 observed attempts; observed time envelope {range}. Known estimate subtotal: PRIVATE_SENTINEL")).unwrap();
        assert_eq!(local["kind"], "observed_envelope");
        assert!(!local.to_string().contains("PRIVATE_SENTINEL"));
        let native = source_window(
            "openai-usage",
            &format!("Closed UTC window {range} (exclusive); extracted later"),
        )
        .unwrap();
        assert_eq!(native["kind"], "closed_utc_end_exclusive");
        assert_eq!(native["start"], local["start"]);
        assert!(source_window("datadog", "unexpected").is_none());
        assert!(source_window("replicate", range).is_none());
    }

    #[test]
    fn joins_exact_identity_without_merging_sources_or_claiming_execution() {
        let overview = Overview {
            scope: scope(),
            note: "synthetic".into(),
            sources: vec![
                source(
                    "local",
                    vec!["Provider", "Model", "Attempts"],
                    &[
                        &["openai", "gpt-4o", "3"],
                        &["openai", "gpt-4o", "1"],
                        &["google", "gpt-4o", "9"],
                        &["google", "gemini-2.5-flash", "0"],
                        &["OpenAI", "gpt-4o", "2"],
                    ],
                ),
                source(
                    "openai-usage",
                    vec!["Model", "Model requests"],
                    &[&["gpt-4o", "2"]],
                ),
                source(
                    "langfuse",
                    vec!["Model", "Generations"],
                    &[&["gemini-2.5-flash", "2"]],
                ),
                source(
                    "datadog",
                    vec!["Model", "Attempts"],
                    &[&["gemini-2.5-flash", "2"]],
                ),
                source(
                    "anthropic",
                    vec!["Model", "Reported cost"],
                    &[&["gpt-4o", "USD 1"]],
                ),
            ],
        };
        let catalog = parse_catalog(&catalog_fixture(), &scope()).unwrap();
        let result = correlate(&discovery(), &overview, Some(&catalog)).unwrap();
        assert_eq!(result["coverage"]["partial"], true);
        let models = result["models"].as_array().unwrap();
        let google = &models[0];
        assert_eq!(google["correlation"], "no_identity_match");
        assert_eq!(google["catalog_status"], "not_listed_in_snapshot");
        let openai = &models[1];
        assert_eq!(openai["correlation"], "exact_identity_match");
        assert_eq!(openai["catalog_status"], "listed_in_snapshot");
        assert_eq!(openai["references"].as_array().unwrap().len(), 2);
        assert_eq!(
            openai["observed_sources"],
            json!([
                {"source": "local", "matched_group_rows": 2},
                {"source": "openai-usage", "matched_group_rows": 1}
            ])
        );
    }

    #[test]
    fn refuses_mismatched_revision_and_distinguishes_absent_catalog() {
        let mut overview = Overview {
            scope: scope(),
            note: "synthetic".into(),
            sources: vec![],
        };
        let result = correlate(&discovery(), &overview, None).unwrap();
        assert!(result["catalog"].is_null());
        assert_eq!(result["models"][0]["catalog_status"], "not_supplied");
        overview.scope.revision = "other".into();
        assert!(correlate(&discovery(), &overview, None).is_err());
    }

    #[test]
    fn rejects_malformed_and_cross_scope_catalogs_without_echoing_values() {
        let mut fixture = catalog_fixture();
        fixture["project"] = json!("other");
        assert!(parse_catalog(&fixture, &scope()).is_err());
        fixture = catalog_fixture();
        fixture["captured_at"] = json!("not a timestamp");
        assert!(parse_catalog(&fixture, &scope()).is_err());
        fixture = catalog_fixture();
        fixture["models"] = json!([
            {"provider":"openai","model":"gpt-4o"},
            {"provider":"openai","model":"gpt-4o"}
        ]);
        assert!(parse_catalog(&fixture, &scope()).is_err());
        fixture = catalog_fixture();
        fixture["models"][0]["credential"] = json!("synthetic-secret");
        assert!(
            !parse_catalog(&fixture, &scope())
                .err()
                .unwrap()
                .contains("synthetic-secret")
        );
    }
}
