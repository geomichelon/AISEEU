//! SPDX-License-Identifier: Apache-2.0
//! Local project onboarding; no provider calls or automatic source edits.

use aiseeu_application::{
    RuntimeSource,
    code::{CodeSource, full_oid},
};
use aiseeu_domain::{Scope, valid_identifier, valid_relative_path};
use aiseeu_go::GitGoSource;
use aiseeu_infrastructure::sqlite::SqliteStore;
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const CONFIG: &str = "config.toml";
const DB: &str = "telemetry.sqlite";
const CATALOG: &str = "pricing.catalog";
const MAX_CONFIG: usize = 8192;
const MAX_TREE: usize = 2 * 1024 * 1024;

#[derive(Debug)]
struct Project {
    root: PathBuf,
    scope: Scope,
    callsite: String,
    files: Vec<String>,
}

fn fail(message: &str) -> String {
    message.to_owned()
}

pub(super) fn git(root: &Path, args: &[&str], limit: usize) -> Result<String, String> {
    let mut cmd = Command::new("git");
    for (key, _) in std::env::vars_os().filter(|(key, _)| key.to_string_lossy().starts_with("GIT_"))
    {
        cmd.env_remove(key);
    }
    cmd.env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args([
            "--no-pager",
            "--no-replace-objects",
            "--literal-pathspecs",
            "--no-optional-locks",
            "-C",
        ])
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|_| fail("local Git unavailable"))?;
    let mut data = Vec::new();
    let result = child
        .stdout
        .take()
        .ok_or_else(|| fail("Git output unavailable"))?
        .take((limit + 1) as u64)
        .read_to_end(&mut data);
    if result.is_err() || data.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err(fail("Git output unavailable or oversized"));
    }
    if !child.wait().map_err(|_| fail("Git failed"))?.success() {
        return Err(fail("local Git command failed"));
    }
    String::from_utf8(data).map_err(|_| fail("Git output is not UTF-8"))
}

pub(super) fn repo_root(path: &Path) -> Result<PathBuf, String> {
    let root = git(path, &["rev-parse", "--show-toplevel"], 4096)?;
    let root = root
        .strip_suffix('\n')
        .ok_or_else(|| fail("invalid Git root"))?;
    if root.contains(['\r', '\n']) {
        return Err(fail("unsupported repository path"));
    }
    fs::canonicalize(root).map_err(|_| fail("repository unavailable"))
}

pub(super) fn head(root: &Path) -> Result<String, String> {
    let revision = git(root, &["rev-parse", "--verify", "HEAD^{commit}"], 128)?;
    let revision = revision.trim_end();
    if !full_oid(revision) {
        return Err(fail("full committed HEAD required"));
    }
    Ok(revision.to_owned())
}

fn private_dir(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|_| fail("run aiseeu init in a trusted Git repository first"))?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(fail("workspace must be a real directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 {
            return Err(fail(
                "workspace must be private (chmod 700 .aiseeu after owner review)",
            ));
        }
    }
    Ok(())
}

pub(super) fn regular(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| fail("required workspace file missing"))?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(fail("workspace file must be regular, not a symlink"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err(fail("workspace file may not be hard-linked"));
        }
    }
    Ok(())
}

pub(super) fn write_new(path: &Path, text: &str) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| fail("refusing to overwrite workspace file"))?;
    file.write_all(text.as_bytes())
        .map_err(|_| fail("workspace write failed"))?;
    file.sync_all().map_err(|_| fail("workspace sync failed"))
}

fn quoted(line: &str, key: &str) -> Result<String, String> {
    let prefix = format!("{key} = \"");
    line.strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| fail("invalid config.toml; use the generated canonical format"))
}

