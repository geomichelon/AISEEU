//! SPDX-License-Identifier: Apache-2.0
//! Revision-checked source evidence and scoped runtime correlation.

use crate::pricing::{Catalog, Estimate};
use aiseeu_domain::{
    CodeEvidence, CodeScan, EvidenceError, EvidenceSet, Finding, GoCandidate, RuntimeEvidence,
    Scope, valid_identifier, valid_relative_path,
};

pub trait CodeSource {
    fn scan(&self, scope: &Scope, files: &[String]) -> Result<CodeScan, EvidenceError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Missing,
    Ambiguous,
    Incomplete,
    Matched(CodeEvidence),
}

pub fn full_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_candidate(c: &GoCandidate, scan: &CodeScan) -> Result<(), EvidenceError> {
    if !valid_identifier(&c.callsite)
        || !valid_relative_path(&c.relative_path)
        || !full_oid(&c.blob)
        || !scan.files.contains(&c.relative_path)
        || c.marker_line == 0
        || c.invocation_line
            .is_some_and(|n| c.marker_line.checked_add(1) != Some(n))
        || c.method.is_some() != c.invocation_line.is_some()
        || c.loop_line.is_some_and(|n| n == 0 || n >= c.marker_line)
        || c.timeout_line
            .is_some_and(|n| n == 0 || n >= c.marker_line || c.loop_line.is_none_or(|l| n <= l))
    {
        return Err(EvidenceError::Invalid("source candidate"));
    }
    Ok(())
}

/// Resolve only against the explicitly selected files, never claim repository-wide coverage.
pub fn resolve(scan: &CodeScan, scope: &Scope, callsite: &str) -> Result<Link, EvidenceError> {
    scope.validate()?;
    if &scan.scope != scope {
        return Err(EvidenceError::ScopeMismatch);
    }
    if !full_oid(&scope.revision) || !valid_identifier(callsite) {
        return Err(EvidenceError::Invalid("revision or callsite"));
    }
    let mut matches = Vec::new();
    for candidate in &scan.candidates {
        validate_candidate(candidate, scan)?;
        if candidate.callsite == callsite {
            matches.push(candidate);
        }
    }
    let c = match matches.as_slice() {
        [] => return Ok(Link::Missing),
        [c] => *c,
        _ => return Ok(Link::Ambiguous),
    };
    let (Some(line), Some(_loop_line), Some(timeout_line)) =
        (c.invocation_line, c.loop_line, c.timeout_line)
    else {
        return Ok(Link::Incomplete);
    };
    let evidence = CodeEvidence {
        scope: scope.clone(),
        evidence_id: format!("go-retry-v1-{}-{line}", c.blob),
        callsite: c.callsite.clone(),
        relative_path: c.relative_path.clone(),
        line,
        policy_path: c.relative_path.clone(),
        policy_line: timeout_line,
    };
    evidence.validate()?;
    Ok(Link::Matched(evidence))
}

/// Returns no finding if there is no uniquely supported source candidate or no
/// observed attempts. Prices are computed on a copy, never written into the store.
pub fn analyze(
    scan: &CodeScan,
    scope: &Scope,
    callsite: &str,
    events: &[RuntimeEvidence],
    catalog: &Catalog,
) -> Result<(Link, Option<Finding>), EvidenceError> {
    let link = resolve(scan, scope, callsite)?;
    if events.len() > super::MAX_OBSERVATIONS {
        return Err(EvidenceError::Invalid("observation limit"));
    }
    // Validate identities/overlap on the full snapshot before selecting a callsite.
    let _ = crate::pricing::summarize(catalog, scope, events)?;
    let Link::Matched(code) = &link else {
        return Ok((link, None));
    };
    let mut observations = Vec::new();
    for event in events.iter().filter(|e| e.observation.callsite == callsite) {
        let mut observation = event.observation.clone();
        observation.cost = match catalog.estimate(event)? {
            Estimate::Known(cost) => Some(cost),
            Estimate::Unknown(_) => None,
        };
        observations.push(observation);
    }
    if observations.is_empty() {
        return Ok((link, None));
    }
    let finding = super::correlate(
        EvidenceSet {
            observations,
            code: code.clone(),
        },
        scope,
    )?;
    Ok((link, Some(finding)))
}

#[cfg(test)]
mod tests;
