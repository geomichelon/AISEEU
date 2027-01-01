"""SPDX-License-Identifier: Apache-2.0
A7-01. Synthetic committed multi-provider project, offline CLI, MCP and loopback RBAC.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from smoke_code import git
from smoke_dashboard_live import session


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    env = {"PATH": os.environ["PATH"], "AISEEU_KEYCHAIN": "0"}
    with tempfile.TemporaryDirectory(prefix="aiseeu-a701-") as tmp:
        repo = Path(tmp)
        git(repo, "init", "-q", "--template=")
        files = {
            "gateway.py": "# aiseeu:callsite generate\nclient.responses.create(x)\nmodel = 'gpt-4o'\n",
            "client.js": "const options = {model: 'claude-sonnet-4-5'};\n",
            "media.go": 'package media\nvar model = "gemini-2.5-flash"\n',
            "aiseeu-models.json": json.dumps({"schema": "aiseeu.models.v1", "models": [
                {"provider": "openai", "model": "gpt-image-1", "modality": "image"},
                {"provider": "openai", "model": "whisper-1", "modality": "audio"},
                {"provider": "google", "model": "veo-3.0-generate-001", "modality": "video"},
                {"provider": "openai", "model": "text-embedding-3-small", "modality": "embedding"},
                {"provider": "openai", "model": "ft:private-fixture"}]}),
            "litellm.yaml": """model_list:
  - model_name: chat
    litellm_params:
      model: anthropic/claude-sonnet-4-5
    model_info:
      modality: text
  - model_name: hidden-alias
    litellm_params:
      model: openai/sora-2
  - model_name: hidden-alias
    litellm_params:
      model: os.environ/SYNTHETIC_PRIVATE
""",
            ".env": "SYNTHETIC_PRIVATE=ignore-me\n",
        }
        for name, text in files.items():
            (repo / name).write_text(text)
        git(repo, "add", *files)
        git(repo, "commit", "-qm", "synthetic")
        revision = git(repo, "rev-parse", "HEAD")
        digest = hashlib.sha256(b"openai/ft:private-fixture").hexdigest()
        unused = hashlib.sha256(b"google/ft:unused").hexdigest()
        forbidden = ("ft:private-fixture", "hidden-alias", "SYNTHETIC_PRIVATE", "ignore-me", digest, unused)

        def run(*args, stdin=None, success=True):
            proc = subprocess.run([str(binary), *args], cwd=repo, env=env,
                                  input=stdin, capture_output=True, text=True, timeout=25)
            assert not any(s in proc.stdout + proc.stderr for s in forbidden)
            assert (proc.returncode == 0) == success, (args[0], proc.returncode)
            return proc.stdout

        run("init", "--project", "pilot")
        workspace = repo / ".aiseeu"
        mapping = workspace / "model-map.json"
        mapping.write_text(json.dumps({
            "schema": "aiseeu.model-map.v1", "project": "pilot", "revision": revision,
            "owner_reviewed": True, "models": [
                {"provider": "openai", "identity_sha256": digest},
                {"provider": "google", "identity_sha256": unused}]}))
        mapping.chmod(0o600)
        options = ["--model-map", ".aiseeu/model-map.json"]
        discovered = json.loads(run("discover", "--format", "json", *options))["model_discovery"]
        assert {row["file"] for row in discovered["references"]} == {"gateway.py", "media.go", "client.js"}
        config = discovered["configuration"]
        checkpoint = json.loads(run("discover", "--write-checkpoint", *options, "--format", "json"))
        assert checkpoint["model_discovery"] == discovered
        correlated = json.loads(run("models", "correlate", *options))
        assert correlated["configuration"] == config
        assert config["coverage"]["ambiguous"] == 2
        assert all(row["correlation"] == "no_identity_match" for row in correlated["models"])
        assert not any(row["model"] == "sora-2" for row in correlated["models"])
        assert {row["modality"] for row in config["references"]} == {
            "image", "video", "audio", "embedding", "text", "unknown"}
        assert config["references"][4]["status"] == "reviewed_custom_identity"
        assert config["references"][4]["assertion_index"] == 1
        assert [r["assertion_index"] for r in config["references"] if r["assertion_index"] is not None] == [1]
        run("intelligence", "prepare", "--file", "gateway.py", *options, "--apply")
        snapshot = workspace / "intelligence.snapshot.json"
        stored = json.loads(snapshot.read_text())
        assert not any(s in snapshot.read_text() for s in forbidden)
        assert stored["schema"] == "aiseeu.intelligence-snapshot.v2"
        fields = ["kind", "status", "provider_hint", "model", "alias", "modality",
                  "modality_source", "file", "entry", "blob", "assertion_index"]
        rows = [[row[k] for k in fields] for row in config["references"]]
        assert stored["tables"]["configuration"] == rows
        before = {p.name: p.read_bytes() for p in (mapping, snapshot, workspace / "config.toml")}

        def mcp():
            messages = [
                {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                    "protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "fixture", "version": "1"}}},
                {"jsonrpc": "2.0", "method": "notifications/initialized"},
                {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
            ]
            for i, arguments in enumerate([
                    {"view": "configuration", "limit": 2},
                    {"view": "configuration", "path": ".env"},
                    {"view": "configuration", "limit": 51},
                    {"view": "configuration", "apply": True},
                    {"view": "unknown"},
                    {"view": "configuration"}], 3):
                messages.append({"jsonrpc": "2.0", "id": i, "method": "tools/call",
                                 "params": {"name": "get_model_intelligence", "arguments": arguments}})
            raw = run("mcp", "serve", stdin="".join(json.dumps(m)+"\n" for m in messages))
            replies = {m["id"]: m for m in map(json.loads, raw.splitlines())}
            tools = replies[2]["result"]["tools"]
            assert len(tools) == 28
            tool = next(t for t in tools if t["name"] == "get_model_intelligence")
            assert tool["annotations"]["readOnlyHint"] is True
            for i in range(4, 8):
                assert replies[i]["error"]["code"] == -32602
            return [json.loads(replies[i]["result"]["content"][0]["text"]) for i in (3, 8)]

        partial, full = mcp()
        assert partial["rows"] == rows[:2] and partial["next_offset"] == 2
        assert full["rows"] == rows and full["scope"]["revision"] == revision
        assert full["coverage"] == stored["configuration_coverage"]
        page = {"op": "intelligence", "view": "configuration", "offset": 0}
        with session(binary, repo, env, "developer") as (_, api, _):
            assert api(page) == full
            api(dict(page, file=".env"), 400)
            api(dict(page, apply=True), 400)
            assert not any(r["configured"] for r in api({"op": "status"})["hub"]["connectors"])
        with session(binary, repo, env, "viewer") as (_, api, _):
            api(page, 403)
            assert "configuration" not in api({"op": "discover"})["model_discovery"]
        assert all((workspace / name).read_bytes() == data for name, data in before.items())
        assert all((repo / name).read_text() == text for name, text in files.items())
        assert not list(workspace.glob("connector-*.json"))
        stored["tables"]["configuration"][0][3] = "ft:private-fixture"
        snapshot.write_text(json.dumps(stored))
        assert mcp()[1]["status"] == "not_prepared"
        print("A7-01 CLI, checkpoint, private map, correlation, MCP and role-gated dashboard passed.")


if __name__ == "__main__":
    main()
