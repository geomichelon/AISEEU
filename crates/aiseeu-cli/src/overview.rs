//! SPDX-License-Identifier: Apache-2.0
//! Read-only presentation adapter over validated, source-scoped evidence.
use aiseeu_application::{
    RuntimeSource,
    billing::aggregate,
    pricing::{Catalog, Group, summarize_optional},
};
use aiseeu_domain::Scope;
use aiseeu_infrastructure::sqlite::SqliteStore;
use aiseeu_report::Report;
use std::{collections::BTreeMap, fmt::Write, path::Path};

pub(super) use aiseeu_report::overview::Section;
use aiseeu_report::overview::{Overview, Source};

fn runtime(
    root: &Path,
    scope: &Scope,
    title: &str,
    file: &str,
    catalog: Option<&Catalog>,
) -> Result<Section, String> {
    let path = root.join(file);
    super::onboarding::regular(&path)?;
    let store = SqliteStore::open_read_only(&path, scope.clone(), 10_000)
        .map_err(|_| "runtime store rejected")?;
    let events = store
        .load_runtime(scope)
        .map_err(|_| "runtime snapshot rejected")?;
    if events.is_empty() {
        return Ok(Section::status(
            title,
            "No stored attempts yet. No usage or cost conclusion.",
        ));
    }
    let summary = summarize_optional(catalog, scope, &events).map_err(|e| e.to_string())?;
    let mut durations: BTreeMap<Group, Vec<u64>> = BTreeMap::new();
    for event in &events {
        let group = Group {
            provider: event.provider.clone(),
            model: event.requested_model.clone(),
            profile: event.pricing_profile.clone(),
            resolution: event.image_resolution.clone(),
        };
        durations
            .entry(group)
            .or_default()
            .push(event.observation.duration_ms);
    }
    let mut rows = Vec::new();
    for (group, total) in summary.groups {
        let samples = durations
            .get_mut(&group)
            .ok_or("missing latency evidence")?;
        samples.sort_unstable();
        let rank = (samples.len() * 95).div_ceil(100);
        let p95 = samples[rank - 1];
        rows.push(vec![
            group.provider.unwrap_or_else(|| "unknown".into()),
            group.model.unwrap_or_else(|| "unknown".into()),
            group.profile.unwrap_or_else(|| "unknown".into()),
            group.resolution.unwrap_or_else(|| "—".into()),
            total.attempts.to_string(),
            total.failures.to_string(),
            total.unknown_outcomes.to_string(),
            total.confirmed_retries.to_string(),
            total.unresolved_retry_links.to_string(),
            format!("{p95} ms"),
            super::display_cost(total.known_cost),
            format!("{}/{}", total.known, total.attempts),
        ]);
    }
    let earliest = events
        .iter()
        .map(|e| e.observation.started_ms)
        .min()
        .ok_or("missing window")?;
    let latest = events
        .iter()
        .map(|e| e.observation.started_ms + e.observation.duration_ms)
        .max()
        .ok_or("missing window")?;
    let start = instant(earliest)?;
    let end = instant(latest)?;
    Ok(Section {
        title: title.into(),
        detail: format!(
            "{} observed attempts; observed time envelope {start} to {end}. Known estimate subtotal: {} (coverage {}/{}). Not proof of complete telemetry.",
            summary.total.attempts,
            super::display_cost(summary.total.known_cost),
            summary.total.known,
            summary.total.attempts
        ),
        headers: vec![
            "Provider",
            "Model",
            "Profile",
            "Resolution",
            "Attempts",
            "Failures",
            "Unknown outcomes",
            "Confirmed retries",
            "Unresolved links",
            "p95 latency",
            "Estimated cost",
            "Cost coverage",
        ],
        rows,
    })
}

fn instant(ms: u64) -> Result<String, String> {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .map_err(|_| "timestamp out of range")?
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| "timestamp unavailable".into())
}

fn money(n: i64) -> String {
    let v = n.unsigned_abs();
    format!(
        "{}{}.{:06}",
        if n < 0 { "-" } else { "" },
        v / 1_000_000,
        v % 1_000_000
    )
}

