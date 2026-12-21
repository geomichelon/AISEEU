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
                "local" | "connector-registry" | "openai-usage" | "anthropic-usage" => return None,
                id => id,
            };
            let next = match source.state {
                "not_configured_or_invalid" => format!("aiseeu connect {id}"),
                "unavailable" => format!("aiseeu connector test {id}; then aiseeu sync {id}"),
                _ => format!("aiseeu sync {id}"),
            };
            let credential = match id {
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
            Some(json!({"id":id,"state":source.state,"rows":source.section.rows.len(),"next":next,"credential":credential}))
        }).collect();
        json!({"schema":"aiseeu.connector-hub.v1","project":self.scope.project,"revision":self.scope.revision,"connectors":connectors,"custom":"aiseeu connector template custom-NAME https-json-map","note":"Local saved state only. No credentials read, network accessed or commands executed. Review commands before running."})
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
