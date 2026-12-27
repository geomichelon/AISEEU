//! SPDX-License-Identifier: Apache-2.0
//! Bounded, single-source, revision-scoped callsite evidence inventory.
use crate::{
    MAX_OBSERVATIONS,
    code::full_oid,
    instrumentation::MAX_SITES,
    pricing::{Catalog, CostReport, summarize_optional},
};
use aiseeu_domain::{
    EvidenceError, InvocationHint, Outcome, RuntimeEvidence, Scope, valid_identifier,
    valid_relative_path,
};
use std::collections::BTreeMap;

pub const PREVIEW_LIMIT: usize = 32;

pub struct Metrics {
    pub costs: CostReport,
    pub errors: usize,
    pub timeouts: usize,
    pub p50_ms: Option<u64>,
    pub p95_ms: Option<u64>,
    pub first_started_ms: Option<u64>,
    pub last_ended_ms: Option<u64>,
    pub evidence_preview: Vec<String>,
}

fn metrics(
    scope: &Scope,
    events: &[RuntimeEvidence],
    catalog: Option<&Catalog>,
) -> Result<Metrics, EvidenceError> {
    // Inputs are deduplicated by the caller; pricing also validates scope and links.
    let costs = summarize_optional(catalog, scope, events)?;
    let mut latency: Vec<_> = events.iter().map(|e| e.observation.duration_ms).collect();
    latency.sort_unstable();
    let percentile = |pct: usize| {
        if latency.is_empty() {
            None
        } else {
            Some(latency[(latency.len() * pct).div_ceil(100) - 1])
        }
    };
    Ok(Metrics {
        costs,
        errors: events
            .iter()
            .filter(|e| e.observation.outcome == Outcome::Error)
            .count(),
        timeouts: events
            .iter()
            .filter(|e| e.observation.outcome == Outcome::Timeout)
            .count(),
        p50_ms: percentile(50),
        p95_ms: percentile(95),
        first_started_ms: events.iter().map(|e| e.observation.started_ms).min(),
        last_ended_ms: events
            .iter()
            .map(|e| e.observation.started_ms + e.observation.duration_ms)
            .max(),
        evidence_preview: events
            .iter()
            .take(PREVIEW_LIMIT)
            .map(|e| e.observation.event_id.clone())
            .collect(),
    })
}

pub struct Callsite {
    pub id: String,
    pub locations: Vec<InvocationHint>,
    pub state: &'static str,
    // Deliberately absent for nonunique or unobserved source markers.
    pub metrics: Option<Metrics>,
}

pub struct Inventory {
    pub source: Option<String>,
    pub observed_attempts: usize,
    pub matched_attempts: usize,
    pub ambiguous_attempts: usize,
    pub runtime_only_attempts: usize,
    pub runtime_only_callsites: usize,
    pub runtime_only_preview: Vec<(String, usize)>,
    pub unmarked_invocations: usize,
    pub callsites: Vec<Callsite>,
    pub unattributed: Metrics,
}

