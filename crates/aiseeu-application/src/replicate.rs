//! SPDX-License-Identifier: Apache-2.0
//! Deterministic observed prediction reporting; estimates are not billed amounts.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Processing,
    Succeeded,
    Failed,
    Canceled,
    Aborted,
}

#[derive(Clone, Copy, Debug)]
pub enum Basis {
    Prediction,
    Output,
    ComputeSecond,
}

#[derive(Debug)]
pub struct Rate {
    pub model: String,
    pub version: String,
    pub basis: Basis,
    pub usd_micros_per_unit: u64,
}

#[derive(Debug)]
pub struct Catalog {
    pub version: String,
    pub provenance: String,
    pub from_ms: u64,
    pub until_ms: u64,
    pub rates: Vec<Rate>,
}

#[derive(Debug)]
pub struct Prediction {
    pub id: String,
    pub model: String,
    pub version: Option<String>,
    pub status: Status,
    pub created_ms: u64,
    pub started_ms: Option<u64>,
    pub completed_ms: Option<u64>,
    pub predict_us: Option<u64>,
    pub total_us: Option<u64>,
    pub public_on_demand: bool,
    pub output_units: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Stats {
    pub succeeded: usize,
    pub failed: usize,
    pub canceled: usize,
    pub aborted: usize,
    pub pending: usize,
    pub known_estimates: usize,
    pub known_cost_micros: Option<u64>,
    compute: Vec<u64>,
    total: Vec<u64>,
    queue: Vec<u64>,
}

fn p95(values: &[u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    Some(sorted[(95 * sorted.len()).div_ceil(100) - 1])
}

impl Stats {
    pub fn count(&self) -> usize {
        self.succeeded + self.failed + self.canceled + self.aborted + self.pending
    }

    pub fn compute_p95_us(&self) -> Option<u64> {
        p95(&self.compute)
    }

    pub fn total_p95_us(&self) -> Option<u64> {
        p95(&self.total)
    }

    pub fn queue_p95_ms(&self) -> Option<u64> {
        p95(&self.queue)
    }

    pub fn compute_count(&self) -> usize {
        self.compute.len()
    }

    pub fn total_count(&self) -> usize {
        self.total.len()
    }

    pub fn queue_count(&self) -> usize {
        self.queue.len()
    }

    fn add(&mut self, row: &Prediction, estimate: Option<u64>) -> Result<(), &'static str> {
        match row.status {
            Status::Succeeded => self.succeeded += 1,
            Status::Failed => self.failed += 1,
            Status::Canceled => self.canceled += 1,
            Status::Aborted => self.aborted += 1,
            Status::Starting | Status::Processing => self.pending += 1,
        }
        // Successful-only latency population; separate coverage for each metric.
        if row.status == Status::Succeeded {
            self.compute.extend(row.predict_us);
            self.total.extend(row.total_us);
            self.queue
                .extend(row.started_ms.map(|start| start - row.created_ms));
        }
        if let Some(amount) = estimate {
            self.known_estimates += 1;
            self.known_cost_micros = Some(
                self.known_cost_micros
                    .unwrap_or(0)
                    .checked_add(amount)
                    .ok_or("estimate total overflow")?,
            );
        }
        Ok(())
    }
}

pub struct Report {
    pub total: Stats,
    pub models: BTreeMap<(String, Option<String>), Stats>,
}

fn estimate(
    row: &Prediction,
    catalog: &Catalog,
    rate: Option<&Rate>,
) -> Result<Option<u64>, &'static str> {
    // A public on-demand billing mode is owner-attested. Failed, canceled,
    // aborted and pending predictions intentionally never imply a zero charge.
    if row.status != Status::Succeeded
        || !row.public_on_demand
        || row.created_ms < catalog.from_ms
        || row.created_ms >= catalog.until_ms
        || row.completed_ms.is_none_or(|end| end >= catalog.until_ms)
    {
        return Ok(None);
    }
    let Some(rate) = rate else {
        return Ok(None);
    };
    let unit_price = u128::from(rate.usd_micros_per_unit);
    let amount = match rate.basis {
        Basis::Prediction => unit_price,
        Basis::Output => match row.output_units {
            Some(units) => unit_price * u128::from(units),
            None => return Ok(None),
        },
        Basis::ComputeSecond => match row.predict_us {
            Some(us) => (unit_price * u128::from(us)).div_ceil(1_000_000),
            None => return Ok(None),
        },
    };
    Ok(Some(
        u64::try_from(amount).map_err(|_| "estimate overflow")?,
    ))
}

pub fn summarize(
    rows: &[Prediction],
    catalog: &Catalog,
    snapshot: u64,
) -> Result<Report, &'static str> {
    if rows.is_empty()
        || rows.len() > 500
        || catalog.rates.len() > 1000
        || catalog.from_ms >= catalog.until_ms
    {
        return Err("invalid prediction or catalog bounds");
    }
    let mut seen = BTreeSet::new();
    let mut rates = BTreeMap::new();
    for rate in &catalog.rates {
        if rates.insert((&rate.model, &rate.version), rate).is_some() {
            return Err("duplicate pricing rule");
        }
    }
    let mut report = Report {
        total: Stats::default(),
        models: BTreeMap::new(),
    };
    for row in rows {
        if !seen.insert(&row.id)
            || row.created_ms > snapshot
            || row
                .started_ms
                .is_some_and(|start| start < row.created_ms || start > snapshot)
            || row
                .completed_ms
                .is_some_and(|end| end < row.started_ms.unwrap_or(row.created_ms) || end > snapshot)
            || row
                .predict_us
                .zip(row.total_us)
                .is_some_and(|(predict, total)| predict > total)
            || row.output_units == Some(0)
        {
            return Err("duplicate or inconsistent prediction");
        }
        let rate = row
            .version
            .as_ref()
            .and_then(|version| rates.get(&(&row.model, version)).copied());
        let cost = estimate(row, catalog, rate)?;
        report.total.add(row, cost)?;
        report
            .models
            .entry((row.model.clone(), row.version.clone()))
            .or_default()
            .add(row, cost)?;
    }
    Ok(report)
}
