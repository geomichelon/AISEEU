# Anthropic Usage and Cost Analytics (experimental)

This Community increment implements the new **beta** Analytics API, not the
legacy Usage and Cost API. The owner may normalize approved offline JSON
pages without credentials or opt into bounded GET-only extraction.
The existing Rust pricing and reconciliation application logic and read-only
SQLite port are reused. No release version or MCP tools change.

## Scope and provider contract

See the [Usage and Cost Analytics API](https://platform.claude.com/docs/en/manage-claude/usage-cost-analytics-api).
The version and beta headers are pinned to the documented contract:
`2026-10-21` and `analytics-usage-cost-2026-08-24`. The adapter is
limited to an explicit non-default Claude Console workspace ID
(`wrkspc_...`), not account-wide, parent-organization, Claude subscription,
Claude Code seat, Bedrock or Vertex billing. It requests whole-range totals
(no time bucket width), over 1–31 complete UTC days starting no earlier
than January 1, 2026. Live extraction also enforces the 365-day lookback.
Cost grouping is workspace, model, cost type and token type; usage grouping
is workspace and model. All returned rows must match the requested interval
and workspace; unexpected group dimensions, duplicate groups and incomplete
pagination are rejected. Missing cost records are not proof of zero charges.

Every page must include a refresh watermark within the inclusive range
from the query end to extraction time. Earlier data can still be partial,
and provider data may change after extraction. Usage and cost snapshots
are not transactionally consistent. Empty usage, unknown requests and missing
cache counters are preserved as unknown rather than fabricated.
The API reports discounted cost before credits, in decimal US cents;
the adapter multiplies by 10,000 to obtain USD millionths and rounds
half-even per group. Other currencies are rejected. This is not an invoice
or a separately established credit amount; priority tier commitments
and some fees are not captured by the report. List amount is not imported.

## Offline workflow (default)

Obtain and verify full, ordered API page arrays for both endpoints,
matching this precise scope and grouping. The snapshot time must be the
actual extraction Unix timestamp in seconds. Keep exports private and
outside Git. The offline adapter verifies structural completeness, not
authenticity of the owner-supplied page arrays.

```sh
umask 077
python3 scripts/export_anthropic_billing.py \
  --workspace "$WORKSPACE_ID" --start "$START_SECONDS" --end "$END_SECONDS" \
  --snapshot "$EXTRACTED_SECONDS" \
  --cost-pages /private/path/cost-pages.json \
  --usage-pages /private/path/usage-pages.json > /private/path/anthropic-billing.json
```

## Optional authorized live extraction

Use a customer-owned Console Admin API key approved for the analytics
GET endpoints. The connector is limited to a named workspace but the
actual credential can carry wider privileges: use a dedicated protected
process, never put the key in a repository, command argument, MCP
configuration or shared report. Set `ANTHROPIC_ANALYTICS_KEY` via your
credential manager or protected process environment before running.
The connector uses the fixed Anthropic HTTPS host, refuses redirects
and environment proxies, bounds bytes and pages, and does not log API
response bodies or secrets. No inference requests or admin mutations occur.
This live beta contract still needs approved staging validation.

```sh
umask 077
python3 scripts/export_anthropic_billing.py --fetch \
  --workspace "$WORKSPACE_ID" --start "$START_SECONDS" --end "$END_SECONDS" \
  > /private/path/anthropic-billing.json
```

## Local Rust report

```sh
aiseeu billing reconcile-anthropic --file /private/path/anthropic-billing.json \
  --project "$AISEEU_PROJECT" --revision "$REVISION" \
  --db .aiseeu/pilot.sqlite --catalog /private/path/reviewed.catalog \
  --workspace "$WORKSPACE_ID"
```

The report shows provider-reported aggregate model/type/token cost,
requests and token usage including cache creation/read when available,
refresh watermarks and local provider `anthropic` estimate coverage.
It validates exact local revision and UTC interval. No prompts, replies,
user IDs or credentials are retained. Use `--confirm-comparable-scope`
only after verifying scope, time, observation completeness, deployment
and catalog cost basis (discounts, cache pricing, commitments and other
charges). Variance is emitted only with owner-declared equivalent scope,
nonempty local observations, all known prices and no unidentified provider
records. It is not per-request attribution, verified savings or proof
of complete billing. No persistence is modified.

## Validation

`python3 tests/smoke_anthropic_billing.py --offline-only` tests decimal
cents, refresh, scope, pagination and privacy with fictional data.
Run without that flag after compiling the Rust CLI for synthetic
OTLP-to-SQLite integration. Real authenticated beta compatibility and
MCP exposure remain separate gates.
