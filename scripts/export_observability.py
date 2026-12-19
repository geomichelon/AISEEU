#!/usr/bin/env python3
"""SPDX-License-Identifier: Apache-2.0
Optional read-only cloud export adapter. No third-party Python packages.
Outputs only a bounded normalized envelope; never prints raw responses.
"""
import argparse
import base64
from datetime import datetime, timedelta, timezone
import hashlib
import http.client
import json
import os
import re
import sys
from urllib.parse import urlencode

HOSTS = {
    "datadog": {"us": "api.datadoghq.com", "eu": "api.datadoghq.eu", "us3": "api.us3.datadoghq.com", "us5": "api.us5.datadoghq.com", "ap1": "api.ap1.datadoghq.com", "ap2": "api.ap2.datadoghq.com"},
    "langfuse": {"eu": "cloud.langfuse.com", "us": "us.cloud.langfuse.com"},
}
IDENTIFIER = re.compile(r"[A-Za-z0-9._-]{1,128}\Z")
MAX_BODY = 2 * 1024 * 1024
MAX_PAGES = 10


def require_id(value):
    if not isinstance(value, str) or not IDENTIFIER.fullmatch(value):
        raise ValueError("invalid identifier")
    return value


def instant(value):
    if not isinstance(value, str):
        raise ValueError("missing time")
    dt = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if dt.tzinfo is None:
        raise ValueError("timezone required")
    return dt.astimezone(timezone.utc)


def millis(dt):
    delta = dt - datetime(1970, 1, 1, tzinfo=timezone.utc)
    return delta.days * 86400000 + delta.seconds * 1000 + delta.microseconds // 1000


def attribute(obj, key):
    # Accept exact flat or unambiguous nested keys, never arbitrary aliases.
    flat = obj.get(key)
    nested = obj
    for part in key.split("."):
        if not isinstance(nested, dict):
            nested = None
            break
        nested = nested.get(part)
    if flat is not None and nested is not None and flat != nested:
        raise ValueError("conflicting attribute")
    return flat if flat is not None else nested


def normalize(source, row, project, revision, start, end):
    if source == "datadog":
        outer = row["attributes"]
        attributes = outer["attributes"]
        began, finished = outer["start_timestamp"], outer["end_timestamp"]
    elif source == "langfuse":
        if row.get("type") != "GENERATION":
            return None
        attributes = row["metadata"]
        began, finished = row["startTime"], row["endTime"]
    else:
        raise ValueError("unsupported cloud source")
    return normalize_attempt(source, row["id"], attributes, began, finished, project, revision, start, end)


def normalize_attempt(source, original, attributes, began, finished, project, revision, start, end):
    if not isinstance(attributes, dict):
        return None
    if attribute(attributes, "aiseeu.project_id") != project or attribute(attributes, "aiseeu.revision") != revision:
        return None
    a, b = instant(began), instant(finished)
    if not start <= a <= end or b < a or millis(a) <= 0:
        raise ValueError("invalid attempt interval")
    if not isinstance(original, str) or not 1 <= len(original) <= 512:
        raise ValueError("invalid external event")
    result = {"project": project, "revision": revision,
              "event_id": hashlib.sha256((source + ":" + original).encode()).hexdigest(),
              "started_ms": millis(a), "duration_ms": millis(b) - millis(a)}
    for key, target in (("aiseeu.operation_id", "operation_id"),
                        ("aiseeu.attempt_id", "attempt_id"), ("aiseeu.callsite", "callsite")):
        result[target] = require_id(attribute(attributes, key))
    outcome = attribute(attributes, "aiseeu.outcome")
    if outcome is None:
        outcome = "unknown"
    if outcome not in ("success", "timeout", "error", "unknown"):
        raise ValueError("invalid outcome")
    result["outcome"] = outcome
    for key, target in (("aiseeu.retry_of_attempt_id", "retry_of"), ("gen_ai.provider.name", "provider"),
                        ("gen_ai.request.model", "requested_model"), ("aiseeu.pricing_profile", "pricing_profile"),
                        ("aiseeu.usage.image_resolution", "image_resolution")):
        v = attribute(attributes, key)
        if v is not None:
            result[target] = require_id(v)
    for key, target in (("gen_ai.usage.input_tokens", "input_tokens"), ("gen_ai.usage.output_tokens", "output_tokens"),
                        ("aiseeu.usage.output_images", "output_images"), ("aiseeu.usage.output_text_tokens", "output_text_tokens")):
        v = attribute(attributes, key)
        if v is not None:
            if type(v) is not int or not 0 <= v <= 2**64 - 1:
                raise ValueError("invalid usage")
            result[target] = v
    return result


