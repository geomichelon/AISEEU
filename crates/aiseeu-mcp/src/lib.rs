//! SPDX-License-Identifier: Apache-2.0
//! Narrow read-only MCP stdio transport. No network, dynamic paths or mutations.

use aiseeu_report::{Report, intelligence::Snapshot, overview::Overview};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

const MAX_REQUEST_BYTES: u64 = 64 * 1024;
const PROTOCOL: &str = "2025-11-25";
const SUPPORTED: &[&str] = &[PROTOCOL, "2025-06-18", "2025-03-26", "2024-11-05"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    New,
    Initializing,
    Ready,
}

fn reply(id: &Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn text_result(text: String, is_error: bool) -> Value {
    json!({"content":[{"type":"text","text":text}],"isError":is_error})
}
fn data(value: &Value) -> Value {
    text_result(value.to_string(), false)
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}

fn tool(name: &str, description: &str, input: Value) -> Value {
    json!({"name":name,"description":description,"inputSchema":input,
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}})
}

pub fn tools() -> Value {
    json!({"tools":[
        tool("list_findings","List the selected snapshot's zero or one retry-cost findings.",schema(json!({}), &[])),
        tool("get_finding","Read the retry-cost finding; no source code snippets.",schema(json!({"id":{"type":"string","enum":["retry-cost"]}}), &["id"])),
        tool("list_evidence","Page evidence identifiers from the matched finding (100 per page).",schema(json!({"offset":{"type":"integer","minimum":0,"maximum":10000}}), &[])),
        tool("get_evidence","Read allowlisted metadata for one evidence ID from the matched finding.",schema(json!({"id":{"type":"string","maxLength":128}}), &["id"])),
        tool("get_project_health","Read snapshot scope, analysis status, and coverage.",schema(json!({}), &[])),
        tool("get_report","Read the schema-versioned report as JSON or Markdown.",schema(json!({"format":{"type":"string","enum":["json","markdown"]}}), &["format"]))
    ]})
}

fn call(report: &Report, name: &str, args: &Value) -> Result<Value, &'static str> {
    let obj = args.as_object().ok_or("arguments must be an object")?;
    let allowed: &[&str] = match name {
        "list_findings" | "get_project_health" => &[],
        "get_finding" | "get_evidence" => &["id"],
        "list_evidence" => &["offset"],
        "get_report" => &["format"],
        _ => return Err("unknown tool"),
    };
    if obj.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("unexpected arguments");
    }
    Ok(match name {
        "list_findings" => data(
            &json!({"status":report.json()["status"],"findings":report.finding().map(|f| vec![f]).unwrap_or_default()}),
        ),
        "get_finding" => {
            if args["id"].as_str() != Some("retry-cost") {
                return Err("invalid finding id");
            }
            report
                .finding()
                .map(data)
                .unwrap_or_else(|| text_result("No finding in this snapshot.".into(), true))
        }
        "get_evidence" => {
            let id = args["id"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .ok_or("invalid evidence id")?;
            report.evidence(id).map(data).unwrap_or_else(|| {
                text_result("Evidence not available in this finding.".into(), true)
            })
        }
        "list_evidence" => {
            let offset = match obj.get("offset") {
                None => 0,
                Some(v) => v.as_u64().filter(|n| *n <= 10000).ok_or("invalid offset")? as usize,
            };
            data(&report.evidence_page(offset))
        }
        "get_project_health" => data(&json!({
            "scope":report.json()["scope"],"status":report.json()["status"],
            "source_coverage":report.json()["source_coverage"],"snapshot":report.json()["snapshot"],
        })),
        "get_report" => match args["format"].as_str() {
            Some("json") => data(report.json()),
            Some("markdown") => text_result(report.markdown(), false),
            _ => return Err("invalid format"),
        },
        _ => return Err("unknown tool"),
    })
}

