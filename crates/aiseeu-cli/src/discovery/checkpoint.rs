//! Private, bounded derived evidence cache. Never persists source contents.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
};
const FILE: &str = "discovery-checkpoint.json";
const LIMIT: usize = 4 * 1024 * 1024;
fn rules() -> String {
    let mut digest = Sha256::new();
    for source in [
        include_str!("../discovery.rs"),
        include_str!("checkpoint.rs"),
        include_str!("configuration.rs"),
        include_str!("configuration/data.rs"),
        include_str!("../../../aiseeu-application/src/discovery/configuration.rs"),
        include_str!("../../../aiseeu-application/src/discovery.rs"),
        include_str!("../../../aiseeu-application/src/discovery/models.rs"),
        include_str!("../../../aiseeu-go/src/lib.rs"),
        include_str!("../../../aiseeu-go/src/git.rs"),
    ] {
        digest.update(source.as_bytes());
    }
    format!("alpha6-discovery-1:{:x}", digest.finalize())
}
pub(super) struct Checkpoint {
    root: PathBuf,
    previous: BTreeMap<String, Value>,
    next: BTreeMap<String, Value>,
    blobs: BTreeMap<String, String>,
    pub reused: usize,
    pub scanned: usize,
    pub status: &'static str,
    project: String,
    revision: String,
    coverage: Value,
}
impl Checkpoint {
    fn load(root: &Path, revision: &str, since: Option<&str>) -> Result<Self, String> {
        private_workspace(root)?;
        let project = project_identity(root)?;
        let mut result = Self {
            root: root.to_owned(),
            previous: BTreeMap::new(),
            next: BTreeMap::new(),
            blobs: BTreeMap::new(),
            reused: 0,
            scanned: 0,
            status: "fallback_full",
            project,
            revision: revision.into(),
            coverage: Value::Null,
        };
        let tree = git(root, &["ls-tree", "-r", "-z", revision], MAX_TREE)?;
        for record in tree.split_terminator('\0') {
            let (header, path) = record.split_once('\t').ok_or("invalid tree")?;
            if header.starts_with("100644 blob ") || header.starts_with("100755 blob ") {
                result.blobs.insert(path.into(), header[12..].into());
            }
        }
        let load = || -> Result<Value, String> {
            private_workspace(root)?;
            let path = root.join(".aiseeu").join(FILE);
            super::super::onboarding::regular(&path)?;
            let meta = fs::metadata(&path).map_err(|_| "checkpoint unavailable")?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o077 != 0 {
                    return Err("checkpoint not private".into());
                }
            }
            if meta.len() > LIMIT as u64 {
                return Err("checkpoint oversized".into());
            }
            let mut bytes = Vec::new();
            fs::File::open(path)
                .map_err(|_| "checkpoint unavailable")?
                .take((LIMIT + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|_| "checkpoint read failed")?;
            if bytes.len() > LIMIT {
                return Err("checkpoint oversized".into());
            }
            serde_json::from_slice(&bytes).map_err(|_| "checkpoint invalid".into())
        };
        if let Ok(v) = load() {
            let base = v["revision"].as_str().unwrap_or("");
            if v["schema"] == "aiseeu.discovery-checkpoint.v1"
                && v["rules"] == rules()
                && v["project"] == result.project
                && v["entries_sha256"]
                    == format!("{:x}", Sha256::digest(v["entries"].to_string().as_bytes()))
                && aiseeu_application::code::full_oid(base)
                && since.is_none_or(|s| s == base)
                && git(root, &["merge-base", "--is-ancestor", base, revision], 128).is_ok()
                && let Some(entries) = v["entries"].as_object()
                && entries.len() <= 1024
            {
                result.previous = entries
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                result.status = "reused";
            }
        }
        Ok(result)
    }
    pub(super) fn validate_scope(&self, root: &Path, revision: &str) -> Result<(), String> {
        if root != self.root || revision != self.revision || project_identity(root)? != self.project
        {
            return Err(
                "repository, HEAD or workspace configuration changed before discovery; retry"
                    .into(),
            );
        }
        Ok(())
    }

