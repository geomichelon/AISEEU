"""SPDX-License-Identifier: Apache-2.0
Inventory the locked Cargo graph and collect discoverable third-party notices.
Review aid, not a complete legal redistribution attestation or binary SBOM.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense|patents)([._-].*|$)", re.I)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    lock = (ROOT / "Cargo.lock").read_bytes()
    locked = {(p["name"], p["version"], p.get("source")): p
              for p in tomllib.loads(lock.decode())["package"]}
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"],
        cwd=ROOT, timeout=180,
    ))
    packages = []
    for p in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        source = p.get("source")
        if source is None:
            continue
        key = (p["name"], p["version"], source)
        if key not in locked or not locked[key].get("checksum"):
            raise ValueError(f"Unverified registry package: {p['name']} {p['version']}")
        crate = Path(p["manifest_path"]).resolve().parent
        if not re.fullmatch(r"[A-Za-z0-9_-]+", p["name"]) or not re.fullmatch(r"[A-Za-z0-9.+-]+", p["version"]):
            raise ValueError("Unexpected crate identity")
        target = output / "notices" / f"{p['name']}-{p['version']}"
        files = {f for f in crate.rglob("*") if f.is_file() and
                 (NOTICE.fullmatch(f.name) or "licenses" in f.relative_to(crate).parts)}
        if p.get("license_file"):
            declared = crate / p["license_file"]
            if declared.is_file():
                files.add(declared)
        copied = []
        for f in sorted(files):
            if not f.resolve().is_relative_to(crate) or f.is_symlink():
                raise ValueError(f"Unexpected notice path in {p['name']}")
            rel = f.relative_to(crate)
            dest = target / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dest)
            copied.append(str(rel))
        packages.append({
            "name": p["name"], "version": p["version"], "source": source,
            "checksum": locked[key]["checksum"], "license_expression": p.get("license"),
            "declared_license_file": p.get("license_file"),
            "collected_notice_files": copied,
            "requires_notice_review": not copied or bool(p.get("license_file") and
                p["license_file"] not in copied),
        })
    result = {
        "format": "aiseeu-cargo-inventory-v1",
        "scope": "resolved Cargo graph including build, development and platform dependencies",
        "source_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "cargo_lock_sha256": hashlib.sha256(lock).hexdigest(),
        "packages": packages,
        "limitations": "Not a shipment-specific SBOM. Embedded C code, Rust stdlib, system libraries, notices in nonstandard files and actual binary linkage need independent review.",
    }
    (output / "inventory.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(f"Registry package versions inventoried: {len(packages)}")
    print(f"Packages with discovered notice files: {sum(bool(p['collected_notice_files']) for p in packages)}")
    print(f"Packages requiring explicit notice follow-up: {sum(p['requires_notice_review'] for p in packages)}")
    for license, count in sorted(Counter(str(p["license_expression"]) for p in packages).items()):
        print(f"{count}: {license}")


if __name__ == "__main__":
    main()
