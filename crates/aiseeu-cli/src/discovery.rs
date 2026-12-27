//! SPDX-License-Identifier: Apache-2.0
//! Bounded committed-tree adapter for project discovery, no workspace writes.

use super::onboarding::{git, head, repo_root};
use aiseeu_application::{
    code::CodeSource,
    discovery::{MAX_GO_FILES, MAX_MANIFESTS, automatic_selection, dependency_hints, models},
};
use aiseeu_domain::{CodeScan, Scope, SourceLanguage, valid_relative_path};
use aiseeu_go::GitGoSource;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const MAX_TREE: usize = 2 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 64 * 1024;

pub(super) struct Discovery {
    pub root: PathBuf,
    pub revision: String,
    pub selection: Option<(String, String)>,
    report: Value,
}

fn manifest_kind(path: &str) -> Option<&'static str> {
    match path.rsplit('/').next()? {
        "go.mod" => Some("go"),
        "requirements.txt" | "pyproject.toml" => Some("python"),
        "package.json" => Some("node"),
        "Cargo.toml" => Some("rust"),
        _ => None,
    }
}

fn manifest_identifiers(kind: &str, text: &str) -> Result<Vec<String>, String> {
    if kind == "node" {
        let parsed: Value =
            serde_json::from_str(text).map_err(|_| "invalid package.json".to_owned())?;
        let mut identifiers = Vec::new();
        for section in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            if let Some(entries) = parsed[section].as_object() {
                identifiers.extend(entries.keys().cloned());
            }
        }
        return Ok(identifiers);
    }
    // Bounded lexical hints for Go/Python/Rust, not dependency resolution.
    // Comments and version operators are excluded. Never return source snippets.
    Ok(text
        .lines()
        .map(|line| line.split('#').next().unwrap_or(""))
        .map(|line| line.split(" //").next().unwrap_or(""))
        .flat_map(|line| {
            line.split(|c: char| {
                !(c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_' | '@'))
            })
        })
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect())
}

pub(super) fn inspect(path: &Path) -> Result<Discovery, String> {
    inspect_since(path, None)
}

