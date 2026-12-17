"""SPDX-License-Identifier: Apache-2.0
Golden synthetic Git -> Go -> OTLP -> SQLite -> pricing -> retry-cost finding.
"""
from pathlib import Path
import subprocess
import tempfile
from smoke_otlp import run_receiver


def git(repo, *args):
    return subprocess.check_output(
        ["git", "-C", str(repo), "-c", "user.email=fixture@example.invalid",
         "-c", "user.name=Synthetic Fixture", "-c", "commit.gpgsign=false", *args],
        text=True, timeout=10,
    ).strip()


def main():
    with tempfile.TemporaryDirectory() as directory:
        repo = Path(directory) / "repo"
        repo.mkdir()
        git(repo, "init", "-q")
        source = Path("examples/go/retry.go").read_text()
        (repo / "retry.go").write_text(source)
        git(repo, "add", "retry.go")
        git(repo, "commit", "-qm", "synthetic source")
        revision = git(repo, "rev-parse", "HEAD")
        # Working-tree edits must not affect the selected committed blob.
        (repo / "retry.go").write_text("not Go source")
        db = Path(directory) / "pilot.sqlite"
        run_receiver(db, revision=revision, retry_pair=True)
        run_receiver(db, initial=2, revision=revision, retry_pair=True)
        common = ["--project", "pilot", "--revision", revision, "--repo", str(repo)]
        base = ["target/debug/aiseeu"]
        scan = subprocess.check_output(base + ["code", "scan"] + common + ["--file", "retry.go"], text=True, timeout=10)
        assert "explicit markers: 1" in scan
        assert "Selector: GenerateContent; invocation:" in scan
        args = base + ["analyze", "retry-cost"] + common + [
            "--callsite", "generate", "--db", str(db),
            "--catalog", "examples/pricing/synthetic.catalog", "--file", "retry.go",
        ]
        report = subprocess.check_output(args, text=True, timeout=10)
        assert "Retry-cost evidence: retry.go:" in report
        assert "Confirmed retries: 1" in report
        assert "Timeout-related retries: 1" in report
        assert "Known-cost attempts: 2/2" in report
        assert "Known estimated cost subtotal: USD 0.200004" in report
        assert "Known confirmed-retry cost subtotal: USD 0.100002" in report
        assert "Actual charges and savings: unknown" in report
        assert report == subprocess.check_output(args, text=True, timeout=10)
        # Stale scope cannot read the same database and old git source stays immutable.
        (repo / "retry.go").write_text(source.replace("GenerateContent", "OtherMethod"))
        (repo / "duplicate.go").write_text(source)
        git(repo, "add", "retry.go", "duplicate.go")
        git(repo, "commit", "-qm", "changed source")
        new_revision = git(repo, "rev-parse", "HEAD")
        stale = [new_revision if arg == revision else arg for arg in args]
        assert subprocess.run(stale, capture_output=True, timeout=10).returncode != 0
        old = subprocess.check_output(args, text=True, timeout=10)
        assert old == report
        invalid = base + ["code", "scan"] + common + ["--file", "../retry.go"]
        assert subprocess.run(invalid, capture_output=True, timeout=10).returncode != 0
        assert subprocess.run(base + ["code", "scan"] + common + ["--file", "absent.go"], capture_output=True, timeout=10).returncode != 0
        print("Committed Go source + OTLP + SQLite + pricing golden correlation passed.")


if __name__ == "__main__":
    main()
