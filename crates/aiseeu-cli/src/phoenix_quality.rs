//! SPDX-License-Identifier: Apache-2.0
//! Read-only review of owner-selected Phoenix span annotations.

use super::billing_projection::{array, field_str, fields, integer};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

#[derive(Default)]
struct Summary {
    selected: u64,
    annotated: u64,
    scored: u64,
    sum: u64,
}

impl Summary {
    fn add(&mut self, annotated: bool, score: Option<u64>) {
        self.selected += 1;
        self.annotated += u64::from(annotated);
        if let Some(n) = score {
            self.scored += 1;
            self.sum += n;
        }
    }

    fn report(&self) -> Value {
        json!({
            "selected_attempts": self.selected,
            "annotated_attempts": self.annotated,
            "scored_attempts": self.scored,
            "mean_score_ppm": self.sum.checked_div(self.scored),
        })
    }
}

pub fn dispatch(args: &[String]) -> Result<(), String> {
    let [action, f, path, p, project, r, revision, c, criterion] = args else {
        return Err(
            "usage: eval phoenix --file PATH --project ID --revision SHA --criterion ID".into(),
        );
    };
    if action != "phoenix"
        || f != "--file"
        || p != "--project"
        || r != "--revision"
        || c != "--criterion"
    {
        return Err("invalid Phoenix quality arguments".into());
    }
    let scope = Scope {
        project: project.clone(),
        revision: revision.clone(),
    };
    scope.validate().map_err(|e| e.to_string())?;
    if !aiseeu_application::code::full_oid(revision) || !valid_identifier(criterion) {
        return Err("invalid Phoenix quality scope".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "Phoenix quality unavailable")?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Phoenix quality unreadable")?;
    if bytes.len() > 1024 * 1024 {
        return Err("Phoenix quality exceeds limit".into());
    }
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid Phoenix quality JSON")?;
    fields(
        &value,
        &[
            "schema",
            "project",
            "revision",
            "criterion",
            "annotator_kind",
            "cells",
        ],
    )?;
    let kind = field_str(&value, "annotator_kind")?;
    if field_str(&value, "schema")? != "aiseeu-phoenix-quality-v1"
        || field_str(&value, "project")? != project
        || field_str(&value, "revision")? != revision
        || field_str(&value, "criterion")? != criterion
        || !["LLM", "CODE", "HUMAN", "DECISION", "AGENT"].contains(&kind)
    {
        return Err("Phoenix quality scope mismatch".into());
    }
    let cells = array(&value, "cells")?;
    if cells.is_empty() || cells.len() > 1000 {
        return Err("invalid Phoenix quality cell count".into());
    }
    let mut seen = BTreeSet::new();
    let mut overall = Summary::default();
    let mut by_callsite = BTreeMap::<&str, Summary>::new();
    for cell in cells {
        fields(cell, &["event_id", "callsite", "annotated", "score_ppm"])?;
        let event = field_str(cell, "event_id")?;
        let callsite = field_str(cell, "callsite")?;
        let annotated = cell["annotated"]
            .as_bool()
            .ok_or("invalid annotation flag")?;
        let score = if cell["score_ppm"].is_null() {
            None
        } else {
            Some(integer(cell, "score_ppm")?)
        };
        if event.len() != 64
            || !event
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !seen.insert(event)
            || !valid_identifier(callsite)
            || score.is_some_and(|n| n > 1_000_000 || !annotated)
        {
            return Err("invalid or duplicate Phoenix quality cell".into());
        }
        overall.add(annotated, score);
        by_callsite
            .entry(callsite)
            .or_default()
            .add(annotated, score);
    }
    let groups: Vec<_> = by_callsite
        .iter()
        .map(|(id, summary)| json!({"callsite": id, "quality": summary.report()}))
        .collect();
    let report = json!({
        "schema": "aiseeu-phoenix-quality-report-v1",
        "source": "owner-reviewed Phoenix span annotation projection",
        "project": scope.project,
        "revision": scope.revision,
        "criterion": criterion,
        "annotator_kind": kind,
        "total": overall.report(),
        "callsites": groups,
        "limitations": [
            "Selected provider-attempt spans only; coverage is not proof of a complete query.",
            "Scores are owner-reviewed 0..1 annotation values, not pass/fail or runtime outcomes.",
            "Event references match the companion projection, not independently verified stored evidence.",
            "No causal inference, model ranking, billing, cross-criterion aggregation or MCP exposure."
        ],
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|_| "JSON encoding failed")?
    );
    Ok(())
}
