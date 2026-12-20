"""SPDX-License-Identifier: Apache-2.0
Workspace-scoped Anthropic Usage and Cost Analytics beta projection.
Offline by default; optional explicitly authorized GET-only extraction.
"""
import argparse
from datetime import datetime, timezone
from decimal import Decimal, ROUND_HALF_EVEN, localcontext
import json
import os
from pathlib import Path
import re
import sys
import time
from urllib.parse import urlencode
from urllib.request import Request, build_opener, ProxyHandler

from billing_export_common import (
    DAY, MAX_BYTES, MAX_PAGES, MAX_ROWS, MAX_I64,
    require, integer, label, decode, load, NoRedirect,
)

MIN_START = 1767225600  # 2026-01-01T00:00:00Z
API_VERSION = "2026-10-21"
BETA = "analytics-usage-cost-2026-08-24"
METRICS = ("uncached_input_tokens", "cache_read_input_tokens", "output_tokens",
           "total_tokens", "requests")


def iso(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def timestamp(value, whole_seconds=False):
    require(isinstance(value, str) and len(value) <= 64, "missing timestamp")
    stamp = datetime.fromisoformat(value.replace("Z", "+00:00"))
    require(stamp.tzinfo is not None and (not whole_seconds or stamp.microsecond == 0),
            "invalid timestamp")
    return integer(int(stamp.timestamp()))


def check_scope(workspace, start, end, snapshot):
    require(isinstance(workspace, str) and re.fullmatch(r"wrkspc_[A-Za-z0-9_-]{1,115}", workspace),
            "explicit workspace ID required")
    require(all(type(v) is int and MIN_START <= v <= 253402300799 for v in (start, end, snapshot)),
            "invalid time")
    require(start % DAY == end % DAY == 0 and DAY <= end - start <= 31 * DAY
            and end <= snapshot, "use a closed UTC interval of 1–31 days")


def page_rows(pages, start, end, snapshot):
    require(isinstance(pages, list) and 0 < len(pages) <= MAX_PAGES, "invalid page count")
    rows, cursors, freshness = [], set(), []
    for index, page in enumerate(pages):
        require(isinstance(page, dict), "invalid page")
        more, cursor = page.get("has_more"), page.get("next_page")
        require(type(more) is bool and more == (index < len(pages) - 1), "incomplete pagination")
        if more:
            require(isinstance(cursor, str) and 0 < len(cursor) <= 2048 and cursor not in cursors,
                    "invalid or repeated cursor")
            cursors.add(cursor)
        else:
            require(cursor is None, "unexpected final cursor")
        refreshed = timestamp(page.get("data_refreshed_at"))
        require(end <= refreshed <= snapshot, "stale, missing or future refresh watermark")
        freshness.append(refreshed)
        data = page.get("data")
        require(isinstance(data, list) and len(rows) + len(data) <= MAX_ROWS, "invalid row count")
        for row in data:
            require(isinstance(row, dict)
                    and timestamp(row.get("starting_at"), True) == start
                    and timestamp(row.get("ending_at"), True) == end,
                    "row does not match requested whole interval")
            rows.append(row)
    return rows, min(freshness)


def groups(row, workspace, names):
    group = row.get("group")
    require(isinstance(group, dict) and group.get("workspace_id") == workspace,
            "foreign or missing workspace")
    require(all(name in group for name in names), "missing group dimension")
    # Grouped dimensions must match our query; reject other populated dimensions.
    require(all(k in ("workspace_id", *names) or v is None for k, v in group.items()),
            "unexpected populated grouping dimension")
    return tuple(label(group[name]) for name in names)


def cents_to_micros(raw):
    require(isinstance(raw, str) and re.fullmatch(r"-?\d{1,18}(?:\.\d{1,18})?", raw),
            "invalid decimal cents")
    with localcontext() as ctx:
        ctx.prec = 60
        micros = int((Decimal(raw) * 10000).to_integral_value(rounding=ROUND_HALF_EVEN))
    require(-MAX_I64 <= micros <= MAX_I64, "cost outside supported range")
    return str(micros)


def normalize(workspace, start, end, snapshot, cost_pages, usage_pages):
    check_scope(workspace, start, end, snapshot)
    costs, cost_fresh = page_rows(cost_pages, start, end, snapshot)
    usage, usage_fresh = page_rows(usage_pages, start, end, snapshot)
    require(costs, "empty costs are not proof of zero charges")
    seen, currencies, cost_rows = set(), set(), []
    for row in costs:
        key = groups(row, workspace, ("model", "cost_type", "token_type"))
        require(key not in seen, "duplicate cost group")
        seen.add(key)
        cost = row.get("cost")
        require(isinstance(cost, dict), "missing cost")
        currency = cost.get("currency")
        require(currency == "USD", "unsupported Analytics currency")
        currencies.add(currency)
        cost_rows.append(dict(zip(("model", "cost_type", "token_type"), key),
                              reported_micros=cents_to_micros(cost.get("amount"))))
    require(len(currencies) == 1, "mixed currencies")
    seen, usage_rows = set(), []
    for row in usage:
        (model,) = groups(row, workspace, ("model",))
        require(model not in seen, "duplicate model group")
        seen.add(model)
        metrics = row.get("usage")
        require(isinstance(metrics, dict), "missing usage")
        result = {"model": model}
        for name in METRICS:
            value = metrics.get(name)
            result[name] = None if value is None else integer(value)
        cache = metrics.get("cache_creation")
        require(cache is None or isinstance(cache, dict), "invalid cache creation")
        for name in ("ephemeral_1h_input_tokens", "ephemeral_5m_input_tokens"):
            value = cache.get(name) if cache else None
            result[name] = None if value is None else integer(value)
        usage_rows.append(result)
    def sort_key(row, fields):
        return tuple((row[f] is not None, row[f] or "") for f in fields)
    cost_rows.sort(key=lambda r: sort_key(r, ("model", "cost_type", "token_type")))
    usage_rows.sort(key=lambda r: sort_key(r, ("model",)))
    return {"schema": "aiseeu-anthropic-billing-v1", "workspace": workspace,
            "currency": currencies.pop(), "start_ms": start * 1000, "end_ms": end * 1000,
            "snapshot_ms": snapshot * 1000, "cost_refreshed_ms": cost_fresh * 1000,
            "usage_refreshed_ms": usage_fresh * 1000,
            "costs": cost_rows, "usage": usage_rows}


def fetch_pages(endpoint, workspace, start, end, key, opener):
    require(endpoint in ("cost", "usage"), "unsupported endpoint")
    query = [("starting_at", iso(start)), ("ending_at", iso(end)), ("limit", 500),
             ("workspace_ids[]", workspace), ("group_by[]", "workspace_id"), ("group_by[]", "model")]
    if endpoint == "cost":
        query.extend([("group_by[]", "cost_type"), ("group_by[]", "token_type")])
    pages, seen, cursor, total_bytes = [], set(), None, 0
    for _ in range(MAX_PAGES):
        params = query + ([("page", cursor)] if cursor is not None else [])
        request = Request("https://api.anthropic.com/v1/organizations/analytics/" + endpoint
                          + "?" + urlencode(params),
                          headers={"x-api-key": key, "anthropic-version": API_VERSION,
                                   "anthropic-beta": BETA, "Accept": "application/json"})
        with opener.open(request, timeout=30) as response:
            data = response.read(MAX_BYTES - total_bytes + 1)
        total_bytes += len(data)
        require(total_bytes <= MAX_BYTES, "response byte limit exceeded")
        page = decode(data)
        require(isinstance(page, dict) and type(page.get("has_more")) is bool, "invalid page")
        pages.append(page)
        if not page["has_more"]:
            return pages
        cursor = page.get("next_page")
        require(isinstance(cursor, str) and 0 < len(cursor) <= 2048 and cursor not in seen, "invalid cursor")
        seen.add(cursor)
    raise ValueError("page limit exceeded")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", required=True)
    parser.add_argument("--start", type=int, required=True, help="UTC epoch seconds")
    parser.add_argument("--end", type=int, required=True, help="exclusive UTC epoch seconds")
    parser.add_argument("--snapshot", type=int, help="actual extraction epoch seconds (offline)")
    parser.add_argument("--cost-pages", type=Path)
    parser.add_argument("--usage-pages", type=Path)
    parser.add_argument("--fetch", action="store_true")
    args = parser.parse_args()
    try:
        if args.fetch:
            require(args.cost_pages is None and args.usage_pages is None and args.snapshot is None,
                    "fetch and offline inputs are mutually exclusive")
            now = int(time.time())
            check_scope(args.workspace, args.start, args.end, now)
            require(now - args.start <= 365 * DAY, "live API lookback exceeds limit")
            key = os.environ.get("ANTHROPIC_ANALYTICS_KEY", "")
            require(bool(key) and not any(c.isspace() for c in key), "analytics key required")
            opener = build_opener(ProxyHandler({}), NoRedirect())
            cost_pages = fetch_pages("cost", args.workspace, args.start, args.end, key, opener)
            usage_pages = fetch_pages("usage", args.workspace, args.start, args.end, key, opener)
            snapshot = int(time.time())
        else:
            require(args.cost_pages and args.usage_pages and args.snapshot is not None, "offline files and snapshot required")
            cost_pages, usage_pages, snapshot = load(args.cost_pages), load(args.usage_pages), args.snapshot
        print(json.dumps(normalize(args.workspace, args.start, args.end, snapshot, cost_pages, usage_pages),
                         ensure_ascii=True, allow_nan=False))
    except (ValueError, TypeError, OSError, ArithmeticError):
        print("Anthropic billing projection rejected; review workspace, window, permissions and response contract.", file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