fn parse_config(root: PathBuf, text: &str) -> Result<Project, String> {
    // Intentionally a tiny canonical TOML subset, no interpolation, arbitrary keys or path overrides.
    let lines: Vec<_> = text.lines().collect();
    let [version, project, revision, callsite, files] = lines.as_slice() else {
        return Err(fail("invalid config.toml fields"));
    };
    if *version != "version = 1" {
        return Err(fail("unsupported config version"));
    }
    let project = quoted(project, "project")?;
    let revision = quoted(revision, "revision")?;
    let callsite = quoted(callsite, "callsite")?;
    let list = files
        .strip_prefix("files = [")
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| fail("invalid config file list"))?;
    let files = if list.is_empty() {
        Vec::new()
    } else {
        list.split(", ")
            .map(|s| {
                s.strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .map(str::to_owned)
                    .ok_or_else(|| fail("invalid file entry"))
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    let scope = Scope { project, revision };
    if scope.validate().is_err()
        || !full_oid(&scope.revision)
        || (!callsite.is_empty() && !valid_identifier(&callsite))
        || files.len() > 16
        || files
            .iter()
            .any(|f| !valid_relative_path(f) || !f.ends_with(".go"))
        || files
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != files.len()
        || callsite.is_empty() != files.is_empty()
    {
        return Err(fail("invalid project scope, callsite or file selection"));
    }
    Ok(Project {
        root,
        scope,
        callsite,
        files,
    })
}

impl Project {
    fn workspace(&self) -> PathBuf {
        self.root.join(".aiseeu")
    }
    fn config(&self) -> String {
        let files = self
            .files
            .iter()
            .map(|f| format!("\"{f}\""))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "version = 1\nproject = \"{}\"\nrevision = \"{}\"\ncallsite = \"{}\"\nfiles = [{files}]\n",
            self.scope.project, self.scope.revision, self.callsite
        )
    }
    fn load(path: &Path) -> Result<Self, String> {
        let root = repo_root(path)?;
        let workspace = root.join(".aiseeu");
        private_dir(&workspace)?;
        let config = workspace.join(CONFIG);
        regular(&config)?;
        let mut text = String::new();
        File::open(config)
            .map_err(|_| fail("config unavailable"))?
            .take((MAX_CONFIG + 1) as u64)
            .read_to_string(&mut text)
            .map_err(|_| fail("config read failed"))?;
        if text.len() > MAX_CONFIG {
            return Err(fail("config too large"));
        }
        let project = parse_config(root, &text)?;
        if head(&project.root)? != project.scope.revision {
            return Err(fail(
                "HEAD differs from the pinned evidence revision; create a separate reviewed workspace for the new revision",
            ));
        }
        Ok(project)
    }
    fn scan(&self) -> Result<aiseeu_domain::CodeScan, String> {
        if self.files.is_empty() {
            return Err(fail(
                "select a supported committed callsite: aiseeu configure --callsite ID --file REL.go",
            ));
        }
        GitGoSource::new(&self.root)
            .scan(&self.scope, &self.files)
            .map_err(|e| e.to_string())
    }
    fn report(&self) -> Result<aiseeu_report::Report, String> {
        let scan = self.scan()?;
        let db = self.workspace().join(DB);
        let catalog = self.workspace().join(CATALOG);
        regular(&db)?;
        regular(&catalog).map_err(|_| fail("place an approved price catalog at .aiseeu/pricing.catalog; no prices are inferred"))?;
        super::build_report(
            &scan,
            &self.callsite,
            db.to_str().ok_or_else(|| fail("invalid database path"))?,
            catalog
                .to_str()
                .ok_or_else(|| fail("invalid catalog path"))?,
        )
    }
}

fn discover(root: &Path, revision: &str) -> Result<(), String> {
    let listing = git(
        root,
        &["ls-tree", "-r", "--name-only", "-z", revision],
        MAX_TREE,
    )?;
    let names = listing.split_terminator('\0').collect::<Vec<_>>();
    let has = |name: &str| names.iter().any(|n| n.rsplit('/').next() == Some(name));
    println!(
        "Committed Go manifest: {}",
        if has("go.mod") {
            "detected"
        } else {
            "not detected"
        }
    );
    println!(
        "Committed Python manifest: {}",
        if has("pyproject.toml") || has("requirements.txt") {
            "detected"
        } else {
            "not detected"
        }
    );
    println!(
        "Committed Node manifest: {}",
        if has("package.json") {
            "detected"
        } else {
            "not detected"
        }
    );
    let go_files = names.iter().filter(|n| n.ends_with(".go")).count();
    println!("Committed Go files: {go_files}");
    // Only conventional manifest paths with a bounded size, no source or secret file sniffing.
    let manifests = names.iter().filter(|n| {
        valid_relative_path(n)
            && matches!(
                n.rsplit('/').next(),
                Some("go.mod" | "pyproject.toml" | "requirements.txt" | "package.json")
            )
    });
    let mut checked = 0;
    let mut otel = false;
    let mut incomplete = false;
    for (index, name) in manifests.enumerate() {
        if index == 16 {
            incomplete = true;
            break;
        }
        checked = index + 1;
        // Verify tree mode so symlink/gitlink contents are not treated as manifests.
        let entry = git(root, &["ls-tree", "-z", revision, "--", name], 1024)?;
        if !entry.starts_with("100644 blob ") && !entry.starts_with("100755 blob ") {
            incomplete = true;
            continue;
        }
        let object = format!("{revision}:{name}");
        match git(root, &["cat-file", "blob", &object], 64 * 1024) {
            Ok(text) => otel |= text.to_ascii_lowercase().contains("opentelemetry"),
            Err(_) => incomplete = true,
        }
    }
    println!(
        "OpenTelemetry dependency hint: {}; checked {checked} manifest(s){}",
        if otel { "detected" } else { "not detected" },
        if incomplete {
            " (partial inspection)"
        } else {
            ""
        }
    );
    println!(
        "Dependency hints are not proof of instrumentation, provider identity or runtime coverage."
    );
    Ok(())
}

pub(super) fn init(
    cwd: &Path,
    supplied: Option<&str>,
    expected: Option<&str>,
) -> Result<(), String> {
    let root = repo_root(cwd)?;
    let revision = head(&root)?;
    if expected.is_some_and(|sha| sha != revision) {
        return Err(fail("HEAD changed since discovery; no workspace created"));
    }
    let name = supplied
        .or_else(|| root.file_name()?.to_str())
        .filter(|s| valid_identifier(s))
        .ok_or_else(|| {
            fail("use aiseeu init --project ID (ASCII letters, digits, dot, underscore, hyphen)")
        })?;
    let project = Project {
        scope: Scope {
            project: name.to_owned(),
            revision,
        },
        root,
        callsite: String::new(),
        files: vec![],
    };
    println!(
        "Project: {} / pinned local HEAD: {}",
        project.scope.project, project.scope.revision
    );
    discover(&project.root, &project.scope.revision)?;
    // Refuse pre-existing files, tracked .aiseeu paths and symlinks; never modify root .gitignore.
    let tracked = git(
        &project.root,
        &["ls-files", "-z", "--", ".aiseeu"],
        MAX_TREE,
    )?;
    if !tracked.is_empty() {
        return Err(fail("tracked .aiseeu paths exist; refusing initialization"));
    }
    let workspace = project.workspace();
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&workspace)
        .map_err(|_| fail(".aiseeu already exists or cannot be created; no files overwritten"))?;
    write_new(&workspace.join(".gitignore"), "*\n")?;
    SqliteStore::open(&workspace.join(DB), project.scope.clone(), 10_000)
        .map_err(|e| format!("SQLite initialization failed: {e:?}"))?;
    write_new(&workspace.join(CONFIG), &project.config())?;
    println!(
        "Private local workspace and empty scoped database created; no real price catalog or telemetry invented."
    );
    println!(
        "Review pinned deployment revision; configure callsite, approved catalog and staging exporter. Run aiseeu doctor."
    );
    Ok(())
}

