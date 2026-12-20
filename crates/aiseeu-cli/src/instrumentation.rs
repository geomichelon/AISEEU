//! SPDX-License-Identifier: Apache-2.0
//! Revision-pinned local instrumentation plan. No writes or client invocation.

use super::{
    onboarding::{git, head, repo_root},
    source_adapters::SourceAdapters,
};
use aiseeu_application::instrumentation::{
    InstrumentationSource, MAX_FILES, MAX_SITES, OPTIONAL_KEYS, REQUIRED_KEYS, review,
};
use aiseeu_domain::{Scope, SourceLanguage, valid_relative_path};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const MAX_TREE: usize = 2 * 1024 * 1024;
const INSTRUCTIONS: &[&str] = &[
    "Inspect only the selected committed file and invocation. Recheck HEAD and the cited blob before edits; obtain owner approval for a minimal staging-only diff.",
    "Verify actual provider types, retry/timeout logic and existing tracer/exporter wiring; syntax hints do not prove identity, absence, or correct span lifecycle.",
    "Preserve the existing business logic, retry counts, timeouts, cancellation and error behavior. Never add retries just to satisfy the scanner.",
    "For a confirmed provider invocation, reuse a reviewed stable callsite ID. Use the Go marker only when its structural rule matches. In opt-in Tree-sitter languages, a reviewed standalone # or // aiseeu:callsite ID immediately before a single supported invocation can feed report source-cost, not a retry-policy finding.",
    "Emit one span per actual provider attempt. Use a stable pseudonymous operation ID across retries, unique attempt IDs, explicit retry parent and observed outcome; use the actual deployed full Git SHA and configured project ID.",
    "Reuse the existing OpenTelemetry tracer. Start before the attempt, pass its context if safe, and end on every outcome. Do not defer span end inside a retry loop until the whole function returns.",
    "Supply observed provider/model, usage and approved billing profile only when known. Omit unknowns rather than inventing counts or prices. Never emit prompts, responses, images, customer identifiers, secrets, status messages or arbitrary payloads.",
    "Keep production export untouched. Configure only a reviewed staging exporter for uncompressed OTLP/HTTP protobuf on trusted loopback; preserve existing destinations and fail-open behavior.",
    "Test success, timeout, error, cancellation, retry links, span lifecycle, exporter failure and redaction with synthetic/fake providers. Do not run paid inference or deploy without approval.",
    "Present proposed changes and validation results for review. Do not edit files or execute commands in the agent until explicitly authorized. Commit approved changes, then initialize a new revision-pinned AISeeU workspace; never reuse old evidence under a different revision.",
];

fn language_guidance(language: SourceLanguage) -> &'static str {
    match language {
        SourceLanguage::Go => {
            "Review the existing context and attempt-local span lifecycle; only the supported Go marker rule can correlate with source."
        }
        SourceLanguage::Python => {
            "Reuse the existing OpenTelemetry tracer and context manager; preserve sync/async behavior and close spans per attempt."
        }
        SourceLanguage::TypeScript | SourceLanguage::JavaScript => {
            "Reuse the existing Node/browser telemetry context as appropriate; preserve await and ensure spans end in the attempt's error/finally path."
        }
        SourceLanguage::Java => {
            "Reuse the existing tracer and context scope; close scopes and spans on every attempt outcome without altering exception propagation."
        }
        SourceLanguage::Swift => {
            "Reuse the existing tracing integration, preserve async task context and cancellation, and end the span at the attempt boundary."
        }
        SourceLanguage::CSharp => {
            "Reuse the existing ActivitySource or tracer; preserve async context and cancellation, and dispose/end the attempt activity on all paths."
        }
    }
}

