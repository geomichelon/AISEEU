"""SPDX-License-Identifier: Apache-2.0
Prepare target-specific Cargo SBOM, license evidence and native linkage.
Requires a checksum-verified cargo-cyclonedx 0.5.10 and a native build.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib
import time
import urllib.error
import urllib.request

from dependency_inventory import NOTICE, ROOT
from package_candidate import TARGETS, sha256, version

UPSTREAM = {
    "opentelemetry": "open-telemetry/opentelemetry-rust",
    "opentelemetry_sdk": "open-telemetry/opentelemetry-rust",
    "tree-sitter-go": "tree-sitter/tree-sitter-go",
    "tree-sitter": "tree-sitter/tree-sitter",
    "tree-sitter-c-sharp": "tree-sitter/tree-sitter-c-sharp",
    "tree-sitter-java": "tree-sitter/tree-sitter-java",
    "tree-sitter-javascript": "tree-sitter/tree-sitter-javascript",
    "tree-sitter-python": "tree-sitter/tree-sitter-python",
    "tree-sitter-typescript": "tree-sitter/tree-sitter-typescript",
    "tree-sitter-swift": "alex-pinkus/tree-sitter-swift",
}
FOLLOW_UP = set(UPSTREAM) | {"r-efi", "rsqlite-vfs", "wasip2"}


def run(args):
    return subprocess.check_output(args, cwd=ROOT, timeout=180, text=True)


def native_graph(metadata):
    packages = {p["id"]: p for p in metadata["packages"]}
    roots = [p["id"] for p in packages.values()
             if p["name"] == "aiseeu-cli" and p["id"] in metadata["workspace_members"]]
    if len(roots) != 1:
        raise ValueError("Expected exactly one CLI root")
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    seen, pending = set(), roots[:]
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        pending.extend(d["pkg"] for d in nodes[key]["deps"]
                       if any(k["kind"] != "dev" for k in d["dep_kinds"]))
    return [packages[k] for k in sorted(seen)]


def fetch_notice(url):
    # Retry only transient HTTP/transport failures on the exact pinned URL.
    # Never substitute content or suppress a required notice after exhaustion.
    for delay in (1, 3, 7, None):
        try:
            with urllib.request.urlopen(url, timeout=15) as response:
                return response.read(1024 * 1024 + 1)
        except urllib.error.HTTPError as error:
            if error.code not in (429, 500, 502, 503, 504) or delay is None:
                raise
        except (urllib.error.URLError, TimeoutError):
            if delay is None:
                raise
        print("Transient upstream notice retrieval failure; retrying pinned URL", flush=True)
        time.sleep(delay)
    raise RuntimeError("Unreachable notice retry state")


def upstream_notices(package, crate):
    name = package["name"]
    if name not in UPSTREAM:
        return []
    vcs = json.loads((crate / ".cargo_vcs_info.json").read_text())
    commit = vcs["git"]["sha1"]
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Invalid upstream commit")
    result = []
    for filename in ("LICENSE", "NOTICE", "NOTICE.txt", "NOTICE.md", "COPYRIGHT"):
        url = f"https://raw.githubusercontent.com/{UPSTREAM[name]}/{commit}/{filename}"
        try:
            data = fetch_notice(url)
        except urllib.error.HTTPError as error:
            if error.code == 404 and filename != "LICENSE":
                continue
            raise
        if not data or len(data) > 1024 * 1024:
            raise ValueError(f"Unexpected upstream notice size: {url}")
        result.append((url, data))
    return result


def prepare(target, output):
    output.mkdir(parents=True, exist_ok=True)
    lock_path = ROOT / "Cargo.lock"
    lock_hash = sha256(lock_path)
    locked = {(p["name"], p["version"], p.get("source")): p
              for p in tomllib.loads(lock_path.read_text())["package"]}
    metadata = json.loads(run(["cargo", "metadata", "--locked", "--format-version", "1",
                               "--filter-platform", target]))
    graph = native_graph(metadata)
    records = []
    with (output / "THIRD-PARTY-NOTICES.txt").open("wb") as bundle:
        bundle.write(b"AISeeU target-specific third-party notice collection\n"
                     b"Review aid; not a complete redistribution determination.\n")
        for p in sorted(graph, key=lambda p: (p["name"], p["version"])):
            if p.get("source") is None:
                continue
            key = (p["name"], p["version"], p["source"])
            checksum = locked[key].get("checksum")
            if not checksum:
                raise ValueError(f"Missing registry checksum: {key}")
            crate = Path(p["manifest_path"]).resolve().parent
            files = {f for f in crate.rglob("*") if f.is_file() and
                     (NOTICE.fullmatch(f.name) or "licenses" in f.relative_to(crate).parts)}
            if p.get("license_file"):
                declared = crate / p["license_file"]
                if not declared.is_file():
                    raise ValueError(f"Missing declared license: {key}")
                files.add(declared)
            entries = []
            for f in sorted(files):
                if f.is_symlink() or not f.resolve().is_relative_to(crate):
                    raise ValueError(f"Unsafe notice path: {f}")
                entries.append((str(f.relative_to(crate)), f.read_bytes()))
            if not entries:
                entries.extend(upstream_notices(p, crate))
            if not entries:
                raise ValueError(f"Missing native notice: {key}")
            if p["name"] == "libsqlite3-sys":
                sqlite = crate / "sqlite3" / "sqlite3.c"
                with sqlite.open("rb") as handle:
                    header = handle.read(262144)
                comments = [comment for comment in re.findall(rb"/\*.*?\*/", header, re.S)
                            if b"blessing" in comment.lower() or b"public domain" in comment.lower()
                            or b"disclaims copyright" in comment.lower()]
                if not comments:
                    raise ValueError("Review SQLite embedded source notice")
                entries.append(("sqlite3/sqlite3.c (opening notices)", b"\n\n".join(comments)))
            collected = []
            for source, data in entries:
                digest = hashlib.sha256(data).hexdigest()
                bundle.write(f"\n----- {p['name']} {p['version']} | {source} | SHA256 {digest} -----\n".encode())
                bundle.write(data + b"\n")
                collected.append({"source": source, "sha256": digest})
            records.append({"name": p["name"], "version": p["version"],
                            "source": p["source"], "checksum": checksum,
                            "license_expression": p.get("license"), "notices": collected})
    manifest = ROOT / "crates/aiseeu-cli/Cargo.toml"
    run(["cargo", "cyclonedx", "--manifest-path", str(manifest), "--format", "json",
         "--describe", "binaries", "--target", target, "--target-in-filename",
         "--spec-version", "1.5"])
    candidates = list(manifest.parent.glob(f"aiseeu*{target}.cdx.json"))
    if len(candidates) != 1:
        raise ValueError(f"Expected one CLI SBOM, found {candidates}")
    bom_path = candidates[0]
    bom = json.loads(bom_path.read_text())
    root = bom["metadata"]["component"]
    if bom["bomFormat"] != "CycloneDX" or bom["specVersion"] != "1.5" or root["version"] != version():
        raise ValueError("Invalid SBOM metadata")
    if not bom.get("components"):
        raise ValueError("Empty SBOM")
    (output / "SBOM.cdx.json").write_bytes(bom_path.read_bytes())
    bom_path.unlink()
    if sha256(lock_path) != lock_hash:
        raise ValueError("SBOM generation modified Cargo.lock")
    binary = ROOT / "target" / target / "release" / "aiseeu"
    linkage = ["file", str(binary)]
    inspect = ["otool", "-L", str(binary)] if target.endswith("darwin") else ["ldd", str(binary)]
    (output / "NATIVE-LINKAGE.txt").write_text(run(linkage) + run(inspect) + run(["rustc", "-vV"]))
    names = {p["name"] for p in records}
    follow_up = {name: ("notice collected" if name in names else "not in target Cargo graph")
                 for name in sorted(FOLLOW_UP)}
    evidence = {
        "target": target, "version": version(),
        "source_revision": run(["git", "rev-parse", "HEAD"]).strip(),
        "binary_sha256": sha256(binary), "cargo_lock_sha256": lock_hash,
        "packages": records, "previous_follow_up": follow_up,
        "limitations": "Target-filtered Cargo graph (normal and build dependencies, no dev edges); not binary introspection. Host build dependencies, native libraries, Rust standard library and complete legal obligations require independent review. SBOM structural checks are not full schema validation.",
        "evidence_sha256": {name: sha256(output / name) for name in
                            ("SBOM.cdx.json", "THIRD-PARTY-NOTICES.txt", "NATIVE-LINKAGE.txt")},
    }
    (output / "NOTICE-REVIEW.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    print(f"{target}: {len(records)} registry packages with notices; {len(bom['components'])} SBOM components")
    print(json.dumps(follow_up, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    prepare(args.target, args.output.resolve())
