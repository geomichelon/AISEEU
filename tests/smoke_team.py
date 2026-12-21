"""SPDX-License-Identifier: Apache-2.0
Exercise local project member credentials and durable redacted audit via HTTP.
No credentials or provider requests are used.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile

from smoke_code import git
from smoke_dashboard_live import session


def init(binary, repo, project):
    repo.mkdir()
    git(repo, "init", "-q", "--template=")
    (repo / "README.md").write_text("fixture")
    git(repo, "add", "README.md")
    git(repo, "commit", "-qm", "fixture")
    subprocess.run([str(binary), "init", "--project", project], cwd=repo,
                   check=True, capture_output=True, timeout=15)


def reject_mode(binary, repo, *flags):
    r = subprocess.run([str(binary), "dashboard", "--live", *flags], cwd=repo,
                       capture_output=True, timeout=10)
    assert r.returncode != 0


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    env = dict(os.environ)
    with tempfile.TemporaryDirectory(prefix="aiseeu team ") as tmp:
        first, second = Path(tmp) / "first", Path(tmp) / "second"
        init(binary, first, "pilot-a")
        init(binary, second, "pilot-b")
        database = first / ".aiseeu" / "team.sqlite"
        with session(binary, first, env, team=True) as (_, api, owner_token):
            def run(token, operation, status=200):
                return api(operation, status, **{"X-AISeeU-Session": token})

            def issue(member, role):
                value = api({"op": "team_create", "id": member, "role": role, "approved": True})
                token = value["session_url"].split("#")[1]
                assert re.fullmatch(r"[a-f0-9]{64}", token)
                assert value["member_id"] == member
                return token

            status = api({"op": "status"})
            assert status["permissions"]["identity_scope"] == "local_project_member"
            assert status["permissions"]["member_id"] == "local-owner"
            assert status["permissions"]["can_manage_members"] is True
            assert api({"op": "team_list"})["members"] == []
            api({"op": "team_create", "id": "not-created", "role": "viewer", "approved": False}, 400)
            api({"op": "team_create", "id": "rogue", "role": "owner", "approved": True}, 400)
            api({"op": "team_create", "id": "local-owner", "role": "viewer", "approved": True}, 400)
            viewer = issue("alice", "viewer")
            developer = issue("bob", "developer")
            admin = issue("carol", "admin")
            expired = issue("expired-member", "viewer")
            assert len({owner_token,viewer,developer,admin,expired}) == 5
            api({"op": "team_create", "id": "alice", "role": "viewer", "approved": True}, 400)
            assert len(api({"op": "team_list"})["members"]) == 4
            reject_mode(binary, first, "--team")  # exclusive process lock
            reject_mode(binary, first)  # no accidental single-capability dashboard bypass
            assert run(viewer, {"op": "status"})["permissions"]["member_id"] == "alice"
            run(viewer, {"op": "discover"})
            run(viewer, {"op": "team_list"}, 403)
            run(viewer, {"op": "team_audit", "before": None}, 403)
            run(viewer, {"op": "configure", "id": "openai",
                         "settings": {"remote_project":"private-payload-not-logged","days":7},
                         "approved": True}, 403)
            run(viewer, {"op": "status", "role":"owner"}, 400)
            run(developer, {"op": "template", "id": "custom-team", "driver": "https-json-map"})
            run(developer, {"op": "install", "manifest": {}, "approved": True}, 403)
            run(admin, {"op": "team_list"})
            run(admin, {"op": "team_create", "id":"new", "role":"viewer","approved":True},403)
            run(admin, {"op": "team_set_role", "id":"alice","role":"admin","approved":True},403)
            # Role updates are applied to the original credential at the next request.
            api({"op":"team_set_role","id":"alice","role":"developer","approved":True})
            assert run(viewer, {"op":"status"})["permissions"]["role"] == "developer"
            run(viewer, {"op":"template","id":"custom-team","driver":"https-json-map"})
            api({"op":"team_revoke","id":"alice","approved":True})
            run(viewer, {"op":"status"},403)
            rotated = api({"op":"team_rotate","id":"bob","approved":True})["session_url"].split("#")[1]
            assert rotated != developer
            run(developer, {"op":"status"},403)
            assert run(rotated, {"op":"status"})["permissions"]["member_id"] == "bob"
            # Verify credential hashing and expiry via the private fixture database.
            with sqlite3.connect(database) as db:
                token_hash = db.execute("SELECT token_hash FROM members WHERE id='bob'").fetchone()[0]
                assert token_hash == hashlib.sha256(rotated.encode()).hexdigest()
                db.execute("UPDATE members SET expires_at=1 WHERE id='expired-member'")
                db.commit()
            run(expired, {"op":"status"},403)
            audit = run(admin, {"op":"team_audit","before":None})["entries"]
            assert any(x["actor"]=="alice" and x["action"]=="configure" and x["outcome"]=="denied" for x in audit)
            assert any(x["actor"]=="local-owner" and x["action"]=="team_revoke" and x["target"]=="alice" and x["outcome"]=="succeeded" and x["correlation"] for x in audit)
            assert any(x["actor"]=="bob" and x["action"]=="template" and x["outcome"]=="succeeded" for x in audit)
            raw = json.dumps(audit)
            assert "private-payload-not-logged" not in raw
            for token in (owner_token,viewer,developer,admin,expired,rotated):
                assert token not in raw and token.encode() not in database.read_bytes()
            # Cross-project credentials cannot authenticate, even with the other local URL.
            with session(binary, second, env, team=True) as (_, other_api, _):
                other_api({"op":"status"},403,**{"X-AISeeU-Session":admin})
                assert other_api({"op":"team_list"})["members"] == []
        # Members and revocation persist after a process restart; owner credential changes.
        with session(binary, first, env, team=True) as (_, api, new_owner):
            assert new_owner != owner_token
            api({"op":"status"},403,**{"X-AISeeU-Session":owner_token})
            api({"op":"status"},403,**{"X-AISeeU-Session":viewer})
            assert api({"op":"status"},**{"X-AISeeU-Session":rotated})["permissions"]["member_id"]=="bob"
            assert len(api({"op":"team_list"})["members"])==4
            assert api({"op":"team_audit","before":None})["entries"]
        # A copied team database is rejected if its project metadata differs.
        shutil.copyfile(database, second / ".aiseeu" / "team.sqlite")
        reject_mode(binary, second, "--team")
    print("Team member credential, project scope, role changes, rotation, expiry, revocation, audit, and persistence passed.")


if __name__ == "__main__":
    main()
