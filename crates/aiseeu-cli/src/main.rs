//! SPDX-License-Identifier: Apache-2.0
//! Composition root for the offline synthetic demo.

use aiseeu_application::inspect;
use aiseeu_infrastructure::{SyntheticSource, demo_scope, memory::MemorySink};
use std::process::ExitCode;
use std::sync::Arc;

const HELP: &str = "AISeeU foundation and experimental OTLP receiver\n\
Usage: aiseeu <demo|ingest serve --project ID --revision ID [--listen ADDR]|--help|--version>\n\
demo: inspect built-in synthetic evidence; no network or provider calls\n\
ingest serve: experimental loopback OTLP/HTTP protobuf receiver; volatile memory only";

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

fn receive(project: &str, revision: &str, listen: &str) -> Result<(), String> {
    let mut scope = demo_scope();
    scope.project = project.into();
    scope.revision = revision.into();
    let addr = listen.parse().map_err(|_| "invalid listen address")?;
    let sink =
        Arc::new(MemorySink::new(scope.clone(), 10_000).map_err(|_| "invalid scope or capacity")?);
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
        [ingest, serve, p, project, r, revision]
            if ingest == "ingest" && serve == "serve" && p == "--project" && r == "--revision" =>
        {
            if let Err(error) = receive(project, revision, "127.0.0.1:4318") {
                eprintln!("receiver failed: {error}");
                return ExitCode::FAILURE;
            }
        }
        [ingest, serve, p, project, r, revision, l, listen]
            if ingest == "ingest"
                && serve == "serve"
                && p == "--project"
                && r == "--revision"
                && l == "--listen" =>
        {
            if let Err(error) = receive(project, revision, listen) {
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
