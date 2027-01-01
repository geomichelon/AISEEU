//! SPDX-License-Identifier: Apache-2.0
//! Application use case and source port: the domain never depends on adapters.

pub mod billing;
pub mod callsites;
pub mod code;
pub mod discovery;
pub mod evaluation;
pub mod instrumentation;
pub mod pricing;
pub mod recommendations;
pub mod replicate;
pub mod validation;

use aiseeu_domain::{EvidenceError, EvidenceSet, Finding, Observation, Outcome, Scope};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OBSERVATIONS: usize = 10_000;

/// Initial synchronous, single-source port. Network/paging contracts come later.
pub trait EvidenceSource {
    fn load(&self, scope: &Scope) -> Result<EvidenceSet, EvidenceError>;
}

pub fn inspect(source: &impl EvidenceSource, scope: &Scope) -> Result<Finding, EvidenceError> {
    scope.validate()?;
    correlate(source.load(scope)?, scope)
}

/// Atomic, bounded runtime ingestion boundary. Implementations must not retain
/// raw transport payloads, and must distinguish duplicate replay from conflict.
pub trait RuntimeSink: Send + Sync {
    fn append(
        &self,
        events: Vec<aiseeu_domain::RuntimeEvidence>,
    ) -> Result<AppendSummary, IngestError>;
    fn count(&self) -> Result<usize, IngestError>;
    fn storage_mode(&self) -> &'static str {
        "volatile"
    }
}

