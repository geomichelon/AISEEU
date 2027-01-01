//! SPDX-License-Identifier: Apache-2.0
//! Composition root for the offline synthetic demo.

use aiseeu_application::{
    RuntimeSink, RuntimeSource,
    code::{CodeSource, Link, analyze},
    inspect,
    pricing::{Catalog, MAX_CATALOG_BYTES, Totals, summarize},
};
use aiseeu_domain::{CodeScan, Scope};
use aiseeu_go::GitGoSource;
use aiseeu_infrastructure::{SyntheticSource, demo_scope, memory::MemorySink, sqlite::SqliteStore};
use aiseeu_report::Report;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

mod anthropic_billing;
mod anthropic_native;
mod aws_billing;
mod azure_billing;
mod billing;
mod billing_projection;
mod callsite_report;
mod cloud_metrics;
mod connector;
mod connector_builder;
mod connector_lifecycle;
mod credentials;
mod dashboard_live;
mod discovery;
mod examples;
mod external_import;
mod instrumentation;
mod intelligence;
mod langfuse;
mod langsmith;
mod model_intelligence;
mod native_billing;
mod onboarding;
mod openai_billing;
mod openai_native;
mod overview;
mod phoenix_quality;
mod promptfoo;
mod provider_catalog;
mod quality_gate;
mod recommendation_validation;
mod replicate_billing;
mod replicate_native;
mod source_adapters;
mod source_cost;

const HELP: &str = "AISeeU foundation and experimental OTLP receiver\n\
Usage: aiseeu <demo|ingest serve --project ID --revision ID [--listen ADDR] [--db PATH]|cost estimate --project ID --revision ID --db PATH --catalog PATH|--help|--version>\n\
demo: inspect built-in synthetic evidence; no network or provider calls\n\
ingest serve: experimental loopback OTLP/HTTP protobuf receiver; volatile memory by default, optional local SQLite\n\
cost estimate: read-only estimated costs using a user-supplied versioned catalog\n\
code scan --project ID --revision SHA --repo PATH --file REL.go [--file REL.go ...]\n\
analyze retry-cost --project ID --revision SHA --repo PATH --callsite ID --db PATH --catalog PATH --file REL.go [--file REL.go ...]\n\
report validate-recommendation --review PATH --file PATH --project ID --baseline-revision SHA --candidate-revision SHA --callsite ID --rule ID --confirm-equivalent-workload\n\
report recommendations --project ID --revision SHA --repo PATH --db PATH [--catalog PATH] --file REL ...\n\
report callsites --project ID --revision SHA --repo PATH --db PATH [--catalog PATH] --file REL ...\n\
report retry-cost --project ID --revision SHA --repo PATH --callsite ID --db PATH --catalog PATH --format json|markdown --file REL.go [--file REL.go ...]\n\
mcp serve --project ID --revision SHA --repo PATH --callsite ID --db PATH --catalog PATH --file REL.go [--file REL.go ...]\n\
Discovery: discover [--since COMMIT] [--checkpoint | --write-checkpoint] [--model-map .aiseeu/model-map.json] [--format text|json]; onboard [--project ID] [--apply] (dry-run by default)\n\
Intelligence: intelligence prepare --file REL [--file REL ...] --apply (optional reviewed benchmark and model inputs)\n\
Model intelligence: models correlate [--catalog FILE|--provider PROVIDER --yes] [--bindings FILE] [--model-map .aiseeu/model-map.json (offline only)]; models catalog PROVIDER --yes (read-only JSON)\n\
Instrumentation: instrument --preview [--format markdown|json] [--language LANGUAGE] [--syntax lexical|tree-sitter] [--file REL ...]\n\
Project onboarding: init [--project ID]; doctor; configure --callsite ID --file REL.go [--file REL.go ...]\n\
Configured project: scan; analyze; report --format json|markdown; ingest serve [--listen ADDR]; mcp serve [--repo PATH]\n\
External telemetry: import telemetry --project ID --revision SHA --db PATH --file PATH [--apply]\n\
Billing: billing reconcile --file PATH --project ID --revision SHA --db PATH --catalog PATH --provider ID --cloud-project ID --service ID [--confirm-comparable-scope]\n\
Billing: billing reconcile-openai --file PATH --project ID --revision SHA --db PATH --catalog PATH --openai-project ID [--confirm-comparable-scope]\n\
Billing: billing reconcile-anthropic --file PATH --project ID --revision SHA --db PATH --catalog PATH --workspace ID [--confirm-comparable-scope]\n\
Billing: billing reconcile-azure --file PATH --project ID --revision SHA --db PATH --catalog PATH --resource ARM_ID --provider ID [--confirm-comparable-scope]\n\
Billing: billing reconcile-aws --file PATH --project ID --revision SHA --db PATH --catalog PATH --account ID [--confirm-comparable-scope]\n\
Billing: billing estimate-replicate --file PATH --project ID --revision SHA --catalog PATH\n\
Metrics: metrics cloud --file PATH --project ID --revision SHA --source aws|azure --scope ID --target ID\n\
Evaluation: eval gate --baseline FILE --candidate FILE --manifest FILE --policy FILE --confirm-equivalent-workload [--format json|text]\n\
Evaluation: eval phoenix --file PATH --project ID --revision SHA --criterion ID\n\
Evaluation: eval promptfoo --file PATH --project ID --revision SHA --run ID [--baseline ID --confirm-equivalent-tests]\n\
Quick start: init; connect [datadog|google|langfuse|langsmith|openai|anthropic|replicate|cloudflare|custom-NAME]; sync [--yes]; analyze; dashboard [--no-open|--live [--team|--role owner|admin|developer|viewer]]\n\
Connectors: connector list|status|hub [--json]|add SOURCE|test SOURCE|sync SOURCE|report SOURCE; sync SOURCE; connector lifecycle ID|enable ID [--apply]|disable ID [--apply]|reconfigure ID FILE [--apply]|config-history ID\n\\
Examples: examples; example run NAME [--here]\n\
Builder: connector schema|template ID DRIVER|validate FILE|install FILE [--apply]|preview MANIFEST SAMPLE|history ID|ingest ID FILE --apply|ingest-sample ID SAMPLE --apply\n\
Integrate: integrate claude|codex [--apply] (dry-run by default)";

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

