# Replicate prediction intelligence (experimental)

Community development increment for multimodal workloads. The
[Get a prediction API](https://replicate.com/docs/reference/http) provides
metadata including lifecycle state and timing, not an authoritative
per-prediction invoice amount. See [pricing and billing](https://replicate.com/docs/topics/billing/)
and [prediction lifecycle](https://replicate.com/docs/topics/predictions/lifecycle).
This connector reports a selected population and estimates supported
successful runs from a reviewed catalog, rather than claiming reconciliation
with actual charges. No MCP, SQLite ingestion or release version changes.

## Owner-controlled membership

Supply a private, explicit prediction ID allowlist from the application
records, not an account-wide listing. Every entry contains a reviewed
billing mode (`public_on_demand` only for verified public on-demand runs,
otherwise `unknown`) and optional positive billable output units
(`null` when unknown). Count only the units that the reviewed pricing rule
actually charges; do not assume one output per prediction or inspect image
or video contents. The owner must verify project and exact revision mapping;
the vendor does not establish this mapping. Maximum 500 IDs per report.

```json
{
  "schema": "aiseeu-replicate-manifest-v1",
  "project": "pilot",
  "revision": "rev-1",
  "predictions": [
    {"id": "example-id", "billing_mode": "public_on_demand", "output_units": 2}
  ]
}
```

Offline input is a private JSON array of approved prediction objects for
exactly those IDs, and the actual extraction timestamp in Unix milliseconds.
The adapter rejects mismatches, duplicate IDs, inconsistent timestamps and
unsupported states. It projects only model, version, state, timestamps,
timing, IDs and the owner-supplied pricing metadata. Nullable fields stay
unknown. No prompt, output, file URLs, logs, error text or credentials are
emitted. Raw API responses can contain sensitive data: restrict offline
files and never add them to Git.

```sh
umask 077
python3 scripts/export_replicate_predictions.py \
  --manifest /private/path/manifest.json \
  --predictions /private/path/predictions.json \
  --snapshot-ms "$EXTRACTED_MS" > /private/path/replicate-projection.json
```

Optional live extraction uses the existing customer-owned
`REPLICATE_API_TOKEN` from a protected process environment. The token can
carry broader privileges; the adapter issues only GET requests to the
fixed API host and explicitly listed IDs, with bounded bytes, timeout,
no redirects and no proxy. It never creates, cancels, shares or deletes
predictions or retrieves output files. The API response is processed in
memory; only the projected metadata is emitted.

```sh
umask 077
python3 scripts/export_replicate_predictions.py --fetch \
  --manifest /private/path/manifest.json > /private/path/replicate-projection.json
```

## Local Rust report

Build a private, versioned USD price catalog with explicit model and
version matches, provenance and one validity interval. See
[fictional example](../../examples/replicate/synthetic-pricing.json).
Rates are integer USD millionths per prediction, reviewed billable
output unit, or compute second. Compute estimates use `predict_time`
(not wall time) and round up to a USD millionth; this is not the
provider's invoice rounding rule. An output count must be explicitly
provided and reviewed. No price rule is inferred from model name.
A missing price, version, units, compute duration or a run outside
the catalog validity interval yields an unknown estimate. Only
successful, owner-attested public on-demand runs are priced; canceled,
aborted, failed, ongoing, unknown-mode, private/deployment runs and
idle/boot fees are not estimated and are not assumed free.
Per-megapixel, token, video-second and variable input-specific billing
need additional explicit meter contracts; do not approximate them with
output count or compute time.

```sh
aiseeu billing estimate-replicate --file /private/path/replicate-projection.json \
  --project pilot --revision rev-1 --catalog /private/path/reviewed-prices.json
```

The report separates prediction states and counts, known-cost
coverage and estimated subtotal, and per-version successful-only nearest
rank p95 compute, end-to-end provider metric and created-to-started
duration (initialization/queue combined). Sample counts identify
missing timing. It does not prove SLA, retries, cost per accepted result,
code linkage or completeness of the project workload. Billing remains
explicitly null. A future authorized billing export and exact provider
prediction ID-to-local-attempt mapping will support richer correlation.

## Validation

`python3 tests/smoke_replicate.py --offline-only` tests the projection
and mocked GET requests; run without the flag after building the CLI
for synthetic price/status/p95 tests. Live API compatibility and
approved real project data remain separate gates.
