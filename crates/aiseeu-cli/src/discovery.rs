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
mod checkpoint;
mod configuration;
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
    inspect_cached(path, since, None, None)
}

pub(super) fn inspect_mapped(path: &Path, map: Option<&Path>) -> Result<Discovery, String> {
    inspect_cached(path, None, None, map)
}

fn inspect_cached(
    path: &Path,
    since: Option<&str>,
    mut cache: Option<&mut checkpoint::Checkpoint>,
    map: Option<&Path>,
) -> Result<Discovery, String> {
    let root = repo_root(path)?;
    let revision = head(&root)?;
    if let Some(checkpoint) = cache.as_deref() {
        checkpoint.validate_scope(&root, &revision)?;
    }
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
    let mut configs = Vec::new();
    let mut config_skipped = 0;
    let mut incomplete_gateway = since.is_some();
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
        if let Some(kind) = aiseeu_application::discovery::configuration::file_kind(path) {
            if let Some(blob) = header
                .strip_prefix("100644 blob ")
                .or_else(|| header.strip_prefix("100755 blob "))
                && aiseeu_application::code::full_oid(blob)
            {
                configs.push((path, blob));
            } else {
                config_skipped += 1;
                incomplete_gateway |= kind == "gateway_candidate";
            }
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
        let scan = || {
            let text = git(
                &root,
                &["cat-file", "blob", &object],
                models::MAX_FILE_BYTES,
            )?;
            let scan = models::scan_with_bindings(&text, language);
            Ok(
                json!({"truncated":scan.truncated,"dynamic_truncated":scan.dynamic_truncated,
                "references":scan.references.iter().map(|r| json!({"provider_hint":r.provider,"model":r.model,"file":path,"line":r.line,"language":language,"status":"literal_reference"})).collect::<Vec<_>>(),
                "dynamic":scan.dynamic.iter().map(|r|json!({"variable":r.variable,"provider_hint":r.provider_hint,"file":path,"line":r.line,"language":language,"status":"unresolved_environment_reference"})).collect::<Vec<_>>() }),
            )
        };
        let result = match cache.as_deref_mut() {
            Some(c) => c.value("model", path, scan),
            None => scan(),
        };
        match result {
            Ok(value) => {
                model_truncated |= value["truncated"].as_bool().unwrap_or(true);
                dynamic_truncated |= value["dynamic_truncated"].as_bool().unwrap_or(true);
                for r in value["references"]
                    .as_array()
                    .ok_or("invalid cached model evidence")?
                {
                    if model_references.len() == models::MAX_REFERENCES {
                        model_truncated = true;
                        break;
                    }
                    model_references.push(r.clone());
                }
                for r in value["dynamic"]
                    .as_array()
                    .ok_or("invalid cached dynamic evidence")?
                {
                    if dynamic_references.len() == models::MAX_REFERENCES {
                        dynamic_truncated = true;
                        break;
                    }
                    dynamic_references.push(r.clone());
                }
            }
            Err(_) => model_failures += 1,
        }
    }
    let configuration = configuration::inspect(
        &root,
        &revision,
        &configs,
        config_skipped,
        incomplete_gateway,
        since.is_some(),
        map,
    )?;
    let model_discovery = json!({
        "schema": "aiseeu.model-discovery.v1",
        "revision": revision,
        "references": model_references,
        "configuration":configuration,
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
        "limitations": "Recognized literals, explicit Go model alias maps and allowlisted environment-reference syntax hints only, not runtime usage or provider availability. Reviewed committed configuration is separate. No environment values are read. Unsupported syntax and excluded files are not inferred."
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
        let scan = || {
            let text = git(&root, &["cat-file", "blob", &object], MAX_MANIFEST_BYTES)?;
            let ids = manifest_identifiers(kind, &text)?;
            Ok(json!(dependency_hints(ids.iter().map(String::as_str)).iter().map(|(category,integration)|json!({"category":category,"integration":integration,"manifest":path,"status":"dependency_hint"})).collect::<Vec<_>>()))
        };
        let result = match cache.as_deref_mut() {
            Some(c) => c.value("manifest", path, scan),
            None => scan(),
        };
        match result {
            Ok(value) => hints.extend(
                value
                    .as_array()
                    .ok_or("invalid cached manifest")?
                    .iter()
                    .cloned(),
            ),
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
        let execute = || {
            let result = GitGoSource::new(&root)
                .scan(&scope, &[(*path).to_owned()])
                .map_err(|_| "Go scan failed".to_owned())?;
            Ok(
                json!({"unmarked":result.unmarked_invocations,"candidates":result.candidates.iter().map(|c|json!({"callsite":c.callsite,"relative_path":c.relative_path,"blob":c.blob,"marker_line":c.marker_line,"method":c.method,"invocation_line":c.invocation_line,"loop_line":c.loop_line,"timeout_line":c.timeout_line})).collect::<Vec<_>>()}),
            )
        };
        let result = match cache.as_deref_mut() {
            Some(c) => c.value("go", path, execute),
            None => execute(),
        };
        match result {
            Ok(value) => {
                let candidates = value["candidates"]
                    .as_array()
                    .ok_or("invalid cached Go evidence")?;
                if scan.candidates.len() + candidates.len() > 1024 {
                    marker_overflow = true;
                    break;
                }
                scan.files.push((*path).to_owned());
                scan.unmarked_invocations +=
                    value["unmarked"].as_u64().ok_or("invalid Go count")? as usize;
                for c in candidates {
                    scan.candidates.push(aiseeu_domain::GoCandidate {
                        callsite: c["callsite"].as_str().ok_or("invalid callsite")?.into(),
                        relative_path: (*path).into(),
                        blob: c["blob"].as_str().ok_or("invalid blob")?.into(),
                        marker_line: c["marker_line"].as_u64().ok_or("invalid line")? as u32,
                        method: c["method"].as_str().map(str::to_owned),
                        invocation_line: c["invocation_line"].as_u64().map(|n| n as u32),
                        loop_line: c["loop_line"].as_u64().map(|n| n as u32),
                        timeout_line: c["timeout_line"].as_u64().map(|n| n as u32),
                    });
                }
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
        if !self.report["checkpoint"].is_null() {
            println!("Checkpoint: {}", self.report["checkpoint"]);
        }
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
        let configuration = &self.report["model_discovery"]["configuration"];
        for declaration in configuration["references"].as_array().into_iter().flatten() {
            println!("Model declaration: {declaration}");
        }
        println!("Configuration coverage: {}", configuration["coverage"]);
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

pub(super) fn dispatch_checkpoint(path: &Path, args: &[String]) -> Result<(), String> {
    checkpoint::run(path, args)
}