pub(super) fn configure(cwd: &Path, callsite: &str, args: &[String]) -> Result<(), String> {
    let mut project = Project::load(cwd)?;
    if !valid_identifier(callsite) {
        return Err(fail("invalid callsite"));
    }
    let mut files = Vec::new();
    for pair in args.chunks(2) {
        match pair {
            [flag, file] if flag == "--file" => files.push(file.clone()),
            _ => return Err(fail("expected --file REL.go")),
        }
    }
    project.callsite = callsite.into();
    project.files = files;
    let scan = project.scan()?;
    // Syntax-only discovery, not an automatic binding assertion.
    let matching = scan
        .candidates
        .iter()
        .filter(|c| c.callsite == project.callsite)
        .count();
    if matching != 1 {
        return Err(fail(
            "exactly one explicit callsite marker is required in the selected committed files",
        ));
    }
    let workspace = project.workspace();
    let pending = workspace.join("config.toml.pending");
    write_new(&pending, &project.config())?;
    regular(&workspace.join(CONFIG))?;
    fs::rename(pending, workspace.join(CONFIG))
        .map_err(|_| fail("configuration replacement failed; review pending file"))?;
    println!(
        "Selected committed files and explicit marker saved. Verify policy pattern, runtime mapping and pricing with aiseeu doctor."
    );
    Ok(())
}

