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
