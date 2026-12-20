# Anthropic — native connector (review candidate)

```sh
aiseeu init
aiseeu connect anthropic
aiseeu sync anthropic
aiseeu analyze
aiseeu dashboard
```

The wizard asks for an authorized named Console workspace ID (`wrkspc_...`)
and 1–31 closed UTC days (default seven). The window ends one full day
before the current UTC day boundary to allow reporting freshness. Use an
approved `ANTHROPIC_ANALYTICS_KEY` from a protected environment. This is
a Console organization Admin API credential, not an inference key or
Claude subscription. Never paste the key into the project config or MCP.
The connector checks local authorization presence with `aiseeu connector
test anthropic`; network access is validated only during explicit sync.

The selected [Analytics beta API](https://platform.claude.com/docs/en/manage-claude/usage-cost-analytics-api)
uses GET-only workspace/model grouping and the reviewed version and beta
headers. Costs by model, cost type and token type are separate from
request and token usage. Exact decimal US cents are half-even rounded
to USD millionths per group. Missing counters and empty usage remain
unknown; empty cost responses, foreign workspace, inconsistent dates,
duplicate groups, mixed currency, stale/future watermarks and incomplete
pagination are rejected. The projected snapshot is bound to the local
project/revision, but remote costs are not automatically attributed to
that source revision. No raw prompts, responses or credentials persist.

MCP source IDs `anthropic` and `anthropic-usage` expose the same local
sections as the dashboard. Costs are discounted provider-reported amounts
before credits; some charges are outside the report. No inference, final
invoice claim, cross-source total, inferred latency, failures or retries.
The live beta contract still requires authorized staging validation.

See [native OpenAI](NATIVE_OPENAI.md) for the corresponding flow.