fn paths(
    root: &Path,
    revision: &str,
    filter: Option<SourceLanguage>,
) -> Result<(Vec<String>, usize), String> {
    let tree = git(root, &["ls-tree", "-r", "-z", revision], MAX_TREE)?;
    let mut files = Vec::new();
    let mut skipped = 0;
    for record in tree.split_terminator('\0') {
        let (header, path) = record.split_once('\t').ok_or("invalid Git tree entry")?;
        let Some(language) = SourceLanguage::from_path(path) else {
            // JSX/TSX are recognized but unsupported; include them in
            // partial coverage for the corresponding language.
            if (path.ends_with(".tsx") && filter.is_none_or(|l| l == SourceLanguage::TypeScript))
                || (path.ends_with(".jsx")
                    && filter.is_none_or(|l| l == SourceLanguage::JavaScript))
            {
                skipped += 1;
            }
            continue;
        };
        if filter.is_some_and(|value| value != language) {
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
        return Err("usage: aiseeu instrument --preview [--format markdown|json] [--syntax lexical|tree-sitter] [--language go|python|typescript|javascript|java|swift|csharp] [--file REL ...]; no --apply is implemented".into());
    }
    let mut format = None;
    let mut syntax = None;
    let mut language_filter = None;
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
            [flag, value]
                if flag == "--syntax"
                    && syntax.is_none()
                    && matches!(value.as_str(), "lexical" | "tree-sitter") =>
            {
                syntax = Some(value.as_str());
            }
            [flag, value] if flag == "--language" && language_filter.is_none() => {
                language_filter =
                    Some(SourceLanguage::from_label(value).ok_or("unsupported language")?);
            }
            [flag, value] if flag == "--file" => requested.push(value.clone()),
            _ => return Err("invalid instrumentation preview options".into()),
        }
    }
    if requested.len() > MAX_FILES
        || requested.iter().collect::<BTreeSet<_>>().len() != requested.len()
        || requested.iter().any(|file| {
            !valid_relative_path(file)
                || SourceLanguage::from_path(file)
                    .is_none_or(|language| language_filter.is_some_and(|filter| filter != language))
        })
    {
        return Err("select up to 16 unique supported committed relative paths matching the language filter".into());
    }

    let root = repo_root(cwd)?;
    let revision = head(&root)?;
    let explicit = !requested.is_empty();
    let (files, skipped) = if explicit {
        requested.sort();
        (requested, 0)
    } else {
        paths(&root, &revision, language_filter)?
    };
    let eligible = files.len();
    let scope = Scope {
        project: "instrumentation-preview".into(),
        revision: revision.clone(),
    };
    let use_ast = syntax == Some("tree-sitter");
    let source = SourceAdapters::new(&root).with_structural(use_ast);
    let mut sites = Vec::new();
    let mut scanned = Vec::new();
    let mut blocked = Vec::new();
    let mut limit_reached = false;
    for file in files.iter().take(MAX_FILES) {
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
            let structural = site.language == SourceLanguage::Go;
            json!({
                "language": site.language.label(),
                "inspection_mode": if structural { "go_tree_sitter" } else if use_ast { "tree_sitter_review" } else { "conservative_lexical" },
                "language_guidance": language_guidance(site.language),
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
                "retry_syntax_hint": structural.then_some(advice.retry_pattern_hint),
                "same_block_hints": if structural { Some(json!({
                    "start_selector": site.start_hint,
                    "end_selector": site.end_hint,
                    "set_attributes_selector": site.attributes_hint,
                    "allowlisted_attribute_keys": site.attribute_keys,
                })) } else { None },
                "required_key_hints_not_seen": structural.then_some(advice.required_keys_not_seen),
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
        "non_go_syntax": if use_ast { "tree-sitter" } else { "lexical" },
        "coverage": {
            "scope": if explicit { "explicit_files" } else if language_filter == Some(SourceLanguage::Go) { "bounded_committed_go_tree" } else { "bounded_committed_supported_tree" },
            "language_filter": language_filter.map(SourceLanguage::label),
            "eligible_files": eligible,
            "scanned_files": scanned,
            "blocked_files": blocked,
            "skipped_unsupported_entries": skipped,
            "complete_selected_scope": complete,
            "repository_go_coverage_complete": !explicit && complete && language_filter.is_none_or(|l| l == SourceLanguage::Go),
            "repository_supported_coverage_complete": !explicit && complete && language_filter.is_none(),
            "site_limit_reached": limit_reached,
        },
        "sites": rows,
        "required_attributes": REQUIRED_KEYS,
        "optional_attributes": OPTIONAL_KEYS,
        "agent_instructions": INSTRUCTIONS,
        "limitations": "Go structural hints; other languages use lexical or opt-in Tree-sitter invocation hints (no retry, attribute or block analysis). No type resolution, alias resolution, control/data flow, span binding, runtime validation, complete provider discovery, or proof of missing instrumentation. Only Go supports retry-policy correlation. The opt-in marked source-cost report can connect explicit non-Go markers to runtime without policy attribution. Review scope and marker uniqueness. No writes, no model calls, no network.",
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
        println!(
            "- Language: {}; inspection: {}",
            site["language"], site["inspection_mode"]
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
        println!(
            "- Language guidance: {}",
            site["language_guidance"].as_str().unwrap_or("")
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
