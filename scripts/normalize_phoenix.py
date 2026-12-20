"""SPDX-License-Identifier: Apache-2.0
Offline, owner-reviewed Phoenix/OpenInference flattened dataframe projection.
"""
import argparse
from datetime import timedelta
from decimal import Decimal, ROUND_HALF_UP
import json
from pathlib import Path
import re
import sys

from export_observability import attribute, instant, normalize_attempt, require_id

MAX_BYTES = 8 * 1024 * 1024
MAX_OUTPUT = 1024 * 1024
MAX_ROWS = 1000
KINDS = ("LLM", "CODE", "HUMAN", "DECISION", "AGENT")
ATTRIBUTES = (
    "openinference.span.kind", "llm.system", "llm.provider", "llm.request.model_name",
    "llm.response.model_name", "llm.token_count.prompt", "llm.token_count.completion",
    "gen_ai.provider.name", "gen_ai.request.model", "gen_ai.response.model",
    "gen_ai.usage.input_tokens", "gen_ai.usage.output_tokens",
    "aiseeu.project_id", "aiseeu.revision", "aiseeu.environment", "aiseeu.record_kind",
    "aiseeu.operation_id", "aiseeu.attempt_id", "aiseeu.callsite", "aiseeu.outcome",
    "aiseeu.retry_of_attempt_id", "aiseeu.pricing_profile",
    "aiseeu.usage.image_resolution", "aiseeu.usage.output_images", "aiseeu.usage.output_text_tokens",
)


def unique_pairs(pairs):
    out = {}
    for key, value in pairs:
        if key in out:
            raise ValueError("duplicate JSON key")
        out[key] = value
    return out


def read_rows(path):
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise ValueError("expected regular local file")
    with path.open("rb") as stream:
        raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("export exceeds byte limit")
    rows = json.loads(raw, object_pairs_hook=unique_pairs)
    if not isinstance(rows, list) or len(rows) > MAX_ROWS:
        raise ValueError("expected bounded JSON array")
    return rows


def hex_id(raw, width):
    if not isinstance(raw, str) or not re.fullmatch(r"[0-9a-f]{" + str(width) + "}", raw) or raw == "0" * width:
        raise ValueError("invalid trace/span ID")
    return raw


def agree(first, second):
    if first is not None and second is not None and first != second:
        raise ValueError("conflicting semantic attributes")
    return first if first is not None else second


def selected_attributes(row):
    nested = row.get("attributes") or {}
    if not isinstance(nested, dict):
        raise ValueError("invalid attributes")
    return {key: agree(row.get("attributes." + key), attribute(nested, key))
            for key in ATTRIBUTES}


def coerce_count(value):
    if value is None:
        return None
    if type(value) is float and 0 <= value < 2**53 and value.is_integer():
        value = int(value)
    if type(value) is not int or not 0 <= value <= 2**64 - 1:
        raise ValueError("invalid token count")
    return value


def canonical_provider(host, system):
    if host in ("openai", "anthropic"):
        return host
    if host == "aws":
        return "aws.bedrock"
    if host == "azure" and system == "openai":
        return "azure.ai.openai"
    # Ambiguous product/hosting values (including generic Google/Azure)
    # require an explicit GenAI provider on the original span.
    return None


def normalize_row(row, project, revision, environment, start, end):
    if not isinstance(row, dict):
        raise ValueError("invalid span")
    attrs = selected_attributes(row)
    kind = agree(row.get("span_kind"), attrs["openinference.span.kind"])
    if kind != "LLM" or attrs["aiseeu.record_kind"] != "provider_attempt":
        return None
    if (attrs["aiseeu.project_id"] != project or attrs["aiseeu.revision"] != revision
            or attrs["aiseeu.environment"] != environment):
        return None
    trace = hex_id(row.get("context.trace_id"), 32)
    span = hex_id(row.get("context.span_id"), 16)
    began, ended = row["start_time"], row["end_time"]
    a, b = instant(began), instant(ended)
    if not start <= a < end or not a <= b <= end:
        raise ValueError("outside or crossing selected window")
    status = row.get("status_code")
    if status not in ("OK", "ERROR", "UNSET"):
        raise ValueError("unsupported span status")
    outcome = attrs["aiseeu.outcome"]
    if outcome is None:
        outcome = {"OK": "success", "ERROR": "error", "UNSET": "unknown"}[status]
    if ((status == "OK" and outcome != "success")
            or (status == "ERROR" and outcome not in ("error", "timeout"))):
        raise ValueError("conflicting outcome")
    attrs["aiseeu.outcome"] = outcome
    attrs["gen_ai.provider.name"] = agree(
        attrs["gen_ai.provider.name"], canonical_provider(attrs["llm.provider"], attrs["llm.system"]))
    attrs["gen_ai.request.model"] = agree(attrs["gen_ai.request.model"], attrs["llm.request.model_name"])
    response = agree(attrs["gen_ai.response.model"], attrs["llm.response.model_name"])
    # A request name alone must not price an observed fallback.
    if response is not None and response != attrs["gen_ai.request.model"]:
        attrs["aiseeu.pricing_profile"] = None
    for target, source in (("gen_ai.usage.input_tokens", "llm.token_count.prompt"),
                           ("gen_ai.usage.output_tokens", "llm.token_count.completion")):
        attrs[target] = agree(coerce_count(attrs[target]), coerce_count(attrs[source]))
    attempt = normalize_attempt("phoenix", trace + ":" + span, attrs, began, ended,
                                project, revision, start, end)
    return (span, attempt) if attempt is not None else None


