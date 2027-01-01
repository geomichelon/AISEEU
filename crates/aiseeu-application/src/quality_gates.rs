//! SPDX-License-Identifier: Apache-2.0
//! Deterministic, offline cross-run gates over owner-reviewed normalized evidence.
use crate::evaluation::{self, Cache, Cell, Outcome};
use aiseeu_domain::{Scope, valid_identifier};
use std::collections::{BTreeMap, BTreeSet};

const PPM: u64 = 1_000_000;
const MAX_CASES: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateError(pub &'static str);

pub struct Run {
    pub project: String,
    pub revision: String,
    pub run_id: String,
    pub projection_sha256: String,
    pub configurations: Vec<String>,
    pub tests: Vec<u64>,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug)]
pub struct RunBinding {
    pub revision: String,
    pub run_id: String,
    pub configuration: String,
    pub projection_sha256: String,
    pub test_conditions_sha256: String,
    pub grade_conditions_sha256: String,
    pub sampling_conditions_sha256: String,
}

#[derive(Clone, Debug)]
pub struct CasePair {
    pub case_id: String,
    pub baseline_test_idx: u64,
    pub candidate_test_idx: u64,
}

pub struct Manifest {
    pub project: String,
    pub baseline: RunBinding,
    pub candidate: RunBinding,
    pub owner_reviewed_equivalence: bool,
    pub estimate_basis: String,
    pub pairs: Vec<CasePair>,
}

#[derive(Clone, Debug)]
pub struct MetricPolicy {
    pub minimum_pairs: u64,
    pub minimum_coverage_ppm: u64,
    pub maximum_increase_ppm: u64,
    pub maximum_candidate: Option<u64>,
}

pub struct Policy {
    pub id: String,
    pub version: u64,
    pub minimum_cases: u64,
    pub minimum_candidate_success_ppm: u64,
    pub maximum_success_drop_ppm: u64,
    pub latency: Option<MetricPolicy>,
    pub estimated_cost: Option<MetricPolicy>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    InsufficientEvidence,
}

