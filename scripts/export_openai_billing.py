"""SPDX-License-Identifier: Apache-2.0
Project-scoped OpenAI Costs and Completions Usage projection.
Offline by default; explicitly authorized GET-only extraction is optional.
"""
import argparse
from decimal import Decimal, ROUND_HALF_EVEN, localcontext
import json
import os
from pathlib import Path
import re
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import (Request, build_opener, HTTPRedirectHandler, ProxyHandler)

DAY = 86400
MAX_BYTES = 8 * 1024 * 1024
MAX_PAGES = 32
MAX_ROWS = 10000
MAX_I64 = 2**63 - 1
METRICS = ("num_model_requests", "input_tokens", "output_tokens", "input_cached_tokens")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def integer(v):
    require(type(v) is int and 0 <= v <= MAX_I64, "invalid integer")
    return v


def label(v):
    require(v is None or (isinstance(v, str) and 0 < len(v) <= 256
                          and all(32 <= ord(c) <= 126 for c in v)), "invalid group label")
    return v


def decode(data):
    require(len(data) <= MAX_BYTES, "input exceeds byte limit")

    def pairs(items):
        out = {}
        for key, value in items:
            require(key not in out, "duplicate JSON field")
            out[key] = value
        return out

    def nonfinite(_):
        raise ValueError("nonfinite JSON")

    return json.loads(data, parse_float=Decimal, parse_constant=nonfinite, object_pairs_hook=pairs)


def load(path):
    with Path(path).open("rb") as f:
        return decode(f.read(MAX_BYTES + 1))