fn project_tools() -> Value {
    let mut all = tools();
    let list = all["tools"].as_array_mut().expect("static tool list");
    let empty = || schema(json!({}), &[]);
    let page = || {
        schema(
            json!({
                "source":{"type":"string","description":"Source ID from get_project_overview","maxLength":64},
                "offset":{"type":"integer","minimum":0,"maximum":10000},
                "limit":{"type":"integer","minimum":1,"maximum":50}
            }),
            &["source"],
        )
    };
    let intelligence_page = || {
        schema(
            json!({"offset":{"type":"integer","minimum":0,"maximum":2048},"limit":{"type":"integer","minimum":1,"maximum":50}}),
            &[],
        )
    };
    let mut model_page = intelligence_page();
    model_page["properties"]["view"] = json!({"type":"string","enum":["models","configuration"]});
    list.extend([
        tool("get_callsite_inventory","Read prepared selected-file callsite evidence.",intelligence_page()),
        tool("get_model_intelligence","Read prepared identity matches or configuration candidates. Neither proves execution or availability.",model_page),
        tool("get_recommendation_review","Read prepared review candidates, not verified savings.",intelligence_page()),
        tool("get_recommendation_validation","Read prepared owner-reviewed benchmark result, not production savings.",intelligence_page()),
        tool("get_project_overview", "Discover source IDs, snapshot state, evidence coverage and limitations.", empty()),
        tool("get_model_registry", "Page saved observed model groups across sources without merging overlapping evidence.", schema(json!({"offset":{"type":"integer","minimum":0,"maximum":100000},"limit":{"type":"integer","minimum":1,"maximum":50}}), &[])),
        tool("get_connector_hub", "Read saved connector state and suggested CLI commands; no secret or network access.", empty()),
        tool("get_source_health", "Read saved source status; not a live connectivity check.", empty()),
        tool("get_source_metrics", "Page all observed metrics for one source, without combining sources.", page()),
        tool("get_costs", "Page one source's cost and coverage evidence; estimates are not invoices.", page()),
        tool("get_performance", "Page one source's observed latency and outcome evidence.", page()),
        tool("compare_models", "Read observed model groups within one source. No quality ranking or equal-workload assumption.", page()),
        tool("get_findings", "List evidence-backed retry-cost findings, if available.", empty()),
        tool("get_recommendations", "Read evidence-backed hypotheses and validation guidance, not verified savings.", empty()),
        tool("get_code_analysis", "Read selected committed-code evidence and its coverage, not raw source.", empty()),
        tool("get_connector_schema","Read the versioned connector manifest and canonical snapshot contract.",empty()),
        tool("discover_connector","Discover supported connector drivers and project source status; no external discovery.",empty()),
        tool("generate_connector_template","Generate an in-memory manifest draft. No file written or network.",schema(json!({"id":{"type":"string","maxLength":48},"driver":{"type":"string","enum":["https-json","cloudflare-analytics","https-json-map"]}}), &["id","driver"])),
        tool("validate_connector","Validate manifest structure only; not a security audit or installation.",schema(json!({"manifest":{"type":"object"}}), &["manifest"])),
        tool("test_connector","Validate a synthetic canonical snapshot against given manifest and current project. No provider contacted.",schema(json!({"manifest":{"type":"object"},"snapshot":{"type":"object"}}), &["manifest","snapshot"])),
        tool("preview_connector_mapping","Transform synthetic redacted sample pages in memory; no network or writes.",schema(json!({"manifest":{"type":"object"},"sample":{"type":"object"}}), &["manifest","sample"])),
        tool("get_connector_status","Read installed source snapshot status, not live connectivity.",schema(json!({"id":{"type":"string","maxLength":48}}), &["id"])) ,
    ]);
    all
}

