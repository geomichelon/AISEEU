//! SPDX-License-Identifier: Apache-2.0
//! Narrow read-only MCP stdio transport. No network, dynamic paths or mutations.

use aiseeu_report::Report;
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

fn handle(report: &Report, state: &mut State, request: Value) -> Option<Value> {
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
            "instructions":"Read-only explicit project/revision/callsite snapshot. No source edits, commands or AI calls."}),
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
                reply(id, tools())
            }
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "Invalid tool name"));
            };
            let empty = json!({});
            let args = params.get("arguments").unwrap_or(&empty);
            match call(report, name, args) {
                Ok(result) => reply(id, result),
                Err(message) => error(id, -32602, message),
            }
        }
        _ => error(id, -32601, "Method not found"),
    })
}

/// One UTF-8 JSON message per line. Oversized input terminates the connection;
/// EOF is normal shutdown. stdout contains only protocol responses.
pub fn serve(report: &Report, mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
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
            Ok(request) => handle(report, &mut state, request),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut output, &response)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}
