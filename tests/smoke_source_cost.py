"""Synthetic end-to-end marked Python source, runtime, estimate and read-only report."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from smoke_code import git
from smoke_otlp import run_receiver


def main():
    binary = os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")
    catalog = Path("examples/pricing/synthetic.catalog").resolve()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        repo = root / "repo"
        repo.mkdir()
        git(repo, "init", "-q", "--template=")
        (repo / "gateway.py").write_text("# aiseeu:callsite generate\nclient.responses.create(x)\n")
        git(repo, "add", ".")
        git(repo, "commit", "-qm", "synthetic marker")
        revision = git(repo, "rev-parse", "HEAD")
        db = root / "pilot.sqlite"
        run_receiver(db, revision=revision, retry_pair=True)
        before = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [binary, "report", "source-cost", "--project", "pilot", "--revision", revision,
                "--repo", str(repo), "--callsite", "generate", "--db", str(db), "--catalog", str(catalog), "--file", "gateway.py"]
        data = json.loads(subprocess.check_output(args, text=True, timeout=15))
        assert data["source_location"]["language"] == "python"
        assert data["observed_attempts"] == 2 and data["confirmed_retries"] == 1
        assert data["known_estimated_cost_usd_micros"] == "200004"
        assert data["p95_duration_ms"] is not None and data["retry_policy_location"] is None
        assert data["verified_savings_usd_micros"] is None
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        print("Marked non-Go source-cost report smoke passed")


if __name__ == "__main__":
    main()
