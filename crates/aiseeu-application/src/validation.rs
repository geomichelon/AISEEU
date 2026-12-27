//! SPDX-License-Identifier: Apache-2.0
//! Offline, owner-reviewed paired benchmark decisions; no deployment claims.
use crate::recommendations::{MIN_SAMPLE, Rule};
use aiseeu_domain::{EvidenceError, valid_identifier};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Measurement {
    pub fresh: Option<bool>,
    pub quality_pass: Option<bool>,
    pub terminal_error: Option<bool>,
    pub attempts: Option<u64>,
    pub failed_attempts: Option<u64>,
    pub retries: Option<u64>,
    pub latency_ms: Option<u64>,
    pub estimated_cost_micros: Option<u64>,
}

impl Measurement {
    fn validate(&self) -> Result<(), EvidenceError> {
        if self.attempts.is_some_and(|n| n == 0 || n > 100)
            || self.failed_attempts.is_some_and(|n| n > 100)
            || self.retries.is_some_and(|n| n >= 100)
            || self
                .attempts
                .zip(self.failed_attempts)
                .is_some_and(|(a, f)| f > a)
            || self.attempts.zip(self.retries).is_some_and(|(a, r)| r >= a)
            || self.latency_ms.is_some_and(|n| n > 86_400_000)
            || self
                .estimated_cost_micros
                .is_some_and(|n| n > 1_000_000_000_000)
            || (self.terminal_error == Some(true) && self.quality_pass == Some(true))
            || (self.terminal_error == Some(true) && self.failed_attempts == Some(0))
        {
            return Err(EvidenceError::Invalid("benchmark measurement"));
        }
        Ok(())
    }

