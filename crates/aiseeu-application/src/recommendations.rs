//! SPDX-License-Identifier: Apache-2.0
//! Deterministic review candidates, never automatic fixes or savings claims.
use crate::callsites::{Callsite, Inventory};

pub const MIN_SAMPLE: usize = 20;
pub const MIN_TAIL_MS: u64 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    InspectConfirmedRetries,
    InvestigateFailures,
    InvestigateLatencyTail,
    BenchmarkModelCost,
}

impl Rule {
    pub fn id(self) -> &'static str {
        match self {
            Self::InspectConfirmedRetries => "inspect_confirmed_retries",
            Self::InvestigateFailures => "investigate_failures",
            Self::InvestigateLatencyTail => "investigate_latency_tail",
            Self::BenchmarkModelCost => "benchmark_model_cost",
        }
    }

    pub fn validation(self) -> &'static str {
        match self {
            Self::InspectConfirmedRetries => {
                "Inspect linked attempts and retry policy; test bounded retry changes against success rate, quality, latency and estimated cost."
            }
            Self::InvestigateFailures => {
                "Inspect timeout and error evidence; reproduce under equivalent workload and compare failure rate and quality."
            }
            Self::InvestigateLatencyTail => {
                "Measure queueing, provider and application latency separately; repeat the same workload and compare p95 and quality."
            }
            Self::BenchmarkModelCost => {
                "Review model capabilities, availability and data policy; benchmark an owner-approved alternative on equivalent inputs, quality, latency and cost before changing routing."
            }
        }
    }
}

pub struct Candidate<'a> {
    pub rule: Rule,
    pub site: &'a Callsite,
    // Comparable only within the same rule. Not a confidence or savings score.
    pub observed_signal: u64,
}

/// Only exact selected-file matches are eligible. No inferred provider binding,
/// model substitutions, causality, or recommended parameter values.
pub fn review_candidates(inventory: &Inventory) -> Vec<Candidate<'_>> {
    let mut candidates = Vec::new();
    for site in &inventory.callsites {
        if site.state != "exact_marker_match" || site.locations.len() != 1 {
            continue;
        }
        let Some(m) = &site.metrics else {
            continue;
        };
        let t = &m.costs.total;
        let mut add = |rule, observed_signal| {
            candidates.push(Candidate {
                rule,
                site,
                observed_signal,
            });
        };
        // A confirmed retry is a factual link even in a small sample. This
        // triggers review, not a claim that any retry is avoidable.
        if t.confirmed_retries > 0 {
            add(Rule::InspectConfirmedRetries, t.confirmed_retries as u64);
        }
        // Unknown outcomes invalidate the rate rule; never treat them as success.
        if t.attempts >= MIN_SAMPLE && t.unknown_outcomes == 0 && t.failures * 10 >= t.attempts {
            add(Rule::InvestigateFailures, t.failures as u64);
        }
        if t.attempts >= MIN_SAMPLE
            && let (Some(p50), Some(p95)) = (m.p50_ms, m.p95_ms)
            && p95 >= MIN_TAIL_MS
            && p95 > p50
            && p95 / 2 >= p50
        {
            add(Rule::InvestigateLatencyTail, p95);
        }
        // Cost comparison needs complete estimate coverage and one exact
        // reported identity/profile group, not an inferred alternative model.
        if t.attempts >= MIN_SAMPLE
            && t.known == t.attempts
            && m.costs.groups.len() == 1
            && m.costs
                .groups
                .keys()
                .all(|g| g.provider.is_some() && g.model.is_some() && g.profile.is_some())
            && let Some(cost) = t.known_cost.filter(|cost| *cost > 0)
        {
            add(Rule::BenchmarkModelCost, cost);
        }
    }
    candidates.sort_by(|a, b| {
        a.rule
            .cmp(&b.rule)
            .then_with(|| b.observed_signal.cmp(&a.observed_signal))
            .then_with(|| a.site.id.cmp(&b.site.id))
    });
    candidates
}
