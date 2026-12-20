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
        .env("AISEEU_GOOGLE_ACCESS_TOKEN", "synthetic-token")
        .env("LANGFUSE_SECRET_KEY", "synthetic-langfuse-key")
        .env("LANGSMITH_API_KEY", "synthetic-langsmith-key")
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
    let added = cli(&root.0, &["connect"], "1\nus\nstaging\n");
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
    assert!(!cli(&root.0, &["sync"], "").status.success()); // Google confirmation missing; no provider requests
    let langfuse = cli(&root.0, &["connect"], "3\neu\nremote-project\nstaging\n");
    assert!(langfuse.status.success());
    let cfg: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.0.join(".aiseeu/connector-langfuse.json")).unwrap(),
    )
    .unwrap();
    assert!(!cfg.to_string().contains("synthetic-langfuse-key"));
    assert!(
        cli(&root.0, &["connector", "test", "langfuse"], "")
            .status
            .success()
    );
    let snapshot = serde_json::json!({
        "schema":"aiseeu.langfuse-generations.v1","project":cfg["project"],"revision":cfg["revision"],
        "region":"eu","remote_project":"remote-project","environment":"staging",
        "start_ms":1000,"end_ms":2000,
        "rows":[{"model":"test-model","duration_ms":100,"error_level":true,
                 "total_tokens":25,"positive_cost_micros":30000}]
    });
    fs::write(
        root.0
            .join(".aiseeu/langfuse-00000000000000002000-00000000000000001000.json"),
        snapshot.to_string(),
    )
    .unwrap();
    let langsmith = cli(
        &root.0,
        &["connect"],
        "4\nus\n87654321-1234-1234-1234-123456789012\n12345678-1234-1234-1234-123456789012\n",
    );
    assert!(langsmith.status.success());
    let cfg: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.0.join(".aiseeu/connector-langsmith.json")).unwrap(),
    )
    .unwrap();
    assert!(!cfg.to_string().contains("synthetic-langsmith-key"));
    assert!(
        cli(&root.0, &["connector", "test", "langsmith"], "")
            .status
            .success()
    );
    let snapshot = serde_json::json!({
        "schema":"aiseeu.langsmith-runs.v1","project":cfg["project"],"revision":cfg["revision"],
        "region":"us","workspace":cfg["workspace"],"remote_project":cfg["remote_project"],
        "start_ms":1000,"end_ms":2000,
        "rows":[{"kind":"LLM","status":"success","duration_ms":100,"price_model_id":null,
                 "total_tokens":25,"positive_estimated_cost_micros":40000}]
    });
    fs::write(
        root.0
            .join(".aiseeu/langsmith-00000000000000002000-00000000000000001000.json"),
        snapshot.to_string(),
    )
    .unwrap();
    let analysis = cli(&root.0, &["analyze"], "");
    assert!(analysis.status.success());
    let output = String::from_utf8_lossy(&analysis.stdout);
    assert!(output.contains("No cross-source totals"));
    assert!(output.contains("Datadog"));
    assert!(output.contains("Google Cloud billing"));
    assert!(output.contains("No stored attempts"));
    assert!(output.contains("USD 0.030000"));
    assert!(output.contains("LangSmith"));
    assert!(output.contains("USD 0.040000"));
    assert!(output.contains("test-model"));
    let dashboard = cli(&root.0, &["dashboard", "--no-open"], "");
    assert!(dashboard.status.success());
    let html = fs::read_dir(root.0.join(".aiseeu"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.file_name().to_string_lossy().starts_with("dashboard-"))
        .unwrap()
        .path();
    let page = fs::read_to_string(html).unwrap();
    assert!(page.contains("Google Cloud billing"));
    assert!(page.contains("Langfuse"));
    assert!(page.contains("USD 0.030000"));
    assert!(page.contains("LangSmith"));
    assert!(page.contains("USD 0.040000"));
    assert!(page.contains("default-src 'none'"));
    assert!(!page.contains("synthetic-test-key"));
    assert!(!cli(&root.0, &["sync"], "no\n").status.success());
    git(&root.0, &["commit", "--allow-empty", "-qm", "new revision"]);
    assert!(!cli(&root.0, &["connector", "status"], "").status.success());
}
