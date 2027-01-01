# Unified project MCP (development candidate)

After installing an approved AISeeU build, open the project directory:

```sh
aiseeu init
aiseeu connect datadog
aiseeu sync datadog
aiseeu integrate claude --apply
```

For Codex, use `aiseeu integrate codex --apply` instead. Restart the client after registration and after each sync so the MCP process sees the latest saved snapshot. The same installation handles multiple sources. Registration is scoped to a project/revision and requires no pricing catalog or instrumented callsite.

Ask the agent: "Use AISeeU to summarize the project, explain cost and latency by source, and show evidence-backed recommendations. Distinguish unknowns from measured values."

The agent reads the same source-scoped snapshot presentation as `aiseeu analyze` and `aiseeu dashboard`. Available sources in this candidate: local runtime, Datadog, Google Cloud billing, Langfuse and LangSmith. Other adapters must be migrated into this workflow before they appear.

- Overview and source health: source state, window/coverage and available metrics.
- Costs, performance, model groups and full metrics: bounded pages of one source at a time.
- Findings, recommendations and code analysis: the existing reviewed retry-cost report, if available.
- The six original MCP tools remain available; explicit legacy fixture mode retains its original six-tool contract.

No source edits, synchronization, provider API calls or inference are triggered by MCP. Source health describes saved data, not live connectivity. Model groups are observational, not benchmarks. Costs can overlap across sources, with differing windows and units; no automatic totals, attribution or savings claims. Code evidence is limited to the configured committed callsite. Missing evidence is explicitly unavailable, not zero or healthy.

This is unreleased review code. Synthetic protocol and CLI tests do not establish authenticated provider access or real Claude Code/Codex acceptance.

## Alpha.5 intelligence snapshot (development)

From a pinned, initialized Git project, explicitly prepare a private projection:

```sh
aiseeu intelligence prepare --file gateway.py --file internal/retry.go --apply
```

Uses the existing local telemetry database and optional private pricing catalog.
It builds callsite and recommendation views from the same inventory and performs
offline committed-model correlation. Optional `--model-catalog PATH` and
`--bindings PATH` are owner-reviewed local inputs, never live provider access.
To include one previously reviewed benchmark, add
`--review PATH --benchmark PATH --candidate-revision SHA --callsite ID --rule ID --confirm-equivalent-workload`
(the benchmark contract is documented in MULTILINGUAL_SOURCE_COST.md).
The projection stores only bounded table cells, scope and coverage; it omits
raw inputs, prompts, secrets, source snippets and full evidence documents.
Project-local identifiers may still be sensitive. The operator explicitly
authorizes creation of `.aiseeu/intelligence.snapshot.json` (0600 on Unix).
Existing files are never overwritten; review and remove the previous snapshot
locally before preparing a replacement. No automatic refresh is inferred.
A malformed, missing or wrong-scope file is reported as not prepared.
The snapshot is operator-controlled, not authenticated evidence.

Restart the configured MCP after preparation. Added read-only tools:
`get_callsite_inventory`, `get_model_intelligence`,
`get_recommendation_review`, `get_recommendation_validation`.
Each supports optional offset (0–2048) and limit (1–50); no path argument.
The six-tool explicit legacy MCP remains unchanged.

Run `aiseeu dashboard --live` and open Engineering intelligence. Choose the
report and load/refresh its paginated table. Owner/admin/developer roles can read
these detailed views; viewer is denied on the server, not just in the UI.
No browser or MCP operation prepares or modifies a snapshot, calls a model or
runs a benchmark. The report remains a saved projection, not verified billing,
proof of deployment, or validated production savings. Full source evidence
and benchmark reasons remain in the original CLI reports. A real agent turn
and Archmazing staging acceptance remain future gates.

## Alpha.7 configuration view

The [extended discovery candidate](EXTENDED_MODEL_DISCOVERY.md) adds a
`configuration` table to private v2 snapshots. Request
`get_model_intelligence` with `{"view":"configuration","limit":20}`. Omitting
`view` still requests `models`. Legacy v1 snapshots return `not_prepared` for
the added view. The live dashboard uses the same read-only projection under
**Configured models and gateway candidates**. Only the local operator may
supply the optional private map when preparing evidence.