def check_scope(project, start, end, snapshot):
    require(isinstance(project, str) and re.fullmatch(r"proj_[A-Za-z0-9_-]{1,120}", project), "invalid project ID")
    require(all(type(v) is int and 0 <= v <= MAX_I64 // 1000 for v in (start, end, snapshot)), "invalid time")
    require(start % DAY == end % DAY == 0 and DAY <= end - start <= 31 * DAY
            and end <= snapshot, "use a closed UTC window of 1–31 whole days")


def pages_to_buckets(pages, start, end):
    require(isinstance(pages, list) and 0 < len(pages) <= MAX_PAGES, "invalid page count")
    buckets, cursors = [], set()
    expected = start
    for idx, page in enumerate(pages):
        require(isinstance(page, dict) and page.get("object") == "page", "invalid page")
        more = page.get("has_more")
        cursor = page.get("next_page")
        require(type(more) is bool and more == (idx < len(pages) - 1), "incomplete pagination")
        if more:
            require(isinstance(cursor, str) and 0 < len(cursor) <= 2048 and cursor not in cursors,
                    "invalid or repeated cursor")
            cursors.add(cursor)
        else:
            require(cursor is None, "unexpected final cursor")
        data = page.get("data")
        require(isinstance(data, list), "invalid page data")
        for bucket in data:
            require(isinstance(bucket, dict) and bucket.get("object") == "bucket", "invalid bucket")
            left, right = integer(bucket.get("start_time")), integer(bucket.get("end_time"))
            require(left == expected and right == left + DAY and right <= end,
                    "missing, duplicate, overlapping or out-of-window bucket")
            expected = right
            results = bucket.get("results")
            require(isinstance(results, list), "invalid bucket results")
            buckets.append(results)
    require(expected == end, "incomplete daily coverage")
    require(sum(map(len, buckets)) <= MAX_ROWS, "row limit exceeded")
    return buckets


def normalize(project, start, end, snapshot, costs, usage):
    check_scope(project, start, end, snapshot)
    cost_groups = {}
    currencies = set()
    model_groups = {}
    with localcontext() as ctx:
        ctx.prec = 80
        for bucket in pages_to_buckets(costs, start, end):
            seen = set()
            for row in bucket:
                require(isinstance(row, dict) and row.get("object") == "organization.costs.result"
                        and row.get("project_id") == project, "foreign or malformed cost row")
                item = label(row.get("line_item"))
                require(item not in seen, "duplicate cost group in bucket")
                seen.add(item)
                amount = row.get("amount")
                require(isinstance(amount, dict), "missing cost amount")
                currency, value = amount.get("currency"), amount.get("value")
                require(isinstance(currency, str) and re.fullmatch(r"[a-z]{3}", currency), "invalid currency")
                require(type(value) in (Decimal, int), "invalid cost number")
                value = Decimal(value)
                require(value.is_finite() and abs(value) <= Decimal(MAX_I64) / 1000000
                        and value.as_tuple().exponent >= -30, "cost outside supported precision/range")
                currencies.add(currency.upper())
                cost_groups[item] = cost_groups.get(item, Decimal(0)) + value
        require(len(currencies) == 1 and cost_groups, "empty costs or mixed currencies")
        cost_rows = []
        for item, total in sorted(cost_groups.items(), key=lambda pair: (pair[0] is not None, pair[0] or "")):
            micros = int((total * 1000000).to_integral_value(rounding=ROUND_HALF_EVEN))
            require(-MAX_I64 <= micros <= MAX_I64, "cost total overflow")
            cost_rows.append({"line_item": item, "reported_micros": str(micros)})
    for bucket in pages_to_buckets(usage, start, end):
        seen = set()
        for row in bucket:
            require(isinstance(row, dict) and row.get("object") == "organization.usage.completions.result"
                    and row.get("project_id") == project, "foreign or malformed usage row")
            model = label(row.get("model"))
            require(model not in seen, "duplicate model group in bucket")
            seen.add(model)
            counts = model_groups.setdefault(model, dict.fromkeys(METRICS, 0))
            for field in METRICS:
                value = row.get(field)
                if field == "input_cached_tokens" and value is None:
                    counts[field] = None
                    continue
                n = integer(value)
                if counts[field] is not None:
                    counts[field] = integer(counts[field] + n)
    usage_rows = [{"model": model, **counts} for model, counts in
                  sorted(model_groups.items(), key=lambda pair: (pair[0] is not None, pair[0] or ""))]
    return {"schema": "aiseeu-openai-billing-v1", "openai_project": project, "currency": currencies.pop(),
            "start_ms": start * 1000, "end_ms": end * 1000, "snapshot_ms": snapshot * 1000,
            "costs": cost_rows, "completions_usage": usage_rows}


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def fetch_pages(endpoint, group, project, start, end, key, opener):
    require((endpoint, group) in (("costs", "line_item"), ("usage/completions", "model")),
            "unsupported endpoint")
    query = [("start_time", start), ("end_time", end), ("bucket_width", "1d"),
             ("limit", 7), ("project_ids[]", project), ("group_by", "project_id"),
             ("group_by", group)]
    pages, seen = [], set()
    cursor = None
    total_bytes = 0
    for _ in range(MAX_PAGES):
        params = query + ([("page", cursor)] if cursor is not None else [])
        url = "https://api.openai.com/v1/organization/" + endpoint + "?" + urlencode(params)
        request = Request(url, headers={"Authorization": "Bearer " + key, "Accept": "application/json"})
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
    parser.add_argument("--project", required=True)
    parser.add_argument("--start", type=int, required=True, help="UTC epoch seconds")
    parser.add_argument("--end", type=int, required=True, help="exclusive UTC epoch seconds")
    parser.add_argument("--snapshot", type=int, help="actual extraction epoch seconds (offline)")
    parser.add_argument("--cost-pages", type=Path)
    parser.add_argument("--usage-pages", type=Path)
    parser.add_argument("--fetch", action="store_true", help="explicitly authorize scoped Admin API GET requests")
    args = parser.parse_args()
    try:
        if args.fetch:
            require(args.cost_pages is None and args.usage_pages is None and args.snapshot is None,
                    "fetch and offline inputs are mutually exclusive")
            check_scope(args.project, args.start, args.end, int(time.time()))
            key = os.environ.get("OPENAI_ADMIN_KEY", "")
            require(bool(key) and not any(c.isspace() for c in key), "OPENAI_ADMIN_KEY required")
            opener = build_opener(ProxyHandler({}), NoRedirect())
            costs = fetch_pages("costs", "line_item", args.project, args.start, args.end, key, opener)
            usage = fetch_pages("usage/completions", "model", args.project, args.start, args.end, key, opener)
            snapshot = int(time.time())
        else:
            require(args.cost_pages and args.usage_pages and args.snapshot is not None, "offline files and snapshot required")
            costs, usage, snapshot = load(args.cost_pages), load(args.usage_pages), args.snapshot
        result = normalize(args.project, args.start, args.end, snapshot, costs, usage)
        print(json.dumps(result, ensure_ascii=True, allow_nan=False))
    except (ValueError, TypeError, OSError, HTTPError, URLError, ArithmeticError):
        print("OpenAI billing export rejected; check scope, pagination, permissions and input contract.", file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