def request(host, method, path, headers, body=None):
    conn = http.client.HTTPSConnection(host, timeout=15)
    try:
        conn.request(method, path, body=body, headers=headers)
        response = conn.getresponse()
        if response.status != 200:
            raise ValueError("vendor API returned non-success")
        raw = response.read(MAX_BODY + 1)
        if len(raw) > MAX_BODY:
            raise ValueError("vendor page too large")
        return json.loads(raw)
    finally:
        conn.close()


def credentials(source):
    if source == "datadog":
        return {"DD-API-KEY": os.environ["DD_API_KEY"], "DD-APPLICATION-KEY": os.environ["DD_APP_KEY"], "Content-Type": "application/json", "Accept": "application/json"}
    token = base64.b64encode((os.environ["LANGFUSE_PUBLIC_KEY"] + ":" + os.environ["LANGFUSE_SECRET_KEY"]).encode()).decode()
    return {"Authorization": "Basic " + token, "Accept": "application/json"}


def collect(args, fetch=request, headers=None):
    source, project, revision = args.source, require_id(args.project), require_id(args.revision)
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", revision):
        raise ValueError("full revision required")
    env = require_id(args.environment)
    start, end = instant(args.start), instant(args.end)
    if not start < end or end - start > timedelta(hours=24):
        raise ValueError("select a window of at most 24 hours")
    host = HOSTS[source][args.region]
    headers = credentials(source) if headers is None else headers
    cursor = None
    seen = set()
    attempts = []
    skipped = 0
    for _ in range(MAX_PAGES):
        if source == "datadog":
            query = f'env:"{env}" @aiseeu.project_id:"{project}" @aiseeu.revision:"{revision}"'
            data = {"filter": {"query": query, "from": start.isoformat(), "to": end.isoformat()}, "sort": "timestamp", "page": {"limit": 100}}
            if cursor:
                data["page"]["cursor"] = cursor
            page = fetch(host, "POST", "/api/v2/spans/events/search", headers, json.dumps(data))
            next_cursor = page.get("meta", {}).get("page", {}).get("after")
        else:
            query = {"type": "GENERATION", "environment": env, "fromStartTime": start.isoformat(), "toStartTime": end.isoformat(), "fields": "core,metadata", "limit": 100}
            if cursor:
                query["cursor"] = cursor
            page = fetch(host, "GET", "/api/public/v2/observations?" + urlencode(query), headers)
            next_cursor = page.get("meta", {}).get("cursor")
        rows = page["data"]
        if not isinstance(rows, list) or len(rows) > 100 or page.get("errors"):
            raise ValueError("invalid or partial vendor page")
        for row in rows:
            try:
                item = normalize(source, row, project, revision, start, end)
            except (ValueError, KeyError, TypeError, OverflowError):
                # Incomplete records do not become fabricated attempts.
                skipped += 1
                continue
            if item is None:
                skipped += 1
            else:
                attempts.append(item)
        if not next_cursor:
            break
        if not isinstance(next_cursor, str) or len(next_cursor) > 4096 or next_cursor in seen:
            raise ValueError("invalid vendor pagination")
        seen.add(next_cursor)
        cursor = next_cursor
    else:
        raise ValueError("page limit reached; use a smaller time window")
    return {"schema": "aiseeu.external-attempts.v1", "source": source, "project": project, "revision": revision, "attempts": attempts, "skipped_rows": skipped, "complete_query": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", choices=HOSTS)
    parser.add_argument("--region", required=True)
    parser.add_argument("--project", required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--environment", required=True)
    parser.add_argument("--start", required=True)
    parser.add_argument("--end", required=True)
    parser.add_argument("--fetch", action="store_true", help="explicitly authorize external read-only requests")
    args = parser.parse_args()
    if not args.fetch:
        parser.error("--fetch is required to authorize network access")
    try:
        result = collect(args)
        encoded = json.dumps(result, separators=(",", ":"))
        if len(encoded.encode()) > 1024 * 1024:
            raise ValueError("normalized export too large")
        print(encoded)
    except (ValueError, KeyError, TypeError, OSError, http.client.HTTPException, OverflowError):
        print("External telemetry export failed; check region, scope, credentials, window and API availability. No raw response retained.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