/// Match only explicit, unambiguous markers in the selected committed files.
/// No name guessing, provider/model inference, or cross-source aggregation.
pub fn inventory(
    scope: &Scope,
    hints: &[InvocationHint],
    events: &[RuntimeEvidence],
    catalog: Option<&Catalog>,
) -> Result<Inventory, EvidenceError> {
    scope.validate()?;
    if !full_oid(&scope.revision) || hints.len() > MAX_SITES || events.len() > MAX_OBSERVATIONS {
        return Err(EvidenceError::Invalid("callsite inventory scope or limit"));
    }
    // Validate the entire snapshot first, before any grouping. This rejects
    // mixed sources, foreign scope, conflicting event IDs and duplicate attempts.
    let validated = summarize_optional(catalog, scope, events)?;
    let mut unique = BTreeMap::new();
    for event in events {
        unique.insert(event.observation.event_id.as_str(), event);
    }
    let mut grouped = BTreeMap::<String, Vec<RuntimeEvidence>>::new();
    for event in unique.values() {
        grouped
            .entry(event.observation.callsite.clone())
            .or_default()
            .push((**event).clone());
    }
    let mut markers = BTreeMap::<String, Vec<InvocationHint>>::new();
    let mut unmarked_invocations = 0;
    for hint in hints {
        if let Some(id) = &hint.callsite {
            if !valid_identifier(id)
                || !valid_relative_path(&hint.relative_path)
                || !full_oid(&hint.blob)
                || hint.line == 0
            {
                return Err(EvidenceError::Invalid("callsite marker location"));
            }
            markers.entry(id.clone()).or_default().push(hint.clone());
        } else {
            unmarked_invocations += 1;
        }
    }
    let mut callsites = Vec::new();
    let mut matched_attempts = 0;
    let mut ambiguous_attempts = 0;
    let mut unattributed = Vec::new();
    for (id, locations) in markers {
        let attempts = grouped.remove(&id).unwrap_or_default();
        let (state, metrics) = if locations.len() != 1 || locations[0].same_line_calls != 1 {
            ambiguous_attempts += attempts.len();
            unattributed.extend(attempts);
            ("ambiguous_marker", None)
        } else if attempts.is_empty() {
            ("no_observed_attempts", None)
        } else {
            matched_attempts += attempts.len();
            (
                "exact_marker_match",
                Some(metrics(scope, &attempts, catalog)?),
            )
        };
        callsites.push(Callsite {
            id,
            locations,
            state,
            metrics,
        });
    }
    let runtime_only_callsites = grouped.len();
    let runtime_only_preview = grouped
        .iter()
        .take(PREVIEW_LIMIT)
        .map(|(id, events)| (id.clone(), events.len()))
        .collect();
    let mut runtime_only_attempts = 0;
    for attempts in grouped.into_values() {
        runtime_only_attempts += attempts.len();
        unattributed.extend(attempts);
    }
    // All counts partition the same deduplicated snapshot.
    if matched_attempts + ambiguous_attempts + runtime_only_attempts != validated.total.attempts {
        return Err(EvidenceError::Invalid("callsite partition"));
    }
    Ok(Inventory {
        source: events.first().map(|e| e.observation.source.clone()),
        observed_attempts: validated.total.attempts,
        matched_attempts,
        ambiguous_attempts,
        runtime_only_attempts,
        runtime_only_callsites,
        runtime_only_preview,
        unmarked_invocations,
        callsites,
        unattributed: metrics(scope, &unattributed, catalog)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_domain::{Observation, SourceLanguage};

    fn scope() -> Scope {
        Scope {
            project: "pilot".into(),
            revision: "a".repeat(40),
        }
    }

    fn hint(id: &str, file: &str, calls: usize) -> InvocationHint {
        InvocationHint {
            language: SourceLanguage::Python,
            relative_path: file.into(),
            blob: "b".repeat(40),
            line: 2,
            method: "create".into(),
            callsite: Some(id.into()),
            same_line_calls: calls,
            in_block: false,
            loop_line: None,
            timeout_line: None,
            start_hint: false,
            end_hint: false,
            attributes_hint: false,
            attribute_keys: vec![],
        }
    }

    fn event(id: &str, site: &str, start: u64, outcome: Outcome) -> RuntimeEvidence {
        RuntimeEvidence {
            observation: Observation {
                scope: scope(),
                source: "fixture".into(),
                event_id: id.into(),
                operation_id: "op".into(),
                attempt_id: id.into(),
                retry_of: None,
                started_ms: start,
                duration_ms: 10,
                outcome,
                callsite: site.into(),
                cost: None,
            },
            provider: Some("openai".into()),
            requested_model: Some("gpt-4o".into()),
            input_tokens: Some(100),
            output_tokens: Some(50),
            pricing_profile: Some("text".into()),
            image_resolution: None,
            output_images: None,
            output_text_tokens: None,
        }
    }

    #[test]
    fn partitions_duplicate_ambiguous_unmatched_and_source_only_evidence() {
        let hints = [
            hint("generate", "first.py", 1),
            hint("ambiguous", "second.py", 1),
            hint("ambiguous", "third.py", 1),
            hint("unused", "fourth.py", 1),
            hint("same-line", "fifth.py", 2),
        ];
        let one = event("e1", "generate", 10, Outcome::Timeout);
        let mut retry = event("e2", "generate", 30, Outcome::Success);
        retry.observation.retry_of = Some("e1".into());
        let mut cross = event("e3", "runtime-only", 50, Outcome::Error);
        cross.observation.retry_of = Some("e1".into());
        let events = [
            one.clone(),
            one,
            retry,
            cross,
            event("e4", "ambiguous", 10, Outcome::Unknown),
            event("e5", "same-line", 10, Outcome::Success),
        ];
        let catalog = Catalog::parse(
            "aiseeu-pricing-v1|fixture|test|0|10000\nopenai|gpt-4o|text|-|1000000|2000000|-\n",
        )
        .unwrap();
        let report = inventory(&scope(), &hints, &events, Some(&catalog)).unwrap();
        assert_eq!(report.observed_attempts, 5);
        assert_eq!(report.matched_attempts, 2);
        assert_eq!(report.ambiguous_attempts, 2);
        assert_eq!(report.runtime_only_attempts, 1);
        assert_eq!(report.runtime_only_callsites, 1);
        assert_eq!(report.unattributed.costs.total.attempts, 3);
        assert_eq!(report.unattributed.costs.total.confirmed_retries, 0);
        assert_eq!(report.unattributed.costs.total.unresolved_retry_links, 1);
        let matched = report
            .callsites
            .iter()
            .find(|c| c.id == "generate")
            .unwrap();
        let metrics = matched.metrics.as_ref().unwrap();
        assert_eq!(matched.state, "exact_marker_match");
        assert_eq!(metrics.costs.total.known_cost, Some(400));
        assert_eq!(metrics.costs.total.known_retry_cost, Some(200));
        assert_eq!(metrics.timeouts, 1);
        assert_eq!(metrics.p95_ms, Some(10));
        assert_eq!(metrics.costs.total.attempts, 2);
        for site in report.callsites.iter().filter(|c| c.id != "generate") {
            assert!(site.metrics.is_none());
        }
    }

    #[test]
    fn missing_price_remains_unknown_and_conflicting_scope_or_source_fails() {
        let hints = [hint("generate", "first.py", 1)];
        let one = event("e1", "generate", 10, Outcome::Success);
        let report = inventory(&scope(), &hints, std::slice::from_ref(&one), None).unwrap();
        let m = report.callsites[0].metrics.as_ref().unwrap();
        assert_eq!(m.costs.total.known, 0);
        assert_eq!(m.costs.total.known_cost, None);
        let mut two = event("e2", "generate", 30, Outcome::Success);
        two.observation.source = "other".into();
        assert!(inventory(&scope(), &hints, &[one.clone(), two.clone()], None).is_err());
        two.observation.source = "fixture".into();
        two.observation.scope.revision = "c".repeat(40);
        assert!(inventory(&scope(), &hints, &[one.clone(), two], None).is_err());
        let mut conflict = one.clone();
        conflict.observation.duration_ms = 11;
        assert!(inventory(&scope(), &hints, &[one, conflict], None).is_err());
    }

    #[test]
    fn recommendation_rules_are_bounded_and_do_not_invent_savings() {
        use crate::recommendations::{Rule, review_candidates};
        let hints = [
            hint("generate", "first.py", 1),
            hint("ambiguous", "second.py", 1),
            hint("ambiguous", "third.py", 1),
        ];
        let mut events: Vec<_> = (0..20)
            .map(|i| {
                let mut e = event(&format!("e{i}"), "generate", i * 10_000, Outcome::Success);
                if i < 2 {
                    e.observation.outcome = Outcome::Timeout;
                    e.observation.duration_ms = 2_000;
                }
                e
            })
            .collect();
        events[1].observation.retry_of = Some("e0".into());
        events.push(event("extra", "ambiguous", 300_000, Outcome::Error));
        let catalog = Catalog::parse(
            "aiseeu-pricing-v1|fixture|test|0|1000000\nopenai|gpt-4o|text|-|1000000|2000000|-\n",
        )
        .unwrap();
        let report = inventory(&scope(), &hints, &events, Some(&catalog)).unwrap();
        let candidates = review_candidates(&report);
        assert_eq!(
            candidates.iter().map(|c| c.rule).collect::<Vec<_>>(),
            vec![
                Rule::InspectConfirmedRetries,
                Rule::InvestigateFailures,
                Rule::InvestigateLatencyTail,
                Rule::BenchmarkModelCost
            ]
        );
        assert!(candidates.iter().all(|c| c.site.id == "generate"));
        let no_price = inventory(&scope(), &hints, &events, None).unwrap();
        assert_eq!(review_candidates(&no_price).len(), 3);
        events[2].observation.outcome = Outcome::Unknown;
        events[3].input_tokens = None;
        let gaps = inventory(&scope(), &hints, &events, Some(&catalog)).unwrap();
        assert_eq!(
            review_candidates(&gaps)
                .iter()
                .map(|c| c.rule)
                .collect::<Vec<_>>(),
            vec![Rule::InspectConfirmedRetries, Rule::InvestigateLatencyTail]
        );
        let small = inventory(&scope(), &hints, &events[..2], Some(&catalog)).unwrap();
        assert_eq!(review_candidates(&small).len(), 1);
        let absent = inventory(&scope(), &hints, &[], Some(&catalog)).unwrap();
        assert!(review_candidates(&absent).is_empty());
        let reversed: Vec<_> = events.iter().rev().cloned().collect();
        let replay = inventory(&scope(), &hints, &reversed, Some(&catalog)).unwrap();
        assert_eq!(
            review_candidates(&gaps)
                .iter()
                .map(|c| (c.rule, c.observed_signal))
                .collect::<Vec<_>>(),
            review_candidates(&replay)
                .iter()
                .map(|c| (c.rule, c.observed_signal))
                .collect::<Vec<_>>()
        );
    }
}
