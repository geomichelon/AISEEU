//! SPDX-License-Identifier: Apache-2.0
use super::*;
use aiseeu_domain::Observation;

const FIXTURE: &str = "aiseeu-pricing-v1|fixture-v1|synthetic|0|1000\ngoogle|gemini-fixture|text|-|500000|1500000|-\ngoogle|gemini-fixture|image|2K|500000|1500000|100000\n";

fn scope() -> Scope {
    Scope {
        project: "pilot".into(),
        revision: "rev-1".into(),
    }
}

fn event() -> RuntimeEvidence {
    RuntimeEvidence {
        observation: Observation {
            scope: scope(),
            source: "otlp-http".into(),
            event_id: "e1".into(),
            operation_id: "op".into(),
            attempt_id: "a1".into(),
            retry_of: None,
            started_ms: 10,
            duration_ms: 5,
            outcome: Outcome::Timeout,
            callsite: "generate".into(),
            cost: None,
        },
        provider: Some("google".into()),
        requested_model: Some("gemini-fixture".into()),
        pricing_profile: Some("text".into()),
        input_tokens: Some(1),
        output_tokens: Some(1),
        image_resolution: None,
        output_images: None,
        output_text_tokens: None,
    }
}

#[test]
fn token_rounding_and_explicit_zero() {
    let c = Catalog::parse(FIXTURE).unwrap();
    let mut e = event();
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Known(EstimatedCost {
            usd_micros: 2,
            catalog_version: "fixture-v1".into()
        }))
    );
    e.input_tokens = Some(0);
    e.output_tokens = Some(0);
    assert!(matches!(
        c.estimate(&e),
        Ok(Estimate::Known(EstimatedCost { usd_micros: 0, .. }))
    ));
    e.output_tokens = Some(1);
    assert!(matches!(
        c.estimate(&e),
        Ok(Estimate::Known(EstimatedCost { usd_micros: 2, .. }))
    ));
}

#[test]
fn image_estimate_uses_disjoint_text_and_resolution_not_aggregate_tokens() {
    let c = Catalog::parse(FIXTURE).unwrap();
    let mut e = event();
    e.pricing_profile = Some("image".into());
    e.image_resolution = Some("2K".into());
    e.output_images = Some(2);
    e.output_text_tokens = Some(1);
    e.output_tokens = Some(10_000);
    assert!(matches!(
        c.estimate(&e),
        Ok(Estimate::Known(EstimatedCost {
            usd_micros: 200002,
            ..
        }))
    ));
    e.output_text_tokens = None;
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::MissingUsage))
    );
    e.image_resolution = Some("4K".into());
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::MissingPrice))
    );
}

#[test]
fn unknown_reasons_no_invented_prices() {
    let c = Catalog::parse(FIXTURE).unwrap();
    let mut e = event();
    e.pricing_profile = None;
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::MissingIdentity))
    );
    e.pricing_profile = Some("text".into());
    e.observation.started_ms = 1000;
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::OutsideValidity))
    );
    e.observation.started_ms = 10;
    e.output_images = Some(1);
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::IncompatibleUsage))
    );
    e.output_images = None;
    e.requested_model = Some("unmatched".into());
    assert_eq!(
        c.estimate(&e),
        Ok(Estimate::Unknown(UnknownReason::MissingPrice))
    );
}

#[test]
fn malformed_catalog_rejected() {
    for invalid in [
        "",
        "aiseeu-pricing-v1|v|source|10|1",
        "aiseeu-pricing-v1|v|source|0|100\ngoogle|m|p|-|1|2|3",
        "aiseeu-pricing-v1|v|source|0|100\ngoogle|m|p|-|0.5|2|-",
    ] {
        assert!(Catalog::parse(invalid).is_err());
    }
    assert!(Catalog::parse(&format!("{FIXTURE}google|gemini-fixture|text|-|1|2|-\n")).is_err());
    assert!(Catalog::parse(&"x".repeat(MAX_CATALOG_BYTES + 1)).is_err());
}

#[test]
fn checked_overflow_not_wrapped() {
    let c = Catalog::parse(&format!(
        "aiseeu-pricing-v1|v|source|0|100\ngoogle|gemini-fixture|text|-|{}|{}|-",
        u64::MAX,
        u64::MAX
    ))
    .unwrap();
    let mut e = event();
    e.input_tokens = Some(u64::MAX);
    e.output_tokens = Some(u64::MAX);
    assert_eq!(c.estimate(&e), Err(EvidenceError::Overflow));
}

#[test]
fn report_counts_retries_failures_unknowns_and_replay() {
    let c = Catalog::parse(FIXTURE).unwrap();
    let first = event();
    let mut second = first.clone();
    second.observation.event_id = "e2".into();
    second.observation.attempt_id = "a2".into();
    second.observation.started_ms = 20;
    second.observation.retry_of = Some("a1".into());
    second.observation.outcome = Outcome::Success;
    let mut third = second.clone();
    third.observation.event_id = "e3".into();
    third.observation.attempt_id = "a3".into();
    third.observation.retry_of = Some("missing".into());
    third.output_tokens = None;
    let report = summarize(
        &c,
        &scope(),
        &[second.clone(), third, first.clone(), first.clone()],
    )
    .unwrap();
    assert_eq!(report.total.attempts, 3);
    assert_eq!(report.total.known, 2);
    assert_eq!(report.total.known_cost, Some(4));
    assert_eq!(report.total.known_retry_cost, Some(2));
    assert_eq!(report.total.known_failure_cost, Some(2));
    assert_eq!(report.total.confirmed_retries, 1);
    assert_eq!(report.total.unresolved_retry_links, 1);
    assert_eq!(report.total.unknown[&UnknownReason::MissingUsage], 1);
    assert_eq!(report.groups.len(), 1);
    let mut conflict = first.clone();
    conflict.output_tokens = Some(2);
    assert!(matches!(
        summarize(&c, &scope(), &[first.clone(), conflict]),
        Err(EvidenceError::DuplicateConflict)
    ));
    let mut foreign = second;
    foreign.observation.scope.revision = "other".into();
    assert!(matches!(
        summarize(&c, &scope(), &[first, foreign]),
        Err(EvidenceError::ScopeMismatch)
    ));
}
