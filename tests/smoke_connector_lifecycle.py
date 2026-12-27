"""SPDX-License-Identifier: Apache-2.0
Synthetic loopback lifecycle/auth acceptance. No provider credentials/network.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
from smoke_team import init
from smoke_dashboard_live import session


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "AISEEU_KEYCHAIN": "0"}
    with tempfile.TemporaryDirectory(prefix="aiseeu-a601-http-") as tmp:
        repo = Path(tmp) / "fixture"
        init(binary, repo, "lifecycle-fixture")
        with session(binary, repo, env, team=True) as (_, api, _):
            api({"op": "configure", "id": "openai", "settings": {
                "remote_project": "proj_fixture", "days": 7}, "approved": True})
            members = {}
            for role in ("viewer", "developer", "admin"):
                issued = api({"op": "team_create", "id": "fixture-" + role,
                              "role": role, "approved": True})
                members[role] = issued["session_url"].split("#")[1]
            manifest=api({"op":"template","id":"custom-fixture","driver":"https-json"})
            manifest["endpoint"]="https://fixture.example.org/metrics"
            manifest["credential_env"]="AISEEU_CUSTOM_FIXTURE_TOKEN"
            api({"op":"install","manifest":manifest,"approved":True})
            preflight=api({"op":"preflight","id":"custom-fixture","approved":True},400)
            assert "AISEEU_CUSTOM_FIXTURE_TOKEN" in preflight["error"] and "busy" not in preflight["error"]
            api({"op":"lifecycle_disable","id":"custom-fixture","approved":True})
            preflight=api({"op":"preflight","id":"custom-fixture","approved":True},400)
            assert "disabled" in preflight["error"] and "AISEEU_CUSTOM_FIXTURE_TOKEN" not in preflight["error"]
            original = (repo / ".aiseeu/connector-openai.json").read_bytes()
            for role in ("viewer", "developer"):
                h = {"X-AISeeU-Session": members[role]}
                status = api({"op": "lifecycle_status", "id": "openai"}, **h)
                assert status["enabled"] is True and "events" not in status
                for action in ("enable", "disable", "reconfigure"):
                    request = {"op": "lifecycle_" + action, "id": "openai", "approved": True}
                    if action == "reconfigure":
                        request["replacement"] = {"secret": "fixture-never-persist"}
                    api(request, 403, **h)
                assert not (repo / ".aiseeu/lifecycle-openai.json").exists()
            api({"op": "lifecycle_disable", "id": "openai", "approved": False}, 400)
            admin = {"X-AISeeU-Session": members["admin"]}
            disabled = api({"op": "lifecycle_disable", "id": "openai", "approved": True}, **admin)
            assert disabled["enabled"] is False
            sync = api({"op": "sync", "id": "openai", "approved": True}, 400, **admin)
            assert "disabled" in sync["error"] and "OPENAI_ADMIN_KEY" not in sync["error"]
            preflight=api({"op": "preflight", "id": "openai", "approved": True}, 400, **admin)
            assert "disabled" in preflight["error"] and "OPENAI_ADMIN_KEY" not in preflight["error"]
            cfg = json.loads(original)
            cfg["days"] = 14
            changed = api({"op": "lifecycle_reconfigure", "id": "openai", "replacement": cfg,
                           "approved": True}, **admin)
            assert changed["enabled"] is False
            api({"op": "lifecycle_enable", "id": "openai", "approved": True}, **admin)
            assert api({"op": "lifecycle_status", "id": "openai"})["enabled"] is True
            assert (repo / ".aiseeu/connector-openai.json").read_bytes() == original
            assert not list((repo / ".aiseeu").glob("openai-*.json"))
            history = api({"op": "lifecycle_history", "id": "openai"})
            assert len(history["configurations"]) == 2
            audit = api({"op": "team_audit", "before": None})["entries"]
            assert any(e["action"] == "lifecycle_disable" and e["outcome"] == "denied" for e in audit)
            assert any(e["action"] == "lifecycle_disable" and e["outcome"] == "succeeded" for e in audit)
            assert "fixture-never-persist" not in json.dumps(audit)
        # Persisted enabled/config revision survives an actual process restart.
        with session(binary, repo, env, team=True) as (_, api, _):
            status = api({"op": "lifecycle_status", "id": "openai"})
            assert status["enabled"] is True and status["configuration_revision"] == 2
    print("connector lifecycle HTTP: PASS (roles, approvals, disabled guards, reconfigure, audit, restart)")


if __name__ == "__main__":
    main()
