"""SPDX-License-Identifier: Apache-2.0
Offline, owner-reviewed Bedrock CloudWatch and Azure OpenAI Monitor snapshots.
"""
import argparse
from datetime import datetime, timezone
from decimal import Decimal, ROUND_HALF_UP
import json
from pathlib import Path
import re
import sys

MAX_BYTES = 8 * 1024 * 1024
MAX_VALUE = 2**53 - 1
PERIOD_MS = 60_000
AWS = {
    "invocations": ("Invocations", "Sum", "count"),
    "client_errors": ("InvocationClientErrors", "Sum", "count"),
    "server_errors": ("InvocationServerErrors", "Sum", "count"),
    "throttles": ("InvocationThrottles", "Sum", "count"),
    "input_tokens": ("InputTokenCount", "Sum", "count"),
    "output_tokens": ("OutputTokenCount", "Sum", "count"),
    "latency_max": ("InvocationLatency", "Maximum", "microseconds"),
}
AZURE = {
    "AzureOpenAIRequests": ("total", "count"),
    "ProcessedPromptTokens": ("total", "count"),
    "GeneratedTokens": ("total", "count"),
    "AzureOpenAITTLTInMS": ("maximum", "microseconds"),
}
RESOURCE = re.compile(
    r"/subscriptions/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
    r"/resourcegroups/[a-z0-9._()-]{1,90}/providers/microsoft\.cognitiveservices/accounts/"
    r"[a-z0-9._()-]{1,90}"
)


def pairs(items):
    result = {}
    for key, value in items:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def bad_constant(_):
    raise ValueError("nonfinite metric")


def load(path):
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise ValueError("expected regular file")
    with path.open("rb") as stream:
        raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("input exceeds limit")
    return json.loads(raw, parse_float=Decimal, parse_constant=bad_constant, object_pairs_hook=pairs)


def exact(value, keys):
    if not isinstance(value, dict) or set(value) != set(keys):
        raise ValueError("unexpected manifest fields")


def ident(value, pattern=r"[A-Za-z0-9._-]{1,128}"):
    if not isinstance(value, str) or not re.fullmatch(pattern, value):
        raise ValueError("invalid scope identifier")
    return value


def ms(value):
    # AWS CLI emits ISO timestamps; the adapter does not accept ambiguous epochs.
    if not isinstance(value, str) or len(value) > 40:
        raise ValueError("invalid timestamp")
    dt = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if dt.tzinfo is None:
        raise ValueError("timezone required")
    delta = dt.astimezone(timezone.utc) - datetime(1970, 1, 1, tzinfo=timezone.utc)
    if delta.microseconds % 1000:
        raise ValueError("sub-millisecond time")
    result = delta.days * 86400000 + delta.seconds * 1000 + delta.microseconds // 1000
    if result < 0:
        raise ValueError("timestamp before epoch")
    return result


def scope(manifest):
    if not isinstance(manifest, dict):
        raise ValueError("invalid manifest")
    source = manifest.get("source")
    common = ["schema", "source", "project", "revision", "target", "start", "end"]
    if source == "aws":
        exact(manifest, common + ["account", "region"])
        cloud_scope = ident(manifest["account"], r"[0-9]{12}") + "/" + ident(
            manifest["region"], r"[a-z0-9-]{3,32}")
        target = ident(manifest["target"], r"[A-Za-z0-9._:/-]{1,256}")
    elif source == "azure":
        exact(manifest, common + ["resource"])
        cloud_scope = manifest["resource"].lower()
        if not RESOURCE.fullmatch(cloud_scope):
            raise ValueError("invalid Cognitive Services resource")
        target = ident(manifest["target"])
    else:
        raise ValueError("unsupported metrics source")
    if manifest["schema"] != "aiseeu-cloud-metrics-manifest-v1":
        raise ValueError("unsupported manifest version")
    project = ident(manifest["project"])
    revision = ident(manifest["revision"], r"(?:[0-9a-f]{40}|[0-9a-f]{64})")
    start, end = ms(manifest["start"]), ms(manifest["end"])
    if start % PERIOD_MS or end % PERIOD_MS or not 0 < end - start <= 86_400_000:
        raise ValueError("expected minute-aligned window of at most 24 hours")
    return {"schema": "aiseeu-cloud-metrics-v1", "source": source, "project": project,
            "revision": revision, "cloud_scope": cloud_scope, "target": target,
            "start_ms": start, "end_ms": end, "period_ms": PERIOD_MS}


def aws_queries(manifest):
    selected = scope(manifest)
    if selected["source"] != "aws":
        raise ValueError("AWS manifest required")
    return [{"Id": key, "MetricStat": {
        "Metric": {"Namespace": "AWS/Bedrock", "MetricName": metric,
                   "Dimensions": [{"Name": "ModelId", "Value": selected["target"]}]},
        "Period": 60, "Stat": stat}, "ReturnData": True}
        for key, (metric, stat, _) in AWS.items()]


def numeric(value, unit):
    if type(value) not in (int, Decimal) or not 0 <= value <= MAX_VALUE:
        raise ValueError("invalid metric value")
    if unit == "count":
        if int(value) != value:
            raise ValueError("fractional count")
        return int(value)
    scaled = int((Decimal(value) * 1000).to_integral_value(rounding=ROUND_HALF_UP))
    if scaled > MAX_VALUE:
        raise ValueError("latency exceeds limit")
    return scaled


