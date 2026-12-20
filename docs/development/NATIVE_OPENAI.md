# OpenAI — native connector (review candidate)

From an existing Git project, using an approved AISeeU build:

```sh
aiseeu init
aiseeu connect openai
aiseeu sync openai
aiseeu analyze
aiseeu dashboard
```

Choose your authorized OpenAI project ID (`proj_...`) and a window of
1–31 completed UTC days (default seven). Supply an approved organization
Admin API credential through the protected process environment
(`OPENAI_ADMIN_KEY`), not a model inference key. The configuration stores
only scope, project ID and days. No key is collected in the wizard or
persisted in the project. `aiseeu connector test openai` checks local
configuration and credential presence only. Sync performs authorized
GET requests to the fixed OpenAI API host; it does not create keys or
invoke models.

The Costs endpoint groups by project and line item, the Completions Usage
endpoint by project and model. Both request daily buckets in the same
closed UTC interval. Missing/duplicate buckets, foreign project rows,
pagination errors, mixed currencies and absent cost groups are rejected.
Exact JSON decimal lexemes support up to 18 fractional decimal places;
amounts are summed by line item before half-even rounding to currency
millionths. Only aggregate projected evidence is saved in a private
revision-pinned snapshot; no prompts, responses, API keys or raw pages.

`aiseeu analyze`, `aiseeu dashboard` and `aiseeu connector report openai`
read the saved snapshot. MCP source IDs `openai` and `openai-usage`
represent reported costs and completion model counters respectively.
Use `get_costs` for costs and `compare_models` for observed usage
groups. Neither endpoint provides latency, retry, quality or error
evidence in this projection. Provider requests and local attempts are
distinct populations, and there is no model-level cost allocation,
invoice-finality, automatic cross-source total or verified savings.
No pricing catalog is needed for provider-reported costs.

`aiseeu sync` uses the configured daily window for this provider; other
connectors retain their own window rules. `--hours` is not accepted for
OpenAI. A later snapshot supersedes the prior one in the local overview
without adding overlapping totals. Restart MCP after sync.

Contract references: [Costs](https://developers.openai.com/api/reference/resources/admin/subresources/organization/subresources/usage/methods/costs),
[Completions Usage](https://developers.openai.com/api/reference/resources/admin/subresources/organization/subresources/usage/methods/completions).
Network authorization and real API compatibility still need a customer
staging test. Synthetic tests check projection, exact rounding, scope,
paging, CLI, dashboard and MCP; the legacy offline reconciliation remains
available for contributor workflows.
