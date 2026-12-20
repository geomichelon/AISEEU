# Native LangSmith Cloud connector

Use the unified Community experience:

```sh
aiseeu connect langsmith
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

The wizard requests US/EU Cloud region, authorized workspace UUID and tracing
project UUID. Supply a scoped key via LANGSMITH_API_KEY through your existing
credential manager. It is never saved or printed. The configuration test checks
local presence; the sync validates actual service access.

The connector performs the read-only POST /api/v2/runs/query request to the
selected fixed Cloud endpoint. It selects only IDs, type/status, timestamps,
pricing-model ID, token count and estimated cost. It does not request prompts,
responses, attachments, error messages, names, metadata or source code.
Raw responses are transient. Only normalized observations are stored locally.

The query covers the preceding hour (explicit 1–24 hour window supported);
cursor pagination is bounded at 10 pages of 100, with complete pagination
required before saving. A different tracing project, invalid time window,
conflicting duplicate or malformed cursor rejects the snapshot.

Analyze/dashboard show observed runs by type (LLM, CHAIN, TOOL, RETRIEVER,
EMBEDDING, PROMPT, PARSER or OTHER), success/error/unknown and completed-run p95
with coverage. Only LLM run tokens and estimated positive cost are displayed.
Parent workflow rows can include rolled-up LLM costs, so they are not added.
Zero/missing cost is unknown; costs are approximate USD, not invoice data.
An opaque pricing-model identifier is not a confirmed model name. Nested runs
are not unique user requests; no retry or code attribution is inferred.

This works with existing LangChain/LangGraph traces sent to LangSmith; it does
not install instrumentation or support self-hosted instances in this increment.
Code-level correlation and unified MCP evidence are subsequent work.

Official API: https://docs.langchain.com/langsmith/smith-api/runs/query-runs
