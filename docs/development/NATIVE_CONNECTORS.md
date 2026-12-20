# Native connector management (review candidate)

AISeeU's first native management slice covers Datadog attempts and Google
BigQuery billing. The end-user path invokes one Rust executable; neither
Python nor a manually written SQL query is needed. Existing scripts remain
advanced development fixtures for other connectors. The public Homebrew
formula and new release are still gated.

## Quick start

From a committed, trusted Git project, run:

```sh
aiseeu init
aiseeu connector list
aiseeu connector add datadog
aiseeu connector test datadog
aiseeu sync datadog
aiseeu connector report datadog
```

The wizard asks for Datadog region and staging environment. The project and
revision are inherited from the current private AISeeU workspace. Supply
`DD_API_KEY` and `DD_APP_KEY` from your own secret manager/environment with
limited span-read access. The keys are never printed or stored in config.
Test checks local configuration and presence of credentials only. Sync opens
HTTPS to the supported provider endpoint and verifies the returned data. The
default window is the previous hour; use `aiseeu sync datadog --hours 24`
for an explicitly approved larger window (1–24 hours). Empty eligible data
remains unknown rather than implying zero activity. Datadog attempts remain
in their own SQLite store; overlapping OTLP evidence is not merged.

## Google Cloud

```sh
aiseeu connector add google
aiseeu connector test google
aiseeu sync google
aiseeu connector report google
```

The wizard asks for the query project, billed project, approved standard
Cloud Billing view, BigQuery location, service ID and maximum bytes billed.
The API query template is included in the Rust binary and uses named
parameters. Enable billing export and create or authorize a restricted view
before connecting. Supply an authorized short-lived OAuth access token as
`AISEEU_GOOGLE_ACCESS_TOKEN` using your approved authentication workflow
(e.g. a preinstalled Google Cloud CLI). No OAuth login flow or refresh is
implemented yet. The connector does not store tokens, automatically create
views or enable billing. Consult [Google jobs.query](https://docs.cloud.google.com/bigquery/docs/reference/rest/v2/jobs/query)
for permissions and query billing. Incomplete/paginated results are rejected;
a query job may continue after client timeout. Check the job in Google Cloud
before retrying. The configured bytes cap bounds each query; it is not a
monthly budget. Returned billing evidence is aggregate regular usage only,
not a final invoice. Report adds the guarded local reconciliation if a
reviewed catalog and local OTLP database are available, without automatically
declaring comparable scope.

## Scope and privacy

`aiseeu connector status` checks the local configuration. `aiseeu sync`
without a source is allowed only if one native connector is configured;
with multiple connectors, choose explicitly. No unattended polling, paid
inference, arbitrary endpoint, automatic source edits or credential transfer.
Local config is pinned to one committed revision; existing files are not
overwritten. Existing data must be preserved when migrating revisions.
All other connectors remain experimental and require their existing workflow
until separately migrated. MCP exposure of aggregate evidence, system
keychain integration and local dashboard are later increments.

Transport uses native Rust HTTPS with system TLS certificate verification (the supported OS TLS libraries must be available), fixed hosts, redirects
disabled and bounded requests. Datadog pagination is capped at 10 pages and
100 spans/page. Normalization is explicit scope-checked and preserves only
known metadata, hashing vendor event IDs. Real provider authorization and
compatibility remain unverified until approved staging tests.
