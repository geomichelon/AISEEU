//! SPDX-License-Identifier: Apache-2.0
use super::*;
use aiseeu_domain::{Observation, Outcome};

const OID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const CATALOG: &str =
    "aiseeu-pricing-v1|fixture-v1|synthetic|0|1000\ngoogle|gemini-fixture|text|-|500000|1500000|-";

fn scope() -> Scope {
    Scope {
        project: "pilot".into(),
        revision: OID.into(),
    }
}

fn scan() -> CodeScan {
    CodeScan {
        scope: scope(),
        files: vec!["retry.go".into()],
        unmarked_invocations: 0,
        candidates: vec![GoCandidate {
            callsite: "generate".into(),
            relative_path: "retry.go".into(),
            blob: OID.into(),
            marker_line: 8,
            method: Some("GenerateContent".into()),
            invocation_line: Some(9),
            loop_line: Some(6),
            timeout_line: Some(7),
        }],
    }
}

fn event() -> RuntimeEvidence {
    RuntimeEvidence {
        observation: Observation {
            scope: scope(),
            source: "otlp-http".into(),
            event_id: "e1".into(),
            attempt_id: "a1".into(),
            operation_id: "op".into(),
            retry_of: None,
            started_ms: 10,
            duration_ms: 5,
            outcome: Outcome::Timeout,
            callsite: "generate".into(),
            cost: None,
        },
        provider: Some("google".into()),
        requested_model: Some("gemini-fixture".into()),
        input_tokens: Some(1),
        output_tokens: Some(1),
        pricing_profile: Some("text".into()),
        image_resolution: None,
        output_images: None,
        output_text_tokens: None,
    }
}

#[test]
fn no_link_ambiguity_and_missing_policy_are_explicit() {
    let s = scan();
    assert_eq!(resolve(&s, &scope(), "missing"), Ok(Link::Missing));
    let mut incomplete = s.clone();
    incomplete.candidates[0].timeout_line = None;
    assert_eq!(
        resolve(&incomplete, &scope(), "generate"),
        Ok(Link::Incomplete)
    );
    let mut duplicate = s.clone();
    duplicate.candidates.push(duplicate.candidates[0].clone());
    assert_eq!(
        resolve(&duplicate, &scope(), "generate"),
        Ok(Link::Ambiguous)
    );
    let mut foreign = scope();
    foreign.revision = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into();
    assert_eq!(
        resolve(&s, &foreign, "generate"),
        Err(EvidenceError::ScopeMismatch)
    );
}

#[test]
fn priced_runtime_finding_links_timeout_retry_and_code() {
    let c = Catalog::parse(CATALOG).unwrap();
    let first = event();
    let mut second = first.clone();
    second.observation.event_id = "e2".into();
    second.observation.attempt_id = "a2".into();
    second.observation.retry_of = Some("a1".into());
    second.observation.started_ms = 20;
    second.observation.outcome = Outcome::Success;
    let (link, result) =
        analyze(&scan(), &scope(), "generate", &[first.clone(), second], &c).unwrap();
    assert!(matches!(link, Link::Matched(_)));
    let finding = result.unwrap();
    assert_eq!(finding.attempts, 2);
    assert_eq!(finding.timeout_retries, 1);
    assert_eq!(finding.known_cost_usd_micros, Some(4));
    assert_eq!(finding.retry_cost_usd_micros, Some(2));
    assert_eq!(finding.code.line, 9);
    assert_eq!(first.observation.cost, None);
}

#[test]
fn no_observed_attempts_or_ambiguous_source_no_finding() {
    let c = Catalog::parse(CATALOG).unwrap();
    assert!(
        analyze(&scan(), &scope(), "generate", &[], &c)
            .unwrap()
            .1
            .is_none()
    );
    let mut duplicate = scan();
    duplicate.candidates.push(duplicate.candidates[0].clone());
    assert!(
        analyze(&duplicate, &scope(), "generate", &[event()], &c)
            .unwrap()
            .1
            .is_none()
    );
    let mut e = event();
    e.observation.scope.project = "different".into();
    assert!(analyze(&scan(), &scope(), "generate", &[e], &c).is_err());
}
