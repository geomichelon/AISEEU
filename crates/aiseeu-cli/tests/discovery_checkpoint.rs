// SPDX-License-Identifier: Apache-2.0
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
struct Repo(PathBuf);
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn git(p: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .current_dir(p)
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
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().into()
}
fn repo() -> Repo {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ordinal = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let r = Repo(std::env::temp_dir().join(format!(
            "aiseeu-a602-{}-{}-{}",
            std::process::id(),
            ordinal,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    fs::create_dir(&r.0).unwrap();
    git(&r.0, &["init", "-q"]);
    fs::write(r.0.join("model.py"), "model = 'gpt-4o'\n").unwrap();
    commit(&r.0);
    let o = run(&r.0, &["init"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    r
}
fn commit(p: &Path) {
    git(p, &["add", "."]);
    git(p, &["commit", "-qm", "fixture"]);
}
fn run(p: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_aiseeu"))
        .current_dir(p)
        .args(args)
        .output()
        .unwrap()
}
fn scan(p: &Path, mode: &str) -> Value {
    let o = run(p, &["discover", mode, "--format", "json"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}
#[test]
fn reuse_changed_deleted_manifest_and_alias_agree_with_full() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    fs::write(r.0.join("new.py"), "model = 'gpt-4o-mini'\n").unwrap();
    fs::write(r.0.join("requirements.txt"), "anthropic==1\n").unwrap();
    commit(&r.0);
    let delta = scan(&r.0, "--write-checkpoint");
    assert_eq!(delta["checkpoint"]["scanned_entries"], 2);
    assert!(
        delta["integrations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["integration"] == "anthropic")
    );
    assert!(!r.0.join(".aiseeu/connectors").exists());
    assert!(delta["checkpoint"]["reused_entries"].as_u64().unwrap() > 0);
    let full_o = run(&r.0, &["discover", "--format", "json"]);
    let full: Value = serde_json::from_slice(&full_o.stdout).unwrap();
    assert_eq!(delta["model_discovery"], full["model_discovery"]);
    assert_eq!(delta["integrations"], full["integrations"]);
    fs::rename(r.0.join("model.py"), r.0.join("renamed.py")).unwrap();
    fs::remove_file(r.0.join("requirements.txt")).unwrap();
    commit(&r.0);
    let next = scan(&r.0, "--checkpoint");
    assert!(
        !next["model_discovery"]["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["file"] == "model.py")
    );
    assert_eq!(next["integrations"], serde_json::json!([]));
}
#[test]
fn corrupt_checkpoint_falls_back_without_dirty_or_untracked_evidence() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    fs::write(r.0.join(".aiseeu/discovery-checkpoint.json"), "broken").unwrap();
    fs::write(
        r.0.join("model.py"),
        "model = 'gpt-4.1'\nPRIVATE_SENTINEL\n",
    )
    .unwrap();
    fs::write(r.0.join("untracked.py"), "model = 'gpt-5'\n").unwrap();
    let v = scan(&r.0, "--checkpoint");
    assert_eq!(v["checkpoint"]["status"], "fallback_full");
    assert_eq!(v["model_discovery"]["references"][0]["model"], "gpt-4o");
    assert!(!v.to_string().contains("PRIVATE_SENTINEL"));
}
#[test]
fn incompatible_and_nonancestor_checkpoints_fall_back() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let file = r.0.join(".aiseeu/discovery-checkpoint.json");
    let original = fs::read(&file).unwrap();
    for field in ["rules", "project", "revision", "schema"] {
        let mut v: Value = serde_json::from_slice(&original).unwrap();
        v[field] = serde_json::json!(if field == "revision" {
            "0000000000000000000000000000000000000000"
        } else {
            "incompatible"
        });
        fs::write(&file, v.to_string()).unwrap();
        let result = scan(&r.0, "--checkpoint");
        assert_eq!(result["checkpoint"]["status"], "fallback_full");
        assert_eq!(
            result["model_discovery"]["references"][0]["model"],
            "gpt-4o"
        );
    }
}
#[test]
fn read_mode_does_not_write_and_failed_replace_preserves_previous() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let file = r.0.join(".aiseeu/discovery-checkpoint.json");
    let before = fs::read(&file).unwrap();
    fs::write(r.0.join("new.py"), "model = 'gpt-5'\n").unwrap();
    commit(&r.0);
    scan(&r.0, "--checkpoint");
    assert_eq!(before, fs::read(&file).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let backup = r.0.join(".aiseeu/backup");
        fs::rename(&file, &backup).unwrap();
        symlink(&backup, &file).unwrap();
        let out = run(&r.0, &["discover", "--write-checkpoint"]);
        assert!(!out.status.success());
        assert_eq!(before, fs::read(&backup).unwrap());
    }
}
#[test]
fn bounded_tree_and_cache_do_not_export_arbitrary_strings() {
    let r = repo();
    for n in 0..260 {
        fs::write(
            r.0.join(format!("source{n}.py")),
            "model = 'gpt-4o'\nprivate = 'PRIVATE_SENTINEL'\n",
        )
        .unwrap();
    }
    commit(&r.0);
    let v = scan(&r.0, "--write-checkpoint");
    assert_eq!(v["model_discovery"]["coverage"]["partial"], true);
    let bytes = fs::read_to_string(r.0.join(".aiseeu/discovery-checkpoint.json")).unwrap();
    assert!(!bytes.contains("PRIVATE_SENTINEL"));
    assert!(!v.to_string().contains("PRIVATE_SENTINEL"));
    let reused = scan(&r.0, "--checkpoint");
    assert_eq!(v["model_discovery"], reused["model_discovery"]);
}
#[test]
fn changed_alias_and_deleted_model_are_current_and_go_is_reused() {
    let r = repo();
    fs::write(
        r.0.join("models.go"),
        "package p\nvar modelAliases = map[string]string{\"fast\": \"gpt-4o\"}\n",
    )
    .unwrap();
    commit(&r.0);
    scan(&r.0, "--write-checkpoint");
    let unchanged = scan(&r.0, "--checkpoint");
    assert_eq!(unchanged["checkpoint"]["scanned_entries"], 0);
    fs::write(
        r.0.join("models.go"),
        "package p\nvar modelAliases = map[string]string{\"fast\": \"gpt-4o-mini\"}\n",
    )
    .unwrap();
    fs::remove_file(r.0.join("model.py")).unwrap();
    commit(&r.0);
    let v = scan(&r.0, "--checkpoint");
    let out = run(&r.0, &["discover", "--format", "json"]);
    let full: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["model_discovery"], full["model_discovery"]);
    assert_eq!(v["go_candidates"], full["go_candidates"]);
}
#[test]
fn forged_cached_strings_are_rescanned() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let file = r.0.join(".aiseeu/discovery-checkpoint.json");
    let mut v: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    v["entries"]["model:model.py"]["evidence"]["references"][0]["model"] =
        serde_json::json!("PRIVATE_SENTINEL");
    fs::write(file, v.to_string()).unwrap();
    let v = scan(&r.0, "--checkpoint");
    assert!(!v.to_string().contains("PRIVATE_SENTINEL"));
    assert_eq!(v["checkpoint"]["scanned_entries"], 1);
}
#[test]
fn concurrent_writer_lock_preserves_checkpoint() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let checkpoint = r.0.join(".aiseeu/discovery-checkpoint.json");
    let previous = fs::read(&checkpoint).unwrap();
    fs::write(
        r.0.join(".aiseeu/.discovery-checkpoint.lock"),
        "synthetic competing writer",
    )
    .unwrap();
    let out = run(&r.0, &["discover", "--write-checkpoint"]);
    assert!(!out.status.success());
    assert_eq!(previous, fs::read(checkpoint).unwrap());
}
#[cfg(unix)]
#[test]
fn failed_write_in_readonly_workspace_preserves_checkpoint() {
    use std::os::unix::fs::PermissionsExt;
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let workspace = r.0.join(".aiseeu");
    let file = workspace.join("discovery-checkpoint.json");
    let before = fs::read(&file).unwrap();
    fs::set_permissions(&workspace, fs::Permissions::from_mode(0o500)).unwrap();
    let output = run(&r.0, &["discover", "--write-checkpoint"]);
    fs::set_permissions(&workspace, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!output.status.success());
    assert_eq!(before, fs::read(file).unwrap());
}
#[test]
fn nonancestor_history_is_not_reused() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    git(&r.0, &["checkout", "--orphan", "new-history"]);
    git(&r.0, &["rm", "-rf", "--cached", "."]);
    fs::write(r.0.join("model.py"), "model = 'gpt-5'\n").unwrap();
    commit(&r.0);
    let v = scan(&r.0, "--checkpoint");
    assert_eq!(v["checkpoint"]["status"], "fallback_full");
    assert_eq!(v["checkpoint"]["reused_entries"], 0);
    assert_eq!(v["model_discovery"]["references"][0]["model"], "gpt-5");
}
#[test]
fn oversized_checkpoint_falls_back_and_unknown_input_is_rejected() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let file = r.0.join(".aiseeu/discovery-checkpoint.json");
    fs::write(&file, vec![b' '; 4 * 1024 * 1024 + 1]).unwrap();
    let result = scan(&r.0, "--checkpoint");
    assert_eq!(result["checkpoint"]["status"], "fallback_full");
    assert!(
        !run(&r.0, &["discover", "--checkpoint", "--arbitrary"])
            .status
            .success()
    );
    assert!(
        !run(&r.0, &["discover", "--checkpoint", "--write-checkpoint"])
            .status
            .success()
    );
}
#[cfg(unix)]
#[test]
fn linked_source_and_checkpoint_are_never_followed() {
    use std::os::unix::fs::symlink;
    let r = repo();
    fs::write(r.0.join("private.txt"), "PRIVATE_SENTINEL").unwrap();
    symlink("private.txt", r.0.join("symlink.py")).unwrap();
    commit(&r.0);
    let value = scan(&r.0, "--write-checkpoint");
    assert_eq!(value["model_discovery"]["coverage"]["partial"], true);
    let file = r.0.join(".aiseeu/discovery-checkpoint.json");
    let backup = r.0.join(".aiseeu/backup");
    fs::rename(&file, &backup).unwrap();
    fs::hard_link(&backup, &file).unwrap();
    let value = scan(&r.0, "--checkpoint");
    assert_eq!(value["checkpoint"]["status"], "fallback_full");
    assert!(!value.to_string().contains("PRIVATE_SENTINEL"));
    assert!(
        !run(&r.0, &["discover", "--write-checkpoint"])
            .status
            .success()
    );
}
#[test]
fn unavailable_current_blob_does_not_reuse_stale_evidence() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let blob = git(&r.0, &["rev-parse", "HEAD:model.py"]);
    fs::remove_file(r.0.join(".git/objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    let result = scan(&r.0, "--checkpoint");
    assert_eq!(
        result["model_discovery"]["references"],
        serde_json::json!([])
    );
    assert_eq!(result["model_discovery"]["coverage"]["partial"], true);
    assert_eq!(result["model_discovery"]["coverage"]["failed_files"], 1);
}
#[test]
fn stale_writer_lock_requires_explicit_owner_recovery() {
    let r = repo();
    scan(&r.0, "--write-checkpoint");
    let path = r.0.join(".aiseeu/discovery-checkpoint.json");
    let before = fs::read(&path).unwrap();
    let lock = r.0.join(".aiseeu/.discovery-checkpoint.lock");
    fs::write(&lock, "synthetic stopped process").unwrap();
    assert!(
        !run(&r.0, &["discover", "--write-checkpoint"])
            .status
            .success()
    );
    assert!(lock.exists());
    assert_eq!(before, fs::read(&path).unwrap());
    fs::remove_file(lock).unwrap();
    scan(&r.0, "--write-checkpoint");
    assert!(
        !run(
            &r.0,
            &[
                "discover",
                "--checkpoint",
                "--format",
                "json",
                "--format",
                "text"
            ]
        )
        .status
        .success()
    );
}

#[test]
fn three_changed_sources_preserve_unchanged_evidence() {
    let r = repo();
    for file in ["a.py", "b.py", "c.py"] {
        fs::write(r.0.join(file), "model = 'gpt-4o'\n").unwrap();
    }
    commit(&r.0);
    scan(&r.0, "--write-checkpoint");
    let config = fs::read(r.0.join(".aiseeu/config.toml")).unwrap();
    let db = fs::read(r.0.join(".aiseeu/telemetry.sqlite")).unwrap();
    for file in ["a.py", "b.py", "c.py"] {
        fs::write(r.0.join(file), "model = 'gpt-4o-mini'\n").unwrap();
    }
    commit(&r.0);
    let v = scan(&r.0, "--checkpoint");
    assert_eq!(v["checkpoint"]["scanned_entries"], 3);
    assert_eq!(v["checkpoint"]["reused_entries"], 1);
    let out = run(&r.0, &["discover", "--format", "json"]);
    let full: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["model_discovery"], full["model_discovery"]);
    assert_eq!(config, fs::read(r.0.join(".aiseeu/config.toml")).unwrap());
    assert_eq!(db, fs::read(r.0.join(".aiseeu/telemetry.sqlite")).unwrap());
}
