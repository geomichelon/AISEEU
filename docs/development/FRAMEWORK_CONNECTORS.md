# LangChain, LangSmith and LiteLLM adapters (experimental)

AISeeU continues to use OpenTelemetry (OTLP/HTTP protobuf) as the primary path. LangChain/LangGraph are application frameworks; LangSmith is a tracing/evaluation backend. LiteLLM may already be the customer's gateway. AISeeU remains independent and does not proxy inference, require a new gateway or require subscriptions.

## LangChain / LangGraph without LangSmith

Use the existing [OTLP receiver](OTLP_RECEIVER.md) and the application's OpenTelemetry setup. LangChain documents [OpenInference instrumentation](https://docs.langchain.com/oss/python/integrations/callbacks/openinference) and LangSmith supports OTLP. Route only approved staging metadata to the local AISeeU receiver (default `http://127.0.0.1:4318/v1/traces`), via a dedicated exporter/collector configuration. Disable capture of inputs, outputs and secrets before export. Do not redirect an existing production exporter.

Instrument **one provider attempt**, not a chain, graph node or logical invocation that internally retries. Explicit AISeeU project, exact deployed revision, operation ID, attempt ID, callsite, outcome, retry link and applicable GenAI usage attributes are necessary. A logical GenAI span can contain retries under OpenTelemetry conventions; therefore do not infer attempt identity from span count or parent-child relationships. Existing source-correlation rules still require explicit committed source markers and matching runtime identities.

## LangSmith and LiteLLM offline projection

No live API query is implemented in this increment. Vendor schemas/permissions and APIs vary by version and deployment; the local operator must prepare a reviewed JSON array projected into one of these shapes. The raw vendor export may contain private information: minimize at collection and use a private location. The normalizer never opens a network connection and writes only the allowlisted normalized envelope to stdout.

* LangSmith run projection: `id`, `run_type: "llm"`, `start_time`, `end_time`, `extra.metadata`.
* LiteLLM spend-log projection: `request_id`, `startTime`, `endTime`, `metadata`. The selected request must represent exactly one provider attempt. Native spend, token fields and gateway retry counts are deliberately not assumed to represent provider billing or individual attempts.

Both metadata objects must have explicit `aiseeu.record_kind: "provider_attempt"`, `aiseeu.environment` and existing documented AISeeU/GenAI attempt attributes. The record kind is an assertion by the producer, not automatic proof. Only mark when verified by instrumentation; skip ambiguous or logical executions. Times must be timezone-aware ISO-8601. For example:

```json
{
  "id": "synthetic-run",
  "run_type": "llm",
  "start_time": "2026-01-01T00:00:01Z",
  "end_time": "2026-01-01T00:00:02Z",
  "extra": {"metadata": {
    "aiseeu.project_id": "pilot",
    "aiseeu.revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "aiseeu.environment": "staging",
    "aiseeu.record_kind": "provider_attempt",
    "aiseeu.operation_id": "op1",
    "aiseeu.attempt_id": "attempt1",
    "aiseeu.callsite": "generate",
    "aiseeu.outcome": "timeout",
    "gen_ai.provider.name": "google"
  }}
}
```

Wrap records in a JSON array. Use a separate database for each source, no cross-source summation. Substitute actual scope, time and private paths:

```sh
umask 077
python3 scripts/normalize_framework_export.py langsmith --file /private/runs.json \
  --project pilot --revision "$REV" --environment staging \
  --start 2026-01-01T00:00:00Z --end 2026-01-01T01:00:00Z > /private/ls-normalized.json
aiseeu import telemetry --project pilot --revision "$REV" \
  --db /private/ls.sqlite --file /private/ls-normalized.json
aiseeu import telemetry --project pilot --revision "$REV" \
  --db /private/ls.sqlite --file /private/ls-normalized.json --apply
```

For LiteLLM select `litellm` and distinct paths. Input is limited to 2 MiB / 1000 records, a 24-hour window, and output 1 MiB. No raw payloads, prompts, responses, user identities, or native provider charges are copied. Source event IDs are hashed. No automatic pagination, full-coverage claim, billing reconciliation or inference. `complete_query: false` identifies offline input; skipped records are not evidence. Replay is idempotent; mixed sources in a single store are rejected.

Reference contracts: [LangSmith tracing](https://www.langchain.com/blog/end-to-end-opentelemetry-langsmith), [LangSmith run representation](https://docs.langchain.com/langsmith/smith-api/public/read-shared-dataset-examples-with-runs), [LiteLLM spend-log request lookup](https://docs.litellm.ai/docs/proxy/customer_portal/api_reference_guide), [GenAI span conventions](https://github.com/open-telemetry/semantic-conventions-genai/blob/main/model/gen-ai/spans.yaml).

Synthetic projected records and CLI import are tested in CI; authenticated vendor API compatibility and real LangChain/LangGraph instrumentation remain separate gates. Direct LangSmith and LiteLLM read-only API adapters, verified on selected versions, and billing exports (Google Cloud BigQuery first, then additional providers) are next priorities.