/// Bounded snapshot of normalized runtime evidence for the exact scope.
pub trait RuntimeSource {
    fn load_runtime(
        &self,
        scope: &Scope,
    ) -> Result<Vec<aiseeu_domain::RuntimeEvidence>, IngestError>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppendSummary {
    pub inserted: usize,
    pub duplicates: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngestError {
    Invalid,
    Conflict,
    Capacity,
    Unavailable,
}

/// Correlates a single explicit callsite and revision. A code location is not
/// proof of causation. Overlapping multi-source imports are not implemented.
pub fn correlate(set: EvidenceSet, scope: &Scope) -> Result<Finding, EvidenceError> {
    scope.validate()?;
    set.code.validate()?;
    if &set.code.scope != scope {
        return Err(EvidenceError::ScopeMismatch);
    }
    if set.observations.len() > MAX_OBSERVATIONS {
        return Err(EvidenceError::Invalid("observation limit"));
    }

    let mut events: BTreeMap<&str, &Observation> = BTreeMap::new();
    let mut attempts: BTreeMap<&str, &Observation> = BTreeMap::new();
    let mut sources = BTreeSet::new();
    for event in &set.observations {
        event.validate()?;
        if &event.scope != scope || event.callsite != set.code.callsite {
            return Err(EvidenceError::ScopeMismatch);
        }
        sources.insert(event.source.as_str());
        if sources.len() > 1 {
            return Err(EvidenceError::Invalid("mixed sources"));
        }
        if let Some(previous) = events.get(event.event_id.as_str()) {
            if *previous != event {
                return Err(EvidenceError::DuplicateConflict);
            }
            continue;
        }
        if attempts.insert(&event.attempt_id, event).is_some() {
            return Err(EvidenceError::DuplicateConflict);
        }
        events.insert(&event.event_id, event);
    }

    let mut finding = Finding {
        scope: scope.clone(),
        code: set.code,
        attempts: attempts.len() as u64,
        confirmed_retries: 0,
        timeout_retries: 0,
        unresolved_retry_links: 0,
        known_cost_attempts: 0,
        known_cost_usd_micros: None,
        retry_cost_usd_micros: None,
        evidence_ids: Vec::new(),
        catalog_versions: Vec::new(),
    };
    let mut catalogs = BTreeSet::new();

    for event in events.values() {
        finding.evidence_ids.push(event.event_id.clone());

        // A parent is valid only if it precedes the child in the same logical
        // operation. Strict time order prevents cycles; absent links stay unknown.
        let parent = event
            .retry_of
            .as_deref()
            .and_then(|id| attempts.get(id).copied())
            .filter(|p| {
                p.operation_id == event.operation_id
                    && p.started_ms < event.started_ms
                    && p.started_ms + p.duration_ms <= event.started_ms
            });
        if let Some(parent) = parent {
            finding.confirmed_retries += 1;
            if parent.outcome == Outcome::Timeout {
                finding.timeout_retries += 1;
            }
        } else if event.retry_of.is_some() {
            finding.unresolved_retry_links += 1;
        }

        if let Some(cost) = &event.cost {
            finding.known_cost_attempts += 1;
            add_cost(&mut finding.known_cost_usd_micros, cost.usd_micros)?;
            catalogs.insert(cost.catalog_version.clone());
            if parent.is_some() {
                add_cost(&mut finding.retry_cost_usd_micros, cost.usd_micros)?;
            }
        }
    }
    finding.catalog_versions = catalogs.into_iter().collect();
    Ok(finding)
}

fn add_cost(total: &mut Option<u64>, amount: u64) -> Result<(), EvidenceError> {
    *total = Some(
        total
            .unwrap_or(0)
            .checked_add(amount)
            .ok_or(EvidenceError::Overflow)?,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_domain::{CodeEvidence, EstimatedCost};

    fn scope() -> Scope {
        Scope {
            project: "synthetic".into(),
            revision: "rev-1".into(),
        }
    }

    fn example() -> EvidenceSet {
        let original = Observation {
            scope: scope(),
            source: "synthetic-fixture".into(),
            event_id: "e1".into(),
            operation_id: "o1".into(),
            attempt_id: "a1".into(),
            retry_of: None,
            started_ms: 0,
            duration_ms: 10,
            outcome: Outcome::Timeout,
            callsite: "generate".into(),
            cost: Some(EstimatedCost {
                usd_micros: 20,
                catalog_version: "fixture-v1".into(),
            }),
        };
        let mut retry = original.clone();
        retry.event_id = "e2".into();
        retry.attempt_id = "a2".into();
        retry.started_ms = 20;
        retry.retry_of = Some("a1".into());
        retry.outcome = Outcome::Success;
        EvidenceSet {
            observations: vec![original, retry],
            code: CodeEvidence {
                scope: scope(),
                evidence_id: "code1".into(),
                callsite: "generate".into(),
                relative_path: "rounds.go".into(),
                line: 212,
                policy_path: "gateway.go".into(),
                policy_line: 88,
            },
        }
    }

    #[test]
    fn aggregates_confirmed_retries_and_exact_cost() {
        let f = correlate(example(), &scope()).unwrap();
        assert_eq!(f.attempts, 2);
        assert_eq!(f.confirmed_retries, 1);
        assert_eq!(f.timeout_retries, 1);
        assert_eq!(f.known_cost_usd_micros, Some(40));
        assert_eq!(f.retry_cost_usd_micros, Some(20));
    }

    #[test]
    fn replay_is_order_independent_and_exact_duplicates_are_idempotent() {
        let mut set = example();
        let expected = correlate(set.clone(), &scope()).unwrap();
        set.observations.push(set.observations[0].clone());
        set.observations.reverse();
        assert_eq!(correlate(set, &scope()).unwrap(), expected);
    }

    #[test]
    fn conflicting_events_and_attempts_are_rejected() {
        let mut set = example();
        let mut conflict = set.observations[0].clone();
        conflict.duration_ms += 1;
        set.observations.push(conflict);
        assert_eq!(
            correlate(set, &scope()),
            Err(EvidenceError::DuplicateConflict)
        );
        let mut set = example();
        set.observations[1].attempt_id = "a1".into();
        set.observations[1].retry_of = None;
        assert_eq!(
            correlate(set, &scope()),
            Err(EvidenceError::DuplicateConflict)
        );
    }

    #[test]
    fn mismatched_revision_is_rejected() {
        let mut set = example();
        set.observations[0].scope.revision = "old".into();
        assert_eq!(correlate(set, &scope()), Err(EvidenceError::ScopeMismatch));
    }

    #[test]
    fn unknown_parent_and_cross_operation_are_not_confirmed() {
        let mut set = example();
        set.observations[1].operation_id = "o2".into();
        let f = correlate(set, &scope()).unwrap();
        assert_eq!(f.confirmed_retries, 0);
        assert_eq!(f.unresolved_retry_links, 1);
        assert_eq!(f.retry_cost_usd_micros, None);
    }

    #[test]
    fn unknown_and_zero_are_distinct() {
        let mut set = example();
        set.observations[0].cost = None;
        set.observations[1].cost = None;
        let f = correlate(set.clone(), &scope()).unwrap();
        assert_eq!(f.known_cost_usd_micros, None);
        assert_eq!(f.known_cost_attempts, 0);
        set.observations[0].cost = Some(EstimatedCost {
            usd_micros: 0,
            catalog_version: "v1".into(),
        });
        let f = correlate(set, &scope()).unwrap();
        assert_eq!(f.known_cost_usd_micros, Some(0));
        assert_eq!(f.known_cost_attempts, 1);
    }

    #[test]
    fn overflow_does_not_wrap() {
        let mut set = example();
        set.observations[0].cost.as_mut().unwrap().usd_micros = u64::MAX;
        assert_eq!(correlate(set, &scope()), Err(EvidenceError::Overflow));
    }

    #[test]
    fn mixed_sources_are_rejected_until_overlap_can_be_resolved() {
        let mut set = example();
        set.observations[1].source = "another-source".into();
        assert_eq!(
            correlate(set, &scope()),
            Err(EvidenceError::Invalid("mixed sources"))
        );
    }
}

pub mod quality_gates;
