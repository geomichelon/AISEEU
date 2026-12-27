"""SPDX-License-Identifier: Apache-2.0
Loopback HTTP acceptance without external provider requests or real secrets.
"""
from contextlib import contextmanager
import http.client
import json
import os
from pathlib import Path
import re
import select
import subprocess
import tempfile

from smoke_code import git


@contextmanager
def session(binary, repo, env, role=None, team=False):
    args = [str(binary), "dashboard", "--live"]
    if role is not None:
        args += ["--role", role]
    if team:
        args += ["--team"]
    server = subprocess.Popen(args, cwd=repo, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, text=True)
    try:
        assert select.select([server.stdout], [], [], 15)[0], "dashboard did not start"
        match = re.search(r"http://127\.0\.0\.1:(\d+)/#([a-f0-9]{64})",
                          server.stdout.readline())
        assert match, "invalid local endpoint"
        port, token = int(match[1]), match[2]
        origin = f"http://127.0.0.1:{port}"

        def request(method, path, data=None, **overrides):
            h = {"Origin": origin, "X-AISeeU-Session": token,
                 "Content-Type": "application/json"}
            h.update(overrides)
            conn = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
            try:
                conn.request(method, path, body=None if data is None else json.dumps(data),
                             headers=h)
                res = conn.getresponse()
                return res.status, res.read().decode(), dict(res.getheaders())
            finally:
                conn.close()

        def api(data, status=200, **h):
            code, body, headers = request("POST", "/api", data, **h)
            assert code == status, (data.get("op"), code, body)
            assert "local-test-only" not in body and token not in body
            assert headers.get("cache-control") == "no-store"
            return json.loads(body)

        yield request, api, token
    finally:
        server.terminate()
        server.wait(timeout=10)


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    with tempfile.TemporaryDirectory(prefix="aiseeu dashboard ") as tmp:
        repo = Path(tmp)
        git(repo, "init", "-q", "--template=")
        (repo / "README.md").write_text("fixture")
        (repo / "package.json").write_text(json.dumps({"dependencies": {
            "openai": "1.0", "@anthropic-ai/sdk": "1.0", "@google/genai": "1.0",
            "not-datadog": "1.0"
        }}))
        (repo / "requirements.txt").write_text("langsmith==1\nlitellm==1\n")
        (repo / "gateway.ts").write_text(
            'const request = {model: "gpt-4o", imageModel: "gemini-3-pro-image-preview"};\n'
            '// model: "o3"\nconst fake = {model: "gpt-4o-private-secret"};\n')
        (repo / "video.py").write_text('model_id = "veo-3.1-generate-preview"\n')
        (repo / "vendor").mkdir()
        (repo / "vendor" / "ignored.py").write_text('model = "whisper-1"\n')
        (repo / "oversized.py").write_text("# " + ("a" * 65536) + '\nmodel = "o4-mini"\n')
        (repo / "link.py").symlink_to("video.py")
        git(repo, "add", "README.md", "package.json", "requirements.txt",
            "gateway.ts", "video.py", "vendor/ignored.py", "oversized.py", "link.py")
        git(repo, "commit", "-qm", "fixture")
        # Detection uses committed snapshots, never uncommitted files or credentials.
        (repo / "requirements.txt").write_text("replicate==1\nlocal-test-only\n")
        (repo / "video.py").write_text('model = "claude-sonnet-4-5"\n')
        (repo / "untracked.py").write_text('model = "deepseek-chat"\n')
        subprocess.run([str(binary), "init", "--project", "pilot"], cwd=repo,
                       check=True, capture_output=True, timeout=15)
        env = dict(os.environ, OPENAI_ADMIN_KEY="local-test-only")
        invalid = subprocess.run([str(binary), "dashboard", "--live", "--role", "root"],
                                 cwd=repo, capture_output=True, timeout=15)
        assert invalid.returncode != 0
        with session(binary, repo, env) as (request, api, owner_token):
            code, html, headers = request("GET", "/", **{"X-AISeeU-Session": ""})
            assert code == 200 and "Add custom connector" in html
            assert "Detected integrations" in html and owner_token not in html
            assert "frame-ancestors 'none'" in headers["content-security-policy"]
            api({"op": "status"}, 403, **{"X-AISeeU-Session": ""})
            api({"op": "status"}, 403, Origin="https://untrusted.example")
            api({"op": "status"}, 403, Host="untrusted.example")
            api({"op": "status"}, 403, **{"Content-Type": "text/plain"})
            assert request("GET", "/api")[0] == 404
            data = api({"op": "status"})
            assert data["hub"]["project"] == "pilot"
            assert data["models"]["total"] == 0
            assert data["permissions"] == {"role": "owner", "can_preview": True,
                                           "can_manage": True, "can_intelligence": True,
                                           "identity_scope": "local_session_capability"}
            page = api({"op": "intelligence", "view": "callsites", "offset": 0})
            assert page["status"] == "not_prepared"
            api({"op": "intelligence", "view": "callsites", "offset": 0, "file": "/tmp"}, 400)
            api({"op": "intelligence", "view": "unknown", "offset": 0}, 400)
            discovery = api({"op": "discover"})
            assert discovery["revision"] == data["hub"]["revision"]
            hints = {h["integration"]: h["suggested_connector"] for h in discovery["integrations"]}
            assert hints == {"openai": "openai", "anthropic": "anthropic", "gemini": None,
                             "langsmith": "langsmith", "litellm": None}, hints
            assert all(h["status"] == "dependency_hint" for h in discovery["integrations"])
            model_hints = discovery["model_discovery"]
            assert model_hints["revision"] == data["hub"]["revision"]
            references = {(r["model"], r["file"], r["line"]) for r in model_hints["references"]}
            assert references == {("gpt-4o", "gateway.ts", 1),
                                  ("gemini-3-pro-image-preview", "gateway.ts", 1),
                                  ("veo-3.1-generate-preview", "video.py", 1)}, references
            assert model_hints["coverage"]["excluded_generated_or_vendor_paths"] == 1
            assert model_hints["coverage"]["failed_files"] == 1
            assert model_hints["coverage"]["skipped_unsupported_entries"] == 1
            assert model_hints["coverage"]["partial"] is True
            assert "gpt-4o-private-secret" not in json.dumps(model_hints)
            cli = subprocess.run([str(binary), "discover", "--format", "json"], cwd=repo,
                                 check=True, capture_output=True, timeout=15)
            assert json.loads(cli.stdout)["model_discovery"] == model_hints
            assert data["models"]["total"] == 0  # static references never count as telemetry
            assert not any(x["configured"] for x in data["hub"]["connectors"])
            api({"op": "discover", "repo": "/tmp"}, 400)
            manifest = api({"op": "template", "id": "custom-fixture", "driver": "https-json-map"})
            manifest["endpoint"] = "https://example.com/events"
            api({"op": "validate", "manifest": manifest})
            sample = {"start_ms": 3600000, "end_ms": 7200000, "pages": [{"data": []}]}
            api({"op": "preview", "manifest": manifest, "sample": sample})
            api({"op": "install", "manifest": manifest, "approved": False}, 400)
            assert not (repo / ".aiseeu" / "builder-custom-fixture.json").exists()
            api({"op": "install", "manifest": manifest, "approved": True})
            api({"op": "install", "manifest": manifest, "approved": True}, 400)
            data = api({"op": "status"})
            assert any(x["id"] == "custom-fixture" and x["configured"] for x in data["hub"]["connectors"])
            settings = {"remote_project": "proj_fixture", "days": 7}
            api({"op": "configure", "id": "openai", "settings": settings, "approved": False}, 400)
            api({"op": "configure", "id": "openai", "settings": dict(settings, api_key="should-not-persist"), "approved": True}, 400)
            api({"op": "configure", "id": "openai", "settings": settings, "approved": True})
            config = (repo / ".aiseeu" / "connector-openai.json").read_text()
            assert "api_key" not in config and "local-test-only" not in config
            api({"op": "preflight", "id": "openai", "approved": True})
            api({"op": "sync", "id": "openai", "approved": False}, 400)
            api({"op": "sync", "id": "google", "approved": True}, 400)
            api({"op": "shell", "command": "ignored"}, 403)

            # Test actual HTTP authorization, not just hidden browser buttons.
            for role in ("viewer", "developer", "admin"):
                with session(binary, repo, env, role) as (_, role_api, role_token):
                    perms = role_api({"op": "status"})["permissions"]
                    assert perms["role"] == role
                    assert perms["can_preview"] == (role != "viewer")
                    assert perms["can_manage"] == (role == "admin")
                    role_api({"op": "status"}, 403, **{"X-AISeeU-Session": owner_token})
                    assert role_token != owner_token
                    role_api({"op": "status", "role": "owner"}, 400)
                    role_api({"op": "models", "offset": 0})
                    role_api({"op": "intelligence", "view": "validation", "offset": 0}, 403 if role == "viewer" else 200)
                    role_api({"op": "discover"})
                    draft = dict(manifest, id="custom-denied")
                    for operation in (
                        {"op": "template", "id": "custom-denied", "driver": "https-json-map"},
                        {"op": "validate", "manifest": draft},
                        {"op": "preview", "manifest": draft, "sample": sample},
                    ):
                        role_api(operation, 403 if role == "viewer" else 200)
                    if role != "admin":
                        for operation in (
                            {"op": "configure", "id": "anthropic",
                             "settings": {"workspace": "fixture", "days": 7}, "approved": True},
                            {"op": "preflight", "id": "openai", "approved": True},
                            {"op": "install", "manifest": draft, "approved": True},
                            {"op": "sync", "id": "google", "approved": True},
                            {"op": "install", "manifest": draft, "approved": True, "role": "owner"},
                        ):
                            role_api(operation, 403)
                        assert not (repo / ".aiseeu" / "builder-custom-denied.json").exists()
                        assert not (repo / ".aiseeu" / "connector-anthropic.json").exists()
                    else:
                        role_api({"op": "install", "manifest": draft, "approved": True})
                        assert (repo / ".aiseeu" / "builder-custom-denied.json").exists()
            git(repo, "commit", "--allow-empty", "-qm", "changed")
            api({"op": "status"}, 400)
            api({"op": "discover"}, 400)
            delta = subprocess.run([str(binary), "discover", "--since", data["hub"]["revision"],
                                    "--format", "json"], cwd=repo, check=True,
                                   capture_output=True, timeout=15)
            delta_model_hints = json.loads(delta.stdout)["model_discovery"]
            assert delta_model_hints["references"] == []
            assert delta_model_hints["coverage"]["partial"] is True
    print("Loopback dashboard discovery, local role authorization, config, install and stale scope checks passed.")


if __name__ == "__main__":
    main()
