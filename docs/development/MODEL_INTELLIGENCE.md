# Alpha.5 model intelligence — development contract

This first read-only slice separates three kinds of evidence:

| Evidence | Meaning | Not established |
| --- | --- | --- |
| Committed literal references | Recognized provider hint, model and file/line at the pinned Git revision | Execution, dynamic configuration, availability |
| Saved activity groups | Validated positive activity with model and explicit provider identity | Which reference executed, causation, complete coverage |
| Optional catalog | User-supplied list captured at a stated time | Live provider availability, entitlement, authenticity, freshness |

## Run from the initialized project

```sh
aiseeu models correlate
aiseeu models correlate --catalog /path/to/reviewed-models.json
```

The output is a single JSON document with schema `aiseeu.model-intelligence.v1`.
Both discovery and saved evidence must be bound to the same workspace revision;
a changed HEAD requires a separate reviewed workspace. Coverage is preserved
from the committed scan. Rows with unknown identifiers or zero/missing activity
are not eligible. The initial supported saved activity sources are local runtime
and Datadog (explicit Provider column), native OpenAI and Anthropic usage, and
selected Replicate predictions. Generic aggregators and billing-only sources
are deliberately not joined. Exact case-sensitive identity is required; no
alias expansion, fuzzy matching or inferred provider.

The report groups vetted literals by provider and model and preserves every
reference and the matched group-row count for each independent source.
These are group counts, not attempts or requests. Refer to individual source
reports for source-specific time windows and metrics; do not sum them.
`no_identity_match` is not evidence of non-use. A scope match is not proof
that telemetry actually came from the referenced line.

## Optional offline catalog

Supply only a reviewed local file; no network requests or credentials are
required by this command. Example (fictional; replace project and revision
with the exact initialized project and its full Git SHA):

```json
{
  "schema": "aiseeu.provider-model-catalog.v1",
  "project": "pilot",
  "revision": "0123456789abcdef0123456789abcdef01234567",
  "captured_at": "2026-12-23T00:00:00Z",
  "models": [
    {"provider": "openai", "model": "gpt-4o"},
    {"provider": "google", "model": "gemini-2.5-flash"}
  ]
}
```

The local regular-file contract rejects symlinks/hard links (where supported),
over 256 KiB, over 4096 entries, extra fields, invalid timestamps, malformed
identifiers, duplicate pairs and mismatched scope. Supported provider IDs are
openai, anthropic, google, replicate, mistral, deepseek and cohere.
Only matching already-vetted committed model identities are exposed; unmatched
catalog values are not emitted. The supplied timestamp is not authenticated.
Catalog status is `listed_in_snapshot`, `not_listed_in_snapshot`, or
`not_supplied`; no negative availability inference is allowed.

## Explicit native provider listing (development)

From an initialized, revision-pinned non-example project:

```sh
aiseeu models catalog openai --yes
aiseeu models catalog anthropic --yes
aiseeu models catalog google --yes
aiseeu models catalog replicate --yes
aiseeu models correlate --provider google --yes
```

Use an existing local credential (environment or explicitly opted-in Keychain).
The provider argument maps to a fixed HTTPS endpoint and header:

| Provider | Environment variable | Scope of returned list |
| --- | --- | --- |
| OpenAI | OPENAI_API_KEY | Credential-visible model list |
| Anthropic | ANTHROPIC_API_KEY | Credential-visible model list |
| Google Gemini Developer API | GEMINI_API_KEY | Credential-visible model list; not Vertex AI |
| Replicate | REPLICATE_API_TOKEN | Public models only; not private models or entitlement |

The command makes only GET requests after explicit `--yes`; no inference,
automatic sync, provider login, or secret persistence. Offline examples reject
live listing before reading credentials. TLS uses the established native
transport with redirects disabled and per-request timeout. No raw response,
descriptions, URLs, keys or cursor values are returned. Provider errors are
redacted and no automatic retries are performed. Eight pages, 4096 IDs and
8 MiB of response bodies bound retrieval; page-cap exhaustion is explicitly
partial, malformed or repeated pagination and oversize responses fail closed.
Replicate continuation is restricted to the fixed models endpoint and cursor
query; a large public catalog may therefore be partial.

`models catalog` returns a local JSON document with schema
`aiseeu.live-model-catalog.v1`, workspace scope, capture time, provider,
visibility, page count, completeness and sorted model IDs. IDs may be private;
review before sharing. It is not the offline import schema. No file is written.
`models correlate --provider PROVIDER --yes` uses that response in memory and
emits only matching or nonmatching already-vetted code references, per-provider
status and listing metadata. Other providers are marked `provider_not_queried`.
Google's documented `models/` resource prefix is removed; Replicate owner/name
is preserved. There is no fuzzy matching or alias guessing.

A returned model is listed, not guaranteed callable or entitled; missing models
do not imply unavailability even when pagination completes. The local workspace
scope is not a verified link between the current key's account and past runtime
telemetry. No freshness claim beyond the local capture timestamp.

Provider contracts: [OpenAI](https://developers.openai.com/api/reference/resources/models/methods/list),
[Anthropic](https://platform.claude.com/docs/en/api/models/list),
[Gemini](https://aistudio.google.com/api-reference/models/list-models),
[Replicate](https://replicate.com/docs/reference/http#models.list).

## Next acceptance stages

- Live provider authorization/response compatibility, explicit account/workspace
  binding where supported, Retry-After handling, and independent security review.
- Explicit reviewed dynamic/custom model mappings and runtime callsite identity.
- Dashboard and MCP integration, staging acceptance with a real project, and
  independent security review before a release or Homebrew update.
