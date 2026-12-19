//! SPDX-License-Identifier: Apache-2.0
//! Revision-pinned local instrumentation plan. No writes or client invocation.

use super::onboarding::{git, head, repo_root};
use aiseeu_application::{
    discovery::MAX_GO_FILES,
    instrumentation::{InstrumentationSource, MAX_SITES, OPTIONAL_KEYS, REQUIRED_KEYS, review},
};
use aiseeu_domain::{Scope, valid_relative_path};
use aiseeu_go::GitGoSource;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const MAX_TREE: usize = 2 * 1024 * 1024;
const INSTRUCTIONS: &[&str] = &[
    "Inspect only the selected committed file and invocation. Recheck HEAD and the cited blob before edits; obtain owner approval for a minimal staging-only diff.",
    "Verify actual provider types, retry/timeout logic and existing tracer/exporter wiring; syntax hints do not prove identity, absence, or correct span lifecycle.",
    "Preserve the existing business logic, retry counts, timeouts, cancellation and error behavior. Never add retries just to satisfy the scanner.",
    "For a confirmed provider invocation, reuse a reviewed stable callsite ID; add a standalone // aiseeu:callsite ID marker immediately above a supported call only when unambiguous.",
    "Emit one span per actual provider attempt. Use a stable pseudonymous operation ID across retries, unique attempt IDs, explicit retry parent and observed outcome; use the actual deployed full Git SHA and configured project ID.",
    "Reuse the existing OpenTelemetry tracer. Start before the attempt, pass its context if safe, and end on every outcome. Do not defer span end inside a retry loop until the whole function returns.",
    "Supply observed provider/model, usage and approved billing profile only when known. Omit unknowns rather than inventing counts or prices. Never emit prompts, responses, images, customer identifiers, secrets, status messages or arbitrary payloads.",
    "Keep production export untouched. Configure only a reviewed staging exporter for uncompressed OTLP/HTTP protobuf on trusted loopback; preserve existing destinations and fail-open behavior.",
    "Test success, timeout, error, cancellation, retry links, span lifecycle, exporter failure and redaction with synthetic/fake providers. Do not run paid inference or deploy without approval.",
    "Present proposed changes and validation results for review. Do not edit files or execute commands in the agent until explicitly authorized. Commit approved changes, then initialize a new revision-pinned AISeeU workspace; never reuse old evidence under a different revision.",
];

fn paths(root: &Path, revision: &str) -> Result<(Vec<String>, usize), String> {
    let tree = git(root, &["ls-tree", "-r", "-z", revision], MAX_TREE)?;
    let mut files = Vec::new();
    let mut skipped = 0;
    for record in tree.split_terminator('\0') {
        let (header, path) = record.split_once('\t').ok_or("invalid Git tree entry")?;
        if !path.ends_with(".go") {
            continue;
        }
        if valid_relative_path(path)
            && (header.starts_with("100644 blob ") || header.starts_with("100755 blob "))
        {
            files.push(path.to_owned());
        } else {
            skipped += 1;
        }
    }
    files.sort_by_key(|path| {
        let lower = path.to_ascii_lowercase();
        let priority = ["gateway", "retry", "llm", "provider", "generat"]
            .iter()
            .any(|needle| lower.contains(*needle));
        (!priority, path.clone())
    });
    Ok((files, skipped))
}

