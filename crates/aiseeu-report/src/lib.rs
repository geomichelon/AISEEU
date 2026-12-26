//! SPDX-License-Identifier: Apache-2.0
//! Schema-versioned report adapter. One immutable, scoped evidence snapshot.

pub mod connector_contract;
pub mod intelligence;
pub mod overview;
pub mod universal;

use aiseeu_application::{
    code::{Link, analyze},
    pricing::{Catalog, Estimate},
};
use aiseeu_domain::{CodeScan, EvidenceError, RuntimeEvidence};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

pub const SCHEMA_VERSION: &str = "aiseeu.retry-cost.v1";
pub const EVIDENCE_PREVIEW: usize = 100;

pub struct Report {
    body: Value,
    evidence: BTreeMap<String, Value>,
}

fn micros(value: Option<u64>) -> Option<String> {
    value.map(|n| n.to_string())
}

impl Report {
    pub fn build(
        scan: &CodeScan,
        callsite: &str,
        events: &[RuntimeEvidence],
        catalog: &Catalog,
    ) -> Result<Self, EvidenceError> {
        let (link, finding) = analyze(scan, &scan.scope, callsite, events, catalog)?;
        let status = match (&link, &finding) {
            (Link::Missing, _) => "missing_marker",
            (Link::Ambiguous, _) => "ambiguous_marker",
            (Link::Incomplete, _) => "incomplete_pattern",
            (Link::Matched(_), None) => "no_observations",
            (Link::Matched(_), Some(_)) => "finding",
        };
        let mut evidence = BTreeMap::new();
        let detail = if let Some(f) = finding {
            for event in events.iter().filter(|e| e.observation.callsite == callsite) {
                let o = &event.observation;
                let estimate = match catalog.estimate(event)? {
                    Estimate::Known(c) => {
                        json!({"usd_micros": c.usd_micros.to_string(), "unknown_reason": null})
                    }
                    Estimate::Unknown(r) => {
                        json!({"usd_micros": null, "unknown_reason": format!("{r:?}")})
                    }
                };
                evidence.insert(o.event_id.clone(), json!({
                    "event_id": o.event_id, "attempt_id": o.attempt_id, "operation_id": o.operation_id,
                    "source": o.source, "retry_of": o.retry_of, "callsite": o.callsite,
                    "started_ms": o.started_ms.to_string(), "duration_ms": o.duration_ms.to_string(),
                    "outcome": format!("{:?}", o.outcome).to_lowercase(),
                    "provider": event.provider, "requested_model": event.requested_model,
                    "pricing_profile": event.pricing_profile, "image_resolution": event.image_resolution,
                    "estimate": estimate
                }));
            }
            json!({
                "id": "retry-cost", "code": {"evidence_id": f.code.evidence_id, "path": f.code.relative_path, "line": f.code.line,
                    "timeout_candidate_path": f.code.policy_path, "timeout_candidate_line": f.code.policy_line},
                "attempts": f.attempts, "confirmed_retries": f.confirmed_retries,
                "timeout_retries": f.timeout_retries, "unresolved_retry_links": f.unresolved_retry_links,
                "known_cost_attempts": f.known_cost_attempts,
                "known_cost_usd_micros": micros(f.known_cost_usd_micros),
                "known_retry_cost_usd_micros": micros(f.retry_cost_usd_micros),
                "evidence_count": f.evidence_ids.len(),
                "evidence_ids_preview": f.evidence_ids.iter().take(EVIDENCE_PREVIEW).collect::<Vec<_>>(),
                "evidence_preview_truncated": f.evidence_ids.len() > EVIDENCE_PREVIEW,
                "hypothesis": if f.timeout_retries > 0 { Some("Review the candidate retry/timeout policy; validate equivalent workloads, cost coverage, latency, errors and quality.") } else { None },
                "actual_charges_usd_micros": null, "verified_savings_usd_micros": null
            })
        } else {
            Value::Null
        };
        Ok(Self {
            body: json!({
                "schema_version": SCHEMA_VERSION,
                "scope": {"project": scan.scope.project, "revision": scan.scope.revision},
                "rule": "go-retry-v1", "callsite": callsite,
                "status": status,
                "source_coverage": {"selected_files": scan.files, "explicit_markers": scan.candidates.len(), "unlinked_invocations": scan.unmarked_invocations},
                "catalog": {"version": catalog.version, "provenance": catalog.provenance, "valid_from_ms": catalog.valid_from_ms.to_string(), "valid_until_ms": catalog.valid_until_ms.to_string()},
                "snapshot": {"stored_attempt_rows": events.len(), "refresh": "restart_or_rerun"},
                "finding": detail,
                "limitations": ["Explicit marker and selected committed syntax only; not proof of type binding, causation or full source coverage.",
                    "Known estimates only; no actual charges or verified savings.", "One local read-only snapshot; no raw prompts, responses or source content."]
            }),
            evidence,
        })
    }

