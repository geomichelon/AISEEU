# Proposed Cloudflare AI Gateway integration

> **Implementation update:** The Community Connector Builder development candidate now includes a constrained manifest, canonical snapshot, read-only MCP template/validation tools, explicit CLI installation and a Cloudflare analytics reference. See [current usage and limitations](CONNECTOR_BUILDER.md). The broader design below remains prospective; live validation is pending.

Status: design, not implemented. High-priority optional source, not a required
AISeeU gateway.

## First increment

Use the official [AI Gateway Analytics GraphQL API](https://developers.cloudflare.com/ai-gateway/observability/analytics/)
with a least-privilege Account Analytics Read API token provided through
the process environment. Fixed HTTPS endpoint and reviewed query template;
explicit account and named gateway scope, bounded time interval and row limit,
no arbitrary GraphQL or mutations. Validate returned gateway, reject partial
GraphQL errors, disallow silent truncation and record sampling/coverage.
Initial slice: provider/model grouped traffic and estimated cost; add error,
cache and token breakdowns only once the specific GraphQL fields are verified.
Expose separate source metrics through CLI/dashboard/MCP. Treat adaptive
counts as sampled and gateway costs as estimates, not billed charges
([cost documentation](https://developers.cloudflare.com/ai-gateway/observability/costs/)).
No automatic sum with OpenAI, Anthropic or observability sources.

Target developer workflow (not available yet):

```sh
aiseeu connect cloudflare
aiseeu sync cloudflare
aiseeu dashboard
```

Configuration: account ID, gateway ID, time window; private
`CLOUDFLARE_API_TOKEN`. Test with synthetic responses, then approved
staging. Users who only use R2, DNS, CDN or WAF do not automatically have AI
Gateway data. Broader platform spend and operational metrics are a separate
future integration, not included in this slice.

## Second increment

[Cloudflare OpenTelemetry](https://developers.cloudflare.com/ai-gateway/observability/otel-integration/)
provides trace context and GenAI attributes. It can include prompt and
completion bodies, so route through an authenticated, owner-controlled
collector with an explicit allowlist/redaction policy. Never expose the
current local loopback receiver to the public Internet. Map only reviewed
metadata and attempt identities; require actual correlation IDs before
linking gateway spans to source callsites. No automatic retry attribution.
Test trace propagation and independent telemetry populations.

Keep this source independent from provider-reported billing. A measured
change in equivalent workloads can support a finding; an estimate alone
does not prove savings.