    pub fn value(
        &mut self,
        kind: &str,
        path: &str,
        scan: impl FnOnce() -> Result<Value, String>,
    ) -> Result<Value, String> {
        let key = format!("{kind}:{path}");
        let blob = self.blobs.get(path).ok_or("missing current blob")?;
        if let Some(old) = self.previous.get(&key)
            && old["blob"] == *blob
            && old["kind"] == kind
            && old["path"] == path
            && git(&self.root, &["cat-file", "-e", blob], 128).is_ok()
            && let Some(value) = old
                .get("evidence")
                .filter(|v| valid_evidence(kind, path, blob, v))
        {
            self.reused += 1;
            self.next.insert(key,json!({"kind":kind,"path":path,"blob":blob,"eligibility":"regular_committed_selected","evidence":value}));
            return Ok(value.clone());
        }
        self.scanned += 1;
        let value = scan()?;
        self.next.insert(key,json!({"kind":kind,"path":path,"blob":blob,"eligibility":"regular_committed_selected","evidence":value}));
        Ok(value)
    }
    fn write(&self, root: &Path) -> Result<(), String> {
        self.write_using(root, |from, to| fs::rename(from, to))
    }
    fn write_using(
        &self,
        root: &Path,
        replace: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    ) -> Result<(), String> {
        private_workspace(root)?;
        let workspace = root.join(".aiseeu");
        let target = workspace.join(FILE);
        let lock = workspace.join(".discovery-checkpoint.lock");
        let mut lock_options = OpenOptions::new();
        lock_options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_options.mode(0o600);
        }
        let _lock_file = lock_options
            .open(&lock)
            .map_err(|_| "checkpoint writer busy; previous preserved")?;
        struct Lock(PathBuf);
        impl Drop for Lock {
            fn drop(&mut self) {
                let _ = fs::remove_file(&self.0);
            }
        }
        let _guard = Lock(lock);
        if fs::symlink_metadata(&target).is_ok() {
            super::super::onboarding::regular(&target)?;
        }
        let bytes=serde_json::to_vec(&json!({"schema":"aiseeu.discovery-checkpoint.v1","rules":rules(),"project":self.project,"revision":self.revision,"coverage":self.coverage,"entries":self.next,"entries_sha256":format!("{:x}", Sha256::digest(json!(self.next).to_string().as_bytes()))})).map_err(|_|"checkpoint encoding failed")?;
        if bytes.len() > LIMIT {
            return Err("checkpoint oversized; previous checkpoint preserved".into());
        }
        let temporary = workspace.join(format!(
            ".discovery-checkpoint-{}.pending",
            std::process::id()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|_| "checkpoint temporary unavailable; previous preserved")?;
        let written = (|| {
            file.write_all(&bytes)
                .map_err(|_| "checkpoint write failed")?;
            file.sync_all().map_err(|_| "checkpoint sync failed")?;
            if head(root)? != self.revision || project_identity(root)? != self.project {
                return Err(
                    "HEAD or workspace configuration changed; checkpoint not replaced".into(),
                );
            }
            replace(&temporary, &target).map_err(|_| "checkpoint replacement failed".into())
        })();
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        written
    }
}
fn private_workspace(root: &Path) -> Result<(), String> {
    if !git(root, &["ls-files", "-z", "--", ".aiseeu"], MAX_TREE)?.is_empty() {
        return Err("tracked workspace refused".into());
    }
    let path = root.join(".aiseeu");
    let meta = fs::symlink_metadata(path).map_err(|_| "private workspace missing")?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("workspace must be real directory".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err("workspace must be private".into());
        }
    }
    Ok(())
}
fn project_identity(root: &Path) -> Result<String, String> {
    let config = root.join(".aiseeu/config.toml");
    super::super::onboarding::regular(&config)?;
    let mut config_bytes = Vec::new();
    fs::File::open(config)
        .map_err(|_| "workspace config unavailable")?
        .take(8193)
        .read_to_end(&mut config_bytes)
        .map_err(|_| "workspace config unavailable")?;
    if config_bytes.len() > 8192 {
        return Err("workspace config oversized".into());
    }
    let mut identity = Sha256::new();
    identity.update(root.as_os_str().as_encoded_bytes());
    identity.update([0]);
    identity.update(config_bytes);
    Ok(format!("{:x}", identity.finalize()))
}
fn valid_evidence(kind: &str, path: &str, blob: &str, v: &Value) -> bool {
    let line = |v: &Value| v.as_u64().is_some_and(|n| n > 0 && n <= u32::MAX as u64);
    let exact = |v: &Value, keys: &[&str]| {
        v.as_object()
            .is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k)))
    };
    match kind {
        "model" => {
            exact(
                v,
                &["truncated", "dynamic_truncated", "references", "dynamic"],
            ) && v["truncated"].is_boolean()
                && v["dynamic_truncated"].is_boolean()
                && v["references"].as_array().is_some_and(|a| {
                    a.len() <= 32
                        && a.iter().all(|r| {
                            exact(
                                r,
                                &[
                                    "provider_hint",
                                    "model",
                                    "file",
                                    "line",
                                    "language",
                                    "status",
                                ],
                            ) && r["file"] == path
                                && r["language"].as_str() == models::language(path)
                                && r["status"] == "literal_reference"
                                && line(&r["line"])
                                && r["model"].as_str().and_then(models::known).is_some_and(
                                    |(p, m)| r["provider_hint"] == p && r["model"] == m,
                                )
                        })
                })
                && v["dynamic"].as_array().is_some_and(|a| {
                    a.len() <= 32
                        && a.iter().all(|r| {
                            exact(
                                r,
                                &[
                                    "variable",
                                    "provider_hint",
                                    "file",
                                    "line",
                                    "language",
                                    "status",
                                ],
                            ) && r["file"] == path
                                && r["language"].as_str() == models::language(path)
                                && r["status"] == "unresolved_environment_reference"
                                && line(&r["line"])
                                && r["variable"]
                                    .as_str()
                                    .and_then(models::env_binding)
                                    .is_some_and(|(_, p)| r["provider_hint"] == json!(p))
                        })
                })
        }
        "manifest" => v.as_array().is_some_and(|a| {
            a.len() <= 32
                && a.iter().all(|r| {
                    exact(r, &["category", "integration", "manifest", "status"])
                        && r["manifest"] == path
                        && r["status"] == "dependency_hint"
                        && r["integration"].as_str().is_some_and(|i| {
                            dependency_hints([i])
                                .iter()
                                .any(|(c, n)| r["category"] == *c && r["integration"] == *n)
                        })
                })
        }),
        "go" => {
            exact(v, &["unmarked", "candidates"])
                && v["unmarked"].as_u64().is_some_and(|n| n <= 100_000)
                && v["candidates"].as_array().is_some_and(|a| {
                    a.len() <= 1024
                        && a.iter().all(|r| {
                            exact(
                                r,
                                &[
                                    "callsite",
                                    "relative_path",
                                    "blob",
                                    "marker_line",
                                    "method",
                                    "invocation_line",
                                    "loop_line",
                                    "timeout_line",
                                ],
                            ) && r["relative_path"] == path
                                && r["blob"] == blob
                                && r["callsite"]
                                    .as_str()
                                    .is_some_and(aiseeu_domain::valid_identifier)
                                && line(&r["marker_line"])
                                && (r["method"].is_null()
                                    || r["method"].as_str().is_some_and(|m| {
                                        matches!(
                                            m,
                                            "GenerateContent"
                                                | "GenerateImage"
                                                | "GenerateImages"
                                                | "CreateChatCompletion"
                                                | "ChatCompletion"
                                        )
                                    }))
                                && ["invocation_line", "loop_line", "timeout_line"]
                                    .iter()
                                    .all(|k| r[*k].is_null() || line(&r[*k]))
                        })
                })
        }
        _ => false,
    }
}
pub(super) fn run(path: &Path, args: &[String]) -> Result<(), String> {
    let (mut write, mut mode, mut since, mut format) = (false, false, None, "text");
    let mut format_seen = false;
    let mut map = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--model-map" if map.is_none() && i + 1 < args.len() => {
                i += 1;
                map = Some(Path::new(&args[i]));
            }
            "--checkpoint" if !mode => mode = true,
            "--write-checkpoint" if !mode => {
                mode = true;
                write = true
            }
            "--since" if since.is_none() && i + 1 < args.len() => {
                i += 1;
                since = Some(args[i].as_str())
            }
            "--format" if !format_seen && i + 1 < args.len() => {
                format_seen = true;
                i += 1;
                format = &args[i];
                if !matches!(format, "json" | "text") {
                    return Err("invalid discovery format".into());
                }
            }
            _ => return Err("invalid checkpoint options".into()),
        }
        i += 1;
    }
    if !mode {
        return super::inspect_cached(path, since, None, map).map(|d| d.render(format));
    }
    let root = repo_root(path)?;
    let revision = head(&root)?;
    let mut cache = Checkpoint::load(&root, &revision, since)?;
    let mut discovery = super::inspect_cached(path, None, Some(&mut cache), map)?;
    cache.coverage = json!({"discovery":discovery.report["coverage"],"models":discovery.report["model_discovery"]["coverage"]});
    if write {
        cache.write(&root)?;
    }
    discovery.report["checkpoint"] = json!({"status":cache.status,"reused_entries":cache.reused,"scanned_entries":cache.scanned,"written":write,"coverage":"same current bounded full selection; reuse only matching per-file blobs and rules"});
    discovery.render(format);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn git_fixture(root: &Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
    }

    fn fixture() -> Cleanup {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "aiseeu-a602-replace-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let git = |args: &[&str]| git_fixture(&root, args);
        git(&["init", "-q"]);
        git(&["commit", "--allow-empty", "-qm", "fixture"]);
        let workspace = root.join(".aiseeu");
        fs::create_dir(&workspace).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&workspace, fs::Permissions::from_mode(0o700)).unwrap();
        }
        fs::write(workspace.join("config.toml"), "synthetic configuration").unwrap();
        Cleanup(root)
    }

    #[test]
    fn reject_head_change_between_checkpoint_load_and_scan() {
        let temp = fixture();
        let root = &temp.0;
        let commit_model = |model: &str| {
            fs::write(root.join("model.py"), format!("model = '{model}'\n")).unwrap();
            git_fixture(root, &["add", "model.py"]);
            git_fixture(root, &["commit", "-qm", "model"]);
        };
        commit_model("gpt-4o");
        let revision = head(root).unwrap();
        let mut first = Checkpoint::load(root, &revision, None).unwrap();
        inspect_cached(root, None, Some(&mut first), None).unwrap();
        first.write(root).unwrap();
        let mut cache = Checkpoint::load(root, &revision, None).unwrap();
        assert_eq!(cache.status, "reused");
        assert!(cache.previous.contains_key("model:model.py"));
        commit_model("gpt-4o-mini");
        let result = inspect_cached(root, None, Some(&mut cache), None);
        assert!(matches!(result, Err(message) if message.contains("HEAD")));
        assert_eq!((cache.reused, cache.scanned), (0, 0));
        assert!(cache.next.is_empty());
    }

    #[test]
    fn replacement_and_scope_change_failures_preserve_previous_bytes() {
        let temp = fixture();
        let root = temp.0.clone();
        let workspace = root.join(".aiseeu");
        let git = |args: &[&str]| git_fixture(&root, args);
        let cache = Checkpoint::load(&root, &head(&root).unwrap(), None).unwrap();
        cache.write(&root).unwrap();
        let before = fs::read(workspace.join(FILE)).unwrap();
        let result = cache.write_using(&root, |_, _| {
            Err(std::io::Error::other("synthetic replacement failure"))
        });
        assert!(result.is_err());
        assert_eq!(before, fs::read(workspace.join(FILE)).unwrap());
        assert!(
            !workspace
                .join(format!(
                    ".discovery-checkpoint-{}.pending",
                    std::process::id()
                ))
                .exists()
        );
        assert!(!workspace.join(".discovery-checkpoint.lock").exists());
        fs::write(
            workspace.join("config.toml"),
            "changed synthetic configuration",
        )
        .unwrap();
        assert!(
            cache
                .write(&root)
                .unwrap_err()
                .contains("configuration changed")
        );
        assert_eq!(before, fs::read(workspace.join(FILE)).unwrap());
        fs::write(workspace.join("config.toml"), "synthetic configuration").unwrap();
        git(&["commit", "--allow-empty", "-qm", "new revision"]);
        assert!(cache.write(&root).unwrap_err().contains("HEAD"));
        assert_eq!(before, fs::read(workspace.join(FILE)).unwrap());
    }
}
