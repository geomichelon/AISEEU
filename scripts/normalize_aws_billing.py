"""SPDX-License-Identifier: Apache-2.0
Offline normalization of the reviewed Athena CUR 2.0 aggregate query.
No network access, credentials or raw resource/account metadata beyond scope.
"""
import argparse
import csv
import io
import json
from pathlib import Path
import re
import sys

HEADER = ("account", "service", "start_ms", "end_ms", "snapshot_ms", "currency",
          "product_code", "charge_type", "usage_type", "operation",
          "unblended_micros", "source_rows", "cross_boundary_rows")
MAX_BYTES = 8 * 1024 * 1024
MAX_INT = 2**63 - 1


def number(raw, signed=False):
    if not isinstance(raw, str) or not re.fullmatch(r"0|-?[1-9][0-9]{0,18}", raw):
        raise ValueError("noncanonical integer")
    n = int(raw)
    if not (-MAX_INT - 1 if signed else 0) <= n <= MAX_INT:
        raise ValueError("integer outside supported range")
    return n


def label(raw, required=False):
    if not isinstance(raw, str) or len(raw) > 256 or any(not 32 <= ord(c) <= 126 for c in raw):
        raise ValueError("invalid group label")
    if required and not raw:
        raise ValueError("required group label missing")
    return raw or None


def normalize(raw):
    if len(raw) > MAX_BYTES:
        raise ValueError("projection exceeds limit")
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8"), newline=""), strict=True)
    if tuple(reader.fieldnames or ()) != HEADER:
        raise ValueError("unexpected Athena CSV header")
    scope = None
    groups = []
    seen = set()
    for row in reader:
        if len(groups) >= 10000 or None in row or any(v is None for v in row.values()):
            raise ValueError("invalid row or excessive row count")
        current = {
            "account": row["account"], "service": row["service"], "currency": row["currency"],
            **{k: number(row[k]) for k in ("start_ms", "end_ms", "snapshot_ms")}
        }
        if (not re.fullmatch(r"[0-9]{12}", current["account"])
                or current["service"] != "bedrock"
                or not re.fullmatch(r"[A-Z]{3}", current["currency"])
                or not current["start_ms"] < current["end_ms"] <= current["snapshot_ms"]):
            raise ValueError("invalid scope")
        if scope is not None and scope != current:
            raise ValueError("mixed scope")
        scope = current
        if row["product_code"] not in ("AmazonBedrock", "AmazonBedrockService"):
            raise ValueError("unexpected product code")
        key = (row["product_code"], label(row["charge_type"], True),
               label(row["usage_type"]), label(row["operation"]))
        if key in seen:
            raise ValueError("duplicate group")
        seen.add(key)
        count = number(row["source_rows"])
        crossing = number(row["cross_boundary_rows"])
        if count == 0 or crossing != 0:
            raise ValueError("invalid count or crossing billing window")
        groups.append(dict(zip(("product_code", "charge_type", "usage_type", "operation"), key),
                           unblended_micros=str(number(row["unblended_micros"], True)),
                           source_rows=count, cross_boundary_rows=crossing))
    if scope is None:
        raise ValueError("empty export; cost unknown")
    return {"schema": "aiseeu-aws-cur2-v1", **scope, "groups": groups}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--file", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        with args.file.open("rb") as stream:
            result = normalize(stream.read(MAX_BYTES + 1))
        # Exclusive creation prevents overwriting source or previous artifacts.
        with args.output.open("x", encoding="utf-8") as stream:
            json.dump(result, stream, indent=2)
            stream.write("\n")
    except (ValueError, OSError, csv.Error):
        sys.exit("AWS CUR projection rejected or unavailable")


if __name__ == "__main__":
    main()
