"""SPDX-License-Identifier: Apache-2.0
Native onboarding smoke: no credentials, no real client registration, no inference.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from smoke_code import git
from smoke_otlp import run_receiver


def main():
    source = Path.cwd()
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    with tempfile.TemporaryDirectory(prefix="aiseeu onboarding ") as tmp:
        root = Path(tmp)
        repo = root / "existing project"
        repo.mkdir()
        git(repo, "init", "-q", "--template=")
        (repo / "retry.go").write_bytes((source / "examples/go/retry.go").read_bytes())
        (repo / "go.mod").write_text("module example.invalid/pilot\nrequire go.opentelemetry.io/otel v1.0.0\n")
        (repo / "package.json").write_text('{"dependencies":{"openai":"1","@google/genai":"1","dd-trace":"1","langfuse":"1","not-anthropic":"1"}}')
        (repo / ".env").write_text("DO_NOT_EMIT_SECRET=private-test-value")
        git(repo, "add", "retry.go", "go.mod", "package.json", ".env")
        git(repo, "commit", "-qm", "existing synthetic project")
        revision = git(repo, "rev-parse", "HEAD")
        before = (repo / "retry.go").read_bytes()

        def run(*args, ok=True, cwd=repo, env=None, **kwargs):
            out = subprocess.run([str(binary), *args], cwd=cwd, env=env,
                                 capture_output=True, text=True, timeout=15, **kwargs)
            assert (out.returncode == 0) == ok, (args, out.stdout, out.stderr)
            return out

        ws = repo / ".aiseeu"
        raw = run("discover", "--format", "json").stdout
        discovery = json.loads(raw)
        assert discovery["revision"] == revision
        assert discovery["coverage"]["go_complete"]
        assert discovery["configure_command"] == ["aiseeu", "configure", "--callsite", "generate", "--file", "retry.go"]
        names = {item["integration"] for item in discovery["integrations"]}
        assert {"gemini", "openai", "opentelemetry", "datadog", "langfuse"} <= names
        assert "anthropic" not in names
        assert "private-test-value" not in raw
        assert not ws.exists()
        assert "Dry run only" in run("onboard", "--project", "pilot").stdout
        assert not ws.exists()
        initialized = run("onboard", "--project", "pilot", "--apply").stdout
        assert "OpenTelemetry dependency hint: detected" in initialized
        assert 'callsite = "generate"' in (ws / "config.toml").read_text()
        assert not (ws / "pricing.catalog").exists()
        assert (ws / "telemetry.sqlite").is_file()
        initial = (ws / "config.toml").read_bytes()
        run("init", "--project", "other", ok=False)
        run("onboard", "--project", "other", "--apply", ok=False)
        assert (ws / "config.toml").read_bytes() == initial
        run("doctor", ok=False)
        def mcp_calls(calls):
            requests = [
                {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                    "protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "fixture", "version": "1"}}},
                {"jsonrpc": "2.0", "method": "notifications/initialized"},
                {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
            ]
            for i, (name, args) in enumerate(calls, 3):
                requests.append({"jsonrpc": "2.0", "id": i, "method": "tools/call",
                                 "params": {"name": name, "arguments": args}})
            out = run("mcp", "serve", input="".join(json.dumps(x) + "\n" for x in requests))
            return {r["id"]: r for r in map(json.loads, out.stdout.splitlines())}

        def payload(replies, i):
            return json.loads(replies[i]["result"]["content"][0]["text"])

        empty = mcp_calls([("get_project_overview", {}), ("get_findings", {}),
                           ("get_report", {"format": "json"}), ("get_costs", {"source": "unknown"})])
        assert len(empty[2]["result"]["tools"]) == 28
        assert payload(empty, 3)["code_analysis_status"] == "unavailable"
        assert payload(empty, 4)["status"] == "unavailable"
        assert empty[5]["result"]["isError"]
        assert empty[6]["error"]["code"] == -32602
        assert "Dry run only" in run("integrate", "claude").stdout
        run("configure", "--callsite", "generate", "--file", "../retry.go", ok=False)
        assert (ws / "config.toml").read_bytes() == initial
        run("configure", "--callsite", "generate", "--file", "retry.go")
        (ws / "pricing.catalog").write_bytes((source / "examples/pricing/synthetic.catalog").read_bytes())
        run_receiver(ws / "telemetry.sqlite", revision=revision, retry_pair=True)
        pending = mcp_calls([("get_recommendation_review", {}), ("get_callsite_inventory", {"path": "/tmp"})])
        assert payload(pending, 3)["status"] == "not_prepared"
        assert pending[4]["error"]["code"] == -32602
        run("intelligence", "prepare", "--file", "retry.go", ok=False)
        run("intelligence", "prepare", "--file", "retry.go", "--apply")
        saved = ws / "intelligence.snapshot.json"
        saved_bytes = saved.read_bytes()
        assert "private-test-value" not in saved_bytes.decode()
        run("intelligence", "prepare", "--file", "retry.go", "--apply", ok=False)
        assert saved.read_bytes() == saved_bytes
        prepared = mcp_calls([("get_callsite_inventory", {}), ("get_model_intelligence", {}),
                              ("get_recommendation_review", {}), ("get_recommendation_validation", {}),
                              ("get_callsite_inventory", {"limit": 51})])
        assert payload(prepared, 3)["status"] == "owner_prepared_snapshot"
        assert payload(prepared, 3)["rows"][0][0] == "generate"
        assert payload(prepared, 3)["coverage"][2] == 2
        assert payload(prepared, 5)["rows"][0][1] == "inspect_confirmed_retries"
        assert payload(prepared, 6)["status"] == "prepared_empty"
        assert prepared[7]["error"]["code"] == -32602
        # Wrong revision on a saved projection must never be exposed.
        tampered = json.loads(saved_bytes)
        tampered["scope"]["revision"] = "a" * 40
        saved.write_text(json.dumps(tampered))
        assert payload(mcp_calls([("get_callsite_inventory", {})]), 3)["status"] == "not_prepared"
        saved.write_bytes(saved_bytes)
        assert "READY" in run("doctor").stdout
        overview = run("analyze").stdout
        assert "Retry-cost" in overview or "Finding" in overview
        assert "2 observed attempts" in overview
        assert "USD 0.200004" in overview
        # The user never edits JSON. This fixture is a contributor-only saved provider response.
        run("connect", "google", input="query-project\nfixture\nquery-project.billing.approved\nUS\nfixture-service\n10000000\n")
        row = dict(schema="aiseeu-bigquery-billing-v1", cloud_project="fixture",
                   service="fixture-service", sku="fixture-sku", currency="USD",
                   start_ms="1000", end_ms="3000", snapshot_ms="4000",
                   before_credits_micros="250000", credits_micros="-10000", source_rows="2")
        (ws / "google-billing-00000000000000001000-00000000000000003000.json").write_text(json.dumps([row]))
        overview = run("analyze").stdout
        assert "Net: 0.240000" in overview
        assert "USD 0.200004" in overview
        assert "0.440004" not in overview
        assert "No cross-source totals" in overview
        run("dashboard", "--no-open")
        dashboards = list(ws.glob("dashboard-*.html"))
        assert len(dashboards) == 1
        page = dashboards[0].read_text()
        assert "0.240000" in page and "0.200004" in page
        assert "0.440004" not in page
        assert "default-src 'none'" in page
        assert "connect-src 'none'" in page and "AI Model Registry" in page
        assert "Add connector" in page and 'id="download-draft"' in page
        import base64
        import re
        script = re.search(r"<script>(.*?)</script>", page, re.S).group(1)
        digest_js = base64.b64encode(hashlib.sha256(script.encode()).digest()).decode()
        assert f"script-src 'sha256-{digest_js}'" in page
        registry = payload(mcp_calls([("get_model_registry", {"limit": 1})]), 3)
        assert registry["schema_version"] == "aiseeu.model-registry.v1"
        assert registry["total"] >= 1 and len(registry["rows"]) == 1
        assert registry["rows"][0][1] == "local"
        assert "Google Cloud billing" not in str(registry["rows"])
        if os.name == "posix":
            assert dashboards[0].stat().st_mode & 0o077 == 0
        raw = run("report", "--format", "json").stdout
        report = json.loads(raw)
        assert report["finding"]["known_cost_usd_micros"] == "200004"
        assert report["finding"]["known_retry_cost_usd_micros"] == "100002"
        assert report["finding"]["verified_savings_usd_micros"] is None
        digest = hashlib.sha256((ws / "telemetry.sqlite").read_bytes()).hexdigest()
        requests = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "fixture", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
             "params": {"name": "get_report", "arguments": {"format": "json"}}},
        ]
        mcp = run("mcp", "serve", "--repo", str(repo), cwd=root,
                  input="".join(json.dumps(x) + "\n" for x in requests))
        replies = [json.loads(row) for row in mcp.stdout.splitlines()]
        assert json.loads(replies[-1]["result"]["content"][0]["text"]) == report
        assert "Dry run only" in run("integrate", "claude").stdout
        assert "Dry run only" in run("integrate", "codex").stdout
        unified = mcp_calls([
            ("get_project_overview", {}), ("get_costs", {"source": "google"}),
            ("get_costs", {"source": "local", "limit": 1}),
            ("get_performance", {"source": "local"}),
            ("compare_models", {"source": "google"}),
            ("get_recommendations", {}), ("get_code_analysis", {}),
            ("get_source_metrics", {"source": "langsmith", "offset": 10001}),
            ("get_source_health", {}),
        ])
        summary = payload(unified, 3)
        assert {s["source"] for s in summary["sources"]} == {"local", "google", "datadog", "langfuse", "langsmith", "openai", "openai-usage", "anthropic", "anthropic-usage", "cloudflare", "replicate"}
        assert summary["code_analysis_status"] == "finding"
        assert "0.240000" in json.dumps(payload(unified, 4))
        assert "0.200004" in json.dumps(payload(unified, 5))
        assert "Estimated cost" not in payload(unified, 6)["columns"]
        assert payload(unified, 7)["view_status"] == "not_available"
        assert payload(unified, 8)["hypothesis"]
        assert payload(unified, 8)["verified_savings_usd_micros"] is None
        assert payload(unified, 9)["code"]["path"] == "retry.go"
        assert unified[10]["error"]["code"] == -32602
        assert "No cross-source totals" in payload(unified, 11)["note"]
        assert "0.440004" not in json.dumps(unified)
        assert "private-test-value" not in json.dumps(unified)

        # Explicit --apply dispatches a local client command, not a model turn.
        fake = root / "bin"
        fake.mkdir()
        log = root / "client-args.json"
        client = fake / "claude"
        client.write_text("#!/usr/bin/env python3\nimport json,os,sys\n"
                          "if sys.argv[1:] == ['mcp','list']:\n"
                          " print(os.environ.get('FAKE_CONFLICT',''))\n"
                          "else:\n"
                          " open(os.environ['FAKE_LOG'],'w').write(json.dumps(sys.argv[1:]))\n")
        client.chmod(0o700)
        env = dict(os.environ, PATH=f"{fake}{os.pathsep}{os.environ['PATH']}", FAKE_LOG=str(log))
        run("integrate", "claude", "--apply", env=env)
        args = json.loads(log.read_text())
        assert args[:6] == ["mcp", "add", "--transport", "stdio", "--scope", "local"]
        assert args[-5:] == [str(binary), "mcp", "serve", "--repo", str(repo.resolve())]
        log.unlink()
        env["FAKE_CONFLICT"] = args[6]
        run("integrate", "claude", "--apply", env=env, ok=False)
        assert not log.exists()
        assert hashlib.sha256((ws / "telemetry.sqlite").read_bytes()).hexdigest() == digest
        assert (repo / "retry.go").read_bytes() == before
        assert git(repo, "status", "--porcelain") == ""

        # Revision changes cannot silently mix evidence across commits.
        (repo / "another.txt").write_text("new revision")
        git(repo, "add", "another.txt")
        git(repo, "commit", "-qm", "new revision")
        assert "HEAD differs" in run("doctor", ok=False).stderr
        run("mcp", "serve", ok=False)
        # New revision contains a duplicate marker; no automatic configuration.
        (repo / "duplicate.go").write_bytes(before)
        git(repo, "add", "duplicate.go")
        git(repo, "commit", "-qm", "ambiguous marker")
        ambiguous = json.loads(run("discover", "--format", "json").stdout)
        assert ambiguous["configure_command"] is None
        assert len(ambiguous["go_candidates"]) == 2
        for n in range(17):
            (repo / f"extra{n}.go").write_text("package fixture\n")
        git(repo, "add", ".")
        git(repo, "commit", "-qm", "partial discovery")
        partial = json.loads(run("discover", "--format", "json").stdout)
        assert partial["coverage"]["partial"]
        assert not partial["coverage"]["go_complete"]
        assert partial["configure_command"] is None
        assert (ws / "config.toml").read_bytes() == initial
        print("Onboarding discovery, local config, scoped reports/MCP, registration plan/conflict, and stale revision rejection passed.")

        # Advisor runs before initialization and reads committed source only.
        advisor_repo = root / "advisor project"
        advisor_repo.mkdir()
        git(advisor_repo, "init", "-q", "--template=")
        fixture = before.decode()
        unmarked = fixture.replace(
            "// aiseeu:callsite generate",
            '_, span := tracer.Start(ctx, "secret-span-name")\n'
            '        span.SetAttributes(attribute.String("aiseeu.project_id", "secret-value"), attribute.String("secret-key", "secret-payload"))',
        ).replace("cancel()", "span.End()\n        cancel()")
        (advisor_repo / "gateway.go").write_text(unmarked)
        (advisor_repo / "marked.go").write_text(fixture)
        (advisor_repo / "bad.go").symlink_to("gateway.go")
        git(advisor_repo, "add", ".")
        git(advisor_repo, "commit", "-qm", "advisor fixtures")
        advisor_revision = git(advisor_repo, "rev-parse", "HEAD")
        (advisor_repo / "gateway.go").write_text("package dirty")
        (advisor_repo / ".env").write_text("DO_NOT_EMIT=secret-untracked")
        dirty_status = git(advisor_repo, "status", "--porcelain")
        raw = run("instrument", "--preview", "--format", "json", cwd=advisor_repo).stdout
        plan = json.loads(raw)
        assert plan["schema"] == "aiseeu.instrumentation-plan.v1"
        assert plan["revision"] == advisor_revision
        assert plan["mode"] == "preview_only"
        assert not plan["coverage"]["repository_go_coverage_complete"]
        assert plan["coverage"]["skipped_unsupported_entries"] == 1
        sites = {item["file"]: item for item in plan["sites"]}
        assert sites["gateway.go"]["action"] == "review_marker_insertion"
        assert sites["gateway.go"]["suggested_marker"]
        assert sites["gateway.go"]["runtime_instrumentation"] == "unknown"
        assert sites["gateway.go"]["same_block_hints"]["start_selector"]
        assert sites["gateway.go"]["same_block_hints"]["end_selector"]
        assert sites["gateway.go"]["same_block_hints"]["allowlisted_attribute_keys"] == ["aiseeu.project_id"]
        assert "aiseeu.project_id" not in sites["gateway.go"]["required_key_hints_not_seen"]
        assert sites["marked.go"]["existing_marker"] == "generate"
        assert sites["marked.go"]["action"] == "review_existing_marker"
        assert "secret-" not in raw
        scoped = json.loads(run("instrument", "--preview", "--file", "gateway.go", "--format", "json", cwd=advisor_repo).stdout)
        assert scoped["coverage"]["complete_selected_scope"]
        assert not scoped["coverage"]["repository_go_coverage_complete"]
        assert len(scoped["sites"]) == 1
        assert "Claude Code or Codex" in run("instrument", "--preview", cwd=advisor_repo).stdout
        run("instrument", "--apply", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--file", "../gateway.go", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--file", "bad.go", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--file", "gateway.go", "--file", "gateway.go", cwd=advisor_repo, ok=False)
        assert git(advisor_repo, "status", "--porcelain") == dirty_status
        assert not (advisor_repo / ".aiseeu").exists()
        assert (advisor_repo / "gateway.go").read_text() == "package dirty"
        print("Instrumentation advisor preview, revision, scope, privacy and no-write checks passed.")

        # Mixed-language adapter registry, filtering, lexical-only status and privacy.
        examples = {
            "gateway.py": 'client.chat.completions.create(model="secret-python")\n',
            "gateway.ts": 'await client.responses.create({model: "secret-ts"});\n',
            "gateway.js": 'await client.messages.create({model: "secret-js"});\n',
            "Gateway.java": 'client.chat().completions().create(params);\n',
            "Gateway.swift": 'try await model.generateContent("secret-swift")\n',
            "Gateway.cs": 'await client.CompleteChatAsync(messages);\n',
            "blocked.ts": 'const s = `${client.responses.create(x)}`;\n',
            "View.tsx": '<div>unsupported JSX</div>\n',
        }
        for filename, code in examples.items():
            (advisor_repo / filename).write_text(code)
        (advisor_repo / "bad.py").symlink_to("gateway.py")
        git(advisor_repo, "add", *examples.keys(), "bad.py")
        git(advisor_repo, "commit", "-qm", "mixed language fixtures")
        (advisor_repo / "gateway.py").write_text("secret-dirty-python")
        (advisor_repo / "untracked.py").write_text("client.messages.create(x)")
        dirty_status = git(advisor_repo, "status", "--porcelain")
        raw = run("instrument", "--preview", "--format", "json", cwd=advisor_repo).stdout
        multi = json.loads(raw)
        languages = {s["language"] for s in multi["sites"]}
        assert languages == {"go", "python", "typescript", "javascript", "java", "swift", "csharp"}
        lex = [s for s in multi["sites"] if s["language"] != "go"]
        assert len(lex) == 6
        assert all(s["inspection_mode"] == "conservative_lexical" for s in lex)
        assert all(s["action"] == "review_language_instrumentation" for s in lex)
        assert all(s["same_block_hints"] is None and s["required_key_hints_not_seen"] is None
                   and s["suggested_marker"] is None and s["retry_syntax_hint"] is None for s in lex)
        assert all(s["runtime_instrumentation"] == "unknown" for s in lex)
        assert "blocked.ts" in multi["coverage"]["blocked_files"]
        assert multi["coverage"]["skipped_unsupported_entries"] >= 3
        assert not multi["coverage"]["repository_supported_coverage_complete"]
        assert "secret-" not in raw and "untracked.py" not in raw
        python = json.loads(run("instrument", "--preview", "--language", "python", "--format", "json", cwd=advisor_repo).stdout)
        assert python["coverage"]["language_filter"] == "python"
        assert len(python["sites"]) == 1 and python["sites"][0]["file"] == "gateway.py"
        java = json.loads(run("instrument", "--preview", "--file", "Gateway.java", "--format", "json", cwd=advisor_repo).stdout)
        assert java["coverage"]["complete_selected_scope"] and len(java["sites"]) == 1
        run("instrument", "--preview", "--language", "swift", "--file", "gateway.py", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--language", "kotlin", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--file", "bad.py", cwd=advisor_repo, ok=False)
        run("instrument", "--preview", "--file", "blocked.ts", cwd=advisor_repo, ok=False)
        ast_raw = run("instrument", "--preview", "--syntax", "tree-sitter", "--file", "gateway.py", "--format", "json", cwd=advisor_repo).stdout
        ast = json.loads(ast_raw)
        assert ast["non_go_syntax"] == "tree-sitter"
        assert len(ast["sites"]) == 1
        assert ast["sites"][0]["inspection_mode"] == "tree_sitter_review"
        assert ast["sites"][0]["same_block_hints"] is None
        assert "secret-" not in ast_raw
        inventory = json.loads(run("discover", "--format", "json", cwd=advisor_repo).stdout)
        assert set(inventory["instrumentation_languages"]) == languages
        assert git(advisor_repo, "status", "--porcelain") == dirty_status
        assert not (advisor_repo / ".aiseeu").exists()
        print("Mixed language adapter registry, filtering, committed-source isolation, privacy and coverage passed.")




def smoke_downloadable_examples():
    import zipfile
    repo = Path.cwd()
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    with tempfile.TemporaryDirectory(prefix="aiseeu example projects ") as tmp:
        root = Path(tmp)
        embedded = root / "embedded"
        extracted = root / "extracted"
        embedded.mkdir()
        extracted.mkdir()
        def run(cwd, *args, ok=True):
            result = subprocess.run([str(binary), *args], cwd=cwd, capture_output=True,
                                    text=True, timeout=30, env=dict(os.environ,
                                        CLOUDFLARE_API_TOKEN="fake-never-send"))
            assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
            return result.stdout + result.stderr

        cases = {
            "northstar-helpdesk": ["2 observed attempts", "USD 0.200004", "Private dashboard"],
            "northstar-cloud-metrics": ["custom-northstar", "cloudflare", "USD 0.250000", "Private dashboard"],
        }
        assert all(name in run(embedded, "examples") for name in cases)
        assert not list(embedded.iterdir())
        run(embedded, "example", "run", "../escape", ok=False)
        for name, expected in cases.items():
            # Embedded path requires neither downloaded source nor a shell.
            output = run(embedded, "example", "run", name)
            assert all(value in output for value in expected), output
            assert "Synthetic example only" in output
            project = embedded / name
            assert list((project / ".aiseeu").glob("dashboard-*.html"))
            assert not list(project.glob("*.sh"))
            assert "provider sync is disabled" in run(project, "sync", ok=False).lower()
            assert "provider sync is disabled" in run(project, "sync", "cloudflare", ok=False).lower()
            assert "provider sync is disabled" in run(project, "connector", "sync", "custom-northstar", ok=False).lower()
            run(embedded, "example", "run", name, ok=False)
            run(project, "example", "run", name, ok=False)
            with zipfile.ZipFile(repo / "downloads" / (name + ".zip")) as archive:
                assert archive.testzip() is None
                assert all(p.startswith(name + "/") and ".." not in Path(p).parts
                           and not p.endswith(".sh") for p in archive.namelist())
                archive.extractall(extracted)
            zip_project = extracted / name
            output = run(zip_project, "example", "run", name, "--here")
            assert all(value in output for value in expected), output
            assert list((zip_project / ".aiseeu").glob("dashboard-*.html"))
            run(zip_project, "example", "run", name, "--here", ok=False)
        bad = root / "unexpected"
        bad.mkdir()
        (bad / "personal.txt").write_text("preserve me")
        run(bad, "example", "run", "northstar-helpdesk", "--here", ok=False)
        assert (bad / "personal.txt").read_text() == "preserve me"
        assert not (bad / ".git").exists()
        print("Both embedded and ZIP examples passed without shell scripts; provider sync blocked.")


if __name__ == "__main__":
    main()
    smoke_downloadable_examples()