fn billing(root: &Path, scope: &Scope) -> Result<Section, String> {
    let (_, values) = super::connector::latest_google(root, scope)?;
    let rows = values
        .iter()
        .map(super::billing::parse_row)
        .collect::<Result<Vec<_>, _>>()?;
    let bill = aggregate(&rows).map_err(|e| e.to_string())?;
    let start = instant(bill.scope.start_ms)?;
    let end = instant(bill.scope.end_ms)?;
    Ok(Section {
        title: "Google Cloud billing".into(),
        detail: format!(
            "Latest saved query window: {start} to {end} (exclusive). Regular usage projection, not the final invoice; not attributed to individual models or attempts."
        ),
        headers: vec!["Currency", "Before credits", "Credits", "Net", "SKU rows"],
        rows: vec![vec![
            bill.scope.currency,
            money(bill.before_credits),
            money(bill.credits),
            money(bill.net),
            rows.len().to_string(),
        ]],
    })
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_html(scope: &Scope, note: &str, sections: &[Section], finding: &str) -> String {
    let mut html = String::from(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'sha256-LKCN7/oowRSRKA5+BVhB2/kWBTW8CuUM6cAk82AdWPc='; connect-src 'none'; base-uri 'none'; form-action 'none'"><title>AISeeU — Project overview</title><style>
:root{color-scheme:dark;font-family:system-ui,sans-serif;background:#101827;color:#e6edf8}body{max-width:1240px;margin:0 auto;padding:28px}h1{font-size:34px;margin:0}h2{font-size:21px;margin:0 0 8px}p{line-height:1.55;color:#bac9dc}section{background:#172438;border:1px solid #31435d;border-radius:14px;padding:20px;margin:18px 0}.table{overflow:auto}table{border-collapse:collapse;width:100%;font-size:14px}th,td{text-align:left;padding:11px;border-bottom:1px solid #31435d;white-space:nowrap}th{color:#8adfc5}nav{display:flex;gap:20px;margin-top:20px}a{color:#8adfc5}input,select,textarea,button{font:inherit;color:inherit;background:#101827;border:1px solid #526882;border-radius:6px;padding:8px}button{cursor:pointer}button:disabled{opacity:.5;cursor:not-allowed}label{display:flex;gap:5px;flex-direction:column;font-size:13px;color:#bac9dc}input[type=checkbox]{width:18px;height:18px}input[type=search]{width:min(100%,360px)}.form-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:12px;margin:12px 0}details{margin:12px 0}summary{cursor:pointer;color:#8adfc5}textarea{width:100%;box-sizing:border-box}td:last-child{white-space:normal;min-width:150px;max-width:420px}tr[hidden],[hidden]{display:none!important}@media(max-width:600px){body{padding:12px}section{padding:12px}nav{flex-wrap:wrap}}pre{white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.5;font:inherit}.muted{font-size:13px;color:#a6b8d0}code{overflow-wrap:anywhere}
</style></head><body><header><p class="muted">AISeeU Community · Local snapshot</p>"#,
    );
    let _ = write!(
        html,
        "<h1>{}</h1><p>Revision: <code>{}</code></p><p>{}</p></header>",
        escape(&scope.project),
        escape(&scope.revision),
        escape(note)
    );
    html.push_str(r##"<nav aria-label="Workspace"><a href="#connectors">Connectors</a><a href="#models">AI Models</a><a href="#builder">Add connector</a></nav>"##);
    for section in sections {
        let _ = write!(
            html,
            "<section{}><h2>{}</h2><p>{}</p>",
            match section.title.as_str() {
                "Connector Hub" => " id=\"connectors\"",
                "AI Model Registry" => " id=\"models\"",
                _ => "",
            },
            escape(&section.title),
            escape(&section.detail)
        );
        let hub = section.title == "Connector Hub";
        let models = section.title == "AI Model Registry";
        if hub {
            html.push_str(r##"<p><a href="#builder">+ Add connector</a></p><label>Search connectors<input type="search" id="connectors-search" placeholder="Provider, category or state"></label>"##);
        }
        if models {
            html.push_str(r#"<label>Search observed models<input type="search" id="models-search" placeholder="Model, source or metric"></label><p class="muted">Availability catalogs and code-detected model IDs are not yet collected.</p>"#);
        }
        if !section.rows.is_empty() {
            html.push_str("<div class=\"table\"><table><thead><tr>");
            for label in &section.headers {
                let _ = write!(html, "<th scope=\"col\">{}</th>", escape(label));
            }
            if hub {
                html.push_str("<th scope=\"col\">Select for plan</th>");
            }
            html.push_str("</tr></thead><tbody>");
            for row in &section.rows {
                html.push_str("<tr>");
                for cell in row {
                    let _ = write!(html, "<td>{}</td>", escape(cell));
                }
                if hub {
                    let command = row.last().map(String::as_str).unwrap_or("");
                    if !command.is_empty() {
                        let _ = write!(
                            html,
                            "<td><input type=\"checkbox\" aria-label=\"Select {}\" data-command=\"{}\"></td>",
                            escape(&row[0]),
                            escape(command)
                        );
                    } else {
                        html.push_str("<td>—</td>");
                    }
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table></div>");
        }
        if models && section.rows.is_empty() {
            html.push_str("<p>No named model evidence yet. Sync a configured source and regenerate the dashboard.</p>");
        }
        if hub {
            html.push_str("<h3>Connection plan</h3><p>Selection prepares commands only; it does not connect, activate or disable sources. Review and run commands in your project terminal.</p><pre id=\"connection-plan\"></pre>");
        }
        html.push_str("</section>");
    }
    render_builder(&mut html);
    let _ = write!(
        html,
        "<section><h2>Code evidence and recommendations</h2><pre>{}</pre></section><p class=\"muted\">Rerun aiseeu sync and aiseeu dashboard to create a fresh local snapshot. No network requests from this page.</p><script>{}</script></body></html>",
        escape(finding),
        include_str!("dashboard.js")
    );
    html
}

fn render_builder(html: &mut String) {
    html.push_str(include_str!("dashboard_builder.html"));
    for driver in ["https-json-map", "https-json"] {
        let draft = aiseeu_report::connector_contract::template("custom-example", driver)
            .expect("built-in connector template");
        let _ = write!(
            html,
            "<textarea hidden id=\"template-{}\">{}</textarea>",
            driver,
            escape(&draft.to_string())
        );
    }
}

pub(super) fn collect(root: &Path, scope: &Scope) -> Overview {
    let path = root.join("pricing.catalog");
    let catalog = super::onboarding::regular(&path)
        .and_then(|_| super::load_catalog(path.to_str().ok_or("invalid catalog path")?))
        .ok();
    let pricing = if catalog.is_some() {
        "Approved local price catalog loaded."
    } else {
        "No valid local price catalog; estimates remain unknown."
    };
    let provenance = if super::examples::is_offline(root) {
        "Synthetic example only; all evidence is fictional. Provider sync is disabled. "
    } else {
        ""
    };
    let note = format!(
        "{provenance}Sources may overlap and cover different periods. No cross-source totals or automatic attribution. {pricing}"
    );
    let (openai_cost, openai_usage) = match super::connector::config(root, scope, "openai") {
        Ok(_) => match super::openai_native::sections(root, scope) {
            Ok((cost, usage)) => (Some(Ok(cost)), Some(Ok(usage))),
            Err(e) => (Some(Err(e.clone())), Some(Err(e))),
        },
        Err(_) => (None, None),
    };
    let (anthropic_cost, anthropic_usage) = match super::connector::config(root, scope, "anthropic")
    {
        Ok(_) => match super::anthropic_native::sections(root, scope) {
            Ok((cost, usage)) => (Some(Ok(cost)), Some(Ok(usage))),
            Err(e) => (Some(Err(e.clone())), Some(Err(e))),
        },
        Err(_) => (None, None),
    };
    let mut sources = vec![
        Source::new(
            "local",
            "Local runtime (OpenTelemetry / imported)",
            Some(runtime(
                root,
                scope,
                "Local runtime (OpenTelemetry / imported)",
                "telemetry.sqlite",
                catalog.as_ref(),
            )),
            "Snapshot unavailable or rejected. Run aiseeu doctor.",
            "",
        ),
        Source::new(
            "datadog",
            "Datadog",
            super::connector::config(root, scope, "datadog")
                .ok()
                .map(|_| {
                    runtime(
                        root,
                        scope,
                        "Datadog",
                        "connector-datadog.sqlite",
                        catalog.as_ref(),
                    )
                }),
            "Configured; no readable snapshot. Run aiseeu sync datadog.",
            "Not configured or invalid. Run aiseeu connect datadog.",
        ),
        Source::new(
            "google",
            "Google Cloud billing",
            super::connector::config(root, scope, "google")
                .ok()
                .map(|_| billing(root, scope)),
            "Configured; no valid saved billing snapshot. Run aiseeu sync google.",
            "Not configured or invalid. Run aiseeu connect google.",
        ),
        Source::new(
            "langfuse",
            "Langfuse",
            super::connector::config(root, scope, "langfuse")
                .ok()
                .map(|_| super::langfuse::section(root, scope)),
            "Configured; no valid saved snapshot. Run aiseeu sync langfuse.",
            "Not configured or invalid. Run aiseeu connect langfuse.",
        ),
        Source::new(
            "langsmith",
            "LangSmith",
            super::connector::config(root, scope, "langsmith")
                .ok()
                .map(|_| super::langsmith::section(root, scope)),
            "Configured; no valid saved snapshot. Run aiseeu sync langsmith.",
            "Not configured or invalid. Run aiseeu connect langsmith.",
        ),
        Source::new(
            "openai",
            "OpenAI reported billing",
            openai_cost,
            "Configured; no valid saved snapshot. Run aiseeu sync openai.",
            "Not configured or invalid. Run aiseeu connect openai.",
        ),
        Source::new(
            "openai-usage",
            "OpenAI completions usage",
            openai_usage,
            "Configured; no valid saved snapshot. Run aiseeu sync openai.",
            "Not configured or invalid. Run aiseeu connect openai.",
        ),
        Source::new(
            "anthropic",
            "Anthropic reported billing",
            anthropic_cost,
            "Configured; no valid saved snapshot. Run aiseeu sync anthropic.",
            "Not configured or invalid. Run aiseeu connect anthropic.",
        ),
        Source::new(
            "replicate",
            "Replicate selected predictions",
            super::connector::config(root, scope, "replicate")
                .ok()
                .map(|_| super::replicate_native::section(root, scope)),
            "Configured; no valid saved snapshot. Run aiseeu sync replicate.",
            "Not configured or invalid. Run aiseeu connect replicate.",
        ),
        Source::new(
            "anthropic-usage",
            "Anthropic workspace usage",
            anthropic_usage,
            "Configured; no valid saved snapshot. Run aiseeu sync anthropic.",
            "Not configured or invalid. Run aiseeu connect anthropic.",
        ),
    ];
    sources.extend(super::connector_builder::sections(root, scope));
    Overview {
        scope: scope.clone(),
        note,
        sources,
    }
}

pub(super) fn run(
    root: &Path,
    scope: &Scope,
    report: Option<Report>,
    dashboard: bool,
    open: bool,
) -> Result<(), String> {
    let overview = collect(root, scope);
    let hub = overview.connector_hub();
    let hub_rows = hub["connectors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            ["name", "category", "state", "rows", "credential", "next"]
                .iter()
                .map(|key| {
                    if *key == "state" {
                        return match item["state"].as_str() {
                            Some("saved_snapshot") => "Saved evidence",
                            Some("empty_snapshot") => "Configured / empty",
                            Some("unavailable") => "Unavailable / no valid snapshot",
                            _ => "Not configured / invalid",
                        }
                        .into();
                    }
                    item[*key]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| item[*key].to_string())
                })
                .collect()
        })
        .collect();
    let registry = overview.model_registry();
    let note = overview.note;
    let mut sections: Vec<_> = overview.sources.into_iter().map(|s| s.section).collect();
    sections.insert(0, Section {
        title: "Connector Hub".into(),
        detail: "Saved state only; not a live connectivity check. Select connectors for a terminal plan or add a custom manifest.".into(),
        headers: vec!["Connector", "Category", "Saved state", "Rows", "Credential name", "Next command"],
        rows: hub_rows,
    });
    sections.insert(1, registry);
    let finding = report.map_or_else(|| "Finding unavailable: configure a reviewed callsite, catalog and local telemetry. Run aiseeu doctor. No savings claim.".into(), |r| r.markdown());
    if dashboard {
        let html = render_html(scope, &note, &sections, &finding);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "clock unavailable")?
            .as_nanos();
        let path = root.join(format!("dashboard-{stamp}-{}.html", std::process::id()));
        super::onboarding::write_new(&path, &html)?;
        println!("Private dashboard: {}", path.display());
        if !(open
            && cfg!(target_os = "macos")
            && std::process::Command::new("/usr/bin/open")
                .arg(&path)
                .status()
                .is_ok_and(|s| s.success()))
        {
            println!("Open the displayed file in your browser.");
        }
    } else {
        println!(
            "AISeeU — Project overview: {} / revision {}",
            scope.project, scope.revision
        );
        println!("{note}");
        for section in &sections {
            println!("\n{}\n{}", section.title, section.detail);
            for row in &section.rows {
                println!(
                    "{}",
                    section
                        .headers
                        .iter()
                        .zip(row)
                        .map(|(h, value)| format!("{h}: {value}"))
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
            }
        }
        println!("\nCode evidence and recommendations\n{finding}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escapes_all_evidence_and_has_no_remote_assets() {
        let scope = Scope {
            project: "test<script>".into(),
            revision: "fixture".into(),
        };
        let sections = vec![Section {
            title: "test".into(),
            detail: "<img src=x>".into(),
            headers: vec!["model"],
            rows: vec![vec!["<script>alert(1)</script>".into()]],
        }];
        let html = render_html(&scope, "note", &sections, "<script>bad</script>");
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(!html.contains("<script>bad</script>"));
        assert!(html.contains("connect-src 'none'"));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("default-src 'none'"));
    }
}
