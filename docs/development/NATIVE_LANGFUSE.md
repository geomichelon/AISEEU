# Native Langfuse Cloud connector

This review increment uses the same Community workflow:

```sh
aiseeu connect langfuse
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

The wizard requires Cloud region (EU, US, Japan or HIPAA US), project ID and
authorized environment. Supply an authorized project-scoped secret from your
credential manager as LANGFUSE_SECRET_KEY. No secret is written to disk.
A dedicated project/environment and authorized credentials are required. The
existing connector test checks presence, not live access.

Native HTTPS calls the public v2 observations endpoint with the generation type,
time window and environment. Select only core/basic/model/usage field groups;
do not request input/output or metadata. The raw response is transient, and
only allowlisted model, duration, error-level marker, token count and rounded
positive reported cost are retained. No raw observation ID, prompt, response,
user identity or arbitrary metadata is saved.

Paginate until the cursor disappears, including empty pages with a continuation
cursor. Bound requests to 10 pages of 100; reject incomplete, foreign-scope or
conflicting duplicate observations. The dashboard shows the latest successfully
saved window, not a cumulative total. ERROR-level observations are not proven
failures; no retry or source-code correlation is inferred from generations.
Zero and missing cost are unknown, not free; positive reported cost is approximate
and not provider-billed cost. Do not sum these data with Datadog or OpenTelemetry.

The connector supports the fixed Cloud endpoints only. Self-hosted instances,
live credential validation, additional LangChain/LangSmith-specific mapping and
repository-level attribution are separate work. LangChain projects already
sending generations to Langfuse can use this source view.

API reference: https://langfuse.com/docs/api-and-data-platform/features/public-api
