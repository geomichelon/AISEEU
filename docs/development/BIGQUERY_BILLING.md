# Google Cloud Billing / BigQuery (experimental)

This review increment begins v0.2 aggregate reconciliation. It is independent
of alpha.2 release approval and requires neither Google credentials nor a
cloud service for local analysis. It does not alter observations, prices,
retry-cost findings or the six existing MCP tools.

## Obtain a limited export (optional, customer-operated)

Use a customer-approved, least-privilege project-scoped view of the standard
Cloud Billing export and a query job project in the appropriate dataset
location. Review the [standard export schema](https://docs.cloud.google.com/billing/docs/how-to/export-data-bigquery-tables/standard-usage)
and [parameterized query documentation](https://docs.cloud.google.com/bigquery/docs/parameterized-queries).
The included [SQL template](../../examples/billing/bigquery_standard.sql)
selects regular usage only, groups by SKU and currency, and uses correlated
credit aggregation to avoid multiplying charges by credit entries. Copy it
outside version control and replace the placeholder with a verified view.
Use a closed, UTC half-open interval expressed as epoch milliseconds.
Set a customer-approved maximum bytes billed; a query may incur charges.
No AISeeU command automatically executes this query.

```sh
umask 077
bq --project_id="$QUERY_PROJECT" --location="$LOCATION" --format=json query \
  --use_legacy_sql=false --maximum_bytes_billed="$APPROVED_BYTE_LIMIT" \
  --max_rows=10001 \
  --parameter="cloud_project:STRING:$CLOUD_PROJECT" \
  --parameter="service:STRING:$SERVICE_ID" \
  --parameter="start_ms:INT64:$START_MS" \
  --parameter="end_ms:INT64:$END_MS" \
  < /private/path/reviewed.sql > /private/path/billing.json
```

Verify the successful query and complete JSON result, not a preview or a
truncated page. There must be 1–10,000 unique SKU rows, all in one scope,
currency, interval and extraction time. A result exceeding the limit is
rejected; use a smaller comparable scope instead. Empty results are not
proof of zero charges. Keep the export out of Git. The query uses regular
usage start time (not invoice month); usage straddling the boundary is not
prorated. Late corrections may change a later snapshot. Taxes, adjustments,
rounding-error rows, unrelated services, and account-level charges outside
the selected project are excluded. The unsigned/positive or negative signed
values are retained rather than estimated. Source floating values are cast
to BigQuery NUMERIC, aggregated by SKU and rounded to currency millionths;
the reported net is the sum of the two separately rounded subtotals.
It is not a final invoice or a list-price subtotal.

## Read-only local report

```sh
aiseeu billing reconcile --file /private/path/billing.json \
  --project "$AISEEU_PROJECT" --revision "$REVISION" \
  --db .aiseeu/pilot.sqlite --catalog /private/path/reviewed.catalog \
  --provider google --cloud-project "$CLOUD_PROJECT" --service "$SERVICE_ID"
```

The CLI verifies projected schema, exact project/service identity and
single scope, separates before-credit, credit and net billed export
amounts, and uses the existing catalog pricing engine over stored attempts
for the explicit provider and usage-start interval. Non-USD exports are
reported in their own currency, never converted. All money values in JSON
are strings representing integer millionths; null is unknown.

The default report deliberately omits numerical variance. Only after
reviewing billing SKU/service coverage, provider identity, deployment,
revision, sampling, time boundaries, pricing basis and the absence of
unobserved or unrelated workloads, repeat with
`--confirm-comparable-scope`. This is an owner declaration, not proof
from the tool. The command additionally requires USD, nonempty observed
attempts, known prices for every selected stored attempt and no unidentified
provider records in the interval. Variance is before-credit billing minus
the known estimate, not net minus estimate, and not savings. A positive
variance does not imply retries caused the difference. No per-operation
allocation, invoice finality, automatic FX or actual charge attribution
is supported. Keep the JSON as private evidence alongside the existing
retry-cost source report; MCP billing exposure and live authenticated
connectors remain future review gates.

## Development validation

`cargo test --workspace --locked` and `python3 tests/smoke_billing.py`
exercise synthetic inputs, including signed credits, explicit comparison,
mixed currency, duplicate SKU, mismatched project, interval filtering,
and read-only SQLite. No real cloud query has been validated by this suite.