pub(super) fn dispatch(cwd: &Path, args: &[String]) -> Result<(), String> {
    if args.first().is_none_or(|arg| arg != "--preview") {
        return Err("usage: aiseeu instrument --preview [--format markdown|json] [--file REL.go ...]; no --apply is implemented".into());
    }
    let mut format = None;
    let mut requested = Vec::new();
    for pair in args[1..].chunks(2) {
        match pair {
            [flag, value]
                if flag == "--format"
                    && format.is_none()
                    && matches!(value.as_str(), "markdown" | "json") =>
            {
                format = Some(value.as_str());
            }
            [flag, value] if flag == "--file" => requested.push(value.clone()),
            _ => return Err("invalid instrumentation preview options".into()),
        }
    }
    if requested.len() > MAX_GO_FILES
        || requested.iter().collect::<BTreeSet<_>>().len() != requested.len()
        || requested
            .iter()
            .any(|file| !valid_relative_path(file) || !file.ends_with(".go"))
    {
        return Err("select up to 16 unique committed relative Go paths".into());
    }

    let root = repo_root(cwd)?;
    let revision = head(&root)?;
    let explicit = !requested.is_empty();
    let (files, skipped) = if explicit {
        requested.sort();
        (requested, 0)
    } else {
        paths(&root, &revision)?
    };
    let eligible = files.len();
    let scope = Scope {
        project: "instrumentation-preview".into(),
        revision: revision.clone(),
    };
    let source = GitGoSource::new(&root);
    let mut sites = Vec::new();
    let mut scanned = Vec::new();
    let mut blocked = Vec::new();
    let mut limit_reached = false;
    for file in files.iter().take(MAX_GO_FILES) {
        match source.invocation_hints(&scope, file) {
            Ok(mut rows) => {
                if sites.len() + rows.len() > MAX_SITES {
                    limit_reached = true;
                    break;
                }
                sites.append(&mut rows);
                scanned.push(file);
            }
            Err(_) if explicit => {
                return Err(format!(
                    "selected file unavailable, unsupported or exceeds scan limits: {file}"
                ));
            }
            Err(_) => blocked.push(file),
        }
    }
    let advice = review(&sites);
    let rows: Vec<_> = sites
        .iter()
        .zip(advice)
        .map(|(site, advice)| {
            json!({
                "file": site.relative_path,
                "blob": site.blob,
                "line": site.line,
                "selector": site.method,
                "existing_marker": site.callsite,
                "suggested_marker": advice.suggested_callsite,
                "action": advice.action,
                "same_line_calls": site.same_line_calls,
                "loop_line": site.loop_line,
                "timeout_line": site.timeout_line,
                "retry_syntax_hint": advice.retry_pattern_hint,
                "same_block_hints": {
                    "start_selector": site.start_hint,
                    "end_selector": site.end_hint,
                    "set_attributes_selector": site.attributes_hint,
                    "allowlisted_attribute_keys": site.attribute_keys,
                },
                "required_key_hints_not_seen": advice.required_keys_not_seen,
                "runtime_instrumentation": "unknown",
            })
        })
        .collect();
    let complete =
        scanned.len() == eligible && skipped == 0 && blocked.is_empty() && !limit_reached;
    let report = json!({
        "schema": "aiseeu.instrumentation-plan.v1",
        "revision": revision,
        "mode": "preview_only",
        "coverage": {
            "scope": if explicit { "explicit_files" } else { "bounded_committed_go_tree" },
            "eligible_files": eligible,
            "scanned_files": scanned,
            "blocked_files": blocked,
            "skipped_unsupported_entries": skipped,
            "complete_selected_scope": complete,
            "repository_go_coverage_complete": !explicit && complete,
            "site_limit_reached": limit_reached,
        },
        "sites": rows,
        "required_attributes": REQUIRED_KEYS,
        "optional_attributes": OPTIONAL_KEYS,
        "agent_instructions": INSTRUCTIONS,
        "limitations": "Selector and lexical-block hints only; no type resolution, alias resolution, control/data flow, span binding, runtime validation, complete provider discovery, or evidence of missing instrumentation. Explicitly review marker uniqueness across the application. No writes, no model calls, no network.",
    });
    if head(&root)? != revision {
        return Err("HEAD changed during instrumentation preview; retry".into());
    }
    if format == Some("json") {
        println!("{report}");
    } else {
        render(&report);
    }
    Ok(())
}

fn render(report: &Value) {
    println!("# AISeeU — Instrumentation review plan");
    println!("Revision: {}", report["revision"]);
    println!("Coverage: {}", report["coverage"]);
    println!("Preview only. No files changed.");
    println!();
    if report["sites"].as_array().is_none_or(Vec::is_empty) {
        println!("No supported invocation found in the inspected files; do not infer no AI usage.");
    }
    for site in report["sites"].as_array().into_iter().flatten() {
        println!(
            "## {}:{} — {}",
            site["file"], site["line"], site["selector"]
        );
        println!("- Blob: {}", site["blob"]);
        println!("- Action: {}", site["action"]);
        println!(
            "- Existing marker: {}; proposed marker: {}",
            site["existing_marker"], site["suggested_marker"]
        );
        println!(
            "- Loop / timeout hints: {} / {}",
            site["loop_line"], site["timeout_line"]
        );
        println!("- Same-block hints: {}", site["same_block_hints"]);
        println!(
            "- Required attribute hints not seen: {}",
            site["required_key_hints_not_seen"]
        );
        println!("- Runtime instrumentation: unknown.");
    }
    println!();
    println!("## Review instructions for Claude Code or Codex");
    for instruction in INSTRUCTIONS {
        println!("- {instruction}");
    }
    println!(
        "- Required string span attributes: {}",
        report["required_attributes"]
    );
    println!(
        "- Optional span attributes: {}",
        report["optional_attributes"]
    );
    println!();
    println!("{}", report["limitations"].as_str().unwrap_or(""));
}
