#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Verify that accepted Apple submission evidence matches the unpacked executable."""
import hashlib
import json
import pathlib
import sys
import uuid


def verify(binary, evidence):
    info = json.loads(pathlib.Path(evidence).read_text())
    if (info.get("schema") != "aiseeu.apple-notarization.v1"
            or info.get("status") != "Accepted"
            or info.get("ticket") != "online"):
        raise ValueError("Missing accepted Apple notarization evidence")
    uuid.UUID(info["submission_id"])
    with pathlib.Path(binary).open("rb") as handle:
        digest = hashlib.file_digest(handle, "sha256").hexdigest()
    if digest != info.get("binary_sha256"):
        raise ValueError("Notarized binary digest mismatch")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: verify_notarization.py BINARY EVIDENCE")
    verify(*sys.argv[1:])
