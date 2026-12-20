//! SPDX-License-Identifier: Apache-2.0
//! Offline, embedded example projects. No shell, downloads, application execution or credentials.
use super::{connector_builder, onboarding};
use aiseeu_application::RuntimeSink;
use aiseeu_domain::{Observation, Outcome, RuntimeEvidence, Scope};
use aiseeu_infrastructure::sqlite::SqliteStore;
use serde_json::json;
use std::path::{Path, PathBuf};

const HELPDESK: &str = "northstar-helpdesk";
const CLOUD: &str = "northstar-cloud-metrics";
const OFFLINE: &str = "offline-example";
const HELPDESK_FILES: &[(&str, &str)] = &[
    (
        "README.md",
        include_str!("../../../examples/northstar-helpdesk/README.md"),
    ),
    (
        "retry.go",
        include_str!("../../../examples/northstar-helpdesk/retry.go"),
    ),
    (
        "go.mod",
        include_str!("../../../examples/northstar-helpdesk/go.mod"),
    ),
    (
        "pricing.catalog",
        include_str!("../../../examples/northstar-helpdesk/pricing.catalog"),
    ),
];
const CLOUD_FILES: &[(&str, &str)] = &[
    (
        "README.md",
        include_str!("../../../examples/northstar-cloud-metrics/README.md"),
    ),
    (
        "service.js",
        include_str!("../../../examples/northstar-cloud-metrics/service.js"),
    ),
    (
        "package.json",
        include_str!("../../../examples/northstar-cloud-metrics/package.json"),
    ),
];

pub(super) fn is_offline(workspace: &Path) -> bool {
    std::fs::symlink_metadata(workspace.join(OFFLINE)).is_ok()
}

fn verify_extracted(path: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    let entries = std::fs::read_dir(path).map_err(|_| "example directory unavailable")?;
    let mut count = 0;
    for entry in entries {
        let entry = entry.map_err(|_| "example entry unavailable")?;
        let name = entry.file_name();
        let Some((_, expected)) = files.iter().find(|(file, _)| name == *file) else {
            return Err("unexpected files; use a fresh ZIP extraction".into());
        };
        onboarding::regular(&entry.path())?;
        let metadata = entry
            .metadata()
            .map_err(|_| "example metadata unavailable")?;
        if metadata.len() != expected.len() as u64
            || std::fs::read(entry.path()).map_err(|_| "example file unavailable")?
                != expected.as_bytes()
        {
            return Err(
                "example files do not match this binary; use the matching ZIP or omit --here"
                    .into(),
            );
        }
        count += 1;
    }
    if count != files.len() {
        return Err("incomplete example; extract the ZIP again".into());
    }
    Ok(())
}

fn create_project(
    cwd: &Path,
    name: &str,
    here: bool,
    files: &[(&str, &str)],
) -> Result<PathBuf, String> {
    onboarding::git(cwd, &["--version"], 4096)?;
    if onboarding::repo_root(cwd).is_ok() {
        return Err("run examples outside any existing Git repository".into());
    }
    let root = if here {
        verify_extracted(cwd, files)?;
        cwd.to_path_buf()
    } else {
        let root = cwd.join(name);
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&root)
            .map_err(|_| "example destination already exists or is unavailable; no overwrite")?;
        for (file, content) in files {
            onboarding::write_new(&root.join(file), content)?;
        }
        root
    };
    onboarding::git(
        &root,
        &["init", "-q", "--template=", "--object-format=sha1"],
        4096,
    )?;
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(|(file, _)| *file));
    onboarding::git(&root, &add, 4096)?;
    onboarding::git(
        &root,
        &[
            "-c",
            "user.name=AISeeU Example",
            "-c",
            "user.email=example@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "Synthetic example baseline",
        ],
        4096,
    )?;
    Ok(root)
}

fn helpdesk(root: &Path, scope: &Scope) -> Result<(), String> {
    onboarding::configure(root, "generate", &["--file".into(), "retry.go".into()])?;
    let workspace = root.join(".aiseeu");
    onboarding::write_new(
        &workspace.join("pricing.catalog"),
        include_str!("../../../examples/northstar-helpdesk/pricing.catalog"),
    )?;
    let now = super::native_billing::now_ms()?;
    let events = [
        ("attempt-1", None, Outcome::Timeout, 1000),
        ("attempt-2", Some("attempt-1"), Outcome::Success, 500),
    ]
    .into_iter()
    .map(|(id, retry, outcome, offset)| RuntimeEvidence {
        observation: Observation {
            scope: scope.clone(),
            source: "synthetic-example".into(),
            event_id: format!("fixture-{id}"),
            operation_id: "fixture-operation".into(),
            attempt_id: id.into(),
            retry_of: retry.map(str::to_owned),
            started_ms: now.saturating_sub(offset),
            duration_ms: 20,
            outcome,
            callsite: "generate".into(),
            cost: None,
        },
        provider: Some("google".into()),
        requested_model: Some("gemini-fixture".into()),
        input_tokens: Some(1),
        output_tokens: Some(10_000),
        pricing_profile: Some("image".into()),
        image_resolution: Some("2K".into()),
        output_images: Some(1),
        output_text_tokens: Some(1),
    })
    .collect();
    let store = SqliteStore::open(&workspace.join("telemetry.sqlite"), scope.clone(), 10_000)
        .map_err(|e| format!("example store unavailable: {e:?}"))?;
    store
        .append(events)
        .map_err(|e| format!("example evidence rejected: {e:?}"))?;
    Ok(())
}

