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
        .env("CLOUDFLARE_API_TOKEN", "synthetic-cloudflare-token")
        .env("DD_APP_KEY", "synthetic-test-app-key")
        .env("AISEEU_GOOGLE_ACCESS_TOKEN", "synthetic-token")
        .env("LANGFUSE_SECRET_KEY", "synthetic-langfuse-key")
        .env("LANGSMITH_API_KEY", "synthetic-langsmith-key")
        .env("OPENAI_ADMIN_KEY", "synthetic-openai-administration-key")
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
fn reviewed_manifest_and_cloudflare_share_local_evidence() {
    use serde_json::{Value, json};
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        Temp(std::env::temp_dir().join(format!("aiseeu-builder-{}-{stamp}", std::process::id())));
    fs::create_dir(&root.0).unwrap();
    git(&root.0, &["init", "-q"]);
    fs::write(root.0.join("README.md"), "fixture").unwrap();
    git(&root.0, &["add", "README.md"]);
    git(&root.0, &["commit", "-qm", "fixture"]);
    let revision = String::from_utf8(
        Command::new("git")
            .current_dir(&root.0)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_string();
    let run = |args: &[&str], input: &str| {
        let out = cli(&root.0, args, input);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    run(&["init", "--project", "northstar"], "");
    let mut manifest: Value = serde_json::from_str(&run(
        &["connector", "template", "custom-fixture", "https-json"],
        "",
    ))
    .unwrap();
    manifest["endpoint"] = json!("https://metrics.example.org/snapshot");
    fs::write(root.0.join("manifest.json"), manifest.to_string()).unwrap();
    run(&["connector", "validate", "manifest.json"], "");
    run(&["connector", "install", "manifest.json"], "");
    let registration = root.0.join(".aiseeu/builder-custom-fixture.json");
    assert!(!registration.exists());
    run(&["connector", "install", "manifest.json", "--apply"], "");
    assert!(registration.exists());
    assert!(
        !cli(
            &root.0,
            &["connector", "install", "manifest.json", "--apply"],
            ""
        )
        .status
        .success()
    );
    run(
        &["connect", "cloudflare"],
        "abcdef0123456789abcdef0123456789\nfixture\n1\nyes\n",
    );
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 3600
        * 3_600_000;
    let mut snapshot = json!({"schema":"aiseeu.connector-snapshot.v1","connector":"custom-fixture","project":"northstar","revision":revision,"start_ms":now-3_600_000,"end_ms":now,"sampling":"source_declared_complete","rows":[{"provider":"test","model":"fixture","requests":20,"failures":1,"p95_ms":1200,"input_tokens":null,"output_tokens":null,"estimated_usd_micros":"250000"}]});
    fs::write(root.0.join("snapshot.json"), snapshot.to_string()).unwrap();
    run(
        &[
            "connector",
            "ingest",
            "custom-fixture",
            "snapshot.json",
            "--apply",
        ],
        "",
    );
    snapshot["connector"] = json!("cloudflare");
    snapshot["sampling"] = json!("sampled");
    fs::write(root.0.join("snapshot.json"), snapshot.to_string()).unwrap();
    assert!(
        !cli(
            &root.0,
            &[
                "connector",
                "ingest",
                "cloudflare",
                "snapshot.json",
                "--apply"
            ],
            ""
        )
        .status
        .success()
    );
    snapshot["rows"][0]["failures"] = Value::Null;
    snapshot["rows"][0]["p95_ms"] = Value::Null;
    fs::write(root.0.join("snapshot.json"), snapshot.to_string()).unwrap();
    run(
        &[
            "connector",
            "ingest",
            "cloudflare",
            "snapshot.json",
            "--apply",
        ],
        "",
    );
    let result = run(&["analyze"], "");
    assert!(result.contains("cloudflare") && result.contains("custom-fixture"));
    assert!(run(&["billing", "estimate-replicate", "--help"], "").contains("Usage:"));
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"validate_connector","arguments":{"manifest":manifest}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_costs","arguments":{"source":"cloudflare"}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"get_connector_status","arguments":{"id":"custom-fixture"}}}),
        json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"get_connector_status","arguments":{"id":"local"}}}),
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"get_connector_status","arguments":{"id":"google"}}}),
    ];
    let input = requests
        .iter()
        .map(|r| format!("{r}\n"))
        .collect::<String>();
    let out = run(&["mcp", "serve"], &input);
    for id in [6, 7] {
        let reply = out
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|reply| reply["id"] == id)
            .unwrap();
        assert!(reply.get("error").is_none(), "{reply}");
        assert!(reply.get("result").is_some(), "{reply}");
    }
    assert!(out.contains("generate_connector_template"));
    assert!(out.contains("saved_snapshot"));
    assert!(out.contains("0.250000"));
    assert!(!out.contains("synthetic-cloudflare-token"));
}