def points(times, values, selected, unit):
    if not isinstance(times, list) or not isinstance(values, list) or len(times) != len(values) or len(times) > 1440:
        raise ValueError("invalid time series")
    seen = set()
    out = []
    for time, value in zip(times, values):
        timestamp = ms(time)
        if (timestamp % PERIOD_MS or not selected["start_ms"] <= timestamp < selected["end_ms"]
                or timestamp in seen):
            raise ValueError("foreign, unaligned or duplicate bucket")
        seen.add(timestamp)
        # Azure can return a timestamp-only point; preserve unknown by omitting it.
        if value is not None:
            out.append({"start_ms": timestamp, "value": numeric(value, unit)})
    return sorted(out, key=lambda point: point["start_ms"])


def aws_projection(selected, response):
    if not isinstance(response, dict) or response.get("NextToken") or response.get("Messages"):
        raise ValueError("partial or diagnostic AWS response")
    rows = response.get("MetricDataResults")
    if not isinstance(rows, list) or len(rows) != len(AWS):
        raise ValueError("missing/extra CloudWatch query result")
    seen = set()
    output = []
    for row in rows:
        key = row.get("Id")
        if key not in AWS or key in seen or row.get("StatusCode") != "Complete" or row.get("Messages"):
            raise ValueError("invalid CloudWatch query result")
        seen.add(key)
        metric, stat, unit = AWS[key]
        values = row.get("Values")
        if not isinstance(values, list) or any(v is None for v in values):
            raise ValueError("invalid CloudWatch point")
        output.append({"metric": metric, "aggregation": stat.lower(), "unit": unit,
                       "points": points(row.get("Timestamps"), values, selected, unit)})
    return output


def azure_projection(selected, counts, latency):
    output = []
    seen = set()
    for response, names in ((counts, set(AZURE) - {"AzureOpenAITTLTInMS"}),
                            (latency, {"AzureOpenAITTLTInMS"})):
        if not isinstance(response, dict) or response.get("error") or response.get("nextLink"):
            raise ValueError("partial Azure response")
        space = response.get("namespace")
        if not isinstance(space, str) or space.lower() != "microsoft.cognitiveservices/accounts":
            raise ValueError("Azure namespace mismatch")
        timespan = response.get("timespan")
        if not isinstance(timespan, str) or len(timespan.split("/")) != 2:
            raise ValueError("missing Azure timespan")
        start, end = map(ms, timespan.split("/"))
        if (start, end) != (selected["start_ms"], selected["end_ms"]) or response.get("interval") != "PT1M":
            raise ValueError("Azure window or interval mismatch")
        values = response.get("value")
        if not isinstance(values, list) or len(values) != len(names):
            raise ValueError("missing/extra Azure metric")
        for metric in values:
            name = metric.get("name", {}).get("value")
            if name not in names or name in seen or metric.get("errorCode", "Success") != "Success":
                raise ValueError("invalid Azure metric")
            seen.add(name)
            aggregation, unit = AZURE[name]
            path = selected["cloud_scope"] + "/providers/microsoft.insights/metrics/" + name.lower()
            if (not isinstance(metric.get("id"), str) or metric["id"].lower() != path
                    or metric.get("unit", "").lower() != ("count" if unit == "count" else "milliseconds")):
                raise ValueError("Azure resource or unit mismatch")
            series = metric.get("timeseries")
            if not isinstance(series, list) or len(series) > 1:
                raise ValueError("ambiguous Azure time series")
            data = []
            if series:
                metadata = series[0].get("metadatavalues")
                if (not isinstance(metadata, list) or len(metadata) != 1
                        or metadata[0].get("name", {}).get("value") != "ModelDeploymentName"
                        or metadata[0].get("value") != selected["target"]):
                    raise ValueError("Azure deployment dimension mismatch")
                data = series[0].get("data")
                if not isinstance(data, list) or any(not isinstance(point, dict) for point in data):
                    raise ValueError("invalid Azure series")
            output.append({"metric": name, "aggregation": aggregation, "unit": unit,
                           "points": points([p.get("timeStamp") for p in data],
                                            [p.get(aggregation) for p in data], selected, unit)})
    return output


def normalize(manifest, response, latency=None):
    selected = scope(manifest)
    if selected["source"] == "aws":
        if latency is not None:
            raise ValueError("unexpected latency response")
        series = aws_projection(selected, response)
    else:
        series = azure_projection(selected, response, latency)
    return {**selected, "series": sorted(series, key=lambda item: item["metric"])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--file", type=Path)
    parser.add_argument("--latency-file", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--write-aws-queries", action="store_true")
    parser.add_argument("--confirm-reviewed-query", action="store_true")
    args = parser.parse_args()
    try:
        manifest = load(args.manifest)
        if args.write_aws_queries:
            if args.file or args.latency_file:
                raise ValueError("query generation is separate")
            result = aws_queries(manifest)
        else:
            if not args.file or not args.confirm_reviewed_query:
                raise ValueError("reviewed query confirmation required")
            result = normalize(manifest, load(args.file), load(args.latency_file) if args.latency_file else None)
        output = json.dumps(result, separators=(",", ":")) + "\n"
        if len(output.encode()) > 1024 * 1024:
            raise ValueError("projection exceeds CLI limit")
        with args.output.open("x", encoding="utf-8") as stream:
            stream.write(output)
    except (ValueError, TypeError, KeyError, AttributeError, OSError, ArithmeticError, RecursionError):
        sys.exit("Cloud metrics projection rejected; verify scope, query, output and completeness.")


if __name__ == "__main__":
    main()
