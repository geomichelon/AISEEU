//! Synthetic executable acceptance for A6-03; no I/O, inference or credentials.
use aiseeu_application::{
    evaluation::{Cache, Cell, Outcome},
    quality_gates::*,
};

fn fixture(n: usize) -> (Run, Run, Manifest, Policy) {
    let make = |run: &str, hash: &str| Run {
        project: "pilot".into(),
        revision: format!("rev-{run}"),
        run_id: run.into(),
        projection_sha256: hash.repeat(64),
        configurations: vec!["config".into()],
        tests: (0..n as u64).collect(),
        cells: (0..n)
            .map(|i| Cell {
                configuration: "config".into(),
                test_idx: i as u64,
                outcome: Outcome::Pass,
                cache: Cache::Fresh,
                score_ppm: Some(1_000_000),
                latency_us: Some(100),
                reported_cost_micros: Some(100),
            })
            .collect(),
    };
    let b = make("baseline", "a");
    let c = make("candidate", "b");
    let bind = |r: &Run| RunBinding {
        revision: r.revision.clone(),
        run_id: r.run_id.clone(),
        configuration: "config".into(),
        projection_sha256: r.projection_sha256.clone(),
        test_conditions_sha256: "c".repeat(64),
        grade_conditions_sha256: "d".repeat(64),
        sampling_conditions_sha256: "e".repeat(64),
    };
    let m = Manifest {
        project: "pilot".into(),
        baseline: bind(&b),
        candidate: bind(&c),
        owner_reviewed_equivalence: true,
        estimate_basis: "reviewed-estimate-v1".into(),
        pairs: (0..n)
            .map(|i| CasePair {
                case_id: format!("case-{i:05}"),
                baseline_test_idx: i as u64,
                candidate_test_idx: i as u64,
            })
            .collect(),
    };
    let metric = || {
        Some(MetricPolicy {
            minimum_pairs: 1,
            minimum_coverage_ppm: 1_000_000,
            maximum_increase_ppm: 0,
            maximum_candidate: None,
        })
    };
    let p = Policy {
        id: "synthetic-policy".into(),
        version: 1,
        minimum_cases: 1,
        minimum_candidate_success_ppm: 900_000,
        maximum_success_drop_ppm: 100_000,
        latency: metric(),
        estimated_cost: metric(),
    };
    (b, c, m, p)
}

