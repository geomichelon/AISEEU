//! SPDX-License-Identifier: Apache-2.0
//! Shared, source-scoped presentation snapshot for CLI, dashboard and MCP.
use aiseeu_domain::Scope;
use serde_json::{Value, json};

#[derive(Clone)]
pub struct Section {
    pub title: String,
    pub detail: String,
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

impl Section {
    pub fn status(title: &str, detail: &str) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            headers: vec![],
            rows: vec![],
        }
    }
}

pub struct Source {
    pub id: String,
    pub state: &'static str,
    pub section: Section,
}

impl Source {
    pub fn new(
        id: &str,
        title: &str,
        result: Option<Result<Section, String>>,
        unavailable: &str,
        unconfigured: &str,
    ) -> Self {
        let (state, section) = match result {
            Some(Ok(section)) if section.rows.is_empty() => ("empty_snapshot", section),
            Some(Ok(section)) => ("saved_snapshot", section),
            Some(Err(_)) => ("unavailable", Section::status(title, unavailable)),
            None => (
                "not_configured_or_invalid",
                Section::status(title, unconfigured),
            ),
        };
        Self {
            id: id.into(),
            state,
            section,
        }
    }

    fn summary(&self) -> Value {
        json!({"source":self.id,"state":self.state,"title":self.section.title,
            "detail":self.section.detail,"columns":self.section.headers,"row_count":self.section.rows.len()})
    }
}

pub struct Overview {
    pub scope: Scope,
    pub note: String,
    pub sources: Vec<Source>,
}

impl Overview {
    pub fn summary(&self) -> Value {
        json!({"schema_version":"aiseeu.project-overview.v1",
            "scope":{"project":self.scope.project,"revision":self.scope.revision},
            "note":self.note,"refresh":"restart MCP after sync",
            "sources":self.sources.iter().map(Source::summary).collect::<Vec<_>>()})
    }

    pub fn connector_hub(&self) -> Value {
        let connectors: Vec<_> = self.sources.iter().filter_map(|source| {
            let id = match source.id.as_str() {
                "connector-registry" | "openai-usage" | "anthropic-usage" => return None,
                id => id,
            };
            let next = match (id, source.state) {
                ("local", _) => "aiseeu doctor".into(),
                (_, "not_configured_or_invalid") => format!("aiseeu connect {id}"),
                (_, "unavailable") => format!("aiseeu connector test {id}"),
                _ => format!("aiseeu sync {id}"),
            };
            let (name, category) = match id {
                "local" => ("OpenTelemetry / imported", "Telemetry"),
                "google" => ("Google Cloud", "Billing"),
                "datadog" => ("Datadog", "Observability"),
                "langfuse" => ("Langfuse", "Observability"),
                "langsmith" => ("LangSmith", "Observability"),
                "openai" => ("OpenAI", "AI provider"),
                "anthropic" => ("Anthropic", "AI provider"),
                "replicate" => ("Replicate", "AI provider"),
                "cloudflare" => ("Cloudflare AI Gateway", "Infrastructure"),
                _ => (id, "Custom"),
            };
            let credential = match id {
                "local" => "None",
                "datadog" => "DD_API_KEY, DD_APP_KEY",
                "google" => "AISEEU_GOOGLE_ACCESS_TOKEN",
                "langfuse" => "LANGFUSE_SECRET_KEY",
                "langsmith" => "LANGSMITH_API_KEY",
                "openai" => "OPENAI_ADMIN_KEY",
                "anthropic" => "ANTHROPIC_ANALYTICS_KEY",
                "replicate" => "REPLICATE_API_TOKEN",
                "cloudflare" => "CLOUDFLARE_API_TOKEN",
                _ => "credential_env in reviewed manifest (optional)",
            };
            Some(json!({"id":id,"name":name,"category":category,"state":source.state,"rows":source.section.rows.len(),"next":next,"credential":credential}))
        }).collect();
        json!({"schema":"aiseeu.connector-hub.v1","project":self.scope.project,"revision":self.scope.revision,"connectors":connectors,"custom":"aiseeu connector template custom-NAME https-json-map","note":"Local saved state only. No credentials read, network accessed or commands executed. Review commands before running."})
    }

    /// Preserve source rows and their original metric names. Never merge overlapping evidence.
    pub fn model_registry(&self) -> Section {
        let mut rows = Vec::new();
        for source in &self.sources {
            let headers = &source.section.headers;
            // LangSmith price IDs are opaque pricing references, not model names.
            let model = headers.iter().position(|h| *h == "Model");
            let Some(model) = model else { continue };
            for row in &source.section.rows {
                let Some(name) = row
                    .get(model)
                    .filter(|n| !n.is_empty() && n.as_str() != "unknown" && n.as_str() != "—")
                else {
                    continue;
                };
                let selected = |names: &[&str]| {
                    let values = headers
                        .iter()
                        .zip(row)
                        .filter(|(h, _)| names.contains(h))
                        .map(|(h, v)| format!("{h}: {v}"))
                        .collect::<Vec<_>>();
                    if values.is_empty() {
                        "unknown".into()
                    } else {
                        values.join(" · ")
                    }
                };
                rows.push(vec![
                    name.clone(),
                    source.id.clone(),
                    selected(&["Provider", "Version", "Profile", "Resolution", "Run type"]),
                    selected(&[
                        "Attempts",
                        "Predictions",
                        "Model requests",
                        "Runs",
                        "Generations",
                    ]),
                    selected(&[
                        "Failures",
                        "Failed",
                        "Canceled",
                        "Aborted",
                        "ERROR level",
                        "Error",
                        "Unknown outcomes",
                        "Unknown status",
                    ]),
                    selected(&[
                        "p95 latency",
                        "p95 completed",
                        "Compute p95 (us)",
                        "Total p95 (us)",
                        "Queue p95 (ms)",
                        "Latency coverage",
                    ]),
                    selected(&[
                        "Estimated cost",
                        "Reported cost",
                        "Positive reported cost",
                        "LLM estimated cost",
                        "Currency",
                        "Cost type",
                        "Token type",
                        "Cost coverage",
                    ]),
                    source.section.detail.clone(),
                ]);
            }
        }
        Section {
            title: "AI Model Registry".into(),
            detail: "Observed model groups from saved evidence only. Provider catalogs and source-code hints are not model availability or usage. Different windows, scopes and metric definitions are not comparable totals; unknown is not zero.".into(),
            headers: vec!["Model", "Source", "Dimensions", "Activity", "Outcomes", "Latency", "Cost evidence", "Scope and window"],
            rows,
        }
    }