fn call_project(
    overview: &Overview,
    report: Option<&Report>,
    intelligence: Option<&Snapshot>,
    name: &str,
    args: &Value,
) -> Result<Value, &'static str> {
    let obj = args.as_object().ok_or("arguments must be an object")?;
    let status = report.map_or("unavailable", |r| {
        r.json()["status"].as_str().unwrap_or("unavailable")
    });
    let finding = report.and_then(Report::finding);
    use aiseeu_report::connector_contract as contract;
    let result = match name {
        "get_callsite_inventory"
        | "get_model_intelligence"
        | "get_recommendation_review"
        | "get_recommendation_validation" => {
            if obj.keys().any(|k| {
                !(["offset", "limit"].contains(&k.as_str())
                    || name == "get_model_intelligence" && k == "view")
            }) {
                return Err("unexpected arguments");
            }
            let number = |key: &str, default: u64, min: u64, max: u64| match obj.get(key) {
                None => Ok(default as usize),
                Some(v) => v
                    .as_u64()
                    .filter(|n| (min..=max).contains(n))
                    .map(|n| n as usize)
                    .ok_or("invalid pagination"),
            };
            let view = match name {
                "get_callsite_inventory" => "callsites",
                "get_model_intelligence" => match obj.get("view") {
                    None => "models",
                    Some(v) if v == "models" => "models",
                    Some(v) if v == "configuration" => "configuration",
                    _ => return Err("invalid model intelligence view"),
                },
                "get_recommendation_review" => "recommendations",
                _ => "validation",
            };
            Snapshot::page(
                intelligence,
                &overview.scope,
                view,
                number("offset", 0, 0, 2048)?,
                number("limit", 20, 1, 50)?,
            )?
        }
        "get_connector_hub" if obj.is_empty() => overview.connector_hub(),
        "get_model_registry" => {
            if obj
                .keys()
                .any(|k| !["offset", "limit"].contains(&k.as_str()))
            {
                return Err("unexpected arguments");
            }
            let bounded = |key: &str, default: u64, min: u64, max: u64| match obj.get(key) {
                None => Ok(default as usize),
                Some(v) => v
                    .as_u64()
                    .filter(|n| (min..=max).contains(n))
                    .map(|n| n as usize)
                    .ok_or("invalid pagination"),
            };
            overview.model_registry_page(
                bounded("offset", 0, 0, 100000)?,
                bounded("limit", 20, 1, 50)?,
            )
        }
        "get_connector_schema" | "discover_connector" if obj.is_empty() => {
            let mut info = contract::schema_info();
            if name == "discover_connector" {
                info["sources"] = overview.summary()["sources"].clone();
            }
            info
        }
        "generate_connector_template" if obj.len() == 2 => {
            let id = args["id"].as_str().ok_or("invalid ID")?;
            let driver = args["driver"].as_str().ok_or("invalid driver")?;
            json!({"manifest":contract::template(id,driver)?,"install":"Review and save manifest; developer runs aiseeu connector install FILE --apply. No write performed."})
        }
        "validate_connector" if obj.len() == 1 && obj.contains_key("manifest") => {
            match contract::validate_manifest(&args["manifest"]) {
                Ok(()) => {
                    json!({"valid":true,"scope":"structure only; explicit approval required"})
                }
                Err(e) => json!({"valid":false,"reason":e}),
            }
        }
        "test_connector"
            if obj.len() == 2 && obj.contains_key("manifest") && obj.contains_key("snapshot") =>
        {
            let m = &args["manifest"];
            let v = &args["snapshot"];
            let result = contract::validate_manifest(m)
                .and_then(|_| {
                    let expected = if m["driver"] == "https-json-map" {
                        contract::SNAPSHOT_V2
                    } else {
                        contract::SNAPSHOT
                    };
                    if v["schema"] != expected {
                        return Err("snapshot version differs from manifest driver");
                    }
                    contract::validate_snapshot(
                        v,
                        m["id"].as_str().ok_or("invalid ID")?,
                        &overview.scope,
                    )
                })
                .and_then(|_| {
                    if v["end_ms"].as_u64().unwrap() - v["start_ms"].as_u64().unwrap()
                        != m["hours"].as_u64().unwrap() * 3_600_000
                    {
                        Err("window differs from manifest")
                    } else {
                        Ok(())
                    }
                });
            match result {
                Ok(()) => {
                    json!({"valid":true,"scope":"synthetic contract test only; no live API accessed"})
                }
                Err(e) => json!({"valid":false,"reason":e}),
            }
        }
        "preview_connector_mapping"
            if obj.len() == 2 && obj.contains_key("manifest") && obj.contains_key("sample") =>
        {
            match aiseeu_report::universal::project(
                &args["manifest"],
                &args["sample"],
                &overview.scope,
            ) {
                Ok(v) => {
                    json!({"valid":true,"snapshot":v,"scope":"synthetic offline projection; no provider contacted or file saved"})
                }
                Err(e) => json!({"valid":false,"reason":e}),
            }
        }
        "get_connector_status" if obj.len() == 1 => {
            let id = args["id"]
                .as_str()
                .filter(|s| {
                    contract::valid_id(s) || overview.sources.iter().any(|source| source.id == *s)
                })
                .ok_or("unknown connector ID; use discover_connector for source IDs")?;
            let summary = overview.summary();
            let source = summary["sources"]
                .as_array()
                .and_then(|a| a.iter().find(|s| s["source"] == id));
            json!({"source":id,"snapshot":source,"status":if source.is_some(){"saved_source_status"}else{"not_installed"},"note":"No live check; restart after sync."})
        }
        "get_connector_schema"
        | "discover_connector"
        | "generate_connector_template"
        | "validate_connector"
        | "test_connector"
        | "preview_connector_mapping"
        | "get_connector_status" => return Err("invalid connector tool arguments"),

        "get_source_metrics" | "get_costs" | "get_performance" | "compare_models" => {
            if obj
                .keys()
                .any(|k| !["source", "offset", "limit"].contains(&k.as_str()))
            {
                return Err("unexpected arguments");
            }
            let source = args["source"].as_str().ok_or("source is required")?;
            let number =
                |key: &str, default: u64, min: u64, max: u64| -> Result<usize, &'static str> {
                    match obj.get(key) {
                        None => Ok(default as usize),
                        Some(v) => v
                            .as_u64()
                            .filter(|n| (min..=max).contains(n))
                            .map(|n| n as usize)
                            .ok_or("invalid pagination"),
                    }
                };
            let view = match name {
                "get_costs" => "cost",
                "get_performance" => "performance",
                "compare_models" => "models",
                _ => "all",
            };
            return overview
                .page(
                    source,
                    view,
                    number("offset", 0, 0, 10000)?,
                    number("limit", 20, 1, 50)?,
                )
                .map(|v| data(&v));
        }
        "get_project_overview"
        | "get_source_health"
        | "get_findings"
        | "get_recommendations"
        | "get_code_analysis" => {
            if !obj.is_empty() {
                return Err("unexpected arguments");
            }
            match name {
                "get_project_overview" | "get_source_health" => {
                    let mut summary = overview.summary();
                    summary["code_analysis_status"] = json!(status);
                    summary
                }
                "get_findings" => {
                    json!({"status":status,"scope":overview.summary()["scope"],"findings":finding.into_iter().collect::<Vec<_>>()})
                }
                "get_recommendations" => {
                    json!({"status":status,"scope":overview.summary()["scope"],
                    "hypothesis":finding.map(|f| &f["hypothesis"]),
                    "code":finding.map(|f| &f["code"]),
                    "evidence_ids_preview":finding.map(|f| &f["evidence_ids_preview"]),
                    "verified_savings_usd_micros":null,
                    "note":"Use equivalent workloads and measure cost, errors, latency and quality before approving changes. No finding is not proof of health."})
                }
                _ => json!({"status":status,"scope":overview.summary()["scope"],
                    "rule":report.map(|r| &r.json()["rule"]),"source_coverage":report.map(|r| &r.json()["source_coverage"]),
                    "code":finding.map(|f| &f["code"]),
                    "note":"Selected committed syntax only; no proof of causation, full architecture coverage or complexity."}),
            }
        }
        _ => {
            if let Some(report) = report {
                return call(report, name, args);
            }
            match name {
                "get_project_health" | "list_findings" if obj.is_empty() => {
                    if name == "get_project_health" {
                        let mut summary = overview.summary();
                        summary["status"] = json!("overview_only");
                        summary
                    } else { json!({"status":"unavailable","findings":[]}) }
                }
                "get_finding" | "get_evidence" | "list_evidence" | "get_report" => return Ok(text_result("Detailed report unavailable. Review code, catalog and local telemetry with aiseeu doctor.".into(), true)),
                _ => return Err("unknown tool or invalid arguments"),
            }
        }
    };
    Ok(data(&result))
}

