"""SPDX-License-Identifier: Apache-2.0
Project-owned allowlist -> private Replicate prediction metadata projection.
Offline by default. Optional GET-only retrieval of explicitly selected IDs.
"""
import argparse
from datetime import datetime, timezone
from decimal import Decimal, ROUND_HALF_EVEN
import json
import os
from pathlib import Path
import re
import sys
import time
from urllib.request import Request, build_opener, ProxyHandler

from billing_export_common import MAX_BYTES, MAX_I64, require, decode, load, integer, NoRedirect

MAX_PREDICTIONS = 500
STATUSES = {"starting", "processing", "succeeded", "failed", "canceled", "aborted"}
ID = re.compile(r"[A-Za-z0-9_-]{1,128}")
SCOPE = re.compile(r"[A-Za-z0-9._-]{1,128}")
MODEL = re.compile(r"[A-Za-z0-9._-]{1,100}/[A-Za-z0-9._-]{1,100}")


def timestamp(raw):
    require(isinstance(raw, str) and len(raw) <= 64, "invalid timestamp")
    value = datetime.fromisoformat(raw.replace("Z", "+00:00"))
    require(value.tzinfo is not None, "timestamp must include UTC offset")
    delta = value.astimezone(timezone.utc) - datetime(1970, 1, 1, tzinfo=timezone.utc)
    return integer(delta.days * 86400000 + delta.seconds * 1000 + delta.microseconds // 1000)


def duration(raw):
    if raw is None:
        return None
    require(type(raw) in (Decimal, int), "invalid duration")
    seconds = Decimal(raw)
    require(seconds.is_finite() and 0 <= seconds <= Decimal(86400 * 31)
            and seconds.as_tuple().exponent >= -18, "unsupported duration")
    return integer(int((seconds * 1000000).to_integral_value(rounding=ROUND_HALF_EVEN)))


def check_manifest(manifest):
    require(isinstance(manifest, dict) and set(manifest) ==
            {"schema", "project", "revision", "predictions"}, "invalid manifest")
    require(manifest["schema"] == "aiseeu-replicate-manifest-v1", "unsupported manifest")
    for field in ("project", "revision"):
        require(isinstance(manifest[field], str) and SCOPE.fullmatch(manifest[field]), "invalid project scope")
    rows = manifest["predictions"]
    require(isinstance(rows, list) and 0 < len(rows) <= MAX_PREDICTIONS, "invalid prediction count")
    seen = {}
    for row in rows:
        require(isinstance(row, dict) and set(row) == {"id", "billing_mode", "output_units"},
                "unexpected manifest fields")
        ident = row["id"]
        require(isinstance(ident, str) and ID.fullmatch(ident) and ident not in seen, "invalid or duplicate ID")
        require(row["billing_mode"] in ("public_on_demand", "unknown"), "invalid billing mode")
        if row["output_units"] is not None:
            require(integer(row["output_units"]) > 0, "invalid output units")
        seen[ident] = row
    return seen


def normalize(manifest, rows, snapshot_ms):
    allowed = check_manifest(manifest)
    integer(snapshot_ms)
    require(isinstance(rows, list) and len(rows) == len(allowed), "incomplete allowlist")
    projected = {}
    for row in rows:
        require(isinstance(row, dict), "invalid prediction")
        ident = row.get("id")
        require(isinstance(ident, str) and ident in allowed and ident not in projected,
                "unexpected or duplicate prediction")
        model, version, status = row.get("model"), row.get("version"), row.get("status")
        require(isinstance(model, str) and MODEL.fullmatch(model), "invalid model")
        require(version is None or (isinstance(version, str) and ID.fullmatch(version)), "invalid version")
        require(status in STATUSES, "unsupported status")
        created = timestamp(row.get("created_at"))
        started = timestamp(row["started_at"]) if row.get("started_at") is not None else None
        completed = timestamp(row["completed_at"]) if row.get("completed_at") is not None else None
        require(created <= snapshot_ms and (started is None or created <= started <= snapshot_ms)
                and (completed is None or (started if started is not None else created) <= completed <= snapshot_ms),
                "inconsistent prediction timestamps")
        metrics = row.get("metrics")
        require(metrics is None or isinstance(metrics, dict), "invalid metrics")
        metrics = metrics or {}
        predict = duration(metrics.get("predict_time"))
        total = duration(metrics.get("total_time"))
        require(predict is None or total is None or predict <= total, "inconsistent duration metrics")
        metadata = allowed[ident]
        projected[ident] = {"id": ident, "model": model, "version": version, "status": status,
                            "created_ms": created, "started_ms": started, "completed_ms": completed,
                            "predict_us": predict, "total_us": total,
                            "billing_mode": metadata["billing_mode"], "output_units": metadata["output_units"]}
    return {"schema": "aiseeu-replicate-predictions-v1", "project": manifest["project"],
            "revision": manifest["revision"], "snapshot_ms": snapshot_ms,
            "predictions": [projected[ident] for ident in sorted(projected)]}


def fetch_rows(manifest, token, opener):
    ids = check_manifest(manifest)
    rows, total_bytes = [], 0
    for ident in sorted(ids):
        request = Request("https://api.replicate.com/v1/predictions/" + ident,
                          headers={"Authorization": "Bearer " + token, "Accept": "application/json"})
        with opener.open(request, timeout=30) as response:
            data = response.read(MAX_BYTES - total_bytes + 1)
        total_bytes += len(data)
        require(total_bytes <= MAX_BYTES, "response byte limit exceeded")
        row = decode(data)
        require(isinstance(row, dict) and row.get("id") == ident, "unexpected prediction response")
        rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--predictions", type=Path, help="private offline array of prediction objects")
    parser.add_argument("--snapshot-ms", type=int)
    parser.add_argument("--fetch", action="store_true")
    args = parser.parse_args()
    try:
        manifest = load(args.manifest)
        check_manifest(manifest)
        if args.fetch:
            require(args.predictions is None and args.snapshot_ms is None, "choose fetch or offline")
            key = os.environ.get("REPLICATE_API_TOKEN", "")
            require(bool(key) and not any(c.isspace() for c in key), "token required")
            rows = fetch_rows(manifest, key, build_opener(ProxyHandler({}), NoRedirect()))
            snapshot = time.time_ns() // 1000000
        else:
            require(args.predictions is not None and args.snapshot_ms is not None, "offline file and snapshot required")
            rows, snapshot = load(args.predictions), args.snapshot_ms
        print(json.dumps(normalize(manifest, rows, snapshot), ensure_ascii=True, allow_nan=False))
    except (ValueError, TypeError, OSError, ArithmeticError):
        print("Replicate metadata projection rejected; review allowlist, snapshot and response contract.", file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