fn cloud(root: &Path, scope: &Scope) -> Result<(), String> {
    let workspace = root.join(".aiseeu");
    let end = super::native_billing::now_ms()? / 3_600_000 * 3_600_000;
    let start = end.checked_sub(3_600_000).ok_or("invalid local clock")?;
    let custom = json!({
        "schema":"aiseeu.connector-manifest.v1","id":"custom-northstar","driver":"https-json",
        "endpoint":"https://metrics.example.org/snapshot","credential_env":null,"hours":1
    });
    let cf = json!({
        "schema":"aiseeu.connector-manifest.v1","id":"cloudflare","driver":"cloudflare-analytics",
        "account_id":"abcdef0123456789abcdef0123456789","gateway":"fixture","hours":1
    });
    let custom_rows = json!([
        {"provider":"fictional","model":"support-small","requests":20,"failures":1,"p95_ms":1200,"input_tokens":1200,"output_tokens":560,"estimated_usd_micros":"250000"},
        {"provider":"fictional","model":"support-large","requests":10,"failures":2,"p95_ms":2400,"input_tokens":900,"output_tokens":360,"estimated_usd_micros":"400000"}
    ]);
    let cf_rows = json!([
        {"provider":"fictional","model":"support-small","requests":19,"failures":null,"p95_ms":null,"input_tokens":null,"output_tokens":null,"estimated_usd_micros":"240000"}
    ]);
    for (manifest, rows, sampling) in [
        (custom, custom_rows, "source_declared_complete"),
        (cf, cf_rows, "sampled"),
    ] {
        connector_builder::install(&workspace, scope, &manifest, true)?;
        let snapshot = json!({
            "schema":"aiseeu.connector-snapshot.v1","connector":manifest["id"],"project":scope.project,
            "revision":scope.revision,"start_ms":start,"end_ms":end,"sampling":sampling,"rows":rows
        });
        connector_builder::persist(&workspace, scope, &manifest, &snapshot)?;
    }
    Ok(())
}

fn run(name: &str, here: bool) -> Result<(), String> {
    let files = match name {
        HELPDESK => HELPDESK_FILES,
        CLOUD => CLOUD_FILES,
        _ => return Err("unknown example; run aiseeu examples".into()),
    };
    let cwd = std::env::current_dir().map_err(|_| "working directory unavailable")?;
    let root = create_project(&cwd, name, here, files)?;
    let scope = Scope {
        project: name.into(),
        revision: onboarding::head(&root)?,
    };
    onboarding::init(&root, Some(name), Some(&scope.revision))?;
    onboarding::write_new(
        &root.join(".aiseeu").join(OFFLINE),
        "Synthetic example only. Provider sync is disabled.\n",
    )?;
    match name {
        HELPDESK => helpdesk(&root, &scope)?,
        CLOUD => cloud(&root, &scope)?,
        _ => unreachable!("validated example name"),
    }
    onboarding::example_overview(&root)?;
    println!("Synthetic example ready: {}", root.display());
    println!("No provider requests, scripts or application code executed.");
    println!("Open Terminal in the example folder and run aiseeu dashboard or aiseeu analyze.");
    Ok(())
}

pub(super) fn dispatch(args: &[String]) -> Option<Result<(), String>> {
    match args {
        [a] if a == "examples" => {
            println!(
                "Available offline examples:\n  {HELPDESK} — retry, cost and code evidence\n  {CLOUD} — connectors and model metrics\nRun aiseeu example run NAME from a fresh folder. No download needed."
            );
            Some(Ok(()))
        }
        [a, b, name] if a == "example" && b == "run" => Some(run(name, false)),
        [a, b, name, flag] if a == "example" && b == "run" && flag == "--here" => {
            Some(run(name, true))
        }
        [a, ..] if a == "example" || a == "examples" => Some(Err(
            "use aiseeu examples or aiseeu example run NAME [--here]".into(),
        )),
        _ => None,
    }
}
