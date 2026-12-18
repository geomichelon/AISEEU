"""SPDX-License-Identifier: Apache-2.0
Build and verify an unsigned, development-only candidate archive.
Requires Python 3.11+ and a native Rust release build.
"""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import platform
import re
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGETS = {
    "x86_64-unknown-linux-gnu": ("Linux", "x86_64"),
    "aarch64-apple-darwin": ("Darwin", "arm64"),
}


def version():
    value = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+-alpha\.\d+", value):
        raise ValueError("This candidate pipeline is restricted to alpha versions")
    return value


def sha256(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def run(args, **kwargs):
    return subprocess.check_output(args, text=True, timeout=30, **kwargs).strip()


def archive_name(target):
    return f"aiseeu-{version()}-{target}.tar.gz"


EVIDENCE = {"SBOM.cdx.json", "THIRD-PARTY-NOTICES.txt", "NATIVE-LINKAGE.txt", "NOTICE-REVIEW.json"}


def verify_candidate(archive, target):
    expected = archive_name(target)
    if archive.name != expected:
        raise ValueError(f"Expected {expected}")
    checksum = archive.with_name(archive.name + ".sha256")
    if checksum.read_text() != f"{sha256(archive)}  {archive.name}\n":
        raise ValueError("Candidate checksum mismatch")
    prefix = archive.name.removesuffix(".tar.gz")
    members = {"aiseeu", "LICENSE", "CANDIDATE.md", "BUILD-INFO.json"} | EVIDENCE
    with tarfile.open(archive, "r:gz") as tar:
        items = tar.getmembers()
        if (len(items) != len(members) or
                {i.name for i in items} != {f"{prefix}/{n}" for n in members} or
                any(not i.isfile() for i in items)):
            raise ValueError("Unexpected archive members")
        info = json.loads(tar.extractfile(f"{prefix}/BUILD-INFO.json").read())
        if (info["version"] != version() or info["target"] != target or
                not re.fullmatch(r"[0-9a-f]{40}", info["source_revision"])):
            raise ValueError("Incorrect build metadata")
        review = json.loads(tar.extractfile(f"{prefix}/NOTICE-REVIEW.json").read())
        for key in ("version", "target", "source_revision", "binary_sha256", "cargo_lock_sha256"):
            if review[key] != info[key]:
                raise ValueError(f"Evidence metadata mismatch: {key}")
        if hashlib.sha256(tar.extractfile(f"{prefix}/aiseeu").read()).hexdigest() != info["binary_sha256"]:
            raise ValueError("Binary digest mismatch")
        if set(review["evidence_sha256"]) != EVIDENCE - {"NOTICE-REVIEW.json"}:
            raise ValueError("Unexpected evidence manifest")
        for name, digest in review["evidence_sha256"].items():
            if hashlib.sha256(tar.extractfile(f"{prefix}/{name}").read()).hexdigest() != digest:
                raise ValueError(f"Evidence digest mismatch: {name}")
    return prefix


def package(target, output, evidence_dir):
    if (platform.system(), platform.machine()) != TARGETS[target]:
        raise ValueError("Native runner architecture mismatch")
    binary = ROOT / "target" / target / "release" / "aiseeu"
    if run([str(binary), "--version"]) != f"aiseeu {version()}":
        raise ValueError("Unexpected binary version")
    revision = run(["git", "-C", str(ROOT), "rev-parse", "HEAD"])
    if run(["git", "-C", str(ROOT), "status", "--porcelain", "--untracked-files=no"]):
        raise ValueError("Tracked source files must be clean")
    info = {
        "version": version(), "target": target, "source_revision": revision,
        "rustc": run(["rustc", "--version"], cwd=ROOT),
        "cargo": run(["cargo", "--version"], cwd=ROOT),
        "status": "unsigned-development-candidate",
        "binary_sha256": sha256(binary), "cargo_lock_sha256": sha256(ROOT / "Cargo.lock"),
        "platform_baseline": "macOS 15 Apple Silicon" if target.endswith("darwin") else "Ubuntu 22.04 x86-64",
    }
    output.mkdir(parents=True, exist_ok=True)
    archive = output / archive_name(target)
    prefix = archive.name.removesuffix(".tar.gz")
    payload = {
        "aiseeu": (binary.read_bytes(), 0o755),
        "LICENSE": ((ROOT / "LICENSE").read_bytes(), 0o644),
        "CANDIDATE.md": ((ROOT / "docs/development/CANDIDATE.md").read_bytes(), 0o644),
        "BUILD-INFO.json": ((json.dumps(info, indent=2, sort_keys=True) + "\n").encode(), 0o644),
    }
    for name in EVIDENCE:
        payload[name] = ((evidence_dir / name).read_bytes(), 0o644)
    # Normalize archive headers, not a claim of reproducible Rust binaries.
    with archive.open("wb") as raw, gzip.GzipFile(fileobj=raw, mode="wb", filename="", mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w") as tar:
            for name, (data, mode) in sorted(payload.items()):
                item = tarfile.TarInfo(f"{prefix}/{name}")
                item.size, item.mode, item.mtime = len(data), mode, 0
                tar.addfile(item, io.BytesIO(data))
    archive.with_name(archive.name + ".sha256").write_text(f"{sha256(archive)}  {archive.name}\n")
    verify_candidate(archive, target)
    # Extract only the expected regular binary, not arbitrary archive paths.
    with tempfile.TemporaryDirectory() as tmp, tarfile.open(archive, "r:gz") as tar:
        installed = Path(tmp) / "aiseeu"
        installed.write_bytes(tar.extractfile(f"{prefix}/aiseeu").read())
        installed.chmod(0o755)
        assert run([str(installed), "--version"]) == f"aiseeu {version()}"
        assert "synthetic fixture only" in run([str(installed), "demo"])
    print(archive)
    return archive


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    args = parser.parse_args()
    package(args.target, args.output.resolve(), args.evidence_dir.resolve())
