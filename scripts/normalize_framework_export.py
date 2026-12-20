#!/usr/bin/env python3
"""SPDX-License-Identifier: Apache-2.0
Normalize owner-reviewed, projected LangSmith/LiteLLM JSON records offline.
No network, credentials, provider inference, or gateway installation.
"""
import argparse
import json
from pathlib import Path
import re
import sys
from datetime import timedelta

from export_observability import attribute, instant, normalize_attempt, require_id

MAX_BYTES = 2 * 1024 * 1024
MAX_ROWS = 1000


def normalize_row(source, row, project, revision, environment, start, end):
    if not isinstance(row, dict):
        raise ValueError("record must be an object")
    if source == "langsmith":
        if row.get("run_type") != "llm":
            return None
        metadata = row["extra"]["metadata"]
        event_id, began, ended = row["id"], row["start_time"], row["end_time"]
    elif source == "litellm":
        metadata = row["metadata"]
        event_id, began, ended = row["request_id"], row["startTime"], row["endTime"]
    else:
        raise ValueError("unsupported source")
    if not isinstance(metadata, dict):
        raise ValueError("metadata must be an object")
    # A logical LLM run or gateway request may represent multiple provider attempts.
    # Only a producer-attested individual attempt is accepted; never infer retries.
    if attribute(metadata, "aiseeu.record_kind") != "provider_attempt":
        return None
    if attribute(metadata, "aiseeu.environment") != environment:
        return None
    return normalize_attempt(source, event_id, metadata, began, ended,
                             project, revision, start, end)


def collect(args):
    project, revision = require_id(args.project), require_id(args.revision)
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", revision):
        raise ValueError("full revision required")
    environment = require_id(args.environment)
    start, end = instant(args.start), instant(args.end)
    if not start < end or end - start > timedelta(hours=24):
        raise ValueError("select a window of at most 24 hours")
    path = Path(args.file)
    if path.is_symlink() or not path.is_file():
        raise ValueError("expected a regular local JSON file")
    with path.open("rb") as handle:
        raw = handle.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("export exceeds byte limit")
    rows = json.loads(raw)
    if not isinstance(rows, list) or not 1 <= len(rows) <= MAX_ROWS:
        raise ValueError("expected 1 to 1000 projected records")
    attempts, skipped = [], 0
    for row in rows:
        try:
            item = normalize_row(args.source, row, project, revision, environment, start, end)
        except (ValueError, KeyError, TypeError, OverflowError):
            item = None
        if item is None:
            skipped += 1
        else:
            attempts.append(item)
    return {"schema": "aiseeu.external-attempts.v1", "source": args.source,
            "project": project, "revision": revision, "attempts": attempts,
            "skipped_rows": skipped, "complete_query": False}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source", choices=("langsmith", "litellm"))
    p.add_argument("--file", required=True)
    for name in ("project", "revision", "environment", "start", "end"):
        p.add_argument("--" + name, required=True)
    args = p.parse_args()
    try:
        result = collect(args)
        encoded = json.dumps(result, separators=(",", ":"))
        if not result["attempts"]:
            raise ValueError("no explicitly scoped individual attempts")
        if len(encoded.encode()) > 1024 * 1024:
            raise ValueError("normalized export too large")
        print(encoded)
    except (ValueError, TypeError, OSError, OverflowError):
        print("Offline framework import failed; review the local projection, scope and attempt markers. No raw content exported.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