    fn complete(&self) -> bool {
        self.fresh == Some(true)
            && self.quality_pass.is_some()
            && self.terminal_error.is_some()
            && self.attempts.is_some()
            && self.failed_attempts.is_some()
            && self.retries.is_some()
            && self.latency_ms.is_some()
            && self.estimated_cost_micros.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub id: String,
    pub baseline: Measurement,
    pub candidate: Measurement,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub quality_passes: usize,
    pub terminal_errors: usize,
    pub attempts: u64,
    pub failed_attempts: u64,
    pub retries: u64,
    pub p95_ms: u64,
    pub estimated_cost_micros: u64,
}

fn summarize<'a>(rows: impl Iterator<Item = &'a Measurement>) -> Summary {
    // Called only for complete nonempty data within validated numeric bounds.
    let mut result = Summary {
        quality_passes: 0,
        terminal_errors: 0,
        attempts: 0,
        failed_attempts: 0,
        retries: 0,
        p95_ms: 0,
        estimated_cost_micros: 0,
    };
    let mut times = Vec::new();
    for m in rows {
        result.quality_passes += usize::from(m.quality_pass == Some(true));
        result.terminal_errors += usize::from(m.terminal_error == Some(true));
        result.attempts += m.attempts.unwrap_or_default();
        result.failed_attempts += m.failed_attempts.unwrap_or_default();
        result.retries += m.retries.unwrap_or_default();
        result.estimated_cost_micros += m.estimated_cost_micros.unwrap_or_default();
        times.push(m.latency_ms.unwrap_or_default());
    }
    times.sort_unstable();
    result.p95_ms = times[(times.len() * 95).div_ceil(100) - 1];
    result
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decision {
    pub status: &'static str,
    pub reasons: Vec<&'static str>,
    pub complete_pairs: usize,
    pub baseline: Option<Summary>,
    pub candidate: Option<Summary>,
    pub quality_regressions: Option<usize>,
}

/// Fixed conservative policy: at least 20 distinct, fresh paired cases,
/// complete metrics, no guardrail regressions, strict objective improvement.
/// The input is a claimed matched workload, not independently attested data.
pub fn validate(rule: Rule, pairs: &[Pair]) -> Result<Decision, EvidenceError> {
    if pairs.len() > 5_000 {
        return Err(EvidenceError::Invalid("benchmark pair limit"));
    }
    let mut ids = BTreeSet::new();
    let mut complete_pairs = 0;
    for pair in pairs {
        if !valid_identifier(&pair.id) {
            return Err(EvidenceError::Invalid("benchmark case identity"));
        }
        if !ids.insert(&pair.id) {
            return Err(EvidenceError::DuplicateConflict);
        }
        pair.baseline.validate()?;
        pair.candidate.validate()?;
        complete_pairs += usize::from(pair.baseline.complete() && pair.candidate.complete());
    }
    let mut reasons = Vec::new();
    if pairs.len() < MIN_SAMPLE {
        reasons.push("insufficient_sample");
    }
    if complete_pairs != pairs.len() {
        reasons.push("incomplete_or_nonfresh_measurements");
    }
    if !reasons.is_empty() {
        return Ok(Decision {
            status: "insufficient_evidence",
            reasons,
            complete_pairs,
            baseline: None,
            candidate: None,
            quality_regressions: None,
        });
    }
    let baseline = summarize(pairs.iter().map(|p| &p.baseline));
    let candidate = summarize(pairs.iter().map(|p| &p.candidate));
    let quality_regressions = pairs
        .iter()
        .filter(|p| {
            p.baseline.quality_pass == Some(true) && p.candidate.quality_pass == Some(false)
        })
        .count();
    if candidate.quality_passes == 0 {
        reasons.push("no_candidate_quality_pass");
    }
    if quality_regressions > 0 {
        reasons.push("paired_quality_regression");
    }
    if candidate.terminal_errors > baseline.terminal_errors {
        reasons.push("terminal_errors_increased");
    }
    if candidate.failed_attempts > baseline.failed_attempts
        || u128::from(candidate.failed_attempts) * u128::from(baseline.attempts)
            > u128::from(baseline.failed_attempts) * u128::from(candidate.attempts)
    {
        reasons.push("attempt_failures_increased");
    }
    if candidate.retries > baseline.retries {
        reasons.push("retries_increased");
    }
    if candidate.p95_ms > baseline.p95_ms {
        reasons.push("latency_p95_increased");
    }
    if candidate.estimated_cost_micros > baseline.estimated_cost_micros {
        reasons.push("estimated_cost_increased");
    }
    let improved = match rule {
        Rule::InspectConfirmedRetries => candidate.retries < baseline.retries,
        Rule::InvestigateFailures => candidate.failed_attempts < baseline.failed_attempts,
        Rule::InvestigateLatencyTail => candidate.p95_ms < baseline.p95_ms,
        Rule::BenchmarkModelCost => {
            candidate.estimated_cost_micros < baseline.estimated_cost_micros
        }
    };
    if !improved {
        reasons.push("objective_not_improved");
    }
    Ok(Decision {
        status: if reasons.is_empty() {
            "supported_in_reviewed_benchmark"
        } else {
            "refuted_by_benchmark_policy"
        },
        reasons,
        complete_pairs,
        baseline: Some(baseline),
        candidate: Some(candidate),
        quality_regressions: Some(quality_regressions),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(i: usize) -> Pair {
        let baseline = Measurement {
            fresh: Some(true),
            quality_pass: Some(true),
            terminal_error: Some(false),
            attempts: Some(2),
            failed_attempts: Some(1),
            retries: Some(1),
            latency_ms: Some(2000),
            estimated_cost_micros: Some(100),
        };
        let candidate = Measurement {
            attempts: Some(1),
            failed_attempts: Some(0),
            retries: Some(0),
            latency_ms: Some(1000),
            estimated_cost_micros: Some(80),
            ..baseline.clone()
        };
        Pair {
            id: format!("case-{i}"),
            baseline,
            candidate,
        }
    }

    #[test]
    fn only_complete_paired_improvements_support_a_recommendation() {
        let mut rows: Vec<_> = (0..20).map(pair).collect();
        for rule in [
            Rule::InspectConfirmedRetries,
            Rule::InvestigateFailures,
            Rule::InvestigateLatencyTail,
            Rule::BenchmarkModelCost,
        ] {
            assert_eq!(
                validate(rule, &rows).unwrap().status,
                "supported_in_reviewed_benchmark"
            );
        }
        let decision = validate(Rule::BenchmarkModelCost, &rows).unwrap();
        rows.reverse();
        assert_eq!(decision, validate(Rule::BenchmarkModelCost, &rows).unwrap());
        assert_eq!(
            validate(Rule::BenchmarkModelCost, &rows[..19])
                .unwrap()
                .status,
            "insufficient_evidence"
        );
        rows[0].candidate.estimated_cost_micros = None;
        assert_eq!(
            validate(Rule::BenchmarkModelCost, &rows).unwrap().status,
            "insufficient_evidence"
        );
        rows[0].candidate.estimated_cost_micros = Some(80);
        rows[0].candidate.fresh = Some(false);
        assert_eq!(
            validate(Rule::BenchmarkModelCost, &rows).unwrap().status,
            "insufficient_evidence"
        );
        rows[0].candidate.fresh = Some(true);
        rows[0].candidate.quality_pass = Some(false);
        let result = validate(Rule::BenchmarkModelCost, &rows).unwrap();
        assert_eq!(result.status, "refuted_by_benchmark_policy");
        assert_eq!(result.quality_regressions, Some(1));
        rows[0].candidate.quality_pass = Some(true);
        for row in &mut rows {
            row.candidate = row.baseline.clone();
        }
        let result = validate(Rule::BenchmarkModelCost, &rows).unwrap();
        assert_eq!(result.reasons, vec!["objective_not_improved"]);
        rows[0].candidate.retries = Some(2);
        assert!(validate(Rule::BenchmarkModelCost, &rows).is_err());
        rows[0].candidate.retries = Some(1);
        rows[0].id = rows[1].id.clone();
        assert!(validate(Rule::BenchmarkModelCost, &rows).is_err());
    }
}
