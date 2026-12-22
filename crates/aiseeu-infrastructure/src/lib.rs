//! SPDX-License-Identifier: Apache-2.0
//! Local adapters: synthetic demo and bounded volatile runtime ingestion.

pub mod lexical_instrumentation;
pub mod memory;
pub mod sqlite;
pub mod structural_instrumentation;
pub mod team;

use aiseeu_application::IngestError;
use aiseeu_domain::{RuntimeEvidence, valid_identifier};

fn validate_runtime(event: &RuntimeEvidence, scope: &Scope) -> Result<(), IngestError> {
    if &event.observation.scope != scope
        || event.observation.validate().is_err()
        || [
            &event.provider,
            &event.requested_model,
            &event.pricing_profile,
            &event.image_resolution,
        ]
        .iter()
        .any(|v| v.as_deref().is_some_and(|s| !valid_identifier(s)))
    {
        return Err(IngestError::Invalid);
    }
    Ok(())
}

use aiseeu_application::EvidenceSource;
use aiseeu_domain::{
    CodeEvidence, EstimatedCost, EvidenceError, EvidenceSet, Observation, Outcome, Scope,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct SyntheticSource;

pub fn demo_scope() -> Scope {
    Scope {
        project: "synthetic-demo".into(),
        revision: "fixture-rev-1".into(),
    }
}

impl EvidenceSource for SyntheticSource {
    fn load(&self, scope: &Scope) -> Result<EvidenceSet, EvidenceError> {
        if scope != &demo_scope() {
            return Err(EvidenceError::ScopeMismatch);
        }
        let mut observations = Vec::new();
        for (event, operation, attempt, parent, time, outcome, cost) in [
            ("e1", "o1", "a1", None, 0, Outcome::Timeout, Some(10_000)),
            (
                "e2",
                "o1",
                "a2",
                Some("a1"),
                100,
                Outcome::Success,
                Some(10_000),
            ),
            ("e3", "o2", "a3", None, 200, Outcome::Success, None),
        ] {
            observations.push(Observation {
                scope: scope.clone(),
                source: "synthetic-fixture".into(),
                event_id: event.into(),
                operation_id: operation.into(),
                attempt_id: attempt.into(),
                retry_of: parent.map(str::to_owned),
                started_ms: time,
                duration_ms: 50,
                callsite: "generate".into(),
                outcome,
                cost: cost.map(|usd_micros| EstimatedCost {
                    usd_micros,
                    catalog_version: "invented-demo-price-v1".into(),
                }),
            });
        }
        Ok(EvidenceSet {
            observations,
            code: CodeEvidence {
                scope: scope.clone(),
                evidence_id: "fixture-code-1".into(),
                callsite: "generate".into(),
                relative_path: "rounds.go".into(),
                line: 212,
                policy_path: "gateway.go".into(),
                policy_line: 88,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_application::inspect;

    #[test]
    fn fixture_exercises_application_port() {
        let f = inspect(&SyntheticSource, &demo_scope()).unwrap();
        assert_eq!(f.attempts, 3);
        assert_eq!(f.timeout_retries, 1);
        assert_eq!(f.known_cost_attempts, 2);
        assert_eq!(f.known_cost_usd_micros, Some(20_000));
        assert_eq!(f.retry_cost_usd_micros, Some(10_000));
        assert_eq!(f.evidence_ids, ["e1", "e2", "e3"]);
    }

    #[test]
    fn foreign_project_cannot_load_fixture() {
        let mut scope = demo_scope();
        scope.project = "foreign".into();
        assert_eq!(
            SyntheticSource.load(&scope),
            Err(EvidenceError::ScopeMismatch)
        );
    }
}
