# Native Replicate connector — Alpha.3 development preview

No Python, bridge, deployment or changes to consumer application code. The first
implementation accepts 1–10 owner-approved prediction IDs for the current project
and revision rather than attributing an account's entire history to it. This is
a deliberately limited validation mode, not automatic discovery.

Once the new build passes CI, run from an initialized project:

```sh
aiseeu connect replicate
aiseeu connector test replicate
aiseeu sync replicate
aiseeu analyze
aiseeu dashboard
```

Choose only prediction IDs known to belong to the current project. Inject
`REPLICATE_API_TOKEN` from your local credential manager or shell environment;
do not put it into the repository, config or coding agent. Connector test checks
local configuration and credential presence, not live authorization. Sync
makes bounded GET requests to the fixed Replicate host and persists only
allowlisted metadata; no input, output, logs, error text or URLs. No prediction
creation or cancellation. A failed request rejects the whole new snapshot.

The dashboard and MCP share the same source: counts by model/version, independent
succeeded/failed/canceled/aborted/pending counters, successful-run compute and
total p95 in microseconds and queue p95 in milliseconds with sample counts.
Costs and output units remain unknown. The existing offline reviewed estimator
is separate, and actual billed amounts are never inferred. Historical scanning,
pagination and automatic project attribution require additional evidence and are
not included in this preview. API documentation:
[Replicate HTTP API](https://replicate.com/docs/reference/http).