fn handle(
    report: Option<&Report>,
    overview: Option<&Overview>,
    intelligence: Option<&Snapshot>,
    state: &mut State,
    request: Value,
) -> Option<Value> {
    let id = request.get("id").unwrap_or(&Value::Null);
    let is_notification = request.get("id").is_none();
    if request["jsonrpc"] != "2.0"
        || !request["method"].is_string()
        || !(is_notification || id.is_string() || id.as_i64().is_some() || id.as_u64().is_some())
    {
        return Some(error(&Value::Null, -32600, "Invalid Request"));
    }
    let method = request["method"].as_str().unwrap_or("");
    if is_notification {
        if method == "notifications/initialized" && *state == State::Initializing {
            *state = State::Ready;
        }
        return None;
    }
    let params = &request["params"];
    if method == "initialize" {
        if *state != State::New {
            return Some(error(id, -32600, "Already initialized"));
        }
        let Some(version) = params["protocolVersion"].as_str() else {
            return Some(error(id, -32602, "Missing protocolVersion"));
        };
        if !params["capabilities"].is_object()
            || !params["clientInfo"]["name"].is_string()
            || !params["clientInfo"]["version"].is_string()
        {
            return Some(error(id, -32602, "Invalid initialization parameters"));
        }
        let version = if SUPPORTED.contains(&version) {
            version
        } else {
            PROTOCOL
        };
        *state = State::Initializing;
        return Some(reply(
            id,
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
            "serverInfo":{"name":"aiseeu","version":env!("CARGO_PKG_VERSION")},
            "instructions":"Read-only project/revision snapshot. Restart after sync. No source edits, commands or AI calls."}),
        ));
    }
    if method == "ping" {
        return Some(reply(id, json!({})));
    }
    if *state != State::Ready {
        return Some(error(id, -32002, "Server not initialized"));
    }
    Some(match method {
        "tools/list" => {
            if !params.is_null()
                && !params.as_object().is_some_and(|p| {
                    p.keys()
                        .all(|k| k == "_meta" || (k == "cursor" && p[k].is_null()))
                })
            {
                error(id, -32602, "Unsupported tools/list parameters")
            } else {
                reply(
                    id,
                    if overview.is_some() {
                        project_tools()
                    } else {
                        tools()
                    },
                )
            }
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "Invalid tool name"));
            };
            let empty = json!({});
            let args = params.get("arguments").unwrap_or(&empty);
            match if let Some(overview) = overview {
                call_project(overview, report, intelligence, name, args)
            } else if let Some(report) = report {
                call(report, name, args)
            } else {
                Err("snapshot unavailable")
            } {
                Ok(result) => reply(id, result),
                Err(message) => error(id, -32602, message),
            }
        }
        _ => error(id, -32601, "Method not found"),
    })
}

