//! SPDX-License-Identifier: Apache-2.0
//! Read-only selected-file inventory over committed code and one telemetry snapshot.
use super::{load_catalog, source_adapters::SourceAdapters};
use aiseeu_application::{
    RuntimeSource,
    callsites::{Metrics, PREVIEW_LIMIT, inventory},
    code::full_oid,
    instrumentation::{InstrumentationSource, MAX_FILES, MAX_SITES},
    pricing::Totals,
    recommendations::{MIN_SAMPLE, MIN_TAIL_MS, review_candidates},
};
use aiseeu_domain::{Scope, valid_relative_path};
use aiseeu_infrastructure::sqlite::SqliteStore;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

fn totals(t: &Totals) -> Value {
    json!({
        "observed_attempts": t.attempts,
        "failures": t.failures,
        "unknown_outcomes": t.unknown_outcomes,
        "confirmed_retries": t.confirmed_retries,
        "unresolved_retry_links": t.unresolved_retry_links,
        "known_cost_attempts": t.known,
        "unknown_cost_attempts": t.attempts - t.known,
        "known_estimated_cost_usd_micros": t.known_cost.map(|v| v.to_string()),
        "known_failure_cost_usd_micros": t.known_failure_cost.map(|v| v.to_string()),
        "known_retry_cost_usd_micros": t.known_retry_cost.map(|v| v.to_string()),
        "unknown_cost_reasons": t.unknown.iter().map(|(reason, count)| {
            json!({"reason": format!("{reason:?}"), "attempts": count})
        }).collect::<Vec<_>>()
    })
}

fn metrics(m: &Metrics) -> Value {
    let groups: Vec<_> = m
        .costs
        .groups
        .iter()
        .take(PREVIEW_LIMIT)
        .map(|(g, t)| {
            json!({
                "provider": g.provider, "model": g.model, "profile": g.profile,
                "resolution": g.resolution, "totals": totals(t)
            })
        })
        .collect();
    json!({
        "totals": totals(&m.costs.total),
        "errors": m.errors,
        "timeouts": m.timeouts,
        "p50_duration_ms": m.p50_ms.map(|n| n.to_string()),
        "p95_duration_ms": m.p95_ms.map(|n| n.to_string()),
        "first_started_ms": m.first_started_ms.map(|n| n.to_string()),
        "last_ended_ms": m.last_ended_ms.map(|n| n.to_string()),
        "model_groups_preview": groups,
        "model_groups_total": m.costs.groups.len(),
        "model_groups_preview_truncated": m.costs.groups.len() > PREVIEW_LIMIT,
        "runtime_evidence_preview": m.evidence_preview,
        "runtime_evidence_preview_truncated": m.costs.total.attempts > PREVIEW_LIMIT
    })
}