#[test]
fn universal_connector_projects_without_network_and_shares_hub() {
    use serde_json::{Value, json};
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        Temp(std::env::temp_dir().join(format!("aiseeu-map-{}-{stamp}", std::process::id())));
    fs::create_dir(&root.0).unwrap();
    git(&root.0, &["init", "-q"]);
    fs::write(root.0.join("README.md"), "fixture").unwrap();
    git(&root.0, &["add", "README.md"]);
    git(&root.0, &["commit", "-qm", "fixture"]);
    let run = |args: &[&str], input: &str| {
        let out = cli(&root.0, args, input);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    run(&["init", "--project", "fixture"], "");
    let mut m: Value = serde_json::from_str(&run(
        &["connector", "template", "custom-media", "https-json-map"],
        "",
    ))
    .unwrap();
    m["endpoint"] = json!("https://fixture.example.com/events");
    m["mapping"]["output_images"] = json!("/images");
    m["mapping"]["estimated_usd_micros"] = json!("/cost_micros");
    let sample = json!({"start_ms":3600000,"end_ms":7200000,"pages":[{"data":[
        {"id":"a","project":"your-project","created_ms":4000000,"model":"image-model","status":"succeeded","latency_ms":42,"images":2,"cost_micros":30000,"prompt":"PRIVATE-DO-NOT-SAVE"}
    ]}]});
    fs::write(root.0.join("manifest.json"), m.to_string()).unwrap();
    fs::write(root.0.join("sample.json"), sample.to_string()).unwrap();
    let preview = run(
        &["connector", "preview", "manifest.json", "sample.json"],
        "",
    );
    assert!(preview.contains("output_images"));
    assert!(!preview.contains("PRIVATE-DO-NOT-SAVE"));
    run(&["connector", "install", "manifest.json", "--apply"], "");
    run(
        &[
            "connector",
            "ingest-sample",
            "custom-media",
            "sample.json",
            "--apply",
        ],
        "",
    );
    let hub = run(&["connector", "hub", "--json"], "");
    assert!(hub.contains("custom-media"));
    assert!(hub.contains("saved_snapshot"));
    let history: Value =
        serde_json::from_str(&run(&["connector", "history", "custom-media"], "")).unwrap();
    assert_eq!(history["entries"][0]["origin"], "owner_sample");
    assert_eq!(history["entries"][0]["model_groups"], 1);
    let report = run(&["connector", "report", "custom-media"], "");
    assert!(report.contains("Output images: 2"));
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"preview_connector_mapping","arguments":{"manifest":m,"sample":sample}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_connector_hub","arguments":{}}})
    ].iter().map(Value::to_string).collect::<Vec<_>>().join("\n")+"\n";
    let output = run(&["mcp", "serve"], &requests);
    assert!(output.contains("output_images"));
    assert!(output.contains("custom-media"));
    assert!(!output.contains("PRIVATE-DO-NOT-SAVE"));
    let revision = String::from_utf8(
        Command::new("git")
            .current_dir(&root.0)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    fs::write(root.0.join("requirements.txt"), "openai==1.0.0\n").unwrap();
    git(&root.0, &["add", "requirements.txt"]);
    git(&root.0, &["commit", "-qm", "increment"]);
    let delta: Value = serde_json::from_str(&run(
        &["discover", "--since", revision.trim(), "--format", "json"],
        "",
    ))
    .unwrap();
    assert_eq!(delta["incremental"]["changed_paths"], 1);
    assert_eq!(delta["coverage"]["go_complete"], false);
    assert!(delta["configure_command"].is_null());
}
