//! SPDX-License-Identifier: Apache-2.0
//! Provider-independent evaluation aggregation; no inference or persistence.

use aiseeu_domain::{EvidenceError, valid_identifier};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    AssertionFailure,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cache {
    Fresh,
    Cached,
    Unknown,
}

#[derive(Debug)]
pub struct Cell {
    pub configuration: String,
    pub test_idx: u64,
    pub outcome: Outcome,
    pub cache: Cache,
    pub score_ppm: Option<u64>,
    pub latency_us: Option<u64>,
    pub reported_cost_micros: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub passed: usize,
    pub assertion_failures: usize,
    pub errors: usize,
    pub cached: usize,
    pub unknown_cache: usize,
    pub scored: usize,
    pub score_mean_ppm: Option<u64>,
    pub fresh_latency_samples: usize,
    pub fresh_latency_p95_us: Option<u64>,
    pub known_cost_cells: usize,
    pub known_reported_cost_micros: Option<u64>,
}

#[derive(Debug)]
pub struct Comparison {
    pub candidate: String,
    pub cases: usize,
    pub baseline_only_pass: usize,
    pub candidate_only_pass: usize,
}

pub struct Evaluation {
    pub summaries: BTreeMap<String, Summary>,
    pub comparisons: Vec<Comparison>,
}

pub fn analyze(
    configurations: &[String],
    tests: &[u64],
    cells: &[Cell],
    baseline: Option<&str>,
) -> Result<Evaluation, EvidenceError> {
    let invalid = EvidenceError::Invalid("evaluation grid");
    if configurations.is_empty()
        || configurations.len() > 32
        || tests.is_empty()
        || tests.len() > 10_000
        || configurations.len() * tests.len() > 10_000
        || cells.len() != configurations.len() * tests.len()
    {
        return Err(invalid);
    }
    let ids: BTreeSet<_> = configurations.iter().map(String::as_str).collect();
    let test_ids: BTreeSet<_> = tests.iter().copied().collect();
    if ids.len() != configurations.len()
        || ids.iter().any(|id| !valid_identifier(id))
        || test_ids.len() != tests.len()
        || tests.iter().any(|&idx| idx >= 10_000)
        || baseline.is_some_and(|id| !ids.contains(id))
    {
        return Err(invalid);
    }
    let mut grid = BTreeMap::<&str, BTreeMap<u64, &Cell>>::new();
    for cell in cells {
        if !ids.contains(cell.configuration.as_str())
            || !test_ids.contains(&cell.test_idx)
            || cell.score_ppm.is_some_and(|n| n > 1_000_000)
            || (cell.outcome == Outcome::Error && cell.score_ppm.is_some())
            || cell.latency_us.is_some_and(|n| n > 86_400_000_000)
            || cell
                .reported_cost_micros
                .is_some_and(|n| n > 1_000_000_000_000)
        {
            return Err(invalid);
        }
        if grid
            .entry(&cell.configuration)
            .or_default()
            .insert(cell.test_idx, cell)
            .is_some()
        {
            return Err(EvidenceError::DuplicateConflict);
        }
    }
    let mut summaries = BTreeMap::new();
    for (&id, rows) in &grid {
        let mut summary = Summary::default();
        let mut score_sum = 0u64;
        let mut cost_sum = 0u64;
        let mut latencies = Vec::new();
        for cell in rows.values() {
            match cell.outcome {
                Outcome::Pass => summary.passed += 1,
                Outcome::AssertionFailure => summary.assertion_failures += 1,
                Outcome::Error => summary.errors += 1,
            }
            match cell.cache {
                Cache::Fresh => {
                    if cell.outcome != Outcome::Error
                        && let Some(latency) = cell.latency_us
                    {
                        latencies.push(latency);
                    }
                }
                Cache::Cached => summary.cached += 1,
                Cache::Unknown => summary.unknown_cache += 1,
            }
            if let Some(score) = cell.score_ppm {
                score_sum += score;
                summary.scored += 1;
            }
            if let Some(cost) = cell.reported_cost_micros {
                cost_sum = cost_sum.checked_add(cost).ok_or(EvidenceError::Overflow)?;
                summary.known_cost_cells += 1;
            }
        }
        summary.score_mean_ppm = score_sum.checked_div(summary.scored as u64);
        if summary.known_cost_cells != 0 {
            summary.known_reported_cost_micros = Some(cost_sum);
        }
        latencies.sort_unstable();
        summary.fresh_latency_samples = latencies.len();
        if !latencies.is_empty() {
            let rank = (latencies.len() * 95).div_ceil(100);
            summary.fresh_latency_p95_us = Some(latencies[rank - 1]);
        }
        summaries.insert(id.to_string(), summary);
    }
    let mut comparisons = Vec::new();
    if let Some(id) = baseline {
        let reference = &grid[id];
        for (&candidate, rows) in &grid {
            if candidate == id {
                continue;
            }
            let mut comparison = Comparison {
                candidate: candidate.into(),
                cases: tests.len(),
                baseline_only_pass: 0,
                candidate_only_pass: 0,
            };
            for (&test, cell) in rows {
                match (
                    reference[&test].outcome == Outcome::Pass,
                    cell.outcome == Outcome::Pass,
                ) {
                    (true, false) => comparison.baseline_only_pass += 1,
                    (false, true) => comparison.candidate_only_pass += 1,
                    _ => {}
                }
            }
            comparisons.push(comparison);
        }
    }
    Ok(Evaluation {
        summaries,
        comparisons,
    })
}
