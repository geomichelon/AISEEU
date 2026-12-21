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
        .env("OPENAI_ADMIN_KEY", "synthetic-openai-administration-key")
        .env("REPLICATE_API_TOKEN", "synthetic-replicate-key")
        .env(
            "ANTHROPIC_ANALYTICS_KEY",
            "synthetic-anthropic-administration-key",
        )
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
    let openai = cli(&root.0, &["connect"], "5\nproj_fixture\n1\n");
    assert!(openai.status.success());
    let cfg: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.0.join(".aiseeu/connector-openai.json")).unwrap(),
    )
    .unwrap();
    assert!(
        !cfg.to_string()
            .contains("synthetic-openai-administration-key")
    );
    assert!(
        cli(&root.0, &["connector", "test", "openai"], "")
            .status
            .success()
    );
    assert!(
        !cli(&root.0, &["sync", "openai", "--hours", "1"], "")
            .status
            .success()
    );
    let snapshot = serde_json::json!({"schema":"aiseeu.native-openai.v1","project":cfg["project"],"revision":cfg["revision"],"export":{
        "schema":"aiseeu-openai-billing-v1","openai_project":"proj_fixture","currency":"USD","start_ms":86400000,"end_ms":172800000,"snapshot_ms":172800000,
        "costs":[{"line_item":"fixture cost","reported_micros":"250000"}],
        "completions_usage":[{"model":"fixture-model","num_model_requests":4,"input_tokens":100,"output_tokens":50,"input_cached_tokens":null}]
    }});
    fs::write(
        root.0
            .join(".aiseeu/openai-00000000000172800000-00000000000172800000.json"),
        snapshot.to_string(),
    )
    .unwrap();
    let report = cli(&root.0, &["connector", "report", "openai"], "");
    assert!(report.status.success());
    assert!(String::from_utf8_lossy(&report.stdout).contains("0.250000"));
    let messages = [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_costs","arguments":{"source":"openai"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"compare_models","arguments":{"source":"openai-usage"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_performance","arguments":{"source":"openai-usage"}}}),
    ];
    let input = messages
        .iter()
        .map(|v| format!("{v}\n"))
        .collect::<String>();
    let mcp = cli(&root.0, &["mcp", "serve"], &input);
    assert!(mcp.status.success());
    let raw = String::from_utf8_lossy(&mcp.stdout);
    let replies: Vec<serde_json::Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let data = |i: usize| {
        serde_json::from_str::<serde_json::Value>(
            replies[i]["result"]["content"][0]["text"].as_str().unwrap(),
        )
        .unwrap()
    };
    assert_eq!(data(1)["rows"][0][2], "0.250000");
    assert_eq!(data(2)["rows"][0][0], "fixture-model");
    assert_eq!(data(3)["view_status"], "not_available");
    assert!(!raw.contains("synthetic-openai-administration-key"));
    let anthropic = cli(&root.0, &["connect"], "6\nwrkspc_fixture\n1\n");
    assert!(anthropic.status.success());
    let cfg: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.0.join(".aiseeu/connector-anthropic.json")).unwrap(),
    )
    .unwrap();
    assert!(
        !cfg.to_string()
            .contains("synthetic-anthropic-administration-key")
    );
    assert!(
        cli(&root.0, &["connector", "test", "anthropic"], "")
            .status
            .success()
    );
    assert!(
        !cli(&root.0, &["sync", "anthropic", "--hours", "1"], "")
            .status
            .success()
    );
    let snapshot = serde_json::json!({"schema":"aiseeu.native-anthropic.v1","project":cfg["project"],"revision":cfg["revision"],"export":{
        "schema":"aiseeu-anthropic-billing-v1","workspace":"wrkspc_fixture","currency":"USD","start_ms":1767225600000u64,"end_ms":1767312000000u64,"snapshot_ms":1767398400000u64,"cost_refreshed_ms":1767312000000u64,"usage_refreshed_ms":1767312000000u64,
        "costs":[{"model":"fixture-claude","cost_type":"tokens","token_type":"input","reported_micros":"350000"}],
        "usage":[{"model":"fixture-claude","requests":3,"uncached_input_tokens":100,"cache_read_input_tokens":50,"output_tokens":70,"total_tokens":220,"ephemeral_1h_input_tokens":null,"ephemeral_5m_input_tokens":0}]
    }});
    fs::write(
        root.0
            .join(".aiseeu/anthropic-00000001767312000000-00000001767398400000.json"),
        snapshot.to_string(),
    )
    .unwrap();
    let report = cli(&root.0, &["connector", "report", "anthropic"], "");
    assert!(report.status.success());
    assert!(String::from_utf8_lossy(&report.stdout).contains("0.350000"));
    let messages = [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_costs","arguments":{"source":"anthropic"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"compare_models","arguments":{"source":"anthropic-usage"}}}),
    ];
    let input = messages
        .iter()
        .map(|v| format!("{v}\n"))
        .collect::<String>();
    let mcp = cli(&root.0, &["mcp", "serve"], &input);
    assert!(mcp.status.success());
    let raw = String::from_utf8_lossy(&mcp.stdout);
    let replies: Vec<serde_json::Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let data = |i: usize| {
        serde_json::from_str::<serde_json::Value>(
            replies[i]["result"]["content"][0]["text"].as_str().unwrap(),
        )
        .unwrap()
    };
    assert_eq!(data(1)["rows"][0][4], "0.350000");
    assert_eq!(data(2)["rows"][0][0], "fixture-claude");
    assert!(!raw.contains("synthetic-anthropic-administration-key"));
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
    assert!(output.contains("0.250000"));
    assert!(output.contains("fixture-model"));
    assert!(output.contains("fixture-claude"));
    assert!(output.contains("0.350000"));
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
    assert!(page.contains("0.250000"));
    assert!(page.contains("fixture-model"));
    assert!(page.contains("fixture-claude"));
    assert!(page.contains("0.350000"));
    assert!(page.contains("default-src 'none'"));
    assert!(!page.contains("synthetic-test-key"));
    assert!(!cli(&root.0, &["sync"], "no\n").status.success());
    git(&root.0, &["commit", "--allow-empty", "-qm", "new revision"]);
    assert!(!cli(&root.0, &["connector", "status"], "").status.success());
}