    pub fn model_registry_page(&self, offset: usize, limit: usize) -> Value {
        let registry = self.model_registry();
        let total = registry.rows.len();
        let rows: Vec<_> = registry.rows.into_iter().skip(offset).take(limit).collect();
        let next = offset.saturating_add(rows.len());
        json!({"schema_version":"aiseeu.model-registry.v1",
            "scope":{"project":self.scope.project,"revision":self.scope.revision},
            "columns":registry.headers,"rows":rows,"offset":offset,"total":total,
            "next_offset":if next<total {Some(next)} else {None},"note":registry.detail})
    }

    pub fn page(
        &self,
        source: &str,
        view: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Value, &'static str> {
        let s = self
            .sources
            .iter()
            .find(|s| s.id == source)
            .ok_or("unknown source; use get_project_overview")?;
        let cost = |h: &str| {
            matches!(
                h,
                "Estimated cost"
                    | "Cost coverage"
                    | "Before credits"
                    | "Credits"
                    | "Net"
                    | "Reported cost"
                    | "Positive reported cost"
                    | "LLM estimated cost"
            )
        };
        let identity = |h: &str| {
            matches!(
                h,
                "Provider"
                    | "Model"
                    | "Profile"
                    | "Resolution"
                    | "Run type"
                    | "Price model ID"
                    | "Currency"
                    | "Line item"
                    | "Cost type"
                    | "Token type"
                    | "Model requests"
                    | "Attempts"
                    | "Runs"
                    | "Generations"
                    | "SKU rows"
            )
        };
        let available = match view {
            "cost" => s.section.headers.iter().any(|h| cost(h)),
            "performance" => s.section.headers.iter().any(|h| h.contains("p95")),
            "models" => s.section.headers.contains(&"Model"),
            _ => true,
        };
        let columns: Vec<_> = s
            .section
            .headers
            .iter()
            .enumerate()
            .filter(|(_, h)| match view {
                "cost" => cost(h) || identity(h),
                "performance" => !cost(h),
                _ => true,
            })
            .collect();
        let total = if available { s.section.rows.len() } else { 0 };
        let rows: Vec<Vec<&String>> = if available {
            s.section
                .rows
                .iter()
                .skip(offset)
                .take(limit)
                .map(|r| columns.iter().filter_map(|(i, _)| r.get(*i)).collect())
                .collect()
        } else {
            vec![]
        };
        let next = offset.saturating_add(rows.len());
        Ok(json!({"schema_version":"aiseeu.source-metrics.v1",
            "scope":{"project":self.scope.project,"revision":self.scope.revision},
            "source":s.summary(),"view":view,"view_status":if available {"available"} else {"not_available"},
            "columns":columns.iter().map(|(_,h)| *h).collect::<Vec<_>>(),
            "rows":rows,"offset":offset,"total":total,"next_offset":if next<total {Some(next)} else {None},
            "note":self.note,"comparison_limit":"Observed groups only; workloads, quality and billing windows are not assumed equivalent. No ranking or verified savings."}))
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    #[test]
    fn registry_keeps_source_groups_and_unknowns_separate() {
        let source = |id: &str, cost: &str| {
            Source::new(
                id,
                id,
                Some(Ok(Section {
                    title: id.into(),
                    detail: format!("{id} window"),
                    headers: vec!["Model", "Model requests", "Estimated cost"],
                    rows: vec![
                        vec!["same-model".into(), "2".into(), cost.into()],
                        vec!["unknown".into(), "9".into(), "unknown".into()],
                    ],
                })),
                "",
                "",
            )
        };
        let view = Overview {
            scope: Scope {
                project: "fixture".into(),
                revision: "rev".into(),
            },
            note: "fixture".into(),
            sources: vec![source("local", "USD 0.1"), source("custom-demo", "unknown")],
        };
        let registry = view.model_registry();
        assert_eq!(registry.rows.len(), 2);
        assert_eq!(registry.rows[0][1], "local");
        assert_eq!(registry.rows[1][1], "custom-demo");
        assert_eq!(registry.rows[1][4], "unknown");
        assert_eq!(registry.rows[1][6], "Estimated cost: unknown");
        assert_eq!(view.model_registry_page(0, 1)["next_offset"], 1);
        assert_eq!(view.model_registry_page(1, 1)["next_offset"], Value::Null);
    }
}
