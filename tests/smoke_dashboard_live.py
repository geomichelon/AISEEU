"""SPDX-License-Identifier: Apache-2.0
Real loopback HTTP acceptance without external provider requests or secrets.
"""
import http.client
import json
import os
from pathlib import Path
import re
import select
import subprocess
import tempfile

from smoke_code import git


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    with tempfile.TemporaryDirectory(prefix="aiseeu dashboard ") as tmp:
        repo = Path(tmp)
        git(repo, "init", "-q", "--template=")
        (repo / "README.md").write_text("fixture")
        git(repo, "add", "README.md")
        git(repo, "commit", "-qm", "fixture")
        subprocess.run([str(binary), "init", "--project", "pilot"], cwd=repo, check=True, capture_output=True, timeout=15)
        env = dict(os.environ, OPENAI_ADMIN_KEY="local-test-only")
        server = subprocess.Popen([str(binary), "dashboard", "--live"], cwd=repo, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            assert select.select([server.stdout], [], [], 15)[0], "dashboard did not start"
            line = server.stdout.readline()
            match = re.search(r"http://127\.0\.0\.1:(\d+)/#([a-f0-9]{64})", line)
            assert match, "invalid local endpoint"
            port, token = int(match[1]), match[2]
            origin = f"http://127.0.0.1:{port}"
            def request(method, path, data=None, **overrides):
                h = {"Origin":origin,"X-AISeeU-Session":token,"Content-Type":"application/json"}
                h.update(overrides)
                conn = http.client.HTTPConnection("127.0.0.1",port,timeout=10)
                try:
                    conn.request(method,path,body=None if data is None else json.dumps(data),headers=h)
                    res=conn.getresponse()
                    return res.status,res.read().decode(),dict(res.getheaders())
                finally:
                    conn.close()
            def api(data, status=200, **h):
                code, body, headers = request("POST","/api",data,**h)
                assert code==status, (data.get("op"),code,body)
                assert "local-test-only" not in body and token not in body
                assert headers.get("cache-control")=="no-store"
                return json.loads(body)
            code,html,headers=request("GET","/",**{"X-AISeeU-Session":""})
            assert code==200 and "Add custom connector" in html and token not in html
            assert "frame-ancestors 'none'" in headers["content-security-policy"]
            api({"op":"status"},403,**{"X-AISeeU-Session":""})
            api({"op":"status"},403,Origin="https://untrusted.example")
            api({"op":"status"},403,Host="untrusted.example")
            api({"op":"status"},403,**{"Content-Type":"text/plain"})
            assert request("GET","/api")[0]==404
            data=api({"op":"status"})
            assert data["hub"]["project"]=="pilot"
            assert data["models"]["total"]==0
            manifest=api({"op":"template","id":"custom-fixture","driver":"https-json-map"})
            manifest["endpoint"]="https://example.com/events"
            api({"op":"validate","manifest":manifest})
            api({"op":"preview","manifest":manifest,"sample":{"start_ms":3600000,"end_ms":7200000,"pages":[{"data":[]} ]}})
            api({"op":"install","manifest":manifest,"approved":False},400)
            assert not (repo/".aiseeu"/"builder-custom-fixture.json").exists()
            api({"op":"install","manifest":manifest,"approved":True})
            api({"op":"install","manifest":manifest,"approved":True},400)
            data=api({"op":"status"})
            assert any(x["id"]=="custom-fixture" and x["configured"] for x in data["hub"]["connectors"])
            settings={"remote_project":"proj_fixture","days":7}
            api({"op":"configure","id":"openai","settings":settings,"approved":False},400)
            api({"op":"configure","id":"openai","settings":dict(settings,api_key="should-not-persist"),"approved":True},400)
            api({"op":"configure","id":"openai","settings":settings,"approved":True})
            config=(repo/".aiseeu"/"connector-openai.json").read_text()
            assert "api_key" not in config and "local-test-only" not in config
            api({"op":"preflight","id":"openai","approved":True})
            api({"op":"sync","id":"openai","approved":False},400)
            api({"op":"sync","id":"google","approved":True},400)
            api({"op":"shell","command":"ignored"},400)
            git(repo,"commit","--allow-empty","-qm","changed")
            api({"op":"status"},400)
        finally:
            server.terminate()
            server.wait(timeout=10)
    print("Loopback dashboard authorization, typed configuration, validation, install and stale scope checks passed.")


if __name__=="__main__":
    main()