fn load_catalog(catalog: &str) -> Result<Catalog, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|_| "catalog unavailable")?
        .take((MAX_CATALOG_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| "catalog read rejected")?;
    Catalog::parse(&text).map_err(|e| e.to_string())
}

fn estimate(project: &str, revision: &str, db: &str, catalog: &str) -> Result<(), String> {
    let scope = Scope {
        project: project.into(),
        revision: revision.into(),
    };
    let catalog = load_catalog(catalog)?;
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

fn source_scan(
    project: &str,
    revision: &str,
    repo: &str,
    options: &[String],
) -> Result<CodeScan, String> {
    let mut files = Vec::new();
    for pair in options.chunks(2) {
        match pair {
            [flag, path] if flag == "--file" => files.push(path.clone()),
            _ => {
                return Err("expected --file REL.go (repeat for additional selected files)".into());
            }
        }
    }
    let scope = Scope {
        project: project.into(),
        revision: revision.into(),
    };
    GitGoSource::new(Path::new(repo))
        .scan(&scope, &files)
        .map_err(|e| e.to_string())
}

fn print_scan(scan: &CodeScan) {
    println!("Go syntax rule: go-retry-v1; selected committed files only");
    println!(
        "Project: {} / revision: {}",
        scan.scope.project, scan.scope.revision
    );
    println!(
        "Scanned files: {}; explicit markers: {}; unlinked supported invocations: {}",
        scan.files.len(),
        scan.candidates.len(),
        scan.unmarked_invocations
    );
    for c in &scan.candidates {
        let row = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_else(|| "unknown".into());
        println!(
            "Callsite {}: {}:{}; blob {}",
            c.callsite, c.relative_path, c.marker_line, c.blob
        );
        println!(
            "Selector: {}; invocation: {}; loop candidate: {}; timeout candidate: {}",
            c.method.as_deref().unwrap_or("unknown"),
            row(c.invocation_line),
            row(c.loop_line),
            row(c.timeout_line)
        );
    }
    println!(
        "Syntactic candidates only; no type resolution, control/data-flow proof or fallback discovery."
    );
}

fn analyze_command(scan: &CodeScan, callsite: &str, db: &str, catalog: &str) -> Result<(), String> {
    let catalog = load_catalog(catalog)?;
    let reader = SqliteStore::open_read_only(Path::new(db), scan.scope.clone(), 10_000)
        .map_err(|e| format!("SQLite read rejected: {e:?}"))?;
    let events = reader
        .load_runtime(&scan.scope)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    let (link, finding) =
        analyze(scan, &scan.scope, callsite, &events, &catalog).map_err(|e| e.to_string())?;
    print_scan(scan);
    match link {
        Link::Missing => println!("No finding: marker not found in selected files."),
        Link::Ambiguous => println!("No finding: multiple matching markers in selected files."),
        Link::Incomplete => {
            println!("No finding: invocation/loop/timeout pattern incomplete or ambiguous.")
        }
        Link::Matched(_) if finding.is_none() => {
            println!("No finding: source candidate has no observed attempts.")
        }
        Link::Matched(_) => {}
    }
    if let Some(f) = finding {
        println!(
            "Retry-cost evidence: {}:{} (timeout candidate {}:{})",
            f.code.relative_path, f.code.line, f.code.policy_path, f.code.policy_line
        );
        println!("Code evidence: {}", f.code.evidence_id);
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
        println!(
            "Price catalog: {} / provenance: {}",
            catalog.version, catalog.provenance
        );
        println!("Runtime evidence: {}", f.evidence_ids.join(", "));
        println!(
            "Limits: explicit marker plus committed syntax only, not proof of binding, policy causation or complete source coverage."
        );
        if f.timeout_retries > 0 {
            println!(
                "Hypothesis: review the observed retry/timeout policy. Validate with equivalent workload, cost coverage, latency, error rate and output quality."
            );
        }
        println!("Actual charges and savings: unknown. No changes applied.");
    }
    Ok(())
}

fn build_report(
    scan: &CodeScan,
    callsite: &str,
    db: &str,
    catalog: &str,
) -> Result<Report, String> {
    let catalog = load_catalog(catalog)?;
    let reader = SqliteStore::open_read_only(Path::new(db), scan.scope.clone(), 10_000)
        .map_err(|e| format!("SQLite read rejected: {e:?}"))?;
    let events = reader
        .load_runtime(&scan.scope)
        .map_err(|e| format!("snapshot rejected: {e:?}"))?;
    Report::build(scan, callsite, &events, &catalog).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "dashboard")
        && args.get(1).is_some_and(|arg| arg == "--live")
    {
        let mode = match args.as_slice() {
            [_, _] => Ok((dashboard_live::Role::Owner, false)),
            [_, _, flag] if flag == "--team" => Ok((dashboard_live::Role::Owner, true)),
            [_, _, flag, role] if flag == "--role" => {
                dashboard_live::Role::parse(role).map(|role| (role, false))
            }
            _ => Err("usage: dashboard --live [--team|--role owner|admin|developer|viewer]".into()),
        };
        return match mode.and_then(|(role, team)| dashboard_live::serve(role, team)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("dashboard: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(result) = examples::dispatch(&args) {
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("example: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "intelligence") {
        return match intelligence::prepare(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("intelligence: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "models") {
        return match model_intelligence::run(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("models: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "connect") {
        return match connector::connect(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("connect: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args
        .first()
        .is_some_and(|arg| arg == "connector" || arg == "sync")
    {
        let result = if args[0] == "sync" {
            connector::dispatch(&args)
        } else {
            connector_builder::dispatch(&args[1..])
                .unwrap_or_else(|| connector::dispatch(&args[1..]))
        };
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("connector: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "metrics") {
        return match cloud_metrics::dispatch(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("cloud metrics failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "eval") && args.get(1).is_some_and(|arg| arg == "gate")
    {
        return ExitCode::from(quality_gate::dispatch(&args[2..]));
    }
    if args.first().is_some_and(|arg| arg == "eval") {
        let result = if args.get(1).is_some_and(|arg| arg == "phoenix") {
            phoenix_quality::dispatch(&args[1..])
        } else {
            promptfoo::dispatch(&args[1..])
        };
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("evaluation failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "billing") {
        return match billing::dispatch(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("billing failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "report")
        && args
            .get(1)
            .is_some_and(|arg| arg == "validate-recommendation")
    {
        return match recommendation_validation::dispatch(&args[2..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("recommendation validation failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "report")
        && args
            .get(1)
            .is_some_and(|arg| arg == "callsites" || arg == "recommendations")
    {
        return match callsite_report::dispatch(&args[2..], args[1] == "recommendations") {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("callsite report failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "report")
        && args.get(1).is_some_and(|arg| arg == "source-cost")
    {
        return match source_cost::dispatch(&args[2..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("source-cost failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "import") {
        return match external_import::dispatch(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("import failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(result) = onboarding::dispatch(&args) {
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("onboarding failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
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
        [
            code,
            action,
            p,
            project,
            r,
            revision,
            rep,
            repo,
            options @ ..,
        ] if code == "code"
            && action == "scan"
            && p == "--project"
            && r == "--revision"
            && rep == "--repo" =>
        {
            match source_scan(project, revision, repo, options) {
                Ok(scan) => print_scan(&scan),
                Err(error) => {
                    eprintln!("scan failed: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        [
            action,
            rule,
            p,
            project,
            r,
            revision,
            rep,
            repo,
            s,
            callsite,
            d,
            db,
            c,
            catalog,
            options @ ..,
        ] if action == "analyze"
            && rule == "retry-cost"
            && p == "--project"
            && r == "--revision"
            && rep == "--repo"
            && s == "--callsite"
            && d == "--db"
            && c == "--catalog" =>
        {
            let result = source_scan(project, revision, repo, options)
                .and_then(|scan| analyze_command(&scan, callsite, db, catalog));
            if let Err(error) = result {
                eprintln!("analysis failed: {error}");
                return ExitCode::FAILURE;
            }
        }
        [
            action,
            rule,
            p,
            project,
            r,
            revision,
            rep,
            repo,
            s,
            callsite,
            d,
            db,
            c,
            catalog,
            flag,
            format,
            options @ ..,
        ] if action == "report"
            && rule == "retry-cost"
            && p == "--project"
            && r == "--revision"
            && rep == "--repo"
            && s == "--callsite"
            && d == "--db"
            && c == "--catalog"
            && flag == "--format"
            && matches!(format.as_str(), "json" | "markdown") =>
        {
            let result = source_scan(project, revision, repo, options)
                .and_then(|scan| build_report(&scan, callsite, db, catalog));
            match result {
                Ok(report) if format == "json" => println!("{}", report.json()),
                Ok(report) => print!("{}", report.markdown()),
                Err(error) => {
                    eprintln!("report failed: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        [
            action,
            serve,
            p,
            project,
            r,
            revision,
            rep,
            repo,
            s,
            callsite,
            d,
            db,
            c,
            catalog,
            options @ ..,
        ] if action == "mcp"
            && serve == "serve"
            && p == "--project"
            && r == "--revision"
            && rep == "--repo"
            && s == "--callsite"
            && d == "--db"
            && c == "--catalog" =>
        {
            let result = source_scan(project, revision, repo, options)
                .and_then(|scan| build_report(&scan, callsite, db, catalog))
                .and_then(|report| {
                    aiseeu_mcp::serve(&report, std::io::stdin().lock(), std::io::stdout().lock())
                        .map_err(|_| "MCP connection closed due to I/O or framing error".into())
                });
            if let Err(error) = result {
                eprintln!("MCP failed: {error}");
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