    pub fn json(&self) -> &Value {
        &self.body
    }
    pub fn finding(&self) -> Option<&Value> {
        self.body.get("finding").filter(|v| !v.is_null())
    }
    pub fn evidence(&self, id: &str) -> Option<&Value> {
        self.evidence.get(id)
    }
    pub fn evidence_page(&self, offset: usize) -> Value {
        let ids: Vec<_> = self
            .evidence
            .keys()
            .skip(offset)
            .take(EVIDENCE_PREVIEW)
            .collect();
        let next = offset
            .checked_add(ids.len())
            .filter(|n| *n < self.evidence.len());
        json!({"ids": ids, "total": self.evidence.len(), "next_offset": next})
    }

    /// Markdown is rendered from the exact same structured snapshot.
    pub fn markdown(&self) -> String {
        let b = &self.body;
        let strval = |v: &Value| v.as_str().unwrap_or("unknown").to_owned();
        let mut out = String::new();
        let _ = writeln!(
            out,
            "# AISeeU retry-cost report\n\nSchema: `{}`\n\nProject: `{}`; revision: `{}`; callsite: `{}`\n\nStatus: `{}`\n\nCatalog: `{}` (provenance: `{}`)\n",
            SCHEMA_VERSION,
            strval(&b["scope"]["project"]),
            strval(&b["scope"]["revision"]),
            strval(&b["callsite"]),
            strval(&b["status"]),
            strval(&b["catalog"]["version"]),
            strval(&b["catalog"]["provenance"])
        );
        let _ = writeln!(out, "## Source coverage\n");
        if let Some(files) = b["source_coverage"]["selected_files"].as_array() {
            for file in files {
                let _ = writeln!(out, "- `{}`", strval(file));
            }
        }
        if let Some(f) = self.finding() {
            let _ = writeln!(
                out,
                "\n## Finding\n\nInvocation: `{}:{}`; timeout candidate: `{}:{}`\n\nCode evidence: `{}`\n\n| Metric | Value |\n|---|---:|",
                strval(&f["code"]["path"]),
                f["code"]["line"],
                strval(&f["code"]["timeout_candidate_path"]),
                f["code"]["timeout_candidate_line"],
                strval(&f["code"]["evidence_id"])
            );
            for (label, key) in [
                ("Observed attempts", "attempts"),
                ("Confirmed retries", "confirmed_retries"),
                ("Timeout-related retries", "timeout_retries"),
                ("Unresolved retry links", "unresolved_retry_links"),
                ("Known-cost attempts", "known_cost_attempts"),
            ] {
                let _ = writeln!(out, "| {label} | {} |", f[key]);
            }
            let _ = writeln!(
                out,
                "| Known estimated cost (USD micros) | {} |\n| Known estimated retry cost (USD micros) | {} |",
                strval(&f["known_cost_usd_micros"]),
                strval(&f["known_retry_cost_usd_micros"])
            );
            if let Some(h) = f["hypothesis"].as_str() {
                let _ = writeln!(out, "\nHypothesis: {h}");
            }
            let _ = writeln!(
                out,
                "\n## Evidence preview ({} total)\n",
                f["evidence_count"]
            );
            if let Some(ids) = f["evidence_ids_preview"].as_array() {
                for id in ids {
                    let _ = writeln!(out, "- `{}`", strval(id));
                }
            }
            if f["evidence_preview_truncated"] == true {
                let _ = writeln!(out, "\nPreview truncated; paginate evidence through MCP.");
            }
        } else {
            let _ = writeln!(
                out,
                "\nNo finding; inspect the explicit status and source coverage."
            );
        }
        let _ = writeln!(out, "\n## Limitations\n");
        if let Some(items) = b["limitations"].as_array() {
            for item in items {
                let _ = writeln!(out, "- {}", strval(item));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_domain::Scope;

    #[test]
    fn absent_marker_remains_explicit_and_no_evidence_is_exposed() {
        let scan = CodeScan {
            scope: Scope {
                project: "fixture".into(),
                revision: "a".repeat(40),
            },
            files: vec!["retry.go".into()],
            candidates: vec![],
            unmarked_invocations: 0,
        };
        let catalog =
            Catalog::parse("aiseeu-pricing-v1|v1|synthetic|0|1000\ngoogle|fixture|text|-|1|2|-")
                .unwrap();
        let report = Report::build(&scan, "generate", &[], &catalog).unwrap();
        assert_eq!(report.json()["status"], "missing_marker");
        assert!(report.finding().is_none());
        assert!(report.evidence("anything").is_none());
        assert_eq!(report.evidence_page(0)["total"], 0);
        assert!(report.markdown().contains("No finding"));
    }
}