/// One UTF-8 JSON message per line. Oversized input terminates the connection;
/// EOF is normal shutdown. stdout contains only protocol responses.
pub fn serve(report: &Report, input: impl BufRead, output: impl Write) -> io::Result<()> {
    serve_inner(Some(report), None, None, input, output)
}

pub fn serve_project(
    overview: &Overview,
    report: Option<&Report>,
    input: impl BufRead,
    output: impl Write,
) -> io::Result<()> {
    serve_inner(report, Some(overview), None, input, output)
}

pub fn serve_project_with_intelligence(
    overview: &Overview,
    report: Option<&Report>,
    intelligence: Option<&Snapshot>,
    input: impl BufRead,
    output: impl Write,
) -> io::Result<()> {
    serve_inner(report, Some(overview), intelligence, input, output)
}

fn serve_inner(
    report: Option<&Report>,
    overview: Option<&Overview>,
    intelligence: Option<&Snapshot>,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut state = State::New;
    loop {
        let mut line = Vec::new();
        if (&mut input)
            .take(MAX_REQUEST_BYTES + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        if line.len() as u64 > MAX_REQUEST_BYTES || !line.ends_with(b"\n") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "MCP request too large or missing newline",
            ));
        }
        let response = match serde_json::from_slice::<Value>(&line) {
            Ok(request) => handle(report, overview, intelligence, &mut state, request),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut output, &response)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}
