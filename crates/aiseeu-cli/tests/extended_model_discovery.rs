// SPDX-License-Identifier: Apache-2.0
//! A7-01 offline contracts over real committed Git objects.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Repo(PathBuf);
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Repo {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "aiseeu-a701-{}-{}-{}",
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let repo = Self(root);
        repo.git(&["init", "-q", "--template="]);
        repo.write("gateway.py", "model = 'gpt-4o'\n");
        repo
    }
    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git")
            .current_dir(&self.0)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success());
        String::from_utf8(o.stdout).unwrap().trim().into()
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    }
    fn commit(&self) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "-qm", "fixture"]);
        self.git(&["rev-parse", "HEAD"])
    }
    fn cli(&self, args: &[&str]) -> Output {
        let o = Command::new(env!("CARGO_BIN_EXE_aiseeu"))
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("AISEEU_KEYCHAIN", "0")
            .args(args)
            .output()
            .unwrap();
        for bytes in [&o.stdout, &o.stderr] {
            for private in [
                "PRIVATE_SENTINEL",
                "hidden-alias",
                "api_key",
                "example.invalid",
                "ft:custom-id",
            ] {
                assert!(!String::from_utf8_lossy(bytes).contains(private));
            }
        }
        o
    }
    fn init(&self) {
        assert!(self.cli(&["init", "--project", "pilot"]).status.success())
    }
    fn report(&self, args: &[&str]) -> Value {
        let o = self.cli(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn discover(&self, args: &[&str]) -> Value {
        let mut cmd = vec!["discover", "--format", "json"];
        cmd.extend(args);
        self.report(&cmd)["model_discovery"]["configuration"].take()
    }
}
fn generic(provider: &str, model: &str) -> String {
    json!({"schema":"aiseeu.models.v1","models":[{"provider":provider,"model":model}]}).to_string()
}
fn route(alias: &str, model: &str) -> Value {
    json!({"model_name":alias,"litellm_params":{"model":model}})
}
#[test]
fn committed_declarations_retain_identity_modality_and_blob_only() {
    let r = Repo::new();
    let modalities = [
        ("text", "gpt-4o"),
        ("video", "sora-2"),
        ("image", "gpt-image-1"),
        ("embedding", "text-embedding-3-small"),
        ("audio", "whisper-1"),
    ];
    let entries = modalities
        .iter()
        .map(|(m, id)| json!({"provider":"openai","model":id,"modality":m}))
        .collect::<Vec<_>>();
    r.write(
        "aiseeu-models.json",
        &json!({"schema":"aiseeu.models.v1","models":entries}).to_string(),
    );
    r.write(
        "config/litellm.yaml",
        "model_list:\n  - model_name: chat\n    litellm_params:\n      model: openai/gpt-4o-mini\n",
    );
    let revision = r.commit();
    let blob = r.git(&["rev-parse", "HEAD:aiseeu-models.json"]);
    r.write("aiseeu-models.json", &generic("openai", "gpt-5"));
    r.write(
        "litellm.json",
        &json!({"model_list":[route("chat","openai/gpt-5")]}).to_string(),
    );
    let d = r.discover(&[]);
    assert_eq!(d["revision"], revision);
    assert_eq!(d["coverage"]["partial"], false);
    let rows = d["references"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    for (i, (mode, id)) in modalities.iter().enumerate() {
        let row = &rows[i];
        assert_eq!(row["entry"], i);
        assert_eq!(row["blob"], blob);
        assert_eq!(row["provider_hint"], "openai");
        assert_eq!(row["model"], *id);
        assert_eq!(row["modality"], *mode);
        assert_eq!(row["modality_source"], "declared_metadata");
        assert_eq!(row["kind"], "committed_configuration");
    }
    let gateway = &rows[5];
    assert_eq!(gateway["kind"], "gateway_candidate");
    assert_eq!(gateway["alias"], "chat");
    assert_eq!(gateway["model"], "gpt-4o-mini");
    assert_eq!(gateway["modality"], "unknown");
}
#[test]
fn aliases_with_multiple_targets_dynamic_bindings_weights_or_fallbacks_never_choose_a_target() {
    let r = Repo::new();
    let mut weighted = route("chat", "openai/gpt-4o");
    weighted["litellm_params"]["weight"] = json!(2);
    r.write("litellm.json",&json!({"model_list":[route("hidden-alias","openai/gpt-4o"),route("hidden-alias","openai/PRIVATE_SENTINEL"),route("default","os.environ/PRIVATE_SENTINEL"),weighted]}).to_string());
    r.write(
        "config/litellm.json",
        &json!({"model_list":[route("video","openai/sora-2")],"fallbacks":[{"video":["chat"]}]})
            .to_string(),
    );
    r.commit();
    let d = r.discover(&[]);
    assert_eq!(d["coverage"]["ambiguous"], 4);
    assert_eq!(d["coverage"]["unresolved"], 1);
    assert!(
        d["references"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["provider_hint"].is_null() && v["model"].is_null())
    );
}
#[test]
fn unsupported_controls_secrets_and_malformed_or_excessive_documents_fail_closed() {
    let r = Repo::new();
    let inputs = [
        (
            "litellm.yml",
            "model_list:\n  - model_name: chat\n    litellm_params:\n      model: !include PRIVATE_SENTINEL",
        ),
        (
            "litellm.json",
            r#"{"model_list":[{"model_name":"chat","litellm_params":{"model":"openai/gpt-4o","api_key":"PRIVATE_SENTINEL","api_base":"https://example.invalid"}}]}"#,
        ),
        (
            "aiseeu-models.json",
            r#"{"schema":"aiseeu.models.v1","models":[{"provider":"openai","model":"gpt-4o","model":"PRIVATE_SENTINEL"}]}"#,
        ),
        (
            "config/aiseeu-models.yml",
            "schema: aiseeu.models.v1\nmodels:\n  - model: &demo gpt-4o\n    provider: openai",
        ),
        (
            "config/litellm.yaml",
            "model_list:\n  - import: https://example.invalid",
        ),
        ("config/litellm.json", "{malformed"),
    ];
    for (path, s) in inputs {
        r.write(path, s);
    }
    r.write("config/aiseeu-models.json", &" ".repeat(32769));
    r.write(
        "aiseeu-models.yaml",
        &format!(
            "schema: aiseeu.models.v1\nmodels:\n{}",
            "  - provider: openai\n    model: gpt-4o\n".repeat(33)
        ),
    );
    r.write(".env", &generic("openai", "gpt-5"));
    r.write("secrets/aiseeu-models.json", &generic("openai", "gpt-5"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(".env", r.0.join("litellm.yaml")).unwrap();
    r.commit();
    let d = r.discover(&[]);
    assert_eq!(d["coverage"]["partial"], true);
    assert_eq!(d["coverage"]["unsupported_files"], 8);
    #[cfg(unix)]
    assert_eq!(d["coverage"]["skipped_entries"], 1);
    assert_eq!(d["references"], json!([]));
}
#[cfg(unix)]
#[test]
fn reviewed_private_ids_are_redacted_scoped_and_never_cached() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new();
    r.write("aiseeu-models.json", &generic("openai", "ft:custom-id"));
    let revision = r.commit();
    r.init();
    let path = ".aiseeu/model-map.json";
    let hash = format!("{:x}", Sha256::digest(b"openai/ft:custom-id"));
    let mut map = json!({"schema":"aiseeu.model-map.v1","project":"pilot","revision":revision,
        "owner_reviewed":true,"models":[{"provider":"openai","identity_sha256":hash},{"provider":"google","identity_sha256":"a".repeat(64)}]});
    r.write(path, &map.to_string());
    fs::set_permissions(r.0.join(path), fs::Permissions::from_mode(0o600)).unwrap();
    let d = r.discover(&["--model-map", path, "--write-checkpoint"]);
    let references = d["references"].as_array().unwrap();
    assert_eq!(references.len(), 1);
    assert!(references.iter().all(|r| r["assertion_index"] != 2));
    assert!(!d.to_string().contains(&"a".repeat(64)));
    let row = &references[0];
    assert_eq!(row["provider_hint"], "openai");
    assert_eq!(row["status"], "reviewed_custom_identity");
    assert_eq!(row["assertion_index"], 1);
    assert!(row["model"].is_null() && !d.to_string().contains(&hash));
    let stored = fs::read_to_string(r.0.join(".aiseeu/discovery-checkpoint.json")).unwrap();
    assert!(
        !stored.contains(&hash)
            && !stored.contains(&"a".repeat(64))
            && !stored.contains("ft:custom-id")
            && !stored.contains("reviewed_custom_identity")
    );
    assert_eq!(
        r.discover(&["--checkpoint"])["references"][0]["status"],
        "unresolved"
    );
    map["models"][0]["identity_sha256"] = json!("b".repeat(64));
    r.write(path, &map.to_string());
    let changed = r.discover(&["--checkpoint", "--model-map", path]);
    assert_eq!(changed, r.discover(&["--model-map", path]));
    assert_eq!(changed["references"][0]["status"], "unresolved");
    for (key, bad) in [
        ("project", json!("other")),
        ("owner_reviewed", json!(false)),
        ("revision", json!("a".repeat(40))),
        ("api_key", json!("PRIVATE_SENTINEL")),
    ] {
        let mut v = map.clone();
        v[key] = bad;
        r.write(path, &v.to_string());
        assert!(!r.cli(&["discover", "--model-map", path]).status.success());
    }
    let duplicate = map.to_string().replacen('{', r#"{"project":"pilot","#, 1);
    for invalid in [duplicate, " ".repeat(8193)] {
        r.write(path, &invalid);
        assert!(!r.cli(&["discover", "--model-map", path]).status.success());
    }
    r.write(path, &map.to_string());
    fs::set_permissions(r.0.join(path), fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!r.cli(&["discover", "--model-map", path]).status.success());
    fs::set_permissions(r.0.join(path), fs::Permissions::from_mode(0o600)).unwrap();
    fs::rename(r.0.join(path), r.0.join("saved")).unwrap();
    std::os::unix::fs::symlink("../saved", r.0.join(path)).unwrap();
    assert!(!r.cli(&["discover", "--model-map", path]).status.success());
    assert!(
        !r.cli(&["models", "correlate", "--model-map", ".env"])
            .status
            .success()
    );
}
#[test]
fn full_and_checkpoint_scans_agree_after_config_policy_rename_and_deletion() {
    let r = Repo::new();
    r.write("aiseeu-models.json", &generic("openai", "gpt-4o"));
    r.commit();
    r.init();
    let check = || {
        let incremental = r.report(&["discover", "--write-checkpoint", "--format", "json"]);
        let full = r.report(&["discover", "--format", "json"]);
        assert_eq!(incremental["model_discovery"], full["model_discovery"]);
        incremental
    };
    check();
    r.write("aiseeu-models.json", &generic("google", "gemini-2.5-flash"));
    r.commit();
    let d = check();
    assert_eq!(
        d["model_discovery"]["configuration"]["references"][0]["model"],
        "gemini-2.5-flash"
    );
    assert_eq!(d["checkpoint"]["reused_entries"], 1);
    fs::create_dir(r.0.join("config")).unwrap();
    fs::rename(
        r.0.join("aiseeu-models.json"),
        r.0.join("config/aiseeu-models.json"),
    )
    .unwrap();
    r.commit();
    assert_eq!(
        check()["model_discovery"]["configuration"]["references"][0]["file"],
        "config/aiseeu-models.json"
    );
    let path = ".aiseeu/discovery-checkpoint.json";
    let mut saved: Value = serde_json::from_slice(&fs::read(r.0.join(path)).unwrap()).unwrap();
    saved["rules"] = json!("old-policy");
    r.write(path, &saved.to_string());
    assert_eq!(check()["checkpoint"]["status"], "fallback_full");
    fs::remove_file(r.0.join("config/aiseeu-models.json")).unwrap();
    r.commit();
    assert_eq!(
        check()["model_discovery"]["configuration"]["references"],
        json!([])
    );
}
#[test]
fn configured_identity_is_distinct_from_listing_and_observation() {
    let r = Repo::new();
    r.write("aiseeu-models.json", &generic("openai", "sora-2"));
    let revision = r.commit();
    r.init();
    let catalog = json!({"schema":"aiseeu.provider-model-catalog.v1","project":"pilot","revision":revision,
        "captured_at":"2026-12-23T00:00:00Z","models":[{"provider":"openai","model":"sora-2"}]});
    r.write("catalog.json", &catalog.to_string());
    let report = r.report(&["models", "correlate", "--catalog", "catalog.json"]);
    let row = report["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["model"] == "sora-2")
        .unwrap();
    assert_eq!(row["catalog_status"], "listed_in_snapshot");
    assert_eq!(row["correlation"], "no_identity_match");
    assert_eq!(row["observed_sources"], json!([]));
    assert_eq!(row["references"], json!([]));
    assert_eq!(
        row["configuration_references"][0]["kind"],
        "committed_configuration"
    );
    assert!(
        report["models"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|m| m["references"].as_array().unwrap())
            .all(|r| r["line"].is_u64())
    );
}

#[test]
fn checkpoint_recomputes_aliases_across_unsupported_modified_and_deleted_gateway_files() {
    let r = Repo::new();
    r.write("aiseeu-models.json", &generic("openai", "sora-2"));
    r.write(
        "litellm.json",
        &json!({"model_list":[route("chat","openai/gpt-4o-mini")]}).to_string(),
    );
    let base = r.commit();
    r.init();
    let check = || {
        let delta = r.discover(&["--write-checkpoint"]);
        assert_eq!(delta, r.discover(&[]));
        let rows = delta["references"].as_array().unwrap();
        assert_eq!(rows[0]["model"], "sora-2");
        rows.iter()
            .find(|r| r["file"] == "litellm.json")
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(check()["model"], "gpt-4o-mini");
    let mut other = route("chat", "openai/gpt-4o");
    r.write(
        "config/litellm.json",
        &json!({"model_list":[other]}).to_string(),
    );
    r.commit();
    assert_eq!(check()["status"], "ambiguous");
    assert!(
        r.discover(&[])["references"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "gateway_candidate")
            .all(|r| r["model"].is_null())
    );
    other["litellm_params"]["api_key"] = json!("PRIVATE_SENTINEL");
    r.write(
        "config/litellm.json",
        &json!({"model_list":[other]}).to_string(),
    );
    r.commit();
    let hidden = check();
    assert_eq!(hidden["status"], "ambiguous");
    assert!(hidden["model"].is_null());
    fs::remove_file(r.0.join("config/litellm.json")).unwrap();
    r.write(
        "litellm.json",
        &json!({"model_list":[route("chat","google/gemini-2.5-flash")]}).to_string(),
    );
    r.commit();
    assert_eq!(check()["model"], "gemini-2.5-flash");
    let since = r.report(&["discover", "--since", &base, "--format", "json"]);
    assert_eq!(
        since["model_discovery"]["configuration"]["references"][0]["status"],
        "ambiguous"
    );
    fs::remove_file(r.0.join("litellm.json")).unwrap();
    r.commit();
    assert!(check().is_null());
}

#[test]
fn bounded_projection_marks_truncation_explicitly() {
    let r = Repo::new();
    let entries = vec![json!({"provider":"openai","model":"gpt-4o"}); 32];
    for prefix in ["", "config/"] {
        r.write(
            &format!("{prefix}aiseeu-models.json"),
            &json!({"schema":"aiseeu.models.v1","models":entries}).to_string(),
        );
        for ext in ["yml", "yaml"] {
            r.write(
                &format!("{prefix}aiseeu-models.{ext}"),
                &format!(
                    "schema: aiseeu.models.v1\nmodels:\n{}",
                    "  - provider: openai\n    model: gpt-4o\n".repeat(32)
                ),
            );
        }
    }
    r.commit();
    let data = r.discover(&[]);
    assert_eq!(data["coverage"]["attempted_files"], 6);
    assert_eq!(data["coverage"]["truncated"], true);
    assert_eq!(data["coverage"]["partial"], true);
    assert_eq!(data["references"].as_array().unwrap().len(), 128);
}
