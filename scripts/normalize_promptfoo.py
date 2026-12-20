"""SPDX-License-Identifier: Apache-2.0
Private Promptfoo EvaluateSummary v3 -> allowlisted AISeeU evidence.
No execution of configs, test code, providers, hooks or network requests.
"""
import argparse
from datetime import datetime, timezone
from decimal import Decimal, ROUND_HALF_UP
import json
from pathlib import Path
import re
import sys

MAX_BYTES = 64 * 1024 * 1024
MAX_CELLS = 10_000
MAX_CONFIGS = 32
ID = re.compile(r"[a-zA-Z0-9._-]{1,128}")


def object_pairs(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def reject_constant(_):
    raise ValueError("nonfinite JSON number")


def load(path, limit=MAX_BYTES):
    with path.open("rb") as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError("input too large")
    return json.loads(raw, parse_float=Decimal, parse_constant=reject_constant,
                      object_pairs_hook=object_pairs)


def ident(value):
    if not isinstance(value, str) or not ID.fullmatch(value):
        raise ValueError("invalid reviewed identifier")
    return value


def index(value):
    if type(value) is not int or not 0 <= value < MAX_CELLS:
        raise ValueError("invalid cell index")
    return value


def raw_id(value):
    if not isinstance(value, str) or not 0 < len(value) <= 1024:
        raise ValueError("invalid source identity")
    return value


def scaled(value, upper, factor):
    if type(value) not in (int, Decimal) or not 0 <= value <= upper:
        raise ValueError("unsupported numeric metric")
    return int((Decimal(value) * factor).to_integral_value(rounding=ROUND_HALF_UP))


def optional_metric(value, upper, factor, zero_unknown=False):
    if value is None:
        return None
    result = scaled(value, upper, factor)
    return None if zero_unknown and value == 0 else result


def timestamp(value):
    if not isinstance(value, str) or len(value) > 40:
        raise ValueError("invalid timestamp")
    instant = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if instant.tzinfo is None:
        raise ValueError("missing timestamp timezone")
    delta = instant.astimezone(timezone.utc) - datetime(1970, 1, 1, tzinfo=timezone.utc)
    result = delta.days * 86400000 + delta.seconds * 1000 + delta.microseconds // 1000
    if result < 0:
        raise ValueError("timestamp precedes epoch")
    return result


def exact(value, keys):
    if not isinstance(value, dict) or set(value) != set(keys):
        raise ValueError("unexpected projection manifest fields")


def normalize(export, manifest):
    exact(manifest, ("schema", "project", "revision", "run_id", "configurations", "test_indices"))
    if manifest["schema"] != "aiseeu-promptfoo-manifest-v1":
        raise ValueError("unsupported manifest")
    scope = {k: ident(manifest[k]) for k in ("project", "revision", "run_id")}
    configs = manifest["configurations"]
    tests = manifest["test_indices"]
    if not isinstance(configs, list) or not 1 <= len(configs) <= MAX_CONFIGS:
        raise ValueError("invalid configuration count")
    if not isinstance(tests, list) or not 1 <= len(tests) or len(tests) * len(configs) > MAX_CELLS:
        raise ValueError("invalid expected grid size")
    test_ids = set(map(index, tests))
    if len(test_ids) != len(tests):
        raise ValueError("duplicate expected test")
    by_column = {}
    names = set()
    for cfg in configs:
        exact(cfg, ("prompt_idx", "alias", "provider_id", "prompt_id"))
        col = index(cfg["prompt_idx"])
        alias = ident(cfg["alias"])
        if col in by_column or alias in names:
            raise ValueError("duplicate configuration")
        names.add(alias)
        by_column[col] = (alias, raw_id(cfg["provider_id"]), raw_id(cfg["prompt_id"]))
    if not isinstance(export, dict):
        raise ValueError("invalid export")
    summary = export if "version" in export else export.get("results")
    if not isinstance(summary, dict) or type(summary.get("version")) is not int or summary["version"] != 3:
        raise ValueError("unsupported Promptfoo summary version")
    evaluated_ms = timestamp(summary.get("timestamp"))
    rows = summary.get("results")
    if not isinstance(rows, list) or len(rows) != len(tests) * len(configs):
        raise ValueError("incomplete or oversized evaluation grid")
    seen = set()
    cells = []
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError("invalid evaluation row")
        col, test = index(row.get("promptIdx")), index(row.get("testIdx"))
        if col not in by_column or test not in test_ids or (col, test) in seen:
            raise ValueError("foreign or duplicate evaluation cell")
        seen.add((col, test))
        alias, provider_id, prompt_id = by_column[col]
        provider = row.get("provider")
        if not isinstance(provider, dict) or provider.get("id") != provider_id or row.get("promptId") != prompt_id:
            raise ValueError("configuration identity mismatch")
        success, reason = row.get("success"), row.get("failureReason")
        if type(success) is not bool or type(reason) is not int or reason not in (0, 1, 2) or success != (reason == 0):
            raise ValueError("inconsistent result status")
        response = row.get("response")
        if response is not None and not isinstance(response, dict):
            raise ValueError("invalid provider response")
        cache = (response or {}).get("cached")
        if cache is not None and type(cache) is not bool:
            raise ValueError("invalid cache status")
        cells.append({
            "configuration": alias, "test_idx": test,
            "outcome": ("pass", "assertion_failure", "error")[reason],
            "cache": "unknown" if cache is None else ("cached" if cache else "fresh"),
            "score_ppm": optional_metric(row.get("score"), 1, 1_000_000) if reason != 2 else None,
            "latency_us": optional_metric(row.get("latencyMs"), 86_400_000, 1000),
            "reported_cost_micros": optional_metric(row.get("cost"), 1_000_000, 1_000_000, True),
        })
    return {"schema": "aiseeu-promptfoo-evaluation-v1", **scope, "evaluated_ms": evaluated_ms,
            "configurations": sorted(names), "test_indices": sorted(test_ids),
            "cells": sorted(cells, key=lambda row: (row["configuration"], row["test_idx"]))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--file", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        result = normalize(load(args.file), load(args.manifest, 1024 * 1024))
        encoded = json.dumps(result, indent=2) + "\n"
        if len(encoded.encode()) > 8 * 1024 * 1024:
            raise ValueError("projection exceeds CLI limit")
        with args.output.open("x", encoding="utf-8") as stream:
            stream.write(encoded)
    except (OSError, ValueError, ArithmeticError, RecursionError):
        sys.exit("Promptfoo projection rejected or unavailable")


if __name__ == "__main__":
    main()