#[test]
fn a603_01_rejects_quality_and_uses_inclusive_boundaries() {
    let (mut b, mut c, m, p) = fixture(100);
    for row in &mut b.cells[95..] {
        row.outcome = Outcome::AssertionFailure;
    }
    for row in &mut c.cells[88..] {
        row.outcome = Outcome::AssertionFailure;
    }
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::Failed);
    assert_eq!(d.success.candidate, Some(880_000));
    assert_eq!(d.success.reasons, vec!["quality_below_minimum"]);
    c.cells[88].outcome = Outcome::Pass;
    c.cells[89].outcome = Outcome::Pass;
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap().status,
        Status::Passed
    );
}
#[test]
fn a603_02_equivalent_workload_passes_and_reordering_is_deterministic() {
    let (mut b, mut c, mut m, p) = fixture(100);
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::Passed);
    assert!(d.success.evidence_preview_truncated);
    assert_eq!(d.success.evidence_case_ids.len(), 32);
    b.cells.reverse();
    c.cells.reverse();
    b.tests.reverse();
    c.tests.reverse();
    m.pairs.reverse();
    assert_eq!(evaluate(&b, &c, &m, &p, true).unwrap(), d);
    assert_eq!(d.status.exit_code(), 0);
}
#[test]
fn a603_03_missing_required_metrics_never_become_zero() {
    let (b, mut c, m, p) = fixture(2);
    for row in &mut c.cells {
        row.latency_us = None;
        row.reported_cost_micros = None;
    }
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::InsufficientEvidence);
    assert_eq!(d.latency.unwrap().candidate, None);
    assert_eq!(d.estimated_cost.unwrap().candidate, None);
    assert_eq!(d.status.exit_code(), 2);
}
#[test]
fn a603_04_scope_review_and_complete_pairing_are_mandatory() {
    let (b, c, mut m, p) = fixture(2);
    assert_eq!(
        evaluate(&b, &c, &m, &p, false).unwrap_err(),
        GateError("unreviewed_equivalence")
    );
    m.owner_reviewed_equivalence = false;
    assert!(evaluate(&b, &c, &m, &p, true).is_err());
    m.owner_reviewed_equivalence = true;
    m.candidate.grade_conditions_sha256 = "f".repeat(64);
    assert!(evaluate(&b, &c, &m, &p, true).is_err());
    m.candidate.grade_conditions_sha256 = m.baseline.grade_conditions_sha256.clone();
    m.pairs.pop();
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap_err(),
        GateError("incomplete_pairing")
    );
}
#[test]
fn a603_05_latency_uses_the_same_fresh_nonerror_pairs_and_cost_has_coverage() {
    let (mut b, mut c, m, mut p) = fixture(4);
    b.cells[0].cache = Cache::Cached;
    c.cells[1].cache = Cache::Unknown;
    c.cells[2].outcome = Outcome::Error;
    c.cells[2].score_ppm = None;
    b.cells[3].latency_us = Some(100);
    c.cells[3].latency_us = Some(100);
    p.minimum_candidate_success_ppm = 0;
    p.maximum_success_drop_ppm = 1_000_000;
    p.latency.as_mut().unwrap().minimum_coverage_ppm = 250_000;
    c.cells[0].reported_cost_micros = None;
    b.cells[1].reported_cost_micros = None;
    p.estimated_cost.as_mut().unwrap().minimum_coverage_ppm = 500_000;
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::Passed);
    let latency = d.latency.unwrap();
    assert_eq!(latency.eligible_pairs, 1);
    assert_eq!(latency.baseline, Some(100));
    assert_eq!(latency.evidence_case_ids, vec!["case-00003"]);
    let costs = d.estimated_cost.unwrap();
    assert_eq!(costs.eligible_pairs, 2);
    assert_eq!(costs.baseline, Some(200));
    assert_eq!(costs.candidate, Some(200));
    assert_eq!(d.success.candidate, Some(750_000));
}
#[test]
fn a603_06_known_failure_has_precedence_over_other_missing_evidence() {
    let (b, mut c, m, p) = fixture(100);
    for row in &mut c.cells[88..] {
        row.outcome = Outcome::AssertionFailure;
    }
    for row in &mut c.cells {
        row.latency_us = None;
    }
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::Failed);
    assert_eq!(d.latency.unwrap().status, Status::InsufficientEvidence);
    assert_eq!(d.status.exit_code(), 1);
}
#[test]
fn a603_07_invalid_values_and_duplicate_pairs_precede_known_failures() {
    let (b, mut c, mut m, p) = fixture(2);
    c.cells[0].outcome = Outcome::AssertionFailure;
    c.cells[0].reported_cost_micros = Some(u64::MAX);
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap_err(),
        GateError("invalid_evaluation_grid")
    );
    c.cells[0].reported_cost_micros = Some(100);
    m.pairs[1].case_id = m.pairs[0].case_id.clone();
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap_err(),
        GateError("duplicate_or_invalid_pair_identity")
    );
}
#[test]
fn zero_known_estimate_and_zero_baseline_are_not_unknown_or_division_by_zero() {
    let (mut b, mut c, m, p) = fixture(2);
    for row in b.cells.iter_mut().chain(c.cells.iter_mut()) {
        row.reported_cost_micros = Some(0);
    }
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.estimated_cost.unwrap().baseline, Some(0));
    assert_eq!(d.status, Status::Passed);
    c.cells[0].reported_cost_micros = Some(1);
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap().status,
        Status::Failed
    );
}
#[test]
fn nearest_rank_checked_units_and_metric_threshold_equality() {
    let (mut b, mut c, m, mut p) = fixture(20);
    for (i, (b, c)) in b.cells.iter_mut().zip(c.cells.iter_mut()).enumerate() {
        b.latency_us = Some(i as u64 + 1);
        c.latency_us = Some(i as u64 + 1);
    }
    p.latency.as_mut().unwrap().maximum_candidate = Some(19);
    assert_eq!(
        evaluate(&b, &c, &m, &p, true)
            .unwrap()
            .latency
            .unwrap()
            .candidate,
        Some(19)
    );
    p.latency.as_mut().unwrap().maximum_candidate = Some(18);
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap().status,
        Status::Failed
    );
    p.version = 2;
    assert_eq!(
        evaluate(&b, &c, &m, &p, true).unwrap_err(),
        GateError("invalid_policy")
    );
}
#[test]
fn insufficient_own_latency_coverage_cannot_claim_a_comparable_latency_failure() {
    let (b, mut c, m, p) = fixture(2);
    c.cells[0].latency_us = Some(1000);
    c.cells[1].latency_us = None;
    let d = evaluate(&b, &c, &m, &p, true).unwrap();
    assert_eq!(d.status, Status::InsufficientEvidence);
}