def collect(rows, project, revision, environment, start, end):
    project, revision, environment = map(require_id, (project, revision, environment))
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", revision):
        raise ValueError("full revision required")
    start, end = instant(start), instant(end)
    if not start < end or end - start > timedelta(hours=24) or not 1 <= len(rows) <= MAX_ROWS:
        raise ValueError("select nonempty bounded window")
    attempts, by_span, attempt_ids = [], {}, set()
    skipped = 0
    for row in rows:
        try:
            selected = normalize_row(row, project, revision, environment, start, end)
        except (ValueError, KeyError, TypeError, OverflowError):
            selected = None
        if selected is None:
            skipped += 1
            continue
        span, attempt = selected
        if span in by_span or attempt["attempt_id"] in attempt_ids:
            raise ValueError("ambiguous duplicate span or attempt")
        by_span[span] = attempt
        attempt_ids.add(attempt["attempt_id"])
        attempts.append(attempt)
    if not attempts:
        raise ValueError("no explicitly scoped provider attempts")
    return {"schema": "aiseeu.external-attempts.v1", "source": "phoenix", "project": project,
            "revision": revision, "attempts": attempts, "skipped_rows": skipped,
            "complete_query": False}, by_span


def quality(rows, by_span, project, revision, name, kind, criterion):
    require_id(criterion)
    if not isinstance(name, str) or not 1 <= len(name) <= 256 or kind not in KINDS:
        raise ValueError("invalid annotation selector")
    selected = {}
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError("invalid annotation")
        if row.get("name") != name or row.get("annotator_kind") != kind:
            continue
        span = hex_id(row.get("span_id"), 16)
        if span not in by_span or span in selected:
            raise ValueError("foreign or duplicate selected annotation")
        result = row.get("result")
        if not isinstance(result, dict):
            raise ValueError("invalid annotation result")
        score = result.get("score")
        if score is not None:
            if type(score) not in (int, float) or not 0 <= score <= 1:
                raise ValueError("only reviewed 0..1 scores supported")
            score = int((Decimal(str(score)) * 1_000_000).to_integral_value(rounding=ROUND_HALF_UP))
        selected[span] = score
    cells = [{"event_id": attempt["event_id"], "callsite": attempt["callsite"],
              "annotated": span in selected, "score_ppm": selected.get(span)}
             for span, attempt in sorted(by_span.items())]
    return {"schema": "aiseeu-phoenix-quality-v1", "project": project, "revision": revision,
            "criterion": criterion, "annotator_kind": kind, "cells": cells}


def encoded(value):
    result = json.dumps(value, separators=(",", ":"))
    if len(result.encode()) > MAX_OUTPUT:
        raise ValueError("projection too large")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--file", required=True)
    for field in ("project", "revision", "environment", "start", "end"):
        parser.add_argument("--" + field, required=True)
    for field in ("annotations", "annotation-name", "annotator-kind", "criterion", "quality-output"):
        parser.add_argument("--" + field)
    args = parser.parse_args()
    try:
        options = (args.annotations, args.annotation_name, args.annotator_kind,
                   args.criterion, args.quality_output)
        if any(options) and not all(options):
            raise ValueError("annotation options must be supplied together")
        result, spans = collect(read_rows(args.file), args.project, args.revision,
                                args.environment, args.start, args.end)
        payload = encoded(result)
        if all(options):
            scores = quality(read_rows(args.annotations), spans, args.project, args.revision,
                             args.annotation_name, args.annotator_kind, args.criterion)
            quality_payload = encoded(scores)
            with Path(args.quality_output).open("x", encoding="utf-8") as stream:
                stream.write(quality_payload + "\n")
        print(payload)
    except (ValueError, TypeError, OSError, OverflowError, RecursionError):
        sys.exit("Phoenix projection rejected; review local scope, spans and annotation selector.")


if __name__ == "__main__":
    main()
