//! SPDX-License-Identifier: Apache-2.0
//! Explicit local cross-run gate adapter; no inference, persistence or network.
use super::billing_projection::{array, field_str, fields, integer};
use aiseeu_application::{
    evaluation::{Cache, Cell, Outcome},
    quality_gates::{
        self as gate, CasePair, GateError, Manifest, Metric, MetricPolicy, Policy, Run, RunBinding,
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

const REPORT_SCHEMA: &str = "aiseeu.quality-gate-report.v1";

fn err(_: impl std::fmt::Display) -> GateError {
    GateError("invalid_or_unavailable_input")
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn exact(v: &Value, keys: &[&str]) -> Result<(), GateError> {
    fields(v, keys).map_err(err)
}
fn text(v: &Value, key: &str) -> Result<String, GateError> {
    field_str(v, key).map(str::to_owned).map_err(err)
}
fn number(v: &Value, key: &str) -> Result<u64, GateError> {
    integer(v, key).map_err(err)
}
fn optional_number(v: &Value, key: &str) -> Result<Option<u64>, GateError> {
    if v.get(key).is_some_and(Value::is_null) {
        Ok(None)
    } else {
        number(v, key).map(Some)
    }
}
fn rows<'a>(v: &'a Value, key: &str) -> Result<&'a [Value], GateError> {
    array(v, key).map_err(err)
}
fn boolean(v: &Value, key: &str) -> Result<bool, GateError> {
    v.get(key)
        .and_then(Value::as_bool)
        .ok_or(GateError("invalid_boolean"))
}

// serde_json::Value keeps only the last duplicate key. Walk validated syntax
// separately so escaped-equivalent object keys also fail before any decision.
struct Keys<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Keys<'_> {
    fn whitespace(&mut self) {
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }
    fn string(&mut self) -> &[u8] {
        let start = self.at;
        self.at += 1;
        while self.bytes[self.at] != b'"' {
            self.at += if self.bytes[self.at] == b'\\' { 2 } else { 1 };
        }
        self.at += 1;
        &self.bytes[start..self.at]
    }
    fn value(&mut self) -> Result<(), GateError> {
        self.whitespace();
        match self.bytes[self.at] {
            b'{' => {
                self.at += 1;
                self.whitespace();
                let mut keys = BTreeSet::new();
                if self.bytes[self.at] == b'}' {
                    self.at += 1;
                    return Ok(());
                }
                loop {
                    let key: String = serde_json::from_slice(self.string()).map_err(err)?;
                    if !keys.insert(key) {
                        return Err(GateError("duplicate_json_key"));
                    }
                    self.whitespace();
                    self.at += 1;
                    self.value()?;
                    self.whitespace();
                    if self.bytes[self.at] == b'}' {
                        self.at += 1;
                        break;
                    }
                    self.at += 1;
                    self.whitespace();
                }
            }
            b'[' => {
                self.at += 1;
                self.whitespace();
                if self.bytes[self.at] == b']' {
                    self.at += 1;
                    return Ok(());
                }
                loop {
                    self.value()?;
                    self.whitespace();
                    if self.bytes[self.at] == b']' {
                        self.at += 1;
                        break;
                    }
                    self.at += 1;
                }
            }
            b'"' => {
                self.string();
            }
            _ => {
                while self.at < self.bytes.len()
                    && !self.bytes[self.at].is_ascii_whitespace()
                    && !b",]}".contains(&self.bytes[self.at])
                {
                    self.at += 1;
                }
            }
        }
        Ok(())
    }
}
fn parse(bytes: &[u8]) -> Result<Value, GateError> {
    let value: Value = serde_json::from_slice(bytes).map_err(err)?;
    Keys { bytes, at: 0 }.value()?;
    Ok(value)
}
fn read(path: &str, maximum: u64) -> Result<Vec<u8>, GateError> {
    let metadata = std::fs::symlink_metadata(path).map_err(err)?;
    if !metadata.file_type().is_file() {
        return Err(GateError("input_must_be_regular_file"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(err)?
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > maximum {
        return Err(GateError("input_size_limit"));
    }
    Ok(bytes)
}
fn run(bytes: &[u8]) -> Result<Run, GateError> {
    let v = parse(bytes)?;
    exact(
        &v,
        &[
            "schema",
            "project",
            "revision",
            "run_id",
            "evaluated_ms",
            "configurations",
            "test_indices",
            "cells",
        ],
    )?;
    if field_str(&v, "schema").map_err(err)? != "aiseeu-promptfoo-evaluation-v1" {
        return Err(GateError("unsupported_evaluation_schema"));
    }
    number(&v, "evaluated_ms")?;
    let configurations = rows(&v, "configurations")?
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_owned)
                .ok_or(GateError("invalid_configuration"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let tests = rows(&v, "test_indices")?
        .iter()
        .map(|x| x.as_u64().ok_or(GateError("invalid_test_index")))
        .collect::<Result<Vec<_>, _>>()?;
    let mut cells = Vec::new();
    for row in rows(&v, "cells")? {
        exact(
            row,
            &[
                "configuration",
                "test_idx",
                "outcome",
                "cache",
                "score_ppm",
                "latency_us",
                "reported_cost_micros",
            ],
        )?;
        let outcome = match field_str(row, "outcome").map_err(err)? {
            "pass" => Outcome::Pass,
            "assertion_failure" => Outcome::AssertionFailure,
            "error" => Outcome::Error,
            _ => return Err(GateError("invalid_outcome")),
        };
        let cache = match field_str(row, "cache").map_err(err)? {
            "fresh" => Cache::Fresh,
            "cached" => Cache::Cached,
            "unknown" => Cache::Unknown,
            _ => return Err(GateError("invalid_cache")),
        };
        cells.push(Cell {
            configuration: text(row, "configuration")?,
            test_idx: number(row, "test_idx")?,
            outcome,
            cache,
            score_ppm: optional_number(row, "score_ppm")?,
            latency_us: optional_number(row, "latency_us")?,
            reported_cost_micros: optional_number(row, "reported_cost_micros")?,
        });
    }
    Ok(Run {
        project: text(&v, "project")?,
        revision: text(&v, "revision")?,
        run_id: text(&v, "run_id")?,
        projection_sha256: digest(bytes),
        configurations,
        tests,
        cells,
    })
}
fn binding(v: &Value) -> Result<RunBinding, GateError> {
    exact(
        v,
        &[
            "revision",
            "run_id",
            "configuration",
            "projection_sha256",
            "test_conditions_sha256",
            "grade_conditions_sha256",
            "sampling_conditions_sha256",
        ],
    )?;
    Ok(RunBinding {
        revision: text(v, "revision")?,
        run_id: text(v, "run_id")?,
        configuration: text(v, "configuration")?,
        projection_sha256: text(v, "projection_sha256")?,
        test_conditions_sha256: text(v, "test_conditions_sha256")?,
        grade_conditions_sha256: text(v, "grade_conditions_sha256")?,
        sampling_conditions_sha256: text(v, "sampling_conditions_sha256")?,
    })
}
fn manifest(bytes: &[u8]) -> Result<Manifest, GateError> {
    let v = parse(bytes)?;
    exact(
        &v,
        &[
            "schema",
            "project",
            "baseline",
            "candidate",
            "owner_reviewed_equivalence",
            "estimate_basis",
            "pairs",
        ],
    )?;
    if field_str(&v, "schema").map_err(err)? != "aiseeu.quality-gate-manifest.v1" {
        return Err(GateError("unsupported_manifest_schema"));
    }
    let pairs = rows(&v, "pairs")?
        .iter()
        .map(|p| {
            exact(p, &["case_id", "baseline_test_idx", "candidate_test_idx"])?;
            Ok(CasePair {
                case_id: text(p, "case_id")?,
                baseline_test_idx: number(p, "baseline_test_idx")?,
                candidate_test_idx: number(p, "candidate_test_idx")?,
            })
        })
        .collect::<Result<Vec<_>, GateError>>()?;
    Ok(Manifest {
        project: text(&v, "project")?,
        baseline: binding(&v["baseline"])?,
        candidate: binding(&v["candidate"])?,
        owner_reviewed_equivalence: boolean(&v, "owner_reviewed_equivalence")?,
        estimate_basis: text(&v, "estimate_basis")?,
        pairs,
    })
}
fn metric_policy(v: &Value) -> Result<Option<MetricPolicy>, GateError> {
    if v.is_null() {
        return Ok(None);
    }
    exact(
        v,
        &[
            "minimum_pairs",
            "minimum_coverage_ppm",
            "maximum_increase_ppm",
            "maximum_candidate",
        ],
    )?;
    Ok(Some(MetricPolicy {
        minimum_pairs: number(v, "minimum_pairs")?,
        minimum_coverage_ppm: number(v, "minimum_coverage_ppm")?,
        maximum_increase_ppm: number(v, "maximum_increase_ppm")?,
        maximum_candidate: optional_number(v, "maximum_candidate")?,
    }))
}
fn policy(bytes: &[u8]) -> Result<Policy, GateError> {
    let v = parse(bytes)?;
    exact(
        &v,
        &[
            "schema",
            "id",
            "version",
            "minimum_cases",
            "minimum_candidate_success_ppm",
            "maximum_success_drop_ppm",
            "latency_p95_us",
            "paired_estimated_cost_subtotal_micros",
        ],
    )?;
    if field_str(&v, "schema").map_err(err)? != "aiseeu.quality-gate-policy.v1" {
        return Err(GateError("unsupported_policy_schema"));
    }
    Ok(Policy {
        id: text(&v, "id")?,
        version: number(&v, "version")?,
        minimum_cases: number(&v, "minimum_cases")?,
        minimum_candidate_success_ppm: number(&v, "minimum_candidate_success_ppm")?,
        maximum_success_drop_ppm: number(&v, "maximum_success_drop_ppm")?,
        latency: metric_policy(&v["latency_p95_us"])?,
        estimated_cost: metric_policy(&v["paired_estimated_cost_subtotal_micros"])?,
    })
}
fn metric(m: &Metric, unit: &str) -> Value {
    json!({"unit":unit,"baseline":m.baseline.map(|n|n.to_string()),"candidate":m.candidate.map(|n|n.to_string()),
        "candidate_minus_baseline":m.candidate_minus_baseline.map(|n|n.to_string()),"eligible_pairs":m.eligible_pairs,
        "total_pairs":m.total_pairs,"coverage_ppm":m.coverage_ppm,
        "evidence_case_ids":m.evidence_case_ids,"evidence_preview_truncated":m.evidence_preview_truncated,"status":m.status.id(),"reasons":m.reasons})
}
fn run_ref(run: &Run, configuration: &str) -> Value {
    json!({"project":run.project,"revision":run.revision,"run_id":run.run_id,"configuration":configuration,"projection_sha256":run.projection_sha256})
}
fn build(args: &[String]) -> Result<(Value, u8), GateError> {
    let mut options = BTreeMap::new();
    let mut acknowledged = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--confirm-equivalent-workload" && !acknowledged {
            acknowledged = true;
        } else if [
            "--baseline",
            "--candidate",
            "--manifest",
            "--policy",
            "--format",
        ]
        .contains(&flag.as_str())
        {
            let value = iter.next().ok_or(GateError("missing_option_value"))?;
            if options.insert(flag.as_str(), value.as_str()).is_some() {
                return Err(GateError("duplicate_option"));
            }
        } else {
            return Err(GateError("unsupported_option"));
        }
    }
    if !["json", "text"].contains(&options.get("--format").copied().unwrap_or("json")) {
        return Err(GateError("unsupported_format"));
    }
    let opt = |key| {
        options
            .get(key)
            .copied()
            .ok_or(GateError("missing_required_option"))
    };
    let baseline = run(&read(opt("--baseline")?, 8 * 1024 * 1024)?)?;
    let candidate = run(&read(opt("--candidate")?, 8 * 1024 * 1024)?)?;
    let manifest_bytes = read(opt("--manifest")?, 4 * 1024 * 1024)?;
    let manifest = manifest(&manifest_bytes)?;
    let policy_bytes = read(opt("--policy")?, 64 * 1024)?;
    let p = policy(&policy_bytes)?;
    let decision = gate::evaluate(&baseline, &candidate, &manifest, &p, acknowledged)?;
    let report = json!({"schema":REPORT_SCHEMA,"status":decision.status.id(),"exit_code":decision.status.exit_code(),
        "policy":parse(&policy_bytes)?,"policy_sha256":digest(&policy_bytes),"manifest_sha256":digest(&manifest_bytes),
        "baseline":run_ref(&baseline,&manifest.baseline.configuration),"candidate":run_ref(&candidate,&manifest.candidate.configuration),
        "owner_confirmed_equivalent_workload":acknowledged,"estimate_basis":manifest.estimate_basis,
        "metrics":{"success_rate_ppm":metric(&decision.success,"ppm"),
            "fresh_latency_p95_us":decision.latency.as_ref().map(|m|metric(m,"microseconds")),
            "paired_estimated_cost_subtotal_micros":decision.estimated_cost.as_ref().map(|m|metric(m,"estimated_USD_millionths"))},
        "cache_coverage":{"baseline_cached":decision.baseline_cached,"candidate_cached":decision.candidate_cached,
            "baseline_unknown":decision.baseline_unknown_cache,"candidate_unknown":decision.candidate_unknown_cache},
        "actual_charges_usd_micros":null,"verified_savings_usd_micros":null,
        "limitations":["Owner-reviewed workload equivalence and input provenance, not independently authenticated measurements.",
            "Latency uses the same paired fresh non-error cases on both sides. Errors remain in success denominator.",
            "Cost is the subtotal of identical paired known-cost cases, never extrapolated to missing cases or production billing.",
            "No model ranking, statistical significance, causality, verified savings, source modification or provider calls."]});
    Ok((report, decision.status.exit_code()))
}
fn human(report: &Value) -> String {
    let mut lines = vec![format!(
        "{} (exit {})",
        report["status"].as_str().unwrap_or("invalid_input"),
        report["exit_code"]
    )];
    if let Some(metrics) = report["metrics"].as_object() {
        for (name, m) in metrics {
            if m.is_null() {
                continue;
            }
            lines.push(format!(
                "{name}: {} -> {}, paired {}/{}, {}; reasons={}",
                m["baseline"],
                m["candidate"],
                m["eligible_pairs"],
                m["total_pairs"],
                m["status"],
                m["reasons"]
            ));
        }
    } else {
        lines.push(format!("reasons={}", report["reasons"]));
    }
    lines.join("\n")
}
pub(super) fn dispatch(args: &[String]) -> u8 {
    let (report, code) = match build(args) {
        Ok(result) => result,
        Err(e) => (
            json!({"schema":REPORT_SCHEMA,"status":"invalid_input","exit_code":3,"reasons":[e.0],"metrics":null}),
            3,
        ),
    };
    if args
        .windows(2)
        .any(|w| w[0] == "--format" && w[1] == "text")
    {
        println!("{}", human(&report));
    } else {
        println!("{report}");
    }
    code
}
