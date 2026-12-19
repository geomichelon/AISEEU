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
        run("mcp", "serve", ok=False)
        run("configure", "--callsite", "generate", "--file", "../retry.go", ok=False)
        assert (ws / "config.toml").read_bytes() == initial
        run("configure", "--callsite", "generate", "--file", "retry.go")
        (ws / "pricing.catalog").write_bytes((source / "examples/pricing/synthetic.catalog").read_bytes())
        run_receiver(ws / "telemetry.sqlite", revision=revision, retry_pair=True)
        assert "READY" in run("doctor").stdout
        assert "Retry-cost" in run("analyze").stdout or "Finding" in run("analyze").stdout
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


if __name__ == "__main__":
    main()
