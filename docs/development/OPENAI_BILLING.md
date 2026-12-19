# OpenAI Costs and Completions Usage (experimental)

A Community review increment for aggregate reconciliation. The Rust CLI
reads a projected file, not the Admin API key. A separate optional Python 3
standard-library adapter retrieves project-scoped pages or normalizes
customer-supplied pages. The application pricing/variance logic and local
read-only SQLite port are shared with BigQuery. The existing MCP tools and
release version are unchanged.

## Contract and privacy

See the official [Costs API](https://developers.openai.com/api/reference/resources/admin/subresources/organization/subresources/usage/methods/costs)
and [Completions Usage API](https://developers.openai.com/api/reference/resources/admin/subresources/organization/subresources/usage/methods/completions/).
The adapter uses the organization endpoints only for a selected project.
Cost data is grouped by project and line item; completions usage by project
and resolved model. It explicitly requests daily buckets, a closed UTC
window of 1–31 whole days, and bounded pagination. Incomplete, duplicated,
out-of-window or foreign-project data, mixed currencies, and missing costs
are rejected, rather than silently treated as zero. An endpoint that omits
empty daily buckets will need a separately reviewed adapter contract.
The adapter does not infer or allocate a model's costs from its name.
Usage covers completions only, not every billable service. The reported
amount is the provider's cost amount, not a final invoice, list price,
or a separately identified credit amount.

The projection retains only project, interval, snapshot timestamp,
currency, aggregate line items and aggregate completion model counters.
Unknown cache counts remain null. Monetary numbers are parsed as Decimal,
summed by group and rounded to integer currency millionths using
half-even rounding; the CLI sums projected group totals. No token payload,
prompts, responses, user IDs or API keys are exported.

## Offline workflow (default)

Obtain approved complete API page responses for exactly the same project,
window and grouping specified above. Store each endpoint's ordered pages
in a private JSON array; the extraction timestamp is the owner-supplied
actual UTC epoch time in seconds, not the invoice watermark.
Use a protected directory outside git.

```sh
umask 077
python3 scripts/export_openai_billing.py \
  --project "$OPENAI_PROJECT" --start "$START_SECONDS" --end "$END_SECONDS" \
  --snapshot "$EXTRACTED_SECONDS" \
  --cost-pages /private/path/cost-pages.json \
  --usage-pages /private/path/usage-pages.json > /private/path/openai-billing.json
```

The operator must verify the raw pages came from the stated query and that
the export is complete. The adapter validates their structural coverage,
not authenticity. Offline operation requires no API key or network.

## Optional customer-authorized live extraction

This development adapter uses an organization administrative credential
with access to these GET endpoints, not a normal inference API key.
See [Admin API guidance](https://developers.openai.com/api/docs/guides/admin-apis).
Run only with organization owner approval, using a separate protected
process environment or credential manager. Never put the key in a command
argument, repository, MCP configuration, log or shared report. The adapter
uses a fixed HTTPS API host, disables redirects and environment proxies,
bounds reads and pagination, and prints a generic error on failure. It
does not issue model requests, create keys or modify the organization.

```sh
# OPENAI_ADMIN_KEY must already be available in this process environment.
umask 077
python3 scripts/export_openai_billing.py --fetch \
  --project "$OPENAI_PROJECT" --start "$START_SECONDS" --end "$END_SECONDS" \
  > /private/path/openai-billing.json
```

The live API contract and permissions still require customer staging
validation; mocked GET/pagination tests do not establish live compatibility.
Costs and usage may be updated asynchronously. There is no guarantee that
the two endpoints are a transactionally consistent snapshot.

## Read-only Rust report

```sh
aiseeu billing reconcile-openai --file /private/path/openai-billing.json \
  --project "$AISEEU_PROJECT" --revision "$REVISION" \
  --db .aiseeu/pilot.sqlite --catalog /private/path/reviewed.catalog \
  --openai-project "$OPENAI_PROJECT"
```

The command filters local attempts by provider `openai`, exact project
revision and half-open usage-start window, computes the known estimate
using the selected catalog and displays reported cost, line-item breakdown,
completion counters and coverage independently. No persistence is modified.
An actual billing project may contain multiple revisions, services, API
sources, workloads or subscription charges. Only after reviewing the
matching population, catalog cost basis (including any discounts or
cache charges), time basis and telemetry completeness should the operator
use `--confirm-comparable-scope`. Variance is only produced for USD,
nonempty local observations, complete known-cost coverage and no unknown
provider records in the window. It is provider-reported cost minus local
estimate, not verified savings. A completion model request is not the same
as a local attempt; no request-count equality or cost allocation is inferred.

## Validation

`python3 tests/smoke_openai_billing.py --offline-only` runs the pure Python
projection and mocked GET/pagination tests; after compiling the CLI, run
without that flag for the synthetic OTLP-to-SQLite integration test.
The test prices and provider response are fictional. Authenticated staging,
additional usage endpoints and MCP exposure remain separate gates.
