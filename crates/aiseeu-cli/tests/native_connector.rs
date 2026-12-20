// SPDX-License-Identifier: Apache-2.0
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(path: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .current_dir(path)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null"
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    );
}

fn cli(path: &Path, args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aiseeu"))
        .current_dir(path)
        .args(args)
        .env("DD_API_KEY", "synthetic-test-key")
        .env("DD_APP_KEY", "synthetic-test-app-key")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn wizard_is_private_local_and_revision_pinned() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("aiseeu-native-{}-{stamp}", std::process::id());
    let root = Temp(std::env::temp_dir().join(name));
    fs::create_dir(&root.0).unwrap();
    git(&root.0, &["init", "-q"]);
    fs::write(root.0.join("README.md"), "synthetic\n").unwrap();
    git(&root.0, &["add", "README.md"]);
    git(&root.0, &["commit", "-qm", "fixture"]);
    assert!(
        cli(&root.0, &["init", "--project", "northstar"], "")
            .status
            .success()
    );
    let added = cli(&root.0, &["connector", "add", "datadog"], "us\nstaging\n");
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let file = root.0.join(".aiseeu/connector-datadog.json");
    let original = fs::read_to_string(&file).unwrap();
    assert!(!original.contains("synthetic-test-key"));
    assert!(!root.0.join(".aiseeu/connector-datadog.sqlite").exists());
    let tested = cli(&root.0, &["connector", "test", "datadog"], "");
    assert!(tested.status.success());
    assert!(String::from_utf8_lossy(&tested.stdout).contains("Network not contacted"));
    assert!(!String::from_utf8_lossy(&tested.stdout).contains("synthetic-test-key"));
    assert!(
        !cli(&root.0, &["connector", "add", "datadog"], "eu\nstaging\n")
            .status
            .success()
    );
    assert_eq!(original, fs::read_to_string(&file).unwrap());
    let google = cli(
        &root.0,
        &["connector", "add", "google"],
        "query-project\nbilled-project\nquery-project.billing.approved\nUS\nservice-id\n10000000\n",
    );
    assert!(
        google.status.success(),
        "{}",
        String::from_utf8_lossy(&google.stderr)
    );
    assert!(!cli(&root.0, &["sync"], "").status.success()); // no implicit multi-provider query
    git(&root.0, &["commit", "--allow-empty", "-qm", "new revision"]);
    assert!(!cli(&root.0, &["connector", "status"], "").status.success());
}
