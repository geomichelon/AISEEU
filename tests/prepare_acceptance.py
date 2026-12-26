"""SPDX-License-Identifier: Apache-2.0
Prepare and verify a persistent, synthetic-only alpha acceptance session.
Never registers clients, authenticates, calls a model or modifies a customer repo.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tomllib
from unittest.mock import patch

from smoke_otlp import run_receiver

ROOT = Path(__file__).resolve().parents[1]
VERSION = "aiseeu " + tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def git(repo, *args):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
    return subprocess.check_output(
        ["git", "-C", str(repo), "-c", "core.hooksPath=/dev/null",
         "-c", "user.email=fixture@example.invalid", "-c", "user.name=Synthetic Fixture",
         "-c", "commit.gpgsign=false", *args],
        env=env, text=True, timeout=15,
    ).strip()


def common(root, revision):
    return ["--project", "pilot", "--revision", revision,
            "--repo", str(root / "repo"), "--callsite", "generate",
            "--db", str(root / "pilot.sqlite"), "--catalog", str(root / "synthetic.catalog")]


def check_version(binary):
    if subprocess.check_output([str(binary), "--version"], text=True, timeout=10).strip() != VERSION:
        raise ValueError("Unexpected alpha binary version")


def report(binary, root, revision, fmt):
    return subprocess.check_output(
        [str(binary), "report", "retry-cost", *common(root, revision), "--format", fmt, "--file", "retry.go"],
        timeout=15,
    )


def confirm_golden(raw):
    data = json.loads(raw)
    finding = data.get("finding") or {}
    if (data.get("schema_version") != "aiseeu.retry-cost.v1"
            or data.get("status") != "finding"
            or finding.get("known_cost_usd_micros") != "200004"
            or finding.get("known_retry_cost_usd_micros") != "100002"
            or "verified_savings_usd_micros" not in finding
            or finding["verified_savings_usd_micros"] is not None
            or finding.get("evidence_count") != 2):
        raise ValueError("Unexpected synthetic golden finding")


def prepare(binary, root):
    check_version(binary)
    # A new directory only: never overwrite an existing workspace or database.
    root.mkdir(mode=0o700, parents=False, exist_ok=False)
    repo = root / "repo"
    repo.mkdir(mode=0o700)
    git(repo, "init", "-q", "--template=")
    (repo / "retry.go").write_bytes((ROOT / "examples/go/retry.go").read_bytes())
    git(repo, "add", "retry.go")
    git(repo, "commit", "-qm", "synthetic source")
    revision = git(repo, "rev-parse", "HEAD")
    (root / "synthetic.catalog").write_bytes((ROOT / "examples/pricing/synthetic.catalog").read_bytes())
    with patch.dict(os.environ, {"AISEEU_TEST_BINARY": str(binary)}):
        run_receiver(root / "pilot.sqlite", revision=revision, retry_pair=True)
    raw = report(binary, root, revision, "json")
    confirm_golden(raw)
    (root / "expected.json").write_bytes(raw)
    (root / "expected.md").write_bytes(report(binary, root, revision, "markdown"))
    files = ["pilot.sqlite", "synthetic.catalog", "expected.json", "expected.md", "repo/retry.go"]
    manifest = {
        "format": "aiseeu-synthetic-acceptance-v1", "version": VERSION,
        "revision": revision, "binary_sha256": digest(binary),
        "files": {name: digest(root / name) for name in files},
    }
    (root / "session.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    verify(binary, root)
    server = [str(binary), "mcp", "serve", *common(root, revision), "--file", "retry.go"]
    print("\nSynthetic fixture ready; no model turn or client registration performed.")
    print("Run the following commands manually only after checking for a name conflict:")
    print("cd " + shlex.quote(str(repo)))
    print(shlex.join(["codex", "mcp", "add", "aiseeu-alpha", "--", *server]))
    print(shlex.join(["claude", "mcp", "add", "--transport", "stdio", "--scope", "local",
                      "aiseeu-alpha", "--", *server]))
    print("Expected report (review outside the agent's workspace):", root / "expected.md")
    print("Record session.json SHA-256 outside the fixture:", digest(root / "session.json"))


def verify(binary, root):
    check_version(binary)
    m = json.loads((root / "session.json").read_text())
    expected_files = {"pilot.sqlite", "synthetic.catalog", "expected.json", "expected.md", "repo/retry.go"}
    if m["format"] != "aiseeu-synthetic-acceptance-v1" or set(m["files"]) != expected_files:
        raise ValueError("Unexpected fixture manifest")
    if m["version"] != VERSION or digest(binary) != m["binary_sha256"]:
        raise ValueError("Binary changed")
    for name, checksum in m["files"].items():
        path = root / name
        if path.is_symlink() or not path.is_file() or digest(path) != checksum:
            raise ValueError("Fixture changed: " + name)
    repo = root / "repo"
    if git(repo, "rev-parse", "HEAD") != m["revision"] or git(repo, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError("Synthetic Git source changed")
    raw = report(binary, root, m["revision"], "json")
    confirm_golden(raw)
    if raw != (root / "expected.json").read_bytes():
        raise ValueError("Replayed report differs from golden report")
    if report(binary, root, m["revision"], "markdown") != (root / "expected.md").read_bytes():
        raise ValueError("Replayed Markdown differs")
    if digest(root / "pilot.sqlite") != m["files"]["pilot.sqlite"]:
        raise ValueError("Read-only report changed the database")
    print("Fixture, binary, database, source revision and repeated reports verified.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["prepare", "verify"])
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if not binary.is_file():
        parser.error("--binary must be a trusted local CLI executable")
    root = args.output.absolute()
    if root.is_symlink():
        parser.error("--output cannot be a symlink")
    (prepare if args.mode == "prepare" else verify)(binary, root)


if __name__ == "__main__":
    main()

