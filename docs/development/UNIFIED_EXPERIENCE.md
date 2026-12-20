# AISeeU Community — unified experience

One project, one local workspace, one view. The user sees evidence and analysis,
not import scripts or provider data formats.

## Quick start (this review candidate)

After installing a compatible binary:

```sh
aiseeu init
aiseeu connect
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

- Connect selects Datadog or Google Cloud interactively, using the existing
  provider configuration and customer-supplied credential environment.
  Repeat to add another source. No credentials are persisted.
- Sync queries the last hour of all configured native sources. It validates
  configuration and credential presence first; Google may incur charges and
  requires confirmation. Automation can explicitly authorize with `sync --yes`.
  A failed source results in a non-zero status; successful source data remains.
- Analyze is an offline, source-separated project overview. Attempts, failures,
  unknown outcomes, confirmed retries, p95 and cost coverage are grouped by
  provider/model/profile/resolution. The underlying retry-cost report is
  included when available. Missing evidence is not zero. Estimates require a
  reviewed price catalog.
- Dashboard writes a private static HTML snapshot in the existing project
  workspace. On macOS it opens in the default browser; elsewhere open the
  printed path. Use `dashboard --no-open` for headless use.
  No HTTP server, external assets, scripts, credentials or live refresh.
- The existing detailed report, MCP, discovery and instrumentation remain
  available. MCP does not yet expose the unified view.

This increment reads local runtime (OpenTelemetry/import), Datadog attempts
and the saved Google billing projection. It never adds estimates to billing
or sums overlapping sources. Google data is aggregate, not a model-level
invoice. The one-project dashboard is intentionally read-only. Other adapters
still require their advanced review workflows. Provider-side authentication
and source setup remain necessary; live validation and Homebrew publication
are separate release gates.