pub(super) fn inspect_since(path: &Path, since: Option<&str>) -> Result<Discovery, String> {
    let root = repo_root(path)?;
    let revision = head(&root)?;
    let changed = if let Some(base) = since {
        if base.len() != revision.len()
            || !base
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err("provide a full lowercase committed ancestor SHA".into());
        }
        git(
            &root,
            &["merge-base", "--is-ancestor", base, &revision],
            128,
        )?;
        let raw = git(
            &root,
            &[
                "diff",
                "--name-only",
                "-z",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                base,
                &revision,
                "--",
            ],
            MAX_TREE,
        )?;
        Some(
            raw.split_terminator('\0')
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>(),
        )
    } else {
        None
    };
    // Tree entries, not working tree files; never follow symlinks or submodules.
    let tree = git(&root, &["ls-tree", "-r", "-z", &revision], MAX_TREE)?;
    let mut manifests = Vec::new();
    let mut instrumentation_languages = std::collections::BTreeSet::new();
    let mut go_files = Vec::new();
    let mut model_files = Vec::new();
    let mut model_skipped = 0;
    let mut model_excluded = 0;
    let mut skipped = 0;
    let mut go_skipped = 0;
    for record in tree.split_terminator('\0') {
        let (header, path) = record.split_once('\t').ok_or("invalid Git tree entry")?;
        if changed.as_ref().is_some_and(|paths| !paths.contains(path)) {
            continue;
        }
        if let Some(language) = SourceLanguage::from_path(path)
            && valid_relative_path(path)
            && (header.starts_with("100644 blob ") || header.starts_with("100755 blob "))
        {
            instrumentation_languages.insert(language.label());
        }
        if let Some(language) = models::language(path) {
            if models::excluded(path) {
                model_excluded += 1;
            } else if valid_relative_path(path)
                && (header.starts_with("100644 blob ") || header.starts_with("100755 blob "))
            {
                model_files.push((path, language));
            } else {
                model_skipped += 1;
            }
        }
        let kind = manifest_kind(path);
        let go = path.ends_with(".go");
        if kind.is_none() && !go {
            continue;
        }
        if !valid_relative_path(path)
            || !(header.starts_with("100644 blob ") || header.starts_with("100755 blob "))
        {
            skipped += 1;
            if go {
                go_skipped += 1;
            }
            continue;
        }
        if let Some(kind) = kind {
            manifests.push((path, kind));
        }
        if go {
            go_files.push(path);
        }
    }
    // Prefer obvious gateway/retry paths within the scan budget, then lexical order.
    go_files.sort_by_key(|path| {
        let lower = path.to_ascii_lowercase();
        let priority = ["gateway", "retry", "llm", "provider", "generat"]
            .iter()
            .any(|needle| lower.contains(*needle));
        (!priority, *path)
    });
    // Prefer production model/gateway paths, preserving stable ordering.
    model_files.sort_by_key(|(path, _)| (models::path_priority(path), *path));
    let mut model_references = Vec::new();
    let mut dynamic_references = Vec::new();
    let mut dynamic_truncated = false;
    let mut model_attempts = 0;
    let mut model_failures = 0;
    let mut model_truncated = false;
    for &(path, language) in model_files.iter().take(models::MAX_FILES) {
        model_attempts += 1;
        let object = format!("{revision}:{path}");
        match git(
            &root,
            &["cat-file", "blob", &object],
            models::MAX_FILE_BYTES,
        ) {
            Ok(text) => {
                let scan = models::scan_with_bindings(&text, language);
                model_truncated |= scan.truncated;
                dynamic_truncated |= scan.dynamic_truncated;
                for reference in scan.dynamic {
                    if dynamic_references.len() == models::MAX_REFERENCES {
                        dynamic_truncated = true;
                        break;
                    }
                    dynamic_references.push(json!({
                        "variable": reference.variable,
                        "provider_hint": reference.provider_hint,
                        "file": path,
                        "line": reference.line,
                        "language": language,
                        "status": "unresolved_environment_reference"
                    }));
                }
                for reference in scan.references {
                    if model_references.len() == models::MAX_REFERENCES {
                        model_truncated = true;
                        break;
                    }
                    model_references.push(json!({
                        "provider_hint": reference.provider,
                        "model": reference.model,
                        "file": path,
                        "line": reference.line,
                        "language": language,
                        "status": "literal_reference"
                    }));
                }
            }
            Err(_) => model_failures += 1,
        }
    }
    let model_discovery = json!({
        "schema": "aiseeu.model-discovery.v1",
        "revision": revision,
        "references": model_references,
        "dynamic_references": dynamic_references,
        "coverage": {
            "eligible_files": model_files.len(),
            "attempted_files": model_attempts,
            "failed_files": model_failures,
            "skipped_unsupported_entries": model_skipped,
            "excluded_generated_or_vendor_paths": model_excluded,
            "truncated_references": model_truncated,
            "truncated_dynamic_references": dynamic_truncated,
            "partial": since.is_some() || model_skipped > 0 || model_failures > 0
                || model_attempts < model_files.len() || model_truncated || dynamic_truncated
        },
        "limitations": "Recognized literals, explicit Go model alias maps and allowlisted environment-reference syntax hints only, not runtime usage or provider availability. No environment values or configuration files are read; unsupported syntax and excluded files are not inferred."
    });
    let manifest_count = manifests.len();
    let go_count = go_files.len();
    let mut hints = Vec::new();
    let mut languages = std::collections::BTreeSet::new();
    let mut manifest_failures = 0;
    if go_count > 0 {
        languages.insert("go");
    }
    for &(_, kind) in &manifests {
        languages.insert(kind);
    }
    for &(path, kind) in manifests.iter().take(MAX_MANIFESTS) {
        let object = format!("{revision}:{path}");
        match git(&root, &["cat-file", "blob", &object], MAX_MANIFEST_BYTES)
            .and_then(|text| manifest_identifiers(kind, &text))
        {
            Ok(ids) => {
                for (category, integration) in dependency_hints(ids.iter().map(String::as_str)) {
                    hints.push(json!({
                        "category": category, "integration": integration,
                        "manifest": path, "status": "dependency_hint",
                    }));
                }
            }
            Err(_) => manifest_failures += 1,
        }
    }
    let scope = Scope {
        project: "discovery".into(),
        revision: revision.clone(),
    };
    let mut scan = CodeScan {
        scope: scope.clone(),
        files: Vec::new(),
        candidates: Vec::new(),
        unmarked_invocations: 0,
    };
    let mut go_failures = 0;
    let mut marker_overflow = false;
    for path in go_files.iter().take(MAX_GO_FILES) {
        match GitGoSource::new(&root).scan(&scope, &[(*path).to_owned()]) {
            Ok(mut result) => {
                if scan.candidates.len() + result.candidates.len() > 1024 {
                    marker_overflow = true;
                    break;
                }
                scan.files.append(&mut result.files);
                scan.candidates.append(&mut result.candidates);
                scan.unmarked_invocations += result.unmarked_invocations;
            }
            Err(_) => go_failures += 1,
        }
    }
    let go_complete = since.is_none()
        && go_count <= MAX_GO_FILES
        && go_skipped == 0
        && go_failures == 0
        && !marker_overflow;
    let selection = automatic_selection(&scan, go_complete);
    let candidates: Vec<_> = scan
        .candidates
        .iter()
        .take(32)
        .map(|c| {
            json!({
                "file": c.relative_path, "marker_line": c.marker_line,
                "callsite": c.callsite, "selector": c.method,
                "invocation_line": c.invocation_line, "timeout_line": c.timeout_line,
                "status": "syntax_candidate",
            })
        })
        .collect();
    let commands = selection.as_ref().map(|(callsite, file)| {
        vec![
            "aiseeu".to_owned(),
            "configure".into(),
            "--callsite".into(),
            callsite.clone(),
            "--file".into(),
            file.clone(),
        ]
    });
    let workspace_exists = match std::fs::symlink_metadata(root.join(".aiseeu")) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err("workspace state unavailable".into()),
    };
    let report = json!({
        "schema": "aiseeu.discovery.v1",
        "revision": revision,
        "incremental": since.map(|base| json!({"base_revision":base,"changed_paths":changed.as_ref().map(|v|v.len()),"coverage":"changed committed paths that still exist; deleted paths not scanned; no full-project conclusion"})),
        "languages": languages,
        "instrumentation_languages": instrumentation_languages,
        "integrations": hints,
        "model_discovery": model_discovery,
        "coverage": {
            "eligible_manifests": manifest_count,
            "manifest_attempts": manifest_count.min(MAX_MANIFESTS),
            "manifest_failures": manifest_failures,
            "eligible_go_files": go_count,
            "go_scanned": scan.files.len(),
            "go_failures": go_failures,
            "skipped_unsupported_entries": skipped,
            "go_complete": go_complete,
            "partial": skipped > 0 || manifest_count > MAX_MANIFESTS || manifest_failures > 0 || !go_complete,
        },
        "go_candidates": candidates,
        "marker_count": scan.candidates.len(),
        "unmarked_invocations": scan.unmarked_invocations,
        "workspace_exists": workspace_exists,
        "configure_command": commands,
        "next_steps": [
            if workspace_exists { "Review existing workspace with aiseeu doctor; never overwrite it." } else { "Use aiseeu onboard --apply to create a private workspace." },
            "Use aiseeu instrument --preview to review committed Go callsites and telemetry hints before configuration.",
            "Supply reviewed pricing.catalog; configure a minimized staging OTLP exporter.",
            "Run doctor; then review integrate claude and integrate codex before applying."
        ],
        "limitations": "Dependency and syntax hints only. No actual provider usage, exporter configuration, charges, history or credentials inferred. No network or application changes.",
    });
    if head(&root)? != revision {
        return Err("HEAD changed during discovery; retry".into());
    }
    Ok(Discovery {
        root,
        revision,
        selection,
        report,
    })
}

