# Phoenix / OpenInference (experimental)

AISeeU can reuse a customer's Phoenix traces via a local, owner-reviewed projection. It imports individual provider attempts and optionally summarizes a separately selected set of span annotation scores. It never queries Phoenix directly, changes annotations, calls evaluators or invokes models.

## Export and import runtime evidence

1. Review your Phoenix project, staging environment, exact deployed source revision and window. Use the customer's authenticated Phoenix client or existing export tooling. With an appropriate version of the Phoenix client, the documented DataFrame API is `client.spans.get_spans_dataframe(project_identifier=..., start_time=..., end_time=..., limit=...)`. Review completeness, limit and timestamp semantics; AISeeU does not assume a query is complete.
2. Export at most 1,000 reviewed dataframe records as JSON array (e.g. `df.to_json(orient="records", date_format="iso")` after resetting the index if `context.span_id` is an index). Minimize fields before writing: context.trace_id, context.span_id, span_kind, status_code, start_time, end_time and allowed attributes. The projection accepts flat `attributes.<key>` or unambiguous nested `attributes`. Raw trace data can contain private prompts and outputs; never commit the export.

   Require LLM span kind, explicit `aiseeu.record_kind=provider_attempt`, `aiseeu.project_id`, `aiseeu.revision`, `aiseeu.environment`, operation/attempt IDs and callsite. A logical span that internally retries is not an individual attempt. Only instrument confirmed provider boundaries. OTel IDs must be nonzero lower-case 32/16 hex trace/span IDs. The window is UTC half-open by start time and must contain the entire attempt (max 24 hours). Other records are skipped and counted; duplicate selected span or attempt IDs fail closed.

   Mapping is conservative:
   * Explicit GenAI provider is retained; documented OpenInference hosting values `aws`, `openai`, `anthropic` and `azure` with `llm.system=openai` map to corresponding canonical provider IDs. Generic Google/Azure and other unrecognized providers require explicit reviewed GenAI provider metadata. Conflicting known aliases reject the row.
   * `llm.request.model_name` maps to `gen_ai.request.model`; `llm.token_count.prompt/completion` map to input/output tokens. Conflicting explicit values reject the row. Exact safe integral dataframe floats are accepted for token counts. Generic `llm.model_name` is not assumed to be a request identity. Explicit response-model mismatch suppresses pricing profile and therefore cost estimation. No native provider cost or rate is imported.
   * OK/ERROR/UNSET map to success/error/unknown when no explicit AISeeU outcome is supplied. An explicit timeout can refine ERROR, but contradictions are rejected. Retry links come only from explicit attempt metadata, not span hierarchy.

3. From a source checkout:

   ```sh
   umask 077
   python3 scripts/normalize_phoenix.py --file private-spans.json \
     --project pilot --revision "$REV" --environment staging \
     --start 2026-01-01T00:00:00Z --end 2026-01-01T01:00:00Z > private-attempts.json
   aiseeu import telemetry --project pilot --revision "$REV" \
     --db private-phoenix.sqlite --file private-attempts.json
   aiseeu import telemetry --project pilot --revision "$REV" \
     --db private-phoenix.sqlite --file private-attempts.json --apply
   ```

   Use a dedicated Phoenix store, not a database that already receives OTLP or other connectors for the same workload. The existing importer validates scope and attempt identity, supports preview and idempotent replay, and rejects mixed source writes. Read-only cost and source-correlation reports can consume this store via the existing catalog and source rules. Raw trace IDs are hashed with source and span ID for stable event identity; private prompts, output, status messages, annotations, tags and arbitrary attributes are not written to runtime storage.

## Optional annotation evidence

For the same selected spans, use a reviewed owner-authorized `client.spans.get_span_annotations(span_ids=..., project_identifier=...)` export as a JSON array. The supported projection has `span_id`, `name`, `annotator_kind` and `result.score`; optional labels, explanation and metadata are discarded. Use one annotation name, one annotator kind (LLM, CODE, HUMAN, DECISION or AGENT) and one reviewed 0–1 score definition. The criterion alias must be a safe identifier; the raw name is not included in the output. Select only the same scoped span IDs. A selected annotation referring to a foreign span, duplicate selected annotations for a span or score outside 0–1 fails closed.

Add the following options to the normalizer above (all or none):

```sh
--annotations private-annotations.json --annotation-name relevance \
--annotator-kind HUMAN --criterion relevance --quality-output private-quality.json
```

The companion quality file is created exclusively. It contains one cell per selected provider-attempt span, with hashed runtime event ID, callsite, annotation presence and optional score in parts per million. Reports keep missing annotations and missing scores distinct; absent scores are unknown, and zero is a valid explicit score. It is **not** a pass/fail result or an independent runtime outcome. Rust validates scope, identifiers, uniqueness and numeric bounds and reports count/coverage/mean by callsite:

```sh
aiseeu eval phoenix --file private-quality.json --project pilot \
  --revision "$REV" --criterion relevance
```

This read-only report refers to the event IDs in the companion projection; it does not independently check SQLite or join raw spans to source code. Never aggregate different criteria or annotator kinds as if comparable. No billing, causation, deployment ranking or MCP quality endpoint is implied. Real provider and Phoenix API/annotation compatibility, live trace queries, quality-to-stored-evidence linkage and cross-source deduplication remain gates.

Limits: 8 MiB per raw JSON file, 1,000 span or annotation records, 1 MiB per normalized output. Keep scope IDs and evidence files private. Synthetic projection, replay, mixed-source rejection and annotation reporting run in CI.

References: [Phoenix spans client](https://arize-phoenix.readthedocs.io/projects/client/api/spans.html), [Phoenix DataFrame example](https://github.com/Arize-ai/phoenix/blob/main/packages/phoenix-client/examples/datasets/create_dataset_from_spans_example.py), [OpenInference LLM spans](https://github.com/Arize-ai/openinference/blob/main/spec/spans/llm.md).
