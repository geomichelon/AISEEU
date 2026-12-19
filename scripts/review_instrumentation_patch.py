#!/usr/bin/env python3
"""SPDX-License-Identifier: Apache-2.0
Review or explicitly apply an owner/agent-written instrumentation patch.
No model calls, no automatic source generation, no commits.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

MAX_BYTES = 256 * 1024
RELATIVE = re.compile(r"[A-Za-z0-9._-]{1,128}(?:/[A-Za-z0-9._-]{1,128})*\Z")
OID = re.compile(r"(?:[0-9a-f]{40}|[0-9a-f]{64})\Z")


def bounded(path, limit):
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise ValueError("regular file required")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError("input too large")
    return data


def git(root, *args, data=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0", GIT_ALLOW_PROTOCOL="", GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null")
    out = subprocess.run(["git", "--no-pager", "--no-replace-objects", "--literal-pathspecs", "-C", str(root), *args], input=data, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=15, env=env)
    if out.returncode or len(out.stdout) > 2 * MAX_BYTES:
        raise ValueError("local Git validation failed")
    return out.stdout


def rel(path):
    if not isinstance(path, str) or len(path) > 256 or not RELATIVE.fullmatch(path) or any(part in (".", "..", ".git", ".aiseeu") or part.startswith(".") for part in path.split("/")):
        raise ValueError("unsupported source path")
    return path


def review(root, plan, patch, approved=None):
    root = Path(git(root, "rev-parse", "--show-toplevel").decode().strip()).resolve()
    revision = git(root, "rev-parse", "--verify", "HEAD^{commit}").decode().strip()
    if plan.get("schema") != "aiseeu.instrumentation-plan.v1" or plan.get("revision") != revision or not OID.fullmatch(revision):
        raise ValueError("stale or invalid instrumentation plan")
    if git(root, "status", "--porcelain", "--untracked-files=no"):
        raise ValueError("tracked worktree and index must be clean")
    sites = plan.get("sites")
    if not isinstance(sites, list) or len(sites) > 256:
        raise ValueError("invalid plan sites")
    allowed = {}
    for site in sites:
        path, blob = rel(site["file"]), site["blob"]
        if not isinstance(blob, str) or not OID.fullmatch(blob) or (path in allowed and allowed[path] != blob):
            raise ValueError("invalid committed blob")
        allowed[path] = blob
    # Only ordinary modifications to existing files. No rename, mode, binary,
    # creation/deletion or submodule changes. Check the complete patch, not
    # separate paths or user-provided header labels.
    if not patch or b"\x00" in patch:
        raise ValueError("text patch required")
    if git(root, "apply", "--summary", data=patch).strip():
        raise ValueError("file creation, removal, rename or mode change not allowed")
    records = git(root, "apply", "--numstat", "-z", data=patch).split(b"\0")
    names = []
    for row in records[:-1]:
        added, removed, path = row.decode("utf-8").split("\t", 2)
        if not added.isdecimal() or not removed.isdecimal():
            raise ValueError("binary changes not allowed")
        name = rel(path)
        if name not in allowed or name in names:
            raise ValueError("patch scope differs from reviewed sites")
        entry = git(root, "ls-tree", "-z", revision, "--", name)
        if entry not in [f"100644 blob {allowed[name]}\t{name}\0".encode(), f"100755 blob {allowed[name]}\t{name}\0".encode()]:
            raise ValueError("committed source mismatch")
        target = root / name
        if target.is_symlink() or not target.is_file() or target.resolve() != target:
            raise ValueError("source is not a regular worktree file")
        names.append(name)
    if not 1 <= len(names) <= 16:
        raise ValueError("empty or oversized patch scope")
    git(root, "apply", "--check", "--index", "--whitespace=error", data=patch)
    digest = hashlib.sha256(patch).hexdigest()
    if approved is not None:
        if approved != digest:
            raise ValueError("approval digest does not match patch bytes")
        # The operator must use an exclusive trusted worktree. This final
        # check detects intervening edits but cannot lock other processes.
        if git(root, "rev-parse", "--verify", "HEAD^{commit}").decode().strip() != revision or git(root, "status", "--porcelain", "--untracked-files=no"):
            raise ValueError("worktree changed during review")
        git(root, "apply", "--whitespace=error", data=patch)
    return {"mode": "applied_unstaged" if approved else "preview_only", "revision": revision, "patch_sha256": digest, "files": names, "semantic_validation": "not_performed", "next": "Run fake-provider, retry, cancellation, redaction and exporter failure tests; review git diff before committing."}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--plan", required=True)
    parser.add_argument("--patch", required=True)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--approve-sha256")
    args = parser.parse_args()
    if args.apply != bool(args.approve_sha256):
        parser.error("--apply and --approve-sha256 must be used together")
    try:
        plan = json.loads(bounded(args.plan, 2 * MAX_BYTES))
        patch = bounded(args.patch, MAX_BYTES)
        print(json.dumps(review(args.repo, plan, patch, args.approve_sha256)))
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError):
        print("Instrumentation patch refused; verify scope, clean tree, committed blobs, patch and approval digest.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