impl Discovery {
    /// Present dependency evidence separately from saved connector state.
    pub(super) fn connector_hints(&self) -> Value {
        let mut integrations = self.report["integrations"].clone();
        if let Some(items) = integrations.as_array_mut() {
            for item in items {
                let connector = match item["integration"].as_str() {
                    Some("opentelemetry") => Some("local"),
                    Some("datadog") => Some("datadog"),
                    Some("langfuse") => Some("langfuse"),
                    Some("langsmith") => Some("langsmith"),
                    Some("openai") => Some("openai"),
                    Some("anthropic") => Some("anthropic"),
                    Some("replicate") => Some("replicate"),
                    _ => None,
                };
                item["suggested_connector"] = json!(connector);
            }
        }
        json!({
            "schema": "aiseeu.connector-discovery.v1",
            "revision": self.revision,
            "integrations": integrations,
            "model_discovery": self.report["model_discovery"],
            "coverage": self.report["coverage"],
            "limitations": "Committed dependency hints only; not proof of active usage, configuration, credentials or live connectivity. No provider requests."
        })
    }

    pub fn render(&self, format: &str) {
        if format == "json" {
            println!("{}", self.report);
            return;
        }
        println!("AISeeU — committed project discovery (read-only)");
        println!("Revision: {}", self.revision);
        if !self.report["incremental"].is_null() {
            println!("Incremental discovery: {}", self.report["incremental"]);
        }
        println!("Languages: {}", self.report["languages"]);
        println!(
            "Instrumentation language candidates: {}",
            self.report["instrumentation_languages"]
        );
        for hint in self.report["integrations"].as_array().into_iter().flatten() {
            println!(
                "Dependency hint: {} / {} ({})",
                hint["category"], hint["integration"], hint["manifest"]
            );
        }
        for reference in self.report["model_discovery"]["references"]
            .as_array()
            .into_iter()
            .flatten()
        {
            println!(
                "Model literal: {} / {} ({}:{})",
                reference["provider_hint"],
                reference["model"],
                reference["file"],
                reference["line"]
            );
        }
        for reference in self.report["model_discovery"]["dynamic_references"]
            .as_array()
            .into_iter()
            .flatten()
        {
            println!(
                "Unresolved environment reference: {} ({}:{})",
                reference["variable"], reference["file"], reference["line"]
            );
        }
        println!(
            "Model discovery coverage: {}",
            self.report["model_discovery"]["coverage"]
        );
        println!("Coverage: {}", self.report["coverage"]);
        println!("Go candidates: {}", self.report["go_candidates"]);
        if let Some((callsite, file)) = &self.selection {
            println!("Suggested: aiseeu configure --callsite {callsite} --file {file}");
        } else {
            println!("No automatic source selection; review candidates and scan coverage.");
        }
        for step in self.report["next_steps"].as_array().into_iter().flatten() {
            println!("- {}", step.as_str().unwrap_or(""));
        }
        println!("{}", self.report["limitations"].as_str().unwrap_or(""));
    }
}