#[test]
fn replicate_selected_predictions_are_local_and_scoped() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Temp(std::env::temp_dir().join(format!(
        "aiseeu-replicate-{}-{stamp}",
        std::process::id()
    )));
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
    let id = "syntheticprediction123";
    let added = cli(&root.0, &["connect", "replicate"], &format!("{id}\n"));
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let cfg: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.0.join(".aiseeu/connector-replicate.json")).unwrap(),
    )
    .unwrap();
    assert!(!cfg.to_string().contains("synthetic-replicate-key"));
    assert!(
        cli(&root.0, &["connector", "test", "replicate"], "")
            .status
            .success()
    );
    let snapshot = serde_json::json!({
        "schema":"aiseeu-replicate-predictions-v1","project":cfg["project"],"revision":cfg["revision"],
        "snapshot_ms":4000,
        "predictions":[{"id":id,"model":"fixture/image","version":"abc","status":"succeeded",
            "created_ms":1000,"started_ms":2000,"completed_ms":3000,
            "predict_us":1000000,"total_us":2000000,"billing_mode":"unknown","output_units":null}]
    });
    let path = root
        .0
        .join(".aiseeu/replicate-00000000000000004000-00000000000000004000.json");
    fs::write(&path, snapshot.to_string()).unwrap();
    let report = cli(&root.0, &["connector", "report", "replicate"], "");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let output = String::from_utf8_lossy(&report.stdout);
    assert!(output.contains("fixture/image"));
    assert!(output.contains("1000000"));
    assert!(output.contains("unknown"));
    let mut outside = snapshot;
    outside["predictions"][0]["id"] = serde_json::json!("unapprovedprediction123");
    fs::write(path, outside.to_string()).unwrap();
    assert!(
        !cli(&root.0, &["connector", "report", "replicate"], "")
            .status
            .success()
    );
}