impl Status {
    pub fn id(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::InsufficientEvidence => "insufficient_evidence",
        }
    }
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Passed => 0,
            Self::Failed => 1,
            Self::InsufficientEvidence => 2,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Metric {
    pub baseline: Option<u64>,
    pub candidate: Option<u64>,
    pub candidate_minus_baseline: Option<i128>,
    pub eligible_pairs: usize,
    pub total_pairs: usize,
    pub coverage_ppm: u64,
    pub evidence_case_ids: Vec<String>,
    pub evidence_preview_truncated: bool,
    pub status: Status,
    pub reasons: Vec<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decision {
    pub status: Status,
    pub success: Metric,
    pub latency: Option<Metric>,
    pub estimated_cost: Option<Metric>,
    pub baseline_cached: usize,
    pub candidate_cached: usize,
    pub baseline_unknown_cache: usize,
    pub candidate_unknown_cache: usize,
}

pub fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn invalid(ok: bool, code: &'static str) -> Result<(), GateError> {
    if ok { Ok(()) } else { Err(GateError(code)) }
}

fn product(a: u64, b: u64) -> Result<u128, GateError> {
    u128::from(a)
        .checked_mul(u128::from(b))
        .ok_or(GateError("numeric_overflow"))
}

fn ppm(n: usize, denominator: usize) -> Result<u64, GateError> {
    let value = product(n as u64, PPM)? / denominator as u128;
    u64::try_from(value).map_err(|_| GateError("numeric_overflow"))
}

fn validate_policy(policy: &Policy) -> Result<(), GateError> {
    invalid(
        valid_identifier(&policy.id)
            && policy.version == 1
            && (1..=MAX_CASES).contains(&policy.minimum_cases)
            && policy.minimum_candidate_success_ppm <= PPM
            && policy.maximum_success_drop_ppm <= PPM,
        "invalid_policy",
    )?;
    for p in [policy.latency.as_ref(), policy.estimated_cost.as_ref()]
        .into_iter()
        .flatten()
    {
        invalid(
            (1..=MAX_CASES).contains(&p.minimum_pairs)
                && p.minimum_coverage_ppm <= PPM
                && p.maximum_increase_ppm <= i64::MAX as u64
                && p.maximum_candidate.is_none_or(|n| n <= i64::MAX as u64),
            "invalid_policy",
        )?;
    }
    Ok(())
}

fn validate_run(run: &Run, binding: &RunBinding, project: &str) -> Result<(), GateError> {
    Scope {
        project: run.project.clone(),
        revision: run.revision.clone(),
    }
    .validate()
    .map_err(|_| GateError("invalid_scope"))?;
    invalid(
        valid_identifier(&run.run_id)
            && run.project == project
            && run.revision == binding.revision
            && run.run_id == binding.run_id
            && run.projection_sha256 == binding.projection_sha256
            && valid_digest(&run.projection_sha256)
            && valid_identifier(&binding.configuration)
            && run.configurations.contains(&binding.configuration),
        "scope_or_binding_mismatch",
    )?;
    for digest in [
        &binding.test_conditions_sha256,
        &binding.grade_conditions_sha256,
        &binding.sampling_conditions_sha256,
    ] {
        invalid(valid_digest(digest), "invalid_conditions_digest")?;
    }
    evaluation::analyze(&run.configurations, &run.tests, &run.cells, None)
        .map_err(|_| GateError("invalid_evaluation_grid"))?;
    Ok(())
}

fn measured_metric(
    b: Option<u64>,
    c: Option<u64>,
    pairs: usize,
    total: usize,
    mut case_ids: Vec<String>,
) -> Result<Metric, GateError> {
    case_ids.sort();
    let evidence_preview_truncated = case_ids.len() > 32;
    case_ids.truncate(32);
    Ok(Metric {
        baseline: b,
        candidate: c,
        candidate_minus_baseline: b.zip(c).map(|(b, c)| i128::from(c) - i128::from(b)),
        eligible_pairs: pairs,
        total_pairs: total,
        coverage_ppm: ppm(pairs, total)?,
        evidence_case_ids: case_ids,
        evidence_preview_truncated,
        status: Status::Passed,
        reasons: Vec::new(),
    })
}

fn check_metric(
    mut metric: Metric,
    policy: &MetricPolicy,
    name: &'static str,
) -> Result<Metric, GateError> {
    // A metric below its own comparability minima is not a known violation.
    // A different, fully evaluated metric can still fail the overall gate.
    if metric.eligible_pairs < policy.minimum_pairs as usize
        || product(metric.eligible_pairs as u64, PPM)?
            < product(policy.minimum_coverage_ppm, metric.total_pairs as u64)?
        || metric.baseline.is_none()
        || metric.candidate.is_none()
    {
        metric.status = Status::InsufficientEvidence;
        metric.reasons.push("insufficient_comparable_coverage");
    } else if let Some((baseline, candidate)) = metric.baseline.zip(metric.candidate) {
        let increase = PPM
            .checked_add(policy.maximum_increase_ppm)
            .ok_or(GateError("numeric_overflow"))?;
        if product(candidate, PPM)? > product(baseline, increase)?
            || policy
                .maximum_candidate
                .is_some_and(|limit| candidate > limit)
        {
            metric.status = Status::Failed;
            metric.reasons.push(name);
        }
    }
    Ok(metric)
}

fn p95(values: &mut [u64]) -> Result<Option<u64>, GateError> {
    if values.is_empty() {
        return Ok(None);
    }
    values.sort_unstable();
    let rank = values
        .len()
        .checked_mul(95)
        .ok_or(GateError("numeric_overflow"))?
        .div_ceil(100);
    Ok(Some(values[rank - 1]))
}

/// Validation completes before any policy decision: invalid > failed > insufficient > passed.
/// Digests bind supplied bytes/conditions, not their truth or independent provenance.
pub fn evaluate(
    baseline: &Run,
    candidate: &Run,
    manifest: &Manifest,
    policy: &Policy,
    acknowledged: bool,
) -> Result<Decision, GateError> {
    validate_policy(policy)?;
    invalid(
        acknowledged && manifest.owner_reviewed_equivalence,
        "unreviewed_equivalence",
    )?;
    invalid(
        valid_identifier(&manifest.project) && valid_identifier(&manifest.estimate_basis),
        "invalid_manifest",
    )?;
    validate_run(baseline, &manifest.baseline, &manifest.project)?;
    validate_run(candidate, &manifest.candidate, &manifest.project)?;
    invalid(
        (baseline.revision.as_str(), baseline.run_id.as_str())
            != (candidate.revision.as_str(), candidate.run_id.as_str()),
        "same_run_identity",
    )?;
    invalid(
        manifest.baseline.test_conditions_sha256 == manifest.candidate.test_conditions_sha256
            && manifest.baseline.grade_conditions_sha256
                == manifest.candidate.grade_conditions_sha256
            && manifest.baseline.sampling_conditions_sha256
                == manifest.candidate.sampling_conditions_sha256,
        "incompatible_workload_conditions",
    )?;
    invalid(
        !manifest.pairs.is_empty() && manifest.pairs.len() <= MAX_CASES as usize,
        "invalid_pair_count",
    )?;
    let mut ids = BTreeSet::new();
    let mut btests = BTreeSet::new();
    let mut ctests = BTreeSet::new();
    for pair in &manifest.pairs {
        invalid(
            valid_identifier(&pair.case_id)
                && ids.insert(&pair.case_id)
                && btests.insert(pair.baseline_test_idx)
                && ctests.insert(pair.candidate_test_idx),
            "duplicate_or_invalid_pair_identity",
        )?;
    }
    invalid(
        btests == baseline.tests.iter().copied().collect()
            && ctests == candidate.tests.iter().copied().collect(),
        "incomplete_pairing",
    )?;
    let bgrid: BTreeMap<_, _> = baseline
        .cells
        .iter()
        .filter(|c| c.configuration == manifest.baseline.configuration)
        .map(|c| (c.test_idx, c))
        .collect();
    let cgrid: BTreeMap<_, _> = candidate
        .cells
        .iter()
        .filter(|c| c.configuration == manifest.candidate.configuration)
        .map(|c| (c.test_idx, c))
        .collect();
    let n = manifest.pairs.len();
    let (mut bpass, mut cpass, mut bcached, mut ccached, mut bunknown, mut cunknown) =
        (0, 0, 0, 0, 0, 0);
    let (mut blat, mut clat, mut latency_ids, mut cost_ids) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut bcost, mut ccost, mut costs) = (0u64, 0u64, 0usize);
    for pair in &manifest.pairs {
        let b = bgrid[&pair.baseline_test_idx];
        let c = cgrid[&pair.candidate_test_idx];
        bpass += usize::from(b.outcome == Outcome::Pass);
        cpass += usize::from(c.outcome == Outcome::Pass);
        bcached += usize::from(b.cache == Cache::Cached);
        ccached += usize::from(c.cache == Cache::Cached);
        bunknown += usize::from(b.cache == Cache::Unknown);
        cunknown += usize::from(c.cache == Cache::Unknown);
        if b.cache == Cache::Fresh
            && c.cache == Cache::Fresh
            && b.outcome != Outcome::Error
            && c.outcome != Outcome::Error
            && let Some((b, c)) = b.latency_us.zip(c.latency_us)
        {
            blat.push(b);
            clat.push(c);
            latency_ids.push(pair.case_id.clone());
        }
        if let Some((b, c)) = b.reported_cost_micros.zip(c.reported_cost_micros) {
            bcost = bcost.checked_add(b).ok_or(GateError("numeric_overflow"))?;
            ccost = ccost.checked_add(c).ok_or(GateError("numeric_overflow"))?;
            costs += 1;
            cost_ids.push(pair.case_id.clone());
        }
    }
    let mut success = measured_metric(
        Some(ppm(bpass, n)?),
        Some(ppm(cpass, n)?),
        n,
        n,
        manifest.pairs.iter().map(|p| p.case_id.clone()).collect(),
    )?;
    if product(cpass as u64, PPM)? < product(policy.minimum_candidate_success_ppm, n as u64)? {
        success.status = Status::Failed;
        success.reasons.push("quality_below_minimum");
    }
    if bpass > cpass
        && product((bpass - cpass) as u64, PPM)?
            > product(policy.maximum_success_drop_ppm, n as u64)?
    {
        success.status = Status::Failed;
        success.reasons.push("quality_regression_exceeded");
    }
    if n < policy.minimum_cases as usize {
        success.reasons.push("insufficient_cases");
        if success.status != Status::Failed {
            success.status = Status::InsufficientEvidence;
        }
    }
    let latency = policy
        .latency
        .as_ref()
        .map(|p| {
            check_metric(
                measured_metric(p95(&mut blat)?, p95(&mut clat)?, blat.len(), n, latency_ids)?,
                p,
                "latency_regression_exceeded",
            )
        })
        .transpose()?;
    let estimated_cost = policy
        .estimated_cost
        .as_ref()
        .map(|p| {
            check_metric(
                measured_metric(
                    (costs > 0).then_some(bcost),
                    (costs > 0).then_some(ccost),
                    costs,
                    n,
                    cost_ids,
                )?,
                p,
                "estimated_cost_regression_exceeded",
            )
        })
        .transpose()?;
    let states = [Some(&success), latency.as_ref(), estimated_cost.as_ref()];
    let status = if states.iter().flatten().any(|m| m.status == Status::Failed) {
        Status::Failed
    } else if states
        .iter()
        .flatten()
        .any(|m| m.status == Status::InsufficientEvidence)
    {
        Status::InsufficientEvidence
    } else {
        Status::Passed
    };
    Ok(Decision {
        status,
        success,
        latency,
        estimated_cost,
        baseline_cached: bcached,
        candidate_cached: ccached,
        baseline_unknown_cache: bunknown,
        candidate_unknown_cache: cunknown,
    })
}