fn doctor(project: &Project) -> Result<(), String> {
    println!(
        "Project: {} / pinned revision: {}",
        project.scope.project, project.scope.revision
    );
    discover(&project.root, &project.scope.revision)?;
    let mut ready = true;
    let db = project.workspace().join(DB);
    match regular(&db).and_then(|()| {
        let store = SqliteStore::open_read_only(&db, project.scope.clone(), 10_000)
            .map_err(|e| format!("SQLite read rejected: {e:?}"))?;
        store
            .load_runtime(&project.scope)
            .map_err(|e| format!("snapshot rejected: {e:?}"))
    }) {
        Ok(events) => println!("SQLite scope verified; stored attempts: {}", events.len()),
        Err(e) => {
            println!("SQLite: BLOCKED ({e})");
            ready = false;
        }
    }
    let catalog = project.workspace().join(CATALOG);
    match regular(&catalog).and_then(|()| {
        super::load_catalog(
            catalog
                .to_str()
                .ok_or_else(|| fail("invalid catalog path"))?,
        )
    }) {
        Ok(c) => println!(
            "Catalog parsed: {} (provenance {}; billing correctness requires owner review)",
            c.version, c.provenance
        ),
        Err(e) => {
            println!("Catalog: BLOCKED ({e}); supply an approved .aiseeu/pricing.catalog");
            ready = false;
        }
    }
    match project.scan() {
        Ok(scan) => println!(
            "Selected files: {}; explicit markers: {}",
            scan.files.len(),
            scan.candidates.len()
        ),
        Err(e) => {
            println!("Source selection: BLOCKED ({e})");
            ready = false;
        }
    }
    if !ready {
        return Err(fail(
            "onboarding incomplete; no data, model calls or changes performed",
        ));
    }
    let report = project.report()?;
    println!("Report status: {}", report.json()["status"]);
    if report.finding().is_none() {
        println!(
            "No supported finding yet. A configured MCP may report an explicit no-finding status."
        );
    }
    println!("READY for local report/MCP construction; NOT production or billing approval.");
    Ok(())
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

fn integration(project: &Project, client: &str, apply: bool) -> Result<(), String> {
    // Project scope is validated before registration; evidence may be added later.
    let binary = std::env::current_exe().map_err(|_| fail("binary location unavailable"))?;
    let binary = binary.to_str().ok_or_else(|| fail("invalid binary path"))?;
    let root = project
        .root
        .to_str()
        .ok_or_else(|| fail("invalid repository path"))?;
    let label = project.scope.project.replace('.', "-");
    let label = &label[..label.len().min(32)];
    let name = format!("aiseeu-{label}-{}", &project.scope.revision[..12]);
    let mut args = match client {
        "claude" => vec!["mcp", "add", "--transport", "stdio", "--scope", "local"],
        "codex" => vec!["mcp", "add"],
        _ => return Err(fail("supported clients: claude, codex")),
    };
    args.extend([name.as_str(), "--", binary, "mcp", "serve", "--repo", root]);
    println!("Run from {}:", shell_quote(root));
    println!(
        "{} {}",
        client,
        args.iter()
            .map(|s| shell_quote(s))
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!(
        "Server is pinned to this repository and revision; Codex registration may be visible in other projects. Do not use with another project's session."
    );
    println!("Only connect approved evidence; a client's model may process tool results remotely.");
    if !apply {
        println!(
            "Dry run only. Use --apply to register, or copy the command after checking for a name conflict."
        );
        return Ok(());
    }
    let list = Command::new(client)
        .args(["mcp", "list"])
        .current_dir(&project.root)
        .output()
        .map_err(|_| fail("official client CLI unavailable"))?;
    if !list.status.success() {
        return Err(fail(
            "could not inspect existing MCP entries; no registration attempted",
        ));
    }
    if String::from_utf8_lossy(&list.stdout).contains(&name)
        || String::from_utf8_lossy(&list.stderr).contains(&name)
    {
        return Err(fail("server name already exists; no automatic overwrite"));
    }
    let status = Command::new(client)
        .args(args)
        .current_dir(&project.root)
        .status()
        .map_err(|_| fail("client registration unavailable"))?;
    if !status.success() {
        return Err(fail("client registration failed; inspect client state"));
    }
    println!(
        "Registration command succeeded. Restart client and verify MCP connection; no model turn requested."
    );
    Ok(())
}

fn onboard(cwd: &Path, name: Option<&str>, apply: bool) -> Result<(), String> {
    let plan = super::discovery::inspect(cwd)?;
    let project = name
        .or_else(|| plan.root.file_name()?.to_str())
        .filter(|id| valid_identifier(id))
        .ok_or_else(|| fail("use aiseeu onboard --project ID with a valid identifier"))?;
    plan.render("text");
    println!("Proposed project: {project}");
    if !apply {
        println!("Dry run only; review the plan before using --apply.");
        return Ok(());
    }
    init(&plan.root, Some(project), Some(&plan.revision))?;
    if let Some((callsite, file)) = plan.selection {
        let project = Project::load(&plan.root)?;
        if project.scope.revision != plan.revision {
            return Err(fail(
                "workspace revision changed; review before configuration",
            ));
        }
        configure(&plan.root, &callsite, &["--file".into(), file])?;
    } else {
        println!(
            "Workspace initialized; source selection requires owner review. Run aiseeu instrument --preview."
        );
    }
    println!("Pricing and runtime evidence still require owner setup. Run aiseeu doctor.");
    Ok(())
}

pub(super) fn connector_workspace() -> Result<(PathBuf, Scope), String> {
    let project = Project::load(
        &std::env::current_dir().map_err(|_| fail("working directory unavailable"))?,
    )?;
    let workspace = project.workspace();
    Ok((workspace, project.scope))
}

pub fn dispatch(args: &[String]) -> Option<Result<(), String>> {
    let cwd = || std::env::current_dir().map_err(|_| fail("working directory unavailable"));
    let current = || cwd().and_then(|p| Project::load(&p));
    match args {
        [a, options @ ..] if a == "instrument" => {
            Some(cwd().and_then(|p| super::instrumentation::dispatch(&p, options)))
        }
        [a, options @ ..]
            if a == "discover"
                && options.iter().any(|v| {
                    matches!(
                        v.as_str(),
                        "--checkpoint" | "--write-checkpoint" | "--model-map"
                    )
                }) =>
        {
            Some(cwd().and_then(|p| super::discovery::dispatch_checkpoint(&p, options)))
        }
        [a, flag, base] if a == "discover" && flag == "--since" => Some(cwd().and_then(|p| {
            super::discovery::inspect_since(&p, Some(base)).map(|d| d.render("text"))
        })),
        [a, flag, base, fmt, format]
            if a == "discover"
                && flag == "--since"
                && fmt == "--format"
                && matches!(format.as_str(), "text" | "json") =>
        {
            Some(cwd().and_then(|p| {
                super::discovery::inspect_since(&p, Some(base)).map(|d| d.render(format))
            }))
        }
        [a] if a == "discover" => {
            Some(cwd().and_then(|p| super::discovery::inspect(&p).map(|d| d.render("text"))))
        }
        [a, flag, format]
            if a == "discover"
                && flag == "--format"
                && matches!(format.as_str(), "text" | "json") =>
        {
            Some(cwd().and_then(|p| super::discovery::inspect(&p).map(|d| d.render(format))))
        }
        [a] if a == "onboard" => Some(cwd().and_then(|p| onboard(&p, None, false))),
        [a, flag] if a == "onboard" && flag == "--apply" => {
            Some(cwd().and_then(|p| onboard(&p, None, true)))
        }
        [a, flag, name] if a == "onboard" && flag == "--project" => {
            Some(cwd().and_then(|p| onboard(&p, Some(name), false)))
        }
        [a, flag, name, apply] if a == "onboard" && flag == "--project" && apply == "--apply" => {
            Some(cwd().and_then(|p| onboard(&p, Some(name), true)))
        }
        [a] if a == "init" => Some(cwd().and_then(|p| init(&p, None, None))),
        [a, flag, name] if a == "init" && flag == "--project" => {
            Some(cwd().and_then(|p| init(&p, Some(name), None)))
        }
        [a, flag, callsite, files @ ..] if a == "configure" && flag == "--callsite" => {
            Some(cwd().and_then(|p| configure(&p, callsite, files)))
        }
        [a] if a == "doctor" => Some(current().and_then(|p| doctor(&p))),
        [a] if a == "scan" => Some(
            current()
                .and_then(|p| p.scan())
                .map(|scan| super::print_scan(&scan)),
        ),
        [a] if a == "analyze" => Some(current().and_then(|p| {
            super::overview::run(&p.workspace(), &p.scope, p.report().ok(), false, false)
        })),
        [a] if a == "dashboard" => Some(current().and_then(|p| {
            super::overview::run(&p.workspace(), &p.scope, p.report().ok(), true, true)
        })),
        [a, flag] if a == "dashboard" && flag == "--no-open" => Some(current().and_then(|p| {
            super::overview::run(&p.workspace(), &p.scope, p.report().ok(), true, false)
        })),
        [a, flag, fmt]
            if a == "report"
                && flag == "--format"
                && matches!(fmt.as_str(), "json" | "markdown") =>
        {
            Some(current().and_then(|p| p.report()).map(|r| {
                if fmt == "json" {
                    println!("{}", r.json());
                } else {
                    print!("{}", r.markdown());
                }
            }))
        }
        [a, b] if a == "ingest" && b == "serve" => {
            Some(current().and_then(|p| receive(&p, "127.0.0.1:4318")))
        }
        [a, b, flag, addr] if a == "ingest" && b == "serve" && flag == "--listen" => {
            Some(current().and_then(|p| receive(&p, addr)))
        }
        [a, b] if a == "mcp" && b == "serve" => Some(current().and_then(|p| serve(&p))),
        [a, b, flag, path] if a == "mcp" && b == "serve" && flag == "--repo" => {
            Some(Project::load(Path::new(path)).and_then(|p| {
                if fs::canonicalize(path).ok().as_ref() != Some(&p.root) {
                    return Err(fail("MCP --repo must pin the exact repository root"));
                }
                serve(&p)
            }))
        }
        [a, client] if a == "integrate" => {
            Some(current().and_then(|p| integration(&p, client, false)))
        }
        [a, client, flag] if a == "integrate" && flag == "--apply" => {
            Some(current().and_then(|p| integration(&p, client, true)))
        }
        _ => None,
    }
}

pub(super) fn example_overview(root: &Path) -> Result<(), String> {
    let project = Project::load(root)?;
    super::overview::run(
        &project.workspace(),
        &project.scope,
        project.report().ok(),
        false,
        false,
    )?;
    super::overview::run(
        &project.workspace(),
        &project.scope,
        project.report().ok(),
        true,
        false,
    )
}

fn serve(project: &Project) -> Result<(), String> {
    let overview = super::overview::collect(&project.workspace(), &project.scope);
    let report = project.report().ok();
    let intelligence = super::intelligence::load(&project.workspace(), &project.scope);
    aiseeu_mcp::serve_project_with_intelligence(
        &overview,
        report.as_ref(),
        intelligence.as_ref(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    )
    .map_err(|_| fail("MCP connection closed due to I/O or framing error"))
}

fn receive(project: &Project, addr: &str) -> Result<(), String> {
    let db = project.workspace().join(DB);
    regular(&db)?;
    super::receive(
        &project.scope.project,
        &project.scope.revision,
        addr,
        Some(db.to_str().ok_or_else(|| fail("invalid database path"))?),
    )
}
