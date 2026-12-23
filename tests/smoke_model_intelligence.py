"""SPDX-License-Identifier: Apache-2.0
Read-only model intelligence CLI acceptance with a fictional catalog.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from smoke_code import git


def main():
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    with tempfile.TemporaryDirectory(prefix="aiseeu-models-") as tmp:
        root = Path(tmp)
        git(root, "init", "-q", "--template=")
        (root / "gateway.py").write_text('model = "gpt-4o"\n')
        git(root, "add", "gateway.py")
        git(root, "commit", "-qm", "synthetic model reference")
        revision = git(root, "rev-parse", "HEAD")

        def run(*args, ok=True):
            result = subprocess.run(
                [str(binary), *args], cwd=root,
                capture_output=True, text=True, timeout=15,
            )
            assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
            return result

        run("init", "--project", "pilot")
        workspace = root / ".aiseeu"
        before = (workspace / "config.toml").read_bytes()
        before_files = {p.name for p in workspace.iterdir()}
        # No credentials are read and no provider requests can occur in these cases.
        assert "usage:" in run("models", "catalog", "openai", ok=False).stderr
        assert "usage:" in run("models", "correlate", "--provider", "google", ok=False).stderr
        assert "choose openai" in run("models", "catalog", "unknown", "--yes", ok=False).stderr
        marker = workspace / "offline-example"
        marker.touch()
        try:
            for provider in ("openai", "anthropic", "google", "replicate"):
                blocked = run("models", "catalog", provider, "--yes", ok=False)
                assert "disabled in offline examples" in blocked.stderr
                blocked = run("models", "correlate", "--provider", provider, "--yes", ok=False)
                assert "disabled in offline examples" in blocked.stderr
        finally:
            marker.unlink()
        empty = json.loads(run("models", "correlate").stdout)
        assert empty["scope"] == {"project": "pilot", "revision": revision}
        assert empty["models"][0]["model"] == "gpt-4o"
        assert empty["models"][0]["correlation"] == "no_identity_match"
        assert empty["models"][0]["catalog_status"] == "not_supplied"
        catalog = root / "catalog.json"
        fixture = {
            "schema": "aiseeu.provider-model-catalog.v1",
            "project": "pilot", "revision": revision,
            "captured_at": "2026-12-23T00:00:00Z",
            "models": [
                {"provider": "openai", "model": "gpt-4o"},
                {"provider": "openai", "model": "unmatched-private-identifier"},
            ],
        }
        catalog.write_text(json.dumps(fixture))
        raw = run("models", "correlate", "--catalog", str(catalog)).stdout
        assert "unmatched-private-identifier" not in raw
        report = json.loads(raw)
        assert report["models"][0]["catalog_status"] == "listed_in_snapshot"
        assert report["catalog"]["kind"] == "user_supplied_unverified_snapshot"
        assert report["models"][0]["correlation"] == "no_identity_match"
        fixture["revision"] = "other"
        catalog.write_text(json.dumps(fixture))
        run("models", "correlate", "--catalog", str(catalog), ok=False)
        assert (workspace / "config.toml").read_bytes() == before
        assert {p.name for p in workspace.iterdir()} == before_files
        git(root, "commit", "--allow-empty", "-qm", "new revision")
        run("models", "correlate", ok=False)
    print("model intelligence offline acceptance passed")


if __name__ == "__main__":
    main()
