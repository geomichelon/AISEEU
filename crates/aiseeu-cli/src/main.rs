//! SPDX-License-Identifier: Apache-2.0
//! Composition root for the offline synthetic demo.

use aiseeu_application::{
    RuntimeSink, RuntimeSource, inspect,
    pricing::{Catalog, MAX_CATALOG_BYTES, Totals, summarize},
};
use aiseeu_infrastructure::{SyntheticSource, demo_scope, memory::MemorySink, sqlite::SqliteStore};
use std::io::Read;
use std::process::ExitCode;
use std::sync::Arc;

const HELP: &str = "AISeeU foundation and experimental OTLP receiver\n\
Usage: aiseeu <demo|ingest serve --project ID --revision ID [--listen ADDR] [--db PATH]|cost estimate --project ID --revision ID --db PATH --catalog PATH|--help|--version>\n\
demo: inspect built-in synthetic evidence; no network or provider calls\n\
ingest serve: experimental loopback OTLP/HTTP protobuf receiver; volatile memory by default, optional local SQLite\n\
cost estimate: read-only estimated costs using a user-supplied versioned catalog";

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

fn print_totals(total: &Totals) {
    println!("Observed attempts: {}", total.attempts);
    println!(
        "Failures (error/timeout): {}; unknown outcomes: {}",
        total.failures, total.unknown_outcomes
    );
    println!(
        "Confirmed retries: {}; unresolved retry links: {}",
        total.confirmed_retries, total.unresolved_retry_links
    );
    println!("Known-cost attempts: {}/{}", total.known, total.attempts);
    println!(
        "Known estimated cost subtotal: {}",
        display_cost(total.known_cost)
    );
    println!(
        "Known estimated failed-attempt subtotal: {}",
        display_cost(total.known_failure_cost)
    );
    println!(
        "Known estimated confirmed-retry subtotal: {}",
        display_cost(total.known_retry_cost)
    );
    for (reason, count) in &total.unknown {
        println!("Unknown cost ({reason:?}): {count}");
    }
}

fn estimate(project: &str, revision: &str, db: &str, catalog: &str) -> Result<(), String> {
    let mut scope = demo_scope();
    scope.project = project.into();
    scope.revision = revision.into();
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|_| "catalog unavailable")?
        .take((MAX_CATALOG_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| "catalog read rejected")?;
    let catalog = Catalog::parse(&text).map_err(|e| e.to_string())?;
    let reader = SqliteStore::open_read_only(std::path::Path::new(db), scope.clone(), 10_000)
        .map_err(|e| format!("SQLite read rejected: {e:?}"))?;
    let events = reader
        .load_runtime(&scope)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    let report = summarize(&catalog, &scope, &events).map_err(|e| e.to_string())?;
    println!("AISeeU — configured estimates, not billed charges or guaranteed savings");
    println!("Project: {project} / revision: {revision}");
    println!(
        "Catalog: {} / provenance: {} / validity: {}..{} ms UTC (exclusive end)",
        catalog.version, catalog.provenance, catalog.valid_from_ms, catalog.valid_until_ms
    );
    println!(
        "All stored attempts in scope; unsupported charges and missing telemetry may be absent."
    );
    print_totals(&report.total);
    for (group, totals) in report.groups {
        println!(
            "Provider/model/profile/resolution: {}/{}/{}/{}",
            group.provider.as_deref().unwrap_or("unknown"),
            group.model.as_deref().unwrap_or("unknown"),
            group.profile.as_deref().unwrap_or("unknown"),
            group.resolution.as_deref().unwrap_or("not-set")
        );
        print_totals(&totals);
    }
    Ok(())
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
        [cost, action, p, project, r, revision, d, db, c, catalog]
            if cost == "cost"
                && action == "estimate"
                && p == "--project"
                && r == "--revision"
                && d == "--db"
                && c == "--catalog" =>
        {
            if let Err(error) = estimate(project, revision, db, catalog) {
                eprintln!("cost estimate failed: {error}");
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
