//! SPDX-License-Identifier: Apache-2.0
//! Composition root for the offline synthetic demo.

use aiseeu_application::{RuntimeSink, inspect};
use aiseeu_infrastructure::{SyntheticSource, demo_scope, memory::MemorySink, sqlite::SqliteStore};
use std::process::ExitCode;
use std::sync::Arc;

const HELP: &str = "AISeeU foundation and experimental OTLP receiver\n\
Usage: aiseeu <demo|ingest serve --project ID --revision ID [--listen ADDR] [--db PATH]|--help|--version>\n\
demo: inspect built-in synthetic evidence; no network or provider calls\n\
ingest serve: experimental loopback OTLP/HTTP protobuf receiver; volatile memory by default, optional local SQLite";

fn display_cost(amount: Option<u64>) -> String {
    match amount {
        Some(micros) => format!("USD {}.{:06}", micros / 1_000_000, micros % 1_000_000),
        None => "unknown".to_string(),
    }
}

fn demo() -> Result<(), String> {
    let f = inspect(&SyntheticSource, &demo_scope()).map_err(|error| error.to_string())?;
    println!("AISeeU — synthetic fixture only (not Archmazing data)");
    println!(
        "Project: {} / revision: {}",
        f.scope.project, f.scope.revision
    );
    println!("Observed unique attempts: {}", f.attempts);
    println!("Confirmed retries: {}", f.confirmed_retries);
    println!("Timeout-related retries: {}", f.timeout_retries);
    println!("Unresolved retry links: {}", f.unresolved_retry_links);
    println!(
        "Known-cost attempts: {}/{}",
        f.known_cost_attempts, f.attempts
    );
    println!(
        "Known estimated cost subtotal: {}",
        display_cost(f.known_cost_usd_micros)
    );
    println!(
        "Known confirmed-retry cost subtotal: {}",
        display_cost(f.retry_cost_usd_micros)
    );
    println!("Cost coverage is partial; these are not actual charges or savings.");
    println!("Price catalog versions: {}", f.catalog_versions.join(", "));
    println!(
        "Synthetic callsite: {}:{}; policy {}:{}",
        f.code.relative_path, f.code.line, f.code.policy_path, f.code.policy_line
    );
    println!("Code evidence: {}", f.code.evidence_id);
    println!("Runtime evidence: {}", f.evidence_ids.join(", "));
    if f.timeout_retries > 0 {
        println!(
            "Hypothesis: review retry/backoff policy; a source match is not proof of causation."
        );
        println!(
            "Validation: compare equivalent workloads, success, p95 latency, quality and known cost coverage."
        );
        println!("Savings: unknown until measured. No change applied.");
    }
    Ok(())
}

fn receive(project: &str, revision: &str, listen: &str, db: Option<&str>) -> Result<(), String> {
    let mut scope = demo_scope();
    scope.project = project.into();
    scope.revision = revision.into();
    let addr: std::net::SocketAddr = listen.parse().map_err(|_| "invalid listen address")?;
    if !addr.ip().is_loopback() {
        return Err("receiver must bind to loopback".into());
    }
    let sink: Arc<dyn RuntimeSink> = match db {
        Some(path) => Arc::new(
            SqliteStore::open(std::path::Path::new(path), scope.clone(), 10_000)
                .map_err(|error| format!("SQLite open rejected: {error:?}"))?,
        ),
        None => Arc::new(
            MemorySink::new(scope.clone(), 10_000).map_err(|_| "invalid scope or capacity")?,
        ),
    };
    aiseeu_otlp::serve(addr, scope, sink)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            println!("{HELP}");
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{HELP}");
        }
        [arg] if arg == "--version" || arg == "-V" => {
            println!("aiseeu {}", env!("CARGO_PKG_VERSION"));
        }
        [arg] if arg == "demo" => {
            if let Err(error) = demo() {
                eprintln!("demo failed: {error}");
                return ExitCode::FAILURE;
            }
        }
        [ingest, serve, p, project, r, revision, options @ ..]
            if ingest == "ingest" && serve == "serve" && p == "--project" && r == "--revision" =>
        {
            let mut listen = None;
            let mut db = None;
            for pair in options.chunks(2) {
                match pair {
                    [flag, value] if flag == "--listen" && listen.is_none() => {
                        listen = Some(value.as_str())
                    }
                    [flag, value] if flag == "--db" && db.is_none() => db = Some(value.as_str()),
                    _ => {
                        eprintln!("invalid receiver options\n{HELP}");
                        return ExitCode::from(2);
                    }
                }
            }
            if let Err(error) = receive(project, revision, listen.unwrap_or("127.0.0.1:4318"), db) {
                eprintln!("receiver failed: {error}");
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("unknown command\n{HELP}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
