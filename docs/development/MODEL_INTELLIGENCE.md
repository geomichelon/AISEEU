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

## Next acceptance stages

- Native provider model-list adapters with explicit read-only auth, account
  context, pagination, rate-limit handling, sanitized identifiers and freshness.
- Explicit reviewed dynamic/custom model mappings and runtime callsite identity.
- Dashboard and MCP integration, staging acceptance with a real project, and
  independent security review before a release or Homebrew update.
