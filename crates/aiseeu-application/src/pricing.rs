//! SPDX-License-Identifier: Apache-2.0
//! Deterministic, explicit-profile estimates. No provider calls or invoice claims.

use aiseeu_domain::{
    EstimatedCost, EvidenceError, Outcome, RuntimeEvidence, Scope, valid_identifier,
};
use std::collections::{BTreeMap, BTreeSet};

const MILLION: u128 = 1_000_000;
pub const MAX_CATALOG_BYTES: usize = 256 * 1024;
const MAX_RATES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PriceKey {
    pub provider: String,
    pub model: String,
    pub profile: String,
    pub resolution: Option<String>,
}

#[derive(Clone, Copy, Debug)]
struct Rate {
    input: u64,
    output: u64,
    image: Option<u64>,
}

#[derive(Debug)]
pub struct Catalog {
    pub version: String,
    pub provenance: String,
    pub valid_from_ms: u64,
    pub valid_until_ms: u64,
    rates: BTreeMap<PriceKey, Rate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnknownReason {
    MissingIdentity,
    MissingPrice,
    OutsideValidity,
    MissingUsage,
    IncompatibleUsage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Estimate {
    Known(EstimatedCost),
    Unknown(UnknownReason),
}

fn number(value: &str) -> Result<u64, EvidenceError> {
    let n = value
        .parse::<u64>()
        .map_err(|_| EvidenceError::Invalid("rate integer"))?;
    if n.to_string() != value {
        return Err(EvidenceError::Invalid("rate integer"));
    }
    Ok(n)
}

impl Catalog {
    /// Bounded versioned pipe-delimited format. Amounts are integer USD millionths.
    pub fn parse(text: &str) -> Result<Self, EvidenceError> {
        if text.len() > MAX_CATALOG_BYTES {
            return Err(EvidenceError::Invalid("catalog size"));
        }
        let mut lines = text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        let header = lines
            .next()
            .ok_or(EvidenceError::Invalid("catalog header"))?;
        let fields: Vec<_> = header.split('|').collect();
        let ["aiseeu-pricing-v1", version, provenance, from, until] = fields.as_slice() else {
            return Err(EvidenceError::Invalid("catalog header"));
        };
        if !valid_identifier(version) || !valid_identifier(provenance) {
            return Err(EvidenceError::Invalid("catalog identity"));
        }
        let valid_from_ms = number(from)?;
        let valid_until_ms = number(until)?;
        if valid_from_ms >= valid_until_ms {
            return Err(EvidenceError::Invalid("catalog validity"));
        }
        let mut rates = BTreeMap::new();
        for line in lines {
            if rates.len() >= MAX_RATES {
                return Err(EvidenceError::Invalid("rate count"));
            }
            let fields: Vec<_> = line.split('|').collect();
            let [provider, model, profile, resolution, input, output, image] = fields.as_slice()
            else {
                return Err(EvidenceError::Invalid("rate fields"));
            };
            if ![provider, model, profile]
                .iter()
                .all(|s| valid_identifier(s))
            {
                return Err(EvidenceError::Invalid("rate key"));
            }
            let (resolution, image) = match (*resolution, *image) {
                ("-", "-") => (None, None),
                (r, i) if r != "-" && valid_identifier(r) => (Some(r.to_owned()), Some(number(i)?)),
                _ => return Err(EvidenceError::Invalid("image rate")),
            };
            let key = PriceKey {
                provider: (*provider).into(),
                model: (*model).into(),
                profile: (*profile).into(),
                resolution,
            };
            let rate = Rate {
                input: number(input)?,
                output: number(output)?,
                image,
            };
            if rates.insert(key, rate).is_some() {
                return Err(EvidenceError::Invalid("duplicate rate"));
            }
        }
        if rates.is_empty() {
            return Err(EvidenceError::Invalid("empty catalog"));
        }
        Ok(Self {
            version: (*version).into(),
            provenance: (*provenance).into(),
            valid_from_ms,
            valid_until_ms,
            rates,
        })
    }

    pub fn estimate(&self, event: &RuntimeEvidence) -> Result<Estimate, EvidenceError> {
        let unknown = |reason| Ok(Estimate::Unknown(reason));
        event.observation.validate()?;
        let (Some(provider), Some(model), Some(profile)) = (
            &event.provider,
            &event.requested_model,
            &event.pricing_profile,
        ) else {
            return unknown(UnknownReason::MissingIdentity);
        };
        if ![provider, model, profile]
            .iter()
            .all(|s| valid_identifier(s))
        {
            return Err(EvidenceError::Invalid("pricing identity"));
        }
        if event.observation.started_ms < self.valid_from_ms
            || event.observation.started_ms >= self.valid_until_ms
        {
            return unknown(UnknownReason::OutsideValidity);
        }
        let key = PriceKey {
            provider: provider.clone(),
            model: model.clone(),
            profile: profile.clone(),
            resolution: event.image_resolution.clone(),
        };
        let Some(rate) = self.rates.get(&key) else {
            return unknown(UnknownReason::MissingPrice);
        };
        let Some(input) = event.input_tokens else {
            return unknown(UnknownReason::MissingUsage);
        };
        let (output, image_numerator) = if let Some(image_rate) = rate.image {
            // Only a disjoint text/thinking meter may be combined with image units.
            // Aggregate output_tokens is deliberately ignored in image mode.
            let (Some(text), Some(images)) = (event.output_text_tokens, event.output_images) else {
                return unknown(UnknownReason::MissingUsage);
            };
            let numerator = u128::from(images)
                .checked_mul(u128::from(image_rate))
                .and_then(|n| n.checked_mul(MILLION))
                .ok_or(EvidenceError::Overflow)?;
            (text, numerator)
        } else {
            if event.output_images.is_some() || event.output_text_tokens.is_some() {
                return unknown(UnknownReason::IncompatibleUsage);
            }
            let Some(output) = event.output_tokens else {
                return unknown(UnknownReason::MissingUsage);
            };
            (output, 0)
        };
        let numerator = (u128::from(input) * u128::from(rate.input))
            .checked_add(u128::from(output) * u128::from(rate.output))
            .and_then(|n| n.checked_add(image_numerator))
            .and_then(|n| n.checked_add(MILLION / 2))
            .ok_or(EvidenceError::Overflow)?;
        let usd_micros = u64::try_from(numerator / MILLION).map_err(|_| EvidenceError::Overflow)?;
        Ok(Estimate::Known(EstimatedCost {
            usd_micros,
            catalog_version: self.version.clone(),
        }))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub attempts: usize,
    pub failures: usize,
    pub unknown_outcomes: usize,
    pub confirmed_retries: usize,
    pub unresolved_retry_links: usize,
    pub known: usize,
    pub known_cost: Option<u64>,
    pub known_failure_cost: Option<u64>,
    pub known_retry_cost: Option<u64>,
    pub unknown: BTreeMap<UnknownReason, usize>,
}

impl Totals {
    fn add(
        &mut self,
        event: &RuntimeEvidence,
        estimate: &Estimate,
        retry: bool,
    ) -> Result<(), EvidenceError> {
        self.attempts += 1;
        let failed = matches!(event.observation.outcome, Outcome::Error | Outcome::Timeout);
        self.failures += usize::from(failed);
        self.unknown_outcomes += usize::from(event.observation.outcome == Outcome::Unknown);
        self.confirmed_retries += usize::from(retry);
        self.unresolved_retry_links += usize::from(!retry && event.observation.retry_of.is_some());
        match estimate {
            Estimate::Unknown(reason) => *self.unknown.entry(*reason).or_default() += 1,
            Estimate::Known(cost) => {
                self.known += 1;
                super::add_cost(&mut self.known_cost, cost.usd_micros)?;
                if failed {
                    super::add_cost(&mut self.known_failure_cost, cost.usd_micros)?;
                }
                if retry {
                    super::add_cost(&mut self.known_retry_cost, cost.usd_micros)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Group {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub profile: Option<String>,
    pub resolution: Option<String>,
}

pub struct CostReport {
    pub total: Totals,
    pub groups: BTreeMap<Group, Totals>,
}

/// Counts attempts once, even for exact replays. Rejects conflicts and mixed sources.
/// Confirmed retry links require the same operation, callsite and strict time ordering.
pub fn summarize(
    catalog: &Catalog,
    scope: &Scope,
    events: &[RuntimeEvidence],
) -> Result<CostReport, EvidenceError> {
    summarize_optional(Some(catalog), scope, events)
}

/// The same validated attempt and retry accounting, even before prices are configured.
pub fn summarize_optional(
    catalog: Option<&Catalog>,
    scope: &Scope,
    events: &[RuntimeEvidence],
) -> Result<CostReport, EvidenceError> {
    scope.validate()?;
    if events.len() > super::MAX_OBSERVATIONS {
        return Err(EvidenceError::Invalid("observation limit"));
    }
    let mut unique = BTreeMap::new();
    let mut attempts = BTreeMap::new();
    let mut sources = BTreeSet::new();
    for event in events {
        let o = &event.observation;
        o.validate()?;
        if &o.scope != scope {
            return Err(EvidenceError::ScopeMismatch);
        }
        if [
            &event.provider,
            &event.requested_model,
            &event.pricing_profile,
            &event.image_resolution,
        ]
        .iter()
        .any(|v| v.as_deref().is_some_and(|s| !valid_identifier(s)))
        {
            return Err(EvidenceError::Invalid("runtime identifiers"));
        }
        sources.insert(&o.source);
        if sources.len() > 1 {
            return Err(EvidenceError::Invalid("mixed sources"));
        }
        if let Some(previous) = unique.get(&o.event_id) {
            if *previous != event {
                return Err(EvidenceError::DuplicateConflict);
            }
            continue;
        }
        if attempts.insert(&o.attempt_id, o).is_some() {
            return Err(EvidenceError::DuplicateConflict);
        }
        unique.insert(&o.event_id, event);
    }
    let mut report = CostReport {
        total: Totals::default(),
        groups: BTreeMap::new(),
    };
    for event in unique.values() {
        let o = &event.observation;
        let retry = o
            .retry_of
            .as_ref()
            .and_then(|id| attempts.get(id))
            .is_some_and(|p| {
                p.operation_id == o.operation_id
                    && p.callsite == o.callsite
                    && p.started_ms < o.started_ms
                    && p.started_ms + p.duration_ms <= o.started_ms
            });
        let estimate = match catalog {
            Some(catalog) => catalog.estimate(event)?,
            None => Estimate::Unknown(UnknownReason::MissingPrice),
        };
        let group = Group {
            provider: event.provider.clone(),
            model: event.requested_model.clone(),
            profile: event.pricing_profile.clone(),
            resolution: event.image_resolution.clone(),
        };
        report.total.add(event, &estimate, retry)?;
        report
            .groups
            .entry(group)
            .or_default()
            .add(event, &estimate, retry)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
