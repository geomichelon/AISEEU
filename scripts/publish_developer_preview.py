"""SPDX-License-Identifier: Apache-2.0
Prepare a public experimental GitHub prerelease and first Homebrew tap.
Python 3.11+, authenticated GitHub CLI. Dry run unless --publish is supplied.
Never merges, signs, overwrites an existing release/tag/tap or touches another project.
"""
import argparse
import base64
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

from package_candidate import ROOT, TARGETS, archive_name, sha256, verify_candidate, version
from render_homebrew import render

REPO = "geomichelon/AISEEU"
TAP = "geomichelon/homebrew-aiseeu"
CHECKS = {"Distribution candidate CI", "Rust foundation CI",
          "Security and dependency review", "Official MCP client acceptance"}


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def gh(*args):
    return command("gh", *args)


def missing(endpoint):
    result = subprocess.run(["gh", "api", "--include", endpoint], cwd=ROOT,
                            capture_output=True, text=True)
    if result.returncode == 0:
        raise RuntimeError(f"Already exists; refusing to overwrite: {endpoint}")
    if " 404 " not in result.stdout and "HTTP 404" not in result.stderr:
        raise RuntimeError(f"Cannot establish absence of {endpoint}: {result.stderr}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", required=True, type=int)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    revision = command("git", "rev-parse", "HEAD")
    if command("git", "status", "--porcelain", "--untracked-files=no"):
        raise RuntimeError("Tracked source must be clean")
    if gh("api", "user", "--jq", ".login").lower() != "geomichelon":
        raise RuntimeError("Authenticate as the repository owner")
    run = json.loads(gh("run", "view", str(args.run), "-R", REPO, "--json",
                        "conclusion,headSha,workflowName,event,status"))
    if (run["conclusion"] != "success" or run["status"] != "completed" or
            run["headSha"] != revision or run["workflowName"] != "Distribution candidate CI" or
            run["event"] != "pull_request"):
        raise RuntimeError(f"Not a successful distribution PR run for {revision}: {run}")
    runs = json.loads(gh("api", "--method", "GET", f"repos/{REPO}/actions/runs",
                         "-f", f"head_sha={revision}", "-f", "event=pull_request",
                         "-f", "per_page=100"))["workflow_runs"]
    latest = {}
    for item in sorted(runs, key=lambda x: x["id"], reverse=True):
        latest.setdefault(item["name"], item)
    for name in CHECKS:
        if latest.get(name, {}).get("conclusion") != "success":
            raise RuntimeError(f"Required CI has not succeeded: {name}")
    tag = "v" + version()
    with tempfile.TemporaryDirectory(prefix="aiseeu-publication-") as work:
        directory = Path(work)
        assets = []
        for target in TARGETS:
            archive_dir = directory / target
            gh("run", "download", str(args.run), "-R", REPO, "--name",
               "aiseeu-candidate-" + target, "--dir", str(archive_dir))
            archive = archive_dir / archive_name(target)
            prefix = verify_candidate(archive, target)
            with tarfile.open(archive, "r:gz") as tar:
                info = json.load(tar.extractfile(f"{prefix}/BUILD-INFO.json"))
            if (info["source_revision"] != revision or
                    info["cargo_lock_sha256"] != sha256(ROOT / "Cargo.lock")):
                raise RuntimeError(f"Archive source does not match checked-out revision: {target}")
            print(f"Verified {target}: {sha256(archive)}", flush=True)
            assets += [archive, archive.with_name(archive.name + ".sha256")]
            if target == "aarch64-apple-darwin":
                formula = render(archive, False)
        notes = directory / "release-notes.md"
        notes.write_text(f"""# AISeeU {version()} — Developer Preview

Experimental Community preview, not a production release.
Source: `{revision}` | Distribution CI: {args.run}.

Includes local-first Rust CLI, SQLite storage, OTLP ingest, estimated cost
coverage, Go source correlation, synthetic retry-cost finding, reports and
read-only MCP tools. No prompts/responses are required for the demo.

Native packages: macOS 15+ Apple Silicon and Ubuntu 22.04 x86-64 baseline.
Archives include SHA-256 checksums, build metadata, SBOM, license and notice
evidence. Packages are unsigned; independent security/license clearance,
authenticated model-session validation and the real Archmazing pilot are
still pending. Estimated cost is not a provider invoice; synthetic findings
are not measured production savings. No automatic code changes.

After the tap is published (macOS Apple Silicon):
`brew install geomichelon/aiseeu/aiseeu`
`aiseeu --version`
`aiseeu demo`
""")
        print(f"Ready: {tag} at {revision}; {'publishing' if args.publish else 'dry run only'}")
        if not args.publish:
            return
        missing(f"repos/{REPO}/git/ref/tags/{tag}")
        missing(f"repos/{REPO}/releases/tags/{tag}")
        missing(f"repos/{TAP}")
        gh("release", "create", tag, *(str(a) for a in assets), "-R", REPO,
           "--target", revision, "--draft", "--prerelease", "--latest=false",
           "--title", f"AISeeU {version()} — Developer Preview", "--notes-file", str(notes))
        # Verify the uploaded draft bytes before making it public.
        uploaded = directory / "uploaded"
        uploaded.mkdir()
        gh("release", "download", tag, "-R", REPO, "--dir", str(uploaded))
        for asset in assets:
            if sha256(uploaded / asset.name) != sha256(asset):
                raise RuntimeError(f"Draft asset mismatch: {asset.name}")
        gh("release", "edit", tag, "-R", REPO, "--draft=false", "--prerelease", "--latest=false")
        if gh("api", f"repos/{REPO}/git/ref/tags/{tag}", "--jq", ".object.sha") != revision:
            raise RuntimeError("Published tag mismatch; stop before creating tap")
        print(f"Published https://github.com/{REPO}/releases/tag/{tag}", flush=True)
        gh("repo", "create", TAP, "--public", "--description", "Homebrew tap for AISeeU", "--add-readme")
        gh("api", "--method", "PUT", f"repos/{TAP}/contents/Formula/aiseeu.rb",
           "-f", f"message=Publish AISeeU {tag} formula",
           "-f", "content=" + base64.b64encode(formula.encode()).decode())
        print(f"Published https://github.com/{TAP}")
        print("brew install geomichelon/aiseeu/aiseeu")


if __name__ == "__main__":
    main()
