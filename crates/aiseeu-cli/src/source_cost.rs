//! SPDX-License-Identifier: Apache-2.0
//! Read-only marked source-cost report; not a retry-policy causation rule.

use super::{load_catalog, source_adapters::SourceAdapters};
use aiseeu_application::{
    RuntimeSource,
    code::full_oid,
    instrumentation::{InstrumentationSource, MAX_FILES},
    pricing::summarize,
};
use aiseeu_domain::{Scope, valid_identifier, valid_relative_path};
use aiseeu_infrastructure::sqlite::SqliteStore;
use serde_json::json;
use std::{collections::BTreeSet, path::Path};

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let [
        p,
        project,
        r,
        revision,
        rep,
        repo,
        s,
        callsite,
        d,
        db,
        c,
        catalog,
        selected @ ..,
    ] = args
    else {
        return Err("usage: report source-cost --project ID --revision SHA --repo PATH --callsite ID --db PATH --catalog PATH --file REL ...".into());
    };
    if p != "--project"
        || r != "--revision"
        || rep != "--repo"
        || s != "--callsite"
        || d != "--db"
        || c != "--catalog"
        || !full_oid(revision)
        || !valid_identifier(callsite)
    {
        return Err("invalid source-cost arguments".into());
    }
    let scope = Scope {
        project: project.clone(),
        revision: revision.clone(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    let mut files = BTreeSet::new();
    for pair in selected.chunks(2) {
        match pair {
            [flag, file] if flag == "--file" && valid_relative_path(file) && files.insert(file) => {
            }
            _ => return Err("invalid selected file".into()),
        }
    }
    if files.is_empty() || files.len() > MAX_FILES {
        return Err("select 1 to 16 committed source files".into());
    }
    let adapter = SourceAdapters::new(Path::new(repo)).with_structural(true);
    let mut matches = Vec::new();
    for file in &files {
        let hints = adapter
            .invocation_hints(&scope, file)
            .map_err(|e| e.to_string())?;
        matches.extend(
            hints
                .into_iter()
                .filter(|site| site.callsite.as_deref() == Some(callsite.as_str())),
        );
    }
    let [site] = matches.as_slice() else {
        return Err("exactly one supported marked invocation required in selected files".into());
    };
    if site.same_line_calls != 1 {
        return Err("ambiguous marked invocation".into());
    }
    let catalog = load_catalog(catalog)?;
    let reader = SqliteStore::open_read_only(Path::new(db), scope.clone(), 10_000)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    let runtime = reader
        .load_runtime(&scope)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    summarize(&catalog, &scope, &runtime).map_err(|e| e.to_string())?;
    let attempts: Vec<_> = runtime
        .into_iter()
        .filter(|event| event.observation.callsite == *callsite)
        .collect();
    let totals = summarize(&catalog, &scope, &attempts)
        .map_err(|e| e.to_string())?
        .total;
    let mut latency: Vec<_> = attempts
        .iter()
        .map(|event| event.observation.duration_ms)
        .collect();
    latency.sort_unstable();
    let percentile = |pct: usize| {
        if latency.is_empty() {
            None
        } else {
            Some(latency[(latency.len() * pct).div_ceil(100) - 1].to_string())
        }
    };
    println!(
        "{}",
        json!({
            "schema": "aiseeu.source-cost.v1",
            "project": scope.project, "revision": scope.revision, "callsite": callsite,
            "source_location": {"language":site.language.label(),"file":site.relative_path,"blob":site.blob,"line":site.line,"selector":site.method},
            "selected_files": files,
            "runtime_source": attempts.first().map(|e| &e.observation.source),
            "observed_attempts": totals.attempts,
            "failures": totals.failures,
            "unknown_outcomes": totals.unknown_outcomes,
            "confirmed_retries": totals.confirmed_retries,
            "unresolved_retry_links": totals.unresolved_retry_links,
            "known_cost_attempts": totals.known,
            "known_estimated_cost_usd_micros": totals.known_cost.map(|v| v.to_string()),
            "known_retry_cost_usd_micros": totals.known_retry_cost.map(|v| v.to_string()),
            "p50_duration_ms": percentile(50),
            "p95_duration_ms": percentile(95),
            "price_catalog": catalog.version,
            "runtime_evidence_preview": attempts.iter().take(32).map(|e| &e.observation.event_id).collect::<Vec<_>>(),
            "runtime_evidence_preview_truncated": attempts.len() > 32,
            "retry_policy_location": null,
            "actual_charges_usd_micros": null,
            "verified_savings_usd_micros": null,
            "limitations": "Explicit source marker and observed runtime callsite at exact revision, selected files only. Syntax does not prove provider binding or retry-policy causation. No changes applied."
        })
    );
    Ok(())
}