pub(super) fn build(args: &[String]) -> Result<(Value, Value), String> {
    let [p, project, r, revision, rep, repo, d, db, options @ ..] = args else {
        return Err("usage: report callsites --project ID --revision SHA --repo PATH --db PATH [--catalog PATH] --file REL ...".into());
    };
    if p != "--project"
        || r != "--revision"
        || rep != "--repo"
        || d != "--db"
        || !full_oid(revision)
    {
        return Err("invalid callsite report arguments".into());
    }
    let scope = Scope {
        project: project.clone(),
        revision: revision.clone(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    let mut files = BTreeSet::new();
    let mut catalog_path = None;
    for pair in options.chunks(2) {
        match pair {
            [flag, file] if flag == "--file" && valid_relative_path(file) && files.insert(file) => {
            }
            [flag, path] if flag == "--catalog" && catalog_path.is_none() => {
                catalog_path = Some(path)
            }
            _ => return Err("invalid or duplicate callsite report option".into()),
        }
    }
    if files.is_empty() || files.len() > MAX_FILES {
        return Err("select 1 to 16 committed source files".into());
    }
    let catalog = catalog_path.map(|path| load_catalog(path)).transpose()?;
    let adapter = SourceAdapters::new(Path::new(repo)).with_structural(true);
    let mut hints = Vec::new();
    for file in &files {
        hints.extend(
            adapter
                .invocation_hints(&scope, file)
                .map_err(|e| e.to_string())?,
        );
        if hints.len() > MAX_SITES {
            return Err("callsite inventory limit; select fewer source files".into());
        }
    }
    let reader = SqliteStore::open_read_only(Path::new(db), scope.clone(), 10_000)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    let runtime = reader
        .load_runtime(&scope)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    let report =
        inventory(&scope, &hints, &runtime, catalog.as_ref()).map_err(|e| e.to_string())?;
    let recommendation_report = {
        let candidates = review_candidates(&report);
        let reviews: Vec<_> = candidates
            .iter()
            .filter_map(|candidate| {
                let site = candidate.site;
                let m = site.metrics.as_ref()?;
                let location = site.locations.first()?;
                Some(json!({
                    "rule": candidate.rule.id(),
                    "callsite": site.id,
                    "source_location": {
                        "file": location.relative_path, "line": location.line, "blob": location.blob
                    },
                    "state": "review_required",
                    "validation_plan": candidate.rule.validation(),
                    "metrics": metrics(m),
                    "verified_savings_usd_micros": null,
                    "alternative_model": null
                }))
            })
            .collect();
        let coverage: Vec<_> = report
            .callsites
            .iter()
            .map(|site| {
                json!({
                    "callsite": site.id, "state": site.state,
                    "sample_below_threshold": site.metrics.as_ref().map(|m| m.costs.total.attempts < MIN_SAMPLE),
                    "unknown_cost_attempts": site.metrics.as_ref().map(|m| m.costs.total.attempts - m.costs.total.known),
                    "unknown_outcome_attempts": site.metrics.as_ref().map(|m| m.costs.total.unknown_outcomes),
                    "unresolved_retry_links": site.metrics.as_ref().map(|m| m.costs.total.unresolved_retry_links)
                })
            })
            .collect();
        json!({
                "schema": "aiseeu.recommendation-review.v1",
                "scope": {"project": scope.project, "revision": scope.revision},
                "selected_files": files,
                "runtime_source": report.source,
                "price_catalog": catalog.as_ref().map(|c| &c.version),
                "observed_attempts": report.observed_attempts,
                "matched_attempts": report.matched_attempts,
                "ambiguous_attempts": report.ambiguous_attempts,
                "runtime_only_attempts": report.runtime_only_attempts,
                "unmarked_invocations": report.unmarked_invocations,
                "minimum_sample": MIN_SAMPLE,
                "minimum_tail_ms": MIN_TAIL_MS,
                "order": "rule_then_observed_signal_descending_then_callsite_id",
                "callsite_coverage": coverage,
                "review_candidates": reviews,
                "actual_charges_usd_micros": null,
                "verified_savings_usd_micros": null,
                "limitations": "Review heuristics, not causal diagnosis, SLO, statistical confidence, or validated optimization. Selected committed files and one runtime source only. Evidence preview is a bounded sample of the callsite, not necessarily the triggering attempts. Empty candidates are not proof of healthy performance. No code or configuration changes applied."
            })
    };
    let rows: Vec<_> =
        report
            .callsites
            .iter()
            .map(|site| {
                let locations: Vec<_> = site.locations.iter().map(|location| json!({
            "language": location.language.label(), "file": location.relative_path,
            "blob": location.blob, "line": location.line, "selector": location.method,
            "same_line_calls": location.same_line_calls
        })).collect();
                json!({
                    "callsite": site.id, "state": site.state, "locations": locations,
                    "metrics": site.metrics.as_ref().map(metrics)
                })
            })
            .collect();
    let inventory_report = json!({
            "schema": "aiseeu.callsite-inventory.v1",
            "scope": {"project": scope.project, "revision": scope.revision},
            "selected_files": files,
            "coverage": "selected_committed_files_only",
            "runtime_source": report.source,
            "price_catalog": catalog.as_ref().map(|c| &c.version),
            "observed_attempts": report.observed_attempts,
            "matched_attempts": report.matched_attempts,
            "ambiguous_attempts": report.ambiguous_attempts,
            "runtime_only_attempts": report.runtime_only_attempts,
            "runtime_only_callsites": report.runtime_only_callsites,
            "runtime_only_preview": report.runtime_only_preview.iter().map(|(id, count)| {
                json!({"callsite": id, "observed_attempts": count})
            }).collect::<Vec<_>>(),
            "runtime_only_preview_truncated": report.runtime_only_callsites > PREVIEW_LIMIT,
            "unmarked_invocations": report.unmarked_invocations,
            "callsites": rows,
            "unattributed_runtime_metrics": metrics(&report.unattributed),
            "actual_charges_usd_micros": null,
            "verified_savings_usd_micros": null,
            "limitations": "Explicit marker ID in selected committed files and same-revision runtime claim only; not deployment attestation, global marker uniqueness, causal attribution or provider binding. One saved runtime source; no cross-source aggregation. Missing price/usage remains unknown. Unattributed runtime has no source location. No changes applied."
        });
    Ok((inventory_report, recommendation_report))
}

pub(super) fn dispatch(args: &[String], recommendations: bool) -> Result<(), String> {
    let (inventory, review) = build(args)?;
    println!("{}", if recommendations { review } else { inventory });
    Ok(())
}
